//! One file of a replacement, through the backend of its place: checked
//! against the state the search saw (size, time), skipped with the reason
//! when write-protected, binary, too large for memory or not readable, read
//! whole, replaced in memory, its original kept in the journal, then the new
//! content written to a stage next to it and published with
//! `promote_staged` only if the file is still in the state it was read in
//! (checked right before). The stage carries the file's permission bits.
//! After publication the file is read again and compared with what was
//! written (`ReplaceSkip::VerifyFailed` where it differs; the change stays
//! in the journal, so that undo can still restore it).
//! Without room for the backup on the journal's volume the file stays
//! unchanged and is skipped (`ReplaceSkip::JournalFull`).
use std::io::{self, Read, Write};

use crate::agent_proto::{HitRef, Pick, ReplaceEvent, ReplaceSkip};

use super::content_replace::Run;
use super::{Backend, Scheme, StageDurability, StageFinish, VfsMeta};

/// Purpose in the names of the stages (`<file>.se-text-replace-<16 hex>`).
const STAGE_PURPOSE: &str = "text-replace";
/// Attempts at a stage name on a backend whose stages are created exclusively.
const STAGE_ATTEMPTS: usize = 3;
/// Block size for stage writes so cancellation is noticed during slow uploads.
const WRITE_CHUNK: usize = 256 * 1024;

/// A file to replace in.
pub(super) struct Candidate {
    /// Relative to the root of the run.
    pub(super) rel: String,
    /// Size and time as the search or the selected hits saw them.
    pub(super) listed: Option<(u64, i64)>,
    /// Only these hits; `None` = every match.
    pub(super) hits: Option<Vec<HitRef>>,
}

pub(super) fn process(run: &Run<'_>, candidate: Candidate) {
    let rel = candidate.rel.as_str();
    if !valid_rel(rel, run.root_is_file) {
        run.skip(rel, ReplaceSkip::NotRegular);
        return;
    }
    let path = run.path(rel);
    let meta = match run.backend.stat(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let reason = match candidate.listed {
                Some(_) => ReplaceSkip::Changed,
                None => ReplaceSkip::NotRegular,
            };
            run.skip(rel, reason);
            return;
        }
        Err(error) => {
            run.skip(rel, ReplaceSkip::Unreadable(error.to_string()));
            return;
        }
    };
    if meta.is_dir || meta.is_symlink || meta.special {
        run.skip(rel, ReplaceSkip::NotRegular);
        return;
    }
    if let Some((size, mtime_ms)) = candidate.listed {
        let time_differs = mtime_ms != 0 && meta.mtime_ms != 0 && meta.mtime_ms != mtime_ms;
        if meta.size != size || time_differs {
            run.skip(rel, ReplaceSkip::Changed);
            return;
        }
    }
    if read_only(run.backend, &path) {
        run.skip(rel, ReplaceSkip::ReadOnly);
        return;
    }
    let content = match read_whole(run.backend, &path, &meta) {
        Ok(content) => content,
        Err(reason) => {
            run.skip(rel, reason);
            return;
        }
    };
    run.read_one();
    let pick = match &candidate.hits {
        Some(hits) => Pick::Hits(hits),
        None => Pick::All,
    };
    let dry_run = run.request.dry_run;
    let replaced = match run.program.apply(&content, pick, dry_run) {
        Ok(replaced) => replaced,
        Err(reason) => {
            run.skip(rel, reason);
            return;
        }
    };
    if replaced.replacements == 0 {
        return;
    }
    let sizes = (content.len() as u64, replaced.content.len() as u64);
    if dry_run {
        for preview in replaced.previews {
            run.send(ReplaceEvent::Preview {
                rel: rel.to_string(),
                line: preview.line,
                before: preview.before,
                after: preview.after,
                truncated: preview.truncated,
            });
        }
        run.changed(rel, replaced.replacements, sizes);
        return;
    }
    if run.stopped() {
        return;
    }
    let writer = match run.writer() {
        Ok(writer) => writer,
        Err(error) => {
            run.skip(rel, ReplaceSkip::BackupFailed(error));
            return;
        }
    };
    let entry = match writer.backup(
        (rel, &path),
        &content,
        &replaced.content,
        replaced.replacements,
    ) {
        Ok(entry) => entry,
        // No backup (no room on the journal's volume, a failed write): the
        // file stays unchanged.
        Err(reason) => {
            run.skip(rel, reason);
            return;
        }
    };
    match publish(run.backend, &path, &replaced.content, &meta, &|| {
        run.stopped()
    }) {
        Ok(()) => {
            writer.applied(entry);
            if written_back(run.backend, &path, &replaced.content) {
                run.changed(rel, replaced.replacements, sizes);
            } else {
                run.skip(rel, ReplaceSkip::VerifyFailed);
            }
        }
        Err(PublishError::Canceled) => {
            writer.abandon(entry);
        }
        Err(PublishError::Changed) => {
            writer.abandon(entry);
            run.skip(rel, ReplaceSkip::Changed);
        }
        Err(PublishError::Failed(error)) => {
            writer.abandon(entry);
            run.skip(rel, ReplaceSkip::WriteFailed(error));
        }
        Err(PublishError::Uncertain(error)) => {
            writer.keep(entry);
            run.skip(rel, ReplaceSkip::WriteFailed(error));
        }
    }
}

/// The file at `path` reads back exactly as `expected` (a fresh status and
/// the whole content through the backend).
fn written_back(backend: &dyn Backend, path: &str, expected: &[u8]) -> bool {
    let Ok(meta) = backend.stat(path) else {
        return false;
    };
    if meta.is_dir || meta.is_symlink || meta.special || meta.size != expected.len() as u64 {
        return false;
    }
    read_whole(backend, path, &meta).is_ok_and(|content| content == expected)
}

/// A relative path that stays below the root: no empty, `.` or `..` part
/// (also between backslashes, which Windows reads as separators), no NUL.
fn valid_rel(rel: &str, root_is_file: bool) -> bool {
    if rel.is_empty() {
        return root_is_file;
    }
    !rel.starts_with('/')
        && !rel.contains('\0')
        && rel
            .split(['/', '\\'])
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Write-protected as Notepad++ sees it: no write permission bit where the
/// backend reports Unix modes, else the read-only attribute of a local file.
fn read_only(backend: &dyn Backend, path: &str) -> bool {
    if let Ok(Some(mode)) = super::unix_mode(backend, path) {
        return mode & 0o222 == 0;
    }
    if backend.scheme() != Scheme::Local || !backend.is_local() {
        return false;
    }
    let native = super::local_platform::to_os(path);
    native.is_absolute()
        && std::fs::symlink_metadata(&native).is_ok_and(|meta| meta.permissions().readonly())
}

/// The whole content of the regular file `path` (listed as `meta`).
pub(super) fn read_whole(
    backend: &dyn Backend,
    path: &str,
    meta: &VfsMeta,
) -> Result<Vec<u8>, ReplaceSkip> {
    match backend.read_size(path, meta.size) {
        Ok(Some(_)) => {}
        Ok(None) => {
            return Err(ReplaceSkip::Unreadable(
                "der Inhalt wird beim Lesen umgewandelt".to_string(),
            ))
        }
        Err(error) => return Err(ReplaceSkip::Unreadable(error.to_string())),
    }
    let size = usize::try_from(meta.size).map_err(|_| ReplaceSkip::TooLarge)?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|_| ReplaceSkip::TooLarge)?;
    let unreadable = |error: io::Error| ReplaceSkip::Unreadable(error.to_string());
    let reader = super::open_read_regular(backend, path, meta.id.as_deref()).map_err(unreadable)?;
    reader
        .take(meta.size.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 != meta.size {
        return Err(ReplaceSkip::Changed);
    }
    Ok(bytes)
}

/// Why new content was not published.
pub(super) enum PublishError {
    /// Stopped before `promote_staged` was invoked; the destination was not touched.
    Canceled,
    /// The file is no longer in the state it was read in (before `promote_staged`).
    Changed,
    /// Failed before `promote_staged` was invoked; the destination was not touched.
    Failed(String),
    /// `promote_staged` failed (or post-promote `confirm_namespace` failed):
    /// the destination may already hold the new bytes, so the backup and
    /// pending journal entry must remain intact for inspection/undo.
    Uncertain(String),
}

/// Publishes `content` at `path` if the file is still as `expected` says and
/// `stopped()` never fires before `promote_staged`.
pub(super) fn publish(
    backend: &dyn Backend,
    path: &str,
    content: &[u8],
    expected: &VfsMeta,
    stopped: &dyn Fn() -> bool,
) -> Result<(), PublishError> {
    if stopped() {
        return Err(PublishError::Canceled);
    }
    let failed = |error: io::Error| PublishError::Failed(error.to_string());
    let mode = super::unix_mode(backend, path).ok().flatten();
    let mut attempt = 0;
    let (stage, mut writer) = loop {
        if stopped() {
            return Err(PublishError::Canceled);
        }
        let stage = super::unique_staging_path(backend, path, STAGE_PURPOSE).map_err(failed)?;
        match backend.open_write_copy_stage_sized(&stage, content.len() as u64) {
            Ok(writer) => break (stage, writer),
            // A name another writer took first (never ours to clean up).
            Err(error)
                if error.kind() == io::ErrorKind::AlreadyExists && attempt + 1 < STAGE_ATTEMPTS =>
            {
                attempt += 1;
            }
            Err(error) => return Err(failed(error)),
        }
    };
    let mut canceled = false;
    let written: io::Result<()> = (|| {
        for chunk in content.chunks(WRITE_CHUNK) {
            if stopped() {
                canceled = true;
                return Ok(());
            }
            writer.write_all(chunk)?;
        }
        if stopped() {
            canceled = true;
            return Ok(());
        }
        writer.flush()?;
        drop(writer);
        if stopped() {
            canceled = true;
            return Ok(());
        }
        let finish = StageFinish {
            mtime_ms: None,
            mode,
            durability: StageDurability::Now,
        };
        super::finish_stage(backend, &stage, finish).map(drop)
    })();
    if canceled {
        discard(backend, &stage);
        return Err(PublishError::Canceled);
    }
    if let Err(error) = written {
        discard(backend, &stage);
        return Err(failed(error));
    }
    if stopped() {
        discard(backend, &stage);
        return Err(PublishError::Canceled);
    }
    let unchanged = backend.stat(path).is_ok_and(|now| {
        !now.is_dir
            && !now.is_symlink
            && !now.special
            && now.size == expected.size
            && now.mtime_ms == expected.mtime_ms
            && now.id == expected.id
            && now.content_md5 == expected.content_md5
    });
    if !unchanged {
        discard(backend, &stage);
        return Err(PublishError::Changed);
    }
    if stopped() {
        discard(backend, &stage);
        return Err(PublishError::Canceled);
    }
    if let Err(error) = backend.promote_staged(&stage, path) {
        discard(backend, &stage);
        return Err(PublishError::Uncertain(format!(
            "{error} (Ausgang unklar, Originalsicherung im Ersetzungsjournal behalten)"
        )));
    }
    let parent = namespace_parent(backend, path);
    if let Err(error) = super::confirm_namespace(backend, parent) {
        return Err(PublishError::Uncertain(format!(
            "Verzeichnisbestätigung nach Veröffentlichung fehlgeschlagen: {error} \
             (Originalsicherung im Ersetzungsjournal behalten)"
        )));
    }
    Ok(())
}

/// Parent directory locator of `path` in `backend`'s path grammar, preserving
/// Unix root (`/`) and Windows drive/volume roots (`C:/`, `//?/C:/`).
pub(super) fn namespace_parent<'a>(backend: &dyn Backend, path: &'a str) -> &'a str {
    let Some(slash) = path.rfind('/') else {
        return if backend.scheme() == Scheme::Local {
            "."
        } else {
            ""
        };
    };
    if slash == 0 {
        return "/";
    }
    let head = &path[..slash];
    if is_windows_volume_root(head) {
        &path[..=slash]
    } else {
        head
    }
}

/// Directory locator normalized for `confirm_namespace` (e.g. bare `"C:"` -> `"C:/"`).
pub(super) fn namespace_dir(backend: &dyn Backend, dir: &str) -> String {
    if dir.is_empty() {
        return if backend.scheme() == Scheme::Local {
            ".".to_string()
        } else {
            String::new()
        };
    }
    if is_windows_volume_root(dir) {
        format!("{dir}/")
    } else {
        dir.to_string()
    }
}

fn is_windows_volume_root(head: &str) -> bool {
    let bytes = head.as_bytes();
    if bytes.len() == 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return true;
    }
    if let Some(rest) = head
        .strip_prefix("//?/")
        .or_else(|| head.strip_prefix("//./"))
    {
        let rb = rest.as_bytes();
        if rb.len() == 2 && rb[1] == b':' && rb[0].is_ascii_alphabetic() {
            return true;
        }
        if rest.starts_with("Volume{") && rest.ends_with('}') && !rest[7..].contains('/') {
            return true;
        }
    }
    false
}

/// Removes a stage this run created and never published.
fn discard(backend: &dyn Backend, stage: &str) {
    if let Err(error) = backend.discard_copy_stage(stage) {
        if error.kind() == io::ErrorKind::Unsupported {
            let _ = backend.remove_file(stage);
        }
    }
}
