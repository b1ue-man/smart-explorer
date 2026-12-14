//! Action gates and query handling of the window „Projekte“ (Project Sync
//! M9, plan C7 „Desktop“).
use super::*;
use crate::project::ShareCheck;

const ORDER: [ProjectAction; 3] = [
    ProjectAction::Start,
    ProjectAction::Submit,
    ProjectAction::Resolve,
];

fn states() -> Vec<(&'static str, WorkState)> {
    vec![
        ("idle", WorkState::Idle),
        (
            "active",
            WorkState::Active {
                seq: 7,
                goal: "Ziel".into(),
                reason: "Grund".into(),
                since_ms: 1,
            },
        ),
        ("submitting", WorkState::Submitting { seq: 7 }),
        (
            "submitted",
            WorkState::Submitted {
                seq: 7,
                request_id: "r1".into(),
            },
        ),
        (
            "conflicts",
            WorkState::Conflicts {
                conflicts: Vec::new(),
                waiting_for_hub: false,
            },
        ),
    ]
}

fn summary(id: &str) -> ProjectSummary {
    ProjectSummary {
        id: id.into(),
        name: format!("Projekt {id}"),
        role: Role::Hub,
        folder: format!("/p/{id}"),
        state: "idle".into(),
        goal: None,
        work_folders: vec![".".into()],
        devices: 2,
        protection: Default::default(),
        system_protection: Default::default(),
        effective_protection: Default::default(),
    }
}

fn status(id: &str, cache_minutes: u32) -> ProjectStatus {
    ProjectStatus {
        id: id.into(),
        name: format!("Projekt {id}"),
        role: Role::Hub,
        folder: format!("/p/{id}"),
        hub: "PC".into(),
        work_folders: vec!["src".into()],
        rules: vec!["target/".into()],
        cache_minutes,
        state: WorkState::Idle,
        pairs: Vec::new(),
        host_quiet: false,
        devices: Vec::new(),
        hub_answer: None,
        results: Vec::new(),
        conflicts: Vec::new(),
        blocked: Vec::new(),
        shares: ShareCheck::default(),
        ambiguous: Vec::new(),
        hub_setups: Vec::new(),
        overlapping: Vec::new(),
        refused: Vec::new(),
        submit_interrupted: false,
        warnings: Vec::new(),
        protection: Default::default(),
        system_protection: Default::default(),
        effective_protection: Default::default(),
    }
}

/// The shown status of a device with `role` in `state`; `interrupted` as the
/// hub's status view reports a `Submitting` that no process runs any more.
fn with_state(role: Role, state: WorkState, interrupted: bool) -> ProjectStatus {
    ProjectStatus {
        role,
        state,
        submit_interrupted: interrupted,
        ..status("p1", 10)
    }
}

/// The answer of query `query`: the projects `ids` and maybe a status.
fn answer(query: u64, ids: &[&str], status: Option<ProjectStatus>) -> PollResult {
    PollResult {
        query,
        list: Ok(ids.iter().copied().map(summary).collect()),
        contacts: Vec::new(),
        status: status.map(|status| (status.id.clone(), Ok(status))),
    }
}

/// The answer of query `query` with a failed status of `id`.
fn failed(query: u64, ids: &[&str], id: &str, error: &str) -> PollResult {
    PollResult {
        status: Some((id.to_owned(), Err(error.to_owned()))),
        ..answer(query, ids, None)
    }
}

/// Start and resolve at `Idle` and `Conflicts` (A-29, Tor 2 W-9), submit at
/// `Active`; in `Submitting`, which only a hub reaches, submit only resumes
/// a submit whose process ended (`submit_interrupted`, Tor 2 R4-B-02) and
/// waits while another process still submits (Tor 2 R42-B-02); otherwise
/// the same gate for hub and member (C4 „Arbeitszustände“).
#[test]
fn project_sync_task_desktop_order_actions_follow_work_state() {
    for role in [Role::Hub, Role::Member] {
        for interrupted in [false, true] {
            for (name, state) in states() {
                // Only a hub's status view reports an interrupted submit.
                let resumes = role == Role::Hub && interrupted;
                let expected = match name {
                    "idle" => [Ok(()), Err(NO_ORDER), Ok(())],
                    "active" => [Err(ORDER_RUNS), Ok(()), Err(SUBMIT_FIRST)],
                    "submitting" if resumes => [Err(SUBMIT_RUNS), Ok(()), Err(SUBMIT_FIRST)],
                    "submitting" => [Err(SUBMIT_RUNS), Err(SUBMIT_RUNS), Err(SUBMIT_FIRST)],
                    "submitted" => [Err(SUBMIT_RUNS); 3],
                    "conflicts" => [Ok(()), Err(NO_ORDER), Ok(())],
                    other => panic!("Zustand {other} fehlt in der Erwartung"),
                };
                let view = with_state(role, state, interrupted);
                let got = ORDER.map(|action| allowed(&view, action));
                assert_eq!(got, expected, "{role:?} {name} unterbrochen {interrupted}");
            }
        }
    }
}

/// Work folders, rules and new members only on the hub and not while an
/// order holds the work folders; cache lifetime and removing a member only
/// on the hub; open and leave everywhere.
#[test]
fn project_sync_task_desktop_settings_only_on_hub_outside_orders() {
    let settings = [
        ProjectAction::WorkFolders,
        ProjectAction::Rules,
        ProjectAction::AddMember,
    ];
    for (name, state) in states() {
        let frozen = matches!(name, "active" | "submitting");
        let on_hub = if frozen { Err(DURING_ORDER) } else { Ok(()) };
        let hub_view = with_state(Role::Hub, state.clone(), false);
        let member_view = with_state(Role::Member, state, false);
        for action in settings {
            let member = allowed(&member_view, action);
            assert_eq!(member, Err(HUB_ONLY), "{action:?} {name}");
            let hub = allowed(&hub_view, action);
            assert_eq!(hub, on_hub, "{action:?} {name}");
        }
        for action in [ProjectAction::CacheMinutes, ProjectAction::RemoveMember] {
            let member = allowed(&member_view, action);
            assert_eq!(member, Err(HUB_ONLY), "{action:?} {name}");
            let hub = allowed(&hub_view, action);
            assert_eq!(hub, Ok(()), "{action:?} {name}");
        }
        for view in [&hub_view, &member_view] {
            for action in [ProjectAction::Open, ProjectAction::Leave] {
                let got = allowed(view, action);
                assert_eq!(got, Ok(()), "{:?} {action:?} {name}", view.role);
            }
        }
    }
}

/// A running action locks every button of its project but „Projekt
/// öffnen“; after its result the buttons wait for a status from a query
/// started later, and a saved setting is read back into the drafts.
#[test]
fn project_sync_task_desktop_action_locks_until_fresh_status() {
    let now = Instant::now();
    let mut ui = ProjectsUi {
        open: true,
        selected: Some("p1".into()),
        poll_gen: 1,
        ..ProjectsUi::default()
    };
    ui.apply_poll(answer(1, &["p1", "p2"], Some(status("p1", 10))), now);
    assert_eq!(ui.lock_reason("p1"), None);
    assert_eq!(ui.drafts.cache_minutes, "10");

    let (_tx, rx) = crossbeam_channel::bounded(1);
    ui.running.push(Running {
        project: "p1".into(),
        label: "Lesecache speichern".into(),
        job: ProjectJob::CacheMinutes(30),
        cancel: None,
        rx,
    });
    assert_eq!(ui.lock_reason("p1"), Some(BUSY));
    assert_eq!(ui.lock_reason("p2"), None);
    let shown = status("p1", 10);
    let gates = Gates::new(&shown, ui.lock_reason("p1"));
    assert_eq!(gates.check(ProjectAction::CacheMinutes), Err(BUSY));
    assert_eq!(gates.check(ProjectAction::Leave), Err(BUSY));
    assert_eq!(gates.check(ProjectAction::Open), Ok(()));

    // Query 2 runs while the action ends.
    ui.poll_gen = 2;
    let run = ui.running.remove(0);
    let outcome = JobOutcome {
        text: "Lesecache: 30 min.".into(),
        select: None,
    };
    let (text, error) = ui.finish(&run, Ok(outcome));
    assert_eq!(text, "Lesecache speichern: Lesecache: 30 min.");
    assert!(!error);
    assert_eq!(ui.lock_reason("p1"), Some(STALE));
    ui.apply_poll(answer(2, &["p1", "p2"], Some(status("p1", 10))), now);
    assert_eq!(ui.lock_reason("p1"), Some(STALE));
    assert_eq!(ui.drafts.cache_minutes, "10");
    ui.apply_poll(answer(3, &["p1", "p2"], Some(status("p1", 30))), now);
    assert_eq!(ui.lock_reason("p1"), None);
    assert_eq!(ui.drafts.cache_minutes, "30");
}

/// The first project is selected, a status of another project is ignored,
/// a project gone from a current list loses the selection, the next query
/// follows 5 s after the answer.
#[test]
fn project_sync_task_desktop_poll_keeps_selection_and_timing() {
    let now = Instant::now();
    let mut ui = ProjectsUi {
        open: true,
        ..ProjectsUi::default()
    };
    assert!(ui.poll_due(now));
    ui.apply_poll(answer(1, &["a", "b"], None), now);
    assert_eq!(ui.selected.as_deref(), Some("a"));
    assert_eq!(ui.next_poll, Some(now), "new selection: status at once");

    ui.apply_poll(failed(2, &["a", "b"], "b", "fremd"), now);
    assert_eq!(ui.status_error, None);
    assert_eq!(ui.next_poll, Some(now + POLL_EVERY));
    assert!(!ui.poll_due(now));
    assert!(ui.poll_due(now + POLL_EVERY));

    ui.apply_poll(failed(3, &["a"], "a", "Share"), now);
    assert_eq!(ui.status_error.as_deref(), Some("Share"));
    ui.apply_poll(answer(4, &["b"], None), now);
    assert_eq!(ui.selected.as_deref(), Some("b"));
    ui.apply_poll(answer(5, &[], None), now);
    assert_eq!(ui.selected, None);
}

/// The window's part of the exit gate (Tor 2 R4-B-07, R42-N-04): every
/// running action counts; start, submit and resolve receive the cancel of
/// „Abbrechen und schließen“, a settings write takes no cancel flag and is
/// waited for.
#[test]
fn project_sync_task_desktop_exit_gate_waits_for_every_project_action() {
    let mut ui = ProjectsUi::default();
    assert_eq!(ui.open_runs(), 0);
    let jobs = [
        ProjectJob::Start {
            goal: "Ziel".into(),
            reason: "Grund".into(),
        },
        ProjectJob::Submit,
        ProjectJob::Resolve {
            path: "src/a.rs".into(),
            keep: Keep::Both,
            device: "d2".into(),
        },
        ProjectJob::CacheMinutes(30),
    ];
    let mut flags = Vec::new();
    for (index, job) in jobs.into_iter().enumerate() {
        let cancel = job.cancellable().then(|| Arc::new(AtomicBool::new(false)));
        flags.push(cancel.clone());
        let (_tx, rx) = crossbeam_channel::bounded(1);
        ui.running.push(Running {
            project: format!("p{index}"),
            label: job.label().into(),
            job,
            cancel,
            rx,
        });
    }
    assert_eq!(ui.open_runs(), 4);
    ui.cancel_runs();
    let cancelled: Vec<Option<bool>> = flags
        .iter()
        .map(|flag| flag.as_ref().map(|flag| flag.load(Ordering::Acquire)))
        .collect();
    assert_eq!(cancelled, [Some(true), Some(true), Some(true), None]);
}
