//! The project tick of the background service (plan C9): short steps
//! without sync runs and without waiting for pair locks. On the hub it
//! reads the members' states (marks, answers, requests for the run thread,
//! `left`), renews lock IDs and the heartbeat; on a member it takes over
//! the hub's reply, the shared definition, repeats the share check (C8)
//! and watches the hub's heartbeat.
use std::sync::atomic::AtomicBool;

use super::answers::{self, HubPlace};
use super::cache;
use super::env::{now_ms, own_backend, Env};
use super::freeze;
use super::jobs;
use super::member_open;
use super::member_reply;
use super::member_state::{self, OwnPlace, READ_LIMIT};
use super::pair_gate::{self, Reader};
use super::share_check;
use super::shared_files::{self, Checked};
use crate::project::core::files::{
    FileKind, HeartbeatFile, HubAnswer, Request, RequestKind, RequestResult,
};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{self, MemberSeen, WorkState};

/// A hub's heartbeat unchanged this long means its service is silent (C9).
pub const SILENT_HUB_MS: i64 = 3 * 60 * 1000;

/// Requests of one member for the run thread (C9 „Lauf-Faden“).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedRequests {
    pub project_id: String,
    pub device_id: String,
    pub requests: Vec<Request>,
}

/// What one tick asks of the service.
#[derive(Clone, Debug, Default)]
pub struct TickOutcome {
    pub queued: Vec<QueuedRequests>,
    /// Problems worth one log line (not per attempt).
    pub notes: Vec<String>,
}

/// One pass over every project of this device. `slow` adds the 60 s
/// steps (heartbeat, lock IDs of every member read, shared definition,
/// share check, cache);
/// `paused` is the service's pause state for the heartbeat.
pub fn background_tick(env: &Env, slow: bool, paused: bool) -> TickOutcome {
    let mut outcome = TickOutcome::default();
    let load = match env.store.load() {
        Ok(load) => load,
        Err(error) => {
            outcome.notes.push(format!("Projektliste: {error}"));
            return outcome;
        }
    };
    for record in &load.projects {
        let result = if record.is_hub() {
            hub_tick(env, record, slow, paused, &mut outcome)
        } else {
            member_tick(env, record, slow, &mut outcome)
        };
        if let Err(error) = result {
            outcome
                .notes
                .push(format!("Projekt {}: {error}", record.name));
        }
    }
    if slow {
        cache::sweep_all(&cache::cache_root());
        super::calls::sweep_calls(&env.store);
    }
    outcome
}

fn hub_tick(
    env: &Env,
    record: &ProjectRecord,
    slow: bool,
    paused: bool,
    outcome: &mut TickOutcome,
) -> Result<(), String> {
    let setups = jobs::wanted(record, crate::masks::host_setting_tails())?;
    let label = record
        .shared
        .as_ref()
        .map(|shared| shared.hub_label.clone())
        .unwrap_or_else(|| env.device_label.clone());
    if slow {
        // A failure here ends only this step (Tor 2 R23-N-02).
        let cleared = env.store.lock().and_then(|_guard| {
            freeze::clear_stale_hub_marks_locked(&env.store.work_file(&record.id)?)
        });
        if let Err(error) = cleared {
            outcome
                .notes
                .push(format!("Projekt {}: {error}", record.name));
        }
    }
    if slow {
        let work = env.store.work_file(&record.id)?;
        let backend = own_backend(record);
        let place = HubPlace {
            backend: &*backend,
            root: &record.root,
            project_id: &record.id,
        };
        let beat = HeartbeatFile {
            paused,
            hub_goal: work.state.goal().unwrap_or_default().to_owned(),
        };
        answers::publish_heartbeat(&env.store, &place, &*env.keys, now_ms(), &beat)?;
        if !std::path::Path::new(&shared_files::shared_path(&record.root)).exists() {
            if let Some(shared) = &record.shared {
                answers::publish_project(&env.store, &place, &*env.keys, now_ms(), shared)?;
            }
        }
    }
    let active = env.store.work_file(&record.id)?.state.is_active();
    let never = AtomicBool::new(false);
    for member in &record.members {
        let read =
            match pair_gate::read_member(env, record, &setups, &member.device_id, Reader::Tick) {
                Ok(read) => read,
                Err(_) => continue,
            };
        if read.seen.left {
            if let Err(error) = super::members::remove_member(env, &record.id, &member.device_id) {
                outcome
                    .notes
                    .push(format!("{} verlassen: {error}", member.label));
            }
            continue;
        }
        if slow || active || read.seen.frozen {
            if let Err(error) = relocate_member(env, record, &setups, &read.seen, &label) {
                outcome.notes.push(format!(
                    "Projekt {}: {}: {error}",
                    record.name, member.label
                ));
            }
        }
        if read.seen.frozen {
            confirm_member(env, record, &setups, &read.seen, &never)?;
        }
        let work = env.store.work_file(&record.id)?;
        let last = work
            .replies
            .get(&member.device_id)
            .map(|reply| reply.last_request_id.clone())
            .unwrap_or_default();
        let open = work::open_requests(&read.requests, &last);
        if !open.is_empty() {
            outcome.queued.push(QueuedRequests {
                project_id: record.id.clone(),
                device_id: member.device_id.clone(),
                requests: open.to_vec(),
            });
        }
    }
    // The hub's own pending pairs, also those a changed lock ID set back
    // above: confirmed without waiting (C9).
    let work = env.store.work_file(&record.id)?;
    if let Some(seq) = work.state.order_seq().filter(|_| work.state.is_active()) {
        if freeze::needs_confirm(&work, seq) {
            super::work::confirm(&env.store, &record.id)?;
        }
    }
    Ok(())
}

/// C4 „Kennung der Marke“: the current lock IDs of the pairs of the member
/// `seen`, which this pass has just read validly. While the hub's order
/// runs a pair whose ID changed gets its mark `hub` under the new ID within
/// one pass (Tor 2 R22-B-01); the tick resolves only the pairs of a member
/// it reached, so an unreachable member costs no resolution (R23-B-01). The
/// work file is written only when an ID changed; a frozen member's marks
/// `member-<X>` follow to the new IDs in the same pass, before its
/// confirmation (C4 Schritt 3, Tor 2 R24-N-01). `label` is the hub's.
fn relocate_member(
    env: &Env,
    record: &ProjectRecord,
    setups: &[jobs::WantedSetup],
    seen: &MemberSeen,
    label: &str,
) -> Result<(), String> {
    let device_id = seen.device_id.as_str();
    let own: Vec<jobs::WantedSetup> = setups
        .iter()
        .filter(|setup| setup.device_id == device_id)
        .cloned()
        .collect();
    let (fresh, _) = freeze::current_lock_ids(&own);
    if !freeze::relocation_due(&env.store.work_file(&record.id)?, &fresh) {
        return Ok(());
    }
    let _guard = env.store.lock()?;
    let mut work = env.store.work_file(&record.id)?;
    let info = match &work.state {
        WorkState::Active { goal, since_ms, .. } => {
            Some(freeze::info(record, label, goal, *since_ms))
        }
        _ => None,
    };
    freeze::relocate_locked(&mut work, &fresh, info.as_ref())?;
    env.store.set_work_file_locked(&record.id, &work)?;
    if !seen.frozen {
        return Ok(());
    }
    let member = record
        .shared
        .as_ref()
        .map(|shared| shared.label_of(device_id))
        .unwrap_or_else(|| device_id.to_owned());
    let frozen = freeze::info(record, &member, &seen.goal, now_ms());
    freeze::align_member_marks(setups, &work.lock_ids, device_id, Some(&frozen))
}

/// A frozen member: answers `confirmed` once every pair lock of the member
/// is free right now (no wait, C9), else `pending`.
fn confirm_member(
    env: &Env,
    record: &ProjectRecord,
    setups: &[jobs::WantedSetup],
    seen: &MemberSeen,
    _cancel: &AtomicBool,
) -> Result<(), String> {
    let work = env.store.work_file(&record.id)?;
    let current = work
        .replies
        .get(&seen.device_id)
        .and_then(|reply| reply.answer.as_ref());
    if current.is_some_and(|answer| answer.order_seq == seen.order_seq && answer.confirmed) {
        return Ok(());
    }
    let mut cause = String::new();
    for id in freeze::member_lock_ids(setups, &work.lock_ids, &seen.device_id) {
        match crate::bisync::PairLock::try_acquire_ignoring_freeze(id) {
            Ok(probe) => probe.release(),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                cause = freeze::LOCK_HELD.into();
                break;
            }
            Err(error) => {
                cause = error.to_string();
                break;
            }
        }
    }
    let answer = HubAnswer {
        order_seq: seen.order_seq,
        confirmed: cause.is_empty(),
        cause,
    };
    if current == Some(&answer) {
        return Ok(());
    }
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    answers::update_reply(
        &env.store,
        &place,
        &*env.keys,
        &seen.device_id,
        now_ms(),
        |reply| {
            reply.answer = Some(answer);
        },
    )?;
    Ok(())
}

/// Hub, run thread: the first open request of `queued` cannot run now
/// because of `reason` (Android: [`jobs::STORAGE_MISSING`]). Like a paused
/// service (`requests::execute`) the member gets the result `waiting` with
/// the reason, and the request stays open (Tor 2 R22-N-04). Under the store
/// lock it answers only a request still open and writes nothing when the
/// same answer stands already (R23-N-01).
pub fn answer_waiting(
    env: &Env,
    record: &ProjectRecord,
    queued: &QueuedRequests,
    reason: &str,
) -> Result<(), String> {
    let work = env.store.work_file(&record.id)?;
    let last = work
        .replies
        .get(&queued.device_id)
        .map(|reply| reply.last_request_id.clone())
        .unwrap_or_default();
    let Some(request) = work::open_requests(&queued.requests, &last).first() else {
        return Ok(());
    };
    let (kind, waits) = match request.kind {
        RequestKind::Submit => ("submit", "Abgabe"),
        RequestKind::Resolve { .. } => ("resolve", "Lösung"),
    };
    let text = format!("{waits} wartet – Hauptgerät: {reason}");
    let id = request.id.clone();
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    let _guard = env.store.lock()?;
    let work = env.store.work_file(&record.id)?;
    let reply = work.replies.get(&queued.device_id);
    let last = reply
        .map(|reply| reply.last_request_id.as_str())
        .unwrap_or("");
    let open = work::open_requests(&queued.requests, last).first();
    let already = reply
        .and_then(|reply| reply.result.as_ref())
        .is_some_and(|r| r.request_id == id && r.waiting && r.text == text);
    if open.is_none_or(|request| request.id != id) || already {
        return Ok(());
    }
    answers::update_reply_locked(
        &env.store,
        &place,
        &*env.keys,
        &queued.device_id,
        now_ms(),
        |reply| {
            reply.result = Some(RequestResult {
                request_id: id,
                kind: kind.into(),
                ok: false,
                text,
                at_ms: now_ms(),
                waiting: true,
            });
        },
    )?;
    Ok(())
}

fn member_tick(
    env: &Env,
    record: &ProjectRecord,
    slow: bool,
    outcome: &mut TickOutcome,
) -> Result<(), String> {
    if slow {
        if let super::members::Adopted::Dissolved = super::members::adopt_shared(env, record)? {
            return Ok(());
        }
        // C9: the share check C8 again, one log line per changed result.
        let check = share_check::check_member(&record.root, &record.hub_device_id);
        if let Some(note) = share_check::tick_note(&record.id, &record.name, check) {
            outcome.notes.push(note);
        }
    }
    let _ = member_reply::poll_within(env, record, READ_LIMIT)?;
    ensure_own_state(env, record)?;
    if slow {
        watch_heartbeat(env, record)?;
    }
    Ok(())
}

/// The member writes its state file again when it is missing or invalid
/// (C4 B6-04 Nr. 3), so a deleted file never holds its pairs for good.
pub fn ensure_own_state(env: &Env, record: &ProjectRecord) -> Result<bool, String> {
    let backend = own_backend(record);
    let path = shared_files::state_path(&record.root, env.own_id());
    let valid = match shared_files::read_signed(&*backend, &path) {
        // Its own file: written by this device for the hub.
        Ok(Some(file)) => {
            file.check_place(
                &record.id,
                FileKind::MemberState,
                env.own_id(),
                &record.hub_device_id,
            )
            .is_ok()
                && file.signing_bytes().is_ok_and(|bytes| {
                    crate::share::verify_iroh_signature(
                        env.keys.own_public_key(),
                        &bytes,
                        &file.signature,
                    )
                })
        }
        _ => false,
    };
    if valid {
        return Ok(false);
    }
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    member_state::publish_own(&env.store, &place, &*env.keys, now_ms(), false, |_| Ok(()))?;
    Ok(true)
}

/// C9 (B5-04): the member notes since when it sees the same heartbeat,
/// with its own clock only.
fn watch_heartbeat(env: &Env, record: &ProjectRecord) -> Result<(), String> {
    let Some(location) = record.hub_location() else {
        return Ok(());
    };
    // Open and read within READ_LIMIT each (C9 „nur kurze Schritte“).
    let Ok((backend, root)) = member_open::open_within(&record.hub_device_id, location, READ_LIMIT)
    else {
        return Ok(());
    };
    let Ok(read) =
        shared_files::read_in_time(backend, &shared_files::heartbeat_path(&root), READ_LIMIT)
    else {
        return Ok(());
    };
    let work = env.store.work_file(&record.id)?;
    let seq = match shared_files::checked::<HeartbeatFile>(
        &*env.keys,
        read,
        &record.id,
        FileKind::Heartbeat,
        &record.hub_device_id,
        &work,
    ) {
        Checked::New { seq, .. } | Checked::Unchanged { seq, .. } => seq,
        _ => return Ok(()),
    };
    env.store.update_work(&record.id, |work| {
        if work.hub_beat_seq != seq {
            work.mark_processed(&record.hub_device_id, FileKind::Heartbeat.name(), seq);
            work.hub_beat_seq = seq;
            work.hub_beat_since_ms = now_ms();
        }
        Ok(())
    })
}

#[cfg(test)]
#[path = "tick_tests.rs"]
mod tick_tests;

#[cfg(test)]
#[path = "tick_member_tests.rs"]
mod tick_member_tests;
