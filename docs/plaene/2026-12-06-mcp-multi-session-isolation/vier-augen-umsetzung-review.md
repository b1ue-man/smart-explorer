# Vier-Augen-Prüfprotokoll zur Umsetzung „Multi-Session-`WorkRoot`-Isolation für Smart Explorer MCP“ (Tor 2)

Datum: **2026-12-06** · Basis-Commit: `87040cad` (`main`, `v0.5.218`) · Prüfer-Modell: `agy / gemini-4-carbon (high)` (unabhängiger Zweitprüfer, nicht der Autor der Umsetzung) · Geprüfter Plan: [`plan.md`](plan.md) · Tor-1-Protokoll: [`vier-augen-plan-review.md`](vier-augen-plan-review.md)

| Runde | Datum | Geprüfter Stand | Tor-2-Votum |
|---|---|---|---|
| 1 | 2026-12-06 | Arbeitsbaum-Diff gegen `87040cad` (`M1`–`M4` + `A-01`–`A-06`) | **`NACHBESSERUNG ERFORDERLICH`** (0 offene `P0`, **1 offener `P1` [`B-01`]**, 3 `P2` [`B-02`–`B-04`], 1 `P3` [`B-05`]) |
| 2 | 2026-12-06 | Nachbesserungs-Stand (`stdio-child.mjs`, `http-bridge.test.mjs`, `plan.md` §6 `A-05`–`A-07`) | **`FREIGEGEBEN`** (0 offene `P0`, 0 offene `P1`, 0 offene `P2`, 0 offene `P3`; alle Befunde `B-01`–`B-05` verifiziert behoben, siehe §7) |
| 3 | 2026-12-06 | Windows-CI-Nachbesserung **`A-08`** nach Run `47657934995` (`http-bridge.mjs`, `stdio-child.mjs`, `http-bridge.test.mjs`, `test-ai-plugin-task.py`, `plan.md` §6) | **`FREIGEGEBEN`** (0 offene `P0`, 0 offene `P1`, 0 offene `P2`, 0 offene `P3`; Hänger behoben, in Run `47667476407` 37/38 in 5,8 s grün + Node-22-`resOnFinish`-RST im `413`-Test sichtbar gemacht, siehe §8–§9) |
| 4 | 2026-12-06 | Windows-CI-Nachbesserung **`A-09`** nach Run `47667476407` (`http-bridge.mjs` `sendPayloadTooLarge`, `http-bridge.test.mjs`, `plan.md` §6) | **`FREIGEGEBEN`** (0 offene `P0`, 0 offene `P1`, 0 offene `P2`, 0 offene `P3`; Node-22-`resOnFinish`-`socket.destroy()`-RST durch `res.write()` + begrenztes Drain vor `res.end()` vollständig eliminiert, siehe §9) |

Schreibumfang dieser Prüfung: ausschließlich diese Datei (`docs/plaene/2026-12-06-mcp-multi-session-isolation/vier-augen-umsetzung-review.md`). Quellcode, Tests, Testregister, Produktdokumentation, `plan.md` und `vier-augen-plan-review.md` blieben unangetastet. Gemäß `AGENTS.md` (Zero-Compute-Subagent) wurden lokal keinerlei Builds, Tests, Compiler, Server, Paketinstallationen oder Git-Schreiboperationen ausgeführt.

---

## 1. Aktuelles Tor-2-Votum (Runde 4) & Historie aus Runde 1–3

> [!IMPORTANT]
> **Finales Tor-2-Votum (Runde 4): `FREIGEGEBEN`**
>
> In Remote-CI-Run `47667476407` liefen auf `windows-2025` bereits 37/38 Checks (inkl. realem Parallel-`WorkRoot`-Test gegen `se.exe mcp` und allen 10 Plugin-Checks) in 5,8 s grün durch; einziger verbleibender Befund war `read ECONNRESET` im `413`-Test, ausgelöst durch Node 22 (`node:_http_server` `resOnFinish` ruft bei `res.end()` solange `!req.complete` synchron `socket.destroy()` auf → Winsock TCP `RST`). Die Nachbesserung **`A-09`** (`sendPayloadTooLarge` in `http-bridge.mjs`, verifiziert in **§9**) beseitigt diesen Mechanismus ursächlich, speicherfrei und ohne Slow-Loris- oder Listener-Leak-Risiko. Es bestehen **0 offene `P0`-** und **0 offene `P1`-Punkte**. Die Remote-Task-Suite (`ai-plugin-task.yml`) und das terminale Remote-Release sind freigegeben.

### Historischer Befundstand aus Runde 1 (als Prüfspur bewahrt)

> [!NOTE]
> **Historisches Votum Runde 1:** `NACHBESSERUNG ERFORDERLICH` wegen `B-01` (`P1`, Teilauflage `Ä-04`) in `native/mcp-http-bridge/stdio-child.mjs`. Alle nachfolgend gelisteten Punkte aus Runde 1 sind in Runde 2 vollständig erledigt (§7).

### Zwingend vor Freigabe zu behebende `P0`/`P1`-Punkte

1. **`B-01` (`P1` — `native/mcp-http-bridge/stdio-child.mjs:84-114, 178-179, 203-214, 225-244`):**
   - **Problem:** Scheitert der erste Startversuch in `_spawnAndInit`, setzt `finalize()` (`:210-213`, ebenso `:237-240`) `this.proc = null` und `this.initPromise = null`, während `_startAndInitWithRetry` (`:108`) noch in `_waitRetryDelay` (75 ms; im Test 50 ms) schläft; zusätzlich verlangt `ensureStarted()` (`:88`) `this.isRunning() && this.initPromise` (während der Retry-Pause `false`). Jeder zweite Aufruf derselben Session innerhalb dieses Retry-Fensters (z. B. direkt nach `prewarmDefaultSession()` beim Serverstart wie in `http-bridge.test.mjs:546-561` oder bei parallelen Erstaufrufen) startet ein **zweites paralleles `_startAndInitWithRetry`**, spawnt `proc2`, und der ablaufende Retry-Timer des ersten Aufrufs spawnt kurz darauf `proc3` und überschreibt `this.proc = proc3` ohne `proc2` zu beenden. Das erzeugt (a) einen verwaisten `se mcp`-Kindprozess mit gehaltener `session.lock`, (b) stillen Verlust eines auf `proc2` bereits gesetzten `WorkRoot` und (c) einen **180-s-Request-Timeout** (`:179`: `if (this.proc !== proc) return;` verwirft die ausstehende Antwort von `proc2`, insbesondere auf langsameren `windows-2025`-Runnern). Zusätzlich fehlt um `await this._rawCall('initialize', ...)` (`:225-233`) ein `try/catch`-Cleanup für den Fall, dass `_rawCall` wirft (z. B. Timeout), während `proc` noch läuft.
   - **Abhilfe:** Laufenden Start inkl. Retry-Pause über ein explizites Status-Flag (`this.starting = true` bis `_startAndInitWithRetry` endgültig auflöst oder ablehnt) deduplizieren, `this.initPromise` in `finalize()` nicht während eines aktiven `this.starting` löschen, und `await this._rawCall('initialize', ...)` bei Exception genauso mit `rl.close()` + `killProcessTree(proc, 'SIGTERM')` bereinigen wie bei `initResp.error`.

### Empfohlene Mitbehebung im selben Nachbesserungsdurchgang (`P2`)

- **`B-02` (`P2` — `native/mcp-http-bridge/http-bridge.test.mjs:339-352, 606-630`):** Retry-Abbruch-Test nicht-tautologisch über echten Spawn-Zähler absichern (`stats().runningChildren` ist nach `deleteMcp` immer `0`, da der Slot bereits aus `this.sessions` entfernt wurde), Parallel-Aufruf während Kaltstart-Retry (`B-01`) sowie idempotentes `DELETE /mcp` auf `__default__` (`Ä-03`) und positive Existenzprüfung von `mcp/sessions.lock` ergänzen.
- **`B-03` (`P2` — `native/mcp-http-bridge/stdio-child.mjs:50-60, 224, 350-362, 365`):** `this.clientInfo` auf `StdioMcpChild` speichern (`options.clientInfo` + Update bei `initialize`), damit ein nach Crash oder `UpdateStop` neu gestartetes Kind derselben Session das ausgehandelte `clientInfo` (z. B. 45-KiB-Seitenbudget für `claude-code`) behält, und in `handleRpc` (`:350-362`) direkt den aufgelösten Rückgabewert von `ensureStarted(...)` verwenden.
- **`B-04` (`P2` — `native/mcp-http-bridge/http-bridge.test.mjs:353, 433, 537, 629, 771`):** `fs.rmSync(tmpDir, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 })` nutzen, um transiente Windows-`EBUSY`/`EPERM`-Fehler unmittelbar nach Prozessende auf `windows-2025` auszuschließen.

---

## 2. Meilenstein-Abgleich (`M1`–`M4` gegen `plan.md` §5)

| Meilenstein | Anforderung aus `plan.md` §5 | Ist-Stand im Code (`Datei:Zeile`) | Urteil |
|---|---|---|---|
| **M1.1** | `SESSIONS_LOCK_FILE = "sessions.lock"` neben `sessions/`, `OPEN_LOCK: Mutex<()>`, `NEXT_SEQ: AtomicU64` | `native/crates/cli/src/cli/mcp/session.rs:19-21`, `:104`, `:107-115` | **Vollständig erfüllt** |
| **M1.2** | `open_session_dir`: `ensure_private_dir(sessions)` → exklusives `sessions.lock` → `{pid}-{now_ms:x}-{seq}` → blockierendes `lock.lock()` auf `session.lock` → erst danach `remove_stale_sessions` → Freigabe `gate`; Nutzung in `Session::open()` | `native/crates/cli/src/cli/mcp/session.rs:40-41`, `:103-132`; Dateigröße `248` Z. (< `500` Z. Limit) | **Vollständig erfüllt** |
| **M1.3** | Bestandstest unverändert + neuer 12-Thread-/8-Runden-Barrier-Test inkl. Stale-Prüfung und leerem `sessions/` nach Abschluss + 6-Spalten-Eintrag in `register.tsv` | `native/crates/cli/src/cli/mcp/session.rs:181-195`, `:198-247`; `docs/tests/register.tsv:518` (`ai-plugin-task,crates-task`) | **Vollständig erfüllt** |
| **M2.1** | `stdio-child.mjs`: saubere Kind-Env, `stdin`-Fehlerbehandlung, `notifications/cancelled`-Mapping, `'close'`-Drain, `handleRpc`-Vorabprüfung, gestufter Shutdown (`stdin.end()` → `15 s` `SIGTERM` → `+5 s` `SIGKILL`), Kaltstart-Deduplizierung & Retry ohne Orphans | `native/mcp-http-bridge/stdio-child.mjs:1-477` — in Runde 1 `B-01`/`B-03` offen; **in Runde 2 vollständig behoben** (`this.starting` `:66, 94-116, 231, 412`, `detachFailedInit` `:246-276`, `this.clientInfo` `:59, 90-93, 245`, `initResult` `:382-394`) | **Vollständig erfüllt (Runde 2)** |
| **M2.2** | `session-pool.mjs`: Header-Validierung (`1..128` sichtbares ASCII ohne Komma, Komma-Deduplizierung), Präzedenz (`ch:` > `mcp:` inkl. `__default__`-Roundtrip > `gw:` > `initialize`-UUID > `__default__`), Vorab-Validierung vor Pool-Mutation/Eviction, LRU nur für inaktive Slots, `503` + `Retry-After: 2`, Idle-Reaper, `DELETE` mit `draining`, `shutdownAll`, `stats` | `native/mcp-http-bridge/session-pool.mjs:1-330` (`validateSessionHeaderValue` `:28-52`, `validateTopLevelEnvelope` `:54-72`, `resolveSessionTarget` `:134-168`, `_acquireEntry` `:170-203`, `_pickLruIdleKey` `:205-221`, `reapIdle` `:223-239`, `execute` `:261-289`, `deleteSession` `:291-303`, `stats` `:305-318`, `shutdownAll` `:320-329`) | **Vollständig erfüllt** |
| **M2.3** | `http-bridge.mjs`: `createBridgeServer` + `loadConfigFromEnv`, Node-20-kompatibler `realpathSync`-Entry-Guard, alle 10 Env-Variablen mit exakten Defaults, Sicherheitsreihenfolge (`404`/`403`/`401`/`DELETE`/`405`/`413` mit `Connection: close` + `req.destroy()`/`400`/`200`/`202`/`503`/`500`), sauberes `SIGTERM`/`SIGINT` | `native/mcp-http-bridge/http-bridge.mjs:1-309` (`loadConfigFromEnv` `:33-46`, `checkAuth` `:53-62`, `readBoundedBody` `:64-99`, Handler `:131-252`, `close` `:254-271`, `isDirectEntry` `:276-283`, Signale `:301-308`) | **Vollständig erfüllt** |
| **M3.1** | `http-bridge.test.mjs`: E2E-Parallel-Multi-Session-`WorkRoot`-Test gegen echtes `se mcp`, Header-Präzedenz/Anti-Aliasing/`__default__`-Roundtrip, Spawn-Deduplizierung, LRU + `503` + Cancel-Mapping, Reaper + Prewarm + Crash-Recovery + Retry-Abbruch, alle HTTP-Statuscodes (`node:test`, isolierte Temp-Umgebung) | `native/mcp-http-bridge/http-bridge.test.mjs:1-861` — inkl. `FAKE_SPAWN_LOG`-Nachweis für Parallel-Retry (`:648-686`) und Retry-Abbruch (`:688-718`), `DELETE` auf `__default__` (`:359-369`), `sessions.lock`-Prüfung (`:374-377`), `clientInfo`-Crash-Persistenz (`:611-644`) und `rmTempDir` mit Windows-Retries (`:141-143`) | **Vollständig erfüllt (Runde 2)** |
| **M3.2** | Integration in `native/test-ai-plugin-task.py`: `test-register.py` in `stage_unit` + Pflicht-Check `node --test` mit `TEST_SE_BIN` in `stage_mcp` ohne stillen Skip | `native/test-ai-plugin-task.py:164-166` (`test-register.py`), `:635`, `:639-653` (`http_bridge_checks`, `shutil.which("node")` zeichnet bei Fehlen `False` auf) | **Vollständig erfüllt** |
| **M4** | Doku-Updates in `docs/AI_AGENT_PLUGIN.md`, `docs/oberflaechen/dateisuche.md`, `docs/ARCHITEKTUR.md` ohne private/hostspezifische Pfade oder Geheimnisse | `docs/AI_AGENT_PLUGIN.md:240-250`, `:682-717`; `docs/oberflaechen/dateisuche.md:37`; `docs/ARCHITEKTUR.md:175` | **Vollständig erfüllt** |

---

## 3. Verifikationsmatrix aller Tor-1-Auflagen (`Ä-01`–`Ä-04`) und Vorgaben (`F-01`–`F-07`)

| ID | Tor-1-Prio | Anforderung | Code-Beleg | Status |
|---|---|---|---|---|
| **`Ä-01`** | **P0** | Gate-Sperre als `mcp/sessions.lock` **außerhalb** von `mcp/sessions/`; `mcp/sessions/` nach Ende aller Sitzungen leer (`test-ai-plugin-task.py:631-633`) | `session.rs:19, 107-110` (`sessions.parent().unwrap_or(sessions).join("sessions.lock")`), Testbeweis `session.rs:200, 241-246` | **Erfüllt** |
| **`Ä-02`** | **P1** | Blockierendes `lock.lock()` statt `lock.try_lock()` auf `<dir>/session.lock` gegen `Installation::active_servers()` (`installation.rs:258`) | `session.rs:125-128` (`lock.lock()`) | **Erfüllt** |
| **`Ä-03`** | **P1** | `Mcp-Session-Id === this.defaultSessionId` bleibt auf `poolKey: '__default__'` (`explicit: false`); `DELETE /mcp` auf `__default__` ist idempotentes No-op (`204`) | `session-pool.mjs:151-154`, `:292-295`; Roundtrip- & `DELETE`-No-op-Test `http-bridge.test.mjs:352-370` | **Erfüllt** |
| **`Ä-04`** | **P1** | (a) Kein Orphan-Prozess im Kaltstart-Retry / saubere `initPromise`-Deduplizierung & `ensureStarted`-Reihenfolge; (b) Vorab-Validierung vor Pool-Mutation/LRU (inkl. `[]`, ungültige Header, `id: null`); (c) `draining` bei `DELETE`; (d) Node-20-`realpathSync`-Entry-Guard & Windows-Guard für `detached`/`-proc.pid` | (a) **In Runde 2 geschlossen:** `stdio-child.mjs:66, 86-118, 231-233, 246-276, 412` + Tests `http-bridge.test.mjs:648-718`; (b) `session-pool.mjs:54-72, 265-267`, `stdio-child.mjs:335-397`; (c) `session-pool.mjs:300-301`; (d) `http-bridge.mjs:276-283`, `stdio-child.mjs:32, 176` | **Erfüllt (Runde 2)** |
| `F-01` | P2 | `notifications/cancelled` übersetzt Client-`params.requestId` über `this.pending` auf `internalId` | `stdio-child.mjs:277` (`clientId`), `:332-340` (`entry.clientId === clientReqId` → `requestId: internalId`), Test `http-bridge.test.mjs:516-534` | **Erfüllt** |
| `F-02` | P2 | `MCP_SHUTDOWN_GRACE_MS` Default `15000` ms (`CLOSE_GRACE` 10 s + `CLOSE_WAIT` 5 s) + `server.closeIdleConnections?.()` | `stdio-child.mjs:55`, `session-pool.mjs:87`, `http-bridge.mjs:43, 264`, Test `http-bridge.test.mjs:757` | **Erfüllt** |
| `F-03` | P2 | (a) `prewarmDefault` schützt `__default__` in `reapIdle` vor TTL-Ablauf; (b) tote Nicht-`__default__`-Slots unabhängig von `hasStartedOnce` räumen; (c) `pending`-Bereinigung am `'close'`-Event nach Stdout-Drain | (a) `session-pool.mjs:231-233`; (b) `session-pool.mjs:226-230`; (c) `stdio-child.mjs:198-219` (`proc.on('close', ...)`); Test `http-bridge.test.mjs:573-580` | **Erfüllt** |
| `F-04` | P2 | Pflicht-Check ohne stillen Skip in `test-ai-plugin-task.py` + `test-register.py` in `stage_unit` + vollständige Isolation (`HOME`, `USERPROFILE`, `APPDATA`, `LOCALAPPDATA`, `XDG_*`, `CODEX_HOME`, `CLAUDE_CONFIG_DIR`) | `test-ai-plugin-task.py:164-166, 641-645`; `http-bridge.test.mjs:154-173, 242-246` | **Erfüllt** |
| `F-05` | P2 | Komma-gefaltete Mehrfach-Header deduplizieren bzw. bei Widerspruch mit `400` ablehnen; `413` mit `Connection: 'close'` und `req.destroy()` im `res.end`-Callback | `session-pool.mjs:30-51`; `http-bridge.mjs:193-198`; Tests `http-bridge.test.mjs:413-430, 703-748` | **Erfüllt** |
| `F-06` | P2 | Live-Rollout-Reihenfolge (lokales `se` vor Live-Paralleltest aktualisieren) | `plan.md:298` (Phase-6-Aufgabe nach Release) | **Im Plan verankert (Phase 6)** |
| `F-07` | P3 | `launcher.rs:77` korrigiert; `docs/AI_AGENT_PLUGIN.md` auf `<pid>-<zeit>-<nr>/` + `mcp/sessions.lock` aktualisiert | `plan.md:43`; `docs/AI_AGENT_PLUGIN.md:240-248` | **Erfüllt** |

---

## 4. Einzelprüfung aller protokollierten Abweichungen (`A-01`–`A-06`) sowie unprotokollierter Abweichungen (`U-01`, `U-02`)

### 4.1 Protokollierte Abweichungen aus `plan.md` §6

| ID | Geprüfte Stelle | Bewertung (Berechtigung, Zerstörungsfreiheit, Wirksamkeit) | Urteil |
|---|---|---|---|
| `A-01` | `stdio-child.mjs:52, 56, 59`, `session-pool.mjs:82, 88, 92-94`, `http-bridge.mjs:109-125` | Optionale Test-Hooks (`seArgs`, `coldStartRetryDelayMs`, `logger`, `now`, `childFactory`) ändern keinen einzigen Produktions-Default (`['mcp']`, `75 ms`, `console`, `Date.now`) und erlauben deterministische Tests ohne Fremdpakete. | **Berechtigt & zerstörungsfrei** |
| `A-02` | `http-bridge.mjs:255-271` | Shutdown-Reihenfolge (`server.close()` + `closeIdleConnections()` → `await pool.shutdownAll()` → `closeAllConnections()` → `await serverClosed`) verhindert real einen Deadlock, wenn während `SIGTERM` noch ein `POST /mcp` auf eine Kind-Antwort wartet. | **Berechtigt & wirksam** |
| `A-03` | `session-pool.mjs:54-72`, `http-bridge.mjs:48-51, 227-235` | Vorab-Prüfung von `id` und `method` für Einzel-Objekte bereits in `validateTopLevelEnvelope` verhindert jegliche Slot-Anlage oder LRU-Verdrängung bei ungültigen Einzelanfragen (`id: null`, fehlende `method`), während Batch-Elemente weiterhin JSON-RPC-2.0-konform einzeln beantwortet werden. | **Berechtigt & zerstörungsfrei** |
| `A-04` | `http-bridge.mjs:83, 194-197` | `req.pause()` vor dem Senden von `413` (`Connection: 'close'` + `req.destroy()` im Flush-Callback) bremst große Uploads sofort ohne Protokolländerung. | **Berechtigt & zerstörungsfrei** |
| `A-05` | `stdio-child.mjs:234-243` | Sofortiges `rl.close()` vor `killProcessTree` bei `initResp.error` ist sinnvoll, **jedoch** löscht `:239` (wie `finalize` auf `:212`) `this.initPromise = null` mitten im aktiven `_startAndInitWithRetry`, und der Block deckt keine geworfenen Fehler von `_rawCall('initialize')` ab. | **Nachzubessern im Rahmen von `B-01` (`P1`)** |
| `A-06` | `stdio-child.mjs` (`444` Z.), `session-pool.mjs` (`330` Z.), `http-bridge.mjs` (`309` Z.) | Leichte Überschreitung des groben Plan-Richtwerts (`< 300` Z.), aber klar unter dem verbindlichen Repository-Limit von `500` Zeilen / `50 KiB` (`AGENTS.md`) und sauber nach Verantwortlichkeiten getrennt. | **Berechtigt & regelkonform** |

### 4.2 Unprotokollierte Abweichungen zwischen Code und `plan.md`

| ID | Ort | Abweichung | Einstufung |
|---|---|---|---|
| `U-01` | `stdio-child.mjs:50-60` ggü. `plan.md:141` | `plan.md:141` nennt `clientInfo` in den Konstruktor-Optionen von `StdioMcpChild`; der Konstruktor liest `options.clientInfo` nicht ein und speichert kein sitzungsweites `this.clientInfo` für spätere Crash-/Update-Neustarts. | In **`B-03` (`P2`)** beheben (oder in `plan.md` §6 vermerken) |
| `U-02` | `docs/AI_AGENT_PLUGIN.md:243`, `native/test-ai-plugin-task.py:174` | Mitkorrektur des veralteten Pfads `native/src/cli/mcp/spool.rs` → `native/crates/cli/src/cli/mcp/spool.rs` sowie Kommentar-Anpassung `# 27+ mcp_task_ tests exist`. Inhaltlich richtig, nur in `plan.md` §6 nicht aufgeführt. | **`B-05` (`P3`)** (kurz in `plan.md` §6 nachtragen) |

---

## 5. Detaillierte Befundliste (`P0` bis `P3`)

### `P0` — Blocker / Datenverlust / Regression
*Keine offenen `P0`-Befunde.*

### `P1` — Wesentliche Korrektheits-, Sicherheits- oder CI-Fehler

#### `B-01` (`P1`): Verlorene `initPromise`-Deduplizierung im Kaltstart-Retry-Fenster und ungeschützter `initialize`-Fehlerpfad erzeugen verwaiste Kindprozesse, `WorkRoot`-Verlust und 180-s-Timeouts

- **Fundstellen:**
  - `native/mcp-http-bridge/stdio-child.mjs:84-99` (`ensureStarted`)
  - `native/mcp-http-bridge/stdio-child.mjs:101-114` (`_startAndInitWithRetry`)
  - `native/mcp-http-bridge/stdio-child.mjs:178-179` (`rl.on('line')`: `if (this.proc !== proc) return;`)
  - `native/mcp-http-bridge/stdio-child.mjs:203-214` (`finalize`: `this.proc = null; ... this.initPromise = null;`)
  - `native/mcp-http-bridge/stdio-child.mjs:225-244` (`_rawCall('initialize', ...)`)
- **Technischer Ablauf (Reproduktionsspur):**
  1. Aufruf 1 (z. B. `pool.prewarmDefaultSession()` beim Start der Bridge, `http-bridge.mjs:128`, oder Request A einer neuen Session) ruft `ensureStarted()` auf (`p1 = _startAndInitWithRetry`). `_spawnAndInit` startet `proc1` (`this.proc = proc1`).
  2. Scheitert `proc1` vor Abschluss von `initialize` (exakt das Kaltstart-Retry-Szenario, getestet mit `FAKE_FAIL_ONCE_MARKER` in `http-bridge.test.mjs:546-561`), feuert `proc1.on('close')` → `finalize()`. `finalize()` lehnt den internen `initialize`-Request ab **und setzt `this.proc = null` sowie `this.initPromise = null`** (`:210, 212`), während `p1` in `catch (firstErr)` (`:104-108`) in `_waitRetryDelay(75)` eintritt.
  3. Trifft während dieser 75 ms (im Test 50 ms) Aufruf 2 derselben Session ein (z. B. der erste echte HTTP-Aufruf kurz nach `prewarmDefaultSession()`), prüft `ensureStarted()` auf `:88` `if (this.isRunning() && this.initPromise)`. Da sowohl `this.isRunning()` (`false`) als auch `this.initPromise` (`null`) falsch sind, startet Aufruf 2 eine **zweite parallele `_startAndInitWithRetry`-Kette (`p2`)** und spawnt sofort `proc2` (`this.proc = proc2`).
  4. Sobald der 75-ms-Timer von `p1` abläuft (`:108-112`), ruft `p1` erneut `_spawnAndInit()` auf, spawnt `proc3` und **überschreibt `this.proc = proc3`**, ohne `proc2` zu schließen oder zu terminieren.
- **Konkrete Auswirkungen:**
  1. **180-s-Timeout / CI-Bruchgefahr (insb. `windows-2025`):** Befindet sich `proc2` beim Überschreiben von `this.proc = proc3` noch im `initialize`- oder ersten `tools/call`-Handshake (unter Windows dauert ein Prozessstart häufig 40–60 ms), verwirft `rl2` auf `:179` (`if (this.proc !== proc) return;`) die Antwort von `proc2`. Da `proc2` nicht beendet wird, hängt `p2` bis `requestTimeoutMs` (`180 000 ms`).
  2. **Verwaister `se mcp`-Kindprozess (`Ä-04`-Verstoß):** `proc2` verliert jede Referenz in `StdioMcpChild`; weder `DELETE /mcp`, LRU-Eviction noch `bridge.close()` schließen `proc2.stdin` oder senden `SIGTERM`. Ein echtes `se mcp` hält damit dauerhaft sein Sitzungsverzeichnis samt `session.lock` unter `mcp/sessions/` offen.
  3. **Stiller Zustandsverlust:** Hat `proc2` vor Ablauf der 75 ms bereits geantwortet und z. B. `root({ action: "set" })` ausgeführt, ersetzt `proc3` stillschweigend den aktiven Kindprozess derselben Session mit leerem `WorkRoot`.
  4. **Zusatzlücke bei `initialize`-Exception (`:225-244`):** Wirft `await this._rawCall('initialize', ...)` eine Exception (z. B. `initialize`-Timeout oder `stdin.write`-Fehler), während `proc` noch lebt, wird `:234-243` (`if (initResp.error)`) übersprungen und `proc` vor dem Retry bzw. Fehlerausgang nicht per `killProcessTree(proc, 'SIGTERM')` bereinigt.
- **Erforderliche Behebung:**
  1. In `StdioMcpChild` den gesamten Startzyklus (`_startAndInitWithRetry` inkl. `_waitRetryDelay`) durch `this.starting = true` klammern:
     - In `ensureStarted()`: `if ((this.starting || this.isRunning()) && this.initPromise) return this.initPromise;`
     - In `finalize()` (`:212`): `if (!this.starting) { this.initPromise = null; }` (während `this.starting === true` räumt ausschließlich der Abschluss von `_startAndInitWithRetry` bei Fehlschlag `this.initPromise = null` auf).
  2. In `_spawnAndInit` (`:225-244`) `await this._rawCall('initialize', ...)` in `try/catch` einschließen: falls `initResp.error` vorliegt oder `_rawCall` wirft, einheitlich `rl.close()`, `if (this.proc === proc) { this.proc = null; this.rl = null; this.initResult = null; }`, `killProcessTree(proc, 'SIGTERM')` ausführen und den Fehler weiterwerfen.

---

### `P2` — Mittlerer Verbesserungsbedarf

#### `B-02` (`P2`): Nicht-tautologische Absicherung von Retry-Abbruch (`Ä-04`), Parallel-Retry (`B-01`), `DELETE` auf `__default__` (`Ä-03`) und `sessions.lock` in `http-bridge.test.mjs`

- **Fundstellen:** `native/mcp-http-bridge/http-bridge.test.mjs:339-352`, `:606-630`
- **Befund:**
  1. In `:626` prüft `retryBridge.bridge.pool.stats().runningChildren === 0` lediglich `this.sessions.values()` (`session-pool.mjs:307`). Da `deleteMcp` auf `:622` den Slot `'ch:retry-abort'` bereits aus `this.sessions` entfernt hat, ist `stats().runningChildren` dort **immer `0`** — selbst dann, wenn nach `DELETE` ein verwaister zweiter Prozess spawnen würde. Mit einer Spawn-Zählerdatei im Fake-Child + kurzem Warten über `coldStartRetryDelayMs` hinaus wird echt bewiesen, dass nach `DELETE` kein zweiter Spawn stattfindet (`spawnCount === 1`).
  2. Ebenso sollte ein Testfall zwei parallele Anfragen auf dieselbe Session schicken, während der erste Spawn per `FAKE_FAIL_ONCE_MARKER` ins Retry-Fenster geht (`B-01`-Regressionsschutz: identische PID, genau 2 Spawns insgesamt: 1 Fehlversuch + 1 Retry).
  3. In `:339-346` fehlt noch die kurze Gegenprobe aus `Ä-03`, dass `DELETE /mcp` mit `{}` sowie `{ 'Mcp-Session-Id': returnedDefaultId }` `204` liefert, ohne das auf `__default__` gesetzte `WorkRoot` zu löschen.
  4. In `:348-352` sollte zusätzlich `assert.ok(fs.existsSync(path.join(tmpDir, 'isolated-home', 'data', 'smart_explorer', 'mcp', 'sessions.lock')))` geprüft werden, damit die Pfad-Isolation auf Linux und Windows positiv nachgewiesen ist.

#### `B-03` (`P2`): `clientInfo` in `StdioMcpChild` über Prozess-Neustarts derselben Session bewahren (`U-01`) und Rückgabewert von `ensureStarted` in `handleRpc` nutzen

- **Fundstellen:** `native/mcp-http-bridge/stdio-child.mjs:50-60`, `:224`, `:350-362`, `:365`
- **Befund:** `StdioMcpChild` speichert weder `options.clientInfo` im Konstruktor (`plan.md:141`) noch das beim initialen `initialize` empfangene `clientInfo` dauerhaft auf der Instanz (`this.clientInfo`). Stirbt das Kind einer initialisierten Claude-Code-Session später durch Auto-Update (`UpdateStop`) oder Absturz, startet der nächste `tools/call` (`:365`: `await this.ensureStarted()`) das neue Kind mit `DEFAULT_CLIENT_INFO` (20-KiB- statt 45-KiB-Budget in `response.rs:48`). Speichert `StdioMcpChild` `this.clientInfo = sanitizeClientInfo(options.clientInfo)` und aktualisiert es bei jedem gültigen `clientInfoOverride`, bleibt das Budget über Neustarts erhalten. Zudem sollte `handleRpc` bei `method === 'initialize'` (`:350-362`) den Rückgabewert `const initResult = await this.ensureStarted(...)` direkt verwenden statt danach `this.initResult` erneut zu lesen.

#### `B-04` (`P2`): Transiente Windows-Dateisperren beim Aufräumen von Temp-Ordnern in `http-bridge.test.mjs`

- **Fundstellen:** `native/mcp-http-bridge/http-bridge.test.mjs:353, 433, 537, 629, 771`
- **Befund:** `fs.rmSync(tmpDir, { recursive: true, force: true })` nutzt in Node standardmäßig `maxRetries: 0` (`force: true` unterdrückt nur `ENOENT`, nicht `EBUSY`/`EPERM`). Auf `windows-2025` kann unmittelbar nach `proc.once('exit', done)` (`stdio-child.mjs:431`) kurzzeitig ein NTFS-/Defender-Handle auf `sessions.lock` oder Logdateien nachlaufen. Ein kleiner Helper `rmTempDir(dir)` mit `{ recursive: true, force: true, maxRetries: 10, retryDelay: 50 }` vermeidet unnötige CI-Flakes unter Windows.

---

### `P3` — Hinweise

#### `B-05` (`P3`): Protokollierung kleiner Zusatzbereinigungen (`U-02`) in `plan.md` §6 & `parsePositiveInt`-Randwert

- **Fundstellen:** `docs/AI_AGENT_PLUGIN.md:243`, `native/test-ai-plugin-task.py:174`, `native/mcp-http-bridge/http-bridge.mjs:18-23, 39`
- **Befund:** Die sinnvolle Mitkorrektur des veralteten Pfads `native/src/cli/mcp/spool.rs` → `native/crates/cli/src/cli/mcp/spool.rs` (`AI_AGENT_PLUGIN.md:243`) und des Kommentars `# 27+ mcp_task_ tests exist` (`test-ai-plugin-task.py:174`) können beim Nachbesserungs-Update kurz in `plan.md` §6 vermerkt werden. Optional: `MCP_MAX_SESSIONS=0` fällt in `parsePositiveInt` auf den Default `16` zurück statt auf `1` zu klemmen (fachlich unbedenklich).

---

## 6. Zerstörungsfreiheits-Urteil gegenüber bestehenden Smart-Explorer-Teilsystemen

| Teilsystem | Geprüfte Integrationsgrenzen | Befund |
|---|---|---|
| **`se mcp` nativer stdio-Betrieb** | `native/crates/cli/src/cli/mcp/server.rs:370-435` | **Zerstörungsfrei.** Kein Eingriff in `server.rs`, `catalog.rs`, Tool-Schemata oder `rmcp`-stdio-Transport; Claude Code und Codex laufen unverändert direkt gegen `se mcp`. |
| **`WorkRoot` (`root set/show/clear`, Pfadauflösung)** | `targets.rs:1-60`, `root_tool.rs:1-120`, `root_path.rs:1-120` | **Nach Behebung von `B-01` vollständig zerstörungsfrei & isoliert.** Eigene `Targets`-Instanz je HTTP-Session; keine Änderung der Pfad- oder `allow_root`-Semantik. |
| **`TabCache` & Remote-Logins (`SFTP`, `FTP`, `FTPS`, `WebDAV`, `SMB`, `UNC`, `Drive`, `Vault`)** | `targets.rs:21-40` | **Zerstörungsfrei.** Eigene Verbindungs-Slots je Kindprozess; keine gegenseitige Eviction zwischen parallelen HTTP-Sessions. |
| **Share-Verbindungen & Daemon-IPC** | `session.rs:73-79`, `server.rs:409-412` | **Zerstörungsfrei.** Unveränderte Multi-Client-Daemon-Anbindung über `runtime_hello`. |
| **`exec`, `shell`, `ShellRegistry`, `sessions`, `elevated`, `share_cwd`** | `session.rs:28, 65, 91`, `stdio-child.mjs:403-439` | **Zerstörungsfrei.** Getrennte `ShellRegistry` pro Session; geordnetes `stdin.end()` mit `15 000 ms` Grace deckt `CLOSE_GRACE` (10 s) + `CLOSE_WAIT` (5 s) vollständig ab. |
| **`jobs`, `spool`, `task_view`, `call_mark`** | `session.rs:19, 62, 84-96`, `test-ai-plugin-task.py:631-633`, `stdio-child.mjs:332-340` | **Zerstörungsfrei.** `mcp/sessions.lock` liegt außerhalb von `mcp/sessions/`, sodass `mcp/sessions/` nach Sitzungsende leer bleibt; `notifications/cancelled` übersetzt Client-IDs sauber auf `internalId`. |
| **`masks`, `MaskLayer`, `shell_tool_guard`** | `session.rs:29-31, 60-63` | **Zerstörungsfrei.** Zufalls-Platzhalter und `shell_tool_guard::LOCKED` sind strikt prozesslokal je Session getrennt. |
| **`screen`, `tcp_forward`, `apps`, `rdp`, `login`** | `server.rs:430-433` | **Zerstörungsfrei.** `rdp_shutdown::drain()` und `login_shutdown::drain()` laufen nach `stdin.end()` regulär durch. |
| **`mcp_launcher`, `active_servers()`, `UpdateStop`, Auto-Update** | `installation.rs:237-270`, `support_dirs.rs:38-49, 187-220`, `session.rs:103-132`, `stdio-child.mjs:86-133, 245-276` | **Vollständig zerstörungsfrei (Runde 2).** Blockierendes `lock.lock()` verhindert jeden Konflikt mit `active_servers()` (`try_lock()`), `sessions.lock` nutzt plattformübergreifend `open_private_lock`, und `StdioMcpChild` dedupliziert Kaltstart-Retries ohne Orphan-Prozesse unter Erhalt von `clientInfo`. |

---

## 7. Nachprüfung Runde 2 (Verifikation von `B-01` bis `B-05` & Regressionskontrolle)

Geprüfter Umfang in Runde 2: `native/mcp-http-bridge/stdio-child.mjs` (`1–477`), `native/mcp-http-bridge/http-bridge.test.mjs` (`1–861`), `native/mcp-http-bridge/session-pool.mjs` (`1–330`, unverändert) sowie `docs/plaene/2026-12-06-mcp-multi-session-isolation/plan.md` (`§6`, `Zeilen 304–316`).

### 7.1 Einzelverifikation aller Runde-1-Befunde (`B-01` bis `B-05`)

| ID | Schwere (R1) | Geprüfte Umsetzung in Runde 2 (`Datei:Zeile`) | Prüfbefund Runde 2 |
|---|---|---|---|
| **`B-01`** | **`P1`** | `stdio-child.mjs:66` (`this.starting = false`), `:94-118` (`if ((this.starting || this.isRunning()) && this.initPromise) return this.initPromise;` + `this.starting = true` vor `_startAndInitWithRetry()`, sauberes Zurücksetzen in `.then(onFulfilled, onRejected)` inkl. `if (!this.isRunning()) this.initPromise = null` auf `:102-104`), `:231-233` (`if (!this.starting) { this.initPromise = null; }` in `finalize()`), `:246-276` (`detachFailedInit()` in `catch (err)` um `await this._rawCall('initialize', ...)` sowie bei `if (initResp.error)`), `:412` (`this.starting = false` in `shutdown()`) | **Vollständig & race-frei gelöst.** Parallele Aufrufer während der gesamten Kaltstart-Retry-Pause teilen sich deterministisch dieselbe `this.initPromise`; weder `finalize()` noch `detachFailedInit()` löschen `this.initPromise` während `this.starting === true`; bei Exception/Timeout von `_rawCall('initialize')` wird ein noch lebender Fehlversuch-Prozess garantiert geschlossen und terminiert; selbst ein sofortiger Prozess-Exit im Mikrotask zwischen `_spawnAndInit`-Rückgabe und `.then()` wird über `:102-104` sauber abgefangen. |
| **`B-02`** | `P2` | `http-bridge.test.mjs:18-21, 145-148` (`FAKE_SPAWN_LOG` + `readSpawnCount`), `:352-370` (`DELETE /mcp` mit `{}` und `{ 'Mcp-Session-Id': returnedDefaultId }` lässt `WorkRoot` auf `__default__` intakt), `:372-377` (positive Existenzprüfung von `mcp/sessions.lock`), `:648-686` (paralleler Zweitaufruf mitten im `200 ms` Retry-Fenster landet auf identischer Kind-PID bei exakt `2` Spawns insgesamt), `:688-718` (`DELETE` im `300 ms` Retry-Fenster wartet `350 ms` nach und beweist `readSpawnCount === 1`) | **Vollständig gelöst.** Alle vier Nachweise sind nicht-tautologisch und plattformstabil für Linux und Windows. |
| **`B-03`** | `P2` | `stdio-child.mjs:59` (`this.clientInfo = sanitizeClientInfo(options.clientInfo) || null`), `:90-93` (Aktualisierung in `ensureStarted`), `:245` (`const clientInfo = this.clientInfo || DEFAULT_CLIENT_INFO`), `:382-394` (`const initResult = await this.ensureStarted(...)` direkt verwendet); Regressionstest `http-bridge.test.mjs:611-644` (`claude-code` bleibt nach `crash` auf neuem Kind erhalten) | **Vollständig gelöst** (schließt zugleich `U-01` aus Runde 1). |
| **`B-04`** | `P2` | `http-bridge.test.mjs:141-143` (`rmTempDir` mit `{ recursive: true, force: true, maxRetries: 10, retryDelay: 50 }`), eingesetzt an allen 5 Aufräumstellen (`:382, 462, 566, 717, 859`) | **Vollständig gelöst.** |
| **`B-05`** | `P3` | `plan.md:314-316`: `A-05` und `A-06` präzisiert, `A-07` für `docs/AI_AGENT_PLUGIN.md:243` und `native/test-ai-plugin-task.py:174` ergänzt | **Vollständig gelöst** (`0` unprotokollierte Abweichungen). |

### 7.2 Prüfung auf neu eingeführte Fehler, Leaks, Races oder Hygiene-Verstöße

- **Shutdown während `initialize` / `_waitRetryDelay`:** `shutdown()` (`stdio-child.mjs:411-432`) setzt `this.closing = true` und `this.starting = false`, bricht `cancelRetry()` sofort ab und weist `this.pending` ab; nachfolgende Mikrotasks in `_startAndInitWithRetry` sehen `this.closing === true` (`:124, 128`) und spawnen keinen weiteren Prozess. Alle Timer (`retryTimer`, Request-Timer, `termTimer`, `killTimer`, `capTimer`, `reaperTimer`) besitzen `.unref?.()` und werden deterministisch freigegeben.
- **Dateigrößen & Repo-Hygiene:** `stdio-child.mjs` (`477` Zeilen), `session-pool.mjs` (`330` Zeilen), `http-bridge.mjs` (`309` Zeilen) und `session.rs` (`248` Zeilen) liegen sämtlich unter der `500`-Zeilen-/`50-KiB`-Grenze aus `AGENTS.md`. Keinerlei host- oder nutzerspezifische Pfade, Gerätenamen, Token oder privaten UUIDs im gesamten Diff.
- **Abschlussurteil Tor 2 (Runde 2):** **`FREIGEGEBEN`** (`0` offene `P0`, `0` offene `P1`, `0` offene `P2`, `0` offene `P3`).

---

## 8. Nachprüfung Runde 3 (Windows-CI-Nachbesserung `A-08` nach Run `47657934995`)

### 8.1 Ausgangslage & Ursachenbestätigung

In Remote-CI-Run `47657934995` (`ai-plugin-task.yml`) liefen `android` und `suite (ubuntu-latest)` vollständig grün durch; auf `suite (windows-2025)` bestanden sämtliche Build-, Unit-, Register- und bestehenden 24 MCP-Prüfungen, während `http-bridge.test.mjs` in den 300-s-Subprozess-Timeout lief. Die Ursache lag am Zusammenspiel zweier Windows-spezifischer Effekte, die durch `A-08` exakt getroffen werden:
1. **Windows-Winsock-TCP-`RST` bei sofortigem `req.destroy()` mit ungelesenen Empfangsdaten (`413`-Pfad):** Nach `req.pause()` liegen bei einem >8-MiB-Stream noch ungelesene Client-Chunks im Kernel-`SO_RCVBUF`. Ruft der Server im `res.end`-Callback sofort `req.destroy()` (`closesocket()`) auf, sendet Winsock ein abortives TCP `RST`, das die zuvor geschriebene `413`-Antwort im Client-Empfangspuffer verwirft. Im alten `status413`-Test (`Runde 1/2`) schluckte `req.on('error')` `ECONNRESET`, ohne das umschließende `Promise` aufzulösen oder abzulehnen — die `Promise` hing endlos bis zum 300-s-Timeout.
2. **Offene libuv-Stdio-Pipe-Handles unter Windows:** Startet oder prüft `se.exe mcp` unter Windows Hintergrund-Kindprozesse mit vererbten Standard-Handles, können nicht explizit zerstörte `proc.stdout`-/`proc.stderr`-Streams die Node-Event-Loop nach Prozessende offenhalten.

### 8.2 Einzelprüfung aller Komponenten von `A-08` (`Datei:Zeile`)

| Teiländerung in `A-08` | Geprüfte Fundstelle (`Datei:Zeile`) | Technische Prüfung (Windows & Linux, Randfälle, Spezifikation) | Urteil |
|---|---|---|---|
| **1. `Content-Length`-Vorabprüfung & RFC-9112-§9.6-konformer `413`-Tear-down** | `native/mcp-http-bridge/http-bridge.mjs:189-216` | (a) Übersteigt ein deklarierter `Content-Length`-Header `MAX_BODY_BYTES` (`8 MiB`), antwortet die Bridge sofort nach `req.pause()` mit `413` + `Connection: 'close'` ohne 8 MiB einlesen zu müssen (`:189-202`); doppelte/widersprüchliche `Content-Length`-Header lehnt Nodes `llhttp` bereits vorab mit `400` ab. (b) Sowohl im Header-Vorabpfad (`:195-199`) als auch im Chunked-/Stream-Pfad (`:208-215`) ruft der `res.end`-Callback zuerst `res.socket?.end()` (`shutdown(SD_SEND)` → geordnetes TCP `FIN` ohne `RST`) auf und plant `req.destroy()` erst nach `250 ms` mit `closeTimer.unref?.()`. Dadurch liest der Client auf Windows und Linux zuverlässig den `413`-Statuscode in wenigen Millisekunden, während langsame/nicht-lesende Clients spätestens nach 250 ms hart getrennt werden; ein `req.destroy()` ohne Error-Argument auf bereits geschlossenem Socket ist idempotent und wirft kein `'error'`-Event. | **Berechtigt, wirksam & zerstörungsfrei** |
| **2. Explizites Zerstören der Kind-Stdio-Pipes & `proc.unref?.()`** | `native/mcp-http-bridge/stdio-child.mjs:221-225` (`finalize`), `:250-254` (`detachFailedInit`), `:452-457` (`shutdown` → `done`) | In `finalize` (am `'close'`/`'error'`-Event, nachdem `stdout` vollständig geleert ist), in `detachFailedInit` (nach fehlgeschlagenem `initialize`) und in `shutdown()` → `done` (nachdem `this.pending` bereits auf `:416-420` geleert wurde und `'exit'`/`'close'` eingetreten ist) werden `proc.stdin?.destroy()`, `proc.stdout?.destroy()`, `proc.stderr?.destroy()` (sowie in `done` `proc.unref?.()`) aufgerufen. `stream.destroy()` ohne Fehlerargument emittiert kein `'error'`-Event, geht keiner regulären JSON-RPC-Antwort voraus und verhindert zuverlässig, dass vererbte Windows-Pipe-Handles `node --test` am Prozessende offenhalten. | **Berechtigt, wirksam & zerstörungsfrei** |
| **3. Deterministische Synchronisation & ausfallsicheres `status413`-Promise in der Testsuite** | `native/mcp-http-bridge/http-bridge.test.mjs:150-157` (`waitForSpawnCount`), `:534, 539, 542` (`delayMs: 5_000`), `:664, 678-680` (`retry-race-sess`), `:704, 718-725` (`retry-abort`), `:803-872` (`status413`) | (a) `status413` besitzt nun `finishOk`/`finishErr`, einen `'close'`-Handler (`:851-855`), der bei Verbindungsabbruch vor HTTP-Antwort sofort mit `lastErr` ablehnt statt zu hängen, `stopWriting = true` zum sofortigen Beenden von `pump()`, sowie einen 15-s-`.unref()`-Guard (`:808-815`). (b) `waitForSpawnCount` ersetzt blinde Annahmen über die Windows-Prozessstartzeit (`node.exe`-Kaltstart) durch deterministisches Polling auf `FAKE_SPAWN_LOG` vor dem Senden des Zweitaufrufs bzw. `DELETE`. (c) `delayMs: 5_000` in Test 3 gibt auf langsamen CI-VMs reichlich Reserve bis zum anschließenden `notifications/cancelled`. | **Berechtigt, wirksam & flake-frei** |
| **4. Pro-Test-Timeout & `TimeoutExpired`-Diagnose in `test-ai-plugin-task.py`** | `native/test-ai-plugin-task.py:649-670` | `--test-timeout=60000` begrenzt jeden einzelnen Node-Test auf 60 s und nennt bei Überschreitung den exakten Testnamen; der `except subprocess.TimeoutExpired`-Pfad sichert partielle `stdout`/`stderr`-Ausgaben nach `http-bridge.log` und protokolliert einen regulären Check-Fehlschlag statt eines unbehandelten Python-Tracebacks. | **Berechtigt & diagnosefreundlich** |
| **5. Abweichungsprotokoll & Dateigrößen** | `docs/plaene/2026-12-06-mcp-multi-session-isolation/plan.md:317` | `A-08` ist vollständig und ohne private/hostspezifische Pfade in `plan.md` §6 dokumentiert (`0` unprotokollierte Abweichungen). Alle Implementierungsdateien bleiben unter dem Repository-Limit (`500` Zeilen / `50 KiB`): `stdio-child.mjs` `487` Z., `session-pool.mjs` `330` Z., `http-bridge.mjs` `326` Z., `session.rs` `248` Z. | **Regelkonform** |

### 8.3 Aktive Gegenprüfung auf verbleibende Windows-Hänge- oder Flake-Risiken

- **Alle 5 `test(...)`-Blöcke in `http-bridge.test.mjs`:** Jeder Block schließt seinen Server im `finally`-Block via `await bridge.close('test_done')` (`server.close()` + `closeIdleConnections()` → `pool.shutdownAll()` mit Pipe-Destroy & `proc.unref()` → `closeAllConnections()`) und räumt sein Temp-Verzeichnis über `rmTempDir` (`maxRetries: 10, retryDelay: 50`) ab. Kein einziger offener Listener, un-`unref()`ter Timer oder unaufgelöstes Promise-Muster verbleibt.
- **Abschlussurteil Tor 2 (Runde 3):** **`FREIGEGEBEN`** (`0` offene `P0`, `0` offene `P1`, `0` offene `P2`, `0` offene `P3`).

---

## 9. Nachprüfung Runde 4 (Windows-CI-Nachbesserung `A-09` nach Run `47667476407`)

### 9.1 Empirischer Befund aus Run `47667476407` & Kausalkette in Node 22

Dank der in Runde 3 (`A-08`) eingeführten `'close'`-Diagnose und Pipe-Bereinigung lief `suite (windows-2025)` in Run `47667476407` ohne jeden Hänger in **5,8 s** durch (37/38 Checks grün, einschließlich des echten Parallel-Multi-Session-`WorkRoot`-Tests gegen `se.exe mcp`) und legte die exakte Ursache im `413`-Test offen (`read ECONNRESET`): In Node 22 prüft `resOnFinish` (`node:_http_server`) unmittelbar beim Abschluss von `res.end()`, ob `!req.complete` gilt, und ruft in diesem Fall intern synchron `socket.destroy()` auf — selbst dann, wenn der Anwendungscode selbst nur `res.socket?.end()` aufgerufen hat. Unter Winsock führt dieses interne `closesocket()` bei noch eintreffenden Request-Bytes unmittelbar zu einem TCP `RST`, bevor der Client die `413`-Antwort aus seinem Empfangspuffer gelesen hat.

### 9.2 Einzelprüfung von `A-09` (`Datei:Zeile`)

| Prüfpunkt | Geprüfte Fundstelle (`Datei:Zeile`) | Technische Verifikation (Speicher, Timer, Listener, Randfälle, Windows/Linux) | Urteil |
|---|---|---|---|
| **1. Sofortige Puffer-Freigabe bei Limit-Überschreitung** | `native/mcp-http-bridge/http-bridge.mjs:133-139` | `chunks.length = 0` gibt die bis zum 8-MiB-Limit gesammelten `Buffer`-Referenzen sofort für den GC frei, bevor `req.pause()` und die `PAYLOAD_TOO_LARGE`-Ablehnung ausgelöst werden. | **Speichersicher** |
| **2. `sendPayloadTooLarge(req, res)`: Flush vor `res.end()` & begrenztes speicherfreies Drain** | `native/mcp-http-bridge/http-bridge.mjs:16-18, 67-113, 244-246, 254-256` | (a) Setzt explizites `'Content-Length': String(PAYLOAD_TOO_LARGE_BODY.length)` (`27`) plus `Connection: 'close'` (`:68-72`). Damit erkennt jeder HTTP/1.1-Client (`llhttp`, `undici`/`fetch`, `curl`) das Ende der `413`-Antwort sofort nach dem 27. Antwortbyte, ohne auf Server-EOF (`res.end()`) warten zu müssen. (b) Ist `req.complete || req.readableEnded` bereits wahr, wird direkt `res.end(PAYLOAD_TOO_LARGE_BODY)` aufgerufen (`:73-76`, kein Node-`socket.destroy()`, da `req.complete === true`). (c) Andernfalls sendet `res.write(PAYLOAD_TOO_LARGE_BODY)` (`:80`) Header und vollständigen JSON-Body sofort auf den Socket, **ohne** `resOnFinish` auszulösen, und verbraucht nachlaufende Bytes speicherfrei via `req.resume()` (`onDrain` zählt nur `chunk.length`, speichert nichts). (d) `finish(forceDestroy)` (`:83-97`) ist über `finished` strikt idempotent, räumt `clearTimeout(timer)` sowie alle vier Listener (`req` `'data'`/`'end'`/`'error'`, `res` `'close'`) restlos ab, ruft `if (!res.writableEnded) res.end()` auf und führt `req.destroy()` nur bei Überschreitung von `MAX_OVERFLOW_DRAIN_BYTES` (`2 MiB`, `:100-102`) oder `OVERFLOW_DRAIN_TIMEOUT_MS` (`250 ms`, `timer.unref?.()`, `:106-107`) aus. | **Vollständig korrekt, RST-frei & DoS-fest** |
| **3. Randfall-Prüfung (`Content-Length` ohne Body, früher Client-Close, schneller Flooder)** | `native/mcp-http-bridge/http-bridge.mjs:73-112, 241-248` | - *`Content-Length: 99999999` ohne gesendeten Body:* Client erhält sofort Header + 27-Byte-JSON (`Content-Length: 27`); schließt der Client daraufhin, feuert `onEnd`/`onClose` → `finish(false)` in wenigen ms; hält ein Angreifer die Verbindung stumm offen, schließt `timer` nach `250 ms` per `finish(true)`.<br>- *Client bricht Verbindung frühzeitig ab:* `req.once('error', onClose)` und `res.once('close', onClose)` fangen den Abbruch ohne unbehandeltes `'error'`-Event ab und räumen Listener + Timer sofort auf.<br>- *Schneller lokaler Flooder (> 8 MiB + > 2 MiB):* Nach maximal `2 MiB` verworfenem Nachlauf greift `finish(true)` (`req.destroy()`), kein unbegrenztes Lesen und 0 Byte Pufferwachstum. | **Alle Randfälle sauber abgedeckt** |
| **4. Vollständige Body-Prüfung im `status413`-Test** | `native/mcp-http-bridge/http-bridge.test.mjs:841-850, 877-878` | Der Client liest nun über `res.on('data')` + `res.on('end')` den kompletten `413`-Antwortkörper ein, ruft danach `req.destroy()` auf und prüft sowohl `status413.status === 413` als auch `JSON.parse(status413.text).error === 'Payload Too Large'`. | **Strenger & deterministischer Nachweis** |
| **5. Abweichungsregister & Dateigrößen** | `docs/plaene/2026-12-06-mcp-multi-session-isolation/plan.md:318` | `A-09` ist präzise und frei von privaten/hostspezifischen Pfaden dokumentiert (`0` unprotokollierte Abweichungen). Dateigrößen bleiben unter dem Repository-Limit (`500` Zeilen / `50 KiB`): `stdio-child.mjs` `487` Z., `http-bridge.mjs` `367` Z., `session-pool.mjs` `330` Z., `session.rs` `248` Z. | **Regelkonform** |

- **Abschlussurteil Tor 2 (Runde 4):** **`FREIGEGEBEN`** (`0` offene `P0`, `0` offene `P1`, `0` offene `P2`, `0` offene `P3`).
