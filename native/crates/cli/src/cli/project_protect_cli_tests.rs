//! Unit tests for `se project protect`, `se project protect-system`,
//! `se project protect-status`, and `se elevated project-protect`
//! (plan M6, T1-01, T1-08, R2-A, R2-F).
use std::path::Path;

use serde_json::json;

use super::status::{build_status_report, StatusPaths};
use super::system::{
    decode_elevated_request, encode_elevated_request, run_protect_system_with, ElevatedAction,
    ElevatedProtectRequest,
};
use super::{
    run_protect_with, ProtectSystemAddArgs, ProtectSystemArgs, ProtectSystemCommand,
    ProtectSystemRemoveArgs,
};
use crate::cli::hook::{hook_install, hook_install_agy};
use crate::project::{
    binding_fingerprint, change_auth_fingerprint, current_os_account, entry_for_record, path_id,
    ProjectProtection, ProjectRecord, ProjectStore, ProtectedProjectEntry, RegistryAction,
    RegistryMutationOutcome, Role, SystemProtection,
};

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
    let rec = save_project(&store, "p1", "Demo", &root, ProjectProtection::Off);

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
        store.read_record("p1").unwrap().protection,
        ProjectProtection::GhostOnly
    );

    // 2. Partial publication (`--system` fails after local update) -> status == "partial" (!= "ok")!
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

    // 3. Read-back verification failure -> status == "unverified_after_write" (!= "ok")!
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

    // 4. Local weakening without `--system` while system entry stays stronger emits clear warning!
    let sys_entry = entry_for_record(&rec, ProjectProtection::Strict).unwrap();
    let old_local = entry_for_record(&rec, ProjectProtection::Strict).unwrap();
    let new_local = entry_for_record(&rec, ProjectProtection::SeOnly).unwrap();
    let local_digest = change_auth_fingerprint("local_protect", Some(&old_local), Some(&new_local));
    let warned = run_protect_with(
        &store,
        "Demo",
        "se-only",
        false,
        Some(&local_digest),
        &|| SystemProtection::Active(vec![sys_entry.clone()]),
        &|_, _| unreachable!(),
        &|_| Err("no tty".into()),
    )
    .unwrap();
    assert_eq!(warned.status, "ok");
    assert_eq!(warned.effective_mode, "strict");
    assert!(!warned.warnings.is_empty());

    // 5. Weakening with `--system`: if system confirmation fails, local is NOT weakened!
    let before = store.read_record("p1").unwrap().protection;
    let err = run_protect_with(
        &store,
        "Demo",
        "off",
        true,
        None,
        &|| SystemProtection::Active(vec![sys_entry.clone()]),
        &|_, _| {
            Ok(RegistryMutationOutcome {
                previous: None,
                current: None,
                verified: true,
            })
        },
        &|_| Err("headless denied".into()),
    )
    .unwrap_err();
    assert!(err.contains("headless denied"), "{err}");
    assert_eq!(store.read_record("p1").unwrap().protection, before);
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
        canonical_root: Some(canon.clone()),
        mode: ProjectProtection::Strict,
        name: Some("Repo".into()),
        project_id: Some("p1".into()),
        owner_account: Some("uid:1000".into()),
    };
    let target_a = ProtectedProjectEntry {
        mode: ProjectProtection::SeOnly,
        ..existing.clone()
    };

    // 1. Half-bound `protect-system add` (`--project-id` without `--owner`) rejected;
    //    unbound (`None`/`None`) succeeds and marks `bound: false`.
    let half = ProtectSystemArgs {
        command: ProtectSystemCommand::Add(ProtectSystemAddArgs {
            folder: root_s.clone(),
            mode: "ghost-only".into(),
            name: None,
            project_id: Some("p1".into()),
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

    // 2. Headless weakening without `--confirm-change` -> rejected!
    //    Bare old-binding fingerprint -> rejected!
    //    Digest for Ziel A (`upsert -> se-only`) passed to Ziel B (`remove`) -> REJECTED!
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
        assert!(
            run_protect_system_with(
                rem,
                &abs,
                &|| SystemProtection::Active(vec![existing.clone()]),
                &|_, _| unreachable!(),
                &|_| Err("headless denied".into()),
            )
            .is_err(),
            "remove must reject confirm={bad_confirm:?}"
        );
    }

    // Matching Ziel B digest succeeds!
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
            assert_eq!(auth.expected_old_binding.as_deref(), Some(old_fp.as_str()));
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

    // 3. Elevated request hex wire round-trip carries no interactive bypass boolean.
    let req = ElevatedProtectRequest {
        action: ElevatedAction::Remove { root: root_s },
        expected_old_binding: Some(old_fp),
        confirm_change: Some(digest_b),
    };
    let hex = encode_elevated_request(&req).unwrap();
    assert_eq!(decode_elevated_request(&hex).unwrap(), req);
    assert!(decode_elevated_request("zzzz").is_err());
}

#[test]
fn project_protect_task_cli_protect_status_per_host_and_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("Demo");
    std::fs::create_dir_all(&root).unwrap();
    let rec = save_project(&store, "p1", "Demo", &root, ProjectProtection::GhostOnly);

    // Create executable stub for hook_program trust check.
    let exe = dir.path().join("se-bin");
    std::fs::write(&exe, b"stub").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    let claude_hooks = dir.path().join("claude/hooks.json");
    let claude_managed = dir.path().join("etc-claude/90-smart-explorer.json");
    let codex_cfg = dir.path().join("codex/config.toml");
    let codex_managed = dir.path().join("etc-codex/requirements.toml");
    let agy_hooks = dir.path().join("agy/hooks.json");

    let paths = StatusPaths {
        executable: exe.clone(),
        claude_hooks_json: claude_hooks.clone(),
        claude_managed_dropin: claude_managed.clone(),
        codex_config_toml: Some(codex_cfg.clone()),
        codex_managed_requirements: codex_managed.clone(),
        agy_hooks_json: Some(agy_hooks.clone()),
        system_path: dir.path().join("sys/protected-projects.json"),
    };

    // 1. Unreadable system registry -> status == "broken", ready == false!
    let broken = build_status_report(
        &store,
        Some(SystemProtection::Unreadable("bad mode".into())),
        &paths,
    );
    assert_eq!(broken.status, "broken");
    assert!(!broken.ready_for_enforcement);

    // 2. Active project with missing hooks -> status == "incomplete", gaps populated!
    let my_acct = current_os_account().unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&root))
        .to_string_lossy()
        .into_owned();
    let sys_ok = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon),
        mode: ProjectProtection::Strict,
        name: Some("Demo".into()),
        project_id: Some("p1".into()),
        owner_account: Some(my_acct),
    }]);
    let incomplete = build_status_report(&store, Some(sys_ok.clone()), &paths);
    assert_eq!(incomplete.status, "incomplete");
    assert!(!incomplete.gaps.is_empty());
    assert_eq!(incomplete.projects[0].local_mode, "ghost-only");
    assert_eq!(incomplete.projects[0].system_mode, "strict");
    assert_eq!(incomplete.projects[0].effective_mode, "strict");

    // 3. Install Claude profile hook (with PreSkillShellCommand), Codex managed hook,
    //    and AGY hooks.json (first disabled -> incomplete, then enabled -> ok)!
    std::fs::create_dir_all(claude_hooks.parent().unwrap()).unwrap();
    let claude_doc = json!({"hooks": hook_install::claude_hooks(&exe, cfg!(windows))});
    std::fs::write(
        &claude_hooks,
        serde_json::to_vec_pretty(&claude_doc).unwrap(),
    )
    .unwrap();

    std::fs::create_dir_all(codex_managed.parent().unwrap()).unwrap();
    let codex_doc = crate::cli::hook::hook_managed::codex_document(None, &exe).unwrap();
    std::fs::write(&codex_managed, codex_doc).unwrap();

    hook_install_agy::install_at(&agy_hooks, &exe).unwrap();
    // Disable AGY hook -> MUST be reported as "disabled" and status != "ok"!
    let mut dis: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&agy_hooks).unwrap()).unwrap();
    dis[hook_install_agy::AGY_HOOK_NAME]["enabled"] = json!(false);
    std::fs::write(&agy_hooks, serde_json::to_vec_pretty(&dis).unwrap()).unwrap();
    let agy_disabled = build_status_report(&store, Some(sys_ok.clone()), &paths);
    assert_eq!(
        agy_disabled.hosts["agy"]["profile_hook"]["state"],
        "disabled"
    );
    assert_eq!(agy_disabled.status, "incomplete");

    // Re-install AGY hook -> all hosts ready, status == "ok", 90-smart-explorer.json never created!
    hook_install_agy::install_at(&agy_hooks, &exe).unwrap();
    let ok = build_status_report(&store, Some(sys_ok), &paths);
    assert_eq!(ok.status, "ok", "gaps: {:?}", ok.gaps);
    assert!(ok.ready_for_enforcement);
    assert_eq!(ok.hosts["claude"]["profile_hook"]["state"], "current");
    assert_eq!(
        ok.hosts["claude"]["skill_shell_hook"]["profile_pre_skill_shell_hook"],
        true
    );
    assert_eq!(ok.hosts["claude"]["managed_hook"]["state"], "absent");
    assert!(
        !claude_managed.exists(),
        "protect-status must never touch 90-smart-explorer.json"
    );
    assert_eq!(ok.hosts["codex"]["managed_hook"]["state"], "current");
    assert_eq!(ok.hosts["agy"]["profile_hook"]["state"], "current");
    assert!(ok.hosts["agy"]["isolated_home_note"].as_str().is_some());
}
