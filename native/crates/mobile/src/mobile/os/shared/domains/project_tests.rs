//! `project.*` on the Linux host (plan M10): the `list`/`status` round trip
//! and the `projects` event after `start`, in a project store below a
//! temporary folder. The project is a hub without members, so nothing is
//! signed for another device, no setup is written and no Share is reached.
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::{handle_in, Ctx};
use crate::mobile::{ApiError, HostSettings, Runtime};
use crate::project::{Env, ProjectKeys, ProjectRecord, ProjectShared, ProjectStore, Role};

/// Keys of the lone hub: these tests sign nothing and check no signature.
struct LoneHub;

impl ProjectKeys for LoneHub {
    fn own_id(&self) -> &str {
        "dev-hub"
    }

    fn own_public_key(&self) -> &str {
        ""
    }

    fn sign(&self, _bytes: &[u8]) -> String {
        String::new()
    }

    fn public_key(&self, _device_id: &str) -> Option<String> {
        None
    }
}

struct Fixture {
    rt: Runtime,
    ctx: Ctx,
    env: Env,
    id: String,
    _dir: tempfile::TempDir,
}

/// Removes what an order of the project may leave in the real app data
/// (setups under `sync/jobs/`, hub marks); a hub without members leaves
/// neither, so this only guards against a change of that.
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Ok(work) = self.env.store.work_file(&self.id) {
            let _ = crate::project::freeze::clear_hub_marks(&work);
        }
        if let Ok(setups) = crate::project::jobs::stored(&self.id) {
            for setup in setups {
                let _ = crate::syncjobs::remove(&setup.id);
            }
        }
    }
}

/// 32 lowercase hex digits: the process and the current time.
fn project_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let low = nanos & ((1u128 << 96) - 1);
    format!("{:08x}{low:024x}", std::process::id())
}

/// The hub project „Demo“ with the work folder `src`, stored in its own
/// project store.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().expect("fixture dir");
    for name in ["files", "cache", "own/src"] {
        std::fs::create_dir_all(dir.path().join(name)).expect("fixture dir");
    }
    let config = json!({
        "filesDir": dir.path().join("files"),
        "cacheDir": dir.path().join("cache"),
        "startDaemon": false,
    });
    let rt = Runtime::detached(HostSettings::parse(&config.to_string()).expect("settings"));
    let id = project_id();
    let mut shared = ProjectShared::new(id.clone(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    let record = ProjectRecord {
        id: id.clone(),
        name: "Demo".into(),
        root: dir.path().join("own").to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "dev-hub".into(),
        members: Vec::new(),
        shared: Some(shared),
    };
    let store = ProjectStore::at(dir.path().join("projects"));
    store.save(&record).expect("save project");
    let env = Env::new(store, Arc::new(LoneHub), Vec::new(), "PC");
    Fixture {
        rt,
        ctx: Ctx::given(env.clone()),
        env,
        id,
        _dir: dir,
    }
}

fn call(fx: &Fixture, method: &str, args: Value) -> Result<Value, ApiError> {
    handle_in(&fx.rt, &fx.ctx, method, &args)
        .unwrap_or_else(|| panic!("{method} is a bridge method"))
}

fn ok(result: Result<Value, ApiError>) -> Value {
    result.unwrap_or_else(|error| panic!("{}: {}", error.kind, error.message))
}

/// The `projects` events queued so far (other events are dropped).
fn projects_events(rt: &Runtime) -> usize {
    rt.hub()
        .poll(Duration::ZERO)
        .iter()
        .filter(|event| event["type"] == "projects")
        .count()
}

fn wait_done(rt: &Runtime, id: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let snapshot = rt
            .hub()
            .with(|state| state.tasks.get(id).map(|record| record.snapshot()))
            .expect("task exists");
        if matches!(
            snapshot["state"].as_str(),
            Some("done" | "failed" | "canceled")
        ) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "task {id} did not end: {snapshot}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn project_sync_task_bridge_list_and_status_round_trip() {
    let fx = fixture();
    let list = ok(call(&fx, "project.list", json!({})));
    let projects = list.as_array().expect("list is an array");
    assert_eq!(projects.len(), 1, "{list}");
    assert_eq!(projects[0]["id"], fx.id.as_str());
    assert_eq!(projects[0]["name"], "Demo");
    assert_eq!(projects[0]["role"], "hub");
    assert_eq!(projects[0]["state"], "idle");
    assert_eq!(projects[0]["work_folders"], json!(["src"]));
    assert_eq!(projects[0]["devices"], 1);
    // A hub answers at once (local); the name and the ID both find it.
    for name in ["Demo", fx.id.as_str()] {
        let answer = ok(call(&fx, "project.status", json!({ "project": name })));
        assert!(answer.get("taskId").is_none(), "{answer}");
        let status = &answer["status"];
        assert_eq!(status["id"], fx.id.as_str());
        assert_eq!(status["role"], "hub");
        assert_eq!(status["state"]["phase"], "idle");
        assert_eq!(status["work_folders"], json!(["src"]));
        assert_eq!(status["devices"], json!([]));
        assert_eq!(status["conflicts"], json!([]));
    }
    // Reading emits nothing: the page reloads both on `projects`.
    assert_eq!(projects_events(&fx.rt), 0);
    let unknown = call(&fx, "project.status", json!({ "project": "Anderes" }));
    assert_eq!(unknown.expect_err("unknown").kind, "project_failed");
    // The facade routes `project.*` here; `wait` stays with the MCP tool.
    let facade = |method: &str| crate::mobile::dispatch::dispatch(&fx.rt, method, &json!({}));
    assert_eq!(
        facade("project.status").expect_err("no `project`").kind,
        "invalid"
    );
    assert_eq!(
        facade("project.wait").expect_err("MCP only").kind,
        "unsupported"
    );
}

#[test]
fn project_sync_task_bridge_start_runs_as_task_and_emits_projects() {
    let fx = fixture();
    let empty = json!({ "project": "Demo", "goal": " ", "reason": "Fehler 12" });
    let refused = call(&fx, "project.start", empty).expect_err("empty goal");
    assert_eq!(refused.kind, "invalid");
    assert_eq!(projects_events(&fx.rt), 0, "no task, no change");
    let order = json!({ "project": "Demo", "goal": "Parser", "reason": "Fehler 12" });
    let started = ok(call(&fx, "project.start", order));
    let task = started["taskId"].as_str().expect("start is a task");
    let end = wait_done(&fx.rt, task);
    assert_eq!(end["state"], "done", "{end}");
    assert_eq!(end["kind"], "project");
    let report = &end["result"];
    assert_eq!(report["joined"], false);
    assert_eq!(report["state"]["phase"], "active");
    assert_eq!(report["state"]["goal"], "Parser");
    assert_eq!(report["state"]["reason"], "Fehler 12");
    assert_eq!(report["pairs"], json!([]));
    assert_eq!(projects_events(&fx.rt), 1, "one `projects` after the start");
    // `status` and `list` show the order.
    let status = ok(call(&fx, "project.status", json!({ "project": "Demo" })));
    assert_eq!(status["status"]["state"]["phase"], "active");
    assert_eq!(status["status"]["state"]["goal"], "Parser");
    let list = ok(call(&fx, "project.list", json!({})));
    assert_eq!(list[0]["state"], "active");
    assert_eq!(list[0]["goal"], "Parser");
    assert_eq!(projects_events(&fx.rt), 0, "reading emits nothing");
}
