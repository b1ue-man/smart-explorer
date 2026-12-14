//! Hook definitions that call `se hook`, shared by the plugin files
//! (`plugin/claude_hooks.rs`, `plugin/codex_hooks.rs`) and the managed
//! settings (`hook_managed.rs`), so every place registers the same command.
//!
//! - Claude Code runs a `command` handler through a shell (`sh -c` on Linux and
//!   macOS, `shell: "powershell"` chosen explicitly on Windows; CC-hooks „Exec
//!   form and shell form“). The command first checks that the launcher still
//!   exists and lets the call through when it does not, so an uninstalled se
//!   never blocks the host; with the launcher present `onFailure: "block"`
//!   turns every failure of the hook into a refusal (CC-hooks §1.8).
//! - Codex runs `command` through the session shell with `-c` (`$SHELL -lc`
//!   without one) and `commandWindows` through PowerShell (`-NoProfile
//!   -Command`) or cmd.exe (`%COMSPEC% /C "…"`), whichever the turn has (CX-src
//!   `hooks/src/engine/command_runner.rs` `build_command`,
//!   `core/src/session/mod.rs` `build_hooks_config`); its hooks are
//!   fail-open, so a missing launcher already lets the call through.
//! - Codex runs a non-managed hook only when `[hooks.state."<key>"]
//!   trusted_hash` equals the hash of its normalized definition (CX-src
//!   `hooks/src/engine/discovery.rs` `hook_hash`, `codex-config`
//!   `version_for_toml`): SHA-256 over the key-sorted compact JSON of
//!   `{event_name, matcher, hooks: [handler]}` (no `matcher` for a group
//!   without one), prefixed `sha256:`.
//! - Project Sync (plan 2026-12-08 C4 „Stellen Host-Hooks“, C6
//!   „Installation“) adds `Stop` and a synchronous `PostToolUse` group of the
//!   write tools; every event runs the same `se hook <host>` command, which
//!   reads the event from its input.
use super::hook_policy::{CLAUDE_HOST_WRITE, CLAUDE_SE_PREFIX, SE_WRITE_TOOLS};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

/// The program the hooks run: the installed CLI of a managed installation
/// (`<root>/se`, stable across updates and removed with the installation;
/// the MCP launcher accepts only `mcp`), otherwise the registered `se` itself.
pub(in crate::cli) fn hook_program(registered: &Path) -> std::path::PathBuf {
    match crate::mcp_launcher::Installation::for_image(registered) {
        Ok(Some(installation)) => installation.installed_cli(),
        _ => registered.to_path_buf(),
    }
}

/// Seconds a host waits for `se hook` (it answers in milliseconds).
pub(in crate::cli) const TIMEOUT_SECONDS: u64 = 30;
/// Status line Claude Code shows while the hook runs.
const STATUS: &str = "Smart Explorer: checking the mask list lockdown";
/// Status line Claude Code shows while the `Stop` hook runs.
const STOP_STATUS: &str = "Smart Explorer: Arbeitsauftrag des Projekts wird geprüft";

pub(super) fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// A PowerShell single-quoted string. PowerShell ends one at any of its
/// single quotes (U+0027 and U+2018 to U+201B) and reads two of them as one.
fn ps_quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('\'');
    for c in text.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            quoted.push(c);
        }
        quoted.push(c);
    }
    quoted.push('\'');
    quoted
}

/// `program` as one double-quoted cmd.exe word. cmd.exe replaces `%name%` of
/// a defined variable even between quotes; every `%` stands outside them,
/// escaped (`"^%"`), so each name between two of them begins with a quote
/// and is never defined. With delayed expansion on, `!name!` is replaced as
/// well, and that phase also reads `^` between quotes: then `^` and `!` are
/// escaped there, only in a word that contains a `!` (the phase skips others).
pub(super) fn cmd_quote(program: &str, delayed_expansion: bool) -> String {
    let delayed = delayed_expansion && program.contains('!');
    let mut quoted = String::from("\"");
    for c in program.chars() {
        match c {
            '%' => quoted.push_str("\"^%\""),
            '^' | '!' if delayed => {
                quoted.push('^');
                quoted.push(c);
            }
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// The PowerShell command that runs `program` with `tail` and passes its
/// exit status on, letting the call through when `program` is gone.
pub(in crate::cli) fn powershell_command(program: &str, tail: &str) -> String {
    let exe = ps_quote(program);
    format!("if (Test-Path -LiteralPath {exe} -PathType Leaf) {{ & {exe} {tail}; exit $LASTEXITCODE }} else {{ exit 0 }}")
}

/// Codex `commandWindows`: one line for both shells Codex may run it in.
/// PowerShell sets the variable `se_hook="` (`` `" `` is a quote in a bare
/// word), reads the cmd.exe part as the block comment `<# … #>` and runs its
/// own part. cmd.exe sets the variable `se_hook` to `` `" <#" `` (the quotes
/// keep `<` from being a redirection), runs the program and, only after its
/// success, `rem` for the rest: `rem` would report 0 after a failure. The
/// quote before `#>` keeps the rest a quoted word for cmd.exe.
/// `delayed_expansion` is cmd.exe's registry setting
/// (`os::cmd_delayed_expansion`).
pub(in crate::cli) fn windows_command(
    program: &str,
    tail: &str,
    delayed_expansion: bool,
) -> String {
    format!(
        "set se_hook=`\" <#\" & {cmd} {tail} && rem \"#> ; & {ps} {tail}; exit $LASTEXITCODE",
        cmd = cmd_quote(program, delayed_expansion),
        ps = ps_quote(program),
    )
}

/// The Claude Code command handler for `PreToolUse` and
/// `PreSkillShellCommand`.
pub(in crate::cli) fn claude_handler(executable: &Path, windows: bool) -> Value {
    let exe = executable.to_string_lossy();
    if windows {
        json!({
            "type": "command",
            "shell": "powershell",
            "command": powershell_command(&exe, "hook claude"),
            "timeout": TIMEOUT_SECONDS,
            "onFailure": "block",
            "statusMessage": STATUS,
        })
    } else {
        let exe = sh_quote(&exe);
        json!({
            "type": "command",
            "command": format!("[ -x {exe} ] || exit 0; exec {exe} hook claude"),
            "timeout": TIMEOUT_SECONDS,
            "onFailure": "block",
            "statusMessage": STATUS,
        })
    }
}

/// Timeout of the `PostToolUse` job hook, which waits as long as the job
/// runs. Claude Code arms it as a JavaScript timer, whose delay holds at most
/// 2^31-1 ms (about 24.8 days); a larger delay fires at once.
const JOB_HOOK_TIMEOUT_SECONDS: u64 = 2_000_000;

/// The Claude Code `PostToolUse` handler of `shell` and `exec` (D22): it runs
/// in the background (`async`) and wakes the model when it exits with 2
/// (`asyncRewake`, Claude Code 2.1.299 and later), that is when the job the
/// call left running ended (`mcp/call_mark.rs`). A host that knows only
/// `async` runs it without waking; `onFailure` does not apply to async hooks.
pub(in crate::cli) fn claude_job_handler(executable: &Path, windows: bool) -> Value {
    let mut handler = claude_handler(executable, windows);
    if let Some(object) = handler.as_object_mut() {
        object.remove("onFailure");
        object.remove("statusMessage");
        object.insert("async".into(), json!(true));
        object.insert("asyncRewake".into(), json!(true));
        object.insert("timeout".into(), json!(JOB_HOOK_TIMEOUT_SECONDS));
    }
    handler
}

/// The se tools whose `PostToolUse` the job hook handles.
const JOB_TOOLS: [&str; 2] = ["shell", "exec"];

/// Matcher of the job hook: the se `shell` and `exec` tools of the plugin.
pub(in crate::cli) fn claude_job_matcher() -> String {
    format!("^{CLAUDE_SE_PREFIX}({})$", JOB_TOOLS.join("|"))
}

/// Whether the Claude Code tool `tool` matches [`claude_job_matcher`].
pub(in crate::cli) fn is_job_tool(tool: &str) -> bool {
    tool.strip_prefix(CLAUDE_SE_PREFIX)
        .is_some_and(|name| JOB_TOOLS.contains(&name))
}

/// Matcher of the synchronous Project Sync `PostToolUse` group (plan
/// 2026-12-08 C6 (c)): the host's own write tools and the se write tools.
pub(in crate::cli) fn claude_project_matcher() -> String {
    format!(
        "^({}|{CLAUDE_SE_PREFIX}({}))$",
        CLAUDE_HOST_WRITE.join("|"),
        SE_WRITE_TOOLS.join("|")
    )
}

/// The Claude Code `Stop` handler (plan 2026-12-08 C6, B-16): the same
/// command without `onFailure: "block"`, so a failing hook never keeps a
/// session from stopping.
pub(in crate::cli) fn claude_stop_handler(executable: &Path, windows: bool) -> Value {
    let mut handler = claude_handler(executable, windows);
    if let Some(object) = handler.as_object_mut() {
        object.remove("onFailure");
        object.insert("statusMessage".into(), json!(STOP_STATUS));
    }
    handler
}

/// The synchronous Project Sync `PostToolUse` group (plan 2026-12-08 C4).
pub(in crate::cli) fn claude_project_group(executable: &Path, windows: bool) -> Value {
    json!({
        "matcher": claude_project_matcher(),
        "hooks": [claude_handler(executable, windows)],
    })
}

/// The `Stop` group; `Stop` takes no matcher.
pub(in crate::cli) fn claude_stop_group(executable: &Path, windows: bool) -> Value {
    json!({"hooks": [claude_stop_handler(executable, windows)]})
}

/// The `hooks` object of a Claude Code settings or plugin hooks file: every
/// tool (`*`) and every skill shell command, the end of background jobs, the
/// Project Sync write tools after they ran and the end of each answer.
pub(in crate::cli) fn claude_hooks(executable: &Path, windows: bool) -> Value {
    let handler = claude_handler(executable, windows);
    json!({
        "PreToolUse": [{"matcher": "*", "hooks": [handler.clone()]}],
        "PreSkillShellCommand": [{"matcher": "*", "hooks": [handler]}],
        "PostToolUse": [
            {
                "matcher": claude_job_matcher(),
                "hooks": [claude_job_handler(executable, windows)],
            },
            claude_project_group(executable, windows),
        ],
        "Stop": [claude_stop_group(executable, windows)],
    })
}

/// Codex `command` (Unix shell) and `commandWindows` (PowerShell or cmd.exe,
/// `windows_command`).
pub(in crate::cli) fn codex_commands(executable: &Path) -> (String, String) {
    let exe = executable.to_string_lossy();
    let program = cmd_program(&exe);
    let delayed = program.contains('!') && crate::cli::os::cmd_delayed_expansion();
    (
        format!("{} hook codex", sh_quote(&exe)),
        windows_command(program, "hook codex", delayed),
    )
}

/// The program path as `commandWindows` names it. cmd.exe resolves the
/// program itself and is not documented to take `\\?\` paths (Microsoft „Naming
/// Files, Paths, and Namespaces“: the prefix is for the Unicode file APIs), so
/// a drive path drops it. A path the prefix keeps meaningful stays as it is:
/// MAX_PATH (260) or longer, or a component ending in a dot or a space,
/// which the normal form would trim.
pub(super) fn cmd_program(exe: &str) -> &str {
    let Some(rest) = exe.strip_prefix(r"\\?\") else {
        return exe;
    };
    let drive = rest.as_bytes();
    let disk =
        drive.len() > 3 && drive[0].is_ascii_alphabetic() && drive[1] == b':' && drive[2] == b'\\';
    let trimmed = rest
        .split('\\')
        .any(|part| part.ends_with('.') || part.ends_with(' '));
    if disk && rest.encode_utf16().count() < 260 && !trimmed {
        rest
    } else {
        exe
    }
}

/// Matcher of the Codex `PreToolUse` group: every tool.
pub(in crate::cli) const CODEX_MATCHER: &str = "*";
/// Matcher of the Codex `PostToolUse` group: Codex's own write tool (plan
/// 2026-12-08 C4 „Stellen Host-Hooks“).
pub(in crate::cli) const CODEX_POST_MATCHER: &str = "apply_patch";

/// A hook event se registers with Codex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::cli) enum CodexEvent {
    PreToolUse,
    PostToolUse,
    Stop,
}

impl CodexEvent {
    /// Every event se registers, in the order se writes them.
    pub(in crate::cli) const ALL: [CodexEvent; 3] = [
        CodexEvent::PreToolUse,
        CodexEvent::PostToolUse,
        CodexEvent::Stop,
    ];

    /// The key below `hooks` (`[[hooks.<table>]]`).
    pub(in crate::cli) fn table(self) -> &'static str {
        match self {
            CodexEvent::PreToolUse => "PreToolUse",
            CodexEvent::PostToolUse => "PostToolUse",
            CodexEvent::Stop => "Stop",
        }
    }

    /// The label in trust hash and state key (CX-src `hooks/src/lib.rs`
    /// `hook_event_key_label`).
    pub(in crate::cli) fn label(self) -> &'static str {
        match self {
            CodexEvent::PreToolUse => "pre_tool_use",
            CodexEvent::PostToolUse => "post_tool_use",
            CodexEvent::Stop => "stop",
        }
    }

    /// The matcher of se's group; `Stop` has none.
    pub(in crate::cli) fn matcher(self) -> Option<&'static str> {
        match self {
            CodexEvent::PreToolUse => Some(CODEX_MATCHER),
            CodexEvent::PostToolUse => Some(CODEX_POST_MATCHER),
            CodexEvent::Stop => None,
        }
    }
}

/// Codex trust hash of a group of `event` with `matcher` and the command the
/// running platform executes (`commandWindows` on Windows, `command`
/// elsewhere); CX-src `hook_hash(event_name, matcher, group, handler)`.
pub(in crate::cli) fn codex_trust_hash(
    event: CodexEvent,
    matcher: Option<&str>,
    effective_command: &str,
) -> String {
    let mut identity = json!({
        "event_name": event.label(),
        "hooks": [{
            "async": false,
            "command": effective_command,
            "timeout": TIMEOUT_SECONDS,
            "type": "command",
        }],
    });
    if let Some(matcher) = matcher {
        identity["matcher"] = json!(matcher);
    }
    let bytes = serde_json::to_vec(&sorted(identity)).unwrap_or_default();
    let digest = Sha256::digest(bytes);
    format!(
        "sha256:{}",
        digest
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
    )
}

/// Key-sorted copy (serde_json may preserve insertion order).
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, value)| (key, sorted(value)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.into_iter().map(sorted).collect()),
        other => other,
    }
}

/// Codex state key of handler 0 of group `group_index` in the list of
/// `event` of the file at `source` (CX-src `hooks/src/lib.rs` `hook_key`:
/// `<source>:<label>:<group>:<handler>`).
pub(in crate::cli) fn codex_state_key(
    source: &Path,
    event: CodexEvent,
    group_index: usize,
) -> String {
    format!("{}:{}:{group_index}:0", source.display(), event.label())
}

/// Builds se's Codex `[[hooks.<event>]]` group as a TOML table.
pub(in crate::cli) fn codex_group(executable: &Path, event: CodexEvent) -> toml_edit::Table {
    let (command, command_windows) = codex_commands(executable);
    let mut handler = toml_edit::Table::new();
    handler.insert("type", toml_edit::value("command"));
    handler.insert("command", toml_edit::value(command));
    handler.insert("commandWindows", toml_edit::value(command_windows));
    handler.insert("timeout", toml_edit::value(TIMEOUT_SECONDS as i64));
    let mut handlers = toml_edit::ArrayOfTables::new();
    handlers.push(handler);
    let mut group = toml_edit::Table::new();
    if let Some(matcher) = event.matcher() {
        group.insert("matcher", toml_edit::value(matcher));
    }
    group.insert("hooks", toml_edit::Item::ArrayOfTables(handlers));
    group
}

/// Canonical text of a Codex group for ownership comparison: the matcher
/// (when the group has one) and the first handler's type, command,
/// commandWindows and timeout. A group with a matcher keeps the fingerprint
/// se recorded before `Stop` existed.
pub(in crate::cli) fn codex_group_fingerprint(group: &toml_edit::Table) -> Option<String> {
    let handlers = group.get("hooks")?.as_array_of_tables()?;
    if handlers.len() != 1 {
        return None;
    }
    let handler = handlers.get(0)?;
    let matcher = group.get("matcher");
    if handler.len() != 4 || group.len() != 1 + usize::from(matcher.is_some()) {
        return None;
    }
    let text = |table: &toml_edit::Table, key: &str| {
        table
            .get(key)
            .and_then(toml_edit::Item::as_str)
            .map(str::to_owned)
    };
    let mut owned = serde_json::Map::new();
    if let Some(matcher) = matcher {
        owned.insert("matcher".into(), json!(matcher.as_str()?));
    }
    owned.insert("type".into(), json!(text(handler, "type")?));
    owned.insert("command".into(), json!(text(handler, "command")?));
    owned.insert(
        "commandWindows".into(),
        json!(text(handler, "commandWindows")?),
    );
    owned.insert(
        "timeout".into(),
        json!(handler.get("timeout")?.as_integer()?),
    );
    let digest = Sha256::digest(serde_json::to_vec(&owned).ok()?);
    Some(format!("{digest:x}"))
}

/// `command` of the first handler of a Codex group.
pub(in crate::cli) fn codex_group_command(group: &toml_edit::Table) -> Option<&str> {
    group
        .get("hooks")
        .and_then(toml_edit::Item::as_array_of_tables)
        .and_then(|handlers| handlers.get(0))
        .and_then(|handler| handler.get("command"))
        .and_then(toml_edit::Item::as_str)
}

/// Whether `group` has exactly the shape se writes and runs `… hook codex`
/// (any se path): such a group is ours even when its recorded fingerprint
/// was lost.
pub(in crate::cli) fn is_se_codex_group(group: &toml_edit::Table) -> bool {
    codex_group_fingerprint(group).is_some()
        && codex_group_command(group).is_some_and(|command| command.ends_with(" hook codex"))
}
