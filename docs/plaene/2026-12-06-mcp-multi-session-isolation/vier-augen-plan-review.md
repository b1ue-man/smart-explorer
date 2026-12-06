# Vier-Augen-Prüfprotokoll zum Action Plan „Multi-Session-`WorkRoot`-Isolation für Smart Explorer MCP“ (Tor 1)

Prüfgegenstand: [`plan.md`](plan.md) (Phase 2 Entwurf, 293 Zeilen, Basis-Commit `87040cad` auf `main`, `v0.5.218`) · Prüfer: unabhängiger Zweitprüfer (`agy / gemini-4-carbon`, `high`), nicht der Autor des Plans

| Runde | Datum | Geprüfte Fassung | Ergebnis |
|---|---|---|---|
| 1 | 2026-12-06 | Erste Fassung (`plan.md`, M1–M5, 293 Zeilen) | **Freigabe unter vier genau benannten Auflagen (`Ä-01` [P0], `Ä-02` bis `Ä-04` [P1])** sowie sechs Umsetzungsvorgaben (`F-01` bis `F-06` [P2]) und einer Präzisierung (`F-07` [P3]), siehe §1, §3 und §4 |

Schreibumfang dieser Prüfung: ausschließlich diese Datei (`vier-augen-plan-review.md`). `plan.md`, Quellcode, Tests, Dokumentation und produktive Dienstdateien blieben vollständig unverändert.

Methode und Prüfgrenzen: Jede Tatsachenbehauptung, Zeilennummer, Architekturentscheidung, Zerstörungsfreiheits-Aussage (§4) und Meilensteinspezifikation (`M1`–`M5`) in `plan.md` wurde rein lesend gegen den realen Quelltext auf Basis-Commit `87040cad`, das Prüfskript `native/test-register.py`, die Suite `native/test-ai-plugin-task.py`, die Workflows `.github/workflows/{ai-plugin-task.yml,crates-task.yml,release.yml}`, die Dokumentation (`docs/AI_AGENT_PLUGIN.md`, `docs/ARCHITEKTUR.md`, `docs/oberflaechen/dateisuche.md`, `docs/tests/register.tsv`) sowie die bestehende produktive HTTP-Bridge samt Systemd-Unit gehalten. Gemäß `AGENTS.md` (Zero-Compute-Subagent) wurden lokal keinerlei Compiler, Builds, Tests, Git-Operationen oder Dienstbefehle ausgeführt. Die Referenzen `cli/plugin/managed.rs:52-55` und `cli/plugin.rs:260-263` aus `plan.md:46` lagen außerhalb der freigegebenen Prüfer-Lesefläche und sind als nicht direkt eingesehen gekennzeichnet (`F-07`).

---

## 1. Abnahmeurteil (Tor 1, Runde 1)

> [!IMPORTANT]
> **Freigabe zur Umsetzung unter vier verbindlichen Auflagen (`Ä-01` [P0], `Ä-02` [P1], `Ä-03` [P1], `Ä-04` [P1]).**
> Gemäß `plan.md` §1.1 Ziff. 3 („Umsetzung beginnt erst nach Freigabe ohne offene P0-/P1-Auflagen“) müssen **`Ä-01` bis `Ä-04` vor dem ersten Code-Edit von Phase 4 in `plan.md` eingearbeitet sein**. Danach ist für den Start von Phase 4 keine erneute Vollprüfung erforderlich; die Einarbeitung der vier Plan-Auflagen sowie der Umsetzungsvorgaben `F-01` bis `F-06` (P2) wird in Tor 2 gegen den Diff geprüft.
>
> - **Architekturentscheidung (§3, Option A):** Fachlich uneingeschränkt richtig. Das Modell „ein verwalteter `se mcp`-Kindprozess je HTTP-Session in `native/mcp-http-bridge/` plus Behebung des Parallel-Start-Rennens in `session.rs`“ isoliert sämtliche **8** im Plan benannten prozessgebundenen Zustände (sowie die prozessgebundene RDP-Shutdown-Verfolgung in `rdp_shutdown.rs`) vollständig, zieht keine HTTP-Abhängigkeiten in die Multi-Plattform-Rust-Binaries und lässt die 31 MCP-Tools sowie den nativen stdio-Betrieb für Claude Code und Codex unangetastet.
> - **Bestands- und Ursachenanalyse (§2):** Sowohl das globale Überschreiben von `Targets::root` bei geteiltem Prozess als auch der neu entdeckte Rust-Start-Race-Bug `R-01` und die Namenskollision `R-01b` in `session.rs` sind am echten Code zu 100 % belegt (§2 dieses Protokolls).
> - **Warum `Ä-01` (P0) zwingend vor Umsetzung korrigiert werden muss:** Eine dauerhafte Datei `open.lock` *innerhalb* von `<App-Daten>/smart_explorer/mcp/sessions/` bricht deterministisch die bestehende Prüfung in `native/test-ai-plugin-task.py:628-630` (`not any((client.app_data / "mcp" / "sessions").iterdir())` → `AssertionError: session directory left behind`) auf Linux und Windows. Mit Ablage der Gate-Sperre als `<App-Daten>/smart_explorer/mcp/sessions.lock` außerhalb von `sessions/` entfällt der Bruch vollständig.
> - **Warum `Ä-02` bis `Ä-04` (P1) zwingend vor Umsetzung korrigiert werden müssen:**
>   - `Ä-02`: `Installation::active_servers()` (`installation.rs:250-258`) prüft `session.lock` ohne `open.lock` per exklusivem `try_lock()`. Nutzt `open_session_dir` wie geplant `lock.try_lock()` statt blockierendem `lock.lock()`, kann ein gleichzeitiger `status`-Aufruf einer Nachbarsitzung den Start einer neuen Sitzung sporadisch abbrechen.
>   - `Ä-03`: Sendet ein zustandsloser Client den auf `__default__` erhaltenen Response-Header `Mcp-Session-Id: <defaultSessionId>` beim Folgeaufruf zurück, landet er nach Regel 2 in `mcp:<defaultSessionId>` statt `__default__` und verliert sein gesetztes `WorkRoot`.
>   - `Ä-04`: Drei Lebenszyklus-/Laufzeitlücken in M2 (verwaister `se mcp`-Spawn nach `shutdown()` während des 75-ms-Kaltstart-Retrys + `ensureStarted`-Reihenfolge für `clientInfo`; fehlende Vorab-Prüfung vor Pool-Slot-Anlage/LRU-Verdrängung inkl. leerem JSON-RPC-Batch `[]`; Node-20-inkompatibles Top-Level-Guard-Risiko und Windows-Guard für `detached: true` / `-proc.pid`).
> - **Zerstörungsfreiheit:** Mit Einarbeitung von `Ä-01` bis `Ä-04` sowie Beachtung von `F-01` bis `F-06` beschädigt der Plan keines der bestehenden Smart-Explorer-Teilsysteme (§6).

### Übersicht aller Befunde nach Priorität

| ID | Prio | Meilenstein / Ort | Kurzbeschreibung |
|---|---|---|---|
| **`Ä-01`** | **P0 (Auflage)** | M1, §2.2, §4 (`session.rs` ↔ `test-ai-plugin-task.py:628-630`) | `mcp/sessions/open.lock` lässt `not any((.../mcp/sessions).iterdir())` in `ai-plugin-task` deterministisch scheitern; Sperrdatei außerhalb von `sessions/` (`mcp/sessions.lock`) führen |
| **`Ä-02`** | **P1 (Auflage)** | M1 (`session.rs` ↔ `installation.rs:250-258`) | `lock.try_lock()` in `open_session_dir` verliert gegen zeitgleiches `try_lock()`-Probing in `Installation::active_servers()`; blockierendes `lock.lock()` verwenden |
| **`Ä-03`** | **P1 (Auflage)** | M2 (`session-pool.mjs:171-176`) | Rückgesendetes `Mcp-Session-Id: <defaultSessionId>` spaltet `__default__` in zweiten Prozess `mcp:<defaultSessionId>` und verliert `WorkRoot` |
| **`Ä-04`** | **P1 (Auflage)** | M2 (`stdio-child.mjs`, `session-pool.mjs`, `http-bridge.mjs`) | Kaltstart-Retry-Orphan nach `shutdown()`, `ensureStarted`-Reihenfolge vor `initialize`/Validierung, Vorab-Prüfung vor LRU-Verdrängung (inkl. `[]`), `draining` bei `DELETE`, Node-20-Main-Guard & POSIX-Guard für `-proc.pid` |
| `F-01` | P2 | M2 (`stdio-child.mjs:150, 153`) | `notifications/cancelled` muss `params.requestId` von der Client-ID auf die umgeschriebene `internalId` übersetzen (`AI_AGENT_PLUGIN.md:254`) |
| `F-02` | P2 | M2 (`stdio-child.mjs:161`, `http-bridge.mjs:213, 216`) | `MCP_SHUTDOWN_GRACE_MS` Default `5000` ms ist kürzer als `CLOSE_GRACE` (`10 s`, `server.rs:30`) + `CLOSE_WAIT` (`5 s`, `shell_registry.rs:21`); auf `15000` ms anheben + `server.closeIdleConnections?.()` |
| `F-03` | P2 | M2 (`session-pool.mjs:192, 199`, `stdio-child.mjs:148`) | `MCP_PREWARM_DEFAULT=true` vs. `reapIdle` kippt nach 30 min `GET /health` `childRunning` auf `false`; tote Nicht-`__default__`-Kinder auch ohne `hasStartedOnce` räumen; Prozessende über `'close'` nach Stdout-Drain auswerten |
| `F-04` | P2 | M3, M5 (`test-ai-plugin-task.py`, `http-bridge.test.mjs`) | `node` in `ai-plugin-task` als Pflicht-Check statt stillem Skip (`AGENTS.md:11`); `CODEX_HOME`/`CLAUDE_CONFIG_DIR`/`XDG_*` im Test isolieren; `TEST_SE_BIN` in M5.1 auf `/var/tmp/se-local-*` binden; Single-Suite-Abdeckung über `ai-plugin-task.yml` + `test-register.py` |
| `F-05` | P2 | M2 (`session-pool.mjs:168`, `http-bridge.mjs:215`) | Node `http.Server` faltet doppelte Custom-Header zu `"a, b"` statt `Array`; `413`-Antwort mit `Connection: close` vor `req.destroy()` flushen |
| `F-06` | P2 | M5.5 (`plan.md:280-283`) | Im Live-Rollout vor dem Parallel-Session-Nachweis auch die installierte `se`-Version des Hosts auf das neue Release aktualisieren, damit `R-01` produktiv behoben ist |
| `F-07` | P3 | §2.2 (`plan.md:43, 46`), M4 (`AI_AGENT_PLUGIN.md:240`) | `control.lock` in `launcher.rs` steht auf Zeile `77` (Zeile `76` ist `pub fn launch`); `cli/plugin/*` außerhalb Prüfer-Lesefläche; in M4 `AI_AGENT_PLUGIN.md:240` (`<pid>-<zeit>/` → `<pid>-<zeit>-<nr>/`) mitpflegen |

---

## 2. Prüfung der Ursachen- und Bestandsrichtigkeit (`plan.md` §2 gegen `87040cad`)

| Behauptung in `plan.md` §1 / §2 | Geprüfte Ist-Fundstelle (`87040cad`) | Befund |
|---|---|---|
| Ein `se mcp`-stdio-Prozess bedient genau eine Agentensitzung (`server.rs:1`) | `native/crates/cli/src/cli/mcp/server.rs:1`: `//! The rmcp server behind se mcp: one stdio connection per agent session.` | **Stimmt exakt.** |
| `WorkRoot` pro `Targets`-Instanz: `root: Mutex<Option<Arc<WorkRoot>>>` (`targets.rs:28`) | `targets.rs:21-29`, `:89-135`, `root_tool.rs:26-61`, `root_path.rs:61-96` | **Stimmt exakt.** `set_root` überschreibt `self.root` global für die `Targets`-Instanz. |
| `Tab- & Login-Cache` (`targets.rs:23-27`, `tab_cache.rs:14-83`, `evict_where` `targets.rs:261-270`) | `targets.rs:23-27` (`logins`, `ssh`, `tabs`), `tab_cache.rs:14-83` (`Slots<V>`), `targets.rs:261-270` (`evict` → `evict_where`) | **Stimmt exakt.** |
| `JobRegistry` & Spools (`session.rs:18-19`, `jobs.rs:295-398`) | `session.rs:18-19` (`directory`, `jobs`), `jobs.rs:295-398` (`next: AtomicU64::new(1)`, `j{number}`, Spools in `self.directory`) | **Stimmt exakt.** |
| Persistente Shells (`session.rs:22`, `shell_registry.rs:42-96`) | `session.rs:22` (`shells: Arc<ShellRegistry>`), `shell_registry.rs:42-96` (`slots: Mutex<BTreeMap<String, Slot>>`, `check_key` `:371`, `check_target` `:384`) | **Stimmt exakt.** |
| `MaskLayer` & sitzungsgebundene Zufalls-Platzhalter (`session.rs:25`, `mask_layer.rs:25-28, 59-64`) | `session.rs:25`, `mask_layer.rs:25-28` (`⟦#…⟧` im Speicher des Sitzungs-Handles), `:59-64` (`store`, `current`, `reads`) | **Stimmt exakt.** Zudem bestätigt `mask_layer.rs:41-42, 139`, dass `se mcp` bereits für mehrere parallele `se`-Prozesse entworfen ist. |
| Masken-Integritätssperre `static LOCKED` (`shell_tool_guard.rs:33`, Prüfung `server.rs:105-109`) | `shell_tool_guard.rs:33` (`static LOCKED: Mutex<Option<String>>`), `server.rs:105-109` (blockiert alles außer `job_status`/`job_cancel`) | **Stimmt exakt.** |
| Client-Seitenbudget `CLIENT_DEFAULT` / `CLIENT_LARGEST` (`response.rs:35-36`, `server.rs:90-95`, `:48` `45_000`) | `response.rs:32, 35-36, 48` (`Some("claude-code") => (45_000, 45_000)`), `server.rs:90-95` | **Stimmt exakt.** |
| Owned Login-Viewer `static OWNED` (`login_tool.rs:15`, Limit 64) | `login_tool.rs:15` (`static OWNED: Mutex<BTreeMap<String, Arc<Owned>>>`), Limit 64 auf `:43-49` | **Stimmt exakt.** |
| `control.lock` geteilt (`launcher.rs:76`, `admission.rs:117, 177, 186`), `operations.lock` (`admission.rs:182`), `runtime.lifetime()` (`launcher.rs:88`, `admission.rs:85, 181`) | `launcher.rs:77` (`control.lock`, `false`), `:88` (`lifetime()`), `admission.rs:85, 117, 177, 181, 182, 186`, `installation.rs:360-365` (`lifetime.lock`, `false`) | **Inhaltlich exakt;** minimaler Zeilenversatz um 1 Zeile in `launcher.rs` (`:77` statt `:76`, siehe `F-07`). `cli/plugin/*` (`plan.md:46`) lag außerhalb der Prüfer-Lesefläche. |
| Rust-Bug `R-01` (`session.rs:33-48, 65, 113-143`) und `R-01b` (`:38-42`) | `session.rs:37` (`remove_stale_sessions` vor Anlage), `:38-42` (`{pid}-{now_ms:x}`), `:45-47` (`open_private_lock` dann `try_lock`), `:65` (`runtime.v1.json`), `:126-141` (`NotFound` oder `try_lock().is_ok()` → `remove_dir_all`) | **Zu 100 % am Code verifiziert.** Beides sind echte Parallelitätsfehler beim gleichzeitigen Sitzungsstart. |
| Leser von `mcp/sessions/` (`installation.rs:238-250`, `call_mark.rs:160-168`, `session.rs:119-123`) | Die drei Rust-Stellen stimmen zeilengenau, **aber** es fehlt der vierte Leser `native/test-ai-plugin-task.py:628-630` (`iterdir()`), und `installation.rs:258` erzeugt ein `try_lock()`-Rennen gegen `open_session_dir` | **Unvollständig** → Auflagen **`Ä-01` (P0)** und **`Ä-02` (P1)**. |
| Bestands-Bridge & Systemd-Unit (§2.3 Ziff. 1) | Einzelnes globales `StdioMcpChild`, keine Session-Header-Auswertung, `DELETE /mcp` = No-op `204`, kein Reaper/Limit/`inFlight`/`stdin.on('error')`, `shutdown()` nur `SIGTERM`, feste `HOME`/`USER`/Pfade im Skript (während die Systemd-Unit Umgebung und Pfade bereits über `Environment=` übergibt), festes `clientInfo` | **Stimmt in jedem einzelnen Punkt exakt mit dem realen Bestand überein.** |

---

## 3. Verbindliche Auflagen vor Umsetzungsbeginn (`Ä-01` bis `Ä-04`, P0/P1)

### `Ä-01` (P0 — Pflichtauflage): Gate-Sperrdatei außerhalb von `mcp/sessions/` ablegen (`test-ai-plugin-task.py:628-630`)

- **Fundort:** `plan.md` §2.2 Ziff. 2 (`:57`), §4 Zeile 6 (`:92`), M1 (`:110, 116, 123`) gegen `native/test-ai-plugin-task.py:628-630`.
- **Faktenbefund:** In `stage_mcp` prüft `native/test-ai-plugin-task.py:628-630` nach dem Schließen der MCP-Sitzung:
  ```python
  results.check(stage, "session ends cleanly and removes its directory",
                lambda: ensure(session.close() == 0 and not any(
                    (client.app_data / "mcp" / "sessions").iterdir()), "session directory left behind"))
  ```
  Legt M1 wie geplant eine dauerhafte reguläre Datei `<App-Daten>/smart_explorer/mcp/sessions/open.lock` an (die beim Sitzungsende aus Sperrsicherheitsgründen nicht gelöscht wird), ist `(client.app_data / "mcp" / "sessions").iterdir()` nach `session.close()` nicht mehr leer. `ai-plugin-task.yml` schlägt damit sowohl auf `ubuntu-latest` als auch auf `windows-2025` deterministisch fehl.
- **Notwendige Änderung in `plan.md`:**
  1. Die prozessübergreifende Start-Sperrdatei **neben** statt **in** `sessions/` ablegen: `<App-Daten>/smart_explorer/mcp/sessions.lock` (z. B. `sessions.parent().unwrap_or(sessions).join("sessions.lock")`, nachdem `ensure_private_dir(sessions)` auch den Elternordner `mcp/` angelegt hat).
  2. Im neuen Unit-Test `mcp_task_parallel_session_open_preserves_every_live_directory` als `sessions`-Pfad `tempdir.path().join("sessions")` übergeben, damit `sessions.lock` isoliert innerhalb des `tempdir` liegt (und niemals im globalen `/tmp`).
  3. Dadurch bleibt die bestehende Produktinvariante „`mcp/sessions/` enthält ausschließlich aktive Sitzungsordner und ist nach Ende aller Sitzungen vollständig leer“ ohne Abschwächung von `test-ai-plugin-task.py:628-630` gewahrt. §2.2 Ziff. 2, §4 Zeile 6 und M1 entsprechend nachführen.

### `Ä-02` (P1 — Pflichtauflage): Blockierendes `lock.lock()` statt `lock.try_lock()` für das eigene `session.lock` in `open_session_dir`

- **Fundort:** `plan.md` M1 Ziff. 2 (`:118`) gegen `native/crates/engine/src/mcp_launcher/os/shared/installation.rs:250-259`.
- **Faktenbefund:** `Installation::active_servers()` (aufgerufen durch `status` in parallelen MCP-Sessions und `se plugin status`) läuft **ohne** `sessions.lock`, öffnet für jedes Unterverzeichnis in `mcp/sessions/` die Datei `session.lock` mit Schreibrecht und ruft `lock.try_lock()` auf (`installation.rs:258`), um über `Err(TryLockError::WouldBlock)` lebende Server zu erkennen; bei Erfolg (`Ok(())`) fällt das Handle sofort in Zeile 259 wieder ab. Fällt dieser Probe-Aufruf einer parallelen Sitzung genau zwischen `open_private_lock(&directory.join(LOCK_FILE))` und `lock.try_lock()` in `open_session_dir` (`plan.md:118`), hält `active_servers()` für wenige Mikrosekunden die exklusive Sperre auf der frisch erzeugten `session.lock`, und das nicht-blockierende `lock.try_lock()` der startenden Sitzung bricht mit Fehler ab.
- **Notwendige Änderung in `plan.md`:**
  - In `open_session_dir` für `directory.join(LOCK_FILE)` blockierendes **`lock.lock()`** statt `lock.try_lock()` spezifizieren.
  - Deadlock-Freiheit ist garantiert: `directory` trägt durch `{pid}-{now_ms:x}-{seq}` einen frischen Namen ohne dauerhaften Fremdbesitzer; `active_servers()` nutzt ausschließlich nicht-blockierendes `try_lock()` ohne nachgelagerte Sperren und gibt das Handle sofort frei; `remove_stale_sessions()` läuft unter derselben `sessions.lock`-Gate-Sperre wie `open_session_dir`.

### `Ä-03` (P1 — Pflichtauflage): Kein Session-Split von `__default__` bei Rücksendung von `Mcp-Session-Id`

- **Fundort:** `plan.md` M2 `session-pool.mjs` Ziff. 2 (`:171-176`) und `http-bridge.mjs` (`:215`).
- **Faktenbefund:** Ein Aufruf ohne Session-Header und ohne `initialize` wird nach Regel 5 auf `{ poolKey: "__default__", responseSessionId: this.defaultSessionId, explicit: false }` geroutet und erhält im HTTP-Response `Mcp-Session-Id: <this.defaultSessionId>`. Übernimmt ein Streamable-HTTP-Client diesen Header pflichtgemäß für seinen nächsten Aufruf, greift in Regel 2 `mcp-session-id` und routet auf **`poolKey: "mcp:<this.defaultSessionId>"`** statt auf `"__default__"`. Ein in Aufruf 1 gesetztes `WorkRoot` geht dadurch beim zweiten Aufruf verloren, und es entsteht ein zweiter `se mcp`-Kindprozess.
- **Notwendige Änderung in `plan.md`:**
  - In `resolveSessionTarget` (und konsistent in `deleteSession`, wo `__default__` nicht als explizite Einzelsitzung gelöscht wird) festlegen: Wenn `mcp-session-id` gleich `this.defaultSessionId` ist (und kein höherrangiger `x-ch-agent-session-id`-Header vorliegt), wird deterministisch auf `{ poolKey: "__default__", responseSessionId: this.defaultSessionId, explicit: false }` aufgelöst.
  - Diesen Roundtrip-Fall in M3 Ziff. 2 (`http-bridge.test.mjs`) als Testfall ergänzen.

### `Ä-04` (P1 — Pflichtauflage): Shutdown-/Retry-Rennen, Vorab-Validierung vor Pool-Mutation und Node-20-/Plattform-Sicherheit in M2 schließen

- **Fundort:** `plan.md` M2 (`:132, 141-163, 179-198, 203, 215`).
- **Faktenbefund:**
  1. *Verwaister Prozess durch 75-ms-Kaltstart-Retry:* Scheitert in `StdioMcpChild._startAndInit()` der erste Startversuch (`this.proc` ist während der 75-ms-Wartezeit `null`, `plan.md:144`) und wird in diesen 75 ms `shutdown()` aufgerufen (`DELETE /mcp`, LRU-Eviction, `SIGTERM`), kehrt `shutdown()` sofort zurück. Ohne gecancelten Retry-Timer und explizite Prüfung `if (this.closing) throw ...` unmittelbar **vor jedem `spawn()`** startet nach beendetem `shutdown()` ein unverwalteter `se mcp`-Waise. Ebenso darf `handleRpc(msg)` nicht wie die Bestands-Bridge (`:161`) pauschal am Anfang `await this.ensureStarted()` ohne Argument aufrufen, sondern muss zuerst `msg` validieren, Notifications ohne `initialize` sauber behandeln und bei `method === 'initialize'` `await this.ensureStarted( sanitizeClientInfo(msg.params?.clientInfo) )` aufrufen, damit `clientInfo` tatsächlich beim Erststart ankommt und ungültige Nachrichten keinen Kindprozess starten.
  2. *Vorab-Validierung vor Pool-Slot-Anlage / LRU-Verdrängung + `draining` bei `DELETE`:* `SessionPool.execute(headers, parsedBody)` muss Session-Header **und** die oberste JSON-RPC-Hülle (`parsedBody` ist Nicht-Array-Objekt oder **nicht-leeres** Array; ein leeres Array `[]` ist laut JSON-RPC 2.0 §6 `-32600` / HTTP `400`, nicht `202`) prüfen, **bevor** `reapIdle`, LRU-Verdrängung oder Slot-Anlage ausgeführt werden. Andernfalls könnten fehlerhafte Requests aktive Ruhe-Sessions aus dem Pool verdrängen. Zudem muss `deleteSession` (`DELETE /mcp`) das herunterfahrende Kind bis zum Abschluss von `shutdown()` ebenfalls in `this.draining` eintragen, damit `shutdownAll('signal')` nicht vor Ende eines laufenden `DELETE`-Shutdowns terminiert.
  3. *Node >= 20 Kompatibilität & Plattform-Guard:* M2 verspricht Node.js >= 20 (`plan.md:132`). `import.meta.main` existiert in Node 20 nicht (`undefined`); `http-bridge.mjs` muss den CLI-Direktstart daher über `fileURLToPath(import.meta.url)` und `fs.realpathSync(process.argv[1])` schützen, damit der Import von `createBridgeServer` in `http-bridge.test.mjs` niemals Nebeneffekte auslöst. In `stdio-child.mjs` darf `detached: true` sowie `process.kill(-proc.pid, sig)` nur unter `process.platform !== 'win32'` (mit `try/catch` gegen `ESRCH` bei bereits beendetem Prozess) ausgeführt werden.
- **Notwendige Änderung in `plan.md`:** Diese drei Invarianten verbindlich in die M2-Detailverträge von `stdio-child.mjs`, `session-pool.mjs` und `http-bridge.mjs` aufnehmen.

---

## 4. Weitere Prüfbefunde und Umsetzungsvorgaben (`F-01` bis `F-07`, P2/P3)

Diese Punkte ändern die gewählte Architektur nicht, schließen aber reale Randfälle in Phase 4/6 und werden in Tor 2 gegengeprüft:

| ID | Prio | Fundort | Befund & Auswirkung | Umsetzungsvorgabe für Phase 4 / Phase 6 |
|---|---|---|---|---|
| `F-01` | P2 | `plan.md:150, 153`, `AI_AGENT_PLUGIN.md:254`, `AGENTS.md:163` | `StdioMcpChild` schreibt JSON-RPC-`id`s auf numerische `internalId`s um, leitet `notifications/cancelled` aber laut Plan unverändert weiter. `se mcp` kennt nur `internalId`, sodass Client-Abbrüche den gestarteten Job nicht abbrechen. | In `this.pending` die `clientId` (`msg.id`) speichern; bei `notifications/cancelled` `params.requestId` vor `_rawNotify` auf die passende aktive `internalId` abbilden. |
| `F-02` | P2 | `plan.md:161, 213, 216`, `server.rs:30`, `shell_registry.rs:21` | `MCP_SHUTDOWN_GRACE_MS` Default `5000` ms ist kürzer als `CLOSE_GRACE` (`10 s`) + `CLOSE_WAIT` (`5 s`) in `se mcp`. Bei laufendem SSH-Job oder eigener Shell schneidet `SIGTERM` nach 5 s `Session::close` vor `remove_dir_all` und `rdp_shutdown`/`login_shutdown` ab. | Default von `MCP_SHUTDOWN_GRACE_MS` auf `15000` ms erhöhen (untätige Kinder enden auf `stdin.end()` weiterhin in < 20 ms; Systemd `TimeoutStopSec` = 90 s). Bei HTTP-Server-Shutdown `server.closeIdleConnections?.()` aufrufen. |
| `F-03` | P2 | `plan.md:148, 192, 199-200, 214` | (a) Reapt `reapIdle` nach 30 min auch eine mit `MCP_PREWARM_DEFAULT=true` vorgewärmte `__default__`-Session, springt `GET /health` im Normalbetrieb auf `childRunning: false`. (b) `hasStartedOnce && !isRunning()` lässt bei fehlgeschlagenem Erststart tote Slots im Pool. (c) `proc.on('exit')` kann vor dem letzten `readline`-Event feuern. | (a) Bei `prewarmDefault === true` `__default__` vom TTL-Reaping in `reapIdle` ausnehmen (LRU-Verdrängung unter Volllast bleibt erlaubt). (b) Tote Nicht-`__default__`-Slots (`inFlight === 0 && pendingCount === 0 && !isRunning()`) unabhängig von `hasStartedOnce` räumen. (c) Aufräumen der `pending`-Map an `'close'` des Kindprozesses (bzw. nach kurzem Stdout-Drain nach `'exit'`) koppeln. |
| `F-04` | P2 | `plan.md:225, 250, 271, 276-277`, `ai-plugin-task.yml:70-73`, `AGENTS.md:11, 38-39, 90, 130` | (a) „wenn `node` verfügbar ist“ darf in `test-ai-plugin-task.py` keinen stillen Skip erzeugen (`ai-plugin-task.yml` installiert Node 22 fest; `AGENTS.md:11`: „an omitted test is not a pass“). (b) `se mcp` liest beim Start in `refresh_generated_files()` auch `CODEX_HOME` und `CLAUDE_CONFIG_DIR` (`installation.rs:380-388`). (c) In M5.3 laufen alle `mcp_task_`- und `cli::`-Tests bereits in `ai-plugin-task.yml` (`UNIT_FILTERS`, `test-ai-plugin-task.py:87`). | (a) `shutil.which("node")` in `test-ai-plugin-task.py` als regulären Check aufzeichnen (`False` bei Fehlen). (b) Im Test-`childEnv` neben `HOME`/`XDG_DATA_HOME` auch `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_RUNTIME_DIR`, `CODEX_HOME` und `CLAUDE_CONFIG_DIR` ins Temp-Verzeichnis setzen; in M5.1 `TEST_SE_BIN` strikt auf das nach `/var/tmp/se-local-*` gebaute Kandidaten-`se` zeigen lassen. (c) `native/test-register.py` in `test-ai-plugin-task.py` mitprüfen (und in `register.tsv` `ai-plugin-task,crates-task` oder `crates-task` führen), damit `ai-plugin-task.yml` als einzige vollständige Remote-Task-Suite gemäß `AGENTS.md:90, 130` ausreicht, sofern der Hauptagent keinen Zusatzlauf benötigt. |
| `F-05` | P2 | `plan.md:167-169, 215` | (a) Node `node:http` faltet mehrfach gesendete Custom-Header zu `"wert1, wert2"` statt `Array`. (b) Sofortiges Beenden bei `413 Payload Too Large` während laufendem Upload kann ohne `Connection: close` + Flush-Callback zu `ECONNRESET` beim Client führen. | (a) In `validateSessionHeaderValue` Komma-Listen prüfen (identische Teile zulassen, widersprüchliche oder Kommas enthaltende Werte mit `400` ablehnen). (b) Bei `413` Header `Connection: 'close'` senden und `req.destroy()` im `res.end`-Callback ausführen. |
| `F-06` | P2 | `plan.md:278-283` | M5.5 rollt die drei `.mjs`-Dateien aus und startet den Live-Parallel-Multi-Session-Test, erwähnt aber nicht das Nachziehen des auf dem Host installierten `se`-Binaries auf das in M5.4 veröffentlichte Release. | In M5.5 vor dem Live-Parallel-Multi-Session-Test die lokale `se`-Installation regulär auf das neue Release aktualisieren, damit auch M1 (`R-01`) produktiv aktiv ist. |
| `F-07` | P3 | `plan.md:43, 46, 257`, `launcher.rs:76-77`, `AI_AGENT_PLUGIN.md:240` | `installation.lock("control.lock", false)` steht in `launcher.rs` auf Zeile `77` (`:76` ist `pub fn launch`). `cli/plugin/*` (`:46`) lag außerhalb der Prüfer-Lesefläche. In `docs/AI_AGENT_PLUGIN.md:240` steht noch `<pid>-<zeit>/`. | Zeilenangabe bei Plan-Update auf `:77` korrigieren; in M4 `docs/AI_AGENT_PLUGIN.md:240` auf `<pid>-<zeit>-<nr>/` nachführen und die Doku-Gates aus `AGENTS.md:141, 145` ausführen. |

---

## 5. Einzelprüfung der Architektur und Edge Cases in M1–M5

### 5.1 M1 (`native/crates/cli/src/cli/mcp/session.rs` & `docs/tests/register.tsv`)

- **Deadlock-Freiheit & Sperrreihenfolge:** Mit `Ä-01` und `Ä-02` ist die Sperrhierarchie strikt azyklisch: `OPEN_LOCK` (Prozess-Mutex) → `sessions.lock` (`File::lock()`, prozessübergreifend exklusiv) → `<dir>/session.lock` (`File::lock()` auf frisch erzeugtem Verzeichnis) → `remove_stale_sessions` (`File::try_lock()` nicht-blockierend auf bestehenden Verzeichnissen). Kein Codepfad im Repository nimmt `sessions.lock` unter einer gehaltenen `session.lock`.
- **Plattformverhalten Linux & Windows (`std::fs::File::lock` / `try_lock`, `open_private_lock`):**
  - Auf Linux (`flock`) und Windows (`LockFileEx`) sind die Dateisperren der Rust-Standardbibliothek an die geöffnete Dateibeschreibung bzw. das `HANDLE` gebunden (im Codebestand bereits bewiesen durch `session.rs:159-163` und `call_mark_tests.rs:27-33`, wo derselbe Prozess gegen sein eigenes gehaltenes Handle `WouldBlock` sieht). Damit greift der geplante 12-Thread-Barrier-Test innerhalb eines Prozesses ebenso real wie zwischen getrennten Prozessen.
  - `remove_stale_sessions` öffnet `<dir>/session.lock` mit `File::options().read(true).write(true).open(...)` (Standard-Share-Flags erlauben das Öffnen unter Windows auch bei gehaltener Byte-Range-Sperre; `call_mark.rs:175` dokumentiert lediglich, dass nicht über ein fremdes Handle gelesen werden darf — `sessions.lock` und `session.lock` sind 0-Byte-Sperrdateien ohne Lesezugriff).
  - Beim Löschen in `Session::close` (`session.rs:99-102`) wird erst `drop(lock.take())` ausgeführt und danach `remove_dir_all(&self.directory)`, sodass unter Windows kein offenes eigenes Lock-Handle `DeleteFileW`/`RemoveDirectoryW` blockiert.
- **Schutz aller Leser & Bestandstests:** Mit `Ä-01` (`mcp/sessions.lock` außerhalb von `mcp/sessions/`) bleiben `installation.rs:238-250`, `call_mark.rs:160-168`, `session.rs:119-123` **und** `native/test-ai-plugin-task.py:628-630` ohne Nebeneffekt geschützt.
- **`register.tsv`-Konformität (`native/test-register.py`):** Header `Datei\tTest\tUrteil\tKategorie\tSchützt\tSuite` (`test-register.py:29`), `Urteil = behalten` (`:30`), `Kategorie = K3` (`:31`), `Suite = crates-task` (oder `ai-plugin-task,crates-task`, `:154-156`, identisch zum Muster bestehender Mehr-Suiten-Zeilen wie `register.tsv:914`). Die geplante Zeile entspricht exakt dem Schema und der Nachbarzeile `register.tsv:517`.
- **Dateigröße:** `session.rs` hat aktuell `166` Zeilen (`6 923` Bytes) und bleibt mit ~`245` Zeilen weit unter dem `AGENTS.md`-Limit (`500` Zeilen / `50 KiB`).

### 5.2 M2 (`native/mcp-http-bridge/`: `stdio-child.mjs`, `session-pool.mjs`, `http-bridge.mjs`)

- **Doppelte `initialize`-Aufrufe & Parallel-Kaltstart:** `ensureStarted` dedupliziert gleichzeitige Erstaufrufe über `this.initPromise`; mit `Ä-04` erreicht das `clientInfo` eines eingehenden `initialize` zuverlässig den stdio-Handshake (wichtig für das 45-KiB-Seitenbudget von `claude-code` in `response.rs:48`). Wiederholte `initialize`-Aufrufe derselben Session liefern idempotent das gespeicherte `initResult` mit ausgehandelter `protocolVersion`.
- **JSON-RPC `id: 0`, `id: ""`, `id: null` und Batch-Requests:**
  - `id: 0` und `id: ""` werden über `hasOwnProperty(msg, 'id') && msg.id !== undefined` korrekt als Requests erkannt (sofern nirgends `msg.id || null`, sondern stets `msg.id ?? null` verwendet wird).
  - Für `id: null` bzw. ungültige `id`-Typen (`object`, `boolean`, `NaN`) und leere Batches `[]` stellt `Ä-04` sicher, dass ungültige Anfragen mit `-32600` abgewiesen werden, ohne Prozesse zu starten oder `notifications/*` fälschlich als `_rawCall` zu senden.
  - Ein gültiger Batch läuft atomar auf demselben `SessionEntry`; reine Notification-Batches antworten mit HTTP `202`.
- **`DELETE /mcp` während in-flight Request:** `deleteSession` entfernt den Slot aus `this.sessions`, trägt mit `Ä-04` das Kind in `draining` ein und ruft `child.shutdown('session_deleted')` auf; der laufende Request wird über die Ablehnung von `this.pending` sauber beendet, während ein neuer Folgeaufruf derselben Session-ID bereits einen frischen Slot erhält.
- **LRU-Eviction + In-Flight-Schutz + `draining`:** Aktive Sessions (`inFlight > 0 || child.pendingCount > 0`) werden niemals verdrängt; sind alle `maxSessions` aktiv belegt, antwortet die Bridge deterministisch mit HTTP `503`, `Retry-After: 2` und JSON-RPC `-32000`. Verdrängte Kinder werden im `draining`-Set bis zum Prozessende verfolgt.
- **`stdin.end()` über Launcher/Relay/Runtime & `NoNewPrivileges=true`:**
  - Da nur der Bridge-Prozess das Schreibende von `proc.stdin` hält, löst `proc.stdin.end()` sowohl bei direktem `se mcp`, bei installiertem `se mcp` über `launch_from_installed` (`launcher.rs:212-244`) als auch über das Launcher-Relay (`relay.rs:68, 219-221`) unmittelbares EOF in `server.rs:406` und damit `session.close(CLOSE_GRACE)` aus (mit `F-02` Default-Grace `15 000` ms ausreichend für `CLOSE_GRACE = 10 s` + `CLOSE_WAIT = 5 s`).
  - `NoNewPrivileges=true` in der Systemd-Unit erlaubt `setsid(2)` (`detached: true`) und Prozessgruppen-Signale `process.kill(-proc.pid, ...)` unter Linux uneingeschränkt; `Ä-04` beschränkt dies sauber auf Nicht-Windows-Plattformen.
- **Header-Präzedenz & Anti-Aliasing:** Präfix-Trennung (`ch:`, `mcp:`, `gw:`) verhindert Kollisionen zwischen Gateway-Transport-IDs und Agenten-Session-IDs; `Ä-03` schließt den Rückkopplungsfall für `__default__`, `F-05` die Node-spezifische Komma-Faltung doppelter Header.
- **HTTP-Statuscodes & Hygiene:** `200`, `202`, `204`, `400`, `401` (`timingSafeEqual`), `403` (`Origin`), `404`, `405` (`Allow: POST, DELETE`), `413` (`F-05`), `500`, `503` (`Retry-After: 2`) vollständig abgedeckt; keinerlei hartkodierte Server- oder Benutzerpfade.

### 5.3 M3 (`http-bridge.test.mjs` & `native/test-ai-plugin-task.py`)

- **CI-Laufzeitumgebung:** `.github/workflows/ai-plugin-task.yml:70-73` richtet Node.js 22 fest ein und baut in `stage_build` bereits das Entwicklungs-`se` (`native/target/debug/se`), sodass kein zusätzlicher Cargo-Build entsteht.
- **Testabdeckung:** Alle kritischen Isolations- und Lebenszyklusfälle (paralleles `root set/show/clear` + `list/read/write` + `DELETE` gegen echtes `se mcp`, Header-Präzedenz bei geteilter `Mcp-Session-Id`, Spawn-Deduplizierung, LRU-Verdrängung, `503`-In-Flight-Schutz, Idle-Reaper, Crash-Recovery und sämtliche HTTP-Fehlercodes) sind deterministisch über Ephemeral-Ports `127.0.0.1:0` abgedeckt; ergänzt um den `__default__`-Header-Roundtrip (`Ä-03`) und die vollständige Env-Isolation inkl. `CODEX_HOME`/`CLAUDE_CONFIG_DIR` (`F-04`).

### 5.4 M4 (Dokumentation & Hygiene)

- **`plan.md`-Hygieneprüfung:** `plan.md` (Zeilen 1–293) wurde vollständig geprüft und enthält keinerlei private Host-/Benutzerpfade, Dienstpfade, Gerätenamen, Token oder echte Sitzungs-UUIDs.
- **Betroffene Dokumente:** `docs/AI_AGENT_PLUGIN.md`, `docs/oberflaechen/dateisuche.md` und `docs/ARCHITEKTUR.md` decken alle betroffenen Dokumentations- und Oberflächenstellen ab (inkl. Anpassung von `<pid>-<zeit>/` in `docs/AI_AGENT_PLUGIN.md:240` gemäß `F-07`; ein offener Punkt in `docs/TODO.md` wird nicht berührt).

### 5.5 M5 (Lokale Vorprüfung, Remote-CI, Release, Live-Rollout)

- **Vereinbarkeit mit `AGENTS.md`:**
  - *Lokale Vorprüfung (M5.1):* Entspricht der Server-Ausnahme aus `AGENTS.md:30-39`, sofern ausschließlich vom Hauptagenten mit `nice -n 15 ionice -c3` gegen `CARGO_TARGET_DIR=/var/tmp/se-local-*` ausgeführt und `TEST_SE_BIN` auf dieses lokale Kandidaten-Binary gesetzt wird (`F-04`).
  - *Graphify-Pflicht (M5.1):* Wegen der Änderung in `native/crates/cli/src/cli/mcp/session.rs` ist der vollständige Root-Graph-Refresh samt Kompaktierung gemäß `AGENTS.md:231-232` korrekt eingeplant.
  - *Remote-CI & keine doppelten Pipelines (M5.3):* Kein konkurrierender `verify/v*`- oder `release/v*`-Lauf; Timeouts (`ai-plugin-task.yml`: 300 Min., `crates-task.yml`: 150 Min.) erfüllen die >= 30-Min.-Regel (`AGENTS.md:107`). Siehe `F-04` zur Bündelung in `ai-plugin-task.yml` gemäß `AGENTS.md:90, 130`.
  - *Mandatory Release (M5.4):* Wegen der nativen Rust-Änderung in M1 schreibt `AGENTS.md:7, 104-105, 131` zwingend ein vollständiges terminales Remote-Release über `.github/workflows/release.yml` (`dry_run=false`, Prüfung aller 28 Assets + `releases/latest/download/version.txt`, Abfrageintervall >= 30 Min. nach `AGENTS.md:108`) vor — im Plan korrekt vorgesehen.
  - *Live-Rollout (M5.5):* Unterbrechungsarm und sauber geplant; vor dem Live-Nachweis zusätzlich die lokale `se`-Installation auf das neue Release heben (`F-06`).

---

## 6. Vollständige Zerstörungsfreiheits-Gegenprüfung (`plan.md` §4)

| # | Zeile in `plan.md` §4 | Gegenprüfung am realen Codebestand (`87040cad`) | Urteil |
|---|---|---|---|
| 1 | **`se mcp` nativer stdio-Betrieb** (`server.rs`, `catalog.rs`, `plugin.rs`) | Weder `server.rs` noch `catalog.rs` (31 Tools, 22 `UPFRONT`-Tools, `INSTRUCTIONS`) werden geändert; stdio-Hosts starten `se-mcp-launcher mcp` / `se mcp` direkt ohne HTTP-Bridge. | **Bestätigt (zerstörungsfrei).** |
| 2 | **`WorkRoot` (`root set/show/clear`, relative Pfade, `..`-Schranke, `allow_root`)** | `targets.rs`, `root_tool.rs` und `root_path.rs` bleiben unverändert; Prozess-pro-Session trennt `Targets::root` strikt. Mit `Ä-03` bleibt `WorkRoot` auch auf `__default__` über Folgeaufrufe stabil. | **Bestätigt mit `Ä-03`.** |
| 3 | **`TabCache` & Remote-Logins (`SFTP`, `FTP`, `FTPS`, `WebDAV`, `SMB`, `UNC`, `Google Drive`, `Vault`)** | Eigene `Slots` pro Kindprozess (`tab_cache.rs:14-83`); `evict_where` (`targets.rs:261-270`) wirkt ausschließlich sitzungslokal. | **Bestätigt (zerstörungsfrei).** |
| 4 | **Share-Verbindungen & Daemon-IPC** | Kein Eingriff in `engine/src/daemon/` oder `share/`; der Hintergrund-Worker bedient mehrere gleichzeitige lokale IPC-Clients bereits regulär. | **Bestätigt (zerstörungsfrei).** |
| 5 | **`exec`, `shell`, persistente `ShellRegistry`, `sessions`, `elevated`, `share_cwd`** | Eigene `ShellRegistry` pro Prozess verhindert Namenskollisionen; `stdin.end()` ruft `session.close(CLOSE_GRACE)` → `shells.close_all()` auf. Mit `F-02` (`MCP_SHUTDOWN_GRACE_MS = 15000`) reicht die Frist auch für aktive Jobs + Shells. | **Bestätigt mit `F-02`.** |
| 6 | **`jobs`, `spool`, `task_view`, `call_mark`** | `call_mark::wait_in` ignoriert reguläre Dateien, **aber** `test-ai-plugin-task.py:628-630` verlangt ein leeres `mcp/sessions/` nach Sitzungsende, und Client-Cancel braucht ID-Übersetzung (`F-01`). Mit `Ä-01` (`mcp/sessions.lock`) und `F-01` vollständig geschützt. | **Erst mit `Ä-01` (+ `F-01`) zerstörungsfrei.** |
| 7 | **`masks`, `MaskLayer`, `shell_tool_guard`** | Zufalls-Platzhalter `⟦#…⟧` und `shell_tool_guard::LOCKED` sind pro Kindprozess isoliert; `MaskLayer` lädt externe Listenänderungen bereits alle `500 ms` bzw. bei unbekanntem Platzhalter nach (`mask_layer.rs:42, 139`). | **Bestätigt (zerstörungsfrei).** |
| 8 | **`screen`, `screen_window`, `screen_input`, `tcp_forward`, `apps`, `rdp`, `login`** | Unverändert; `rdp_shutdown::drain()` (`rdp_shutdown.rs:2`) und `login_shutdown::drain()` (`login_shutdown.rs:2`) laufen in `server.rs:431-432` nach `stdin.end()` regulär durch (abgesichert durch `F-02`). | **Bestätigt mit `F-02`.** |
| 9 | **`mcp_launcher`, Generations-Admittance, `UpdateStop`, Auto-Update** | `installation.rs:250-258` (`active_servers`) benötigte `lock.lock()` statt `lock.try_lock()` in `open_session_dir` (`Ä-02`) sowie sauberen Retry-Abbruch bei `shutdown()` (`Ä-04`). Danach vollständig kompatibel mit Generationswechsel und `UpdateStop`. | **Erst mit `Ä-02` und `Ä-04` zerstörungsfrei.** |
| 10 | **HTTP-Bridge-Abwärtskompatibilität** | Alle bestehenden Env-Variablen, Sicherheitsprüfungen und Endpunkte bleiben erhalten; `Ä-03` sichert den `__default__`-Header-Roundtrip, `Ä-04` leere Batches `[]` (`400`) und `clientInfo`, `F-03` stabiles `childRunning: true` bei aktivem Prewarm. | **Bestätigt mit `Ä-03`, `Ä-04`, `F-03`.** |
| 11 | **Dateigrößen- & Register-Vertrag (`AGENTS.md`)** | `session.rs` (~`245` Zeilen) und die drei neuen `.mjs`-Module (< `260` Zeilen) bleiben klar unter den Größengrenzen; das 6-Spalten-Schema von `docs/tests/register.tsv` stimmt mit `native/test-register.py` überein. | **Bestätigt (zerstörungsfrei).** |
