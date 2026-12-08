# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 2, Bereich R4 – Oberflächen und Auslieferung

Urteil: revisions

Offene Befunde im Bereich R4: P0 = 0, P1 = 1 (R42-B-01), P2 = 7 (R4-N-08 aus Runde 1; neu R42-B-02, R42-B-03,
R42-N-01, R42-N-02, R42-N-03, R42-N-04).

Grund des Urteils: R42-B-01 (P1) ist offen; `approved` verlangt null offene P0- und P1-Befunde. Von den 20 Befunden
aus Runde 1 ist einer offen (R4-N-08). Die übrigen 19 sind behoben, als Abweichung oder Grenze dokumentiert oder
festgehalten (Abschnitt 2).

## 1 Grundlage und Vorgehen

- Kandidat: `main` bei `3837426b140fb1fcad2de7adbbc297a1a0631cc5` (lokal, nicht gepusht). Kandidat aus Runde 1:
  `308faf40f35997cbae9da314ff3d40c8e967a842`. Während der Prüfung war der Arbeitsbaum gleich dem Kandidaten
  (`git rev-parse HEAD` gab den Kandidaten aus, `git status --short` blieb leer). Jede Angabe `Datei:Zeile` gilt für
  `3837426b`. Rust-Pfade ohne Präfix liegen unter `native/crates/`.
- Geprüft wurde `git diff 308faf40..3837426b` für die 19 geänderten Dateien des Bereichs (Liste in Abschnitt 6).
  Dazu kamen `native/test-project-sync-task.py`, `native/test-speed-setup-task.py` (`lib_test_command`,
  `list_tests`, `run_named`) und die Dokumente aus Abschnitt 8. Gefolgt bin ich außerdem den Engine-Funktionen, die
  die Oberflächen aufrufen: `status_view`, `status_view_in`, `status_in`, `interrupted`, `submit_as`, `submit_hub`,
  `resolve_as`, `hold_storage`, `storage_guards`, `Env::with_runner`, `run_project_job_in`, `run_locked`, `guarded`
  und `lock_text`.
- Arbeitsweise: nur lesend. Benutzt habe ich Read, `grep`, `sed`, `wc`, `git diff`, `git show`, `git log` und
  `git grep`. Gemäß Auftrag gab es keinen Build, keinen `cargo`-Aufruf, keinen Test, keinen Commit und keinen Push.
- Nur zitiert, nicht wiederholt (Feststellungen des Hauptagenten vom 2026-12-08):
  - `cargo check --workspace --all-targets` endete am Kandidaten unter Linux und für `x86_64-pc-windows-gnu` mit
    Exit-Code 0 und ohne Fehler.
  - `python3 native/test-register.py` meldet jeden Test als registriert.
  - rustfmt wurde auf jede geänderte Rust-Datei angewendet.
- Es ist kein Test gelaufen, und die Remote-Suite lief nicht, weil kein Push möglich ist. Verhalten ist deshalb nur
  aus dem Code beurteilt. „Test prüft X“ heißt in diesem Protokoll: Der Testcode stellt X fest. Ob der Test grün
  ist, ist nicht belegt.
- Arbeitsweise-MCP: Die Umgebung bietet kein Werkzeug `skill_message`; die Werkzeugsuche nach `skill_message` fand
  nichts. Den Aufruf des Skills `arbeitsweise` hat die Rechteprüfung des Hosts abgelehnt. Den Lader `adapter.mjs
  read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet. Grundlage der Prüfung sind
  daher nur der Auftrag und `AGENTS.md`.

## 2 Befunde aus Runde 1

Registerzeilen sind Zeilennummern in `docs/tests/register.tsv`.

| Befund (Stufe) | Ergebnis | Beleg am Kandidaten | Test (Registerzeile) | Bewertung |
|---|---|---|---|---|
| R4-B-01 (P1) | behoben | **Desktop:** Verzweigung vor dem Laufkennzeichen `gui/src/app/os/shared/sync_manual_run.rs:190`. Lauf `gui/src/app/os/shared/sync_manual_project.rs:15` (`run`). Kontext `:54` (`context`: `Runner::Desktop`, `Heartbeat::Own`, Wartezeit 0, Ursache `Confirmed` mit Bestätigung). **Engine:** Eine abweichende Bestätigung wird vor `admit` abgelehnt (`engine/src/daemon/os/shared/job_project_run.rs:81-92`, `admit` `:93`). `OwnHeartbeat` steht bei `:102-103`. Ein Fehler von `confirm_block` wird aufgezeichnet (`:104-119`). **Android:** `mobile/src/mobile/os/shared/domains/sync_attempt.rs` hat die Speicheranmeldung bei `:33`, die Rechteprüfung bei `:34-39`, die Abbruchprüfung bei `:40-42` und den Projektzweig bei `:43-45`. `Lease::unmarked` (`:101-110`) hält `keep_awake::hold(SyncRun)`. `domains/sync_run_project.rs:17` (`context`: `Runner::Android`, `Heartbeat::Own`). | `project_sync_task_desktop_run_consumes_confirmed_safety_stop` (7301); `project_sync_task_desktop_context_runs_as_desktop_with_own_heartbeat` (7302); `project_sync_task_android_project_run_lease_holds_without_run_mark` (7306); `project_sync_task_android_other_leases_write_the_android_run_mark` (7307); `project_sync_task_android_project_run_context_is_its_own_android_mark` (7309); Erneuerung über 180 s hinaus für den gemeinsamen `OwnHeartbeat`: `project_sync_task_run_thread_run_older_than_180_s_still_runs` (7337, mit `Runner::Daemon`) | Die verlangten Fälle Nr. 1 (Desktop, passende und abweichende Bestätigung), Nr. 2 (Android-Lease mit und ohne Projektlauf) und Nr. 3 (Läufer und `Heartbeat::Own`) sind als Tests vorhanden. Es bleiben Restlücken: Die Verzweigung in `execute` und die Rechteprüfung laufen in keinem Test (R42-N-02 Nr. 1 und 2). Die drei Android-Tests werden unter Windows nicht übersetzt, und die Suite meldet sie dort als fehlend (R42-B-01). |
| R4-B-02 (P2) | behoben | **Desktop-Abfrage:** `gui/src/app/core/projects_ui.rs:323` (`project::status_view`). **Brücke:** `mobile/src/mobile/os/shared/domains/project.rs:117`, `:123` (`status_view_in`). **Engine:** `engine/src/project/os/shared/service.rs:149` und `:154` lesen ohne Fortsetzung; `:141` (`status_in`, für CLI und MCP) setzt fort; `:283` (`interrupted`). **Anzeige:** Desktop `gui/src/app/core/projects_ui_detail.rs:32-33`, `:131`, `:160`; Android `ProjectsScreen.kt:337`, `:356`; `ProjectApi.kt:148` (`submit_interrupted`). | 7300, 7308, 7270, 7310 | Behoben wie verlangt (Variante 1 aus Runde 1) und als A-49 dokumentiert. Neu aufgedeckt: Freigabe von „Abgeben“, während ein anderer Prozess abgibt (R42-B-02). |
| R4-B-03 (P2) | behoben | Brückenaufgaben `submit` (`domains/project.rs:214`) und `resolve` (`:234`) mit `project::hold_storage`. `engine/src/project/os/shared/jobs.rs:187` (`hold_storage`), `:202` (`storage_guards`). `status` der Brücke setzt keine Abgabe mehr fort (`:117`, `:123`). | `project_sync_task_storage_guards_cover_every_managed_setup` (7299); 7308 (Aufgabe `submit`) | Behoben. Der Fall „Zugriff auf alle Dateien fehlt“ lässt sich unter Linux nicht erzeugen (`access_missing` meldet nur Android); er bleibt ungetestet. |
| R4-B-04 (P2) | behoben | `gui/src/app/core/projects_jobs.rs:72`: `reload_sync_jobs` nach jeder beendeten Projektaktion, also nach Anlegen, Beitreten, Mitglied hinzufügen, Mitglied entfernen, Verlassen, Arbeitsordner, Regeln, Lesecache, Start, Abgabe und Lösen. `gui/src/app/core/projects_ui.rs:91-95` lädt beim Knopf „Sync-Setups öffnen“ neu. | kein Test (Runde 1 verlangte keinen) | Behoben im Code. |
| R4-B-05 (P2) | behoben | `domains/project.rs:283` (`sync_jobs::notify_jobs` nach `projects`). | 7246 (Lesen sendet keines der beiden Ereignisse), 7247 (`start` und `project.cache`: je ein `projects` und ein `jobs`), 7308 (`submit`) | Behoben. |
| R4-B-06 (P2) | behoben | `docs/superpowers/plans/2026-09-25-android-apk/api.md:145-146` (§3, `{"type":"projects"}`). `:768` (§4.17) nennt alle 14 Methoden, die snake_case-Ausnahme, die Fehlerarten `project_failed` und `invalid`, die Speicheranmeldung (`:808`) und den Läufer `Android` (`:810`). | Dokument, kein Test | Behoben. Die Antwortformen stimmen mit den Engine-Strukturen überein, die ich nachgelesen habe. |
| R4-B-07 (P2) | behoben | `gui/src/app/core/projects_state.rs:426` (`cancellable_runs`), `:435` (`cancel_runs`). `gui/src/app/core/sync_run_state.rs:46` (`desktop_sync_active`), `:74` (`cancel_desktop_sync`), `:81` und `:99` (`drain_desktop_sync_workers`). | `project_sync_task_desktop_exit_gate_counts_cancellable_actions` (7304); `project_sync_task_close_waits_for_cancelled_project_action` (7305, `#[ignore]`, Suite `project-sync-task`) | Behoben für Start, Abgabe und Lösen; A-29 angepasst. Für die übrigen acht Aktionen fehlt die Begründung (R42-N-04). `project-sync.md:420` nennt das Verhalten noch als „nicht nachgelesen“ (R42-N-03 Nr. 1). |
| R4-N-01 (P2) | behoben | `ProjectsViewModel.kt:69` (`ruleLines` mit `trimEnd`), Aufruf `:247` | `project_sync_task_rule_lines_keep_leading_blanks` (7312) | Behoben. |
| R4-N-02 (P2) | behoben | `ProjectsViewModel.kt:75-76` (`startNotes` mit `rereadHint`), Aufruf `:269`; Desktop `gui/src/app/core/projects_jobs.rs:174-179` (`start_text`) | `project_sync_task_start_message_names_the_reread_hint` (7313) | Behoben. |
| R4-N-03 (P2) | behoben | `gui/src/app/core/projects_ui_detail.rs:34` („Offene Konflikte – lösen, oder einen neuen Auftrag starten.“), Kommentar `gui/src/app/core/projects_state_tests.rs:100-103` | 7270 | Behoben. |
| R4-N-04 (P2) | behoben | `gui/src/app/os/shared/sync_manual_project.rs:94-104` (`not_run`: `Busy` → `busy: true`); A-20 angepasst | `project_sync_task_desktop_refusals_map_like_ordinary_runs` (7303) | Behoben wie verlangt. Weil die Engine jeden Fehler der Projektsperre außer `Interrupted` als `Busy` meldet, zeigt der Desktop jetzt auch einen E/A-Fehler als Besetzt-Hinweis (R42-B-03). |
| R4-N-05 (P2) | behoben | Desktop `gui/src/app/core/projects_jobs.rs:98` (`submit_as(…, Runner::Desktop)`), `:103` (`resolve_as(…, Runner::Desktop)`). Android `domains/project.rs:61`, `:63`, `:231` (`Runner::Android`). Engine `engine/src/project/os/shared/submit.rs:53`, `resolve.rs:85`, `env.rs:60`. | `project_sync_task_hub_submit_transfers_and_thaws` (7240, Desktop-Läufer) | Behoben. Den Android-Läufer prüft kein Test (Annahme: gleicher Codeweg wie beim Desktop über `Env::with_runner`). |
| R4-N-06 (P2) | behoben | `android/app/src/test/java/app/smartexplorer/android/ui/sync/ProjectSyncActionsTest.kt:37`, `:69` | 7310, 7311 | Behoben. Zeile 7310 behauptet mehr, als der Test prüft (R42-N-02 Nr. 4). |
| R4-N-07 (P2) | behoben | `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md` (Übersicht, je Meilenstein eine Tabelle, Nachtrag `:399-421`) | Dokument | Behoben. Fünf Aussagen sind falsch oder veraltet (R42-N-03 Nr. 3). |
| R4-N-08 (P2) | **offen** | `fortschritt.md` Tabelle „Tor-2-Nacharbeit“: `graphify` ist für diesen Nutzer nicht installiert | – | Offen. Grund: Das Werkzeug fehlt. Damit ist die M11-Abnahme „Vollauffrischung `graphify-out/`“ unerfüllt. |
| R4-N-09 (P2) | festgehalten | `gui/src/app/core/state.rs`: 500 Zeilen, 28 635 Byte; seit `308faf40` unverändert | – | Runde 1 verlangte im Kandidaten keine Änderung. |
| R4-N-10 (P2) | als Grenze dokumentiert | `api.md:796` (`project.join` und `project.add_member` lesen synchron über Share) | – | Begründung tragfähig: `Core.call` läuft auf `Dispatchers.IO`. Die Wirkung (keine Abbruchmöglichkeit, Wartezeit bis zur Zeitgrenze von Share) ist genannt. |
| R4-N-11 (P2) | als Grenze dokumentiert | `api.md:812` (`projects` kommt nur aus Brückenaufrufen) | – | Dokumentiert, wie in Runde 1 verlangt. |
| R4-N-12 (P2) | behoben | `engine/src/daemon/os/shared/job_project_run.rs:131-132` (Versuch in `guarded`), `:214` (`guarded`); danach `persist_as` (`:133-140`) | `project_sync_task_panicking_attempt_is_recorded_as_failed` (7298) | Behoben im Code. Die Zeile 7298 behauptet „aufgezeichnet“; der Test prüft nur den Rückgabewert von `guarded` (R42-N-02 Nr. 3). |
| R4-N-13 (P2) | als Kosten dokumentiert | `docs/oberflaechen/project-sync.md:310` (C7-5) | – | Dokumentiert, wie in Runde 1 verlangt. |

## 3 Neue Befunde

### R42-B-01 (P1) Der Windows-Job `functional` der Suite scheitert sicher im Schritt `listing`: sieben Android-Tests sind dort nicht übersetzt und werden nicht als „auf die andere Plattform gesperrt“ erkannt

- Planabschnitt: M11 (Suite `native/test-project-sync-task.py`, Jobs `gate`, `functional`, `android` unter Linux und
  Windows); `AGENTS.md` „mandatory workflow“ Schritt 8 (eine Remote-Suite für das Ganze).
- Beleg:
  - `mobile/src/lib.rs:12-13` übersetzt das Modul `mobile` nur bei `any(target_os = "android", all(unix, test))`.
    Unter Windows fehlen deshalb in der Testliste des Crates `smart_explorer_mobile` alle sieben Tests mit Präfix
    `project_sync_task_` dieses Crates:
    - `mobile/src/mobile/core/location.rs:375`
    - `mobile/src/mobile/os/shared/domains/project_tests.rs:160`, `:200`, `:243`
    - `mobile/src/mobile/os/shared/domains/sync_attempt_tests.rs:110`, `:146`, `:175`
  - `native/test-speed-setup-task.py:355` nimmt `smart_explorer_mobile` in den Testbefehl auf; ausgeschlossen
    sind nur `smart_explorer_android` und `smart_explorer`. `native/test-speed-setup-task.py:346-348`
    (`source_files`) liest jede Datei unter `native/crates`.
  - `native/test-project-sync-task.py:189-196` (`gated_elsewhere`) erkennt eine Sperre nur an drei Stellen: an den
    Attributen der Testfunktion, an einem `#![cfg(...)]` in den ersten fünf Zeilen der Datei und an „linux“ oder
    „unix“ im Dateinamen. Die Modulsperre in `lib.rs` sieht die Funktion nicht.
  - `:205-209` meldet die sieben Namen deshalb als „missing from the list (not compiled or misspelled)“ und zeichnet
    den Schritt als gescheitert auf. Nach dem Kopf der Suite (`:32`) endet der Job dann mit Exit-Code 1.
  - Am Runde-1-Kandidaten bestand derselbe Fehler bereits mit drei Tests (`git grep` bei `308faf40`:
    `location.rs:375`, `project_tests.rs:145`, `:185`). Runde 1 hat ihn nicht gefunden. Die Nacharbeit hat die
    Zahl auf sieben erhöht.
  - `docs/tests/register.tsv` 7246, 7247, 7306, 7307, 7308 und 7309 sowie die Zeile von `location.rs:375` nennen
    keine Plattformgrenze.
- Fehlerszenario: Lauf der Suite auf `windows-2025` → Job `functional`, Schritt `listing` → „missing from the list:
  project_sync_task_android_loc_project_kind, project_sync_task_bridge_list_and_status_round_trip, …“ → der Job
  scheitert bei jedem Lauf, unabhängig von der Korrektheit des Kandidaten. Die eine Remote-Suite kann also nicht
  grün werden. Jeder Lauf kostet den Windows-Job bis zu 330 min (`project-sync-task.yml:103`), und jeder weitere
  Lauf zur Bestätigung scheitert erneut.
- Verlangte Änderung:
  1. `gated_elsewhere` erkennt die Modulsperre. Beispiel: unter Windows gilt jede Datei unter
     `native/crates/mobile/src/mobile/` als auf `unix` gesperrt, oder die Funktion liest die `#[cfg]` vor der
     `mod`-Zeile der Elternmodule bis `lib.rs`.
  2. `suite-zuordnung.md` („Wie die Suite Tests auswählt“) und die sieben Registerzeilen nennen „nur Linux (Modul
     `mobile` ist unter Windows nicht übersetzt)“.

### R42-B-02 (P2) „Abgeben“ ist in `Submitting` auch freigegeben, solange ein anderer Prozess die Abgabe noch ausführt; die zweite Abgabe läuft alle Paare erneut und schreibt danach den Zustand ohne Prüfung

- Planabschnitt: C4 „Arbeitszustände“ (`plan.md:371`: nur nach einem Abbruch setzt der nächste `submit` die Abgabe
  fort); C7 Desktop und Android; Abweichung A-49 (`fortschritt.md:189-194`, `project-sync.md:394`).
- Beleg:
  - Desktop `gui/src/app/core/projects_state.rs:76`: `Submit` ist bei `Active` und `Submitting` `Ok(())`, ohne Blick
    auf `submit_interrupted`. Android `ProjectsViewModel.kt:51` und `:54`: `resumable = SUBMITTING && isHub`, ebenfalls
    ohne `submitInterrupted`.
  - Die Fenster zeigen in diesem Zustand „Abgabe läuft“ und beschriften den Knopf mit „Abgeben“
    (`projects_ui_detail.rs:131`, `:160`; `ProjectsScreen.kt:337`, `:356`).
  - Die Tests schreiben dieses Verhalten fest: 7270 (`"submitting" => [Err(SUBMIT_RUNS), Ok(()), …]` für beide
    Rollen) und 7310 (`ProjectSyncActionsTest.kt:44`, Hauptgerät `submit = true`).
  - Engine `engine/src/project/os/shared/submit.rs`:
    - `:91-100`: übernimmt `Submitting { seq }` unverändert und ruft `clear_hub_marks` auf.
    - `:102-106`: wartet auf die Projektsperre.
    - `:107-129`: führt danach `run_pairs` für jedes Paar und die wartenden Abgabeanfragen aus.
    - `:150-170`: setzt ohne Prüfung des inzwischen gelesenen Zustands `Idle` oder `Conflicts`, leert `work.pairs`
      und `host_quiet_seq` und hängt ein zweites Ergebnis `submit` an.
- Fehlerszenario:
  1. Ein Agent gibt über CLI oder MCP ab und hält die Projektsperre. Das Desktop-Fenster zeigt „Abgabe läuft“, der
     Knopf „Abgeben“ ist bedienbar.
  2. Ein Klick wartet auf die Sperre. Nach dem Ende der ersten Abgabe läuft jedes verwaltete Paar ein zweites Mal,
     und die Ergebnisliste erhält einen zweiten Eintrag `submit`. Diese Folge ist sicher.
  3. Ein Wettlauf ist möglich: Startet der Agent zwischen dem Ende der ersten Abgabe und der Sperrübernahme durch
     die zweite einen neuen Auftrag, ist das Fenster bis zu 200 ms lang (`run_lock.rs`, `RETRY`). Annahme aus
     Runde 1, nicht erneut gelesen: `start_hub` nimmt keine Projektsperre. Die zweite Abgabe beendet dann den neuen
     Auftrag mit `Idle`, ohne dass der Agent abgegeben hat.
  4. Nicht geprüft: ob die Marken des neuen Auftrags danach liegen bleiben und ob `run_pairs` die frisch
     eingefrorenen Paare ausführt.
- Verlangte Änderung:
  1. Engine (an der Bereichsgrenze): `submit_hub` liest nach dem Nehmen der Projektsperre den Zustand neu. Ist er
     nicht mehr `Submitting` mit derselben Folgenummer, endet die Abgabe ohne Lauf mit einem Hinweis.
  2. Zusätzlich geben Desktop (`allowed` bzw. die Knopffreigabe) und Android (`actionsOf`) „Abgeben“ in
     `Submitting` nur bei `submit_interrupted` frei.
  3. Tests 7270 und 7310 samt ihren Zeilen anpassen und die Wirkung in A-49 nennen.

### R42-B-03 (P2) Ein E/A-Fehler der Projektsperre erscheint auf dem Desktop als „Sync ist bereits in einem anderen Fenster oder Dienst aktiv.“

- Planabschnitt: Abweichung A-20 (`fortschritt.md:98-101`, `project-sync.md:352`); Tor 2 R4-N-04.
- Beleg:
  - `engine/src/daemon/os/shared/job_project.rs:332-338` bildet jeden Fehler von `take_lock` außer `Interrupted`
    auf `RunKind::Busy` ab. Der Text ist für `WouldBlock` „Projekt … wird gerade abgeglichen“, für jeden anderen
    Fehler „Projektsperre: <Fehler>“ (`:156-162`).
  - `gui/src/app/os/shared/sync_manual_project.rs:100-103` (`not_run`) macht aus `Busy` die Ausgabe
    `Outcome { busy: true }` und verwirft den Text. `gui/src/app/core/bisync_ui.rs:243-244` zeigt dann „Sync ist
    bereits in einem anderen Fenster oder Dienst aktiv.“
  - Am Runde-1-Kandidaten zeigte derselbe Fall „Sync nicht gestartet: Projektsperre: <Fehler>“, weil `not_run`
    dort keinen `Busy`-Zweig hatte (`git show 308faf40:…/sync_manual_project.rs`).
  - Android behält den Text, meldet aber die Fehlerart `busy` (`domains/sync_run_project.rs:71`).
  - Test 7303 prüft nur die Texte „Projekt Desktop wird gerade abgeglichen“ und „Setup läuft bereits“.
- Fehlerszenario: Die Sperrdatei des Projekts lässt sich nicht öffnen, zum Beispiel wegen fehlender Rechte oder
  eines vollen Datenträgers im App-Datenordner. Ein Klick auf „Jetzt“ an einem verwalteten Setup zeigt dann einen
  Besetzt-Hinweis statt eines Fehlers, der die Ursache nennt. Der Nutzer wartet auf einen Lauf, den es nicht gibt.
  A-20 nennt diesen Fall nicht.
- Verlangte Änderung: Die Engine meldet nur `WouldBlock` als `Busy`, jeden anderen Sperrfehler als `Failed`. Alternativ
  behält `not_run` für `Busy` nur die beiden Belegt-Fälle. Test 7303 erhält einen Fall „Projektsperre: <Fehler>“
  → „Sync nicht gestartet“, und A-20 wird entsprechend gefasst.

### R42-N-01 (P2) `stage_ignored` führt die sieben ignorierten Tests in einem Aufruf aus, nicht einzeln; Dokument und Ignore-Grund behaupten Einzelläufe

- Planabschnitt: M11 (Suite); Auftrag „check that `stage_ignored` runs each of them“.
- Beleg:
  - `native/test-project-sync-task.py:245-254` reicht alle Namen an `speed.run_named` weiter.
    `native/test-speed-setup-task.py:771-780` startet damit genau einen Befehl `cargo test … -- --ignored
    --test-threads=1 <name1> … <name7>` (Teilzeichenfilter).
  - Die sechs Engine-Tests laufen deshalb nacheinander in einem Prozess der Test-Binärdatei von `smart_explorer_engine`:
    - `daemon/os/shared/project_tick_tests.rs:107`, `:143`
    - `project/os/shared/host_gate_lock_tests.rs:301`
    - `project/os/shared/service_status_tests.rs:56`
    - `project/os/shared/tick_tests.rs:50`, `:257`
  - Der Ignore-Grund `host_gate_lock_tests.rs:301` lautet „alone in its process“, und `suite-zuordnung.md:419` sagt
    „die Suite führt jeden einzeln aus“.
  - Jeder Name wird gezählt und muss genau einmal `ok` melden (`run_named`, `:776-779`). Alle sieben laufen also
    unter Linux und Windows. Ihre Zeilen nennen die Suite `project-sync-task`, ebenso 7305 für den GUI-Test.
- Fehlerszenario: Prozessweite Zustände eines früheren Tests bleiben stehen: die Statics der Projekt-Fäden, das
  30-s-Gedächtnis unlesbarer Mitglieder und die Projektliste des Host-Tors. Einen konkreten Bruch habe ich nicht
  gefunden. `tick_tests.rs:257` läuft mit `Runner::Cli` und fragt das Gedächtnis nach meinem Lesen nicht ab, weil
  das Gedächtnis nur mit `Runner::Daemon` gilt. Der Schlüssel der Projektliste wechselt mit dem neuen Store. Die
  Reihenfolge (alphabetisch nach Modulpfad) ist eine Annahme über libtest und nicht geprüft.
- Verlangte Änderung: entweder ein Aufruf je Name mit `--exact`, oder `suite-zuordnung.md:419` und der Ignore-Grund
  `host_gate_lock_tests.rs:301` sagen „ein Prozess, nacheinander“.

### R42-N-02 (P2) Vier Registerzeilen behaupten mehr, als ihr Test prüft; zwei Wege aus B7-05 bleiben ohne Test

- Planabschnitt: `AGENTS.md` „test register“; Tor-1-Auflage B7-05; Auftrag „whether each new or changed test
  actually asserts what its register row claims“.
- Beleg und Abweichung:
  1. Zeile 7301 „Desktop-„Jetzt““: Der Test steigt bei `run_with` ein (`sync_manual_project_tests.rs:159`, `:192`),
     nicht bei `execute`. Die Verzweigung `gui/src/app/os/shared/sync_manual_run.rs:190` (`job.project.is_some()`
     vor dem Laufkennzeichen) führt kein Test aus.
  2. Zeile 7306 „prüft nach der Speicheranmeldung Abbruch und Zugriff“: Der Test prüft nur den Abbruch
     (`sync_attempt_tests.rs:117-123`). Ein fehlender Zugriff (`sync_attempt.rs:34-39`) ist unter Linux nicht
     erzeugbar, und dass die Speicheranmeldung gehalten wird, stellt der Test nicht fest.
  3. Zeile 7298 „wird … mit Ergebnis aufgezeichnet“: Der Test prüft nur den Rückgabewert von `guarded`
     (`job_project_run_tests.rs:29-53`). Das Aufzeichnen über `persist_as` (`job_project_run.rs:133-140`) läuft in
     keinem Test mit einer Panik.
  4. Zeile 7310 „wie Desktop projects_state::allowed“: Für Mitglied und `submitting` erwartet der Kotlin-Test keine
     Aktion (`ProjectSyncActionsTest.kt:51-52`), Desktop `allowed` gibt dort `Ok(())` (7270). Der Zustand ist für
     Mitglieder unerreichbar; die Zeile ist trotzdem ungenau.
- Fehlerszenario: Eine Änderung verschiebt die Desktop-Verzweigung in `execute` hinter das Laufkennzeichen, oder sie
  lässt das Aufzeichnen nach einer Panik weg. Die Suite bleibt grün, obwohl die Zeilen 7301 und 7298 diese Fälle als
  geschützt ausweisen.
- Verlangte Änderung: die vier Zeilen auf das Geprüfte kürzen, oder Tests ergänzen:
  - `execute` mit einem Projekt-Setup;
  - Panik im Versuch über `run_locked` mit anschließendem Laufzustand `Failed`.

### R42-N-03 (P2) Veraltete oder falsche Aussagen in `project-sync.md`, `suite-zuordnung.md` und `TODO.md`

- Planabschnitt: M11 (Doku); `AGENTS.md` „documentation hygiene“.
- Beleg:
  1. `docs/oberflaechen/project-sync.md:420` zählt „das Verhalten der Desktop-App beim Schließen mit laufender
     Projektaktion (A-29)“ zu den nicht nachgelesenen Belegen. Seit `2b0de4b1` ist es umgesetzt und mit 7304 und 7305
     getestet.
  2. Die §5-Tabelle (`project-sync.md:166`, `:170-193`) nennt Zeilen von `308faf40`, die sich durch die Auslagerung
     nach `projects_jobs.rs` und `projects_drafts.rs` verschoben haben:
     - `gui/core/projects_ui.rs`: `project_list` stand bei `:250`, liegt jetzt bei `:203`; `start_project_poll` stand
       bei `:95`, jetzt `:74`; `new_project_form` stand bei `:196`, jetzt `:149`.
     - `domains/project.rs`: Der Verteiler der 14 Methoden lag bei `:74-87` und liegt jetzt bei `:84-97`; jede
       Tabellenangabe `:74` bis `:85` zeigt deshalb 10 Zeilen zu hoch (Beispiel: `project.list` `:74`, jetzt `:84`).
     - `ProjectsViewModel.kt`: Angaben ab Zeile 30 sind um 1 verschoben, ab Zeile 47 um 3 und ab Zeile 62 um 16
       (Hunks von `git diff 308faf40..3837426b`).
  3. `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md` hat fünf falsche oder veraltete Aussagen:
     - `:321` (M9): Das Windows-Ziel sei „nicht gelesen; unbekannt“. Tatsächlich übersetzt `project-sync-task.yml`
       mit der Matrix `windows-2025` über `.github/actions/native-setup` (dtolnay stable mit MSVC-Host).
     - `:329` (M10): „genau ein Ereignis `{"type":"projects"}`“. Der Test prüft jetzt ein `projects` und ein `jobs`.
     - `:37-56`: Der Abschnitt „Wie die Suite Tests auswählt“ nennt `stage_ignored` nicht.
     - `:209` (M4-58): „nach 200 s weiter laufend prüft kein Test“. 7337 prüft die Erneuerung durch `OwnHeartbeat`
       über 180 s hinaus.
     - `:419`: siehe R42-N-01.
  4. `docs/TODO.md:52` (Zeile PROJECT-SYNC) nennt „Abweichungen A-01 bis A-51“; `fortschritt.md:205` führt seit
     `3837426b` auch A-52.
- Fehlerszenario: Wer die Doku liest, bekommt für die eben genannten Stellen falsche Zeilen oder falsche Aussagen:
  Er hält das Ausgangstor für ungeprüft, sucht Code an falschen Zeilen, erwartet unter Windows eine unbekannte
  Übersetzung und kennt A-52 nicht.
- Verlangte Änderung: die genannten Stellen nachführen.

### R42-N-04 (P2) A-29: Für die acht Aktionen, die beim Schließen ohne Warten enden, fehlt die Begründung, und die Folge eines Abbruchs mitten in der Aktion ist nicht genannt

- Planabschnitt: Abweichung A-29 (`fortschritt.md:124-128`, `project-sync.md:361`); R4-B-07 aus Runde 1 („Falls
  die Abweichung bleibt, braucht A-29 eine Begründung“).
- Beleg: `gui/src/app/core/projects_state.rs:426-441`: `cancellable_runs` zählt nur Aktionen mit Abbruchsignal.
  `projects_jobs.rs:37` vergibt ein Signal nur über `job.cancellable()`, also nur an Start, Abgabe und Lösen. Ohne
  Warten enden beim Schließen diese acht Aktionen (`projects_jobs.rs:109-170`):
  - Arbeitsordner speichern (`members::set_work_folders`)
  - Regeln speichern (`set_rules`)
  - Lesecache speichern (`set_cache_minutes`)
  - Mitglied hinzufügen (`add_member`)
  - Mitglied entfernen (`remove_member`)
  - Verlassen (`leave`)
  - Anlegen (`create`)
  - Beitreten (`join`)

  A-29 nennt die Wirkung „enden beim Schließen ohne Warten“, aber keinen Grund.
- Fehlerszenario: Ein Prozessende mitten in `join`, `add_member` oder `leave` kann einen Teilzustand hinterlassen.
  Ein Beispiel ist eine gespeicherte Projektdatei ohne die zugehörigen Sync-Setups. Nicht geprüft: ob diese
  Engine-Funktionen ihre Schritte so ordnen, dass ein Abbruch folgenlos bleibt. Das liegt außerhalb von R4.
- Verlangte Änderung: A-29 nennt den Grund für den Verzicht auf Warten. Alternativ nimmt das Ausgangstor jede
  laufende Projektaktion auf, und die acht nicht abbrechbaren wartet es ohne Abbruch ab.

## 4 Abweichungen des Bereichs

| Abweichung | Stand | Begründung tragfähig? | Wirkung für Nutzer und Agenten genannt? |
|---|---|---|---|
| A-19 (`fortschritt.md:94-97`, `project-sync.md:351`) | unverändert; Code `sync_attempt.rs:43-45`, `:239` | ja: Das Laufkennzeichen schreibt `run_project_job` selbst (C5). | ja: kein Fortschritt je Datei, nur „Synchronisiere…“ und die Zusammenfassung |
| A-20 (`fortschritt.md:98-101`, `project-sync.md:352`), geändert | Code `sync_manual_project.rs:94-104` | ja, für belegte Sperre und laufendes Setup | nein, für jeden anderen Sperrfehler (R42-B-03) |
| A-29 (`fortschritt.md:124-128`, `project-sync.md:361`), geändert | Code `projects_state.rs:426-441`, `sync_run_state.rs:46`, `:74`, `:81`, `:99`; Tests 7304, 7305 | für Start, Abgabe und Lösen gegenstandslos (sie warten jetzt); für die acht übrigen Aktionen fehlt sie (R42-N-04) | ja |
| A-30 (`fortschritt.md:129-130`, `project-sync.md:362`) | unverändert | ja: Jede Abfrage eines Mitglieds liest über Share (C7-5). | ja |
| A-31 (`fortschritt.md:131-135`, `project-sync.md:363`) | unverändert; Knöpfe „Projekt öffnen“ und „Ordner öffnen“ im Diff nur Kontextzeilen (`UiAsk::OpenView`, `UiAsk::OpenFolder`); `ProjectsViewModel.kt` `projectViewLocation` unverändert | ja | ja |
| A-49 (`fortschritt.md:189-194`, `project-sync.md:394`), neu | Code wie R4-B-02 in Abschnitt 2 | ja: Eine Abfrage in einem Fenster darf keine Abgabe fortsetzen. | für den unterbrochenen Fall ja; was „Abgeben“ während einer noch laufenden fremden Abgabe bewirkt, fehlt (R42-B-02) |

## 5 Tor-1-Auflagen des Bereichs

- **B7-05:** Je Oberfläche gibt es einen Verzweigungsort: Desktop `sync_manual_run.rs:190` (vor dem Laufkennzeichen),
  Android `sync_attempt.rs:43` (nach Speicheranmeldung, Rechte- und Abbruchprüfung) und `:239` (`run_job`). Die
  Wirkungen prüfen 7301, 7302, 7306, 7307 und 7309; die Erneuerung von `OwnHeartbeat` prüft 7337. Erfüllt; Reste in
  R42-N-02 Nr. 1 und 2. Unter Windows werden die Android-Fälle nicht übersetzt (R42-B-01).
- **N7-03, die Punkte mit Bezug auf R4:**
  - Nr. 2 (liest `status` die Zustände der Mitglieder?): Die Fenster lesen mit `status_view`. Auf einem Mitglied
    liest jede Abfrage die Antwort des Hauptgeräts über Share; die Kosten nennt C7-5 (`project-sync.md:310`).
  - Nr. 4 (eine Fassung von `StartReport`): Beide Oberflächen zeigen die Notizen und `reread_hint` (Desktop
    `projects_jobs.rs:174-179`, Android `ProjectsViewModel.kt:75-76`, Test 7313). Ein Desktop-Test für `start_text`
    fehlt.
  - Die Punkte Nr. 1, 3, 5, 6, 7, 8, 9 und 10 betreffen Engine, Plan oder Transfer und liegen außerhalb von R4.

## 6 Projektregeln für die geänderten Dateien

- Geändert seit `308faf40` (`git diff --name-only`, 19 Dateien):
  - Kotlin:
    - `android/app/src/main/java/app/smartexplorer/android/api/ProjectApi.kt`
    - `android/app/src/main/java/app/smartexplorer/android/ui/sync/ProjectsScreen.kt`
    - `android/app/src/main/java/app/smartexplorer/android/ui/sync/ProjectsViewModel.kt`
    - `android/app/src/test/java/app/smartexplorer/android/ui/sync/ProjectSyncActionsTest.kt` (neu)
  - Rust (Zeilen / Byte):

    | Datei | Zeilen | Byte |
    |---|---:|---:|
    | `gui/src/app/core/projects_drafts.rs` (neu) | 87 | 2 966 |
    | `gui/src/app/core/projects_jobs.rs` (neu) | 210 | 8 313 |
    | `gui/src/app/core/projects_state.rs` | 444 | 16 619 |
    | `gui/src/app/core/projects_state_tests.rs` | 276 | 9 778 |
    | `gui/src/app/core/projects_ui.rs` | 327 | 13 154 |
    | `gui/src/app/core/projects_ui_detail.rs` | 409 | 17 500 |
    | `gui/src/app/core/sync_run_state.rs` | 101 | 3 878 |
    | `gui/src/app/os/shared/sync_exit_gate_task_tests.rs` | 358 | 13 185 |
    | `gui/src/app/os/shared/sync_manual_project.rs` | 142 | 4 835 |
    | `gui/src/app/os/shared/sync_manual_project_tests.rs` (neu) | 287 | 9 754 |
    | `mobile/src/mobile/os/shared/domains/project.rs` | 298 | 11 807 |
    | `mobile/src/mobile/os/shared/domains/project_tests.rs` | 297 | 11 491 |
    | `mobile/src/mobile/os/shared/domains/sync_attempt.rs` | 407 | 14 537 |
    | `mobile/src/mobile/os/shared/domains/sync_attempt_tests.rs` (neu) | 197 | 7 772 |
    | `mobile/src/mobile/os/shared/domains/sync_run_project.rs` | 81 | 3 571 |

  - Jede dieser 15 Rust-Dateien liegt unter 500 Zeilen und unter 50 KiB. `gui/src/app/core/state.rs` (500 Zeilen)
    ist seit `308faf40` unverändert (R4-N-09).
- Schichten: `gui` und `mobile` rufen nur `crate::project`, `crate::daemon` und `crate::syncjobs` aus der Engine
  über die Re-Exporte auf. Keine geänderte Engine-Datei nennt `gui` oder `mobile`. Kein Verstoß.
- `core/` ohne Plattformcode: In den geänderten Dateien unter `gui/src/app/core/` (`projects_drafts.rs`,
  `projects_jobs.rs`, `projects_state.rs`, `projects_ui.rs`, `projects_ui_detail.rs`, `sync_run_state.rs`) gibt es
  keinen Treffer für `cfg(windows`, `cfg(unix`, `target_os`, `std::os::`, `windows_sys`, `winreg` oder `cfg!(`.
- `unwrap`/`expect`/`panic!`: Alle neuen Vorkommen im Diff liegen in Testcode, nämlich in
  `sync_exit_gate_task_tests.rs:161`, `:345`, `sync_manual_project_tests.rs`, `project_tests.rs` und
  `sync_attempt_tests.rs`. Die Produktionszeilen enthalten keines.
- Register: Jeder neue oder geänderte `project_sync_task_*`-Test des Bereichs hat eine Zeile. Gezählt: 161 Zeilen
  mit Präfix `project_sync_task_`, davon 157 Rust und 4 Kotlin; 157 Rust-Funktionen mit diesem Präfix in
  `native/crates`.

## 7 Prüfen die neuen und geänderten Tests, was ihre Registerzeile sagt?

| Zeile | Test | Ergebnis |
|---|---|---|
| 7240 | `project_sync_task_hub_submit_transfers_and_thaws` | stimmt (Läufer Desktop über `Env::with_runner`) |
| 7246 | `project_sync_task_bridge_list_and_status_round_trip` | stimmt |
| 7247 | `project_sync_task_bridge_start_runs_as_task_and_emits_projects` | stimmt (je ein `projects` und `jobs` nach `start` und `project.cache`) |
| 7270 | `project_sync_task_desktop_order_actions_follow_work_state` | stimmt; das festgeschriebene Verhalten ist Gegenstand von R42-B-02 |
| 7298 | `project_sync_task_panicking_attempt_is_recorded_as_failed` | teilweise: „aufgezeichnet“ ungeprüft (R42-N-02 Nr. 3) |
| 7299 | `project_sync_task_storage_guards_cover_every_managed_setup` | stimmt |
| 7300 | `project_sync_task_status_view_reports_an_interrupted_submit_without_resuming` | stimmt |
| 7301 | `project_sync_task_desktop_run_consumes_confirmed_safety_stop` | teilweise: Einstieg `run_with` statt „Jetzt“ (R42-N-02 Nr. 1) |
| 7302 | `project_sync_task_desktop_context_runs_as_desktop_with_own_heartbeat` | stimmt |
| 7303 | `project_sync_task_desktop_refusals_map_like_ordinary_runs` | stimmt für die genannten Texte; den Fall aus R42-B-03 deckt er nicht ab |
| 7304 | `project_sync_task_desktop_exit_gate_counts_cancellable_actions` | stimmt |
| 7305 | `project_sync_task_close_waits_for_cancelled_project_action` | stimmt; Suite `project-sync-task`, läuft in `stage_ignored` |
| 7306 | `project_sync_task_android_project_run_lease_holds_without_run_mark` | teilweise: Zugriff ungeprüft (R42-N-02 Nr. 2) |
| 7307 | `project_sync_task_android_other_leases_write_the_android_run_mark` | stimmt |
| 7308 | `project_sync_task_bridge_status_reports_an_interrupted_submit` | stimmt |
| 7309 | `project_sync_task_android_project_run_context_is_its_own_android_mark` | stimmt |
| 7310 | `project_sync_task_actions_per_role_and_state` | teilweise: Mitglied in `submitting` weicht von Desktop ab (R42-N-02 Nr. 4) |
| 7311 | `project_sync_task_actions_wait_for_a_running_action_and_a_listed_conflict` | stimmt |
| 7312 | `project_sync_task_rule_lines_keep_leading_blanks` | stimmt |
| 7313 | `project_sync_task_start_message_names_the_reread_hint` | stimmt |

Die vier Kotlin-Tests (7310 bis 7313) habe ich nur gelesen; ob sie übersetzen, ist nicht belegt. Alle Datenklassen
in `ProjectApi.kt` haben Vorgabewerte, die Konstruktoraufrufe der Tests passen deshalb nach Lesung.

## 8 Suite und Dokumente

- **Zuordnung M1–M11:** `suite-zuordnung.md` ordnet jedem Fall aus `plan.md` Abschnitt D einen Test oder
  Suite-Schritt zu. Vier Fälle sind ausdrücklich ohne Test (`:410-411`): M4-60, B7-02 „alle Wege nennen“, B7-05
  „je Oberfläche ein Verzweigungsort“ und M11 „Doku nennt alle Grenzen“. Für R4 geprüft:
  - B7-05 am Code (Abschnitt 5).
  - M11 an den Grenzen des Bereichs: A-19, A-20, A-29, A-30, A-31 und A-49 stehen in `project-sync.md:351`, `:352`,
    `:361`, `:362`, `:363`, `:394`; R4-N-10 und R4-N-11 in `api.md:796`, `:812`. Mängel: R42-B-03 (A-20 unvollständig),
    R42-N-04 (A-29 ohne Grund), R42-N-03 Nr. 4 (A-52 in `TODO.md`).
  - M4-60 und B7-02 liegen außerhalb von R4.
  - Die teilweise abgedeckten Fälle stehen im Nachtrag (`:412-417`).
- **Kein Voll-, Installer- oder Release-Build:**
  - `lib_test_command` (`test-speed-setup-task.py:351-360`) baut die Bibliothekstests der Workspace-Crates ohne
    `smart_explorer_android` und `smart_explorer`.
  - Der Job `android` ruft `android/test-android-task.sh android-build` auf: NDK-Prüfung, APKs und JVM-Tests,
    weder Installer noch Release.
  - `stage_baseline` baut `v0.5.220` in einem Worktree, um Fehler zu vergleichen.
  - Erfüllt.
- **Zeitgrenzen ≥ 30 min:** `project-sync-task.yml` setzt für die Jobs 240, 330 und 150 min (`:39`, `:103`, `:162`)
  und für die Schritte 220, 310 und 130 min (`:76`, `:139`, `:202`). Erfüllt.
- **Jeder registrierte `project_sync_task_*`-Test läuft:**
  - Die 150 nicht ignorierten Rust-Tests laufen in `stage_unit` unter Linux und Windows. Ausnahme: die sieben Tests
    des Crates `smart_explorer_mobile`, die nur unter Linux übersetzt werden (R42-B-01).
  - Die sieben ignorierten Tests laufen in `stage_ignored` unter Linux und Windows, alle in einem Aufruf
    (R42-N-01). Ihre Zeilen nennen die Suite `project-sync-task`.
  - Die vier Kotlin-Tests laufen im Job `android`; deren Ergebnisdatei wird nach dem Dateinamen `ProjectSync`
    verlangt (`test-project-sync-task.py:28-30` und `:300-302`; `android/test-android-task.sh:458-462` kopiert die
    JUnit-Ergebnisse).
  - Es gibt keinen Präfix-Test außerhalb von `src/` und keinen im Wurzelpaket.
  - Erfüllt bis auf R42-B-01.
- **`stage_ignored` unter Linux und Windows, Zeilen nennen `project-sync-task`:**
  - Die sechs Engine-Tests (Liste unter R42-N-01) und der GUI-Test 7305 tragen `#[ignore = "…; Suite
    project-sync-task"]`.
  - Keine der sieben Dateien hat eine Plattformsperre.
  - Die Umgebung `SMART_EXPLORER_COPY_PASTE_TASK=1` und der isolierte App-Datenordner kommen aus `job_functional`.
  - Erfüllt.
- **Dokumente:**
  - `api.md` §3 und §4.17: vollständig (R4-B-06).
  - `docs/TODO.md:52` (PROJECT-SYNC): aktuell bis auf A-52 (R42-N-03 Nr. 4).
  - `docs/ARCHITEKTUR.md:148` und `docs/oberflaechen/INDEX.md:37`: seit `308faf40` unverändert und weiter zutreffend.
  - `project-sync.md` und `suite-zuordnung.md`: siehe R42-N-03.

## 9 Offene Fragen

1. Ob die sieben ignorierten Tests im gemeinsamen Prozess von `stage_ignored` grün laufen, ist nicht belegt. Ich habe
   keine Überlagerung prozessweiter Zustände gefunden, die einen davon bricht (R42-N-01). Die Reihenfolge der Tests
   in libtest ist eine Annahme.
2. Unter Windows bildet `host_gate_lock_tests.rs:304` mit `canonicalize()` einen Pfad mit Präfix `\\?\`. Ob das
   Host-Tor solche Pfade gleich behandelt, ist nicht geprüft (Bereich R1).
3. Ob die vier Kotlin-Tests und die geänderten Kotlin-Dateien übersetzen, ist nicht belegt; es gibt nur Lesung, keine
   Kotlin-Übersetzung.
4. Ob ein Abbruch durch Prozessende mitten in `members::join`, `add_member` oder `leave` einen Teilzustand
   hinterlässt (R42-N-04), ist nicht geprüft (Engine, außerhalb von R4).
5. Ob nach dem Wettlauf aus R42-B-02 die Marken des neuen Auftrags liegen bleiben und ob `run_pairs` frisch
   eingefrorene Paare ausführt, ist nicht geprüft (Engine).
6. Wie die Android-Seite einen Lauf mit der Fehlerart `busy` und dem Text „Projektsperre: <Fehler>“ anzeigt
   (R42-B-03), ist nicht nachgelesen.
