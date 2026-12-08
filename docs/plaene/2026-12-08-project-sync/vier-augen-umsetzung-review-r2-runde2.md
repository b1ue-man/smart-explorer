# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 2 – Bereich R2

Bereich R2: Arbeitsaufträge und Abgleich. Dazu gehören:
- Anlegen, Beitreten, Mitglieder, Austritt und Aufräumen;
- Start Work mit Einfrieren und Paarmarken;
- Submit Work, Konflikte und `resolve`;
- Mitgliedsanfragen und Antworten;
- Projekt-Takt und Projektläufe im Dienst;
- bisync-Regeln `keep`/fest und eingefrorene Paare;
- Speicherung der Sync-Setups.

Meilensteine: M4, M5. Statuswarnungen: W-1 bis W-8, soweit sie in diesen Dateien liegen.

- **Datum:** 2026-12-08.
- **Kandidat:** `main` bei `3837426b140fb1fcad2de7adbbc297a1a0631cc5` (lokal, nicht gepusht).
- **Kandidat der Runde 1:** `35732f0c4ba01b0a1c2b179d599e8a33ced30b0b`.
- **Geprüft:** `git diff 35732f0c..3837426b` im Lesebereich des Auftrags und der Code bei `3837426b`.
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5, delegierte Prüfung.
- **Arbeitsweise:** Das MCP-Werkzeug `skill_message` stand in dieser Umgebung nicht als aufrufbares Werkzeug zur Verfügung. Es wurde nicht aufgerufen, und der Lader `adapter.mjs read` wurde nicht ausgeführt.
- **Mittel:** nur lesende Befehle, nämlich Read, `sed`, `grep`, `awk`, `wc`, `git diff`, `git show`, `git log`, `git grep` und `git rev-parse`. Nicht verwendet: `cargo`, `rustc`, Tests, Installationen, Commits, Pushes, Agenten.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check --workspace --all-targets` bei `3837426b` endete mit Exit 0 und 0 Fehlern unter Linux und `x86_64-pc-windows-gnu` (2026-12-08);
  - `python3 native/test-register.py` meldet jeden Test als registriert;
  - rustfmt wurde auf jede geänderte Rust-Datei angewandt.
- **Kein Test ist gelaufen.** Die entfernte Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann. Jede Aussage über Verhalten in diesem Protokoll stammt aus dem Lesen des Codes. Kein Testergebnis belegt sie.
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `T/` = `native/crates/transfer/src/`
  - Zeilenangaben gelten für `3837426b`.

## Urteil

**Urteil: approved**

Offen im Bereich R2 nach dieser Runde: P0 = 0, P1 = 0, P2 = 7. Die sieben P2-Befunde sind R2-B-02 (Rest), R22-B-01, R22-N-01, R22-N-02, R22-N-03, R22-N-04 und R22-N-05.

Begründung:
- Jeder Befund der Runde 1 ist behoben oder als Abweichung begründet.
- Die neuen Befunde betreffen:
  - Beschreibungen, die dem Code widersprechen oder eine Folge auslassen (R22-B-01, R22-N-02, R22-N-03);
  - zwei seltene Zustände mit Rückweg (R22-N-01 über `project cleanup`; R22-N-04, bei dem die Anfrage offen bleibt);
  - Testaussagen (R22-N-05).
- Die Einstufung jedes Befunds steht in seinem Abschnitt.

## 1. Befunde der Runde 1

| Befund | Ergebnis | Beleg bei `3837426b` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R2-B-01 Kennungswechsel eines Hauptgerät-Paars in der Bestätigung überschrieben | **behoben**; Rest (N7-03 Nr. 8) als A-48 dokumentiert | `P/freeze.rs:186-197` `move_pair`, `:201-206` `moved_to`, `:211-217` `follow_lock_ids`, `:221-227` `needs_confirm`, `:231-240` `finish_move`, `:262-311` `confirm_locked` (Mitnahme der Marke `:272-287`: erst Marke unter der neuen Kennung aus der alten kopieren, dann umziehen; ohne Marke `pending` mit „Paarkennung gewechselt – `project start` erneut aufrufen“); `P/start.rs:217` `follow_lock_ids`, `:219` `bind_starting`, `:239` `probed_ids`, `:256-268` Bestätigung nur bei gleicher Kennung mit `finish_move`; `P/work.rs:73` und `P/tick.rs:120` `needs_confirm` | `P/work_tests.rs:171` `project_sync_task_hub_pair_confirms_only_under_its_current_lock_id` (7295); `P/start_tests.rs:166` `project_sync_task_joining_start_moves_pairs_to_the_current_lock_id` (7296) | Kein Weg bestätigt mehr ein Paar unter einer Kennung, die von `lock_ids` abweicht. Die Begründung von A-48 trägt: jede Schreibprüfung müsste sonst beide Endpunkte jedes Paars auflösen. A-48 beschreibt aber den Weg der Neubildung falsch und nennt die Folge nicht, siehe R22-B-01. Die Zwischenkennung behandelt R22-N-01. |
| R2-B-02 lokaler Mitgliedsort umgeht den Share-Host des Mitglieds | **als A-39 dokumentiert**; Rest **offen** (P2) | `P/members_place.rs:50` (`Spot::Local`), `P/members_join.rs:256`. `git grep` bei `3837426b` findet keine Warnung in `status` für einen lokalen, UNC- oder Netzlaufwerksort. | kein Test (keine Codeänderung) | Die Begründung trägt: Tests von Engine, CLI und Oberflächen nutzen lokale Orte, und ein Nutzer darf ein direkt erreichbares Laufwerk wählen. Die Folge für Nutzer und Agenten steht in `fortschritt.md:163-166` und `docs/oberflaechen/project-sync.md:384`. Offen ist die in Runde 1 verlangte Warnung in `status` für ein solches Mitglied. Ein Agent auf X erfährt die Grenze nur aus der Doku, nicht aus `project status`. |
| R2-B-03 Beenden des Dienstes verliert einen beginnenden Lauf | **behoben** | `D/project_tick.rs:33` `set_permitted` (SeqCst), `:101` `stop_and_join`, `:196` Aufruf und `:214-221` `begin_run`: setzt den Abbruch zurück, liest danach `stop`, setzt bei `stop` den Abbruch wieder und liest `permitted` nach dem Zurücksetzen, alles `SeqCst` | `D/project_tick_tests.rs:25` `project_sync_task_run_start_keeps_stop_and_permission_signals` (7286) | Ein Beenden oder ein Erlaubnisentzug vor dem Zurücksetzen wird gesehen. Ein Signal nach dem Zurücksetzen lässt den Abbruch gesetzt. Der Test prüft beide Reihenfolgen an `begin_run`. |
| R2-B-04 nicht gespeichertes Ergebnis anders als `run_for` | **behoben** | `D/job_project_run.rs:133-141` (`persist_as`, dann `recorded_outcome`), `:142-144` eigene Schreibvorgänge nur bei `Success` und `Runner::Daemon`, `:201-210` `recorded_outcome` (dieselbe Meldung wie `run_for`, `D/job.rs:67-70`); `last_verify` nur bei `Success` (`D/job_project.rs:267-279`) | `D/job_project_run_tests.rs:5` `project_sync_task_unstored_result_fails_like_run_for` (7287) | Das Verhalten ist behoben. Der Test prüft nur `recorded_outcome`, nicht die in der Zeile genannten Folgen, siehe R22-N-05 (a). |
| R2-B-05 ruhiges Überspringen schreibt eine Protokollzeile | **behoben** | `D/job_project.rs:180-210` `note_once` mit `record_quiet_attempt` (`:203`); `T/syncjobs/os/shared/job_state_store.rs:240` (`update_job_state(apply_attempt)` ohne `job_log_line`) | `D/job_project_tests.rs:24` `project_sync_task_quiet_skip_writes_status_without_log_line` (7288; Prüfung des Job-Protokolls `:75-80`) | Die Zeile ist erfüllt. |
| R2-B-06 Doku der Abweichungen veraltet und nicht im Kandidaten | **behoben** | `docs/oberflaechen/project-sync.md` ist committet: W-4 `:373`, A-11 `:346`, A-39 `:384` | entfällt (Doku) | Ein Rest wurde in R22-N-03 aufgenommen: Kopfzeile `:3` nennt „`A-01` bis `A-38`“, Überschrift `:380` „A-39 bis A-51“. |
| R2-B-07 abgebrochene Abgabe nennt fehlende Paare nicht | **behoben** | `P/requests.rs:46-49` (Abbruch führt zu `not_reached` statt zum Abbruch der Schleife), `:72-91` `not_reached`, `:93-116` `submit_result` (abgebrochen und nicht ok ergibt `waiting`), `:231-236`, `:248-267` (Quittung `last_request_id` nur ohne `waiting`); `P/submit.rs:25` `HUB_SUBMIT_CUT`, `:113-126`, `:141-149`, `:176` | `P/submit_tests.rs:154` `project_sync_task_cancelled_submit_names_unreached_pairs_and_stays_open` (7297) | Das Verhalten ist behoben. Der Mitgliedsteil der Zeile („wird nicht quittiert“) läuft im Test nicht über `requests::execute`, siehe R22-N-05 (c). |
| R2-N-01 Texterkennung „Eingefroren“ für jedes Setup | **als A-40 dokumentiert** | `fortschritt.md:167-169`, `project-sync.md:385` | entfällt | Die Begründung trägt: ein eigenes Kennzeichen verlangte einen neuen Fehlerweg vom Share-Client bis `Outcome`. Die Folge ist genannt: `Cancelled` ohne Rückstellung, auch bei gewöhnlichen Setups. |
| R2-N-02 vom Host abgelehnte gewöhnliche Setups ohne Rückstellung | **als A-41 dokumentiert** | `fortschritt.md:170-171`, `project-sync.md:386` | entfällt | Die Begründung trägt (plan-konform nach B3-03/B7-04). Die Folge ist genannt: das Setup läuft bei jedem Auslöser erneut, solange das Mitglied arbeitet. |
| R2-N-03 unlesbarer Markenordner sperrt jede Paarsperre | **als A-42 dokumentiert** | `fortschritt.md:172`, `project-sync.md:387` | entfällt | Die Begründung trägt (sicherer Ausfall). Folge und Abhilfe sind genannt: die Rechte des Ordners beheben. |
| R2-N-04 gleichzeitiges Lesen meldet „ungültige Projektdatei“ | **behoben** | `P/member_state.rs:214-245` `record_seen`: eine gleiche oder unter der Sperre kleinere Folgenummer ändert nichts. Eine schon beim Lesen kleinere Datei wird weiter abgelehnt (`P/shared_files.rs:248-258`). | `P/member_state_tests.rs:200` `project_smaller_sequence_number_under_the_lock_keeps_the_last_state` (7193, geändert) | Die Zeile ist erfüllt. |
| R2-N-05 `remove_member` entfernt die Marke auch für Nutzer-Setups | **als A-43 dokumentiert** | `fortschritt.md:173-174`, `project-sync.md:388` | entfällt | Die Begründung trägt, und die Folge ist genannt. Die Doku lässt offen, ob `project cleanup` den verwaisten Job-Zustand entfernt („nicht nachgelesen“). Der Code beantwortet das (er entfernt ihn nicht), siehe R22-N-02. |
| R2-N-06 A-17 schwächt die Signaturregel | **behoben** | `P/resolve_course.rs:87-91`: Ablehnung „… wurde seit der Abgabe geändert – der Konflikt ist aufgefrischt: Datei neu lesen, dann erneut `project resolve`“ | `P/resolve_tests.rs:250` in `project_sync_task_resolve_refuses_changed_loser_large_both_and_running_order` (7231) prüft nur „wurde seit der Abgabe geändert“ | Der Hinweis steht im Code, aber kein Test sichert ihn, siehe R22-N-05 (d). |

## 2. Neue Befunde

### R22-B-01 (P2) – A-48 beschreibt die Neubildung der Paarkennung falsch; die Folge für Schreiber unter der neuen Kennung fehlt

**Grundlage:**
- Plan C4 „Kennung der Marke (B3-09)“, `plan.md:325-334`: „Der Takt bildet die Kennung in jedem Durchgang neu“.
- Tor-1-Auflage N7-03 Nr. 8, `plan.md:1172`.
- A-48 in `fortschritt.md:182-188` und `project-sync.md:393`.

**Was A-48 behauptet:**
- `fortschritt.md:184-185`: neu gebildet wird die Kennung „in jedem Lauf eines verwalteten Setups (`job_project_run.rs` schreibt `lock_ids` vor dem Mitgliedstor) und in einem beitretenden `start`“.
- `project-sync.md:393`: `status`, Schreibprüfung und Takt bemerken den Wechsel erst, „wenn ein Lauf dieses Setups oder ein beitretender `start` die neue Kennung … geschrieben hat“. Und: „Bis dahin gilt die Marke unter der alten Kennung.“

**Was der Code tut:**
- Während des eigenen Auftrags des Hauptgeräts (`WorkState::Active`) endet jeder Lauf eines verwalteten Setups bei `D/job_project_run.rs:32-36` (`own_order_text`, `RunKind::Frozen`). Das liegt vor dem Schreiben von `lock_ids` bei `:47-52`. Ein Lauf bildet die Kennung also nur außerhalb eines Auftrags neu, wo keine Marke `hub` liegt.
- Während eines Auftrags gibt es genau zwei Wege, die Kennung neu zu bilden:
  - der langsame Schritt des Takts, `P/tick.rs:86-98` (`freeze::current_lock_ids`, `relocate_locked`). Er läuft nur jeden zwölften Durchgang (`D/project_tick.rs:17` `SLOW_EVERY = 12`, `:140` `pass % SLOW_EVERY == 0`). Bei einem Takt von 5 s (`:16`) heißt das alle 60 s, und nur bei laufendem Dienst.
  - ein beitretendes `start` (`P/start.rs:182`, `:199`, `:217`).
- Der Plan verlangt „in jedem Durchgang“. Die 60 s sind nirgends als Abweichung genannt, und A-48 führt den Takt nur als Folgenden.

**Fehlerfall:**
1. Hauptgerät H hat einen Auftrag gestartet. Paar P (Arbeitsordner `src` mit Mitglied X) ist `confirmed`, die Marke `hub` liegt unter Kennung A.
2. Danach wird der Endpunkt von X anders aufgelöst (anderer Kontaktweg, andere Backend-Identität). Die aktuelle Kennung ist jetzt B.
3. Bis zum nächsten langsamen Takt-Schritt liegt unter B keine Marke. Mit laufendem Dienst dauert das bis zu 60 s. Ohne laufenden Dienst dauert es bis zum nächsten `project start` auf H, also möglicherweise den ganzen Auftrag.
4. In dieser Zeit wird ein Schreiber, der die Paarsperre unter B nimmt, nicht als eingefroren abgelehnt. Er schreibt in den Arbeitsordner, in dem der Agent auf H arbeitet. Solche Schreiber sind:
   - das Konfliktfenster;
   - die Versionswiederherstellung;
   - „Datei synchronisieren“;
   - ein Nutzer-Setup mit denselben beiden Wurzeln (Reichweite N3-02, `plan.md:333-334`).
5. A-48 sagt Nutzern und Agenten nur „Bis dahin gilt die Marke unter der alten Kennung“. Dass diese Marke die genannten Schreiber nicht aufhält, steht dort nicht.

**Einstufung P2:**
- Der Fall setzt einen Kennungswechsel während eines Auftrags voraus.
- Die Läufe der verwalteten Setups des Projekts bleiben angehalten (`D/job_project_run.rs:32-36`).
- Die übrigen Schreiber sind Handlungen des Nutzers oder Läufe seiner eigenen Setups.
- Mit laufendem Dienst ist das Fenster höchstens 60 s plus ein Durchgang lang.

**Geforderte Änderung:** A-48 in `fortschritt.md:182-188` und `project-sync.md:393` berichtigen:
1. Während eines Auftrags bildet nur der 60-s-Schritt des Takts (bei laufendem Dienst) oder ein beitretendes `start` die Kennung neu, kein Lauf.
2. Die Abweichung vom Plan („in jedem Durchgang“) mit Begründung nennen.
3. Die Folge nennen: bis dahin schützt die Marke unter der alten Kennung nicht gegen die vier genannten Schreiber unter der neuen Kennung. Abhilfe für Agenten: nach einem Wechsel des Kontaktwegs eines Mitglieds `project start` erneut aufrufen.

Alternative: der Takt bildet die Kennung in jedem Durchgang, wie der Plan es verlangt. Ob das pro Durchgang eine Share-Verbindung öffnet, ist offen (Frage 2 in Abschnitt 8).

### R22-N-01 (P2) – Die Marke `hub` unter einer Zwischenkennung bleibt liegen

**Grundlage:** Plan C4 „Kennung der Marke“: der Takt „entfernt die alte erst, wenn die Bestätigung unter der neuen vorliegt“.

**Beleg:**
- `P/freeze.rs:186-197` `move_pair` merkt sich nur die erste verlassene Kennung: `previous_lock_id.get_or_insert(old)` in `:192`; der Kommentar in `:184-185` sagt das ausdrücklich.
- Zwei Stellen setzen bei jedem Wechsel die Marke unter der neuen Kennung und rufen danach `move_pair`:
  - `relocate_locked` setzt sie in `:361` und ruft `move_pair` in `:363`;
  - `confirm_locked` tut dasselbe in `:272-287`.
- Diese Stellen entfernen Marken, und keine sieht eine Zwischenkennung:
  - `finish_move` (`:231-240`) entfernt nur unter `previous_lock_id`;
  - `clear_hub_marks` (`:100-109`) entfernt unter `lock_ids`, `lock_id` und `previous_lock_id`;
  - `stale_hub_marks` (`:383-404`) prüft nur `lock_ids` und `lock_id`.

**Fehlerfall:**
1. Auftrag auf H aktiv, Paar P unter Kennung A bestätigt.
2. Die Kennung wechselt auf B. Der 60-s-Schritt setzt `hub` unter B, P wird `pending`, und `previous_lock_id` ist A.
3. Ein Lauf hält die Paarsperre unter B, deshalb bleibt P `pending`.
4. Die Kennung wechselt erneut, auf C. Der Schritt setzt `hub` unter C, `lock_id` wird C, und `previous_lock_id` bleibt A. B steht jetzt in keinem Feld mehr.
5. Nach der Bestätigung unter C entfernt `finish_move` nur die Marke unter A. Nach `submit` entfernt `clear_hub_marks` nur die Marken unter A und C.
6. Die Marke unter B bleibt liegen. Jeder Schreiber, der die Paarsperre unter B nimmt, wird mit „Eingefroren“ abgelehnt, obwohl kein Auftrag mehr läuft. Beispiele sind ein Nutzer-Setup mit denselben Wurzeln, wenn die Auflösung wieder B ergibt, das Konfliktfenster und die Wiederherstellung.
7. Das endet erst, wenn `project cleanup` die Marke entfernt. Dessen Prüfung `judge` in `P/cleanup.rs` erkennt eine Marke `hub` unter keiner bekannten Kennung als „kein Paar des Projekts“. Der Takt räumt sie nicht als veraltet ab.

Der Fall bestand schon in `relocate_locked` der Runde 1. `move_pair` und die Mitnahme in `confirm_locked` behalten ihn bei.

**Einstufung P2:** kein Datenverlust, weil die Marke Schreiben nur verhindert. Es gibt einen Rückweg über `project cleanup`. Der Fall verlangt zwei Kennungswechsel während eines Auftrags, den ersten noch unbestätigt.

**Geforderte Änderung:** Eine von zwei Lösungen umsetzen und einen Test ergänzen.
- Lösung 1: `move_pair` entfernt die Marke `hub` unter einer verlassenen Kennung, die nicht `previous_lock_id` wird, sofort. Unter ihr war das Paar nie bestätigt, und unter der neuen Kennung liegt die Marke schon.
- Lösung 2: alle verlassenen Kennungen bis `finish_move` mitführen.
- Test: Wechsel A→B bei gehaltener Sperre unter B, danach Wechsel →C. Erwartung: nach der Bestätigung unter C und nach `submit` liegt unter B keine Marke.

### R22-N-02 (P2) – A-43: die offene Frage zu `project cleanup` beantwortet der Code

**Abweichung:** A-43 in `fortschritt.md:173-174` und `project-sync.md:388`. Dort steht: „ob `project cleanup` diesen Job-Zustand entfernt, ist nicht nachgelesen“.

**Beleg:**
- `P/cleanup.rs:262-299` `remove_orphaned_setups` durchläuft nur gespeicherte Setups (`syncjobs::load_report().jobs`, `:268`) und entfernt sie über `remove_managed`. Ein Job-Zustand ohne Setup kommt dort nicht vor.
- `remove_job_state` (`T/syncjobs/os/shared/job_state_store.rs:293`) ruft im Produktionscode nur `remove_managed` auf (`T/syncjobs/os/shared/persistence.rs:332`). Alle übrigen Aufrufer laut `git grep` sind Tests.
- `managed_id` (`P/jobs.rs:25-35`) hängt nur von Projekt-ID, Ordner und Geräte-ID ab.

**Fehlerfall:**
1. Der Takt entfernt Mitglied X (Austritt `left`), während ein Lauf ein Paar von X ausführt.
2. Der Lauf speichert danach sein Ergebnis. Es entsteht ein Job-Zustand `project-…-<hash>` ohne Setup, und `project cleanup` entfernt ihn nicht.
3. Der Nutzer fügt X mit demselben Gerät wieder hinzu. Das neue Setup für denselben Ordner bekommt dieselbe ID und übernimmt den alten Zustand:
   - letztes Ergebnis;
   - Fehlerserie;
   - Wiederholungszeit;
   - einen gespeicherten Sicherheitsstopp `blocked`. Setup-Liste und Benachrichtigung zeigen ihn als Problem (`T/syncjobs/os/shared/job_state.rs:93-96`), bis ein erfolgreicher Lauf ihn löscht (`T/syncjobs/os/shared/job_state_policy.rs:44-50`).
4. `save_managed` ruft `recheck_after_edit` auf (`job_state_store.rs:247-272`). Das merkt nur bei einem Fehler, der den Nutzer braucht, einen neuen Versuch vor, und setzt den Zustand nicht zurück.

**Geforderte Änderung:** Eine von zwei Möglichkeiten:
- in `project-sync.md:388` und `fortschritt.md:173-174` „nicht nachgelesen“ durch diesen Befund ersetzen, mit der Folge beim erneuten Hinzufügen;
- oder `project cleanup` (bzw. `add_member`) entfernt den Job-Zustand einer verwalteten ID, die kein Setup hat.

### R22-N-03 (P2) – A-52: „höchstens 5 s“ trifft nicht zu, die Begründung fehlt, die Kopfzeile der Oberflächendoku ist veraltet

**Abweichung:** A-52 in `fortschritt.md:205-209`, Verweis in A-23 (`project-sync.md:355`).

**Beleg:** Eine wartende Lösungsanfrage läuft erst, wenn alle vier Bedingungen erfüllt sind. „höchstens 5 s“ beschreibt nur den Abstand des Takts.

| Nr. | Bedingung | Beleg |
|---|---|---|
| 1 | Der Dienst des Hauptgeräts läuft und ist nicht pausiert. | Bei Pause antwortet `P/requests.rs:190-191` mit `waiting`. |
| 2 | Der Takt kann die Zustandsdatei von X lesen. | `P/pair_gate.rs:82` überspringt ein unlesbares Mitglied 30 s lang (`RETRY_AFTER`). |
| 3 | Der Lauf-Faden ist frei. | Warteschlange `D/project_tick.rs:179-206`, eine Anfrage nach der anderen. |
| 4 | Die Projektsperre ist frei. | Wartezeit `RUN_WAIT` = 600 s, `P/requests.rs:21`, Verwendung `D/project_tick.rs:247`. |

A-52 nennt keine Begründung. Der Code zeigt eine: `waiting_requests` (`P/submit.rs:189-203`) kennt aus `work.replies` nur ID und Art einer wartenden Anfrage und führt nur die Art `submit` aus. Pfad und Wahl einer Lösungsanfrage stehen nur in der Zustandsdatei von X, und die liest nur der Takt über Share.

Außerdem ist die Oberflächendoku veraltet: `project-sync.md:3` nennt „`A-01` bis `A-38`“, die Überschrift `:380` „A-39 bis A-51“. A-52 steht nur im Text von A-23 (`:355`).

**Fehlerfall:** Das Hauptgerät gibt ab, während ein anderer Lauf die Projektsperre 10 min hält oder der Dienst pausiert ist. Die Lösung von X läuft dann nicht binnen 5 s. Ein Agent auf X, der sich auf A-52 verlässt, liest weiter `waiting_for_hub`.

**Geforderte Änderung:**
1. „höchstens 5 s“ durch die vier Bedingungen ersetzen.
2. Die Begründung ergänzen.
3. Kopfzeile (`:3`) und Überschrift (`:380`) der Oberflächendoku auf A-52 erweitern.

### R22-N-04 (P2) – Android-Hauptgerät ohne Dateizugriff: die Anfrage eines Mitglieds bleibt ohne Antwort

**Grundlage:** Plan C9 (der Lauf-Faden beantwortet Anfragen der Mitglieder); Tor 2 R4-B-03; A-23.

**Beleg:**
- `D/project_tick.rs:228-245` `execute_in` meldet die Läufe mit `storage_guards` (`:237`) an.
- Fehlt der Zugriff, endet die Anfrage mit `Ok(())` ohne Antwort (`:238-243`, Rückkehr `:242`). Wann der Zugriff als fehlend gilt, regelt `StorageRunGuard::access_missing` (`D/host_state.rs:34-36`): die Anmeldung hat eine ID, und der Zugriff ist nicht als erteilt gemeldet. Der Startwert ist `ACCESS_UNREPORTED` (`D/host_state.rs:23`).
- Zum Vergleich der pausierte Dienst: `P/requests.rs:190-191` antwortet mit `waiting` und dem Text „Dienst des Hauptgeräts pausiert – Abgabe wartet“.

**Fehlerfall:**
1. Auf einem Android-Hauptgerät fehlt „Zugriff auf alle Dateien“ (entzogen oder seit dem Start des Dienstes noch nicht gemeldet). X ruft `project submit`.
2. Der Takt stellt die Anfrage alle 5 s neu ein (`P/tick.rs:147-152`). Der Lauf-Faden verwirft sie jedes Mal ohne Antwort.
3. `submit` auf X wartet `MEMBER_WAIT` = 600 s (`P/submit.rs:22`, Wartestelle `:281`). Danach meldet es „Abgabe angenommen, Ergebnis folgt (`project status`).“ (`:292`), ohne Grund.
4. X und sein Agent erfahren nicht, dass dem Hauptgerät der Dateizugriff fehlt.

Kein Datenverlust: die Anfrage bleibt offen und läuft, sobald der Zugriff zurück ist.

**Geforderte Änderung:** Wie bei der Pause mit `waiting` und dem Text `jobs::STORAGE_MISSING` (`P/jobs.rs:180`) antworten. Oder den Fall als Abweichung mit der Folge für Mitglieder dokumentieren.

### R22-N-05 (P2) – Fünf Testaussagen decken ihre Registerzeile oder ihren Ignorier-Grund nicht

| Teil | Test | Was die Registerzeile bzw. der Ignorier-Grund behauptet | Was der Test tatsächlich prüft | Geforderte Änderung |
|---|---|---|---|---|
| (a) | 7287, `D/job_project_run_tests.rs:5` | „daher weder eigene Schreibvorgänge noch last_verify“ | nur den Rückgabewert von `recorded_outcome` (`D/job_project_run.rs:201`). Die Folgen in `:142-144` und `D/job_project.rs:267-279` sind ungeprüft. | Zeile auf „`recorded_outcome` macht ein nicht gespeichertes Ergebnis zu `Failed(Internal)`“ kürzen oder die Folgen prüfen. |
| (b) | 7298, `D/job_project_run_tests.rs:29` | „mit Ergebnis aufgezeichnet“ | nur den Rückgabewert von `guarded` (`:214`). `persist_as` im Panikfall läuft im Test nicht. | wie (a). |
| (c) | 7297, `P/submit_tests.rs:154` | „wird nicht quittiert, das Mitglied bleibt Submitted“ | Der Test baut die Antwort `HubReplyFile` von Hand und ruft `member_reply::follow`. Nicht geprüft: die Quittungsregel in `requests::execute` (`P/requests.rs:248-267`, `last_request_id` nur ohne `waiting`) und der Abbruchweg von `submit` auf dem Hauptgerät (`P/submit.rs:141-149`, `:176`). Den Fall „abgebrochen zwischen den Paaren“ setzt der Test aus zwei Läufen zusammen (`ran[0]`, `cut[1]`), statt ihn auszulösen. | Zeile anpassen oder einen Fall über `requests::execute` mit gesetztem Abbruch ergänzen. |
| (d) | 7231, `P/resolve_tests.rs:250` | (Runde 1 R2-N-06 verlangte den Hinweis im Text) | nur „wurde seit der Abgabe geändert“, nicht „Datei neu lesen, dann erneut `project resolve`“. | eine `contains`-Prüfung ergänzen. |
| (e) | 7326, `P/tick_tests.rs:257` | Ignorier-Grund: „refused reads of dev-x may enter the per-process memory of unreadable members“ | Der Test läuft über den Helfer `run` (`:223-237`) mit `Runner::Cli`. Damit ist `remember` falsch (`D/job_project_run.rs:53`), und `pair_gate::read_member` schreibt nie in das Gedächtnis (`P/pair_gate.rs:82`, `:118`). Der Grund trifft nicht zu. | Grund berichtigen oder den Test in `crates-task` führen. Kein Fehlverhalten: der Test läuft in der Suite `project-sync-task`. |

## 3. Abweichungen der Runde 2 im Bereich R2

| Abweichung | Begründung tragfähig? | Folge für Nutzer/Agenten genannt? | Anmerkung |
|---|---|---|---|
| A-39 (R2-B-02) | ja | ja (`project-sync.md:384`) | Die verlangte `status`-Warnung fehlt (R2-B-02 Rest). |
| A-40 (R2-N-01) | ja | ja (`:385`) | – |
| A-41 (R2-N-02) | ja | ja (`:386`) | – |
| A-42 (R2-N-03) | ja | ja (`:387`) | – |
| A-43 (R2-N-05) | ja | teilweise (`:388`) | Die Unbekannte beantwortet der Code, siehe R22-N-02. |
| A-48 (N7-03 Nr. 8, R2-B-01) | ja, für `status` und die Schreibprüfung | nein | Der Neubildungsweg ist falsch beschrieben, die Folge fehlt, siehe R22-B-01. |
| A-49 (R4-B-02), Seite der Engine | ja | ja (`:394`) | Code der Engine: `status_view` setzt eine unterbrochene Abgabe nicht fort; `status` von CLI und MCP setzt sie fort (`P/service.rs` `interrupted`, `resume_submit`). Test 7300 prüft beides. Die Seite der Fenster liegt außerhalb von R2. |
| A-52 (M4) | nicht angegeben | teilweise | „höchstens 5 s“ trifft nicht zu, siehe R22-N-03. |

Abweichungen der Runde 1 (A-03, A-04, A-05, A-06, A-09 bis A-15, A-17, A-18, A-23, A-33 Seite `cleanup`, A-34 Seite Takt, A-35, A-38):
- Neu geprüft habe ich sie nur, wo die Nacharbeit sie berührt:
  - A-04 über A-40;
  - A-10 über Test 7326;
  - A-12 über Test 7327;
  - A-15 über die Tests 7319 und 7322;
  - A-17 über R2-N-06;
  - A-18 über A-43;
  - A-23 über A-52;
  - A-38 über A-39.
- Für A-03, A-05, A-06, A-09, A-11, A-13, A-14, A-33, A-34 und A-35 gilt das Urteil der Runde 1. Ihren Code habe ich in dieser Runde nicht erneut gelesen.

Tor-1-Auflagen:
- **B7-04** (vom Host von X abgelehnter Lauf endet `Cancelled`): Die Klassifikation ist unverändert, siehe A-41. `RunKind::Frozen` bei `Cancelled` mit `out.frozen` steht in `D/job_project_run.rs:147-149`.
- **B7-02** (Sperrreihenfolge und Frist in `start`): Halter-Wartezeiten liegen weiter außerhalb der Speichersperre (`P/start.rs`). Die Mitnahme der Kennung (`:217`) geschieht unter der Speichersperre ohne Warten.
- **N7-03 Nr. 8:** siehe R22-B-01.

## 4. Prüfung der Ergänzungen (Runde 2 und `3837426b`)

### 4.1 Ergänzungen der Runde 2

| Gegenstand | Beleg | Ergebnis |
|---|---|---|
| `submit_as`, `resolve_as`, `Env.runner` | `P/env.rs:26` (`pub runner: Runner`), Standard `Cli` `:40` und `:55`, `with_runner` `:60`; `P/submit.rs:53-60`, `:107`, `:119`; `P/resolve.rs:85`, `:248` (`Requester::Hub => env.runner`) | ok. CLI und MCP behalten `Cli`. Der Läufer bestimmt nur `last_runner` und die Zulassung (`admit`, `D/job_supervisor.rs:438-445`). Test 7240 prüft `Desktop`. |
| `jobs::hold_storage`, `storage_guards` | `P/jobs.rs:180` `STORAGE_MISSING`, `:187-198`, `:202-213`; `D/host_state.rs:52-62` (Desktop- und App-Pfade ohne Anmeldung, `id: None`) | ok. Die Anmeldung geschieht unter derselben Sperre wie der Entzug (`D/host_state.rs:63-80`). Test 7299 prüft nur den Desktop-Zweig; der Android-Zweig (Anmeldung mit ID, fehlender Zugriff setzt den Abbruch) hat keinen Test. |
| Speicheranmeldung im Lauf-Faden | `D/project_tick.rs:228-245`; die Wächter leben in `storage` bis zum Ende von `execute_in` | ok für den Abbruch beim Entzug. Fehlende Antwort: siehe R22-N-04. |
| `recorded_outcome` | `D/job_project_run.rs:141`, `:201-210` | ok (R2-B-04). |
| Aufzeichnung einer Panik in `guarded` | `D/job_project_run.rs:131-132`, `:214-222` (`catch_unwind`, Ergebnis `Failed(Internal)`), `:224-237` `failed_attempt` | ok. Der Workspace baut mit `panic = "unwind"` (`native/Cargo.toml:490`); nur `explorer-command` bricht ab (`native/explorer-command/Cargo.toml:34`). Die Paarsperre wird beim Abwickeln über `Drop` freigegeben. Der Aufseher zeichnet Paniken nur für eigene Arbeitsfäden auf (`D/job_supervisor.rs:172-201`), daher keine doppelte Aufzeichnung. |
| Prüfung der Bestätigung vor `admit` | `D/job_project_run.rs:81-92` vor `:93` | ok. Eine Bestätigung für andere Seiten setzt kein Laufkennzeichen. |
| aufgezeichneter Fehler von `confirm_block` | `D/job_project_run.rs:104-120` (`persist_as` mit `failed_attempt(Internal)`) | ok. Das Laufkennzeichen wird gelöscht. `blocked` bleibt, weil `Failed` es nicht leert (`T/syncjobs/os/shared/job_state_policy.rs:22-78`); es gibt keine Zulassungsschleife. |
| `note_once` mit `record_quiet_attempt` | `D/job_project.rs:180-210`, `:203`; `T/syncjobs/os/shared/job_state_store.rs:240` | ok (R2-B-05). |
| Testdateien `project_tick_tests.rs`, `job_project_run_tests.rs`, `job_project_tests.rs` | Abschnitt 5 | siehe Abschnitt 5. |

### 4.2 Ergänzungen aus `3837426b`

| Gegenstand | Beleg | Ergebnis |
|---|---|---|
| `test_pair.rs` | eingebunden nur unter `#[cfg(test)]` (`native/crates/engine/src/project/os/mod.rs:71-73`); feste Geräte-ID des Mitglieds `dev-x` | ok. Gegenseitige Störung über das prozessweite Gedächtnis `pair_gate::UNREADABLE` geprüft: Nur `P/tick_tests.rs` erzeugt unlesbare Zustände (`:75`, `:196`, `:280`, `:301`). Test 7325 nutzt eine eigene Geräte-ID (`:191`), Test 7326 `Runner::Cli`, Test 7323 ist `#[ignore]`. Die Tests 7331 und 7332 mit `dev-x` (`D/project_tick_tests.rs:113`, `:167`) führen einen Ersatz-Ausführer aus und lesen keinen Mitgliedszustand. |
| `submit_flow_tests.rs`, `resolve_flow_tests.rs`, `tick_tests.rs` und der neue Test in `resolve_tests.rs` | Abschnitt 5 | siehe Abschnitt 5. |
| Einhängepunkt `bisync::merge_hooks` | `T/bisync/mod.rs:293-295`, `T/bisync/os/shared/merge_execution.rs:230-231` und `:320-351`, jeweils `#[cfg(any(test, feature = "test-support"))]`; Merkmal `test-support` in `native/crates/transfer/Cargo.toml:13` | ok. Jede Aktivierung von `test-support` steht unter `[dev-dependencies]` (`engine/Cargo.toml:113`, `cli/Cargo.toml:44`, `gui/Cargo.toml:68`, `mobile/Cargo.toml:35`, `storage/Cargo.toml:58`, `transfer/Cargo.toml:54`). Produktionsbauten enthalten den Einhängepunkt nicht. Er ist fadenlokal, parallele Tests stören sich nicht. |
| `ProjectThreads::start_with`, `run_queue`, `execute_in` | `D/project_tick.rs:67` `start` ruft `:72` `start_with`; `:179-206`; `:228` | ok, gleiches Verhalten. Die Produktion übergibt dieselben Werte wie vorher (Takt 5 s, echter Ausführer, die Statics `CANCEL_RUN` `:23` und `PERMITTED`). |
| `run_from_daemon_with`, `OwnHeartbeat::start_every` | `D/job_project.rs:212` ruft `:231`; `:373` `start` ruft `:378` `start_every` mit 30 s | ok, gleiches Verhalten. Nur die Tests übergeben kürzere Abstände. |
| Abweichung A-52 | – | siehe R22-N-03. |

## 5. Neue und geänderte Tests gegen ihre Registerzeile

Alle 32 neuen Tests des Bereichs haben genau eine Zeile in `docs/tests/register.tsv`:
- Tests mit `#[ignore]` führen die Suite `project-sync-task`: 7323, 7326, 7331, 7332.
- Alle übrigen führen `crates-task`.

| Zeile | Test (Datei:Zeile) | Prüft der Test, was die Zeile behauptet? |
|---|---|---|
| 7193 (geändert) | `P/member_state_tests.rs:200` | ja |
| 7240 (geändert) | `P/submit_tests.rs:12` | ja (`last_runner` `Desktop` über `Env::with_runner`) |
| 7286 | `D/project_tick_tests.rs:25` | ja |
| 7287 | `D/job_project_run_tests.rs:5` | teilweise, siehe R22-N-05 (a) |
| 7288 | `D/job_project_tests.rs:24` | ja |
| 7295 | `P/work_tests.rs:171` | ja |
| 7296 | `P/start_tests.rs:166` | ja |
| 7297 | `P/submit_tests.rs:154` | teilweise, siehe R22-N-05 (c) |
| 7298 | `D/job_project_run_tests.rs:29` | teilweise, siehe R22-N-05 (b) |
| 7299 | `P/jobs.rs:219` | ja (nur der Desktop-Zweig, so wie die Zeile es sagt) |
| 7300 | `P/submit_tests.rs:38` | ja |
| 7314 | `P/submit_flow_tests.rs:91` | ja |
| 7315 | `P/submit_flow_tests.rs:141` | ja |
| 7316 | `P/submit_flow_tests.rs:202` | ja |
| 7317 | `P/submit_flow_tests.rs:250` | ja |
| 7318 | `P/submit_flow_tests.rs:322` | ja |
| 7319 | `P/submit_flow_tests.rs:373` | ja |
| 7320 | `P/resolve_flow_tests.rs:101` | ja |
| 7321 | `P/resolve_flow_tests.rs:145` | ja |
| 7322 | `P/resolve_flow_tests.rs:229` | ja |
| 7323 | `P/tick_tests.rs:51` (`#[ignore]`) | ja |
| 7324 | `P/tick_tests.rs:120` | ja |
| 7325 | `P/tick_tests.rs:188` | ja |
| 7326 | `P/tick_tests.rs:258` (`#[ignore]`) | ja für die Zeile; der Ignorier-Grund trifft nicht zu, siehe R22-N-05 (e) |
| 7327 | `P/tick_tests.rs:362` | ja |
| 7330 | `D/project_tick_tests.rs:48` | ja |
| 7331 | `D/project_tick_tests.rs:108` (`#[ignore]`) | ja |
| 7332 | `D/project_tick_tests.rs:144` (`#[ignore]`) | ja |
| 7333 | `D/job_project_tests.rs:175` | ja |
| 7334 | `D/job_project_tests.rs:226` | ja |
| 7335 | `D/job_project_tests.rs:258` | ja |
| 7336 | `D/job_project_tests.rs:313` | ja |
| 7337 | `D/job_project_tests.rs:366` | ja |
| 7341 | `P/resolve_tests.rs:330` | ja |
| 7231 (Text unverändert, Code geändert) | `P/resolve_tests.rs:250` | Die Zeile selbst ist erfüllt; der neue Hinweis von R2-N-06 ist ungeprüft, siehe R22-N-05 (d). |

Kein Test ist gelaufen (siehe Kopf). „ja“ heißt nur, dass die Zusicherungen im Testcode die Behauptung der Zeile abdecken.

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit (Matrixzeilen)

- **Bestehende Sync-Setups und ihre gespeicherte Bedeutung:** unverändert.
  - Der Diff ändert `D/job.rs`, `D/host_state.rs`, `T/syncjobs/os/shared/persistence.rs` und `job_state_policy.rs` nicht.
  - `record_quiet_attempt` (`job_state_store.rs:240`) ist neu und wird nur von `note_once` aufgerufen.
  - `T/syncjobs/mod.rs` exportiert es zusätzlich.
- **bisync-Lauf und Basis:** Die einzige Änderung in `T/bisync` ist der Einhängepunkt (Abschnitt 4.2), der in Produktionsbauten fehlt.
- **Speicherung der Projekt-Setups:** `save_managed` und `remove_managed` sind unverändert. Zum verwaisten Job-Zustand siehe R22-N-02.
- **Wiederholungen:** Ein gescheiterter `confirm_block` und eine Panik werden als `Failed(Internal)` mit Ergebnis gespeichert und laufen deshalb in die gewöhnliche Fehlerserie. Ein nicht gespeichertes Ergebnis endet wie `run_for`.
- **Abbruch:**
  - R2-B-03 ist behoben (Abschnitt 1).
  - Ein Entzug von „Zugriff auf alle Dateien“ setzt den Abbruch des Lauf-Fadens und der Android-Aufgaben `submit` und `resolve` (`hold_storage`).
  - Eine abgebrochene Abgabe meldet nicht erreichte Paare und bleibt offen (R2-B-07).
- **Sicherungen und Konfliktkopien:** Der Diff ändert keinen Weg, der Versionen oder Konfliktkopien anlegt. Die Mitnahme in `confirm_locked` setzt die neue Marke vor dem Umzug und entfernt die alte erst nach der Bestätigung (`P/freeze.rs:272-287`, `:231-240`). Für einen beendeten Prozess heißt das: es liegt höchstens eine Marke zu viel, nie eine zu wenig.
- **Datenverlust:** Ich habe keinen neuen Weg gefunden, der eine Datei ohne Sicherung überschreibt oder löscht. Die bestehende Lücke bei einer gewechselten Paarkennung beschreibt R22-B-01.
- **Sicherheit:**
  - `merge_hooks` ist nur in Testbauten vorhanden.
  - Die Speicheranmeldung geschieht unter derselben Sperre wie der Entzug (`D/host_state.rs:63-80`).
- **Nebenläufigkeit:**
  - `begin_run` nutzt `SeqCst` wie seine Schreiber.
  - `run_queue` setzt `active` mit `Release` und liest `stop` mit `Acquire`.
  - Marken werden in `confirm_locked`, `relocate_locked` und `start` unter der Speichersperre gesetzt.
  - Die Halter-Wartezeiten in `start` liegen außerhalb der Speichersperre (B7-02).
- **Windows/Linux/Android:**
  - In `core/` des Bereichs kommen weder `cfg(windows)` noch `std::os` noch Plattform-Crates hinzu (`git diff` auf `native/crates/engine/src/project/core`).
  - Die Android-Speicheranmeldung läuft über `D/host_state.rs` und `D/platform` (unverändert).

## 7. Projektregeln

- **Schichten:**
  - `T/` nennt kein Modul von `engine`; der Einhängepunkt liegt in `transfer`, die Tests in `engine` nutzen ihn über `crate::bisync::merge_hooks`.
  - `project/os/shared` nutzt `crate::daemon::register_storage_run` und `StorageRunGuard`, also dieselbe Crate (`engine`).
- **`core/` frei von Plattformcode:** eingehalten (Abschnitt 6).
- **Kein `unwrap`/`expect`/`panic!` in Produktionspfaden:**
  - Der einzige neue Treffer im Produktions-Diff ist `unwrap_or_default()` in `P/freeze.rs:275`, das nicht paniken kann.
  - `unwrap_or_else(|e| e.into_inner())` in `D/project_tick.rs:189` ist eine Rückgewinnung bei vergifteter Sperre.
  - `unwrap` in Testdateien ist erlaubt.
- **Dateigröße unter 500 Zeilen und 50 KiB:** eingehalten für jede geänderte Datei des Bereichs. Die größten sind:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `D/job_project.rs` | 424 | 14172 |
  | `P/submit_flow_tests.rs` | 411 | 15515 |
  | `P/freeze.rs` | 410 | 15766 |
  | `P/start.rs` | 407 | 15134 |
  | `P/tick_tests.rs` | 407 | 16744 |
  | `D/job_project_tests.rs` | 402 | 14827 |

- **Register:** Jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile (Abschnitt 5). Dazu kommt der Beleg des Hauptagenten (`native/test-register.py`).

## 8. Offene Fragen

1. In Runde 1 offen: bieten die Oberflächen (Desktop, Android) beim Hinzufügen eines Mitglieds einen lokalen Pfad an (Frage Q1)? Das wurde nicht erneut geprüft und liegt außerhalb von R2; es bestimmt, wie oft A-39 eintritt. Erledigt sind:
   - Q2: Test 7288 prüft das Job-Protokoll;
   - Q3: der Aufseher zeichnet nur Paniken eigener Arbeitsfäden auf.
2. Die Kommentare widersprechen sich, ob `connect::resolve_endpoint` eine Share-Verbindung öffnet: `P/freeze.rs:40-43` sagt nein, `P/cleanup.rs:357-359` sagt ja. Davon hängen zwei Dinge ab, die beide nicht geprüft sind:
   - die Begründung von A-48 (Kosten einer Neubildung in jeder Schreibprüfung);
   - die Kosten der Alternative in R22-B-01 (Neubildung in jedem Takt-Durchgang).

## 9. Gelesene Dateien

- **Auftrag:** `/tmp/aw/t2r2/full_r2.md`.
- **Planung und Doku:**
  - unter `docs/plaene/2026-12-08-project-sync/`:
    - `vier-augen-umsetzung-review-r2.md`;
    - `fortschritt.md` (A-39 bis A-52, Tabelle „Tor-2-Nacharbeit“);
    - `plan.md` (C4 `:325-334`, C5 `:760-770`, Tabelle `:1157`, `:1172`);
    - `suite-zuordnung.md` (`:399-421`);
    - `vier-augen-plan-review-7.md` (nur Suchtreffer zu B7-02, B7-04, N7-03);
  - `docs/oberflaechen/project-sync.md`;
  - `docs/tests/register.tsv` (Zeilen der Tabelle in Abschnitt 5);
  - `AGENTS.md` (im Kontext).
  - Für `auftrag.md` und `docs/superpowers/plans/2026-09-25-android-apk/api.md` ist in meinem Verlauf kein Lesen belegt.
- **Engine, `P/`:**
  - ganz gelesen: `freeze.rs`, `start.rs`, `requests.rs`, `submit.rs`, `jobs.rs`, `test_pair.rs`;
  - Ausschnitte: `work.rs`, `tick.rs`, `resolve.rs`, `resolve_course.rs`, `env.rs`, `member_state.rs`, `cleanup.rs`, `members.rs`, `members_place.rs`, `members_join.rs`, `pair_gate.rs`, `service.rs`, `run_lock.rs`, `shared_files.rs`;
  - Tests: `work_tests.rs`, `start_tests.rs`, `submit_tests.rs`, `submit_flow_tests.rs`, `resolve_flow_tests.rs`, `resolve_tests.rs`, `tick_tests.rs`, `member_state_tests.rs`;
  - außerhalb von `P/`: `native/crates/engine/src/project/core/work.rs` (Ausschnitte), `native/crates/engine/src/project/os/mod.rs`.
- **Engine, `D/`:**
  - ganz gelesen: `job_project_run.rs`, `project_tick.rs`;
  - Ausschnitte: `job_project.rs`, `host_state.rs`, `job_supervisor.rs`, `job.rs`;
  - Tests: `job_project_run_tests.rs`, `job_project_tests.rs`, `project_tick_tests.rs`.
- **Transfer:** `T/bisync/mod.rs`, `T/bisync/os/shared/merge_execution.rs`, `T/syncjobs/os/shared/job_state_store.rs`, `job_state_policy.rs`, `job_state.rs`, `persistence.rs`.
- **Suite:** `native/test-project-sync-task.py`, `native/test-speed-setup-task.py:771-780`.
- **Manifeste:** `native/Cargo.toml` und die `Cargo.toml` von `engine`, `transfer`, `storage`, `cli`, `gui`, `mobile` (über `git grep test-support`), `native/explorer-command/Cargo.toml` (Treffer `panic`).
