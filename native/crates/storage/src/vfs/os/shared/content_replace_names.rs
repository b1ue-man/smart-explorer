//! The names of a replacement (plan docs/plaene/2026-11-29-namen-sperre-mcp,
//! A „N1“, C3 and D2), after its contents: the tree is read through the
//! backend with the filters of the search (`agent_proto::walk_names`; the
//! same for every backend), each admitted file or folder name gets the
//! search's replacement (`ReplaceProgram::rename`), and the entries are
//! renamed deepest first, so no path of an entry still to come changes.
//! Within one folder the folder is listed afresh, new names that break the
//! target's rules (`NameInvalid`) or that two entries would share
//! (`NameCollision`) are left out, and the renames are ordered so that a
//! name another entry gives up is taken after it is free (a cycle keeps its
//! names: `NameExists`). Each rename is recorded in the journal before it
//! happens and goes through `Backend::rename_no_replace` (never overwrites);
//! afterwards the folder is listed again and every rename must show there
//! (new name present, old one gone), else `VerifyFailed`. A dry run makes
//! the same checks and renames nothing. A cancel ends it between two renames.
use std::collections::{HashMap, HashSet};

use crate::agent_proto::{join_rel, walk_names, NameWalkEvent, ReplaceSkip, SkipReason};

use super::content_read::BackendTree;
use super::content_replace::Run;
use super::content_replace_move::{
    check, child_path, execute, fold, interim, name_issue, split_path, Names, Plan,
};
use super::replace_journal::RenameDraft;
use super::replace_journal_rename::left_at_interim;
use super::{TargetLimits, VfsResult};

/// One rename the walk found.
#[derive(Clone, Debug)]
pub(super) struct Planned {
    /// The folder, relative to the root ("" = the root).
    pub(super) parent: String,
    pub(super) from: String,
    pub(super) to: String,
    pub(super) folder: bool,
    pub(super) replacements: u64,
}

impl Planned {
    fn rels(&self) -> (String, String) {
        (
            join_rel(&self.parent, &self.from),
            join_rel(&self.parent, &self.to),
        )
    }
}

/// Replaces the names below the run's root. `Err` for an unlistable root.
pub(super) fn replace_names(run: &Run<'_>) -> VfsResult<()> {
    let targets = run.request.targets;
    // The search reported its folders and entries already.
    let report_walk = !targets.content;
    let tree = BackendTree {
        backend: run.backend,
        root: run.root,
    };
    let mut planned = Vec::new();
    let stopped = || run.stopped();
    let complete = walk_names(
        &tree,
        &run.request.query,
        &stopped,
        &mut |event| match event {
            NameWalkEvent::Entry {
                parent,
                name,
                folder,
            } => {
                let wanted = if folder {
                    targets.folder_names
                } else {
                    targets.file_names
                };
                if !wanted {
                    return;
                }
                match run.program.rename(&name) {
                    Ok(Some((to, replacements))) if to != name => planned.push(Planned {
                        parent,
                        from: name,
                        to,
                        folder,
                        replacements,
                    }),
                    Ok(_) => {}
                    Err(reason) => run.skip(&join_rel(&parent, &name), reason),
                }
            }
            NameWalkEvent::Skipped { rel, reason } if report_walk => {
                let reason = match reason {
                    SkipReason::UnlistableFolder(cause) => ReplaceSkip::UnlistableFolder(cause),
                    SkipReason::Unreadable(cause) => ReplaceSkip::Unreadable(cause),
                    SkipReason::Binary => ReplaceSkip::Binary,
                };
                run.skip(&rel, reason);
            }
            NameWalkEvent::Skipped { .. } => {}
        },
    )?;
    if !complete {
        return Ok(());
    }
    planned.sort_by(|left, right| {
        depth(&right.parent)
            .cmp(&depth(&left.parent))
            .then_with(|| left.parent.cmp(&right.parent))
            .then_with(|| left.from.cmp(&right.from))
    });
    let limits = super::target_limits(run.backend, run.root);
    let case_sensitive = run.backend.case_sensitive_paths(run.root);
    let mut start = 0;
    while start < planned.len() && !run.stopped() {
        let parent = &planned[start].parent;
        let end = planned[start..]
            .iter()
            .position(|item| &item.parent != parent)
            .map_or(planned.len(), |offset| start + offset);
        rename_in_folder(run, &planned[start..end], (&limits, case_sensitive));
        start = end;
    }
    Ok(())
}

/// Folders below the root a folder `rel` lies in, itself included.
fn depth(rel: &str) -> usize {
    if rel.is_empty() {
        0
    } else {
        rel.split('/').count()
    }
}

/// The renames of one folder (`group`: same `parent`, at least one).
fn rename_in_folder(
    run: &Run<'_>,
    group: &[Planned],
    (limits, case_sensitive): (&TargetLimits, bool),
) {
    let Some(first) = group.first() else {
        return;
    };
    let parent = run.path(&first.parent);
    let mut names = match Names::list(run.backend, &parent) {
        Ok(names) => names,
        Err(error) => {
            for item in group {
                let reason = ReplaceSkip::UnlistableFolder(error.to_string());
                run.skip(&item.rels().0, reason);
            }
            return;
        }
    };
    let key = |name: &str| {
        if case_sensitive {
            name.to_string()
        } else {
            fold(name)
        }
    };
    let mut valid = Vec::new();
    for item in group {
        match name_issue(limits, &item.to) {
            Some(cause) => run.skip(&item.rels().0, ReplaceSkip::NameInvalid(cause)),
            None => valid.push(item),
        }
    }
    let mut wanted: HashMap<String, usize> = HashMap::new();
    for item in &valid {
        *wanted.entry(key(&item.to)).or_default() += 1;
    }
    let (shared, single): (Vec<&Planned>, Vec<&Planned>) = valid
        .into_iter()
        .partition(|item| wanted.get(&key(&item.to)).copied().unwrap_or(0) > 1);
    for item in shared {
        run.skip(&item.rels().0, ReplaceSkip::NameCollision);
    }
    let (ordered, cyclic) = order(single, &key);
    for item in cyclic {
        run.skip(&item.rels().0, ReplaceSkip::NameExists);
    }
    let mut done = Vec::new();
    for item in ordered {
        if run.stopped() {
            break;
        }
        match rename_one(run, &parent, item, &mut names, case_sensitive) {
            Ok(()) if run.request.dry_run => {
                run.renamed(item.rels(), item.folder, item.replacements)
            }
            Ok(()) => done.push(item),
            Err(reason) => run.skip(&item.rels().0, reason),
        }
    }
    if done.is_empty() {
        return;
    }
    let ns_dir = super::content_replace_write::namespace_dir(run.backend, &parent);
    let confirmed = super::confirm_namespace(run.backend, &ns_dir).is_ok();
    // Read back: the folder lists every new name and none of the old ones,
    // except an old name that a later step in the same chain took over.
    let reclaimed: HashSet<&str> = done.iter().map(|item| item.to.as_str()).collect();
    let listed = Names::list(run.backend, &parent);
    for item in done {
        let shown = confirmed
            && listed.as_ref().is_ok_and(|names| {
                names.contains(&item.to)
                    && (reclaimed.contains(item.from.as_str()) || !names.contains(&item.from))
            });
        if shown {
            run.renamed(item.rels(), item.folder, item.replacements);
        } else {
            run.skip(&item.rels().0, ReplaceSkip::VerifyFailed);
        }
    }
}

/// The renames of one folder in an order in which every new name is free
/// when its turn comes (a name another entry gives up comes after it); the
/// second list holds the entries of cycles, which keep their names.
pub(super) fn order<'p>(
    moves: Vec<&'p Planned>,
    key: &dyn Fn(&str) -> String,
) -> (Vec<&'p Planned>, Vec<&'p Planned>) {
    let mut holders: HashMap<String, usize> = HashMap::new();
    for item in &moves {
        *holders.entry(key(&item.from)).or_default() += 1;
    }
    let mut ordered = Vec::new();
    let mut pending = moves;
    loop {
        let before = pending.len();
        let mut waiting = Vec::new();
        for item in pending {
            let target = key(&item.to);
            let source = key(&item.from);
            let own = usize::from(source == target);
            if holders.get(&target).copied().unwrap_or(0) > own {
                waiting.push(item);
                continue;
            }
            if let Some(count) = holders.get_mut(&source) {
                *count = count.saturating_sub(1);
            }
            ordered.push(item);
        }
        pending = waiting;
        if pending.is_empty() || pending.len() == before {
            break;
        }
    }
    (ordered, pending)
}

/// Checks and (unless a dry run) renames one entry of the folder `parent`
/// (backend path) whose names are `names`; recorded in the journal first.
fn rename_one(
    run: &Run<'_>,
    parent: &str,
    item: &Planned,
    names: &mut Names,
    case_sensitive: bool,
) -> Result<(), ReplaceSkip> {
    let plan = check(
        run.backend,
        parent,
        (&item.from, &item.to),
        names,
        case_sensitive,
    )?;
    if run.request.dry_run {
        names.moved(&item.from, &item.to);
        return Ok(());
    }
    let from_path = child_path(parent, &item.from);
    let to_path = child_path(parent, &item.to);
    let via = match plan {
        Plan::Direct => None,
        Plan::ViaInterim => Some(interim(run.backend, &from_path)?),
    };
    let writer = run.writer().map_err(ReplaceSkip::BackupFailed)?;
    let (rel_before, rel_after) = item.rels();
    let entry = writer.rename_pending(RenameDraft {
        rels: (&rel_before, &rel_after),
        paths: (&from_path, &to_path),
        folder: item.folder,
        replacements: item.replacements,
        via: via.as_deref(),
    })?;
    match execute(run.backend, (&from_path, &to_path), via.as_deref()) {
        Ok(()) => {
            writer.rename_applied(entry);
            names.moved(&item.from, &item.to);
            Ok(())
        }
        Err(reason) => {
            match via.as_deref() {
                Some(via) if left_at_interim(run.backend, Some(via)) => {
                    writer.rename_keep(entry);
                    names.moved(&item.from, split_path(via).1);
                }
                _ => writer.rename_abandon(entry),
            }
            Err(reason)
        }
    }
}

#[cfg(test)]
#[path = "content_replace_names_tests.rs"]
mod tests;
