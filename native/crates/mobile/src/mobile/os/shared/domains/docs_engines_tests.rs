//! Unit tests for iterative `docs_engines::delete_with_fs` (`R2-4-023`) and
//! root/device revocation helpers (`R2-4-005`).
use super::*;
use crate::mobile::domains::docs_revoke;

#[test]
fn review_r2_4_023_docs_delete_traverses_deep_trees_iteratively_and_enforces_read_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let backing = dir.path().join("backing");
    let cache_dir = dir.path().join("cache");
    std::fs::create_dir_all(&backing).expect("backing dir");
    std::fs::create_dir_all(&cache_dir).expect("cache dir");

    // Build a 64-level nested directory hierarchy with files along the path.
    let mut cursor = backing.join("deep");
    for level in 0..64 {
        std::fs::create_dir_all(&cursor).expect("create level");
        std::fs::write(cursor.join(format!("f-{level}.txt")), b"payload").expect("write leaf");
        cursor = cursor.join(format!("d{level}"));
    }
    std::fs::create_dir_all(&cursor).expect("deepest dir");
    std::fs::write(cursor.join("bottom.txt"), b"bottom").expect("write bottom");

    let cache = crate::mount::prepare_spool_root(&cache_dir).expect("spool root");
    let id = EngineKey::Root(RootId::GDrive).mount_id().expect("mount id");
    let _lease = CacheLease::acquire(&cache, &id).expect("cache lease");
    let config = MountRuntimeConfig::new(id, MountMode::ReadWrite)
        .with_path_dialect(PathDialect::Posix)
        .with_range_reads_on_read_only_handles();
    let root_str = backing.to_string_lossy().replace('\\', "/");
    let engine = MountEngine::open_rooted(
        config,
        BackendRoot::parse(&root_str).expect("backend root"),
        Arc::new(crate::vfs::LocalBackend::new("/")),
        &cache,
    )
    .expect("open mount engine");

    let ro_err = delete_with_fs(&engine, false, "/deep").expect_err("read-only must fail");
    assert_eq!(ro_err.kind(), io::ErrorKind::ReadOnlyFilesystem);
    assert!(backing.join("deep").exists(), "read-only refusal leaves tree intact");

    delete_with_fs(&engine, true, "/deep").expect("iterative deep delete");
    assert!(!backing.join("deep").exists(), "entire 64-level tree removed");
}

#[test]
fn review_r2_4_005_docs_engine_keys_and_revocation_separate_roots_and_devices() {
    let conn_doc = DocId::parse("conn:736674703a2f2f6140683a32322f/Ordner/a.txt").expect("conn");
    let (conn_key, conn_path) = EngineKey::of(&conn_doc).expect("conn engine key");
    assert_eq!(conn_key, EngineKey::Root(RootId::Conn("sftp://a@h:22/".into())));
    assert_eq!(conn_path, "/Ordner/a.txt");

    let dev_doc = DocId::parse("devices/direct~c1/Fotos/b.jpg").expect("device doc");
    let (dev_key, dev_path) = EngineKey::of(&dev_doc).expect("device engine key");
    assert_eq!(dev_key, EngineKey::Device("direct~c1".into()));
    assert_eq!(dev_path, "/Fotos/b.jpg");
    assert_eq!(dev_key.root(), RootId::Devices);

    // Revocation entrypoints are safe and idempotent when no engine is open for the target.
    docs_revoke::withdraw_connection("sftp://a@h:22/");
    docs_revoke::withdraw_gdrive();
    docs_revoke::withdraw_direct_contact("c1");
    docs_revoke::withdraw_room(&["prof-1", "room-1"], &["dev-a".to_string()]);
    docs_revoke::withdraw_room_member(&["prof-1", "room-1"], "dev-a");
}
