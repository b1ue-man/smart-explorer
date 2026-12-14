//! Platform-neutral unit tests for the shell analyzer and central `se`
//! administration classifier (plan M6, T1-10, T1-15, R2-F, R2-G, Tor 2 T2-08).
use std::collections::BTreeMap;

use crate::project::core::shell_scan::{
    extract_script_path_tokens, scan_shell, se_admin_refusal, CandidateKind, ShellDialect,
    ShellInput,
};

fn scan_posix(cmd: &str, base: &str) -> crate::project::core::shell_scan::ScanReport {
    scan_shell(
        ShellInput::Command {
            text: cmd,
            dialect: ShellDialect::Posix,
        },
        &[base.to_string()],
        &BTreeMap::new(),
    )
}

#[test]
fn project_protect_task_shell_scan_posix_cd_fallback_quoting_and_redirects() {
    // `cd /arbeit && rm P/a`: `rm` sees `/arbeit` as active working dir.
    let r = scan_posix("cd /arbeit && rm P/a", "/tmp");
    assert!(
        r.candidates.iter().any(|c| {
            c.raw == "P/a"
                && matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)
                && c.base_dirs.iter().any(|d| d == "/arbeit")
        }),
        "{:?}",
        r.candidates
    );

    // `cd /tmp; rm a` (semicolon -> fallback keeps prior cwd `/arbeit/P` in case `cd` fails!).
    let r_semi = scan_posix("cd /tmp; rm a", "/arbeit/P");
    let rm_semi = r_semi.candidates.iter().find(|c| c.raw == "a").unwrap();
    assert!(rm_semi.base_dirs.iter().any(|d| d == "/arbeit/P"));
    assert!(rm_semi.base_dirs.iter().any(|d| d == "/tmp"));

    // `cd /tmp && rm a` (`&&` -> success-only releases prior cwd `/arbeit/P`!).
    let r_and = scan_posix("cd /tmp && rm a", "/arbeit/P");
    let rm_and = r_and.candidates.iter().find(|c| c.raw == "a").unwrap();
    assert!(!rm_and.base_dirs.iter().any(|d| d == "/arbeit/P"));
    assert!(rm_and.base_dirs.iter().any(|d| d == "/tmp"));

    // Quote splicing: `Creative''ToolsHub` unquotes to `CreativeToolsHub`.
    let r_quote = scan_posix("touch /work/Creative''ToolsHub/a.txt", "/tmp");
    assert!(r_quote
        .candidates
        .iter()
        .any(|c| c.raw == "/work/CreativeToolsHub/a.txt" && c.kind == CandidateKind::WriteEntry));

    // Single quotes suppress `$HOME` and `$(...)` expansion (Tor 2 T2-08)!
    let r_sq = scan_posix("echo '$HOME/x' '$(rm /arbeit/P/a)'", "/tmp");
    assert!(r_sq.uncertain.is_none(), "{:?}", r_sq.uncertain);
    assert!(!r_sq
        .candidates
        .iter()
        .any(|c| matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)));

    // Unquoted/double-quoted dynamic path substitution fails closed (`uncertain`),
    // while `echo "now: $(date)"` is harmless and `echo $(rm /arbeit/P/a)` scans the inner write!
    let r_dyn = scan_posix("rm $(printf /arbeit/P/a)", "/tmp");
    assert!(
        r_dyn.uncertain.is_some(),
        "dynamic path substitution for rm must set uncertain: {r_dyn:?}"
    );
    let r_echo_date = scan_posix("echo \"now: $(date)\"", "/tmp");
    assert!(r_echo_date.uncertain.is_none(), "{r_echo_date:?}");
    let r_echo_rm = scan_posix("echo $(rm /arbeit/P/a)", "/tmp");
    assert!(
        r_echo_rm.candidates.iter().any(|c| c.raw == "/arbeit/P/a"
            && matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)),
        "{:?}",
        r_echo_rm.candidates
    );

    // Redirection `>/P/a` extracts write candidate `/P/a`.
    let r_redir = scan_posix("echo hi >/P/a", "/tmp");
    assert!(r_redir
        .candidates
        .iter()
        .any(|c| c.raw == "/P/a" && c.kind == CandidateKind::WriteEntry));

    // Command-local `-C` scopes only that command and leaves subsequent free command alone.
    let r_c = scan_posix("git -C /arbeit/P status && ls /tmp", "/free");
    assert!(r_c
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit/P" && c.kind == CandidateKind::WorkingDir));
    let ls_c = r_c.candidates.iter().find(|c| c.raw == "/tmp").unwrap();
    assert!(!ls_c.base_dirs.iter().any(|d| d == "/arbeit/P"));

    // Safe counterexamples AND UTF-8 short flag (`-ä`) safety (Tor 2 T2-08)!
    for safe in ["ls /arbeit", "df -h /", "adb devices", "grep -ä foo /tmp/a"] {
        let rep = scan_posix(safe, "/tmp");
        assert!(
            !rep.candidates
                .iter()
                .any(|c| matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)),
            "unexpected write candidate for `{safe}`: {:?}",
            rep.candidates
        );
    }
    let r_adb_pull = scan_posix("adb pull /sdcard/x /arbeit/P/y", "/tmp");
    assert!(
        r_adb_pull
            .candidates
            .iter()
            .any(|c| c.raw == "/arbeit/P/y" && c.kind == CandidateKind::WriteTree),
        "{:?}",
        r_adb_pull.candidates
    );
    let r_adb_push = scan_posix("adb push /arbeit/P/a /sdcard/", "/tmp");
    assert!(
        r_adb_push
            .candidates
            .iter()
            .any(|c| c.raw == "/arbeit/P/a" && c.kind == CandidateKind::ReadTree),
        "{:?}",
        r_adb_push.candidates
    );
    let r_msg = scan_posix("git commit -m \"mentions /arbeit/P safely\"", "/free");
    assert!(!r_msg.candidates.iter().any(|c| c.raw.contains("/arbeit/P")));
}

#[test]
fn project_protect_task_shell_scan_archives_inline_scripts_and_budget() {
    // Combined & split `tar` flags (Tor 2 T2-08):
    // `-xf` / `-xzf` reads archive and writes target tree; `-cf` / `-czf` writes archive and reads inputs!
    for extract_cmd in ["tar -xf /tmp/a.tar", "tar -xzf /tmp/a.tar.gz"] {
        let r = scan_posix(extract_cmd, "/arbeit/P");
        assert!(
            r.candidates
                .iter()
                .any(|c| c.raw == "/tmp/a.tar" || c.raw == "/tmp/a.tar.gz")
                && r.candidates
                    .iter()
                    .any(|c| c.kind == CandidateKind::ReadEntry),
            "{extract_cmd}: {:?}",
            r.candidates
        );
        assert!(
            r.candidates
                .iter()
                .any(|c| c.kind == CandidateKind::WriteTree
                    && c.base_dirs.iter().any(|d| d == "/arbeit/P")),
            "{extract_cmd}: {:?}",
            r.candidates
        );
    }
    for create_cmd in [
        "tar -cf /tmp/out.tar /arbeit/P",
        "tar -czf /tmp/out.tar.gz /arbeit/P",
    ] {
        let r = scan_posix(create_cmd, "/tmp");
        assert!(
            r.candidates.iter().any(|c| {
                (c.raw == "/tmp/out.tar" || c.raw == "/tmp/out.tar.gz")
                    && c.kind == CandidateKind::WriteEntry
            }),
            "{create_cmd}: {:?}",
            r.candidates
        );
        assert!(
            r.candidates
                .iter()
                .any(|c| c.raw == "/arbeit/P" && c.kind == CandidateKind::ReadTree),
            "{create_cmd}: {:?}",
            r.candidates
        );
    }

    // `python3 -c` extracts embedded script body & path tokens, and fails closed on token overflow!
    let r_py = scan_posix(
        "python3 -c \"open('/arbeit/P/x.txt','w').write('bad')\"",
        "/tmp",
    );
    let body = r_py
        .candidates
        .iter()
        .find(|c| c.kind == CandidateKind::EmbeddedScript)
        .expect("embedded python script");
    let tokens = extract_script_path_tokens(&body.raw).unwrap();
    assert!(tokens.iter().any(|t| t == "/arbeit/P/x.txt"), "{tokens:?}");
    let huge_script = "'/tmp/a' ".repeat(300);
    assert!(
        extract_script_path_tokens(&huge_script).is_err(),
        "script literal budget overflow must fail closed"
    );

    // Recursive deletion `rm -rf /arbeit` -> WriteTree; `rg secret /arbeit` -> ReadTree.
    let r_rm = scan_posix("rm -rf /arbeit", "/tmp");
    assert!(r_rm
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit" && c.kind == CandidateKind::WriteTree));
    let r_rg = scan_posix("rg secret /arbeit", "/tmp");
    assert!(r_rg
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit" && c.kind == CandidateKind::ReadTree));

    // `rg` / recursive `grep` without explicit root MUST emit implicit `.` ReadTree (R4-04, R5-04)!
    for implicit_tree in [
        "rg secret",
        "rg -e secret",
        "rg -C 3 secret",
        "rg -f pats.txt",
        "rg -g '*.rs' -r repl secret",
        "grep -rn secret",
        "grep -r -C 2 -E 'foo|bar'",
        "grep -rf pats.txt",
    ] {
        let r = scan_posix(implicit_tree, "/arbeit");
        assert!(
            r.candidates
                .iter()
                .any(|c| c.raw == "." && c.kind == CandidateKind::ReadTree),
            "`{implicit_tree}` must emit implicit ReadTree at cwd, got: {:?}",
            r.candidates
        );
    }
    for explicit_free in ["rg -C 3 secret /arbeit/N", "grep -r -E 'foo|bar' /arbeit/N"] {
        let r = scan_posix(explicit_free, "/arbeit");
        assert!(
            !r.candidates.iter().any(|c| c.raw == "."),
            "{:?}",
            r.candidates
        );
        assert!(r
            .candidates
            .iter()
            .any(|c| c.raw == "/arbeit/N" && c.kind == CandidateKind::ReadTree));
    }

    // Per-command `PWD` expansion across `cd` & PowerShell `$PWD` vs `$env:PWD` separation (R5-05)!
    let r_cd_pwd = scan_posix("cd /arbeit/Demo && touch $PWD/bad.txt", "/arbeit/Frei");
    assert!(
        r_cd_pwd
            .candidates
            .iter()
            .any(|c| c.raw == "/arbeit/Demo/bad.txt"),
        "POSIX `$PWD` after `cd` must expand to new dir, got: {:?}",
        r_cd_pwd.candidates
    );
    let r_ps_pwd = scan_shell(
        ShellInput::Command {
            text: "Set-Location C:\\Work\\Demo; Set-Content \"$PWD\\bad.txt\" hi",
            dialect: ShellDialect::PowerShell,
        },
        &["C:\\Free".into()],
        &BTreeMap::new(),
    );
    assert!(
        r_ps_pwd
            .candidates
            .iter()
            .any(|c| c.raw == "C:\\Work\\Demo\\bad.txt"),
        "PowerShell `$PWD` after `Set-Location` must expand to new dir, got: {:?}",
        r_ps_pwd.candidates
    );
    let mut ps_env = BTreeMap::new();
    ps_env.insert("PWD".into(), "C:\\EnvOnly".into());
    let r_ps_sep = scan_shell(
        ShellInput::Command {
            text: "Set-Content \"$env:PWD\\e.txt\" hi; Set-Content \"$PWD\\l.txt\" hi",
            dialect: ShellDialect::PowerShell,
        },
        &["C:\\LocOnly".into()],
        &ps_env,
    );
    assert!(r_ps_sep
        .candidates
        .iter()
        .any(|c| c.raw == "C:\\EnvOnly\\e.txt"));
    assert!(r_ps_sep
        .candidates
        .iter()
        .any(|c| c.raw == "C:\\LocOnly\\l.txt"));

    // R6-04 / R7-03 / R7-04: POSIX `cd -`, `OLDPWD` (missing/known/literal/ambiguous),
    // and `pushd`/`popd` predecessor + branched `PWD` stack merge!
    let r_cd_dash = scan_posix(
        "cd /arbeit/P && cd /free && cd - && touch \"$PWD/leak.txt\"",
        "/start",
    );
    assert!(r_cd_dash.uncertain.is_none(), "{:?}", r_cd_dash.uncertain);
    assert!(!r_cd_dash.candidates.iter().any(|c| c.raw == "-"));
    assert!(r_cd_dash
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit/P/leak.txt" && c.kind == CandidateKind::WriteEntry));
    assert!(scan_posix("cd - && touch \"$PWD/leak.txt\"", "/free")
        .uncertain
        .is_some());
    // R7-03: missing, known single, single-quoted literal, and ambiguous `OLDPWD`!
    assert!(scan_posix("touch \"$OLDPWD/leak.txt\"", "/free")
        .uncertain
        .is_some());
    let r_old_known = scan_posix(
        "cd /arbeit/P && cd /free && touch \"$OLDPWD/leak.txt\"",
        "/start",
    );
    assert!(
        r_old_known.uncertain.is_none(),
        "{:?}",
        r_old_known.uncertain
    );
    assert!(r_old_known
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit/P/leak.txt" && c.kind == CandidateKind::WriteEntry));
    assert!(scan_posix("echo '$OLDPWD'", "/free").uncertain.is_none());
    assert!(
        scan_posix("cd /arbeit/P; touch \"$OLDPWD/leak.txt\"", "/free")
            .uncertain
            .is_some()
    );
    assert!(scan_posix(
        "cd /a && cd /b; cd /c && touch \"$OLDPWD/leak.txt\"",
        "/free"
    )
    .uncertain
    .is_some());
    // R7-04: `pushd`/`popd` updates predecessor + branched `PWD` preserves merged stack!
    let r_stack = scan_posix(
        "pushd /free1 && pushd /free2 && popd && cd - && touch \"$PWD/ok.txt\"",
        "/arbeit/P",
    );
    assert!(r_stack.uncertain.is_none(), "{:?}", r_stack.uncertain);
    assert!(r_stack
        .candidates
        .iter()
        .any(|c| c.raw == "/free2/ok.txt" && c.kind == CandidateKind::WriteEntry));
    assert!(!r_stack
        .candidates
        .iter()
        .any(|c| c.raw == "/arbeit/P/ok.txt"));
    let r_branch_stack = scan_posix(
        "cd /arbeit/P; pushd \"$PWD/sub\" && popd && touch \"$PWD/leak.txt\"",
        "/free",
    );
    assert!(
        r_branch_stack
            .candidates
            .iter()
            .any(|c| c.raw == "/arbeit/P/leak.txt" && c.kind == CandidateKind::WriteEntry),
        "branched PWD pushd+popd must preserve /arbeit/P on stack: {:?}",
        r_branch_stack.candidates
    );
    assert!(scan_posix("popd && touch ok.txt", "/free")
        .uncertain
        .is_some());
    assert!(scan_posix("pushd /free1; popd", "/free")
        .uncertain
        .is_some());

    // PowerShell dialect: Set-Location + Set-Content.
    let r_ps = scan_shell(
        ShellInput::Command {
            text: "Set-Location C:\\Work\\P; Set-Content out.txt 'hi'",
            dialect: ShellDialect::PowerShell,
        },
        &["C:\\Free".into()],
        &BTreeMap::new(),
    );
    assert!(r_ps
        .candidates
        .iter()
        .any(|c| c.raw == "out.txt" && c.base_dirs.iter().any(|d| d.contains("Work\\P"))));

    // Shell state mutation taints persistent session.
    assert!(scan_posix("alias rm='echo nope'", "/tmp").env_taints_session);

    // Budgets fail closed across huge commands, oversized argv, and oversized base_dirs (Tor 2 T2-08).
    let huge = "echo a; ".repeat(600);
    assert!(scan_posix(&huge, "/tmp").uncertain.is_some());
    let big_argv: Vec<String> = (0..600).map(|i| format!("/tmp/f{i}")).collect();
    let r_argv = scan_shell(
        ShellInput::Argv {
            program: "touch",
            args: &big_argv,
        },
        &["/tmp".to_string()],
        &BTreeMap::new(),
    );
    assert!(r_argv.uncertain.is_some());
    let many_dirs: Vec<String> = (0..25).map(|i| format!("/tmp/d{i}")).collect();
    let r_dirs = scan_shell(
        ShellInput::Command {
            text: "touch a.txt",
            dialect: ShellDialect::Posix,
        },
        &many_dirs,
        &BTreeMap::new(),
    );
    assert!(r_dirs.uncertain.is_some());

    // Initial vars count & expanded output byte budgets fail closed (Tor 2 R2-8)!
    let many_vars: BTreeMap<String, String> = (0..70)
        .map(|i| (format!("V{i}"), format!("/tmp/v{i}")))
        .collect();
    let r_vars = scan_shell(
        ShellInput::Command {
            text: "echo ok",
            dialect: ShellDialect::Posix,
        },
        &["/tmp".to_string()],
        &many_vars,
    );
    assert!(
        r_vars
            .uncertain
            .as_deref()
            .is_some_and(|u| u.contains("var_budget")),
        "{:?}",
        r_vars.uncertain
    );
    let mut big_var = BTreeMap::new();
    big_var.insert("BIG".into(), "x".repeat(4096));
    let blowup_cmd = format!("echo {}", "$BIG ".repeat(20));
    let r_blow = scan_shell(
        ShellInput::Command {
            text: &blowup_cmd,
            dialect: ShellDialect::Posix,
        },
        &["/tmp".to_string()],
        &big_var,
    );
    assert!(
        r_blow
            .uncertain
            .as_deref()
            .is_some_and(|u| u.contains("expansion_budget")),
        "{:?}",
        r_blow.uncertain
    );
}

#[test]
fn project_protect_task_se_admin_refusal_parity_and_protect_commands() {
    let words = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    for cmd in [
        &["se", "project", "protect", "Demo", "off"][..],
        &["SE.EXE", "project", "protect", "Demo", "strict", "--system"][..],
        &[
            "/usr/local/bin/se",
            "project",
            "protect-system",
            "add",
            "/work/P",
            "strict",
        ][..],
        &["se", "project", "protect-system", "remove", "/work/P"][..],
        &["se", "masks", "disable", "L1"][..],
        &["se", "elevated", "project-protect", "deadbeef"][..],
        &["se", "hook", "claude"][..],
        &["se", "plugin", "uninstall", "agy"][..],
        &["se", "plugin", "retire-installation"][..],
        &["se", "project", "view-run", "Demo", "v1", "--", "id"][..],
    ] {
        assert!(
            se_admin_refusal(&words(cmd), true, true).is_some(),
            "expected refusal for {cmd:?}"
        );
    }

    for allowed in [
        &["se", "project", "protect-status", "--json"][..],
        &["se", "project", "protect-system", "list", "--json"][..],
        &["se", "project", "protect", "--help"][..],
        &["se", "project", "protect-system", "--help"][..],
        &["se", "masks", "list"][..],
        &["se", "masks", "status"][..],
        &["se", "status"][..],
    ] {
        assert!(
            se_admin_refusal(&words(allowed), true, true).is_none(),
            "expected allow for {allowed:?}"
        );
    }
}
