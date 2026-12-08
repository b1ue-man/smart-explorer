use super::*;

fn folders(list: &[&str]) -> Vec<String> {
    list.iter().map(|folder| folder.to_string()).collect()
}

fn active() -> WorkState {
    WorkState::Active {
        seq: 7,
        goal: "Parser".into(),
        reason: "Fehler".into(),
        since_ms: 1,
    }
}

fn member(quiet: bool) -> WriteFacts<'static> {
    WriteFacts {
        is_hub: false,
        host_quiet: quiet,
        ..WriteFacts::default()
    }
}

#[test]
fn project_write_decision_follows_the_work_state() {
    let work = folders(&["src", "docs"]);
    let inside = path_facts("src/main.rs", &work, Change::Entry, false);
    let outside = path_facts("README.md", &work, Change::Entry, false);
    let quiet = member(true);

    // Without an order: inside with the interruption hint, outside free.
    let idle = decide("demo", &inside, &WorkState::Idle, &quiet);
    assert!(idle.allowed);
    assert!(idle.hint.unwrap().contains("Kein Arbeitsauftrag"));
    assert_eq!(
        decide("demo", &outside, &WorkState::Idle, &quiet),
        WriteDecision::allow()
    );
    // Submitted counts as no order.
    let submitted = WorkState::Submitted {
        seq: 8,
        request_id: "r".into(),
    };
    assert!(decide("demo", &inside, &submitted, &quiet).hint.is_some());
    // Open conflicts: inside without hint.
    let conflicts = WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    };
    assert_eq!(
        decide("demo", &inside, &conflicts, &quiet),
        WriteDecision::allow()
    );

    // With an order: only inside, and on a member only once the host is quiet.
    assert_eq!(
        decide("demo", &inside, &active(), &quiet),
        WriteDecision::allow()
    );
    assert!(!decide("demo", &inside, &active(), &member(false)).allowed);
    assert!(!decide("demo", &outside, &active(), &quiet).allowed);
    // A service without the host gate blocks writes during an order.
    let stale = WriteFacts {
        stale_gate: true,
        ..member(true)
    };
    let refused = decide("demo", &inside, &active(), &stale);
    assert!(!refused.allowed);
    // N6-03: the hint names the restart of every se process.
    let hint = refused.hint.unwrap_or_default();
    assert!(hint.contains("alle se-Prozesse"), "{hint}");
    assert!(hint.contains("`se mcp`"), "{hint}");

    // Hub: an unconfirmed pair of the folder blocks it.
    let unconfirmed = [("src".to_string(), "Paarsperre belegt".to_string())];
    let hub = WriteFacts {
        is_hub: true,
        host_quiet: true,
        unconfirmed: &unconfirmed,
        stale_gate: false,
    };
    let refused = decide("demo", &inside, &active(), &hub);
    assert!(!refused.allowed);
    assert!(refused.hint.unwrap().contains("Paarsperre belegt"));
    let docs = path_facts("docs/a.md", &work, Change::Entry, false);
    assert!(decide("demo", &docs, &active(), &hub).allowed);

    // Submitting blocks the work folders and the rest.
    let submitting = WorkState::Submitting { seq: 7 };
    assert!(decide("demo", &inside, &submitting, &quiet)
        .hint
        .unwrap()
        .contains("Abgabe läuft"));
    assert!(!decide("demo", &outside, &submitting, &quiet).allowed);

    // `.se-project` only through the project tool.
    let data = path_facts(".se-project/project.json", &work, Change::Entry, false);
    assert!(!decide("demo", &data, &WorkState::Idle, &quiet).allowed);
}

#[test]
fn project_tree_changes_reach_into_and_beyond_work_folders() {
    let work = folders(&["src/core"]);
    let tree = path_facts("src", &work, Change::Tree, false);
    assert!(tree.reaches_work_folder && tree.reaches_outside);
    assert!(!decide("demo", &tree, &active(), &member(true)).allowed);
    assert!(decide("demo", &tree, &WorkState::Idle, &member(true))
        .hint
        .is_some());
    let root = path_facts("", &work, Change::Tree, false);
    assert!(root.project_data, "the project folder holds `.se-project`");
    let inner = path_facts("src/core/a", &work, Change::Tree, false);
    assert_eq!(inner.work_folder.as_deref(), Some("src/core"));
    assert!(!inner.reaches_outside);
}

#[test]
fn project_start_and_resolve_follow_the_work_state() {
    let submitted = WorkState::Submitted {
        seq: 1,
        request_id: "r".into(),
    };
    assert!(check_start(&submitted).is_err());
    assert!(check_start(&WorkState::Submitting { seq: 1 }).is_err());
    assert!(check_start(&active()).is_ok(), "a second start joins");
    let conflicts = WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    };
    assert!(check_start(&conflicts).is_ok());
    assert!(check_resolve(&active()).is_err());
    assert!(check_resolve(&conflicts).is_ok());
}

#[test]
fn project_work_folders_are_relative_unique_and_not_nested() {
    assert!(validate_work_folders(&folders(&[".", "src"]), false).is_err());
    assert_eq!(
        validate_work_folders(&folders(&["src/", "./docs"]), false).unwrap(),
        ["src", "docs"]
    );
    assert!(
        validate_work_folders(&folders(&["src", "SRC/x"]), true).is_err(),
        "Windows rule"
    );
    assert!(
        validate_work_folders(&folders(&["src", "SRC/x"]), false).is_ok(),
        "Linux rule"
    );
    assert!(validate_work_folders(&folders(&["../x"]), false).is_err());
    assert!(validate_work_folders(&folders(&["/abs"]), false).is_err());
    assert!(validate_work_folders(&folders(&[".se-project/x"]), false).is_err());
    assert_eq!(
        validate_work_folders(&folders(&["."]), false).unwrap(),
        ["."]
    );
    // The whole folder as work folder covers every path.
    let facts = path_facts("a/b", &folders(&["."]), Change::Entry, false);
    assert_eq!(facts.work_folder.as_deref(), Some("."));
}
