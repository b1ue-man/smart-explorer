# Vieraugen-Umsetzungsreview (Tor 2) — Projektordner-Schutz

Prüfer: Unabhängiger CH-Agent (`codex` / `gpt-6.3-astra`, Effort `xhigh`, `permissionMode: plan`, Sitzung `08eb7caa-3ac6-45f4-84af-487512188241`).
Maßstab: Freigegebener Tor-1-Plan (`plan.md` Rev. 4), `vier-augen-plan-review.md`, `docs/refs/agy-hooks-contract-2026-12-14.md` und direkte Nutzervorgaben.

---

## Runde 1 (Stand `2a1bba21`, 2026-12-14)

**Urteil:** `NACHBESSERN`

### P0 – freigabeblockierend
- **T2-01 · Lesen/Schreiben vertauscht:** `protect_control.rs:254–295` definiert `is_read=true` als Lesen, aber `hook_project_protect.rs:213–220,293–299,360–367,394`, `mcp/project_guard.rs:215–226,294–302` und `mcp/project_action_guard.rs:190–205,219–225,262–268,403–409` übergeben `true` für Mutationen. Fix: typisiertes `AccessKind::{Read, Write}` statt `bool`.
- **T2-02 · Prüfung und Änderung nicht an dasselbe Elternverzeichnis gebunden:** `mcp/project_guard.rs:48–93,107–129` hält `_parent_handle`, öffnet beim Prüfen den Namen erneut und gibt nur `()` zurück; `file_tools.rs`, `file_write.rs` und `patch_tool_publish.rs` ändern pfadbasiert. Fix: fehlende Eltern kontrolliert absteigen/anlegen, beide Bindungen halten und endgültige Operation relativ zum tatsächlich geprüften Elternhandle absichern/ausführen.
- **T2-03 · Worker prüfen nicht jeden endgültigen Namen:** `transfer_tools.rs:86–135,188–211` (inkl. `Update` ohne Guard), `ops_move.rs:170–191,215–246` (`KeepBoth`/Rename/journalisierter Move + `destination_check=None`), `replace_tool.rs` / `replace_tool_run.rs` / `replace_tool_journal.rs` geben Bindung nicht bis zu Einzelmutation/Rename/Undo weiter. Fix: gemeinsame geprüfte Prüfung für tatsächlich reservierte Endnamen, jeden Publish, Rename, `Update`, `Undo` und jede Quellentfernung.
- **T2-04 · Falscher Sichtordner geschützt:** `agent.rs:50–56,204–205` legt Metadaten unter `<AD>/agent-views`, Arbeitsbäume unter dem Geschwisterordner `smart_explorer-views/<id>` an; `protect_control.rs:26–28,103–112` schützt/privilegiert nur den Metadatenstamm. Fix: beide Wurzeln aus gemeinsamem Adapter beziehen; Metadaten nie ausnehmen, nur das verifizierte eigene Arbeitsverzeichnis in allen Pfadformen.
- **T2-05 · Zustimmung deckt nicht jede Bindungsänderung:** `core/protect.rs:321–329` lässt `None -> Some` bei Konto/ID/Kanonik unberücksichtigt; `project_protect_cli.rs:218–272` erzeugt lokale Zustimmung aus Systembestätigung; `protect_registry.rs:96–112` / `project_protect_system.rs:295–300` machen Altwertvergleich optional. Fix: symmetrischer Vergleich, verpflichtender Altwert-Fingerprint unter Lock, ausdrückliche Bestätigung beider Übergänge.

### P1 – weitere erforderliche Änderungen
- **T2-06 · Sichtberechtigung nicht durchgängig aktuell:** `project_guard.rs` prüft bei Sichtschreiben nur Lesbarkeit/Control-Planes und verwirft bei Merge `view_id`/`is_ghost`; `shell_tool.rs` / `agent.rs` leiten Ausnahme ohne erneute Konto-/ID-/Generationsprüfung ab.
- **T2-07 · Steuerdateien und Workflow-Auflösung:** Workspace-Hook-Suffixe auch für rekursive Konfig-Ordner-Mutationen (`Tree`), Shell-Globs auch gegen Control-Planes, alle Pfadformen bei Control-Planes, `run_workflow.ScriptPath` gegen effektive Workflow-`cwds`.
- **T2-08 · Shell-Semantik und Budgets:** kombinierte `tar`-Optionen (`-cf` vs. `-xf`), `adb devices` kein Schreibzugriff, UTF-8-sicheres Schneiden, Gesamtbudget für `argv`/`base_dirs`/Script-Tokens mit explizitem `uncertain` statt stillem Abschneiden, Quote-Kontext & `has_dynamic_sub` auswerten.
- **T2-09 · CLI-/MCP-Parität:** CLI einmal typisiert parsen, `cp`-Quelle (`Read`) vs. Ziel (`Write`), `se shell`/`exec` bei `SeOnly` über gemeinsamen Shell-Guard, `mask_layer_guard.rs` an zentrale `se_admin_refusal` delegieren.
- **T2-10 · Port-Zustand und Timer:** belegte geerbte Port-Umgebung (`verified_env`) statt Prozess-Umgebung, verifizierter Cwd vor Cwd-Override, `exec_session_job.rs` Timeout an unverwechselbaren Auftrag & dauerhaften Abschlusszustand binden.
- **T2-11 · Identitätskonflikte:** alle Wurzelformen & Bindungen erhalten, kanonische Duplikate erkennen, widersprüchliche/mehrdeutige Überlappungen explizit verweigern statt nur innerstem Treffer zu vertrauen.
- **T2-12 · Teilpublikation und Rücklesen:** lokales Absenken auf Nicht-Off mit `--system` ohne alten Systemeintrag darf Upsert nicht auslassen; Fehler nach erstem Schreiben liefern ehrliches `partial`/`unverified_after_write`; Größenprüfung vor Schreiben; Helper liefert bei `verified=false` Exit != 0.
- **T2-13 · Status überschätzt Bereitschaft:** verwaltete Claude-`PreToolUse` auf echten SE-Handler prüfen; Windows-`hook_program`-Vertrauen über Plattformadapter oder als unbelegt ausweisen.
- **T2-14 · Plattformvertrag:** `windows.rs` prüft auch `INHERIT_ONLY`-ACEs positiv; OS-Reparse-Logik in Plattformadapter verschieben (Redirect vs. Daten-Reparse-Punkte); Unix-Backslashes in `protect_match.rs` nicht als Trenner deuten; Windows-Negativtests je auf sauberem Ausgangsobjekt.
- **T2-15 · CI-Fixtures:** gültige 32-Hex-Projekt-IDs & eindeutige Wurzeln, `label()` konsistent (`ghost-only`), Elternanlage in Linux-Trust-Test, isolierter Store im Sicht-Test.
- **T2-16 · Provider-Tests:** echte AGY-Protojson-Struktur (`toolCall.{id,name,args}`), Event/Name explizit verifizieren, echten Hook-Einstieg inkl. Stop/`wait` & 4×5-Matrix testen.
- **T2-17 · Nachweislücken der Suite:** leere Regressionstreffer verbieten, echte `mcp::shell`/`patch`/`replace`-Regressionen, echte Integrations-/Lock-Fälle, schmale Compile-Checks inkl. NDK-Bridge.

### P2 – Qualität
- **T2-18 · Schicht- und Budget-Gates:** Registry-Test aus `core/protect_tests.rs` nach `os/` verschieben; strikte `< 500` Zeilen / `< 50 KiB` & `core/` OS-free inkl. Tests im Gate; `jobs.rs` & `shell_registry.rs` `< 490`; Pfadfeldtabellen zwischen `hook_paths.rs` und `hook_project_places.rs` bündeln.

---

## Runde 2 (Stand `e577d404`, 2026-12-14)

**Urteil:** `NACHBESSERN` (statisch geschlossen: `T2-04`, `T2-06`, `T2-05` Verwaltungsweg, `T2-14` ACE/Redirect, `T2-18`).

### P0 – freigabeblockierend
- **R2-1 (`T2-05`/`T2-12`) · `project create --protect` Produktionsregression:** `project_cli.rs` rief `members::create` (mit `Off`) und übergab danach `WeakeningAuth::default()` (leer -> zwingend abgelehnt); ungültiger Modus wurde zu spät geparst. Fix: Modus vor Nebenwirkungen parsen, `members::create_with_protection` atomar in der ersten Speicherung setzen, `Default` von `WeakeningAuth` entfernt (`for_initial` / `for_previous`).
- **R2-2 (`T2-02`/`T2-03`) · Mehr-Anker-Handlebindung in `GuardedBackend`:** Nur `bindings.last()` war als Anker gebunden, Fallback auf ungebundenes lokales Backend, Unix-Wurzel `/` traf Kinder nicht, `transfer_tools.rs` trennte Quell-/Zielbindungen, übergreifender Rename öffnete ungebundene Handles. Fix: `Vec<AnchoredDir>` (ein gebundener Anker je `LocalBinding`, längstes Präfix zuerst), Verweigerung jeder lokalen Mutation außerhalb vorgebundener Anker (echte Remotes bleiben auf `fallback`), kombinierte Bindungen in `transfer_tools.rs`, schrittweiser Abstieg aus beiden behaltenen Ankerhandles (`descend_retained`).
- **R2-3 (`T2-11`) · Gespeicherte vs. aktuelle Kanonik & `binding_conflict`:** Gespeicherte und aktuelle `canonical_root` wurden zusammengeführt; `check_direct_access` und `protect_shell` prüften `binding_conflict` nicht vor `area.mode >= min_mode`. Fix: Abweichung gespeicherter vs. aktueller Kanonik (und System- vs. Lokal-Kanonik) als `binding_conflict` markiert; in allen direkten Schreib-/Shell-/Glob-Prüfungen vor dem Modusvergleich abgelehnt; verifizierte Aliasgleichheit erhalten.

### P1 – konkrete Restliste
- **R2-4 (`T2-01`) · `project://` `local_path`:** `project_guard.rs` delegiert `target.local_path` direkt an `check_local_reach` (statt `check_view`).
- **R2-5 (`T2-15`/`T2-17`) · `project_guard_tests` Bestandsvertrag:** `structured_content.project_hint` + getrennter Hinweis/JSON-Text, `#[cfg(test)] mod tests` (`project_guard_tests.rs`), `check_local`/`check_view` und `Projektliste nicht lesbar`-Fehlertext wiederhergestellt; alle 7 `project_sync_task_guard_*`-Namen einzeln in `test-project-protect-task.py` abgesichert.
- **R2-6 (`T2-15`) · Deterministische Fixture-Fehler:** `protect_os_trust_tests.rs` & `protect_os_tests.rs` auf `WeakeningAuth::for_initial()` / `for_previous(...)` und getrennte `"fehlt"` vs. `"zwischenzeitlich"`-Prüfungen umgestellt.
- **R2-7 (`T2-07`/`T2-14`) · Glob-Formen, dynamische Hook-Suffixe & Plattform-Backslashes:** `resolve_glob_forms` behält lexikalische + aufgelöste + Dangling-Formen (fail-closed bei `Unresolved`), `protect_control_glob.rs` deckt dynamische Zwischenverzeichnisse (`/ws/*/hooks.json`, `/ws/.claude*`) ab, Unix-Backslashes werden nirgends mehr als Trenner behandelt (`protect_control_glob.rs`, `guarded_backend_ext.rs`, `project_action_guard.rs`).
- **R2-8 (`T2-08`) · `ScanBudget` & `cd /free && ...` in `evaluate_shell`:** `initial_vars` und `MAX_EXPANDED_BYTES` (64 KiB) budgetiert; vorzeitige `base_dirs`-Ablehnung in `protect_shell.rs` zugunsten effektiver `cmd_dirs` + impliziter Cwd-Befehle (`git`/`cargo`/…) korrigiert; `cd /free && ...` vs. `;`/`||` über `evaluate_shell` getestet.
- **R2-9 (`T2-09`) · Typisierte `se`-CLI-Analyse & MCP-Schwelle:** `project_action_cli.rs` + `project_action_cli_parse.rs` nutzen echte `clap`-Structs (`ProjectArgs`, `ShellArgs`, `ExecArgs`, `ReplaceArgs`, `GrepArgs`, `AnalyzeArgs` + 1:1-Dateisubkommandos), werten `--env`/`--shell`/`--shell-kind`/`stdin` aus, nutzen MCP-Schwelle `GhostOnly` bei `SeOnly` (Plan:42/161/177), prüfen `Strict`-Lesekommandos (`cat`/`ls`/`stat`/`search`/`grep`/`analyze`) und verweisen lokale Mutationen bei `GhostOnly`/`Strict`/`Unreadable` auf die handle-gebundenen MCP-Tools.
- **R2-10 (`T2-10`) · Belegter Port-Cwd & Umgebung:** `shell_registry.rs` entfernt `.or(cwd)` (nur markerbelegter `client.info().cwd`), `PortExecState::for_opened` prüft `elevated`/`initial_cwd` + geerbte `GIT_DIR`/`GIT_WORK_TREE`/`GIT_COMMON_DIR`/`GIT_INDEX_FILE`/`CDPATH` + `open_env`, `update_port_after_command` übernimmt exportierte `applied_env`-Variablen (oder taintet bei Fehler/Budgetüberschreitung); Port-Integrationstest mit echtem `ShellRegistry::get_or_open_with`.
- **R2-11 (`T2-12`) · Lokales & systemweites Rücklesen unter Lock:** `set_local_protection` liest unter Lock zurück (`LocalMutationOutcome`), `project_protect_cli.rs` prüft Live-Rücklesen beider Seiten inkl. Bindung/Modus, unterscheidet `Active`/`Absent`/`Unreadable` und liefert bei fehlendem Nachweis `unverified_after_write` mit Exit != 0.
- **R2-12 (`T2-13`) · Strenge Claude-Hook-Befehlsvalidierung:** Teilstring-Fallback in `project_protect_status.rs` durch `project_protect_hook_check.rs::is_se_claude_command` (Exaktvergleich, Linux/Windows-`claude_handler`-Templates oder metazeichenfreie Tokenstruktur `[se(.exe), "hook", "claude"]`) ersetzt.
- **R2-13 (`T2-16`/`T2-17`) · Echte End-to-End-Zweige & Suite-Trennung:** Echte `PostToolUse`/`Stop`-Callbacks + expliziter `Off`/`Idle`-Allow-Nachweis + `Strict` in MCP-Schleife (`hook_project_protect_tests.rs`/`extra`); `KeepBoth`-Ordner-Move (`meta.is_dir`) + konkrete Ablehnungsgründe + echter `ShellRegistry`-Port-Test (`mcp_protect_worker_tests.rs`); `--skip project_protect_task_` bei Legacy-Regressionen, Einzelprüfung der 7 `project_sync_task_guard_*`-Namen und D13-Mobile-Kette (`smart_explorer` + `smart_explorer_mobile` + `smart_explorer_engine`) in `test-project-protect-task.py`.

---

## Runde 3 (Stand `d65c1fb0`, 2026-12-14)

**Urteil:** `NACHBESSERN` (statisch geschlossen: `R2-1`, `R2-4`, `R2-5`, `R2-6`, `R2-8`-Kern, `R2-10`-Port-Cwd).

### P0 – freigabeblockierend
- **R3-01 (`R2-2`) · Verbleibender pfadbasierter `fallback`-Zweig in `GuardedBackend`:** `guarded_backend.rs` / `guarded_backend_ext.rs` reichten nach Ankerprüfung lokale Einzel-, Batch-, Dedupe-, Copy-, Rename-, Promote- und Replace-Operationen weiter pfadbasiert an `self.fallback` aus. Fix: Alle lokalen Mutationen und Stage-/Publish-/Copy-/Rename-/Batch-/Dedupe-/Replace-Schritte laufen direkt über geöffnete `ConfinedLocalBackend`-/gepinnte `ConfinedDirectory`-Handles (`mutate_backend_for`, `rename_checked`, `promote_checked`, `copy_file`, `replace_staged_reversible`, `put_batch_checked`, `apply_dedupe_checked`); `unconfinable_fallback` verweigert fail-closed unter wirksamem/unlesbarem Schutz — kein ungebundener lokaler `fallback`.
- **R3-02 (`R2-2`) · Zwischenordner-Tausch zwischen Stage und Publish (`pinned_parents`):** Ein tieferes Unterverzeichnis unter einem unveränderten Wurzelanker konnte zwischen `open_write_new`/Stage und `promote_staged`/Rename gegen einen Symlink getauscht werden. Fix: Gemeinsame `pinned_parents: Arc<Mutex<BTreeMap<String, (ConfinedDirectory, String)>>>` in `GuardedBackend` + `pin_and_open_parent` pinnt beim Stage/Erstzugriff `(ConfinedDirectory, identity)` des konkreten Ziel-Elternordners, prüft beim Publish/Rename/Replace erneut gegen das gepinnte Elternhandle und verweigert bei Identitätswechsel; dedizierter Regressionstest in `mcp_protect_worker_tests.rs`.
- **R3-03 (`R2-3`) · `binding_conflict` bei `SeOnly` in `protect_shell.rs` + `symlink_metadata`-Fehler:** `check_shell_target` prüfte Konflikte nach dem `min_mode`-Vergleich, und `protect.rs` behandelte Lesefehler von `symlink_metadata` wie `NotFound`. Fix: Einheitliche `check_matching_areas(...)`-Funktion in `protect_control.rs` (von direktem Zugriff, Shell-Kandidat, Glob und Shell-Ziel gemeinsam genutzt) prüft `binding_conflict` stets vor `area.mode >= min_mode`; `protect.rs` unterscheidet `ErrorKind::NotFound` von sonstigen Metadatenfehlern (`binding_conflict`); Regressionstest für gedriftetes `SeOnly` über `evaluate_shell_with_env` mit `min_mode = GhostOnly`.

### P1 – konkrete Restliste
- **R3-04 (`R2-9`) · Handle-Guard-Schwelle bei `SeOnly` für `se`-CLI-Mutationen & `--undo`:** `project_action_cli.rs::requires_bound_guard` erzwingt ab `SeOnly` (`is_enforcing() || unreadable`), sodass rohe lokale Mutationen und `se replace --undo` konsequent auf die handle-gebundenen MCP-Tools verwiesen werden; Regressionstest in `mcp_protect_tests.rs`.
- **R3-05 (`R2-7`) · Überbreite Control-Plane-Glob-Ablehnung & Windows-Laufwerkspräfixe:** `protect_control_glob.rs` ersetzt die breite Teilstring-Prüfung durch komponentenweise Glob-Schnittprüfung (`pattern_hits_tail` + `segs_match_suffix_globstar` via `globset`) und erhält Windows-Laufwerkswurzeln (`C:/`) über `join_glob_prefix`. `.claude/skills/*.md` und `.gemini/antigravity-cli/brain/*.md` bleiben erlaubt, während `/ws/*/hooks.json`, `/ws/*/.agents/*`, `/ws/.claude*`, `/ws/**/*.json` blockiert werden; Regressionstests in `protect_os_tests.rs`.
- **R3-06 (`R2-6`) · Fünf unterscheidbare Ablehnungsgründe in `check_local_for_merge`:** `project_guard.rs` trennt `Sichtwechsel`, `view_id`, `Ghost-Status`, `Projekt-ID` und `Original-Identität` in fünf eigene Fehlermeldungen.
- **R3-07 (`R2-8`/`R2-9`) · Rekursiver impliziter Cwd-Read & `se ls -R`:** `shell_scan_classify.rs`/`shell_scan.rs` bewahren `ReadTree` für rekursive implizite Leseaufrufe (`ls -R`, `find`, `rg`, `tree`) gegenüber `ReadEntry` (`ls`) und reichen `ShellDialect` explizit an `advance_dirs` durch (POSIX zerlegt `\` nicht als Trenner); `project_action_cli.rs` prüft `ls -R` (`a.recursive`) als `ReadTree`; Tests in `path_id_tests.rs` & `mcp_protect_tests.rs`.
- **R3-08 (`R2-8`/`R2-10`) · `PWD`-Synchronisierung & relative Git-/CDPATH-Umgebungsvariablen:** `protect_shell.rs` synchronisiert `PWD` mit dem effektiven Basisordner, prüft effektive `vars` einmal nach `extra_env`-Überschreibungen und löst relative `GIT_DIR`/`GIT_WORK_TREE`/`GIT_COMMON_DIR`/`GIT_INDEX_FILE`/`CDPATH` relativ zu `dir_strings` auf; `shell_protect.rs` hält `PWD` in `verified_env` nach `for_opened` und `update_port_after_command` synchron; echte Port-Ausführung (`port.client.submit` + `OneShotSink`) in `mcp_protect_port_tests.rs` & relative `GIT_DIR`-Prüfung in `path_id_tests.rs`.
- **R3-09 (`R2-11`) · `Unreadable`-Systemstatus auch ohne `--system` & strukturiertes Rücklesen:** `protect_registry.rs::set_local_protection` liefert bei Rücklesefehler `Ok(LocalMutationOutcome { verified: false, .. })`; `project_protect_cli.rs` liest stets lokalen (inkl. `entry_for_record`-Bindung) und systemweiten Live-Status zurück, sodass `SystemProtection::Unreadable` auch ohne `--system` zwingend `status == "unverified_after_write"`, `system_mode == Some("unreadable")`, `effective_mode == "unknown"` und Exit 1 liefert; Regressionstest in `project_protect_cli_tests.rs`.
- **R3-10 (`R2-12`) · Kanonische Identitätsprüfung des Claude-Hook-Programms:** `project_protect_hook_check.rs::is_se_claude_handler` prüft Interpreter (`shell`-Feld) und kanonische Dateiidentität (`same_executable_identity`) gegen das tatsächlich vertrauenswürdige `hook_program` (lehnt nacktes `se` und gleichnamige Binaries unter anderem Pfad ab); Regressionstest in `project_protect_status_tests.rs`.
- **R3-11 (`R2-8`) · Stabile Budget-Abbruchcodes in `shell_scan_parse.rs`:** `shell_var_budget_exceeded`, `shell_expansion_budget_exceeded` und `shell_command_budget_exceeded` direkt in den Scanner-Gründen verankert.
- **R3-12 (`R2-13`) · Produktive Testpfade statt Doppelimplementierung:** `#[cfg(test)] check_view` in `project_guard.rs` delegiert direkt an produktives `check_local_reach`; `mcp_protect_port_tests.rs` fährt einen echten Kommando-Durchlauf über `ShellRegistry::get_or_open_with` + `port.client.submit`; `hook_project_protect_extra_tests.rs` testet echte Antigravity-`PreToolUse`/`PostToolUse`/`Stop`-Callbacks (inkl. `continuationActive: true` -> `allow`).

---

## Runde 4 (Stand `98746edf`, 2026-12-14)

**Urteil:** `NACHBESSERN` (statisch geschlossen: `R3-03`, `R3-04`, `R3-06`, `R3-09`, `R3-11`).

### P0 – freigabeblockierend
- **R4-01 (`R3-01`/`R3-02`) · `server_copy_to_stage` ohne Pin des konkreten Stage-Elternordners:** `guarded_backend.rs` + `guarded_backend_pins.rs` lassen den Fast-Path lokal nur noch innerhalb desselben gepinnten konkreten Stage-Elternordners laufen (`mutate_backend_for_stage`); ordnerübergreifende lokale Kopien liefern `Ok(None)` für den handle-gebundenen Writer; eigener Regressionstest (inkl. Subdir-Tausch nach `server_copy_to_stage`) in `mcp_protect_worker_tests.rs`.

### P1 – konkrete Restliste
- **R4-02 (`R3-01`) · `copy_file`-Truncate & Rechteübernahme:** `guarded_backend_ext.rs::copy_file_checked` nutzt `unique_staging_path` + exklusiven Geschwister-Stage (`open_write_new`), Rechteübernahme (`unix_mode` + `finish_stage`), `flush`, frische Schutzprüfung, atomares `promote_checked` und Cleanup bei Fehler; Negativtest in `mcp_protect_worker_tests.rs`.
- **R4-03 (`R3-02`) · `mkdir_all`/`put_tree` am tiefsten existierenden Vorfahren:** `guarded_backend_pins.rs::open_deepest_existing_ancestor` steigt schrittweise ab, bricht ausschließlich bei `NotFound` ab (propagiert Symlinks/Fehler sofort) und `mutate_backend_for_mkdir_all` nutzt das zurückgegebene konkrete Handle direkt; Test in `mcp_protect_worker_tests.rs`.
- **R4-04 (`R3-07`) · `rg`/rekursives `grep` trennt Suchmuster und Suchwurzel:** Neue OS-freie Datei `shell_scan_search.rs` trennt Muster, Optionswerte, Musterdateien (`-f`/`--file`) und explizite Suchwurzeln; ohne explizite Wurzel wird stets implizites `.` mit `ReadTree` am effektiven `cwd` emittiert; Tests in `shell_scan_tests.rs` & `path_id_tests.rs`.
- **R4-05 (`R3-08`) · Port-`request.cwd` aktualisiert effektives `PWD` vor Prüfung & verbietet `PWD`-Override:** `protect_shell.rs` setzt `PWD` vor Befehl/Overrides aus `dir_strings`, `shell_protect.rs` synchronisiert `call_base_env["PWD"]` vor `evaluate_shell_with_env`, verweigert explizite `PWD`-Overrides in `request.env` und taintet `open_env`/`applied_env`-`PWD`-Overrides; Tests in `mcp_protect_port_tests.rs`.
- **R4-06 (`R3-05`) · Windows-Laufwerkswurzel `C:/` in `glob_static_dir` & `resolve_glob_forms`:** `protect_control_glob.rs` bewahrt `C:/` in beiden Extraktionen sowie beim Aufstieg der Ankerliste; Tests in `protect_os_tests.rs`.
- **R4-07 (`R3-10`) · Interpreter- & Aufrufform-Validierung auf allen Claude-Handler-Zweigen:** `project_protect_hook_check.rs` prüft `shell`-Feld und unterstützte Aufrufform auf jedem Unix- und Windows-Zweig, entfernt den unsicheren `cmd /c`-Basisnamen-Wrapper und `project_protect_status.rs` lehnt Nicht-String-`shell`-Werte ab; Negativtests in `project_protect_status_tests.rs`.
- **R4-08 (`Gesamtstand`) · Typisierte Endpunkt-Klassifikation in `project_action_cli.rs`/`parse.rs`:** `EndpointClass` (`PureRemote`/`Local`/`ProjectLocator`/`Unresolved`) klassifiziert vor der `Unreadable`-Sperre, sodass belegte reine Remote-Befehle auch unter `Unreadable` funktionieren (Plan:45/177), während gespeicherte `Protocol::Share`-Verbindungen (`LocalBackend`), `vault://` und unbekannte `@...`/URLs lokal bzw. fail-closed bleiben; Tests in `mcp_protect_tests.rs`.
- **R4-09 (`R3-08` Fixture) · `path_id_tests.rs` relativer `GIT_DIR`:** Ziel aus `proj.file_name()` (`CreativeToolsHub`) abgeleitet, isoliertes `empty_base`-Env genutzt, exakten Ablehnungsgrund und freien Gegenfall `../FreeSibling` geprüft.
- **R4-10 (`R3-12` Fixture) · `hook_project_protect_extra_tests.rs` Stop-Replay vs. Idle:** Echte Transkriptdatei für Idle-Übergang fortgeschrieben + Replay-Fall getrennt geprüft.
- **R4-11 (`R3-12` Fixture) · `hook_project_protect_extra_tests.rs` echte Antigravity-SE-Lifecycle-Prüfung:** Eindeutiges `call_mcp_tool` (`smart-explorer`/`project`), getrennt `start` -> `continue`, `continuationActive: true` -> `allow`, `wait` -> einmal `allow` und danach erneut `continue` geprüft (ohne Maskenvertrauen aufzuweiten).
- **R4-12 (`R3-02` Windows-Fixture) · VFS-Pfade in `mcp_protect_worker_tests.rs`:** Alle VFS-Pfade über `Targets::resolve(...).path` bezogen statt OS-Backslashes an `ConfinedLocalBackend::parts` zu reichen.

### P2 – Qualität
- **R4-13 · Begrenzte Lebensdauer der `pinned_parents`-Handles:** `guarded_backend_pins.rs` koppelt Pins an `pending_stages: BTreeSet<String>` und gibt den offenen Verzeichnis-Deskriptor nach Abschluss der letzten offenen Stage eines Ordners sofort frei (aktive Pins werden nie verdrängt); Test in `mcp_protect_worker_tests.rs`.

---

## Runde 5 (Stand `febc92ba`, 2026-12-14)

**Urteil:** `NACHBESSERN` (statisch geschlossen: `R4-03`, `R4-06`, `R4-09`, `R4-10`, `R4-11`, `R4-12`, `R4-13`).

### P0 – freigabeblockierend
- **R5-01 (`R4-01`/`R4-02`/`R4-13`) · Stage-Pin-Ownership & Rollback bei Fehler/Duplikat:** `guarded_backend_pins.rs` ersetzt `BTreeSet<String>` durch `BTreeMap<String, u64>` samt eindeutig besessenem `StageReservation { parent_key, stage_key, token }`; `pin_stage_parent` weist doppelte aktive Reservierungen bereits vor Dateizugriff mit `AlreadyExists` ab, und `rollback_stage_pin` entfernt ausschließlich das eigene Token (nie fremde aktive Stages). `mutate_backend_for_stage`, `open_staged_writer`, `open_write_fresh`, `open_write_copy_stage_timed`, `server_copy_to_stage` und `copy_file_checked` rollen bei jedem Fehler/`Ok(None)` genau ihre eigene Reservierung zurück; `copy_file_checked` löscht den Stage-Pfad nur nach erfolgreicher eigener Anlage (`created == true`). Tests in `mcp_protect_worker_extra.rs`.

### P1 – konkrete Restliste
- **R5-02 (`R4-01`/`R4-02`) · `confined_local_root` leitet Handle, Prefix und Identität aus `root` ab & kappt breitere Vorfahrenanker:** `project_guard_bind.rs::LocalBinding::from_retained` + `guarded_backend_ext.rs::confined_local_root` leiten `root_dir`, `root_id`, `root_prefix` und das neue `LocalBinding` gemeinsam aus `root` ab und verwerfen alle breiteren Vorfahrenanker außerhalb `root`; isolierter Test mit gleichnamigen Dateien innen/außen in `mcp_protect_worker_extra.rs`.
- **R5-03 (`R4-02`) · Plattformnative `copy_file`-Rechte ohne Duplikat:** `ConfinedLocalBackend::copy_permissions` (`confined_local.rs`) exponiert den plattformnativen Rechte-Adapter (`platform::copy_permissions` – Unix-Modus-Schnittmenge + Windows-`readonly`); `guarded_backend_ops.rs::copy_file_checked` nutzt ihn direkt auf offenen `ConfinedDirectory`-Handles und propagiert auf dem ungebundenen Fallback reale Unix-Modus-Fehler; Plattformtests in `mcp_protect_worker_extra.rs`.
- **R5-04 (`R4-04`) · `rg -C <N>` & `grep -C <N> -E` Kontext-/Regex-Flags:** `shell_scan.rs` überspringt die generische `-C`-`chdir`-Auswertung für Suchwerkzeuge (`rg`/`grep`/`egrep`/`fgrep`/`ag`), und `shell_scan_search.rs` verschiebt `-E` in den `rg`-spezifischen Zweig, sodass `grep -E` boolesch bleibt und explizite Suchwurzeln nicht verschluckt; Regressionstests in `shell_scan_tests.rs` & `path_id_tests.rs`.
- **R5-05 (`R4-05`) · Live-`PWD`-Expansion je Befehl & Dialekt-Trennung POSIX vs. PowerShell:** `shell_scan_parse.rs` trennt Roh-Parsing (`parse_raw_commands`) von befehlsweiser Expansion (`expand_cmd`), `shell_scan_admin.rs` trennt `env_vars` und PowerShell-`ps_vars` (`$PWD` vs. `$env:PWD`), `shell_scan.rs` + `shell_scan_flow.rs` synchronisieren `PWD` nach jedem `cd`/`Set-Location` (und verzweigen bei mehrdeutigem `dirs` bzw. lehnen Zuweisungen daraus fail-closed ab), und `protect_shell.rs` / `shell_protect.rs` / `shell_registry.rs` setzen `PWD` im Environment nur für POSIX, nie als fabriziertes `$env:PWD` in PowerShell; Tests in `shell_scan_tests.rs`, `path_id_tests.rs` und `mcp_protect_port_tests.rs`.
- **R5-06 (`R4-08`) · 1:1-Endpunkt-Parität mit `cli::target::resolve_with` + `connect::EndpointSpec`:** `connect/mod.rs` re-exportiert `EndpointSpec`; `project_action_cli_parse.rs::classify_endpoint` spiegelt ungetrimmtes `@`-Shorthand, `\`→`/`-Normalisierung ohne Tilde-/`file://`-Umschreibung und prüft unter Unix zusätzlich die rohe Schreibweise bei Abweichung; Paritätstests in `mcp_protect_tests.rs`.
- **R5-07 (`R4-08`) · Gemeinsame Share-Peer-Auflösung für `se exec`/`se shell`:** `cli/exec.rs::select_target_from` teilt die reine Peer-Auswahl über `ShareProfiles` zwischen `se exec`/`se shell` und `classify_exec_target`; benannte und automatisch gewählte bereite Share-Peers laufen unter `Unreadable` durch, unbekannte/mehrdeutige Selektoren werden fail-closed abgewiesen; Tests in `mcp_protect_tests.rs`.

### P2 – Qualität & Testtiefe
- **R5-08 (`R4-07`) · Exakte Kleinbuchstaben-Prüfung für `hook claude`:** `project_protect_hook_check.rs` prüft exakt `["hook", "claude"]` statt `eq_ignore_ascii_case`; Negativtest (`HOOK Claude`) in `project_protect_status_tests.rs`.
- **R5-09 (`R4-02` Fixture) · Echter Mid-Transfer-Fehler in `copy_file`:** `mcp_protect_worker_extra.rs` nutzt `MidFailBackend` (liefert zuerst Teilbytes und bricht anschließend mit `BrokenPipe` ab) und verifiziert unverändertes Original, restlose Stage-Bereinigung und vollständige Pin-Freigabe auf derselben `GuardedBackend`-Instanz.

---

## Runde 6 (Stand `0209c7be`, 2026-12-14)

**Urteil:** `NACHBESSERN` (**0 P0**, 4 P1, 2 P2).

### P1 – konkrete Restliste
- **R6-01 (`R5-09` Fixture) · Echter Mock-Reader-Aufruf außerhalb des Ankers:** `mcp_protect_worker_extra.rs` bindet nun `mid_sub` (Anker = `mid_root`), sodass `free/outside_stream.bin` strikt außerhalb des Ankers liegt und `MidFailBackend::open_read` samt Teilbyte-Ausgabe und `BrokenPipe` über atomare Zähler (`reads_opened == 1`, `partial_sent == true`) sowie Originalerhalt, Stage-Cleanup und Pin-Freigabe auf derselben `GuardedBackend`-Instanz `g_mid` positiv nachgewiesen wird.
- **R6-02 (`R5-06` Fixture) · `cat " @prod:/tmp/x"` & `file://` unter `Unreadable` mit `@prod`-Gegenprobe:** `mcp_protect_tests.rs` prüft `StrictDemo\a.txt` unter `Strict` und verifiziert `" @prod:/tmp/x"` sowie `"file:///etc/passwd"` gegen erlaubtes `"@prod:/tmp/x"` unter `Unreadable` (ohne den Produktivcode zu verschärfen).
- **R6-03 (`R5-03`) · Plattformnative `copy_file`-Rechte auch für Quellen außerhalb des Zielankers:** `ConfinedLocalBackend::copy_permissions_from_local` (`confined_local.rs`) öffnet echte lokale Quellen per `local_access::open_regular(..., FinalLink::Follow)` und reicht Quelle, Stage und bestehendes Ziel direkt an `platform::copy_permissions` (Unix-Schnittmenge + Windows-`readonly`), ohne Schreibanker auszuweiten und unter Fortpflanzung echter Lesefehler; `guarded_backend_ops.rs::copy_file_checked` nutzt ausschließlich diesen Plattformadapter; Tests für verankerte UND unverankerte Quellen in `mcp_protect_worker_extra.rs`.
- **R6-04 (`R5-05`) · POSIX-`cd -` & `OLDPWD` getrennt von Separator-`prev_dirs`:** `shell_scan_flow.rs::DirState` führt `old_dirs` + `old_dirs_uncertain` getrennt von `prev_dirs`, tauscht bei `cd -` gegen den vorigen Ordner (ohne literales `-`), synchronisiert `OLDPWD` für POSIX und schlägt bei nicht belegbarem `cd -` bzw. mehrdeutigem `$OLDPWD` fail-closed fehl; Tests in `shell_scan_tests.rs` und `path_id_tests.rs` (zwei reale Temp-Ordner, Rückkehr und `$PWD`-Auflösung).

### P2 – Testtiefe
- **R6-05 (`R5-01` Fixture) · Unmittelbarer Pin-Erhalt von `s1` nach Duplikat-Ablehnung:** `mcp_protect_worker_extra.rs` prüft `bereits aktiv reserviert` (`AlreadyExists`) und verifiziert den Pin-Erhalt von `s1` unmittelbar per Ordner-Tausch ohne zweite Registrierung; der Zweistufenfall läuft getrennt davon.
- **R6-06 (`R5-07` Fixture) · Echter 4-Zeichen-Mehrdeutigkeitstest für Share-Peers:** `mcp_protect_tests.rs` nutzt `WorkLaptop` + `WorkDesk` und prüft für `Work` explizit die Fehlermeldung `peer selector is ambiguous`.

---

## Runde 7 (Stand `1797fc50`, 2026-12-14)

**Urteil:** `NACHBESSERN` (**0 P0**, 4 P1, 1 P2; statisch bestätigt: `R6-01`, `R6-02`, `R6-05`, `R6-06`).

### P1 – konkrete Restliste
- **R7-01 (`R6-03`) · Genau ein offenes Quellobjekt für Daten und Plattformrechte:** OS-freies `OpenedFilePerms` + `OpenedReadSource` + `Backend::open_read_with_perms` (`vfs/core/core.rs`), Single-Open-Umsetzung in `LocalBackend` (mit `guard_reader` + `open_regular`) und `ConfinedLocalBackend`, einheitliches `apply_opened_permissions` in `linux_os`/`windows`/`shared` `confined_local.rs`; `guarded_backend_ops.rs` liest Quelle und Rechte ohne zweite Pfadöffnung vom selben Objekt (Medien-Guard und generischer Test-Reader `MidFailBackend` bleiben erhalten).
- **R7-02 (`R6-03`) · Frische Blattziel-Prüfung, Identitäts-Recheck & No-Replace bei fehlendem Ziel:** `guarded_backend_ops.rs::copy_file_checked_inner` ermittelt `dst_dir.entry` unmittelbar nach `io::copy` vor der Rechteübernahme, verifiziert die Blattidentität (`ConfinedLocalBackend::entry_identity`) unmittelbar vor `promote_checked` (Abbruch mit `Interrupted` bei Ersatz/Verschwinden) und nutzt `replace = false` (`no_replace`), wenn das Ziel zuvor fehlte; deterministische Tests bei unverändertem Elternordner in `mcp_protect_worker_extra.rs`.
- **R7-03 (`R6-04`) · Strikte `OLDPWD`-Belegung & Port-Invalidierung:** `shell_scan.rs` verlangt für jede expandierbare `$OLDPWD`-Referenz genau einen belegten Vorgänger (`uncertain` bei Fehlen oder Mehrdeutigkeit; literales `'$OLDPWD'` bleibt erlaubt); `protect_shell.rs::inherited_path_vars` erfasst `OLDPWD`, `shell_protect.rs` invalidiert veraltetes `OLDPWD` auf POSIX-Ports bei Öffnen, Befehlsende und `request_cwd` und verbietet explizite `OLDPWD`-Overrides; getrennte Tests in `shell_scan_tests.rs`, `path_id_tests.rs` und `mcp_protect_port_tests.rs`.
- **R7-04 (`R6-04`) · Einheitlicher Zustandswechsel für `pushd`/`popd` & Stack-Merge bei verzweigtem `PWD`:** `shell_scan_flow.rs::DirState::transition_dirs` aktualisiert den POSIX-Vorgänger bei `cd`, `cd -`, `pushd` und `popd`; `BranchMerger` + `merge_dir_stacks` erhalten kompatible Verzeichnisstapel über verzweigtes `PWD` und melden inkompatible Alternativen bzw. leeres `popd` als `uncertain`; Tests mit 3 Ordnern in `shell_scan_tests.rs` und `path_id_tests.rs`.

### P2 – Testtiefe
- **R7-05 (`R6-04` Fixture) · Echter `cd -`-Rückkehrbeweis & relative POSIX-Pfade auf Windows:** `path_id_tests.rs` startet in `proj`, prüft `cd ../FreeSibling && touch "$PWD/ok.txt"` als erlaubte Kontrolle, prüft die Rückkehr `cd -` mit spezifischem Ablehnungsgrund und nutzt für alle 3-Ordner-Fälle relative Vorwärtsschrägstrich-Pfade (auch auf Windows ohne Backslash-Verlust im POSIX-Lexer).

---

## Runde 8 (Stand `589258b3`, 2026-12-14)

**Urteil:** `NACHBESSERN` (**0 P0**, 2 P1, 1 P2; statisch bestätigt: `R7-01`, produktives `R7-03`, `R7-04`).

### P1 – konkrete Restliste
- **R8-01 (`R7-02` Zielbindung) · Vorab-Basislinie + Durchreichung bis zum finalen handle-gebundenen Rename:** `guarded_backend_ops.rs` erfasst `Absent` oder die Blattidentität (`observe_dst_leaf`) bereits **vor** `io::copy`, prüft nach `io::copy` frisch dagegen (Abbruch bei Neuentstehung/Verschwinden/Ersatz), verwendet für ursprünglich fehlende Ziele strikt `replace = false` (`no_replace`) und reicht `expected_dst_id` durch `rename_checked_with_expected` bis unmittelbar vor `from.rename(...)` nach allen Policy- und Elternprüfungen durch. `mcp_protect_worker_extra.rs` ergänzt `MockLocalBackend` (`MockReadMode::Hooked` + `OnFirstRead`) für Änderungen **während** `io::copy` (5c Neuentstehung -> `AlreadyExists`, 5d Ersatz -> `Interrupted` + `"ersetzt"`, Ziel unverändert, Stage & Pin bereinigt).
- **R8-02 (`R7-03` Testisolation) · Kein Erben von Prozess-`OLDPWD` in `path_id_tests.rs`:** `eval_posix` nutzt `evaluate_shell_with_env(..., Some(&empty_base), e, ..., None, None)` statt `evaluate_shell`, sodass Fehlfälle unabhängig vom CI-Runner-Environment isoliert sind; explizite Gegenprobe mit gesetztem freiem `OLDPWD` (`cd -` und `$OLDPWD` erlaubt) ergänzt.

### P2 – Testtiefe
- **R8-03 (`R7-05`) · Konkreter Projektbezug UND direkter Schutzgrund:** `path_id_tests.rs` verlangt für die `cd -`-Rückkehr nach `proj` sowohl `"CreativeToolsHub"` als auch `"im geschützten Projekt"` (schließt generische Unklarheitsmeldungen aus).

---

## Runde 9 (Stand `aeea738b`, 2026-12-14) — **FREIGEGEBEN**

- **Unabhängiger Tor-2-Prüfer:** `08eb7caa-3ac6-45f4-84af-487512188241` (`codex` / `gpt-6.3-astra`, Effort `xhigh`, Read-Only-Prüfmodus)
- **Geprüfter Code-Commit:** `aeea738bcf704327ef1f0f998f7884d08886d070` (Parent `589258b3ebd80995aa45c0b3dd1f9c3de4228da9`)
- **Urteil:** **`FREIGEGEBEN`** — alle Befunde aus Runden 1–8 (`T2-01..18`, `R2-1..13`, `R3-01..12`, `R4-01..13`, `R5-01..09`, `R6-01..06`, `R7-01..05`, `R8-01..03`) geschlossen, **0 offene P0/P1/P2** im statischen Vier-Augen-Review.
- **Laufzeitnachweis:** erfolgt anschließend gebündelt über den Remote-CI-Workflow `.github/workflows/project-protect-task.yml` (`linux`, `windows`, `android`) vor dem einmaligen terminalen Remote-Release (`.github/workflows/release.yml`).
