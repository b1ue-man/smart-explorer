//! Whether one pair of the hub may run, and what a run of it leaves for
//! the member (plan C4 „Lauf eines Mitgliedspaars“ Schritte 1–5, C5
//! „Konflikte aus Hintergrundläufen“). The read of the member's state goes
//! over Share without the store lock; marks and answers change under it.
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::answers::{self, HubPlace};
use super::env::{now_ms, open_location, own_backend, Env};
use super::freeze;
use super::jobs::{self, WantedSetup};
use super::member_open;
use super::member_state::{self, Fresh, READ_LIMIT};
use crate::bisync::PairLock;
use crate::project::core::files::HubAnswer;
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::{ConflictRecord, MemberSeen, WorkState};

/// A device whose state could not be read is not read again for this long
/// in the service process (C4 Schritt 1).
pub const RETRY_AFTER: Duration = Duration::from_secs(30);
/// Longest wait for the pair lock after freezing a member pair (C4 Schritt 3).
pub const ANSWER_WAIT: Duration = Duration::from_secs(10);

static UNREADABLE: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

/// What the gate decided for one member pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Not frozen (or never validly frozen): run.
    Run,
    /// The member works: no run; text for the status.
    Frozen(String),
    /// The member's state was not validly read: no run.
    Unreadable(String),
    /// The member left: no run; the tick removes the pair.
    Left,
}

/// Who reads a member's state (Tor 2 R24-B-01, R24-N-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// The hub's tick in the service process: opens the member's location
    /// within [`READ_LIMIT`] through [`member_open`] (one running open per
    /// device and location, C9 „nur kurze Schritte“) and skips a device for
    /// [`RETRY_AFTER`] after a failure.
    Tick,
    /// A run, `resolve` or a check: opens the location itself, without a
    /// time limit and without [`member_open`], so a running open of the
    /// tick never answers it „Verbindungsaufbau läuft noch“; `remember`
    /// shares the tick's memory (service process only): after a failed
    /// read of either, also one at the tick's 3-s limit, the device is
    /// skipped for [`RETRY_AFTER`] (plan C4 Schritt 1; Tor 2 R25-N-01).
    Run { remember: bool },
}

impl Reader {
    fn remembers(self) -> bool {
        matches!(self, Reader::Tick | Reader::Run { remember: true })
    }
}

fn recently_unreadable(device_id: &str) -> Option<Duration> {
    let guard = UNREADABLE.lock().unwrap_or_else(|e| e.into_inner());
    let since = guard.as_ref()?.get(device_id)?;
    let elapsed = since.elapsed();
    (elapsed < RETRY_AFTER).then(|| RETRY_AFTER - elapsed)
}

fn note_unreadable(device_id: &str, unreadable: bool) {
    let mut guard = UNREADABLE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if unreadable {
        map.insert(device_id.to_owned(), Instant::now());
    } else {
        map.remove(device_id);
    }
}

/// A valid read of a member's state: its last valid state and the open
/// requests of the file just read.
#[derive(Clone, Debug, Default)]
pub struct MemberRead {
    pub seen: MemberSeen,
    pub requests: Vec<crate::project::core::files::Request>,
}

/// Reads member `device_id`'s state and records it (C4 Schritte 1–2 und
/// die Markenregel): returns the member's last valid state when this read
/// was valid, else the reason. [`Reader`] decides how the location opens
/// and whether a failure skips the device for [`RETRY_AFTER`].
pub fn read_member(
    env: &Env,
    record: &ProjectRecord,
    setups: &[WantedSetup],
    device_id: &str,
    reader: Reader,
) -> Result<MemberRead, String> {
    let remember = reader.remembers();
    let label = record
        .shared
        .as_ref()
        .map(|shared| shared.label_of(device_id))
        .unwrap_or_else(|| device_id.to_owned());
    if remember && recently_unreadable(device_id).is_some() {
        return Err(format!("Zustand von {label} nicht lesbar – übersprungen"));
    }
    let Some(member) = record.members.iter().find(|m| m.device_id == device_id) else {
        return Err(format!("{label} ist kein Mitglied mehr"));
    };
    let work = env.store.work_file(&record.id)?;
    let opened = match reader {
        // The tick: at most READ_LIMIT for the open as for the read (C9,
        // Tor 2 R23-B-01).
        Reader::Tick => member_open::open_within(device_id, &member.location, READ_LIMIT),
        // A run waits for its connection as before Tor 2 round 3; only the
        // read has its limit (C4 Schritt 1; Tor 2 R24-B-01, R24-N-03).
        Reader::Run { .. } => open_location(&member.location),
    };
    let fresh = match opened {
        Ok((backend, root)) => member_state::read_fresh(
            backend, &root, &*env.keys, &record.id, device_id, &work, READ_LIMIT,
        ),
        Err(error) => Fresh::Unreadable(error),
    };
    let place = format!("{}/.se-project/state ({label})", member.location);
    let seen = {
        let _guard = env.store.lock()?;
        let mut work = env.store.work_file(&record.id)?;
        let seen = member_state::record_seen(&mut work, device_id, &fresh, &place);
        env.store.set_work_file_locked(&record.id, &work)?;
        if !matches!(
            fresh,
            Fresh::Unreadable(_) | Fresh::Missing { ever_valid: true }
        ) {
            // The stored state decides the mark: a stale read never
            // removes a fresher mark (C4 „Reihenfolge“).
            let info = seen
                .frozen
                .then(|| freeze::info(record, &label, &seen.goal, now_ms()));
            freeze::align_member_marks(setups, &work.lock_ids, device_id, info.as_ref())?;
        }
        seen
    };
    let unreadable = matches!(
        fresh,
        Fresh::Unreadable(_) | Fresh::Missing { ever_valid: true }
    );
    if remember {
        note_unreadable(device_id, unreadable);
    }
    if unreadable {
        return Err(format!("Zustand von {label} nicht lesbar – übersprungen"));
    }
    let requests = match fresh {
        Fresh::Valid { state, .. } => state.requests,
        _ => Vec::new(),
    };
    Ok(MemberRead { seen, requests })
}

/// The gate of a member pair (C4 Schritte 1–4): reads the member's state;
/// frozen → marks set, then the pair lock awaited (at most
/// [`ANSWER_WAIT`]) and the answer written.
pub fn member_gate(
    env: &Env,
    record: &ProjectRecord,
    setups: &[WantedSetup],
    setup: &WantedSetup,
    lock_id: &str,
    remember: bool,
    cancel: &AtomicBool,
) -> Gate {
    let reader = Reader::Run { remember };
    let seen = match read_member(env, record, setups, &setup.device_id, reader) {
        Ok(read) => read.seen,
        Err(text) => return Gate::Unreadable(text),
    };
    if seen.left {
        return Gate::Left;
    }
    if !seen.frozen {
        return Gate::Run;
    }
    answer_frozen(env, record, &seen, lock_id, cancel);
    let label = record
        .shared
        .as_ref()
        .map(|shared| shared.label_of(&setup.device_id))
        .unwrap_or_default();
    Gate::Frozen(format!(
        "eingefroren: Gerät {label} arbeitet (Ziel {})",
        seen.goal
    ))
}

/// C4 Schritt 3, after the marks: waits for the pair lock and writes the
/// answer `confirmed`/`pending` for the member's order.
pub fn answer_frozen(
    env: &Env,
    record: &ProjectRecord,
    seen: &MemberSeen,
    lock_id: &str,
    cancel: &AtomicBool,
) {
    let answer = match PairLock::acquire_ignoring_freeze_wait(lock_id, ANSWER_WAIT, cancel) {
        Ok(probe) => {
            probe.release();
            HubAnswer {
                order_seq: seen.order_seq,
                confirmed: true,
                cause: String::new(),
            }
        }
        Err(error) => HubAnswer {
            order_seq: seen.order_seq,
            confirmed: false,
            cause: if error.kind() == std::io::ErrorKind::WouldBlock {
                freeze::LOCK_HELD.into()
            } else {
                error.to_string()
            },
        },
    };
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    let _ = answers::update_reply(
        &env.store,
        &place,
        &*env.keys,
        &seen.device_id,
        now_ms(),
        |reply| {
            // A pair confirmed for this order stays confirmed (C4).
            let keep = reply
                .answer
                .as_ref()
                .is_some_and(|old| old.order_seq == answer.order_seq && old.confirmed);
            if !keep {
                reply.answer = Some(answer);
            }
        },
    );
}

/// After a run of the pair of `device_id` in `folder` (C5 „Konflikte aus
/// Hintergrundläufen“): the pair's open conflicts replace its earlier ones
/// in the hub's reply to the member (the member's view) and, without a
/// running order, in the hub's own state.
pub fn record_conflicts(
    env: &Env,
    record: &ProjectRecord,
    device_id: &str,
    folder: &str,
    conflicts: &[ConflictRecord],
) -> Result<(), String> {
    let backend = own_backend(record);
    let place = HubPlace {
        backend: &*backend,
        root: &record.root,
        project_id: &record.id,
    };
    let hub_label = record
        .shared
        .as_ref()
        .map(|shared| shared.hub_label.clone())
        .unwrap_or_default();
    let _guard = env.store.lock()?;
    let current = env.store.work_file(&record.id)?;
    let before = current
        .replies
        .get(device_id)
        .map(|reply| reply.conflicts.clone())
        .unwrap_or_default();
    let mut member_view: Vec<ConflictRecord> =
        before.into_iter().filter(|c| c.folder != folder).collect();
    member_view.extend(conflicts.iter().map(|c| ConflictRecord {
        device_id: record.hub_device_id.clone(),
        device_label: hub_label.clone(),
        own_signature: c.other_signature.clone(),
        other_signature: c.own_signature.clone(),
        ..c.clone()
    }));
    if current.replies.get(device_id).map(|reply| &reply.conflicts) != Some(&member_view) {
        answers::update_reply_locked(
            &env.store,
            &place,
            &*env.keys,
            device_id,
            now_ms(),
            |reply| {
                reply.conflicts = member_view;
            },
        )?;
    }
    env.store.update_work_locked(&record.id, |work| {
        work.conflicts
            .retain(|c| !(c.device_id == device_id && c.folder == folder));
        work.conflicts.extend(conflicts.iter().cloned());
        if !matches!(work.state, WorkState::Idle | WorkState::Conflicts { .. }) {
            return Ok(());
        }
        let all = work.conflicts.clone();
        let was_open = matches!(work.state, WorkState::Conflicts { .. });
        work.state = if all.is_empty() {
            WorkState::Idle
        } else {
            WorkState::Conflicts {
                conflicts: all,
                waiting_for_hub: false,
            }
        };
        // Conflicts of a background run: a key of their own (R3-B-01).
        work.key_conflicts(None, was_open);
        Ok(())
    })
}

/// The text of a sync signature in a [`ConflictRecord`] (`-` = absent).
pub fn signature_text(sig: Option<&crate::vfs::Sig>) -> String {
    match sig {
        Some(sig) => format!("{}:{}:{:016x}", sig.size, sig.mtime_ms, sig.hash),
        None => "-".into(),
    }
}

/// Signature rule (C5) between a fresh signature and the text
/// [`signature_text`] recorded with the conflict: the same text, or the same
/// size and modification time where one of the two runs formed no content
/// hash (`0`, unknown). The engine hashes a file only when the compare mode
/// or the other side asks for it (`snapshot_hash::hash_mode`) or when both
/// sides have the same size (`compare::worth_hashing`), so one unchanged
/// file is recorded once with and once without a hash (suite run of
/// 2026-12-08, A-55).
pub fn signature_unchanged(now: Option<&crate::vfs::Sig>, recorded: &str) -> bool {
    if signature_text(now) == recorded {
        return true;
    }
    let Some(now) = now else {
        return false;
    };
    let mut parts = recorded.splitn(3, ':');
    let (Some(size), Some(mtime_ms), Some(hash)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(size), Ok(mtime_ms), Ok(hash)) = (
        size.parse::<u64>(),
        mtime_ms.parse::<i64>(),
        u64::from_str_radix(hash, 16),
    ) else {
        return false;
    };
    now.size == size && now.mtime_ms == mtime_ms && (now.hash == 0 || hash == 0)
}

/// The hub's view of one conflict of the pair with `device_id` in `folder`
/// (side A = the hub's folder, side B = the member's).
pub fn conflict_record(
    conflict: &crate::bisync::Conflict,
    folder: &str,
    device_id: &str,
    device_label: &str,
    interrupted: Option<String>,
) -> ConflictRecord {
    let detail = match (&conflict.a, &conflict.b) {
        (Some(_), Some(_)) => "auf beiden Geräten geändert",
        (None, Some(_)) => "auf dem Hauptgerät gelöscht, auf dem Mitglied geändert",
        (Some(_), None) => "auf dem Hauptgerät geändert, auf dem Mitglied gelöscht",
        (None, None) => "auf beiden Geräten gelöscht",
    };
    ConflictRecord {
        folder: folder.to_owned(),
        path: conflict.rel.clone(),
        device_id: device_id.to_owned(),
        device_label: device_label.to_owned(),
        own_signature: signature_text(conflict.a.as_ref()),
        other_signature: signature_text(conflict.b.as_ref()),
        detail: detail.into(),
        interrupted,
    }
}

/// The text of a stored merge choice (C5 „Unterbrochenes both“).
pub fn choice_text(choice: &crate::bisync::RecordedMergeChoice) -> String {
    match choice {
        crate::bisync::RecordedMergeChoice::Write => "zusammengeführte Fassung".into(),
        crate::bisync::RecordedMergeChoice::KeepBoth { .. } => "beide behalten".into(),
    }
}

/// The setup of `job_id` among the wanted setups of `record`, with its
/// current lock ID.
pub fn setup_of(
    record: &ProjectRecord,
    job: &crate::syncjobs::SyncJob,
) -> Result<(Vec<WantedSetup>, usize, String), String> {
    let setups = jobs::wanted(record, crate::masks::host_setting_tails())?;
    let index = setups
        .iter()
        .position(|setup| setup.job.id == job.id)
        .ok_or_else(|| "Setup gehört nicht mehr zum Projekt – `project cleanup`".to_string())?;
    let lock_id = jobs::lock_id(job)?;
    Ok((setups, index, lock_id))
}

#[cfg(test)]
#[path = "pair_gate_reader_tests.rs"]
mod reader_tests;

#[cfg(test)]
#[path = "pair_gate_signature_tests.rs"]
mod signature_tests;
