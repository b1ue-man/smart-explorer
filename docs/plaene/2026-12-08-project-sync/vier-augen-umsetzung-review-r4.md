# Vier-Augen-Prüfung Tor 2 (Umsetzung), Bereich R4: Oberflächen und Auslieferung

Datum: 2026-12-08. Kandidat: `9856e813..308faf40f35997cbae9da314ff3d40c8e967a842` auf `main` (lokal, nicht
gepusht). Bereich R4: Desktop-Fenster „Projekte“ mit „Projekt öffnen“/„Ordner öffnen“, Verzweigung des
Desktop-„Jetzt“ für Projekt-Setups, Brückendomäne `project.*`, Ereignis `projects`, Android-Ort `project://`,
Android-Seite „Projekte“, Verzweigung des Android-`sync.run` für Projekt-Setups, die Remote-Suite
(`native/test-project-sync-task.py`, `.github/workflows/project-sync-task.yml`), die Registerzeilen und die
Dokumentation (M9, M10, M11, C2-2).

Urteil: revisions

Zählung: P0 = 0, P1 = 1 (R4-B-01), P2 = 19 (R4-B-02 bis R4-B-07, R4-N-01 bis R4-N-13).

## 1 Grundlage und Vorgehen

- Alle Belege `Datei:Zeile` gelten für den Kandidaten `308faf40` und sind mit `git show 308faf40:<pfad>`
  gelesen. Der Arbeitsbaum wich während der Prüfung vom Kandidaten ab: zwei spätere Commits (`b4aa7dde`,
  `59379734`) und nicht committete Änderungen in `docs/oberflaechen/project-sync.md`,
  `docs/plaene/2026-12-08-project-sync/fortschritt.md` sowie in diesen Dateien unter `native/crates/engine/` und
  `native/crates/transfer/`: `daemon/os/shared/job_project.rs`, `job_project_run.rs`, `project_tick.rs`,
  `project/core/locator.rs`, `project/mod.rs`, `project/os/shared/backend.rs`, `backend_tests.rs`, `cache.rs`,
  `resolve_course.rs`, `view.rs`, `syncjobs/mod.rs`, `syncjobs/os/shared/job_state_store.rs`, dazu drei neue
  Testdateien `job_project_run_tests.rs`, `job_project_tests.rs`, `project_tick_tests.rs`. Diese Änderungen sind
  nicht Gegenstand dieses Protokolls. Die R4-Dateien unter `native/crates/gui/`, `native/crates/mobile/`,
  `android/`, die Suite und der Workflow sind im Arbeitsbaum gleich dem Kandidaten.
- Vom Hauptagenten festgestellt und hier nur zitiert: `cargo check --workspace --all-targets` lief auf dem
  Kandidaten für Linux und `x86_64-pc-windows-gnu` ohne Fehler (2026-12-08); die Warnungen in
  `share/core/fs.rs:141`, `gui/src/app/core/state.rs:406`, `gui/src/app/mod.rs:292`,
  `mobile/.../domains/sync_run.rs:89` und `:193` sowie `syncjobs/os/shared/persistence.rs:3` bestehen
  unverändert seit `9856e813`; `python3 native/test-register.py` meldet 7276 Tests, alle eingetragen; rustfmt ist
  angewendet. Kein Test lief; die Remote-Suite lief nicht, weil der Kandidat ohne GitHub-Zugangsdaten nicht
  gepusht werden kann. Das Verhalten ist deshalb aus dem Quelltext beurteilt.
- Dieser Prüfer hat nichts gebaut, keinen Test und kein `cargo` ausgeführt und nur `git show`, `git diff`,
  `git log`, `git grep` sowie Lesebefehle benutzt.
- Engine-Code unter `native/crates/engine/src/project/` und `daemon/` ist nur so weit gelesen, wie ein Befund
  von ihm abhängt (Vertrag an der Bereichsgrenze).

## 2 Befunde

### R4-B-01 (P1) Tor-1-Auflage B7-05 nur im Code erfüllt; die verlangten M4-Fälle der Desktop- und Android-Läufe fehlen

- Planabschnitt: Tor-1-Auflage B7-05 (`vier-augen-plan-review-7.md:291-319`, „M4-Fälle: Android-Projektlauf hält
  `KeepAwake`; Desktop bestätigt einen Sicherheitsstopp eines verwalteten Setups → der Lauf startet und verbraucht
  die Bestätigung“); M4-Abnahmesignal (`plan.md:1314`: „Desktop- und Android-Lauf eines Projekt-Setups → genau ein
  Kennzeichen (`Heartbeat::Own`), nach 200 s weiter laufend“, „verwaltetes Setup läuft weiter im Hintergrund und
  über Desktop ‚Jetzt‘“, „bestätigter Sicherheitsstopp wird im Projektlauf verbraucht“); Matrixzeile
  „Bearbeiten und Entfernen verwalteter Setups“ (`plan.md:1192`, Spalte Test).
- Beleg: Der Code erfüllt die Verzweigung: Desktop `gui/src/app/os/shared/sync_manual_run.rs:189-194`
  (vor dem Kennzeichen, `confirmed` wird weitergegeben), `gui/src/app/os/shared/sync_manual_project.rs:22-39`
  (`ProjectRunContext.confirmed`), Engine-Prüfung `engine/src/daemon/os/shared/job_project_run.rs:92-108`;
  Android `mobile/src/mobile/os/shared/domains/sync_attempt.rs:29-41` (nach Speicheranmeldung und Rechteprüfung),
  `:94-106` (`Lease::unmarked` hält `keep_awake::hold`). Kein Test ruft einen dieser Wege auf:
  `git grep "confirmed: Some\|ProjectConfirmation {"` findet nur `job_project.rs:33` und
  `sync_manual_project.rs:31`; `git grep "sync_manual_project\|Lease::acquire\|unmarked"` in `*tests*.rs` findet
  keinen Treffer; die R4-Tests mit Präfix `project_sync_task_` sind nur die acht aus Abschnitt 7.
- Fehlerszenario: Eine spätere Änderung verschiebt die Android-Verzweigung vor `register_storage_run`
  (`sync_attempt.rs:29`) oder lässt `_awake` in `Lease::unmarked` weg, oder der Desktop übergibt `confirmed: None`.
  Der Android-Lauf startet dann ohne Rechteprüfung oder fällt mit ausgeschaltetem Bildschirm in den Ruhezustand,
  bzw. „bestätigen und ausführen“ eines verwalteten Setups bleibt am Sicherheitsstopp hängen. Die eine Suite
  meldet in jedem dieser Fälle grün, weil kein Fall diese Wege ausführt. Das ist genau die Regression, gegen die
  B7-05 die Fälle verlangt hat.
- Verlangte Änderung: Tests mit Präfix `project_sync_task_` und Registerzeile:
  1. Desktop: verwaltetes Setup mit gespeichertem Sicherheitsstopp; `sync_manual_project::run` mit
     `Some(JobConfirmation)` passender Quelle/Ziel → Lauf `RunKind::Ran`, `blocked` danach verbraucht, Ursache
     `RunCause::Confirmed`; mit abweichendem Ziel → „Ungültige Bestätigung“, kein Lauf (Muster der bestehenden
     Desktop-Lauftests `gui/src/app/os/shared/sync_paths_task_tests.rs`, `sync_links_task_tests.rs`).
  2. Android: `Lease::acquire(job mit project, ctx, true)` schreibt kein Laufkennzeichen und hält Speicheranmeldung
     und Wachhalten; `Lease::acquire(…, false)` schreibt wie bisher das Android-Kennzeichen. Offen ist, ob
     `keep_awake` einen beobachtbaren Zähler für Tests hat (nicht geprüft); ohne ihn genügt eine Prüfung des
     Halters über eine Testhilfe in `sync_attempt.rs`.
  3. Desktop- und Android-Lauf eines Projekt-Setups → genau ein Laufkennzeichen (`Heartbeat::Own`) mit
     `Runner::Desktop` bzw. `Runner::Android`.

### R4-B-02 (P2) `status` setzt eine unterbrochene Abgabe im Abfrage-Faden des Desktops und synchron in der Android-Brücke fort; ein Abbruch durch den Nutzer wird nach 5 s rückgängig gemacht

- Planabschnitt: C4 „Arbeitszustände“ („Bricht der Prozess ab, setzt der nächste `submit` oder `status` auf dem
  Hauptgerät die Abgabe fort“, `plan.md:369-372`), C7 Desktop „Abfrage alle 5 s“ und Android (`plan.md:915-919`),
  Brückenvertrag „long work is started as a task“ (`mobile/src/mobile/mod.rs:136`); `AGENTS.md` „preserve existing
  behavior“ (Abbruch nicht schwächen).
- Beleg: `engine/src/project/os/shared/service.rs:141-142` ruft auf dem Hauptgerät `resume_submit`; `:243-262`
  startet bei `Submitting` `submit_in(…, MEMBER_WAIT, &cancel)` mit einem neuen, nie gesetzten `AtomicBool`.
  `engine/src/project/os/shared/submit.rs:85-87` setzt `Submitting` und entfernt die Marken vor dem Warten auf die
  Projektsperre; `:89-94` wartet bis `RUN_WAIT` = 600 s (`requests.rs:21`); `run_lock.rs:75-76` bricht das Warten
  bei gesetztem Abbruch mit Fehler ab; `submit.rs:116-123` lässt den Zustand dann `Submitting`. Desktop: der
  Abfrage-Faden ruft `project::status` alle 5 s (`gui/src/app/core/projects_ui.rs:353-372`, Aufruf `:368`);
  „Abbrechen“ setzt nur den Abbruch der Aktion (`projects_ui_detail.rs:113-118`). Android: `project.status` eines
  Hauptgeräts läuft synchron im Brückenaufruf (`mobile/src/mobile/os/shared/domains/project.rs:100-107`); die Seite
  fragt es auf dem Hauptgerät alle 15 s ab (`ProjectsViewModel.kt:186-189`).
- Fehlerszenario: Hauptgerät, ein Hintergrundlauf hält die Projektsperre. Der Nutzer klickt „Abgeben“, die Abgabe
  wartet auf die Sperre, der Nutzer klickt „Abbrechen“ → Fehler „… Abgabe erneut aufrufen“, Zustand bleibt
  `Submitting`. Spätestens 5 s nach Freiwerden der Sperre führt der Abfrage-Faden die ganze Abgabe ohne
  Abbruchmöglichkeit aus; das Fenster zeigt so lange keinen frischen Status. Auf Android blockiert derselbe Fall
  einen Brückenaufruf bis 600 s plus alle Paarläufe, ohne Aufgabe, ohne Abbruch und ohne Speicheranmeldung
  (R4-B-03). Datenverlust entsteht nicht (Annahme: die Marken sind schon entfernt, die Hintergrundläufe hätten
  dieselben Paare ohnehin abgeglichen).
- Verlangte Änderung: Die Oberflächen dürfen `status` nicht als billige Lesung benutzen, solange es eine Abgabe
  fortsetzen kann. Entweder bietet die Engine eine Statuslesung ohne Fortsetzung, die Desktop-Abfrage und
  Android-`project.status` benutzen, und die Oberflächen zeigen bei `Submitting` „Abgabe fortsetzen“ (ruft
  `submit` als abbrechbare Aktion bzw. Aufgabe); oder ein Abbruch während des Wartens auf die Projektsperre setzt
  den Zustand auf den vorigen (`Active`) zurück. Die zweite Variante liegt in der Engine (Bereich außerhalb R4).

### R4-B-03 (P2) Android-Projektaufgaben `submit`, `resolve` und die Fortsetzung in `status` laufen ohne Speicheranmeldung

- Planabschnitt: Matrix „Läufe“ und B7-05 (Speicheranmeldung mit Rechteprüfung auf jedem Android-Laufweg,
  `plan.md:703-705`); `AGENTS.md` „preserve existing behavior“ (Berechtigungen nicht schwächen).
- Beleg: `register_storage_run` (`engine/src/daemon/os/shared/host_state.rs:50-65`) bricht einen Lauf ab, sobald
  der Zugriff auf den geteilten Speicher fehlt oder widerrufen wird. Aufrufer sind nur
  `engine/src/daemon/os/shared/job_supervisor.rs:374`, `mobile/.../domains/sync_attempt.rs:29`,
  `sync_merge.rs:122` und `sync_run.rs:392`. Die Aufgaben `project.submit` und `project.resolve`
  (`mobile/.../domains/project.rs:194-219`) und die Fortsetzung in `project.status` (`:104-106`, R4-B-02) führen
  über `requests::run_pairs` (`engine/src/project/os/shared/requests.rs:25-62`) bzw. `resolve_in` Paarläufe aus,
  ohne eine Speicheranmeldung zu nehmen.
- Fehlerszenario: Android ist Hauptgerät (`plan.md` Matrix „Android als Mitglied“), Projektordner im geteilten
  Speicher. Der Nutzer entzieht „Zugriff auf alle Dateien“, während eine Abgabe läuft, oder startet die Abgabe ohne
  diesen Zugriff. Der Lauf wird nicht abgebrochen. Annahme (nicht geprüft): ohne den Zugriff listet Android Dateien
  anderer Apps im Arbeitsordner nicht; der Abgleich sieht sie als gelöscht und überträgt die Löschung zu den
  Mitgliedern, begrenzt nur durch die Löschgrenze des Sicherheitsstopps; die Versionen (30 Tage) der Gegenseite
  halten die Dateien wiederherstellbar.
- Verlangte Änderung: Die Brückenaufgaben `submit` und `resolve` und jede Fortsetzung einer Abgabe nehmen je
  verwaltetem Setup des Projekts `register_storage_run(source, target, cancel)` mit dem Abbruch der Aufgabe und
  enden mit „Dateizugriff fehlt“, wenn `access_missing()` gilt; gleichwertig nimmt `run_project_job_in` die
  Anmeldung selbst. Ob der Lauf-Faden `project_tick` des eingebetteten Dienstes dieselbe Lücke hat, liegt außerhalb
  von R4 (Abschnitt 9).

### R4-B-04 (P2) Desktop: Liste „Sync-Setups“ wird nach Projektaktionen nicht neu geladen; „Sync-Setups öffnen“ zeigt eine veraltete Liste

- Planabschnitt: „Oberflächen-Abgleich“, Zeile „Dauerabgleich, Einfrieren – Desktop Sync-Setups“
  (`plan.md:1229`); Matrix „Sicherheitsstopps verwalteter Setups – Nutzer bestätigt im Fenster ‚Sync-Setups‘“
  (`plan.md:1193`).
- Beleg: `add_member`, `remove_member`, `set_work_folders`, `set_rules` und `set_cache_minutes` schreiben die
  verwalteten Setups neu (`engine/src/project/os/shared/members.rs:295-345`, `apply_setups` in `:343`; Setups nur
  auf dem Hauptgerät, `jobs.rs:72-74`). Der Desktop lädt `self.sync_jobs` nur über `reload_sync_jobs`
  (`gui/src/app/core/menus_sync_jobs.rs:264-271`), aufgerufen nach Sync-Ergebnissen, Vergleich, Bearbeiten und
  Start, nicht nach einer Projektaktion (`projects_ui.rs:65-93` lädt nichts). Der Knopf „Sync-Setups öffnen“ bei
  Sicherheitsstopps (`projects_ui_detail.rs:277-287`, Knopf `:283`) setzt nur `self.show_sync_jobs = true`
  (`projects_ui.rs:112`).
- Fehlerszenario: Hauptgerät, Fenster „Sync-Setups“ einmal geladen. Der Nutzer nimmt im Fenster „Projekte“ ein
  Mitglied auf; dessen Setups laufen im Hintergrund und erreichen einen Sicherheitsstopp. „Sync-Setups öffnen“
  zeigt die Liste ohne diese Setups; der Stopp ist dort nicht bestätigbar, bis ein anderer Ladeanlass kommt oder
  die App neu startet. Umgekehrt bleiben nach „Mitglied entfernen“ entfernte Setups sichtbar; „Jetzt“ darauf endet
  mit „nicht gefunden“. Läufe und Vorschau selbst lesen frisch (`sync_manual_run.rs:189`,
  `preview_core.rs:25`), daher kein falscher Abgleich.
- Verlangte Änderung: Nach jeder beendeten Projektaktion, die Setups ändern kann (`create`, `add_member`,
  `remove_member`, `leave`, `folders`, `rules`, `cache`, `cleanup`, `submit`, `resolve`), und beim Knopf
  „Sync-Setups öffnen“ `reload_sync_jobs` aufrufen.

### R4-B-05 (P2) Android: Projektänderungen senden nur `projects`, nicht `jobs`; Sync-Tab, Echtzeit-Beobachter und Dienstanzeige bleiben veraltet

- Planabschnitt: C7 Android (`plan.md:918-919`, Muster `sync_jobs.rs:29-31`); „Oberflächen-Abgleich“, Zeile
  „Dauerabgleich, Einfrieren – Android Sync-Tab“ (`plan.md:1229`); Brückenvertrag §3 („`{"type":"jobs"}`
  Sync-Jobs/Ergebnisse geändert → `sync.jobs` neu laden“, `api.md:144`); Vorbild `vault.syncCreate` („ein
  Ereignis `jobs` folgt“, `api.md:618-619`, `mobile/.../domains/vault_keys.rs:378`).
- Beleg: `mobile/.../domains/project.rs:254-260` (`notify`) sendet nur `{"type":"projects"}`; `change` (`:221-232`)
  und `spawn` (`:237-252`) rufen nur `notify`. Auf `jobs` reagieren `SyncViewModel.kt:78` (Liste),
  `HostMonitor.kt:140` (`BackgroundController.refreshSchedule`, `MediaStoreSync.jobsChanged`) und
  `BackgroundService.kt:119`; `MediaStoreSync.kt:78-80` liest die Echtzeit-Wurzeln nur bei einem `jobs`-Ereignis
  neu; die verwalteten Setups haben den Auslöser Echtzeit (`engine/src/project/os/shared/jobs.rs:89`).
- Fehlerszenario: Android ist Hauptgerät; der Nutzer nimmt auf der Seite „Projekte“ ein Mitglied auf. Der Sync-Tab
  zeigt die neuen Setups nicht, bis ein anderes `jobs`-Ereignis kommt; der Medienbeobachter beobachtet den
  Projektordner nicht als Echtzeit-Wurzel. Annahme (nicht geprüft): Läufe starten dann nur über die Abfrage des
  Dienstes (`rt_poll_secs`, `jobs.rs:90`) und den 60-s-Takt von `HostMonitor.kt` (Zeitplan), nicht sofort nach
  einer Änderung. Nach `submit` und `resolve` zeigt der Sync-Tab alte Laufergebnisse der verwalteten Setups.
- Verlangte Änderung: `notify` sendet zusätzlich `{"type":"jobs"}` nach jeder Aktion, die Setups oder deren
  Laufzustand ändern kann (`create`, `add_member`, `remove_member`, `leave`, `folders`, `rules`, `cache`,
  `cleanup`, `start`, `submit`, `resolve`); Rust-Test in `project_tests.rs` prüft beide Ereignisse.

### R4-B-06 (P2) Brückenvertrag `api.md` beschreibt weder die Methoden `project.*` noch das Ereignis `projects`

- Planabschnitt: C7 Android „Brückendomäne `project.*`; Ereignis `{"type":"projects"}`“ (`plan.md:918-919`);
  M10, M11 „Doku“.
- Beleg: `docs/superpowers/plans/2026-09-25-android-apk/api.md` hat Abschnitte §4.1 bis §4.16 (letzter `:757`),
  keinen für `project.*`; die Ereignisliste in §3 (`:136-150`) nennt `projects` nicht. Der Kandidat ändert nur §2
  (`:72-78`, Ort `project://`). Die Antworten der Domäne behalten die snake_case-Namen der Engine
  (`mobile/.../domains/project.rs:5-6`, `ProjectApi.kt` mit `@SerialName`), §2 nennt als Konvention camelCase
  (`api.md:70`); die Ausnahme steht nur im Quelltextkommentar.
- Fehlerszenario: Wer die Brücke nach dem Vertrag benutzt oder prüft, findet die 14 Methoden, ihre Argumente
  (`project`, `workFolders`, `hubFolder`, `memberFolder`, `minutes`, `goal`, `reason`, `path`, `keep`, `device`),
  die Antwortformen (`{"status": …}` auf dem Hauptgerät, `{"taskId": …}` auf einem Mitglied), die Aufgabenart
  `project`, die Fehlerart `project_failed` und das Ereignis nicht; Kotlin und Rust driften ohne Gegenstück.
- Verlangte Änderung: §4.17 „Project Sync (`project.*`)“ mit allen 14 Methoden, Argumenten, Antworten,
  Aufgabenart, Fehlerarten und der snake_case-Ausnahme; in §3 die Zeile `{"type":"projects"}`.

### R4-B-07 (P2) A-29: Schließen der App bricht laufende Projektaktionen ohne Warten ab; das bestehende Ausgangstor gilt für sie nicht

- Planabschnitt: Abweichung A-29 (`fortschritt.md:123-125`, dritter Teil); `AGENTS.md` „preserve existing
  behavior“ (Abbruch und Sicherungen); Doku `project-sync.md:360` (Stelle dort „nicht nachgelesen“).
- Beleg: Das Ausgangstor hält das Fenster offen, solange `desktop_sync_active` gilt, und zeigt „Das Fenster bleibt
  offen, damit Dateien und Sicherungen abgeschlossen werden können“ (`gui/src/app/os/shared/sync_exit_gate.rs:57-72`
  und folgende). `desktop_sync_active` zählt nur `sync_workers` und `conflict_resolution`
  (`gui/src/app/core/sync_run_state.rs:36-44`). Projektaktionen laufen auf eigenen Fäden über `spawn_worker`
  (`projects_ui.rs:130-133`, `:334-349`) und sind dort nicht eingetragen. `submit` auf dem Hauptgerät führt
  Paarläufe im Desktop-Prozess aus (`submit.rs:89-94`); `resolve both` schreibt Dateien und eine Konfliktkopie.
- Fehlerszenario: Hauptgerät, „Abgeben“ läuft mit mehreren Paarläufen; der Nutzer schließt das Fenster. Der Prozess
  endet mitten in einem Paarlauf, ohne Abbruchsignal und ohne Warten. Annahme (Bereich der Sync-Schicht, nicht
  geprüft): der Abgleich schreibt über Zwischendateien und die Grundlage erst nach dem Anwenden, daher kein
  Datenverlust; der Zustand bleibt `Submitting` und wird beim nächsten `status` fortgesetzt (R4-B-02). Für
  gewöhnliche Desktop-Läufe gilt dagegen das Ausgangstor.
- Verlangte Änderung: Laufende abbrechbare Projektaktionen (`start`, `submit`, `resolve`) in das Ausgangstor
  aufnehmen: beim Schließen deren Abbruch setzen und wie bei `sync_workers` auf das Ende warten. Falls die
  Abweichung bleibt, braucht A-29 eine Begründung und `project-sync.md:360` einen geprüften Beleg.

### R4-N-01 (P2) Regelzeilen: Android entfernt führende Leerzeichen, Desktop und Engine nicht

- Planabschnitt: C3 Regeln (gitignore-Form), C7 „dieselben Funktionen“.
- Beleg: `ProjectsViewModel.kt:343` (`lines()` mit `trim()`), benutzt für Regeln in `:231`; Desktop
  `gui/src/app/core/projects_state.rs:478-481` (`trim_end`); Engine `engine/src/project/core/rules.rs:114`
  (`trim_end`, `starts_with('#')`).
- Fehlerszenario: Eingabe ` #alt` oder ` !keep`: Desktop und CLI speichern ein Muster mit führendem Leerzeichen,
  Android einen Kommentar bzw. einen Wiedereinschluss. Dieselbe Eingabe ergibt je Oberfläche andere Regeln.
- Verlangte Änderung: Android benutzt für Regeln `trimEnd()` wie Desktop und Engine; `trim()` bleibt für
  Arbeitsordner (`:227`).

### R4-N-02 (P2) Android zeigt den Neu-Lesen-Hinweis von `start` nicht

- Planabschnitt: M4 „`StartReport` mit … Neu-Lesen-Hinweis“ (`plan.md:1314`), C7 „dieselben Funktionen“.
- Beleg: `ProjectApi.kt:163` liest `reread_hint`; `ProjectsViewModel.kt:249-257` zeigt nur „Auftrag gestartet“,
  Notizen und `hubAnswer.cause`. Desktop hängt ihn an (`gui/src/app/core/projects_ui.rs:462`). Text:
  `engine/src/project/os/shared/start.rs:24`.
- Fehlerszenario: Ein Nutzer startet auf Android einen Auftrag und erfährt nicht, dass vor `start` gelesene Dateien
  vor dem Ändern neu zu lesen sind.
- Verlangte Änderung: `rereadHint` in die Meldung nach `start` aufnehmen.

### R4-N-03 (P2) Desktop-Text und Testkommentar widersprechen A-29/W-9

- Planabschnitt: A-29, W-9 (Start in `Conflicts` erlaubt).
- Beleg: `gui/src/app/core/projects_ui_detail.rs:32` „Offene Konflikte – erst lösen, dann einen neuen Auftrag
  starten.“, obwohl `projects_state.rs:59-60` den Start in `Conflicts` freigibt und `projects_ui_detail.rs:136-141`
  die Felder dafür zeigt. Kommentar `projects_state_tests.rs:98-99` „Start only at `Idle` … resolve only at
  `Conflicts`“ gegen die Erwartung `:105-110` (Start und Lösen in `Idle` und `Conflicts`).
- Fehlerszenario: Das Fenster sagt „erst lösen“ und bietet daneben „Auftrag starten“ an; der Testkommentar
  beschreibt eine andere Regel als der Test prüft.
- Verlangte Änderung: Text etwa „Offene Konflikte – lösen, oder einen neuen Auftrag starten.“; Kommentar an die
  Erwartung anpassen.

### R4-N-04 (P2) A-20: „Setup läuft bereits“ erscheint bei Projekt-Setups als Fehler, bei gewöhnlichen Setups als Besetzt-Hinweis

- Planabschnitt: A-20.
- Beleg: `sync_manual_project.rs:40-49` macht aus jedem nicht gestarteten Lauf außer `Frozen` einen Fehler
  „Sync nicht gestartet“ mit `errors = 1` (`:57-62`), auch aus `RunKind::Busy`; gewöhnliche Setups melden belegt
  als `Outcome { busy: true }` (`sync_manual_run.rs:225-230`).
- Fehlerszenario: „Jetzt“ auf einem verwalteten Setup, das gerade im Hintergrund läuft → Fehlermeldung statt des
  bekannten Besetzt-Hinweises.
- Verlangte Änderung: `RunKind::Busy` auf `Outcome { busy: true }` abbilden; A-20 entsprechend fassen.

### R4-N-05 (P2) Läufe aus `submit` und `resolve` tragen auf Desktop und Android die Läuferkennung `Cli`

- Planabschnitt: C5 „Lauf mit Konfliktliste und Läuferkennung“.
- Beleg: `engine/src/project/os/shared/submit.rs:94` und `:106` übergeben `Runner::Cli` an `requests::run_pairs` bzw.
  `requests::execute`; `resolve.rs:234` setzt für das Hauptgerät `Runner::Cli`. Desktop und Android rufen dieselben
  Funktionen (`projects_ui.rs:383`, `:387`, `mobile/.../domains/project.rs:52-57`, `:217`).
- Fehlerszenario: Eine Abgabe aus dem Desktop-Fenster erscheint in Laufzustand und Protokoll der Setups als
  CLI-Lauf.
- Verlangte Änderung: Läufer als Parameter von `submit`/`resolve` (Engine, außerhalb R4) und aus den Oberflächen
  `Runner::Desktop` bzw. `Runner::Android` übergeben; sonst als Grenze dokumentieren.

### R4-N-06 (P2) Die Kotlin-Freigaben `actionsOf` haben keinen Test

- Planabschnitt: M10 (Abnahmesignal nur Rust-Test und Kotlin-Kompilierung).
- Beleg: `ProjectsViewModel.kt:45` (`internal fun actionsOf`) wiederholt die Freigaben von `projects_state.rs:46-86`;
  die Suite wertet das Fehlen einer JVM-Testklasse „ProjectSync“ als bestanden
  (`native/test-project-sync-task.py:283-286`).
- Fehlerszenario: Eine Abweichung der Android-Knöpfe von Engine und Desktop (zum Beispiel „Abgeben“ in `Idle`)
  bleibt unentdeckt.
- Verlangte Änderung: JVM-Test `ProjectSyncActionsTest` für `actionsOf` je Rolle und Zustand, mit Registerzeile.

### R4-N-07 (P2) Die Suite ordnet Tests den Meilensteinen nicht zu

- Planabschnitt: D, M1 bis M11; `AGENTS.md` „mandatory workflow“ Schritt 7 („maps every planned milestone to its
  expected result“).
- Beleg: Die Suite wählt Tests über das Präfix `project_sync_task_` und die Modulfilter
  (`native/test-project-sync-task.py:46-48`); eine Zuordnung Meilenstein → Test fehlt. Von den 97 Registerzeilen
  `project_sync_task_*` am Kandidaten nennen 40 einen Meilenstein (M3: 4, M4: 2, M5: 7, M6: 8, M7: 11, M8: 3,
  M9: 4, M10: 2), 57 keinen; M1 und M2 nennt keine Zeile.
- Fehlerszenario: Fehlende Fälle eines Meilensteins (Beispiel R4-B-01) fallen erst beim Lesen des Plans auf, nicht
  in der Suite.
- Verlangte Änderung: Zuordnungstabelle Meilensteinfall → Test (oder Spalte „Schützt“ mit Meilenstein je Zeile).

### R4-N-08 (P2) M11: Graph-Auffrischung nicht ausgeführt

- Planabschnitt: M11 (`plan.md:1321`, `graphify-out/` Vollauffrischung); `AGENTS.md` „graphify“.
- Beleg: `fortschritt.md:20` „Graph-Auffrischung nicht möglich: `graphify` für diesen Nutzer nicht installiert“.
- Fehlerszenario: Spätere Abfragen über `graphify query` sehen die neuen Module nicht.
- Verlangte Änderung: Auffrischung nachholen, sobald `graphify` verfügbar ist; bis dahin offen in M11 lassen.

### R4-N-09 (P2) `state.rs` hat 500 Zeilen

- Planabschnitt: `AGENTS.md` Dateigröße; M9-Ausnahme „je 1 Zeile“ (`plan.md:1319`).
- Beleg: `gui/src/app/core/state.rs` 499 → 500 Zeilen (`wc -l` am Kandidaten), 28 635 Byte; nicht neu, eine Zeile.
- Fehlerszenario: keines; die Regel „unter 500“ gilt für neue oder wesentlich geänderte Dateien, die Suite prüft
  „höchstens 500“ (`test-project-sync-task.py:134`). Die nächste Zeile braucht eine Auslagerung.
- Verlangte Änderung: keine im Kandidaten; festgehalten.

### R4-N-10 (P2) Android `project.join` und `project.add_member` lesen synchron über Share

- Planabschnitt: Brückenvertrag (`mobile/src/mobile/mod.rs:136`).
- Beleg: `mobile/.../domains/project.rs:124-140` ruft `members::join`/`add_member` über `change` synchron;
  `engine/src/project/os/shared/members_join.rs:99` (`read_hub_project`) und `:250-253` (`find_member_folder`,
  `read_member_file`) lesen vom anderen Gerät.
- Fehlerszenario: Ein unerreichbares Gerät blockiert den Brückenaufruf bis zur Zeitgrenze der Share-Verbindung;
  kein Abbruch. Ein Hängen der Oberfläche entsteht nicht, weil `Core.call` auf `Dispatchers.IO` läuft
  (`android/.../core/Core.kt:82-93`).
- Verlangte Änderung: beide als Aufgabe der Art `project` führen oder die Grenze im Brückenvertrag nennen.

### R4-N-11 (P2) Das Ereignis `projects` kommt nur aus Brückenaufrufen

- Planabschnitt: C7 Android „Ereignis bei Zustandswechsel“ (`plan.md:918-919`).
- Beleg: Einziger Sender ist `mobile/.../domains/project.rs:259`; Zustandswechsel durch den Takt des Dienstes
  (Antwort des Hauptgeräts, Konflikte aus Hintergrundläufen) senden nichts. Die Seite lädt alle 15 s neu
  (`project-sync.md:310`).
- Fehlerszenario: Ein Ergebnis des Hauptgeräts erscheint auf Android bis zu 15 s später.
- Verlangte Änderung: keine Pflicht; im Brückenvertrag (R4-B-06) festhalten, dass `projects` nur Aktionen der
  Brücke meldet.

### R4-N-12 (P2) Eine Panik im Projektlauf hinterlässt auf Desktop und Android keinen Laufbericht

- Planabschnitt: C5 (Lauf zeichnet sich selbst auf).
- Beleg: Gewöhnliche Läufe zeichnen auch nach einer Panik einen Fehlversuch auf (Desktop
  `sync_manual_run.rs:47-59`, `:110-135` bei `claimed`; Android `sync_attempt.rs:255` und folgende). Im
  Projektzweig bleibt `claimed` unverändert falsch (`sync_manual_project.rs:1-5`), und
  `sync_run_project.rs:14-70` fängt keine Panik; `run_project_job_in` zeichnet nur bei normalem Ende auf.
- Fehlerszenario: Panik im Projektlauf → kein Versuch im Laufzustand. Annahme (nicht geprüft): das Kennzeichen aus
  `admit` gilt nach Ablauf seiner Erneuerung als verwaist, danach läuft das Setup wieder.
- Verlangte Änderung: in `run_project_job_in` (Engine) eine Panik fangen und als `Failed` aufzeichnen, oder die
  Grenze dokumentieren.

### R4-N-13 (P2) Der Desktop liest den Status eines Mitglieds alle 5 s über Share; Android nur auf Abruf (A-30)

- Planabschnitt: C7 Desktop „Abfrage alle 5 s“, A-30.
- Beleg: `gui/src/app/core/projects_ui.rs:353-372` ruft `project::status` für das gewählte Projekt; auf einem
  Mitglied liest `service.rs:143-150` die Antwort des Hauptgeräts über Share. Android begründet A-30 genau mit
  diesen Kosten (`fortschritt.md:126-127`).
- Fehlerszenario: keines; Netzlast auf dem Desktop, solange das Fenster offen ist und ein Mitgliedsprojekt gewählt
  ist. Planmäßig.
- Verlangte Änderung: keine; in `project-sync.md` C7-5 als Kosten nennen.

## 3 Prüfung (a): Vollständigkeit

| Vorgabe | Stand am Kandidaten | Beleg |
|---|---|---|
| C7 Desktop: Fenster „Projekte“, Öffner im Sync-Menü neben „Sync-Setups…“ | erfüllt | `gui/src/app/core/menus_sync.rs` (+7 Zeilen, Knopf „Projekte…“), `frame_layout.rs` (Aufruf `ui_projects`) |
| C7 Desktop: Liste, Status je Gerät, Arbeitsordner, Regeln, Mitglieder hinzufügen/entfernen, Auftrag starten/abgeben, Konflikte lösen, „Projekt öffnen“ | erfüllt | `projects_ui.rs`, `projects_ui_detail.rs:99-141`, `:277-287`, `projects_state.rs:46-86` |
| C7 Desktop: Abfrage alle 5 s, solange offen | erfüllt | `projects_state.rs` `POLL_EVERY`; `projects_ui.rs:43-48` |
| C7 Android: Seite „Projekte“ im Sync-Tab mit denselben Funktionen | erfüllt mit R4-N-01, R4-N-02 | `SyncViewModel.kt` (`SyncPage.Projects`), `SyncScreen.kt`, `ProjectsScreen.kt`, `ProjectsViewModel.kt` |
| C7 Android: Brückendomäne `project.*` | erfüllt (14 Methoden) | `mobile/.../domains/project.rs:73-89`, `domains/mod.rs:170` |
| C7 Android: Ereignis `projects` | erfüllt für Brückenaktionen (R4-N-11); `jobs` fehlt (R4-B-05) | `project.rs:254-260`, `CoreEvents.kt:45`, `ProjectsViewModel.kt:103` |
| C2-2 „Projekt öffnen“ Desktop | erfüllt | `projects_open.rs` (`open_project_view`, `view_session` mit Präfix `project://<ID>`), Test `project_sync_task_desktop_open_view_session_at_project_location` |
| C2-2 „Projekt öffnen“ Android | erfüllt | `mobile/src/mobile/core/location.rs` (`LocKind::Project`), `pool.rs` (`Plan::Project`), `crumbs.rs`, `ProjectsViewModel.kt` `projectViewLocation`; Test `project_sync_task_android_loc_project_kind` |
| M9 Dateien und Abnahme (`cargo check` beider Ziele, Test der Zustandslogik) | erfüllt; `cargo check` laut Hauptagent für Linux und `x86_64-pc-windows-gnu`; 4 Tests in `projects_state_tests.rs`, nicht gelaufen | Abschnitt 1, Abschnitt 7 |
| M10 Dateien und Abnahme (Rust-Test der Domäne, Kotlin-Kompilierung in der Suite) | erfüllt; 2 Tests in `project_tests.rs`; Kotlin-Kompilierung im Job `android` (`assembleDebug`); nicht gelaufen | `android/test-android-task.sh:458-462` |
| M11 Doku | erfüllt mit Lücke `api.md` (R4-B-06) | `docs/oberflaechen/project-sync.md`, `INDEX.md`, `ARCHITEKTUR.md`, `TODO.md` (Diff gelesen) |
| M11 Testregister | erfüllt (alle 8 R4-Tests mit Zeile) | Abschnitt 7 |
| M11 Suite mit Jobs `gate`, `functional`, `android`, Zeitgrenze ≥ 30 min | erfüllt | Abschnitt 8 |
| M11 Graph | offen (R4-N-08) | `fortschritt.md:20` |
| Oberflächen-Abgleich | erfüllt außer Zeile „Dauerabgleich, Einfrieren“ (R4-B-04, R4-B-05) | `plan.md:1220-1230` |
| Tor 1 B7-05 | Code erfüllt, verlangte M4-Fälle fehlen (R4-B-01) | `sync_manual_run.rs:189-194`, `sync_attempt.rs:29-41` |
| Tor 1 N7-03 Nr. 2 (`status` liest keine Mitgliedszustände) | auf R4-Seite erfüllt: Hauptgerät-Status in Brücke und Desktop ohne Share-Lesung der Mitglieder; Fortsetzung einer Abgabe siehe R4-B-02 | `project.rs:97-107` |
| Tor 1 N7-03 Nr. 9 (`start` in `Conflicts`) | auf R4-Seite erfüllt: Start in `Conflicts` freigegeben, Notizen des `StartReport` angezeigt | `projects_state.rs:59-60`, `projects_ui.rs:458-464`, `ProjectsViewModel.kt:253` |
| Tor 1 N7-03 Nr. 1, 3 bis 8, 10 | betreffen keine R4-Datei | – |

## 4 Prüfung (b): Abweichungen

| Abweichung | Begründet | Wirkung dokumentiert | Bemerkung |
|---|---|---|---|
| A-19 (Android-Verzweigung in `Lease::acquire`, `run_job`; kein Fortschritt je Datei) | ja: Verzweigung nach Speicheranmeldung und Rechteprüfung, Wachhalten bleibt (`sync_attempt.rs:29-41`, `:94-106`), Konfliktprüfung, Lösung und Zusammenführung behalten das Android-Kennzeichen (`run = false`) | ja: `project-sync.md:350`, Tabelle `:190` | Plan M4 nannte „≤ 6 Zeilen“; die Datei wuchs um 34 Zeilen auf 395 (unter 500); A-19 nennt nur die 3 Zeilen der Verzweigung |
| A-20 (Desktop: „Sync nicht gestartet“, eingefroren als Hinweis, Paarumgebung neu geöffnet) | teilweise: eingefroren als Hinweis ja; belegt als Fehler weicht vom bestehenden Besetzt-Hinweis ab (R4-N-04) | ja: `project-sync.md:351` | – |
| A-29 (Start/Lösen in `Idle` und `Conflicts`; Lesecache und Mitglied entfernen auch während eines Auftrags; Schließen ohne Abbruch und Warten) | Teile 1 und 2 ja (gleich Engine: `members.rs:317-321` ohne Auftragsprüfung, A-18); Teil 3 nein, keine Begründung in `fortschritt.md:123-125` (R4-B-07) | ja: `project-sync.md:360`; die Schließen-Stelle dort als „nicht nachgelesen“ markiert | Text und Testkommentar widersprechen Teil 1 (R4-N-03) |
| A-30 (Android: Textfelder statt Ordnerwähler; Status eines Mitglieds nur auf Abruf) | ja: Kosten einer Share-Aufgabe je Abfrage | ja: `project-sync.md:361` | Desktop fragt weiter alle 5 s (R4-N-13) |
| A-31 („Projekt öffnen“ Desktop neuer Tab, Android `project://` als Ort, Kotlin setzt `project://<ID>/` zusammen) | ja: wie `vault://`; die ID stammt aus der Antwort | ja: `project-sync.md:216`, `:362`; `api.md:72-78` | Methoden und Ereignis fehlen im Vertrag (R4-B-06) |

## 5 Prüfung (c): Zerstörungsfreiheits-Matrix für die R4-Wege

| Bestehendes Verhalten | Erhalten | Beleg |
|---|---|---|
| Speicheranmeldung und Rechteprüfung Android | `sync.run` ja; `project.submit`, `project.resolve`, Fortsetzung in `project.status` nein (R4-B-03) | `sync_attempt.rs:29-41`; `project.rs:100-107`, `:194-219` |
| Wachhalten | Desktop „Jetzt“ ja (`sync_manual_run.rs:39`); Android `sync.run` ja (`sync_attempt.rs:103`); jeder Projektlauf ja (`engine/src/daemon/os/shared/job_project.rs:280`); Android-Projektaufgaben zusätzlich `TaskKeeper.keepCpuAwake` (`ProjectApi.kt:331-334`) | – |
| Bestätigung von Sicherheitsstopps | Desktop ja: `confirmed` bis `confirm_block` (`sync_manual_project.rs:24-35`, `job_project_run.rs:92-108`); Android ja: `sync.confirmBlock` (`domains/mod.rs:207`), Prüfung `sync_run.rs:326-333`, Verbrauch im Versuch (`engine/src/daemon/os/shared/job.rs:309-310`); ohne Test (R4-B-01); Auffindbarkeit der Stopps eingeschränkt (R4-B-04, R4-B-05) | – |
| Lesende Nehmer der Paarsperre | ja | Desktop `sync_manual_run.rs:68`, Android `sync_merge_recovery.rs` (`acquire_for_reading`) |
| Gewöhnliche Setups (Laufweg, gespeicherte Bedeutung) | ja: Desktop- und Android-Weg unverändert bis auf die Verzweigung und den Parameter `run` | Diff `sync_manual_run.rs` (17 Zeilen), `sync_attempt.rs` (34 Zeilen) |
| Abbruch | Desktop- und Android-Lauf ja (`sync_run_project.rs:64-67`); Abbruch einer Abgabe wird durch `status` rückgängig (R4-B-02); Schließen der App (R4-B-07) | – |
| Sicherungen, Konfliktkopien, Versionen | R4 ändert diese Wege nicht; Projektläufe über die Engine | – |
| Orte und Favoriten der Dateien-Seite (Android) | ja: nur ein neuer Zweig für `project`, bestehende Schemata unverändert; Favoritenschlüssel = Ort | Diff `location.rs`, Test `project_sync_task_android_loc_project_kind` |
| Lokale Dateiansicht Desktop | ja: „Ordner öffnen“ öffnet einen gewöhnlichen lokalen Tab | `projects_open.rs` `open_project_folder` |
| Windows/Linux/Android | ja: keine Plattformzweige in den R4-Dateien | Abschnitt 7 |

## 6 Prüfung (d): Datenverlust, Sicherheit, Nebenläufigkeit

- Datenverlust: R4-B-03 (Android ohne Speicheranmeldung, begrenzt durch Löschgrenze und Versionen, Annahme),
  R4-B-07 (Prozessende mitten im Paarlauf, Annahme Absturzfestigkeit der Sync-Schicht). Kein Weg in R4 schreibt an
  Sicherungen oder Konfliktkopien vorbei.
- Sicherheit: Kotlin setzt nur `project://<ID>/` aus einer Kennung der Engine zusammen (A-31); `Loc::parse` lehnt
  leere Kennung und `..` ab (`location.rs`, Test). Keine neuen Geheimnisse, Rechte oder Netzfreigaben in R4.
- Nebenläufigkeit: Desktop sperrt je Projekt alle Knöpfe außer `Open` während einer Aktion und bis ein Status einer
  später gestarteten Abfrage eintrifft (`projects_state.rs:88-117`, Test
  `project_sync_task_desktop_action_locks_until_fresh_status`); „Abgeben“ ist in `Submitting` gesperrt
  (`projects_state.rs:64-68`), daher keine zweite Abgabe neben einer Fortsetzung. Ein toter Aktionsfaden
  (`Disconnected`) gibt die Sperre frei (`projects_ui.rs:74-80`). Offen: R4-B-02.

## 7 Prüfung (e): Vertrag und Projektregeln

- Schichten: Keine R4-Datei unter `gui/` nennt `crate::cli` oder `crate::mobile`; keine unter `mobile/` nennt
  `crate::app` oder `crate::cli` (`git show` mit Suche über alle 26 geänderten Rust-Dateien von R4). Beide rufen nur
  Engine-Module (`crate::project`, `crate::daemon`, `crate::syncjobs`, `crate::connect`, `crate::bisync`).
- `core/` ohne Plattformcode: keine Treffer für `std::os::`, `windows_sys`, `winreg`, `cfg(windows)`,
  `cfg(target_os`, `cfg!(windows)`, `cfg(unix)` in `gui/src/app/core/*` und `mobile/src/mobile/core/*` des
  Kandidaten.
- `unwrap`/`expect`/`panic!`: in hinzugefügten Produktionszeilen keine; die Treffer liegen in Testmodulen
  (`projects_open.rs:135`, `:146` unter `#[cfg(test)]` ab `:122`; `location.rs` Testmodul ab `:368`).
- Dateigrößen (`wc -l`, Byte) der neuen bzw. geänderten Rust-Dateien von R4 am Kandidaten: neu
  `projects_open.rs` 152/6 302, `projects_state.rs` 495/17 933, `projects_state_tests.rs` 231/8 169,
  `projects_ui.rs` 494/19 404, `projects_ui_detail.rs` 398/17 045, `projects_ui_text.rs` 130/4 635,
  `sync_manual_project.rs` 87/3 116, `domains/project.rs` 274/10 309, `domains/project_tests.rs` 212/7 822,
  `sync_run_project.rs` 73/3 173; geändert `bisync_ui.rs` 296, `error_report.rs` 84, `frame_layout.rs` 159,
  `init.rs` 499, `menus_sync.rs` 172, `preview_core.rs` 264, `state.rs` 500 (R4-N-09), `sync_core.rs` 316,
  `gui/src/app/mod.rs` 475, `dialog_geometry_store.rs` 174, `sync_manual_run.rs` 481, `crumbs.rs` 137,
  `location.rs` 397, `domains/mod.rs` 362, `sync_attempt.rs` 395, `sync_merge_recovery.rs` 82, `sync_run.rs` 491,
  `pool.rs` 311. Alle unter 50 KiB; alle neuen unter 500 Zeilen.
- Register: Alle acht R4-Tests haben eine Zeile in `docs/tests/register.tsv` (Suite-Spalte `crates-task`):
  `project_sync_task_desktop_order_actions_follow_work_state`,
  `project_sync_task_desktop_settings_only_on_hub_outside_orders`,
  `project_sync_task_desktop_action_locks_until_fresh_status`,
  `project_sync_task_desktop_poll_keeps_selection_and_timing`,
  `project_sync_task_desktop_open_view_session_at_project_location`,
  `project_sync_task_bridge_list_and_status_round_trip`,
  `project_sync_task_bridge_start_runs_as_task_and_emits_projects`,
  `project_sync_task_android_loc_project_kind`.

## 8 Suite-Prüfung

- Zuordnung M1 bis M11: Die Suite ordnet über das Präfix `project_sync_task_` und die Modulfilter `project::`,
  `bisync::`, `syncjobs::`, `daemon::`, `share::`, `masks::`, `connect::`, `vfs::core::scheme`, `cli::`,
  `mobile::`, `app::` zu (`test-project-sync-task.py:46-48`, `speed.stage_unit` `test-speed-setup-task.py:663-712`).
  Jeder im Kandidaten neu hinzugefügte `#[test]` liegt in einem dieser Module (Diff `9856e813..308faf40`). Ein neuer
  Test ohne Präfix, der scheitert, fällt durch, weil `v0.5.220` ihn nicht hat (`stage_baseline` `:210-240`).
  M9 „`cargo check` beider Ziele“ → Job `gate` mit clippy auf `ubuntu-24.04` und `windows-2025`; M10
  „Kotlin-Kompilierung“ → Job `android`; M11 „Register vollständig“ → `stage_register` (Linux); M11 „Doku nennt
  alle Grenzen“ → nicht automatisiert, Prüfung in Tor 2. Lücken: die Fälle aus R4-B-01; eine ausdrückliche
  Zuordnung fehlt (R4-N-07).
- Kein voller Workspace-, Installer- oder Release-Build: `functional` baut `cargo test --locked --no-fail-fast
  --workspace --exclude smart_explorer_android --exclude smart_explorer --lib --no-run` im Entwicklungsprofil
  (`test-speed-setup-task.py:351-360`), so wie `AGENTS.md` den Testaufruf der Crates festlegt; `gate` führt clippy
  über Bibliothek und Tests der Crates und über Bibliothek, Programme und Tests des Wurzelpakets aus
  (`test-project-sync-task.py:52-56`), ohne Artefakte; `android` baut Debug-APKs und die `.so` im
  Entwicklungsprofil (`android/test-android-task.sh:441-462`); `stage_baseline` baut `v0.5.220` nur, wenn ein Test
  der betroffenen Module scheitert. Kein `--release`, kein Installer, kein Feed. Anmerkung: clippy deckt alle
  Ziele außer Benchmarks und Beispielen ab; das ist die Abnahme „`cargo check` beider Ziele“ aus M9.
- Zeitgrenzen: Jobs 240, 330 und 150 min, Schritte 220, 310 und 130 min (`.github/workflows/project-sync-task.yml`);
  alle ≥ 30 min. Der Workflow startet nur per `workflow_dispatch` mit gebundener Kandidaten-SHA, `concurrency`
  ohne Abbruch, `permissions: contents: read`, `persist-credentials: false`.
- Jeder `project_sync_task_*`-Test des Registers läuft: 97 Zeilen am Kandidaten, alle in `cli`, `engine`,
  `transfer`, `gui`, `mobile`; keiner trägt `#[ignore]` oder eine `cfg`-Sperre in den drei Zeilen vor der Funktion
  (`git grep -B3 "fn project_sync_task_"`); `stage_listing` verlangt jeden deklarierten Test in der Liste
  (`test-project-sync-task.py:197-207`), `stage_unit` verlangt jeden gelisteten, nicht ignorierten Test als `ok`
  (`test-speed-setup-task.py:693-701`). Auf Linux und Windows.

## 9 Offene Fragen und nicht Geprüftes

1. Das MCP-Werkzeug `skill_message` der Arbeitsweise war in dieser Umgebung nicht verfügbar; der Lader
   `adapter.mjs read` lief nicht, weil der Auftrag ihn ohne eigene Lauf-ID untersagt.
2. Der Arbeitsbaum enthielt während der Prüfung nicht committete Änderungen anderer Bereiche (Abschnitt 1); ob sie
   R4-B-02, R4-B-03 oder R4-N-12 berühren, ist nicht geprüft.
3. Ob der Lauf-Faden `project_tick` des eingebetteten Android-Dienstes eine Speicheranmeldung nimmt (Bereich
   außerhalb R4).
4. Ob Android ohne „Zugriff auf alle Dateien“ Dateien anderer Apps im Projektordner beim Auflisten auslässt (Annahme
   in R4-B-03).
5. Ob der Abgleich bei einem Prozessende mitten im Lauf nur Zwischendateien hinterlässt (Annahme in R4-B-07).
6. Ob die Dienstabfrage `rt_poll_secs` auf Android Projekt-Setups unabhängig vom Medienbeobachter auslöst
   (Annahme in R4-B-05).
7. Ob `keep_awake` einen in Tests beobachtbaren Zähler hat (für R4-B-01).
8. Ein zeilenweiser Abgleich aller Grenzen C1 bis C9 in `project-sync.md` gegen den Plan ist nicht Teil dieses
   Protokolls; geprüft sind C2-2, C7-1 bis C7-5 und A-19, A-20, A-29, A-30, A-31.
9. Am Rand von R4 beobachtet, ohne Befund in diesem Bereich: Ein Abbruch während der Paarläufe einer Abgabe
   (`requests.rs:39-41`) beendet den Auftrag mit `Idle` oder `Conflicts` (`submit.rs:126-137`), obwohl nicht alle
   Paare liefen. Zuständig ist der Engine-Bereich.
