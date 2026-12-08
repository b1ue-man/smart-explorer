//! A member takes over the hub's reply (plan C5 „Mitglied X“, „Konflikte
//! aus Hintergrundläufen“, C9 member tick): the answer to its order, the
//! results of its requests, the open conflicts of its pairs; acknowledged
//! requests leave its state file. The read goes over Share without the
//! store lock; the take-over runs under it.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::answers::{self, Applied};
use super::env::{now_ms, open_location, own_backend, Env};
use super::member_open;
use super::member_state::{self, OwnPlace};
use super::shared_files::{self, Checked};
use crate::project::core::files::{FileKind, HubReplyFile, RequestResult};
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{WorkFile, WorkState};

/// What one look at the hub's reply brought.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Polled {
    /// No reply file yet.
    #[default]
    Missing,
    /// The same reply as last time.
    Unchanged,
    /// A new reply, taken over.
    New(Applied),
    /// Not read or refused, with the reason.
    Unreadable(String),
}

/// Member: reads the hub's reply once and takes a new one over. Open and
/// read wait as long as the connection does (`project status`).
pub fn poll(env: &Env, record: &ProjectRecord) -> Result<Polled, String> {
    poll_in(env, record, None)
}

/// [`poll`] for the tick: the open of the hub's location and the read wait
/// at most `wait` each (C9 „nur kurze Schritte“), so an unreachable hub
/// never holds the member's tick for the 45 s of a connection attempt.
pub fn poll_within(env: &Env, record: &ProjectRecord, wait: Duration) -> Result<Polled, String> {
    poll_in(env, record, Some(wait))
}

fn poll_in(env: &Env, record: &ProjectRecord, wait: Option<Duration>) -> Result<Polled, String> {
    let location = record
        .hub_location()
        .ok_or_else(|| "Ort des Hauptgeräts fehlt – `project join` erneut".to_string())?;
    let opened = match wait {
        Some(wait) => member_open::open_within(&record.hub_device_id, location, wait),
        None => open_location(location),
    };
    let (backend, hub_root) = match opened {
        Ok(opened) => opened,
        Err(error) => return Ok(Polled::Unreadable(error)),
    };
    let work = env.store.work_file(&record.id)?;
    let path = shared_files::reply_path(&hub_root, env.keys.own_id());
    let read = match wait {
        Some(wait) => match shared_files::read_in_time(backend, &path, wait) {
            Ok(read) => read,
            Err(error) => return Ok(Polled::Unreadable(error)),
        },
        None => shared_files::read_signed(&*backend, &path),
    };
    let checked = shared_files::checked::<HubReplyFile>(
        &*env.keys,
        read,
        &record.id,
        FileKind::HubReply,
        &record.hub_device_id,
        &work,
    );
    let (seq, reply) = match checked {
        Checked::Missing => return Ok(Polled::Missing),
        Checked::Unchanged { .. } => return Ok(Polled::Unchanged),
        Checked::Refused(reason) => {
            env.store.update_work(&record.id, |work| {
                work.push_refused(format!(
                    "ungültige Projektdatei Antwort des Hauptgeräts: {reason}"
                ));
                Ok(())
            })?;
            return Ok(Polled::Unreadable(reason));
        }
        Checked::New { seq, value } => (seq, value),
    };
    take_over(env, record, seq, &reply).map(Polled::New)
}

/// Member, under the store lock: takes over the reply `seq` (C5) and
/// rewrites the own state file when requests were acknowledged.
pub fn take_over(
    env: &Env,
    record: &ProjectRecord,
    seq: i64,
    reply: &HubReplyFile,
) -> Result<Applied, String> {
    let backend = own_backend(record);
    let place = OwnPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
        hub_id: &record.hub_device_id,
    };
    let _guard = env.store.lock()?;
    let mut work = env.store.work_file(&record.id)?;
    if work.seq_order(&record.hub_device_id, FileKind::HubReply.name(), seq)
        != std::cmp::Ordering::Greater
    {
        return Ok(Applied::default());
    }
    let applied = answers::apply_reply(&mut work, &record.hub_device_id, seq, reply);
    follow(&mut work, reply, applied.result.as_ref());
    env.store.set_work_file_locked(&record.id, &work)?;
    if applied.acknowledged {
        member_state::publish_own_locked(&env.store, &place, &*env.keys, now_ms(), false, |_| {
            Ok(())
        })?;
    }
    Ok(applied)
}

/// The member's state after a reply (C4 „Arbeitszustände“, C5): a result
/// of the open submit ends `Submitted`; conflicts set `Conflicts` without
/// an order; a resolve that waits for the hub's order marks
/// `waiting_for_hub`.
pub fn follow(work: &mut WorkFile, reply: &HubReplyFile, result: Option<&RequestResult>) {
    work.conflicts = reply.conflicts.clone();
    let conflicts = reply.conflicts.clone();
    let settled = |conflicts: Vec<_>| {
        if conflicts.is_empty() {
            WorkState::Idle
        } else {
            WorkState::Conflicts {
                conflicts,
                waiting_for_hub: false,
            }
        }
    };
    let submitted = match &work.state {
        WorkState::Submitted { seq, .. } => Some(*seq),
        _ => None,
    };
    let was_open = matches!(work.state, WorkState::Conflicts { .. });
    work.state = match std::mem::take(&mut work.state) {
        WorkState::Submitted { seq, request_id } => {
            let done = result.is_some_and(|r| r.request_id == request_id && !r.waiting)
                || reply.last_request_id == request_id;
            if done {
                settled(conflicts)
            } else {
                WorkState::Submitted { seq, request_id }
            }
        }
        WorkState::Idle => settled(conflicts),
        WorkState::Conflicts {
            waiting_for_hub, ..
        } => {
            let waiting = match result.filter(|r| r.kind == "resolve") {
                Some(result) => result.waiting,
                None => waiting_for_hub,
            };
            match settled(conflicts) {
                WorkState::Conflicts { conflicts, .. } => WorkState::Conflicts {
                    conflicts,
                    waiting_for_hub: waiting,
                },
                idle => idle,
            }
        }
        other => other,
    };
    // The submitted order's sessions stay held while its conflicts are
    // open; a background run's conflicts get a key of their own (R3-B-01).
    work.key_conflicts(submitted, was_open);
}

/// Member: polls the reply every `every` until `done` holds for the work
/// file or `limit` passed (start: 10 s, submit: 10 min).
pub fn wait_for(
    env: &Env,
    record: &ProjectRecord,
    limit: Duration,
    every: Duration,
    cancel: &AtomicBool,
    done: impl Fn(&WorkFile) -> bool,
) -> Result<bool, String> {
    let deadline = Instant::now() + limit;
    loop {
        let _ = poll(env, record)?;
        if done(&env.store.work_file(&record.id)?) {
            return Ok(true);
        }
        if Instant::now() >= deadline || cancel.load(Ordering::Acquire) {
            return Ok(false);
        }
        std::thread::sleep(every.min(deadline.saturating_duration_since(Instant::now())));
    }
}

#[cfg(test)]
#[path = "member_reply_tests.rs"]
mod tests;
