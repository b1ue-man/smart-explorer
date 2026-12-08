# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 4

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 4, 872 Zeilen), `auftrag.md`, die Protokolle
`vier-augen-plan-review.md` (Runde 1, Zeilen 1–50 gelesen), `vier-augen-plan-review-2.md` (nicht erneut gelesen) und
`vier-augen-plan-review-3.md` (Runde 3, vollständig) in diesem Ordner, `docs/refs/project-sync-vorbilder-2026-12-08.md`
(Zeilen 225–280), `AGENTS.md`, `docs/oberflaechen/INDEX.md` (Zeilen 1–45), das Modul `native/crates/engine/src/project/`
(`mod.rs`, `core/types.rs:90-175`, `core/policy.rs:55-139`, `os/shared/store.rs:1-30`, Zeilenzahlen aller 14 Dateien)
und die vom Plan zitierten Bestandsstellen. Quellstand: `main` bei `9856e813` plus die ungespeicherten Änderungen laut
`git status` (`docs/refs/INDEX.md` und `native/crates/engine/src/lib.rs` geändert;
`docs/plaene/2026-12-08-project-sync/`, `docs/refs/project-sync-vorbilder-2026-12-08.md` und
`native/crates/engine/src/project/` neu). `plan.md:N` = Zeile N der Datei `plan.md`; Pfade im Code relativ zu
`native/crates/`. Der Prüfer hat nur diese Datei geschrieben, keinen Produktcode und keinen Plan geändert, nichts
gebaut, nichts kompiliert, nichts getestet, keinen Commit angelegt.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht; laut Auftrag wurde kein Lader der
„Arbeitsweise“ ausgeführt. Angewendete Standards: Konkretheit, Belegpflicht mit Datei:Zeile, Kennzeichnung von
Annahmen. Externe Dienste wurden nicht aufgerufen; die Aussagen, die der Plan als über Context7 am Codex-Quelltext
belegt kennzeichnet (U21 `plan.md:662`, U24 `plan.md:665`, `plan.md:406-410`, `plan.md:558-563`), sind **nicht**
nachgeprüft; bewertet ist nur, ob der Plan sie folgerichtig nutzt. Abweichungen vom Lesebereich, offen benannt:
(1) eine Suche nach `pub fn app_data_dir`/`pub fn sync_data_dir` lief über ganz `native/crates/` (Treffer
`core/src/support_dirs.rs:212`, `:222`; genutzt nur für die Behauptung `plan.md:235-236`); (2) eine Suche nach
`syncjobs::upsert`/`syncjobs::remove(` und eine nach `PairLock::acquire` liefen über ganz `cli/src/cli/`,
`gui/src/app/` und `mobile/src/mobile/os/shared/domains/` (genutzt nur für die Behauptungen „einziger Speicherweg“
`plan.md:229-232` und die Liste U11 `plan.md:652`; aus den Treffern wurden keine weiteren Dateien gelesen).
Nicht geprüft, weil außerhalb des Lesebereichs: der Weg des Android-Laufs bis `classify_run` (die Funktion steht
nicht in `mobile/src/mobile/os/shared/domains/sync_run.rs`; die aufrufende Datei ist nicht zitiert), die
Kotlin-Dateien aus M10, `engine/src/daemon/os/shared/remote_watch.rs`.

**Urteil: revisions**

Zählung: P0 = 0, P1 = 2 (B4-01, B4-02), P2 = 13 (B4-03 bis B4-13, N4-01, N4-02).

## 1. Stand der Befunde aus Runde 3

| Befund | Stand | Grund und Beleg |
|---|---|---|
| B3-01 `resolve both` ohne Inhalte | behoben | `plan.md:489-498`: Laden beider Fassungen in `resolve_both.rs` über `recorded_original_paths_for_key` und Lesen bis 16 MiB, Übergabe `OriginalContent { signature, bytes }`, Ablehnung darüber; M4-Fälle `plan.md:864`. Am Code geprüft: Grenze und Ablehnung wie `gui/src/app/os/shared/sync_merge_task.rs:9-22`, Übergabe wie `:152-170`; `KeepBoth` nimmt den Inhalt der behaltenen Seite (`transfer/src/bisync/os/shared/merge_recorded.rs:112-120`), `checked_original` verlangt Inhalt zu jeder Signatur (`merge_precheck.rs:23-28`). Folgebefund: B4-12 (unterbrochene Zusammenführung). |
| B3-02 unbestätigtes Einfrieren | teilweise | Behoben: Begründung ersetzt (`plan.md:336-343`), Schreibsperre bei `pending` (`plan.md:340-343`, `:380`), Antwort `pending` mit Ursache (`plan.md:355-360`), M4-Fälle (`plan.md:864`). Offen: die Runde-3-Forderung (2) „solange ein Paar … unbestätigt ist, … Schreiben … ablehnen“ gilt nur für `pending`; für „keine Antwort“ bleibt Schreiben erlaubt, mit einer am eigenen Plan falschen Begründung → B4-01 (P1). |
| B3-03 `frozen` außerhalb `classify_run` | behoben | `plan.md:324-333`, M4 nennt `job_state_classify.rs` (`plan.md:864`), Matrix `plan.md:761`. Am Code: `busy` → `Cancelled` (`transfer/src/syncjobs/os/shared/job_state_classify.rs:28-29`), der Desktop klassifiziert über `classify_run` (`gui/src/app/os/shared/sync_manual_run.rs:113-117`), der Dienst ebenso (`engine/src/daemon/os/shared/job.rs:228`). Android nicht geprüft (siehe Verfahren). Folgebefunde: B4-04, B4-05. |
| B3-04 Ort der Bearbeitungssperre | behoben | `plan.md:225-242`, Matrix `plan.md:767`. Am Code: `upsert` (`transfer/src/syncjobs/os/shared/persistence.rs:273-284`) und `remove` (`:289-304`) sind die zentralen Wege; `confirm_block` schreibt nur den Laufzustand (`job_state_store.rs:271-283`); `app_data_dir` liegt in `core` (`core/src/support_dirs.rs:212`) und ist aus `transfer` erreichbar wie `sync_data_dir` (`transfer/src/bisync/os/shared/pair_lock.rs:125`). Die Aufruferliste in `plan.md:229-232` ist unvollständig (N4-02), die Prüfung deckt die fehlenden Aufrufer trotzdem. |
| B3-05 Projektsperre, Einzeldatei-Wege | behoben | Wartezeit je Nehmer (`plan.md:422-428`), Begründung für Einzeldatei-Wege (`plan.md:432-439`), Matrix `plan.md:764`. Begründung am Code tragfähig: Lösen unter Paarsperre mit Zustandsprüfung (`transfer/src/bisync/os/shared/resolve.rs:111-127`), Zusammenführung prüft Originale (`merge_recorded.rs:81-86`, `merge_precheck.rs:23-40`), Wiederherstellung behält die ersetzte Datei als Version (`transfer/src/bisync/os/shared/versions.rs:204-215`). Folgebefund zur Paarsperre beim `submit`: B4-03. |
| B3-06 Takt, Pause, Laufkennzeichen | behoben | Zwei Fäden mit Steuerkennzeichen (`plan.md:610-622`, Bedingung gleich `engine/src/daemon/os/shared/run_loop.rs:147-153`), `run_project_job` mit Läufer und Projektsperre vor dem Kennzeichen (`plan.md:440-449`), Matrix `plan.md:762-763`. Folgebefunde: B4-03 (Vertrag), B4-11 (Auto-Update, Beenden). |
| B3-07 `INSTRUCTIONS` | behoben | `plan.md:569-574`, M6 `plan.md:866`. Am Code: `cli/src/cli/mcp/catalog.rs:14-16`, Tests `catalog_tests.rs:51`, `:321`. |
| B3-08 Signaturform, Folgenummern, `project.json` | behoben | `plan.md:117-135`, C8 `plan.md:602-604`. Bereichskennung passt zur Bauart von `engine/src/share/core/direct_transcript.rs:9` und `lan_privacy.rs:156`; Schlüssel `identity.rs:52`, `direct_relation.rs:114`, `crypto.rs:180-197`. Folgebefund: B4-08 (Rücksetzwert, fehlende Datei). |
| B3-09 Kennung der Marke | behoben | `plan.md:303-310`; Bildung wie `pair_lock.rs:94-106`, Identitätsmigration `backend_identity_migration.rs:91` → Zuordnung `orchestration.rs:207-216`. |
| B3-10 Sicherheitsstopps | behoben | `plan.md:466-474`, Matrix `plan.md:768`, M4-Fall. Folgebefund: Verbrauch der Bestätigung im Projektlauf nicht festgelegt (B4-03). |
| B3-11 Codex-Hash, verwaltete Installation | behoben | `plan.md:550-564`, M7 `plan.md:867`, Matrix `plan.md:779`; `hook_managed.rs:125-135`, `:139-164` am Code bestätigt. Beschreibung der Hashbildung widerspricht dem bestehenden Code: N4-01. |
| B3-12 Hook-Fehlerverhalten, `MultiEdit`, Beteiligung, Zuordnung, Codex-Ausgabe | behoben | `plan.md:395-402`, `:518-541`; `MultiEdit` wie `cli/src/cli/hook_policy.rs:121`; Codex-Ausgabe `{}` passt zur Referenz Z. 244-245. Folgebefund zur Beteiligung bei relativen se-Pfaden: B4-09. |
| B3-13 Dateigrößen | behoben | `plan.md:838-857`; Zeilenzahlen am Code bestätigt (`job.rs` 499, `run_loop.rs` 484, `sync_run.rs` 499, `sync_manual_run.rs` 484, `location.rs` 469, `state.rs` 499, `init.rs` 498, `cli/src/cli/mod.rs` 549, `frame_keyboard.rs` 480). `engine/src/daemon/os/shared/job_supervisor.rs` (498) fehlt in der Liste; betroffen nur, wenn B4-04/B4-11 dort ändern. |
| B3-14 drei und mehr Geräte | behoben | `plan.md:161-166`, M3-Fall `plan.md:863`. |
| B3-15 Maskensperre und gesyncte Host-Einstellungen | behoben (Entscheidung) | `plan.md:258-264`, Matrix `plan.md:771`; Liste gleich `engine/src/masks/os/shared/guarded.rs:31-38`. Wie die Liste in den Walk von `transfer` gelangt, ist offen → B4-06. |
| B3-16 verwaiste Setups und Marken | behoben, Folgebefund P1 | `plan.md:243-247`, `:625`. Das neue automatische Entfernen „Marken ohne Grund“ ist gegen `start` nicht abgesichert → B4-02 (P1). |
| B3-17 Abgabe eines Mitglieds, Sonderfälle | behoben | `Submitted` (`plan.md:454-461`), Sonderfälle (`plan.md:462-465`), Konflikte aus Hintergrundläufen (`plan.md:478-482`), M4-Fälle. Folgebefund `resolve` während des Auftrags des Hauptgeräts: B4-10. |
| N3-01 Datei von `Outcome` | behoben | M4 nennt `transfer/src/bisync/os/shared/orchestration.rs` (`plan.md:864`); `Outcome` steht dort `:16-40`. |
| N3-02 Reichweite der Marke | behoben | `plan.md:311-313`, `:367-372`, Matrix `plan.md:760`, `:770`. |

## 2. Neue Befunde

### P1

**B4-01 (P1) – „Keine Antwort → Schreiben erlaubt“: Begründung am eigenen Plan falsch, Zustandsprüfung nur im Dienst.**
Planabschnitt: C4 „Mitglied X startet“ (`plan.md:349-366`), C5 „Lauf mit Konfliktliste und Läuferkennung“
(`plan.md:440-449`), M4 (`plan.md:864`).
Beleg: `plan.md:361-365` begründet das erlaubte Schreiben ohne Antwort mit „läuft entweder sein Hintergrunddienst
nicht (dann läuft kein Abgleich, das Hauptgerät ist der einzige Läufer) oder die Verbindung fehlt“. Auf dem
Hauptgerät laufen Projekt-Setups aber auch ohne Dienst: Desktop „Jetzt“ startet den Lauf in einem eigenen Faden des
GUI-Prozesses (`gui/src/app/os/shared/sync_manual_run.rs:36-38`) und prüft weder Pause noch Dienst
(`:17-28`, `:180-215`); der Plan selbst führt `submit`/`resolve` des Hauptgeräts im MCP- oder CLI-Prozess aus
(`Runner::Cli`, `plan.md:443-449`, „läuft auch bei pausiertem Hintergrunddienst“) und Android `sync.run`
(`Runner::Android`). Außerdem liest nur der Lauf im Hintergrunddienst den Mitgliedszustand vor dem Lauf
(„(b) vor jedem Lauf eines Projekt-Setups im Hintergrunddienst“, `plan.md:352-354`); die Schrittfolge von
`run_project_job` (`plan.md:441-443`) enthält diese Prüfung nicht. Folge bei stehendem Dienst des Hauptgeräts:
(1) ein Desktop- oder `submit`-Lauf, der vor dem `start` von X begann, schreibt weiter in die Arbeitsordner von X,
während X „Schreiben bleibt erlaubt“ meldet – genau der in B3-02 beschriebene Fall „gelesen, vom Lauf ersetzt, aus dem
alten Stand zurückgeschrieben“ mit stillem Überschreiben der Fassung der Gegenseite; (2) ohne Takt setzt niemand die
Marke `member-X`, und ein Desktop- oder `submit`-Lauf, der **nach** dem `start` von X beginnt, ist nicht eingefroren,
wenn er den Zustand von X nicht selbst liest. Der in `plan.md:364-365` dokumentierte Restfall deckt nur fehlende
Erreichbarkeit in eine Richtung ab.
Verlangte Änderung: (a) Die Zustandsprüfung „Mitgliedszustand lesen, eingefroren → Marke setzen“ wird Schritt von
`run_project_job` für **jeden** Läufer (Daemon, Desktop, Android, Cli) vor dem Laufkennzeichen bzw. vor
`bisync::run`, und wer dabei eine Marke setzt, schreibt die Antwort `pending`/`confirmed` wie der Takt; (b) die
Begründung in `plan.md:362-365` ersetzen und für „keine Antwort“ eine tragfähige Regel festlegen, z. B.: liest X die
Freigabe des Hauptgeräts (Verbindung besteht) und kommt dennoch keine Antwort, gilt dieselbe Schreibsperre wie bei
`pending`; „Schreiben erlaubt“ nur, wenn X die Freigabe des Hauptgeräts nicht erreicht (dokumentierter Restfall) –
oder eine gleichwertige Regel mit Begründung, die Läufe außerhalb des Dienstes berücksichtigt; (c) M4-Fälle:
Hauptgerät ohne laufenden Dienst, Desktop-Lauf eines Projekt-Setups bei eingefrorenem Mitglied → `Outcome.frozen`;
`start` auf X während eines Desktop-Laufs auf dem Hauptgerät ohne Dienst → Schreiben in den Arbeitsordner nicht
erlaubt (bzw. die gewählte Regel).

**B4-02 (P1) – Takt entfernt „Marken ohne Grund“ ohne Reihenfolge und Sperre gegenüber `start`/`submit`.**
Planabschnitt: C3 „Aufräumen“ (`plan.md:243-247`), C4 „Hauptgerät startet“ (`plan.md:344-348`), C4 „Mitglied X
startet“ (b) (`plan.md:352-354`), C9 (`plan.md:623-629`).
Beleg: Der Takt „gleicht Marken alle 60 s mit den Arbeitszuständen ab und entfernt Marken ohne Grund“
(`plan.md:246-247`, `:625`); `cleanup` entfernt Marken, deren Projekt „keinen aktiven Auftrag bzw. kein
eingefrorenes Mitglied mehr hat“ (`plan.md:243-246`). Die Marke `hub` setzt `start` des Hauptgeräts im MCP- oder
CLI-Prozess und wartet danach bis zu 120 s (`plan.md:344-348`); wann `WorkState::Active` gespeichert wird, legt der
Plan nicht fest. Marken setzt außerdem der Lauf-Faden des Dienstes vor einem Lauf (`plan.md:352-354`) neben dem
Takt-Faden. Weder Speicherreihenfolge noch eine gemeinsame Sperre zwischen „Zustand lesen“ und „Marke entfernen“ ist
festgelegt (die Sperre des `ProjectStore`, `engine/src/project/os/shared/store.rs:1-7`, `:19`, `:25`, schützt nur
die Projektdateien). Folge: Liest der Takt den Zustand `Idle`, bevor `start` `Active` speichert, oder liegt das
Speichern hinter der 120-s-Wartezeit, entfernt er die frisch gesetzte Marke `hub`; `start` hat „bestätigt“ gemeldet,
spätere Läufe (Echtzeit-Auslöser) schreiben in die Arbeitsordner des Hauptgeräts, während dessen Agent arbeitet –
ohne `pending` und ohne Meldung, mit demselben stillen Überschreiben wie in B3-02. Umgekehrt kann der Takt beim
`submit` des Hauptgeräts eine eben entfernte Marke aus einem noch gespeicherten `Active` wieder setzen, sodass die
Läufe des `submit` als eingefroren enden.
Verlangte Änderung: festlegen (a) `start` speichert `Active` unter der Sperre des `ProjectStore`, **bevor** es Marken
setzt; `submit` entfernt die Marke `hub` erst, nachdem es den Zustand geändert hat, und der Takt setzt Marken nur aus
dem unter Sperre gelesenen Zustand; (b) Entfernen einer Marke durch Takt oder `cleanup` nur nach erneutem Lesen des
Zustands unter derselben Sperre, die `start` beim Setzen hält (oder: Marken, deren `seit` jünger als eine feste Frist
ist, entfernt der Takt nie); (c) für `member-*`-Marken gilt der zuletzt gültig gelesene Mitgliedszustand (siehe
B4-08), und der Lauf-Faden setzt Marken unter derselben Sperre; (d) M4-Fälle: Takt-Abgleich gleichzeitig mit `start`
des Hauptgeräts → Marke bleibt; `submit` des Hauptgeräts gleichzeitig mit dem Takt → keine eingefrorenen eigenen
Paare im Bericht.

### P2

**B4-03 (P2) – Vertrag von `run_project_job` unvollständig.**
Planabschnitt: C5 (`plan.md:440-449`), C5 „Lösen“ (`plan.md:499-511`), D (`plan.md:829-830`).
Beleg: Die Signatur `run_project_job(job, runner, cancel)` hat keinen Auslöser, keinen Fortschrittszähler und keinen
Startzeitpunkt. Der Dienst braucht sie: Laufkennzeichen mit `cause`/`started`/`alive` (`engine/src/daemon/os/shared/
job.rs:31-49`; Fortschritt aus dem Supervisor `job_supervisor.rs:138-140`, `:363-367`), Prüftiefe bei
`Verify`/`Startup`/`CatchUp` (`job.rs:256-261`), Verbrauch einer bestätigten Sperre (`job.rs:262-282`; ohne ihn hält
der nächste Lauf nach `confirm_block` erneut an – Widerspruch zum M4-Fall „nach `confirm_block` übertragen“,
`plan.md:864`), Wachhalten (`job.rs:29`), Beobachter eigener Schreibvorgänge (`job.rs:205-216`). Die Paarsperre wird
mit `lock_wait` 0 genommen (`RunSettings::for_job`, `job.rs:255`; `orchestration.rs:194-201` → `busy`); hält der
Takt (`try_acquire_ignoring_freeze`), eine Vorschau (`transfer/src/bisync/os/shared/preview.rs:70`) oder ein
Konfliktfenster die Paarsperre, endet der Lauf eines `submit` sofort als „besetzt“; die Rückgabe dafür ist nur für die
Projektsperre festgelegt (`plan.md:427-428`). Ob die Projektsperre bei `resolve` über „frischer Lauf → Lösung“
(`plan.md:500-508`) gehalten wird, ist offen.
Verlangte Änderung: Signatur mit `cause`, `started`, Fortschritt; Schrittfolge mit Verbrauch bestätigter Sperren wie
`run_settings`, Wachhalten, Beobachter; Wartezeit auf die Paarsperre für `submit`/`resolve`/Lauf-Faden als Zahl und
Rückgabe „besetzt – erneut abgeben“ je Paar; Projektsperre über den ganzen `resolve`-Ablauf; M4-Fall: `submit`,
während der Takt die Paarsperre kurz hält → Lauf nach Warten ausgeführt.

**B4-04 (P2) – Eingefrorene Paare werden jeden Takt erneut versucht.**
Planabschnitt: C4 (`plan.md:326-329`), Matrix (`plan.md:761`).
Beleg: `frozen` → `Cancelled`, „Auslöser bleibt“ (`plan.md:327`); `Cancelled` ändert am Auslöser nichts
(`transfer/src/syncjobs/os/shared/job_state_policy.rs:58`); der Echtzeit-Auslöser bleibt „bereit“, solange
`pending_trigger` gesetzt ist (`engine/src/daemon/os/shared/realtime.rs:98-114`), und die äußere Schleife reiht ihn
jeden Durchgang ein (`run_loop.rs:178-205`; Standardtakt 15 s, `engine/src/daemon/os/shared/state.rs:7`; Bremse
nur 2 s, `job_supervisor.rs:14`). Während eines Auftrags ändert der Agent ständig Dateien, also besteht der Auslöser
dauernd. Jeder Versuch schreibt den Laufzustand zweimal (`job.rs:31-49`, `:73`), eine Job-Protokollzeile
(`job.rs:66-70`), eine Dienst-Protokollzeile (`job.rs:229-239`), öffnet den Share-Ort (`job.rs:168`) und liest laut
Plan den Mitgliedszustand über Share (bis 3 s, `plan.md:352-354`): rund 240 Versuche je Stunde und Setup.
Verlangte Änderung: Einreihen eines Projekt-Setups unterbleibt, solange für seine Kennung eine Marke liegt (lokale
Prüfung, Auslöser bleibt), oder eine Bremse für eingefrorene Ergebnisse (z. B. 60 s wie Marken-Abgleich); kein
Protokolleintrag je eingefrorenem Versuch; Datei nennen (`job_supervisor.rs` hat 498 Zeilen, Größenregel);
Matrixzeile; Suite-Fall „eingefrorenes Paar mit Änderungsauslöser: höchstens ein Versuch je Frist“.

**B4-05 (P2) – Lesende Nehmer der Paarsperre werden mit eingefroren.**
Planabschnitt: C4 (`plan.md:334-335`), Matrix (`plan.md:765`).
Beleg: Die Markenprüfung sitzt in `PairLock::acquire` (`plan.md:314-318`). Diese Funktion nehmen auch rein lesende
Wege: Vorschau (`preview.rs:70`, `:279`), Orte der Originale (`recorded_paths.rs:25`), offene Zusammenführungen
(`merge_resume.rs:17`) und die Liste offener Zusammenführungen nach jedem Desktop-Lauf
(`gui/src/app/os/shared/sync_manual_run.rs:61-109`, Sperre `:68`). Wird die Marke während eines Desktop-Laufs gesetzt
(Fall `pending`), scheitert diese Liste, der Lauf erhält einen Fehler (`:103-107`), und `classify_run` ordnet ihn als
`Failed(Run)` ein (`job_state_classify.rs:59-63`), mit Fehlerzählung und Rückstellung
(`job_state_policy.rs` Zweig `Failed`). Die Vorschau eines eingefrorenen Paars wird abgelehnt; die Matrix nennt nur
Konfliktfenster, Zusammenführung und Versionswiederherstellung.
Verlangte Änderung: festlegen, welche Nehmer Marken prüfen (Vorschlag: nur schreibende – Lauf, Lösen, Anwenden einer
Zusammenführung, Wiederherstellung) und eine Variante ohne Markenprüfung für die lesenden; sonst Matrixzeilen
„Vorschau und Liste offener Zusammenführungen während des Einfrierens“ mit dem gewollten Verhalten; Suite-Fall
„Marke während eines Desktop-Laufs gesetzt → Lauf nicht als Fehler gezählt“.

**B4-06 (P2) – Fest ausgeschlossene Host-Einstellungen und `keep`: Weg in `transfer` und in den Echtzeit-Filter offen.**
Planabschnitt: C3 (`plan.md:258-264`, `:273-282`), M1/M5 (`plan.md:861`, `:865`), U15 (`plan.md:656`).
Beleg: `HOST_SETTING_TAILS` ist eine private Konstante in `engine` (`engine/src/masks/os/shared/guarded.rs:31`); der
Walk-Filter mit `KeepRules` liegt in `transfer` (`transfer/src/bisync/core/keep.rs`, M5), das `engine` nicht nennen
darf (`AGENTS.md` „native Rust architecture“, Crate-Schichten). Die Job-Datei trägt laut Plan nur `project=` und
`keep=` (`plan.md:220`); wie „fest, vor allen Regeln, gegen jedes `!`“ dort dargestellt und ausgewertet wird, ist
nicht festgelegt. Der Fall mit `!.claude/settings.json` steht nur in M1 (Regeln in `engine`), der M5-Fall prüft ohne
`!`. Zusätzlich kompiliert der Echtzeit-Beobachter des Dienstes die Ausschlüsse des Jobs selbst
(`engine/src/daemon/os/shared/job_triggers.rs:17-38`, nur `job.ignore`), ohne `keep`: Änderungen an
wieder eingeschlossenen Pfaden (`!node_modules/pkg`, eingebauter Wiedereinschluss `**/src/**/bin`, also
`src/bin/*.rs`) lösen auf der lokalen Seite keinen Lauf aus; sie werden erst mit einer anderen Änderung oder der
Prüfrunde (`verify_interval_secs` 3 600 s, `transfer/src/syncjobs/core/types.rs:210`) übertragen. Diese siebte
Kompilierstelle fehlt in U15 und M5.
Verlangte Änderung: Darstellung der festen Ausschlüsse in der Job-Datei (eigenes Feld oder markierte Einträge),
ausgewertet in `KeepRules` vor `keep`; `job_triggers.rs` wendet dieselbe Auswertung an (Datei in M5); M5-Fälle:
`.claude/settings.json` mit `!.claude/settings.json` wird nicht übertragen; Änderung nur an `src/bin/x.rs` löst einen
Echtzeitlauf aus.

**B4-07 (P2) – Bestätigung ohne laufenden Dienst: Schreibsperre ohne Ende.**
Planabschnitt: C4 (`plan.md:344-348`, `:355-360`), C9 (`plan.md:623-632`).
Beleg: Unbestätigte Paare bestätigt nur der Takt (`plan.md:347-348`), und X übernimmt spätere Antworten „im eigenen
Takt“ (`plan.md:360`). Läuft auf dem Hauptgerät bzw. auf X kein Dienst (`plan.md:633-636` meldet das nur), bleibt die
Schreibsperre der betroffenen Arbeitsordner bestehen, auch nachdem der haltende Lauf längst endete; der Hinweis
„`project status` abwarten“ (`plan.md:342-343`) führt ins Leere, weil `status` nicht als bestätigend festgelegt ist.
Verlangte Änderung: `status` und `write_check` prüfen bei `pending` selbst (Hauptgerät:
`try_acquire_ignoring_freeze`; X: Antwort des Hauptgeräts lesen) und aktualisieren den Zustand; Suite-Fall ohne Dienst.

**B4-08 (P2) – Signierte Zustandsdateien: mehrere Schreiber, fehlende Datei, Rücksetzwert.**
Planabschnitt: C1 (`plan.md:117-135`), C4 (`plan.md:355-357`), C5 (`plan.md:457-459`, `:478-481`).
Beleg: `.se-project/state/hub/<X>.json` trägt Antworten `pending`/`confirmed` (Takt-Faden des Dienstes), Ergebnisse
(Lauf-Faden) und Konfliktlisten nach jedem Lauf (`run_project_job` in Dienst-, Desktop-, Android-, MCP- oder
CLI-Prozess, `plan.md:478-481`). Eine Sperre für Lesen-Ändern-Schreiben dieser einen Datei ist nicht festgelegt;
ein Schreiber kann die Antwort des anderen überschreiben (verlorene Antwort → „keine Antwort“, siehe B4-01;
verlorene Konfliktliste → X setzt `Conflicts` nicht). Was das Hauptgerät tut, wenn `state/<X>.json` fehlt oder
ungültig ist (ein weiterer Schreiber der Freigabe, `plan.md:589-596`, löscht sie), ist nicht festgelegt; gilt das als
„nicht eingefroren“, entfernt der Takt die Marke. „`add_member` … setzt sie … zurück“ (`plan.md:133`) nennt keinen
Wert; bei 0 werden alte, gültig signierte Dateien aus einer früheren Mitgliedschaft wieder angenommen.
Verlangte Änderung: Schreiben der Datei nur unter einer Sperre (z. B. Sperre des `ProjectStore`) mit Zusammenführen
der Felder, oder getrennte Dateien je Art; fehlende oder ungültige Datei → letzter gültiger Zustand bleibt; Rücksetzen
auf die Folgenummer der bei `add_member` geprüften `member.json`; Suite-Fälle.

**B4-09 (P2) – Beteiligung über relative se-Pfade erfasst fremde Sitzungen.**
Planabschnitt: C6 „Beteiligte Sitzungen“ (c) (`plan.md:528-531`), Stop-Text (`plan.md:535-538`).
Beleg: Ein se-Schreibaufruf mit relativem Pfad zählt in **jeder** Sitzung als Beteiligung, sobald auf dem Gerät genau
ein Projekt einen aktiven Auftrag hat, auch wenn das Ziel außerhalb des Projekts liegt. Die so erfasste fremde Sitzung
erhält beim Stop „diese Sitzung arbeitet daran – erst `project submit`“ und gibt den halbfertigen Auftrag des anderen
Agenten ab (der Fall, den B-08 für Subagenten ausschloss). Für Claude Code gibt es eine genaue Zuordnung: Claude Code
sendet die Aufruf-ID in `_meta["claudecode/toolUseId"]` und übergibt sie dem Hook als `tool_use_id`
(`cli/src/cli/mcp/call_mark.rs:8-15`, Auswertung `cli/src/cli/hook.rs:110-112`).
Verlangte Änderung: Für Claude Code vermerkt der MCP-Server das aufgelöste Ziel je Aufruf-ID, und der Hook
(`PostToolUse` des se-Werkzeugs) erfasst die Beteiligung daraus; für Codex bleibt die Regel als dokumentierte Grenze
mit genannter Folge, und der Stop-Text für so erfasste Sitzungen fordert nicht zu `submit` auf; Suite-Fall.

**B4-10 (P2) – `resolve` eines Mitglieds während eines Auftrags des Hauptgeräts.**
Planabschnitt: C5 „Sonderfälle“ (`plan.md:462-465`), „Lösen“ (`plan.md:499-501`), C6 (`plan.md:535-539`).
Beleg: Die Sonderfälle regeln nur die Abgabe. Eine Lösungsanfrage von X führt einen frischen Lauf aus, der bei Marke
`hub` eingefroren endet; X bleibt `Conflicts`, die beteiligte Sitzung wird beim Stop bis zu 8-mal festgehalten
(`plan.md:545-547`), ohne lösen zu können.
Verlangte Änderung: Antwort „Hauptgerät arbeitet – Lösung läuft, sobald es abgibt“, Zustand auf X ohne Stop-Blockade
bis zum Ergebnis (wie `Submitted`), Suite-Fall.

**B4-11 (P2) – Läufe des Lauf-Fadens für Auto-Update und Beenden unsichtbar.**
Planabschnitt: C9 (`plan.md:610-622`), Matrix (`plan.md:777`).
Beleg: Das Auto-Update installiert nur bei leerlaufendem Dienst und prüft dafür `supervisor.active_ids()`
(`engine/src/daemon/os/shared/auto_update.rs:36-43`, Vertrag E3 im Test `:50-53`). Läufe des Lauf-Fadens laufen
außerhalb des `JobSupervisor`; ein Update kann den Dienst mitten in einer Abgabe neu starten. Wo beim Beenden beide
Fäden verbunden werden, nennt der Plan nicht (Beenden über `run_loop_stop.rs`, eingebunden `run_loop.rs:23-24`,
Aufrufe `:131`, `:157`).
Verlangte Änderung: `Activity` zählt laufende Projektläufe; Dateien `auto_update.rs` und `run_loop_stop.rs` in M4;
Matrixzeile „Auto-Update nur ohne laufende Läufe“; Suite-Fall.

**B4-12 (P2) – Unterbrochenes `resolve both`.**
Planabschnitt: C5 „Lösen“ `both` (`plan.md:489-498`).
Beleg: `merge_recorded_for_key` speichert einen Wiederanlauf; ein späterer Aufruf mit anderen Eingaben scheitert mit
„an unfinished merge has different input“ (`merge_recorded.rs:128-153`); `resolve_recorded` lehnt Pfade mit
unbeendeter Zusammenführung ab (`resolve.rs:118-127`); der Desktop behandelt den Fall eigens
(`sync_merge_task.rs:74-76`). `resolve_both.rs` sieht das nicht vor.
Verlangte Änderung: bei vorhandenem Wiederanlauf dieselbe Entscheidung mit den gespeicherten Eingaben wiederholen oder
mit Meldung ablehnen; Suite-Fall „abgebrochenes `both`, erneuter Aufruf“.

**B4-13 (P2) – Verschachtelte Arbeitsordner.**
Planabschnitt: C3 (`plan.md:219-224`, `:248-249`).
Beleg: `.` ist als Arbeitsordner erlaubt, eine Verschachtelungsregel fehlt; der Bestand wählt bei mehreren
passenden Ordnern den tiefsten (`engine/src/project/core/policy.rs:79-86`). `.` und `src` ergeben je Mitglied zwei
verwaltete Setups über dieselben Dateien mit zwei Basen, doppelten Versionen und doppelten Konflikteinträgen.
Verlangte Änderung: Verschachtelung ablehnen (oder nur den äußeren Ordner als Setup führen) mit Meldung; Test.

**N4-01 (P2) – Beschreibung der Codex-Hashbildung widerspricht dem bestehenden Code.**
`plan.md:558-561` beschreibt „serialisiert `{event_name: <label>, group}` als TOML“; der bestehende, für
`PreToolUse` genutzte `codex_trust_hash` hasht JSON mit sortierten Schlüsseln (`cli/src/cli/hook_install.rs:217-255`).
Änderung: die gehashte Bytefolge im Plan so festlegen, dass sie mit dem bestehenden Code übereinstimmt (nur
`event_name` und das optionale `matcher` werden Parameter); M7-Fall „Hash der bestehenden `PreToolUse`-Gruppe
unverändert“.

**N4-02 (P2) – Pfad- und Listenangaben.**
(1) U9 (`plan.md:650`) nennt `flow_registry.rs` nach `transfer/src/transfer/os/shared/engine/bottleneck.rs`; in
diesem Ordner gibt es keine Datei `flow_registry.rs` (geprüft mit `wc`; den tatsächlichen Ort hat der Prüfer nicht
gesucht). (2) „einziger Speicherweg“ (`plan.md:229-232`): weitere Aufrufer von `upsert` sind
`gui/src/app/core/job_editor_ui.rs:97`, `gui/src/app/core/vault_sync_editor_ui.rs:83`, `cli/src/cli/vault/sync.rs:228`,
`mobile/src/mobile/os/shared/domains/vault_keys.rs:362`. (3) U6 nennt `attempt` bei `job.rs:93`; die Funktion beginnt
bei `job.rs:96`. Änderung: Angaben korrigieren.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt | Ordner auf mehreren Geräten, Direktkontakte, Zustimmung, signierte Projektdateien; ohne Arbeitsordner kein Abgleich. Folgebefund B4-08. |
| T2 | C2 | erfüllt | Vereinigung, „gleich einmal“, transparente Sicht je Befehl, Sicht auf weitere Mitglieder über eigene Direktkontakte (`plan.md:161-166`), Maskenschutz. |
| T3 | C3 | erfüllt mit Befund | Eingebaute Ausschlüsse, `!`-Wiedereinschluss, `src`-Ausnahme, feste Host-Einstellungen. Darstellung in `transfer` und Echtzeit-Filter offen (B4-06), Verschachtelung (B4-13). |
| T4 | C4 | teilweise | Ziel und Grund Pflicht; bestätigtes Einfrieren und `pending` korrekt begründet. „Keine Antwort“ falsch begründet (B4-01, P1); Entfernen von Marken ohne Reihenfolge (B4-02, P1); Bestätigung ohne Dienst (B4-07). |
| T5 | C2, C9 | erfüllt | Feste Lebensdauer, Aufräumen durch Takt ohne Leser, Grenze dokumentiert. |
| T6 | C4 | erfüllt mit Befund | MCP-Schreibstellen, Host-Werkzeuge inkl. `MultiEdit`, Fehlerverhalten; Grenzen (Shell, `se`-Werkzeug) dokumentiert. Sperrdauer bei `pending` ohne Dienst: B4-07. |
| T7 | C5, C4 | erfüllt mit Befund | `submit` mit Konfliktrückgabe, `this`/`other`/`both` umsetzbar, Sicherheitsstopps, Hinweis ohne Auftrag. Lösen während Auftrag des Hauptgeräts (B4-10), unterbrochenes `both` (B4-12), Vertragslücken `run_project_job` (B4-03). |
| T8 | C6 | erfüllt mit Befund | Stop-Hook mit beteiligten Sitzungen, Zähler, `wait`, `Submitted` frei, Codex-Ausgabe. Erfassung fremder Sitzungen über relative se-Pfade (B4-09). |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, kein Checkout, kein Ghost-Dateisystem. |
| T10 | C7 | erfüllt | Alle Oberflächen mit begründeten Ausnahmen (`plan.md:582-583`); Serveranweisungen unverändert begründet. |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync-Walk, Host-Walk, Paarsperre, Laufklassifikation, Pause und Laufzustand,
Laufkennzeichen, Einzeldatei-Wege, Konfliktfenster/Zusammenführung/Versionswiederherstellung, Sync-Setup-Datei,
Bearbeiten und Entfernen verwalteter Setups, Sicherheitsstopps, Sync-Läufe, überschneidende Nutzer-Setups,
Maskensperre und Host-Einstellungen, Ortsauflösung, CLI/MCP-Auflösung, MCP-Maskenschutz, VFS-Scheme,
Mount/Ordnerwähler, Daemon-Hauptschleife, MCP-Schreibwerkzeuge, verwaltete Hook-Installation,
MCP-Serveranweisungen, Hooks, Share-Freigaben, Projektdateien, Dateien der Nutzer, ausgeschlossene Inhalte,
Lesecache, Android, ältere se-Fassung, Plattformen.

Fehlende Zeilen für berührtes Bestandsverhalten:
- Auto-Update nur bei leerlaufendem Dienst (`auto_update.rs:36-43`) und Beenden des Dienstes (`run_loop_stop.rs`)
  gegenüber Läufen außerhalb des `JobSupervisor` (B4-11).
- Lesende Nehmer der Paarsperre (Vorschau `preview.rs:70`, `:279`; `recorded_paths.rs:25`; `merge_resume.rs:17`;
  Liste offener Zusammenführungen nach dem Desktop-Lauf `sync_manual_run.rs:61-109`) während des Einfrierens (B4-05).
- Echtzeit-Beobachter-Filter (`job_triggers.rs:17-38`) gegenüber `keep` und festen Ausschlüssen (B4-06).
- Wiederholung von Läufen mit bestehendem Auslöser, Job- und Dienstprotokoll, Laufzustandsdatei bei eingefrorenen
  Paaren (B4-04).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

Prüfung der in Runde 4 neuen oder geänderten Mechanismen:
- **Antworten `pending`/`confirmed`, Schreibsperre bei `pending` (C4):** korrekt für einen laufenden Halter: Marke vor
  `try_acquire_ignoring_freeze`, jeder spätere Lauf sieht die Marke (`pair_lock.rs:32-49`, Prüfung nach `try_lock`
  laut `plan.md:314-318`), ein früherer Lauf hält die Sperre bis zum Ende (`orchestration.rs:194`, `:173`). Offen:
  Ende der Sperre ohne Dienst (B4-07), verlorene Antworten durch mehrere Schreiber (B4-08).
- **„Keine Antwort → Schreiben erlaubt“ (C4):** Begründung falsch (B4-01, P1).
- **`try_acquire_ignoring_freeze` im Takt:** ohne Warten, Marke zuerst – korrekt; das kurze Halten kann einen
  gleichzeitigen Lauf mit `lock_wait` 0 als „besetzt“ beenden (B4-03).
- **`frozen` → `AttemptOutcome::Cancelled`:** passt zur bestehenden Einordnung von `busy`
  (`job_state_classify.rs:28-29`) und zu `apply_attempt` (`job_state_policy.rs:36-58`: keine Zählung, Auslöser
  bleibt); Desktop und Dienst klassifizieren über `classify_run` (`sync_manual_run.rs:113-117`, `job.rs:228`).
  Folgen: Wiederholung je Takt (B4-04), Fehlzählung über lesende Sperrnehmer (B4-05).
- **Projektsperre vor dem Laufkennzeichen, `run_project_job` mit Läufer (C5):** schließt doppelte Läufe desselben Jobs
  und das Überschreiben fremder Kennzeichen aus, sofern jeder Weg die Projektsperre vor dem Kennzeichen nimmt
  (Dienst: Kennzeichen in `job.rs:31-49`, Desktop: `sync_manual_run.rs:193-215`). Vertragslücken: B4-03.
- **Einzeldatei-Wege ohne Projektsperre (C5):** Begründung trägt (siehe B3-05 in Abschnitt 1).
- **`resolve both` mit Laden bis 16 MiB:** korrekt festgelegt, Speicherbedarf höchstens zweimal 16 MiB; Lücke
  unterbrochene Zusammenführung (B4-12).
- **Prüfung verwalteter Setups in `upsert`/`remove` mit Dateiexistenzprüfung (C3):** zentral, deckt alle Aufrufer
  (Abschnitt 1, N4-02), keine Schichtverletzung (`app_data_dir` in `core`).
- **Signaturform mit Kennung, Dateiart, Empfänger; Folgenummernregel (C1):** schließt Vertauschen von Dateiarten und
  Wiederholung aus; Uhr-Grenze dokumentiert. Offen: Rücksetzwert, fehlende Datei, mehrere Schreiber (B4-08).
- **Fest ausgeschlossene Host-Einstellungen (C3):** Liste stimmt mit `guarded.rs:31-38` überein; Weg in `transfer` und
  Echtzeit-Filter offen (B4-06).
- **Zwei Fäden mit Steuerkennzeichen (C9):** Bedingung gleich `run_loop.rs:147-153`; Hauptschleife entkoppelt. Offen:
  Auto-Update und Beenden (B4-11), Marken-Abgleich gegen `start` (B4-02).
- **Zustand `Submitted` (C5):** Stop frei, Ergebnis über Takt; Lösen während Auftrag des Hauptgeräts offen (B4-10).
- **Beteiligung über se-Schreibwerkzeuge (C6 (c)):** erfasst bei relativen Pfaden fremde Sitzungen (B4-09).
- **Codex-Hash/-Schlüssel (C6, U24):** Schlüsselform passt zu `codex_state_key` (`hook_install.rs:257-261`); die
  Beschreibung der Hashbytes widerspricht dem bestehenden Code (N4-01).
- **Dateigrößen-Vorgehen (D):** Zeilenzahlen stimmen; `job_supervisor.rs` (498) fehlt, falls B4-04/B4-11 dort ändern.

Datenverlust: stilles Überschreiben bei „keine Antwort“ und Läufen außerhalb des Dienstes (B4-01, P1); stilles
Überschreiben nach Entfernen einer frischen Marke `hub` (B4-02, P1). Sicherheit: Wiederannahme alter signierter
Dateien nach Rücksetzen auf 0 und Löschen der Zustandsdatei durch weitere Schreiber (B4-08). Nebenläufigkeit:
B4-02, B4-03, B4-08, B4-11.

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- Genaue Dateien: M1, M2, M3, M6, M7, M8, M9, M10, M11, M12 benannt. Fehlend: M4
  `engine/src/daemon/os/shared/auto_update.rs`, `run_loop_stop.rs` (B4-11), Ort der Einreihungsbremse
  (`job_supervisor.rs`, `run_loop.rs`, `due.rs` oder `realtime.rs`, B4-04), lesende Sperrnehmer
  (`preview.rs`, `recorded_paths.rs`, `merge_resume.rs`, falls B4-05 so entschieden); M5
  `engine/src/daemon/os/shared/job_triggers.rs` (B4-06); U9-Pfad `flow_registry.rs` (N4-02). Kotlin-Dateien aus M10
  nicht geprüft (außerhalb des Lesebereichs).
- Prüfbare Abnahmesignale: für jeden Meilenstein vorhanden. Fehlende Fälle: B4-01, B4-02, B4-03 (`submit` neben kurz
  gehaltener Paarsperre; Verbrauch der Bestätigung ist im bestehenden M4-Fall enthalten, aber im Vertrag nicht
  festgelegt), B4-04, B4-05, B4-06, B4-07, B4-08, B4-09, B4-10, B4-11, B4-12, B4-13, N4-01.
- Vertrag D: es fehlen Auslöser, Startzeitpunkt und Fortschritt in `run_project_job` (B4-03), das bestätigende
  Verhalten von `status`/`write_check` bei `pending` (B4-07) und die Antwort auf `resolve` während eines Auftrags des
  Hauptgeräts (B4-10).

## 7. Bedingung für „approved“

B4-01 und B4-02 sind im Plan behoben (Entscheidung mit tragfähiger Begründung, Dateien, Suite-Fälle). Die P2-Befunde
B4-03 bis B4-13, N4-01 und N4-02 werden eingearbeitet oder als Auflagen mit Grund benannt (Auflage = vor Tor 2
umzusetzen oder als Grenze zu dokumentieren).
