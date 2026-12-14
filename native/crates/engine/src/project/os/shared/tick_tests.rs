//! The project tick and the member pair's gate (plan C4 „Reihenfolge
//! Zustand → Marken“, „Lauf eines Mitgliedspaars“, B6-04 Nr. 3, C9; A-10,
//! A-12): the hub's pass sets the mark `member-<X>` and keeps it for the
//! same and for a smaller sequence number, keeps a mark `hub` younger than
//! 60 s, reports an unreadable member once and skips it for 30 s; X's state
//! decides whether its pair runs; a member judges the hub's heartbeat by
//! its own clock.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::*;
use crate::bisync::freeze_marks;
use crate::daemon::{ProjectRunReport, RunKind};
use crate::project::core::types::{Member, ProjectShared, Role, SharedMember};
use crate::project::core::work::{FreezeState, MemberSeen, PairFreeze};
use crate::project::os::requests::run_pairs;
use crate::project::os::run_lock;
use crate::project::os::service::{status_in, ProjectStatus};
use crate::project::os::signed_io::test_keys;
use crate::project::os::start::start_in;
use crate::project::os::store::{new_project_id, ProjectStore};
use crate::project::os::test_pair::{cleanup, pair, waits, Pair};
use crate::syncjobs::Runner;

/// The lock ID of the fixture's only pair (`src` with `dev-x`).
fn src_lock_id(pair: &Pair) -> String {
    let setups = jobs::wanted(&pair.hub_record, &[]).unwrap();
    jobs::lock_id(&setups[0].job).unwrap()
}

/// Whether the mark `member-<dev-x>` lies under `lock_id`.
fn member_marked(lock_id: &str) -> bool {
    freeze::has_mark(lock_id, &jobs::member_reason("dev-x")).unwrap()
}

/// What the hub last validly read of `dev-x`.
fn seen(pair: &Pair) -> MemberSeen {
    let mut work = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    work.member_seen_mut("dev-x").clone()
}

/// The state file of `device` in its project folder `root`.
fn state_file(root: &str, device: &str) -> PathBuf {
    PathBuf::from(shared_files::state_path(root, device))
}

#[test]
#[ignore = "the hub's tick notes dev-x in the per-process memory of unreadable members for 30 s; Suite project-sync-task"]
fn project_sync_task_hub_tick_keeps_member_marks_by_the_sequence_rule() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let lock_id = src_lock_id(&pair);
    let id = pair.hub_record.id.clone();
    let state = state_file(&pair.member_record.root, "dev-x");
    // X's state before its order (a smaller sequence number), kept for
    // the replay below.
    assert!(ensure_own_state(&pair.member, &pair.member_record).unwrap());
    let earlier = std::fs::read(&state).unwrap();
    let cancel = AtomicBool::new(false);
    let started = start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();

    // M4-48: one pass of the hub's tick reads X frozen and sets the mark.
    let outcome = background_tick(&pair.hub, true, false);
    assert!(member_marked(&lock_id), "{:?}", outcome.notes);
    let first = seen(&pair);
    assert!(first.frozen && first.ever_valid, "{first:?}");
    assert_eq!(Some(first.order_seq), started.state.order_seq());
    // M4-48: `status` on the hub reads no member state over Share (N7-03
    // Nr. 2): X's state file garbled meanwhile changes neither what the
    // hub recorded nor its refusals, and the mark stays.
    let frozen = std::fs::read(&state).unwrap();
    let refused = pair.hub.store.work_file(&id).unwrap().refused;
    std::fs::write(&state, b"{").unwrap();
    let status = status_in(&pair.hub, "Demo").unwrap();
    assert_eq!(status.refused, refused);
    assert_eq!(seen(&pair), first);
    assert!(member_marked(&lock_id));
    std::fs::write(&state, frozen).unwrap();

    // M4-50: the state with number n is stored, its mark is missing (a
    // step cut short): the next read of n sets the mark again.
    freeze_marks::clear(&lock_id, &jobs::member_reason("dev-x")).unwrap();
    assert!(!member_marked(&lock_id));
    let outcome = background_tick(&pair.hub, false, false);
    assert!(member_marked(&lock_id), "{:?}", outcome.notes);
    assert_eq!(
        seen(&pair),
        first,
        "the same number changes no stored state"
    );

    // M4-64: the tick reads X's earlier file (smaller number, no order):
    // the read is refused, the mark and the recorded state stay.
    std::fs::write(state, earlier).unwrap();
    background_tick(&pair.hub, false, false);
    assert!(member_marked(&lock_id));
    assert_eq!(seen(&pair), first);
    let refused = pair.hub.store.work_file(&id).unwrap().refused;
    assert!(
        refused.iter().any(|text| text.contains("kleiner")),
        "{refused:?}"
    );
    cleanup(&pair);
}

/// Makes the mark `reason` of `lock_id` look `age` old (its file time,
/// which `freeze_marks::reasons` reports).
fn age_mark(lock_id: &str, reason: &str, age: Duration) {
    let path = crate::support_dirs::sync_data_dir()
        .join("project-frozen")
        .join(format!("{lock_id}.{reason}"));
    assert!(path.exists(), "{}", path.display());
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - age).unwrap();
}

#[test]
fn project_sync_task_tick_keeps_a_hub_mark_younger_than_60_s() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let lock_id = src_lock_id(&pair);
    let hub_marked = |id: &str| freeze::has_mark(id, jobs::HUB_REASON).unwrap();
    assert_eq!(freeze::HUB_MARK_GRACE, Duration::from_secs(60));
    // The hub has no order; its pair carries a mark `hub` set just now.
    let info = freeze::info(&pair.hub_record, "PC", "Parser", now_ms());
    freeze_marks::set(&lock_id, jobs::HUB_REASON, &info).unwrap();
    // M4-66: the tick's alignment (its 60-s step) keeps the young mark.
    let outcome = background_tick(&pair.hub, true, false);
    let work = pair.hub.store.work_file(&pair.hub_record.id).unwrap();
    assert!(
        work.lock_ids.values().any(|id| *id == lock_id),
        "{:?}",
        outcome.notes
    );
    assert!(hub_marked(&lock_id));
    // The same mark older than 60 s goes with the next pass.
    age_mark(&lock_id, jobs::HUB_REASON, Duration::from_secs(120));
    background_tick(&pair.hub, true, false);
    assert!(!hub_marked(&lock_id));
    cleanup(&pair);
}

#[test]
fn project_sync_task_tick_takes_a_changed_lock_id_in_every_pass() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let id = pair.hub_record.id.clone();
    let current = src_lock_id(&pair);
    let job_id = jobs::wanted(&pair.hub_record, &[]).unwrap()[0]
        .job
        .id
        .clone();
    let old = new_project_id().unwrap()[..16].to_owned();
    let hub_marked = |lock: &str| freeze::has_mark(lock, jobs::HUB_REASON).unwrap();
    // The hub's order runs; its pair is confirmed under an ID the endpoints
    // no longer resolve to (X's endpoint now resolves otherwise).
    pair.hub
        .store
        .update_work(&id, |work| {
            work.state = WorkState::Active {
                seq: 40,
                goal: "Parser".into(),
                reason: "Fehler".into(),
                since_ms: now_ms(),
            };
            work.host_quiet_seq = Some(40);
            work.lock_ids.insert(job_id.clone(), old.clone());
            work.pairs = vec![PairFreeze {
                job_id: job_id.clone(),
                lock_id: old.clone(),
                device_id: "dev-x".into(),
                folder: "src".into(),
                state: FreezeState::Confirmed,
                seq: 40,
                previous_lock_id: None,
            }];
            Ok(())
        })
        .unwrap();
    let info = freeze::info(&pair.hub_record, "PC", "Parser", now_ms());
    freeze_marks::set(&old, jobs::HUB_REASON, &info).unwrap();
    // Until the tick takes the current ID, a writer under it is not refused.
    drop(crate::bisync::PairLock::acquire(&current).unwrap());

    // Tor 2 R22-B-01 (plan C4 „Kennung der Marke“: in every pass): an
    // ordinary pass, not the 60-s step, takes the current ID, sets the mark
    // `hub` under it and confirms the pair there; the old mark goes.
    let outcome = background_tick(&pair.hub, false, false);
    let work = pair.hub.store.work_file(&id).unwrap();
    assert_eq!(
        work.lock_ids.get(&job_id),
        Some(&current),
        "{:?}",
        outcome.notes
    );
    assert_eq!(work.pairs[0].lock_id, current);
    assert_eq!(work.pairs[0].state, FreezeState::Confirmed);
    assert!(work.pairs[0].previous_lock_id.is_none());
    assert!(hub_marked(&current) && !hub_marked(&old));
    let refused = crate::bisync::PairLock::acquire(&current).unwrap_err();
    assert!(crate::bisync::frozen_pair(&refused).is_some(), "{refused}");
    freeze::clear_reason([old.as_str()], jobs::HUB_REASON).unwrap();
    cleanup(&pair);
}

/// A hub whose only member is `device` with its folder `<dir>/member`
/// (the fixture's member is `dev-x`).
fn hub_with(dir: &Path, device: &str) -> (Env, ProjectRecord) {
    let (hub_keys, _, _) = test_keys();
    let root = dir.join("hub");
    let member_root = dir.join("member");
    for folder in [&root, &member_root] {
        std::fs::create_dir_all(folder.join("src")).unwrap();
    }
    let id = new_project_id().unwrap();
    let member_path = member_root.to_string_lossy().into_owned();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    shared.members = vec![SharedMember {
        device_id: device.into(),
        label: "Tablet".into(),
        export: String::new(),
        path: member_path.clone(),
    }];
    let record = ProjectRecord {
        id,
        name: "Demo".into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "dev-hub".into(),
        members: vec![Member {
            device_id: device.into(),
            label: "Tablet".into(),
            location: member_path,
        }],
        shared: Some(shared),
        protection: Default::default(),
    };
    let env = Env::new(
        ProjectStore::at(dir.join("hub-projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    env.store.save(&record).unwrap();
    (env, record)
}

#[test]
fn project_sync_task_unreadable_member_is_reported_once_and_skipped_for_30_s() {
    let dir = tempfile::tempdir().unwrap();
    // A device ID of its own: the memory of unreadable devices belongs to
    // the process and is keyed by device ID, so no other test sees it.
    let device = format!("dev-u{}", &new_project_id().unwrap()[..12]);
    let (env, record) = hub_with(dir.path(), &device);
    let state = state_file(&record.members[0].location, &device);
    std::fs::create_dir_all(state.parent().unwrap()).unwrap();
    std::fs::write(&state, b"{").unwrap();

    // M4-57: the first pass reads the garbled state: one refusal in the
    // status, no log line.
    let first = background_tick(&env, false, false);
    assert!(first.notes.is_empty(), "{:?}", first.notes);
    let refused = env.store.work_file(&record.id).unwrap().refused;
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("ungültige Projektdatei"), "{refused:?}");
    // The next pass adds neither a log line nor a second refusal.
    let second = background_tick(&env, false, false);
    assert!(second.notes.is_empty(), "{:?}", second.notes);
    assert_eq!(env.store.work_file(&record.id).unwrap().refused, refused);
    // Within 30 s the service does not read the device again: without its
    // file a read would succeed (never valid, so its pair would run), yet
    // the device stays skipped.
    std::fs::remove_file(state).unwrap();
    let setups = jobs::wanted(&record, &[]).unwrap();
    let skipped =
        pair_gate::read_member(&env, &record, &setups, &device, Reader::Tick).unwrap_err();
    assert!(skipped.contains("nicht lesbar – übersprungen"), "{skipped}");
    // A read outside the service process keeps no such memory.
    let run = Reader::Run { remember: false };
    assert!(pair_gate::read_member(&env, &record, &setups, &device, run).is_ok());
    assert_eq!(pair_gate::RETRY_AFTER, Duration::from_secs(30));
}

/// One run of X's pairs on the hub under the project lock (the fixture has
/// one pair, `src`).
fn run(pair: &Pair) -> ProjectRunReport {
    let guard = run_lock::try_lock(&pair.hub_record.id).unwrap();
    let cancel = AtomicBool::new(false);
    let reports = run_pairs(
        &pair.hub,
        &pair.hub_record,
        Some("dev-x"),
        Runner::Cli,
        &guard,
        &cancel,
    )
    .unwrap();
    assert_eq!(reports.len(), 1);
    reports.into_iter().next().unwrap()
}

fn ran(report: &ProjectRunReport) -> bool {
    matches!(report.kind, RunKind::Ran)
}

/// The files directly in `dir` with their content.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(path).unwrap())
        })
        .collect()
}

/// Runs with `Runner::Cli` (the helper `run`): its reads of dev-x never
/// enter the service's memory of unreadable members (`remember` is false),
/// so it needs no suite of its own (Tor 2 R22-N-05 (e)).
#[test]
fn project_sync_task_member_state_decides_whether_its_pair_runs() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let hub_src = pair.hub_root.join("src");
    let member_src = pair.member_root.join("src");
    let state = state_file(&pair.member_record.root, "dev-x");
    std::fs::write(hub_src.join("h1.txt"), b"hub 1").unwrap();
    std::fs::write(member_src.join("x.txt"), b"member").unwrap();

    // M4-63: no state file of X was ever valid: the pair runs.
    assert!(!state.exists());
    let report = run(&pair);
    assert!(ran(&report), "{}", report.text);
    assert!(member_src.join("h1.txt").exists());
    assert!(hub_src.join("x.txt").exists());
    // X publishes its state; the next run reads it validly.
    assert!(ensure_own_state(&pair.member, &pair.member_record).unwrap());
    let report = run(&pair);
    assert!(ran(&report), "{}", report.text);

    // M4-54: someone else deletes X's state file after a valid read: no
    // run, X's folder unchanged.
    std::fs::remove_file(&state).unwrap();
    std::fs::write(hub_src.join("h2.txt"), b"hub 2").unwrap();
    let before = files(&member_src);
    let report = run(&pair);
    assert!(
        !ran(&report) && report.text.contains("nicht lesbar"),
        "{}",
        report.text
    );
    assert_eq!(files(&member_src), before);
    // X's tick writes the file again (`tick::ensure_own_state`, A-10); then
    // the pair runs again.
    assert!(ensure_own_state(&pair.member, &pair.member_record).unwrap());
    assert!(state.exists());
    let report = run(&pair);
    assert!(ran(&report), "{}", report.text);
    assert!(member_src.join("h2.txt").exists());

    // M4-62: X's folder is reachable, its state is not validly read (here
    // garbled; a read past the 3-s limit takes the same branch,
    // `Fresh::Unreadable`): no run, X's folder unchanged, „nicht lesbar“.
    std::fs::write(state, b"{").unwrap();
    std::fs::write(hub_src.join("h3.txt"), b"hub 3").unwrap();
    let before = files(&member_src);
    let report = run(&pair);
    assert!(
        !ran(&report) && report.text.contains("nicht lesbar"),
        "{}",
        report.text
    );
    assert_eq!(files(&member_src), before);
    // M4-54: `status` on X writes the invalid file again; then the pair runs.
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(
        status
            .warnings
            .iter()
            .any(|warning| warning.contains("neu geschrieben")),
        "{:?}",
        status.warnings
    );
    let report = run(&pair);
    assert!(ran(&report), "{}", report.text);
    assert!(member_src.join("h3.txt").exists());
    cleanup(&pair);
}

/// The hub's heartbeat, signed with the hub's clock at `at_ms`.
pub(super) fn publish_beat(pair: &Pair, at_ms: i64) {
    let backend = own_backend(&pair.hub_record);
    let place = HubPlace {
        backend: &*backend,
        root: &pair.hub_record.root,
        project_id: &pair.hub_record.id,
    };
    let beat = HeartbeatFile {
        paused: false,
        hub_goal: String::new(),
    };
    answers::publish_heartbeat(&pair.hub.store, &place, &*pair.hub.keys, at_ms, &beat).unwrap();
}

/// Sets since when X sees the hub's heartbeat unchanged (its own clock).
fn beat_seen_since(pair: &Pair, since_ms: i64) {
    pair.member
        .store
        .update_work(&pair.member_record.id, |work| {
            work.hub_beat_since_ms = since_ms;
            Ok(())
        })
        .unwrap();
}

/// The warning of a silent hub in `status`, if any.
fn silent(status: &ProjectStatus) -> Option<&String> {
    status
        .warnings
        .iter()
        .find(|warning| warning.contains("ohne Lebenszeichen"))
}

#[test]
fn project_sync_task_member_judges_the_hub_heartbeat_by_its_own_clock() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let id = pair.member_record.id.clone();
    assert_eq!(SILENT_HUB_MS, 3 * 60 * 1000);
    // M4-69: X's clock runs 5 min ahead of the hub's, so the hub's newest
    // heartbeat carries a time 5 min in X's past. X notes the new value
    // with its own clock (the 60-s step of its tick), and `status` finds
    // the hub alive.
    publish_beat(&pair, now_ms() - 5 * 60 * 1000);
    watch_heartbeat(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&id).unwrap();
    assert_ne!(work.hub_beat_seq, 0, "the heartbeat was read");
    let noted = now_ms() - work.hub_beat_since_ms;
    assert!((0..60 * 1000).contains(&noted), "{noted} ms ago");
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(silent(&status).is_none(), "{:?}", status.warnings);

    // M4-39: the same heartbeat unchanged for 2 min: no message.
    beat_seen_since(&pair, now_ms() - 2 * 60 * 1000);
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(silent(&status).is_none(), "{:?}", status.warnings);
    // Unchanged for 4 min (more than 3): the tick keeps the time for the
    // unchanged heartbeat, and `status` names the hub and the minutes.
    let four = now_ms() - 4 * 60 * 1000;
    beat_seen_since(&pair, four);
    watch_heartbeat(&pair.member, &pair.member_record).unwrap();
    let work = pair.member.store.work_file(&id).unwrap();
    assert_eq!(work.hub_beat_since_ms, four);
    let status = status_in(&pair.member, "Demo").unwrap();
    let Some(warning) = silent(&status) else {
        panic!("{:?}", status.warnings);
    };
    assert!(
        warning.contains("Hauptgerät PC")
            && warning.contains("seit 4 min")
            && warning.contains("Abgaben warten"),
        "{warning}"
    );
    // A new heartbeat makes the hub fresh again.
    publish_beat(&pair, now_ms());
    watch_heartbeat(&pair.member, &pair.member_record).unwrap();
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(silent(&status).is_none(), "{:?}", status.warnings);
    cleanup(&pair);
}
