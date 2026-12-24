//! Fallible terminal output and additive file-command JSON.
use super::{
    engine_copy, entry_kind::EntryKind, ops, target::Target, tree_observer::TreeObserver,
    tree_ops::TreeOutcome, update_copy, CopyArgs, MoveArgs,
};
use crate::types::CopyMode;
use crate::vfs::VfsMeta;
use serde_json::{json, Value};
use std::io::{self, Write};
use std::time::Instant;

pub(super) fn finish(result: io::Result<()>) -> Result<(), String> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result.map_err(|error| format!("write standard output: {error}")),
    }
}

pub(super) fn line(value: impl std::fmt::Display) -> Result<(), String> {
    let mut out = io::stdout().lock();
    finish(writeln!(out, "{value}").and_then(|_| out.flush()))
}

pub(super) fn metadata(path: &str, meta: &VfsMeta) -> Value {
    json!({
        "path":path, "name":meta.name, "type":EntryKind::of(meta).label(),
        "size":meta.size, "mtime_ms":meta.mtime_ms, "btime_ms":meta.btime_ms,
        "is_dir":meta.is_dir, "is_symlink":meta.is_symlink, "special":meta.special,
        "hidden":meta.hidden, "system":meta.system, "id":meta.id, "md5":meta.content_md5,
    })
}

fn result_json(src: &Target, outcome: TreeOutcome, observer: &TreeObserver) -> Value {
    let progress = observer.progress();
    json!({
        "source": src.path, "destination": outcome.destination,
        "omitted": outcome.omitted.iter().map(|o| json!({
            "path":o.path, "type":o.kind.label(), "reason":o.reason
        })).collect::<Vec<_>>(),
        "kept_directories": outcome.kept,
        "update": outcome.update.map(|u| json!({
            "replaced":u.replaced, "skipped_equal":u.skipped_equal,
            "kept_newer":u.kept_newer, "kept_both":u.kept_both
        })),
        "progress": {
            "phase":progress.phase.label(), "engine":progress.engine, "files_total":progress.files_total,
            "directories_total":progress.directories_total, "bytes_total":progress.bytes_total,
            "files_written":progress.files_written, "bytes_written":progress.bytes_written,
            "files_read":progress.files_read, "bytes_read":progress.bytes_read,
            "rate_bps":progress.rate_bps, "limiter":progress.limiter,
            "limiter_text":progress.limiter_text, "elapsed_ms":progress.elapsed_ms,
            "segments":progress.segments, "note":progress.note,
            "optical_readers":progress.optical_readers, "optical_readers_scope":"process"
        }
    })
}

pub(super) fn copy_json(src: &Target, dst: &Target, args: &CopyArgs) -> Result<i32, String> {
    let observer = TreeObserver::default();
    let started = Instant::now();
    let folders = args.folder_conflict.map(Into::into);
    let outcome = if args.conflict.is_some() {
        update_copy::run(src, dst, args.recursive, CopyMode::Copy, &observer, folders)?
    } else {
        ops::copy_observed_in_job(
            src,
            dst,
            args.recursive,
            args.force,
            &observer,
            folders,
            args.resume_job.as_deref(),
        )?
    };
    if args.stats {
        let wall = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        engine_copy::print_stats(&observer, wall);
    }
    line(result_json(src, outcome, &observer))?;
    Ok(0)
}

pub(super) fn move_json(src: &Target, dst: &Target, args: &MoveArgs) -> Result<i32, String> {
    let observer = TreeObserver::default();
    let folders = args.folder_conflict.map(Into::into);
    let outcome = if args.conflict.is_some() {
        update_copy::run(src, dst, args.recursive, CopyMode::Move, &observer, folders)?
    } else if args.resume_job.is_none()
        && super::transfer::try_case_rename(src, dst, args.recursive)?
    {
        observer.set_phase(super::tree_observer::TreePhase::Done);
        TreeOutcome::complete(dst.path.clone())
    } else {
        ops::move_observed_in_job(
            src,
            dst,
            args.recursive,
            args.force,
            &observer,
            folders,
            args.resume_job.as_deref(),
        )?
    };
    line(result_json(src, outcome, &observer))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn m8_file_json_preserves_literal_names_and_transfer_flags() {
        for cmd in ["cp", "get", "put", "mv"] {
            assert!(crate::cli::Cli::try_parse_from([
                "se",
                cmd,
                "a",
                "b",
                "--conflict",
                "update",
                "--json"
            ])
            .is_ok());
        }
        for cmd in ["ls", "stat"] {
            assert!(crate::cli::Cli::try_parse_from(["se", cmd, "a", "--json"]).is_ok());
        }
        let name = " a\tb\n ";
        let meta = VfsMeta {
            name: name.into(),
            ..Default::default()
        };
        let value = metadata(name, &meta);
        assert_eq!(
            serde_json::from_str::<Value>(&value.to_string()).unwrap()["name"],
            name
        );
    }

    #[test]
    fn m8_broken_pipe_is_clean_but_storage_failure_propagates() {
        assert!(finish(Err(io::ErrorKind::BrokenPipe.into())).is_ok());
        assert!(finish(Err(io::ErrorKind::StorageFull.into())).is_err());
    }
}
