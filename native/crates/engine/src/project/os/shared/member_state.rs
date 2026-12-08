//! A member's state file `.se-project/state/<X>.json` (plan C1 „Beitritt“,
//! C4 „Lauf eines Mitgliedspaars“, C5 „Anfragen in der Zustandsdatei von
//! X“).
//!
//! - Member X writes it into its own folder, signed for the hub, with a new
//!   sequence number under the store lock: whether an order runs (`frozen`,
//!   order sequence number, goal), every request the hub has not
//!   acknowledged yet, and `left` after `leave`. `join` writes `member.json`
//!   and then a fresh state file with a greater sequence number, which
//!   replaces a `left: true` from an earlier `leave`.
//! - The hub reads it directly through the member's Share location with a
//!   time limit of 3 s ([`read_fresh`]) and records what it validly read
//!   under its store lock ([`record_seen`]); a missing or invalid file
//!   leaves the last valid state in force.
use std::cmp::Ordering;
use std::time::Duration;

use super::shared_files::{self, Checked};
use super::signed_io::ProjectKeys;
use super::store::ProjectStore;
use crate::project::core::files::{FileKind, MemberFile, MemberStateFile, Request, RequestKind};
use crate::project::core::work::{MemberSeen, WorkFile};
use crate::vfs::{Backend, BackendHandle};

/// Time limit of one read of a member's state (C4, B2-13).
pub const READ_LIMIT: Duration = Duration::from_secs(3);

/// The state file a member publishes from its work file.
pub fn own_state(work: &WorkFile, left: bool) -> MemberStateFile {
    MemberStateFile {
        frozen: work.state.is_frozen(),
        order_seq: work.state.order_seq().unwrap_or(0),
        goal: work.state.goal().unwrap_or_default().to_owned(),
        requests: work.requests.clone(),
        left,
    }
}

/// Where a member publishes: its own folder and the hub it addresses.
pub struct OwnPlace<'a> {
    pub backend: &'a dyn Backend,
    /// The member's own project folder.
    pub root: &'a str,
    pub project_id: &'a str,
    pub hub_id: &'a str,
}

/// Member: changes the work file with `change`, then writes the state file
/// with a new sequence number, while the caller holds the store lock. The
/// work file with the sequence number is saved before the state file is
/// written, so a sequence number is never issued twice.
pub fn publish_own_locked<T>(
    store: &ProjectStore,
    place: &OwnPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    left: bool,
    change: impl FnOnce(&mut WorkFile) -> Result<T, String>,
) -> Result<T, String> {
    let mut work = store.work_file(place.project_id)?;
    let result = change(&mut work)?;
    let seq = work.next_seq(now_ms);
    let state = own_state(&work, left);
    store.set_work_file_locked(place.project_id, &work)?;
    shared_files::publish(
        place.backend,
        &shared_files::state_path(place.root, keys.own_id()),
        keys,
        place.project_id,
        FileKind::MemberState,
        place.hub_id,
        seq,
        now_ms,
        &state,
    )?;
    Ok(result)
}

/// [`publish_own_locked`] under the store lock.
pub fn publish_own<T>(
    store: &ProjectStore,
    place: &OwnPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    left: bool,
    change: impl FnOnce(&mut WorkFile) -> Result<T, String>,
) -> Result<T, String> {
    let _guard = store.lock()?;
    publish_own_locked(store, place, keys, now_ms, left, change)
}

/// A new request ID (16 random hex digits).
pub fn new_request_id() -> Result<String, String> {
    let mut bytes = [0u8; 8];
    getrandom::getrandom(&mut bytes).map_err(|error| format!("Zufallszahl: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Member: adds a request to its state file and returns its ID; earlier
/// open requests stay (C5).
pub fn add_request(
    store: &ProjectStore,
    place: &OwnPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    kind: RequestKind,
) -> Result<String, String> {
    let id = new_request_id()?;
    let request = Request {
        id: id.clone(),
        kind,
    };
    publish_own(store, place, keys, now_ms, false, move |work| {
        work.requests.push(request);
        Ok(())
    })?;
    Ok(id)
}

/// Member X on `join` (C1 „Beitritt“ Schritt 1): writes the signed
/// `member.json` into its own folder, then a fresh state file (`frozen:
/// false`, no requests, no `left`) with a greater sequence number. Returns
/// the sequence number of `member.json`.
pub fn write_join_files(
    store: &ProjectStore,
    place: &OwnPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    member: &MemberFile,
) -> Result<i64, String> {
    let _guard = store.lock()?;
    let mut work = store.work_file(place.project_id)?;
    let member_seq = work.next_seq(now_ms);
    store.set_work_file_locked(place.project_id, &work)?;
    shared_files::publish(
        place.backend,
        &shared_files::member_path(place.root),
        keys,
        place.project_id,
        FileKind::Member,
        place.hub_id,
        member_seq,
        now_ms,
        member,
    )?;
    publish_own_locked(store, place, keys, now_ms, false, |work| {
        work.requests.clear();
        Ok(())
    })?;
    Ok(member_seq)
}

/// What the hub read of a member's state in one attempt (C4 „Lauf eines
/// Mitgliedspaars“ Schritt 1 und 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fresh {
    /// A valid file: new (`new`) or the last processed one again.
    Valid {
        seq: i64,
        state: MemberStateFile,
        new: bool,
    },
    /// No file; `ever_valid` says whether one was ever read validly.
    Missing { ever_valid: bool },
    /// Not validly read: time limit, transfer error, signature, smaller
    /// sequence number, unreadable content.
    Unreadable(String),
}

/// Hub: reads the state file of `member_id` in its folder `member_root`
/// through `backend` (its Share location) within [`READ_LIMIT`], checked
/// against what `work` processed so far.
pub fn read_fresh(
    backend: BackendHandle,
    member_root: &str,
    keys: &dyn ProjectKeys,
    project_id: &str,
    member_id: &str,
    work: &WorkFile,
    wait: Duration,
) -> Fresh {
    let path = shared_files::state_path(member_root, member_id);
    let file = match shared_files::read_signed_within(backend, &path, wait) {
        Ok(file) => file,
        Err(reason) => return Fresh::Unreadable(reason),
    };
    let ever_valid = work
        .members
        .iter()
        .any(|seen| seen.device_id == member_id && seen.ever_valid);
    match shared_files::check::<MemberStateFile>(
        keys,
        file,
        project_id,
        FileKind::MemberState,
        member_id,
        work,
    ) {
        Checked::Missing => Fresh::Missing { ever_valid },
        Checked::New { seq, value } => Fresh::Valid {
            seq,
            state: value,
            new: true,
        },
        Checked::Unchanged { seq, value } => Fresh::Valid {
            seq,
            state: value,
            new: false,
        },
        Checked::Refused(reason) => Fresh::Unreadable(reason),
    }
}

/// Hub, under the store lock: records a valid read of `member_id` when its
/// sequence number is still greater than the stored one (C4 „Reihenfolge“:
/// compared again under the lock) and returns the member's last valid
/// state. A number not greater changes nothing and is no refusal: the file
/// was valid when read ([`read_fresh`] refuses one smaller than what was
/// processed then), so the same or a smaller number under the lock means
/// another reader (tick or run thread) processed it or a newer one
/// meanwhile (Tor 2 R2-N-04). A missing or unreadable file leaves the
/// last valid state.
pub fn record_seen(work: &mut WorkFile, member_id: &str, fresh: &Fresh, place: &str) -> MemberSeen {
    let kind = FileKind::MemberState.name();
    match fresh {
        Fresh::Valid { seq, state, .. } => {
            if work.seq_order(member_id, kind, *seq) == Ordering::Greater {
                work.mark_processed(member_id, kind, *seq);
                let seen = work.member_seen_mut(member_id);
                seen.seq = *seq;
                seen.frozen = state.frozen;
                seen.order_seq = state.order_seq;
                seen.goal = state.goal.clone();
                seen.left = state.left;
                seen.ever_valid = true;
            }
        }
        Fresh::Unreadable(reason) => {
            work.push_refused(format!("ungültige Projektdatei {place}: {reason}"));
        }
        Fresh::Missing { .. } => {}
    }
    work.member_seen_mut(member_id).clone()
}

/// Hub on `add_member` (C1, C5, B6-04 Nr. 2): the last processed sequence
/// numbers of the member's files become the one of the `member.json` just
/// checked; the member's earlier state is forgotten.
pub fn adopt_member(work: &mut WorkFile, member_id: &str, member_seq: i64) {
    work.mark_processed(member_id, FileKind::Member.name(), member_seq);
    work.mark_processed(member_id, FileKind::MemberState.name(), member_seq);
    let seen = work.member_seen_mut(member_id);
    *seen = MemberSeen {
        device_id: member_id.to_owned(),
        seq: member_seq,
        ..MemberSeen::default()
    };
}

#[cfg(test)]
#[path = "member_state_tests.rs"]
mod tests;
