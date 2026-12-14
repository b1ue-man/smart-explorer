//! Tests of the desktop „Jetzt“ for project-managed setups
//! (`sync_manual_project.rs`, Tor 2 R4-B-01, R4-N-04 and R42-B-03).
use super::*;
use crate::project::{
    jobs, Env, Member, ProjectRecord, ProjectShared, ProjectStore, Role, SharedMember,
};
use crate::syncjobs::{BlockKind, Blocked, JobSide, JobState};
use std::path::{Path, PathBuf};

/// A hub project with one member and the work folder `src`, its managed
/// setup applied (like `pair_with` in the engine's `submit_tests.rs`).
/// Dropping it removes the setup, its job state and its job log, also when
/// a test fails.
struct Hub {
    env: Env,
    job: SyncJob,
    project_id: String,
    hub_root: PathBuf,
    member_root: PathBuf,
}

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = jobs::remove_all(&self.project_id);
        let _ = crate::syncjobs::remove_job_state(&self.job.id);
        if let Some(path) = crate::bisync::job_log_path(&self.job.id) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// 32 lowercase hex digits, unique per test folder.
fn project_id(dir: &Path) -> String {
    use std::hash::BuildHasher;
    let hasher = std::collections::hash_map::RandomState::new();
    format!(
        "{:016x}{:016x}",
        hasher.hash_one(dir),
        hasher.hash_one((dir, "project"))
    )
}

fn hub(dir: &Path) -> Hub {
    let (hub_keys, member_keys, _) = crate::project::test_keys();
    let hub_root = dir.join("hub");
    let member_root = dir.join("member");
    for root in [&hub_root, &member_root] {
        std::fs::create_dir_all(root.join("src")).unwrap();
    }
    let id = project_id(dir);
    let mut shared =
        ProjectShared::new(id.clone(), "Desktop".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    shared.members = vec![SharedMember {
        device_id: "dev-x".into(),
        label: "Laptop".into(),
        export: String::new(),
        path: member_root.to_string_lossy().into_owned(),
    }];
    let record = |role: Role, root: &Path, other: Member| ProjectRecord {
        id: id.clone(),
        name: "Desktop".into(),
        root: root.to_string_lossy().into_owned(),
        role,
        hub_device_id: "dev-hub".into(),
        members: vec![other],
        shared: Some(shared.clone()),
        protection: Default::default(),
    };
    let hub_record = record(
        Role::Hub,
        &hub_root,
        Member {
            device_id: "dev-x".into(),
            label: "Laptop".into(),
            location: member_root.to_string_lossy().into_owned(),
        },
    );
    let member_record = record(
        Role::Member,
        &member_root,
        Member {
            device_id: "dev-hub".into(),
            label: "PC".into(),
            location: hub_root.to_string_lossy().into_owned(),
        },
    );
    let env = Env::new(
        ProjectStore::at(dir.join("hub-projects")),
        Arc::new(hub_keys),
        Vec::new(),
        "PC",
    );
    let member = Env::new(
        ProjectStore::at(dir.join("member-projects")),
        Arc::new(member_keys),
        Vec::new(),
        "Laptop",
    );
    env.store.save(&hub_record).unwrap();
    member.store.save(&member_record).unwrap();
    let setups = jobs::apply(&hub_record).unwrap();
    assert_eq!(setups.len(), 1, "{setups:?}");
    Hub {
        env,
        job: setups[0].job.clone(),
        project_id: id,
        hub_root,
        member_root,
    }
}

fn now() -> i64 {
    crate::project::now_ms() / 1000
}

/// Stores the safety stop `kind` on the setup, last started by the service.
fn stop_on(job: &SyncJob, kind: &BlockKind) {
    crate::syncjobs::update_job_state(&job.id, |state| {
        state.blocked = Some(Blocked {
            kind: kind.clone(),
            detail: "3 von 4 Dateien in B würden gelöscht".into(),
            since: 1_000,
            confirmed: false,
        });
        state.last_runner = Some(Runner::Daemon);
    })
    .unwrap();
}

fn state_of(job: &SyncJob) -> JobState {
    crate::syncjobs::load_job_state(&job.id).unwrap()
}

fn confirmation(job: &SyncJob, kind: &BlockKind, target: &str) -> JobConfirmation {
    JobConfirmation {
        kind: kind.clone(),
        source: job.source.clone(),
        target: target.to_owned(),
    }
}

#[test]
fn project_sync_task_desktop_run_consumes_confirmed_safety_stop() {
    let dir = tempfile::tempdir().unwrap();
    let hub = hub(dir.path());
    let kind = BlockKind::MassDelete {
        side: JobSide::B,
        deletions: 3,
        total: 4,
    };
    let cancel = AtomicBool::new(false);
    std::fs::write(hub.hub_root.join("src").join("a.txt"), b"eins").unwrap();

    // R4-B-01 Nr. 1: „bestätigen und ausführen“ with the setup's source and
    // target → the run starts and consumes the stop.
    stop_on(&hub.job, &kind);
    let mailbox = Arc::new(Mutex::new(RunMailbox::default()));
    let confirmed = Some(confirmation(&hub.job, &kind, &hub.job.target));
    let out = run_with(&hub.env, &hub.job, now(), confirmed, &cancel, &mailbox);
    assert!(out.state.is_some(), "run did not start: {:?}", out.errors);
    assert!(
        !out.errors
            .iter()
            .any(|(label, _)| label.as_str() == "Sync nicht gestartet"),
        "{:?}",
        out.errors
    );
    assert_eq!(
        std::fs::read(hub.member_root.join("src").join("a.txt")).unwrap(),
        b"eins"
    );
    let after = state_of(&hub.job);
    assert_eq!(after.blocked, None, "{after:?}");
    assert_eq!(after.last_cause, Some(RunCause::Confirmed), "{after:?}");
    assert_eq!(after.last_runner, Some(Runner::Desktop), "{after:?}");
    assert!(after.running.is_none(), "{after:?}");
    // The pair context for the desktop's conflict resolution is kept.
    let remembered = mailbox
        .lock()
        .unwrap()
        .context
        .as_ref()
        .and_then(|context| context.job_id.clone());
    assert_eq!(remembered.as_deref(), Some(hub.job.id.as_str()));

    // A confirmation whose target no longer matches the setup: no run, the
    // stop stays unconfirmed and the attempt is not recorded.
    stop_on(&hub.job, &kind);
    let moved = format!("{}-alt", hub.job.target);
    let mailbox = Arc::new(Mutex::new(RunMailbox::default()));
    let confirmed = Some(confirmation(&hub.job, &kind, &moved));
    let refused = run_with(&hub.env, &hub.job, now(), confirmed, &cancel, &mailbox);
    assert!(refused.state.is_none(), "{:?}", refused.errors);
    assert!(
        refused
            .errors
            .iter()
            .any(|(_, text)| text.contains("Ungültige Bestätigung")),
        "{:?}",
        refused.errors
    );
    let kept = state_of(&hub.job);
    assert_eq!(
        kept.blocked
            .as_ref()
            .map(|stop| (&stop.kind, stop.confirmed)),
        Some((&kind, false)),
        "{kept:?}"
    );
    assert_eq!(kept.last_runner, Some(Runner::Daemon), "{kept:?}");
    // Refused before the run mark: the setup is not held as running.
    assert!(kept.running.is_none(), "{kept:?}");
    assert!(mailbox.lock().unwrap().context.is_none());
}

#[test]
fn project_sync_task_desktop_context_runs_as_desktop_with_own_heartbeat() {
    // R4-B-01 Nr. 3: the desktop writes its own run mark, renewed by the
    // run's helper thread.
    let manual = context(5, None);
    assert_eq!(manual.runner, Runner::Desktop);
    assert_eq!(manual.heartbeat, Heartbeat::Own);
    assert_eq!(manual.cause, RunCause::Manual);
    assert_eq!(manual.started, 5);
    assert_eq!(manual.lock_wait, Duration::ZERO);
    assert!(manual.confirmed.is_none());
    // With a confirmation the run is a confirmed one and carries the stop.
    let kind = BlockKind::DeleteLimit {
        deletions: 9,
        limit: 5,
    };
    let confirmed = context(
        6,
        Some(JobConfirmation {
            kind: kind.clone(),
            source: "/quelle".into(),
            target: "/ziel".into(),
        }),
    );
    assert_eq!(confirmed.runner, Runner::Desktop);
    assert_eq!(confirmed.heartbeat, Heartbeat::Own);
    assert_eq!(confirmed.cause, RunCause::Confirmed);
    assert_eq!(confirmed.started, 6);
    assert_eq!(confirmed.lock_wait, Duration::ZERO);
    let passed = confirmed
        .confirmed
        .as_ref()
        .map(|stop| (&stop.kind, stop.source.as_str(), stop.target.as_str()));
    assert_eq!(passed, Some((&kind, "/quelle", "/ziel")));
}

#[test]
fn project_sync_task_desktop_refusals_map_like_ordinary_runs() {
    // R4-N-04: a held project lock or a setup that already runs is the busy
    // hint of ordinary setups, not an error.
    for text in [
        "Projekt Desktop wird gerade abgeglichen",
        "Setup läuft bereits",
    ] {
        let busy = not_run(RunKind::Busy, text);
        assert!(busy.busy, "{text}");
        assert!(busy.errors.is_empty(), "{:?}", busy.errors);
        assert_eq!(busy.stats.errors, 0);
        assert!(busy.frozen.is_none());
    }
    // A-20: a frozen pair is a hint.
    let frozen = not_run(RunKind::Frozen, "eingefroren: eigener Auftrag läuft");
    assert_eq!(
        frozen.frozen.as_deref(),
        Some("eingefroren: eigener Auftrag läuft")
    );
    assert!(!frozen.busy);
    assert!(frozen.errors.is_empty(), "{:?}", frozen.errors);
    // Every other refusal is the error „Sync nicht gestartet“ with the
    // engine's text, among them a project lock that fails for another reason
    // than being held: the engine reports only `WouldBlock` as busy, so the
    // window names the cause instead of the busy hint (Tor 2 R42-B-03).
    let refusals = [
        (RunKind::Unreadable, "nur das Hauptgerät gleicht ab"),
        (RunKind::Skipped, "nur das Hauptgerät gleicht ab"),
        (RunKind::Failed, "nur das Hauptgerät gleicht ab"),
        (
            RunKind::Failed,
            "Projektsperre: Permission denied (os error 13)",
        ),
    ];
    for (kind, text) in refusals {
        let refused = not_run(kind, text);
        assert!(!refused.busy, "{kind:?} {text}");
        assert!(refused.frozen.is_none(), "{kind:?} {text}");
        assert_eq!(refused.stats.errors, 1);
        assert_eq!(
            refused.errors,
            vec![("Sync nicht gestartet".to_string(), text.to_string())]
        );
    }
}
