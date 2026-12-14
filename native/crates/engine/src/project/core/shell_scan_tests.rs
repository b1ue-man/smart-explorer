//! Platform-neutral unit tests for the shell analyzer and central `se`
//! administration classifier (plan M6, T1-10, T1-15, R2-F, R2-G).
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
    assert!(
        rm_semi.base_dirs.iter().any(|d| d == "/arbeit/P"),
        "{:?}",
        rm_semi
    );
    assert!(
        rm_semi.base_dirs.iter().any(|d| d == "/tmp"),
        "{:?}",
        rm_semi
    );

    // `cd /tmp && rm a` (`&&` -> success-only releases prior cwd `/arbeit/P`!).
    let r_and = scan_posix("cd /tmp && rm a", "/arbeit/P");
    let rm_and = r_and.candidates.iter().find(|c| c.raw == "a").unwrap();
    assert!(
        !rm_and.base_dirs.iter().any(|d| d == "/arbeit/P"),
        "{:?}",
        rm_and
    );
    assert!(rm_and.base_dirs.iter().any(|d| d == "/tmp"), "{:?}", rm_and);

    // Quote splicing: `Creative''ToolsHub` unquotes to `CreativeToolsHub`.
    let r_quote = scan_posix("touch /work/Creative''ToolsHub/a.txt", "/tmp");
    assert!(r_quote
        .candidates
        .iter()
        .any(|c| c.raw == "/work/CreativeToolsHub/a.txt" && c.kind == CandidateKind::WriteEntry));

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
    assert!(
        !ls_c.base_dirs.iter().any(|d| d == "/arbeit/P"),
        "{:?}",
        ls_c
    );

    // Safe counterexamples: `ls /arbeit` (ReadEntry, not WriteTree!), `df -h /`, `adb devices`,
    // `git commit -m "... P ..."` (message string, not path target when cwd is free).
    let r_ls = scan_posix("ls /arbeit", "/tmp");
    assert!(!r_ls
        .candidates
        .iter()
        .any(|c| matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)));
    let r_df = scan_posix("df -h /", "/tmp");
    assert!(!r_df
        .candidates
        .iter()
        .any(|c| matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)));
    let r_adb = scan_posix("adb devices", "/tmp");
    assert!(!r_adb
        .candidates
        .iter()
        .any(|c| matches!(c.kind, CandidateKind::WriteEntry | CandidateKind::WriteTree)));
    let r_msg = scan_posix("git commit -m \"mentions /arbeit/P safely\"", "/free");
    assert!(
        !r_msg.candidates.iter().any(|c| c.raw.contains("/arbeit/P")),
        "{:?}",
        r_msg.candidates
    );
}

#[test]
fn project_protect_task_shell_scan_archives_inline_scripts_and_budget() {
    // `tar -xf` extracts into cwd (WriteTree at cwd); `tar -cf out.tar /arbeit/P` writes `out.tar` and reads `/arbeit/P`.
    let r_xf = scan_posix("tar -xf /tmp/a.tar", "/arbeit/P");
    assert!(
        r_xf.candidates
            .iter()
            .any(|c| c.kind == CandidateKind::WriteTree
                && c.base_dirs.iter().any(|d| d == "/arbeit/P")),
        "{:?}",
        r_xf.candidates
    );
    let r_cf = scan_posix("tar -cf /tmp/out.tar /arbeit/P", "/tmp");
    assert!(
        r_cf.candidates
            .iter()
            .any(|c| c.raw == "/tmp/out.tar" && c.kind == CandidateKind::WriteEntry),
        "{:?}",
        r_cf.candidates
    );

    // `python3 -c` extracts embedded script body & path tokens (relative & absolute).
    let r_py = scan_posix(
        "python3 -c \"open('/arbeit/P/x.txt','w').write('bad')\"",
        "/tmp",
    );
    let body = r_py
        .candidates
        .iter()
        .find(|c| c.kind == CandidateKind::EmbeddedScript)
        .expect("embedded python script");
    let tokens = extract_script_path_tokens(&body.raw);
    assert!(tokens.iter().any(|t| t == "/arbeit/P/x.txt"), "{tokens:?}");

    // Recursive deletion `rm -rf /arbeit` classified as WriteTree.
    let r_rm = scan_posix("rm -rf /arbeit", "/tmp");
    assert!(
        r_rm.candidates
            .iter()
            .any(|c| c.raw == "/arbeit" && c.kind == CandidateKind::WriteTree),
        "{:?}",
        r_rm.candidates
    );

    // Strict recursive read `rg x /arbeit` classified as ReadTree.
    let r_rg = scan_posix("rg secret /arbeit", "/tmp");
    assert!(
        r_rg.candidates
            .iter()
            .any(|c| c.raw == "/arbeit" && c.kind == CandidateKind::ReadTree),
        "{:?}",
        r_rg.candidates
    );

    // PowerShell dialect: backtick escaping, Set-Location, redirection, tainting.
    let r_ps = scan_shell(
        ShellInput::Command {
            text: "Set-Location C:\\Work\\P; Set-Content out.txt 'hi'",
            dialect: ShellDialect::PowerShell,
        },
        &["C:\\Free".into()],
        &BTreeMap::new(),
    );
    assert!(
        r_ps.candidates
            .iter()
            .any(|c| c.raw == "out.txt" && c.base_dirs.iter().any(|d| d.contains("Work\\P"))),
        "{:?}",
        r_ps.candidates
    );

    // Shell state mutation taints persistent session.
    let r_alias = scan_posix("alias rm='echo nope'", "/tmp");
    assert!(r_alias.env_taints_session);

    // Budget overflow (deeply nested subshells / huge command) fails closed (`uncertain.is_some()`).
    let deep = format!("{}echo hi{}", "sh -c '".repeat(8), "'".repeat(8));
    let r_deep = scan_posix(&deep, "/tmp");
    assert!(r_deep.uncertain.is_some() || !r_deep.candidates.is_empty());
    let huge = "echo a; ".repeat(600);
    let r_huge = scan_posix(&huge, "/tmp");
    assert!(
        r_huge.uncertain.is_some(),
        "expected fail-closed budget overflow"
    );
}

#[test]
fn project_protect_task_se_admin_refusal_parity_and_protect_commands() {
    let words = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    // Protected admin commands refused when enforcing (and for SE.EXE case-insensitive).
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

    // Read-only diagnostic commands remain allowed!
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
