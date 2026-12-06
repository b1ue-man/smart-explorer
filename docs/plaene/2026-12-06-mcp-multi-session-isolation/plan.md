# Action Plan: Regressionsfreie Multi-Session-`WorkRoot`-Isolation für Smart Explorer MCP

Stand: **2026-12-06 (Tor 1 freigegeben unter Auflagen `Ä-01`–`Ä-04` + Umsetzungsvorgaben `F-01`–`F-07`; alle Auflagen und Vorgaben vollständig eingearbeitet — bereit für Phase 4 Umsetzung)** · Basis-Commit: `87040cad` (`main`, `v0.5.218`) · Planer & Umsetzer: `agy / gemini-4-neon` (`xhigh`) · Tor-1-/Tor-2-Prüfer: `agy / gemini-4-carbon` (`high`, Tor-1-Protokoll [`vier-augen-plan-review.md`](vier-augen-plan-review.md)) · Oberflächenvertrag: [`docs/AI_AGENT_PLUGIN.md`](../../AI_AGENT_PLUGIN.md), [`docs/oberflaechen/dateisuche.md`](../../oberflaechen/dateisuche.md), [`docs/ARCHITEKTUR.md`](../../ARCHITEKTUR.md)

---

## 1. Auftrag, Nutzervorgaben und verbindlicher Vier-Augen-Ablauf

### 1.1 Kernziel und Anforderungen (Quelle: Auftrag vom 2026-12-06)

1. **Ausgangsproblem:** Beim Betrieb von Smart Explorer MCP über eine lokale HTTP-zu-stdio-Bridge teilt sich derzeit genau ein einziger globaler `se mcp`-Kindprozess sämtliche eingehenden HTTP-Anfragen. Da `se mcp` pro Prozess genau ein Arbeitsziel (`root: Mutex<Option<Arc<WorkRoot>>>` in `native/crates/cli/src/cli/mcp/targets.rs:28`) führt, überschreibt ein `root({ action: "set", target: ... })` einer Sitzung B global das `WorkRoot` einer parallel laufenden Sitzung A — mit unmittelbarem Daten- und Ausführungs-Rennen zwischen Geräten und Ordnern.
2. **Zielzustand:** Smart Explorer MCP (`se mcp` und die zugehörige HTTP-Bridge inklusive Dokumentation und Tests im Smart-Explorer-Repository) sauber und dauerhaft multi-session-isoliert machen, sodass parallele MCP-Sessions (identifiziert über `X-CH-Agent-Session-Id` / `Mcp-Session-Id` / `X-Hub-Gateway-Session`) vollständig isolierte `WorkRoot`-Zustände samt Idle-Reaper, Pool-Limit, Tab-Cache-Sicherheit und ordentlichem Lifecycle besitzen — ohne irgendeine bestehende Smart-Explorer-Funktionalität zu beschädigen (`se mcp` stdio-Betrieb, Share-Verbindungen, `exec`/`shell`, `screen`, `tcp_forward`, `apps`, `rdp`, `login`, Launcher/Auto-Update).
3. **Verbindliches 5-Phasen-Vier-Augen-Prinzip** (Vorbild [`docs/plaene/2026-12-04-windows-bildrate-fix/`](../2026-12-04-windows-bildrate-fix/plan.md)) mit strikter Modell-Trennung zwischen `agy / gemini-4-neon` (`xhigh`) und `agy / gemini-4-carbon` (`high`):
   - **Phase 1:** Systematische Bestandsanalyse ohne Code-Edit (abgeschlossen).
   - **Phase 2:** Vollständiger Action Plan inklusive Zerstörungsfreiheits-Matrix ohne Code-Edit (dieses Dokument).
   - **Phase 3 (Tor 1):** Unabhängige Vier-Augen-Planprüfung durch `agy / gemini-4-carbon` (`high`), rein lesend gegen den realen Codebestand; Protokoll in [`vier-augen-plan-review.md`](vier-augen-plan-review.md). **Abgeschlossen am 2026-12-06:** Freigabe unter vier Auflagen (`Ä-01` [P0], `Ä-02`–`Ä-04` [P1]) sowie Umsetzungsvorgaben `F-01`–`F-07` [P2/P3]; alle Auflagen und Vorgaben sind vor dem ersten Code-Edit vollständig in diesen Plan eingearbeitet.
   - **Phase 4:** Umsetzung des freigegebenen Action Plans durch `agy / gemini-4-neon` (`xhigh`); alle Abweichungen werden explizit als `A-01..An` protokolliert, unterwegs entdeckte Fehler automatisch aufgenommen.
   - **Phase 5 (Tor 2):** Unabhängige Vier-Augen-Umsetzungsprüfung durch `agy / gemini-4-carbon` (`high`) als vollständiger Diff gegen diesen Plan inkl. Einzelprüfung aller `A-01..An`; Protokoll in `vier-augen-umsetzung-review.md`. Nachbesserungen nach Tests laufen erneut durch Tor 2.
   - **Phase 6:** Automatisierte Tests (inkl. explizitem Parallel-Multi-Session-Nachweis gegen echtes `se mcp`), Remote-CI-Suite, vollständiges Remote-Release gemäß `AGENTS.md` (wegen nativer Rust-Änderung in M1) sowie unterbrechungsarme Aktualisierung und Live-Verifikation des produktiven Bridge-Dienstes.

---

## 2. Belegter Bestandsbefund (Phase 1, Basis `87040cad`)

### 2.1 `se mcp` Prozess- und Zustandsmodell (`native/crates/cli/src/cli/mcp/`)

`se mcp` ist explizit nach dem Vertrag **„ein `se mcp`-stdio-Prozess = eine MCP-Agentensitzung“** gebaut (`server.rs:1`). Folgende Zustände sind im Bestand pro Prozess gebunden:

| Zustand | Fundstelle (`87040cad`) | Umfang | Folge bei geteiltem Prozess |
|---|---|---|---|
| **Working Root (`WorkRoot`)** | `targets.rs:28` (`root: Mutex<Option<Arc<WorkRoot>>>`) | Ein Arbeitsziel pro `Targets`-Instanz | Session B überschreibt `WorkRoot` von Session A; relative Pfade und `exec`/`shell` ohne `target` landen auf falschem Gerät/Ordner. |
| **Tab- & Login-Cache (`Targets`)** | `targets.rs:23-27` (`logins`, `ssh`, `tabs`), `tab_cache.rs:14-83` | Geöffnete SFTP/FTP/FTPS/WebDAV/SSH-Logins, Share-Mount-Anker, SMB/UNC/Drive/Vault-Roots | `evict_where` (`targets.rs:261-270`) einer Session wirft offene Handles anderer Sessions aus dem Cache; unterschiedliche Credentials/Zustände vermischen sich. |
| **Job-Registry & Spools** | `session.rs:18-19`, `jobs.rs:295-398` | Sequenzielle IDs `j1, j2, …`, verschlüsselte Spools im Sitzungsordner | `job_status` ohne `job_id` zeigt fremde Jobs; `job_cancel` kann fremde Jobs treffen. |
| **Persistente Shells (`ShellRegistry`)** | `session.rs:22`, `shell_registry.rs:42-96` | Benannte Shell-Sitzungen (`session: "build"` etc.) | Namenskollision zwischen parallelen Sessions (`session already runs on …` oder Ausführung auf falschem Ziel). |
| **Masken-Schicht (`MaskLayer`)** | `session.rs:25`, `mask_layer.rs:25-28, 59-64` | Zufalls-Platzhalter `⟦#…⟧` im Prozessspeicher, `ReadCache` | Zufalls-Platzhalter sind laut Vertrag streng sitzungsgebunden; geteilter Prozess verletzt die Session-Grenze. |
| **Masken-Integritätssperre** | `shell_tool_guard.rs:33` (`static LOCKED: Mutex<Option<String>>`) | Prozessweiter `static` | Ein Auslöser in Session A sperrt global Session B (`server.rs:105-109`). |
| **Client-Seitenbudget** | `response.rs:35-36` (`static CLIENT_DEFAULT`, `CLIENT_LARGEST`) | Prozessweite `AtomicUsize`s (`server.rs:90-95`) | Wechselnde `clientInfo.name` (`claude-code` 45 KiB vs. 20 KiB) überschreiben sich prozessweit. |
| **Owned Login-Viewer** | `login_tool.rs:15` (`static OWNED: Mutex<BTreeMap<…>>`) | Prozessweiter `static` | Gemeinsames 64-Session-Limit und gegenseitiger Zugriff per ID. |

### 2.2 Parallelitätsfähigkeit von `mcp_launcher` und entdeckter Rust-Bug (`R-01`)

1. **Launcher- und Generations-Locks sind bereits multi-prozess-fähig:**
   - `control.lock` (`mcp_launcher/os/shared/launcher.rs:77`, `admission.rs:117, 177, 186`): geteilte Sperre (`exclusive = false`) (`F-07`).
   - `operations.lock` (`admission.rs:182`): geteilte Sperre (`exclusive = false`).
   - `runtime.lifetime()` (`launcher.rs:88`, `admission.rs:85, 181`, `installation.rs:360-365`): geteilte Generations-Lease.
   - `integration.lock` (`cli/plugin/managed.rs:52-55`): kurzes `try_lock()`, bei Belegung liefert `refresh_generated_files()` (`cli/plugin.rs:260-263`) nur eine stderr-Meldung ohne den MCP-Start abzubrechen.
   - Daemon-IPC (`ipc_proof`): akzeptiert beliebig viele gleichzeitige lokale Clients (GUI, CLI, mehrere `se mcp`-Prozesse) gegen den gemeinsamen Hintergrund-Worker.
   - Speicherprofil (gemessen auf Linux-Host): vollständige Prozessgruppe (Node-Bridge + Launcher + `se mcp`-Runtime) belegt ~41,5 MiB im cgroup-Speicher; zusätzliche `se mcp`-Kindprozesse teilen sich die schreibgeschützten Programm-Seiten des `se`-Binaries.
2. **Neu entdeckter belegter Defekt `R-01` (P1 — Parallel-Startup-Race in `native/crates/cli/src/cli/mcp/session.rs`):**
   - `Session::open()` (`session.rs:33-48`) ruft zuerst `remove_stale_sessions(&sessions)` (`:37`) auf, legt dann `directory` (`:38-44`) an, erstellt dann `session.lock` (`:45-46`) und sperrt es erst auf `:47` (`lock.try_lock()`).
   - `remove_stale_sessions` (`session.rs:113-143`) bewertet in `:129-138` jedes Verzeichnis als verwaist (`stale = true`), bei dem:
     - (a) `session.lock` noch nicht existiert (`Err(NotFound) => true`, `:137`), **oder**
     - (b) `session.lock` zwar existiert, aber zwischen `:45` (`open_private_lock`) und `:47` (`lock.try_lock()`) noch ungesperrt ist (`Ok(lock) => lock.try_lock().is_ok()`, `:132`),
     und löscht es sofort mit `std::fs::remove_dir_all(&path)` (`:140`).
   - **Konsequenz bei parallelem Start zweier MCP-Sessions (exakt unser Ziel-Szenario):** Starten zwei `se mcp`-Prozesse gleichzeitig, kann Prozess B das frisch angelegte Verzeichnis von Prozess A vor `:47` löschen; Prozess A bricht beim Start mit `cannot create the session lock: No such file or directory` oder beim Schreiben von `runtime.v1.json` (`:65`) ab.
   - **Zusätzlicher Randfall `R-01b`:** Der Verzeichnisname `format!("{}-{:x}", std::process::id(), super::jobs::now_ms())` (`:38-42`) kollidiert bei zwei schnellen `open()`-Aufrufen innerhalb derselben Millisekunde im selben Prozess (relevant für deterministische Parallel-Tests).
   - **Prüfung aller vier Leser von `mcp/sessions/` (Tor-1-Auflagen `Ä-01`, `Ä-02`):**
     - `native/test-ai-plugin-task.py:628-630` prüft nach Sitzungsende `not any((client.app_data / "mcp" / "sessions").iterdir())` — `mcp/sessions/` muss nach Ende aller Sitzungen vollständig **leer** sein! Die Gate-Sperre gehört daher als `<App-Daten>/smart_explorer/mcp/sessions.lock` **neben** `sessions/` (`Ä-01`).
     - `installation.rs:238-259` (`active_servers`) prüft `<dir>/session.lock` ohne Gate-Sperre per nicht-blockierendem `try_lock()`. Damit ein gleichzeitiger `status`-Aufruf einer Nachbarsitzung den Start nicht sporadisch abbricht, erwirbt `open_session_dir` die eigene `session.lock` blockierend über `lock.lock()` (`Ä-02`).
     - `call_mark.rs:160-168` (`wait_in`) und `session.rs:119-123` (`remove_stale_sessions`) lesen ebenfalls unter `mcp/sessions/` und sehen mit `<App-Daten>/smart_explorer/mcp/sessions.lock` keinerlei zusätzliche Datei im Verzeichnis.

### 2.3 Bestandsbefund HTTP-Bridge und externe Gateway-Schnittstelle

1. **Aktuelle HTTP-Bridge (bisher unversioniert außerhalb des Smart-Explorer-Repos betrieben):**
   - Hält genau einen globalen `StdioMcpChild`, ignoriert eingehende Session-Header (`X-CH-Agent-Session-Id`, `Mcp-Session-Id`, `X-Hub-Gateway-Session`), gibt immer dieselbe `sessionId` zurück und macht `DELETE /mcp` zum No-op (`204`).
   - Hat keinen Idle-Reaper, keine Pool-Obergrenze, kein `inFlight`-Tracking und keinen `stdin`-`error`/EPIPE-Handler.
   - Ruft bei `shutdown()` lediglich `proc.kill('SIGTERM')` auf statt geordnet `stdin.end()` → Grace → `SIGTERM` → `SIGKILL` (mit `rl.close()`), wodurch `se mcp` `session.close(CLOSE_GRACE)` überspringen und verwaiste Sitzungsordner zurücklassen kann.
   - Enthält hartkodierte Umgebungswerte (`HOME`, `USER`, Dateipfade), die nicht ins Repository gehören und im generischen Betrieb durch geerbte Umgebungsvariablen bzw. skriptrelative Defaults ersetzt werden.
   - Übergibt beim initialen `initialize` ein festes `clientInfo` statt das `clientInfo` des aufrufenden MCP-Clients weiterzureichen (wodurch z. B. das 45-KiB-Seitenbudget für `claude-code` in `response.rs:48` verloren ginge).
2. **Protokoll- und Gateway-Abhängigkeit (außerhalb des Smart-Explorer-Repositories, dokumentierte Grenze):**
   - Damit ein vorgeschalteter Multi-Agent-HTTP-Gateway (wie ein zentraler Hub-MCP-Gateway) die Session-Isolation der Smart-Explorer-HTTP-Bridge voll ausnutzen kann, muss der Gateway pro Aufruf einen sitzungsspezifischen Header (`X-CH-Agent-Session-Id`, `Mcp-Session-Id` oder `X-Hub-Gateway-Session`) an den externen `streamable-http`-Upstream weiterleiten.
   - Fehlt ein solcher Header bei einem externen Gateway, fallen dessen Aufrufe aus Kompatibilitätsgründen sauber in die dedizierte Fallback-Session `__default__` zurück (kein Abbruch bestehender zustandsloser Aufrufer), bieten dann aber erst ab Weiterleitung des Session-Headers durch den Gateway die echte Multi-Session-Trennung. Diese Grenze wird sowohl im Bericht als auch in `docs/AI_AGENT_PLUGIN.md` klar festgehalten.

---

## 3. Architekturentscheidung und verworfene Alternativen

| Option | Beschreibung | Bewertung | Entscheidung |
|---|---|---|---|
| **Option A (gewählt): Prozess-pro-Session-Pool in versionierter HTTP-Bridge (`native/mcp-http-bridge/`) + Rust-Startup-Race-Fix (`session.rs`)** | Jede eindeutige MCP-HTTP-Session erhält einen eigenen, isolierten `se mcp`-Kindprozess im verwalteten Pool (mit Header-Präzedenz, Idle-Reaper, Pool-Obergrenze, LRU-Verdrängung nur inaktiver Sessions, `DELETE /mcp`, sauberem Shutdown). `se mcp` selbst bleibt ein schlanker, unveränderter stdio-Prozess mit repariertem Parallel-Start-Lock in `session.rs`. | Isoliert **alle 8** prozessgebundenen Zustände (`WorkRoot`, `TabCache`, `Jobs`, `Shells`, `MaskLayer`, `LOCKED`, `CLIENT_DEFAULT`, `OWNED`) automatisch zu 100 %; **keine** neuen Rust-Crates/HTTP-Abhängigkeiten in `se`; **keine** Schema-Änderung an den 31 MCP-Tools; voller Erhalt des stdio-Vertrags für Claude Code, Codex & alle anderen Hosts; geringer Overhead (~15–20 MiB private RSS pro aktiver Session). | **Gewählt** |
| **Option B (verworfen): Mehrere `WorkRoot`-Einträge innerhalb eines einzigen `se mcp`-Prozesses** | `Targets` speichert `HashMap<SessionId, Arc<WorkRoot>>`, gespeist über zusätzliches Argument oder `_meta` pro Tool-Call. | Löst nur `WorkRoot`, lässt aber **7 weitere geteilte Zustände** kaputt (`TabCache`-Eviction, `JobRegistry`-IDs `j1..jN`, `ShellRegistry`-Namenskollisionen, `MaskLayer`-Zufallsplatzhalter, globales `shell_tool_guard::LOCKED`, globales `response::CLIENT_DEFAULT`, globales `login_tool::OWNED`). Zudem wären bei Tool-Parametern Schema-Änderungen nötig, oder bei `_meta` bräuchte man trotzdem eine HTTP-Bridge zum Injizieren. | **Verworfen** |
| **Option C (verworfen): Eingebetteter HTTP-/Streamable-HTTP-Server direkt in `se mcp` (Rust)** | `rmcp` um HTTP-/axum-/hyper-Transport erweitern, Bearer-Auth, Session-Router und Lifecycle in die Rust-Binary einbauen. | Zieht schwere HTTP-Server-Abhängigkeiten in die Multi-Plattform-Binary (`se` Windows/Linux, `Cargo.lock`), erhöht Angriffsfläche und Kompilierzeit, dupliziert die schlanke Node-Bridge und erschwert getrennte Prozess-Isolation für die 3 prozessglobalen `static`s (`LOCKED`, `CLIENT_DEFAULT`, `OWNED`). | **Verworfen** |

---

## 4. Zerstörungsfreiheits-Matrix (Pflichtprüfung aller bestehenden Teilsysteme)

| Teilsystem / Vertrag | Bestehende Fundstelle | Auswirkung dieses Plans | Schutz- / Nachweis-Mechanismus |
|---|---|---|---|
| **`se mcp` nativer stdio-Betrieb** (Claude Code `server/discover` 2026-07-28, Codex `initialize` 2025-06-18, `se plugin`) | `cli/mcp/server.rs`, `catalog.rs`, `plugin.rs` | Keine Änderung am MCP-Protokoll, den 31 Tools, `INSTRUCTIONS`, `UPFRONT`/`alwaysLoad`, Annotationen oder `rmcp`-Transport. | Unveränderter `server.rs`/`catalog.rs`; `ai-plugin-task` & `crates-task` prüfen Katalog, Lebenszyklen und Plugins. |
| **`WorkRoot` (`root set/show/clear`, relative Pfade, `..`-Schranke, `allow_root`)** | `cli/mcp/targets.rs`, `root_tool.rs`, `root_path.rs` | Keine Änderung der Auflösungssemantik; durch eigene Kindprozesse pro HTTP-Session strikte Isolation zwischen Sessions. | Bestehende `mcp_root_task_*`-Tests bleiben unverändert grün; neuer Parallel-Multi-Session-E2E-Test gegen echtes `se mcp`. |
| **`TabCache` & Remote-Logins (`SFTP`, `FTP`, `FTPS`, `WebDAV`, `SMB`, `UNC`, `Google Drive`, `Vault`)** | `cli/mcp/tab_cache.rs`, `targets.rs` | Jeder Kindprozess führt seine eigenen `Slots`; `evict_where` in Session A kann Session B niemals Verbindungen entziehen. | Bestehende `tab_cache_tests.rs` unverändert; Isolationsnachweis über getrennte Kind-PIDs/Sessions. |
| **Share-Verbindungen & Daemon-IPC** | `engine/src/daemon/`, `share/` | Nicht geändert. Mehrere `se mcp`-Kinder verbinden sich unabhängig über den bestehenden `ipc_proof`-Loopback-Kanal mit demselben Hintergrund-Worker. | Keine Änderung an `daemon/` oder `share/`; Multi-Client-Daemon-Architektur bleibt vollständig erhalten. |
| **`exec`, `shell`, persistente `ShellRegistry`, `sessions`, `elevated`, `share_cwd`** | `cli/mcp/exec_*.rs`, `shell_*.rs`, `shell_registry.rs`, `sessions_tool.rs` | Nicht geändert; parallele HTTP-Sessions haben getrennte `ShellRegistry`s und kollidieren nicht bei gleichen Session-Namen; beim geordneten Bridge-Shutdown (`stdin.end()`) beendet `se mcp` über `session.close(CLOSE_GRACE)` eigene Shells sauber. | Bestehende `shell_session_task_*`- & `shell_elevate_task_*`-Tests unverändert; Bridge-Shutdown-Test verifiziert sauberes Aufräumen des Sitzungsordners. |
| **`jobs`, `spool`, `task_view`, `call_mark`** | `cli/mcp/jobs.rs`, `spool.rs`, `task_view.rs`, `call_mark.rs` | Nicht geändert. Die Gate-Sperre liegt als `mcp/sessions.lock` **außerhalb** von `mcp/sessions/` (`Ä-01`), sodass `mcp/sessions/` nach Ende aller Sitzungen vollständig leer bleibt (`test-ai-plugin-task.py:628-630`). `notifications/cancelled` übersetzt `params.requestId` auf die interne `internalId` (`F-01`). | Bestehende `mcp_task_jobs_*`- & `call_mark_tests.rs` unverändert; `test-ai-plugin-task.py:628-630` und neuer Cancel-Mapping-Test in `http-bridge.test.mjs`. |
| **`masks`, `MaskLayer`, `shell_tool_guard`** | `cli/mcp/mask_layer*.rs`, `masks_tool.rs`, `shell_tool_guard.rs` | Nicht geändert. Zufalls-Platzhalter `⟦#…⟧` und `static LOCKED` bleiben streng auf die einzelne HTTP-Session beschränkt. | Bestehende `mask_layer*_tests.rs` & `mask_guard_task_tests.rs` unverändert. |
| **`screen`, `screen_window`, `screen_input`, `tcp_forward`, `apps`, `rdp`, `login`** | `cli/mcp/{screen,tcp,apps,rdp,login}_*.rs` | Nicht geändert. Bei geordnetem Shutdown via `stdin.end()` (Default-Grace `15 000 ms`, `F-02`) laufen `rdp_shutdown::drain()` und `login_shutdown::drain()` in `server.rs:431-432` regulär durch. | Bestehende `screen_tool_tests.rs` & `einrichtung_cli_task_tests.rs` unverändert. |
| **`mcp_launcher`, Generations-Admittance, `UpdateStop`, Auto-Update** | `engine/src/mcp_launcher/`, `cli/mcp/update_stop.rs`, `updater/os/shared/auto.rs` | Nicht geändert. `mcp/sessions.lock` liegt außerhalb von `mcp/sessions/` (`Ä-01`), und `open_session_dir` nutzt blockierendes `lock.lock()` gegen `active_servers()` (`Ä-02`). Endet ein Kindprozess wegen eines Updates, weist `StdioMcpChild` laufende Requests sauber zurück (mit abgebrochenem Retry bei `shutdown()`, `Ä-04`) und startet beim nächsten Aufruf automatisch die neue Generation. | `ai-plugin-task` & `crates-task` prüfen `mcp_launcher`-/`session`-Tests; Bridge-Test prüft Crash-/Exit-Recovery eines Kindprozesses. |
| **HTTP-Bridge-Abwärtskompatibilität** | `GET /health`, `POST/DELETE /mcp`, Auth, Env-Variablen | Alle bisherigen Env-Variablen (`MCP_LISTEN_HOST`, `MCP_LISTEN_PORT`, `SMART_EXPLORER_BIN`, `SMART_EXPLORER_MCP_TOKEN_FILE`) bleiben 1:1 unterstützt; `GET /health` behält `ok` und `childRunning` (bei `prewarmDefault=true` bleibt `__default__` vom TTL-Reaping ausgenommen, `F-03`); `Origin`-Block (`403`), Bearer-Auth (`401`, `timingSafeEqual`), 8-MiB-Limit (`413` mit `Connection: close`, `F-05`), JSON-RPC-Batch (leeres `[]` → `400`/`-32600`, `Ä-04`), `405`, `404` und `DELETE /mcp` (`204`) bleiben erhalten; Aufrufe ohne Session-Header und Rücksendungen von `Mcp-Session-Id: <defaultSessionId>` bleiben stabil auf `__default__` (`Ä-03`). | Automatisierte Bridge-Testsuite deckt jeden HTTP-Statuscode, Header-Fall, `__default__`-Roundtrip und Env-Vertrag ab. |
| **Dateigrößen- & Register-Vertrag (`AGENTS.md`)** | `native/crates/cli/src/cli/mcp/session.rs` (`166` Z.), `docs/tests/register.tsv` | `session.rs` bleibt deutlich unter `500` Zeilen / `50 KiB` (Ziel ~245 Zeilen); jeder neue Rust-Test erhält sofort seine 6-Spalten-Zeile in `docs/tests/register.tsv` (`python3 native/test-register.py` = 0). | Statische Prüfung mit `wc -l -c`, `rustfmt --check` und `python3 native/test-register.py`. |

---

## 5. Detaillierter Meilensteinplan (`M1` bis `M5`)

### M1 — Beseitigung des Parallel-Startup-Race in `native/crates/cli/src/cli/mcp/session.rs` (inkl. Tor-1-Auflagen `Ä-01`, `Ä-02`)

- **Betroffene Dateien:**
  - `native/crates/cli/src/cli/mcp/session.rs` (bestehend: `166` Zeilen / `6 923` Bytes → erwartet ~`250` Zeilen / ~`9,8 KiB`, weit unter 500 Z. / 50 KiB)
  - `docs/tests/register.tsv` (+1 Zeile für neuen deterministischen Parallel-Start-Test)
- **Technische Änderungen:**
  1. Konstanten & statische Synchronisation in `session.rs`:
     - `const SESSIONS_LOCK_FILE: &str = "sessions.lock";` (abgelegt als Geschwisterdatei **neben** `sessions/`, also `<App-Daten>/smart_explorer/mcp/sessions.lock`, gemäß `Ä-01`).
     - `static OPEN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());` (serialisiert parallele Aufrufe innerhalb desselben Prozesses).
     - `static NEXT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);` (garantiert eindeutige Verzeichnisnamen auch bei mehreren Starts in derselben Millisekunde im selben Prozess).
  2. Extraktion einer testbaren Hilfsfunktion `open_session_dir(sessions: &Path) -> Result<(PathBuf, File), String>`:
     - Nimmt `let _process_guard = OPEN_LOCK.lock().unwrap_or_else(|e| e.into_inner());`
     - Ruft `crate::support_dirs::ensure_private_dir(sessions)` auf (legt auch den Elternordner `mcp/` an).
     - Bestimmt `let gate_path = sessions.parent().unwrap_or(sessions).join(SESSIONS_LOCK_FILE);` (`Ä-01`), öffnet und sperrt es exklusiv über `crate::support_dirs::open_private_lock(&gate_path)` + `gate.lock()` (kurzlebige Gate-Sperre über Verzeichnisanlage + Stale-Bereinigung; beim Drop oder Prozessabsturz automatisch freigegeben).
     - Erzeugt eindeutiges Verzeichnis `sessions.join(format!("{}-{:x}-{}", std::process::id(), super::jobs::now_ms(), NEXT_SEQ.fetch_add(1, Ordering::Relaxed)))` via `ensure_private_dir(&directory)`.
     - Öffnet `directory.join(LOCK_FILE)` via `open_private_lock` und erwirbt die exklusive Sperre **blockierend** via `lock.lock()` statt `lock.try_lock()` (`Ä-02`, schützt gegen zeitgleiches `try_lock()`-Probing in `Installation::active_servers()`).
     - Ruft erst **danach** `remove_stale_sessions(sessions)` auf (während `gate` noch gehalten wird: das eigene Verzeichnis und alle lebenden fremden Verzeichnisse besitzen bereits ihre exklusive `session.lock`, während abgestürzte Verzeichnisse mit oder ohne `session.lock` sicher bereinigt werden).
     - Gibt `(directory, lock)` zurück; `gate` und `_process_guard` fallen sofort ab. `sessions/` selbst enthält nach dem Ende aller Sitzungen keine einzige zurückbleibende Datei (`Ä-01`).
  3. `Session::open()` nutzt `open_session_dir(&sessions)?` statt der bisherigen ungeschützten Sequenz (`:34-48`).
  4. **Deterministischer Test in `session.rs` (`mod tests`):**
     - Bestehender Test `mcp_task_only_unlocked_session_directories_are_removed` bleibt unverändert erhalten.
     - Neuer Test `mcp_task_parallel_session_open_preserves_every_live_directory`: verwendet `let sessions = root.path().join("sessions");` (sodass `sessions.lock` isoliert unter `root.path()` liegt, `Ä-01`), startet `12` parallele Threads über eine `std::sync::Barrier`, die in `8` Runden gleichzeitig `open_session_dir(&sessions)` aufrufen, während zugleich verwaiste Verzeichnisse (mit ungesperrtem `session.lock` und ohne `session.lock`) im selben `sessions`-Ordner liegen; prüft, dass (a) alle `12` lebenden `open_session_dir`-Aufrufe jeder Runde erfolgreich sind, (b) alle `12` erzeugten Verzeichnisse und `session.lock`-Dateien nach der Runde noch existieren und paarweise verschieden sind, (c) verwaiste Verzeichnisse entfernt wurden, und (d) nach dem Freigeben und Entfernen aller Sitzungsordner `sessions` selbst vollständig leer ist (`!sessions.read_dir().next().is_some()`, `Ä-01`).
     - Registrierung in `docs/tests/register.tsv` im exakten 6-Spalten-Schema (`native/crates/cli/src/cli/mcp/session.rs\tmcp_task_parallel_session_open_preserves_every_live_directory\tbehalten\tK3\t…\tai-plugin-task,crates-task`).
- **Akzeptanzsignal M1:** `cargo check --workspace --all-targets` (Linux und `x86_64-pc-windows-gnu`), `rustfmt --check`, `python3 native/test-register.py` = 0, und neuer Parallel-Test in `ai-plugin-task` grün.

---

### M2 — Versionierte, modulare Multi-Session MCP-HTTP-Bridge (`native/mcp-http-bridge/`, inkl. `Ä-03`, `Ä-04`, `F-01`, `F-02`, `F-03`, `F-05`)

- **Neue Dateien (alle zero-dependency Node.js >= 20 ESM, jeweils < 300 Zeilen, frei von privaten/hostspezifischen Pfaden):**
  1. `native/mcp-http-bridge/stdio-child.mjs`
  2. `native/mcp-http-bridge/session-pool.mjs`
  3. `native/mcp-http-bridge/http-bridge.mjs`

- **Verbindlicher Detailvertrag für `stdio-child.mjs` (`StdioMcpChild`):**
  1. **Konfiguration je Instanz:** `{ seBin, sessionLabel, requestTimeoutMs, shutdownGraceMs, childEnv, preserveXdg, clientInfo }`.
  2. **Saubere Kind-Umgebung:** Erbt `process.env` (oder optional übergebenes `childEnv` für isolierte Tests), entfernt stets `SMART_EXPLORER_MCP_TOKEN` und `SMART_EXPLORER_MCP_TOKEN_FILE`, sowie im Standardbetrieb (`preserveXdg !== true`) `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` (exakte Parität zur Bestands-Bridge, ohne hartkodiertes `HOME=/root` oder `USER=root`).
  3. **Kaltstart, `initialize`-Handshake & Retry-Abbruch (`Ä-04`):**
     - `ensureStarted(clientInfoOverride)` prüft sofort `if (this.closing) throw new Error(...)`, ist idempotent und dedupliziert parallele Erstaufrufe derselben Session über genau eine `this.initPromise`.
     - Reicht sanitiertes `clientInfoOverride` (`{ name, version }` als nicht-leere Strings) beim stdio-`initialize` an `se mcp` weiter, sonst `{ name: 'smart-explorer-http-bridge', version: '2.0.0' }`.
     - Verwendet intern `protocolVersion: '2025-03-26'` für das stdio-`initialize` mit `rmcp` und sendet danach `notifications/initialized`.
     - **Kaltstart-Resilienz ohne Orphan-Prozesse (`Ä-04`):** Bricht der Kindprozess beim allerersten `initialize` ab, bevor `initResult` empfangen wurde (und ohne `this.closing`), erfolgt genau **ein** automatischer Neuversuch nach 75 ms über einen abbrechbaren Timer (`this.retryTimer` + `this.cancelRetry`). Unmittelbar **vor jedem `spawn()`** wird erneut `if (this.closing) throw ...` geprüft, und `shutdown()` bricht einen laufenden Retry-Timer sofort ab, sodass nach `shutdown()` niemals ein verwaister `se mcp`-Kindprozess gestartet wird.
  4. **Robuste Ein-/Ausgabe, `'close'`-Drain & `notifications/cancelled`-Mapping (`F-01`, `F-03`):**
     - `proc.stdin.on('error', ...)` fängt `EPIPE` / geschlossene Pipes ab, damit ein sterbender Kindprozess niemals eine unbehandelte Node-Exception wirft.
     - Bei `stdin.write(...)` Fehler → zugehörigen `pending`-Eintrag sofort mit Fehler abweisen.
     - `this.pending` speichert `{ resolve, reject, timer, clientId }`. Trifft `notifications/cancelled` mit `params.requestId` ein (`F-01`), wird `requestId` über die passenden aktiven `pending`-Einträge (Vergleich über strikte Gleichheit `entry.clientId === requestId`) auf die zugehörige `internalId` übersetzt, bevor `_rawNotify('notifications/cancelled', ...)` gesendet wird (unbekannte/bereits abgeschlossene `requestId` wird still verworfen).
     - `rl.close()` wird beim Abschluss garantiert aufgerufen. Das Ablehnen verbleibender `pending`-Einträge und Zurücksetzen von `proc`/`initPromise`/`initResult` erfolgt am `'close'`-Ereignis (bzw. `'error'`), nachdem `stdout` vollständig ausgelesen ist (`F-03`).
     - `stderr` wird zeilenweise mit `[smart-explorer-mcp:<sessionLabel>]` geloggt.
     - Ignoriert nicht-JSON-Zeilen und Server-Notifications auf `stdout` ohne Absturz; korreliert JSON-RPC-Antworten über interne numerische `id`s.
  5. **RPC-Behandlung (`handleRpc(msg)`, `Ä-04`):**
     - **Zuerst** validieren (vor `ensureStarted()`!): Ist `msg` kein Nicht-Array-Objekt oder fehlt `typeof msg.method === 'string' && msg.method.length > 0` → JSON-RPC `-32600` ohne Kindprozess-Start.
     - Request vs. Notification: Hat `msg` kein eigenes Feld `id` oder `msg.id === undefined` → Notification (`notifications/initialized` wird ohne Kind-Start geschluckt oder nach Start ignoriert; sonstige Notifications wie `notifications/cancelled` nur an laufendes Kind weiterleiten, Rückgabe `null` → HTTP `202`). Hat `msg` ein Feld `id`, muss es `string` oder endliche `number` sein (wie `0` oder `""`); `id: null` oder ungültiger Typ (`boolean`, `object`, `NaN`) → JSON-RPC `-32600` mit `id: null` ohne Kind-Start (`Ä-04`).
     - `initialize`: ruft `await this.ensureStarted(sanitizeClientInfo(msg.params?.clientInfo))`, antwortet mit `initResult` und verhandelter `protocolVersion` (`2024-11-05`, `2025-03-26`, `2025-06-18`, `2025-11-25`, sonst `initResult.protocolVersion || '2025-03-26'`).
     - `ping`: ruft `await this.ensureStarted()`, antwortet `{}`.
     - Alle übrigen Methoden (`tools/list`, `tools/call`, `tasks/get`, `tasks/cancel`, …): `await this.ensureStarted()`, Weiterleitung per `_rawCall(method, msg.params, msg.id)`. Rückgabe `{ ...resp, jsonrpc: '2.0', id: msg.id }`.
  6. **Geordneter gestufter Shutdown (`shutdown(reason)`, `Ä-04`, `F-02`):**
     - Idempotent (`this.shutdownPromise`, setzt `this.closing = true`, bricht etwaigen `this.retryTimer` sofort ab).
     - Weist offene `pending`-Requests ab (`smart-explorer session closed (${reason})`).
     - Stufe 1: schließt `proc.stdin.end()` (löst in `se mcp` reguläres EOF → `session.close(CLOSE_GRACE)` → Abbruch laufender Jobs, Schließen eigener Shells, Löschen des Sitzungsordners, `rdp_shutdown::drain()`, `login_shutdown::drain()` aus!).
     - Stufe 2: endet der Prozess nicht innerhalb `shutdownGraceMs` (Default `15 000` ms gemäß `F-02`, deckt `CLOSE_GRACE = 10 s` + `CLOSE_WAIT = 5 s` ab), sendet `SIGTERM` — unter `process.platform !== 'win32'` mit `detached: true` via `process.kill(-proc.pid, 'SIGTERM')` (abgesichert per `try/catch` gegen `ESRCH`), unter Windows `proc.kill('SIGTERM')` (`Ä-04`).
     - Stufe 3: endet er nicht innerhalb weiterer `min(shutdownGraceMs, 5000)` ms, sendet `SIGKILL` (gleicher Plattform-Guard + `try/catch`).
     - Bereinigt Timer (`unref()`), `rl.close()`, Zustand.

- **Verbindlicher Detailvertrag für `session-pool.mjs` (`SessionPool`):**
  1. **Session-Header-Validierung (`validateSessionHeaderValue(raw)`, `F-05`):**
     - Unterstützt sowohl `string` als auch `string[]` sowie Node-kommagefaltete Mehrfach-Header (`"id1, id1"` → identische Teile deduplizieren; `"id1, id2"` oder Komma innerhalb eines Werts → ablehnen).
     - Jeder gültige Wert muss nach `.trim()` Länge `1..128` haben und ausschließlich sichtbares ASCII ohne Komma `/^[\x21-\x2b\x2d-\x7e]{1,128}$/` enthalten (entspricht MCP Streamable HTTP Spec `0x21..=0x7E` minus mehrdeutigem Header-Trennkomma; verhindert CRLF-/Header-Injection und Speicher-DoS).
     - Bei ungültigem Wert → `InvalidSessionHeaderError` → HTTP `400 Bad Request` mit JSON-RPC `-32600`.
  2. **Deterministische Session-Key-Auflösung (`resolveSessionTarget(headers, parsedBody)`, `Ä-03`):**
     - Präzedenz (höchste zuerst):
       1. `x-ch-agent-session-id` → `{ poolKey: "ch:<val>", responseSessionId: "<val>", explicit: true }`
       2. `mcp-session-id`:
          - **Wenn `<val> === this.defaultSessionId` (`Ä-03`):** `{ poolKey: "__default__", responseSessionId: this.defaultSessionId, explicit: false }` (verhindert Session-Split bei Rücksendung des Default-Headers!).
          - **Sonst:** `{ poolKey: "mcp:<val>", responseSessionId: "<val>", explicit: true }`
       3. `x-hub-gateway-session` → `{ poolKey: "gw:<val>", responseSessionId: "<val>", explicit: true }`
       4. Kein Header vorhanden, aber Request (oder Batch-Element) hat `method === 'initialize'` → frisch gemintete UUID `u = crypto.randomUUID()` → `{ poolKey: "mcp:<u>", responseSessionId: "<u>", explicit: true, minted: true }`
       5. Kein Header vorhanden und kein `initialize` → `{ poolKey: "__default__", responseSessionId: this.defaultSessionId, explicit: false }`
     - **Sicherheit gegen Session-Aliasing:** Durch `ch:` / `mcp:` / `gw:` Präfixe und strikte Präzedenz von `X-CH-Agent-Session-Id` über `Mcp-Session-Id` können zwei verschiedene CH-Agent-Sessions niemals denselben Pool-Slot teilen, selbst wenn ein Proxy denselben `Mcp-Session-Id`-Header sendet.
  3. **Vorab-Validierung, atomare Belegung, `inFlight`-Schutz & Pool-Limit (`Ä-04`):**
     - `execute(headers, parsedBody)` validiert **zuerst** (vor jeder Pool-Mutation, vor `reapIdle` und vor LRU-Verdrängung!):
       - Die JSON-RPC-Top-Level-Hülle: `parsedBody` muss entweder ein Nicht-Array-Objekt oder ein **nicht-leeres** Array sein; leeres Array `[]` oder Primitivwert/`null` liefert sofort HTTP `400` mit `{ jsonrpc: "2.0", id: null, error: { code: -32600, message: "Invalid JSON-RPC request" } }` (`Ä-04`).
       - Die Session-Header via `resolveSessionTarget(headers, parsedBody)` (wirft bei ungültigem Header `InvalidSessionHeaderError` → HTTP `400`).
     - Danach synchron **vor jedem `await`**:
       - Existiert `poolKey` bereits in `this.sessions`: `entry.inFlight += 1`, `entry.lastUsedAt = now()`.
       - Existiert `poolKey` noch nicht:
         - Falls `this.sessions.size >= this.maxSessions`:
           1. Führe `reapIdle(now)` aus (entfernt abgelaufene sowie bereits beendete inaktive Sessions).
           2. Falls immer noch `>= this.maxSessions`: suche die **inaktive** Session (`entry.inFlight === 0 && entry.child.pendingCount === 0`) mit dem kleinsten `entry.lastUsedAt` (zuerst unter nicht-`__default__` Sessions, falls keine vorhanden auch `__default__`).
           3. Entferne genau diese eine LRU-Session aus `this.sessions`, füge `victim.child` in `this.draining` ein und starte asynchron `victim.child.shutdown('lru_evicted').finally(() => this.draining.delete(victim.child))`.
           4. Existiert **keine einzige** inaktive Session (alle `maxSessions` Slots führen gerade aktive Requests aus): wirf `PoolCapacityError` → HTTP `503 Service Unavailable`, Header `Retry-After: 2`, JSON-RPC `{ code: -32000, message: ... }`. Laufende Requests werden **niemals** abgebrochen!
         - Lege neuen `SessionEntry` (`{ poolKey, responseSessionId, child, createdAt, lastUsedAt, inFlight: 1 }`) synchron in `this.sessions` ab.
     - Führe Request (einzeln oder Batch) aus; im `finally`-Block `entry.inFlight -= 1` und `entry.lastUsedAt = now()`.
     - **Batch-Konsistenz:** Ein JSON-RPC-Batch in einem HTTP-POST läuft vollständig auf demselben `SessionEntry`.
  4. **Idle-Reaper (`F-03`):**
     - Intervall `reaperIntervalMs` (Standard `60_000` ms, `.unref()`).
     - `reapIdle(now)` prüft alle Sessions mit `inFlight === 0 && child.pendingCount === 0`:
       - Tote Nicht-`__default__`-Slots (`!entry.child.isRunning()`, unabhängig von `hasStartedOnce`) werden sofort geräumt (`F-03`).
       - Abgelaufene Sessions (`(now - entry.lastUsedAt) >= idleTtlMs`) werden geräumt und geordnet beendet — **ausgenommen** `poolKey === '__default__'` solange `this.prewarmDefault === true`, damit `GET /health` `childRunning` im regulären Betrieb stabil `true` bleibt (LRU-Verdrängung von `__default__` unter Volllast bleibt erlaubt, `F-03`).
  5. **Explizites Session-Ende (`deleteSession(headers)` für `DELETE /mcp`, `Ä-03`, `Ä-04`):**
     - Validiert Header analog `resolveSessionTarget` (ohne `initialize`-Minting). Ungültige Header → `400`.
     - Ist eine explizite Session (`explicit: true`) im Pool vorhanden: entfernt sie aus `this.sessions`, trägt `entry.child` bis zum Abschluss in `this.draining` ein (`Ä-04`) und wartet auf `entry.child.shutdown('session_deleted')`; gibt `{ deleted: true }`.
     - Fehlt ein Session-Header, ist die Session unbekannt oder verweist auf `__default__` (`explicit: false`, `Ä-03`): idempotentes `{ deleted: false }` → HTTP `204`.
  6. **Gesamt-Shutdown (`shutdownAll(reason)`):**
     - Stoppt Reaper-Intervall, leert `this.sessions`, wartet per `Promise.allSettled` auf `shutdown(reason)` aller aktiven und aller im `draining`-Set befindlichen Kinder.
  7. **Status-Snapshot (`stats()` für `GET /health`):**
     - Liefert `{ childRunning: runningChildren > 0, activeSessions, runningChildren, drainingChildren, maxSessions, idleTtlMs }`. (Keine Session-IDs oder Geheimnisse im unauthentifizierten `/health`-Endpunkt!)

- **Verbindlicher Detailvertrag für `http-bridge.mjs` (`Ä-04`, `F-02`, `F-05`):**
  - Exportiert `createBridgeServer(options)` (zur direkten Nutzung in automatisierten Tests ohne Port-Konflikte) sowie `loadConfigFromEnv(env)`.
  - Node-20-kompatibler Direktstart-Guard über `fs.realpathSync(fileURLToPath(import.meta.url)) === fs.realpathSync(process.argv[1])` (`Ä-04`, kein `import.meta.main`).
  - Umgebungsvariablen (100 % abwärtskompatibel zur bestehenden Systemd-Unit):
    - `MCP_LISTEN_HOST` (Standard `127.0.0.1`)
    - `MCP_LISTEN_PORT` (Standard `19879`)
    - `SMART_EXPLORER_MCP_TOKEN_FILE` (Standard: `mcp.token` neben `http-bridge.mjs`, aufgelöst über `import.meta.url` — kein hartkodierter Serverpfad!)
    - `SMART_EXPLORER_BIN` (Standard `se`)
    - `MCP_MAX_SESSIONS` (Standard `16`, geklemmt auf `1..64`)
    - `MCP_SESSION_IDLE_MS` (Standard `1800000` = 30 min, min `1000`)
    - `MCP_REAPER_INTERVAL_MS` (Standard `60000` = 1 min, min `250`)
    - `MCP_REQUEST_TIMEOUT_MS` (Standard `180000` = 3 min, min `1000`)
    - `MCP_SHUTDOWN_GRACE_MS` (Standard `15000` = 15 s gemäß `F-02`, min `200`)
    - `MCP_PREWARM_DEFAULT` (Standard `true`; mit `0`/`false` abschaltbar, z. B. für isolierte Tests)
  - Sicherheitsprüfungen in unveränderter Reihenfolge auf `/mcp`: `Origin`-Verbot (`403`) → Timing-Safe-Bearer-Auth (`401`) → `DELETE` (`204`/`400`) → nur `POST` (`405`, `Allow: POST, DELETE`) → Body-Limit 8 MiB (`413` mit `Connection: 'close'` und `req.destroy()` im `res.end`-Callback, `F-05`) → JSON-Parse (`400`, `-32700`) → `pool.execute(...)` (`200`/`202`/`400`/`503`/`500`) mit `Mcp-Session-Id`-Response-Header.
  - Saubere Signalbehandlung (`SIGTERM`, `SIGINT`): verhindert Mehrfach-Ausführung, schließt HTTP-Server inkl. `server.closeIdleConnections?.()` (`F-02`), ruft `await pool.shutdownAll('signal')`, beendet mit Exitcode `0`.

---

### M3 — Automatisierte Testsuite (`native/mcp-http-bridge/http-bridge.test.mjs`) & Integration in `native/test-ai-plugin-task.py` (inkl. `Ä-03`, `Ä-04`, `F-01`, `F-04`, `F-05`)

- **Neue Testdatei:** `native/mcp-http-bridge/http-bridge.test.mjs` (Node-eigenes `node:test` + `node:assert/strict`, zero external npm deps!).
- **Verbindliche Testfälle (alle auf isolierten Ephemeral-Ports `127.0.0.1:0` und temporären Verzeichnissen mit vollständig isolierten `HOME`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `F-04`; berühren niemals produktive Dienste oder Daten):**
  1. **Parallel-Multi-Session-`WorkRoot`-Isolation gegen echtes `se mcp` (Kernnachweis):**
     - Startet die Bridge gegen das lokale Entwicklungs-/Test-`se`-Binary (`TEST_SE_BIN`, gebunden an den gebauten Kandidaten).
     - Erstellt zwei isolierte Arbeitsordner `rootA` (mit `marker.txt = "FROM_A"`, `only_a.txt`) und `rootB` (mit `marker.txt = "FROM_B"`, `only_b.txt`).
     - Führt **parallel** (`Promise.all`) zwei MCP-Sessions (`X-CH-Agent-Session-Id: sess-alpha` und `X-CH-Agent-Session-Id: sess-beta`) aus:
       - Session Alpha setzt `root({ action: "set", target: rootA })`, Session Beta setzt gleichzeitig `root({ action: "set", target: rootB })`.
       - In mehreren verschachtelten parallelen Runden prüfen beide Sessions `root({ action: "show" })`, `list({ target: "." })`, `read({ target: "marker.txt" })`, `write({ target: "written.txt", content: "alpha"/"beta" })` — Alpha sieht ausschließlich `rootA` und `"FROM_A"`, Beta ausschließlich `rootB` und `"FROM_B"`.
       - Session Beta ruft `root({ action: "clear" })` auf → Session Alpha behält weiterhin `rootA` und liest `marker.txt` erfolgreich; Session Beta weist relative Pfade wieder ab.
       - Session Beta wird per `DELETE /mcp` beendet → Session Alpha arbeitet ungestört weiter und behält ihr `WorkRoot`!
  2. **Header-Präzedenz, `__default__`-Roundtrip & Anti-Aliasing (`Ä-03`, `F-05`):**
     - Zwei parallele Anfragen mit **identischem** `Mcp-Session-Id: shared-gw`, aber unterschiedlichem `X-CH-Agent-Session-Id` (`ch-1` vs. `ch-2`) landen in strikt getrennten Kindprozessen und getrennten `WorkRoot`s.
     - Standard-Streamable-HTTP-Clients (`initialize` ohne Header → Bridge vergibt eindeutige `Mcp-Session-Id` je Client, inkl. `clientInfo`-Weitergabe) bleiben vollständig isoliert.
     - Zustandslose Aufrufe ohne Session-Header (`tools/list`, `root set`) landen auf `__default__`; sendet der Client die empfangene `Mcp-Session-Id: <defaultSessionId>` beim Folgeaufruf zurück, bleibt er auf **demselben** `__default__`-Prozess und behält sein `WorkRoot` (`Ä-03`).
     - Ungültige Session-Header (CR/LF, Leerzeichen, widersprüchliche kommagetrennte Mehrfach-Header `a, b`, > 128 Zeichen) liefern HTTP `400`, ohne einen Slot anzulegen oder eine Session zu verdrängen (`Ä-04`, `F-05`).
  3. **Concurrency-Deduplizierung je Session:**
     - 5 parallele Erstaufrufe auf dieselbe neue `X-CH-Agent-Session-Id` starten exakt **1** Kindprozess (keine doppelten Spawns).
  4. **Pool-Limit, LRU-Verdrängung, In-Flight-Schutz & Cancel-Mapping (`Ä-04`, `F-01`):**
     - Bei `maxSessions = 2`: zwei inaktive Sessions + dritte neue Session → älteste inaktive Session (LRU) wird sauber verdrängt und beendet; die neuere bleibt aktiv.
     - Sind alle `maxSessions = 2` Sessions gleichzeitig aktiv in-flight (über deterministischen Fake-Stdio-MCP-Child mit verzögerter Antwort): dritte Session erhält sauber HTTP `503` + `Retry-After` + JSON-RPC `-32000`; keiner der beiden laufenden Requests wird abgebrochen!
     - `notifications/cancelled` mit Client-`requestId` (z. B. `"req-slow-1"`) wird vom Fake-Stdio-Child exakt mit der umgeschriebenen `internalId` des laufenden Requests empfangen (`F-01`).
  5. **Idle-Reaper, `DELETE /mcp`, Prewarm-Schutz, Retry-Abbruch & Child-Crash-Recovery (`Ä-04`, `F-03`):**
     - Mit kurzem `idleTtlMs` und `reaperIntervalMs` im Test: ungenutzte explizite Session wird nach Ablauf automatisch beendet (`activeSessions` sinkt, Kindprozess stirbt sauber); bei `prewarmDefault: true` bleibt `__default__` erhalten (`childRunning: true`, `F-03`).
     - `DELETE /mcp` beendet den Ziel-Kindprozess sofort und idempotent (`204`), auch bei laufendem Request.
     - Abbruch während Kaltstart-Retry (`shutdown()` in der Retry-Pause) hinterlässt keinen verwaisten Kindprozess (`Ä-04`).
     - Stirbt ein Kindprozess unerwartet (Crash / Update-Stopp), scheitert ein laufender Call sofort mit Fehler statt zu hängen, und der nächste Aufruf derselben Session startet transparent ein frisches Kind.
  6. **HTTP-Sicherheits- und Kompatibilitätsverträge (`Ä-04`, `F-05`):**
     - `GET /health` ohne Auth liefert `{ ok: true, childRunning, activeSessions, runningChildren, drainingChildren, maxSessions, idleTtlMs }`.
     - Fehlender/falscher Bearer-Token → `401`; gesetzter `Origin`-Header → `403`; falsche Route → `404`; `GET /mcp` → `405`; Body > 8 MiB → `413` (`F-05`); kaputtes JSON → `400` (`-32700`); leeres JSON-RPC-Batch `[]` und ungültiges `id: null` → `400` (`-32600`, ohne Kind-Start, `Ä-04`); gültiger JSON-RPC-Batch (inkl. `id: 0` und `id: ""`) funktioniert.
- **Integration in Remote-Suite (`native/test-ai-plugin-task.py`, `F-04`):**
  - In `stage_unit` (oder eigenem Check): Aufruf von `python native/test-register.py` als regulärer Pflicht-Check (damit `ai-plugin-task.yml` auch die Register-Integrität abdeckt).
  - In `stage_mcp`: Aufruf von `node --test native/mcp-http-bridge/http-bridge.test.mjs` mit `TEST_SE_BIN=<gebautes dev-se>` als Pflicht-Check (`shutil.which("node")` ist Pflicht, kein stiller Skip, `F-04`; Node 22 ist in `.github/workflows/ai-plugin-task.yml:70-73` auf Linux und Windows fest installiert).

---

### M4 — Dokumentation & Oberflächen-Abgleich (inkl. `F-07`)

- **Betroffene Dokumente:**
  - `docs/AI_AGENT_PLUGIN.md`:
    - Zeile `:240` (`<pid>-<zeit>/` → `<pid>-<zeit>-<nr>/`, `F-07`) sowie Hinweis auf `mcp/sessions.lock` neben `mcp/sessions/`.
    - Neuer knapper Abschnitt „HTTP-Bridge für parallele MCP-Sessions (`native/mcp-http-bridge/`)“ — beschreibt das Prozess-pro-Session-Modell, Header-Präzedenz (`X-CH-Agent-Session-Id` > `Mcp-Session-Id` > `X-Hub-Gateway-Session` > gemintete `initialize`-UUID > `__default__`), Pool-Limit/Idle-Reaper/`DELETE`, Env-Konfiguration und den Hinweis, dass ein vorgeschalteter Multi-Agent-Gateway einen sitzungsspezifischen Header weiterreichen muss.
  - `docs/oberflaechen/dateisuche.md`: Zeile `Arbeitsziel` unter `MCP se mcp` um den Hinweis auf Multi-Session-Isolation über die HTTP-Bridge und parallele `Session::open()`-Sicherheit ergänzen.
  - `docs/ARCHITEKTUR.md`: Zeile „KI-Agenten (MCP-Server, Plugins)“ um `native/mcp-http-bridge/` (Multi-Session-HTTP-Bridge) ergänzen.
- **Hygiene-Regel (`AGENTS.md:141, 145`):** Kontext- und Stale-Check nach den Doku-Änderungen; keine benutzer- oder hostspezifischen Pfade, Gerätenamen, Token oder UUIDs in den committed Dateien.

---

### M5 — Lokale Vorprüfung, Tor 2, Remote-CI-Suite, Release und Live-Rollout (inkl. `F-04`, `F-06`)

1. **Lokale Vorprüfung (gemäß `AGENTS.md`-Ausnahme vom 2026-11-28, niedrige Priorität `nice -n 15 ionice -c3`, Zielordner `/var/tmp/se-local-check`, ohne Produktivdienste zu berühren):**
   - `rustfmt --check --edition 2021 native/crates/cli/src/cli/mcp/session.rs`
   - `python3 native/test-register.py`
   - `cargo check --workspace --all-targets` (Linux und `x86_64-pc-windows-gnu`)
   - Gezielter Testlauf für `session.rs`: `cargo test -p smart_explorer_cli --lib mcp::session` sowie gezielter Bau des Entwicklungs-`se` nach `/var/tmp/se-local-check/debug/se`
   - Vollständiger Bridge-Testlauf: `TEST_SE_BIN=/var/tmp/se-local-check/debug/se node --test native/mcp-http-bridge/http-bridge.test.mjs` (`F-04`, streng isolierte Temp-Umgebung)
   - Graphify-Root-Refresh gemäß `AGENTS.md:231-232` (wegen Änderung in `native/crates/`).
2. **Tor 2 (Phase 5):** Frischer unabhängiger Sub-CH-Agent auf `agy / gemini-4-carbon` (`high`) prüft den vollständigen Diff gegen diesen Action Plan (inkl. Einarbeitung aller Tor-1-Auflagen `Ä-01`–`Ä-04` und Umsetzungsvorgaben `F-01`–`F-07`) sowie sämtliche protokollierten Abweichungen `A-01..An` und erstellt `vier-augen-umsetzung-review.md`. Bei Befunden: Behebung und erneuter Tor-2-Durchgang.
3. **Commit & Push + eine vollständige Remote-CI-Suite (`F-04`, `AGENTS.md:90, 130`):**
   - Geordnete Meilenstein-Commits auf `main` pushen.
   - Genau eine passende Remote-Task-Suite auslösen: `.github/workflows/ai-plugin-task.yml` mit der vollständigen `main`-SHA (deckt Linux + Windows `stage_build`, `stage_unit` inkl. `mcp_task_`/`cli::` + `test-register.py`, `stage_mcp` inkl. `http-bridge.test.mjs` gegen das frisch gebaute `se`, SSH/Share/Plugin-E2E sowie Android-Build ab; Timeout 300 Min.).
4. **Terminales Remote-Release (gemäß `AGENTS.md` Pflicht bei nativer Rust-Änderung):**
   - Nach grüner Remote-Suite genau einmal `.github/workflows/release.yml` mit der vollständigen `main`-SHA auslösen und alle 28 Release-Assets + `releases/latest/download/version.txt` verifizieren (Statusabfrage höchstens alle 30 Min. nach `AGENTS.md:108`).
5. **Produktives Live-Rollout & Live-Verifikation (`F-06`):**
   - Backup der bestehenden Produktions-Bridge außerhalb des Repos sichern.
   - Nach abgeschlossenem Release die lokale `se`-Installation des Hosts regulär auf das neue Release aktualisieren (`F-06`), damit auch `R-01` (`session.rs`) produktiv aktiv ist.
   - Die abgenommenen Dateien (`http-bridge.mjs`, `session-pool.mjs`, `stdio-child.mjs`) atomar ins Dienstverzeichnis ausrollen (Token-Datei und Systemd-Unit unberührt lassen).
   - Regulärer Dienst-Neustart über `systemctl restart` + Prüfung des Dienststatus (`ActiveState=active`, `SubState=running`), `GET /health`, sowie ein echter Live-Parallel-Multi-Session-Test gegen den laufenden Loopback-Endpunkt (zwei parallele Sessions mit zwei isolierten Temp-Ordnern als `WorkRoot`, anschließendes sauberes `DELETE /mcp` und Entfernung der Temp-Ordner).

---

## 6. Abweichungsregister (`A-01..An`)

*(Während Phase 4 vollständig protokolliert; für die Einzelprüfung in Tor 2.)*

| ID | Meilenstein | Datei | Abweichung vom freigegebenen Plan | Begründung & Zerstörungsfreiheits-Bewertung |
|---|---|---|---|---|
| `A-01` | M2 | `native/mcp-http-bridge/{stdio-child.mjs,session-pool.mjs,http-bridge.mjs}` | Optionale Konstruktor-/Server-Optionen `seArgs` (Standard `['mcp']`), `coldStartRetryDelayMs` (Standard `75`), `logger` (Standard `console`), `now` (Standard `Date.now`) und `childFactory` ergänzt. | Ermöglicht deterministische Fake-Child- und Fake-Clock-Tests in `http-bridge.test.mjs` ohne externe Abhängigkeiten und ohne Änderung der Produktions-Defaults (`se mcp`, `75 ms`). |
| `A-02` | M2 | `native/mcp-http-bridge/http-bridge.mjs` (`close()`) | Reihenfolge beim Server-Shutdown gegenüber der knappen Plan-Aufzählung präzisiert: `server.close()` + `server.closeIdleConnections?.()` anstoßen, dann `await pool.shutdownAll(reason)`, dann `server.closeAllConnections?.()`, dann `await serverClosed`. | Verhindert einen Shutdown-Deadlock, falls beim `SIGTERM` gerade ein HTTP-`POST` auf eine langsame Kind-Antwort wartet: `pool.shutdownAll()` beendet zuerst laufende Kind-Requests, damit `server.close()` anschließend deterministisch abschließt. |
| `A-03` | M2 / M3 | `native/mcp-http-bridge/{session-pool.mjs,http-bridge.mjs}` | `validateTopLevelEnvelope()` prüft bei einzelnen Nicht-Batch-JSON-RPC-Objekten bereits vor `_acquireEntry()` die Gültigkeit von `id` (falls vorhanden) und `method` (nicht-leerer String) und liefert HTTP `400` + JSON-RPC `-32600` (mit Echo einer gültigen `id`, sonst `null`). | Setzt M3 Punkt 6 (`id: null` → HTTP `400` / `-32600`) exakt um und verhindert zusätzlich jede Pool-Slot-Belegung oder LRU-Verdrängung bei ungültigen Einzelanfragen; Batch-Elemente werden weiterhin JSON-RPC-2.0-konform in `StdioMcpChild.handleRpc` geprüft. |
| `A-04` | M2 | `native/mcp-http-bridge/http-bridge.mjs` (`readBoundedBody`) | Bei Überschreitung von `MAX_BODY_BYTES` (8 MiB) zusätzlich `req.pause()` aufgerufen, bevor `413` + `Connection: close` + `req.destroy()` im `res.end`-Callback ausgeführt wird. | Stoppt sofort das weitere Einlesen zu großer Request-Streams vor dem Abschluss der 413-Antwort; rein stabilisierend ohne Protokolländerung. |
| `A-05` | M2 | `native/mcp-http-bridge/stdio-child.mjs` (`_spawnAndInit`, `ensureStarted`) | Bei einer JSON-RPC-Fehlerantwort oder Exception auf das interne `initialize` bereinigt `detachFailedInit()` `rl.close()`, Prozess-Referenzen und `killProcessTree(proc, 'SIGTERM')`; `this.starting` schützt `this.initPromise` über das gesamte Kaltstart-Retry-Fenster (Tor-2-Runde-1-Nachbesserung `B-01`). | Garantiert sofortige Ablösung fehlgeschlagener Prozesse ohne Orphan-Spawns und bewahrt die `initPromise`-Deduplizierung auch während der 75-ms-Retry-Pause. |
| `A-06` | M2 | `native/mcp-http-bridge/{stdio-child.mjs,session-pool.mjs,http-bridge.mjs}` | `stdio-child.mjs`, `session-pool.mjs` und `http-bridge.mjs` liegen leicht über der groben Zielangabe „jeweils < 300 Zeilen“ aus M2 (alle < 500 Zeilen / < 50 KiB). | Resultat der sauber eingearbeiteten Tor-1-Auflagen (`Ä-03`, `Ä-04`, `F-01`, `F-02`, `F-03`, `F-05`) sowie Tor-2-Runde-1-Nachbesserung (`B-01`, `B-03`); alle Dateien bleiben klar modular und weit unter dem verbindlichen Repository-Grenzwert. |
| `A-07` | M3 / M4 | `docs/AI_AGENT_PLUGIN.md:243`, `native/test-ai-plugin-task.py:174` | Veralteten Pfad `native/src/cli/mcp/spool.rs` → `native/crates/cli/src/cli/mcp/spool.rs` in der geänderten Doku-Zeile sowie Kommentar `# 27+ mcp_task_ tests exist` in `test-ai-plugin-task.py` mitkorrigiert (Tor-2-Befund `B-05` / `U-02`). | Korrigiert unmittelbar angrenzenden Doku-/Kommentar-Drift ohne Funktionsänderung. |
| `A-08` | M2 / M3 | `native/mcp-http-bridge/{http-bridge.mjs,stdio-child.mjs,http-bridge.test.mjs}`, `native/test-ai-plugin-task.py` | Windows-CI-Nachbesserung nach Run `47657934995` (`suite (windows-2025)` Timeout in `http-bridge.test.mjs`): (1) `http-bridge.mjs` prüft `Content-Length > 8 MiB` vorab; (2) `stdio-child.mjs` zerstört Kind-Stdio-Streams (`stdin`/`stdout`/`stderr`) + `proc.unref?.()` bei `finalize`/`shutdown`, damit unter Windows keine vererbten Pipe-Handles die Node-Event-Loop offenhalten; (3) `http-bridge.test.mjs` bricht den `413`-Test bei `'close'` ohne Antwort sauber ab statt `ECONNRESET` endlos hängen zu lassen und ersetzt feste `setTimeout`-Sleeps durch `waitForSpawnCount`; (4) `test-ai-plugin-task.py` übergibt `--test-timeout=60000` und sichert partielle Logs bei `TimeoutExpired`. | Behebt den auf `windows-2025` aufgetretenen Hänger ohne Protokollbruch; `413`-Schutz, `Connection: close` und alle Linux-/Windows-Verträge bleiben voll erhalten. |
| `A-09` | M2 | `native/mcp-http-bridge/http-bridge.mjs` (`sendPayloadTooLarge`) | Nachweis in Run `47667476407` (`suite (windows-2025)`: 37/38 grün, einziger Fehler `read ECONNRESET` im `413`-Test): Node-22-`resOnFinish` ruft bei `res.end()` mit `!req.complete` synchron `socket.destroy()` auf, was unter Winsock bei noch ankommenden Request-Bytes ein sofortiges TCP-`RST` erzeugt. `sendPayloadTooLarge()` leert `chunks`, flusht `413` + `Content-Length` + `Connection: close` per `res.write()`, verbraucht verbleibende Bytes speicherfrei über `req.resume()` (hart begrenzt auf `2 MiB` bzw. `250 ms` `.unref()`) und ruft `res.end()` erst nach `req.complete`/`close`/Grenze auf. | Garantiert RST-freie Zustellung der vollständigen `413`-Antwort auch auf Windows-TCP-Loopback ohne RAM-Wachstum und ohne Slow-Loris-Risiko. |
