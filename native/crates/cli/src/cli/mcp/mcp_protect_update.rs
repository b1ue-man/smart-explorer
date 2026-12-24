//! Guarded update copy and move, including a policy change after resolution.
use super::*;

pub(super) fn check(
    store: &ProjectStore,
    targets: &Targets,
    free: &Path,
    proj: &Path,
    observer: &TreeObserver,
) {
    let r_free_file = targets
        .resolve(&free.join("src.txt").to_string_lossy())
        .unwrap();
    let r_proj_file = targets
        .resolve(&proj.join("existing.txt").to_string_lossy())
        .unwrap();
    store
        .save(&record(ID_1, "Demo", proj, ProjectProtection::Off))
        .unwrap();
    let g_dynamic =
        ProjectGuard::in_store_with_system(store.clone(), SystemProtection::Absent, None);
    let b_proj = g_dynamic
        .bind_local(&r_proj_file, Change::Entry)
        .unwrap()
        .unwrap();
    let guarded_proj = g_dynamic
        .guard_target(&r_proj_file, vec![b_proj], None)
        .unwrap();
    let src_t = r_free_file.with_backend(r_free_file.backend.clone());
    store
        .save(&record(ID_1, "Demo", proj, ProjectProtection::GhostOnly))
        .unwrap();
    let upd_err =
        crate::cli::update_copy::run(&src_t, &guarded_proj, false, CopyMode::Copy, observer, None)
            .expect_err(
                "update_copy into newly protected destination must fail via GuardedBackend",
            );
    assert!(
        upd_err.contains("Projektschutz") || upd_err.contains("verweigert"),
        "expected Projektschutz refusal from update_copy, got: {upd_err}"
    );
    assert_eq!(
        std::fs::read_to_string(proj.join("existing.txt")).unwrap(),
        "keep-protected\n"
    );
    assert!(!proj.join("existing (1).txt").exists());
    let bind = |t: &crate::cli::mcp::targets::Resolved, change| {
        g_dynamic.bind_local(t, change).unwrap().unwrap()
    };
    let r_out = targets
        .resolve(&free.join("updated.txt").to_string_lossy())
        .unwrap();
    let bindings = vec![
        bind(&r_free_file, Change::Tree),
        bind(&r_out, Change::Entry),
    ];
    let g_src = g_dynamic
        .guard_target(&r_free_file, bindings.clone(), None)
        .unwrap();
    let g_out = g_dynamic.guard_target(&r_out, bindings, None).unwrap();
    let run = |to, mode| crate::cli::update_copy::run(&g_src, to, false, mode, observer, None);
    let denied = run(&guarded_proj, CopyMode::Move).unwrap_err();
    assert!(
        denied.contains("Projektschutz") || denied.contains("verweigert"),
        "{denied}"
    );
    assert_eq!(
        std::fs::read(proj.join("existing.txt")).unwrap(),
        b"keep-protected\n"
    );
    assert_eq!(std::fs::read(free.join("src.txt")).unwrap(), b"from-free\n");
    run(&g_out, CopyMode::Copy).unwrap();
    assert_eq!(
        std::fs::read(free.join("updated.txt")).unwrap(),
        b"from-free\n"
    );
    std::fs::remove_file(free.join("updated.txt")).unwrap();
    run(&g_out, CopyMode::Move).unwrap();
    assert!(!free.join("src.txt").exists());
    assert_eq!(
        std::fs::read(free.join("updated.txt")).unwrap(),
        b"from-free\n"
    );
    std::fs::write(free.join("src.txt"), "from-free\n").unwrap();
}

#[test]
fn m8_guarded_update_tree_preserves_skipped_sources_and_moves_new_files() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("tree");
    let dst = dir.path().join("out");
    let merged = dst.join("tree");
    std::fs::create_dir(&src).unwrap();
    std::fs::create_dir_all(&merged).unwrap();
    let write = |path, text: &str, seconds| {
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    };
    write(src.join("new"), "payload", 1_600_000_000);
    write(src.join("equal"), "same", 1_600_000_000);
    write(merged.join("equal"), "same", 1_600_000_000);
    write(src.join("older"), "preserve", 1_600_000_000);
    write(merged.join("older"), "newer", 1_600_000_060);
    let targets = Targets::default();
    let store = ProjectStore::at(dir.path().join("projects"));
    let guard = ProjectGuard::in_store_with_system(store, SystemProtection::Absent, None);
    let source = targets.resolve(&src.to_string_lossy()).unwrap();
    let destination = targets.resolve(&dst.to_string_lossy()).unwrap();
    let bindings = vec![
        guard.bind_local(&source, Change::Tree).unwrap().unwrap(),
        guard
            .bind_local(&destination, Change::Tree)
            .unwrap()
            .unwrap(),
    ];
    let from = guard.guard_target(&source, bindings.clone(), None).unwrap();
    let to = guard.guard_target(&destination, bindings, None).unwrap();
    assert!(from.backend.requires_backend_dispatch() && to.backend.requires_backend_dispatch());
    let outcome = crate::cli::update_copy::run(
        &from,
        &to,
        true,
        CopyMode::Move,
        &TreeObserver::default(),
        None,
    )
    .unwrap();
    let counts = outcome.update.unwrap();
    assert_eq!((counts.skipped_equal, counts.kept_newer), (1, 1));
    assert_eq!(std::fs::read(merged.join("new")).unwrap(), b"payload");
    assert!(!src.join("new").exists());
    assert_eq!(std::fs::read(src.join("equal")).unwrap(), b"same");
    assert_eq!(std::fs::read(src.join("older")).unwrap(), b"preserve");
    assert_eq!(std::fs::read(merged.join("older")).unwrap(), b"newer");
}
