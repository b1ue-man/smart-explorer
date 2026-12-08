# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 3 – Bereich R2

Bereich R2: Arbeitsaufträge und Abgleich. Dazu gehören:
- Anlegen, Beitreten, Mitglieder, Austritt und Aufräumen;
- Start Work mit Einfrieren und Paarmarken;
- Submit Work, Konflikte und `resolve`;
- Mitgliedsanfragen und Antworten;
- Projekt-Takt und Projektläufe im Dienst.

Meilensteine: M4, M5.

- **Datum:** 2026-12-08.
- **Kandidat:** `main` bei `413c155691cf7b2df3b16dbe829353f96a85fe11` (lokal, nicht gepusht).
- **Kandidat der Runde 2:** `3837426b140fb1fcad2de7adbbc297a1a0631cc5`.
- **Geprüft:**
  - `git diff 3837426b..413c1556` für die Dateien des Bereichs R2, die der Auftrag nennt;
  - unveränderter Code, von dem ein Befund abhängt. Er ist beim jeweiligen Befund genannt: Auflösung der Endpunkte, Share-Worker, `pair_gate`, `answers`, `run_lock`, Brückentest in `mobile`.
- **Stand der Arbeitskopie während der Prüfung:** Während dieser Prüfung kam auf `main` der Commit `05cdf149` hinzu: Er ändert `gui/src/app/core/projects_jobs.rs`, `sync_exit_gate_task_tests.rs` und eine Zeile von `register.tsv` ohne Verschiebung. Außerdem erschienen nicht committete Änderungen an `P/submit.rs`, `project/core/work.rs`, `project/core/work_sessions.rs`, `project/mod.rs` und `cli/hook_project.rs`. Beides ist nicht Gegenstand dieses Protokolls. Jede Zeilenangabe zu `P/submit.rs` und zu `register.tsv` habe ich gegen `git show 413c1556:<Pfad>` nachgeprüft. Die übrigen zitierten Dateien sind zwischen `413c1556` und der Arbeitskopie gleich (`git diff --stat 413c1556`).
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Das MCP-Werkzeug `skill_message` stand in dieser Umgebung nicht als aufrufbares Werkzeug zur Verfügung (die Werkzeugsuche fand keines).
  - Der Aufruf des Skills `arbeitsweise` über das Skill-Werkzeug wurde von den Berechtigungsregeln blockiert.
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt. Der Auftrag verbietet ihn ohne eigene Lauf-ID.
- **Mittel:** nur lesende Befehle, nämlich Read, `sed`, `grep`, `awk`, `wc`, `cat`, `git diff`, `git show`, `git log`, `git grep` und `git rev-parse`. Nicht verwendet: `cargo`, `rustc`, Tests, Installationen, Commits, Pushes, Agenten.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check --workspace --all-targets` bei `0c6cf452` endete mit Exit 0 und 0 Fehlern unter Linux und `x86_64-pc-windows-gnu` (2026-12-08);
  - die Commits nach `0c6cf452` ändern nur Dokumentation;
  - `python3 native/test-register.py` meldet 7353 Tests, jeder registriert;
  - rustfmt wurde auf jede geänderte Rust-Datei angewandt.
- **Kein Test ist gelaufen.** Die entfernte Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann. Jede Aussage über Verhalten in diesem Protokoll stammt aus dem Lesen des Codes. Kein Testergebnis belegt sie.
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `C/` = `native/crates/engine/src/connect/os/shared/`
  - `S/` = `native/crates/engine/src/share/core/`
  - `M/` = `native/crates/mobile/src/mobile/os/shared/domains/`
  - `R nnnn` = Zeile nnnn in `docs/tests/register.tsv`
  - Zeilenangaben gelten für `413c1556`.

## Urteil

**Urteil: revisions**

Offen im Bereich R2 nach dieser Runde: P0 = 0, P1 = 2, P2 = 2.
- P1: R23-B-01, R23-B-02.
- P2: R23-N-01, R23-N-02.

Begründung:
- Jeder Befund der Runde 2 ist im Code oder in der Doku bearbeitet. Abschnitt 1 nennt das Ergebnis je Befund.
- **R23-B-01 (P1):** Die Behebung von R22-B-01 bildet die Paarkennungen jetzt in jedem Takt-Durchgang. Dafür öffnet sie für jedes Setup das Share-Ziel des Mitglieds.
  - Ein nicht erreichbares Mitglied hält damit jeden Durchgang um etwa 45 s je Arbeitsordner auf, ohne das 30-s-Überspringen aus Plan C9.
  - Folgen: Das Lebenszeichen des Hauptgeräts erscheint nur noch etwa alle 20 bis 30 min. Jedes erreichbare Mitglied meldet deshalb fälschlich „Hintergrunddienst ohne Lebenszeichen … – Abgaben warten“.
  - Anfragen, Bestätigungen und das Beenden des Dienstes warten jeweils auf einen ganzen Durchgang.
  - Die Grenze „höchstens ein Takt-Durchgang (5 s)“ in A-48 trifft dann nicht zu.
- **R23-B-02 (P1, Grenze zu R4):** `472cc7b6` speichert `Submitting` jetzt erst unter der Projektsperre. Der Brückentest `project_sync_task_bridge_status_reports_an_interrupted_submit` (R 7307, Suite `crates-task`) wartet aber bei gehaltener Projektsperre auf `Submitting`. Er scheitert deshalb nach 60 s an jeder Ausführung.

## 1. Befunde der Runde 2 und von Runde 2 offen gelassene Befunde

| Befund | Ergebnis | Beleg bei `413c1556` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R2-B-02 Rest (Warnung in `status` für ein Mitglied mit lokalem, UNC- oder Netzlaufwerksort; in Runde 2 offen) | **behoben** | `P/connection.rs:122-150` `local_locations` (Filter `:135-137`: kein `://`, kein Projekt-Locator; nur auf dem Hauptgerät `:129-131`); Aufruf in `status_with` `P/service.rs:227` (gilt für `status` und `status_view`) | `P/service_status_tests.rs:126` `project_sync_task_status_warns_about_a_member_location_past_its_share_host` (R 7348) | Die Warnung nennt Name, Geräte-ID, Ort, die Grenze („nur neue Läufe“) und die Abhilfe (Direktkontakt-Ort). A-39 ist in `fortschritt.md:172-177` und `docs/oberflaechen/project-sync.md:384` ergänzt. |
| R22-B-01 (P2) – A-48 beschrieb die Neubildung falsch; Fenster ohne Schutz | **behoben** im Verhalten und in der Beschreibung des Neubildungswegs; die genannte Folge (Grenze „höchstens ein Takt-Durchgang (5 s)“) trifft nicht allgemein zu, siehe **R23-B-01** | `P/tick.rs:88-109`: `current_lock_ids` in jedem Durchgang (`:94`), Schreiben unter der Speichersperre nur bei `relocation_due` oder im 60-s-Schritt (`:95`); `P/freeze.rs:354-365` `relocation_due`; `relocate_locked` `:371-394` setzt die Marke vor `move_pair` | `P/tick_tests.rs:146` `project_sync_task_tick_takes_a_changed_lock_id_in_every_pass` (R 7346) | Der Plan C4 „in jedem Durchgang“ ist umgesetzt (`plan.md:328`). A-48 (`fortschritt.md:205-218`, `project-sync.md:393`) nennt jetzt drei Dinge richtig: Takt, beitretendes `start`, Lauf außerhalb eines Auftrags. A-48 nennt auch die vier Schreiber und die Abhilfe. Der Preis der Behebung ist R23-B-01. |
| R22-N-01 (P2) – Marke `hub` unter einer Zwischenkennung bleibt liegen | **behoben** (Lösung 1 der Runde 2) | `P/freeze.rs:191-208` `move_pair`: ist schon eine Kennung `previous_lock_id` gemerkt und ist die verlassene eine andere, geht deren Marke `hub` sofort (`:199-201`) | `P/work_tests.rs:232` `project_sync_task_hub_mark_under_an_intermediate_lock_id_goes` (R 7347) | Geprüfte Annahme: `previous_lock_id` ist nur gesetzt, solange das Paar seit dem Verlassen der gemerkten Kennung nicht bestätigt wurde. Grund: Jede Bestätigung ruft `finish_move` auf (`P/freeze.rs:315-316`, `P/start.rs:263-268`), und `finish_move` leert das Feld (`P/freeze.rs:246`). Unter der Zwischenkennung war das Paar also nie bestätigt. Der Fehler von `freeze_marks::clear` wird verworfen (`:200`). Bleibt die Marke deshalb liegen, nennt `status` sie als „Marke ohne Grund“, und `project cleanup` entfernt sie (`P/cleanup.rs` `judge`). Ein Rückweg besteht damit. |
| R22-N-02 (P2) – A-43: verwaister Job-Zustand | **behoben** im Code (zweite Möglichkeit der Runde 2) und in der Doku | `P/cleanup_setups.rs:97-142` `remove_orphaned_states`: nur IDs der Form `prj-<12>-<8 hex>` (`:147-151`), ohne gespeichertes oder unlesbares Setup (`:113-126`); kein Prüfen, wenn eine Setup-Datei ohne ID unlesbar ist (`:106-112`); Zustände vor den Setups gelesen (`:33-35`); Bereich wie bei den Marken (`:156-169`). Meldung in `status` `P/cleanup.rs:168`, in `cleanup` `:154`. | `P/cleanup_tests.rs:111` `project_sync_task_cleanup_removes_job_states_without_setup` (R 7342) | Gewöhnliche Setups sind nicht betroffen: Ihre IDs sind hexadezimale Zeitstempel ohne `prj-` (`native/crates/transfer/src/syncjobs/core/types.rs:186-192`). A-43 (`fortschritt.md:184-189`, `project-sync.md:388`) nennt drei Dinge: die Folge ohne `cleanup`, die Lücke „Zustand ohne Ergebnis“ und das Zeitfenster zwischen Lesen und Entfernen. |
| R22-N-03 (P2) – A-52 „höchstens 5 s“, Begründung, Kopfzeile | **behoben** (Doku) | `fortschritt.md:245-255`, `project-sync.md:397` (vier Bedingungen, Begründung `waiting_requests`); Kopfzeile `project-sync.md:3` „`A-01` bis `A-52`“, Überschrift `:380` „A-39 bis A-52“ | entfällt (Doku) | Die vier Bedingungen und die Begründung stimmen mit dem Code überein (`P/submit.rs:254-268`, `P/requests.rs:190-191`, `P/pair_gate.rs:22`, `:82-84`). Bedingung (2) nennt das 30-s-Überspringen. Mit R23-B-01 kommt die Dauer eines Durchgangs hinzu. |
| R22-N-04 (P2) – Android-Hauptgerät ohne Dateizugriff antwortet nicht | **behoben** | `D/project_tick.rs:245-265` `execute_checked`: fehlt der Zugriff, ruft er `tick::answer_waiting` mit `jobs::STORAGE_MISSING` auf (`:257-264`); `P/tick.rs:234-285` `answer_waiting` schreibt das Ergebnis `waiting` „Abgabe wartet – Hauptgerät: …“ bzw. „Lösung wartet – …“ (`:249-253`) ohne Quittung | `D/project_tick_tests.rs:107` `project_sync_task_hub_without_file_access_answers_the_request_waiting` (R 7349) | Das Mitglied erfährt den Grund: `submit` des Mitglieds endet beim Ergebnis `waiting` seiner Anfrage (`P/submit.rs:344-350`) und zeigt dessen Text (`:355-361`). A-23 ist in `fortschritt.md:110-114` und `project-sync.md:355` ergänzt. Zum Kommentar „not written again“ und zur Registerzeile siehe R23-N-01. |
| R22-N-05 (a) – R 7287 | **behoben** | Neu `D/job_project_run.rs:209-222` `record_attempt`, aufgerufen in `run_locked` `:133-150` (gleiches Verhalten wie vorher) | `D/job_project_run_tests.rs:18` (R 7287) | Der Test prüft drei Dinge: `record_attempt` mit nicht gespeichertem Ergebnis (`Failed`, keine eigenen Schreibvorgänge); gespeicherter Erfolg nur mit `Runner::Daemon`; `run_from_daemon_with` schreibt `last_verify` nur bei Erfolg. Die Zeile sagt dasselbe. |
| R22-N-05 (b) – R 7298 | **behoben** | wie (a) | `D/job_project_run_tests.rs:112` (R 7298) | Der Test zeichnet die Panik über `record_attempt` mit dem echten `persist_as` auf. Er prüft: gespeichert, kein Laufkennzeichen, `last_attempt`, Notiz „interner Fehler“, keine eigenen Schreibvorgänge. |
| R22-N-05 (c) – R 7297 | **behoben** | – | `P/submit_tests.rs:154` (R 7297) | Der neue Teil löst den Abbruch über Takt und `requests::execute` aus. Er bricht ab, während das zweite von drei Paaren auf seine Paarsperre wartet. Geprüft wird: erstes Paar übertragen, drittes als nicht erreicht genannt, Ergebnis `waiting` mit `SUBMIT_CUT`, keine Quittung, Mitglied bleibt `Submitted`, der nächste Takt reiht die Anfrage wieder ein. |
| R22-N-05 (d) – R 7231 | **behoben** | `P/resolve_course.rs` Ablehnungstext (unverändert seit Runde 1) | `P/resolve_tests.rs:254-262` (R 7231, Zeile ergänzt) | `contains` prüft „der Konflikt ist aufgefrischt“ und „Datei neu lesen, dann erneut `project resolve`“. |
| R22-N-05 (e) – Ignorier-Grund von `project_sync_task_member_state_decides_whether_its_pair_runs` | **behoben**, ohne `#[ignore]` | `P/tick_tests.rs:320-323`; Helfer `run` `:285-299` mit `Runner::Cli`; `remember` nur bei `Runner::Daemon` (`D/job_project_run.rs:53`), auch im Schritt 5 (`:182`) | `P/tick_tests.rs:323` (R 7325, jetzt `crates-task`) | Geprüft, ob der Test noch einen eigenen Prozess braucht: nein (Einzelheiten in Abschnitt 5.1). |

## 2. Neue Befunde

### R23-B-01 (P1) – Die Neubildung der Paarkennung in jedem Durchgang öffnet je Setup das Share-Ziel; ein nicht erreichbares Mitglied hält jeden Takt-Durchgang um Minuten auf

**Grundlage:**
- Plan C9, `plan.md:952-954`: „nur kurze Schritte“.
- Plan C9, `plan.md:967-968`: `background_tick()` alle 5 s; Zustände der Mitglieder mit „Zeitgrenze 3 s je Mitglied, nicht erreichbare 30 s überspringen“; Lebenszeichen alle 60 s.
- Plan C4, `plan.md:325-330`: Kennung „wie der Lauf“ über `connect::resolve_endpoint`, „in jedem Durchgang“.
- A-48 (`fortschritt.md:205-218`, `project-sync.md:393`) und C9-7 (`project-sync.md:327`).

**Beleg:**

1. **Neubildung in jedem Durchgang.** `P/tick.rs:94` ruft in jedem Durchgang `freeze::current_lock_ids(&setups)` auf, vor jedem anderen Schritt des Projekts. Bei `3837426b` geschah das nur im 60-s-Schritt, das heißt in jedem zwölften Durchgang (`D/project_tick.rs:17`, `:140`).
2. **Auflösung je Setup.** `current_lock_ids` (`P/freeze.rs:44-58`) ruft für jedes gewünschte Setup `jobs::lock_id` auf. Gewünscht ist ein Setup je Mitglied und Arbeitsordner (`P/jobs.rs:93-115`). `jobs::lock_id` löst beide Seiten mit `connect::resolve_endpoint` auf (`P/jobs.rs:167-173`).
3. **Was das Auflösen eines `share://direct/`-Orts tut** (Antwort auf Frage 2 der Runde 2):
   - Es ruft `crate::daemon::open_share_backend_for` auf (`C/resolution.rs:43-46`). Das prüft den Worker (`D/ipc_open_client.rs:55`), öffnet in bis zu acht Versuchen (`:60`) je eine TCP-Verbindung zum Worker und schickt `OpenShare` (`:128-131`).
   - Der Worker versucht das Ziel bis zu 45 s lang alle 750 ms (`D/ipc_host.rs:372-401`). Er bricht nur bei einer Ablehnung des Geräts früher ab (`:393`). Der Client wartet bis zu 75 s (`D/ipc_open_client.rs:22`).
   - Jeder erfolgreiche Versuch listet das Wurzelverzeichnis der Freigabe des Mitglieds: `probe_backend_for_target` → `probe_root` (`S/service.rs:142`), `probe_root` = `list_dir("/")` (`S/backend.rs:88-90`).
   - Bei einem UNC-Ort mit gespeicherter Verbindung liest das Auflösen die Verbindungen und das Geheimnis und verbindet sich (`C/resolution.rs:26-40`, `C/connector.rs:404-447`).
4. **Zwei Kommentare stimmen damit nicht:**
   - `P/freeze.rs:42-43` sagt „Resolving opens no connection“.
   - `P/tick.rs:88-93` begründet die Kosten damit, dass `read_member` denselben Schritt „for every member in every pass“ schon gehe. `read_member` öffnet aber nur einmal je Mitglied, nicht je Setup. Und es überspringt ein nicht lesbares Mitglied 30 s lang (`P/pair_gate.rs:82-84`, `RETRY_AFTER` `:22`). `current_lock_ids` überspringt nichts.
5. **Der Takt prüft „Beenden“ nur zwischen zwei Durchgängen** (`D/project_tick.rs:134`, `:161`). `stop_and_join` wartet auf das Ende des laufenden Durchgangs (`:101-107`).

**Fehlerfall:**

1. **Ausgangslage.** Hauptgerät H hat das Projekt „Demo“ mit den Arbeitsordnern `src` und `docs`. Mitglied X (Laptop) ist erreichbar. Mitglied Y ist ein zugeklappter Laptop: das Ziel ist nicht erreichbar, das Gerät hat nicht abgelehnt.
2. **Dauer eines Durchgangs.**
   - `current_lock_ids` löst die zwei Setups von Y auf, je etwa 45 s.
   - Danach öffnet `read_member(Y)` den Ort von Y erneut, weitere etwa 45 s. Die 30-s-Sperre von Y ist inzwischen abgelaufen, weil der Durchgang länger als 30 s dauert.
   - Ein Durchgang dauert damit etwa 135 s statt Bruchteilen einer Sekunde. Danach folgen 5 s Pause.
3. **Lebenszeichen.** Der 60-s-Schritt mit dem Lebenszeichen läuft in jedem zwölften Durchgang (`P/tick.rs:110-122`), also etwa alle 12 × 140 s ≈ 28 min.
4. **Falsche Warnung auf X.** Nach 3 min ohne neues Lebenszeichen (`P/tick.rs:26`, `P/service.rs:196-205`) meldet `project status` auf X die meiste Zeit „Hauptgerät PC: Hintergrunddienst ohne Lebenszeichen seit N min – Abgaben warten.“. Der Dienst von H läuft aber. Ein Agent auf X erhält damit eine falsche Lageangabe.
5. **Verzögerungen.**
   - Eine Abgabe- oder Lösungsanfrage von X wird erst am Ende des Durchgangs eingereiht, in dem der Takt X liest (`P/tick.rs:159-166`), also bis zu etwa 140 s später.
   - `project start` auf X wartet 10 s auf die Antwort von H (`P/start.rs:46`, `:115-130`). Es meldet deshalb regelmäßig „Antwort des Hauptgeräts ausstehend“.
   - Bestätigungen (`confirm_member` `P/tick.rs:150-152`) und das Umsetzen von `left` (`:142-148`) warten ebenso.
6. **Beenden des Dienstes.** Ein Beenden oder ein Neustart für ein Auto-Update wartet bis zum Ende des Durchgangs, also bis zu etwa 135 s.
7. **Mehrere nicht erreichbare Mitglieder.** Die Zeiten addieren sich: (Arbeitsordner + 1) × 45 s je Mitglied. Bei drei solchen Mitgliedern mit je zwei Arbeitsordnern dauert ein Durchgang etwa 400 s. Eine Abgabe eines erreichbaren Mitglieds überschreitet dann leicht `MEMBER_WAIT` = 600 s (`P/submit.rs:22`) und endet mit „Abgabe angenommen, Ergebnis folgt“.
8. **Android-Hauptgerät.** Auch wenn alle Mitglieder erreichbar sind, öffnet der Takt alle 5 s je Setup eine Worker-Verbindung und listet die Wurzel der Freigabe des Mitglieds (Netz und Akku).
9. **Doku.** Unter diesen Bedingungen treffen drei Angaben nicht zu:
   - A-48: „mit laufendem Dienst höchstens ein Takt-Durchgang (5 s)“;
   - C9-7: „alle 5 s“;
   - A-39: „bis 5 s“ (`project-sync.md:384`).

**Einstufung P1:**
- Es ist ein Rückschritt gegenüber `3837426b`, den die Nacharbeit eingeführt hat.
- Er tritt im gewöhnlichen Betrieb ein: ein Mitgliedsgerät ist aus oder ohne Netz.
- Er bricht die Zusagen von Plan C9 (kurze Schritte, 3 s je Mitglied, 30 s Überspringen, Lebenszeichen alle 60 s).
- Er erzeugt auf jedem erreichbaren Mitglied eine falsche Warnung.
- Er verzögert Anfragen, Bestätigungen und das Beenden des Dienstes um Minuten.
- Kein Datenverlust: Die Läufe der Paare prüfen den Zustand des Mitglieds vor jedem Lauf selbst (`D/job_project_run.rs:54`).

**Geforderte Änderung:**
1. Die Kennungen außerhalb des 60-s-Schritts nur dort neu bilden, wo eine geänderte Kennung einen Schreiber freilässt: Projekte in `Active`. Und nur für Mitglieder, deren Zustand derselbe Durchgang gültig gelesen hat. Mitglieder, die `pair_gate` überspringt oder nicht lesen konnte, auslassen.
2. Alternative zu Nr. 1: die Kennungen eines Mitglieds aus dem Backend bilden, das `read_member` in diesem Durchgang ohnehin öffnet. Das ist eine Öffnung je Mitglied statt je Setup und Ordner.
3. In jedem Fall gilt die Grenze aus C9: höchstens 3 s je Mitglied, ein nicht erreichbares 30 s überspringen.
4. Die Kommentare `P/freeze.rs:42-43` und `P/tick.rs:88-93` berichtigen. Ebenso A-48 (`fortschritt.md:205-218`, `project-sync.md:393`), C9-7 (`project-sync.md:327`) und A-39 „bis 5 s“ (`project-sync.md:384`). Die tatsächliche Grenze nennen.
5. Test ergänzen: Ein Mitglied, dessen Ort sich nicht öffnen lässt, darf einen gewöhnlichen Durchgang nicht verzögern. Der Durchgang muss weiter die Anfrage und die Bestätigung eines anderen Mitglieds bearbeiten. Ein Einhängepunkt dafür ist `resolve_fixture` in `C/resolution.rs:20-24`.

### R23-B-02 (P1, Grenze R2 → R4) – Der Brückentest der unterbrochenen Abgabe setzt das alte Verhalten von `submit_hub` voraus und scheitert

**Grundlage:**
- R12-N-01, R42-B-02 (Engine), `472cc7b6`: `Submitting` gibt es nur noch unter der Projektsperre.
- A-49 (`fortschritt.md:219-227`).
- Vertrag, den R2 liefert: `P/submit.rs:81-86`.

**Beleg:**
- `submit_hub` liest den Zustand vor dem Warten (`P/submit.rs:93-97`). `Submitting` speichert erst `begin_hub` unter der Projektsperre (`:98-103`, `:182-217`). Während des Wartens bleibt der Zustand `Active`. Der Engine-Test `P/submit_flow_tests.rs:417` (R 7341) prüft genau das (`:434-450`).
- Der Brückentest `M/project_tests.rs:243` `project_sync_task_bridge_status_reports_an_interrupted_submit` (R 7307, Suite `crates-task`, läuft unter Linux) setzt das Gegenteil voraus:
  - Er hält die Projektsperre (`:249-250`, Kommentar „the submit waits in `Submitting`“).
  - Er startet `project.submit`. Die Brücke ruft die Engine-Abgabe direkt auf (`M/project.rs:59-64`).
  - Er wartet bis zu 60 s auf `phase == "submitting"` (`:256`, Helfer `:125-135` mit `assert!(… < deadline, "status did not change")`).
- Seit `472cc7b6` wurde die Testdatei nicht geändert (`git log 3837426b..413c1556` auf die Datei: leer).

**Fehlerfall:** Die Suite führt R 7307 aus. Der Zustand bleibt `Active`, solange der Test die Sperre hält. `wait_status` scheitert nach 60 s mit „status did not change“. Damit scheitert `crates-task` unter Linux bei jeder Ausführung.

Die Folgeschritte prüfen ebenfalls ein Verhalten, das es nicht mehr gibt:
- Nach `:261` soll „the order stays `Submitting`“ gelten.
- Nach `:271` soll `submit_interrupted` `true` sein.

Ein Abbruch während des Wartens auf die Sperre lässt jetzt `Active`, und `submit` meldet „abgebrochen – Abgabe erneut aufrufen“ (`P/submit.rs:150-153`). Die Android-Seite von A-49 („Abgabe fortsetzen“ nach unterbrochener Abgabe) bleibt damit ohne gültigen Test.

**Einstufung P1:**
- Die einzige Suite des Kandidaten scheitert sicher.
- Die Abdeckung der Android-Seite von A-49 fällt weg.
- Die Testdatei gehört zum Bereich R4. Ursache ist aber die Vertragsänderung in R2, deshalb steht der Befund hier.

**Geforderte Änderung:**
1. R 7307 anpassen. Die unterbrochene Abgabe wie im Engine-Test `P/submit_tests.rs` (R 7300) herstellen: `Submitting { seq }` ohne Sperrhalter in die Arbeitsdatei schreiben, statt eine wartende Abgabe abzubrechen.
2. Getrennt prüfen, dass eine auf die Sperre wartende und dabei abgebrochene Abgabe `Active` lässt und kein `submit_interrupted` meldet.
3. Die Zeile R 7307 nachführen.

### R23-N-01 (P2) – `answer_waiting` schreibt Arbeitsdatei und Antwortdatei in jedem Durchgang neu; Kommentar und Registerzeile sagen das Gegenteil; keine Nachprüfung der Quittung

**Grundlage:** R22-N-04; R 7349.

**Beleg:**
1. **Neu schreiben in jedem Durchgang.**
   - Der Takt reiht eine nicht quittierte Anfrage in jedem Durchgang wieder ein (`P/tick.rs:153-166`, `D/project_tick.rs:147-154`). Bei fehlendem Zugriff ruft der Lauf-Faden jedes Mal `answer_waiting` auf.
   - Dessen Abschluss lässt nur das Ergebnis unverändert (`P/tick.rs:267-281`).
   - `answers::update_reply` → `update_reply_locked` (`P/answers.rs:29-55`) vergibt aber jedes Mal eine neue Folgenummer (`:41`), schreibt die Arbeitsdatei (`:42`) und signiert und veröffentlicht die Antwortdatei neu (`:43-53`).
2. **Kommentar und Registerzeile.**
   - Der Kommentar `P/tick.rs:232-233` sagt „the same answer already given is not written again“.
   - R 7349 sagt „im nächsten Durchgang nicht neu geschrieben“.
   - Der Test prüft nur, dass `at_ms` und `text` des Ergebnisses gleich bleiben (`D/project_tick_tests.rs:154-160`).
3. **Keine Nachprüfung der Quittung.**
   - `answer_waiting` liest `last_request_id` ohne Speichersperre und ohne Projektsperre (`P/tick.rs:240-248`).
   - Im Abschluss prüft es nicht, ob die Anfrage inzwischen quittiert ist.
   - Eine Abgabe des Hauptgeräts, die wartende Anfragen unter der Projektsperre ausführt (`P/submit.rs:108-131`), kann dazwischen das Endergebnis schreiben. `answer_waiting` überschreibt es dann mit `waiting`. Weil die Anfrage quittiert ist, wird sie nie wieder eingereiht.
   - Dieses Fenster ist auf Android nur theoretisch offen, weil die Abgabe des Hauptgeräts selbst den Zugriff verlangt (`P/jobs.rs:189-199`).
4. **Vergleich mit dem Bestand.** Der bestehende Wartezweig bei Pause oder eigenem Auftrag (`P/requests.rs:204-225`) schreibt ebenfalls bei jedem Aufruf neu. Er läuft aber unter der Projektsperre.

**Fehlerfall:** Ein Android-Hauptgerät ist stundenlang ohne „Zugriff auf alle Dateien“. Es schreibt dann je wartendem Mitglied etwa alle 5 s die Arbeitsdatei und eine neu signierte `reply`-Datei.

**Geforderte Änderung:**
1. Im Abschluss die Anfrage unter der Speichersperre nur beantworten, wenn sie noch offen ist (`reply.last_request_id`).
2. Ohne Änderung nichts schreiben, oder den Kommentar `P/tick.rs:232-233` und R 7349 auf „Ergebnis unverändert“ berichtigen.

### R23-N-02 (P2) – Ein dauerhafter Fehler beim Setzen der Marke bricht jetzt jeden Durchgang des Projekts ab, nicht nur den 60-s-Schritt

**Beleg:**
- `relocate_locked` endet mit `?` (`P/tick.rs:104`), wenn `freeze_marks::set` scheitert (`P/freeze.rs:389-390`).
- Die Arbeitsdatei wird dann nicht geschrieben. `relocation_due` bleibt also wahr (`P/freeze.rs:354-365`), und der nächste Durchgang scheitert an derselben Stelle.
- `hub_tick` kehrt damit in jedem Durchgang vor den Schritten `:129-167` zurück. Für dieses Projekt fallen weg: eigene Bestätigung, Lesen der Mitglieder, Antworten `confirmed`/`pending`, Einreihen der Anfragen, Umsetzen von `left`.
- Die Notiz wird nur einmal protokolliert (`D/project_tick.rs:141-146`).
- Bei `3837426b` traf dieser Abbruch nur jeden zwölften Durchgang.

**Fehlerfall:** Der Markenordner ist nicht beschreibbar (A-42) oder der Datenträger ist voll. Gleichzeitig ändert sich während eines Auftrags eine Paarkennung. Eine Abgabeanfrage eines Mitglieds wird dann nie eingereiht. `submit` auf dem Mitglied endet nach 600 s ohne Grund mit „Abgabe angenommen, Ergebnis folgt“.

**Einstufung P2:** Der Fall verlangt einen Speicherfehler. Kein Datenverlust, weil eine fehlende Marke nichts löscht und ein unlesbarer Markenordner jede Paarsperre ohnehin sperrt (A-42).

**Geforderte Änderung:** Einen Fehler der Neubildung in einem gewöhnlichen Durchgang als Notiz festhalten und mit den Schritten der Mitglieder fortfahren.

## 3. Abweichungen im Bereich R2 (vom Auftrag genannt)

| Abweichung | Begründung tragfähig? | Folge für Nutzer/Agenten genannt? | Anmerkung |
|---|---|---|---|
| A-23 (`fortschritt.md:110-114`, `project-sync.md:355`) | ja | ja: `waiting` mit Grund bei fehlendem Dateizugriff; Anfrage bleibt offen | Stimmt mit `D/project_tick.rs:257-264` und `P/tick.rs:249-253` überein. |
| A-39 (`fortschritt.md:172-177`, `project-sync.md:384`) | ja | ja, mit Warnung in `status` | „bis 5 s“ gilt nicht, wenn ein anderes Mitglied nicht erreichbar ist (R23-B-01). |
| A-43 (`fortschritt.md:184-189`, `project-sync.md:388`) | ja | ja: Folge ohne `cleanup`, Zustand ohne Ergebnis, Zeitfenster | Stimmt mit `P/cleanup_setups.rs:88-96` überein. |
| A-48 (`fortschritt.md:205-218`, `project-sync.md:393`) | ja für `status` und die Schreibprüfung: jedes Auflösen öffnet das Share-Ziel (R23-B-01, Beleg Nr. 3) | teilweise | Die Grenze „höchstens ein Takt-Durchgang (5 s)“ gilt nur, solange jedes Mitglied erreichbar ist. „die Arbeitsdatei wird nur bei geänderter Kennung geschrieben“ lässt den 60-s-Schritt aus, der sie immer schreibt (`P/tick.rs:95`). Siehe R23-B-01, Nr. 4 der geforderten Änderung. |
| A-52 (`fortschritt.md:245-255`, `project-sync.md:397`) | ja (Begründung aus `submit::waiting_requests`) | ja | R22-N-03 ist erledigt. |

Abweichungen früherer Runden prüfe ich nur dort erneut, wo die Änderungen seit `3837426b` sie berühren:
- A-42 über R23-N-02;
- A-49 über R23-B-02.

Für alle übrigen Abweichungen des Bereichs gilt das Urteil der Runde 2.

## 4. Prüfung der Änderungen seit `3837426b` im Bereich R2

| Gegenstand | Beleg | Ergebnis |
|---|---|---|
| `submit_hub` unter der Projektsperre (`472cc7b6`) | `P/submit.rs:87-167`, `begin_hub` `:182-217`, `finish_hub` `:220-250` | Sperrreihenfolge eingehalten: Projektsperre (`:98`), darin die Speichersperre (`:183`, `update_work` `:226`); vor dem Warten wird keine Sperre gehalten (`:93`). Alle Kombinationen aus erwartetem und vorgefundenem Zustand geprüft (`:185-213`). Nicht unterbrochen gilt eine Abgabe, deren Prozess noch lebt (`P/service.rs:284-293`). Während des Wartens bleiben die Marken `hub` liegen, weil der Zustand `Active` bleibt. Ein Fehler nach dem Speichern von `Submitting` in `begin_hub` (`:215-216`) läuft als `Stop::Refused` ohne „erneut aufrufen“. Der Kommentar `:173` („Nothing changed“) trifft dann nicht zu. Das ist kein Rückschritt: Bei `3837426b` endete derselbe Fehler ebenfalls ohne Hinweis. `status` von CLI und MCP setzt die Abgabe fort. Der Abnehmer in `mobile`: siehe R23-B-02. |
| `bind_submitting` (`0c6cf452`) | `P/submit.rs:200-205`, `:322-330` | Nur ohne laufenden Auftrag. Die Sitzungslogik gehört zum Bereich R3 und ist hier nicht bewertet. |
| `move_pair`, `relocation_due` | `P/freeze.rs:191-208`, `:354-365` | ok (Abschnitt 1, R22-N-01 und R22-B-01). `relocation_due` bleibt nach einem gelungenen Schreiben falsch, weil `relocate_locked` alle Kennungen übernimmt und jedes betroffene Paar umzieht (`:376-392`). Es entsteht also kein Schreiben in jedem Durchgang. Ausnahme: der Fehlerfall R23-N-02. |
| Neubildung in jedem Durchgang | `P/tick.rs:88-109` | Die Speichersperre wird erst nach dem Auflösen genommen (`:94` vor `:96`). Das Auflösen hält also keine Sperre auf. Kosten: R23-B-01. |
| `answer_waiting`, `execute_checked` | `P/tick.rs:234-285`, `D/project_tick.rs:245-265` | Nur die Speichersperre, keine Projektsperre: keine Umkehr der Sperrreihenfolge. Die Anmeldung ohne Zugriff setzt den Abbruch des Lauf-Fadens. `begin_run` setzt ihn für die nächste Anfrage zurück (`D/project_tick.rs:214-221`). Siehe R23-N-01. |
| `lock_refused` | `D/job_project.rs:168-175`, `:345` | ok. Ein Warten, das nach 600 s ohne Sperre endet, liefert `WouldBlock` (`P/run_lock.rs:78-84`) und bleibt `Busy`. |
| `record_attempt` | `D/job_project_run.rs:133-150`, `:209-222` | Gleiches Verhalten wie `persist_as` + `recorded_outcome` + `own_writes` bei `3837426b`. |
| Aufräumen der Job-Zustände | `P/cleanup.rs:150-177`, `:190-216`; `P/cleanup_setups.rs` | ok (Abschnitt 1, R22-N-02). `remove_job_state` nimmt die Sperre des Job-Zustands nicht. Das ist dasselbe Muster wie bei `remove_managed` (`native/crates/transfer/src/syncjobs/os/shared/job_state_store.rs:293-302`). Ein Lauf, der danach speichert, legt den Zustand neu an. `status` nennt ihn dann wieder. |
| `start.rs` | `P/start.rs:219`, `:336`, `:356` | Nur die Signatur `bind_starting(seq, now)`. Der Ablauf von `start_hub` ist unverändert. |
| `jobs::wanted` mit `fold_case` | `P/jobs.rs:86-90`; Adapter `native/crates/engine/src/project/os/linux_os.rs:7`, `windows.rs:6`, gewählt in `os/mod.rs:6-11` | ok. Die Plattformtatsache kommt als `bool` in `core::rules`. Die Regeln selbst gehören zum Bereich R1. |
| `local_locations` | `P/connection.rs:122-150`, `P/service.rs:227` | ok. Bestehende Tests: Kein Test verlangt eine leere oder gezählte Warnungsliste im `status` eines Hauptgeräts. Gesucht mit `git grep` nach `warnings.is_empty()`, `warnings.len()`, `["warnings"]` in `engine`, `cli`, `gui`, `mobile`. Einziger Treffer außerhalb von `share_check_tests.rs`/`connection_tests.rs` ist `M/project_tests.rs:272`, und der prüft nur mit `any`. |

## 5. Neue und geänderte Tests gegen ihre Registerzeile

Jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile. Gezählt habe ich mit `grep -c -P "\t<Name>\t"` je Name.

| Zeile | Test (Datei:Zeile) | Prüft der Test, was die Zeile behauptet? |
|---|---|---|
| R 7346 (neu) | `P/tick_tests.rs:146` | ja: gewöhnlicher Durchgang, neue Kennung in `lock_ids`, Marke darunter, bestätigt, alte Marke weg, Schreiber vorher nicht, danach abgelehnt |
| R 7347 (neu) | `P/work_tests.rs:232` | ja |
| R 7325 (geändert, jetzt `crates-task`) | `P/tick_tests.rs:323` | ja; Prozessfrage siehe 5.1 |
| R 7297 (geändert) | `P/submit_tests.rs:154` | ja |
| R 7341 (neu) | `P/submit_flow_tests.rs:417` | ja. Die Ablehnungsfälle ruft der Test über `begin_hub` ohne Projektsperre auf. Die Prüflogik liegt ganz in `begin_hub`, deshalb deckt das die Zeile. |
| R 7231 (geändert) | `P/resolve_tests.rs:235` | ja (Hinweistext jetzt geprüft) |
| R 7348 (neu) | `P/service_status_tests.rs:126` | ja |
| R 7327 (geändert, Suite `project-sync-task`) | `P/service_status_tests.rs:57` | ja: Die Zeile nannte schon „Zustand bleibt Idle, status meldet STALE_GATE“, der Test prüft es jetzt (`:102-111`) |
| R 7349 (neu) | `D/project_tick_tests.rs:107` | teilweise: „im nächsten Durchgang nicht neu geschrieben“ prüft der Test nicht (nur `at_ms` und `text`), und der Code schreibt neu (R23-N-01) |
| R 7350 (neu) | `D/job_project_tests.rs:313` | ja |
| R 7287 (geändert) | `D/job_project_run_tests.rs:18` | ja |
| R 7298 (geändert) | `D/job_project_run_tests.rs:112` | ja |
| R 7342 (neu) | `P/cleanup_tests.rs:111` | ja. „von status genannt“ prüft der Test über `orphans_in`, das `status` aufruft (`P/service.rs:236`). „ein erneut hinzugefügtes Mitglied übernimmt ihn nicht“ prüft er über den leeren Zustand nach `cleanup` (`load_job_state(&left)` ohne `last_result`), nicht über ein echtes erneutes Hinzufügen. |
| R 7343 (neu, Inhalt Bereich R1) | `P/cleanup_tests.rs:175` | ja. Der Rat „vor `project cleanup` reparieren“ ist nicht eigens geprüft. Er steht aber im selben Text wie das geprüfte „Arbeitsordner sind ungeschützt“ (`P/cleanup.rs:182-186`). |
| R 7278 (geändert, Inhalt Bereich R3) | `P/member_reply_tests.rs:37` | ja |
| R 7307 (unverändert, Bereich R4) | `M/project_tests.rs:243` | **nein, der Test scheitert** (R23-B-02) |

### 5.1 `project_sync_task_member_state_decides_whether_its_pair_runs` ohne eigenen Prozess

Geprüft wurden alle prozessweiten Zustände, die der Test berührt:
- **Gedächtnis unlesbarer Mitglieder** (`P/pair_gate.rs:26`): Der Test läuft über `run` mit `Runner::Cli`. Damit ist `remember` falsch (`D/job_project_run.rs:53`). `read_member` liest das Gedächtnis nicht (`P/pair_gate.rs:82`) und schreibt es nicht (`:118-120`). Das gilt auch für Schritt 5 (`D/job_project_run.rs:182`). Ein anderer Test, der `dev-x` dort einträgt, ändert also nichts an diesem Test, und dieser Test trägt nichts ein.
- **Projektsperre, Paarsperre, Job-Zustand, Marken:** jeweils unter der eigenen, zufälligen Projekt-ID bzw. den daraus gebildeten Kennungen.
- **`status_in` auf X:** liest die Merkdatei des Host-Tors und den Herzschlag nur. Die Aufräumprüfung liest Job-Zustände ohne zu schreiben (`Mode::Report`).
- **Nur beim Dienst:** `own_writes` (`D/job_project_run.rs:218-220`) und das Ruhegedächtnis `note_once` (`D/job_project.rs:189-221`) gelten nur für `Runner::Daemon` bzw. `run_from_daemon`.

Ergebnis: Der Test braucht keinen eigenen Prozess mehr.

Kein Test ist gelaufen (siehe Kopf). „ja“ heißt nur, dass die Zusicherungen im Testcode die Behauptung der Zeile abdecken.

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- **Bestehende Sync-Setups und ihre gespeicherte Bedeutung:** unverändert.
  - Das Aufräumen entfernt nur Job-Zustände von IDs `prj-<12>-<8 hex>` ohne Setup (`P/cleanup_setups.rs:147-151`).
  - Gewöhnliche Setup-IDs haben diese Form nicht.
  - `transfer`, `storage`, `core` und `native/src` sind seit `3837426b` unverändert (`git diff --stat` leer).
- **bisync-Lauf und Basis:** unverändert. `remove_job_state` entfernt nur Zustands-, Sperr- und Fehlerkopie-Datei, nicht die Sync-Basis (`job_state_store.rs:293-302`).
- **Wiederholungen:** unverändert (`record_attempt` verhält sich wie vorher). Eine Projektsperre, die sich nicht öffnen lässt, endet jetzt `Failed` statt `Busy` (`D/job_project.rs:168-175`). Sie läuft damit in die gewöhnliche Fehlerserie.
- **Abbruch:**
  - Ein Abbruch während des Wartens auf die Projektsperre lässt `Active` stehen (`P/submit.rs:150-153`).
  - Das Beenden des Dienstes wartet einen ganzen Takt-Durchgang ab. Bei einem nicht erreichbaren Mitglied sind das jetzt Minuten (R23-B-01, Nr. 6).
- **Rechte:** Android ohne Dateizugriff beantwortet Anfragen jetzt mit `waiting` (R22-N-04).
- **Sicherungen und Konfliktkopien:** kein geänderter Weg.
- **Datenverlust:** Ich habe keinen neuen Weg gefunden, der eine Datei ohne Sicherung überschreibt oder löscht.
  - Das Fenster aus R22-B-01 ist bei erreichbaren Mitgliedern auf einen Durchgang verkürzt.
  - Bei nicht erreichbaren Mitgliedern verlängert sich der Durchgang (R23-B-01). Die Läufe der Paare prüfen den Zustand des Mitglieds aber vor jedem Lauf selbst.
- **Sicherheit:** keine Änderung an Signaturen, Freigaben oder Host-Tor im Bereich R2.
- **Nebenläufigkeit:**
  - Projektsperre vor Speichersperre in `submit_hub` (`P/submit.rs:98`, `:183`, `:226`) und in `execute_checked` → `requests::execute`.
  - `answer_waiting` nimmt nur die Speichersperre.
  - Der Takt löst die Endpunkte ohne Sperre auf und nimmt die Speichersperre erst danach (`P/tick.rs:94-96`).
  - Keine umgekehrte Reihenfolge gefunden.
  - Zum Lesen der Quittung ohne Sperre in `answer_waiting` siehe R23-N-01.
- **Windows/Linux/Android:**
  - `project/core` bekommt kein `cfg`, kein `std::os` und keine Plattform-Crate dazu (`git diff 3837426b..413c1556 -- native/crates/engine/src/project/core/`, Suche ohne Treffer).
  - `fold_case` liegt im OS-Adapter.
  - Android-Folgen: R23-B-01 Nr. 8 und R23-N-01.

## 7. Projektregeln

- **Schichten:**
  - `P/` nutzt `crate::daemon::job_project::with_project_lock` und `D/` nutzt `crate::project::tick::answer_waiting`. Beides liegt in derselben Crate `engine`.
  - `P/cleanup_setups.rs` nutzt `crate::syncjobs::{load_results, load_report, remove_job_state}` aus `transfer`, also eine tiefere Schicht.
  - Kein Verweis nach oben.
- **`core/` frei von Plattformcode:** eingehalten (Abschnitt 6).
- **Kein `unwrap`/`expect`/`panic!` in Produktionspfaden:** In den Produktionsdateien des Bereichs kommt keiner hinzu. Die einzigen neuen Treffer sind:
  - `unwrap_or_default()` in `P/tick.rs:245`;
  - `unwrap_or(project)` in `P/cleanup_setups.rs:174`;
  - `.unwrap()` im Testmodul von `P/jobs.rs`.
- **Dateigröße unter 500 Zeilen und 50 KiB:** eingehalten für jede neue oder geänderte Datei des Bereichs. Die größten sind:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `P/cleanup.rs` | 492 | 18620 |
  | `P/tick_tests.rs` | 472 | 19378 |
  | `P/submit_flow_tests.rs` | 467 | 18024 |
  | `P/freeze.rs` | 438 | 17075 |
  | `D/job_project_tests.rs` | 436 | 16022 |
  | `D/job_project.rs` | 430 | 14500 |

  `P/cleanup.rs` liegt 8 Zeilen unter der Grenze. Die nächste Erweiterung verlangt eine Auslagerung.
- **Register:**
  - Jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile (Abschnitt 5).
  - Inhaltlich weicht R 7349 ab (R23-N-01).
  - R 7307 beschreibt ein Verhalten, das `472cc7b6` entfernt hat (R23-B-02).

## 8. Offene Fragen

1. **Frage Q1 aus Runde 1:** Bieten die Oberflächen beim Hinzufügen eines Mitglieds einen lokalen Pfad an? Das liegt außerhalb von R2 und ist nicht erneut geprüft. Seit dieser Runde warnt `status`, wenn der Fall eintritt.
2. **Frage 2 der Runde 2:** Öffnet `connect::resolve_endpoint` eine Share-Verbindung? Beantwortet in R23-B-01, Beleg Nr. 3: ja, für `share://direct/` (Worker-Verbindung und `list_dir("/")`) und für UNC mit gespeicherter Verbindung. Für lokale Pfade nicht.
3. **Annahme (gekennzeichnet):** Ein nicht erreichbares, nicht ablehnendes Gerät kostet je Öffnung etwa 45 s. Das folgt aus dem Lesen von `D/ipc_host.rs:372-401`. Gemessen habe ich es nicht.
4. **Ob der Prüfer des Bereichs R4 R23-B-02 ebenfalls meldet,** ist mir nicht bekannt.

## 9. Gelesene Dateien

- **Auftrag:** `/tmp/aw/t2r3/full_r2.md`.
- **Planung und Doku:**
  - unter `docs/plaene/2026-12-08-project-sync/`:
    - `vier-augen-umsetzung-review-r2-runde2.md` (ganz);
    - `fortschritt.md` (Zeilen 108-116, 160-359);
    - `plan.md` (C4 `:325-334`, C9 `:948-975`);
    - `suite-zuordnung.md` (Abschnitt „Nachtrag: Tor 2 Runde 2“);
    - `vier-augen-plan-review-7.md` (nur Suchtreffer zu B7-01 bis B7-05, N7-01 bis N7-03);
  - `docs/oberflaechen/project-sync.md` (Zeilen 3, 123, 184, 327, 355, 380-397, 414);
  - `docs/tests/register.tsv` (Zeilen der Tabelle in Abschnitt 5 und die geänderten Zeilen aus `git diff`);
  - `AGENTS.md` (im Kontext).
  - Nicht gelesen: `auftrag.md`, Abschnitt 7 von `vier-augen-plan-review-7.md` als Ganzes, `docs/superpowers/plans/2026-09-25-android-apk/api.md`.
- **Engine, `P/`:**
  - ganz gelesen: `freeze.rs`, `tick.rs`, `submit.rs`, `jobs.rs` (Zeilen 1-215), `cleanup_setups.rs`;
  - Ausschnitte: `cleanup.rs`, `connection.rs`, `service.rs`, `start.rs`, `pair_gate.rs`, `requests.rs`, `answers.rs`, `run_lock.rs`, `env.rs`;
  - Diffs: `cleanup.rs`, `jobs.rs`, `start.rs`, `service.rs`, `connection.rs`;
  - Tests: `tick_tests.rs` (Ausschnitte), `work_tests.rs`, `submit_tests.rs`, `submit_flow_tests.rs`, `resolve_tests.rs`, `service_status_tests.rs`, `cleanup_tests.rs`, `member_reply_tests.rs` (jeweils Diff, dazu Ausschnitte);
  - außerhalb von `P/`: `native/crates/engine/src/project/core/work.rs` (`order_seq`), `native/crates/engine/src/project/os/mod.rs`, `native/crates/engine/src/project/os/linux_os.rs`.
- **Engine, `D/`:**
  - ganz gelesen: `project_tick.rs`;
  - Ausschnitte: `job_project.rs`, `job_project_run.rs`, `ipc_open_client.rs`, `ipc_host.rs`, `ipc_client.rs`;
  - Tests: `project_tick_tests.rs`, `job_project_tests.rs`, `job_project_run_tests.rs` (Diffs).
- **Engine, sonstige:** `C/resolution.rs`, `C/connector.rs` (Ausschnitt), `S/service.rs` (Ausschnitt), `S/backend.rs` (Ausschnitt).
- **Mobile:** `M/project_tests.rs` (Zeilen 125-150, 215-300), `M/project.rs` (Suchtreffer `submit`).
- **Transfer:** `native/crates/transfer/src/syncjobs/os/shared/job_state_store.rs` (`remove_job_state`), `results.rs` (`load_results`), `syncjobs/core/types.rs` (`gen_id`, `SyncJob::new`).
- **Suite:** `native/test-project-sync-task.py` (Diff).
- **Geschriebene Datei:** nur dieses Protokoll.
