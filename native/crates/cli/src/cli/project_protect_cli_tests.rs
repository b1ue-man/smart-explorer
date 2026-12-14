//! Unit tests for `se project protect`, `se project protect-system`,
//! `se project protect-status`, and `se elevated project-protect`
//! (plan M6, T1-01, T1-08, R2-A, R2-F, Tor 2 T2-05, T2-12, T2-13, T2-15).
use std::path::Path;

use super::system::{
    decode_elevated_request, encode_elevated_request, run_protect_system_with, ElevatedAction,
    ElevatedProtectRequest,
};
use super::{
    run_protect_with, ProtectSystemAddArgs, ProtectSystemArgs, ProtectSystemCommand,
    ProtectSystemRemoveArgs,
};
use crate::project::{
    binding_fingerprint, change_auth_fingerprint, change_auth_fingerprint_pair, entry_for_record,
    path_id, ProjectProtection, ProjectRecord, ProjectStore, ProtectedProjectEntry, RegistryAction,
    RegistryMutationOutcome, Role, SystemProtection,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";

fn save_project(
    store: &ProjectStore,
    id: &str,
    name: &str,
    root: &Path,
    mode: ProjectProtection,
) -> ProjectRecord {
    let rec = ProjectRecord {
        id: id.into(),
        name: name.into(),
        role: Role::Hub,
        root: path_id::plain_path(root).to_string_lossy().into_owned(),
        hub_device_id: "dev-1".into(),
        members: Vec::new(),
        shared: None,
        protection: mode,
    };
    store.save(&rec).unwrap();
    rec
}

#[test]
fn project_protect_task_cli_protect_partial_and_unverified_errors() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("Demo");
    std::fs::create_dir_all(&root).unwrap();
    let rec = save_project(&store, ID_1, "Demo", &root, ProjectProtection::Off);

    // 1. Local activation succeeds with status == "ok".
    let ok = run_protect_with(
        &store,
        "Demo",
        "ghost-only",
        false,
        None,
        &|| SystemProtection::Absent,
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(ok.status, "ok");
    assert_eq!(ok.local_mode, "ghost-only");
    assert_eq!(
        store.read_record(ID_1).unwrap().protection,
        ProjectProtection::GhostOnly
    );

    // 2. Partial publication (`--system` fails after local update) -> status == "partial"!
    let partial = run_protect_with(
        &store,
        "Demo",
        "strict",
        true,
        None,
        &|| SystemProtection::Absent,
        &|_, _| Err("Systemdialog abgelehnt".into()),
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(partial.status, "partial");
    assert!(partial.local_updated);
    assert!(!partial.system_updated);
    assert!(partial.error.is_some());

    // 3. Read-back verification failure -> status == "unverified_after_write"!
    let unverified = run_protect_with(
        &store,
        "Demo",
        "strict",
        true,
        None,
        &|| SystemProtection::Absent,
        &|action, _| {
            Ok(RegistryMutationOutcome {
                previous: None,
                current: action.target_binding().cloned(),
                verified: false,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(unverified.status, "unverified_after_write");
    assert_eq!(unverified.system_verified, Some(false));

    // 4. Local weakening (`Strict -> SeOnly`) with `--system` when NO system entry existed
    //    MUST STILL upsert the system entry and verify live read-back (Tor 2 T2-12, R2-11)!
    let old_strict = entry_for_record(&rec, ProjectProtection::Strict).unwrap();
    let new_se = entry_for_record(&rec, ProjectProtection::SeOnly).unwrap();
    let local_se_digest =
        change_auth_fingerprint("local_protect", Some(&old_strict), Some(&new_se));
    let saw_upsert = std::cell::Cell::new(false);
    let sys_state = std::cell::RefCell::new(SystemProtection::Absent);
    let both_ok = run_protect_with(
        &store,
        "Demo",
        "se-only",
        true,
        Some(&local_se_digest),
        &|| sys_state.borrow().clone(),
        &|action, _| {
            if let RegistryAction::Upsert(e) = action {
                saw_upsert.set(e.mode == ProjectProtection::SeOnly);
                *sys_state.borrow_mut() = SystemProtection::Active(vec![e.clone()]);
            }
            Ok(RegistryMutationOutcome {
                previous: None,
                current: action.target_binding().cloned(),
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert!(
        saw_upsert.get(),
        "weakening to non-Off with --system must upsert"
    );
    assert_eq!(both_ok.status, "ok");
    assert_eq!(both_ok.local_verified, Some(true));
    assert_eq!(both_ok.system_verified, Some(true));
    assert!(both_ok.system_updated);

    // Re-strengthen to Strict for dual-weakening & warning checks.
    run_protect_with(
        &store,
        "Demo",
        "strict",
        false,
        None,
        &|| SystemProtection::Absent,
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .unwrap();

    // 5. Combined local + system weakening REJECTS single-side digest and requires
    //    `change_auth_fingerprint_pair` (Tor 2 T2-05)!
    let sys_strict = entry_for_record(&rec, ProjectProtection::Strict).unwrap();
    let single_sys_digest = change_auth_fingerprint("remove", Some(&sys_strict), None);
    let single_local_digest = change_auth_fingerprint("local_protect", Some(&old_strict), None);
    for single in [&single_sys_digest, &single_local_digest] {
        assert!(
            run_protect_with(
                &store,
                "Demo",
                "off",
                true,
                Some(single),
                &|| SystemProtection::Active(vec![sys_strict.clone()]),
                &|_, _| unreachable!(),
                &|_| Err("headless denied".into()),
            )
            .is_err(),
            "combined weakening must reject single-side digest {single}"
        );
    }

    // Dual pair digest succeeds cleanly on BOTH system and local!
    let pair_digest = change_auth_fingerprint_pair(
        "local_protect",
        Some(&old_strict),
        None,
        "remove",
        Some(&sys_strict),
        None,
    );
    let dual_sys = std::cell::RefCell::new(SystemProtection::Active(vec![sys_strict.clone()]));
    let dual_ok = run_protect_with(
        &store,
        "Demo",
        "off",
        true,
        Some(&pair_digest),
        &|| dual_sys.borrow().clone(),
        &|_, auth| {
            assert_eq!(
                auth.expected_old_binding,
                binding_fingerprint(Some(&sys_strict))
            );
            *dual_sys.borrow_mut() = SystemProtection::Absent;
            Ok(RegistryMutationOutcome {
                previous: Some(sys_strict.clone()),
                current: None,
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(dual_ok.status, "ok");
    assert_eq!(dual_ok.local_verified, Some(true));
    assert_eq!(dual_ok.system_verified, Some(true));
    assert!(dual_ok.system_updated && dual_ok.local_updated);

    // 5b. Live read-back catches unreadable system state after claimed ok write -> `unverified_after_write` (R2-11)!
    let calls = std::cell::Cell::new(0usize);
    let unread_after = run_protect_with(
        &store,
        "Demo",
        "ghost-only",
        true,
        None,
        &|| {
            let n = calls.get();
            calls.set(n + 1);
            if n == 0 {
                SystemProtection::Absent
            } else {
                SystemProtection::Unreadable("corrupt after write".into())
            }
        },
        &|action, _| {
            Ok(RegistryMutationOutcome {
                previous: None,
                current: action.target_binding().cloned(),
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(unread_after.status, "unverified_after_write");
    assert_eq!(unread_after.system_verified, Some(false));
    assert_eq!(unread_after.system_mode.as_deref(), Some("unreadable"));
    assert_eq!(unread_after.effective_mode, "unknown");

    // 5b2. Even WITHOUT `--system`, an unreadable system registry NEVER reports `ok` (R3-09)!
    let no_sys_unread = run_protect_with(
        &store,
        "Demo",
        "strict",
        false,
        None,
        &|| SystemProtection::Unreadable("tampered without --system".into()),
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(no_sys_unread.status, "unverified_after_write");
    assert_eq!(no_sys_unread.system_verified, Some(false));
    assert_eq!(no_sys_unread.system_mode.as_deref(), Some("unreadable"));
    assert_eq!(no_sys_unread.effective_mode, "unknown");

    // 5c. Atomic `members::create_with_protection` persists initial protection directly (R2-1)!
    struct StubKeys;
    impl crate::project::ProjectKeys for StubKeys {
        fn own_id(&self) -> &str {
            "dev-1"
        }
        fn own_public_key(&self) -> &str {
            "pk-1"
        }
        fn sign(&self, _: &[u8]) -> String {
            "sig".into()
        }
        fn public_key(&self, _: &str) -> Option<String> {
            None
        }
    }
    let atomic_root = dir.path().join("AtomicProj");
    std::fs::create_dir_all(&atomic_root).unwrap();
    let env = crate::project::Env::new(
        store.clone(),
        std::sync::Arc::new(StubKeys),
        Vec::new(),
        "Dev",
    );
    let created = crate::project::members::create_with_protection(
        &env,
        "Atomic",
        &atomic_root.to_string_lossy(),
        vec!["src".into()],
        ProjectProtection::GhostOnly,
    )
    .unwrap();
    assert_eq!(created.protection, ProjectProtection::GhostOnly);
    assert_eq!(
        store.read_record(&created.id).unwrap().protection,
        ProjectProtection::GhostOnly
    );

    // 6. Local weakening without `--system` while system stays stronger warns clearly!
    //    (Demo is already Strict locally from 5b2 above.)
    let warned = run_protect_with(
        &store,
        "Demo",
        "se-only",
        false,
        Some(&local_se_digest),
        &|| SystemProtection::Active(vec![sys_strict.clone()]),
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(warned.status, "ok");
    assert_eq!(warned.effective_mode, "strict");
    assert!(!warned.warnings.is_empty());

    // 7. If local write fails AFTER system removal succeeded -> returns honest `partial` (Tor 2 T2-12)!
    let se_entry = entry_for_record(&rec, ProjectProtection::SeOnly).unwrap();
    let pair_off = change_auth_fingerprint_pair(
        "local_protect",
        Some(&se_entry),
        None,
        "remove",
        Some(&sys_strict),
        None,
    );
    let sys_after = std::cell::RefCell::new(SystemProtection::Active(vec![sys_strict.clone()]));
    let partial_after_sys = run_protect_with(
        &store,
        "Demo",
        "off",
        true,
        Some(&pair_off),
        &|| sys_after.borrow().clone(),
        &|_, _| {
            // Simulate local store deletion before local update runs!
            *sys_after.borrow_mut() = SystemProtection::Absent;
            let _ = store.remove(ID_1);
            Ok(RegistryMutationOutcome {
                previous: Some(sys_strict.clone()),
                current: None,
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(partial_after_sys.status, "partial");
    assert_eq!(partial_after_sys.local_mode, "unreadable");
    assert_eq!(partial_after_sys.local_verified, Some(false));
    assert_eq!(partial_after_sys.system_verified, Some(true));
    assert_eq!(partial_after_sys.effective_mode, "unknown");
    assert!(partial_after_sys.system_updated);
    assert!(!partial_after_sys.local_updated);
    assert!(partial_after_sys.error.is_some());
}

#[test]
fn project_protect_task_cli_confirm_change_target_binding_and_elevated_wire() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Repo");
    std::fs::create_dir_all(&root).unwrap();
    let root_s = path_id::plain_path(&root).to_string_lossy().into_owned();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&root))
        .to_string_lossy()
        .into_owned();
    let abs = |p: &str| Ok(p.to_string());

    let existing = ProtectedProjectEntry {
        root: root_s.clone(),
        canonical_root: Some(canon),
        mode: ProjectProtection::Strict,
        name: Some("Repo".into()),
        project_id: Some(ID_1.into()),
        owner_account: Some("uid:1000".into()),
    };
    let target_a = ProtectedProjectEntry {
        mode: ProjectProtection::SeOnly,
        ..existing.clone()
    };

    // 1. Half-bound rejected; unbound succeeds (`bound: false`).
    let half = ProtectSystemArgs {
        command: ProtectSystemCommand::Add(ProtectSystemAddArgs {
            folder: root_s.clone(),
            mode: "ghost-only".into(),
            name: None,
            project_id: Some(ID_1.into()),
            owner: None,
            confirm_change: None,
        }),
    };
    assert!(run_protect_system_with(
        half,
        &abs,
        &|| SystemProtection::Absent,
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .is_err());

    let unbound = ProtectSystemArgs {
        command: ProtectSystemCommand::Add(ProtectSystemAddArgs {
            folder: root_s.clone(),
            mode: "ghost-only".into(),
            name: Some("Locked".into()),
            project_id: None,
            owner: None,
            confirm_change: None,
        }),
    };
    let (val, code, _) = run_protect_system_with(
        unbound,
        &abs,
        &|| SystemProtection::Absent,
        &|action, _| {
            Ok(RegistryMutationOutcome {
                previous: None,
                current: action.target_binding().cloned(),
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(code, 0);
    assert_eq!(val["bound"], false);

    // 2. Wrong/stale confirmation digests rejected; matching Ziel B digest succeeds!
    let old_fp = binding_fingerprint(Some(&existing));
    let digest_a = change_auth_fingerprint("upsert", Some(&existing), Some(&target_a));
    let digest_b = change_auth_fingerprint("remove", Some(&existing), None);

    for bad_confirm in [None, Some(old_fp.as_str()), Some(digest_a.as_str())] {
        let rem = ProtectSystemArgs {
            command: ProtectSystemCommand::Remove(ProtectSystemRemoveArgs {
                folder: root_s.clone(),
                confirm_change: bad_confirm.map(str::to_string),
            }),
        };
        assert!(run_protect_system_with(
            rem,
            &abs,
            &|| SystemProtection::Active(vec![existing.clone()]),
            &|_, _| unreachable!(),
            &|_| Err("headless denied".into()),
        )
        .is_err());
    }

    let rem_ok = ProtectSystemArgs {
        command: ProtectSystemCommand::Remove(ProtectSystemRemoveArgs {
            folder: root_s.clone(),
            confirm_change: Some(digest_b.clone()),
        }),
    };
    let (rem_val, rem_code, _) = run_protect_system_with(
        rem_ok,
        &abs,
        &|| SystemProtection::Active(vec![existing.clone()]),
        &|action, auth| {
            assert_eq!(
                action,
                &RegistryAction::Remove {
                    root: root_s.clone()
                }
            );
            assert!(!auth.interactive_confirmed);
            assert_eq!(auth.expected_old_binding, old_fp);
            assert_eq!(auth.confirm_change.as_deref(), Some(digest_b.as_str()));
            Ok(RegistryMutationOutcome {
                previous: Some(existing.clone()),
                current: None,
                verified: true,
            })
        },
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(rem_code, 0);
    assert_eq!(rem_val["removed"], true);

    // 3. Elevated request hex wire round-trip carries mandatory `expected_old_binding: String`!
    let req = ElevatedProtectRequest {
        action: ElevatedAction::Remove { root: root_s },
        expected_old_binding: old_fp,
        confirm_change: Some(digest_b),
    };
    let hex = encode_elevated_request(&req).unwrap();
    assert_eq!(decode_elevated_request(&hex).unwrap(), req);
    assert!(decode_elevated_request("zzzz").is_err());
}
