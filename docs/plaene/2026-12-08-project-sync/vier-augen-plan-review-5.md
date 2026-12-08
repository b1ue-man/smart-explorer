# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 5

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 5, 1023 Zeilen), `auftrag.md`, das Protokoll
`vier-augen-plan-review-4.md` (Runde 4, vollständig) in diesem Ordner, `AGENTS.md` (Fassung aus dem Sitzungskontext
dieses Prüfers; die Datei wurde nicht zusätzlich mit einem Werkzeug geöffnet), das Modul
`native/crates/engine/src/project/` (gelesen: `mod.rs`, `core/mod.rs`, `os/mod.rs`, `core/types.rs`,
`core/policy.rs`, `os/shared/store.rs`, `os/shared/shared_files.rs`; nur gezählt, nicht gelesen: `core/locator.rs`,
`core/merge.rs`, `core/rules.rs`, `core/policy_tests.rs`, `os/shared/cache.rs`, `os/shared/store_tests.rs`,
`os/shared/shared_files_tests.rs`) und die vom Plan zitierten Bestandsstellen. `vier-augen-plan-review-3.md` wurde
nicht gelesen (kein Rückbezug nötig). Quellstand: `main` bei `9856e813` plus die ungespeicherten Änderungen laut
`git status` zu Sitzungsbeginn (`docs/refs/INDEX.md` und `native/crates/engine/src/lib.rs` geändert;
`docs/plaene/2026-12-08-project-sync/`, `docs/refs/project-sync-vorbilder-2026-12-08.md` und
`native/crates/engine/src/project/` neu). `plan.md:N` = Zeile N der Datei `plan.md`; Pfade im Code relativ zu
`native/crates/`. Der Prüfer hat nur diese Datei geschrieben, keinen Produktcode und keinen Plan geändert, nichts
gebaut, nichts kompiliert, nichts getestet, keinen Commit angelegt, keinen Unteragenten gestartet.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht; laut Auftrag wurde kein Lader der
„Arbeitsweise“ ausgeführt. Angewendete Standards: Konkretheit, Belegpflicht mit Datei:Zeile, Kennzeichnung von
Annahmen. Externe Dienste wurden nicht aufgerufen; die über Context7 am Codex-Quelltext belegten Aussagen (U21
`plan.md:773`, U24 `plan.md:776`, `plan.md:474-479`, `plan.md:664-670`) sind **nicht** nachgeprüft; bewertet ist nur,
ob der Plan sie folgerichtig nutzt. Gezielte Suchen (alle mit dem Grund, aus dem sie nötig waren):
1. `rg -n "apply_preview_action" --type rust` über `native/crates/` – um die Einordnung von `preview.rs:279` als
   „rein lesend“ (`plan.md:430-434`) zu prüfen. Treffer: `transfer/src/bisync/mod.rs:297`,
   `engine/src/vault/os/shared/sync_job.rs:386`, `engine/src/vault/os/shared/compare_engine.rs:4`, `:9`, `:144`,
   `engine/src/vault/core/sync_rules.rs:424`, `engine/src/vault/os/shared/compare_actions.rs:4`,
   `gui/src/app/core/preview_core.rs:162`. Gelesen daraus nur `gui/src/app/core/preview_core.rs:1-40`, `:140-175`.
2. `grep -n "PairLock::acquire"` in vier vom Plan zitierten Dateien (`mobile/src/mobile/os/shared/domains/
   sync_merge_recovery.rs`, `gui/src/app/os/shared/sync_manual_run.rs`, `gui/src/app/os/shared/sync_merge_task.rs`,
   `mobile/src/mobile/os/shared/domains/sync_conflicts.rs`) – um die lesenden Nehmer zu vervollständigen.
3. `grep -n "include_hidden"` in `plan.md` und `transfer/src/syncjobs/core/types.rs` – um zu prüfen, ob Punktdateien
   in Projekt-Setups übertragen werden (Ergebnis: Vorgabe `true`, `types.rs:199`; kein Befund).
4. `grep -n "tool_use_id"` in `docs/refs/project-sync-vorbilder-2026-12-08.md`, `cli/src/cli/hook.rs`,
   `cli/src/cli/hook_policy.rs` – um die Behauptung `plan.md:625-627` zu prüfen.
5. `grep -n` nach Funktionsnamen in `cli/src/cli/hook_install.rs`, `engine/src/daemon/os/shared/job_supervisor.rs`,
   `transfer/src/syncjobs/os/shared/job_state.rs` (`RUN_MARK_STALE_SECS`) für genaue Zeilenangaben.
6. `wc -l` aller in D „Dateigrößen“ genannten Dateien und von `transfer/src/transfer/os/shared/flow_registry.rs`.

Abweichungen vom Lesebereich, offen benannt: `engine/src/daemon/os/shared/realtime.rs:95-116` (nicht vom Plan,
sondern von Runde 4 zitiert; genutzt nur für den Stand von B4-04); `engine/src/daemon/os/shared/job_supervisor.rs:
128-236`, `:314-400` (der Plan nennt die Datei `plan.md:429`, `:989` und Zeile `:15`; gelesen für B4-03/B4-04);
`transfer/src/syncjobs/os/shared/job_state.rs:21`, `:89` (außerhalb des Umfelds der zitierten `:310-322`);
`gui/src/app/core/preview_core.rs:140-175` (über Suche 1 gefunden). Nicht geprüft, weil außerhalb des
Lesebereichs: `engine/src/daemon/os/shared/own_writes.rs` (Wirkung des Beobachters eigener Schreibvorgänge, siehe
B5-07 Annahme), der Share-Client (ob Lesen über `share://` zwischenspeichert, siehe B5-08), die Kotlin-Dateien aus
M10.

**Urteil: revisions**

Zählung: P0 = 0, P1 = 3 (B5-01, B5-02, B5-03), P2 = 9 (B5-04 bis B5-09, N5-01 bis N5-03).

## 1. Stand der Befunde aus Runde 4

| Befund | Stand | Grund und Beleg |
|---|---|---|
| B4-01 „keine Antwort → Schreiben erlaubt“ | teilweise | Behoben für Läufe über `run_project_job`: Laufmarker vor dem Lesen des Zustands von X (`plan.md:376-378`), Antwort nach dem Lauf (`:383-385`), Begründung `:397-402`, Restfall „Hauptgerät nicht erreichbar“ `:403-405`, verwaiste Marker `:406`, Matrix `:896`, M4-Fälle `:1015`. Die Reihenfolge trägt, solange beide Lesevorgänge den Stand zum Lesezeitpunkt liefern: das Hauptgerät schreibt den Marker lokal und liest danach X; X schreibt `frozen: true` (`:388-390`) und liest danach den Marker; mindestens einer der beiden Lesevorgänge sieht das Schreiben des anderen. Offen: (1) Schreibende Wege, die nicht über `run_project_job` laufen, schreiben keinen Marker und lesen X nicht – B5-01 (P1, Vorschau-Einzelaktion), B5-02 (P1, Einzeldatei-Wege und Nutzer-Setups mit gleichen Wurzeln); (2) unlesbarer Zustand von X → Lauf – B5-03 (P1); (3) Uhrabweichung und angehaltener Läufer bei `lebt` – B5-04; (4) Frische der Lesevorgänge, 5-s-Zwischenspeicher, gleiche Folgenummer – B5-08. |
| B4-02 Marken-Entfernen ohne Reihenfolge | behoben, Folgebefunde | `plan.md:353-364`: Zustand unter der Sperre von `ProjectStore` vor den Marken (`start` `:355-357`), `submit` speichert `Submitting` vor dem Entfernen (`:358-359`), Entfernen nur nach erneutem Lesen unter der Sperre und bei Marken älter als 60 s (`:362-364`); M4-Fälle `:1015`. Am Code: die Sperre ist geräteweit über alle Prozesse (Prozess-Mutex `engine/src/project/os/shared/store.rs:25` plus Dateisperre `projects.lock`, `:209-216`, Zweck `:4-6`). Folgebefunde: N5-01 (`Starting`/`Submitting` nicht definiert), N5-02 (Takt setzt Marken `hub` doch beim Kennungswechsel), N5-03 (60-s-Regel gegen Abgabe von X; Folgenummervergleich unter der Sperre). |
| B4-03 Vertrag `run_project_job` | teilweise | Behoben: `cause`, Fortschritt, `held`, `with_project_lock`, Verbrauch bestätigter Stopps über `run_settings` (`plan.md:509-522`, D `:970-971`), `lock_wait` 600 s/0 s (`:517-519`), Projektsperre über ganz `resolve` (`:519-522`), M4-Fälle. Offen → B5-07: eigene Startzeit statt der des Aufsehers, Verzweigungspunkt in `run_for`, Beobachter eigener Schreibvorgänge, Ausgang der 10-s-Wartezeit in Schritt 2, Haltedauer der Store-Sperre. |
| B4-04 eingefrorene Paare je Takt versucht | behoben | `plan.md:421-429`, Matrix `:898`, M4-Fall `:1015`. Am Code: ein `Cancelled` gilt dem Aufseher als „nicht gelaufen“ (`engine/src/daemon/os/shared/job_supervisor.rs:218`), `finish` schreibt nichts außer der Bremse für interne Fehler (`:224-236`); der Auslöser bleibt bestehen (`realtime.rs:101-106`). Je Durchgang bleiben Fadenstart (`job_supervisor.rs:359-391`) und die Dateiprüfung der Marken – kein Laufkennzeichen, keine Protokollzeile, sofern `frozen_skip` vor `job.rs:31` und vor `job.rs:66-70` steht (so `plan.md:427`). |
| B4-05 lesende Nehmer eingefroren | teilweise | `acquire_for_reading` für `preview.rs:70`, `recorded_paths.rs:25`, `merge_resume.rs:17` (`plan.md:430-434`, U26 `:778`, Matrix `:895`). Falsch: `preview.rs:279` ist `apply_preview_action`, ein **schreibender** Weg (`transfer/src/bisync/os/shared/preview.rs:237`, `:279-290`) → B5-01 (P1). Fehlend: die zwei Stellen, die Runde 4 als Ursache nannte bzw. die gleichartig sind – Desktop-Liste offener Zusammenführungen `gui/src/app/os/shared/sync_manual_run.rs:68` und Android-Liste `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:37` → B5-05. |
| B4-06 feste Ausschlüsse in `transfer`, Echtzeit-Filter | behoben | `plan.md:296-306`, U15 `:767`, U27 `:779`, Matrix `:909`, M5 `:1016`. Am Code: `HOST_SETTING_TAILS` privat (`engine/src/masks/os/shared/guarded.rs:31-38`), Echtzeit-Filter nur aus `job.ignore` (`engine/src/daemon/os/shared/job_triggers.rs:17-38`). Die Schichtregel bleibt gewahrt: `transfer` erhält nur Muster. |
| B4-07 Bestätigung ohne Dienst | behoben | `plan.md:416-420`; M4-Fall „`status` ohne Dienst bestätigt ein `pending`-Paar“ (`:1015`). |
| B4-08 mehrere Schreiber der Antwortdatei | behoben, Folgebefund | `plan.md:533-540`, M2-Fälle `:1013`. Lesen-Ändern-Schreiben unter der geräteweiten Store-Sperre (`store.rs:209-216`) schließt verlorene Felder aus. Folgebefunde: „letzter gültiger Zustand gilt weiter“ zusammen mit Schritt 3 „sonst Lauf“ → B5-03; gleiche Folgenummer bei wiederholtem Lesen → B5-08. |
| B4-09 Beteiligung über relative se-Pfade | behoben, Annahme offen | `plan.md:625-635`, M7-Fälle `:1018`. PreToolUse läuft für jedes Werkzeug (`cli/src/cli/hook_install.rs:168`, Matcher `*`). Dass auch PreToolUse `tool_use_id` erhält, ist im Bestand nicht belegt (`call_mark.rs:8-9` und `hook.rs:110` nur PostToolUse) → B5-09. |
| B4-10 `resolve` eines Mitglieds bei Auftrag des Hauptgeräts | behoben | `plan.md:549-553`, C6 `:642-643`, M4-Fall `:1015`. Das Feld `waiting_for_hub` fehlt in der Typenliste von M1 (N5-01). |
| B4-11 Auto-Update und Beenden | behoben | `plan.md:729-733`, U25 `:777`, Matrix `:899`, M4-Fälle `:1015`. Am Code: `Activity` `engine/src/daemon/os/shared/auto_update.rs:11-16`, Befüllung `:36-43`, `stop_daemon` `run_loop_stop.rs:9-32` mit `cancel_and_join` `:23`. |
| B4-12 unterbrochenes `resolve both` | teilweise | `plan.md:601-607`, M4-Fall `:1015`. Offen → B5-06: der frische Lauf vor dem Lösen schützt den Pfad und meldet ihn nicht als Konflikt; die Wiederaufnahme muss die gespeicherten Eingaben nutzen, nicht frisch geladene Inhalte. |
| B4-13 verschachtelte Arbeitsordner | behoben | `plan.md:251-253`, M1-Fall `:1012`, Matrix `:910`. |
| N4-01 Codex-Hashbildung | behoben | `plan.md:660-663` beschreibt jetzt den bestehenden Weg: JSON mit sortierten Schlüsseln (`cli/src/cli/hook_install.rs:217-238`, `sorted` `:240-255`), Schlüssel heute fest `pre_tool_use` (`:259-261`). Der in Runde 4 verlangte M7-Fall „Hash der bestehenden PreToolUse-Gruppe unverändert“ steht nicht wörtlich in M7 (`plan.md:1018`); die Matrixzeile „Hooks“ verlangt „bestehende Hook-Tests grün“ (`:921`). Annahme, nicht geprüft: ein bestehender Test hält den heutigen Hashwert fest. |
| N4-02 Pfad- und Listenangaben | behoben | `transfer/src/transfer/os/shared/flow_registry.rs` existiert (206 Zeilen, `wc`); `attempt` beginnt bei `engine/src/daemon/os/shared/job.rs:96` (U6 `plan.md:758`); `upsert`-Aufrufer vollständig in C3 `:229-234` und U22 `:774`. |

## 2. Neue Befunde

### P1

**B5-01 (P1) – `preview.rs:279` ist die Einzelaktion der Vorschau und schreibt; als „lesend“ eingeordnet umgeht sie
jede Marke.**
Planabschnitt: C4 „Lesende Nehmer der Paarsperre“ (`plan.md:430-434`), C4 „Prüfung in der Paarsperre“ letzter Satz
(`plan.md:351-352`), U26 (`plan.md:778`), Matrix „Lesende Nehmer“ (`plan.md:895`), M4-Dateiliste (`plan.md:1015`).
Beleg: `transfer/src/bisync/os/shared/preview.rs:279` steht in `apply_preview_action` (`:237`) und ruft nach der
Sperre `single_recorded::apply_one` (`:281`) – sie überträgt eine Datei zwischen beiden Seiten. Aufgerufen vom
Desktop-Vergleich gespeicherter Setups (`gui/src/app/core/preview_core.rs:162`, Meldung „Datei synchronisiert“
`:172-174`; `launch_preview` `:8`). Nach Plan nimmt dieser Weg `PairLock::acquire_for_reading` ohne Markenprüfung.
Zugleich behauptet `plan.md:351-352`, „jede Vorschau“ sei eingefroren, und `plan.md:434` nennt das Lesen als einzigen
Zweck. Folge: Während eines Auftrags (auch mit bestätigter Marke `hub` oder `member-<X>`) überträgt „Vergleichen →
Datei synchronisieren“ auf dem Hauptgerät Dateien in den eingefrorenen Arbeitsordner; X erhält weder Laufmarker
noch `pending`. T4 („lokaler Stand … eingefroren“) ist verletzt; der in B3-02 beschriebene Ablauf „gelesen, ersetzt,
aus dem alten Stand zurückgeschrieben“ überschreibt danach still die Fassung der Gegenseite (nur über die
Versionierung von 30 Tagen zurückholbar). Konfliktfenster, Zusammenführung und Versionswiederherstellung lehnt der
Plan im selben Zustand ab (`plan.md:349-350`, Matrix `:903`) – die Einzelaktion der Vorschau ist der einzige
ungeprüfte Schreibweg.
Verlangte Änderung: `preview.rs:279` bleibt bei `PairLock::acquire` mit Markenprüfung (Ablehnung mit dem Text von
`FrozenPair`); nur `preview.rs:70` wird lesend. Da `preview.rs:70` `acquire_wait` nutzt, braucht die lesende Variante
eine Form mit Wartezeit (`acquire_for_reading_wait` o. ä., Vertrag D `plan.md:976`). Korrigieren: `plan.md:351-352`,
`:430-434`, U26 `:778`, Matrix `:895`, M4-Dateiliste. Suite-Fall: Vergleich auf eingefrorenem Paar gelingt,
„Datei synchronisieren“ aus diesem Vergleich → Text „Eingefroren: …“, beide Dateien unverändert.

**B5-02 (P1) – Schreibende Wege außerhalb von `run_project_job` lesen den Zustand von X nicht; ohne Dienst gibt es
bis zum nächsten Projektlauf keine Marke – der Restfall ist zu eng beschrieben.**
Planabschnitt: C4 „Jeder Läufer prüft und antwortet“ (`plan.md:372-387`), „Regel auf Mitglied X“ Begründung und
Restfall (`plan.md:397-408`), „Reichweite“ (`plan.md:328-330`), „Grenzen des Einfrierens“ (`plan.md:435-440`),
Matrix „Konfliktfenster …“ (`plan.md:903`).
Beleg: Die Marke `member-<X>` setzt nur, wer den Zustand von X liest: der Takt (alle 5 s, nur mit Dienst,
`plan.md:386-387`, `:734-737`) oder `run_project_job` (`:378-381`). Folgende Wege auf einem Mitgliedspaar schreiben in
den Ordner von X, ohne X zu lesen und ohne Laufmarker: Konfliktfenster `resolve_recorded`
(`transfer/src/bisync/os/shared/resolve.rs:111`, Desktop `gui/src/app/core/bisync_conflicts.rs:164`), Zusammenführung
`merge_recorded_for_key` (`merge_recorded.rs:72`), Versionswiederherstellung (`gui/src/app/os/shared/
sync_versions_task.rs:73`, `mobile/src/mobile/os/shared/domains/sync_versions.rs:103`), Einzelaktion der Vorschau
(`preview.rs:279`, auch nach Behebung von B5-01), Läufe eines Nutzer-Setups mit genau denselben beiden Wurzeln
(gleiche `pair_lock_id`, `plan.md:328-330`; Dienst über `run_for` ohne `project`, Desktop und Android ohne den
Projektzweig). Läuft auf dem Hauptgerät kein Dienst, entsteht nach `start` auf X keine Marke, bis ein Projektlauf
stattfindet; X meldet „ohne Antwort → Schreiben erlaubt“ (`plan.md:397-398`). Die Begründung `plan.md:398-402`
(„Jeder Lauf des Paars schreibt den Laufmarker“) gilt nur für Läufe über `run_project_job`; der Restfall
`plan.md:407-408` („die im Augenblick des Einfrierens bereits läuft (Dauer eines Dateischreibens)“) gilt nur mit
laufendem Dienst – ohne Dienst ist das Zeitfenster unbegrenzt. Folge: wie B5-01 (Verletzung von T4, stilles
Überschreiben der Fassung der Gegenseite über den Ablauf aus B3-02), in genau dem Betriebsfall ohne Dienst, den
B4-01 (P1) zum Anlass hatte.
Verlangte Änderung: eine der beiden Regeln festlegen und begründen: (a) jeder schreibende Weg auf einem Paar eines
verwalteten Setups (Konfliktfenster, Zusammenführung, Versionswiederherstellung, Einzelaktion der Vorschau auf
Desktop und Android) führt vor der Paarsperre dieselbe Prüfung wie `run_project_job` Schritte 1–2 aus (Marker,
Zustand von X lesen, Marke setzen), Ort: die Aufrufer in `gui`/`mobile` (verwaltete Setups erkennbar an `project`)
oder ein Port nach `AGENTS.md` „native Rust architecture“; Nutzer-Setups mit denselben beiden Wurzeln werden von
`upsert` abgelehnt oder als benannter Restfall mit Folge dokumentiert; oder (b) X sperrt im Zustand „ohne Antwort“
das Schreiben in Arbeitsordnern wie bei `pending`, solange die Antwortdatei lesbar ist (Vorschlag (b) aus B4-01),
mit Hinweis „Hauptgerät bestätigt nicht – Dienst des Hauptgeräts starten oder dort `project status`“. Restfall
`plan.md:407-408` und Matrixzeile `:903` an die gewählte Regel anpassen; Suite-Fall: Hauptgerät ohne Dienst, X
eingefroren, Konfliktlösung im Konfliktfenster des Hauptgeräts auf diesem Paar → abgelehnt (bei (a)) bzw. X sperrt
Schreiben (bei (b)).

**B5-03 (P1) – Unlesbarer Zustand von X in Schritt 2 führt zum Lauf in den eingefrorenen Ordner.**
Planabschnitt: C4 „Jeder Läufer prüft und antwortet“ Schritte 2–3 (`plan.md:378-382`), C5 „Antwortdatei des
Hauptgeräts“ (`plan.md:537-539`), C2 „Erreichbarkeit“ (`plan.md:200-201`), C9 Takt (`plan.md:735`).
Beleg: Schritt 2 unterscheidet nur „eingefroren und noch ohne Marke“; alles andere ist „3. sonst Lauf“. Für eine
fehlende oder ungültige Zustandsdatei gilt „der zuletzt gültige Zustand von X weiter“ (`plan.md:537-539`); was bei
Zeitgrenze oder Übertragungsfehler gilt und ob die 30-s-Überspringliste (`plan.md:200-201`, `:735`) auch für
`run_project_job` greift, legt der Plan nicht fest. Hat X gerade eingefroren und ist sein Zustand in Schritt 2 nicht
lesbar (Zeitgrenze 3 s bei langsamer Verbindung, Gerät in der Überspringliste, Lesefehler), gilt der letzte gültige
Zustand „nicht eingefroren“ und der Lauf startet; die Verbindung des Laufs selbst kann dabei funktionieren (eigene
Zeitgrenzen des Abgleichs). Schritt 4 kann aus demselben Grund scheitern; dann gibt es weder Marke noch Antwort.
Die Begründung `plan.md:401` („jeder spätere Lauf sieht den eingefrorenen Zustand und läuft nicht“) ist für diesen
Fall falsch. Folge: Ein Lauf, der **nach** dem Einfrieren beginnt, schreibt in die Arbeitsordner von X. Während des
Laufs sperrt der Marker auf X das Schreiben (bei einer Schreibprüfung in dieser Zeit); nach Schritt 5 meldet X „ohne
Antwort → Schreiben erlaubt“, ohne den Hinweis „betroffene Dateien neu lesen“ – der Ablauf aus B3-02 überschreibt
still die vom Lauf gebrachte Fassung. Verletzt T4.
Verlangte Änderung: Schritt 2 (und der Takt) startet den Lauf eines Mitgliedspaars nur, wenn der Zustand von X in
diesem Vorgang gültig gelesen wurde und nicht eingefroren ist. Nicht gültig gelesen (Zeitgrenze, Übertragungsfehler,
Gerät in der Überspringliste, ungültige Signatur, kleinere Folgenummer, Datei fehlt, nachdem schon eine gültige
gelesen wurde) → Lauf nicht starten, Ergebnis „Zustand von <X> nicht lesbar – übersprungen“ (`Cancelled`, Auslöser
bleibt). „Datei fehlt, nie eine gültige gelesen“ darf laufen (X hat noch nie eingefroren; ein späteres Einfrieren
deckt der Marker). Schritt 4 nicht lesbar → Antwort `pending` mit Ursache „Zustand nicht lesbar“ statt keiner
Antwort. `plan.md:537-539` auf „nie aufgetaut **und nie gelaufen** wegen einer unlesbaren Datei“ erweitern. Suite-Fall:
Zustandslesen von X läuft in die Zeitgrenze, die Freigabe für den Abgleich ist erreichbar → kein Lauf, Arbeitsordner
von X unverändert, Ergebnis „nicht lesbar“.

### P2

**B5-04 (P2) – `lebt` wird über zwei Uhren verglichen; ein angehaltener Läufer wird als verwaist behandelt.**
Planabschnitt: C4 Schritt 1 (`plan.md:376-377`), „Regel auf Mitglied X“ (`plan.md:395-396`, `:406`), C9
„Abhängigkeit vom Dienst“ (`plan.md:746-747`).
Beleg: `lebt` setzt das Hauptgerät mit seiner Uhr, X vergleicht „jünger als 2 min“ mit seiner Uhr. Geht die Uhr von
X um mehr als rund 90 s vor (30 s Erneuerung plus Lesezeit), gilt ein lebender Marker als verwaist; die Uhr wird nur
für die Folgenummern als Grenze genannt (`plan.md:130-132`). Ebenso: schläft das Hauptgerät (Laptop) mitten in einem
Lauf länger als 2 min, gilt der Marker auf X als verwaist; nach dem Aufwachen schreibt der Lauf weiter, bevor der
Hilfsfaden `lebt` erneuert (bis 30 s) und bevor X neu liest (5-s-Zwischenspeicher, `plan.md:392`). Gleiches gilt
für „Lebenszeichen älter als 3 min“ (`plan.md:746-747`; dort nur eine falsche Statusmeldung).
Folge: Schreiben auf X erlaubt, während ein vor dem Einfrieren begonnener Lauf schreibt (Ablauf aus B3-02).
Verlangte Änderung: Alter uhrunabhängig bestimmen (X vermerkt mit eigener Uhr, seit wann es denselben Wert von
`lebt` sieht; verwaist erst, wenn er sich 2 min lang nicht ändert; ebenso für das Lebenszeichen); der Läufer bricht
seinen Lauf über das Abbruchkennzeichen ab, wenn eine Erneuerung von `lebt` mehr als 90 s nach der vorigen gelingt
(Rechner schlief), und liest den Zustand von X neu, bevor er weiterläuft. Suite-Fall: Uhr von X 5 min vor → frischer
Marker sperrt weiter.

**B5-05 (P2) – Zwei lesende Nehmer fehlen; ein Desktop-Projektlauf, während X einfriert, endet als Fehler.**
Planabschnitt: C4 „Lesende Nehmer“ (`plan.md:430-434`), C4 Schritt 4 (`plan.md:383-384`), Matrix (`plan.md:895`),
D „Dateigrößen“ (`plan.md:997-998`).
Beleg: Der Desktop listet nach jedem gespeicherten Lauf offene Zusammenführungen unter `PairLock::acquire`
(`gui/src/app/os/shared/sync_manual_run.rs:68`), ein Fehler wird als Laufehler gezählt (`:103-107`); Android listet
sie ebenso (`mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:37`). Beide fehlen in der Liste
`plan.md:430-434` (dort nur `merge_resume.rs:17`, den Ladeweg je Pfad). Schritt 4 setzt die Marke `member-<X>` direkt
nach dem Lauf; folgt die Liste danach, scheitert sie an `FrozenPair`, und `classify_run` ordnet den Lauf wegen
`errors > 0` als `Failed(Run)` ein (`transfer/src/syncjobs/os/shared/job_state_classify.rs:59-63`) mit Fehlerzählung
und Rückstellung (`job_state_policy.rs:53-57`). Ob `sync_manual_project.rs` diese Liste behält, sagt der Plan nicht.
Widerspricht dem M4-Fall „Desktop-Lauf ohne Dienst, während X einfriert → … danach `confirmed`“ (`plan.md:1015`).
Verlangte Änderung: beide Stellen lesend (Variante mit Rückgabe einer `PairLock`, damit `pending_merge_relatives`
(`merge_resume.rs:65-71`) sie annimmt); Dateien in M4; Matrix; Suite-Fall „Desktop-Lauf eines Projekt-Setups,
während X einfriert → Ergebnis nicht `Failed`“.

**B5-06 (P2) – Unterbrochenes `both`: der frische Lauf verbirgt den Pfad, die Wiederaufnahme lädt falsche Eingaben.**
Planabschnitt: C5 „Lösen“ Ablauf (`plan.md:589-591`), „Unterbrochenes `both`“ (`plan.md:601-607`), „Zustand
`Conflicts` … neu gesetzt“ (`plan.md:608-609`).
Beleg: Der normale Lauf schützt jeden Pfad mit offener Zusammenführung vor der Planung
(`transfer/src/bisync/os/shared/merge_resume.rs:62-64`, Nutzung `resolve.rs:118-126`); er erscheint deshalb nicht
in `Outcome.conflicts`. Desktop und Android fügen ihn nach dem Lauf eigens hinzu (`sync_manual_run.rs:61-99`,
`sync_merge_recovery.rs:30-49`). `run_project_job` tut das laut Plan nicht; der Ablauf „frischer Lauf → Konflikt des
Pfads … vorhanden, sonst ‚kein Konflikt mehr‘“ (`plan.md:589-591`) endet für diesen Pfad mit „kein Konflikt mehr“,
und `Conflicts` wird ohne ihn neu gesetzt (`:608-609`). Die Wiederaufnahme der Oberflächen nutzt die gespeicherten
Eingaben (`pending_merge_for_key`, `sync_merge_recovery.rs:15`; „The repeat uses the exact stored bytes“ `:71`);
`resolve_both.rs` lädt dagegen frisch (`plan.md:582-586`). Hat der abgebrochene Vorgang eine Seite schon
geschrieben, weichen die frischen Inhalte ab und `merge_recorded_for_key` lehnt ab („an unfinished merge has
different input“, `merge_recorded.rs:145-152`). Folge: der Pfad bleibt dauerhaft vom Abgleich ausgenommen, ohne dass
Agent oder `status` ihn als offen nennen.
Verlangte Änderung: `run_project_job` ergänzt die Konfliktliste um offene Zusammenführungen wie
`sync_manual_run.rs:61-99` (lesend, B5-05); `resolve both` auf einem solchen Pfad wiederholt mit den Eingaben aus
`pending_merge_for_key`; `status`/`SubmitReport` nennen den Pfad als „unterbrochenes ‚beide behalten‘“. Suite-Fall:
`both` nach dem ersten Schreiben abgebrochen, erneutes `resolve both` → abgeschlossen, Pfad danach wieder im
Abgleich.

**B5-07 (P2) – Restlücken im Vertrag von `run_project_job`.**
Planabschnitt: C5 (`plan.md:509-522`), C4 Schritt 2 (`plan.md:378-381`), C4 „Reihenfolge“ (`plan.md:353-364`), C9
Takt-Faden (`plan.md:720-721`), D (`plan.md:970-971`, `:985-986`), Matrix „Laufkennzeichen“ (`plan.md:901`).
Beleg und Lücken:
(1) „Startzeit bildet die Funktion selbst“ (`plan.md:511-512`): der Aufseher erneuert `alive` nur für ein Kennzeichen
mit seinem `started` (`engine/src/daemon/os/shared/job_supervisor.rs:142-153`), zeichnet einen abgestürzten Lauf mit
seinem `started` auf (`:184-201`), und `apply_attempt` löscht das Kennzeichen nur bei gleichem `started`
(`transfer/src/syncjobs/os/shared/job_state_policy.rs:36-42`); nach 180 s (`job_state.rs:21`, `:89`) gilt ein nicht
erneuertes Kennzeichen als nicht laufend. Wer `alive` für Lauf-Faden und `Runner::Cli` erneuert, ist offen.
(2) `run_for` schreibt sein Kennzeichen bei `job.rs:31-49` und lässt dabei ein Kennzeichen derselben Läuferart
`Daemon` zu (`:32-37`); der Lauf-Faden läuft ebenfalls als `Runner::Daemon` (`plan.md:522-523`). Die Matrix-Zusage
„Kennzeichen des anderen unverändert“ (`plan.md:901`) gilt nur, wenn `run_for` für Jobs mit `project` **vor**
`job.rs:31` vollständig in `run_project_job` verzweigt; der Plan nennt nur `frozen_skip` an dieser Stelle (`:427`).
(3) Der Beobachter eigener Schreibvorgänge (`job.rs:205-216`) und `own_writes::succeeded` (`:77-79`) fehlen in der
Schrittfolge `plan.md:512-516`. Annahme (Datei `own_writes.rs` nicht gelesen): ohne sie löst der Echtzeit-Beobachter
auf die eigenen Schreibvorgänge des Projektlaufs einen Folgelauf aus.
(4) Schritt 2 wartet „höchstens 10 s“ (`plan.md:379-380`); was nach Ablauf geschieht (Antwort `pending`?), fehlt.
(5) Die Store-Sperre wartet blockierend (`store.rs:209-216`); sie nehmen auch der Hook (Zeitgrenze 30 s,
`cli/src/cli/hook_install.rs:37`, bei Fehler `onFailure: "block"` `:121`, `:130`) und der Takt-Faden, der laut
`plan.md:720-721` „ohne Warten auf Sperren“ arbeitet. Nicht festgelegt ist, dass unter der Store-Sperre weder über
Share gelesen noch auf eine Paarsperre gewartet wird.
Verlangte Änderung: `started` als Parameter (Dienst: Wert des Aufsehers, `job_supervisor.rs:363`, `:380`),
Erneuerung von `alive` je Läufer; Verzweigung in `run_for` vor `job.rs:31`; Beobachter und `succeeded` in der
Schrittfolge (oder begründet weggelassen); Ausgang der 10-s-Wartezeit; Regel „unter der Store-Sperre nur lokale
Lesen-Ändern-Schreiben-Schritte“ und Wartegrenze für den Hook; D und M4-Fälle entsprechend.

**B5-08 (P2) – Frische der Lesevorgänge, Zwischenspeicher auf X und gleiche Folgenummer.**
Planabschnitt: C4 „Regel auf Mitglied X“ (`plan.md:391-393`), C1 Folgenummern (`plan.md:127-129`).
Beleg: Die Begründung `plan.md:398-402` setzt voraus, dass X beim Lesen der Antwortdatei den Stand des Hauptgeräts
zum Lesezeitpunkt erhält und das Hauptgerät beim Lesen von `state/<X>.json` ebenso. Ob der Share-Client oder der
Zeitcache der Projektsicht (C2, Wiederverwendung „bei gleicher Größe und Zeit“, `plan.md:205-207`) dazwischen
zwischenspeichern, sagt der Plan nicht (Share-Client außerhalb des Lesebereichs, nicht geprüft). Der
5-s-Zwischenspeicher der Schreibprüfung (`plan.md:392`) muss Werte verwerfen, die vor dem eigenen `frozen`-Schreiben
gelesen wurden (Neustart eines Auftrags binnen 5 s). Die Regel „`seq` größer als die zuletzt verarbeitete“
(`plan.md:128`) verwirft wörtlich genommen jedes erneute Lesen einer unveränderten Datei als Wiederholung und meldet
es in `status` als „ungültige Projektdatei“ (`:128-129`); für die Antwortdatei, die X alle 2 s bzw. bei jeder
Schreibprüfung liest, ist dann offen, ob der Marker gilt.
Verlangte Änderung: Antwort- und Zustandsdateien direkt über `open_read` des Share-Orts lesen, nie über den Zeitcache
oder einen anderen Zwischenspeicher (mit Beleg, dass der Share-Client keinen hat, oder ausdrücklicher Umgehung);
Zwischenspeicher der Schreibprüfung je Auftragsfolgenummer, beim `start` verworfen; Folgenummer: größer = neu,
gleich = unverändert (letzter gültiger Inhalt gilt, keine Meldung), kleiner = verworfen.

**B5-09 (P2) – `tool_use_id` in PreToolUse nicht belegt.**
Planabschnitt: C6 „Beteiligte Sitzungen“ (c) (`plan.md:625-631`), M7 (`plan.md:1018`).
Beleg: Der Plan stützt die Zuordnung darauf, dass der Hook beim **PreToolUse** die Kennung `tool_use_id` erhält. Der
zitierte Bestand belegt das nur für PostToolUse (`cli/src/cli/mcp/call_mark.rs:8-9`, Auswertung
`cli/src/cli/hook.rs:110`); die Referenzdatei nennt `tool_use_id` nicht (Suche 4). Annahme des Prüfers, nicht
geprüft: Claude Code liefert `tool_use_id` auch in PreToolUse.
Folge, falls die Annahme nicht zutrifft: se-Schreibaufrufe machen keine Sitzung beteiligt; der Stop-Hook hält eine
Sitzung, die nur über se schreibt, nicht fest (T8 geschwächt).
Verlangte Änderung: Quelle für PreToolUse belegen oder die Zuordnung im PostToolUse des se-Werkzeugs vornehmen
(dort belegt); M7-Fall mit einer aufgezeichneten echten Hook-Eingabe.

**N5-01 (P2) – Arbeitszustände `Starting` und `Submitting` und weitere Zustandsnamen sind nirgends definiert.**
`plan.md:358` (`Submitting`) und `:363` (`Starting`) nutzen zwei Zustände, die weder M1 (`plan.md:1012`: nur
`WorkState::Submitted`) noch D (`plan.md:948`: `Idle|Active|Submitted|Conflicts`) noch der Bestand
(`engine/src/project/core/types.rs:137-152`) kennen; `start` speichert laut `plan.md:355` sofort `Active`, `Starting`
wird also nie gesetzt. Für `Submitting` fehlen Schreibregel (C4 `plan.md:441-451`), Stop-Verhalten (C6
`plan.md:639-643`) und der Ausgang nach Absturz zwischen `Submitting` und Ende der Läufe. Ebenso fehlen in M1/D das
Feld `waiting_for_hub` (`plan.md:552`) und der X-Zustand „Hauptgerät nicht erreichbar“ (`plan.md:403-404`; D nennt
nur `confirmed|pending|no_answer`, `:949`). Änderung: Zustände in M1, D, C4-Schreibregeln und C6 festlegen
(Vorschlag: `Submitting` hält beim Stop fest wie `Active`, Schreibregel wie `Active`; nach Absturz macht der nächste
`submit` oder `status` weiter) oder `Starting` streichen.

**N5-02 (P2) – „Der Takt setzt nie Marken `hub`“ widerspricht dem Umzug der Marke bei neuer Kennung.**
`plan.md:364` gegen `plan.md:322-324` („setzt er die Marke unter der neuen Kennung“). Ohne Umzug bleibt eine Marke
`hub` nach einem Kennungswechsel unter der alten Kennung; Läufe unter der neuen Kennung sehen sie nicht und
schreiben in die Arbeitsordner des Hauptgeräts während dessen Auftrags. Ohne Dienst zieht niemand um.
Änderung: Ausnahme „Umzug einer bestehenden Marke `hub` bei Zustand `Active` unter der Store-Sperre“ ausdrücklich
erlauben; zusätzlich prüft `run_project_job` den eigenen Arbeitszustand des Hauptgeräts (lokale Datei) und startet
bei `Active` keinen Lauf (unabhängig von der Kennung); M4-Fall.

**N5-03 (P2) – Entfernen der Marke `member-<X>` bei der Abgabe von X: 60-s-Regel und Schrittfolge passen nicht
zusammen.**
`plan.md:362-364` erlaubt Takt und `cleanup` das Entfernen erst bei Marken älter als 60 s; die Schritte 1–5 von
`run_project_job` (`plan.md:376-385`) enthalten kein „X nicht eingefroren, Marke vorhanden → Marke entfernen“,
obwohl `plan.md:360-361` `run_project_job` als Änderer nennt. Gibt X binnen 60 s nach dem Setzen der Marke ab
(typisch im Suite-Fall „Submit überträgt“, `plan.md:1015`), endet der Abgabelauf des Lauf-Fadens mit `FrozenPair`.
Außerdem fehlt die Festlegung, dass „zuletzt gültigen Zustand speichern“ (`plan.md:360-361`) die Folgenummer unter
der Sperre erneut vergleicht (zwei Leser mit verschieden altem Stand). Änderung: Schritt „Marke entfernen, wenn X
unter der Sperre neu gelesen nicht eingefroren ist“ in `run_project_job` vor dem Laufkennzeichen (ohne 60-s-Regel;
die Regel schützt nur `hub`); Vergleich „Folgenummer größer als gespeichert“ unter der Sperre; M4-Fall „`start` und
`submit` auf X binnen 10 s → übertragen“.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt | Hauptgerät, Direktkontakte, Zustimmung, signierte Projektdateien, Rücksetzwert aus `member.json` (`plan.md:539-540`). |
| T2 | C2 | erfüllt | Vereinigung, „gleich einmal“, Transparenz je Befehl, Sicht auf weitere Mitglieder, Maskenschutz. |
| T3 | C3 | erfüllt | Eingebaute Ausschlüsse, `!`-Wiedereinschluss, `src`-Ausnahme, `fixed` vor `keep` in Walk und Echtzeit-Filter (B4-06), keine Verschachtelung (B4-13). |
| T4 | C4 | teilweise | Ziel und Grund Pflicht; Reihenfolge Zustand → Marken unter geräteweiter Sperre; Laufmarker für Läufe über `run_project_job`. Einfrieren umgehbar über die Vorschau-Einzelaktion (B5-01, P1), über Einzeldatei-Wege und Nutzer-Setups mit gleichen Wurzeln ohne Dienst (B5-02, P1), über Läufe bei unlesbarem Zustand (B5-03, P1); Uhr/Schlaf (B5-04), Lesefrische (B5-08), Zustandsnamen (N5-01), Kennungswechsel (N5-02). |
| T5 | C2, C9 | erfüllt | Feste Lebensdauer, Aufräumen ohne Leser, Grenze dokumentiert. |
| T6 | C4 | erfüllt mit Befund | MCP-Schreibstellen und Host-Werkzeuge geprüft; Sperre bei `pending` und frischem Marker. Wirksamkeit der Sperre hängt an B5-04 und B5-08. |
| T7 | C5, C4 | erfüllt mit Befund | `submit`, Konfliktrückgabe, `this`/`other`/`both`, Sicherheitsstopps, Sonderfälle. Unterbrochenes `both` (B5-06), Abgabe von X binnen 60 s (N5-03), Vertragsrest (B5-07). |
| T8 | C6 | erfüllt mit Befund | Stop-Hook mit beteiligten Sitzungen, `waiting_for_hub` frei. PreToolUse-`tool_use_id` unbelegt (B5-09); Stop-Verhalten in `Submitting` offen (N5-01). |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, kein Checkout, kein Ghost-Dateisystem. |
| T10 | C7 | erfüllt | Alle Oberflächen, begründete Ausnahmen (`plan.md:689-690`). |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync-Walk, Host-Walk, Paarsperre, Laufmarker und Antworten (vorbehaltlich B5-03/B5-04),
Laufklassifikation, Hintergrundläufe eingefrorener Projekt-Setups, Auto-Update und Beenden, Pause und Laufzustand,
Einzeldatei-Wege neben Projektläufen, Sync-Setups (Datei), Bearbeiten und Entfernen verwalteter Setups,
Sicherheitsstopps, Sync-Läufe, überschneidende Nutzer-Setups, Echtzeit-Auslöser, Arbeitsordner-Liste, Maskensperre
und Host-Einstellungen, Ortsauflösung, CLI/MCP-Auflösung, MCP-Maskenschutz, VFS-Scheme, Mount/Ordnerwähler, Daemon,
MCP-Schreibwerkzeuge, verwaltete Hook-Installation, MCP-Serveranweisungen, Hooks, Share-Freigaben, Projektdateien,
Dateien der Nutzer, ausgeschlossene Inhalte, Lesecache, Android, ältere se-Fassung, Plattformen.

Falsch oder unvollständig:
- Zeile „Lesende Nehmer“ (`plan.md:895`) enthält mit `preview.rs:279` einen schreibenden Weg (B5-01) und nennt die
  Listen offener Zusammenführungen `sync_manual_run.rs:68` und `sync_merge_recovery.rs:37` nicht (B5-05).
- Zeile „Konfliktfenster, Zusammenführung, Versionswiederherstellung“ (`plan.md:903`) sagt „während eines Auftrags
  abgelehnt“; das gilt nur, solange eine Marke liegt – ohne Dienst nicht vor dem ersten Projektlauf (B5-02).
- Zeile „Laufkennzeichen“ (`plan.md:901`) gilt nur bei Verzweigung vor `job.rs:31` (B5-07 (2)).

Fehlende Zeilen:
- Wiederaufnahme unterbrochener Zusammenführungen in Projektläufen (Schutz des Pfads durch den Lauf,
  `merge_resume.rs:62-64`; B5-06).
- Laufkennzeichen-Erneuerung durch den Aufseher (`job_supervisor.rs:142-153`) bei Projektläufen (B5-07 (1)).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

Prüfung der in Fassung 5 neuen oder geänderten Mechanismen:
- **Laufmarker vor dem Lesen, Antwort nach dem Lauf (C4 `plan.md:372-387`):** die Reihenfolgebegründung ist für
  Läufe über `run_project_job` korrekt, unter der Voraussetzung frischer Lesevorgänge (B5-08). Lücken: Wege ohne
  Marker (B5-01, B5-02), unlesbarer Zustand (B5-03), Uhr und Schlaf (B5-04).
- **Reihenfolge Zustand → Marken unter der Store-Sperre (`plan.md:353-364`):** schließt das Entfernen einer frischen
  Marke `hub` aus (geräteweite Sperre `store.rs:209-216`; Takt liest unter der Sperre neu, 60-s-Regel). Folgen:
  N5-01, N5-02, N5-03; Haltedauer der Sperre gegen Hook-Zeitgrenze (B5-07 (5)).
- **Bestätigung ohne Dienst (`plan.md:416-420`):** korrekt; das Hauptgerät bestätigt nur nach freier Paarsperre bei
  gesetzter Marke.
- **`frozen_skip` (`plan.md:421-429`):** korrekt (siehe Abschnitt 1, B4-04).
- **`acquire_for_reading` (`plan.md:430-434`):** für `preview.rs:70`, `recorded_paths.rs:25`, `merge_resume.rs:17`
  korrekt; für `preview.rs:279` falsch (B5-01, P1); zwei Stellen fehlen (B5-05).
- **Antwortdatei mit Lesen-Ändern-Schreiben (`plan.md:533-540`):** keine verlorenen Felder; Folgenummer gleich/größer
  (B5-08).
- **`fixed`/`keep` (`plan.md:296-306`):** korrekt; Schichtregel gewahrt; ältere Fassung lässt `fixed` über `ignore`
  ebenfalls aus.
- **Keine verschachtelten Arbeitsordner (`plan.md:251-253`):** korrekt.
- **Unterbrochenes `both` (`plan.md:601-607`):** Wiederaufnahme unvollständig (B5-06).
- **`tool_use_id` → `session_id` (`plan.md:625-635`):** Mechanismus folgerichtig; Quelle für PreToolUse offen (B5-09).
- **`Activity.project_runs`, Verbinden im Beenden (`plan.md:729-733`):** korrekt.
- **Codex-Hash (`plan.md:660-663`):** stimmt mit `hook_install.rs:217-261` überein.
- **`run_project_job` mit `held`, 600-s-Wartezeit (`plan.md:509-522`):** korrekt für Projektsperre und Paarsperre;
  Vertragsrest B5-07.

Datenverlust: Einfrieren umgehbar mit stillem Überschreiben der Fassung der Gegenseite (nur über die Versionierung
von 30 Tagen zurückholbar) über die Vorschau-Einzelaktion (B5-01), über Einzeldatei-Wege und Nutzer-Setups mit
gleichen Wurzeln ohne Dienst (B5-02) und über Läufe bei unlesbarem Zustand (B5-03); im Grenzfall Uhrabweichung
oder Schlaf (B5-04). Dauerhaft vom Abgleich ausgenommener Pfad ohne Meldung nach unterbrochenem `both` (B5-06, kein
Verlust, aber stille Abweichung). Sicherheit: keine neue Lücke; ein weiterer Schreiber in der Freigabe des
Hauptgeräts kann die Antwortdatei löschen und so „ohne Antwort“ herbeiführen, kann aber nach C8 (`plan.md:709-711`)
ohnehin Dateien im Ordner ändern (dokumentiertes Restrisiko). Nebenläufigkeit: B5-07 (Kennzeichen, Store-Sperre),
N5-02, N5-03.

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- Genaue Dateien: M1, M2, M3, M5, M6, M7, M8, M9, M10, M11, M12 benannt. Für M4 fehlen je nach Entscheidung:
  `gui/src/app/os/shared/sync_manual_run.rs:68` bzw. `sync_manual_project.rs` und
  `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs` (B5-05); bei B5-02 Variante (a) die Aufrufer der
  Einzeldatei-Wege `gui/src/app/core/bisync_conflicts.rs`, `gui/src/app/os/shared/sync_merge_task.rs`,
  `gui/src/app/os/shared/sync_versions_task.rs`, `gui/src/app/core/preview_core.rs`,
  `mobile/src/mobile/os/shared/domains/sync_conflicts.rs`, `mobile/src/mobile/os/shared/domains/sync_versions.rs`
  oder die Port-Dateien in `core/src/ports.rs`; die Datei mit `pending_merge_relatives` (`merge_resume.rs`) für die
  lesende Sperre. Die Zeilenzahlen in D „Dateigrößen“ stimmen mit `wc -l` überein (alle 21 geprüft).
- Prüfbare Abnahmesignale: für jeden Meilenstein vorhanden. Fehlende Fälle: B5-01 (Vorschau-Einzelaktion eingefroren),
  B5-02 (Einzeldatei-Weg ohne Dienst), B5-03 (unlesbarer Zustand → kein Lauf), B5-04 (Uhr von X vor), B5-05
  (Desktop-Lauf während X einfriert ≠ Fehler), B5-06 (Wiederaufnahme `both`), B5-07 (Kennzeichen eines
  Dienst-Projektlaufs wird erneuert und gelöscht), B5-08 (gleiche Folgenummer ohne Meldung), B5-09 (aufgezeichnete
  PreToolUse-Eingabe), N5-01 (Stop und Schreiben in `Submitting`), N5-02 (Kennungswechsel bei Auftrag des
  Hauptgeräts), N5-03 (`start` und `submit` auf X binnen 10 s).
- Vertrag D: es fehlen `started` in `run_project_job` (B5-07), die lesende Variante mit Wartezeit (B5-01), die
  Zustände `Submitting`/`waiting_for_hub` und der Freeze-Zustand „Hauptgerät nicht erreichbar“ (N5-01), das Ergebnis
  „Zustand von X nicht lesbar“ in `ProjectRunReport`/`SubmitReport` (B5-03).

## 7. Bedingung für „approved“

B5-01, B5-02 und B5-03 sind im Plan behoben (Entscheidung mit tragfähiger Begründung, Dateien, Suite-Fälle).
Die P2-Befunde B5-04 bis B5-09 und N5-01 bis N5-03 werden eingearbeitet oder als Auflagen mit Grund benannt
(Auflage = vor Tor 2 umzusetzen oder als Grenze zu dokumentieren).
