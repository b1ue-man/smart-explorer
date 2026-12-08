//! `status` and `start` against this device's service, and the hub's pair
//! confirmation through `status` (plan C9 „Abhängigkeit vom Dienst“, C4
//! „Fassung des eigenen Dienstes“, „Bestätigung auf dem Hauptgerät“).
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use super::*;
use crate::bisync::PairLock;
use crate::project::core::work::FreezeState;
use crate::project::os::start::{start_in, NO_SERVICE, STALE_GATE};
use crate::project::os::store::ProjectStore;
use crate::project::os::test_pair::{cleanup, pair, waits};

/// Puts one file of the service's app data back when dropped, also when
/// the test fails.
struct Restore {
    path: PathBuf,
    before: Option<Vec<u8>>,
}

impl Restore {
    fn new(path: PathBuf) -> Self {
        let before = std::fs::read(&path).ok();
        Self { path, before }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = match self.before.take() {
            Some(bytes) => std::fs::write(&self.path, bytes),
            None => std::fs::remove_file(&self.path),
        };
    }
}

/// The service's heartbeat (`daemon/os/shared/state.rs`, `heartbeat_path`).
fn heartbeat_file() -> PathBuf {
    crate::support_dirs::sync_data_dir().join("daemon.heartbeat")
}

/// The service's note `<AD>/projects/host-gate.json` (N7-01).
fn gate_file() -> PathBuf {
    ProjectStore::open_default().dir().join("host-gate.json")
}

fn remove(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("{}: {error}", path.display()),
    }
}

#[test]
#[ignore = "writes the service's heartbeat and `host-gate.json` in the app data folder; Suite project-sync-task"]
fn project_sync_task_status_and_start_follow_the_own_service() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let _heartbeat = Restore::new(heartbeat_file());
    let _gate = Restore::new(gate_file());
    let cancel = AtomicBool::new(false);
    let id = pair.member_record.id.clone();
    let start = || start_in(&pair.member, "Demo", "Parser", "Fehler", waits(), &cancel);

    // M4-38: no service runs: `status` says so.
    remove(&heartbeat_file());
    assert!(!crate::daemon::is_running());
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(
        status.warnings.iter().any(|warning| warning == NO_SERVICE),
        "{:?}",
        status.warnings
    );

    // M4-46: a fresh heartbeat without `host-gate.json` (a service of an
    // older version runs without the host gate): `start` is refused and
    // saves no order; `status` names the cause.
    std::fs::create_dir_all(crate::support_dirs::sync_data_dir()).unwrap();
    std::fs::write(heartbeat_file(), (now_ms() / 1000).to_string()).unwrap();
    remove(&gate_file());
    assert!(crate::daemon::is_running());
    assert_eq!(start().unwrap_err(), STALE_GATE);
    assert_eq!(
        pair.member.store.work_file(&id).unwrap().state,
        WorkState::Idle
    );
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(
        status.warnings.iter().any(|warning| warning == STALE_GATE),
        "{:?}",
        status.warnings
    );
    assert!(!status.warnings.iter().any(|warning| warning == NO_SERVICE));
    // The same with a note older than one tick plus 2 s before the beat.
    let tick = i64::try_from(crate::daemon::cadence_secs().unwrap_or(15)).unwrap();
    let gate = gate_file();
    std::fs::create_dir_all(gate.parent().unwrap()).unwrap();
    let old = now_ms() / 1000 - tick - 60;
    std::fs::write(gate, format!(r#"{{"version":"0.0.0","at":{old}}}"#)).unwrap();
    assert_eq!(start().unwrap_err(), STALE_GATE);
    assert_eq!(
        pair.member.store.work_file(&id).unwrap().state,
        WorkState::Idle
    );
    let status = status_in(&pair.member, "Demo").unwrap();
    assert!(
        status.warnings.iter().any(|warning| warning == STALE_GATE),
        "{:?}",
        status.warnings
    );
    // The note of this version, fresh: `start` runs and no longer names a
    // missing service.
    crate::project::os::host_gate::announce().unwrap();
    let report = start().unwrap();
    assert!(report.state.is_active(), "{:?}", report.state);
    assert!(
        !report.notes.iter().any(|note| note == NO_SERVICE),
        "{:?}",
        report.notes
    );
    cleanup(&pair);
}

#[test]
fn project_sync_task_status_warns_about_a_member_location_past_its_share_host() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let location = pair.member_root.to_string_lossy().into_owned();
    let past_host = |warnings: &[String]| -> Vec<String> {
        warnings
            .iter()
            .filter(|warning| warning.contains("am Share-Host des Mitglieds vorbei"))
            .cloned()
            .collect()
    };
    // Tor 2 R2-B-02 (A-39): the hub reaches the fixture's member at a local
    // path; `status` on the hub names the member, its location and the limit.
    let hub = status_in(&pair.hub, "Demo").unwrap();
    let warned = past_host(&hub.warnings);
    assert_eq!(warned.len(), 1, "{:?}", hub.warnings);
    assert!(
        warned[0].starts_with("Mitglied „Laptop“ (dev-x): Ort ")
            && warned[0].contains(&location)
            && warned[0].contains("nur neue Läufe"),
        "{}",
        warned[0]
    );
    // A member runs no setups into another device's folder: no warning.
    let member = status_in(&pair.member, "Demo").unwrap();
    assert!(
        past_host(&member.warnings).is_empty(),
        "{:?}",
        member.warnings
    );
    // UNC and network-drive paths count as well; a Direct Share location
    // does not.
    let mut record = pair.hub_record.clone();
    record.members = [
        ("dev-u", r"\\server\freigabe\demo"),
        ("dev-z", r"Z:\demo"),
        ("dev-s", "share://direct/c-s/proj/demo"),
    ]
    .iter()
    .map(
        |(device_id, location)| crate::project::core::types::Member {
            device_id: (*device_id).into(),
            label: String::new(),
            location: (*location).into(),
        },
    )
    .collect();
    let warned = super::super::connection::local_locations(&record);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(warned[0].starts_with(r"Mitglied dev-u: Ort \\server\freigabe\demo "));
    assert!(warned[1].starts_with(r"Mitglied dev-z: Ort Z:\demo "));
    cleanup(&pair);
}

#[test]
fn project_sync_task_status_confirms_a_freed_pair_and_a_reader_keeps_it() {
    let dir = tempfile::tempdir().unwrap();
    let pair = pair(dir.path());
    let setups = jobs::wanted(&pair.hub_record, &[]).unwrap();
    let lock_id = jobs::lock_id(&setups[0].job).unwrap();
    let cancel = AtomicBool::new(false);
    // M4-72: a run holds the pair lock from before the hub's order: the
    // pair stays pending, also in `status`.
    let run = PairLock::try_acquire_ignoring_freeze(&lock_id).unwrap();
    let report = start_in(&pair.hub, "Demo", "Parser", "Fehler", waits(), &cancel).unwrap();
    assert!(
        matches!(report.pairs[0].state, FreezeState::Pending { .. }),
        "{:?}",
        report.pairs
    );
    let held = status_in(&pair.hub, "Demo").unwrap();
    assert!(
        matches!(
            &held.pairs[0].state,
            FreezeState::Pending { cause } if cause.contains("Paarsperre")
        ),
        "{:?}",
        held.pairs
    );
    drop(run);
    // No service and no tick run in this test: `status` itself confirms
    // the pair once its lock is free.
    let freed = status_in(&pair.hub, "Demo").unwrap();
    assert_eq!(freed.pairs[0].state, FreezeState::Confirmed);

    // M4-53: a reading holder on the confirmed pair. It excludes the probe
    // of the pair lock, yet the pair stays confirmed and the hub may write
    // into its work folder.
    let reader = PairLock::acquire_for_reading(&lock_id).unwrap();
    let probe = PairLock::try_acquire_ignoring_freeze(&lock_id).unwrap_err();
    assert_eq!(probe.kind(), std::io::ErrorKind::WouldBlock);
    let read = status_in(&pair.hub, "Demo").unwrap();
    assert_eq!(read.pairs[0].state, FreezeState::Confirmed);
    let inside = Path::new(&pair.hub_record.root).join("src").join("a.rs");
    let check = crate::project::os::work::write_check_local_in(
        &pair.hub.store,
        &inside,
        policy::Change::Entry,
    )
    .unwrap()
    .unwrap();
    assert!(check.allowed, "{check:?}");
    assert_eq!(
        pair.hub.store.work_file(&pair.hub_record.id).unwrap().pairs[0].state,
        FreezeState::Confirmed
    );
    drop(reader);
    cleanup(&pair);
}
