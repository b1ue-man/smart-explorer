//! Project Sync (plan `docs/plaene/2026-12-08-project-sync`, C4
//! „Nebenläufigkeit im Share-Host“): `TargetPolicy::write` returns, for a
//! write into a project's folder, the holder of the project's host lock;
//! `GuardedBackend` keeps it until the operation ends or its writer closes.
//! This module only names and keeps the value; taking and releasing the
//! lock is `crate::project::host_gate`.
use std::io;

/// The holder of one checked write; `None` outside every project and for
/// every export that is not a local folder.
pub(crate) type Hold = Option<crate::project::host_gate::HostWriteHold>;

/// The physical identity of an existing folder (volume and file ID) as the
/// share host reads it; the host gate compares folders by it (B7-03).
pub(crate) use super::fs_host_policy::directory_key;

/// The holders of several checked writes (the entries of a batch), joined
/// into one that keeps one lock per touched project for all of them
/// (R1-B-07); the first refusal ends the check and releases the holders
/// taken before it.
pub(super) fn all_held(checks: impl IntoIterator<Item = io::Result<Hold>>) -> io::Result<Hold> {
    let mut all: Hold = None;
    for check in checks {
        let Some(hold) = check? else {
            continue;
        };
        match &mut all {
            Some(held) => held.absorb(hold),
            None => all = Some(hold),
        }
    }
    Ok(all)
}
