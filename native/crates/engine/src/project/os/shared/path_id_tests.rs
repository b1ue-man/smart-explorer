//! Engine-OS tests for the unified `path_id` resolver and shell path evaluator
//! (plan M6, T1-09, T1-10, R2-G, R2-I, Tor 2 T2-07, T2-10, T2-11).
use std::collections::BTreeMap;
use std::path::Path;

use crate::project::core::protect::{ProtectedArea, ProtectionSource};
use crate::project::core::shell_scan::{ShellDialect, ShellInput};
use crate::project::core::types::ProjectProtection;
use crate::project::os::path_id::{self, is_ambiguous_device_path, plain_path, ResolveOutcome};
use crate::project::os::protect::{
    evaluate_shell, evaluate_shell_with_env, LocalProtection, ProtectionSnapshot, SystemProtection,
};

const ID_1: &str = "0123456789abcdef0123456789abc001";

fn snapshot_for(root: &Path, mode: ProjectProtection) -> ProtectionSnapshot {
    let canon = plain_path(&path_id::resolve_best_effort(root))
        .to_string_lossy()
        .into_owned();
    let root_s = plain_path(root).to_string_lossy().into_owned();
    ProtectionSnapshot {
        system: SystemProtection::Absent,
        local: LocalProtection::Empty,
        areas: vec![ProtectedArea {
            all_roots: vec![root_s.clone(), canon.clone()],
            root: root_s,
            canonical_root: canon,
            mode,
            local_mode: mode,
            system_mode: ProjectProtection::Off,
            name: "CreativeToolsHub".into(),
            project_id: Some(ID_1.into()),
            owner_account: None,
            system_project_id: None,
            system_owner_account: None,
            source: ProtectionSource::Local,
            binding_conflict: None,
        }],
    }
}

#[test]
fn project_protect_task_path_id_symlinks_new_child_and_dangling_target() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("arbeit");
    let proj = work.join("CreativeToolsHub");
    let free = work.join("N");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    // Windows ambiguous device paths vs plain_path stripping `\\?\`.
    assert!(is_ambiguous_device_path(r"\\.\PhysicalDrive0"));
    assert!(is_ambiguous_device_path(r"\??\C:\Work"));
    assert!(is_ambiguous_device_path(
        r"\\?\GLOBALROOT\Device\HarddiskVolume1"
    ));
    assert!(!is_ambiguous_device_path(r"\\?\C:\Work\P"));
    assert!(!is_ambiguous_device_path("/arbeit/CreativeToolsHub"));
    let _ = plain_path(Path::new("/arbeit/CreativeToolsHub"));

    // New child below existing protected folder resolves cleanly to canonical parent + child.
    let new_child = proj.join("src").join("neu.rs");
    let out = path_id::resolve_path(&new_child.to_string_lossy(), None, false);
    let ResolveOutcome::Resolved(res) = out else {
        panic!("expected resolved path, got {out:?}");
    };
    assert!(res
        .canonical
        .ends_with(Path::new("CreativeToolsHub").join("src").join("neu.rs")));

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        // Relative symlink `L -> CreativeToolsHub` and new child `L/neu.rs`.
        let link = work.join("L");
        symlink("CreativeToolsHub", &link).unwrap();
        let out_link = path_id::resolve_path("L/neu.rs", Some(&work), false);
        let ResolveOutcome::Resolved(res_link) = out_link else {
            panic!("expected resolved link child: {out_link:?}");
        };
        assert!(res_link.canonical.ends_with("CreativeToolsHub/neu.rs"));

        // Dangling symlink `dangling -> ../CreativeToolsHub/missing.rs` STILL exposes target in forms!
        let dang = free.join("dangling");
        symlink("../CreativeToolsHub/missing.rs", &dang).unwrap();
        let out_dang = path_id::resolve_path(&dang.to_string_lossy(), None, false);
        let ResolveOutcome::Resolved(res_dang) = out_dang else {
            panic!("expected resolved dangling link: {out_dang:?}");
        };
        let forms = res_dang.forms();
        assert!(forms.iter().any(|f| f.contains("CreativeToolsHub")));

        // Symlink loop -> `Unresolved` (fail-closed!).
        let loop_a = free.join("loop_a");
        let loop_b = free.join("loop_b");
        symlink(&loop_b, &loop_a).unwrap();
        symlink(&loop_a, &loop_b).unwrap();
        assert!(matches!(
            path_id::resolve_path(&loop_a.to_string_lossy(), None, false),
            ResolveOutcome::Unresolved { .. }
        ));
    }
}

#[test]
fn project_protect_task_path_id_evaluate_shell_and_mask_adapter_parity() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("arbeit");
    let proj = work.join("CreativeToolsHub");
    let free = work.join("N");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::create_dir_all(&free).unwrap();

    let snap = snapshot_for(&proj, ProjectProtection::GhostOnly);
    let strict_snap = snapshot_for(&proj, ProjectProtection::Strict);
    let env = BTreeMap::new();

    let proj_s = plain_path(&proj).to_string_lossy().replace('\\', "/");
    let work_s = plain_path(&work).to_string_lossy().replace('\\', "/");
    let free_s = plain_path(&free).to_string_lossy().replace('\\', "/");

    // Direct writes, globs, cd chains, redirects, inline python, parent rm -rf,
    // and control-plane globs/recursive deletes are blocked!
    for blocked in [
        format!("echo hi > {proj_s}/src/a.rs"),
        format!("cd {work_s} && rm CreativeToolsHub/src/a.rs"),
        format!("touch {work_s}/Creative''ToolsHub/new.rs"),
        format!("rm {work_s}/Creative*/src/a.rs"),
        format!("python3 -c \"open('{proj_s}/x.txt','w').write('x')\""),
        format!("rm -rf {work_s}"),
        format!("rm -rf {free_s}/.agents"),
        format!("rm {free_s}/.agents/hook*"),
    ] {
        let (reason, _) = evaluate_shell(
            &snap,
            ShellInput::Command {
                text: &blocked,
                dialect: ShellDialect::Posix,
            },
            std::slice::from_ref(&free),
            &env,
            ProjectProtection::SeOnly,
            false,
            None,
        );
        assert!(reason.is_some(), "expected block for `{blocked}`");
    }

    // Explicit inherited environment (`evaluate_shell_with_env`) catches `$TARGET/a.rs`
    // even when process env has no `TARGET` (Tor 2 T2-10)!
    let mut inherited = BTreeMap::new();
    inherited.insert("TARGET".to_string(), proj_s.clone());
    let (env_hit, _) = evaluate_shell_with_env(
        &snap,
        ShellInput::Command {
            text: "touch $TARGET/a.rs",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        Some(&inherited),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
        None,
    );
    assert!(
        env_hit.is_some(),
        "inherited env var pointing to protected project must block"
    );

    // `GIT_DIR` in inherited port/base env pointing to protected project MUST block (Tor 2 R2-10)!
    let mut git_env = BTreeMap::new();
    git_env.insert("GIT_DIR".into(), proj_s.clone());
    let (git_hit, _) = evaluate_shell_with_env(
        &snap,
        ShellInput::Command {
            text: "git status",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        Some(&git_env),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
        None,
    );
    assert!(
        git_hit.is_some(),
        "inherited GIT_DIR into protected project must block"
    );

    // Plan:185-187 end-to-end via `evaluate_shell` starting INSIDE protected `proj` (Tor 2 R2-8):
    // - `cd <free> && touch ok.txt`: success-only cd leaves `proj` -> ALLOWED!
    // - `cd <free>; touch bad.txt`: semicolon keeps fallback `proj` -> BLOCKED!
    // - `cd <free> || touch bad.txt`: fallback keeps `proj` -> BLOCKED!
    // - `git commit -m hi`: implicit cwd-sensitive command in `proj` -> BLOCKED!
    let (cd_and_res, _) = evaluate_shell(
        &snap,
        ShellInput::Command {
            text: &format!("cd {free_s} && touch ok.txt"),
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&proj),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
    );
    assert!(
        cd_and_res.is_none(),
        "cd <free> && touch ok.txt from protected cwd must succeed: {cd_and_res:?}"
    );
    for blocked_from_proj in [
        format!("cd {free_s}; touch bad.txt"),
        format!("cd {free_s} || touch bad.txt"),
        "git commit -m hi".to_string(),
    ] {
        let (res, _) = evaluate_shell(
            &snap,
            ShellInput::Command {
                text: &blocked_from_proj,
                dialect: ShellDialect::Posix,
            },
            std::slice::from_ref(&proj),
            &env,
            ProjectProtection::SeOnly,
            false,
            None,
        );
        assert!(
            res.is_some(),
            "`{blocked_from_proj}` started in protected cwd must be blocked"
        );
    }

    // Strict mode blocks recursive read over parent `/arbeit`, allows plain non-recursive `ls` (Plan:192, R3-07)!
    let (strict_rg, _) = evaluate_shell(
        &strict_snap,
        ShellInput::Command {
            text: &format!("rg secret {work_s}"),
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
    );
    assert!(strict_rg.is_some());
    let (strict_ls_implicit, _) = evaluate_shell(
        &strict_snap,
        ShellInput::Command {
            text: "ls",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&work),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
    );
    assert!(
        strict_ls_implicit.is_none(),
        "plain `ls` in parent of Strict project must remain allowed: {strict_ls_implicit:?}"
    );
    let (strict_ls_rec, _) = evaluate_shell(
        &strict_snap,
        ShellInput::Command {
            text: "ls -R",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&work),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
    );
    assert!(
        strict_ls_rec.is_some(),
        "implicit recursive `ls -R` in parent of Strict project must be blocked"
    );
    // Implicit recursive `rg`/`grep` with context & regex flags in parent of Strict project MUST block,
    // while explicit free sibling `N` MUST stay allowed (R4-04, R5-04)!
    for implicit_search in [
        "rg secret",
        "rg -C 3 secret",
        "grep -r secret",
        "grep -r -C 2 -E 'foo|bar'",
        "rg -f pats.txt",
    ] {
        let (res, _) = evaluate_shell(
            &strict_snap,
            ShellInput::Command {
                text: implicit_search,
                dialect: ShellDialect::Posix,
            },
            std::slice::from_ref(&work),
            &env,
            ProjectProtection::SeOnly,
            false,
            None,
        );
        assert!(
            res.is_some(),
            "implicit recursive `{implicit_search}` in parent of Strict project must be blocked"
        );
    }
    for explicit_free in ["rg -C 3 secret N", "grep -r -E 'foo|bar' N"] {
        let (res, _) = evaluate_shell(
            &strict_snap,
            ShellInput::Command {
                text: explicit_free,
                dialect: ShellDialect::Posix,
            },
            std::slice::from_ref(&work),
            &env,
            ProjectProtection::SeOnly,
            false,
            None,
        );
        assert!(
            res.is_none(),
            "`{explicit_free}` targeting free sibling under Strict must stay allowed: {res:?}"
        );
    }
    // Per-command `$PWD` after `cd` into protected project MUST block (R5-05)!
    let (cd_pwd_res, _) = evaluate_shell(
        &snap,
        ShellInput::Command {
            text: &format!("cd {proj_s} && touch $PWD/leak.txt"),
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        &env,
        ProjectProtection::SeOnly,
        false,
        None,
    );
    assert!(
        cd_pwd_res.is_some(),
        "`cd <proj> && touch $PWD/leak.txt` must block via per-command PWD expansion"
    );

    // Relative `GIT_DIR` in isolated env resolves against effective base dir and blocks
    // protected sibling while allowing free sibling (R3-08, R4-09)!
    let proj_name = proj.file_name().unwrap().to_string_lossy();
    let empty_base = BTreeMap::new();
    let mut rel_git = BTreeMap::new();
    rel_git.insert("GIT_DIR".into(), format!("../{proj_name}"));
    let (rel_git_res, _) = evaluate_shell_with_env(
        &snap,
        ShellInput::Command {
            text: "git status",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        Some(&empty_base),
        &rel_git,
        ProjectProtection::SeOnly,
        false,
        None,
        None,
    );
    let rel_git_err = rel_git_res.expect("relative GIT_DIR into protected project must block");
    assert!(
        rel_git_err.contains("CreativeToolsHub") && rel_git_err.contains("geschützt"),
        "expected protected-project refusal for relative GIT_DIR, got: {rel_git_err}"
    );
    let free_sibling = work.join("FreeSibling");
    std::fs::create_dir_all(&free_sibling).unwrap();
    let mut rel_free_git = BTreeMap::new();
    rel_free_git.insert("GIT_DIR".into(), "../FreeSibling".into());
    let (rel_free_res, _) = evaluate_shell_with_env(
        &snap,
        ShellInput::Command {
            text: "git status",
            dialect: ShellDialect::Posix,
        },
        std::slice::from_ref(&free),
        Some(&empty_base),
        &rel_free_git,
        ProjectProtection::SeOnly,
        false,
        None,
        None,
    );
    assert!(
        rel_free_res.is_none(),
        "relative GIT_DIR into unprotected sibling must be allowed: {rel_free_res:?}"
    );

    let eval_posix = |text: &str, start: &Path, e: &BTreeMap<String, String>| {
        evaluate_shell_with_env(
            &snap,
            ShellInput::Command {
                text,
                dialect: ShellDialect::Posix,
            },
            &[start.to_path_buf()],
            Some(&empty_base),
            e,
            ProjectProtection::SeOnly,
            false,
            None,
            None,
        )
        .0
    };
    // Counterexamples allowed in GhostOnly!
    for allowed in [
        format!("echo ok > {free_s}/note.txt"),
        format!("ls {work_s}"),
        "df -h /".to_string(),
        "adb devices".to_string(),
        format!("git commit -m \"ref {proj_s} safely\""),
    ] {
        assert!(
            eval_posix(&allowed, &free, &env).is_none(),
            "allow: {allowed}"
        );
    }

    // R6-04 / R7-04 / R7-05 / R8-02 / R8-03: isolated POSIX `cd -`, `OLDPWD`, and `pushd`/`popd`
    // across 3 real temp dirs using relative forward-slash paths (never inherits runner OLDPWD)!
    let free2 = work.join("FreeSibling2");
    std::fs::create_dir_all(&free2).unwrap();
    let mut free_old_env = BTreeMap::new();
    free_old_env.insert("OLDPWD".into(), free_s.clone());
    for (cmd, start, e) in [
        ("cd ../FreeSibling && touch \"$PWD/ok.txt\"", proj.as_path(), &empty_base),
        ("echo '$OLDPWD'", free.as_path(), &empty_base),
        ("cd - && touch \"$PWD/ok.txt\"", free2.as_path(), &free_old_env),
        ("touch \"$OLDPWD/ok.txt\"", free2.as_path(), &free_old_env),
        (
            "pushd ../FreeSibling && pushd ../FreeSibling2 && popd && cd - && touch \"$PWD/ok.txt\"",
            proj.as_path(),
            &empty_base,
        ),
        (
            "cd FreeSibling && cd ../FreeSibling2 && cd - && touch \"$PWD/ok.txt\"",
            work.as_path(),
            &empty_base,
        ),
    ] {
        assert!(eval_posix(cmd, start, e).is_none(), "expected allow: {cmd}");
    }
    let cd_ret = eval_posix(
        "cd ../FreeSibling && cd - && touch \"$PWD/leak.txt\"",
        &proj,
        &empty_base,
    )
    .expect("cd - back into proj must be blocked");
    assert!(
        cd_ret.contains("CreativeToolsHub") && cd_ret.contains("im geschützten Projekt"),
        "{cd_ret}"
    );
    for (cmd, start) in [
        ("cd - && touch \"$PWD/leak.txt\"", free.as_path()),
        ("touch \"$OLDPWD/leak.txt\"", free.as_path()),
        (
            "pushd ../FreeSibling && popd && touch \"$PWD/leak.txt\"",
            proj.as_path(),
        ),
        ("popd && touch ok.txt", free.as_path()),
    ] {
        assert!(
            eval_posix(cmd, start, &empty_base).is_some(),
            "expected block: {cmd}"
        );
    }

    // Symlink `L` as `cwd`/`workdir` MUST be caught via `path_id`!
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let link = work.join("L");
        symlink(&proj, &link).unwrap();
        assert!(eval_posix("touch leaked.txt", &link, &env).is_some());

        let best = path_id::resolve_best_effort(&link.join("src/a.rs"));
        let expected = path_id::resolve_best_effort(&proj.join("src/a.rs"));
        assert_eq!(best, expected);
        assert!(crate::project::core::protect::lexical_overlaps(
            &best.to_string_lossy(),
            &plain_path(&proj).to_string_lossy(),
            crate::project::core::protect::AccessReach::Entry,
            false,
        ));
    }
}
