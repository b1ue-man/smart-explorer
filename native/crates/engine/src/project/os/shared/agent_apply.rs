//! One durable intent per changed file. A partially completed handoff can
//! be retried without replaying a previous merge over later project edits.
use super::{
    cancelled, ghost, new_project_id,
    plan::Write,
    platform, private,
    tree::{self, Stamp},
    Dir, View,
};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

#[derive(Serialize, Deserialize)]
pub(super) struct Receipt {
    path: String,
    mine: Option<Stamp>,
    before: Option<Stamp>,
    after: Option<Stamp>,
    backup: Option<String>,
    done: bool,
}

fn journal(view: &View, path: &str) -> PathBuf {
    view.home
        .join("journal")
        .join(Stamp::bytes(path.as_bytes(), 0).hash)
}

pub(super) enum Completion {
    Pending,
    Visible(Receipt),
    Done,
}

pub(super) fn completed(
    view: &View,
    path: &str,
    mine: Option<&Stamp>,
    current: Option<&Stamp>,
) -> io::Result<Completion> {
    let saved = match private::read_private_text(&journal(view, path), 1024 * 1024) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Completion::Pending),
        Err(e) => return Err(e),
    };
    let receipt: Receipt = serde_json::from_str(&saved)?;
    if receipt.path != path || receipt.mine.as_ref() != mine {
        return Err(io::Error::other(format!(
            "{path}: nach Teilübergabe verändert; in neue Sicht übernehmen"
        )));
    }
    if view.is_ghost() && receipt.done && receipt.after.as_ref() != current {
        return Err(io::Error::other(format!(
            "{path}: nach Teilübergabe im Projekt geändert"
        )));
    }
    if receipt.done {
        return Ok(Completion::Done);
    }
    if receipt.after.as_ref() == current {
        return Ok(Completion::Visible(receipt));
    }
    if receipt.before.as_ref() != current {
        return Err(io::Error::other(format!(
            "{path}: unklare Teilübergabe – Sicherung und Projekt prüfen"
        )));
    }
    Ok(Completion::Pending)
}

impl Receipt {
    pub(super) fn path(&self) -> &str {
        &self.path
    }

    /// The rename/unlink is visible, but its directory sync or the
    /// subsequent receipt write failed. Do not replay the mutation.
    pub(super) fn confirm(mut self, view: &View, mine: &Dir, live: &Dir) -> io::Result<()> {
        unchanged(mine, &self.path, &self.mine)?;
        unchanged(live, &self.path, &self.after)?;
        let (parent, _) = tree::parent(live, &self.path, false)?;
        platform::flush_parent(&parent)?;
        unchanged(live, &self.path, &self.after)?;
        self.done = true;
        private::write_private_atomic(&journal(view, &self.path), &serde_json::to_vec(&self)?)
    }
}

fn backup(view: &View, live: &Dir, w: &Write) -> io::Result<Option<String>> {
    let Some(before) = &w.before else {
        return Ok(None);
    };
    let mut source = tree::open(live, &w.path)?;
    if source.metadata()?.permissions().readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Schreibgeschützte Projektdatei",
        ));
    }
    let folder = view.home.join("backups");
    let id = new_project_id().map_err(io::Error::other)?;
    let path = folder.join(&id);
    let mut out = private::create_private_file(&path)?;
    io::copy(&mut source, &mut out)?;
    out.sync_all()?;
    drop(out);
    private::sync_private_dir(&folder)?;
    let actual = Stamp::read(private::open_private_file(&path)?)?;
    if actual.hash != before.hash || actual.size != before.size {
        return Err(io::Error::other(
            "Sicherung stimmt nicht mit Projektdatei überein",
        ));
    }
    // Preserve the reverse mapping even when a pending receipt is replaced.
    private::write_private_atomic(
        &folder.join(format!("{id}.json")),
        &serde_json::to_vec(&(&w.path, before))?,
    )?;
    Ok(Some(id))
}

fn unchanged(root: &Dir, path: &str, expected: &Option<Stamp>) -> io::Result<()> {
    if tree::current(root, path)? != *expected {
        return Err(io::Error::other("Datei inzwischen geändert"));
    }
    Ok(())
}

pub(super) fn publish(
    view: &View,
    mine: &Dir,
    live: &Dir,
    w: &Write,
    cancel: &AtomicBool,
) -> io::Result<()> {
    unchanged(live, &w.path, &w.before)?;
    let original = if view.is_ghost() && w.before.is_some() {
        Some(tree::open(live, &w.path)?)
    } else {
        None
    };
    let previous = original
        .as_ref()
        .map(|f| ghost::snapshot(&w.path, f))
        .transpose()?;
    let mut note = Receipt {
        path: w.path.clone(),
        mine: w.mine.clone(),
        before: w.before.clone(),
        after: w.after.clone(),
        backup: backup(view, live, w)?,
        done: false,
    };
    let journal = journal(view, &w.path);
    private::write_private_atomic(&journal, &serde_json::to_vec(&note)?)?;
    let (parent, name) =
        tree::publishing_parent(live, &w.path, w.after.is_some(), view.is_ghost())?;
    let recheck = || -> io::Result<()> {
        if view.is_ghost() {
            for (dest, expected) in &w.destinations {
                unchanged(live, dest, expected).map_err(|e| {
                    io::Error::other(format!("Umbenennungsziel {dest} nicht mehr bestätigt: {e}"))
                })?;
            }
            ghost::preflight(live, &w.path, w.before.is_some())?;
            if let Some(old) = &previous {
                ghost::check_target(&w.path, &parent, &tree::open(live, &w.path)?, old)?;
            }
        }
        Ok(())
    };
    if let Some(after) = &w.after {
        let temp = format!(".se-stage-{}", new_project_id().map_err(io::Error::other)?);
        let stage = OsStr::new(&temp);
        let mut out = parent.open_file(stage, true, true, false, true)?;
        let result = (|| {
            if let Some(data) = &w.combined {
                out.write_all(data.as_bytes())?;
            } else {
                io::copy(&mut tree::open(mine, &w.path)?, &mut out)?;
            }
            if view.is_ghost() {
                ghost::prepare(&w.path, &out, original.as_ref(), &parent, after.exec)?;
            } else {
                let meta = if w.before.is_some() {
                    tree::open(live, &w.path)?.metadata()?
                } else {
                    out.metadata()?
                };
                platform::set_mode(&out, &meta, after.exec)?;
            }
            out.sync_all()?;
            drop(out);
            if Stamp::read(parent.open_file(stage, false, false, false, false)?)? != *after {
                return Err(io::Error::other("Stufe nach Schreiben verändert"));
            }
            unchanged(mine, &w.path, &w.mine)?;
            unchanged(live, &w.path, &w.before)?;
            cancelled(cancel)?;
            recheck()?;
            drop(original);
            parent.rename(stage, &parent, name, w.before.is_some())
        })();
        if result.is_err() {
            let _ = parent.remove(stage, false);
        }
        result?;
    } else {
        unchanged(mine, &w.path, &w.mine)?;
        unchanged(live, &w.path, &w.before)?;
        cancelled(cancel)?;
        recheck()?;
        drop(original);
        parent.remove(name, false)?;
    }
    platform::flush_parent(&parent)?;
    unchanged(live, &w.path, &w.after)?;
    note.done = true;
    private::write_private_atomic(&journal, &serde_json::to_vec(&note)?)
}
