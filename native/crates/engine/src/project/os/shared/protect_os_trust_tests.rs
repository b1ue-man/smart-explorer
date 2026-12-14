//! OS-specific trust-chain and registry-lock tests for Linux and Windows
//! (plan M6, Tor 2 T2-05, T2-14, T2-15, T2-17, T2-18).
use crate::project::core::protect::{
    binding_fingerprint, change_auth_fingerprint, ProtectedProjectEntry, ProtectedProjectsDoc,
    PROTECTED_MAX_BYTES,
};
use crate::project::core::types::ProjectProtection;
use crate::project::os::protect_registry::{apply_doc_mutation, RegistryAction, WeakeningAuth};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_2: &str = "0123456789abcdef0123456789abc002";
const ID_3: &str = "0123456789abcdef0123456789abc003";

fn entry(
    root: &str,
    mode: ProjectProtection,
    id: Option<&str>,
    owner: Option<&str>,
) -> ProtectedProjectEntry {
    ProtectedProjectEntry {
        root: root.into(),
        canonical_root: Some(root.into()),
        mode,
        name: Some("Demo".into()),
        project_id: id.map(str::to_string),
        owner_account: owner.map(str::to_string),
    }
}

#[test]
fn project_protect_task_apply_doc_mutation_lock_old_check_and_no_loss() {
    let mut doc = ProtectedProjectsDoc::default();
    let e1 = entry(
        "/work/P1",
        ProjectProtection::GhostOnly,
        Some(ID_1),
        Some("uid:1000"),
    );
    let e2 = entry(
        "/work/P2",
        ProjectProtection::Strict,
        Some(ID_2),
        Some("uid:1000"),
    );

    // Independent roots both persist cleanly without losing each other.
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e1.clone()),
        &WeakeningAuth::default(),
        false,
    )
    .unwrap();
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e2.clone()),
        &WeakeningAuth::default(),
        false,
    )
    .unwrap();
    assert_eq!(doc.projects.len(), 2);

    // Missing/empty `expected_old_binding` on weakening MUST be rejected (Tor 2 T2-05)!
    let old_fp = binding_fingerprint(Some(&e2));
    let target_a = entry(
        "/work/P2",
        ProjectProtection::SeOnly,
        Some(ID_2),
        Some("uid:1000"),
    );
    let digest_a = change_auth_fingerprint("upsert", Some(&e2), Some(&target_a));
    let empty_old_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(target_a.clone()),
        &WeakeningAuth {
            expected_old_binding: String::new(),
            confirm_change: Some(digest_a.clone()),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(
        empty_old_err.contains("zwischenzeitlich"),
        "{empty_old_err}"
    );

    // Bare old-binding fingerprint rejected for weakening headless!
    let bare_old_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(target_a.clone()),
        &WeakeningAuth {
            expected_old_binding: old_fp.clone(),
            confirm_change: Some(old_fp.clone()),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(bare_old_err.contains("--confirm-change"), "{bare_old_err}");

    // Digest authorized for Ziel A (`upsert -> se-only`) MUST BE REJECTED for Ziel B (`remove`)!
    let wrong_target_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Remove {
            root: "/work/P2".into(),
        },
        &WeakeningAuth {
            expected_old_binding: old_fp.clone(),
            confirm_change: Some(digest_a.clone()),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(
        wrong_target_err.contains("Zielzustand") || wrong_target_err.contains("--confirm-change"),
        "{wrong_target_err}"
    );

    // Same-mode rebinding with stale `expected_old_binding` MUST fail!
    let e2_rebound = entry(
        "/work/P2",
        ProjectProtection::Strict,
        Some(ID_3),
        Some("uid:1000"),
    );
    let rebind_digest = change_auth_fingerprint("upsert", Some(&e2), Some(&e2_rebound));
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e2_rebound),
        &WeakeningAuth {
            expected_old_binding: old_fp.clone(),
            confirm_change: Some(rebind_digest),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap();
    let stale_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(target_a),
        &WeakeningAuth {
            expected_old_binding: old_fp,
            confirm_change: Some(digest_a),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(stale_err.contains("zwischenzeitlich"), "{stale_err}");
    assert_eq!(doc.projects.len(), 2);

    // Real OS-level lock serialization across two concurrent threads (Tor 2 T2-17).
    #[cfg(target_os = "linux")]
    {
        use crate::project::core::protect::PROTECTED_MAX_BYTES;
        use crate::project::os::platform::{
            ensure_strict_directory_below, lock_strict_file_below, read_strict_trusted_below,
            write_strict_file_below,
        };
        use std::os::unix::fs::PermissionsExt;

        let uid = unsafe { libc::geteuid() };
        let tmp = tempfile::tempdir().unwrap();
        let anchor = tmp.path().join("anchor");
        std::fs::create_dir_all(&anchor).unwrap();
        std::fs::set_permissions(&anchor, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dir = anchor.join("smart-explorer");
        let file = dir.join("protected-projects.json");
        let lock = dir.join(".protected-projects.lock");
        ensure_strict_directory_below(&anchor, &dir, uid).unwrap();

        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let mut handles = Vec::new();
        for (idx, id) in [(1, ID_1), (2, ID_2)] {
            let a = anchor.clone();
            let f = file.clone();
            let l = lock.clone();
            let b = barrier.clone();
            handles.push(std::thread::spawn(move || {
                b.wait();
                let _g = lock_strict_file_below(&a, &l, uid).unwrap();
                let mut d: ProtectedProjectsDoc =
                    match read_strict_trusted_below(&a, &f, uid, PROTECTED_MAX_BYTES).unwrap() {
                        Some(raw) => serde_json::from_slice(&raw).unwrap(),
                        None => ProtectedProjectsDoc::default(),
                    };
                let item = entry(
                    &format!("/work/T{idx}"),
                    ProjectProtection::GhostOnly,
                    Some(id),
                    Some("uid:1000"),
                );
                apply_doc_mutation(
                    &mut d,
                    &RegistryAction::Upsert(item),
                    &WeakeningAuth::default(),
                    false,
                )
                .unwrap();
                let bytes = serde_json::to_vec_pretty(&d).unwrap();
                write_strict_file_below(&a, &f, &bytes, 0o644, uid).unwrap();
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let final_raw = read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES)
            .unwrap()
            .unwrap();
        let final_doc: ProtectedProjectsDoc = serde_json::from_slice(&final_raw).unwrap();
        assert_eq!(final_doc.projects.len(), 2);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn project_protect_task_linux_trust_chain_nonroot_and_negative_cases() {
    use crate::project::os::platform::{
        ensure_strict_directory_below, read_strict_trusted_below, write_strict_file_below,
    };
    use std::os::unix::fs::{symlink, PermissionsExt};

    let uid = unsafe { libc::geteuid() };
    let tmp = tempfile::tempdir().unwrap();
    let anchor = tmp.path().join("anchor");
    std::fs::create_dir_all(&anchor).unwrap();
    std::fs::set_permissions(&anchor, std::fs::Permissions::from_mode(0o755)).unwrap();

    let dir = anchor.join("smart-explorer");
    let file = dir.join("protected-projects.json");

    // 1. Missing leaf & dir below clean anchor -> Ok(None) (Absent).
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).unwrap(),
        None
    );

    // 2. Ensure strict directory, then clean write + read back -> Ok(Some) (Tor 2 T2-15).
    ensure_strict_directory_below(&anchor, &dir, uid).unwrap();
    let payload = br#"{"schema":1,"projects":[]}"#;
    write_strict_file_below(&anchor, &file, payload, 0o644, uid).unwrap();
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // 3. Mode 0o664 (group writable) -> rejected!
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o664)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();

    // 4. Hardlink (`nlink == 2`) -> rejected!
    let extra_link = anchor.join("hardlink.json");
    std::fs::hard_link(&file, &extra_link).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&extra_link).unwrap();

    // 5. Foreign UID expectation -> rejected!
    assert!(
        read_strict_trusted_below(&anchor, &file, uid.wrapping_add(1), PROTECTED_MAX_BYTES)
            .is_err()
    );

    // 6. Oversize (> limit) -> rejected!
    assert!(read_strict_trusted_below(&anchor, &file, uid, 4).is_err());

    // 7. Symlink -> rejected!
    std::fs::remove_file(&file).unwrap();
    let real = anchor.join("real.json");
    std::fs::write(&real, payload).unwrap();
    symlink(&real, &file).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();

    // 8. FIFO (`mkfifo`) -> O_NONBLOCK never hangs and is rejected!
    let c_fifo = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    let rc = unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o644) };
    assert_eq!(rc, 0, "mkfifo failed");
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();

    // 9. Missing leaf inside tampered (0o777) parent dir -> Err (NEVER Absent!), no silent repair!
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, uid, PROTECTED_MAX_BYTES).is_err());
    assert!(ensure_strict_directory_below(&anchor, &dir, uid).is_err());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires root; Suite project-protect-task"]
fn project_protect_task_linux_root_trust_chain_in_runner_temp() {
    use crate::project::os::platform::{
        ensure_strict_directory_below, lock_strict_file_below, read_strict_trusted_below,
        write_strict_file_below,
    };
    use std::os::unix::fs::{lchown, symlink, PermissionsExt};

    assert_eq!(unsafe { libc::geteuid() }, 0, "must run as root (uid == 0)");
    let base = std::env::var_os("RUNNER_TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let tmp = tempfile::tempdir_in(&base).unwrap();
    let anchor = tmp.path().join("root-anchor");
    std::fs::create_dir_all(&anchor).unwrap();
    lchown(&anchor, Some(0), Some(0)).unwrap();
    std::fs::set_permissions(&anchor, std::fs::Permissions::from_mode(0o755)).unwrap();

    let dir = anchor.join("smart-explorer");
    let file = dir.join("protected-projects.json");
    let lock = dir.join(".protected-projects.lock");

    assert_eq!(
        read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).unwrap(),
        None
    );
    ensure_strict_directory_below(&anchor, &dir, 0).unwrap();
    let _guard = lock_strict_file_below(&anchor, &lock, 0).unwrap();
    let payload = br#"{"schema":1,"projects":[]}"#;
    write_strict_file_below(&anchor, &file, payload, 0o644, 0).unwrap();
    assert_eq!(
        read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // Foreign UID (65534) owned file rejected!
    lchown(&file, Some(65534), Some(65534)).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
    lchown(&file, Some(0), Some(0)).unwrap();

    // Symlink & FIFO rejected under uid == 0!
    std::fs::remove_file(&file).unwrap();
    symlink(&lock, &file).unwrap();
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
    std::fs::remove_file(&file).unwrap();
    let c_fifo = std::ffi::CString::new(file.to_string_lossy().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c_fifo.as_ptr(), 0o644) }, 0);
    assert!(read_strict_trusted_below(&anchor, &file, 0, PROTECTED_MAX_BYTES).is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "requires Windows admin; Suite project-protect-task"]
fn project_protect_task_windows_admin_dacl_junction_and_lock_negatives() {
    use crate::project::os::platform::{
        ensure_strict_dir_at, lock_strict_file_at, read_strict_trusted_at, verify_strict_dir,
    };
    use crate::share::platform_exec::exec_account_files::{write_trusted, CONFIG_SDDL};
    use std::process::Command;

    let base = std::env::var_os("RUNNER_TEMP")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let tmp = tempfile::tempdir_in(&base).unwrap();
    let payload = br#"{"schema":1,"projects":[]}"#;

    let icacls = |args: &[&str]| {
        assert!(
            Command::new("icacls")
                .args(args)
                .status()
                .unwrap()
                .success(),
            "icacls failed: {args:?}"
        );
    };

    // 1. Clean missing dir -> Absent; clean strict dir + CONFIG_SDDL file + lock -> OK!
    let clean_dir = tmp.path().join("clean");
    let clean_file = clean_dir.join("protected-projects.json");
    let clean_lock = clean_dir.join(".protected-projects.lock");
    assert_eq!(
        read_strict_trusted_at(&clean_file, PROTECTED_MAX_BYTES).unwrap(),
        None
    );
    ensure_strict_dir_at(&clean_dir).unwrap();
    verify_strict_dir(&clean_dir).unwrap();
    drop(lock_strict_file_at(&clean_lock).unwrap());
    write_trusted(&clean_file, payload, CONFIG_SDDL).unwrap();
    assert_eq!(
        read_strict_trusted_at(&clean_file, PROTECTED_MAX_BYTES)
            .unwrap()
            .as_deref(),
        Some(payload.as_slice())
    );

    // 2. Writable DACL (`Users:M`) on its own fresh clean file -> Unreadable (T2-14)!
    let d_mod = tmp.path().join("case-users-m");
    let f_mod = d_mod.join("protected-projects.json");
    ensure_strict_dir_at(&d_mod).unwrap();
    write_trusted(&f_mod, payload, CONFIG_SDDL).unwrap();
    icacls(&[
        f_mod.to_string_lossy().as_ref(),
        "/grant",
        "*S-1-5-32-545:(M)",
    ]);
    assert!(read_strict_trusted_at(&f_mod, PROTECTED_MAX_BYTES).is_err());

    // 3. Inherited/unprotected DACL (`/inheritance:e`) on its own fresh clean file -> Unreadable!
    let d_inh = tmp.path().join("case-inherit");
    let f_inh = d_inh.join("protected-projects.json");
    ensure_strict_dir_at(&d_inh).unwrap();
    write_trusted(&f_inh, payload, CONFIG_SDDL).unwrap();
    icacls(&[f_inh.to_string_lossy().as_ref(), "/inheritance:e"]);
    assert!(read_strict_trusted_at(&f_inh, PROTECTED_MAX_BYTES).is_err());

    // 4. Inherit-only writable ACE (`(OI)(IO)(M)`) on fresh strict dir -> rejected (Tor 2 T2-14)!
    let d_io = tmp.path().join("case-inherit-only");
    ensure_strict_dir_at(&d_io).unwrap();
    icacls(&[
        d_io.to_string_lossy().as_ref(),
        "/grant",
        "*S-1-5-32-545:(OI)(IO)(M)",
    ]);
    assert!(verify_strict_dir(&d_io).is_err());

    // 5. Tampered lock file (`Everyone:F`) on fresh strict dir -> lock_strict_file_at refuses!
    let d_lock = tmp.path().join("case-lock");
    let f_lock = d_lock.join(".protected-projects.lock");
    ensure_strict_dir_at(&d_lock).unwrap();
    drop(lock_strict_file_at(&f_lock).unwrap());
    icacls(&[f_lock.to_string_lossy().as_ref(), "/grant", "*S-1-1-0:(F)"]);
    assert!(lock_strict_file_at(&f_lock).is_err());

    // 6. Tampered parent dir (`Everyone:F`) with missing leaf -> Err (NEVER Absent, no silent repair)!
    let d_tamper = tmp.path().join("case-parent");
    let f_missing = d_tamper.join("protected-projects.json");
    ensure_strict_dir_at(&d_tamper).unwrap();
    icacls(&[
        d_tamper.to_string_lossy().as_ref(),
        "/grant",
        "*S-1-1-0:(F)",
    ]);
    assert!(read_strict_trusted_at(&f_missing, PROTECTED_MAX_BYTES).is_err());
    assert!(ensure_strict_dir_at(&d_tamper).is_err());

    // 7. Directory junction -> rejected!
    let target_dir = tmp.path().join("real-target");
    std::fs::create_dir_all(&target_dir).unwrap();
    let junc = tmp.path().join("junction-dir");
    assert!(Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            &junc.to_string_lossy(),
            &target_dir.to_string_lossy()
        ])
        .status()
        .unwrap()
        .success());
    assert!(
        read_strict_trusted_at(&junc.join("protected-projects.json"), PROTECTED_MAX_BYTES).is_err()
    );
}
