# V1-3 · Verifikationsbericht zum Anti-Overreporting-Gegencheck für R1-3 (CLI, MCP, HTTP-Bridge und Oberflächenparität)

**Verifikations-Gate V1-3 · 24.12.2026 · Basis `45209f42` (v0.5.231) · Verifier: Gemini Neon (`V1-3 CLI, MCP & Parity Verifier`)**  
**Geprüfter Befundbericht:** `docs/plaene/2026-12-24-vollreview/befunde/R1-3-cli-mcp-parity-astra.md` (33 Befunde `R1-3-001` bis `R1-3-033` sowie 16-Bereiche-Paritätsmatrix)  
**Verbindlicher Maßstab:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` (insbesondere P1, P6 und P8), `docs/ARCHITEKTUR.md`, `docs/TODO.md` und `docs/oberflaechen/INDEX.md` samt allen 16 Teildokumenten.

## Prüfgrenze und fehlende Angaben

- **Direkt am Quelltext geprüft:** Alle 33 Befundpfade in `native/crates/cli/src/`, `native/crates/cli/Cargo.toml`, `native/mcp-http-bridge/` (`http-bridge.mjs`, `session-pool.mjs`, `stdio-child.mjs`, `http-bridge.test.mjs`) und `native/src/bin/se.rs`; gezielte Aufrufer- und Paritäts-Gegenproben in `native/crates/gui/src/app/core/` (`settings_ui.rs`, `menus_sync_jobs.rs`, `sync_versions_ui.rs`, `bisync_conflict_ui.rs`, `bisync_ui.rs`) und `native/crates/engine/src/daemon/os/shared/apps_ipc_client.rs` sowie alle 16 Teildokumente unter `docs/oberflaechen/`.
- **Nicht gelesen (außerhalb des erlaubten V1-3-Lesebereichs, daher hier unbekannt):**
  1. `native/Cargo.toml`: Die zentrale Workspace-Deklaration von `iroh` wurde nicht eingesehen (relevant für `R1-3-033`).
  2. `docs/AI_AGENT_PLUGIN.md`: Die von Astra zitierten Plugin-Abschnitte (`Plugin:176–180`, `:415–419`, `:597–600`, `:877–890`) wurden nicht direkt gegengelesen; jedes V1-3-Urteil stützt sich vollständig auf den gelesenen Quelltext, `review-parameter.md`, `docs/TODO.md` und `docs/oberflaechen/`.
  3. Serverseitiger Daemon-Handler für `AppsIpcRequest::Command` (außerhalb von `apps_ipc_client.rs`): Ob der Daemon selbst über die QUIC-Leerlaufgrenze hinaus ein festes internes Zeitlimit für `AppsCommand::RdpProbe` setzt, ist hier unbekannt.
  4. Android-Quelltext (`native/crates/mobile/`, `native/android-bridge/`, `android/`), `docs/tests/register.tsv` sowie Laufzeit- und Hardware-Ausführungen (strikt zero-compute: kein Cargo-, Node-, Build-, Test- oder Git-Write-Befehl).

---

## (a) Zusammenfassungstabelle

### Urteilsverteilung nach P8 (33 Befunde gesamt)

| Neon-Urteil | Anzahl | Betroffene IDs (vollständiger Umfang) |
|---|---:|---|
| `BESTÄTIGT` | 30 | `R1-3-001`, `R1-3-002`, `R1-3-003`, `R1-3-005`, `R1-3-006`, `R1-3-007`, `R1-3-008`, `R1-3-009`, `R1-3-010`, `R1-3-011`, `R1-3-012`, `R1-3-013`, `R1-3-014`, `R1-3-015`, `R1-3-016`, `R1-3-017`, `R1-3-018`, `R1-3-019`, `R1-3-020`, `R1-3-021`, `R1-3-022`, `R1-3-023`, `R1-3-024`, `R1-3-026`, `R1-3-027`, `R1-3-028`, `R1-3-030`, `R1-3-031`, `R1-3-032`, `R1-3-033` |
| `ABGESTUFT` | 3 | `R1-3-004` (`K0` → `K1`), `R1-3-025` (`K2` → `K3`), `R1-3-029` (`K2` → `K3`) |
| `WIDERLEGT` | 0 | Keine |
| `BEWUSSTE_GRENZE` | 0 | Keine |
| **Gesamt** | **33** | `R1-3-001` bis `R1-3-033` |

### Finale Schweregrad-Verteilung (Astra 6.3 vs. Gemini Neon)

| Schweregrad | Astra-Anzahl | Neon-Anzahl | Differenz | Finale IDs (vollständiger Umfang) |
|---|---:|---:|---:|---|
| `K0 (Blocker)` | 4 | 3 | -1 | `R1-3-001`, `R1-3-002`, `R1-3-003` |
| `K1 (Hoch)` | 16 | 17 | +1 | `R1-3-004`, `R1-3-005`, `R1-3-006`, `R1-3-007`, `R1-3-008`, `R1-3-009`, `R1-3-010`, `R1-3-011`, `R1-3-012`, `R1-3-013`, `R1-3-014`, `R1-3-015`, `R1-3-016`, `R1-3-017`, `R1-3-018`, `R1-3-019`, `R1-3-020` |
| `K2 (Mittel)` | 11 | 9 | -2 | `R1-3-021`, `R1-3-022`, `R1-3-023`, `R1-3-024`, `R1-3-026`, `R1-3-027`, `R1-3-028`, `R1-3-030`, `R1-3-031` |
| `K3 (Niedrig)` | 2 | 4 | +2 | `R1-3-025`, `R1-3-029`, `R1-3-032`, `R1-3-033` |
| **Gesamt** | **33** | **33** | **0** | `R1-3-001` bis `R1-3-033` |

**Gesamteindruck des Gates V1-3:** Der Astra-Bericht `R1-3-cli-mcp-parity-astra.md` weist eine außergewöhnlich hohe Quellcode-Treue auf. Kein einziger der 33 Befunde ist ein False Positive und keiner verletzt P1.2 (insbesondere bleibt E13 aus `docs/TODO.md:64` gewahrt). Drei Befunde wurden im Schweregrad an die P8-Definition angepasst: `R1-3-004` (`K0` → `K1`, schmales Millisekunden-TOCTOU-Fenster gegen externen Editor statt deterministischem regulärem Pfad), `R1-3-025` (`K2` → `K3`, Einzeiler-Schema-Lücke mit klarer Laufzeitfehlermeldung) und `R1-3-029` (`K2` → `K3`, isolierter Startfehler des Beobachter-Threads unmittelbar vor dem fatalen Tokio-Runtime-Start). Bei 11 Befunden wurden ergänzende Code-Belege, betroffene Nebenpfade oder bestehende Testverträge festgestellt, die für eine P1-sichere Umsetzung beachtet werden müssen.

---

## (b) Kompakte Übersichtstabelle aller 33 IDs

| ID | Astra-Grad | Neon-Urteil | Finaler Grad | Kernbegründung |
|---|---|---|---|---|
| `R1-3-001` | K0 | `BESTÄTIGT` | K0 | `patch_tool.rs:161-190,273-300` entfernt die Quelle vor `publish_guarded`; Stage-/Kollisionsfehler vernichtet Quelldaten endgültig. |
| `R1-3-002` | K0 | `BESTÄTIGT` | K0 | Alle fünf `trim()`-Stellen verifiziert; `agent_route.rs:53` kürzt vor dem Endzeichen-Guard (`:99`). Testvertrag `"  "` in zwei Tests beachten. |
| `R1-3-003` | K0 | `BESTÄTIGT` | K0 | `update_copy.rs:69-89` kanonisiert Symlinks per `link_paths::source_root` auch im Move-Modus und verschiebt/löscht Datei- und Ordner-Linkziele. |
| `R1-3-004` | K0 | `ABGESTUFT` | K1 | TOCTOU zwischen `files.rs:62-80` (vor Lock) und `managed.rs:63,80-126` (unter Lock) ist real, erfordert aber parallelen externen Editor im Millisekundenfenster (P8: K1 Concurrency-Edge-Case). |
| `R1-3-005` | K1 | `BESTÄTIGT` | K1 | `project_guard.rs:116-128` + `guarded_backend.rs:441-443` machen `move.file_conflict=update` für 100 % aller MCP-Aufrufe unerreichbar (`mcp_protect_worker_tests.rs:164-189` sichert Fail-Closed). |
| `R1-3-006` | K1 | `BESTÄTIGT` | K1 | `exec_tool.rs:117-119` nutzt `RemoteHome::plain` statt `root_home` für neue benannte Sitzungen; `root_tool.rs:140-147` widerspricht der realen `share_cwd`-Unterstützung. |
| `R1-3-007` | K1 | `BESTÄTIGT` | K1 | `wait_seconds`/`max_bytes` werden erst nach Jobstart bzw. Abbruch geparst (`server.rs:290-324,376-384`, `job_view.rs:22-48,149-164`); Zusatzfund: gleicher Fehler in `task_view.rs:67-80` für `exec`/`shell`. |
| `R1-3-008` | K1 | `BESTÄTIGT` | K1 | Scheitert `spawn_worker` oder Vorstufen-stdin/EOF nach `create_with`, bleibt `end == None` mit aktivem `OperationGuard` und sperrt `agent_route.rs:241-246` dauerhaft. |
| `R1-3-009` | K1 | `BESTÄTIGT` | K1 | Wartender Job B blockiert am `exec_lock` vor `set_control` (`exec_session_job.rs:126` vs. `:160`); Zusatzfund: nach regulärem Ende von A tötet verspätetes `set_control` die intakte Sitzung. |
| `R1-3-010` | K1 | `BESTÄTIGT` | K1 | Drei Timeout-Pfade schlafen ununterbrechbar bis Fristende (`exec_session_job.rs:194-204`, `shell_tool_local.rs:154-165`, `exec_ssh_job.rs:170-192`); zwei verwerfen Spawn-Fehler mit `let _ =`. |
| `R1-3-011` | K1 | `BESTÄTIGT` | K1 | `job_view.rs:219` übergibt `ended` statt Streamende-Prüfung an `text_page`; gültiges Mehrbyte-UTF-8 über Seitengrenzen wird dauerhaft mit `U+FFFD` beschädigt. |
| `R1-3-012` | K1 | `BESTÄTIGT` | K1 | `hits_page` (`job_view.rs:241-256`) liefert bei einer einzelnen JSON-Zeile über dem Fenster `items: []` und unverändertes `next_offset == offset` (dauerhafter Stillstand). |
| `R1-3-013` | K1 | `BESTÄTIGT` | K1 | `cli_tool.rs:142-144,208-232` verwirft Pipe-/Append-Fehler und `reader.join()`; `Job::finish` meldet `completed` + Exit-Code 0 trotz verlorener Ausgabe. |
| `R1-3-014` | K1 | `BESTÄTIGT` | K1 | Gateway-Sitzung `gw:g` sendet `Mcp-Session-Id: g`; Rückspiegelung schaltet über `if (mcpId)` (`session-pool.mjs:151-156`) auf neue Sitzung `mcp:g` um und `DELETE` verfehlt `gw:g`. |
| `R1-3-015` | K1 | `BESTÄTIGT` | K1 | `_pickLruIdleKey` und `reapIdle` (`session-pool.mjs:205-239`) ignorieren aktive `wait_seconds=0`-Jobs und verdrängen deren Sitzung sogar vor dem unbenutzten `__default__`. |
| `R1-3-016` | K1 | `BESTÄTIGT` | K1 | `stdio-child.mjs:310-313` löscht bei Timeout den `pending`-Eintrag ohne `notifications/cancelled` an `se mcp`; laufende Start-/Projekt-Aufrufe bleiben unabgebrochen. |
| `R1-3-017` | K1 | `BESTÄTIGT` | K1 | GUI-Gegenprobe bestätigt Versionswiederherstellung (`sync_versions_ui.rs`) und Einzelkonfliktlösung (`bisync_conflict_ui.rs`) für normale Sync-Setups; CLI und MCP fehlen beide Aktionen (`docs/TODO.md:144`). |
| `R1-3-018` | K1 | `BESTÄTIGT` | K1 | `quickshare.rs:282,302` verwerfen Fehler von `quickshare_cancel_transfer` mit `let _ =`, melden unbestätigten Abbruch auf stderr und liefern Exit-Code 3 ohne JSON bei `--json`. |
| `R1-3-019` | K1 | `BESTÄTIGT` | K1 | `ops.rs:20,44-54` nutzen unfehlbares `println!` und panicken bei `BrokenPipe`/`ENOSPC` (Exit 101); Zusatzhinweis: gleiches Muster in `ls_recursive.rs:62,122` und `search.rs:142,144`. |
| `R1-3-020` | K1 | `BESTÄTIGT` | K1 | `tab_cache.rs:29-48,51-69` hält den Slot-Mutex über den gesamten Login und blockiert in `evict_where` fremde Fehlerantworten gegen den eigenen Kommentar (`:58-59`). |
| `R1-3-021` | K2 | `BESTÄTIGT` | K2 | `sync_jobs.rs:207-216,240-249` wertet `partner::held_reason` und `partner::own_notes` nur im Textzweig aus; `sync_jobs/output.rs` lässt beide Felder in JSON weg. |
| `R1-3-022` | K2 | `BESTÄTIGT` | K2 | `sync_jobs.rs:75-98,188-194,270-284` (`run`, `cancel`, `confirm`, `remove`, `enable`, `disable`) und `background.rs:38-85,94-129` bieten kein `--json` trotz bereits vorhandenem `queue(..., json)`. |
| `R1-3-023` | K2 | `BESTÄTIGT` | K2 | `ops_args.rs:8-29,31-91` beschränkt `ls --json` auf `-R` und bietet kein `--json` für flaches `ls`, `stat`, `cp`, `get`, `put`, `mv`. |
| `R1-3-024` | K2 | `BESTÄTIGT` | K2 | `codex.rs:219-226,261-267` setzt `hook.error` bei `installed: true`; `plugin.rs:255-285` verschweigt den fehlgeschlagenen Hook-Schritt in der Textausgabe vollständig. |
| `R1-3-025` | K2 | `ABGESTUFT` | K3 | `catalog.rs:184` deklariert `patch` nicht als `required`, aber `patch_tool.rs:223-225` liefert eine eindeutige Laufzeitfehlermeldung ohne stillen Fehler (P8: K3 kleinere Konsistenzverbesserung). |
| `R1-3-026` | K2 | `BESTÄTIGT` | K2 | `catalog.rs:230-236` verspricht `job_input` für laufende `se`-Jobs ohne Eingabekanal (`CliControl` in `cli_tool.rs:22-27`); Zusatzhinweis: `shell`-Jobs werden im Katalogtext vergessen. |
| `R1-3-027` | K2 | `BESTÄTIGT` | K2 | `catalog.rs:221` widerspricht Zeile 224 und `wait.rs:41-54`: `job_status` wacht bei Ausgabe zwar auf, kehrt aber erst bei Jobende, Fristablauf oder Abbruch zurück. |
| `R1-3-028` | K2 | `BESTÄTIGT` | K2 | `managed.rs:125-139` verwirft Rollback-Lese-, Schreib- und Löschfehler (`ok().flatten()`, `let _ =`); bei Folge-`ENOSPC` bleibt die Dateigruppe still inkonsistent zum Marker. |
| `R1-3-029` | K2 | `ABGESTUFT` | K3 | `server.rs:449-455` verwirft Spawn-Fehler von `se-mcp-auto-update` per `.ok()`, aber `:456-460` scheitert bei Thread-Erschöpfung direkt danach beim Tokio-Runtime-Bau (P8: K3 lokale Robustheit). |
| `R1-3-030` | K2 | `BESTÄTIGT` | K2 | `replace_tool.rs:319-323` öffnet drei Ströme (`changes`, `previews`, `renames`), aber `catalog.rs:222-229` und `job_view.rs:104-110,172-187` kennen nur ein gemeinsames `hits_offset`. |
| `R1-3-031` | K2 | `BESTÄTIGT` | K2 | `replace_tool.rs:55-90` verspricht alle `grep`-Felder, lässt aber `context_lines`, `output`, `format` und `max_results` aus (`grep_tool.rs:90-133`, `additionalProperties: false`). |
| `R1-3-032` | K3 | `BESTÄTIGT` | K3 | `sync_jobs.rs:101-108,345-357` (`job_candidates`) lädt nur eigene Jobs aus `load_report().jobs`, keine Partner-Selektoren `@<Gerät>/<Job-ID>` aus `PartnerStore`. |
| `R1-3-033` | K3 | `BESTÄTIGT` | K3 | `native/crates/cli/Cargo.toml:25,40-41` legt `iroh = { version = "=1.3.0", ... }` zweimal lokal fest statt `.workspace = true` (Root-`native/Cargo.toml` vor Fix prüfen). |

---

## (c) Detaillierte Einzelprüfung aller 33 Befunde (`R1-3-001` bis `R1-3-033`)

### R1-3-001 · Patch-Move löscht die Quelle vor der Veröffentlichung des Ziels

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K0 (Blocker)` (Astra: `K0`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/server.rs:325-329`, `native/crates/cli/src/cli/mcp/patch_tool.rs:95-146,161-190,197-203,268-330` und `native/crates/cli/src/cli/mcp/patch_tool_publish.rs:40-109,112-135`. In `Plan::hunk` (`patch_tool.rs:161-190`) wird bei `Hunk::Update { move_path: Some(to), .. }` zuerst die Quelldatei mit `current = None` im Vektor `self.files[index]` abgelegt und danach das Ziel als neuer Eintrag `self.files[destination]` angehängt. `apply_guarded` (`patch_tool.rs:273-300`) arbeitet `self.files` streng in Indexreihenfolge ab: zuerst ruft es `patch_tool_publish::remove` (`patch_tool_publish.rs:112-135`) für die Quelle auf, erst in der nächsten Iteration ruft es `publish_guarded` (`patch_tool_publish.rs:40-109`) für das Ziel auf.
- **Guard-/Caller-/Testvertragsprüfung:** Weder `Plan::hunk` noch `apply_guarded` noch `patch_tool_tests.rs` schützt gegen diesen Verlust. Scheitert `publish_guarded` nach bereits erfolgtem `remove` (zum Beispiel bei `ENOSPC`, Zielkollision oder fehlenden Schreibrechten im Zielordner), existiert die Quelldatei nicht mehr und der Inhalt ist unwiderruflich verloren.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform behebbar ohne neue Nutzerfreigaben oder Protokolländerungen. Für jedes Move-Paar (sowie Move-Ketten und Zyklen) zuerst das Ziel über `publish_guarded` anlegen und verifizieren und erst nach bestätigter Zielveröffentlichung die Quelle über `remove` (mit bestehender ETag-/Identitätsprüfung) entfernen. Bei Zyklen (A → B, B → A) temporäre Stage-Dateien bis zur abschließenden Verifizierung beider Ziele halten.

### R1-3-002 · Rand-Leerzeichen ändern das Ziel einer Löschung

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K0 (Blocker)` (Astra: `K0`)
- **Code-Prüfung:** Alle fünf Stellen exakt verifiziert:
  1. `native/crates/cli/src/cli/mcp/root_path.rs:85-100` (`place` führt `let spec = spec.trim();` in Zeile 86 aus).
  2. `native/crates/cli/src/cli/mcp/agent_route.rs:51-53,98-102` (`Binding::map` führt `spec.trim()` in Zeile 53 aus — **vor** der expliziten Prüfung auf abschließende Punkte oder Leerzeichen `s.ends_with(['.', ' '])` in Zeile 99, sodass dieser bestehende Schutz für das Endsegment vollständig ausgehebelt wird).
  3. `native/crates/cli/src/cli/mcp/patch_tool.rs:59-65` (`path.trim()` in Zeile 60).
  4. `native/crates/cli/src/cli/target.rs:365-372,392-408` (`suffix.trim()` in Zeile 394).
  5. `native/crates/cli/src/cli/sync_jobs/options.rs:420-439` (`text.trim()` in Zeile 421).
  `Args::opt_string` (`native/crates/cli/src/cli/mcp/args.rs:31-37`) erhält führende und abschließende Leerzeichen unverändert.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Kein Caller oder Guard verhindert das stille Kürzen vor der Auflösungs- und Löschstufe (`file_tools.rs:308-335` → `targets.rs:99-124,180-204` → `ops.rs:179-194`). **Wichtiger bestehender Testvertrag:** Zwei Unit-Tests kodieren aktuell rein aus Leerzeichen bestehendes `"  "` ausdrücklich als Synonym für die Arbeitswurzel: `native/crates/cli/src/cli/mcp/root_path_tests.rs:37` (`assert_eq!(under("  ", peer, RootKind::Peer).unwrap(), "")`) und `native/crates/cli/src/cli/mcp/targets.rs:450` (`for spelled in ["", ".", "  "] { assert!(targets.resolve(spelled).unwrap().protected()); }`).
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Die Lösung muss exakt zwei Fälle trennen: (a) Echte Dateinamen mit führenden oder abschließenden Leerzeichen (`"bericht "`, `" bericht"`, `"ordner /datei"`) dürfen niemals per `.trim()` verstümmelt werden, und ein auf der Plattform nicht darstellbarer Name (zum Beispiel unter Windows) muss als Fehler gemeldet werden statt auf das gekürzte Geschwister umzuleiten. (b) Beim Entfernen von `.trim()` muss die Umsetzung bewusst entscheiden und in `root_path_tests.rs:37` sowie `targets.rs:450` nachziehen, ob nur `""` und `"."` als Arbeitswurzel gelten (ein Verzeichnisname aus reinen Leerzeichen wäre unter Linux ein gültiger Name, darf also nicht still die Wurzel meinen).

### R1-3-003 · `mv --conflict update` bewegt das Linkziel statt des Links

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K0 (Blocker)` (Astra: `K0`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mod.rs:223,345-359`, `native/crates/cli/src/cli/update_copy.rs:23-33,66-103,106-159` und `native/crates/cli/src/cli/link_paths.rs:1-12,31-50`. Bei `se mv --conflict update` ruft `mod.rs:348-358` `update_copy::run_cli(..., CopyMode::Move, ...)` auf. `update_copy.rs:69-75` ruft unabhängig von `CopyMode` `link_paths::source_root` auf, das lokale Symlinks kanonisiert und `src` durch den realen Zielpfad ersetzt. Dadurch erkennt die nachfolgende `EntryKind::Link`-Prüfung (`update_copy.rs:81-89`) den Symlink nicht mehr.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Der Defekt ist sogar breiter als Astras Beispiel mit einem leeren Ordnerlink: Er betrifft **sowohl Dateilinks als auch befüllte und leere Ordnerlinks**. Bei einem Dateilink wird die reale Zieldatei verschoben/gelöscht; bei einem Ordnerlink werden die Inhalte des realen Zielordners bewegt und der reale Zielordner per `remove_dir` (`update_copy.rs:158`) gelöscht, während der Symlink selbst als toter Link stehen bleibt. Direkter Widerspruch zu `link_paths.rs:1-12`, `mod.rs:223` und dem normalen Move-Pfad `ops_move.rs:225-234`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. In `update_copy::run` bei `CopyMode::Move` niemals `link_paths::source_root` aufrufen; stattdessen den unaufgelösten Quellantrag prüfen und für `EntryKind::Link` auf den bestehenden sicheren Link-Rename-Pfad (`ops_move.rs:225-234`) verzweigen. `CopyMode::Copy` und reguläre Nicht-Link-Moves bleiben unverändert.

### R1-3-004 · Claude-Refresh kann parallel gespeicherte Nutzerfelder überschreiben

- **Urteil:** `ABGESTUFT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K0`)
- **Code-Prüfung:** Der beschriebene TOCTOU-Ablauf ist am Quelltext exakt belegt: `native/crates/cli/src/cli/plugin/claude.rs:11-13` und `native/crates/cli/src/cli/plugin/files.rs:365-372` rufen `write_claude` (`files.rs:57-80,95-108`) auf, das `ai-plugins/claude/smart-explorer/.mcp.json` (Stand A) **vor** dem Erwerb des Integrationslocks liest und den neuen JSON-Text auf Basis von A berechnet. Erst `managed::write_set` (`native/crates/cli/src/cli/plugin/managed.rs:58-80,91-115,125-126`) sperrt (`managed.rs:63`), liest den aktuellen Plattenstand B als `before`, prüft über `field_fingerprints` (`files.rs:378-390,425-434`) nur `command` und `args` und ruft `managed::replace` (`managed.rs:20-47`) mit `before = B` statt der Merge-Basis A auf. Speichert ein externer Editor zwischen `files.rs:64` und `managed.rs:63` neue Felder (`env`, `allowedTools` oder einen zusätzlichen Server-Eintrag), überschreibt `replace` Stand B mit dem aus A gebauten Inhalt.
- **Begründung der Abstufung (`K0` → `K1`):** `batches_managed_task_tests.rs:13-62` deckt diesen zeitlichen Übergang nicht ab, der Defekt ist real. Er tritt jedoch **ausschließlich** in einem engen Millisekunden-TOCTOU-Fenster auf, wenn ein externer Prozess genau zwischen dem Lesen in `files.rs:64` und dem Lock-Erwerb in `managed.rs:63` dieselbe generierte Plugin-Datei `.mcp.json` speichert. Im regulären Einzelnutzerpfad (auch mit bereits gespeicherten eigenen Nutzerfeldern) bleiben `env`, `allowedTools` und fremde Server erhalten. Gemäß `review-parameter.md` P8 entspricht ein reales Concurrency-/TOCTOU-Fenster `K1 (Hoch)` („Realer Fehler in Edge-Cases/Concurrency/Fehlerhandling“), nicht `K0 (Blocker)`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Die gesamte Lese-, Merge- und Schreibphase von `write_claude` (und analoger JSON-Merges) unter dem Lock aus `managed::lock()` auf Basis genau des `before`-Snapshots ausführen, den `managed::replace` unmittelbar vor dem Ersetzen vergleicht.

### R1-3-005 · Die angekündigte lokale Update-Regel ist im dedizierten MCP-Move unerreichbar

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert. `docs/oberflaechen/uebertragungen.md:13` und `native/crates/cli/src/cli/mcp/catalog.rs:196,280-296` bewerben `move` mit `file_conflict: "update"` für lokale Pfade. `native/crates/cli/src/cli/mcp/transfer_tools.rs:64-95,116-157` kapselt jedoch **jede** lokale Quelle und **jedes** lokale Ziel über `native/crates/cli/src/cli/mcp/project_guard.rs:113-128` (`guard_target`) in `GuardedBackend`. Dessen Methode `requires_backend_dispatch()` (`native/crates/cli/src/cli/mcp/guarded_backend.rs:438-443`) liefert stets `true` (zwingend erforderlich, damit `engine_copy.rs:286-292` `Side::Remote` statt `Side::Local` wählt und Projektschutz sowie Masken nicht umgangen werden). `native/crates/cli/src/cli/update_copy.rs:94-103` lehnt jedes `CopyMode::Move` mit `requires_backend_dispatch() == true` mit `"moves only between unguarded local paths"` ab.
- **Guard-/Caller-/Testvertragsprüfung:** `native/crates/cli/src/cli/mcp/mcp_protect_worker_tests.rs:164-189` testet und erzwingt dieses Fail-Closed bewusst (`assert!(message.contains("unguarded local paths"))`). Damit ist bewiesen: Der Guard ist absichtlich aktiv, doch der beworbene MCP-Tool-Vertrag `move` + `file_conflict: "update"` ist für 100 % aller MCP-Aufrufe unerreichbar und legt vor dem Fehlschlag sogar noch einen fehlschlagenden Job an.
- **P1-Verträglichkeit & Fix-Hinweis:** P1- und P3-kritisch: **`GuardedBackend` darf keinesfalls abgestreift oder `requires_backend_dispatch()` abgeschwächt werden.** Entweder einen geschützten, backend-gebundenen Update-Move (Vergleich, Kopie/Publish über das geschützte Backend, anschließendes geschütztes Löschen der Quelle unter Beachtung von `R1-3-003`) umsetzen und `mcp_protect_worker_tests.rs` auf geschützte Erlaubnis außerhalb von Projektsperren bzw. Ablehnung auf geschützten Pfaden anpassen — oder, falls zunächst nur eine Zwischenlösung erfolgt, die Option im Katalog für `move` sauber dokumentieren und vor dem Jobstart mit verständlicher Meldung ablehnen.

### R1-3-006 · Neue benannte Exec-Sitzung verliert den Share-Arbeitsordner

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/exec_tool.rs:110-145,178-186,204-245`, `native/crates/cli/src/cli/mcp/root_tool.rs:81-95,140-147`, `native/crates/cli/src/cli/mcp/exec_session_job.rs:86-112`, `native/crates/cli/src/cli/shell_session/target_spec.rs:87-118` und `native/crates/cli/src/cli/shell_session/transports.rs:109-116,342`. Bei einer neuen benannten Sitzung (`session_name.is_some()` und `!session.shells.is_open(name)`) erzeugt `exec_tool.rs:117-119` nur `RemoteHome::plain(exec_home(&root)?.selector, cwd)` mit `share_cwd: None`, obwohl `exec_session_job.rs:98-112` und die gesamte Transportkette `share_cwd` bereits voll unterstützen — und sowohl Einmal-`exec` (`exec_tool.rs:120`) als auch `shell` (`shell_tool.rs:151-156,302-310`) korrekt `root_home(&root, cwd)?` verwenden. Zusätzlich gibt `root_tool.rs:140-147` eine veraltete, widersprüchliche `exec_note` aus, die pauschal behauptet, Share-Arbeitsordner gälten für Exec nicht.
- **Guard-/Caller-/Testvertragsprüfung:** Für bereits geöffnete Sitzungen bleibt deren aktuelles Arbeitsverzeichnis über den eigenen Zweig erhalten; nur das erstmalige Öffnen einer benannten Sitzung über `exec` verliert den Share-Pfad. (Anmerkung: Die von Astra zusätzlich zitierte Stelle `Plugin:176-180` in `docs/AI_AGENT_PLUGIN.md` wurde nicht gegengelesen; der Defekt ist bereits vollständig durch `exec_tool.rs`, `shell_tool.rs` und `catalog.rs:202,208,214` belegt.)
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform (P1.3-kompatibel zu älteren Peers, da `transports.rs` bei fehlender Peer-Fähigkeit bereits geordnet ablehnt). In `exec_tool.rs:117-119` beim erstmaligen Öffnen ebenfalls `root_home(&root, cwd)?` verwenden und die pauschale `exec_note` in `root_tool.rs:140-147` korrigieren.

### R1-3-007 · Argumentfehler wird erst nach Start oder Abbruch des Jobs erkannt

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/server.rs:93-123,147-160,290-324,376-384`, `native/crates/cli/src/cli/mcp/replace_tool.rs:215-233,282-337`, `native/crates/cli/src/cli/mcp/job_view.rs:22-48,149-164` und `native/crates/cli/src/cli/mcp/args.rs:48-63`. Bei `copy`, `move`, `search`, `grep`, `replace` und `se` wird der Hintergrundjob zuerst gestartet und erst anschließend in `started_job_answer` (`job_view.rs:27,40`) `wait_seconds` und `max_bytes` geparst. Bei `job_cancel` (`job_view.rs:157,160`) wird `job.cancel()` vor `args.opt_u64("wait_seconds")?` ausgeführt.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Derselbe Fehler besteht zusätzlich für **`exec` und `shell`** in `native/crates/cli/src/cli/mcp/server.rs:233-247` → `native/crates/cli/src/cli/mcp/task_view.rs:67-80`: Dort werden `background`, `wait_seconds` und `max_bytes` ebenfalls erst nach dem Start des Jobs geparst.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Einen kleinen typisierten Optionen-Struct (für `wait_seconds`, `max_bytes` und bei `exec`/`shell` auch `background`) **vor** dem Starten oder Abbrechen eines Jobs parsen und exakt diese validierten Werte an `started_job_answer`, `task_view` und `cancel_tool` weiterreichen.

### R1-3-008 · Fehlgeschlagener Worker-Start hinterlässt einen dauerhaft laufenden Job

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/jobs.rs:348-385,421-439`, `native/crates/cli/src/cli/mcp/exec_ssh_job.rs:64-75,151-190`, `native/crates/cli/src/cli/mcp/exec_share_job.rs:132-162` und `native/crates/cli/src/cli/mcp/agent_route.rs:241-246`. `JobRegistry::create_with` registriert den Job mit `end: None` und verknüpft einen `OperationGuard` (`jobs.rs:372`). Schlägt danach `spawn_worker` (`jobs.rs:421-439`) oder ein Vorstufenschritt (`feed`, `arm_timeout`, `stdin`, `eof`) fehl, wird `job.finish(...)` nicht aufgerufen.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Neben `exec_ssh_job.rs` und `exec_share_job.rs` sind auch alle übrigen Aufrufer von `create_with` + `spawn_worker` betroffen: `transfer_tools.rs:94-224`, `replace_tool.rs:319-334`, `exec_session_job.rs:64-80`, `shell_tool_local.rs:102-125` und `cli_tool.rs:124` (dort sichern `not_started`-Pfade zwar `spawn_generation_child` und `capture`, nicht aber den finalen `spawn_worker`-Fehler, bei dem zusätzlich das gestartete Kind nicht beendet wird). Solange ein solcher Eintrag mit `end == None` existiert, blockiert `agent_route.rs:243-246` dauerhaft jeden Projektsichtwechsel.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Einen RAII-Start-Guard über `Arc<Job>` einführen (oder `spawn_worker` selbst bei Fehler `job.finish(JobEnd::Failed(...))` auslösen lassen), der bei jedem vorzeitigen `Err`-Ausstieg vor Übergabe an den Worker gestartete Ressourcen/Kindprozesse sauber beendet, `JobEnd::Failed` setzt und den `OperationGuard` freigibt.

### R1-3-009 · Wartender Sitzungsauftrag lässt sich hinter einem Dauerbefehl nicht abbrechen

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/shell_registry.rs:54-75`, `native/crates/cli/src/cli/mcp/exec_session_job.rs:64-80,114-130,160-207` und `native/crates/cli/src/cli/mcp/jobs.rs:137-159`. Ein laufender Befehl A hält `port.exec_lock` bis nach `sink.wait()`. Ein zweiter Job B derselben Sitzung blockiert in `exec_session_job.rs:126` beim Erwerb von `exec_lock` — vor `job.set_control(...)` (Zeile 160) und vor dem Timeout-Start (Zeile 194). `job_cancel(B)` (`jobs.rs:147-152`) setzt daher nur das Cancel-Flag, findet aber kein `control`, und B bleibt `running`.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Ein besonders schwerwiegender Folgedefekt in `jobs.rs:138-144` verschärft den Befund: Endet Befehl A später regulär und B betritt `exec_lock`, prüft B zwar die Abbruchbedingung bzw. ruft in Zeile 160 `job.set_control(...)` auf — und `set_control` ruft bei gesetztem `cancel`-Flag sofort `control.cancel()` auf, was verspätet die intakte Sitzung schließt. (Hinweis: `Plugin:597-600` wurde nicht gegengelesen; der Defekt ergibt sich direkt aus `exec_session_job.rs` und `jobs.rs`.)
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Eine abbrechbare Warteschlange je Port einführen (zum Beispiel über `Mutex` + `Condvar` statt eines über `sink.wait()` gehaltenen Locks), `control` generationsgebunden vor dem Warten anbinden und bei einem bereits abgebrochenen wartenden Job sauber ohne Sitzungstötung als `Cancelled` beenden (oder bei vereinbartem sitzungsweitem Abbruch sofort die aktive Port-Generation abbrechen, nie eine spätere Nachfolge-Generation).

### R1-3-010 · Timeout-Threads überdauern abgeschlossene Befehle; Startfehler bleiben teils unsichtbar

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/exec_session_job.rs:193-205,300-313`, `native/crates/cli/src/cli/mcp/shell_tool_local.rs:153-166` und `native/crates/cli/src/cli/mcp/exec_ssh_job.rs:170-192`. Alle drei Stellen starten pro Befehl mit `timeout_seconds` einen eigenen OS-Thread mit ununterbrechbarem `std::thread::sleep(Duration::from_secs(seconds))`, der erst nach vollständigem Ablauf der Frist endet und bis dahin seine `Arc`-Referenzen festhält. In `exec_session_job.rs:194` und `shell_tool_local.rs:154` wird das Ergebnis von `Builder::spawn` zudem mit `let _ =` verworfen, sodass ein bereits gestarteter Befehl bei Thread-Knappheit ohne das bestellte Timeout weiterläuft.
- **Guard-/Caller-/Testvertragsprüfung:** Die Prüfungen auf `finished` bzw. `job.end()` laufen erst nach Ende des `sleep` und verhindern weder Thread-Akkumulation noch verlorene Timeouts bei Spawn-Fehler.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Die Fristüberwachung an einen abbrechbaren Wartemechanismus koppeln (zum Beispiel `Condvar::wait_timeout` mit Benachrichtigung bei Jobende oder einen gemeinsamen Timer-Task auf der MCP-Tokio-Runtime) und einen Einrichtungsfehler nie mit `let _ =` verwerfen.

### R1-3-011 · Abgeschlossene Jobs beschädigen gültiges UTF-8 an Seitengrenzen

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/job_view.rs:191-227` und `native/crates/cli/src/cli/mcp/spool.rs:169-194`. In `job_view.rs:219` wird für reguläre Textströme `spool::text_page(&bytes, offset, ended)` mit dem Job-Status `ended` statt mit `ended && offset + bytes.len() as u64 >= spool.len()` aufgerufen — im direkten Gegensatz zu `"matches"` drei Zeilen darüber (`job_view.rs:216`). Sobald ein beendeter Job eine Ausgabe liefert, die größer als das Seitenbudget eines Stroms ist (schon beim Standardbudget von 20 KiB bei zwei Strömen also ab 10 KiB je Strom, oder bei `max_bytes: 1024` ab 512 Byte), interpretiert `text_page` ein an der Seitengrenze angeschnittenes Mehrbyte-UTF-8-Zeichen wegen `end_of_stream == true` als defektes Dateiende, emittiert `U+FFFD` mit `lossy: true` und rückt `next_offset` mitten in das Zeichen vor.
- **Guard-/Caller-/Testvertragsprüfung:** Kein Guard fängt dies ab; die im Spool intakt gespeicherten Bytes bleiben für die MCP-Antwort irreversibel korrumpiert.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. In `job_view.rs:219` `let at_end = ended && offset + bytes.len() as u64 >= spool.len();` (oder die entsprechende Länge des Spools) als drittes Argument übergeben. Byte-Offsets und `lossy`-Semantik für echte ungültige Endbytes bleiben unverändert.

### R1-3-012 · Großer JSON-Treffer blockiert die gesamte nachfolgende Trefferliste

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/search.rs:150-153`, `native/crates/cli/src/cli/mcp/search_tool.rs:72-85,123-154`, `native/crates/cli/src/cli/mcp/grep_tool.rs:153-161,211-230` und `native/crates/cli/src/cli/mcp/job_view.rs:205-218,240-256`. Wenn die nächste JSON-Zeile im `"hits"`-Strom keinen Zeilenumbruch innerhalb des gelesenen Bytefensters enthält, setzt `hits_page` (`job_view.rs:241-256`) `complete = 0`, gibt `items: []` und `next_offset == offset` zurück.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Der Stillstand tritt nicht nur bei einem kleinen manuell gewählten `max_bytes: 1024` auf, sondern ist für Clients mit hartem Antwortlimit (zum Beispiel `claude-code` mit hart gedeckelten 45.000 Byte in `native/crates/cli/src/cli/mcp/response.rs:48`) bei einer sehr langen Trefferzeile sogar über `max_bytes` hinaus unauflösbar. Die Teilzeilenbehandlung in `job_view.rs:261-275` greift ausschließlich für `"matches"`, nicht für `"hits"`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Bei einem unvollständigen ersten Datensatz am Ende eines voll gelesenen Fensters (a) für kleinere Budgets die erforderliche Mindestgröße `required_bytes` bzw. eine Fortsetzungsangabe additiv zurückgeben und (b) für Datensätze oberhalb des harten Client-Budgets eine begrenzte, verlustfrei rekonstruierbare Fragmentierung oder strukturierte Übergrößen-Darstellung mit fortschreitendem `next_offset` ergänzen, ohne gültige reguläre `items`-Seiten zu verändern.

### R1-3-013 · MCP-`se` meldet erfolgreichen Abschluss trotz verlorener Ausgabe

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/cli_tool.rs:124-174,198-232`, `native/crates/cli/src/cli/mcp/jobs.rs:194-206,238-255`, `native/crates/cli/src/cli/mcp/mask_layer_stream.rs:51-92,110-128` und `native/crates/cli/src/cli/mcp/spool.rs:87-112`. In `cli_tool.rs:142-144` werden beide `reader.join()`-Ergebnisse mit `let _ =` verworfen; `copy_stream` (`cli_tool.rs:208-232`) kehrt bei Pipe-Lesefehler oder `job.append(...)`-Fehler still per `return` zurück. Da `spool.rs:88-90` bei leerem Restpuffer `Ok(())` liefert, meldet `Job::finish` (`jobs.rs:240`) ohne nachlaufende Maskenbytes `JobStatus::Completed` mit `exit_code: 0` trotz abgeschnittener oder leerer Ausgabe.
- **Guard-/Caller-/Testvertragsprüfung:** Direkter Verstoß gegen den eigenen Kommentar in `jobs.rs:194-195` und P5.2. (Hinweis: `Plugin:415-419` wurde nicht gegengelesen; der Quellcode-Vertrag in `jobs.rs:194-195` reicht zum vollständigen Nachweis aus.)
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. `copy_stream` muss `Result<(), String>` zurückgeben (oder den ersten Fehler je Strom am `Job` speichern), `capture` muss beide `join()`-Ergebnisse auswerten und bei Pipe-/Spool-Fehler den Job als `JobEnd::Failed` mit Ursache (unter Erhalt des tatsächlichen Kind-Exit-Codes in den Details) abschließen.

### R1-3-014 · Zurückgespiegelte Gateway-Kennung wechselt die Bridge-Sitzung

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/mcp-http-bridge/session-pool.mjs:134-168,170-202,291-303` und `native/mcp-http-bridge/http-bridge.mjs:272-283`. Bei einer Anfrage mit ausschließlich `X-Hub-Gateway-Session: g` liefert `resolveSessionTarget` (`session-pool.mjs:158-163`) `{ poolKey: 'gw:g', responseSessionId: 'g' }`. `http-bridge.mjs:279-282` gibt diesen Wert als `Mcp-Session-Id: g` zurück. Sendet ein MCP-Client diesen erhaltenen Header `Mcp-Session-Id: g` im nächsten Aufruf zurück (allein oder zusammen mit `X-Hub-Gateway-Session: g`), greift `if (mcpId)` (`session-pool.mjs:151-156`) vor dem Gateway-Zweig und löst zu `mcp:g` auf — es entsteht eine neue, leere Sitzung ohne das zuvor gesetzte Arbeitsziel. Ebenso trifft `deleteSession` (`session-pool.mjs:291-303`) mit `Mcp-Session-Id: g` nicht `gw:g`.
- **Guard-/Caller-/Testvertragsprüfung:** Für `__default__` existiert in `session-pool.mjs:152-154` bereits ein expliziter Rückweg, für `gw:*` hingegen nicht. Die Tests in `http-bridge.test.mjs` decken diesen Echo-Übergang nicht ab. (Hinweis: `Plugin:877-881` wurde nicht gegengelesen; die Inkonsistenz ergibt sich unmittelbar aus `session-pool.mjs` und `http-bridge.mjs`.)
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Entweder für ausgegebene `Mcp-Session-Id`-Werte eine eigene Rückauflösungstabelle (`responseSessionId -> poolKey`) pflegen (kollisionsfrei durch eindeutige Antwortkennung, zum Beispiel präfixiert für neue Sitzungen oder tokengebunden) und gleichzeitig bestehende direkte `X-Hub-Gateway-Session`- und `Mcp-Session-Id`-Zugriffe ohne Bruch erhalten.

### R1-3-015 · Bridge verdrängt laufende Hintergrundjobs als inaktive Sitzungen

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/mcp-http-bridge/session-pool.mjs:179-221,223-239,261-288`, `native/mcp-http-bridge/stdio-child.mjs:413-480`, `native/crates/cli/src/cli/mcp/job_view.rs:22-48`, `native/crates/cli/src/cli/mcp/server.rs:476-497` und `native/crates/cli/src/cli/mcp/session.rs:83-98`. Sowohl `_pickLruIdleKey` (`session-pool.mjs:205-221`) als auch `reapIdle` (`session-pool.mjs:223-239`) werten eine Sitzung allein anhand `entry.inFlight > 0 || entry.child.pendingCount > 0` als aktiv. Ein mit `wait_seconds=0` gestarteter Hintergrundjob (`copy`, `move`, `exec`, `shell`, `search`, `grep`, `replace`, `se`) hat jedoch nach der sofortigen Job-ID-Antwort `inFlight == 0` und `pendingCount == 0`. `_pickLruIdleKey` überspringt zudem `__default__` zugunsten expliziter Sitzungen, schließt das Kind per stdin-Ende (`stdio-child.mjs:476-480`), worauf `server.rs:494` → `session.rs:86-98` alle laufenden Jobs abbricht und ihre Spools löscht.
- **Guard-/Caller-/Testvertragsprüfung:** Keine Absicherung in `session-pool.mjs` oder `stdio-child.mjs`. (Hinweis: `Plugin:882-890` wurde nicht gegengelesen; der Ausfall laufender Jobs bei regulärer Multi-Session-Nutzung ist direkt im Bridge- und Server-Code belegt.)
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Aktive Hintergrundjobs im Pool tracken (zum Beispiel über eine leichtgewichtige Status-Notifikation oder ein strukturiertes Aktivitätsfeld aus dem Kind bzw. Tracking offener `job_id`s bis zum beobachteten Abschluss, abgesichert durch einen begrenzten Statusabgleich vor Eviction/Reap). Eine Sitzung mit laufenden Jobs nicht verdrängen und ungenutztes `__default__` vor aktiven expliziten Sitzungen betrachten; bei vollständig belegtem Pool weiterhin HTTP 503 liefern.

### R1-3-016 · HTTP-Frist verwirft die RPC-Zuordnung, nicht den noch wartenden Auftrag

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/mcp-http-bridge/http-bridge.mjs:45,303-308`, `native/mcp-http-bridge/stdio-child.mjs:303-319,370-379,409-410`, `native/mcp-http-bridge/session-pool.mjs:285-288`, `native/crates/cli/src/cli/mcp/job_view.rs:39-47` und `native/crates/cli/src/cli/mcp/server.rs:331-351`. Läuft der Timer `requestTimeoutMs` (Standard 180 s) in `stdio-child.mjs:310-313` ab, löscht der Handler den Eintrag aus `this._pending` und lehnt das Promise ab (HTTP 500), **ohne** `notifications/cancelled` mit `internalId` an das `se mcp`-Kind zu senden. Spätere Client-Cancellations finden `internalId` wegen des gelöschten Eintrags nicht mehr (`stdio-child.mjs:370-379`), während `session-pool.mjs:286` `inFlight` herabsetzt.
- **Guard-/Caller-/Testvertragsprüfung:** Auf Serverseite existieren ausdrückliche Cancellation-Pfade (`job_view.rs:39-47`, `server.rs:331-351`), die durch das fehlende Signal im Bridge-Timeout nie erreicht werden.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Vor dem Löschen aus `_pending` gezielt `notifications/cancelled` für `internalId` an das Kind senden, die Übergangsphase begrenzt überwachen (damit `inFlight` nicht verfrüht freigegeben wird) und dem Client eindeutig einen Timeout mit ungewissem Abschluss melden, ohne eine automatische Wiederholung anzustoßen. Wie von Astra vermerkt, bleibt `job_status`-Abbruch gemäß `job_view.rs:99-102` unschädlich für den beobachteten Job.

### R1-3-017 · Normale Sync-Setups: Version zurückholen und konkreten Konflikt lösen fehlen

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung (inkl. V1-3-GUI-Gegenprobe):** Vollständig verifiziert — einschließlich der von Astra als Übergabepunkt offenen GUI-Gegenprobe:
  - **Desktop-GUI (vorhanden):** `native/crates/gui/src/app/core/settings_ui.rs:126-129`, `native/crates/gui/src/app/core/menus_sync_jobs.rs:115,213-216` und `native/crates/gui/src/app/core/sync_versions_ui.rs:54-219` bieten für reguläre Sync-Setups Versionsauflistung und gezielte Wiederherstellung einzelner Versionen; `native/crates/gui/src/app/core/bisync_conflict_ui.rs:9-150` und `native/crates/gui/src/app/core/bisync_ui.rs:228-289` bieten die Einzelkonfliktlösung für reguläre Sync-Setups.
  - **CLI & MCP (fehlend):** `native/crates/cli/src/cli/sync_jobs.rs:58-98,155-198`, `native/crates/cli/src/cli/sync_requests.rs:11-54`, `native/crates/cli/src/cli/mcp/catalog.rs:62-95` und `native/crates/cli/src/cli/mcp/status_tools.rs:61-72` bieten weder Versionswiederherstellung noch Einzelkonfliktlösung für normale Sync-Setups.
- **Guard-/Caller-/Testvertragsprüfung:** `docs/TODO.md:144` (`SETTINGS-PARITY-SYNC-ACTIONS`) und `docs/oberflaechen/einstellungen.md:158,236` dokumentieren genau diese Paritätslücke als offenen Auftrag, nicht als bewusste Produktgrenze. `se vault resolve` bearbeitet ausschließlich Tresor-Sync-Konflikte und `se project` ausschließlich Project-Sync-Sichten; keiner dieser beiden Wege bearbeitet normale Sync-Setups.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Additive CLI-Unterbefehle unter `se sync` (samt `--json`, stabilen IDs, Live-Vervollständigung und Aufrufbarkeit über MCP-`se`) an dieselben Engine-Funktionen wie `sync_versions_ui.rs` und `bisync_conflict_ui.rs` anbinden (Single Source of Truth, P2.4), unter strikter Beibehaltung bestehender Backup-, Sperr- und Baseline-Invarianten.

### R1-3-018 · Quick Share meldet einen Abbruch ohne Bestätigung des Dienstes

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/quickshare.rs:157-162,257-307` und `native/crates/cli/src/cli/quickshare_output.rs:11-14`. Im Wartepfad `wait_for_transfer` verwirft Zeile 282 (Strg+C) und Zeile 302 (Timeout) den Rückgabewert von `crate::daemon::quickshare_cancel_transfer(...)` mit `let _ =`. Anschließend wird auf stderr pauschal Abbruch bzw. Zeitüberschreitung gemeldet und Exit-Code 3 (`EXIT_REJECTED_OR_CANCELLED`) zurückgegeben — bei `--json` ohne jede JSON-Ausgabe auf stdout.
- **Guard-/Caller-/Testvertragsprüfung:** Während der direkte Unterbefehl `Cancel` (`quickshare.rs:169-172`) Fehler propagiert, verschweigt `wait_for_transfer` jeden IPC-Fehler oder einen bereits abgeschlossenen Transfer.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Das Ergebnis von `quickshare_cancel_transfer` auswerten, bestätigten Abbruch (Exit-Code 3), bereits eingetretenen Abschluss und fehlgeschlagene/unbestätigte Abbruchanfrage (IPC-Fehler über den bestehenden Fehlerpfad + Transfer-ID + Hinweis auf `se quickshare transfers`) sauber unterscheiden und auch bei `--json` ein strukturiertes Ergebnis ausgeben.

### R1-3-019 · Ausgabefehler in `ls` und `stat` können statt eines CLI-Fehlers eine Panic auslösen

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/view_cmds.rs:8-21`, `native/crates/cli/src/cli/ops.rs:9-23,39-55`, `native/crates/cli/src/cli/mod.rs:276-289` und `native/src/bin/se.rs:89`. Sowohl `ops::list` (`ops.rs:20`) als auch `ops::stat` (`ops.rs:44-54`) schreiben mit dem unfehlbaren `println!`-Makro, das bei `BrokenPipe` (typische Pipe-Kette `se ls <pfad> | head -n 5`) oder `ENOSPC` panickt (Exit-Code 101).
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Im selben Crate behandeln `ops.rs:62-77` (`cat_observed`), `native/crates/cli/src/cli/licenses.rs:35` und `native/crates/cli/src/cli/languages.rs:120` Ausgabefehler und `BrokenPipe` bereits fallibel. Beim Beheben sollten neben `ops.rs:20,44-54` die direkt benachbarten Listenausgaben `native/crates/cli/src/cli/ls_recursive.rs:62,122` und `native/crates/cli/src/cli/search.rs:142,144` mitgeprüft und über denselben falliblen Writer geführt werden, da auch dort lange Listen typischerweise in Pipes laufen.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Gesperrten `BufWriter`/falliblen `writeln!`-Helfer mit explizitem `flush()` verwenden, `ErrorKind::BrokenPipe` wie in `licenses.rs:35` und `languages.rs:120` sauber beenden und alle nicht-`BrokenPipe`-Schreibfehler (insbesondere `ENOSPC` und `EIO`) als `Err(...)` (Exit-Code 1) melden. Erfolgreiche Ausgaben bleiben bytegleich.

### R1-3-020 · Fehler einer Verbindung wartet auf die Anmeldung einer unabhängigen Verbindung

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K1 (Hoch)` (Astra: `K1`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/tab_cache.rs:29-48,51-69`, `native/crates/cli/src/cli/mcp/targets.rs:298-328,333-357`, `native/crates/cli/src/cli/mcp/file_tools.rs:137-144` und `native/crates/cli/src/cli/mcp/agent_route.rs:212-223`. `TabCache::get_or_open` (`tab_cache.rs:29-48`) hält `slot.lock()` über den gesamten blockierenden `open()`-Aufruf (SFTP-/FTP-/WebDAV-/Share-Login). `TabCache::evict_where` (`tab_cache.rs:51-69`, von `targets.rs:325-328` für sowohl `tabs` als auch `logins` aufgerufen) ruft blockierendes `slot.lock()` auf **jedem** Slot auf — im direkten Widerspruch zum eigenen Kommentar in `tab_cache.rs:58-59` („a slot currently opening does not hold a failed connection“).
- **Guard-/Caller-/Testvertragsprüfung:** Da `agent_route.rs:212-223` parallele Leseaufrufe zulässt, blockiert eine hängende oder langsame Anmeldung A unmittelbar die Fehlerbehandlung und Antwort einer vollständig unabhängigen Verbindung B (Verstoß gegen P4.2).
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Netzwerk-`open()` außerhalb des Slot-Locks durchführen oder in `evict_where` mit einer Trennung zwischen „in Öffnung“ und „fertigem Handle“ (bzw. per `try_lock` nur auf Slots, deren fertiges Handle verglichen werden kann, kombiniert mit Generations-/Identitätsabgleich, damit ein gerade entstehender Login nicht verworfen wird) das Warten auf fremde Logins beseitigen.

### R1-3-021 · Eigene Sync-Jobs verlieren Koordinationshinweise in JSON

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/sync_jobs.rs:202-216,236-249`, `native/crates/cli/src/cli/sync_jobs/output.rs:13-26,29-104,127-141` und `native/crates/cli/src/cli/sync_partners.rs:202-234`. In `list` (`sync_jobs.rs:207-216`) und `print_job` (`sync_jobs.rs:240-249`) werden `partner::held_reason` und `partner::own_notes` ausschließlich im Textzweig ausgewertet; im JSON-Zweig (`sync_jobs/output.rs`) fehlen diese Angaben.
- **Guard-/Caller-/Testvertragsprüfung:** `docs/oberflaechen/sync-gegenstuecke.md:23` verlangt die Rückmeldung für eigene Setups; `sync_partners.rs:202-234` bildet den Zustand im Partner-JSON bereits ab.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Optionale additive JSON-Felder für Zurückstellungs-Grund und Hinweise in `job_value_impl` ergänzen, aus derselben Datenquelle wie der Textzweig; bestehende Felder und `partner_settings`-Persistenz bleiben unverändert.

### R1-3-022 · Sync-Aktionen und Hintergrundsteuerung bieten keine einheitliche JSON-Antwort

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/sync_jobs.rs:75-114,188-194,270-284`, `native/crates/cli/src/cli/sync_requests.rs:11-76,133-145` und `native/crates/cli/src/cli/background.rs:38-85,94-129,134-147`. Die Unterbefehle `sync run`, `cancel`, `confirm`, `remove`, `enable` und `disable` akzeptieren kein `--json` (obwohl `sync_requests::queue` bereits einen `json: bool`-Parameter besitzt und lediglich fest mit `false` aufgerufen wird). Ebenso bieten `background enable`, `disable`, `cadence`, `pause`, `resume` und `log` nur Text.
- **Guard-/Caller-/Testvertragsprüfung:** Keine technische Begründung oder Ausnahme in `docs/oberflaechen/einstellungen.md` oder `docs/oberflaechen/sync-gegenstuecke.md`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Additives `--json`-Flag für alle genannten Unterbefehle ergänzen, Textausgaben und Exit-Codes ohne `--json` bytegleich beibehalten und bei Partneraktionen die bestehende `request_id` aus `sync_requests::queue` direkt als JSON zurückgeben.

### R1-3-023 · Flache Dateiliste, Metadaten und Übertragungsentscheidungen fehlen als CLI-JSON

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/ops_args.rs:8-29,31-91`, `native/crates/cli/src/cli/mod.rs:212-225`, `native/crates/cli/src/cli/view_cmds.rs:8-21`, `native/crates/cli/src/cli/ops.rs:9-56` und `native/crates/cli/src/cli/update_copy.rs:21-45`. `LsArgs` bindet `--json` per `requires = "recursive"` hart an `-R`; `stat`, `cp`, `get`, `put` und `mv` bieten kein `--json`, sodass Namen mit Tabulatoren/Zeilenumbrüchen in flacher Ausgabe mehrdeutig sind und `--conflict update`-Zähler nur als Text auf stderr landen.
- **Guard-/Caller-/Testvertragsprüfung:** `docs/oberflaechen/explorer.md:10` dokumentiert lediglich den Ist-Zustand ohne technischen Hinderungsgrund; die zugehörigen MCP-Tools (`file_tools.rs`, `transfer_tools.rs`) liefern bereits strukturierte Werte aus denselben Domänendaten.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Additiv `--json` für flaches `ls` (ohne `requires = "recursive"`), `stat`, `cp`, `get`, `put` und `mv` ergänzen; vorhandene Textausgaben, `ls -R --json` und Exit-Codes bleiben unverändert.

### R1-3-024 · Codex-Installation verschweigt im Text einen fehlgeschlagenen Hook-Schritt

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/plugin/codex_hooks.rs:23-32,76-120`, `native/crates/cli/src/cli/plugin/codex.rs:219-226,261-267` und `native/crates/cli/src/cli/plugin.rs:184-203,255-285`. Schlägt `codex_hooks::apply` fehl (zum Beispiel wegen inkompatibler vorhandener TOML-Hook-Struktur), legt `codex::configure` die Ursache unter `hook.error` ab und liefert dennoch `installed: true`. `plugin::print` (`plugin.rs:263-284`) liest im Textmodus ausschließlich `error` der obersten Ebene, `installed` und `next`, sodass auf dem Terminal lediglich `codex\tinstalled` (Exit-Code 0) erscheint und der fehlgeschlagene Hook-Schritt vollständig verschwiegen wird.
- **Guard-/Caller-/Testvertragsprüfung:** Die gewollte Trennung von MCP-Registrierung und Hook-Installation rechtfertigt nicht das Verschweigen des Teilfehlers im Textmodus (Verstoß gegen P5.2).
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. In `plugin::print` neben `error` auf oberster Ebene auch `hook.error` als deutliche Warn-/Teilfehlerzeile ausgeben, ohne die erfolgreiche MCP-Registrierung zurückzunehmen oder das bestehende JSON-Schema zu brechen.

### R1-3-025 · `apply_patch` deklariert sein obligatorisches Eingabefeld als optional

- **Urteil:** `ABGESTUFT` · **Schweregrad:** `K3 (Niedrig)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/catalog.rs:184,338-352` und `native/crates/cli/src/cli/mcp/patch_tool.rs:45-52,218-226`. `catalog.rs:184` übergibt `&[]` statt `&["patch"]` als `required`-Liste, während `patch_tool.rs:223-225` `args.string("patch")?` erzwingt und bei fehlendem Feld sofort `"missing required argument \`patch\`"` liefert.
- **Begründung der Abstufung (`K2` → `K3`):** Der Schema-Widerspruch ist real, führt aber weder zu stillem Fehlverhalten noch zu Datenverlust oder einer schwer erkennbaren Ursache: Die Laufzeitprüfung meldet sofort eindeutig das fehlende Argument `patch`, und die Korrektur ist ein Einzeiler in `catalog.rs:184`. Gemäß `review-parameter.md` P8 passt dies zu `K3 (Niedrig)` („kleinere Konsistenzverbesserung“), nicht zu `K2`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. In `catalog.rs:184` `&["patch"]` als `required` übergeben.

### R1-3-026 · `job_input` verspricht nachträgliche Eingabe für CLI-Kinder ohne Eingabekanal

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/catalog.rs:230-236,243-250`, `native/crates/cli/src/cli/mcp/cli_tool.rs:22-27,79-96,177-205`, `native/crates/cli/src/cli/mcp/jobs.rs:87-97`, `native/crates/cli/src/cli/mcp/job_view.rs:119-146` und `native/crates/cli/src/cli/mcp/shell_protect.rs:354-364`. `catalog.rs:231` bewirbt `job_input` ausdrücklich für laufende `exec`- oder `se`-Jobs. `CliControl` (`cli_tool.rs:22-27`) überschreibt aber nur `cancel`, nicht `stdin`/`eof`, und `capture` (`cli_tool.rs:183-197`) schließt stdin direkt nach einmaligem Schreiben bzw. nutzt `Stdio::null()`. Jeder `job_input`-Aufruf gegen einen `se`-Job scheitert daher an der Standard-Ablehnung in `jobs.rs:91-97`.
- **Guard-/Caller-/Testvertragsprüfung (V1-3-Zusatzfund):** Gleichzeitig verschweigt `catalog.rs:231` den tatsächlich nachspeisbaren Jobtyp **`shell`** (`native/crates/cli/src/cli/mcp/shell_tool_local.rs:77-83` implementiert `stdin` und `eof` vollständig).
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Katalogbeschreibung von `job_input` exakt auf die tatsächlich nachspeisbaren Jobtypen (`exec` und `shell`) ausrichten, für `se` klar auf das einmalige Startfeld `stdin` verweisen und optional ein additives Flag (`accepts_input`) im Jobstatus bereitstellen.

### R1-3-027 · `job_status` verspricht Rückkehr bei neuer Ausgabe, wartet aber weiter

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/catalog.rs:220-224`, `native/crates/cli/src/cli/mcp/job_view.rs:97-110`, `native/crates/cli/src/cli/mcp/wait.rs:31-67` und `native/crates/cli/src/cli/mcp/jobs.rs:227-230`. `catalog.rs:221` behauptet „`wait_seconds` waits for new output or the end first“ und widerspricht damit schon seiner eigenen Parameterhilfe drei Zeilen später (`catalog.rs:224`: „Wait up to this long for the job to end“). `wait::wait_for` (`wait.rs:41-54`) wacht bei `versions.changed()` zwar auf, prüft danach aber ausschließlich `job.end().is_some()`, Fristablauf und Abbruch, sodass ein interaktiver Prozess mit neuem Prompt bis zum Ablauf von `wait_seconds` blockiert.
- **Guard-/Caller-/Testvertragsprüfung:** Keine Absicherung; ein `job_status` mit `wait_seconds: 0` (sofortiges Polling) bleibt der einzige Workaround.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Entweder die Katalogbeschreibung in `catalog.rs:221` exakt an das bestehende Verhalten anpassen und einen additiven optionalen Schalter (zum Beispiel `return_on_output: bool`, Standard `false`) einführen, der bei gewachsenen Stream-Längen gegenüber den übergebenen Offsets vorzeitig zurückkehrt — so bleiben bestehende Aufrufer rückwärtskompatibel und interaktive Workflows blockieren nicht unnötig.

### R1-3-028 · Rollback einer Plugin-Dateigruppe unterschlägt Wiederherstellungsfehler

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/plugin/files.rs:82-108,111-118`, `native/crates/cli/src/cli/plugin/managed.rs:117-139` und `native/crates/cli/src/cli/plugin/codex.rs:233-258`. Schlägt das Ersetzen einer Folgedatei in `managed::write_set` fehl, durchläuft der Rollback-Block (`managed.rs:125-139`) die bereits geschriebenen Einträge mit `read(path).ok().flatten()` (behandelt Lesefehler still wie Abwesenheit) und verwirft die Ergebnisse von `replace(...)` sowie `std::fs::remove_file(...)` über `let _ =`.
- **Guard-/Caller-/Testvertragsprüfung:** Bei einem Folge-`ENOSPC` oder Berechtigungsfehler während des Rollbacks bleibt die neue Datei neben dem unveränderten Marker zurück, ohne dass der Fehler gemeldet wird — anders als bei der äußeren Codex-Registrierung in `codex.rs:233-258`.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Im Rollback alle Lese-, Wiederherstellungs- und Löschfehler je Pfad sammeln und mit der ursprünglichen Fehlerursache kombiniert zurückgeben; bestehende Marker- und Fingerabdruck-Prüfungen bleiben unverändert.

### R1-3-029 · Fehlstart der automatischen MCP-Updatebeobachtung bleibt unbemerkt

- **Urteil:** `ABGESTUFT` · **Schweregrad:** `K3 (Niedrig)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/server.rs:443-460` und `native/crates/cli/src/cli/mcp/status_tools.rs:24-48`. `server.rs:449-455` startet den Thread `se-mcp-auto-update` (der sowohl das initiale `spawn_if_due(AutoTrigger::Observer)` als auch die periodischen Prüfungen trägt) und verwirft den `Result`-Wert von `Builder::spawn` über `.ok()`. `status_tools.rs` meldet keinen Beobachterstatus.
- **Begründung der Abstufung (`K2` → `K3`):** Das stille `.ok()` ist real. Unmittelbar in den Zeilen 456–460 derselben Funktion baut `serve` jedoch mit `tokio::runtime::Builder::new_multi_thread().build()` eine vollständige Multi-Thread-Runtime (mit mehreren OS-Threads) und bricht den gesamten Serverstart bei anhaltender Thread-Erschöpfung mit Fehler ab. Ein dauerhaftes Weiterlaufen ohne Update-Beobachter tritt daher nur in dem extrem engen transienten Randfall auf, dass genau `server.rs:451` fehlschlägt und unmittelbar danach sämtliche Tokio-Worker-Threads erfolgreich starten; zudem führen der Hintergrunddienst, die Desktop-GUI und reguläre CLI-Aufrufe unabhängig Updateprüfungen aus. Nach `review-parameter.md` P8 entspricht dies `K3 (Niedrig)` (lokale Robustheitsverbesserung).
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Statt eines separaten OS-Threads vor dem Runtime-Bau lässt sich die periodische Update-Beobachtung direkt als Hintergrund-Task auf der bereits erfolgreich gebauten Tokio-Runtime (Zeile 459) ausführen; damit entfällt der separate Thread-Spawn-Fehlerpfad vollständig, ohne das automatische Update-Verhalten (P1.4) zu verändern.

### R1-3-030 · Drei Replace-Ströme teilen einen einzigen Fortsetzungsoffset

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/replace_tool.rs:319-323`, `native/crates/cli/src/cli/mcp/replace_tool_run.rs:144-175,181-234,436-442`, `native/crates/cli/src/cli/mcp/catalog.rs:222-229` und `native/crates/cli/src/cli/mcp/job_view.rs:104-110,172-187,205-227`. Ein `replace`-Job öffnet drei getrennte Ströme (`changes`, `previews`, `renames`), die in der Antwort jeweils einen eigenen `next_offset` liefern, aber `Offsets::of` (`job_view.rs:104-110,172-187`) und das Schema (`catalog.rs:222-229`) nehmen für alle drei zusammen nur einen einzigen Parameter `hits_offset` entgegen. Sobald mindestens zwei der Ströme gleichzeitig nicht-leer sind (zum Beispiel `changes` und `renames` oder `previews` und `renames`) und unterschiedliche `next_offset`-Positionen erreichen, kann ein Client sie nicht in einer Folgeanfrage gemeinsam sauber weiterlesen.
- **Guard-/Caller-/Testvertragsprüfung:** Getrennte Abrufe je Strom unter Verwerfen der jeweils zwei nicht weitergelesenen Ströme sind nur ein fehleranfälliger Umweg; das Schema selbst verhindert paralleles Weiterblättern.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Additive optionale Parameter `changes_offset`, `previews_offset` und `renames_offset` in `catalog.rs` und `Offsets::of` ergänzen, mit Fallback auf `hits_offset` wenn der spezifische Wert fehlt.

### R1-3-031 · Replace-Hilfe verspricht sämtliche grep-Optionen einschließlich Ergebnisgrenze

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K2 (Mittel)` (Astra: `K2`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mcp/replace_tool.rs:55-91,215-231`, `native/crates/cli/src/cli/mcp/grep_tool.rs:49-54,89-133` und `native/crates/cli/src/cli/mcp/catalog.rs:338-352`. `replace_tool::DESCRIPTION` (`replace_tool.rs:55`) verspricht „every field of `grep`“, während `replace_tool::properties()` (`:57-91`) und `grep_tool::query` (`replace_tool.rs:225`) die vier Felder `context_lines`, `output`, `format` und `max_results` auslassen (`catalog.rs:352` setzt `additionalProperties: false`).
- **Guard-/Caller-/Testvertragsprüfung:** Bei einem schematreuen Client führt die Übernahme einer `grep`-Abfrage zu einer Schema-Ablehnung; bei einem nicht lokal validierenden Client, der `max_results` mitgibt, wird die erwartete Obergrenze im Handler still ignoriert und sämtliche Treffer werden ersetzt.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. `replace_tool::DESCRIPTION` präzisieren (nur die gemeinsamen Suchkriterien benennen, explizit darauf hinweisen, dass `context_lines`, `output`, `format` und `max_results` nicht zu `replace` gehören, und für begrenzte Auswahlen auf `files`/`hits` verweisen) sowie im Handler unbekannte oder ausdrücklich abgelehnte Felder wie `max_results` nicht still schlucken, sondern klar ablehnen (sofern kein bestehender kompatibler Aufrufer diese stumm mitsendet — **Annahme:** reguläre Clients folgen dem veröffentlichten `additionalProperties: false`-Schema und senden `max_results` bei `replace` nicht).

### R1-3-032 · Live-Vervollständigung kennt keine Gegenstück-Selektoren

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K3 (Niedrig)` (Astra: `K3`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/src/cli/mod.rs:276-283`, `native/crates/cli/src/cli/sync_jobs.rs:101-108,345-357` und `native/crates/cli/src/cli/sync_partners.rs:56-77,103-106`. `job_candidates` (`sync_jobs.rs:345-357`) lädt ausschließlich `syncjobs::load_report().jobs` und berücksichtigt keine lokal gespeicherten Partner-Einträge aus `PartnerStore::open_default().load().records`, obwohl `JobArgs` und `sync_partners.rs` für partnerfähige Unterbefehle den Selektor `@<Gerät>/<Job-ID>` unterstützen.
- **Guard-/Caller-/Testvertragsprüfung:** Reine Ergonomie-Lücke (manuelle Übergabe des Selektors funktioniert); `compare` und `log` sind bewusst eigen-only und dürfen keine Gegenstück-Selektoren vorschlagen.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Einen getrennten Kandidaten-Provider für partnerfähige `sync`-Unterbefehle (`show`, `edit`, `run`, `cancel`, `confirm`, `enable`, `disable`, `remove`) aus den lokal gespeicherten Partnerdaten ohne Netzwerk- oder Daemon-Aufruf ergänzen; `compare` und `log` behalten `job_candidates`.

### R1-3-033 · `iroh`-Version wird im CLI-Manifest zweimal lokal festgelegt

- **Urteil:** `BESTÄTIGT` · **Schweregrad:** `K3 (Niedrig)` (Astra: `K3`)
- **Code-Prüfung:** Exakt verifiziert in `native/crates/cli/Cargo.toml:25` (`iroh = { version = "=1.3.0", default-features = false, features = ["unstable-custom-transports"] }`) und `native/crates/cli/Cargo.toml:40-41` (`[target.'cfg(target_os = "linux")'.dev-dependencies]` → `iroh = { version = "=1.3.0", default-features = false, features = ["test-utils"] }`). Alle übrigen Abhängigkeitszeilen in `native/crates/cli/Cargo.toml` außerhalb der Zeilen 25 und 40–41 nutzen `.workspace = true`. Dies verstößt gegen die Workspace-Dependency-Regel in `AGENTS.md` und P2.5.
- **Guard-/Caller-/Testvertragsprüfung (fehlende Angabe):** Das Root-Manifest `native/Cargo.toml` lag außerhalb des erlaubten V1-3-Lesebereichs. Ob `iroh` dort bereits unter `[workspace.dependencies]` mit exakt `=1.3.0` und passenden `default-features` steht, ist hier unbekannt und muss vor der Umstellung im Umsetzungs-Batch an `native/Cargo.toml` verifiziert werden.
- **P1-Verträglichkeit & Fix-Hinweis:** P1-konform. Nach Prüfung von `native/Cargo.toml` beide Einträge in `native/crates/cli/Cargo.toml:25,40-41` auf `iroh = { workspace = true, ... }` umstellen, unter striktem Erhalt von `default-features = false`, `unstable-custom-transports` und Linux-`test-utils`.

---

## (d) Kurzprüfung der 16-Bereiche-Paritätsmatrix

Alle 16 Zeilen der Paritätsmatrix in `R1-3-cli-mcp-parity-astra.md:20-40` wurden gegen `docs/oberflaechen/INDEX.md`, alle 16 verlinkten Teildokumente und den relevanten CLI-/MCP-/GUI-/Engine-Quelltext gegengeprüft. **Ergebnis:** Keine offensichtliche Fehlzuordnung und keine False-Positive-Lücke. Drei konkrete Klärungen bzw. Präzisierungen aus der V1-3-Gegenprobe:

1. **Bereich 11 (`docs/oberflaechen/fernzugriff.md` — geklärter Astra-Übergabepunkt zu `apps_rdp_probe`):**
   - Astra meldete die Differenz zwischen `cli/apps.rs:184-193` (`wait: None`) und `mcp/apps_tool.rs:60-65` (`default: 30` Sekunden) ohne Laufzeitbefund, weil der Daemon-Client außerhalb seines Lesebereichs lag.
   - Die V1-3-Gegenprobe in `native/crates/engine/src/daemon/os/shared/apps_ipc_client.rs:16-49,151-163` zeigt: `apps_command` setzt im IPC-Client exakt `set_stream_timeout(&stream, wait)`. Bei `wait: None` wartet der CLI-Aufruf `se apps rdp-probe` (genau wie `mcp/rdp_tool.rs:22` ohne `wait`) ohne künstliche clientseitige Bedienfrist auf die Antwort des Daemons — im Einklang mit `docs/oberflaechen/fernzugriff.md:86-90` („Zeitgrenzen: keine Bedienwartezeit und keine Lebensdauer als Vorgabe“).
   - Im Gegensatz dazu setzt `mcp/apps_tool.rs:22,60-65` für alle `apps`-Aktionen (`catalog`, `icon`, `launch`, `receipt`, `rdp_probe`) standardmäßig 30 Sekunden (und `cli/apps.rs:182` für `receipt` ebenfalls fest 30 Sekunden). Dies ist kein Ausfall (30 s sind über den Parameter `wait` konfigurierbar), sollte bei einer späteren Paritätsbereinigung aber gegen `fernzugriff.md:86-90` abgeglichen werden. (Hinweis: Ein eventuelles serverseitiges Timeout im Daemon-Handler jenseits von `apps_ipc_client.rs` wurde nicht gelesen und ist hier unbekannt.)
2. **Bereich 13 (`docs/oberflaechen/sync-gegenstuecke.md`, `docs/oberflaechen/einstellungen.md` — geklärter Astra-Übergabepunkt):**
   - Durch direkte Gegenprobe in `native/crates/gui/src/app/core/menus_sync_jobs.rs:115,213-216`, `sync_versions_ui.rs:54-219`, `bisync_conflict_ui.rs:9-150` und `bisync_ui.rs:228-289` sind sowohl der GUI-Versionsbrowser mit Wiederherstellung als auch die GUI-Einzelkonfliktlösung für normale Sync-Setups zweifelsfrei im aktuellen Quelltext belegt. Damit ist der zugehörige Übergabepunkt geschlossen und `R1-3-017` vollständig abgesichert.
3. **Bereich 5 (`share-exec.md`) und Bereich 10 (`bildschirm.md`) — Präzisierung gegen historische Doku-Zeilen:**
   - In `docs/oberflaechen/share-exec.md:19-96` stehen historische Lücken-Tabellen („Bestand vor dem Stapel“), die bereits durch „Stand nach dem Stapel (v0.5.182)“ (`share-exec.md:106-119`) erledigt sind; Astra hat diese korrekt nicht als False Positives in die Matrix übernommen.
   - In `native/crates/cli/src/cli/mcp/screen_tool.rs:44` unterstützt das MCP-Tool `screen` neben den in `docs/oberflaechen/bildschirm.md:16` genannten Aktionen (`devices`, `probe`, `windows`, `snapshot`) zusätzlich `families`, `audio` und `transport` (kein Defekt, lediglich weiter als die ältere Zusammenfassungszeile in `bildschirm.md:16`).
   - In Bereich 16 belegt `native/crates/cli/src/cli/connections/output.rs:88-108` die von Astra geprüften Felder (`auth`, `key_path`, `edit_command`, `remove_command`) exakt.

---

## Offene Punkte nach Abschluss von Gate V1-3

1. **Workspace-Manifest prüfen (`R1-3-033`):** Vor Umstellung von `native/crates/cli/Cargo.toml:25,40-41` muss `native/Cargo.toml` auf die zentrale `iroh`-Definition geprüft werden.
2. **Testverträge bei Umsetzung mitführen (`R1-3-002`, `R1-3-005`):** Bei `R1-3-002` sind die zwei bestehenden Tests `root_path_tests.rs:37` und `targets.rs:450` (Verhalten für rein aus Leerzeichen bestehendes `"  "`) bewusst mitzuziehen; bei `R1-3-005` darf `mcp_protect_worker_tests.rs:164-189` niemals durch Schwächung von `GuardedBackend` umgangen werden.
3. **Erweiterte Wirkungsstellen bei Umsetzung mitnehmen (`R1-3-007`, `R1-3-008`, `R1-3-009`, `R1-3-019`, `R1-3-026`):** `task_view.rs:67-80` (`exec`/`shell`-Argumentprüfung nach Start), alle `spawn_worker`-Aufrufer, das verspätete `set_control`-Töten nach regulärem Ende in `jobs.rs:138-144`, `println!` in `ls_recursive.rs:62,122` und `search.rs:142,144` sowie die fehlende Nennung von `shell` in `catalog.rs:231`.
4. **Nicht im V1-3-Prüfzugriff:** `docs/AI_AGENT_PLUGIN.md`, serverseitiges Daemon-Handler-Timeout für `AppsCommand::RdpProbe`, Android-Quelltext, `docs/tests/register.tsv` sowie reale Laufzeit- und Hardware-Abnahmen über Remote-CI.
