//! Unit tests for `se project protect-status` per-host readiness, managed
//! SE handler verification, and hook-program trust (split from
//! `project_protect_cli_tests.rs`; Tor 2 T2-13, T2-15).
use std::path::Path;

use serde_json::json;

use super::status::{build_status_report, StatusPaths};
use crate::cli::hook::{hook_install, hook_install_agy};
use crate::project::{
    current_os_account, path_id, ProjectProtection, ProjectRecord, ProjectStore,
    ProtectedProjectEntry, Role, SystemProtection,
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
fn project_protect_task_cli_protect_status_per_host_and_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let root = dir.path().join("Demo");
    std::fs::create_dir_all(&root).unwrap();
    let rec = save_project(&store, ID_1, "Demo", &root, ProjectProtection::GhostOnly);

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
        codex_config_toml: Some(codex_cfg),
        codex_managed_requirements: codex_managed.clone(),
        agy_hooks_json: Some(agy_hooks.clone()),
        system_path: dir.path().join("sys/protected-projects.json"),
    };

    // 1. Unreadable system registry -> status == "broken"!
    let broken = build_status_report(
        &store,
        Some(SystemProtection::Unreadable("bad mode".into())),
        &paths,
    );
    assert_eq!(broken.status, "broken");
    assert!(!broken.ready_for_enforcement);

    // 2. Foreign & spoofed substring `PreToolUse` inside managed drop-in MUST NOT count as SE hook (Tor 2 T2-13, R2-12)!
    std::fs::create_dir_all(claude_managed.parent().unwrap()).unwrap();
    let my_acct = current_os_account().unwrap();
    let canon = path_id::plain_path(&path_id::resolve_best_effort(&root))
        .to_string_lossy()
        .into_owned();
    let sys_ok = SystemProtection::Active(vec![ProtectedProjectEntry {
        root: rec.root.clone(),
        canonical_root: Some(canon),
        mode: ProjectProtection::Strict,
        name: Some("Demo".into()),
        project_id: Some(ID_1.into()),
        owner_account: Some(my_acct),
    }]);
    let other_dir = dir.path().join("other");
    std::fs::create_dir_all(&other_dir).unwrap();
    let other_se = other_dir.join(if cfg!(windows) { "se.exe" } else { "se" });
    std::fs::write(&other_se, b"different-binary").unwrap();
    let other_se_cmd = format!("\"{}\" hook claude", other_se.display());
    for spoofed in [
        "/bin/true",
        "echo se hook claude",
        "se hook claude; id",
        "sh -c 'se hook claude'",
        "[ -x '/usr/bin/se' ] || exit 0; exec '/tmp/evil' hook claude",
        other_se_cmd.as_str(),
    ] {
        let doc = json!({
            "hooks": {
                "PreToolUse": [{"matcher": "*", "hooks": [{"type": "command", "command": spoofed}]}]
            }
        });
        std::fs::write(&claude_managed, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let rep = build_status_report(&store, Some(sys_ok.clone()), &paths);
        assert_eq!(
            rep.hosts["claude"]["managed_hook"]["has_pre_tool_use"], false,
            "spoofed Claude command `{spoofed}` must be rejected"
        );
        assert_eq!(rep.status, "incomplete");
    }
    // Right trusted program with WRONG interpreter (`shell`) OR wrong casing (`HOOK Claude`, R5-08) MUST be rejected!
    let plain_right_cmd = format!("\"{}\" hook claude", exe.display());
    for wrong_shell in [
        json!("python"),
        json!(42),
        json!(if cfg!(windows) { "cmd" } else { "powershell" }),
    ] {
        let doc = json!({
            "hooks": {
                "PreToolUse": [{"matcher": "*", "hooks": [
                    {"type": "command", "command": plain_right_cmd, "shell": wrong_shell}
                ]}]
            }
        });
        std::fs::write(&claude_managed, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
        let rep = build_status_report(&store, Some(sys_ok.clone()), &paths);
        assert_eq!(
            rep.hosts["claude"]["managed_hook"]["has_pre_tool_use"], false,
            "trusted binary with wrong shell `{wrong_shell}` must be rejected"
        );
        assert_eq!(rep.status, "incomplete");
    }
    let wrong_case_cmd = if cfg!(windows) {
        format!("& '{}' HOOK Claude", exe.display())
    } else {
        format!("\"{}\" HOOK Claude", exe.display())
    };
    let wrong_case_doc = json!({
        "hooks": {
            "PreToolUse": [{"matcher": "*", "hooks": [
                if cfg!(windows) {
                    json!({"type": "command", "command": wrong_case_cmd, "shell": "powershell"})
                } else {
                    json!({"type": "command", "command": wrong_case_cmd})
                }
            ]}]
        }
    });
    std::fs::write(
        &claude_managed,
        serde_json::to_vec_pretty(&wrong_case_doc).unwrap(),
    )
    .unwrap();
    let wrong_case_rep = build_status_report(&store, Some(sys_ok.clone()), &paths);
    assert_eq!(
        wrong_case_rep.hosts["claude"]["managed_hook"]["has_pre_tool_use"], false,
        "wrong clap casing `HOOK Claude` must be rejected"
    );
    assert_eq!(wrong_case_rep.status, "incomplete");
    std::fs::remove_file(&claude_managed).unwrap();

    // 3. Install Claude profile hook, Codex managed hook, and AGY hooks.json!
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

    // Re-install AGY hook -> all hosts ready; `90-smart-explorer.json` never touched!
    hook_install_agy::install_at(&agy_hooks, &exe).unwrap();
    let ok = build_status_report(&store, Some(sys_ok), &paths);
    assert_eq!(ok.hosts["claude"]["profile_hook"]["state"], "current");
    assert_eq!(
        ok.hosts["claude"]["skill_shell_hook"]["profile_pre_skill_shell_hook"],
        true
    );
    assert_eq!(ok.hosts["claude"]["managed_hook"]["state"], "absent");
    assert!(!claude_managed.exists());
    assert_eq!(ok.hosts["codex"]["managed_hook"]["state"], "current");
    assert_eq!(ok.hosts["agy"]["profile_hook"]["state"], "current");
    assert!(ok.hosts["agy"]["isolated_home_note"].as_str().is_some());
    // `hook_program.trust` is verified via platform adapter (on Linux temp dir owned by euid -> trusted).
    #[cfg(unix)]
    {
        assert_eq!(ok.status, "ok", "gaps: {:?}", ok.gaps);
        assert!(ok.ready_for_enforcement);
    }
}
