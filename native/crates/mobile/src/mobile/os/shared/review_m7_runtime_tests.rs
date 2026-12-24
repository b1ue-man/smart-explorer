//! Deterministic unit tests for M7 runtime fixes (`R2-4-003`, `R2-4-017`,
//! `R2-4-018` #1, `R2-4-023` #1).
use super::config::HostSettings;
use super::dispatch::dispatch;
use super::fs_edit::preview_touches_vault;
use super::fs_list::{is_listing_read_only, require_writable};
use super::location::{zip_location, Loc};
use super::runtime::Runtime;
use super::text_view::OpenDoc;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn detached_runtime() -> (tempfile::TempDir, Runtime) {
    let dir = tempfile::tempdir().expect("tempdir");
    let files = dir.path().join("files");
    let cache = dir.path().join("cache");
    std::fs::create_dir_all(&files).expect("files");
    std::fs::create_dir_all(&cache).expect("cache");
    let cfg = json!({ "filesDir": files, "cacheDir": cache, "startDaemon": false });
    let settings = HostSettings::parse(&cfg.to_string()).expect("settings");
    (dir, Runtime::detached(settings))
}

#[test]
fn review_r2_4_003_purge_vault_site_evicts_cleartext_text_docs_and_keeps_other_docs() {
    let (dir, rt) = detached_runtime();
    let plain_file = dir.path().join("plain.txt");
    std::fs::write(&plain_file, b"oeffentlich\nzeile 2\n").expect("write plain");

    let site = "abcdef0123456789abcdef0123456789";
    let vault_loc = Loc::parse(&format!("vault://{site}/Geheim.txt")).expect("vault loc");
    let local_loc = Loc::parse(&plain_file.to_string_lossy()).expect("local loc");

    let vault_doc = OpenDoc::new_at(
        crate::textview::open_local(&plain_file).expect("open doc 1"),
        "Geheim.txt",
        Some(vault_loc),
    );
    let local_doc = OpenDoc::new_at(
        crate::textview::open_local(&plain_file).expect("open doc 2"),
        "plain.txt",
        Some(local_loc),
    );
    let vault_id = rt.inner.texts.insert(vault_doc);
    let local_id = rt.inner.texts.insert(local_doc);
    assert_eq!(rt.inner.texts.ids().len(), 2);

    rt.purge_vault_site(site);
    assert!(
        rt.inner.texts.get(&vault_id).is_err(),
        "vault text document must be evicted on vault lock"
    );
    assert!(
        rt.inner.texts.get(&local_id).is_ok(),
        "non-vault text document must remain open"
    );
}

#[test]
fn review_r2_4_017_and_018_folder_preview_privacy_and_read_only_locations() {
    let (dir, rt) = detached_runtime();
    let src_dir = dir.path().join("src_folder");
    let dst_dir = dir.path().join("dst_folder");
    std::fs::create_dir_all(&src_dir).expect("src");
    std::fs::create_dir_all(&dst_dir).expect("dst");
    std::fs::write(src_dir.join("sichtbar.txt"), b"hallo").expect("seed file");

    let local_args = json!({
        "sources": [src_dir.to_string_lossy()],
        "targetDir": dst_dir.to_string_lossy(),
    });
    assert!(
        !preview_touches_vault(&local_args),
        "non-vault folder preview must not redact file names"
    );
    let site = "0123456789abcdef0123456789abcdef";
    assert!(preview_touches_vault(&json!({
        "sources": [format!("vault://{site}/Ordner")],
        "targetDir": dst_dir.to_string_lossy(),
    })));
    assert!(preview_touches_vault(&json!({
        "sources": [src_dir.to_string_lossy()],
        "targetDir": format!("vault://{site}/Ziel"),
    })));

    let preview = dispatch(&rt, "fs.folderPreview", &local_args).expect("start folderPreview");
    let task_id = preview["taskId"].as_str().expect("taskId");
    let is_private = rt.hub().read(|state| {
        state
            .tasks
            .get(task_id)
            .expect("folder-preview task")
            .is_private()
    });
    assert!(!is_private, "local folderPreview task must keep names visible");

    // Read-only contract checks (`R2-4-018` #1): Zip, Project, Trash, and Share virtual root.
    let local_backend = crate::vfs::LocalBackend::new("/");
    let local_loc = Loc::parse(&dst_dir.to_string_lossy()).expect("local loc");
    let zip_loc = Loc::parse(&zip_location("/tmp/archive.zip")).expect("zip loc");
    let project_loc = Loc::parse("project://Demo/").expect("project loc");
    let trash_loc = Loc::parse("trash:///").expect("trash loc");
    let share_root = Loc::parse("share://direct/c1/").expect("share root");

    assert!(!is_listing_read_only(&local_loc, &local_backend));
    assert!(is_listing_read_only(&zip_loc, &local_backend));
    assert!(is_listing_read_only(&project_loc, &local_backend));
    assert!(is_listing_read_only(&trash_loc, &local_backend));
    assert!(is_listing_read_only(&share_root, &local_backend));

    assert!(require_writable(&local_loc).is_ok());
    assert_eq!(require_writable(&zip_loc).expect_err("zip ro").kind, "permission");
    assert_eq!(
        require_writable(&project_loc).expect_err("project ro").kind,
        "permission"
    );
    assert!(require_writable(&trash_loc).is_err());
}

#[test]
fn review_r2_4_023_hub_read_and_throttled_progress_avoid_spurious_wakeups() {
    let (_dir, rt) = detached_runtime();
    let cancel = Arc::new(AtomicBool::new(false));
    let task_id = rt
        .hub()
        .with(|state| state.tasks.create("transfer", "Kopieren".into(), cancel, 1_000));
    // Drain the initial creation event so the queue starts empty and last_emit is stamped.
    let initial = rt.hub().poll(Duration::from_millis(5));
    assert_eq!(initial.len(), 1);

    let rt_waiter = rt.clone();
    let waiter = std::thread::spawn(move || {
        let start = Instant::now();
        let events = rt_waiter.hub().poll(Duration::from_millis(350));
        (start.elapsed(), events)
    });

    std::thread::sleep(Duration::from_millis(30));
    // Read-only queries and throttled progress within EMIT_INTERVAL (250 ms) must not wake `poll`
    // with an empty event batch, while `emit` after 120 ms wakes it immediately (< 250 ms).
    let listed = dispatch(&rt, "task.list", &json!({})).expect("task.list");
    assert_eq!(listed.as_array().map(Vec::len), Some(1));
    rt.hub().with(|state| {
        if let Some(record) = state.tasks.get_mut(&task_id) {
            record.progress((64, 1024, 0, 1), Instant::now());
        }
    });

    std::thread::sleep(Duration::from_millis(90));
    rt.emit(json!({ "type": "ping" }));

    let (elapsed, events) = waiter.join().expect("join waiter");
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_millis(320),
        "poll should sleep through read/throttled progress and wake promptly on emit: {elapsed:?}"
    );
    assert!(events.iter().any(|ev| ev["type"] == "ping"));
}
