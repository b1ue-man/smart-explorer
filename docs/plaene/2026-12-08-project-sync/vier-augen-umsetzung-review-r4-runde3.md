# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 3, Bereich R4 – Oberflächen und Auslieferung

Urteil: revisions

Offene Befunde im Bereich R4: P0 = 0, P1 = 1 (R43-B-01), P2 = 3 (R4-N-08 aus Runde 1; neu R43-N-01 und R43-N-02).

Grund des Urteils: R43-B-01 (P1) ist offen; `approved` verlangt null offene P0- und P1-Befunde. Den Befund
R42-B-01 (P1) aus Runde 2 bestätige ich als behoben (Abschnitt 2). Von den sieben Befunden aus Runde 2 sind sechs
behoben. R42-N-04 ist im Produktcode behoben. Der zugehörige Suite-Test wurde aber nicht nachgezogen, daraus folgt
R43-B-01. R4-N-08 aus Runde 1 bleibt offen.

## 1 Grundlage und Vorgehen

- Kandidat: `main` bei `413c155691cf7b2df3b16dbe829353f96a85fe11` (lokal, nicht gepusht). Kandidat aus Runde 2:
  `3837426b140fb1fcad2de7adbbc297a1a0631cc5`. Während der Prüfung gab `git rev-parse HEAD` den Kandidaten aus, und
  `git status --short` blieb leer. Jede Angabe `Datei:Zeile` gilt für `413c1556`. Rust-Pfade ohne Präfix liegen
  unter `native/crates/`.
- Geprüft wurden:
  - `git diff 3837426b..413c1556` für jede Datei des Bereichs aus dem Auftrag;
  - die Commits `fffcc202` (Suite), `472cc7b6` (Abgabe des Hauptgeräts unter der Projektsperre, als Grenze zu
    R42-B-02) und `0c6cf452` (Nacharbeit Runde 2);
  - die Doku-Commits `23dd38b9`, `733d5434` und `413c1556`.
- Weiter verfolgt habe ich die Aufrufer und Aufgerufenen, von denen ein Befund abhängt:
  - `sync_run_state.rs` `desktop_sync_active`/`drain_desktop_sync_workers` mit allen Aufrufern (`dialogs.rs:105`,
    `shutdown.rs:35-36`, `sync_exit_gate.rs:58-59`);
  - `projects_jobs.rs` `take_project_runs`;
  - `job_project.rs` `run_from_daemon_with` mit `job_supervisor.rs` `finish` und `catch_up.rs`
    `observe_completed`;
  - `service.rs` `interrupted`, `submit.rs` `begin_hub`/`finish_hub` und `run_lock.rs` `try_lock`/`lock_wait`.
- Arbeitsweise: nur lesend. Benutzt habe ich Read, `grep`, `sed`, `awk`, `wc`, `git diff`, `git show`, `git log`
  und `git grep`. Dazu kamen zwei Python-Auswertungen über die Standardeingabe (`python3 -I -`). Sie lesen nur
  Quelltext und verfolgen für jede Datei mit einem `project_sync_task_`-Test die `mod`-Kette bis zur `lib.rs` ihres
  Crates. Gemäß Auftrag gab es keinen Build, keinen `cargo`-Aufruf, keinen Test, keinen Commit und keinen Push.
- Abweichung vom Schreibumfang: Ich habe versehentlich die Hilfsdatei `/tmp/aw_new_tests.txt` mit einer
  Namensliste angelegt und sie im selben Arbeitsgang wieder gelöscht. Im Repository habe ich außer diesem Protokoll
  nichts geschrieben.
- Nur zitiert, nicht wiederholt, sind diese Feststellungen des Hauptagenten vom 2026-12-08:
  - `cargo check --workspace --all-targets` endete bei `0c6cf452` unter Linux und für `x86_64-pc-windows-gnu`
    mit Exit-Code 0 und ohne Fehler;
  - die Commits nach `0c6cf452` ändern nur Dokumentation;
  - `python3 native/test-register.py` meldet 7353 Tests, jeder registriert;
  - rustfmt wurde auf jede geänderte Rust-Datei angewendet.
- Es ist kein Test gelaufen, und die Remote-Suite lief nicht, weil kein Push möglich ist. Verhalten ist deshalb nur
  aus dem Code beurteilt. „Test prüft X“ heißt hier: Der Testcode stellt X fest. Ob der Test grün ist, ist nicht
  belegt. „Test scheitert“ heißt: Nach Lesung des Codes kann eine bestimmte Zusicherung nicht halten.
- Arbeitsweise-MCP: Die Umgebung bietet kein Werkzeug `skill_message`; die Werkzeugsuche fand es nicht. Den Aufruf
  des Skills `arbeitsweise` hat die Rechteprüfung des Hosts abgelehnt. Den Lader `adapter.mjs read` habe ich nicht
  ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet. Grundlage sind daher nur der Auftrag und
  `AGENTS.md`.

## 2 Bestätigung von R42-B-01 (P1)

Ergebnis: **behoben.**

- `native/test-project-sync-task.py:189-199` (`module_gates`) liest jede `#[cfg(...)]`-Zeile, auf die in einer
  `native/crates/*/src/lib.rs` unmittelbar `mod <name>;` folgt. Unter dem Ordner und der Datei dieses Moduls gilt
  ihr Text als Sperre. `:215` hängt diese Sperren in `gated_elsewhere` an. `mobile/src/lib.rs:12-13`
  (`#[cfg(any(target_os = "android", all(unix, test)))] pub mod mobile;`) ergibt die Sperre
  `any(target_os = "android", all(unix, test))`. Sie enthält „unix“, liegt unter Windows also in `other` (`:211`).
  Jede Datei unter `crates/mobile/src/mobile/` gilt damit unter Windows als gesperrt.
- Pfadvergleich: Sowohl `speed.source_files()` (`native/test-speed-setup-task.py:346-348`) als auch `module_gates`
  bilden ihre Pfade aus `NATIVE = Path(__file__).resolve().parent`. `root in path.parents` vergleicht also Pfade
  gleicher Form.
- Vollständigkeit, statisch geprüft: In 55 Dateien gibt es 170 Funktionen `project_sync_task_…`, alle unter
  `native/crates`. Unter `native/src` und im Crate `android-bridge` gibt es keine. Für jede der 55 Dateien habe ich
  die `mod`-Kette bis zur `lib.rs` verfolgt, auch über `#[path]`.
  - Eine Sperre außer `cfg(test)` tragen nur die drei Dateien im Modul `mobile`:
    - `mobile/src/mobile/core/location.rs`
    - `…/domains/project_tests.rs`
    - `…/domains/sync_attempt_tests.rs`
  - Sie enthalten zusammen sieben Tests.
  - Keine Testfunktion mit diesem Präfix trägt selbst ein OS-`cfg`. Die Treffer `hook_managed_tests.rs:60`,
    `:159` gehören zu `masks_lock_task_…`-Tests, `project_guard_tests.rs:255` ist ein Block im Test.
  - Unter Windows fehlen also genau diese sieben Tests in der Liste, und alle sieben werden entschuldigt. Unter
    Linux fehlt keiner.
- `speed.stage_unit` erwartet nur gelistete Tests (`test-speed-setup-task.py:693-701`). Den Rest meldet sie nur zur
  Information (`:702-712`). Auch dort scheitert also nichts mehr.
- Dokumentation:
  - Die sieben Registerzeilen 7246, 7247, 7275, 7305, 7306, 7307 und 7308 enden mit „läuft nur unter Linux (das
    Modul `mobile` übersetzt nur für Android und in Unix-Tests, `native/crates/mobile/src/lib.rs:12`; die Suite
    entschuldigt ihn unter Windows im Schritt `listing`)“.
  - `suite-zuordnung.md:48-51` beschreibt `module_gates`.
  - Verlangte Änderungen Nr. 1 und Nr. 2 aus Runde 2 sind damit erfüllt.
- Test: keiner. Die Änderung liegt im Suite-Skript, und die Abnahme beruht auf Lesung. Grenze: Eine `cfg`-Sperre
  an einem `mod` unterhalb von `lib.rs`, etwa in einer `mod.rs`, erkennt `gated_elsewhere` weiter nicht. Am
  Kandidaten gibt es keinen solchen Fall mit Präfix-Test.

## 3 Befunde aus Runde 2 und von Runde 2 offen gelassene Befunde

Registerzeilen sind Zeilennummern in `docs/tests/register.tsv` am Kandidaten; sie weichen von den Nummern im
Runde-2-Protokoll ab.

| Befund (Stufe) | Ergebnis | Beleg am Kandidaten | Test (Registerzeile) | Bewertung |
|---|---|---|---|---|
| R42-B-01 (P1) | behoben | `native/test-project-sync-task.py:189-199`, `:205-217`; `mobile/src/lib.rs:12-13` | kein Test (Suite-Skript); Registerzeilen 7246, 7247, 7275, 7305–7308 mit Linux-Hinweis | Abschnitt 2 |
| R42-B-02 (P2) | behoben | **Desktop:** `gui/src/app/core/projects_state.rs:78-85`. `Submit` ist in `Submitting` nur `Ok` bei `role == Hub && status.submit_interrupted`; `allowed` nimmt jetzt `&ProjectStatus` (`:54-57`), ebenso `Gates` (`:108-125`). **Android:** `ProjectsViewModel.kt:55` (`resumable … && status.submitInterrupted`). **Engine (Grenze):** `engine/src/project/os/shared/submit.rs:93-97` liest den Auftrag vor dem Warten. `:98` wartet auf die Projektsperre. `:182-217` (`begin_hub`) prüft unter ihr Zustand und Folgenummer und lehnt einen inzwischen begonnenen oder abgegebenen Auftrag ab. `:220` (`finish_hub`) schreibt den Endzustand unter derselben Sperre. Sperrreihenfolge: Projektsperre (`with_project_lock`), danach Store-Sperre (`begin_hub` `env.store.lock()`, `finish_hub` `update_work`); keine Umkehr. | 7270 `project_sync_task_desktop_order_actions_follow_work_state`; 7309 `project_sync_task_actions_per_role_and_state` (Kotlin); 7341 `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` | Behoben wie verlangt (Nr. 1 bis 3). Der Wettlauf aus Runde 2, Fehlerszenario Nr. 3, endet jetzt mit „… begonnen – nicht abgegeben“ und ohne Zustandsänderung. A-49 nennt die Wirkung (Abschnitt 5). |
| R42-B-03 (P2) | behoben | **Engine:** `engine/src/daemon/os/shared/job_project.rs:168-175` (`lock_refused`). Nur `WouldBlock` ergibt `Busy`, `Interrupted` und jeder andere Fehler ergeben `Failed` mit dem Text von `lock_text` (`:156-162`). Verwendet bei `:345`. `run_lock.rs:68-87` (`lock_wait`) meldet auch nach Ablauf der Wartezeit `WouldBlock`, also weiter `Busy`. **Desktop:** `gui/src/app/os/shared/sync_manual_project.rs:96-107` (`not_run`: `Failed` wird „Sync nicht gestartet: Projektsperre: <Fehler>“). **Android:** `mobile/src/mobile/os/shared/domains/sync_run_project.rs:77-78`, Fehlerart `sync_failed` mit dem Text. | 7350 `project_sync_task_project_lock_error_other_than_held_fails_with_its_text` (Engine); 7303 `project_sync_task_desktop_refusals_map_like_ordinary_runs` (Desktop, neuer Fall „Projektsperre: Permission denied (os error 13)“) | Behoben, A-20 angepasst. Neu aufgedeckt: Die Wirkung im Hintergrunddienst nennt A-20 nicht (R43-N-01). |
| R42-N-01 (P2) | behoben | `native/test-project-sync-task.py:266-283` (`stage_ignored`): je gelistetem ignoriertem Test ein eigener Aufruf `cargo test … --lib -- --ignored --exact <voller Name> --test-threads=1`. `speed.list_tests(…, ignored=True)` liefert die vollen Namen. Ausgewertet wird `test <voller Name> ... ok`. | kein Test (Suite-Skript) | Behoben. Der Ignore-Grund „alone in its process“ (`host_gate_lock_tests.rs:301`) stimmt jetzt. `suite-zuordnung.md:55-58`, `:429-434` und `:444-450` nennen acht ignorierte Tests. Am Kandidaten tragen genau acht `project_sync_task_`-Tests `#[ignore = "…; Suite project-sync-task"]`. |
| R42-N-02 (P2) | behoben | **Nr. 1:** Zeile 7301 nennt jetzt ausdrücklich, dass die Verzweigung in `sync_manual_run.rs:190` nicht ausgeführt wird. **Nr. 2:** `mobile/src/mobile/os/shared/domains/sync_attempt.rs:31-35` (`acquire`), `:42-58` (`admit`, Reihenfolge unverändert: Zugriff `:49`, Abbruch `:55`, Projektzweig `:58`). **Nr. 3:** `engine/src/daemon/os/shared/job_project_run.rs:133-150` ruft `record_attempt` (`:209-222`) mit `persist_as` auf. **Nr. 4:** Desktop und Android sperren „Abgeben“ für ein Mitglied in `Submitting` jetzt gleich (R42-B-02). | 7301; 7305 `project_sync_task_android_project_run_lease_holds_without_run_mark` (Zugriff über `Lease::admit`, `sync_attempt_tests.rs:129-141`); 7298 `project_sync_task_panicking_attempt_is_recorded_as_failed`; 7309 | Behoben. Bei Nr. 3 setzt der Test `record_attempt` und `persist_as` selbst zusammen; den Aufruf in `run_locked` führt er nicht aus. Zeile 7298 sagt „wie in run_locked“ und behauptet damit nicht mehr. |
| R42-N-03 (P2) | behoben | **Nr. 1:** `docs/oberflaechen/project-sync.md` „Offene Belege“ (`:417-421`) nennt das Schließen mit laufender Projektaktion nicht mehr. **Nr. 2:** In der §5-Tabelle habe ich 15 Angaben am Kandidaten nachgeschlagen, alle stimmen: `:183` mit `projects_ui_detail.rs:160`, `:163`, `projects_state.rs:78-85`, `ProjectsScreen.kt:355-356`, `ProjectsViewModel.kt:58`, `:279`, `domains/project.rs:96`; `:190` mit `sync_manual_project.rs:15`, `:56`, `sync_manual_run.rs:191`, `job_project.rs:299`, `sync_run_project.rs:24`, `:34`, `:72`; dazu `submit.rs:46`. **Nr. 3:** `suite-zuordnung.md:48-58` (Auswahl samt `ignored`), `:214` (M4-58 mit 7336), `:326` (M9 `windows-2025`, `native-setup`; die Annahme „kein `--target`“ trifft zu, `project-sync-task.yml` und `CLIPPY_RUNS` nennen keines), `:334` (M10 `projects` und `jobs`), `:429-434`. **Nr. 4:** `docs/TODO.md:52` nennt A-01 bis A-52. | Dokument | Behoben. |
| R42-N-04 (P2) | im Produktcode behoben; Test nicht nachgezogen | `gui/src/app/core/projects_state.rs:427-429` (`open_runs` = `running.len()`), `:433-437` (`cancel_runs` nur mit Abbruchsignal); `gui/src/app/core/sync_run_state.rs:47`, `:100`; Dialogtext `gui/src/app/os/shared/sync_exit_gate.rs:143`; A-29 nennt den Grund (Abschnitt 5) | 7353 `project_sync_task_desktop_exit_gate_waits_for_every_project_action`; **7304 `project_sync_task_close_waits_for_cancelled_project_action` erwartet das alte Verhalten** | Die Begründung ist tragfähig und die Wirkung genannt. Der ignorierte Suite-Test 7304 und seine Zeile widersprechen dem neuen Verhalten; der Test scheitert (R43-B-01). |
| R4-N-08 (P2, Runde 1) | **offen** | `command -v graphify` findet am 2026-12-08 kein Programm; `fortschritt.md:351` | – | Offen. Grund: Das Werkzeug fehlt. Die M11-Abnahme „Vollauffrischung `graphify-out/`“ ist unerfüllt. |
| R4-N-09 (P2, Runde 1) | festgehalten | `gui/src/app/core/state.rs` seit `3837426b` unverändert | – | Keine Änderung verlangt. |

## 4 Neue Befunde

### R43-B-01 (P1) Der ignorierte Suite-Test `project_sync_task_close_waits_for_cancelled_project_action` erwartet noch, dass „Lesecache speichern“ das Schließen nicht hält, und scheitert deshalb sicher im Schritt `ignored`

- Planabschnitt: M11 (die eine Remote-Suite muss grün werden können); Abweichung A-29 (`fortschritt.md:131-137`,
  `project-sync.md:361`); Tor 2 R42-N-04; `AGENTS.md` „test register“.
- Beleg:
  - Seit `0c6cf452` zählt `ProjectsUi::open_runs` jede laufende Projektaktion (`gui/src/app/core/projects_state.rs:427-429`).
    `drain_desktop_sync_workers` gibt `sync_workers.len() + … + open_runs()` zurück (`gui/src/app/core/sync_run_state.rs:94-100`).
    `desktop_sync_active` ist wahr, solange `open_runs() > 0` (`:47`).
  - Der Test `gui/src/app/os/shared/sync_exit_gate_task_tests.rs:306-358` ist seit `2b0de4b1` unverändert. Er legt
    eine laufende Abgabe (`:312-318`) und ein laufendes „Lesecache speichern“ an (`:319-326`, Sender
    `_settings_tx` bleibt bis zum Testende am Leben, der Empfänger meldet also `Empty`). Danach verlangt er:
    - `:328`: `assert_eq!(app.drain_desktop_sync_workers(), 1)`. Am Kandidaten liefert der Aufruf 2, denn
      `take_project_runs` entfernt keine der beiden Aktionen, und `sync_workers` ist leer.
    - `:346-349`: Nach dem Ergebnis der Abgabe schließt das Tor (`ViewportCommand::Close`, `shutdown_prepared`).
      Am Kandidaten hält es weiter, weil `open_runs()` 1 bleibt.
    - `:353-357`: `running.len() == 1` mit der Meldung „settings write not waited for“.
  - Der Test trägt `#[ignore = "…; Suite project-sync-task"]` (`:305`). Er läuft im Schritt `ignored` des Jobs
    `functional` unter Linux und Windows (`native/test-project-sync-task.py:266-283`), und dort muss jeder ignorierte
    Test `ok` melden.
  - Registerzeile 7304 behauptet: „Lesecache speichern hält das Schließen nicht“. A-29 sagt das Gegenteil: „die acht
    übrigen … werden abgewartet“. Der Doc-Kommentar des Tests (`:298-303`) sagt „A settings write … does not hold the
    close.“
  - Der Modulkommentar `gui/src/app/core/projects_jobs.rs:3-5` sagt weiter: „The exit gate … waits for start,
    submit and resolve (Tor 2 R4-B-07).“
- Fehlerszenario: Jeder Lauf der Suite führt im Job `functional` unter `ubuntu-24.04` und `windows-2025` den Test
  allein aus. Er endet mit „assertion `left == right` failed, left: 2, right: 1“ bei `:328`, und der Schritt
  `ignored` wird als gescheitert aufgezeichnet. Nach dem Kopf der Suite (`:32`) endet der Job mit Exit-Code 1. Das
  ist unabhängig davon, ob der Kandidat richtig ist: Das Produktverhalten entspricht A-29, der Test nicht. Die eine
  Remote-Suite kann also nicht grün werden, wie bei R42-B-01. Die Fortschrittstabelle meldet R42-N-04 dennoch als
  „behoben“ (`fortschritt.md:350`).
- Verlangte Änderung:
  1. Der Test erwartet das neue Verhalten:
     - `drain_desktop_sync_workers()` ist 2;
     - nach dem Ergebnis der Abgabe hält das Tor weiter, und das Signal von „Lesecache speichern“ bleibt `None`;
     - erst nach dem Ergebnis von „Lesecache speichern“ (`Ok`) schließt das Tor.
  2. Doc-Kommentar des Tests, Zeile 7304 und `projects_jobs.rs:3-5` nennen das Abwarten jeder Projektaktion.

### R43-N-01 (P2) R42-B-03 ändert auch den Hintergrunddienst: Ein Sperrfehler außer `WouldBlock` endet dort jetzt als Fehlschlag mit 300 s Bremse, A-20 nennt das nicht

- Planabschnitt: Abweichung A-20 (`fortschritt.md:98-104`, `project-sync.md:352`); `AGENTS.md` „preserve existing
  behavior“ (Wiederholungen).
- Beleg:
  - `engine/src/daemon/os/shared/job_project.rs:168-175` gilt für jeden Läufer, also auch für den Dienst über
    `run_from_daemon_with` (`:244-292`).
  - Dort wird `RunKind::Failed` zu `AttemptOutcome::Failed(FailureKind::Internal, "Projektsperre: <Fehler>")`
    (`:273-278`). `Busy` wurde vorher zu `Cancelled`.
  - `job_supervisor.rs:205-219` wertet `Failed` als gelaufen (`ran = true`). `finish` (`:224-232`) setzt dann eine
    prozesslokale Bremse von 300 s, bevor der Dienst das Setup erneut zulässt. `catch_up.rs:317-336` übernimmt das
    Ergebnis in den Nachholbericht.
  - In den Job-Zustand schreibt der Weg nichts: `note_once(…, None)` (`:271`) entfernt nur den Merker. Die Ursache
    erscheint also nicht im Zustand des Setups.
- Fehlerszenario: Die Sperrdatei `<sync-daten>/locks/project-<id>.lock` lässt sich auf dem Hauptgerät nicht öffnen,
  zum Beispiel wegen fehlender Rechte. Bis `3837426b` versuchte der Dienst es bei jeder Prüfung still erneut. Am
  Kandidaten versucht er es höchstens alle 300 s, und ein Nachhollauf meldet einen Fehlschlag. Beides ist
  vertretbar und kein Datenverlust. Nicht dokumentiert ist es trotzdem: Wer einen Hintergrundlauf vermisst,
  findet die Ursache weder in A-20 noch im Zustand des Setups.
- Verlangte Änderung: A-20 (beide Fundstellen) nennt die Wirkung im Dienst: Fehlschlag mit 300 s Bremse,
  Nachholbericht, kein Eintrag im Job-Zustand. Alternativ schreibt der Dienst den Text über `note_once` in den
  Zustand des Setups.

### R43-N-02 (P2) A-29: Schließen während „Beitreten“ oder „Mitglied hinzufügen“ an einem unerreichbaren Gerät wartet bis zur Zeitgrenze der Share-Verbindung; `project-sync.md:361` verkürzt außerdem die Bedingung für „Abgeben“ in `Submitting`

- Planabschnitt: Abweichung A-29 (`fortschritt.md:131-137`, `project-sync.md:361`); Tor 2 R4-N-10 (`api.md:796-798`).
- Beleg:
  1. Seit R42-N-04 hält jede laufende Projektaktion das Schließen (`sync_run_state.rs:47`). `join` und `add_member`
     haben kein Abbruchsignal (`projects_state.rs:427-437`, `ProjectJob::cancellable`). Sie lesen über Share
     synchron bis zur Zeitgrenze der Verbindung (`api.md:796-798`). Bis dahin bietet das Tor nach 10 s nur
     „Weiter warten“ und „Fenster offen lassen“ (`sync_exit_gate.rs:7`, `:132-141`). A-29 nennt das Abwarten,
     aber nicht diese mögliche Dauer. Den Wert der Zeitgrenze habe ich nicht ermittelt.
  2. `project-sync.md:361` sagt: „„Abgeben“ auch in `Submitting` des Hauptgeräts (A-49)“. Die Bedingung „nur bei
     `submit_interrupted`“ steht erst in A-49 (`:394`). `fortschritt.md:131-137` hat diesen Satz nicht.
- Fehlerszenario: Ein Nutzer schließt die App, während „Beitreten“ ein nicht erreichbares Hauptgerät liest. Das
  Fenster bleibt mit „Synchronisierung abschließen“ offen, bis die Share-Verbindung aufgibt. Beenden kann er die App
  nur durch Abwarten oder über das Betriebssystem. Die Doku sagt ihm nicht, worauf er wartet.
- Verlangte Änderung: A-29 an beiden Stellen nennt den Fall (Beitreten oder Mitglied hinzufügen an einem
  unerreichbaren Gerät: Schließen wartet bis zur Zeitgrenze der Share-Verbindung, Abhilfe „Fenster offen lassen“).
  `project-sync.md:361` sagt „„Abgeben“ in `Submitting` nur auf dem Hauptgerät bei `submit_interrupted` (A-49)“.

## 5 Abweichungen des Bereichs

| Abweichung | Stand | Begründung tragfähig? | Wirkung für Nutzer und Agenten genannt? |
|---|---|---|---|
| A-20 (`fortschritt.md:98-104`, `project-sync.md:352`), geändert | Code wie R42-B-03 in Abschnitt 3 | ja: Nur eine gehaltene Sperre ist „besetzt“, jeder andere Sperrfehler nennt seine Ursache. | für Desktop und Android ja, jeweils mit Text und Fehlerart; für den Hintergrunddienst nein (R43-N-01) |
| A-29 (`fortschritt.md:131-137`, `project-sync.md:361`), geändert | Code `projects_state.rs:427-437`, `sync_run_state.rs:39-48`, `:79-101`, `sync_exit_gate.rs:143` | ja: Ein Prozessende zwischen zwei Schritten der acht Aktionen ohne Abbruchsignal kann einen Teilzustand hinterlassen, zum Beispiel ein gespeichertes Projekt ohne seine Setups. Abwarten verhindert das. | ja, bis auf die Wartedauer bei Share-Lesern und die verkürzte „Abgeben“-Bedingung in `project-sync.md:361` (R43-N-02). Test 7304 widerspricht (R43-B-01). |
| A-49 (`fortschritt.md:219-227`, `project-sync.md:394`), geändert | Code wie R42-B-02 in Abschnitt 3 | ja: Eine zweite Abgabe würde auf die laufende warten und danach jedes Paar erneut abgleichen; die Engine lehnt einen inzwischen geänderten Auftrag zusätzlich ab (`submit.rs:182-217`). | ja: Sperrtext „Die Abgabe läuft noch – Ergebnis abwarten.“ (`projects_state.rs:28`), Knopf „Abgabe fortsetzen“ nur bei `submit_interrupted`, CLI und MCP setzen weiter fort |

A-19, A-30 und A-31 sind seit `3837426b` unverändert, ebenso ihr Code (`sync_run_project.rs` unverändert,
`ProjectsViewModel.kt` außer `:32-38` und `:53-55` unverändert).

## 6 Projektregeln für die geänderten Dateien

- Geändert seit `3837426b` im Bereich (Zeilen / Byte):

  | Datei | Zeilen | Byte |
  |---|---:|---:|
  | `gui/src/app/core/projects_state.rs` | 442 | 17 176 |
  | `gui/src/app/core/projects_state_tests.rs` | 297 | 10 765 |
  | `gui/src/app/core/projects_ui.rs` | 327 | 13 134 |
  | `gui/src/app/core/projects_ui_detail.rs` | 409 | 17 480 |
  | `gui/src/app/core/sync_run_state.rs` | 102 | 3 928 |
  | `gui/src/app/os/shared/sync_exit_gate.rs` | 271 | 11 584 |
  | `gui/src/app/os/shared/sync_manual_project.rs` | 144 | 4 996 |
  | `gui/src/app/os/shared/sync_manual_project_tests.rs` | 297 | 10 255 |
  | `mobile/src/mobile/os/shared/domains/sync_attempt.rs` | 422 | 15 140 |
  | `mobile/src/mobile/os/shared/domains/sync_attempt_tests.rs` | 215 | 8 729 |
  | `engine/src/daemon/os/shared/job_project.rs` (Grenze) | 430 | 14 500 |
  | `engine/src/daemon/os/shared/job_project_run.rs` (Grenze) | 331 | 11 922 |
  | `engine/src/daemon/os/shared/job_project_run_tests.rs` (Grenze) | 179 | 6 096 |
  | `engine/src/daemon/os/shared/job_project_tests.rs` (Grenze) | 436 | 16 022 |
  | `engine/src/project/os/shared/submit.rs` (Grenze) | 381 | 13 640 |
  | `engine/src/project/os/shared/submit_flow_tests.rs` (Grenze) | 467 | 18 024 |

  Jede liegt unter 500 Zeilen und 50 KiB. Kotlin: `ProjectsViewModel.kt` 365 Zeilen, `ProjectSyncActionsTest.kt` 109
  Zeilen. Das Suite-Skript `native/test-project-sync-task.py` hat 384 Zeilen; die Größenregel gilt für Rust.
- Schichten: `gui` und `mobile` rufen nur `crate::project`, `crate::daemon` und `crate::syncjobs` über die Re-Exporte
  auf (`sync_attempt.rs` neu: `crate::daemon::StorageRunGuard`). Keine geänderte Engine-Datei nennt `gui` oder
  `mobile`. Kein Verstoß.
- `core/` ohne Plattformcode: In `projects_state.rs`, `projects_ui.rs`, `projects_ui_detail.rs` und
  `sync_run_state.rs` gibt es keinen Treffer für `cfg(windows`, `cfg(unix`, `target_os`, `std::os::`, `windows_sys`,
  `winreg` oder `cfg!(`.
- `unwrap`/`expect`/`panic!`: Keine hinzugefügte Produktionszeile der Bereichsdateien enthält eines. Neue Vorkommen
  stehen nur in Testcode (`sync_attempt_tests.rs`, `job_project_run_tests.rs`, `submit_flow_tests.rs`).
- Sperrreihenfolge: Projektsperre vor Store-Sperre in `submit_hub` (`submit.rs:98` → `begin_hub` `:182` →
  `env.store.lock()`; `finish_hub` `:220`). `service.rs:284-293` (`interrupted`) liest die Arbeitsdatei und ruft
  danach nur `try_lock` auf; kein Warten unter der Store-Sperre. Die Fenster nehmen selbst keine Sperre. Keine Umkehr
  gefunden.
- Register: 174 Zeilen mit `project_sync_task_` (170 Rust, 4 Kotlin) gegen 170 Rust-Funktionen in `native/crates`.
  Jeder der 14 seit `3837426b` hinzugekommenen Tests hat genau eine Zeile; die Umbenennung zu
  `project_sync_task_desktop_exit_gate_waits_for_every_project_action` ist eingetragen (7353). Inhaltlich veraltet
  ist Zeile 7304 (R43-B-01).

## 7 Prüfen die neuen und geänderten Tests, was ihre Registerzeile sagt?

| Zeile | Test | Ergebnis |
|---|---|---|
| 7246, 7247, 7307 | `project_sync_task_bridge_list_and_status_round_trip`, `…_bridge_start_runs_as_task_and_emits_projects`, `…_bridge_status_reports_an_interrupted_submit` | stimmt; Tests unverändert, nur der Linux-Hinweis ist neu und trifft zu |
| 7275 | `project_sync_task_android_loc_project_kind` | stimmt; nur der Linux-Hinweis ist neu |
| 7270 | `project_sync_task_desktop_order_actions_follow_work_state` | stimmt: beide Rollen × `submit_interrupted` false/true × fünf Zustände; „Abgeben“ in `submitting` nur für Hauptgerät mit `true` (`projects_state_tests.rs:116-137`) |
| 7298 | `project_sync_task_panicking_attempt_is_recorded_as_failed` | stimmt: normaler Versuch unverändert, Panik → `Failed`/`Internal`, über `record_attempt` + `persist_as` gespeichert, `running` leer, `last_attempt`, `last_result` mit „interner Fehler“, keine eigenen Schreibvorgänge (`job_project_run_tests.rs:112-179`) |
| 7301 | `project_sync_task_desktop_run_consumes_confirmed_safety_stop` | stimmt; die Zeile nennt jetzt die ungeprüfte Verzweigung |
| 7303 | `project_sync_task_desktop_refusals_map_like_ordinary_runs` | stimmt: zwei Besetzt-Texte, `Frozen`, `Unreadable`/`Skipped`/`Failed` und `Failed` mit „Projektsperre: …“ → „Sync nicht gestartet“ (`sync_manual_project_tests.rs:253-297`) |
| 7304 | `project_sync_task_close_waits_for_cancelled_project_action` | **stimmt nicht mehr:** Zeile und Test erwarten, dass „Lesecache speichern“ das Schließen nicht hält; der Test scheitert am Kandidaten (R43-B-01) |
| 7305 | `project_sync_task_android_project_run_lease_holds_without_run_mark` | stimmt: „canceled“ über `acquire`, „permission“ über `admit` mit und ohne gesetzten Abbruch, ohne Laufkennzeichen, fremdes Kennzeichen unberührt, Wachhalten; dass die Lease die Anmeldung hält, schließt die Zeile ausdrücklich aus |
| 7306, 7308 | `project_sync_task_android_other_leases_write_the_android_run_mark`, `…_android_project_run_context_is_its_own_android_mark` | stimmt; Tests unverändert, nur der Linux-Hinweis ist neu |
| 7309 | `project_sync_task_actions_per_role_and_state` (Kotlin) | stimmt: Hauptgerät und Mitglied × `interrupted` false/true × fünf Phasen; „Abgeben“ in `submitting` nur Hauptgerät mit `true`; gleich der Desktop-Matrix aus 7270 und 7271, soweit `ProjectActions` Knöpfe hat (Öffnen und Verlassen hat es nicht; Lesecache gated `ProjectsScreen.kt:218` wie Desktop) |
| 7341 | `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` | stimmt: zwei Ablehnungen „begonnen“, `Active` während des Wartens, `status_view` ohne `submit_interrupted`, danach `Ran` und `Idle`, Ablehnung „von einem anderen Vorgang abgegeben“ mit unverändertem Zustand |
| 7350 | `project_sync_task_project_lock_error_other_than_held_fails_with_its_text` | stimmt: `WouldBlock` → `Busy`, `Interrupted` → `Failed` „abgebrochen“, `PermissionDenied`/`Other` → `Failed` „Projektsperre: …“; geprüft an `lock_refused`, nicht über `run_project_job_in` |
| 7353 | `project_sync_task_desktop_exit_gate_waits_for_every_project_action` | stimmt: vier laufende Aktionen zählen, Abbruch nur für die drei mit Signal; „wird abgewartet“ folgt aus `open_runs` in `desktop_sync_active` (`sync_run_state.rs:47`), den Torlauf selbst prüft dieser Test nicht |

Die Kotlin-Datei `ProjectSyncActionsTest.kt` habe ich nur gelesen. Ob sie übersetzt, ist nicht belegt. Die lokale
Funktion `hub(interrupted)` und der Parameter `interrupted` des Helfers `status` (`:31-32`) passen nach Lesung.

## 8 Suite und Dokumente

- **Auswahl (`suite-zuordnung.md:37-61`):** Die Abschnitte zu `listing` (`:48-51`) und `ignored` (`:55-58`) stimmen
  mit `native/test-project-sync-task.py:205-230` und `:266-283` überein.
- **M9 (`:326`):** Der Windows-Läufer ist `windows-2025` (`project-sync-task.yml:37`, `:101`). `native-setup`
  setzt die stabile Kette auf, und weder Workflow noch `CLIPPY_RUNS` nennen `--target`. Die Annahme ist nach Lesung
  zutreffend.
- **M10 (`:334`):** stimmt mit 7247 überein.
- **M4-58 (`:214`):**
  - Die Annahme „Desktop- und Android-Lauf nutzen denselben `OwnHeartbeat`“ trifft zu: `job_project_run.rs:102-103`
    startet `OwnHeartbeat` für jeden Läufer mit `Heartbeat::Own`.
  - Der Test steht in `job_project_tests.rs`, Zeile 7336.
- **Liste „Tests ohne Meilensteinfall“ (`:356-402`):**
  - Sie hat 45 Einträge, wie angegeben.
  - Jeder der 14 neuen Tests steht entweder dort oder in einer Meilensteintabelle:
    - M4-52 (`:208`): `project_sync_task_tick_takes_a_changed_lock_id_in_every_pass`,
      `project_sync_task_hub_mark_under_an_intermediate_lock_id_goes`;
    - B7-02 (`:246`, `:248`): die zwei Drahttests;
    - M7 (`:295`): die zwei Tests zum Binden der Sitzungsvermerke;
    - in der Liste: die übrigen acht, darunter die Umbenennung.
  - Der Eintrag `:402` (`project_sync_task_close_waits_for_cancelled_project_action` – „Tor 2 R4-B-07“) nennt das
    widersprochene Verhalten nicht, aber auch nicht das falsche. Er ist von R43-B-01 nur mittelbar betroffen.
- **Nachträge:**
  - `:411-435`: stimmt, einschließlich „seit Runde 2 … allein in seinem Prozess“.
  - `:437-451`: acht ignorierte Tests; am Kandidaten nachgezählt.
- **`docs/TODO.md:52` (PROJECT-SYNC):** aktuell. Genannt sind Runde 2 mit R4 `revisions` wegen R42-B-01, die
  Nacharbeit `472cc7b6`, `fffcc202`, `0c6cf452` und A-01 bis A-52.
- **`docs/oberflaechen/project-sync.md`:**
  - Die Zeilenangaben der §5-Tabelle stimmen; Stichprobe siehe R42-N-03 in Abschnitt 3.
  - Mängel: A-20 (R43-N-01) und A-29 (R43-N-02).
- **Zeitgrenzen der Jobs:** `project-sync-task.yml` ist seit `3837426b` unverändert. Die Jobs haben 240, 330 und
  150 min, alle mindestens 30 min. `stage_ignored` gibt jedem Einzelaufruf 3600 s (`:279`).
- **Kein Voll-, Installer- oder Release-Build:** unverändert seit Runde 2. `stage_ignored` verwendet denselben
  Befehl wie die Bibliothekstests (`--lib`, ohne `smart_explorer_android` und `smart_explorer`) und baut nichts
  Neues.

## 9 Offene Fragen

1. Ob die acht ignorierten Tests in ihren Einzelprozessen grün laufen, ist nicht belegt. Für
   `project_sync_task_close_waits_for_cancelled_project_action` folgt aus dem Code das Scheitern (R43-B-01).
2. Den Wert der Zeitgrenze einer Share-Verbindung, bis zu der „Beitreten“ und „Mitglied hinzufügen“ das Schließen
   halten können, habe ich nicht ermittelt (R43-N-02).
3. Ob `ProjectSyncActionsTest.kt` und `ProjectsViewModel.kt` übersetzen, ist nicht belegt. Es gibt nur Lesung,
   keine Kotlin-Übersetzung.
4. Ob `File::try_lock` unter Windows eine von einem anderen Prozess gehaltene Projektsperre als
   `TryLockError::WouldBlock` meldet, ist nicht geprüft. Davon hängt ab, ob A-20 dort „besetzt“ statt
   „Projektsperre: <Fehler>“ zeigt. Annahme: Die Standardbibliothek bildet das plattformübergreifend auf
   `WouldBlock` ab.
5. Eine `cfg`-Sperre an einem `mod` unterhalb der `lib.rs` erkennt `gated_elsewhere` nicht. Am Kandidaten betrifft
   das keinen `project_sync_task_`-Test, ein künftiger Test in einem solchen Modul würde den Schritt `listing`
   wieder scheitern lassen.
