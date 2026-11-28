//! The journal actions of `se replace`: `--history` lists the runs, newest
//! first, each with the bytes it takes, and the journal's total; `--undo`
//! restores the files of a run that are unchanged since; `--discard`
//! deletes one run with its encrypted originals and names the bytes freed.
//!
//! Text output: one line per run (`id`, state, places and files, pattern and
//! replacement, place, size), the total on standard error. `--json`: one
//! object per run with `bytes`, then `{"summary": true, "runs", "total_bytes"}`;
//! `--discard --json` gives `{"discarded", "bytes"}`.
use super::super::grep::clean;
use super::super::target;
use super::{counted, with_journal, Io, ReplaceArgs};
use crate::agent_proto::ReplaceSkip;
use crate::share::OperationOrigin;
use crate::vfs::{BackendHandle, ReplaceJournal};
use serde_json::json;
use std::io::{self, Write};

pub(super) fn history(args: &ReplaceArgs, io: &mut Io<'_>) -> Result<i32, String> {
    let (runs, total) = with_journal(io, |journal| {
        let runs = journal.history()?;
        Ok((runs, journal.total_bytes()))
    })?;
    for run in &runs {
        let line = if args.json {
            json!({
                "id": run.id,
                "created_ms": run.created_ms,
                "state": run.state.key(),
                "location": run.location,
                "root": run.root,
                "pattern": run.pattern,
                "replacement": run.replacement,
                "mode": run.mode.key(),
                "files_changed": run.files_changed,
                "replacements": run.replacements,
                "bytes": run.bytes,
            })
            .to_string()
        } else {
            format!(
                "{}\t{}\t{} in {}\t„{}“ → „{}“\t{}\t{}",
                run.id,
                run.state.key(),
                counted(run.replacements, "Stelle", "Stellen"),
                counted(run.files_changed, "Datei", "Dateien"),
                clean(&run.pattern),
                clean(&run.replacement),
                run.location,
                ReplaceSkip::size_text(run.bytes)
            )
        };
        let _ = writeln!(io.out, "{line}");
    }
    if args.json {
        let summary = json!({ "summary": true, "runs": runs.len(), "total_bytes": total });
        let _ = writeln!(io.out, "{summary}");
    } else {
        let _ = writeln!(
            io.err,
            "Ersetzungsjournal: {}, {} insgesamt",
            counted(runs.len() as u64, "Lauf", "Läufe"),
            ReplaceSkip::size_text(total)
        );
    }
    Ok(0)
}

pub(super) fn discard(args: &ReplaceArgs, id: &str, io: &mut Io<'_>) -> Result<i32, String> {
    let freed = with_journal(io, |journal: &ReplaceJournal| journal.discard(id))?;
    if args.json {
        let _ = writeln!(io.out, "{}", json!({ "discarded": id, "bytes": freed }));
    }
    let _ = writeln!(
        io.err,
        "Ersetzungslauf {id} gelöscht ({} freigegeben)",
        ReplaceSkip::size_text(freed)
    );
    Ok(0)
}

pub(super) fn undo(args: &ReplaceArgs, id: &str, io: &mut Io<'_>) -> Result<i32, String> {
    // The targets stay open until the undo ends (a mapped share's connection).
    let opened = std::cell::RefCell::new(Vec::new());
    let resolve = |location: &str| -> io::Result<BackendHandle> {
        let target = target::resolve(location, OperationOrigin::User).map_err(io::Error::other)?;
        let backend = target.backend.clone();
        opened.borrow_mut().push(target);
        Ok(backend)
    };
    let undone = with_journal(io, |journal| journal.undo(id, &resolve))?;
    let restored = undone.restored.iter().map(|rel| (rel, None));
    let skipped = undone.skipped.iter().map(|(rel, why)| (rel, Some(why)));
    for (rel, why) in restored.chain(skipped) {
        let _ = match (args.json, why) {
            (true, None) => writeln!(io.out, "{}", json!({ "rel": rel, "restored": true })),
            (true, Some(why)) => writeln!(io.out, "{}", json!({ "rel": rel, "skipped": why })),
            (false, None) => writeln!(io.out, "{}: wiederhergestellt", clean(rel)),
            (false, Some(why)) => writeln!(io.err, "se replace: {}: {why}", clean(rel)),
        };
    }
    let _ = writeln!(
        io.err,
        "Rückgängig {id}: {} wiederhergestellt, {} unverändert gelassen",
        undone.restored.len(),
        undone.skipped.len()
    );
    Ok(if undone.skipped.is_empty() { 0 } else { 1 })
}
