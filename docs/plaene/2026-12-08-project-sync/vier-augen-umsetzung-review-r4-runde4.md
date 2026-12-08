# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 4 – Bereich R4

Bereich R4: Oberflächen und Auslieferung. Dazu gehören:
- das Desktop-Fenster „Projekte“, die Verzweigung des manuellen Laufs und das Ausgangstor;
- die Android-Brückendomäne `project.*`, die Android-Seite „Projekte“ und die Android-Laufverzweigung;
- die Remote-Suite, die Registerzeilen und die Doku.

Meilensteine: M9, M10, M11.

- **Datum:** 2026-12-08.
- **Kandidat:** `main` bei `1d10cb500344515bbfa6abe923f89add05078a17` (lokal, nicht gepusht). `git rev-parse HEAD` gab während der ganzen Prüfung diesen Stand aus.
- **Kandidat der Runde 3:** `413c155691cf7b2df3b16dbe829353f96a85fe11`.
- **Geprüft:**
  - `git diff 413c1556..1d10cb50` für `native/crates/gui/src/app/core/projects_jobs.rs`, `native/crates/gui/src/app/os/shared/sync_exit_gate_task_tests.rs`, `native/crates/mobile/src/mobile/os/shared/domains/project_tests.rs`, `native/test-project-sync-task.py`, die 14 seit `413c1556` geänderten oder neuen Zeilen von `docs/tests/register.tsv` mit Testnamen `project_sync_task_*` oder `project_rules_*`, `docs/TODO.md`, `docs/oberflaechen/project-sync.md`, `fortschritt.md` und `suite-zuordnung.md`;
  - die Commits `05cdf149` und `54ba88dc` (R43-B-01, R23-B-02), `0f5d7e21` (Link-Test, Suite-Docstring) und die Doku-Commits `d9df352f` und `1d10cb50`;
  - unveränderter Code, von dem ein Befund abhängt: `gui/src/app/core/sync_run_state.rs`, `gui/src/app/os/shared/sync_exit_gate.rs`, `engine/src/daemon/os/shared/job_project.rs`, `job_supervisor.rs`, `job.rs`, `catch_up.rs`, `catch_up_attempt.rs`, `catch_up_types.rs`, `live.rs`, `run_loop.rs`.
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Das MCP-Werkzeug `skill_message` stand in dieser Umgebung nicht zur Verfügung: Die Werkzeugsuche nach „skill_message“ und nach „+arbeitsweise skill“ fand kein Werkzeug.
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet.
  - Grundlage sind daher nur der Auftrag `/tmp/aw/t2r4/full_a.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle: Read, `sed`, `grep`, `cat`, `wc`, `awk`, `git diff`, `git show`, `git log`, `git grep`, `git rev-parse`, `git ls-files`, `command -v`, dazu Python-Auswertungen über die Standardeingabe (`python3 -I -`), die nur Quelltext und Doku lesen. Keine Datei außer diesem Protokoll und dem Protokoll von R2 wurde angelegt. Nicht verwendet: `cargo`, `rustc`, Tests, Installationen, Commits, Pushes, Agenten.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check --workspace --all-targets` endete mit Exit 0 und 0 Fehlern unter Linux und für `x86_64-pc-windows-gnu` bei `0f5d7e21` und erneut bei `1d10cb50`; `cargo check -p smart_explorer_engine --tests` unter Linux bei `8337dc56` (2026-12-08);
  - `python3 native/test-register.py` meldet 7356 Tests, jeder registriert;
  - rustfmt wurde auf jede geänderte Rust-Datei angewandt;
  - die Zeilenangaben in `docs/oberflaechen/project-sync.md` wurden per Skript auf `8337dc56` gebracht; der Code bei `8337dc56` gleicht dem bei `1d10cb50`.
- **Kein Test ist gelaufen.** Die Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann. Jede Aussage über Verhalten stammt aus dem Lesen des Codes.
- **Kürzel:**
  - `R nnnn` = Zeile nnnn in `docs/tests/register.tsv`
  - `PS:nnn` = Zeile nnn in `docs/oberflaechen/project-sync.md`, `FS:nnn` = Zeile nnn in `docs/plaene/2026-12-08-project-sync/fortschritt.md`, `SZ:nnn` = Zeile nnn in `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `M/` = `native/crates/mobile/src/mobile/os/shared/domains/`
  - Zeilenangaben gelten für `1d10cb50`.

## Urteil

Urteil: approved

Offen im Bereich R4 nach dieser Runde: P0 = 0, P1 = 0, P2 = 5.
- P2: R4-N-08 (aus Runde 1), R44-N-01, R44-N-02, R44-N-03, R44-N-04.

Begründung:
- R43-B-01 (P1) ist behoben: Der ignorierte Suite-Test des Ausgangstors erwartet jetzt das Verhalten aus A-29.
- R43-N-01 und R43-N-02 sind in A-20 und A-29 dokumentiert.
- Die neuen Befunde betreffen eine falsche Diagnose-Angabe in A-20, eine Zeitlücke im Brückentest, Zeilendrift und zwei Doku-Ungenauigkeiten. Keiner bricht eine Planforderung, keiner verliert Daten.

**Grenze zu R2:** Der P1-Befund R24-B-01 aus dem Protokoll von R2 wirkt auch auf Oberflächen dieses Bereichs.
- Betroffen sind Android „Abgeben“ und „Konflikt lösen“ (`M/project.rs:61`, `submit_as(…, Runner::Android, …)`) und Android-Läufe eines Projekt-Setups (`mobile/src/mobile/os/shared/domains/sync_run_project.rs:41`). Grund: Dort läuft der Dienst samt Takt im App-Prozess (`D/embedded.rs:1-5`).
- Auf dem Desktop laufen „Abgeben“ (`gui/src/app/core/projects_jobs.rs:98`) und „Jetzt“ im Fensterprozess, der keinen Takt hat (Annahme, siehe Offene Fragen Nr. 3). Sie sind dort nicht betroffen.
- Gezählt und bewertet ist der Befund in R2. Seine Behebung in der Engine behebt ihn auch hier; eine Änderung an Desktop oder Android ist dafür nicht nötig.

## 1. Befunde der Runde 3 und von Runde 3 offen gelassene Befunde

| Befund | Ergebnis | Beleg bei `1d10cb50` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R43-B-01 (P1) – ignorierter Suite-Test des Ausgangstors erwartete das alte Verhalten | **behoben** | `gui/src/app/os/shared/sync_exit_gate_task_tests.rs:306-371` (Commit `05cdf149`): `drain_desktop_sync_workers() == 2` (`:328`); Schließen allein bricht nichts ab (`:330-334`); „Abbrechen und schließen“ setzt nur das Signal der Abgabe (`:336-341`); nach dem Ergebnis der Abgabe hält das Tor weiter (`:347-348`), Meldung „Abgeben: abgebrochen“ (`:349-350`), eine Aktion offen (`:351`), `drain == 1` (`:352`); erst nach `Ok("gespeichert")` von „Lesecache speichern“ `ViewportCommand::Close`, `shutdown_prepared`, keine offene Aktion, Meldung „Lesecache speichern: gespeichert“ (`:354-370`). Doc-Kommentar `:298-304` und Modulkommentar `gui/src/app/core/projects_jobs.rs:3-5` nennen das Abwarten jeder Aktion. „Lesecache speichern“ trägt `cancel: None` (`:324`). | R 7304, Suite `project-sync-task`, `#[ignore = "…; Suite project-sync-task"]` (`:305`) | Nr. 1 und Nr. 2 der geforderten Änderung erfüllt. Die Zusicherungen passen zu `sync_run_state.rs:39-48`, `:79-101` und `sync_exit_gate.rs:57-113`: Das haltende Tor holt die Ergebnisse selbst ab, und `open_runs()` sinkt mit jedem Ergebnis. |
| R42-N-04 (P2, Runde 2; in Runde 3 „im Produktcode behoben; Test nicht nachgezogen“) | **behoben** | wie R43-B-01 | R 7304, R 7353 | Test und Zeile stimmen jetzt mit dem Produktcode überein. |
| R43-N-01 (P2) – Wirkung des Sperrfehlers im Hintergrunddienst nicht genannt | **als Abweichung dokumentiert** (A-20) | `FS:98-107`, `PS:352`: Fehlschlag, 300 s ohne erneuten Lauf (`D/job_supervisor.rs:224-235`), Nachhollauf meldet den Fehlschlag (`D/catch_up.rs:317-338`, Zähler `failed` in `D/catch_up_types.rs:34-41`), kein Eintrag im Job-Zustand (`D/job_project.rs:265-271`, `note_once(…, None)`) | – (Doku) | Begründung tragfähig, Wirkung genannt. Der Zusatz „die Ursache steht im Protokoll des Dienstes“ ist falsch (R44-N-01). |
| R43-N-02 (P2) – A-29: Wartezeit bei „Beitreten“/„Mitglied hinzufügen“; verkürzte Bedingung für „Abgeben“ | **als Abweichung dokumentiert** (A-29) | `FS:134-143` und `PS:361` nennen: „Beitreten“ und „Mitglied hinzufügen“ an einem nicht erreichbaren Gerät halten das Schließen, bis der Hintergrund-Worker aufgibt (bis 45 s, Aufruf höchstens 75 s); nach 10 s „Weiter warten“ und „Fenster offen lassen“. `PS:361`: „„Abgeben“ in `Submitting` nur auf dem Hauptgerät und nur bei `submit_interrupted` (A-49)“. | – (Doku) | Beide Punkte der geforderten Änderung erfüllt. Die Werte 45 s und 75 s entsprechen dem Worker (`D/ipc_host.rs:371-401`) und dem Client (`D/ipc_open_client.rs:22`, `OPEN_ANSWER_TIMEOUT` 75 s). |
| R4-N-08 (P2, Runde 1) – Graph-Auffrischung | **offen** | `command -v graphify` findet am 2026-12-08 kein Programm; `FS:402`; `docs/TODO.md:52` nennt das | – | Offen, Grund: Das Werkzeug fehlt für diesen Nutzer. Die M11-Abnahme „Vollauffrischung `graphify-out/`“ bleibt unerfüllt. |
| R4-N-09 (P2, Runde 1) | festgehalten | `gui/src/app/core/state.rs` seit `413c1556` unverändert (`git diff --stat` leer) | – | Keine Änderung verlangt. |

Der Bereich hatte in Runde 3 außer diesen Befunden keine weiteren. R23-B-02 (Grenze R2/R4, Brückentest) ist im Protokoll von R2 bewertet: **behoben**, mit der Einschränkung R44-N-02.

## 2. Neue Befunde

### R44-N-01 (P2) – A-20 nennt das Protokoll des Dienstes als Ort der Ursache eines Sperrfehlers; der Dienst schreibt sie dort nicht hin

**Grundlage:** A-20 (`FS:104-107`, `PS:352`): „die Ursache steht im Protokoll des Dienstes (Tor 2 R43-N-01; `daemon/os/shared/job_project.rs` `run_from_daemon_with`, `job_supervisor.rs` `finish`)“.

**Beleg:**
- `D/job.rs:32-35` gibt einen Projektlauf direkt an `run_from_daemon` weiter. Die Protokollzeile „ran '…'“ (`D/job.rs:275-285`) gilt nur für gewöhnliche Setups.
- `run_from_daemon_with` (`D/job_project.rs:244-292`) macht aus `RunKind::Failed` ein `AttemptOutcome::Failed` mit dem Text (`:272-278`). Geschrieben wird nur `note_once(…, None)` (`:271`). Die einzigen Protokollaufrufe in `job_project.rs` sind `:217` (Status nicht gespeichert), `:290` (Prüfstand) und `:412` (Laufmarke).
- `job_supervisor.rs` `finish` (`:224-235`) setzt die 300-s-Bremse und speichert das Ergebnis, ohne zu protokollieren.
- Der Nachhollauf protokolliert nur „catch-up run N finished: <Zusammenfassung>“ (`D/live.rs:211-213`). Die Zusammenfassung ist eine Zahl wie „1 Job ausgeführt“ (`D/catch_up_attempt.rs:73-82`, `summary`), nicht der Fehlertext.

**Fehlerfall:** Die Sperrdatei `<sync-daten>/locks/project-<id>.lock` lässt sich auf dem Hauptgerät nicht öffnen. Ein Nutzer oder Agent vermisst Hintergrundläufe und sucht nach A-20 im Protokoll des Dienstes. Er findet höchstens „catch-up run 3 finished: 1 Job ausgeführt“, keinen Text „Projektsperre: …“.

**Einstufung P2:** Die Angabe leitet nur die Fehlersuche bei einem seltenen Sperrfehler fehl. Kein Lauf, keine Datei und keine Freigabe hängt davon ab.

**Geforderte Änderung:** Entweder schreibt `run_from_daemon_with` bei `RunKind::Failed` den Text einmal je Änderung ins Protokoll des Dienstes. Oder A-20 sagt an beiden Stellen, dass die Ursache nur ein Desktop-„Jetzt“ oder ein Android-Lauf desselben Setups zeigt („Sync nicht gestartet: Projektsperre: <Fehler>“).

### R44-N-02 (P2) – Der Brückentest der unterbrochenen Abgabe stellt nicht sicher, dass die Abgabe beim Abbruch schon auf die Projektsperre wartet

**Grundlage:** R 7307: „project.submit eines Hauptgeräts, das auf die Projektsperre wartet und abgebrochen wird, lässt den Auftrag Active ohne submit_interrupted“; R23-B-02, geforderte Änderung Nr. 2.

**Beleg:** `native/crates/mobile/src/mobile/os/shared/domains/project_tests.rs:253-267`.
- Der Test hält die Sperre (`:253`) und startet `project.submit` als Aufgabe (`:254-258`).
- `wait_status(&fx, |_| true)` (`:259`) gibt den ersten Status sofort zurück (`:125-136`). Das beweist nicht, dass der Faden der Aufgabe `with_project_lock` schon erreicht hat.
- Danach bricht der Test ab (`:262`) und prüft `end != done` sowie `active` ohne `submit_interrupted` (`:263-267`).
- Bricht die Aufgabe ab, bevor sie die Sperre anfordert, gelten dieselben Zusicherungen. Der Test besteht also in beiden zeitlichen Abläufen und deckt den Fall „wartet auf die Sperre“ nur, wenn der Faden schneller war.

**Fehlerfall:** Eine spätere Änderung lässt `submit_hub` `Submitting` wieder vor dem Warten speichern (der Fehler aus R12-N-01). Ist der Abbruch im Testlauf schneller als der Faden der Aufgabe, bleibt der Test grün.

**Einstufung P2:** Ein Testmangel. Das Produktverhalten stimmt (`P/submit.rs:93-103`, Protokoll R2 Abschnitt 4).

**Geforderte Änderung:** Vor dem Abbruch ein beobachtbares Zeichen abwarten, dass die Abgabe auf die Sperre wartet, zum Beispiel einen Fortschrittstext der Aufgabe oder einen Testhaken in `with_project_lock`. Ob die Aufgabe heute einen solchen Fortschrittstext meldet, habe ich nicht geprüft. Oder die Zeile 7307 sagt, dass der Test den Abbruch vor oder während des Wartens prüft.

### R44-N-03 (P2) – Zeilendrift in `docs/oberflaechen/project-sync.md`: acht Angaben ohne Symbolnamen zeigen auf andere Zeilen

**Grundlage:** Auftrag (Stichprobe von mindestens 20 Angaben); `AGENTS.md` „documentation hygiene“.

**Beleg, Stichprobe:**

Maschinell geprüft habe ich jede Angabe der Form `datei:zeile` mit Symbolnamen in Klammern (`` `:NNN` (`symbol`) ``). 543 von 546 zeigen auf die Zeile mit dem Symbol. Die drei übrigen zeigen auf den Doc-Kommentar oder den Anfang eines Bereichs unmittelbar davor. Von Hand nachgeschlagen, mit Ergebnis „stimmt“:

| Doku | Angabe | Zeile im Quelltext |
|---|---|---|
| `PS:170` | `gui/core/projects_ui.rs:203` | `fn project_list` |
| `PS:170` | `projects_ui.rs:226` | `on_hover_text(format!("Ziel: {goal}"))` |
| `PS:183` | `gui/core/projects_state.rs:78-85` | `ProjectAction::Submit => match state {` |
| `PS:241` | `gui/core/projects_ui_detail.rs:315-318` | Kommentar „Each entry carries its own rule to include it again.“ und Folgezeilen |
| `PS:241` | `project/os/shared/service.rs:232-233` | `ambiguous(&record)`, `warnings.extend(ambiguous.stopped)` |
| `PS:173` | `ProjectApi.kt:254` | `suspend fun join(…)` |
| `PS:183` | `ProjectApi.kt:316` | `suspend fun submit(…) = taskOf("project.submit", …)` |
| `PS:170` | `ProjectsScreen.kt:125` | `items(vm.projects, …) { ProjectCard(…) }` |
| `PS:216` | `ProjectsScreen.kt:198` | `item(key = "open") { OpenCard(…) }` |
| `PS:183` | `ProjectsScreen.kt:355-356` | `OutlinedButton(onClick = onSubmit, enabled = actions.submit)` |
| `PS:241` | `ProjectsScreen.kt:429-430` | Kommentar „Each entry carries its own rule …“ und Folgezeile |
| `PS:216` | `ProjectsViewModel.kt:189` | `fun openView()` |
| `PS:172` | `ProjectsViewModel.kt:223` | `fun create(name, folder, workFolders)` |
| `PS:180` | `ProjectsViewModel.kt:254` | `fun setCacheMinutes(minutes: Int)` |
| `PS:141` | `tick.rs:77` | `fn hub_tick(` |
| `PS:141` | `tick.rs:90-100` | `if slow {` und das Entfernen grundloser Marken |
| `PS:141` | `tick.rs:178` | `fn relocate_member(` |
| `PS:141` | `tick.rs:208` | `fn confirm_member(` |
| `PS:141` | `member_open.rs:23` | `pub fn open_within(` |
| `PS:142` | `tick.rs:330`, `:394` | `fn member_tick(`, `fn watch_heartbeat(` |
| `PS:142` | `member_reply.rs:34` | `poll` |

Dazu habe ich die übrigen Angaben auf `gui/core/…`, auf Kotlin-Dateien und auf `tick.rs` überflogen, 140 Angaben insgesamt; außer `tick.rs:299-302` (unten) stimmten sie.

**Falsch, alle ohne Symbolnamen in Klammern:**

| Doku | Angabe | zeigt bei `1d10cb50` auf | richtig |
|---|---|---|---|
| `PS:142` (Takt auf einem Mitglied) | `tick.rs:299-302` | `answer_waiting` (`let reply = work.replies.get(…)`) | `:340-345` (Freigabeprüfung `share_check::tick_note`) |
| `PS:33` (Lebenszeichen) | `tick.rs:123` | `read_member` in der Mitgliederschleife | `:113` (`publish_heartbeat`), Prüfung der gemeinsamen Datei `:114` |
| `PS:117` (`submit` Hauptgerät) | `pair_gate.rs:160` | `.unwrap_or_default();` | `:161-163` (Text „eingefroren: Gerät …“) |
| `PS:61` (`Idle`, `Conflicts`) | `pair_gate.rs:272-287` | Bereich beginnt bei `retain` | `:274-289` |
| `PS:118` (`submit` Mitglied) | `submit.rs:351`, `:362` | `};`, `},` | `:372` (`wait_for`), `:383` („Abgabe angenommen, Ergebnis folgt“) |
| `PS:145` (Lauf eines Projekt-Setups) | `pair_gate.rs:83`, `:122` | `if remember && …`, `}` | `:84`, `:124` (je „nicht lesbar – übersprungen“) |
| `PS:132` (`cleanup`) | `cleanup.rs:266-270`, `:426` | `pairs: &pairs,` bis `let marks =`, `};` | `:258-262` (`all_known`), `:418` (`if !known.all_known`) |
| `PS:27` (Verwaltetes Sync-Setup) | `jobs.rs:101-107`, `:139` | eine Zeile zu tief | `:100-106`, `:138` (`job.enabled = current.enabled`) |

`cleanup.rs` und `jobs.rs` gehören zu R1, die Angaben stehen aber in dieser Doku.

**Einstufung P2:** Zeilendrift (Auftrag: P2).

**Geforderte Änderung:** Die acht Angaben berichtigen. Angaben ohne Symbolnamen in die maschinelle Prüfung aufnehmen, etwa mit einem Symbolnamen je Angabe.

### R44-N-04 (P2) – Zwei Doku-Ungenauigkeiten in den Nacharbeits-Tabellen

**Beleg:**
1. **Doppelte Zeile.** `FS:374` steht in der Tabelle „Tor-2-Nacharbeit Runde 2“ (`FS:349-375`) und ist eine Kopie der Zeile „Eigenbefund nach Runde 3 (Mitgliedsseite von R23-B-01)“ aus der Tabelle der Runde 3 (`FS:401`). Ein Befund nach Runde 3 gehört nicht in die Tabelle der Runde 2.
2. **„Geänderter Test“ mit unverändertem Körper.** `SZ:461` führt `project_sync_task_tick_takes_a_changed_lock_id_in_every_pass` unter „Geänderte Tests“ mit „(Kennung nach gültigem Lesen, R23-B-01)“. `git diff 413c1556..1d10cb50 -- native/crates/engine/src/project/os/shared/tick_tests.rs` ändert nur die Sichtbarkeit von `publish_beat` (`:393`). Der Test (`tick_tests.rs:146-201`) ist unverändert und prüft „nach gültigem Lesen“ nicht. Geändert ist nur R 7346 (R24-N-02 im Protokoll von R2).

**Fehlerfall:** Wer nach `suite-zuordnung.md` prüft, ob die Einschränkung „nur nach gültigem Lesen“ getestet ist, hält sie für getestet.

**Einstufung P2:** Doku-Ungenauigkeit ohne Folge für Läufe oder Daten.

**Geforderte Änderung:** `FS:374` streichen. `SZ:461` nennt den Test unter „geänderte Registerzeilen“, oder der Test bekommt den Fall eines nicht gelesenen Mitglieds (R24-N-02).

## 3. Geänderte Dateien des Bereichs

| Datei | Änderung seit `413c1556` | Ergebnis |
|---|---|---|
| `native/crates/gui/src/app/core/projects_jobs.rs` | nur Modulkommentar `:3-5` | stimmt mit `sync_run_state.rs:39-48`, `:79-101` überein |
| `native/crates/gui/src/app/os/shared/sync_exit_gate_task_tests.rs` | Test `:298-371` neu gefasst | R43-B-01 behoben (Abschnitt 1) |
| `native/crates/mobile/src/mobile/os/shared/domains/project_tests.rs` | Test `:242-310` neu gefasst | R23-B-02 behoben (Protokoll R2); R44-N-02 |
| `native/test-project-sync-task.py` | nur der Docstring von `stage_ignored` (`:268-271`) nennt das Link-Recht unter Windows | Der Code des Schritts ist unverändert. Er findet die ignorierten Tests selbst (`speed.list_tests(…, ignored=True)`), also auch den neunten. |

Ignoriert für die Suite sind genau 9 Tests mit `#[ignore = "…; Suite project-sync-task"]`, jeder mit Präfix `project_sync_task_` (gezählt mit `git grep` am Kandidaten):
1. `D/project_tick_tests.rs:176` `project_sync_task_running_request_keeps_auto_update_from_idle`
2. `D/project_tick_tests.rs:212` `project_sync_task_service_stop_cancels_and_joins_both_project_threads`
3. `engine/src/project/os/shared/host_gate_lock_tests.rs:301` `project_sync_task_host_gate_keeps_its_project_list_until_a_conf_file_changes`
4. `engine/src/project/os/shared/service_status_tests.rs:56` `project_sync_task_status_and_start_follow_the_own_service`
5. `engine/src/project/os/shared/tick_tests.rs:50` `project_sync_task_hub_tick_keeps_member_marks_by_the_sequence_rule`
6. `engine/src/share/core/fs_guard_gate_task_tests.rs:404` `project_sync_task_host_prefilter_keeps_a_linked_work_folder`
7. `engine/src/share/core/fs_guard_gate_wire_tests.rs:128` `project_sync_task_wire_range_stage_accepted_before_start_writes_no_further`
8. `engine/src/share/core/fs_guard_gate_wire_tests.rs:155` `project_sync_task_wire_capabilities_unchanged_while_frozen`
9. `gui/src/app/os/shared/sync_exit_gate_task_tests.rs:305` `project_sync_task_close_waits_for_cancelled_project_action`

Das passt zu `SZ:470-472` („jetzt 9 Tests“). `SZ:56` nennt „Stand Runde 2: 8 Tests“; das ist als Stand der Runde 2 gekennzeichnet und damit nicht falsch.

Der Link-Test (Nr. 6, R 7282) scheitert jetzt ohne Link-Recht (`fs_guard_gate_task_tests.rs:412-414`), statt ohne seine Aussage zu bestehen. Unter Windows legt `create_directory_link` einen symbolischen Ordnerlink an (`share/os/windows/fs_path_adapter.rs:114`, `symlink_dir`). Er besteht im Job `functional` unter `windows-2025` nur, wenn der Läufer `SeCreateSymbolicLinkPrivilege` hat (Annahme, siehe Offene Fragen Nr. 1).

`.github/workflows/project-sync-task.yml` ist seit `413c1556` unverändert (`git diff --stat` leer).

## 4. Neue und geänderte Tests gegen ihre Registerzeile

Seit `413c1556` sind 14 Registerzeilen geändert oder neu. Für jede gilt:
- Datei und Testname der Zeile stimmen mit dem Fundort im Quelltext überein.
- Es gibt genau eine Zeile je Test.
- Die Suite-Spalte ist genau dann `project-sync-task`, wenn der Test `#[ignore = "…; Suite project-sync-task"]` trägt.

Inhaltlich bewertet habe ich die Zeilen, deren Tests in R2 oder R4 liegen. Die Zeilen 7180, 7256, 7343, 7351, 7352 und 7355 gehören zu R1 und R3; von ihnen habe ich nur die drei Punkte oben geprüft.

| Zeile | Test | Suite | Prüft der Test, was die Zeile behauptet? |
|---|---|---|---|
| R 7304 | `sync_exit_gate_task_tests.rs:306` `project_sync_task_close_waits_for_cancelled_project_action` | project-sync-task | ja: zwei offene Aufgaben (`:327-328`), Tor hält und `prepare_for_exit` scheitert (`:330`, `:339-341`), Schließen allein bricht nichts ab (`:331-334`), Abbruchsignal nur der Abgabe (`:336-338`, `:324`), beide Ergebnisse holt das haltende Tor (`:343-370`), offen nach dem Ergebnis der Abgabe (`:347-352`), Schließen erst nach „Lesecache speichern“ (`:354-370`) |
| R 7307 | `project_tests.rs:243` `project_sync_task_bridge_status_reports_an_interrupted_submit` | crates-task | teilweise: alle Zusicherungen stimmen mit der Zeile überein; der Zustand „wartet auf die Projektsperre“ ist nicht sichergestellt (R44-N-02). Der Linux-Hinweis der Zeile stimmt (`mobile/src/lib.rs:12`). |
| R 7282 | `fs_guard_gate_task_tests.rs:405` `project_sync_task_host_prefilter_keeps_a_linked_work_folder` | project-sync-task | ja: Link angelegt oder Panik mit Text (`:412-414`); Schreiben durch den Link und am Ziel bei `Active` abgelehnt, Ziel unverändert (`:419-421`); daneben frei (`:417-418`, `:422`). |
| R 7341 | `submit_flow_tests.rs:427` | crates-task | ja (Protokoll R2, Abschnitt 5) |
| R 7346 | `tick_tests.rs:146` | crates-task | teilweise (R24-N-02 im Protokoll R2; R44-N-04 Nr. 2) |
| R 7349 | `D/project_tick_tests.rs:107` | crates-task | ja (Protokoll R2, Abschnitt 1) |
| R 7356 | `member_open_tests.rs:8` | crates-task | ja (Protokoll R2, Abschnitt 5) |
| R 7357 | `tick_member_tests.rs:15` | crates-task | ja (Protokoll R2, Abschnitt 5) |

Kein Test ist gelaufen. „ja“ heißt nur, dass die Zusicherungen im Testcode die Behauptung der Zeile abdecken.

## 5. Abweichungen und Doku des Bereichs

| Stelle | Ergebnis |
|---|---|
| A-20 (`FS:98-107`, `PS:352`) | Begründung tragfähig. Wirkung für Desktop, Android und Dienst genannt. Ein falscher Zusatz zum Protokoll des Dienstes (R44-N-01). |
| A-29 (`FS:134-143`, `PS:361`) | Begründung tragfähig: Ein Prozessende zwischen zwei Schritten einer der acht Aktionen ohne Abbruchsignal kann einen Teilzustand hinterlassen. Die Wirkung ist samt Wartezeit und Abhilfe genannt. Code: `projects_state.rs:427-437`, `sync_run_state.rs:39-48`, `:79-101`, `sync_exit_gate.rs:57-113`. |
| `PS:3` | nennt A-01 bis A-53, Fassung 8 des Plans; stimmt mit `FS` überein (A-53 bei `FS:269`). |
| `docs/TODO.md:52` (PROJECT-SYNC) | stimmt: Runde 3 mit den Urteilen R1 und R3 `approved`, R2 `revisions` (R23-B-01, R23-B-02), R4 `revisions` (R43-B-01); Nacharbeit `05cdf149`, `54ba88dc`, `0f5d7e21`; Eigenbefund `8337dc56`; offen: Tor 2 Runde 4, Push, Remote-Suite, Release; A-01 bis A-53; `graphify` fehlt. |
| `SZ:453-476` (Nachtrag Runde 3) | Neue Tests 7355 und 7356, Eigenbefund 7357, geänderte Tests, 9 ignorierte Tests: stimmen mit Register und Quelltext überein, außer `SZ:461` (R44-N-04 Nr. 2). |
| `FS:377-402` (Tabelle „Tor-2-Nacharbeit Runde 3“) | Zeilen R43-B-01, R43-N-01, R43-N-02, R12-N-07, R4-N-08 stimmen. Die Zeile R43-B-01 nennt nur `05cdf149`; der Modulkommentar `projects_jobs.rs:3-5` kam mit `54ba88dc`. Die doppelte Zeile `FS:374` steht in der Tabelle der Runde 2 (R44-N-04 Nr. 1). |
| `PS` Zeilenangaben | Stichprobe in R44-N-03 |

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit, Projektregeln

- **Produktcode des Bereichs:** Seit `413c1556` hat sich in Desktop und Android nur ein Kommentar geändert (`projects_jobs.rs:3-5`). Desktop-Fenster, Ausgangstor, Brücke, Android-Seite und Android-Laufverzweigung verhalten sich wie in Runde 3.
- **Regressionen:** keine im Bereich. Gespeicherte Bedeutungen, Läufe, Wiederholungen, Abbruch, Rechte, Sicherungen und Konfliktkopien sind auf den Oberflächen unverändert. Android ist von R24-B-01 betroffen (Grenze zu R2, oben).
- **Sperrreihenfolge:** keine geänderte Sperre im Bereich.
- **Schichten und `core/`:** Die Tests liegen in `gui/src/app/os/shared/` und `mobile/…/domains/` und nutzen nur Module derselben Crate oder tieferer Crates. Kein `core/` geändert.
- **`unwrap`/`expect`/`panic!`:** Neue Vorkommen nur in Tests. Der Produktcode des Bereichs hat keine geänderte Zeile außer dem Kommentar.
- **Dateigröße:**

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `projects_jobs.rs` | 210 | 8356 |
  | `sync_exit_gate_task_tests.rs` | 371 | 13811 |
  | `project_tests.rs` (mobile) | 310 | 12189 |
  | `native/test-project-sync-task.py` (kein Rust) | 384 | 19783 |

- **Register:** Jeder neue oder geänderte Test `project_sync_task_*` hat genau eine Zeile (Abschnitt 4).

## 7. Offene Fragen

1. **Annahme zum Link-Recht:** Der Läufer `windows-2025` von GitHub hat `SeCreateSymbolicLinkPrivilege`, weil er als Administrator mit erhöhten Rechten läuft. Nicht geprüft: Die Suite lief nicht. Fehlt das Recht, scheitert R 7282 im Schritt `ignored` und damit der Job `functional` unter Windows.
2. **Nicht geprüft:** ob eine Brückenaufgabe `project.submit` beim Warten auf die Projektsperre einen eigenen Fortschrittstext meldet. Davon hängt die einfachste Behebung von R44-N-02 ab.
3. **Annahme zur Plattform:** Das Desktop-Fenster beherbergt keinen Dienst und keinen Projekt-Takt. Grundlage: `D/embedded.rs:1-5` nennt den eingebetteten Dienst nur für Android. Davon hängt ab, dass R24-B-01 Desktop-„Abgeben“ und „Jetzt“ nicht trifft.
4. **Kein Test ist gelaufen.** Ob R 7304, R 7307 und R 7282 auf den Läufern bestehen, zeigt erst die Remote-Suite.

## 8. Gelesene Dateien

- **Auftrag:** `/tmp/aw/t2r4/full_a.md`.
- **Planung und Doku:**
  - unter `docs/plaene/2026-12-08-project-sync/`:
    - `vier-augen-umsetzung-review-r4-runde3.md` (ganz);
    - `vier-augen-umsetzung-review-r2-runde3.md` (ganz);
    - `fortschritt.md` (Zeilen 95-145, 170-280, 330-410);
    - `suite-zuordnung.md` (Zeilen 52-62, 453-476, Suchtreffer Zeile 208);
    - `plan.md` (Ausschnitte, siehe Protokoll R2).
  - `docs/oberflaechen/project-sync.md`: Zeilen 3, 27, 33, 61, 117, 118, 132, 141, 142, 145, 170, 172, 173, 180, 183, 216, 241, 352, 361; maschinelle Prüfung aller Angaben mit Symbolnamen.
  - `docs/TODO.md` (Zeile 52, Diff).
  - `docs/tests/register.tsv` (Diff seit `413c1556`, die 14 Zeilen aus Abschnitt 4).
  - `AGENTS.md` (im Kontext).
  - Nicht gelesen: `vier-augen-plan-review-7.md` §7, `docs/superpowers/plans/2026-09-25-android-apk/api.md`. Die Änderungen dieser Runde berühren die Brückenverträge nicht: Die Brückendomäne `M/project.rs` ist seit `413c1556` unverändert.
- **Desktop:**
  - `native/crates/gui/src/app/core/projects_jobs.rs` (Diff, Zeile 98);
  - `native/crates/gui/src/app/os/shared/sync_exit_gate_task_tests.rs` (Zeilen 296-371);
  - `native/crates/gui/src/app/core/sync_run_state.rs` (39-48, 79-101);
  - `native/crates/gui/src/app/os/shared/sync_exit_gate.rs` (57-113);
  - `native/crates/gui/src/app/core/projects_state.rs` (Zeilen 78, 427);
  - `native/crates/gui/src/app/core/projects_ui.rs` (Zeilen 203, 226);
  - `native/crates/gui/src/app/core/projects_ui_detail.rs` (Zeile 315).
- **Mobile:**
  - `native/crates/mobile/src/mobile/os/shared/domains/project_tests.rs` (100-150, 236-310);
  - `native/crates/mobile/src/mobile/os/shared/domains/project.rs` (Suchtreffer);
  - Kotlin `ProjectApi.kt`, `ProjectsScreen.kt`, `ProjectsViewModel.kt` (die Zeilen der Stichprobe).
- **Engine:**
  - `D/`: `job_project.rs` (120-357, 400-415), `job_supervisor.rs` (190-300), `job.rs` (25-50, 268-295), `catch_up.rs` (190-215, 312-372), `catch_up_attempt.rs` (60-90), `catch_up_types.rs` (34-41), `live.rs` (195-216), `run_loop.rs` (255-410), `embedded.rs` (1-30), `ipc_host.rs` (340-420), `ipc_open_client.rs` (1-140);
  - `engine/src/project/os/shared/`: `tick.rs`, `pair_gate.rs`, `submit.rs`, `cleanup.rs` (255-270, 410-430), `jobs.rs` (95-142), `service.rs` (226-236), `tick_tests.rs` (Diff), alles für die Stichprobe;
  - `engine/src/share/core/fs_guard_gate_task_tests.rs` (396-421), `engine/src/share/os/windows/fs_path_adapter.rs` (Zeile 114).
- **Suite:** `native/test-project-sync-task.py` (Diff, `stage_ignored`).
- **Geschriebene Dateien:** dieses Protokoll und `vier-augen-umsetzung-review-r2-runde4.md`.
