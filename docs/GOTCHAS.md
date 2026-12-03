# Gotchas & Dead Ends (read before "improving" these)

Hard-won, verified findings. Each cost real debugging. Don't re-tread them.

## AI agent plugin (`se mcp`)

- **Long-lived `se` processes block desktop updates.** The updater helper waits
  at most 30 s for every process running the app or `se` image (Toolhelp on
  Windows, `/proc/<pid>/exe` on Linux) after writing `daemon.stop` = `stop`.
  Anything that keeps an `se` process alive for hours (the MCP server) must
  watch that request and exit (`cli/mcp/update_stop.rs`); a value already
  present at start is stale and ignored.
- **Two MCP lifecycles.** Codex starts servers with `initialize` and protocol
  `2025-06-18`; Claude Code's v2 runtime probes the stateless `2026-07-28`
  `server/discover` first. rmcp 3.5.1 serves both on one connection; a server
  limited to one generation breaks one host. rmcp needs Rust 1.88 and is built
  without its macros (tool schemas are plain JSON in `cli/mcp/catalog.rs`).
- **Never print to stdout from code `se mcp` reaches.** The server writes the
  protocol to a duplicate of stdout and points stdout at stderr, but tests and
  new code should still use stderr for diagnostics.
- **Codex filters MCP server environments** (Unix: `HOME`, `PATH`, `USER`,
  `LANG`, `TERM`, `TMPDIR`, `TZ` and a few more). `se plugin install codex`
  passes `XDG_DATA_HOME`, `XDG_RUNTIME_DIR` and `DBUS_SESSION_BUS_ADDRESS`
  explicitly; without them `se` would read the default app data and could
  start the worker without the user session bus.
- **Claude Code plugins cannot ship permission rules**; users allow
  `mcp__plugin_smart-explorer_se__*` themselves. Local-marketplace plugins are
  loaded from their folder at every session start (no cache copy), which is
  why `se mcp` refreshes the generated files after an update.
- **Codex runs `commandWindows` in PowerShell or cmd.exe.** Since at least
  Codex 0.150 a hook runs in the session shell when the turn has exactly one
  local environment (Windows: PowerShell, `-NoProfile -Command`), otherwise in
  `%COMSPEC% /C "…"` (CX-src `core/src/session/mod.rs` `build_hooks_config`,
  `hooks/src/engine/command_runner.rs` `build_command`). A cmd-only line such
  as `"C:\…\se.exe" hook codex` is a PowerShell syntax error, and Codex
  hooks are fail-open. `hook_install::windows_command` writes one line for
  both: PowerShell skips the cmd part as `<# … #>`, cmd.exe stops at `rem`.
  `cmd /C "a & rem …"` exits with the 0 of `rem` even after `a` failed (CI run
  46225712552), so `rem` follows `&&`; the Share session's start line
  (`shell_session::transports::share_start_line`) does the same. An unquoted
  `<` is a redirection in cmd.exe (`<#` reads a file `#` and reports its
  absence on standard error); PowerShell starts the comment only at a token
  start, so the line opens it after `` `" `` (a quote for cmd.exe, a plain
  character in a PowerShell bare word).
  cmd.exe replaces `%name%` even between quotes, so every `%` of the path
  stands outside them (`"^%"`); with `DelayedExpansion` set in the registry it
  also replaces `!name!` and reads `^` between quotes, so the line escapes both
  for the setting read when the hook is written (refreshed on every update).
- **PowerShell has five single quotes.** U+0027 and U+2018 to U+201B each end
  a single-quoted string and two of them stand for one (`ps_quote`); a user
  folder like `O’Brien` otherwise breaks the Claude Code hook, which then
  blocks every tool (`onFailure: "block"`).
- **No second IPC round trip between connecting and the request line.** The
  worker parks a connection after answering its proof and drops it when the
  request line does not follow in time (`ipc_admission.rs`, 5 s since
  2026-11-29, before 250 ms); a dropped connection with an unread line is an
  RST, which Windows reports as 10054 („Eine vorhandene Verbindung wurde vom
  Remotehost geschlossen“). `se mcp` negotiated RuntimeHello over a second
  connection inside `write_request`, so every Share call of the agent failed
  on a loaded laptop while `se` in a shell worked. The accepted negotiation is
  now reused for the same daemon generation (`runtime_hello.rs`), and full
  authentication slots answer `ipc_busy` instead of dropping the connection.
- **Claude Code ≤2.1.331 does not know `PreSkillShellCommand`.** A settings
  file naming it opens a dialog at start (CHANGELOG 2.1.332); the Claude
  desktop app embeds such a version. The managed drop-in carries only
  `PreToolUse` and `disableSkillShellExecution`; the plugin hooks file keeps
  the event (older hosts skip it there silently).
- **Claude Code moves large MCP answers into a file.** A text result above
  50 000 characters or 25 000 tokens lands under `~/.claude/projects/…/tool-results`
  (code.claude.com/docs/en/mcp, checked 2026-11-30); under a mask list that
  locks `~/.claude` the agent cannot open it with Read. `response::page_budget`
  therefore gives the client `claude-code` 45 000 bytes as default and limit,
  every other client 20 000 (Codex cuts at 10 000 tokens), and `read` shows the
  file text unescaped after one JSON line, as the host's own Read does. The
  model of Claude Code sees the `content` text, not `structuredContent`.
- **Packaged hosts virtualize `%LOCALAPPDATA%`.** Claude Desktop from the
  Microsoft Store (MSIX) starts plugin servers inside its package; there the
  ACL of `%LOCALAPPDATA%` is the one of `Packages\<family>\LocalCache\Local`,
  with full access for the package's capability SID (`S-1-15-3-…`, the
  AppContainer SID of the family with `3` for `2`). The launcher's ancestor
  check trusts exactly the package it runs in (`package.rs`,
  `own_package_capability`); a probe that starts `claude.exe` directly from a
  shell is not packaged and does not show the failure. Claude Desktop
  18.19841 starts its embedded Claude Code **without** package identity
  (`GetPackageFamilyName` 15700) but inside that virtualization (checked
  2026-12-03: its MCP logs lie in the package's `LocalCache`, the launcher saw
  Claude's SID on `AppData\Local`). The launcher then takes the package of its
  nearest packaged ancestor process (confirmed in a real Desktop session with
  0.5.217 on 2026-12-03). A replay through
  `Invoke-CommandInDesktopPackage` runs *with* identity and therefore does not
  show this case; read the real session's log under
  `Packages\<family>\LocalCache\Local\claude-cli-nodejs\Cache\<cwd>\mcp-logs-plugin-smart-explorer-se\`
  instead. A failed start there also blocks se for 15 minutes in every other
  Claude Code session (`~/.claude/mcp-needs-auth-cache.json`).
- **Claude Code declares MCP tasks only behind a flag.** The tasks extension
  (`io.modelcontextprotocol/tasks`) and the move of a running MCP call into
  the background after 2 minutes need Anthropic's flag `tengu_glowing_lark`
  (2.1.332, `zC`; cached in `~/.claude.json` under `cachedGrowthBookFeatures`);
  for one account it was off on 2026-12-01. A `claude -p` probe from a shell
  shows what the account gets, not what the suite's own client declares. se
  reports the end of a job a call left running through the plugin's
  `PostToolUse` hook (`asyncRewake`, `mcp/call_mark.rs`), which works without
  the flag. To see that wake-up from a `claude -p` probe, send the prompt with
  `--input-format stream-json` and keep stdin open; a plain `claude -p "…"`
  exits after its first answer and stops `se mcp` together with the job.
- **Protocol 2026-07-28 needs `subscriptions/listen` for list changes.** A
  server that advertises `tools.listChanged` but refuses the listen stream
  makes Claude Code retry the stream and miss tool list changes; se accepts
  it for `toolsListChanged` (`server.rs`, `accepted_subscription_filter`).
- **Claude Code keeps its recorded plugin copy.** `claude plugin install` of a
  folder marketplace copies the plugin into `~/.claude/plugins/cache/…/<version>`;
  a later `install` keeps it. 2.1.332 loads folder plugins in place, the copy
  inside Claude Desktop (2.1.330) does not. `se plugin refresh` (after every
  update and in the background of each MCP start) runs `claude plugin
  marketplace update` and `claude plugin update` when the recorded version
  differs.

## Build / toolchain

- **GNU toolchain only.** Built with `x86_64-pc-windows-gnu` + Strawberry GCC as
  linker (not MSVC). `export PATH="$USERPROFILE/.cargo/bin:/c/Strawberry/c/bin:$PATH"`.
- **comctl32 `TaskDialogIndirect` = instant crash.** Do NOT use
  `rfd::MessageDialog` — it statically imports `comctl32!TaskDialogIndirect`,
  which only exists in comctl32 v6. Without an embedded v6 manifest (the GNU
  toolchain doesn't add one), the loader binds v5, the import is unresolved, and
  the process dies at load with exit `0xC0000139` (STATUS_ENTRYPOINT_NOT_FOUND)
  **before any Rust runs** (so no crash.log). Use the `confirm_yes_no` helper
  (`MessageBoxW`) instead. `rfd::FileDialog::pick_folder` is fine (no TaskDialog).
  Diagnose load-time "entry point not found" by diffing `objdump -p` imports of
  the broken vs last-working exe.
- **`russh` crypto backend.** Its default is `aws-lc-rs` (needs NASM/CMake, breaks
  on GNU). Use `default-features = false` + `ring`. Still verify it compiles
  before building on top of it — see REMOTE_LAYER_PLAN §5. Since 0.63
  `Handler::check_server_key` receives `PublicKeyOrCertificate`, and russh's
  default host-key list still ends with `ssh-rsa` (SHA-1): `sftp/core/session.rs`
  builds its own `Preferred` without it (2026-10-16).
- **Post-quantum TLS without aws-lc.** rustls' ring provider has no
  `X25519MLKEM768`; `rustls-post-quantum` and iroh's `tls-aws-lc-rs` both pull
  aws-lc-sys. The Share endpoint therefore adds its own hybrid group
  (`share/core/pq_kx.rs`: RustCrypto `ml-kem` 0.3, the API russh 0.64 compiles
  against, plus ring's X25519 via rustls) through `Builder::crypto_provider`.
  The hybrid must stay first in `kx_groups` and keep `hybrid_component`, or
  old peers pay a HelloRetryRequest; ML-KEM first in share and secret
  (RFC 10024, published August 2026, formerly draft-ietf-tls-ecdhe-mlkem; code
  point 0x11EC), unlike the older Kyber draft. The all-zero X25519 secret and a
  malformed ML-KEM encapsulation key (FIPS 203 §7.2 check, done by
  `EncapsulationKey::new_from_slice`) end in `illegal_parameter`.
- **Credential store needs its protector at runtime (Linux/Android).** Sealed
  records open only with the data key named in `secrets-v1/keyring-v2`. With
  `systemd-creds` the store is bound to the host secret
  (`/var/lib/systemd/credential.secret`, user scope also to UID and
  machine-id) like DPAPI on Windows; a reinstalled OS or a changed machine-id
  leaves the records closed. Root uses the system scope only when
  `/var/lib/systemd` is on the store's file system (container volumes).
- **`app-key-file` is the weakest protector.** When neither the Android Keystore
  nor `systemd-creds` can be used, the key file `secrets-v1.kek` lies beside
  `secrets-v1/` in the same app data folder. It only keeps a copy of the store
  directory alone closed; a backup or an offline copy of the whole data folder
  holds both, and only disk encryption protects that. `se doctor` names the
  protector and says so. The protector is chosen once and never changes by
  itself: an Android store created while the Keystore failed stays on
  `app-key-file` even after the Keystore works again (`SecretsKey.kt` retries
  the Keystore three times at 250 ms intervals before giving up).
- **A locked store is not an empty store.** With a descriptor `keyring-v2` that
  names a protector the host cannot serve, sealed records stay closed: no new
  key, no overwritten record, no new Share identity (the identity loader returns
  the error instead of creating one). `se doctor` then reports the store as
  locked (exit code 1) with `plaintext_records` unchanged. Seal-and-port runs at
  worker start, Android `init` and `se doctor` without any secret access
  (`creds::port_secret_store`); only a record an older version wrote later, or one
  with wrong modes or an extra hard link (counted as `unreadable_records`), stays
  plaintext until the next read or start. The doctor line has grown after
  `plaintext_records=`: parse it as `key=value` pairs. The tests override the
  effective UID through a `thread_local` in `linux_file_store_fs.rs` (test builds
  only) instead of needing a second account.
- **`@revoked` outranks an own pin.** `sftp/os/shared/known_hosts.rs` reads the
  OpenSSH files first: a matching `@revoked` line refuses the key even when
  `known_hosts_sftp.txt` pins it (OpenSSH: "never accepted"). Without a
  revocation an existing pin decides alone, as before. Among several OpenSSH
  files the order is revoked, trusted, changed, unknown, because OpenSSH
  accepts when any matching line has the presented key. A revocation behind the
  first 1 MiB of a file is not read. `@revoked` lines are host-bound (`@revoked *`
  covers every host); `@cert-authority` lines are skipped.
- **Host key type and the pin (D9, checked 2026-10-16).** A pin
  (`host:port SHA256:…`) stores the fingerprint of the key the server presented,
  not its type. The client offers Ed25519, ECDSA nistp256/384/521, RSA (SHA-512,
  SHA-256) in that order and takes the first one the server knows; the list is
  the same in russh 0.61.2 (0.5.180) and 0.64.1, so a server with several keys
  presents the same type before and after the update and its 0.5.180 pin keeps
  matching. Guard: unit test `luecken_task_host_key_algorithm_order_matches_0_5_180`.
  `ssh-rsa` with SHA-1 comes only in a second attempt for already pinned hosts.
  Unchanged since 0.5.180: a server that later adds a more preferred key type is
  presented with that type and the pin counts as changed (OpenSSH avoids that by
  preferring the algorithms of known keys; TODO `LUECKEN-SSH-KEYORDER`), and
  `russh` runs with `default-features = false`, so the feature `rsa` is off and
  neither lock contains the package `rsa`; whether RSA host keys can be
  negotiated at all was not examined.
- **A program list is not a sandbox, and the caller's `PATH` never counts.** A
  grant with `--allow-program` allows only argv starts of the listed programs,
  found by absolute path or in the fixed search path of the host (never in the
  `PATH` the caller sends), with only `LANG`, `LC_*` and `TERM` taken from the
  caller. Arguments stay free, so a listed shell, `env`, interpreter or command
  runner (`find`, `git`, `ssh`, `xargs`, `awk`, `sudo`) is a full shell. The same
  file name is required in addition to the same resolved file, because busybox
  and toybox serve many programs from one binary.
- **Older versions read a narrowed grant as switched off.** A grant with a program
  list or another account is stored with `enabled` false plus `restricted_enabled`
  (`share/core/exec_policy_wire.rs`); a version up to 0.5.180 ignores the second
  field and loses the narrowing when it saves the profile, but never turns the
  grant on. Its grant journal refuses an open entry of such a grant (`validate`
  expects `enabled` true for `pending_apply`). Do not "simplify" the encoding to
  plain fields: 0.5.180 would read them as the full shell of the worker's
  account.
- **Audit log classes.** `exec-audit.log` (starts, ends, refused starts) and
  `exec-audit-rejected.log` (refused authentications, penalty refusals) rotate
  separately so that rejections of invented EndpointIds can never push out what
  authorized devices did. A test or script that looks for `auth_rejected` or
  `penalty_refused` in `exec-audit.log` finds nothing; `se share exec log` shows
  both.
- **`smb2` pin and its lock side effect.** The SMB backend pins `smb2 = "=0.26.0"`
  (pure Rust, RustCrypto; the crate ships breaking minors quickly). Its
  `aes-gcm ^0.11.0` requirement lifted the shared `aes-gcm` from `0.11.0-rc.4` to
  `0.11.1`, which russh's `ssh-cipher` also uses (2026-09-26); the SFTP device tests
  cover that path. Resolve new lock entries with `cargo metadata` (no compile) and
  check them per target with `cargo tree --offline --locked --target …`.
- **PowerShell 5.1 + cargo.** cargo writes progress to stderr, which PS 5.1 turns
  into error records → trips `throw` in scripts even on success, and the tool may
  report failure on exit 0. Run cargo via the Bash tool (`2>/dev/null`); do
  file/version/makensis steps as separate simple PS calls. Quote makensis args:
  `& $makensis "/DVERSION=x.y.z" "installer.nsi"`.
- **Release builds must stay inside the memory budget.** The desktop crate once
  exhausted an 8-GiB host with full LTO and displaced unrelated processes.
  Keep ThinLTO, eight codegen units, `CARGO_BUILD_JOBS=1`, and non-incremental
  builds pinned in every canonical release leaf. The top-level wrapper also routes the
  large Linux tree through `native/run-release-memory-bounded.sh`, which uses a
  3-GiB high/4-GiB hard cgroup limit plus at most 1 GiB of swap when systemd
  scopes are available. Do not weaken or make these limits ambient overrides;
  ordinary diagnostic builds may use separate Cargo settings. The release
  workflow `.github/workflows/release.yml` runs only on 16-GB GitHub runners
  and passes the runner's core count explicitly (`publish-update.ps1
  -BuildJobs`, `SMART_EXPLORER_BUILD_JOBS`) with ThinLTO on both platforms
  (`SMART_EXPLORER_RELEASE_LTO=thin`): build measurement run 41356400264 (app
  and `se`) took 19.7 instead of 66.4 minutes on Windows and 19.7 instead of
  46.9 on Linux with 4 jobs, at a rustc peak of 9.0 and 9.9 GiB. Without these
  explicit inputs every leaf keeps its local defaults. Keep ThinLTO across
  crates: run 41376180921 (2026-11-02) measured Cargo's default (ThinLTO only
  inside each crate) for the four release programs at 11.9 instead of 20.8
  minutes on Linux but 23.8 instead of 23.7 on Windows, and the release-profile
  benchmarks lost up to 85 % (vault SivGcm 2 GiB on Linux 3053 → 452 MiB/s,
  Windows 1918 → 900), zip extraction about 30 % and Share small files about
  35 %. The Android release build also uses one compiler job per core.
- **Embedded SSH-agent binaries retain source paths.** Unmapped Cargo registry
  paths make an otherwise identical static-musl agent differ between a local
  build and GitHub's `/home/runner` build, tripping the intentional exact-byte
  freshness guard. Keep the encoded repository/`CARGO_HOME` path remaps and the
  forced target directory in `native/build-agent-bundles.sh`; it intentionally
  rejects ambient `RUSTFLAGS` variables. Rebuild and commit both
  `native/agent-bin/` payloads instead of weakening the CI comparison.
- **Bundled SQLite for sync state.** `rusqlite` is built with `bundled` so
  incremental mirror state does not depend on a system SQLite DLL. Keep the GNU C
  toolchain available for release builds, and do not drop `bundled` unless the
  Windows and WSL feed build both prove the replacement path.
- **Linux Exec talks to systemd through target-specific `zbus`.** Keep `zbus`
  under the Linux Cargo target section with `default-features = false` and the
  Rust-only Tokio/blocking API features. The Exec provider calls
  `StartTransientUnit` directly; replacing it with `systemd-run` would trust a
  shell/PATH boundary, while moving `zbus` to shared dependencies would burden
  and risk the Windows GNU build.
- **cargo-audit quick-xml advisories.** With iroh 1.3.0 `plist 1.10.1` uses
  `quick-xml 0.42.0`, so plist is no longer the reason (checked in
  `native/Cargo.lock`, 2026-10-16). `quick-xml 0.39.2` is now held by the direct
  dependency `native/Cargo.toml` (`quick-xml = "0.39"`) and by `wayland-scanner`,
  and `quick-xml 0.30.0` by `zbus_xml 4.0.0`. CI explicitly ignores only
  `RUSTSEC-2026-0194` and `RUSTSEC-2026-0195` on the main native lockfile
  (`.github/workflows/build.yml`, whose comment still names the old plist
  path). Remove those ignores as soon as both paths can move to
  `quick-xml >=0.41.0`; do not broaden the audit suppression.
- **suppaftp is pinned to `>= 10.0.2` because of RUSTSEC-2026-0271** (FTP
  command injection through CR/LF in command arguments of `login`, `cwd`,
  `mkdir`, `rmdir`, `rm`, `rename`, `retr`, `put_file`, `site` and
  `custom_command`, fixed in 10.0.2; RustSec entry dated 2026-08-18, read
  2026-10-16). Since 8.0.0 the TLS feature names its provider: use only
  `rustls-ring` with `default-features = false`; `rustls-aws-lc-rs` would pull
  aws-lc back in. Traps of the 6.3 → 10.x step, each handled in `ftp/core`:
  `list::File::from_str` now also tries MLSx, and its MLSx parser accepts any
  text as a file name, so LIST rows go through `ListParser::parse_posix` and
  `parse_dos` only (unreadable rows stay errors and omissions); `abort` reads
  one closing reply and a second only after 426, so after a transfer that had
  already finished the server's reply to ABOR can still be queued, and
  `FtpReader` hands the connection back healthy only after it has read the 257
  of a PWD probe, past at most that queued answer (225 or 226, or 426 and 226;
  read through `finalize_retr_stream` with an empty stream, suppaftp's only
  public call that reads a reply without a command; any other reply means a
  reconnect, `streams.rs::pwd_in_step`); every data stream must end through
  `finalize_retr_stream`, `finalize_put_stream` or `abort`, otherwise the next
  data command fails with `FtpError::DataConnectionAlreadyOpen`. suppaftp
  checks only CR and LF; NUL
  and the server's own PWD reply (sent back in the restoring CWD) are checked by
  `errors::command_path` / `errors::working_dir`. The lock entry was edited
  without cargo (TODO `LUECKEN-SUPPAFTP`).

## egui / UI

- **Ctrl+C / Ctrl+X / Ctrl+V are NOT delivered as key events.** egui's winit
  backend turns them into semantic `Event::Copy/Cut/Paste` — and for a FILE
  clipboard (CF_HDROP, no text) it emits NEITHER a paste event NOR a key event,
  and when idle triggers no repaint at all. So `consume_key(V)` and in-frame
  polling both fail. Fix (in `app.rs`): a dedicated background thread polls
  `GetAsyncKeyState` ~30×/s, gated to our foreground window, and wakes the UI.
  Clipboard keybindings can't be unit-tested — verify in the running GUI.
- **`ui.columns` does not clip.** The wide table bled into the other split-screen
  pane. Use per-pane `allocate_ui_at_rect` + `ui.set_clip_rect(rect)` + a painted
  divider (see `ui_central`).
- **Tabs use a swap model.** The active tab's state lives in the `App` fields;
  inactive tabs are parked in `TabState` and `mem::swap`'d in/out
  (`swap_with_tab`). Split-screen renders the non-focused pane by swapping its
  tab in around the `ui_table` call, then swapping back. Any new per-view state
  must decide: per-tab (add to `TabState` + `swap_with_tab`) or global.

## Recursive view (Ctrl+R): walks, scan drain, view rebuild

- **Remote root, no depth limit, no filter: one request for the whole tree.**
  `rscan/os/shared/hash_walk_view.rs` calls `vfs::hash_walk` with
  `meta: true`. The rows are meant to equal the folder walk's rows (the last
  point below names the two fields that depend on the storing side): links and special files
  are rows and are not walked into, hidden flags and birth times come from the
  request, folders arrive before their content, the 512-folder depth limit and
  the scan budget apply. It falls back to the folder walk when the storing side
  answers `Ok(false)`, fails before its first row, or sends an entry without
  metadata before its first row. A failure after rows is the scan error; the
  rows stay.
- **Filtered views (retention) and depth-limited views keep the folder walk.**
  Placing a retained entry needs the chain of every pruned ancestor folder. One
  stream would have to keep that chain for the whole tree, while the scan budget
  counts emitted entries only.
- **Folder walk: work stealing, no level barrier** (`rscan/os/shared/parallel.rs`).
  Listing threads take the next queued folder as soon as they are free. Only the
  driver thread validates, budgets and emits. Width stays
  `backend.parallelism()` clamped to 2..=16. The former barrier held each block
  of folders until its slowest listing finished. Test:
  `abgleich_task_folder_walk_does_not_wait_for_a_slow_sibling`.
- **An entry the storing side cannot read** is a failed path of its own; the other
  rows of its folder stay (whole-tree walk only). The folder walk still drops a
  folder whose strict `list_dir` fails: a tolerant listing would change how Drive
  duplicate names appear, so that change is not made here.
- **Local recursive view** (`scanner/os/walk.rs`) is fork-join without a level
  barrier. It was not changed by this work.
- **GUI drain** (`app/os/shared/platform_helpers.rs`): one frame takes the
  waiting scan messages for at most `SCAN_DRAIN_BUDGET` (4 ms) per channel
  (was: 64 messages per call). Messages left over are taken by the next frame,
  which `frame_update.rs` requests at once (`scan_messages_waiting`).
- **GUI view rebuild during a scan** (`app/core/view_selection.rs`): the next
  rebuild waits `max(50 ms, 10 × cost of the last rebuild)`, so rebuilds take
  about a tenth of the frame time whatever the tree size (was: fixed 150 ms).
  The cost is one process-wide value (`LAST_VIEW_REBUILD_NANOS`) used for timing
  only. It is not view state, so it is not per tab.
- **Android scan bridge** (`mobile/os/shared/scan.rs`): the consumer is its own
  thread without frame pacing, so the 64-message limit does not exist there and
  the desktop backlog does not occur. `scan.view` takes its snapshot under the
  lock in constant time (the entries are shared by `Arc`; a batch that arrives
  while a view holds them copies them once) and builds the tree and the window
  without the lock. The answer keys `revision`, `unchanged` and `visibleTotal`
  are unchanged.
- **Row parity with the storing side:** with `meta = true` a folder entry carries
  the size its listing reports (agent `metadata.len()`, Share the listing size;
  without `meta` it stays 0), and `hidden` follows the listing's rule (agent: dot
  names, `agent/core/metadata.rs` with `dot_hidden`; Share: the host attribute).
  One field differs: the agent walk reports the creation time from
  `metadata.created()`, the agent listing reports 0. The Share listing and the
  hash walk both omit the protected names of `host_list::hidden` (app trash,
  engine and staging names), so they agree there.

## Windows remote-drive integration

### Dokany remote-drive boundary

- **Disable IPC batching before every filesystem creation.** The official
  2.3.1.1000 DLL truncates the `0x1000` option to a byte when selecting its
  consumer, while the driver receives batching enabled. Trailing requests in
  a batch are then lost. `DokanOptions::prepare_for_create` clears only that
  option before every foreign call, including reused options; ordinary
  multithreading stays enabled. Do not replace this with single-thread mode or
  clear it after creation. See [evidence and acceptance criteria](MOUNT_BATCHING.md)
  before changing the guard or selecting a replacement runtime.
- **A no-follow open is not evidence of a link.** Windows attribute queries
  use `FILE_OPEN_REPARSE_POINT` even on ordinary files and directory roots.
  Accept that flag and inspect actual metadata; keep rejecting remote symlinks.
  Blanket flag rejection breaks `GetFileAttributesExW`, and .NET Framework's
  fallback can hide the original error behind "file not found". The exact
  callback trace and platform contract are recorded in [the mount evidence](MOUNT_BATCHING.md).
- **This is a real user-mode filesystem, not CfAPI.** The selected backend root
  is exposed as a Windows drive letter through Dokany callbacks. Do not add a
  Cloud Files sync-root registration, placeholders, hydration callbacks, or
  `cldflt.sys` state to this path. Cryptomator is the useful UX analogy; Smart
  Explorer owns the backend proxy and whole-file cache rather than a vault.
- **Dokany is exact-versioned but the reviewed MSI is installer input.** The
  supported runtime is the official Dokany 2.3.1.1000 release. Its library
  header defines `DOKAN_VERSION 231`, while its kernel interface header defines
  the distinct `DOKAN_DRIVER_VERSION 0x0000190` (decimal 400).
  Delay-load only `%WINDIR%\System32\dokan2.dll` with
  `LOAD_LIBRARY_SEARCH_SYSTEM32`, resolve the bounded symbol table, require
  `DokanVersion()` to return DLL API 231, and require `DokanDriverVersion()` to
  return kernel protocol 0x190/400. Never
  search the application directory, current directory, `PATH`, registry, or a
  caller-controlled path, and never silently accept a merely ABI-compatible
  older/newer driver. There is no link-time Dokany import and no DLL or driver
  beside the app. The recommended NSIS installer does, however, embed the
  reviewed official `Dokan_x64.msi` as a standard-selected optional offline
  component; portable/auto-updated users obtain the same pin when a drive first
  mounts (install-on-use behind UAC, one install at a time through
  `login/os/shared/install_gate.rs`), or ahead of time through the GUI or
  `se drive install-runtime`. Keep the base install per-user and invoke UAC only
  for the system-wide MSI. Plain `/S` must skip it; only
  `/S /INSTALLDOKANY=1` opts a silent setup in. Never uninstall the shared
  Dokany runtime with Smart Explorer. The pin in `native/dokany-runtime.nsh` is
  version `2.3.1.1000`, DLL API 231, driver protocol 0x190/400,
  `https://github.com/dokan-dev/dokany/releases/download/v2.3.1.1000/Dokan_x64.msi`,
  9,269,248 bytes, SHA-256
  `69ff8cb37bfec3a75921c85ffd1c6370b50a9ec4ecef2cf3a009d488dcbf5465`.
  The official project states that signed release drivers are provided; use of
  that official runtime needs neither Developer Mode nor `TESTSIGNING`.
  Primary sources checked 2026-07-22:
  [2.3.1.1000 release](https://github.com/dokan-dev/dokany/releases/tag/v2.3.1.1000),
  [tagged README](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/README.md),
  [tagged API header](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.h),
  [tagged driver header](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/sys/public.h),
  [version-query implementation](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/version.c),
  [Dokan API](https://dokan-dev.github.io/dokany-doc/html/group___dokan.html).
- **Treat the Dokany installer as hostile until every boundary passes.** Rust
  permits HTTPS, at most two redirects, only the exact source URL or GitHub's
  `release-assets.githubusercontent.com` final host, and at most pinned-size +
  one byte. Require exact size/SHA-256; open only a non-reparse regular file
  without write/delete sharing; hash that locked handle and pass the same handle
  to `WinVerifyTrust` with chain revocation. Open each normalized parent below
  the stable volume/share root as a direct non-reparse directory handle without
  share-delete, and hold the file plus parent chain across launch so an attacker
  cannot swap a pathname component before the elevated reopen. Then launch
  System32 `msiexec.exe` through UAC `runas` with `/passive /norestart
  ADDLOCAL=DokanDriverFeature INSTALLDEVFILES=0`. Exit 0 still requires the exact
  DLL-API-231 and driver-protocol-0x190/400 postcheck. The automatic GUI/CLI path
  runs only for an absent runtime or unavailable driver; it must not replace or
  downgrade a genuinely incompatible installed shared runtime. Release fetchers
  consume the same manifest, NSIS
  embeds the verified MSI, and the release wrapper must extract and compare it.
  Keep `third-party/dokany/` notices and GPL/LGPL/MIT texts installed, but do not
  publish the MSI as a separate feed or Release asset.
- **Keep the daemon/host authority split.** The daemon resolves the saved
  connection, credentials, active fallback and exact root. `RootedBackend`
  rejects traversal and link-like ancestors, strips provider object IDs and
  sanitizes errors. The daemon spawns its current executable with the exact
  private `--mount-host <MountId>` argument; that isolated process receives a
  rooted backend proxy over loopback using distinct one-use launch/backend
  capabilities plus a session capability; it must never receive the daemon's
  global token, account, endpoint, credential material, or unrestricted
  backend root. Keep `env_clear`, loopback validation, bounded frames and
  fail-closed EOF behavior. GUI + daemon + one isolated mount host is the
  expected process set for one drive: the daemon owns the shared `Backend` and
  active remote session, so closing a GUI tab must not terminate the mount.
- **Peer roots require a live daemon probe and a principal/root lease.** Offer
  concrete Share roots as `/Label` and `/Verbindungen/<connection>`; the
  aggregate `/` is synthetic and read-only. GUI discovery must ask the daemon's
  active remote `PeerBackend`, not infer guarantees from local labels. Mount
  admission obtains a lease bound to the authenticated device principal, exact
  root, export identity and authorization epoch. Direct/relay route changes and
  physical QUIC reconnects reacquire current Presence routes and preserve that
  lease. Never let a different identity, root or policy epoch inherit the old
  capability; those changes require Retry/remount. Stopping a share or
  revoking/changing its authorization is a synchronous admission barrier: new
  operations fail closed, active leases become invalid and a later re-share
  requires Retry/remount. One already admitted operation may finish;
  multi-stage writes must recheck before flush and promotion.
- **Cache reusable observations, never safety decisions.** Mount metadata
  depth defaults to 2 and is configurable from 0 through 4 in the GUI or with
  `--metadata-depth`. Load only the complete root snapshot synchronously; fill
  deeper complete snapshots breadth-first in bounded 8-target batches and
  rotate at most 16 refresh targets every 20 seconds. Reserve root, oldest-attempt
  fairness and a most-recent demanded directory before the remaining demand
  backlog; servicing a recent directory must not bury it behind an earlier full
  vault scan. Keep the directory cache
  within its 128-MiB retention budget; the five-second point-stat cache has a
  separate 16-MiB bound and the mount daemon ancestor cache has 64 MiB. These
  budgets govern disposable retention, not valid directory or entry counts.
  Share simultaneous loads even when retention fails; do not turn expiry into
  one remote stat per child of a previously observed directory. Wire frames
  still have a 64-MiB safety bound, not an arbitrary 50,000-entry limit. The
  configurable clean content cache remains separate from dirty/recovery bytes.
  Mutations invalidate affected paths. Open/create admission, conflict checks,
  replacement and all write decisions must continue to query live state.
- **Root authority and read/write mode are separate gates.** Strict mode is the
  default even for read-only mounts. The deployed Linux Agent must launch with
  the exact root via `--serve-root`, bind every root component with
  `openat2(RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS)`, and enter Landlock ABI
  3+ before worker threads start; ABI 2 cannot constrain `truncate`/`O_TRUNC`.
  Google Drive's parent-ID hierarchy is also technically confined. Plain SFTP,
  Local/UNC, WebDAV and FTP need explicit trusted-root admission. Peer/Share
  propagates the concrete remote backend/root result: an Agent-confined export
  can remain `Enforced`, while Local/UNC/plain SFTP remains `Unverified` through
  Peer because its check-to-operation race is unchanged. Trusted mode keeps
  serialized validation but cannot close that external symlink/junction race.
  A fallback must be reevaluated for this capability as well as write semantics.
  Sources checked 2026-07-21:
  [Landlock API](https://docs.kernel.org/userspace-api/landlock.html),
  [`openat2(2)`](https://man7.org/linux/man-pages/man2/openat2.2.html).
- **Strict SFTP mounts never inherit the browsing fallback.** A saved SFTP
  connection must have Agent enabled, and deployment plus the protocol-v9
  `--serve-root` handshake must succeed. Surface any failure; never silently
  construct a plain-SFTP mount. Ordinary browsing may retain the established
  SFTP backend only when Agent deployment itself fails; after a successful
  handshake an operation error is surfaced, not replayed blindly. Address
  candidates are deduplicated and interleaved
  IPv6/IPv4 with 250-ms staggering while known-host identity remains the
  original hostname. Keep typed connect/handshake/channel/exec timeouts and
  stdout/stderr capture independently bounded to 64 KiB each. Keep one SFTP
  subsystem for bootstrap, verification and fallback; exec channels run probes
  and the agent.
- **Agent identity is content-addressed, not merely version-addressed.** The
  remote path includes protocol v9 plus the full SHA-256 of the embedded bytes.
  Upload to an exclusive random temporary name, verify its SHA-256 through the
  same SFTP subsystem, then promote/chmod. Re-read and hash the installed file
  before every exec, including reconnect; a matching `--version` string alone
  is insufficient.
- **RW is a three-part contract, not a generic “backend can write” boolean.** A
  mounted root must prove `create`, `replace`, and `namespace_replace` before a
  read-write host starts. `create` means atomic exclusive ownership through
  `open_write_new`, never stat-then-create. Local/UNC and the SSH Agent
  implement all three write primitives, although Local/UNC still require the
  root trust opt-in above.
  Plain SFTP deliberately reports no complete RW staged capability. Its single
  SFTP-v3 subsystem uses standard `SSH_FXP_RENAME`, which is no-replace; do not
  open a second extension subsystem or upgrade a stat+rename race or shell
  command into an atomic guarantee. The aggregate Share root `/` is read-only;
  concrete `/Label` and `/Verbindungen/<connection>` exports delegate capability
  discovery to their exact backend/root. A fallback can therefore change the
  safe answer and must make RW fail conservatively rather than weaken it
  silently; RO remains possible only if the independent root
  gate above also passes or trusted-root mode was explicit. Source checked
  2026-07-21:
  [SFTP-v3 rename](https://datatracker.ietf.org/doc/html/draft-spaghetti-sshm-filexfer#section-6.5),
  [russh-sftp API surface](https://github.com/AspectUnk/russh-sftp).
- **Application writes are whole-file transactions.** Materialize a regular
  file into the mount-specific local spool; persist the dirty record and sync
  it before the first local mutation; on flush upload to a unique staging path;
  then promote with the declared backend primitive. This is what makes repeated
  Obsidian-style truncate/write/flush/close cycles and editor
  temp-file-to-replacing-rename saves viable. A flush after every edit means a
  complete remote upload after every edit. Never stream a partial editor write
  directly onto the destination object.
- **Conflict checks reduce risk; they are not universal CAS.** Compare the
  opening baseline (provider ID, size, mtime, and content MD5 when supplied)
  before staging and again immediately before promotion. Revalidate both
  source and destination for replacing rename. Unless a backend exposes a
  conditional commit, a small TOCTOU window remains between the last stat and
  promotion. Do not document or code this as perfect concurrent-write
  prevention. Never retry an ambiguously dispatched promotion: once a remote
  namespace change may have committed, return filesystem success where Windows
  requires it, surface `Conflict`, and retain the recovery journal/spool.
- **Never unlink an ambiguously owned staging spelling.** After an exclusive
  create crosses Agent/daemon/Peer boundaries, a lost Ready/final ACK or failed
  promotion may leave a hidden stage. A check-then-unlink is still vulnerable
  if another actor moves the owned object and reuses that name. Retain it until
  a future stable-ID/lease garbage collector can prove identity; leaking one
  hidden stage is preferable to deleting foreign content.
- **Recovery state outranks tidy shutdown.** Persisted state is explicitly
  `Clean`, `Required`, or `Unknown`; legacy records without trustworthy status
  map to `Unknown`, never clean. Under the exclusive cache lease, audit local
  journal/spool state at daemon startup and again in the host before opening the
  remote backend. A connection timeout therefore cannot hide local recovery.
  Dirty/conflicting writes and
  quarantined deletes remain under the mount ID in `mount-cache`; startup/Retry
  replays only provably safe work. An eject or host exit must not erase a spool
  merely because the callback returned. Preserve journal rotation/torn-tail
  validation, the exclusive reparse-safe cache lease, and path-wide
  delete-on-last-handle semantics.
- **A host exit code is not an actionable diagnosis.** Preserve the mount
  host's terminal recovery/conflict status and append only bounded stderr/process
  context. Surface DLL API and driver-protocol mismatches independently, name
  strict-root or staged-RW admission failures, map an invalid Peer lease to
  Retry/remount, and say when recovery data must remain. Only a provably clean
  drive-manager entry may be offered for removal.
- **Portable `open-temp` recovery must survive Electron launchers.** Atomically
  write a marker only after a successful download. Delete only complete empty
  legacy manifests with no payload; malformed/truncated state fails closed, and
  genuine sessions are startup notices rather than app errors. Never interpret
  a finished `ShellExecute` launcher as editor completion: Obsidian may forward
  to its existing single-instance process. A declared file remains recoverable
  while temporarily absent during atomic save/delete/rename, and any `NotFound`
  in that mutation path retains the prior marker.
- **Remote latency is application latency.** Reads first materialize an entire
  file, and each changed flush uploads it entirely. Backend operations retain
  their transport deadlines; supervised metadata and whole-file I/O callbacks
  can extend Dokany's timeout while pending. Ambiguous mutations are never replayed.
  The reported free space is the local spool's lower bound, not the remote
  quota. Keep unrelated files parallel but serialize one file/namespace
  mutation.
- **The surface is intentionally narrower than NTFS.** Windows file attributes
  and timestamps cannot be set, ACL/security writes, alternate data streams,
  open-by-ID and actual reparse-point access are unsupported, and remote symlinks are
  hidden/rejected rather than followed. `GetFileSecurity` returns
  `STATUS_NOT_IMPLEMENTED` so Dokany synthesizes a current-user descriptor.
  Never fabricate durable remote semantics for metadata the backend cannot
  preserve.

### Dokany error mapping (0.5.183)

- **Only Dokany's own table reaches Explorer.** Dokany 2.3.1.1000 turns a Win32
  code into an NTSTATUS only for the codes in `dokan/ntstatus.i`; every other code
  becomes `STATUS_ACCESS_DENIED`, which Explorer shows as "Access denied" for an
  error that has nothing to do with rights. `dokany_status` passes only the listed
  codes and returns `STATUS_IO_DEVICE_ERROR` for everything else
  (`native/crates/engine/src/mount/os/windows/callback_status.rs:232-252`,
  `native/crates/engine/src/mount/os/windows/dokany_status_table.rs:1-12`). An error kind without
  any Win32 code also ends as `STATUS_IO_DEVICE_ERROR` (`callback_status.rs:242`).
- **Host and network unreachable have their own codes.** `HostUnreachable` maps to
  `ERROR_HOST_UNREACHABLE` (1232, "The network location cannot be reached."),
  `NetworkUnreachable` to `ERROR_NETWORK_UNREACHABLE`, and a move between two
  shares or devices of the device tree to `ERROR_NOT_SAME_DEVICE`
  (`callback_status.rs:264-285`).

## Linux FUSE drives (0.5.183)

- **No `auto_unmount`.** The host opens the session with `Config::default()`,
  two read loops, owner-only access (`SessionACL::Owner`, so `user_allow_other` is
  not needed) and `nodev,nosuid,noatime`; it does not set `auto_unmount`
  (`native/crates/engine/src/mount/os/linux_os/fuse_host.rs:1-10`). A crashed host leaves a mount
  that the daemon removes (`native/crates/engine/src/daemon/os/linux_os/mount_cleanup.rs`).
- **Three ways a session ends.** An unmount by the host, an unmount outside the host
  (file manager eject, `fusermount3 -u`, `se drive unmount`), and an abort while still
  mounted (kernel request timeout or `fusectl`). Only the last is a failure; its
  reason names the kernel timeout when one is set (`fuse_host.rs:12-18`).
- **The kernel request timeout is a hard limit.** A value above 0 in
  `fs.fuse.default_request_timeout` lets the kernel abort a drive whose request takes
  longer. Se does not work around it; `se drive runtime` reports the value
  (`native/crates/engine/src/mount/os/linux_os/fuse_runtime.rs:6-9`, `:201-203`).
- **Open descriptors can keep a host alive.** After a short grace period the host
  cuts such connections through `fusectl`; their files are then published as after a
  Dokany unmount (`fuse_host.rs:19-21`). Without `fusectl` mounted, only the delayed
  unmount remains (`native/crates/engine/src/mount/os/linux_os/fuse_abort.rs:75`).
- **`setattr` covers only truncate, chmod, chown and utimensat**
  (`native/crates/engine/src/mount/os/linux_os/fuse_ops_attr.rs:1-2`). The filesystem implements
  `lookup`, `getattr`, `mkdir`, `unlink`, `rmdir`, `rename`, `mknod`, `open`, `read`,
  `write`, `flush`, `release`, `fsync`, `opendir`, `readdir`, `releasedir`, `statfs`
  and `create` (`native/crates/engine/src/mount/os/linux_os/fuse_fs.rs:245-476`). Symbolic links,
  hard links, extended attributes and file locks have no handler in that file; what
  the `fuser` library answers for them is not verified here.
- **A FUSE drive needs `fusermount3` with setuid root** and `/dev/fuse` for the
  user (`fuse_runtime.rs:1-12`). The runtime report names the package command per
  distribution; sandboxes (Flatpak, Snap) and WSL are reported separately.

## Exec account service (0.5.183)

- **Windows accounts logged on without a password have no network credentials.**
  The service (LocalSystem with `SeTcbPrivilege`) logs a local account on with
  `MsV1_0S4ULogon` and logon type `Network`
  (`native/crates/engine/src/share/os/windows/exec_account_s4u.rs:1-6`). Network drives and EFS
  files are therefore not available to a command that runs as that account.
- **Windows commands run in session 0 without a window.** The relay runs in session 0
  inside a job object of the service; `PI_NOUI` suppresses message boxes
  (`native/crates/engine/src/share/os/windows/exec_account_spawn.rs:1-4`, `:44-50`). The startup
  info gives the relay an empty desktop name, so it connects to a window station of its
  own logon session (`exec_account_spawn.rs:318-326`).
- **The token probe depends on two policies.** The probe treats an administrator as
  elevated only when `EnableLUA` is on and `LocalAccountTokenFilterPolicy` is not 1
  (`native/crates/engine/src/share/os/windows/exec_account_tests.rs:431-441`).
- **The PAM service has no `pam_systemd`.** Account units use `PAMName=smart-explorer-exec`
  with `account` checks of the distribution, `pam_limits`, `pam_loginuid` and
  `pam_keyinit`, but no `pam_systemd`; otherwise processes of a job would leave their
  unit (`native/crates/engine/src/share/os/linux_os/exec_pam_service.rs:1-10`, `:76-89`).
- **Account units are `Type=notify`, not `Type=exec`.** With `PAMName=` the PAM session
  process that systemd 249 and 255 fork keeps the descriptor that reports the `execve()`
  open (closed only from systemd 256), so a `Type=exec` unit never leaves "activating" and
  is killed after `TimeoutStartUSec` ("timeout, exit status 9"). The supervisor sends
  `READY=1` to `NOTIFY_SOCKET` once it holds its connection; a PAM refusal still ends the
  unit before that with its exit status. The worker's own units stay `Type=exec`
  (`native/crates/engine/src/share/os/linux_os/exec_account_unit.rs`, `exec_supervisor_stdio.rs`).
- **`ExitType=` is not sent.** systemd 249 (Ubuntu 22.04) refuses a unit with an unknown
  property; `ExitType` exists only from systemd 250, where its default `main` is what
  the unit needs (`native/crates/engine/src/share/os/linux_os/exec_systemd.rs:100-103`).
- **The root worker refuses expired accounts and forced password changes.** Before a
  unit starts, the account's shadow entry is read, and an expired account or one that
  waits for a password change is refused (`native/crates/engine/src/share/os/linux_os/exec_account.rs:1-12`).
- **Program copies are not updated by the updater.** The Linux copy lives at
  `/usr/local/sbin/smart-explorer-exec`; the Windows copy at
  `%ProgramFiles%\Smart Explorer\exec-accounts\se.exe`. Run
  `se share exec accounts update` after an update (see `docs/RELEASING.md`).

## Device tree drives (0.5.183)

- **GTK and KDE bookmark files have no lock.** Both files are read once and replaced
  through a temporary file in the same folder. A change another program writes between
  the read and the replace is lost (`docs/oberflaechen/laufwerke.md`, section 4;
  `native/crates/engine/src/mount/os/linux_os/bookmarks_gtk.rs`, `bookmarks_kde.rs`).
- **Device folder names follow fixed rules.** Characters are replaced per dialect,
  the length limit is 255, and an empty name becomes `Gerät`. Two devices whose names
  compare equal (Windows ignores case) both get ` (<6 hex>)` from the SHA-256 of their
  key; a device named `Räume` becomes `Räume (Gerät)` so it cannot collide with the room
  folder (`native/crates/engine/src/mount/core/device_tree_names.rs`).
- **A taken drive letter has no fallback.** On Windows the device tree needs its letter
  free; no other letter is chosen automatically (stated in the DRV-M6 reading; not verified in this run).
- **Child journals survive switching the tree off.** `off` unmounts the tree and keeps
  the caches of the device folders and `children.json`; unsaved changes wait for a
  connection and are published without the user's action when the device returns
  (`docs/oberflaechen/laufwerke.md`, section 5).

## Screen streaming (0.5.183)

- **Pull buffers start with a 16-byte head.** `screenPull` writes the head (time, flags,
  length) at offsets 0 to 15 and the payload from offset 16 (`native/crates/engine/src/screen/os/android/viewer_sink.rs`,
  `HEADER_BYTES`). The decoder's input buffer must leave those 16 bytes free.
- **Return −3 copies nothing.** When the destination is too small, `pull_into` writes only the
  payload length into bytes 12 to 15 and returns −3; the app then pulls again into a larger
  buffer (`viewer_sink.rs`, `pull_into`; `A/ui/screen/ScreenDecoder.kt`, `pullLarger`).
- **`KEY_LOW_LATENCY` is a hint.** The decoder sets it on every configuration; a setter that
  throws `IllegalArgumentException` is ignored (`ScreenDecoder.kt`, `configure`). The app's
  minimum API level is 30 (`android/app/build.gradle.kts`), where the key exists.
- **A stalled viewer queue is emptied, not played back.** A picture older than `STALL_US`
  clears the queue and requests a key frame; until that key frame arrives, the app receives
  nothing (`viewer_sink.rs` module header).
- **Tile pictures are converted from BGRA to RGBA** in the core (`viewer_sink.rs`,
  `bgra_to_rgba`), so the app draws them without a byte-order step.
- **The Android host has no keyboard events.** Its input capabilities are pointer, text,
  touch and seven system actions, and `keyboard` is false (`native/crates/engine/src/screen/os/android/bridge_backend.rs:103-115`).
  Without the accessibility service the host offers no input at all (`bridge_backend.rs:98-100`).
- **Window lists are bounded by bytes, not entries.** `MAX_WINDOWS_BYTES` (1 MiB, protocol
  v1) limits the list; `WindowList::bounded` drops whole entries, never truncates titles
  (`native/crates/engine/src/screen/core/wire.rs:54`, `window_list.rs:171-190`).
- **The relay drops at 512 packets or 1 MiB per client.** The vendored relay's send queue
  is `PER_CLIENT_SEND_QUEUE_DEPTH` = 512 (`vendor/iroh-relay-1.0.0/src/protos/relay.rs:40`)
  with a 1 MiB per-client byte budget (`vendor/iroh-relay-1.0.0/src/server/queue_budget.rs:8`).
  The host keeps a relay path below 768 KiB (`native/crates/engine/src/screen/core/pacing.rs:17`).
- **A viewer reads at most four picture streams at once.** One running and one new picture group
  for each kind (`video`, `preview`); a stream that is reset is stopped (`native/crates/engine/src/screen/core/gop_stream.rs:24-27`).
- **Windows Graphics Capture is asked once per process.** The interop factory check runs once,
  without a version check (`native/crates/engine/src/screen/os/windows/capture_wgc.rs:54-63`).
- **PipeWire is loaded at run time.** `libpipewire-0.3.so.0` is opened with `libloading`
  (`native/crates/engine/src/screen/os/linux_os/pipewire_abi.rs:2`, `:163`); a missing library ends the
  portal path with `pipewire_missing`.
- **OpenH264 is pinned, not verified against Cisco's checksums.** Cisco publishes only MD5 sums,
  so the integrity rests on the pins of version 2.6.0 for win64 and linux64 (size and SHA-256 of the
  compressed file, SHA-256 of the library) in `native/crates/engine/src/screen/os/native_ffi/openh264_pins.rs:1-7`.
  The license is shown before every download.
- **Old peers close with `session_limit`.** The host sends no session-count refusal any more
  (R15c); the viewer still maps `session_limit` for older hosts (`native/crates/engine/src/screen/core/wire_hello.rs:273`).
- **LightDM greeters focus every mapped window.** They run without a window manager and give
  the keyboard to each newly mapped window, except override-redirect windows and windows of type
  NOTIFICATION (unity-greeter 24.04.1 `src/unity-greeter.vala` `focus_upon_map`;
  lightdm-gtk-greeter `wm_window_filter` also skips COMBO and TOOLTIP). `WM_HINTS.input=False`
  does not help. The screen indicator therefore takes the type NOTIFICATION when no EWMH window
  manager announces itself (`_NET_SUPPORTING_WM_CHECK`), otherwise every key of a controlling
  viewer lands in the indicator (`native/crates/gui/src/app/os/linux_os.rs`, `indicator_window_type`).
  Measured 2026-10-28 on a LightDM/unity-greeter X server: an ordinary window and one with the
  input hint off took the focus; a NOTIFICATION window did not.

## Picture chain (source state 2026-11-15: implemented, not compiled, not run on hardware, waits for suite and release)

Plan `docs/plaene/2026-11-14-verbindungen-je-zweck/bildkette.md`; paths, ranks and settings in
`docs/oberflaechen/bildschirm.md`, architecture in `docs/ARCHITEKTUR.md`, section „Bildkette“. Every
statement below comes from reading the source, the vendored crates and the cited headers; no run has
confirmed it. Paths are below `native/crates/engine/src/screen/os/` unless noted.

**Run-time loading (no link dependency; a missing piece leaves the codec list empty, the next stage applies)**

- **Windows NVENC and AMF load from System32 first, then from the driver store.** `nvEncodeAPI64.dll` and
  `amfrt64.dll` are opened with `LOAD_LIBRARY_SEARCH_SYSTEM32` (Sunshine and FFmpeg do the same). A
  DCH-style driver that keeps them only in its driver-store folder is found through the kernel: the
  adapter's `D3DKMT` registry query `DRIVERSTOREPATH` (`windows/dxgi_adapters.rs`, `driver_library`)
  names the folder; only paths below `\system32\driverstore\filerepository\` without `\..` count, the
  file must lie in that folder or one level below, and the full path is loaded with
  `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`, so its dependencies come from the
  same folder and System32. The NVENC session opens only on the adapter of the capture with the
  matching PCI vendor (NVIDIA, AMD); a laptop with two GPUs therefore uses NVENC or AMF only when the
  capture runs on that GPU, otherwise Media Foundation or OpenH264. AMF is built against SDK 1.4.35 and
  takes the minimum of the runtime and that version; AV1 needs runtime 1.4.30 or later. NVENC API 12.1
  needs a driver of branch 530 or later; an older driver reports a smaller version and NVENC stays
  unused (`windows/nvenc_ffi.rs`, `windows/vendor_codecs.rs`).
- **Linux libraries and their sonames** (`linux_os/nvenc_ffi.rs`, `vaapi_ffi.rs`, `native_ffi/av1_soft.rs`):
  `libnvidia-encode.so.1` with `libcuda.so.1` (CUDA context must be current before each NVENC call),
  `libva.so.2` with `libva-drm.so.2` (`vaCreateSurfaces` is versioned; libva 2.20.0 headers were
  read), `libSvtAv1Enc.so.4`, `.so.3` or `.so.2` (SVT-AV1 2.3.0 or later; SOVERSION = major version),
  `libdav1d.so.7` and, if that is missing, `libdav1d.so.6`. SVT-AV1 before 2.3.0 is refused: its
  resource coordination keeps each picture until the next one arrives, so a picture comes one picture
  late and a still screen never gets its last one (seen on the runner with 1.7.0, 2026-11-17: "SVT-AV1
  gave no packet for the picture"); 2.3.0 made `svt_av1_enc_get_packet` block in low delay
  (`pred-struct=1`), one picture in, one packet out (CHANGELOG.md). 3.0 dropped the application data
  argument of `svt_av1_enc_init_handle` and inserted `temporal_layer_index` and `avg_qp` into the buffer
  header (`SvtAbi` in `av1_soft.rs`; headers of v2.3.0, v3.1.0 and v4.3.0 read). Ubuntu 24.04 ships only
  1.7.0 (`libsvtav1enc1d1`), so software AV1 needs a newer SVT-AV1 there; `crates-task.yml` builds
  v3.1.0 from source for its test. Packages of dav1d: `libdav1d7`; no `-dev` package is needed because
  nothing is linked. A
  render node needs the session user's access to `/dev/dri/renderD*` (assumption: the host process
  runs in the session account, so it has it). libva messages are muted.
- **Probes run once per process (`OnceLock`).** A GPU or a driver that appears after the first codec
  query shows up only after the process restarts. The first codec list in the GUI thread waits for the
  probe (opening each render node and one NVENC session; the time is unmeasured), and a process that
  builds the register without being a host process (the daemon for `se screen bench`, the codec list of
  the GUI) loads the VA driver and initializes CUDA (`cuInit`) at its first query.
- **The H.264 licence question of hardware encoders without the Cisco binary is not examined legally**
  (plan section 6, point 9); only OpenH264 needs the user's consent.

**FFmpeg decoder and Direct3D 11 display of the Windows viewer (plan 2026-11-17 P8; source state 2026-11-17: written, not compiled, not run on hardware)**

- **One pinned FFmpeg ABI.** The loader (`windows/ffmpeg_ffi.rs`) takes 30 functions by name from
  `avutil-60.dll`, `swresample-6.dll` and `avcodec-62.dll` of the BtbN LGPL shared build
  n8.1.3-27-g8dca1586f4 (`native/ffmpeg-runtime.nsh`, `core/ffmpeg_plan.rs`); another major version
  is refused (`avutil_version`, `avcodec_version`). Field offsets come from the archive's headers
  (`core/ffmpeg_layout.rs`) and are checked before the first call: a fresh `AVFrame`/`AVPacket` must
  show the defaults of `get_frame_defaults`/`get_packet_defaults` at the expected offsets, and the
  offset of `AVCodecContext.hw_device_ctx` is read from the options table at run time
  (`hwaccel_flags` minus 8, `extra_hw_frames` must follow at plus 4). Pixel formats and device types
  are looked up by name (`av_get_pix_fmt`, `av_hwdevice_find_type_by_name`), never as enum numbers. A
  pin change to another FFmpeg major version must redo all of this from that version's headers.
- **The DLLs are 95 MB, hashed before loading.** Every directory (installed `<install dir>\ffmpeg`,
  then this user's `<app data>\screen\ffmpeg\<release>`) is checked against the SHA-256 pins before
  `LoadLibraryExW` (`LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`). The viewer starts
  this in a background thread when its window opens (`screen::os::prepare_ffmpeg`); the first codec
  list waits for it (time not measured). Host processes never load FFmpeg (only decoder factories do).
  `SE_FFMPEG_DIR` loads a user's own build without pins (LGPL v3 section 4 d 1).
- **Auto-updated and portable installations have no `<install dir>\ffmpeg`.** The update payloads are the
  program files only, so the viewer downloads the pinned archive (80 MB) once in the background
  (`windows/ffmpeg_fetch.rs`, HTTPS, GitHub release hosts only, size and SHA-256), takes the three DLLs
  and `LICENSE.txt` out with an own ZIP central-directory reader (`flate2`, no ZIP64) and renames the
  checked folder into place. Until then, or when it fails (offline), Media Foundation decodes. The
  BtbN month-end build is kept two years by that project's retention policy; the pin must move before
  `autobuild-2026-10-31-12-59` disappears.
- **One device, one lock.** Decoder and presenter use the same `ID3D11Device` (`windows/viewer_d3d11.rs`)
  with multithread protection; FFmpeg gets `ID3D11Multithread::Enter`/`Leave` as its recursive
  `lock`/`unlock` and the presenter takes the same lock around the video processor and `Present`
  (Moonlight-qt does the same). A held `D3d11Frame` keeps one slice of the decoder's texture array; the
  decoder adds 4 pool surfaces (`extra_hw_frames`), the presenter holds at most two (shown, held).
- **FFmpeg falls back to software silently.** With `hw_device_ctx` set, the default `get_format` picks
  the hardware format, but when the accelerator does not open it returns a software format
  (`libavcodec/decode.c:993-1054`). The decoder therefore checks each frame's format against its stage
  (`frame_fits_stage`); a mismatch is a hardware failure of that stage (next key frame: next stage).
- **The child window and egui.** The Direct3D 11 picture is a `WS_CHILD` window over egui's picture
  area; it answers `WM_NCHITTEST` with `HTTRANSPARENT`, so mouse input reaches the viewer window
  (same thread). egui cannot draw over it: open menus/combo boxes hide it while open; the statistics
  field, the full-screen button, hints and tooltips are cut out with `SetWindowRgn`. Whether DWM clips a
  flip-model swap chain of a child window to its window region is not verified on hardware; if not,
  those overlays are hidden behind the picture (menus stay usable because they hide it).
- **Swap chain without frame-latency waits.** `FLIP_DISCARD`, 5 buffers, `ALLOW_TEARING` where
  supported, `Present(0, …)`; no waitable object and no `SetMaximumFrameLatency(1)` (Moonlight-qt
  `d3d11va.cpp:563-577`: with sync interval 0 that makes `Present` block on DWM). Swap chain creation
  and `ResizeBuffers` run on the window's thread, `Present` on the decode thread
  (`DXGI_MWA_NO_WINDOW_CHANGES`).

**Timer resolution on Windows (`windows/timer_resolution.rs`)**

- The session clock uses a high-resolution waitable timer (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`,
  Windows 10 1803 or later; a plain waitable timer otherwise), `timeBeginPeriod` with the smallest
  period of `timeGetDevCaps` for the session, and `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`.
  Since Windows 10 2004 the resolution is per process, and on Windows 11 it does not hold for
  processes whose windows are hidden or minimized (Microsoft `timeBeginPeriod`); whether the windowless daemon keeps the raised resolution on Windows
  11 is not verified (plan section 6, point 19). `winmm` is linked with an own `#[link(name = "winmm")]`
  because the `windows-sys` feature `Win32_Media` is not enabled. Without a measurement the tick error
  stays unknown (measurement MB1).

**PipeWire DMA-BUF (Linux Wayland; `linux_os/hw_codecs.rs` `dmabuf_import_target`, `spa_pod_dmabuf.rs`, `pipewire_dmabuf_stream.rs`)**

- **It is offered only when the encoder can import it.** A VA-API encoder with a video processor must
  exist and no NVENC encoder may rank before it (NVENC takes CPU pictures; a DMA-BUF would be read
  back). Layouts and modifiers are probed from that render node (`vaapi_dmabuf::probe_node`). Without
  such an encoder the stream negotiates shared memory from the start.
- **The buffer request is a range of 4 to 16, wish 4.** Three buffers are held at once (newest picture,
  the picture waiting in the capture stage, the one imported by the encoder) plus one for the
  compositor. mutter 47.0 offers 2 to 16 and xdg-desktop-portal-wlr 0.7.1 up to 32, so both overlap; a
  compositor whose range ends below 4 would refuse the negotiation (KWin not read; assumption). Before
  the change the pod asked for no number at all and a compositor with three or fewer buffers could
  stall.
- **Any CPU consumer ends DMA-BUF for the session.** OpenH264, SVT-AV1, the tiles and NVENC read the
  picture back (`GpuSurface::read_back`, cause `dmabuf_consumer_cpu`); an import or conversion error
  skips only that picture and keeps the encoder (`dmabuf_import`, `dmabuf_conversion`). The stream
  renegotiates shared memory without a new dialog; the first cause stays in the report. A still image
  and the first key frame of a new encoder on a quiet screen read once without leaving DMA-BUF.
- **A still image reads the BGRx surface as it is** (`vaGetImage` into an image of the same RGB32
  fourcc; assumption: no colour conversion happens, so the PNG stays exact).
- **The stored portal grant and the cursor mode.** `SelectSources` carries the restore token and the
  mode `Metadata` in the same call; whether a portal asks again after the mode changed is not
  documented (assumption: no). If it does, one dialog appears at the first Wayland start after the
  update.

**Fallbacks added after the report of 2026-11-17 (Windows to Windows black; TODO `VERB-WIN-SCHWARZ`)**

- *First DXGI picture* (`windows/dxgi_first_picture.rs`): without a reference picture only a frame with
  `LastPresentTime != 0` and `AccumulatedFrames > 0` is read (WebRTC and Sunshine read only such frames);
  a timed-out wait without a reference rebuilds the duplication, up to three times, and after a read
  skipped for want of an admitted image once more. After three rebuilds any frame is read again.
- *Codec without picture* (`core/decoder_health.rs`, desktop viewer `screen_decode_guard.rs`): 3 failed
  key frames or 5 s from the first record handed to a decoder without a shown picture give the codec up
  for that session only, and only under „Codec: Automatisch“ (since 2026-11-18; before, the mark held for
  the whole process, so a long-running app ended on tiles in every session); the session negotiates again
  without it, or with a host without `set_decoders_v1` switches to the lossless tiles. Every give-up and
  every tiles-only request is written with its reason to `<app data>/logs/screen-viewer.log`. The 5 s are an assumption, not a measurement.
  A decoder that delivers correctly decoded black pixels is not detected.
- *Media Foundation hardware stage* (`windows/mf_decoder.rs`): any error before the stage's first picture
  ends the hardware stage for the session (since 2026-11-18; before, for the process), so the next key
  frame opens in software; with „Dekodierer: Hardware“ the hardware stage is tried again instead.

**Bit rate and the honour of the encoders (plan 2026-11-17; implemented, not compiled, not run on hardware)**

- *Media Foundation buffer unit.* `CODECAPI_AVEncCommonBufferSize` takes bytes for H.264 and HEVC
  (Microsoft's property page: "For H.264 video and Windows Media Video … the size of the buffer is in
  bytes"; the H.264 and H.265 encoder pages say the same); for MPEG-2 it is bits. Until 2026-11-17 the
  MFT got bit rate / frame rate as bits, i.e. eight frames of buffer, and burst up to eight frame budgets
  in one picture (queue guard drops, back pressure, a delay overuse, the target sank to the content
  rate: the 800 kbit/s H.264 session). Now `rate_control::model::mf_buffer_bytes` (`windows/mf_rate.rs`).
  AV1 MFTs: bytes as well (assumption, no Microsoft page names the unit). NVENC (`vbvBufferSize`) and AMF
  (`VBVBufferSize`) take bits; their buffer stays in bits.
- *Mean bit rate read back.* An MFT may take `CODECAPI_AVEncCommonMeanBitRate` and keep another value;
  `set_mean_bitrate` reads it back with `ICodecAPI::GetValue` and calls a value more than 2 % off a
  refusal. An MFT that does not answer `GetValue` counts as taking the rate (the byte meter still judges
  it).
- *An encoder that is opened with fewer pictures than its frame rate.* The encoder opens at the highest
  allowed frame rate and gets only the changed pictures; its budget per picture is rate / opening rate, so
  a desktop with few changes sends less than the target. That is intended (the honour meter counts only
  pictures that fill half their budget); the start table (`model::start_table_bps`) keeps the budget of
  one picture sharp (1080p60 H.264: 20 Mbit/s, 41 666 bytes a picture).
- *Honour meter limits.* 60 filling non-key pictures make one judgement, about one second at 60 frames
  per second, longer on a quiet screen; the thresholds 1.3, 1.5 and 4, the floor 0.25 and the step 1.25
  are plan values without a measurement. The daemon's meter does not count lossless regions of a
  hybrid stream and the tiles. A host process demotes an encoder only while another encoder of the codec
  is left in its rank; the last one keeps running at the session's correction.
- *Growth after a stale stream.* An application-limited target grows back to its table start one second
  after a stale stream, while the drain rate of the stale time stays at the halved, measured rate, so a
  large lossless key frame on a slower line is not declared stale again (`Pacer::set_drain_rate`).

**Assumptions to check first when a device misbehaves (each has a visible effect; none was run)**

- *VA-API.* The driver takes packed sequence and picture headers but writes the slice headers itself
  (`VA_ENC_PACKED_HEADER_*`); a driver without packed headers writes SPS and PPS itself, and if they
  are missing in the first IDR the encoder fails and the next stage opens. `VAConfigAttribEncQualityRange`
  is read as highest value = fastest and sent as `quality_level` on every sequence (wrong: slower
  encoding than intended). H.264 decoding passes the scaling lists in zigzag order and
  `slice_data_bit_offset` without emulation-prevention bytes (wrong: a decoded picture with grey or
  garbled blocks, then the decoder is locked for the process). libva 2.20.0 reports no bit-rate
  limit; the ceiling comes from the pairing and the level.
- *NVENC.* Structure sizes and bit-field positions were counted by hand from `nvEncodeAPI.h` (12.1 and
  the nv-codec-headers tag `n12.1.14.0`), checked only by the tests `bildkette_task_*_struct_sizes`;
  `NV_ENC_CAPS_WIDTH_MAX` = 16 and `HEIGHT_MAX` = 17 are counted from the enumeration; the NV12 input
  starts its chroma plane at `pitch × height`; `nvEncReconfigureEncoder` without reset takes a new
  CBR rate, and a refused one keeps the running rate (since 2026-11-17; before, the encoder ended and
  the next stage opened). Reference invalidation works only where the driver reports
  `NV_ENC_CAPS_SUPPORT_REF_PIC_INVALIDATION`.
- *AMF.* Property names and enumeration values follow SDK 1.4.35; the capability `MaxBitrate` is read from
  the opened component (`windows/amf_caps.rs`) and, if missing, the level or the pairing limits; the
  long-term-reference slots come every quarter second and at each IDR.
- *Media Foundation.* `MFT_ENUM_ADAPTER_LUID` is a `LUID` blob, not a 64-bit integer; enumeration
  per adapter needs `MFTEnum2` (Windows 10 1703 or later), otherwise `MFTEnumEx` lists all.
  HEVC and AV1 encoders accept only 4:2:0 Main. Whether the hardware H.264 decoder conceals a
  `frame_num` gap silently (a damaged picture without an error) is not documented, so it does not
  continue without a key frame.
- *Windows capture.* `DuplicateOutput` must run on the adapter that owns the output (hybrid-graphics
  laptops: the fallback to Graphics Capture exists, its effect is not tried); the video processor's
  BGRA to NV12 result is checked against the CPU reference only within ±2 (luma) and ±3 (chroma) on
  single-colour areas, and only on a device with a D3D11 video processor (no hosted runner has one);
  `MinUpdateInterval` is documented from the Windows SDK moniker `winrt-26100` (the first Windows version that has it is not stated); where `IGraphicsCaptureSession5` is missing the session reports `capture_rate_capped` and Graphics Capture may deliver no more than 60 pictures per second (Sunshine warns the same).
- *Wayland cursor.* The layout of `spa_meta_cursor` (28 bytes) and `spa_meta_bitmap` (20 bytes) comes
  from the PipeWire master header, not from the 0.3.x headers of the devices; whether mutter and KWin
  premultiply the bitmap alpha and in which byte order they send it is unknown (wrong: dark edges or
  swapped colours on the pointer); an id of 0 hides the pointer; the size request is 64 × 64 up to
  256 × 256.
- *Android.* `KEY_I_FRAME_INTERVAL` negative means no key frames after the first (API 16
  documentation), but encoders that multiply the value by the frame rate are not excluded; only an
  explicit key-frame request recovers a lost picture then. `KEY_LATENCY` 1 now applies to the normal
  path (before: hybrid only) and may or may not shorten the output delay on a device. The HEVC and AV1
  parameter sets and key-frame marks are read from `csd-0` and checked against the stream's first
  group only. `PointerIcon.TYPE_NULL` hides the system pointer while the host overlay shows; whether
  Android draws its own mouse pointer over the view is assumed, not tried. The Kotlin code was never
  compiled.
- *Rate and recovery.* The reset threshold factors 4 and 3, the hold of 3 s after a metadata operation,
  the target of 25 ms of the yielding controller, the start rates 6 and 2 Mbit/s (before the pipeline
  names its stream) and the codec shares 1.0, 0.7 and 0.6 of the start table (plan 2026-11-17) are plan
  values without a measurement. A continuation without a key frame assumes that the host references only
  pictures the viewer holds; a reference to a lost picture ends in a decode error and a key frame,
  not in a wrong picture.
- *Windows display.* The viewer's window draws with Vulkan (eframe 0.29.1 enables only `metal` and
  `webgpu` for wgpu, `dx12` is off); on a machine without a Vulkan adapter it draws with wgpu on GL
  or with glow, and the `Anzeige` line of the statistics names the backend.

## Screen sound (source state 2026-11-18: implemented, not compiled, not run on hardware)

Plan 2026-11-17 P9 „Audio“. Paths below `native/crates/engine/src/screen/` unless noted.

- **Opus is the pure-Rust crate `opus-rs`, pinned `=0.1.40`** (`native/Cargo.toml`, BSD-3-Clause,
  `default-features = false` with `std` and `heap`). It needs no C toolchain, CMake, pkg-config or
  system libopus, so the Windows MSVC and GNU builds, Linux and both Android targets build it
  unchanged. Cross-compile risks that remain: the crate is edition 2024 and calls
  `usize::is_multiple_of`, so it needs Rust 1.87 or newer (CI uses stable); it selects x86 SIMD at
  run time through `std` (CPUID), other targets take its scalar path. Its API (public fields
  `bitrate_bps`, `complexity`, `use_cbr`; `encode(&[f32], frame, &mut [u8])`; `decode(&[u8], frame,
  &mut [f32])`, an empty packet conceals a lost frame) was read at 0.1.40; a newer version needs a
  new read before the pin moves. The release workflow's license notices accept BSD-3-Clause.
- **The lock entry was written by hand** (no cargo on the workstation): `opus-rs 0.1.40` with the
  crates.io checksum of its `.crate` and no dependencies (its only optional ones, `libm` and
  `portable-atomic`, are off). Builds with `--locked` take it as is; `lock-refresh.yml` confirms it.
- **Windows capture is WASAPI loopback, playback WASAPI shared mode** (`os/windows/
  audio_wasapi.rs`, `windows` feature `Win32_Media_Audio`). The packed `WAVEFORMATEX`/
  `WAVEFORMATEXTENSIBLE` are read with `read_unaligned` and their fields copied out before use (a
  reference to a packed field does not compile). Loopback with `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`
  works since Windows 10; where the event never comes, the capture polls every 20 ms. Loopback
  delivers nothing while no program plays: the host then sends no packets and the viewer plays
  silence.
- **Small engine periods need `IAudioClient3`** (`os/windows/audio_wasapi_streams.rs`). The shared
  engine runs at 10 ms until one stream asks `InitializeSharedAudioStream` for less; then every
  stream of the endpoint, loopback included, runs at that period (Microsoft, „Low Latency Audio“).
  The capture therefore keeps a silent `IAudioClient3` render stream at the minimum period open and
  topped up beside its loopback stream; the viewer plays through an `IAudioClient3` stream in the
  mix format (32-bit float only; 48 kHz stereo is spread and resampled by `FromStereo48`). Where
  `IAudioClient3` fails (older driver, a non-float mix format, a locked engine period) both fall back
  to the plain shared stream and say so on standard error. `IAudioClient3` derefs to `IAudioClient`
  in `windows` 0.58, so `SetEventHandle`, `GetService` and `Start` are called on it directly.
- **Linux uses `libpulse-simple.so.0` through `libloading`** (`os/linux_os/audio_pulse.rs`): no link
  dependency, no `libpulse-dev` on the build hosts. PipeWire answers the same API through
  `pipewire-pulse`. `pa_simple_new` sets `PA_STREAM_ADJUST_LATENCY`, so `fragsize` (2.5 ms) and
  `tlength` (7.5 ms) are the whole server latency; PipeWire honours requests down to its
  `default.clock.min-quantum` (32 samples) and runs at 1024 samples (21 ms) only without one. A root
  daemon starts the capture process as the followed session's account with its variables (the same
  path as the screen host process); without a sound server in that session the capture process ends
  and is started again after 1 s, doubled up to 30 s.
- **Sound travels as QUIC datagrams** of the screen connection; no other screen code reads
  datagrams. A datagram the path cannot take is dropped, never queued behind pictures. The relayed
  viewer gets them as `RELAY_AUDIO` (8) and plays them in the viewer window's process, never in the
  daemon (a root daemon has no access to the user's sound server).

## Cryptomator vaults (0.5.183)

- **Vault comparison lives in memory, in the service only.** One entry per vault job and
  per checked site; it is never written to disk (`native/crates/engine/src/vault/os/shared/compare_cache.rs:2`).
  A restarted service answers `compare_stale`.
- **Merge limits.** A text merge is offered only up to 512 KiB (`native/crates/engine/src/vault/os/shared/compare_merge.rs:26`);
  one line of the service carries at most 2 MiB after JSON escaping (`compare_merge.rs:23`).
- **Removed cipher files stay in a backup folder.** Repairs and removals first move the
  cipher files to `<app data>/vault-removed/` (`native/crates/engine/src/vault/os/shared/health_fixes.rs:4`,
  `compare_files.rs:6`).
- **Vault folder listings are cached for 20 seconds** (`native/crates/engine/src/vault/os/shared/dir_cache.rs:7`).
  Vault backends are not wrapped in `CachingBackend`: that wrapper appears only for remote backends (`native/crates/mobile/src/mobile/os/shared/pool.rs:2`); the vault path uses its own listing cache (Stand U29).
- **The window setting is a separate file.** „Beim Öffnen einhängen“ is stored for all
  sites in `<app data>/vaults/ui.json` as `{"schema":1,"mount_on_open":true}`; a missing or
  unreadable file means `true` (`native/crates/gui/src/app/core/vault_ui_settings.rs:1-4`).
- **Sleep and screen-lock signals depend on the platform.** Linux locks on the screen-lock
  signal only when the desktop environment reports the session lock (`native/crates/engine/src/vault/os/linux_os.rs:38-39`).
  Windows listens with a hidden window; assumption A1 (the message reaches that window)
  is not verified (`native/crates/engine/src/vault/os/windows.rs:9-18`).
- **An open file holds the background lock.** While a vault file is open, the background
  delay does not lock that site; closing the last file lets the next tick lock it
  (`native/crates/engine/src/vault/os/shared/session_timer.rs:59-72`).
- **Freedesktop thumbnails are removed on Linux.** At the end of a drive and on lock, the
  worker removes thumbnails of files in the drive folder (`native/crates/engine/src/vault/os/linux_thumbnails.rs:44`).
  Windows thumbnails can only be switched off globally (Stand U14).
- **The Android saved password is an envelope.** The core stores `android-kw1:` followed by
  Base64url of IV, ciphertext and tag, bound to the site with AAD; a changed lock screen
  invalidates it (`native/crates/mobile/src/mobile/os/shared/domains/vault_keys.rs:26`;
  `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultSavedPassword.kt:158-161`).
- **Cancelling key derivation discards the key.** The unlock returns `canceled` and does
  not register the vault (`native/crates/engine/src/vault/os/shared/unlock.rs:59`).
- **Android vault screens are protected by a flag and by the input method.** `FLAG_SECURE`
  is set per window through `SecureWindow` and on the sheets with `SecureOn`
  (`android/app/src/main/java/app/smartexplorer/android/ui/vaults/SecureWindow.kt:16`); the password
  fields exclude autofill (`NoAutofill`, `VaultUnlockSheet.kt:163`).
- **Preview images need an open provider path.** The comparison detail decodes with `inSampleSize`
  from the content URI of the own provider (`VaultCompareDetail.kt:66-70`). A preview is offered only
  while the vault is unlocked and shared under „Ordner für Apps bereitstellen“; otherwise it shows
  „Keine Vorschau“ (Abweichung 9 of U31, Stand SEC point 11).
- **Password minimum is 8 characters** (`native/crates/engine/src/vault/os/shared/password.rs:29`).
- **Recovery keys are not supported.** The core shows the note instead of a word list
  (`native/crates/engine/src/vault/os/shared/manage.rs:27`).
- **Vault sync jobs have fixed and selectable fields.** A replica is placed next to the vault
  for a stated reason; the seeding rule is one rule; K20 and K21 stay withheld without a known
  site; a file of the same size in the same second without a server hash is a known gap, covered
  by a test (Stand U20).
- **Fallback copies are sealed.** The recovery manifest of fallback copies seals its field texts
  with the site's log key (`native/crates/gui/src/app/os/shared/remote_helpers/recovery_manifest.rs:49-56`).
- **Carried over from U05 (not re-verified in this run):** the scrypt work buffer, the
  CMAC subkeys in AES-SIV and decrypted names held as `String` are not overwritten after use
  (plan hand-over from U05). `zeroize` is used in `cryptomator/core/keys.rs` and `kdf.rs`.

## Transfer engine tempo (0.5.183)

- **Single files do not stop a run.** A failed file is reported and the run continues; the
  exit code is 1 when any file failed (Stand U49, `native/crates/cli/src/cli/engine_copy.rs`).
- **Numbering at a remote target is an error.** The engine reports it instead of renaming
  (Stand U49).
- **Windows access prompts are not asked by the engine.** A local source for which the
  access gate would ask for read rights stays on the legacy path (`access_prompt_possible`);
  the engine never asks in the terminal or in the MCP service (Stand U49).
- **Sensors fail quietly.** Each read error of a system sensor is `None`; Android does not read
  `/proc/stat` (assumption, Stand U50, `native/crates/transfer/src/transfer/os/shared/sensors.rs`).
- **The hints file holds only hashes.** `transfer-hints.json` keeps the SHA-256 of a random salt
  and the connection identity, never a host, account, path or name; it is `0600` in a `0700`
  folder (`native/crates/transfer/src/transfer/os/shared/hints.rs:1-12`).
- **Packages are not in the time accounts yet.** Packets do not book their time (Stand U50).
- **The memory budget never revokes.** A buffer held by an operation stays reserved when the
  budget shrinks (`native/crates/transfer/src/transfer/os/shared/memory.rs`).
- **`NO_BUFFERING` needs a known memory figure.** Without the available memory the flag is
  never set; with it, a file of at least a quarter of that memory is copied without the system
  cache (`native/crates/transfer/src/copy/os/shared/copy_flags.rs:25`, `:47-58`).
- **Windows compressed traffic stays off.** `REQUEST_COMPRESSED_TRAFFIC` is switched off
  (`native/crates/transfer/src/copy/os/shared/copy_flags.rs:19`, E13-S11).
- **Parallel ranges need a quiet, known drive.** They run only with permits the flow handed out,
  an empty queue and a drive known not to rotate; an unknown rotation (btrfs, network, `/sys`
  unreadable) never runs them in parallel (Stand U51, `native/crates/transfer/src/copy/os/linux_range.rs`).
- **Clipboard copies run in parallel.** Providing remote files for other programs loads folder
  files under the job id `CLIPBOARD_JOB` (`native/crates/transfer/src/transfer/os/shared/clipboard_parallel.rs:19`).
- **MD5 runs in its own thread per copy.** The sync hash starts one thread per copy from 1 MiB;
  creation errors stay inline (Stand U52, `StreamHasher`).
- **WebDAV sync uploads save one PROPFIND.** The stage time is not asked again after the stage
  has been checked (`native/crates/engine/src/webdav/core/extensions.rs`, Stand U52).
- **SMB compounds must not follow reparse points.** `read_file_compound*` follows them, so the
  engine sends its own requests; a data reparse point (dedup) is read through the single path
  (Stand U46).
- **FTP has no command pipelining.** STOR and RETR leave before the TCP connection of the data
  channel is set up (suppaftp); the next command waits for the reply to the previous one, as
  RFC 959 requires (`native/crates/storage/src/ftp/core/data_overlap_server.rs`).
- **Packet streams read with their own loop.** `read_exact` retries `Interrupted`; packet
  readers therefore use their own loop (Stand U46).
- **Parts are sparse files.** A part sets the file length first (`set_len`) and seeks to the
  written position on resume (`native/crates/transfer/src/transfer/os/shared/engine/download.rs:73`, `:84`).
- **SFTP encryption order.** AES-GCM comes first only when the CPU offers AES instructions
  through `ring`; otherwise ChaCha20 stays first (`native/crates/transfer/src/sftp/core/session.rs:341-342`).
- **SFTP range writes need a safe folder chain.** The folder chain from the stage to `/` must
  belong to the account or to root and be closed to group and others (or sticky and root);
  `is_regular()` of `russh-sftp` tests a single bit and takes links for regular files, so the
  engine checks the file type itself (Sicherheitsantwort S7, Stand U48).
- **FTP stage probe is skipped only for random names.** It is skipped only for names
  `.se-upload-<16 hex>` made by `getrandom`; the fallback value of `random_hex` starts with `w`,
  which is not a hex digit and so never looks random (`native/crates/transfer/src/transfer/os/shared/engine/util.rs:28-36`).
- **The Share host removes unfinished range stages** at the end of the connection, after 300 s
  without progress and at the next start; an agent range stage stays on the channel that opened it
  (Stand U53).
- **`SE_SHARE_QUIC_CC` and `SE_TEST_NO_LZ4` are measuring switches**, not settings
  (`native/crates/engine/src/share/core/keepalive.rs:105`).
- **SFTP open files per channel are capped at 64.** The window of a batch uses
  `min(open-handles, 64)`; an OPEN with a plain failure status counts as congestion, a specific
  status as a file error (Sicherheitsantwort E13-S13, `native/crates/transfer/src/sftp/core/batch_ops.rs:52`).
- **One TCP stream per SSH connection limits long, wide links.** Channels of one SSH connection
  share its TCP stream and kernel buffer, so more channels do not raise the rate there; only extra
  SSH connections do (Sicherheitsantwort E13-S15, Punkt 15; `native/crates/transfer/src/sftp/core/channel_pool.rs:20-24`).
- **Extra SSH connections need the stored origin.** They exist only through
  `SftpBackend::connect_with_origin` with a stored password or key; `SftpBackend::connect` assumes
  an interactive login and never opens one (`native/crates/transfer/src/sftp/core/backend.rs:38-41`,
  `link_rules.rs:41-55`, `native/crates/engine/src/connect/os/shared/connector.rs:91-107`).
- **The channel limit counts channels in setup.** A refusal learns the limit from the ready and the
  in-setup channels (`native/crates/transfer/src/sftp/core/channel_pool.rs:57-59`, `:168-170`, `:355`).
- **`queue/rotational` is not the truth on virtual disks.** Cloud VM disks and loop devices often
  report 1. A buffered copy does not gain from parallel ranges there (writeback sets the depth),
  so only the unbuffered path for very large files probes one thread against two, once per device
  pair, without `fdatasync` (direct requests are done at the device when they return;
  `native/crates/transfer/src/copy/os/linux_probe.rs`).
- **`statx` goes through its syscall number.** The `statx` symbol needs glibc 2.28; the release
  baseline is 2.17, so `STATX_DIOALIGN` is read via `libc::syscall` (`native/crates/transfer/src/copy/os/linux_direct.rs`).
  `O_DIRECT` through `/proc/self/fd` may be refused on Android (f2fs with fscrypt, restricted /proc):
  every refusal before the first byte falls back to the buffered path.
- **`Detail::Kinds` applies to FTP LIST rows only.** Publishing a stage lists names and kinds; LIST
  rows are then not refined with SIZE and MDTM; the refinement at `metadata.rs:242` is guarded by `!mlsx`, so MLST/MLSD rows never take it
  (`native/crates/storage/src/ftp/core/listing_detail.rs:13-21`, `native/crates/storage/src/ftp/core/metadata.rs:144-146`, `:242`,
  `native/crates/storage/src/ftp/core/staging.rs:96`).
- **Measurement statistics exist only in debug-assertion builds.** `SE_TEST_NO_SHARE_STATS` and
  `share-quic-stats.jsonl` work where debug assertions are on (development builds and the `speed`
  profile), never in release builds or unit tests (`native/crates/engine/src/share/core/transfer_meter.rs:23-27`,
  `native/crates/engine/src/share/core/quic_stats_hub.rs:103`).
- **A netem root rule on `lo` also shapes local IPC.** The test program's TCP hop to the Share
  daemon crosses the same rule; the speed stage keeps the daemon's ports out of it with a two-band
  `prio` root (`native/rdt_task/speed_net.py:41-44`, `:107-124`).
- **`net.core.rmem_max` caps the 7 MiB receive buffer request.** netwatch 0.19.3 (`native/Cargo.lock:4401-4402`)
  asks for `SOCKET_BUFFER_SIZE = 7 << 20` on its UDP socket (crate source on docs.rs, line number not
  determined). Linux limits `SO_RCVBUF` of unprivileged processes to `net.core.rmem_max` (socket(7);
  not verified in this repository). The reporter reads that ceiling (`native/crates/engine/src/share/core/quic_stats_proc.rs:150-168`).

### Tempo packages of 2026-10-28 (not built or run yet)

- **`se cp`/`se mv` take two paths.** A copy into an existing folder or with `--force`, the MCP
  keep-both copy and a move that is not one rename plan the whole tree and run on the engine
  (`native/crates/cli/src/cli/tree_engine.rs`, M16); resume and every remote combination stay on the spool
  path. A move interrupted by a crash on the engine path shows up in the GUI recovery catalog, not
  in the `se` resume list.
- **Local flows start wide unless the drive rotates.** Flash or unknown volumes start at twice the
  cores within 8–16 (Windows four times); a drive reported as rotating starts at 8, the robocopy
  `/MT` default, because virtual disks report rotation falsely and NCQ serves small files in parallel
  (2026-10-29; before: 2). Windows asks the volume for its seek penalty
  (`IOCTL_STORAGE_QUERY_PROPERTY`); a volume spanning several disks or a refused query counts as
  unknown and starts wide (`native/crates/transfer/src/transfer/os/windows.rs` `volume_is_rotational`, M7).
- **Copy workers keep normal priority.** They no longer lower it, so on a saturated CPU they
  compete with the GUI thread (M20); background sync does not run on the engine.
- **Completed jobs are pruned after 14 days.** Record first, then the `.files` folder, only while
  the job's lock is free; the `<id>.lock` file stays behind (`engine/job_store_catalog.rs`, M21).
- **A Windows copy is published without write-through.** A power loss right after the rename can
  lose it: a journaled job recovers through its stage record, an unjournaled one leaves a `.part`
  file (M9). Moves and replacements keep `MOVEFILE_WRITE_THROUGH`.
- **The crash log is never compacted.** It holds about two JSON records per file; the in-memory
  index costs about 60 bytes per file of a job (`engine/file_recovery_journal.rs`, KP1).
- **A staged folder reservation records "published" lazily.** After the rename the flag is written
  with the job's next alias save; after a crash the stored stage identity confirms the target
  (`engine/folder_reservation.rs` `publish`, M13). A direct reservation (no identity) still writes
  each step durably.
- **The FTP name cache works only with MLST and inside a job.** The engine holds each remote
  side's `vfs::transfer_scope` for the job's lifetime; the cache is active only once the FTP
  backend returns its `listing_scope()` there (open on 2026-10-28). Without MLST (vsftpd) one
  folder LIST per publish remains (`native/crates/storage/src/ftp/core/name_cache.rs`, G3-04b).
- **A single download still stats its source after reading.** The host's evidence on `ReadAt` is
  taken before the read, so it cannot replace the check that the file did not change while it was
  read (`engine/source.rs` `RemoteCheck::finish`).
- **The worker announces no `lz4-v1` on the loopback hop.** An older GUI talking to a new worker
  sends uncompressed (Z-P8, `daemon/os/shared/backend_ranges.rs`).
- **Windows copies small plain files without `CopyFile2` and holds the stage until it is
  published.** Up to 1 MiB, on a local volume, a source without named streams, extended
  attributes or security resource attributes is read through its open handle into a stage opened
  with DELETE access and without `FILE_SHARE_DELETE`; the stage is renamed through that handle
  (`NtSetInformationFile` `FileRenameInformation`, never replacing). Anything else, and every
  failure of the handle copy, goes through `CopyFile2` as before (`copy/os/windows_fast*.rs`,
  `windows_held_rename.rs`). While a published file is still held (until its receipt), another
  process cannot delete or rename it. Local flows on Windows start at four per core.
- **russh-sftp 2.3 can name only 128 open handles per SFTP stream.** It decodes handles as lossy
  UTF-8, and OpenSSH names slot 128 and up with a byte >= 0x80; such a handle comes back damaged
  and every request on it fails. Each stream therefore holds at most min(`limits@openssh.com`, 128)
  handles; an OPEN waits for a CLOSE (`sftp/core/handle_budget.rs`).
- **smb2 0.26 can refuse a request with `CreditStarvation { waited: 0 }` without sending it.** It
  reserves credits before it marks a request outstanding; a second request in that gap fails at
  once. That is overload and sent again, never a lost connection (`smb/core/credit_retry.rs`).
- **The Share host forgets a packet's outcome once the client confirms it.** The client finishes
  its side and drops its stream (QUIC stop code 0); either counts as confirmation. At the per-device
  limit a new packet replaces that device's oldest finished record (`share/core/batch_status.rs`).

## Sync compare: walks next to the data (source state 2026-10-31, not built, not released)

- **Contract (`vfs/core/extension_types.rs`).** `HashWalkRequest.meta` asks for
  `HashWalkEntry.meta = Some(HashWalkMeta { hidden, system, btime_ms,
  is_symlink, special })` on every entry; links and special files then come as
  entries (`is_dir = false`, size and time of the entry itself, never left out
  by `min_bytes`) instead of omissions, and a folder carries the size its
  listing reports (agent: `metadata.len()`, Share: the listing's size). Without
  `meta` folders stay size 0. Unreadable, vanished and unrepresentable entries
  stay omissions. Every folder is sent before the entries below it. With
  `meta` the items of one folder P (its entries and omissions, and the
  omission of P itself) also form one unbroken run after P's entry, across
  several `HashPart`s/batches if needed, with no item of another folder in
  between (review W8/G2). Senders keep the produced order on the wire: a
  part/batch never holds an entry after an omission (clients forward a part's
  entries before its omissions); a parallel walker that sends a folder in
  several parts holds the walk's run lock until that folder's last part
  (`walk_hashed.rs` `Out`, `host_hash_walk.rs` `Batch`); the Share host's
  serial walk of exported connections and of dynamic containers lists a
  folder whole before its subfolders; the background service re-packs a
  relayed walk under the same rule (`daemon/os/shared/backend_hash.rs` `Items`).
  A side without the capability answers `Ok(false)` before sending anything:
  Share capability `hash_walk_meta_v1` (`FsHashWalk.meta`, `FsHashEntry.meta`),
  agent label `walk-meta-v1` (`Frame::WalkHashed3` tag 79 answered by
  `Frame::HashPart` tag 80, charged by credit). Older peers and clients keep
  `hash_walk_v1` / `WalkHashed2` unchanged; `PROTO_VERSION` stays 12 (labels
  negotiate, the agent cache key is the bundle hash).
- **Walks on the storing side run in parallel without level barriers**
  (`agent_proto/os/shared/ordered_walk.rs`, used by the agent's
  `walk_hashed.rs` and the Share host's `host_hash_walk_local.rs`). Threads:
  `std::thread::available_parallelism()` when the walk starts. A thread hands
  folders to an idle one only after it sent what it produced, which keeps
  folders ahead of their content. After one thread's error every thread stops
  after the folder it is reading (test
  `abgleich_task_ordered_walk_stops_every_thread_after_an_error`). Without a
  requested algorithm the Share host opens no file: size and time come from
  the handle-bound listing, as in the folder-by-folder walk (a file without
  read permission is an entry, as there). A subfolder is sent as an entry
  before it is opened; one that cannot be opened or is refused
  (`ensure_local_share_handle_allowed`) follows as an omission of the same
  path, as the folder walk shows the row and then the failure (review W6).
- **Pseudo filesystems on SSH agents** (`agent_proto::is_pseudo_dir`: `/proc`,
  `/sys`, `/dev`, `/run` and below): the agent walk sends their row, as the
  folder's listing shows it, followed by an `Unreadable` omission of the same
  path ("Pseudo-Dateisystem: Inhalt wird nicht durchlaufen"); their content is
  never walked (review G17). Remaining difference to the folder walk
  (`ListDir`): that one lists their content (kernel and device entries). The
  recursive view therefore shows the folder with a failure note and no
  children, and a sync side keeps such a folder as an omitted subtree (never
  read as deleted) instead of comparing its pseudo files.
- **Hidden on SSH agents:** listings and walks mark names with a leading dot as
  hidden, as SFTP does (`agent/core/metadata.rs`, `dot_hidden`).
- **Hidden through the background service (review G5):** the service
  announces `list-meta-v1`; the client's tolerant listing
  (`list_dir_tolerant`, used by the sync walk over listings) then asks
  `Frame::ListMeta` (tag 82, answered by `HashPart`s with the entry name as
  `rel` and every attribute, then `End`) and gets `hidden`, `system` and the
  creation time as the served backend lists them. Older services keep
  `ListTolerant` without those flags. `list_dir` and `stat` (Explorer lists)
  go through `Frame::ListDirMeta` (tag 87) and `Frame::StatMeta` (tag 88),
  label `meta-list-v1`, answered by `HashPart`s with every attribute, then
  `End` (`agent/core/meta_list.rs`, service `backend_hash.rs`); the SSH agent
  of this build answers them too, plus `ListMeta`, with dot names hidden and
  creation times from `metadata.created()` (`agent_proto/os/shared/meta_list.rs`).
  Older servers keep `ListDir`/`Stat` (no `hidden` on the service, no
  creation time on the agent). These replies stream (`ext_stream::stream`),
  not through the single-reply metadata call with its 20 s timeout.
- **Background service:** `WalkHashed3` relays only the served backend's own
  walk (a Share host); without one it answers unsupported, so the client lists
  folders itself in parallel. `WalkHashed2` keeps the service's own sequential
  walk for older clients.
- **Sync snapshot (`bisync/os/shared/snapshot_agent.rs`,
  `snapshot_host_stream.rs`, `snapshot_host_walk.rs`).** A remote side with a
  walk next to the data uses it also with `cross_mounts = false` (the folder
  walk never tested mount boundaries on remote sides, `snapshot_policy.rs`).
  It is always asked with `meta` first (also with `include_hidden = true`):
  then each folder is checked by the same `scan_listing` as the folder walk as
  soon as its run ends (the next folder's item arrives), so the side's
  progress, `ctx.listed` and the early copies advance during the walk, only
  the folder in progress is held, and items below folders `scan_listing` does
  not enter (filters, hidden, own and system folders) or below failed folders
  are dropped without counting against `walk_entries` (review W8, G2). A folder
  that could not be opened is checked as soon as its failure is known; an
  empty folder at the next run mark of a keyed walk, otherwise when the walk
  ends; an item outside its folder's run fails the side. A side with folder
  keys is asked with keys first (`snapshot_keyed.rs`, below). A side without `meta` is asked
  without it only where hidden entries count anyway (`include_hidden = true`);
  its items are regrouped and checked after the walk, as before. Child paths
  are joined locally, so tree, folders, filtered files, omissions and
  duplicates follow the folder walk's rules. `NativeOnly` hashing and
  duplicate-name providers keep the folder walk; the `sync-links-v1` legacy
  walk is used only across mounts with hidden entries. Known edge differences
  to the folder walk: host errors other than "not found" become `Unreadable`
  omissions instead of failing the run; an omission for the root itself fails
  the run. A folder the Share host cannot open is now in `dirs` with its
  omission, as in the folder walk.
- **Folder walk:** `sync_child_path` (one request per entry on Share hosts with
  `literal_children_v1`) is asked only for entries the filters keep; excluded
  entries use the literal join for their protection checks.
- **Packets keep source times** (`vfs::BatchPut::mtime_ms`, `vfs::batch_put_times`): Share
  `batch_put_mtime_v1` (`FsBatchPut.mtime_ms`, set on the stage before publishing), agent label
  `batch-mtime-v1` (a `BatchPut` with times travels as tag 81; tag 35 stays for batches without
  times), the worker announces the label only for a peer that sets times. Older peers are never
  sent a time. Details: `docs/TRANSFER_ENGINE.md`, Dateiregel, Grenzen.
- **Single stages keep source times without a request of their own (review W5):** a stage that
  is no replacement goes through `open_write_copy_stage_timed` also on Share hosts and SSH
  agents (`publish_time::at_upload`). Share `stage_mtime_v1`: `WriteNew.mtime_ms`, set by the
  host at the commit before it reads the stage's `evidence_v1` report
  (`share/core/server_transfer.rs` `stage_time`). Agent `stage-mtime-v1` (agent only, not the
  background service): `Frame::WriteNewTimed` (tag 83) sets the time on the open stage and the
  commit answers `Frame::StageWritten` (tag 84: size, time, file identity read through the open
  handle), kept as the stage's evidence (`agent/core/stage_time.rs`). The evidence shows the
  time, so `publish_time::carry` sends no `FinishStage` and the evidence stays the stage's
  receipt (no `Stat`/`FileIdentity` for the recovery record). Older hosts and agents, the
  service, replacements (made durable by `FinishStage` anyway) and ranged stages keep
  `FinishStage`.
- **Local sync walk:** `snapshot_policy::LocalFacts` is built once per local
  side: own app folders (no environment read per entry), volume root, mount
  boundaries (`vfs::LocalMountBoundaries`: canonical root once, mount table read
  again only after `/proc/self/mountinfo` reports a change by `POLLPRI`, so a
  folder mounted during the walk is still found; a reported change is never
  answered from the old table, because `reload` consumes pending reports and
  clears the mark under the write lock before it reads the table; a device
  change at the entry would miss bind mounts, which stay on their parent's
  device) and the nested-mount memory
  (`snapshot_mounts::NestedMounts`: loaded once, no `stat` and no process-wide
  lock per folder). Other apps' private folders
  (`apptrash::hidden_app_folders_in`) are asked once per listed folder
  (`snapshot_policy::AppParents`), not per entry. Quick mirror and other
  callers of `protected` keep the former per-call path.

- **Folder keys (E10, `agent_proto/core/folder_key.rs`).** A key is the
  SHA-256 over a canonical form of exactly what `snapshot_host_stream` takes
  from a folder's items (exact name, kind, for files size, time in ms and
  digest, hidden, omissions with reason code, the folder's own failure) plus
  the keys of its walked subfolders (folder entries without an omission of
  the same name). Folder size/time, creation time, the system flag and
  omission texts are not in it; the client therefore reduces sent items to
  the same fields (`Part::item`) before the check, so a sent and a replayed
  folder reach the snapshot identically. Do not add a field to that check
  without adding it to the key (and bumping `se-folder-run-v1`).
- **Keyed walk on the wire.** Agent `walk-keys-v1`: `WalkKeyed` (85, known =
  concatenated 16-byte key prefixes, at most 262 144) answered by
  `FolderRun` (89) before every run, `HashPart`s, `FolderKey` (86, `same` =
  subtree not sent) and `End`. Share `hash_walk_keys_v1`: `FsHashWalk.keys`
  (needs `meta`), `known` as base64 (at most 10 240 prefixes so the request
  stays below the 256 KiB control frame), messages `Run`, `Batch`, `Key`,
  `Done` (totals count what was sent). The service relays it only to a backend
  with its own keyed walk and answers unsupported otherwise. A run is always
  sent whole after its mark; a key follows when everything below it was sent.
  Emission happens under the key tree's lock, so a key never overtakes a run
  of its subtree. The GUI's IPC path to the service forwards keyed walks and
  `content_md5` to the worker (`ipc_backend_extensions.rs`). Runs held back for a possible `same` stay below 32 MiB; the
  oldest held chain is sent beyond that (less saving, same result).
- **Stored folder keys are content-addressed** (`folder-keys/<side>.sefk`,
  `bisync/os/shared/folder_key_file.rs`): a record is valid for every folder
  with its key, so nothing goes stale and a moved folder is found again. Each
  record is checked against its key when the file is read. The file is
  replaced only after a complete keyed walk whose sent folders all match the
  keys the host named; otherwise it is left as it was. Both sides' files are
  offered as known, so a side equal to what the other side stored (after a
  copy) sends nothing either.
- **Pair key phases (`snapshot_pair_keys.rs`, `snapshot_pair_side.rs`)** run
  when a remote side taking part has no stored keys yet: phase 1 keys only on
  both sides at once (agent `WalkKeyed` option byte 1, Share
  `FsHashWalk.keys_only`); the plan names per remote side the folders no
  stored, local or other-side record covers, each distinct key once, on the
  side with fewer so far; phase 2 only those runs (agent `ListRuns` tag 90,
  Share `FsHashWalk.folders`, at most 160 KiB of paths per Share request and
  8 MiB per agent frame), again at once. A side replays only when its whole
  tree is held; otherwise (a folder changed between the phases, a failed
  fetch) it takes the walk with known keys. Waits watch the pair's stop flag;
  a side that does not take part is declined up front, and every side's walk
  declines what it did not submit when it ends. A local side reads keys and
  runs with the agent's walk in this process (`agent_proto::local_keyed`)
  beside its own walk. Its `hidden` follows the platform (2026-10-31,
  `walk_keyed::local_hidden`): on Windows the file attribute
  `FILE_ATTRIBUTE_HIDDEN`, as the Share host lists it there (`vfs::local_attrs`),
  and a dot name is an ordinary name; elsewhere a leading dot, as the agent and
  SFTP list it. The flag is chosen only for a walk that collects in this
  process (`Walk::local`); the agent's own walk on a Windows host keeps dot
  names, so against a Windows se-agent only the folders holding such files
  differ in key (more descent, never another result). The change moves the
  keys of Windows folders with hidden or dot files once: stored key files
  are content-addressed and simply do not match them.
- **W8 with run marks:** an empty folder is checked when the next run mark
  arrives; a folder that could not be opened when its parent's run ends (or
  when its own failure arrives), not when the walk ends.
- **The job filter next to the data depends on globset's regex text**
  (`agent_proto/core/walk_pattern.rs`, `walk_filter.rs`; agent/service
  `walk-filter-v1`, Share `hash_walk_filter_v1`). The client sends each ignore
  pattern as the regular expression globset 0.4.18 forms (`Glob::regex`), and
  the side with the files reads only the constructs globset writes, with the
  byte semantics of `regex-automata` 0.4 / `regex-syntax` 0.8 (`.` any byte,
  ASCII-only `(?i)`, fold before negate). An upgrade of `globset`,
  `regex-syntax` or `regex-automata` can change that text or that meaning:
  run `syncjobs/core/abgleich_task_host_ignore_tests.rs` (verdicts against
  globset in both case rules); a changed meaning needs a new label, never a
  changed `walk-filter-v1`. A pattern the reader refuses is only applied by
  the client, so a refusal costs speed, never a result. A filtered walk still
  sends every entry it leaves out (files without digest, folders without
  content): the planner needs filtered files (`SideSnapshot::filtered`,
  `plan_filter.rs`, folder protection in `plan_dirs.rs`), so dropping them
  would turn them into deletions.
- **Digest cache next to the data (E9, `agent_proto/os/shared/hash_cache.rs`).**
  Key: device and inode plus size, modification and status-change time in
  ns, per algorithm. Racy rule (Git `racy-git`): a stored digest counts only
  when both times lie more than 2 s before the moment it was taken, so a file
  written within that slack is hashed again. Only file systems with durable
  file IDs have a stamp: Linux `statfs` types FAT (`msdos`, `vfat`), exFAT,
  FUSE, SMB/CIFS, 9p, vboxsf, ISO 9660 and UDF do not (the Linux FAT driver
  invents inode numbers when it reads a directory, so after a remount another
  file can carry a stored number; `os/linux_os/file_ids.rs`); Windows only
  local NTFS and ReFS (`GetVolumeInformationByHandleW`, and the volume of the
  handle must not be a network volume: `NtQueryVolumeInformationFile` with
  `FileFsDeviceInformation`, `FILE_REMOTE_DEVICE` 0x10 or `FILE_WEBDAV_FS`
  0x2000 in `Characteristics`; Samba names its exports "NTFS" by default, so
  the name over SMB proves nothing; `os/windows/file_ids.rs`), whose stamp
  comes from `GetFileInformationByHandleEx` (`FileIdInfo`: volume serial and
  128-bit file ID, `FileBasicInfo`: `LastWriteTime`, `ChangeTime`).
  `ChangeTime` moves with every write, rename and attribute change, but
  `FILE_BASIC_INFO` is also the input of `SetFileInformationByHandle`, so a
  program with `FILE_WRITE_ATTRIBUTES` can set it back (assumption: NTFS keeps
  the value given); the stamp shows every ordinary change, not a deliberate
  reset. `path_stamp` has none for a link or a non-regular file. The folder is
  `support_dirs::app_data_dir()` (the unconfigured default too); the
  standalone `se-agent` supplies its own `support_dirs`
  (`se-agent/src/support_dirs.rs`: `$XDG_CACHE_HOME/se-agent` or
  `~/.cache/se-agent`); tests never write it unless a test configures a
  folder. The folder that holds the cache file is a protected omission of the
  agent's own walks (`walk_kept_out.rs`, `hash_cache::is_cache_folder`: a row
  plus an omission with `omission::UNREADABLE`, content not walked), because
  the file changes at the end of every walk and its absence on the other side
  must never read as a deletion (the home folder of a server synced over SSH
  with hidden files contains `~/.cache/se-agent`). A `--serve-root` agent
  (Landlock) whose cache folder lies outside the root keeps its digests in
  memory only (`main.rs` calls `hash_cache::configure(None)` after the
  confinement); any process that is refused twice in a row with
  `PermissionDenied` stops writing and encoding for good
  (`CONFIRMED_DENIALS`; a `clear` that wrote the folder ends the stop). The checksum compare mode reads fresh on a local side
  (`digest_fresh`) and stores what it read; a remote host answers from its
  cache while the stamp is unchanged (what no write keeps; silent bit rot
  without a status change is not seen there until `se doctor
  --clear-hash-cache`). Memory: at most `MAX_RESIDENT` (`MAX_ENTRIES` 500 000
  plus `TRIM_SLACK`, one sixteenth) digests at any moment, also in the middle
  of a walk that writes only at its end; above that the least recently used
  (`used` moves on every hit and store) leave, down to `MAX_ENTRIES`; the
  slack spreads the pass over the entries (a trim) over 31 250 additions. File
  (format `SEHC\x03`): header with the generation, then blocks (tag, record
  count, payload length, FNV-1a checksum; at most 4096 records per block). A
  write appends the digests added since the last write as new blocks under the
  file lock (`file::append_if_generation`: the generation on disk must still
  be the one the process loaded, whatever follows the last whole block is cut
  off first); the whole file is rewritten from memory (atomic replace) only
  for the first write, after a damaged block, and when appending would take
  it above `MAX_BLOCKS` or `MAX_RESIDENT` records. A reader takes whole blocks
  with a fitting checksum and stops at the first one that is not, so a write
  that broke off leaves no half state; hits change the order of use in memory
  only. A record is 130 bytes (MD5) or 162 bytes (SHA-256) in the file. Writes
  are collected and written together, built under the cache's lock and written
  outside it (`flush` at most every 30 s, `flush_now` at the end of a walk,
  connection or sync). One file read per run: the key phase and the snapshot of a local
  side are one walk (`bisync::snapshot_local_keys`). The summary of the clear names the account ("Prüfsummen-Cache dieses
  Kontos", "Hintergrunddienst dieses Kontos"): a worker under another account
  keeps its own digests in its own app data folder and is neither reached nor
  claimed.
- **`se-agent` and `KeyTally`:** the standalone agent has no serde and no
  `apptrash`; `KeyTally` and `name_is_unusual` live in
  `agent_proto/core/key_tally.rs` (std only, trash name as a constant that
  `vfs/core/key_tally.rs` asserts equal to `apptrash::TRASH_DIR_NAME`), and
  the app adds the Share wire's serde form through a private mirror there.
- **Daylight saving in the sync comparison:** `TimeRules::across` applies the
  one-hour rule when either side is FAT (`MtimePrecision::local_time_shifts`),
  whatever the other side's precision (before: only when the coarser common
  precision was FAT's), through `transfer::time_window::dst_shift_equal`.
  exFAT stays without it (its times carry a UTC offset, exFAT spec 7.4.10).
- **SSH agent digests:** an agent that cannot answer `FILE_DIGEST` hands
  `content_digest` (and `content_md5`) to its SSH connection, whose server
  hashes through an exec request; the service answers only for its backend.

## Optical media guard on local Windows paths (source state 2026-11-01, not built, not released)

- **Every local status, listing and guarded read probes its path.** The local
  backend guards `stat` and `list_tolerant` (`vfs/os/shared/local.rs` with
  `local_optical.rs`), a regular read goes through `source_media::guard_reader`.
  A sync walk of a local side therefore probes each folder twice (its status in
  `snapshot_walk.rs` `list_plain_directory`, then its listing) and, in the
  checksum mode, each file five times (status before and after the read in
  `snapshot_dir.rs` `content_hash` and in `snapshot_hash.rs` `md5_hex_file`, and
  the read itself). Linux probes are cheap (`lstat`, device kept in
  `probe_cache`).
- **A full Windows probe costs about 0.38 ms** (`GetVolumePathNameW`, drive type;
  measure job of suite run 41253633650, windows-2025, warm, 4 CPUs: `se ls -R` of
  100 000 files in 10 000 folders 46.2 s while the scanner probed every folder and
  entry, 0.46 s without). 40 400 probes of a local-to-local `se sync compare` of
  that tree explain about 15 s of its 17.7 s (Linux: 0.80 s); 208 000 probes of
  the checksum mode on 20 000 files per side about 79 s of its 96.3 s (Linux:
  0.70 s). This share is computed from those runs, not measured by itself.
- **A path that is no reparse point takes the answer of the folder above it**
  (`source_media/os/windows_plain.rs`): a volume mounted in a folder makes that
  folder a reparse point and a drive root has no folder above it, so such a path
  lies on its parent's volume. Only "not optical" is taken, only from an answer
  at most `probe_cache::FRESH` (2 s) old, and it is passed on with that answer's
  time, so it lapses with it (as the folder answers kept for files since M6).
  Optical answers, reparse points (junctions, links, mount points, cloud
  placeholders), unreadable attributes and paths below no drive letter
  (`\\?\Volume{…}`, `\\?\GLOBALROOT\…`) are resolved in full every time.
  Cost per path now: at most one `GetFileAttributesW` and the cache lock. Tests:
  `abgleich_task_sync_walk_resolves_the_volume_once_not_per_folder_and_file`
  (full probes of one walk: before at least 92, or 492 in the checksum mode,
  now at most 8 even when the kept answers lapse during the walk; the same
  tree) and the other `abgleich_task_` tests of `windows_plain_tests.rs` and
  `probe_cache.rs`. Not measured on Windows yet: the next measure job of the
  suite decides the remaining time.

## Share / local network

- **The relay is the start bridge (D1, 2026-10-28).** While LAN and direct paths are still being
  set up, payload may already use a validated relay path (route state `relay_start`, transfer hint
  "über Relay, Direktweg wird aufgebaut") and moves in place to the first admitted LAN/direct path;
  after that the relay carries payload again only as the marked fallback (`relay_fallback`). An
  open during the start phase reports "Verbunden (Relay)" (`PeerBackend::transport_status`). On
  the wire the start phase travels as `relay_fallback` with `relay_start: true`, so a 0.5.188 GUI
  still parses it; from 0.5.189 an unknown phase reads as no route (`ipc_protocol_login.rs`
  `tolerant_route`). A TCP tunnel without a fixed end carries `expires_at` = `i64::MAX`. Code: `native/crates/engine/src/share/core/route_start.rs`.
- Google Drive allows several same-name siblings. `GDriveBackend::list_dir`
  keeps the canonical copy (newest `modifiedTime`, then smaller id) under the
  plain name and renders every further sibling as `Name [drive-id <8-char id
  prefix>]`; `find_child`, cached-id validation, `stat` and rename resolve the
  marker (literal same-named objects win over the marker reading). Do not
  reintroduce a raw duplicate listing: every path-based walker rejects it.
- Removing a Direct contact without a durable denial is not a removal: the
  peer still holds our Direct code, so its reciprocal repair (`apply_reciprocal_direct_peer`)
  or an auto-accepted access request re-creates the contact within seconds.
  `removed_direct_peers` (schema 8) is that denial; only `PairingOrigin::UserPairing`
  may clear it. Keep every new pairing path honest about its origin.
- The worker snapshot replaces the GUI's profile copy on every poll. While a
  reciprocal repair is in flight the worker still reloads the persisted
  profile (without reconfiguring the service) so a removed peer does not
  resurface from a stale in-memory snapshot.
- LAN presence announces a hashed id, never the Iroh key, and matching a
  sighting to a contact is routing evidence only; the session proof and TLS
  node pin remain the authorization. Link-local IPv6 candidates carry the local
  scope (`[fe80::1%3]:port`) and go through `net::parse_candidate`, because
  `SocketAddr::from_str` rejects the `%scope` form.
- Iroh 1.3 (since 0.5.181) resolves relay host names with its own DNS client
  (`n0-dns-resolver`), not with the operating system's resolver, which the
  signaling connection uses. A device whose Iroh lookups fail reaches the
  signaling server, publishes no relay, and is unreachable from outside its
  network. `share/os/shared/relay_dns.rs` therefore installs a resolver that
  asks the operating system first and keeps Iroh's for TXT and as a race. The
  worker logs `Relay nicht erreichbar (…)` after 20 s without a home relay.
- App, drives and `se` open a peer through the worker, which tries for up to
  45 s. Their IPC wait must outlast that (`ipc_open_client.rs`, 75 s): a
  shorter socket timeout reported its own text (Windows: „…Gegenstelle … nicht
  richtig reagiert…“, os error 10060) instead of the worker's cause.
- Uplink sharing is deliberately opt-in and conservative: a spoofed
  announcement could only trigger ICS/NetworkManager sharing on a link that
  the helper itself verifies as router-less, and never on a routed network.
  Every platform facility (ICS installed, `SharedAccess` startable, task
  registered, NetworkManager owning its bus name, `dnsmasq` present, polkit)
  is probed and reported as `nicht verfuegbar: <Grund>`; never assume it. A
  missing `dnsmasq` is the exception: the one-time setup installs it (polkit),
  and after a declined or failed install the probe reports a repair instead of
  asking again on its own.
- A last reply before closing (a refusal, a denial, an info-only answer) must
  wait until the peer acknowledged it: closing the connection discards stream
  bytes still in flight, and a lost packet waits for its retransmission, so a
  fixed close grace of 1–2 s lost the TCP refusal under load (Windows suite,
  `exec_task_g6_target_refuses_unlisted_names_alike_before_resolving` saw
  „connection lost“). Bytes the peer's QUIC stack acknowledged stay readable
  after the close (noq `RecvStream::poll_read` reads buffered data first).
  `share/core/reply_linger.rs` `finish_and_linger` finishes the stream, waits
  for `SendStream::stopped` (at most 10 s) and then for the peer's close.

## Connections per purpose (source state 2026-11-14, not built, not released)

Plan `docs/plaene/2026-11-14-verbindungen-je-zweck/plan.md`; architecture summary in
`docs/ARCHITEKTUR.md`, section „Verbindungen je Zweck“. Every statement below comes from reading the
source and the vendored crates; no run has confirmed it yet (measurements M1 to M9 and the tests
wait for the remote suite).

- **`accept_with` replaces the endpoint's server configuration, so `node.rs` no longer decides which
  ALPNs are accepted.** Every incoming connection is accepted with `Incoming::accept_with` and a
  configuration of its own (`share/core/node_accept.rs`); the accepted protocols are
  `transport_purpose::accepted_alpns()` (same list and order as the builder in `node.rs`). A new ALPN
  must be added to `accepted_alpns()` and to `TransportPurpose::for_alpn`, or the endpoint refuses it
  although the builder lists it. The purpose of an incoming connection is bound late: the profile of
  the send batches comes from the ALPN of the first Initial packet when it is readable, the congestion
  controller reads its purpose from a slot (`PurposeSlot`) that the accept path sets right after the
  handshake (`connection.alpn()`). Until then the controller behaves like plain Cubic.
- **Send batches above 10 segments must stay below the relay's 64 KiB frame, header included.** The
  relay checks the encoded frame (1 byte type, 32 bytes endpoint id, 1 byte ECN, 2 bytes segment size,
  then the datagrams: `vendor/iroh-relay-1.0.0/src/protos/relay.rs`). The vendored noq-proto therefore
  caps a configured value at `(64 KiB − 36) / largest possible segment` and never below the old 10
  (`vendor/noq-proto-1.3.0/src/config/transport.rs`, `RELAY_FRAME_OVERHEAD`). With 40 segments and a
  1452-byte limit the cap does nothing; with a limit of 1456 bytes it gives 44. An incoming connection
  gets the large batches (40/80) only if its ALPN is readable in the first Initial packet; a ClientHello
  with a post-quantum key share often spans two packets, and then that direction runs with 10/20
  (`transport_purpose.rs`, `for_incoming`). M1 measures only the dialing side.
- **noq and iroh test targets do not build in the workspace.** `native/Cargo.lock` does not resolve
  the dev-dependencies of the `[patch]` path crates (the entries `noq` and `noq-proto` list no `rcgen`,
  `assert_matches` or `proptest`; `test-strategy` and `directories-next` are missing completely;
  static finding, no run), so `cargo test -p noq-proto` cannot run. The tests inside the vendor crates
  (`smart_explorer_transmit_batch_tests`) are rebase evidence only; the workspace checks the same
  oracles through the public API in `engine/src/share/core/verbindungen_vendor_task_tests.rs`.
- **LEDBAT needs the flight size from before the acknowledgement.** RFC 6817 §2.4.2 caps the window at
  `flightsize + 1 MSS`, with `flightsize` = data outstanding before the ACK arrived. noq's
  `Controller::on_end_acks` reports the bytes still in flight after it, so `yield_controller.rs` adds
  the bytes acknowledged since the last report back. Without that a full window shrinks by
  `(k − 1)` MSS at every acknowledgement of `k` packets and never grows again: a transfer would stay at
  2 MSS per round trip for as long as an interactive session runs.
- **While the yielding window is in force, the inner Cubic must not grow.** noq reports the connection
  as window-limited, and Cubic would keep growing a window it never uses; when the interactive session
  ends, that window would be sent as one burst. The yielding controller passes the acknowledgements to
  the inner controller as application-limited and sends no `on_cwnd_limited` while its own window is
  smaller. Decrease above the target is multiplicative once per round trip (LEDBAT++ §4.2); RFC 6817's
  additive decrease would need thousands of round trips to drain a Cubic window of a fast link. The delay
  samples are round-trip times (`now − sent`), not one-way delays: queueing on the return path counts too.
- **A presence guard belongs to the future that covers every exit.** `InteractiveGuard` counts down in
  `Drop`, so it is held by the task or future that ends with the session (exec host: `serve_job`; exec
  client: the `retainer` of the client task; screen host: the pipeline actor; screen viewer: the writer
  task; TCP: `both` of the pump), not by a helper that returns earlier. Screen sessions follow
  `SET_MODE` (a preview raised to a full view counts from then on). `probe` sessions and the metadata
  channel never count. All TCP tunnels count, so an RDP or remote-access tunnel makes every file
  transfer of the process yield (by design; measurement M2).
- **The route monitor sleeps while nobody asks.** Its actor wakes on transport path changes and when a
  session waits for a route (`wait_application_route`). The old TCP pump woke it with every operation;
  the new pump asks once per second (`OBSERVE_EVERY`) per copy direction, otherwise a running tunnel
  would deliver no route samples and the order of validated paths would go stale. The idle limit (120
  seconds) counts active time only: a route pause stops the clock. Do not add a timer or a subscription
  per read or write.
- **Pointer overlay: three things are easy to lose.** (1) `SET_MODE` with a source starts a new host
  process; the new process blends the pointer into the picture again, so the session re-sends the
  viewer's wish to the new source (`CursorLink::wanted`) and sends a position „nothing to draw“ first, or
  the viewer shows a frozen pointer next to the one in the picture. (2) Windows creates the capture
  session only with the first picture; a wish that arrives earlier must be kept by the host process and
  applied when the capture can separate the pointer (`WorkerCursor::wanted`), not answered with `false`.
  (3) Switching `IsCursorCaptureEnabled` on a still screen produces no new picture [assumption, no run];
  `WgcCapture` therefore restarts its capture session if no picture came 150 ms after the switch.
  Windows before 10 version 2004 has no such switch (`IGraphicsCaptureSession2`): the pointer stays in the
  picture and the overlay is not offered.
- **Pointer shape ids restart at 1 in every host process.** The desktop viewer keeps its texture per
  shape, not per id (`Arc::ptr_eq` in `gui/src/app/core/screen_cursor.rs`); after a source change a
  texture kept by id shows the old shape. Pointer points that invert the background (the text cursor)
  come out solid white from a comparison on black and on white and vanish on a white document;
  `screen/core/cursor_mask.rs` turns them black and their transparent neighbours white.
- **The host process and the daemon must come from one installation.** The host process of a screen
  session is the desktop program next to `se` (`host_worker_client.rs`, `desktop_program`). An older host
  process does not know `CaptureRequest::CursorOverlay`; reading it fails, and the session ends with
  `capture_failed` (derived from the source, not run). Updating only one of the two programs is
  therefore not safe.
- **A Wayland host still shows two pointers while the viewer steers.** The portal embeds the pointer
  (`CursorMode::Embedded`, `screen/os/linux_os/portal_source_binding.rs`), and there is no PipeWire
  metadata reader yet, so the host sends no overlay. The same is true for Graphics Capture before
  Windows 10 version 2004 and for every host of v0.5.196 or older. The fix is in `bildkette.md`
  (B-16, package BK8a).
- **`se screen bench` against a device cannot split the host stations.** The viewer sees the capture time
  stamp of each frame and its own clock only, so the report carries `decode` and `capture_to_arrival`
  (capture, encode, send and network together, corrected by the `PING`/`PONG` clock offset). `capture`,
  `encode`, `send` and `network` need a new field on the wire; `--local` fills `capture`, `encode` and
  `decode`, and the measurement test M6 (`paar`) fills all five. `stages_ms` is left out of the JSON
  while it is empty.
- **The signaling port of `se-share-server` became the home relay through QAD (v0.5.196, connection
  drops).** QAD answers for the host, not for one relay URL. A server address without a path gives two
  candidates on one host (the next port, the origin), and with QAD on both the signaling port measured
  the same latency, won the home relay choice and was published as the relay address. Candidates of one
  host now start without QAD (`endpoint_routes.rs`, `deferred_qad`); only the HTTPS probe `GET /ping` with a
  2xx answer measures them, and the one that becomes the connected home relay then gets QAD
  (`grant_qad_to_home_relay`). A peer of v0.5.196 without this fix still publishes the signaling port
  from time to time; `session::endpoint_addr` adds our own relay aliases to every dial, so with the fix
  the real relay is always among the candidates. An origin behind a reverse proxy that answers `/ping`
  with 2xx without being a relay is measured like a relay (`docs/SHARE_SERVER.md`).
- **Measurement tests run in the suite only.** `verbindungen_messung_task_*` are `#[ignore]` tests that
  print one line per case; they fail only when they cannot measure (60 s limit per case, no data in the
  window, no picture). M1 and M9 pick the size of a counted run from the warm-up rate
  (`counted_bytes`, 1 GiB or the largest multiple of 64 MiB that lets three runs fit in 42 s) and print
  it as `gezaehlt_mib`; a runner slower than about 55 MiB/s would otherwise end without a line. The
  `Mobile profile handshake on lo` group needs the `sch_netem` module, which hosted runners carry in
  `linux-modules-extra-<release>`: its first command loads it or installs the package
  (`NETEM_MODULE` in `native/test-crates-task.py`). The M2 picture stream (60 frames/s of 16 666 bytes)
  and the M3 list request (9 bytes out, 4096 back) stand in for the real ones.

## Windows shell integration

- **You cannot replace other apps' Open/Save dialogs system-wide.** No registered
  default file picker exists; the dialogs are created in-process per app. Only
  DLL injection could do it (unsupported, breaks on UWP/sandboxed, AV-flagged).
  Directory Opus refuses to. Out of scope, permanently.
- **Registry default-file-manager override does NOT redirect folder double-clicks
  on Win11.** Writing `HKCU\Software\Classes\Directory\shell\open\command` (with
  no DelegateExecute/ddeexec) was supposed to shadow the Folder-class handler.
  **Live test disproved it**: with the exact keys written by hand, ShellExecute
  "open" on a folder still launched Explorer. Win11 routes folder activation
  through the Folder class's `DelegateExecute` COM handler, which wins; in-window
  navigation never consults the verb at all. The toggle shipped in 0.3.4 and was
  REMOVED in 0.3.5 (with a startup self-heal). The ONLY thing that actually
  redirects double-clicks is a background window-hook (FileExplorerInterceptor
  style) — invasive, flashy, declined. `shell_register.rs` keeps the reversible
  context-menu verb + the (proven-correct, reversibility-tested) registry
  helpers, but the default-manager feature is gone.
- **Win11 MAIN/modern context menu needs a SIGNED package.** A legacy registry
  verb (our `OpenInSmartExplorer`) only ever appears under "Show more options".
  Reaching the main menu requires an `IExplorerCommand` COM handler **plus**
  package identity (sparse/MSIX) **signed with a cert the machine trusts**. A
  self-signed cert means asking every user to trust it (non-starter / needs
  admin). Not shippable for an unsigned per-user app without buying a
  code-signing cert (e.g. Azure Trusted Signing). The Rust COM DLL itself is
  feasible; the signing+packaging is the wall. **Update (0.5.2):** the COM half
  is now BUILT — `native/explorer-command/` is a cdylib that implements
  `IExplorerCommand` + `IClassFactory` and exports `DllGetClassObject` /
  `DllCanUnloadNow`; it compiles + links to a real PE DLL on windows-gnu. The
  sparse-package `AppxManifest.xml` is written too. Everything up to **signing**
  is done; signing remains the wall. See `docs/WIN11_CONTEXT_MENU.md`.

## Updater

- **Every feed payload must stay below 100 MiB.** The release commit carries
  the payloads as git blobs, and GitHub refuses any blob above 100 MiB (GH001)
  after the whole three-hour release build. v0.5.189 failed there: the Linux
  app had grown to 101.96 MiB (v0.5.188: 98.33 MiB). Since then the WSL1
  release link packs relative relocations as DT_RELR and folds identical
  functions (`native/publish-linux-feed-wsl.sh`); the app already required
  glibc 2.39, above DT_RELR's 2.36. The Windows app (90 MiB in v0.5.188) and
  the Linux `se` (81 MiB) grow by a few MiB per batch as well; when one nears
  the limit, a size measure is due before the release, not after it. The
  task suite estimates it (job `measure`, stage `size`: v0.5.189's payload
  plus the growth of the release `se`). On 2026-10-31 the Linux app came to
  98.4 MiB by that estimate; since then `native/build.rs` embeds the two
  se-agent bundles and the license file deflated (1.66 MB to 0.81 MB and
  0.62 MB to 0.05 MB), and the programs inflate them on first use
  (`agent/core/deploy.rs`, `licenses/mod.rs`): 1.4 MB less in every program.
- **An elevated setup owns what it creates by Administrators** (run as
  administrator, or UAC off: the elevated token's default owner). The
  installation check (`mcp_launcher/os/windows/security.rs::check`) therefore
  trusts the same principals as the ancestor check: the object's owner, the
  running account, Administrators, SYSTEM and TrustedInstaller. Until
  0.5.188 it trusted only owner/SYSTEM/Administrators, so the user's own
  inherited full access on the new root was a "foreign write grant" and every
  elevated install failed (`runtime_acl_foreign_write_grant: …\Programs\Smart
  Explorer`). `.github/workflows/windows-install-check.yml` installs a
  published release elevated on a fresh runner and prints the helper's result.
- **The update helper is a GUI-subsystem program** in release builds; its
  stderr reaches nobody when the setup starts it with `ExecWait`.
  `--install-bundle` failures are written to `%APPDATA%\smart_explorer\updater.log`,
  which the setup's failure message names. PowerShell starts a GUI-subsystem
  program without waiting: use `Start-Process -Wait -PassThru` with
  redirected output to see its result.

- Per-user install under `%LOCALAPPDATA%\Programs\Smart Explorer\`; app data in
  `%APPDATA%\smart_explorer\`. A normal check downloads the OS-specific
  app/updater/`se` trio to app data, verifies every SHA-256, and atomically
  persists a staging manifest. It does **not** replace an installed file or stop
  a process. The update dialog requires explicit consent; **Later** retains the
  same verified staging across restart, while **Discard** removes it.
- Applying is a hash-bound transaction run by the separate updater helper. The
  helper revalidates itself and all staged payloads, waits for the exact parent
  PID to exit, requests a graceful daemon stop, and refuses to continue while a
  matching Smart Explorer binary is still running. Do not reintroduce force-kill
  behavior to make an update appear successful.
- **The downloaded helper must understand the previous app's launch protocol.**
  v0.5.119 installs the new feed helper and invokes it with only the legacy app
  target/staging/status fields plus the staged app hash; the normally installed
  helper path carries no helper-hash argument. Removing the explicit legacy
  parser makes updates fail before replacement with a missing SHA argument. The
  bridge must stay fail-closed: require the staged SHA, never downgrade a request
  containing any modern-only flag, and never UAC-relaunch an updater. This also
  applies to the modern protocol: an elevated helper would otherwise launch the
  GUI with administrator privileges. Require the installer when cleanup or
  replacement needs elevation.
  The first helper must wait for the exact v0.5.119 parent without a fixed
  timeout and serialize duplicate workers for the same installed target. Retire
  an older/equal request only when a target-key/version/app-SHA completion
  receipt proves the winner; rebase a newer request on that verified target and
  attempt it without downgrading. If the launched winner blocks a queued newer
  worker, fail visibly and retain the payload. Before changing the target,
  durably create an exclusive target-keyed intent that binds the requested
  version, baseline SHA, and staged SHA. If a helper dies after replacement but
  before status/receipt publication, a later stale worker must recover that
  exact intent or fail closed; it must never adopt the unproven binary as a new
  baseline. The replacement app syncs a private receipt sibling after its first
  GUI frame, atomically publishes it, and completes a nonce-bound two-way
  loopback handshake. Receipt publication is the irreversible commit point;
  the helper retains rollback state and the intent until then. Do not run
  recovery launch while the exact target process is already running without a
  receipt; wait for its receipt and then fail closed rather than creating a
  duplicate. Do not run abandoned-staging cleanup in that acknowledged launch;
  a queued v0.5.119 worker can still own another verified payload.
  Visible update status/error state must be prepared before launching the new
  or restored app. Preserve the exact-v0.5.119 argv, prelaunch-state,
  durable-intent, receipt, serialization/rebase, rollback, path-alias, and
  target-drift regressions.
- Before replacement, the helper verifies and durably archives the outgoing app
  with a SHA-256 sidecar. It rejects aliases between executable, staging, and
  bookkeeping paths and prepares checked sibling files. Existing targets must
  remain continuously addressable: Windows uses `ReplaceFileW` with a verified
  backup, while Linux creates a verified backup and atomically renames over the
  target. Replace updater, `se`, then app so an interruption always leaves a
  runnable old or new GUI. A failed replace or failed acknowledged launch
  restores the previous targets and status, then attempts to relaunch the
  verified old app.
  Length checks alone are not an acceptable replacement for the immediate
  SHA-256 revalidation at each process/replacement boundary.
- Release publication is also transactional: build into isolated staging,
  verify all six Windows/Linux feed payloads and hashes plus the Windows build
  manifest, promote with rollback backups, and move `version.txt` last. A
  Windows-only partial build must never mutate the shared feed or ancillary
  release files; direct runs require explicit, separate `-Feed` and
  `-ReleaseOutput` paths.
- **Rollback** archives the running version on startup and again as a mandatory
  precondition to replacement, but archives still accumulate only **going
  forward**. Remote rollback discovery uses GitHub Releases first and a legacy
  `release/vX.Y.Z` branch fallback. The atomic `update_pinned.txt` file pauses
  automatic forward checks after manual rollback; applying a newer staged update
  clears the pin only after the new app has launched successfully.

## Windows file names and verbatim paths

- **`std::fs::symlink_metadata(dir.join(name))` is not safe for every listed
  name on Windows.** Win32 name resolution maps `C:\dir\NUL`, `nul.txt`,
  `con.log`, … to the *device*, strips trailing dots and spaces and rejects a
  few characters, so re-opening a child by its joined path returns device
  metadata or fails. The scanner, `collect_recursive` and `LocalBackend::list_dir`
  therefore take `DirEntry::metadata()` (the enumeration record; `lstat` on
  Unix, no extra system call on Windows).
- **Rust's std hands short paths to Win32 unchanged.** `maybe_verbatim` only
  builds a `\\?\` path above 248 UTF-16 units, so `DeleteFileW("C:\dir\nul")`
  hits the device. `vfs/os/windows/verbatim.rs` builds the verbatim form itself
  whenever a component is one `types::win32_name_issue` flags, folding `.`/`..`
  lexically (verbatim paths never do) and keeping every other component
  literal. Ordinary paths keep their plain spelling so shell-facing callers
  never see the prefix.
- **The Recycle Bin parses names like Explorer.** `trash::delete` goes through
  `IFileOperation`, which cannot address a reserved name; the GUI renames such
  an entry to a Win32-safe unique sibling first (`_nul.txt`, `report`) and
  recycles the renamed item. Permanent deletion needs no detour.
- **`RtlIsDosDeviceName_U` semantics** (mirrored by `types/core/win32_names.rs`):
  strip trailing dots and spaces, cut from the first period, trim trailing
  spaces, then compare with `CON`/`PRN`/`AUX`/`NUL` or `COM`/`LPT` plus one
  digit (Microsoft's current guidance also lists `0` and the superscripts
  `¹ ² ³`). `COM10` and `nul_x` are ordinary names.
- **The agent protocol forwards errors as text only.** `Frame::Err(String)` is
  shared with the committed `se-agent` bundles, so it cannot grow a kind field.
  Daemon-proxied Share and SSH backends therefore reached callers as
  `io::ErrorKind::Other`, and the CLI copy planner (`transfer_plan`, tree
  guards) that branches on `NotFound` refused every upload to a new remote
  path. `agent/core/agent_error.rs` rebuilds `NotFound`, `AlreadyExists` and
  `PermissionDenied` from the forwarded `std::io::Error` text (`(os error 2)`,
  `(os error 3)`, `(os error 80|183)` and the English messages); anything else
  stays `Other` with its message. Prefer `try_exists` over stat-and-catch when
  a new call needs existence only.

## Windows removable media (FAT/exFAT)

- **A FAT volume's root directory has file ID 0** (fastfat
  `FatGenerateFileIdFromDirentOffset`: "Our root always has fileid 0"; FAT
  answers `FileIdInfo` with `ERROR_INVALID_PARAMETER`, so the identity comes
  from `GetFileInformationByHandle`). Every pin of a USB stick root therefore
  failed with "provider has no directory identity". `local_access/os/windows/
  directory_identity.rs` accepts ID 0 only for the volume root: its
  `FileNameInfo` is exactly `\`, and its identity is the volume serial
  (`windows-root:<serial>`). Any other object with ID 0 keeps failing.
- **FAT/exFAT folders have no durable identity** (Microsoft: a FAT file ID is
  derived from the directory entry's position and can change). The VFS
  `directory_identity` of a root therefore follows `stable_identity` like its
  children (NTFS/ReFS only), so a folder reservation on a stick creates the
  folder directly instead of through a stage that would need an identity.
- **Measured on Windows Server 2025 (fsutil):** the root of a FAT32 and of an
  exFAT volume both have file ID 0; their subfolders have nonzero IDs.
- **A move renames its source into a quarantine before copying a byte**
  (`copy/os/shared/safe_file.rs`). Without a stage proof (targets without a
  durable identity, such as a stick) the transfer receipt checks that
  quarantined source, not the then empty original path
  (`file_recovery_doubt.rs::quarantined_source_unchanged`); the raw file
  index is not compared after the rename, because FAT derives it from the
  directory entry.
- **The move guard compared that file index too** (source state 2026-11-27, plan
  `docs/plaene/2026-11-27-dateien-suche-ansicht` U13): `move_guard.rs` took its
  snapshot before renaming into the longer `.….move` name, which moves the
  directory entry, so every `se mv` off a FAT stick failed with "source changed
  during transfer". The snapshot is now taken from the held handle after the
  rename, compared with the one before by volume, length and time on FAT/exFAT
  (`windows_entry_identity.rs`: file system FAT*/exFAT or no
  `FILE_SUPPORTS_OPEN_BY_FILE_ID`), and still checked by two live handles.
- **The classic delete keeps the read-only bit**: FAT refuses
  `FileDispositionInfoEx` (`IGNORE_READONLY`); the fallback `FileDispositionInfo`
  then fails with access denied unless the attribute is lifted on the same handle
  first (`local_access/os/windows/held_delete.rs`).
- **A folder another volume is mounted in** (`IO_REPARSE_TAG_MOUNT_POINT` with a
  `\??\Volume{GUID}\` target) is a name-surrogate reparse point: std reports it as a
  link and opening it with `FILE_FLAG_OPEN_REPARSE_POINT` lists the empty folder on
  the outer volume. Named as a root it is the mounted volume
  (`volume_mount.rs`); as a child in a walk it stays a boundary. A bare verbatim
  volume (`\\?\E:`, `\\?\Volume{GUID}`) without the trailing `\` names the device,
  not its root folder.
- **No critical-error dialog**: without `SEM_FAILCRITICALERRORS` an empty card
  reader shows "There is no disk in the drive" and blocks; `se` and the app set the
  process error mode at start.

## Linux removable media (vfat, exFAT, NTFS through ntfs3/ntfs-3g)

Source state 2026-11-27, plan `docs/plaene/2026-11-27-dateien-suche-ansicht` section A.

- **No storable modes**: vfat, exFAT, ntfs3, ntfs-3g and exfat-fuse show
  `0777 & ~dmask` (udisks2 mounts with the user's umask), whatever `mkdirat(0700)`
  asked. A check "created entry is owner-private" therefore fails on every new
  folder; se's own stage and quarantine cleanup removes its own file after a dev/ino
  check of the held handle (`unlinkat`) instead (`linux_recovery.rs`,
  `linux_fs_kind.rs` statfs magics 0x4d44, 0x2011bab0, 0x7366746e, 0x5346544e,
  0x65735546). The privacy check itself stays strict for trash and recovery exports.
- **Case-insensitive lookup**: on vfat and exFAT the kernel finds `Fotos` for
  `fotos`; `stat` must report the stored spelling (from the parent listing,
  `stored_name.rs`) or a plan that compares with the listing loses the entry. vfat
  folds ASCII only, exFAT Unicode (`fs_profile.rs` `CaseFolding`).
- **`renameat2(RENAME_NOREPLACE)`**: FUSE without RENAME2 (ntfs-3g's fuse-lite)
  answers EINVAL; restoring a quarantined source uses the `publish_no_replace`
  ladder (lstat, link + unlink).
- **Growing a file fills it with zeros**: vfat (and exFAT below valid_size) has no
  holes; `set_len(size)` before writing ranges writes the whole file twice, so copies
  onto these targets stream from front to back.
- **Limits before writing**: FAT32 stores at most 4 GiB − 1 byte per file (EFBIG,
  Windows `ERROR_FILE_TOO_LARGE` 223 or `ERROR_DISK_FULL` 112 after writing up to
  4 GiB); names with `: * ? " < > | \`, control characters or a trailing dot/space
  are refused (EINVAL) or silently changed. The plan checks every entry against
  `TargetLimits` and reports it with its reason, the other files are copied.
- **Mount points are roots**: `rm -r --force /media/<user>/<STICK>` emptied the
  stick and then failed with EBUSY; mount points (mountinfo or a device change
  against the parent) are preserved roots like `rm --preserve-root=all`.
- **No stable identity** (FAT, exFAT, FUSE): a resumable job binds a folder to
  `volume-location:v1:<volume id>:<birth time>:<path in volume>` instead.

## Windows virtual display driver (source state 2026-11-18, not compiled, not run on hardware)

- **Pinned binary and its source.** Release `25.7.23` of VirtualDrivers/Virtual-Display-Driver ships
  the x64 driver as `VirtualDisplayDriver-x86.Driver.Only.zip`; the INF says `NTamd64`, the DLL is
  AMD64, DriverVer 12/24/2024 (source tag `24.12.24`). Strings of the pinned DLL confirm the
  configuration interface read from that tag's `Driver.cpp`: registry
  `HKLM\SOFTWARE\MikeTheTech\VirtualDisplayDriver` value `VDDPATH` (default
  `C:\VirtualDisplayDriver`), `vdd_settings.xml` there, named pipe `\\.\pipe\MTTVirtualDisplayPipe`
  with the SDDL `D:(A;;GA;;;WD)` (every local account may send `RELOAD_DRIVER`,
  `SETDISPLAYCOUNT`, `SETGPU`, `PING`, …).
- **se does not use the pipe.** `RELOAD_DRIVER`/`SETDISPLAYCOUNT` of tag 24.12.24 call
  `WdfObjectGet_IndirectDeviceContextWrapper(hPipe)` with the pipe handle instead of a WDF object
  (`Driver.cpp`, `ReloadDriver`), so a reload is not reliable. The mode list is read only when the
  device starts and a `<count>` of 0 means 1. Therefore se writes a fixed list of 44 sizes at
  60/120/144/165/240 Hz in the elevated step (`windows_driver::MODE_SIZES`), picks the listed mode
  that fits the viewer (`best_mode`) and makes the monitor appear and disappear with the display
  settings of the user (`ChangeDisplaySettingsExW`: attach as primary at 0,0, detach with width and
  height 0), which needs no administrator rights.
- **Signature.** The driver is UMDF 2 (IddCx 1.2); its only kernel binary is Microsoft's inbox
  `WUDFRd.sys`. Microsoft's driver signing policy (Dev Portal signature since 1607 with Secure Boot)
  is about kernel-mode binaries; PnP installation needs a catalog signature chaining to a trusted
  root, and a publisher in `TrustedPublisher` installs without a prompt
  (learn.microsoft.com "Driver Signing Policy" and "PnP Device Installation Signing Requirements",
  read 2026-11-18). Windows 10 in S mode and editions for architectures other than x86/amd64 require
  WHQL catalogs: there the driver does not install. The catalog of 25.7.23 itself is signed by
  "SignPath Foundation" (GlobalSign GCC R45 CodeSigning CA 2020, valid to 2027-09-07); se replaces
  that signature with the per-device one (user decision 2026-11-17).
- **Unverified until a device run:** that `Set-AuthenticodeSignature` replaces the signature of an
  already signed `.cat` (the step checks it afterwards with `Get-AuthenticodeSignature`: status
  `Valid` and se's thumbprint, else it fails before installing); that Windows accepts the locally
  signed catalog with Secure Boot on; that `EnumDisplayDevicesW` reports the adapter's `DeviceID` as
  `Root\MttVDD` (the description `Virtual Display Driver` is the fallback); that a detached IDD
  monitor still lists its modes; that DXGI duplication captures the IDD monitor.
- **Layout recovery.** Before the first change se keeps the desktop layout in
  `<app data>\screen\virtual-display-layout.json`; the next host process gives it back at its first
  probe when a former one ended during a session. A headless host keeps the virtual monitor
  attached (it is the only display).

## RDP sign-in with the device's account (source state 2026-11-18, not built, not released)

- mstsc shows the April 2026 security warning with redirection checkboxes for every opened `.rdp`
  file. The desktop therefore starts as `mstsc /v:<address>:<port>`; the per-user hidden
  `Default.rdp` then applies to the desktop. RemoteApp still needs its profile and still shows the
  warning.
- mstsc proposes the last user of a server name
  (`HKCU\Software\Microsoft\Terminal Server Client\Servers\<name>\UsernameHint`). se writes it for
  `<address>` and `<address>:<port>` before each start.
- A standard Windows account needs membership in Remote Desktop Users for an RDP logon on a
  workstation; the account service adds `se-remote` when it sets its RDP password. A workstation
  hosts one session: signing in as `se-remote` disconnects the console user.
- `pam_exec ... expose_authtok` writes the password without a trailing NUL (Linux-PAM 1.5.3 uses
  `strlen`); `se --rdp-xrdp-login` reads to EOF and stops at the first NUL or line break.
  `pam_exec` returns `PAM_IGNORE` in `setcred`.
- The PAM line must stand before `@include common-auth` (Debian) or `auth include password-auth`
  (Red Hat), never before the `pam_env` lines. The helper `se` must be root-owned with root-owned,
  non-group/world-writable parents: `pam_exec` runs it as root.
- xrdp also reads `/usr/lib/pam.d/xrdp-sesman` (vendor directory, xrdp 0.10.3 `verify_user_pam.c`);
  a file of the same name in `/etc/pam.d` replaces it completely. se then writes an `/etc` copy with
  its line and a marker comment, and deletes it again only while nothing else in it changed.
- xrdp-sesman refuses root unless `[Security] AllowRootLogin` is a non-zero number, `true`, `on`
  or `yes` (the compiled default is off, the shipped `sesman.ini` sets `true`). A root worker's own
  account is therefore the user of the active local graphical session.
- KRdp reads `krdpserverrc` `[General] Users` and each user's password (QtKeychain service `KRDP`,
  KWallet folder and application `KRDP`) once at start; a new user needs a restart of
  `app-org.kde.krdpserver.service`. The users are KRdp's own names, not system accounts; KRdp always
  shows the Plasma session of the account it runs as. `open` on a locked wallet shows an unlock
  dialog, so se asks `isOpen` first and never opens a locked one.
- `/args-from:stdin` of FreeRDP cannot be combined with any other argument; every argument, the
  password last, goes on stdin, one per line.
- The login service installer refuses an installation ancestor that another account can write
  (group or ACL write on `/usr/libexec`, shown by `stat -c %a` through the ACL mask): a root service
  binary below it could be replaced. The self-setup status now shows that line.
