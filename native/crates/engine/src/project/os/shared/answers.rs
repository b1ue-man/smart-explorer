//! What the hub publishes for the members (plan C1, C5 „Antwortdatei des
//! Hauptgeräts“, B4-08, C9): `state/hub/<X>.json` per member (`answer`,
//! `result`, `conflicts`, last executed request), `heartbeat.json` and
//! `project.json`. The reply file has several writers on the hub (tick,
//! run thread, `run_project_job` of every runner, `submit`); every change
//! is a read-modify-write of the hub's own copy in its work file under the
//! store lock with a new sequence number, so no writer loses another's
//! part. Members read the reply through the hub's Share location
//! ([`read_reply`]) and take it over ([`apply_reply`]).
use super::shared_files::{self, Checked};
use super::signed_io::ProjectKeys;
use super::store::ProjectStore;
use crate::project::core::files::{FileKind, HeartbeatFile, HubReplyFile, RequestResult};
use crate::project::core::types::ProjectShared;
use crate::project::core::work::{self, WorkFile};
use crate::vfs::Backend;

/// Where the hub publishes: its own project folder.
pub struct HubPlace<'a> {
    pub backend: &'a dyn Backend,
    /// The hub's own project folder.
    pub root: &'a str,
    pub project_id: &'a str,
}

/// Hub, while the caller holds the store lock: changes what it tells
/// `member_id` and publishes the signed reply. The work file with the new
/// sequence number is saved first.
pub fn update_reply_locked(
    store: &ProjectStore,
    place: &HubPlace,
    keys: &dyn ProjectKeys,
    member_id: &str,
    now_ms: i64,
    change: impl FnOnce(&mut HubReplyFile),
) -> Result<HubReplyFile, String> {
    let mut work = store.work_file(place.project_id)?;
    let reply = work.replies.entry(member_id.to_owned()).or_default();
    change(reply);
    let reply = reply.clone();
    let seq = work.next_seq(now_ms);
    store.set_work_file_locked(place.project_id, &work)?;
    shared_files::publish(
        place.backend,
        &shared_files::reply_path(place.root, member_id),
        keys,
        place.project_id,
        FileKind::HubReply,
        member_id,
        seq,
        now_ms,
        &reply,
    )?;
    Ok(reply)
}

/// [`update_reply_locked`] under the store lock.
pub fn update_reply(
    store: &ProjectStore,
    place: &HubPlace,
    keys: &dyn ProjectKeys,
    member_id: &str,
    now_ms: i64,
    change: impl FnOnce(&mut HubReplyFile),
) -> Result<HubReplyFile, String> {
    let _guard = store.lock()?;
    update_reply_locked(store, place, keys, member_id, now_ms, change)
}

/// Hub: publishes `heartbeat.json` (C9, every 60 s).
pub fn publish_heartbeat(
    store: &ProjectStore,
    place: &HubPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    heartbeat: &HeartbeatFile,
) -> Result<(), String> {
    publish_for_everyone(
        store,
        place,
        keys,
        now_ms,
        FileKind::Heartbeat,
        &shared_files::heartbeat_path(place.root),
        heartbeat,
    )
}

/// Hub: publishes the signed `project.json` (C1; changed only on the hub).
pub fn publish_project(
    store: &ProjectStore,
    place: &HubPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    shared: &ProjectShared,
) -> Result<(), String> {
    if shared.id != place.project_id {
        return Err("project.json gehört zu einem anderen Projekt".into());
    }
    publish_for_everyone(
        store,
        place,
        keys,
        now_ms,
        FileKind::Project,
        &shared_files::shared_path(place.root),
        shared,
    )
}

fn publish_for_everyone<T: serde::Serialize>(
    store: &ProjectStore,
    place: &HubPlace,
    keys: &dyn ProjectKeys,
    now_ms: i64,
    kind: FileKind,
    path: &str,
    payload: &T,
) -> Result<(), String> {
    let _guard = store.lock()?;
    let seq = store.update_work_locked(place.project_id, |work| Ok(work.next_seq(now_ms)))?;
    shared_files::publish(
        place.backend,
        path,
        keys,
        place.project_id,
        kind,
        crate::project::core::files::EVERYONE,
        seq,
        now_ms,
        payload,
    )
}

/// Member: the hub's reply to this device in the hub's folder `hub_root`
/// (read through the hub's Share location), checked against `work`.
pub fn read_reply(
    backend: &dyn Backend,
    hub_root: &str,
    keys: &dyn ProjectKeys,
    project_id: &str,
    hub_id: &str,
    work: &WorkFile,
) -> Checked<HubReplyFile> {
    shared_files::read_checked(
        backend,
        &shared_files::reply_path(hub_root, keys.own_id()),
        keys,
        project_id,
        FileKind::HubReply,
        hub_id,
        work,
    )
}

/// What a member took over from a reply.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Requests went out of the member's list: its state file is
    /// rewritten.
    pub acknowledged: bool,
    /// A result not seen before.
    pub result: Option<RequestResult>,
}

/// Member, under the store lock: takes over a new reply with sequence
/// number `seq` from `hub_id` (C5): the hub's answer, a result not seen
/// before, and drops the requests up to the last one the hub executed. The
/// state change that follows (`Submitted` → `Idle`/`Conflicts`) is the
/// caller's.
pub fn apply_reply(work: &mut WorkFile, hub_id: &str, seq: i64, reply: &HubReplyFile) -> Applied {
    work.mark_processed(hub_id, FileKind::HubReply.name(), seq);
    work.hub_answer = reply.answer.clone();
    let result = reply.result.clone().filter(|result| {
        !work
            .results
            .iter()
            .any(|seen| seen.request_id == result.request_id && seen.at_ms == result.at_ms)
    });
    if let Some(result) = &result {
        work.push_result(result.clone());
    }
    let acknowledged = work::acknowledge(&mut work.requests, &reply.last_request_id);
    Applied {
        acknowledged,
        result,
    }
}

#[cfg(test)]
#[path = "answers_tests.rs"]
mod tests;
