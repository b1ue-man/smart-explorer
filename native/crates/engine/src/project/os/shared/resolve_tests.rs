//! Project Sync C5 „Lösen“ (M4): a hub with one member, both local folders
//! with the work folder `src`; conflicts from changes on both sides,
//! resolved with `this` (after a merged version was written on the hub),
//! `other` and `both`, and the refusals: changed losing side, `both` above
//! 16 MiB, frozen member, running order.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::bisync::freeze_marks;
use crate::project::core::files::{FileKind, MemberStateFile};
use crate::project::core::types::{Member, ProjectShared, Role, SharedMember};
use crate::project::os::jobs;
use crate::project::os::resolve_both::BOTH_LIMIT;
use crate::project::os::service::status_view_in;
use crate::project::os::shared_files;
use crate::project::os::signed_io::test_keys;
use crate::project::os::store::{new_project_id, ProjectStore};
use crate::project::os::submit::submit_in;
use crate::vfs::LocalBackend;

/// The managed setups live in this device's setup list: one test at a time.
static SERIAL: Mutex<()> = Mutex::new(());
/// Wait for the project lock in the tests.
const WAIT: Duration = Duration::from_secs(30);

struct Fixture {
    /// Work folder `src` of the hub.
    hub: PathBuf,
    /// Work folder `src` of the member.
    member: PathBuf,
    env: Env,
    record: ProjectRecord,
    _dir: tempfile::TempDir,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // The frozen member's marks of this project (no test calls `start`,
        // the running order below is written into the work file directly).
        for (lock_id, mark) in freeze_marks::all().unwrap_or_default() {
            if mark
                .info
                .as_ref()
                .is_some_and(|info| info.project_id == self.record.id)
            {
                let _ = freeze_marks::clear(&lock_id, &mark.reason);
            }
        }
        let _ = jobs::remove_all(&self.record.id);
    }
}

fn fixture(name: &str) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let hub_root = dir.path().join("hub");
    let member_root = dir.path().join("member");
    for root in [&hub_root, &member_root] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let (hub_keys, _, _) = test_keys();
    let env = Env::new(
        ProjectStore::at(dir.path().join("projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    let id = new_project_id().unwrap();
    let mut shared = ProjectShared::new(id.clone(), name.into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    shared.members = vec![SharedMember {
        device_id: "dev-x".into(),
        label: "Laptop".into(),
        export: "proj".into(),
        path: String::new(),
    }];
    let record = ProjectRecord {
        id,
        name: name.into(),
        root: hub_root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "dev-hub".into(),
        members: vec![Member {
            device_id: "dev-x".into(),
            label: "Laptop".into(),
            location: member_root.to_string_lossy().into_owned(),
        }],
        shared: Some(shared),
        protection: Default::default(),
    };
    env.store.save(&record).unwrap();
    let fixture = Fixture {
        hub: hub_root.join("src"),
        member: member_root.join("src"),
        env,
        record,
        _dir: dir,
    };
    assert_eq!(jobs::apply(&fixture.record).unwrap().len(), 1);
    fixture
}

fn run(fx: &Fixture) -> ProjectRunReport {
    let job = jobs::stored(&fx.record.id).unwrap().remove(0);
    let context = ProjectRunContext {
        runner: Runner::Cli,
        cause: RunCause::Manual,
        started: now_secs(),
        heartbeat: Heartbeat::Own,
        confirmed: None,
        lock_wait: WAIT,
    };
    let cancel = AtomicBool::new(false);
    run_project_job_in(
        &fx.env,
        &job,
        context,
        &cancel,
        Arc::new(AtomicI64::new(0)),
        None,
    )
}

fn write(dir: &Path, name: &str, bytes: &[u8]) {
    std::fs::write(dir.join(name), bytes).unwrap();
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).unwrap()
}

fn hub_text(name: &str) -> Vec<u8> {
    format!("{name} hub\n").into_bytes()
}

fn member_text(name: &str) -> Vec<u8> {
    format!("{name} member, longer\n").into_bytes()
}

/// Files in `dir` besides `name` whose content is `bytes`.
fn copies(dir: &Path, name: &str, bytes: &[u8]) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy() != name)
        .filter(|entry| std::fs::read(entry.path()).is_ok_and(|found| found == bytes))
        .count()
}

/// `names` synced once, then changed on both sides (other sizes), then a
/// run: every name is a conflict with both signatures in the hub's list.
fn conflicts(fx: &Fixture, names: &[&str]) {
    for name in names {
        write(&fx.hub, name, b"base\n");
    }
    let first = run(fx);
    assert_eq!(first.kind, RunKind::Ran, "{}", first.text);
    for name in names {
        assert_eq!(read(&fx.member, name), b"base\n");
        write(&fx.hub, name, &hub_text(name));
        write(&fx.member, name, &member_text(name));
    }
    let second = run(fx);
    let work = fx.env.store.work_file(&fx.record.id).unwrap();
    assert!(
        matches!(work.state, WorkState::Conflicts { .. }),
        "{:?}",
        work.state
    );
    for name in names {
        assert!(
            second.engine_conflicts.iter().any(|c| c.rel == *name),
            "{name}: {}",
            second.text
        );
        assert!(work.conflicts.iter().any(|c| {
            c.project_path() == format!("src/{name}")
                && c.device_id == "dev-x"
                && c.own_signature != "-"
                && c.other_signature != "-"
        }));
    }
}

fn resolve_at(fx: &Fixture, path: &str, keep: Keep) -> ResolveReport {
    let cancel = AtomicBool::new(false);
    resolve_in(&fx.env, &fx.record.id, path, keep, None, WAIT, &cancel).unwrap()
}

#[test]
fn project_sync_task_resolve_this_other_and_both_settle_conflicts() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let fx = fixture("Loesen");
    conflicts(&fx, &["a.txt", "b.txt", "c.txt"]);

    // `this` after a merged version was written on the hub: the member's
    // version (the loser) is unchanged, the merged one wins. The merged
    // version has the member's size, so the fresh run hashes both sides
    // while the run of the conflict formed no hash: the signature rule
    // takes the unchanged loser as unchanged (A-55).
    let merged = b"a.txt merged by hand\n";
    assert_eq!(merged.len(), member_text("a.txt").len());
    write(&fx.hub, "a.txt", merged);
    let report = resolve_at(&fx, "src/a.txt", Keep::This);
    assert!(report.ok, "{}", report.text);
    assert_eq!(read(&fx.member, "a.txt"), b"a.txt merged by hand\n");
    assert_eq!(read(&fx.hub, "a.txt"), b"a.txt merged by hand\n");
    assert!(!report.conflicts.iter().any(|c| c.path == "a.txt"));
    assert!(report.conflicts.iter().any(|c| c.path == "b.txt"));

    // `other`: the member's version wins on the hub.
    let report = resolve_at(&fx, "src/b.txt", Keep::Other);
    assert!(report.ok, "{}", report.text);
    assert_eq!(read(&fx.hub, "b.txt"), member_text("b.txt"));
    assert_eq!(read(&fx.member, "b.txt"), member_text("b.txt"));

    // `both`: the hub's version keeps the name, the member's becomes a
    // conflict copy on both sides.
    let report = resolve_at(&fx, "src/c.txt", Keep::Both);
    assert!(report.ok, "{}", report.text);
    assert!(report.text.contains("Konfliktkopie"), "{}", report.text);
    for side in [&fx.hub, &fx.member] {
        assert_eq!(read(side, "c.txt"), hub_text("c.txt"));
        assert_eq!(copies(side, "c.txt", &member_text("c.txt")), 1);
    }
    assert!(report.conflicts.is_empty(), "{:?}", report.conflicts);
    assert_eq!(report.state, WorkState::Idle);

    // Nothing left: a further resolve names it.
    let report = resolve_at(&fx, "src/c.txt", Keep::This);
    assert!(
        !report.ok && report.text.contains("kein offener Konflikt"),
        "{}",
        report.text
    );
}

#[test]
fn project_sync_task_resolve_refuses_changed_loser_large_both_and_running_order() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let fx = fixture("Ablehnen");
    conflicts(&fx, &["d.txt", "e.bin"]);

    // `this` overwrites the member's version, which changed since the run
    // that recorded the conflict.
    write(
        &fx.member,
        "d.txt",
        b"d.txt member changed again, much longer\n",
    );
    let report = resolve_at(&fx, "src/d.txt", Keep::This);
    assert!(!report.ok);
    assert!(
        report.text.contains("wurde seit der Abgabe geändert"),
        "{}",
        report.text
    );
    // Tor 2 R2-N-06: the refusal tells how to go on (A-17).
    assert!(
        report.text.contains("der Konflikt ist aufgefrischt")
            && report
                .text
                .contains("Datei neu lesen, dann erneut `project resolve`"),
        "{}",
        report.text
    );
    assert!(report.text.contains("Laptop"), "{}", report.text);
    assert_eq!(read(&fx.hub, "d.txt"), hub_text("d.txt"));
    assert_eq!(
        read(&fx.member, "d.txt"),
        b"d.txt member changed again, much longer\n"
    );

    // `both` above 16 MiB.
    let large = vec![b'h'; usize::try_from(BOTH_LIMIT).unwrap() + 1];
    write(&fx.hub, "e.bin", &large);
    let report = resolve_at(&fx, "src/e.bin", Keep::Both);
    assert!(!report.ok);
    assert!(report.text.contains("Datei zu groß"), "{}", report.text);
    assert_eq!(read(&fx.hub, "e.bin").len(), large.len());
    assert_eq!(read(&fx.member, "e.bin"), member_text("e.bin"));
    assert_eq!(copies(&fx.member, "e.bin", &large), 0);
    assert!(report.conflicts.iter().any(|c| c.path == "e.bin"));

    // The member began an order after the conflict (Tor-1 N7-03 Nr. 9): the
    // fresh run meets its frozen state, the resolution is refused.
    let (_, member_keys, _) = test_keys();
    let member_root = fx.member.parent().unwrap().to_string_lossy().into_owned();
    let frozen = MemberStateFile {
        frozen: true,
        order_seq: 7,
        goal: "Parser".into(),
        ..MemberStateFile::default()
    };
    shared_files::publish(
        &LocalBackend::new(&member_root),
        &shared_files::state_path(&member_root, "dev-x"),
        &member_keys,
        &fx.record.id,
        FileKind::MemberState,
        "dev-hub",
        1,
        now_ms(),
        &frozen,
    )
    .unwrap();
    let report = resolve_at(&fx, "src/d.txt", Keep::Other);
    assert!(!report.ok);
    assert!(report.text.contains(REFUSED_FROZEN), "{}", report.text);
    assert!(report.text.contains("Laptop"), "{}", report.text);
    assert_eq!(read(&fx.hub, "d.txt"), hub_text("d.txt"));
    assert!(report.conflicts.iter().any(|c| c.path == "d.txt"));

    // A running order of the hub: no resolve before `submit`.
    fx.env
        .store
        .update_work(&fx.record.id, |work| {
            work.state = WorkState::Active {
                seq: 1,
                goal: "Ziel".into(),
                reason: "Grund".into(),
                since_ms: 0,
            };
            Ok(())
        })
        .unwrap();
    let report = resolve_at(&fx, "src/d.txt", Keep::Other);
    assert!(!report.ok);
    assert!(
        report.text.contains("Erst `project submit`"),
        "{}",
        report.text
    );
    assert!(report.state.is_active());
    assert_eq!(read(&fx.hub, "d.txt"), hub_text("d.txt"));
}

/// C5 „Unterbrochenes both“ (M4-76): a `both` whose publication fails after
/// its stored inputs were saved stays a stored merge; `status` and the next
/// `submit` name it as an interrupted merge, and a repeated `both` finishes
/// it with the stored inputs.
#[test]
fn project_sync_task_interrupted_both_is_named_and_finished_by_the_next_both() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let fx = fixture("Unterbrochen");
    conflicts(&fx, &["d.txt"]);
    let interrupted = |c: &ConflictRecord| {
        c.path == "d.txt"
            && c.detail == "unterbrochene Zusammenführung (beide behalten)"
            && c.interrupted.as_deref() == Some("beide behalten")
    };

    // The first publication of the merge fails on this thread.
    crate::bisync::merge_hooks::set_before_publish(Some(Box::new(|_| {
        Err(std::io::Error::other("Testabbruch der Veröffentlichung"))
    })));
    let report = resolve_at(&fx, "src/d.txt", Keep::Both);
    crate::bisync::merge_hooks::set_before_publish(None);
    assert!(!report.ok, "{}", report.text);
    assert!(
        report.text.contains("nicht abgeschlossen"),
        "{}",
        report.text
    );

    let status = status_view_in(&fx.env, &fx.record.id).unwrap();
    assert!(
        status.conflicts.iter().any(interrupted),
        "{:?}",
        status.conflicts
    );
    let cancel = AtomicBool::new(false);
    let submitted = submit_in(&fx.env, &fx.record.id, Duration::ZERO, &cancel).unwrap();
    assert!(
        submitted.conflicts.iter().any(interrupted),
        "{:?}",
        submitted.conflicts
    );

    // The repeated `both` finishes the stored merge.
    let report = resolve_at(&fx, "src/d.txt", Keep::Both);
    assert!(report.ok, "{}", report.text);
    assert!(
        report
            .text
            .contains("unterbrochene Zusammenführung (beide behalten) abgeschlossen"),
        "{}",
        report.text
    );
    for side in [&fx.hub, &fx.member] {
        assert_eq!(read(side, "d.txt"), hub_text("d.txt"));
        assert_eq!(copies(side, "d.txt", &member_text("d.txt")), 1);
    }
    assert!(report.conflicts.is_empty(), "{:?}", report.conflicts);
}
