//! Hook registrations and the managed hardening documents
//! (docs/refs/agenten-sperre-elevation-2026-11-28.md §1.3, §1.8, §1.9, §2.1).
use super::hook_install::{self, claude_handler, claude_hooks, codex_trust_hash, CodexEvent};
use super::hook_managed::{self, ManagedRequest};
use serde_json::json;
use std::path::{Path, PathBuf};

#[test]
fn masks_lock_task_claude_hook_blocks_failures_and_passes_without_se() {
    let unix = claude_handler(Path::new("/opt/se dir/it's/se"), false);
    assert_eq!(
        unix["command"],
        json!("[ -x '/opt/se dir/it'\\''s/se' ] || exit 0; exec '/opt/se dir/it'\\''s/se' hook claude")
    );
    assert_eq!(unix["onFailure"], json!("block"));
    assert_eq!(unix["timeout"], json!(hook_install::TIMEOUT_SECONDS));
    assert!(unix.get("shell").is_none());
    let windows = claude_handler(Path::new(r"C:\Program Files\Smart Explorer\se.exe"), true);
    assert_eq!(windows["shell"], json!("powershell"));
    assert_eq!(
        windows["command"],
        json!(
            r"if (Test-Path -LiteralPath 'C:\Program Files\Smart Explorer\se.exe' -PathType Leaf) { & 'C:\Program Files\Smart Explorer\se.exe' hook claude; exit $LASTEXITCODE } else { exit 0 }"
        )
    );
    // PowerShell's typographic single quotes end a quoted string as well.
    let quoted = claude_handler(Path::new(r"C:\Users\O’Brien‘s\se.exe"), true);
    assert_eq!(
        quoted["command"],
        json!(
            r"if (Test-Path -LiteralPath 'C:\Users\O’’Brien‘‘s\se.exe' -PathType Leaf) { & 'C:\Users\O’’Brien‘‘s\se.exe' hook claude; exit $LASTEXITCODE } else { exit 0 }"
        )
    );
    let hooks = claude_hooks(Path::new("/opt/se"), false);
    assert_eq!(hooks["PreToolUse"][0]["matcher"], json!("*"));
    assert_eq!(
        hooks["PreSkillShellCommand"][0]["hooks"][0],
        claude_handler(Path::new("/opt/se"), false)
    );
    // D22: the end of a job a `shell`/`exec` call left running wakes the
    // model through an async hook of the same command.
    let job = &hooks["PostToolUse"][0];
    assert_eq!(
        job["matcher"],
        json!("^mcp__plugin_smart-explorer_se__(shell|exec)$")
    );
    let handler = &job["hooks"][0];
    assert_eq!(handler["async"], json!(true));
    assert_eq!(handler["asyncRewake"], json!(true));
    assert!(handler["timeout"].as_u64().unwrap() < 2_147_483);
    assert!(handler.get("onFailure").is_none());
    assert_eq!(
        handler["command"],
        claude_handler(Path::new("/opt/se"), false)["command"]
    );
}

/// The command really lets a call through when the launcher is gone, and
/// passes the exit status of a present program on.
#[cfg(unix)]
#[test]
fn masks_lock_task_claude_hook_command_runs_in_sh() {
    let missing = claude_handler(Path::new("/nonexistent/se-hook-test/se"), false);
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(missing["command"].as_str().unwrap())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    let present = claude_handler(Path::new("/bin/false"), false);
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(present["command"].as_str().unwrap())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn masks_lock_task_codex_trust_hash_follows_codex_normalization() {
    // SHA-256 of the key-sorted compact JSON of {event_name, matcher,
    // hooks:[{async,command,timeout,type}]} (CX-src discovery.rs hook_hash).
    let pre = |command: &str| {
        codex_trust_hash(
            CodexEvent::PreToolUse,
            Some(hook_install::CODEX_MATCHER),
            command,
        )
    };
    assert_eq!(
        pre("'/opt/se/se' hook codex"),
        "sha256:07c08f1769ab6cd6acb34b7ec35099e4575eef80e1925276756732fb9b7b155d"
    );
    assert_eq!(
        pre(r#""C:\Program Files\Smart Explorer\se.exe" hook codex"#),
        "sha256:a14028397249e1ccfc9c038d839faa088f229cdf8735c220b56781810691968f"
    );
    let (command, windows) = hook_install::codex_commands(Path::new("/opt/se/se"));
    assert_eq!(command, "'/opt/se/se' hook codex");
    // One line for PowerShell and cmd.exe (Codex runs it in either).
    assert_eq!(
        windows,
        r##"set se_hook=`" <#" & "/opt/se/se" hook codex && rem "#> ; & '/opt/se/se' hook codex; exit $LASTEXITCODE"##
    );
    // cmd.exe runs the drive path without `\\?\`; a path that needs the
    // prefix keeps it.
    for (registered, shown) in [
        (r"\\?\D:\a\se\se.exe", r"D:\a\se\se.exe"),
        (r"C:\Program Files\se\se.exe", r"C:\Program Files\se\se.exe"),
        (r"\\?\UNC\srv\share\se.exe", r"\\?\UNC\srv\share\se.exe"),
        (r"\\?\D:\odd.\se.exe", r"\\?\D:\odd.\se.exe"),
    ] {
        let (_, windows) = hook_install::codex_commands(Path::new(registered));
        assert_eq!(
            windows,
            hook_install::windows_command(shown, "hook codex", false),
            "{registered}"
        );
    }
    let long = format!(r"\\?\D:\{}\se.exe", "x".repeat(260));
    let (_, windows) = hook_install::codex_commands(Path::new(&long));
    assert_eq!(
        windows,
        hook_install::windows_command(&long, "hook codex", false)
    );
    // cmd.exe: every `%` outside the quotes; `!` and `^` escaped only under
    // delayed expansion and only in a word with a `!`. PowerShell: its
    // typographic single quotes doubled.
    let odd = r"C:\a%b%\c’d!^\se.exe";
    assert_eq!(
        hook_install::windows_command(odd, "hook codex", false),
        r##"set se_hook=`" <#" & "C:\a"^%"b"^%"\c’d!^\se.exe" hook codex && rem "#> ; & 'C:\a%b%\c’’d!^\se.exe' hook codex; exit $LASTEXITCODE"##
    );
    assert_eq!(
        hook_install::windows_command(odd, "hook codex", true),
        r##"set se_hook=`" <#" & "C:\a"^%"b"^%"\c’d^!^^\se.exe" hook codex && rem "#> ; & 'C:\a%b%\c’’d!^\se.exe' hook codex; exit $LASTEXITCODE"##
    );
    assert_eq!(
        hook_install::windows_command(r"C:\x^\se.exe", "hook codex", true),
        hook_install::windows_command(r"C:\x^\se.exe", "hook codex", false)
    );
    assert_eq!(
        hook_install::codex_state_key(
            Path::new("/home/u/.codex/config.toml"),
            CodexEvent::PreToolUse,
            2
        ),
        "/home/u/.codex/config.toml:pre_tool_use:2:0"
    );
}

/// The Windows hook commands run under the shells the hosts start them with
/// (Codex: `%COMSPEC% /C "…"` as a raw argument, with cmd.exe's delayed
/// expansion off and on, or `-NoProfile -Command …` of Windows PowerShell
/// and PowerShell 7; Claude Code: PowerShell) from a folder whose name holds
/// the characters either shell reads specially. The program receives its
/// arguments and the hook input, its standard output alone reaches the host,
/// its exit status comes back, and neither shell writes to standard error.
#[cfg(windows)]
#[test]
fn masks_lock_task_windows_hook_commands_run_in_cmd_and_powershell() {
    use std::io::Write;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let root = std::env::temp_dir().join(format!("se-hook-shells-{}", std::process::id()));
    let folder = root.join("a b %PATH% !OS! ^&()' ’‘ $HOME $(x) `t „“” {}#@;,=+~ [x] ü");
    std::fs::create_dir_all(&folder).unwrap();
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    std::fs::copy(system.join("findstr.exe"), folder.join("findstr.exe")).unwrap();
    let findstr = folder.join("findstr.exe").to_string_lossy().into_owned();
    let missing = folder.join("missing.exe").to_string_lossy().into_owned();
    // findstr copies matching lines byte for byte: the UTF-8 input comes back
    // unchanged only when neither shell re-encodes standard input or output.
    let input = "se-hook-input ü € \u{1F600}\r\n".as_bytes();
    // (exit status, standard output, standard error) of `line` in `shell`.
    let run = |shell: &str, line: &str| -> (Option<i32>, Vec<u8>, String) {
        let mut command = Command::new(match shell {
            "cmd" | "cmd-delayed" => "cmd.exe",
            other => other,
        });
        match shell {
            "cmd" => command
                .args(["/V:OFF", "/C"])
                .raw_arg(format!("\"{line}\"")),
            "cmd-delayed" => command.args(["/V:ON", "/C"]).raw_arg(format!("\"{line}\"")),
            _ => command.args(["-NoProfile", "-Command", line]),
        };
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| panic!("{shell}: {error}"));
        child.stdin.take().unwrap().write_all(input).unwrap();
        let output = child.wait_with_output().unwrap();
        (
            output.status.code(),
            output.stdout,
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    let echo = "/B /L se-hook";
    let mut powershells = vec!["powershell.exe"];
    if Command::new("pwsh.exe")
        .args(["-NoProfile", "-Command", "exit 0"])
        .status()
        .is_ok_and(|status| status.success())
    {
        powershells.push("pwsh.exe");
    }
    let no_match = "/C:no-such-text";
    // Every shell and case runs; the mismatches are reported together.
    let mut mismatches = Vec::new();
    let mut check = |shell: &str, line: String, expected: (Option<i32>, &[u8])| {
        let (code, stdout, stderr) = run(shell, &line);
        if (code, stdout.as_slice(), stderr.as_str()) != (expected.0, expected.1, "") {
            mismatches.push(format!(
                "{shell}: {line}\n  expected {:?} {:?}, got {code:?} {:?}, stderr {stderr:?}",
                expected.0,
                String::from_utf8_lossy(expected.1),
                String::from_utf8_lossy(&stdout),
            ));
        }
    };
    for delayed in [false, true] {
        let cmd = if delayed { "cmd-delayed" } else { "cmd" };
        for shell in std::iter::once(cmd).chain(powershells.iter().copied()) {
            let line = hook_install::windows_command(&findstr, echo, delayed);
            check(shell, line, (Some(0), input));
            let line = hook_install::windows_command(&findstr, no_match, delayed);
            check(shell, line, (Some(1), b""));
        }
    }
    for shell in &powershells {
        check(
            shell,
            hook_install::powershell_command(&findstr, echo),
            (Some(0), input),
        );
        check(
            shell,
            hook_install::powershell_command(&findstr, no_match),
            (Some(1), b""),
        );
        check(
            shell,
            hook_install::powershell_command(&missing, "hook claude"),
            (Some(0), b""),
        );
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn masks_lock_task_managed_claude_document_hook_and_deny_rules() {
    let request = ManagedRequest {
        launcher: PathBuf::from("/opt/se"),
        deny_paths: vec![
            PathBuf::from("/work/secret/"),
            PathBuf::from(r"C:\Users\u\Projekt"),
            PathBuf::from("relative/ignored"),
        ],
        skill_shell_off: true,
        claude: true,
        codex: false,
    };
    let document = hook_managed::claude_document(&request, false);
    // No `PreSkillShellCommand`: hosts up to 2.1.331 open a dialog for a
    // settings file naming it; the setting stops skill shell commands. No job
    // hook either; the Project Sync groups are there (plan 2026-12-08 C6).
    let plugin = claude_hooks(Path::new("/opt/se"), false);
    assert_eq!(
        document["hooks"],
        json!({
            "PreToolUse": plugin["PreToolUse"],
            "PostToolUse": [plugin["PostToolUse"][1]],
            "Stop": plugin["Stop"],
        })
    );
    assert_eq!(document["disableSkillShellExecution"], json!(true));
    let unlocked = ManagedRequest {
        skill_shell_off: false,
        ..request.clone()
    };
    assert!(hook_managed::claude_document(&unlocked, false)
        .get("disableSkillShellExecution")
        .is_none());
    assert_eq!(
        document["permissions"]["deny"],
        json!([
            "Edit(//c/Users/u/Projekt)",
            "Edit(//c/Users/u/Projekt/**)",
            "Edit(//work/secret)",
            "Edit(//work/secret/**)",
            "Read(//c/Users/u/Projekt)",
            "Read(//c/Users/u/Projekt/**)",
            "Read(//work/secret)",
            "Read(//work/secret/**)",
        ])
    );
    assert_eq!(hook_managed::rule_path(Path::new("/")), Some("//".into()));
    assert_eq!(
        hook_managed::deny_rules(&[PathBuf::from("/")]),
        vec!["Edit(//)", "Edit(//**)", "Read(//)", "Read(//**)"]
    );
    assert!(hook_managed::claude_dropin().ends_with("managed-settings.d/90-smart-explorer.json"));
}

#[test]
fn masks_lock_task_managed_codex_requirements_merge_and_remove() {
    let before = "# admin policy\nallow_managed_hooks_only = true\n\n[[hooks.PreToolUse]]\nmatcher = \"^Bash$\"\n\n[[hooks.PreToolUse.hooks]]\ntype = \"command\"\ncommand = \"/usr/local/bin/policy\"\n";
    let launcher = Path::new("/opt/se");
    let after = hook_managed::codex_document(Some(before), launcher).unwrap();
    assert!(
        after.starts_with("# admin policy\nallow_managed_hooks_only = true\n"),
        "{after}"
    );
    assert!(
        after.contains("command = \"/usr/local/bin/policy\""),
        "{after}"
    );
    assert!(after.contains("hook codex"), "{after}");
    let parsed: toml_edit::DocumentMut = after.parse().unwrap();
    let groups = parsed["hooks"]["PreToolUse"].as_array_of_tables().unwrap();
    assert_eq!(groups.len(), 2);
    assert!(hook_install::is_se_codex_group(groups.get(1).unwrap()));
    // A second run replaces the se group instead of adding one.
    let again = hook_managed::codex_document(Some(&after), Path::new("/opt/se2")).unwrap();
    let parsed: toml_edit::DocumentMut = again.parse().unwrap();
    assert_eq!(
        parsed["hooks"]["PreToolUse"]
            .as_array_of_tables()
            .unwrap()
            .len(),
        2
    );
    assert!(again.contains("'/opt/se2' hook codex"));
    let removed = hook_managed::codex_without_se(&again).unwrap().unwrap();
    assert!(!removed.contains("hook codex"), "{removed}");
    assert!(removed.contains("/usr/local/bin/policy"), "{removed}");
    let only_se = hook_managed::codex_document(None, launcher).unwrap();
    assert_eq!(hook_managed::codex_without_se(&only_se).unwrap(), None);
    assert!(hook_managed::codex_document(Some("[hooks\n"), launcher).is_err());
    assert!(hook_managed::codex_document(Some("hooks = 1\n"), launcher).is_err());
}

/// Project Sync groups of both hosts (plan 2026-12-08 C4 „Stellen
/// Host-Hooks“, C6 „Installation“, M7).
#[test]
fn project_sync_task_claude_hooks_have_stop_and_project_post_tool_use() {
    let se = Path::new("/opt/se");
    let hooks = claude_hooks(se, false);
    // The job group stays first and unchanged.
    assert_eq!(
        hooks["PostToolUse"][0]["matcher"],
        json!(hook_install::claude_job_matcher())
    );
    let project = &hooks["PostToolUse"][1];
    assert_eq!(
        project["matcher"],
        json!("^(Write|Edit|MultiEdit|NotebookEdit|mcp__plugin_smart-explorer_se__(write|edit|apply_patch|replace|mkdir|remove|copy|move))$")
    );
    // Synchronous: the handler of `PreToolUse`, not the async job handler.
    assert_eq!(project["hooks"][0], claude_handler(se, false));
    let stop = &hooks["Stop"];
    assert_eq!(stop.as_array().map(Vec::len), Some(1));
    assert!(stop[0].get("matcher").is_none());
    let handler = &stop[0]["hooks"][0];
    assert!(handler.get("onFailure").is_none());
    assert!(handler.get("async").is_none());
    assert_eq!(handler["command"], claude_handler(se, false)["command"]);
    assert!(hooks.get("SubagentStop").is_none());
    assert!(hook_install::is_job_tool(
        "mcp__plugin_smart-explorer_se__shell"
    ));
    assert!(!hook_install::is_job_tool(
        "mcp__plugin_smart-explorer_se__write"
    ));
    assert!(!hook_install::is_job_tool("Write"));
}

#[test]
fn project_sync_task_codex_stop_and_post_tool_use_hash_keys_and_managed() {
    use sha2::{Digest, Sha256};
    let hash = |text: String| format!("sha256:{:x}", Sha256::digest(text.as_bytes()));
    let command = "'/opt/se/se' hook codex";
    let handler = format!(
        r#"[{{"async":false,"command":"{command}","timeout":{},"type":"command"}}]"#,
        hook_install::TIMEOUT_SECONDS
    );
    // Field order of CX-src `hook_hash`: the identity {event_name, group}
    // key-sorted, without `matcher` when the group has none.
    assert_eq!(
        codex_trust_hash(CodexEvent::Stop, None, command),
        hash(format!(r#"{{"event_name":"stop","hooks":{handler}}}"#))
    );
    assert_eq!(
        codex_trust_hash(CodexEvent::PostToolUse, Some("apply_patch"), command),
        hash(format!(
            r#"{{"event_name":"post_tool_use","hooks":{handler},"matcher":"apply_patch"}}"#
        ))
    );
    assert_eq!(
        codex_trust_hash(CodexEvent::PreToolUse, Some("*"), command),
        hash(format!(
            r#"{{"event_name":"pre_tool_use","hooks":{handler},"matcher":"*"}}"#
        ))
    );
    let config = Path::new("/home/u/.codex/config.toml");
    assert_eq!(
        hook_install::codex_state_key(config, CodexEvent::Stop, 3),
        "/home/u/.codex/config.toml:stop:3:0"
    );
    assert_eq!(
        hook_install::codex_state_key(config, CodexEvent::PostToolUse, 0),
        "/home/u/.codex/config.toml:post_tool_use:0:0"
    );
    // The groups se writes: `Stop` without matcher, `PostToolUse` of
    // `apply_patch`; both are recognized as se's.
    let stop = hook_install::codex_group(Path::new("/opt/se/se"), CodexEvent::Stop);
    assert!(stop.get("matcher").is_none());
    assert!(hook_install::is_se_codex_group(&stop));
    let post = hook_install::codex_group(Path::new("/opt/se/se"), CodexEvent::PostToolUse);
    assert_eq!(post["matcher"].as_str(), Some("apply_patch"));
    assert!(hook_install::is_se_codex_group(&post));
    // Managed `requirements.toml`: every group added, removed again.
    let before =
        "[[hooks.Stop]]\n\n[[hooks.Stop.hooks]]\ntype = \"command\"\ncommand = \"audit\"\n";
    let after = hook_managed::codex_document(Some(before), Path::new("/opt/se")).unwrap();
    let parsed: toml_edit::DocumentMut = after.parse().unwrap();
    for (table, count) in [("PreToolUse", 1), ("PostToolUse", 1), ("Stop", 2)] {
        let groups = parsed["hooks"][table].as_array_of_tables().unwrap();
        assert_eq!(groups.len(), count, "{table}");
        assert!(hook_install::is_se_codex_group(
            groups.get(count - 1).unwrap()
        ));
    }
    assert!(parsed["hooks"]["Stop"]
        .as_array_of_tables()
        .unwrap()
        .get(1)
        .unwrap()
        .get("matcher")
        .is_none());
    let removed = hook_managed::codex_without_se(&after).unwrap().unwrap();
    assert!(!removed.contains("hook codex"), "{removed}");
    assert!(removed.contains("audit"), "{removed}");
    assert!(!removed.contains("PostToolUse"), "{removed}");
}

#[test]
fn masks_lock_task_managed_request_survives_the_command_line_and_is_checked() {
    let request = ManagedRequest {
        launcher: PathBuf::from("/opt/se \"x\"/se"),
        deny_paths: vec![PathBuf::from("/a b/ä")],
        skill_shell_off: true,
        claude: true,
        codex: true,
    };
    let encoded = hook_managed::encode_request(&request).unwrap();
    assert!(encoded.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(hook_managed::decode_request(&encoded).unwrap(), request);
    assert!(hook_managed::decode_request("zz").is_err());
    assert!(hook_managed::decode_request("abc").is_err());
    // A relative launcher or path is refused before anything is written.
    let relative = ManagedRequest {
        launcher: PathBuf::from("se"),
        ..request.clone()
    };
    assert!(hook_managed::apply_now(&relative).is_err());
    assert!(hook_managed::execute(&["unknown".into()]).is_err());
    assert!(hook_managed::execute(&["remove".into(), "nobody".into()]).is_err());
}
