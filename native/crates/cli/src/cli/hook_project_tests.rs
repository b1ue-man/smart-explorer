//! The Project Sync part of `se hook` (plan 2026-12-08 C4 „Stellen
//! Host-Hooks“, „Fehlerverhalten“, C6, M7) against a project in a temporary
//! project list; nothing outside the temporary folder is written.
use super::super::hook_policy::{Decision, HookHost};
use super::super::{decide_input, Lockdown};
use super::stop::{stop_in, MAX_STOP_BLOCKS};
use super::{block_output, guarded, post_tool_use_in, pre_tool_use_in, stop_allowed_output};
use crate::project::{self, ProjectRecord, ProjectStore, WorkState};
use serde_json::{json, Value};
use std::path::PathBuf;

const ID: &str = "0123456789abcdef0123456789abcdef";
const SE: &str = "mcp__plugin_smart-explorer_se__";
const CODEX_SE: &str = "mcp__smart-explorer__";

/// Project `Demo` with the work folder `src`, this device its hub.
struct Fixture {
    _dir: tempfile::TempDir,
    store: ProjectStore,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("demo");
        std::fs::create_dir_all(root.join("src")).unwrap();
        let store = ProjectStore::at(dir.path().join("projects"));
        let record: ProjectRecord = serde_json::from_value(json!({
            "id": ID, "name": "Demo", "root": root.to_string_lossy(), "role": "hub",
            "hub_device_id": "dev-hub",
            "shared": {"id": ID, "name": "Demo", "hub_device_id": "dev-hub", "work_folders": ["src"]}
        }))
        .unwrap();
        store.save(&record).unwrap();
        Self {
            _dir: dir,
            store,
            root,
        }
    }

    /// Sets the work state as the engine does; the share host counts as
    /// quiet for order 7. Conflicts after an order keep its key (`submit`,
    /// the hub's reply), others get one of their own (a background run); an
    /// order binds the sessions that called `project start` (`start`), a
    /// submit without a running order those of the submit and of the open
    /// conflicts (`submit`, R32-N-01). The engine's calls of these steps are
    /// tested in `engine/project/os/shared/session_marks_tests.rs`.
    fn set_state(&self, state: WorkState) {
        self.store
            .update_work(ID, |work| {
                let now = project::now_ms();
                let order = work.order_key();
                let was_open = matches!(work.state, WorkState::Conflicts { .. });
                if let (None, WorkState::Submitting { seq } | WorkState::Submitted { seq, .. }) =
                    (work.state.order_seq(), &state)
                {
                    work.bind_submitting(*seq, now);
                }
                work.state = state;
                work.host_quiet_seq = Some(7);
                work.key_conflicts(order, was_open);
                if let Some(seq) = work.state.order_seq() {
                    work.bind_starting(seq, now);
                }
                Ok(())
            })
            .unwrap();
    }

    fn path(&self, parts: &[&str]) -> String {
        let mut path = self.root.clone();
        for part in parts {
            path.push(part);
        }
        path.to_string_lossy().into_owned()
    }

    fn sessions(&self) -> Vec<String> {
        let work = self.store.work_file(ID).unwrap();
        work.sessions
            .into_iter()
            .map(|mark| mark.session_id)
            .collect()
    }

    fn call(&self, event: &str, session: &str, tool: &str, tool_input: Value) -> Value {
        json!({
            "session_id": session, "transcript_path": "", "cwd": self.root.to_string_lossy(),
            "permission_mode": "default", "hook_event_name": event, "tool_name": tool,
            "tool_input": tool_input, "tool_use_id": format!("toolu_{session}")
        })
    }

    fn pre(&self, host: HookHost, session: &str, tool: &str, tool_input: Value) -> Option<String> {
        let input = self.call("PreToolUse", session, tool, tool_input);
        pre_tool_use_in(&self.store, host, &input).unwrap()
    }

    fn post(&self, host: HookHost, session: &str, tool: &str, tool_input: Value) -> Option<String> {
        let mut input = self.call("PostToolUse", session, tool, tool_input);
        input["tool_response"] = json!({"success": true});
        post_tool_use_in(&self.store, host, &input).unwrap()
    }

    /// `project <action>` of the se plugin in Claude Code.
    fn action(&self, session: &str, action: &str) {
        let tool_input = json!({
            "action": action, "project": "Demo", "goal": "Ziel", "reason": "Grund"
        });
        let mut input = self.call("PreToolUse", session, &format!("{SE}project"), tool_input);
        input["mcp_server"] = json!({"name": "plugin:smart-explorer:se", "source": "plugin"});
        assert_eq!(
            pre_tool_use_in(&self.store, HookHost::Claude, &input).unwrap(),
            None
        );
    }

    /// One stop of `session`; `turn` makes each stop its own event.
    fn stop(&self, session: &str, turn: usize) -> Option<String> {
        stop_in(&self.store, &stop_input(session, turn)).unwrap()
    }
}

fn stop_input(session: &str, turn: usize) -> Value {
    json!({
        "session_id": session, "transcript_path": "", "cwd": "/", "permission_mode": "default",
        "hook_event_name": "Stop", "stop_hook_active": turn > 1,
        "last_assistant_message": format!("Antwort {turn}")
    })
}

fn active() -> WorkState {
    order(7)
}

fn order(seq: i64) -> WorkState {
    WorkState::Active {
        seq,
        goal: "Ziel".into(),
        reason: "Grund".into(),
        since_ms: 1,
    }
}

#[test]
fn project_sync_task_hook_stop_holds_only_taking_part_sessions() {
    let f = Fixture::new();
    f.action("s-start", "start");
    f.set_state(active());
    // Reading in the project folder does not make a session take part.
    let read = json!({"file_path": f.path(&["src", "a.rs"])});
    assert_eq!(f.pre(HookHost::Claude, "s-reader", "Read", read), None);
    let reason = f.stop("s-start", 1).expect("the starting session is held");
    assert!(
        reason.starts_with("Demo: Arbeitsauftrag „Ziel“ ist aktiv"),
        "{reason}"
    );
    assert!(reason.contains("`project submit`") && reason.contains("`project wait`"));
    assert_eq!(
        block_output(&reason),
        json!({"decision": "block", "reason": reason})
    );
    for session in ["s-other", "s-reader"] {
        assert_eq!(f.stop(session, 1), None, "{session}");
    }
    // A stop that is allowed: Claude Code reads nothing, Codex `{}`.
    assert_eq!(stop_allowed_output(HookHost::Claude), None);
    assert_eq!(stop_allowed_output(HookHost::Codex), Some(json!({})));
    // `Submitting` holds like `Active`; `Submitted` and a resolve waiting
    // for the hub let the session stop and keep its mark.
    f.set_state(WorkState::Submitting { seq: 7 });
    assert!(f.stop("s-start", 2).unwrap().contains("Abgabe"));
    f.set_state(WorkState::Submitted {
        seq: 7,
        request_id: "r1".into(),
    });
    assert_eq!(f.stop("s-start", 3), None);
    f.set_state(WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: true,
    });
    assert_eq!(f.stop("s-start", 4), None);
    assert!(f.sessions().contains(&"s-start".to_string()));
    f.set_state(WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    });
    assert!(f.stop("s-start", 5).unwrap().contains("`project resolve`"));
    // Without an order the mark goes; the next order notes its own sessions.
    f.set_state(WorkState::Idle);
    assert_eq!(f.stop("s-start", 6), None);
    assert!(f.sessions().is_empty());
    f.set_state(active());
    assert_eq!(f.stop("s-start", 7), None);

    // Tor 2 R3-B-01: a mark belongs to its order. `s-old` took part in
    // order 7 and did not stop before the order ended; a new order started
    // elsewhere (CLI, window) does not hold it, nor do the conflicts of a
    // background run; a session that resolves those is held by them.
    f.action("s-old", "submit");
    f.set_state(WorkState::Idle);
    f.set_state(order(8));
    assert_eq!(f.stop("s-old", 1), None);
    assert!(!f.sessions().contains(&"s-old".to_string()));
    f.action("s-old", "submit");
    f.set_state(WorkState::Idle);
    f.set_state(WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    });
    assert_eq!(f.stop("s-old", 2), None);
    f.action("s-fix", "resolve");
    assert!(f.stop("s-fix", 1).unwrap().contains("`project resolve`"));
    // The name is read trimmed, as the tool reads it (R3-N-07).
    f.set_state(WorkState::Idle);
    let mut input = f.call(
        "PreToolUse",
        "s-trim",
        &format!("{SE}project"),
        json!({"action": "start", "project": " Demo ", "goal": "Ziel", "reason": "Grund"}),
    );
    input["mcp_server"] = json!({"name": "plugin:smart-explorer:se", "source": "plugin"});
    assert_eq!(
        pre_tool_use_in(&f.store, HookHost::Claude, &input).unwrap(),
        None
    );
    f.set_state(order(9));
    assert!(f.stop("s-trim", 1).is_some());

    // Tor 2 R32-N-01: `submit` without a running order. From `Conflicts`
    // the conflicts that submit leaves hold the session; from `Idle` its
    // running submit does.
    let conflicts = || WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    };
    f.set_state(WorkState::Idle);
    f.set_state(conflicts());
    f.action("s-again", "submit");
    f.set_state(WorkState::Submitting { seq: 20 });
    f.set_state(conflicts());
    assert!(f.stop("s-again", 1).unwrap().contains("`project resolve`"));
    f.set_state(WorkState::Idle);
    f.action("s-idle", "submit");
    f.set_state(WorkState::Submitting { seq: 30 });
    assert!(f.stop("s-idle", 1).unwrap().contains("Abgabe"));
}

#[test]
fn project_sync_task_hook_sessions_take_part_by_writes() {
    let f = Fixture::new();
    f.set_state(active());
    let inside = f.path(&["src", "a.rs"]);
    f.pre(
        HookHost::Claude,
        "s-write",
        "Write",
        json!({"file_path": inside, "content": "x"}),
    );
    f.pre(
        HookHost::Claude,
        "s-multi",
        "MultiEdit",
        json!({"file_path": inside, "edits": []}),
    );
    let patch = "*** Begin Patch\n*** Update File: src/c.rs\n@@\n-a\n+b\n*** End Patch";
    f.pre(
        HookHost::Codex,
        "s-patch",
        "apply_patch",
        json!({"command": patch}),
    );
    let outside = json!({"file_path": f.path(&["README.md"]), "content": "x"});
    let refusal = f
        .pre(HookHost::Claude, "s-out", "Write", outside)
        .expect("refused");
    assert!(refusal.contains("läuft ein Arbeitsauftrag"), "{refusal}");
    // Claude Code: an se write counts through the MCP server's note under the
    // tool call ID, also with a relative target; without a note it does not.
    project::calls::note_call(&f.store, "toolu_s-se", ID).unwrap();
    let relative = json!({"target": "src/rel.txt", "content": "x"});
    let se_write = format!("{SE}write");
    assert_eq!(
        f.post(HookHost::Claude, "s-se", &se_write, relative.clone()),
        None
    );
    assert_eq!(project::calls::take_call(&f.store, "toolu_s-se"), None);
    assert_eq!(
        f.post(HookHost::Claude, "s-se2", &se_write, relative.clone()),
        None
    );
    let absolute = json!({"target": inside, "content": "x"});
    f.pre(
        HookHost::Claude,
        "s-claude-abs",
        &se_write,
        absolute.clone(),
    );
    // Codex sends no ID: an absolute or `project://` target counts, a
    // relative one does not.
    let codex_write = format!("{CODEX_SE}write");
    f.pre(HookHost::Codex, "s-cx-rel", &codex_write, relative);
    f.pre(HookHost::Codex, "s-cx-abs", &codex_write, absolute);
    let locator = json!({"target": "project://Demo/src/p.txt", "content": "x"});
    f.pre(HookHost::Codex, "s-cx-prj", &codex_write, locator);
    let mut sessions = f.sessions();
    sessions.sort();
    assert_eq!(
        sessions,
        ["s-cx-abs", "s-cx-prj", "s-multi", "s-patch", "s-se", "s-write"]
    );
    for session in ["s-write", "s-se", "s-cx-prj"] {
        assert!(f.stop(session, 1).is_some(), "{session}");
    }
    for session in ["s-out", "s-se2", "s-claude-abs", "s-cx-rel"] {
        assert_eq!(f.stop(session, 1), None, "{session}");
    }
    // Without an active order a write makes nobody take part.
    f.set_state(WorkState::Idle);
    f.pre(
        HookHost::Claude,
        "s-idle",
        "Write",
        json!({"file_path": inside}),
    );
    assert!(!f.sessions().contains(&"s-idle".to_string()));
}

#[test]
fn project_sync_task_hook_wait_frees_one_stop_and_blocks_are_limited() {
    let f = Fixture::new();
    f.set_state(active());
    f.action("s", "start");
    f.action("s", "wait");
    assert_eq!(f.stop("s", 1), None);
    assert!(f.stop("s", 2).is_some());
    // A project action starts the count again; after MAX_STOP_BLOCKS blocks
    // one stop passes, then the session is held again.
    f.action("s", "resolve");
    let mut turn = 10;
    for _ in 0..MAX_STOP_BLOCKS {
        turn += 1;
        assert!(f.stop("s", turn).is_some(), "turn {turn}");
    }
    assert_eq!(f.stop("s", turn + 1), None);
    assert!(f.stop("s", turn + 2).is_some());
    // The second copy of one stop event (plugin and managed hook) gets the
    // same answer without counting or using up a free stop.
    f.action("s", "submit");
    let event = stop_input("s", 100);
    let first = stop_in(&f.store, &event).unwrap();
    assert!(first.is_some());
    assert_eq!(stop_in(&f.store, &event).unwrap(), first);
    let blocks = f.store.work_file(ID).unwrap().sessions[0].stop_blocks;
    assert_eq!(blocks, 1);
    f.action("s", "wait");
    let event = stop_input("s", 101);
    assert_eq!(stop_in(&f.store, &event).unwrap(), None);
    assert_eq!(stop_in(&f.store, &event).unwrap(), None);
    assert!(f.stop("s", 102).is_some());
}

#[test]
fn project_sync_task_hook_unreadable_state_allows_tool_and_stop() {
    let f = Fixture::new();
    f.set_state(active());
    f.action("s", "start");
    let work = f.store.dir().join(format!("{ID}.work.json"));
    std::fs::write(&work, b"{ not json").unwrap();
    let outside = f.call(
        "PreToolUse",
        "s",
        "Write",
        json!({"file_path": f.path(&["README.md"])}),
    );
    let pre = || pre_tool_use_in(&f.store, HookHost::Claude, &outside);
    assert!(pre().is_err());
    assert_eq!(guarded("PreToolUse", pre), None);
    assert_eq!(
        guarded("Stop", || stop_in(&f.store, &stop_input("s", 1))),
        None
    );
    // A panic in the project part is no decision either.
    assert_eq!(
        guarded::<String>("Test", || panic!("project part fails")),
        None
    );
}

#[test]
fn project_sync_task_hook_post_tool_use_hint_after_write_without_order() {
    let f = Fixture::new();
    let inside = json!({"file_path": f.path(&["src", "a.rs"]), "content": "x"});
    let reason = f
        .post(HookHost::Claude, "s", "Write", inside.clone())
        .expect("hint after the write");
    assert!(
        reason.starts_with(
            "Änderung ausgeführt. Project Sync: Kein Arbeitsauftrag aktiv in Projekt `Demo`"
        ),
        "{reason}"
    );
    assert_eq!(block_output(&reason)["decision"], "block");
    let patch = "*** Begin Patch\n*** Add File: src/n.rs\n+x\n*** End Patch";
    let codex = f.post(
        HookHost::Codex,
        "s",
        "apply_patch",
        json!({"command": patch}),
    );
    assert!(codex.is_some_and(|reason| reason.starts_with("Änderung ausgeführt.")));
    let outside = json!({"file_path": f.path(&["README.md"]), "content": "x"});
    assert_eq!(f.post(HookHost::Claude, "s", "Write", outside), None);
    // A failed write of Claude Code (an error text as `tool_response`)
    // changed nothing: no hint (Tor 2 R3-N-04).
    let mut failed = f.call("PostToolUse", "s", "Write", inside.clone());
    failed["tool_response"] = json!("Error: file not found");
    assert_eq!(
        post_tool_use_in(&f.store, HookHost::Claude, &failed).unwrap(),
        None
    );
    // Open conflicts: writing there resolves them, without the hint (B-21).
    f.set_state(WorkState::Conflicts {
        conflicts: Vec::new(),
        waiting_for_hub: false,
    });
    assert_eq!(f.post(HookHost::Claude, "s", "Write", inside.clone()), None);
    f.set_state(active());
    assert_eq!(f.post(HookHost::Claude, "s", "Write", inside), None);
}

#[test]
fn project_sync_task_hook_refuses_outside_work_folders_with_lockdown_off() {
    let f = Fixture::new();
    f.set_state(active());
    let input = f.call(
        "PreToolUse",
        "s",
        "Write",
        json!({"file_path": f.path(&["README.md"]), "content": "x"}),
    );
    let bytes = serde_json::to_vec(&input).unwrap();
    let project = pre_tool_use_in(&f.store, HookHost::Claude, &input).unwrap();
    let reason = project.clone().expect("refused");
    let read = Ok(bytes.len());
    assert_eq!(
        decide_input(HookHost::Claude, &Lockdown::Off, project, &read, &bytes),
        Decision::Deny(reason)
    );
    assert_eq!(
        decide_input(HookHost::Claude, &Lockdown::Off, None, &read, &bytes),
        Decision::Allow
    );
    let notebook = json!({"notebook_path": f.path(&["n.ipynb"])});
    assert!(f
        .pre(HookHost::Claude, "s", "NotebookEdit", notebook)
        .is_some());
    // `.se-project` changes only through the project actions.
    let shared = json!({"file_path": f.path(&[".se-project", "project.json"])});
    assert!(f.pre(HookHost::Claude, "s", "Edit", shared).is_some());
}

#[test]
fn project_sync_task_hook_without_project_reads_only_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let cwd = dir.path().to_string_lossy().into_owned();
    let write = |event: &str, tool: &str| {
        json!({"session_id": "s", "cwd": cwd, "hook_event_name": event, "tool_name": tool,
            "tool_input": {"file_path": dir.path().join("a").to_string_lossy(), "action": "start",
                "project": "Demo", "target": "/x"},
            "tool_use_id": "toolu_x"})
    };
    for host in [HookHost::Claude, HookHost::Codex] {
        for tool in ["Write", "apply_patch", "mcp__smart-explorer__write"] {
            let pre = pre_tool_use_in(&store, host, &write("PreToolUse", tool)).unwrap();
            assert_eq!(pre, None, "{tool}");
            let post = post_tool_use_in(&store, host, &write("PostToolUse", tool)).unwrap();
            assert_eq!(post, None, "{tool}");
        }
        let project = format!("{SE}project");
        assert_eq!(
            pre_tool_use_in(&store, host, &write("PreToolUse", &project)).unwrap(),
            None
        );
    }
    assert_eq!(stop_in(&store, &stop_input("s", 1)).unwrap(), None);
    assert!(!store.dir().exists());
}
