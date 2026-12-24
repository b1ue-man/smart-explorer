//! K44 of the vault plan: `fs.fetch`, `fs.open` and `fs.materialize` never
//! put a cleartext copy of a vault file below the app cache; the app opens
//! vault files through the document provider (`vault_use_provider`).
use super::super::config::HostSettings;
use super::super::dispatch::dispatch;
use super::super::runtime::Runtime;
use serde_json::json;
use std::path::Path;

/// Every file name below `dir`.
fn names(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            out.push(entry.file_name().to_string_lossy().into_owned());
            if path.is_dir() {
                out.extend(names(&path));
            }
        }
    }
    out
}

#[test]
fn vault_task_android_fetch_rejects_vault() {
    let dir = tempfile::tempdir().expect("temp dir");
    let files = dir.path().join("files");
    let cache = dir.path().join("cache");
    for path in [&files, &cache] {
        std::fs::create_dir_all(path).expect("fixture dir");
    }
    let config = json!({ "filesDir": files, "cacheDir": cache, "startDaemon": false });
    let settings = HostSettings::parse(&config.to_string()).expect("settings");
    let rt = Runtime::detached(settings);
    let site = "0123456789abcdef0123456789abcdef";
    for location in [
        format!("vault://{site}/Geheim/Plan.txt"),
        "vault://Mein Tresor/Plan.txt".to_string(),
    ] {
        for (method, args) in [
            ("fs.fetch", json!({ "location": location })),
            ("fs.open", json!({ "location": location })),
            ("fs.materialize", json!({ "locations": [location] })),
        ] {
            let error = dispatch(&rt, method, &args).expect_err(method);
            assert_eq!(
                error.kind,
                crate::vault::USE_PROVIDER_CODE,
                "{method} {location}"
            );
        }
    }
    let cached = names(&cache);
    assert!(
        !cached.iter().any(|name| name.contains("Plan")),
        "no copy below the cache: {cached:?}"
    );
    // A local file keeps opening directly, as before.
    let local = files.join("frei.txt");
    std::fs::write(&local, b"frei").expect("local file");
    let opened = dispatch(
        &rt,
        "fs.open",
        &json!({ "location": local.to_string_lossy() }),
    )
    .expect("local open");
    assert_eq!(opened["localPath"], local.to_string_lossy().as_ref());
}

fn wait_task(rt: &Runtime, id: &str) -> serde_json::Value {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let snapshot = rt
            .hub()
            .read(|state| state.tasks.get(id).map(|record| record.snapshot()))
            .expect("task exists");
        let state = snapshot["state"].as_str().unwrap_or_default();
        if matches!(state, "done" | "failed" | "canceled") {
            return snapshot;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "task {id} did not finish: {snapshot}"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn review_r2_4_001_edits_save_error_propagates_and_deduplicates_dirty_announcements() {
    let dir = tempfile::tempdir().expect("temp dir");
    let files = dir.path().join("files");
    let cache = dir.path().join("cache");
    for path in [&files, &cache] {
        std::fs::create_dir_all(path).expect("fixture dir");
    }
    let config = json!({ "filesDir": files, "cacheDir": cache, "startDaemon": false });
    let settings = HostSettings::parse(&config.to_string()).expect("settings");
    let rt = Runtime::detached(settings);

    let copy = cache.join("open").join("e-1").join("plan.txt");
    std::fs::create_dir_all(copy.parent().expect("copy dir")).expect("create copy dir");
    std::fs::write(&copy, b"v1").expect("write copy");

    // Obstruct `edits.json` with a directory so `write_private_atomic` fails deterministically.
    let edits_path = super::store::register_path(&rt);
    std::fs::create_dir_all(&edits_path).expect("obstruct edits.json");
    let record = super::store::EditRecord {
        edit_id: "e-1".into(),
        location: "sftp://u@nas:22/plan.txt".into(),
        local_path: copy.to_string_lossy().into_owned(),
        name: "plan.txt".into(),
        remote_mtime_ms: 100,
        local_mtime_ms: 1,
        local_size: 1,
        notified: false,
    };
    let save_err = super::store::update(&rt, |records| records.push(record.clone()));
    assert!(
        save_err.is_err(),
        "failed edits.json write must propagate Err instead of silently succeeding"
    );

    // Even when `notified = true` could not be persisted to `edits.json`, repeated
    // evaluations of the same modified `(edit_id, mtime, size)` state announce only once.
    let (_, _, first_announce) = super::evaluate_records(&rt, &mut vec![record.clone()]);
    assert!(first_announce, "first dirty observation must announce");
    let (_, _, second_announce) = super::evaluate_records(&rt, &mut vec![record.clone()]);
    assert!(
        !second_announce,
        "identical unpersisted dirty state must not re-emit edits in a loop"
    );

    // A genuinely new modification changes `(mtime, size)` and announces once again.
    std::fs::write(&copy, b"v2-updated-content").expect("modify copy");
    let (_, _, third_announce) = super::evaluate_records(&rt, &mut vec![record.clone()]);
    assert!(third_announce, "new file content must announce again");
    let (_, _, fourth_announce) = super::evaluate_records(&rt, &mut vec![record]);
    assert!(!fourth_announce, "new state is deduplicated after announcement");
}

#[test]
fn review_r2_4_018_upload_edit_overwrite_stages_reports_progress_and_handles_missing_remote() {
    let dir = tempfile::tempdir().expect("temp dir");
    let files = dir.path().join("files");
    let cache = dir.path().join("cache");
    let remote = dir.path().join("remote");
    for path in [&files, &cache, &remote] {
        std::fs::create_dir_all(path).expect("fixture dir");
    }
    let config = json!({ "filesDir": files, "cacheDir": cache, "startDaemon": false });
    let settings = HostSettings::parse(&config.to_string()).expect("settings");
    let rt = Runtime::detached(settings);

    let target = remote.join("notiz.txt");
    std::fs::write(&target, b"alt").expect("seed remote");
    let target_meta = std::fs::metadata(&target).expect("stat remote");
    let remote_mtime_ms = target_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(1000, |d| d.as_millis() as i64);

    let copy = cache.join("open").join("e-up").join("notiz.txt");
    std::fs::create_dir_all(copy.parent().expect("copy dir")).expect("create copy dir");
    let updated_bytes = b"neuer-inhalt-fuer-staged-upload";
    std::fs::write(&copy, updated_bytes).expect("write edited copy");
    let (local_mtime_ms, local_size) = super::store::file_state(&copy).unwrap_or((1, 2));

    let record = super::store::EditRecord {
        edit_id: "e-up".into(),
        location: target.to_string_lossy().into_owned(),
        local_path: copy.to_string_lossy().into_owned(),
        name: "notiz.txt".into(),
        remote_mtime_ms,
        local_mtime_ms: local_mtime_ms.saturating_sub(10),
        local_size: local_size.saturating_sub(1),
        notified: false,
    };
    super::store::save(&rt, &[record]).expect("seed edits.json");

    // Delete destination after open: `!force` reports a conflict, `force: true` recreates via staging.
    std::fs::remove_file(&target).expect("delete destination");
    let task_conflict = dispatch(
        &rt,
        "fs.uploadEdit",
        &json!({ "editId": "e-up", "overwrite": true, "force": false }),
    )
    .expect("start conflict upload");
    let snap_conflict = wait_task(&rt, task_conflict["taskId"].as_str().expect("taskId"));
    assert_eq!(snap_conflict["state"], "failed");
    assert!(
        snap_conflict["message"]
            .as_str()
            .is_some_and(|msg| msg.contains("gelöscht")),
        "{snap_conflict}"
    );
    assert_eq!(snap_conflict["result"]["conflict"], true);
    assert!(!target.exists());

    let task_forced = dispatch(
        &rt,
        "fs.uploadEdit",
        &json!({ "editId": "e-up", "overwrite": true, "force": true }),
    )
    .expect("start forced upload");
    let snap_forced = wait_task(&rt, task_forced["taskId"].as_str().expect("taskId"));
    assert_eq!(snap_forced["state"], "done", "{snap_forced}");
    assert_eq!(std::fs::read(&target).expect("read recreated"), updated_bytes);
    assert_eq!(snap_forced["doneBytes"], updated_bytes.len() as u64);
    assert_eq!(snap_forced["doneItems"], 1);
}
