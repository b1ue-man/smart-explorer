# SSH Remote-Agent — Implementation Plan

A code-level plan for an **opt-in remote helper** that Smart Explorer deploys
over an existing SSH connection so that file *exploration* (listing, the
storage-analysis walk, search/filter) runs **locally on the server** and only
the **results** stream back — instead of the client paying one network
round-trip per directory.

Status: **fully implemented; the agent is functional for Linux x86_64/aarch64
servers. The current source wire/behavior version is protocol v9, with bounded
frames/tree/search state, explicit cancellation, exclusive staged create, and
an exact `--serve-root` mode that enters Landlock ABI 3+ after symlink-free
`openat2` resolution (primary sources refreshed 2026-07-21).
The historical rollout shipped P0 (then protocol v2) + P1 (read) in 0.5.69;
P2 (write) + P3 (server-local copy/move/delete/mkdir) in 0.5.70; P4 (recursive
bulk folder transfer) in 0.5.71;
P5 (server-side recursive search) in 0.5.72; P6 (sync signature + content hashing
via the agent), live analytics-walk progress, and the in-app "remove agent"
action in 0.5.73. The agent multiplexes every op over one channel, streams
reads/writes natively, runs same-server copy/move in place, transfers whole
folders in one session, searches huge remote trees server-side, and produces the
sync signature (size+mtime, MD5 on demand) in one server pass — sync, the
storage analysis and now hashing all run server-side. Ordinary browsing may
retain the established SFTP backend when Agent deployment fails; after a
successful handshake, failed operations are surfaced rather than replayed. A
strict SFTP drive mount requires a working Agent. A live Linux server
smoke on 2026-07-21 proved IPv4/IPv6 reachability, public-key authentication,
the exact content-addressed protocol-v9 payload and `--serve-root` startup.
Full real-Windows Dokany/Obsidian certification remains D1 in `docs/TODO.md`.**
Researched against how VS Code Remote-SSH, JetBrains Gateway, `rclone`, and
`ansible` deploy and drive a remote side. Refreshed: 2026-07-21.

### Implementation status

- ✅ **Phase 1 — protocol + agent core** (`agent_proto/`, `src/bin/se-agent.rs`).
  Framed wire protocol + server-side local fs ops + `serve()`. Unit-tested
  (req/resp roundtrip, framed `serve()` over an in-memory pipe).
- ✅ **Phase 2 — `AgentBackend`** (`agent/`) implementing `vfs::Backend`;
  `vfs::Backend::{supports_walk_tree,walk_tree}` hooks; the analytics remote
  scan uses `walk_tree` (one server-side walk) with client-side fallback;
  `analytics::from_wire`. Tested end-to-end against an in-process agent over a
  **TCP socket pair** (`list_dir` + `walk_tree` + `stat`) — no SSH needed.
- ✅ **Phase 3 — SSH transport + deploy logic.** `SftpBackend::{exec_capture,
  open_exec_streams}` (second exec channel on the live russh session + blocking
  read/write adapters over the channel stream); `agent::{deploy_over_sftp,
  remove_from_sftp, artifact_for, sh_quote}` (detect → probe → verified upload →
  `chmod` → launch → handshake). Compiles against the real russh 0.61 API on
  host + windows-gnu; `sh_quote`/`artifact_for` unit-tested. Live reachability,
  public-key authentication, exact protocol-v9 artifact and `--serve-root`
  launch were exercised on a Linux SSH server on 2026-07-21.
- ✅ **Phase 4 — connect UX.** `use_agent` flag on `SavedConnection` (TSV field 9,
  backward-compatible: old 8-field lines → false) + `ConnectForm`; an opt-in
  checkbox in the connect dialog (SFTP only); the normal browse connect path
  calls `deploy_over_sftp` and falls back to plain SFTP on any error. A strict
  SFTP drive instead requires this saved option and surfaces deployment failure.
- ✅ **Phase 4b — runtime activation (0.5.65).** You don't have to decide at
  config time: an **"⚡ Agent aktivieren"** button on the *live* connection
  indicator deploys the agent on the already-established SFTP session (no
  reconnect — `RemoteState.sftp` keeps the concrete backend; deploy runs
  off-thread, then the backend is swapped to `AgentBackend` in place) and
  persists `use_agent=true` on the matching saved connection so it sticks.
  Ordinary browsing retains plain SFTP on an error; the "⚡ Agent" badge appears
  only after success. A later strict drive request still requires that success.
- ✅ **Phase 5 — cross-compile + bundle.** A standalone minimal crate
  (`/se-agent`: rayon, libc, getrandom and the pure-Rust LZ4 block codec — no ring/TLS) cross-compiles to **static musl**
  without a musl C toolchain (rust-lld for aarch64). Built binaries are committed
  under `native/agent-bin/se-agent-{x86_64,aarch64}-linux-musl` (~0.5/0.4 MB,
  static, stripped) and embedded via `include_bytes!` in `artifact_for`. The
  deploy verifies the upload's SHA-256 against the bundled bytes (computed with
  `sha2`, no hardcoded hash). The install path is keyed by `PROTO_VERSION` plus
  the complete payload SHA-256, and its bytes are re-read through SFTP before
  every exec and after reconnect.
- ✅ **Phase 5b — status indicator.** `RemoteState.agent_version` (set from the
  handshake on deploy success) drives a "⚡ Agent" badge next to the connection
  indicator (hover shows the version).
- ✅ **Phase 6 polish (0.5.72–0.5.73).** Server-side search/filter (P5); live
  progress streamed during the server-side analytics walk (the agent emits
  `Progress{files,bytes}` ~5/s while walking and respects `Cancel`); the in-app
  **"✖ remove agent"** action next to the live "⚡ Agent" badge (switches the
  connection back to plain SFTP and deletes `~/.cache/smart-explorer` on the
  server). *Prefetch* was intentionally dropped: it was a workaround for per-dir
  latency, which the agent eliminates — `list_dir` is one fast server-side
  round-trip and the `CachingBackend` already makes re-visits instant, so a
  speculative pre-list would add complexity for no measurable win.
- ✅ **Live SSH transport smoke (2026-07-21):** IPv4/IPv6 reachability,
  public-key authentication, exact protocol-v9 payload verification and
  `--serve-root` startup succeeded on a real Linux server. The protocol remains
  covered by the in-process socket bridge and bundled-musl child process; the
  separate real Windows mounted-drive lifecycle stays open as D1.

Regenerating both committed binaries after a `PROTO_VERSION`/shared-source bump:
run `native/build-agent-bundles.sh` from the repository root (or
`native/build-agent-bundles.sh --check-env` for prerequisites). The script owns
the x86_64/aarch64 static-musl build, staging, protocol probe, and atomic
replacement. It remaps machine-specific repository and Cargo source paths,
forces the target directory it later stages from, and CI compares both committed
payloads byte-for-byte after rebuilding them. Do not hand-copy one architecture
or bypass that freshness check as the final release path.

---

## 1. Why

Interactive SFTP browsing is **latency-bound**: every folder is a fresh
`list_dir` round-trip, and a recursive storage-analysis of a big remote tree is
thousands of them. We already softened this with a listing cache (#23.1) and a
parallel level-walk for `parallelism()>1` backends (A5/0.5.62) — but those are
workarounds for *doing the walk from the wrong side of the wire*.

The agent moves the walk to **where the files are**. The server runs Smart
Explorer's own `scanner.rs` / `analytics.rs` locally (native speed, no
per-dir round-trip) and returns a compact result:

- **Storage analysis:** the entire `SizeNode` tree is computed remotely and sent
  back once (millions of files, ~one response).
- **Browse:** a `list_dir` is still one message, with no per-entry latency. The
  earlier speculative-prefetch idea was dropped; caching handles revisits.
- **Search / filter:** run server-side over the live tree; stream only matches.

This is exactly Roadmap **21b ("Peer-agent Backend")**, but bootstrapped over
**SSH `exec`** rather than the P2P share transport — the practical route for a
server you already SSH into.

## 2. Scope & non-goals

- **SSH/SFTP only.** The agent needs a shell (`exec`). WebDAV / Google Drive /
  FTP cannot run a remote process → they keep the current cache+parallel path.
  The agent is an SFTP *accelerator*, not a replacement for the VFS layer.
- **Opt-in, per connection.** Never deploy a binary without explicit, visible
  consent (§6). Plain SFTP stays the default until the user enables the agent.
- **Graceful browsing fallback.** Any failure (no exec permission, unknown
  arch, read-only `$HOME`, version/hash mismatch) falls back to plain SFTP for
  ordinary browsing and file operations. A strict SFTP drive mount instead
  surfaces the failure because plain SFTP cannot enforce its selected root or
  complete RW staged semantics.
- **Not** a general remote shell, not a daemon that outlives the session, not a
  privilege-escalation tool. One unprivileged process, the user's own account,
  lifetime bound to the SSH channel.

## 3. Transport — reuse the russh session

`sftp.rs` already holds a live `russh::client::Handle<Client>` and opens the
SFTP subsystem over one channel (`channel_open_session` →
`SftpSession::new(channel.into_stream())`). The agent rides the **same
authenticated connection**:

1. Open a **second** session channel on the existing `Handle`.
2. `channel.exec(false, "<agent-path> --serve")`.
3. Talk a length-prefixed binary protocol over the channel's **stdin/stdout**
   (stderr → diagnostics/log only).

Benefits: no extra port, no second auth, no firewall change, dies with the
channel. We keep the embedded tokio runtime that already drives russh; the
`AgentBackend` bridges blocking trait calls ↔ the async channel the same way
the SFTP backend does (`rt.block_on` per op, or a dedicated request/response
worker — see §4.3).

Connection setup resolves once, deduplicates candidates, interleaves IPv6 and
IPv4 and starts the next attempt after 250 ms. Host-key verification still uses
the original hostname rather than a raced numeric address. Connect, SSH
handshake, channel-open and exec-capture waits produce typed timeout failures;
stdout and stderr capture are independently bounded to 64 KiB each so a hostile
probe cannot grow memory without limit or hide its exit status/signal.

The single SFTP subsystem remains open alongside the agent channel for
bootstrap and verification. It is also the already-established backend used
when optional Agent deployment fails before admission. Once the Agent
handshake succeeds, reads, writes and mutations use the multiplexed Agent fast
path as well as metadata/walk/search; failures are surfaced rather than replayed
blindly. Strict SFTP mounts do not switch back to plain SFTP.

## 4. Components

### 4.1 `se-agent` (new headless bin)

A small no-egui binary, like the existing `bench` bin, that **reuses the crate's
own modules** via `#[path]`:

- `scanner.rs` (local recursive walk) — for `list_dir` / browse,
- `analytics.rs` (`SizeNode` tree) — for `walk_tree`,
- `filter.rs` / `types.rs` — for server-side search/filter,
- a new `agent_proto.rs` (shared request/response types).

`se-agent --serve` reads framed requests from stdin, dispatches, writes framed
responses to stdout. `se-agent --version` prints `proto=<n> ver=<semver>` for the
handshake. It links **no** GUI/network crates → tiny, static-musl friendly (§7).

### 4.2 `agent_proto.rs` (shared, compiled into both app and agent)

```rust
// Length-prefixed frames: u32 LE length + body. Body = a compact binary
// encoding of these (manual writer, like analytics' tree serialisation —
// avoid pulling bincode; serde_json is too big for million-node trees).
enum Req {
    Hello { proto: u32 },
    ListDir { path: String },
    WalkTree { root: String },          // → full SizeNode tree (analytics)
    Search { root: String, query: SearchSpec },
    Stat { path: String },
    // read/write/mutations are implemented by later protocol versions too.
}
enum Resp {
    Hello { proto: u32, version: String },
    Dir(Vec<VfsMeta>),
    Tree(SizeNodeWire),                 // streamed in chunks for huge trees
    Matches(Vec<MatchRow>),            // streamed
    Meta(VfsMeta),
    Err(String),
}
```

`SizeNodeWire`: the same name+size+is_dir+children shape as `analytics::SizeNode`
(names only, paths rebuilt on descent), serialised depth-first. For very large
trees, stream it in bounded chunks with a live progress counter so the UI fills
as it arrives (ties into the existing analytics progress atomics).

### 4.3 `AgentBackend` (new, implements `vfs::Backend`)

Wraps `(russh Handle, agent channel, SFTP session)`. The shipped protocol routes
`list_dir`, `stat`, read/write, mutations, tree transfer, search and hashed walks
through the multiplexed agent. The inner `SftpBackend` owns bootstrap and
payload verification; it remains the connection-level fallback only if optional
Agent deployment fails. The original design introduced optional
capability methods to the `Backend` trait:

```rust
fn walk_tree(&self, root: &str, p: &analytics::Progress) -> Option<analytics::SizeNode> { None }
fn search(&self, root: &str, spec: &SearchSpec) -> Option<Receiver<MatchRow>> { None }
```

`analytics::start_analytics_scan_remote` checks `walk_tree` first: present →
one remote walk; absent → the current client-side `scan_backend`. Same for
search. This keeps every other call site untouched (the trait is the seam).

### 4.4 App wiring

- A per-connection toggle "⚡ Remote-Agent verwenden" (saved on the
  `SavedConnection`). When on, `connect` deploys (§5) and, on success, wraps the
  backend as `CachingBackend(AgentBackend{ inner: SftpBackend })`.
- On deploy failure → notice + fall back to the plain `CachingBackend(Sftp)` for
  ordinary browsing; fail a strict SFTP drive request instead.
- Status chip shows "● Agent v… aktiv" vs "● SFTP".

## 5. Deploy sequence (over the SSH `exec` channel)

1. **Detect** target: `exec uname -sm` → `(os, arch)` (`Linux x86_64`,
   `Linux aarch64`, `Darwin arm64`, …). Windows servers: `exec cmd /c ver` /
   PowerShell probe — phase 2.
2. **Resolve** the matching bundled agent binary for `(os, arch)` (§7). Unknown
   target → abort to fallback.
3. **Resolve** the content-addressed final path
   `~/.cache/smart-explorer/se-agent-p<proto>-<full-sha256>`. Re-read it over
   SFTP and skip upload only when its full SHA-256 matches the embedded bytes.
4. **Upload** (only if missing/stale) over SFTP to
   an exclusive random temporary name, `fsync`, verify **SHA-256** against the
   bundled bytes, promote into the content-addressed path, and `chmod 0700`.
5. **Verify again and launch:** hash the final file through SFTP immediately
   before a fresh exec channel runs it with `--serve`/`--serve-root`; complete
   the `Hello` protocol-v9 handshake. Reconnect repeats the byte verification.

`$HOME` resolution: `exec echo $HOME` (or SFTP realpath ".") once at connect.
Read-only/quota’d home → fallback.

## 6. Security & trust (the load-bearing part)

We are **uploading and executing a binary on the server.** On a host the user
already has SSH to, this is legitimate and routine (it is precisely what VS Code
Remote-SSH does), but it must be **explicit and inspectable**:

- **Opt-in only**, per connection, off by default. First enable shows a clear
  dialog: what gets uploaded, to where, that it runs as the user, and a link to
  this doc.
- **Integrity:** derive the full SHA-256 from each embedded agent binary, include
  it in the remote filename, verify the exclusive upload and promoted file over
  SFTP, and reverify immediately before every exec and after reconnect. A
  matching version string alone is not trusted. The agent never auto-updates
  itself.
- **Least privilege:** unprivileged user process; no setuid; no listening
  socket (stdio over the existing channel only).
- **Provenance:** binaries are built in our normal release pipeline and their
  hashes committed alongside the release.
- **Cleanup:** a "Remote-Agent entfernen" action deletes
  `~/.cache/smart-explorer/` over SFTP. Document the path so users can audit/rm
  it themselves.
- **Known-hosts** is already enforced by `sftp.rs` (`known_hosts_accept`) — the
  channel we exec on is the same verified connection.

## 7. Cross-compilation matrix

The agent must be **statically linked** so it runs on arbitrary server distros
without libc/version surprises:

- `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` (the two that cover
  almost all Linux servers/NAS),
- (phase 2) `x86_64-apple-darwin` / `aarch64-apple-darwin`,
  `x86_64-pc-windows-gnu` (reuse the existing windows-gnu toolchain).

The agent links none of the GUI/TLS/cloud crates, so the build is small and the
musl targets are clean (no ring/aws-lc/NASM concerns — those live in the app,
not the agent). Bundle the per-target binaries (or download-on-demand from the
release feed) + their hashes with the app. Keep each agent **tiny** (strip, LTO)
since it travels over the wire.

## 8. Performance expectations

- **Storage analysis:** from `O(dirs)` network round-trips to **one** remote
  walk + a streamed tree → the headline win (minutes → seconds on big trees).
- **Browse:** one round-trip per folder as today, minus per-entry latency; the
  listing cache handles revisits, so speculative prefetch was removed.
- **Search/filter:** run over the in-memory remote tree; stream matches — was
  previously impossible without downloading the whole listing.

## 9. Phases (dependency-ordered)

1. **Proto + agent core (local-testable).** `agent_proto.rs`, `se-agent --serve`
   reusing `scanner`/`analytics`, framed stdio. Test the agent end-to-end by
   piping to its stdin/stdout in-process — **no SSH needed**, fully CI-able.
2. **AgentBackend over a local child process.** Drive the agent as a spawned
   local process; implement `Backend` + `walk_tree`. Verify the analytics
   overlay runs through it against a local dir. Still no SSH.
3. **SSH deploy + exec** (russh exec channel, detect/upload/verify/launch,
   handshake, browsing fallback). The real-server transport slice was exercised
   on 2026-07-21; full mounted-drive certification is tracked separately.
4. **App UX:** per-connection toggle, consent dialog, status chip, cleanup.
5. **Cross-compile matrix + release bundling + hashes.**
6. **Server-side search/filter; chunked tree streaming with live progress;
   remove the superseded prefetch idea.** Polish.

Phases 1–2 deliver the architecture and are locally testable; phase 3 also has
the 2026-07-21 live-server transport evidence.

## 10. Resolved design choices and remaining platform scope

- Reuse SFTP for byte streams vs. carry them on the agent protocol? → shipped
  agent streaming; SFTP remains bootstrap, verification and the pre-admission
  fallback for optional Agent deployment.
- Tree encoding: custom binary writer (chosen) vs. a tiny dep. Keep it manual to
  avoid bloat and match `analytics`'s philosophy.
- Multiplex all ops on one agent channel (request ids) vs. one channel per op.
  → one channel + u64 request ids, async-matched by the bridge worker.
- Agent lifetime on flaky links → reconnect performs an idempotent handshake and
  re-verifies the content-addressed payload before exec.
- Windows servers: defer to phase 2 (different exec/quoting + no musl).

---

# Deep-integration roadmap — make the agent the FAST PATH

**Delivered decision:** SFTP stays the bootstrap and deployment fallback; once
the agent is deployed, route **everything** through it —
read/write transfers, folder-bulk transfers, server-local copy/move, search,
and sync. The strict mounted-drive path is the exception: admission requires the
Agent and never silently degrades to plain SFTP.

**Honest expectation on "faster/bigger transfers":** the real wins are
**round-trip elimination** (server-local `cp`/`mv`, one-shot recursive transfer),
**server-side parallelism**, optional **compression**, and better **read
pipelining** than russh-sftp's chunked windowing. For a single big file on a
fast link, throughput is still bounded by SSH's encrypted stream — the agent
won't magically beat that. The big wins are many-files, same-server ops, and
enumeration.

Each phase = **(a) a new agent capability (protocol op)** then **(b) the
tool-mapping** that routes the app's operations to it. Shipped together, phase by
phase. Bundled musl binaries get rebuilt whenever `agent_proto` changes.

## Phase 0 — protocol v2 foundation (prerequisite for transfers) — ✅ done (0.5.69)
- **Capability:** framed, multiplexed, streaming protocol. Every frame carries a
  `req_id: u64`; responses and stream chunks are tagged with it. Frames:
  `Data{bytes}`, `End`, `Ok`, `Err{msg}`, `Cancel`, `Progress{done, total}`, plus
  the per-op requests. A **bridge worker** in `AgentBackend` (a writer thread +
  a reader thread) pumps the one channel and routes frames to the waiting op by
  id (blocking ops `recv` on their id); the **agent serves requests concurrently**
  (one thread per request, mutex-guarded stdout sink) so a slow transfer never
  blocks a quick `list_dir`. Cancel + progress on one channel.
- **Implemented:** `agent_proto.rs` rewritten (single `Frame` enum, `req_id`
  framing, concurrent `serve` with inbound-stream routing, pure-Rust MD5 for the
  later sync phase). `agent.rs` `Mux` (writer/reader threads, `register`/`call`).
  `PROTO_VERSION` → 2; the bundled musl binaries already implement **every**
  server-side op (read/write/copy/rename/remove/mkdir/get-tree/put-tree/search/
  walk-hashed), so the proto stays at 2 for the whole roadmap and a deployed
  agent never needs re-uploading between milestones. Clean teardown: writer-drop
  sends channel EOF (`BlockingWrite::drop` → `shutdown`) → agent exits → reader
  EOF → no leaked threads.
- **Tested:** frame roundtrip, the full mux over a TCP socket pair, AND the
  **real bundled musl binary** driven as a child process (handshake + list +
  walk + streamed read). 106 tests pass.

## Phase 1 — Read transfer (open / download via agent) — ✅ done (0.5.69)
- **Capability:** `Read{path, offset, len}` → streamed `Data` chunks (256 KiB),
  terminated by `End`; `Cancel` abandons it.
- **Mapping:** `AgentBackend::open_read` / `open_read_id` stream via the agent
  (was SFTP delegation), with a synchronous SFTP fallback if the open errors (it
  blocks for the first frame). Already speeds up — no call-site change needed —
  **opening a remote file** (`download_to_temp`), **Ctrl+C / download
  remote→local** (`start_remote_download` → `download_to`), **drag remote→local**,
  **"Herunterladen nach…"**, since all of those go through `Backend::open_read`.

## Phase 2 — Write transfer (upload / save via agent) — ✅ done (0.5.70)
- **Capability:** `Write{path}` ← streamed `Data` then `End`; the server writes
  to a temp, `fsync`s, atomically renames → `Ok`. A `Progress{0,0}` ready-ack
  after temp-create lets the client fail fast (and fall back to SFTP) on a path/
  permission error — parity with SFTP's synchronous `open_write`.
- **Mapping:** `AgentBackend::open_write` streams via the agent (`AgentWriteStream`,
  close-on-drop = `End`+`Ok`). No call-site change — **paste/drop upload into a
  remote folder**, **drag local→remote**, **single-file upload** (`upload_file`),
  **"Neu" file creation** all go through `Backend::open_write`.

## Phase 3 — Server-local mutations (instant) — ✅ done (0.5.70)
- **Capability:** `Copy{src,dst}`, `Rename{src,dst}`, `Remove{path,recursive}`,
  `Mkdir{path}` — executed natively on the server.
- **Mapping:** `AgentBackend::{copy_file, rename, remove_file, remove_dir,
  mkdir_all}` → agent (real agent errors surface; only transport oddities fall
  back). Rename / delete / new-folder on a remote are now one server-side op.
  Biggest single-op win: **remote→remote copy/move on the SAME connection** runs
  in place — `start_remote_to_remote` detects `Arc::ptr_eq(src, tgt)` and uses
  `copy_remote_tree` (recursive `copy_file`/`mkdir_all` via the backend) instead
  of streaming each file down to a temp and back up.

## Phase 4 — Recursive bulk transfer (folders, one session) — ✅ done (0.5.71)
- **Capability:** `GetTree{root}` / `PutTree{root}` stream an entire subtree
  (dirs as `TreeEntry`, files as `TreeEntry`+`Data`*) in one framed session,
  terminated by `End`/`Ok`. The client's outgoing channel is **bounded** so a
  large upload back-pressures on a slow link instead of buffering the whole tree
  in memory (~8 MiB of 256 KiB chunks in flight).
- **Mapping:** new `Backend::{supports_bulk_tree, get_tree, put_tree}` (CachingBackend
  forwards; only the agent implements them). **Folder upload** (`upload_paths`)
  uses `put_tree`; **folder download** (`download_node`, used by
  `start_remote_download` / drag remote→local / "Herunterladen nach…") uses
  `get_tree`. Both fall back to the recursive per-file walk on plain SFTP or any
  agent error — and this also makes plain-SFTP **folder** download work, which
  the old per-file path didn't. The "größere Transfers" win.

## Content search next to the data (released with 0.5.208)

Plan `docs/plaene/2026-11-27-dateien-suche-ansicht` section B. `PROTO_VERSION` 12 → 13,
capability label `content_search_v1`: `ContentSearch{root, query}` (tag 93; the
Notepad++ query of `agent_proto/core/content_query.rs`) is answered by
`ContentEvent` frames (Hits 94 and Skipped 95 charge credit, Progress 96 is free)
and one `ContentDone` (tag 97) with the totals; `Cancel` ends it. The agent searches
with ripgrep's libraries (grep-searcher, grep-regex, fancy-regex for lookaround and
back references) over a work-stealing walk that never enters links; only hit lines
cross the connection. Without the label `vfs::content_search` reads the files over
SFTP and searches locally. The payloads grow from about 1.0/0.9 MB to 3.0/2.5 MB
(x86_64/aarch64: regex, fancy-regex, the encoding tables); after a
`PROTO_VERSION` change they come from the suite's part `agent-bundles` (artifact
`crates-task-agent-bin`), since no cargo runs on the workstation.

## Ignore files in the content search (released in v0.5.209; part E in source state 2026-11-28)

Plan `docs/plaene/2026-11-28-ersetzen-masken-shell` part C. `PROTO_VERSION` 13 → 14,
capability label `content_search_ignore_v1`: flag bit 64 of the `ContentSearch` frame
(`agent_proto/core/content_frames.rs`) carries `ContentQuery::respect_ignore_files`; the
agent then skips what `.ignore`, `.gitignore` (inside a Git work tree) and
`.git/info/exclude` exclude, with ripgrep's precedence (`agent_proto/os/shared/content_ignore.rs`,
crate `ignore`, also in `se-agent/Cargo.toml`), reading folders above the root too. A client
never sends the flag to an agent without the label; the search then reads the files through
SFTP and filters itself. New payloads come from the suite's part `agent-bundles`.

Part E of the plan (same protocol and label): the agent also resolves a `.git` file (linked work
tree, submodule) through `gitdir:` and `commondir` to the shared `info/exclude`, and applies the
`core.excludesFile` of the server it runs on (git's config order: system, `$GIT_CONFIG_GLOBAL` or
XDG then `~/.gitconfig`, `[include] path`; default `$XDG_CONFIG_HOME/git/ignore`), after
`info/exclude` and only inside a work tree (`agent_proto/os/shared/content_ignore_git.rs`,
`content_ignore_global.rs`). Agents of v0.5.209 announce the same label without these two and so
leave out less, never more.

## Phase 5 — Server-side search / filter — ✅ done (0.5.72)
- **Capability:** `Search{root, spec}` (case-insensitive substring or `*?`-glob,
  + size bounds, dirs-optional, result cap) → streamed `Match` (rel path), then
  `End`; `Cancel` aborts. The agent walks the tree server-side and sends only the
  hits.
- **Mapping:** new `Backend::{supports_search, search}` (agent streams `Match`
  into a channel; CachingBackend forwards). `rscan::start_search_backend` turns
  hits into flat `FileEntry`s (name = path relative to the search root) over the
  normal scan channel — so the drain loop / view are unchanged. A **"🔎 Server"**
  button in the filter bar (shown only on a remote whose backend supports search,
  with a non-regex query) runs `run_remote_search`: the listing becomes the
  streamed matches across the whole subtree, no client-side enumeration. RegExp
  stays client-side (the agent does substring/glob).

## Phase 6 — Hashing & sync via the agent — ✅ done (0.5.73)
- **Capability:** `WalkHashed{root, want_hash}` — the sync signature (size+mtime,
  and MD5 on demand) computed in one SERVER-SIDE walk; streamed as `HashEntry`
  per file (the agent links a small pure-Rust MD5, verified against the `md5`
  crate over real content). `Cancel` aborts.
- **Mapping:** new `Backend::{supports_walk_hashed, walk_hashed}` (CachingBackend
  forwards; only the agent implements it). `bisync::walk_files` takes a fast path
  — `walk_hashed_via_agent` builds the signature `Tree` from one server pass
  (applying the same client-side ignore/hidden/size filters), so a remote sync no
  longer downloads every file to hash it. MD5 is requested only for
  `HashMode::Full`; the agent's hex MD5 maps through `md5_hex_to_u64`, the same
  content key the local side derives from `hash_file`, so cross-side compares stay
  correct. The sync runner already obtains the `AgentBackend` automatically:
  `resolve_endpoint → open_saved_at → do_connect` deploys the agent whenever the
  saved connection has `use_agent`, so `walk_files`/`apply` ride it with no extra
  wiring. This also unlocks content-hash dedup on remotes (hash without download).

## Cross-cutting (all phases)
- **Fallback:** optional ordinary browsing may retain the inner SFTP backend
  when Agent deployment fails before admission. After the handshake, an Agent
  operation failure is surfaced and not blindly replayed. Strict SFTP drive
  mounts also surface deployment or Agent failure rather than silently changing
  their security and staged-write guarantees.
- **Progress + cancel:** stream byte/file counts into the existing copy/transfer
  progress UI; `Cancel{req_id}` wired to the cancel buttons.
- **Security/versioning:** opt-in deploy, full-SHA content-addressed path and
  pre-exec/reconnect verification, protocol-v9 handshake, bundled musl binaries.
- **Testability:** phases 0–5 are locally testable (in-process child / socket);
  the 2026-07-21 live server additionally covers SSH reachability, public-key
  authentication, the exact payload and `--serve-root` startup. Full mounted
  Windows sync/editor behavior remains D1.

**Sequencing:** 0 → 1 → 2 → 3 give "everything interactive goes through the
agent" (open/save/copy/move/delete). 4 adds bulk folders, 5 search, 6 sync.
Ordinary connections retain only the pre-admission deployment fallback; strict
mounts do not.
