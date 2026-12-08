# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 6

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 6, 1127 Zeilen laut `wc -l`), `auftrag.md`, das Protokoll
`vier-augen-plan-review-5.md` (Runde 5, vollständig) in diesem Ordner, `AGENTS.md` (Fassung aus dem Sitzungskontext
dieses Prüfers; die Datei wurde nicht zusätzlich mit einem Werkzeug geöffnet), das Modul
`native/crates/engine/src/project/` (gelesen: `mod.rs`, `core/mod.rs`, `os/mod.rs`, `core/types.rs:100-241`,
`core/policy.rs`, `os/shared/store.rs:1-60`, `:190-240`; nur gezählt, nicht gelesen: `core/types.rs:1-99`,
`core/locator.rs`, `core/merge.rs`, `core/rules.rs`, `core/policy_tests.rs`, `os/shared/cache.rs`,
`os/shared/shared_files.rs`, `os/shared/shared_files_tests.rs`, `os/shared/store_tests.rs`) und die vom Plan zitierten
Bestandsstellen (Liste unten). `vier-augen-plan-review-4.md` wurde nicht gelesen (kein Rückbezug nötig). Quellstand:
`main` bei `9856e813` plus die ungespeicherten Änderungen laut `git status` zu Sitzungsbeginn (`docs/refs/INDEX.md` und
`native/crates/engine/src/lib.rs` geändert; `docs/plaene/2026-12-08-project-sync/`,
`docs/refs/project-sync-vorbilder-2026-12-08.md` und `native/crates/engine/src/project/` neu). `plan.md:N` = Zeile N der
Datei `plan.md`; Pfade im Code relativ zu `native/crates/`. Der Prüfer hat nur diese Datei geschrieben, keinen
Produktcode und keinen Plan geändert, nichts gebaut, nichts kompiliert, nichts getestet, keinen Commit angelegt, keinen
Unteragenten gestartet.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht; laut Auftrag wurde kein Lader der
„Arbeitsweise“ ausgeführt. Angewendete Standards: Konkretheit, Belegpflicht mit Datei:Zeile, Kennzeichnung von
Annahmen. Externe Dienste wurden nicht aufgerufen; die über Context7 belegten Aussagen (Codex-Quelltext: U21
`plan.md:853`, U24 `plan.md:856`, `plan.md:520-524`, `:741-746`; Claude-Code-Doku zu `tool_use_id`: `plan.md:695-697`)
sind **nicht** nachgeprüft; bewertet ist nur, ob der Plan sie folgerichtig nutzt.

Gelesene Bestandsstellen (zitierte Stelle mit Umfeld): `transfer/src/bisync/os/shared/pair_lock.rs` (ganz),
`merge_resume.rs` (ganz), `recorded_paths.rs` (ganz), `preview.rs:40-110`, `:230-292`, `orchestration.rs:10-45`,
`:180-235`, `resolve.rs:95-130`, `merge_recorded.rs:140-155`, `backend_identity_migration.rs:1-130`;
`transfer/src/syncjobs/os/shared/job_state_classify.rs:52-70`; `mobile/src/mobile/os/shared/domains/
sync_merge_recovery.rs` (ganz), `sync_attempt.rs:19-75`; `gui/src/app/os/shared/sync_manual_run.rs:40-110`, `:190-205`,
`:432-465`; `engine/src/daemon/os/shared/job.rs:12-136`, `:200-220`, `job_supervisor.rs:138-205`, `:323-395`,
`own_writes.rs:1-5`, `auto_update.rs` (ganz), `run_loop_stop.rs` (ganz); `engine/src/share/core/backend.rs:160-215`,
`peer_request.rs:255-310`; `cli/src/cli/hook_install.rs:25-60`, `:100-170`, `cli/src/cli/hook.rs:55-125`,
`cli/src/cli/mcp/call_mark.rs:1-25`.

Gezielte Suchen (alle mit dem Grund, aus dem sie nötig waren):
1. `rg -n "PairLock::acquire|PairLock::acquire_wait|&PairLock|pair_lock_id\(" --type rust` über `native/crates/`
   (ohne `_tests.rs`) – um alle Nehmer der Paarsperre und alle Funktionen zu finden, die eine `PairLock` als Nachweis
   annehmen (Prüfung von „jeder schreibende Nehmer … mit Markenprüfung“, `plan.md:386-389`, und U11 `plan.md:843`).
   Treffer und Einordnung in Abschnitt 5.2.
2. `grep -n "Laufmarker|lebt|running|no_answer|ohne Antwort|Starting|60 s"` in `plan.md` – Reste von Fassung 5.
3. `grep -n` nach Zeilen in den zitierten Dateien `sync_attempt.rs`, `sync_manual_run.rs`, `job.rs`, `hook.rs`,
   `hook_install.rs`, `preview.rs` (genaue Zeilenangaben).
4. `grep -n "last_verify|verify_cursor|host_cursor"` über `engine/src/daemon/os/shared/*.rs` – um zu prüfen, ob die
   Schrittfolge von `run_project_job` (`plan.md:564-575`) alle Schritte von `run_for` enthält. Treffer: `due.rs:195`,
   `job.rs:71`, `:87`, `:88`, `job_triggers.rs:94`, `:100`, `run_loop.rs:216`; gelesen nur `job.rs`.
5. `grep -n "ShareHost|share_host|host\b|ipc_host"` in `engine/src/daemon/os/shared/run_loop.rs` – um die Annahme
   des Plans „Hauptgerät erreichbar, Dienst läuft nicht“ (`plan.md:415-417`, `:993`) zu prüfen.
6. `wc -l` der 17 in D „Dateigrößen“ neu genannten Dateien (alle stimmen mit `plan.md:1089-1111` überein).
7. `grep -n` nach `TIMEOUT_SECONDS`/`onFailure` in `cli/src/cli/hook_install.rs`, nach `fn lock` in
   `engine/src/project/os/shared/store.rs` und `grep -rn "fn protect_pending_spelled"` in
   `transfer/src/bisync/os/shared/` (Treffer `orchestration_plan.rs:292`, nicht gelesen) – genaue Zeilen für B6-03,
   Abschnitt 5.3 und N6-01.

Abweichungen vom Lesebereich, offen benannt: `transfer/src/bisync/os/shared/replica.rs:1-80` (vom Plan nicht zitiert;
gelesen, weil `preview.rs:73` dort hinein ruft, um zu prüfen, ob die Vorschau-Planung Dateien in die Ordner schreibt);
`transfer/src/bisync/os/shared/single_recorded.rs:1-60` (Treffer von Suche 1); `backend_identity_migration.rs:1-45`
(außerhalb des Umfelds von `:86-92`); `run_loop.rs:88`, `:90`, `:115` (Treffer von Suche 5 außerhalb des Umfelds der
zitierten `:148`/`:275`). Nicht geprüft, weil außerhalb des Lesebereichs: ob außer dem Hintergrunddienst ein weiterer
Prozess (Desktop, CLI, MCP-Server) einen Share-Host betreibt; ob Prozesse ohne Hintergrunddienst (Hook, MCP-Server,
CLI, Desktop) `share://`-Orte über einen eigenen Knoten oder über den Dienst öffnen; die Wirkung von `last_verify`
(`run_loop.rs:216`, `due.rs:195`); ob se-`write` den Stand der Zieldatei prüft (`cli/src/cli/mcp/file_write.rs`); ob
das Auto-Update laufende Desktop-Prozesse neu startet; die Kotlin-Dateien aus M10.

**Urteil: revisions**

Zählung: P0 = 0, P1 = 1 (B6-01), P2 = 8 (B6-02, B6-03, B6-04, B6-05, N6-01, N6-02, N6-03, N6-04).

## 1. Stand der Befunde aus Runde 5

| Befund | Stand | Grund und Beleg |
|---|---|---|
| B5-01 `preview.rs:279` schreibt | behoben | Lesend nur noch `preview.rs:70` (Variante `acquire_for_reading_wait`), `recorded_paths.rs:25`, `merge_resume.rs:17`, `sync_manual_run.rs:68`, `sync_merge_recovery.rs:37` (`plan.md:463-473`); `preview.rs:279` ausdrücklich schreibend mit Markenprüfung (`:474-477`); letzter Satz „Prüfung in der Paarsperre“ korrigiert (`:351-353`); U26 `:858`; Matrix `:992`; D `:1079-1080`; M4-Fall „„Datei synchronisieren“ auf dem Paar → „Eingefroren: …“, Dateien unverändert“ (`:1119`). Am Code: `apply_preview_action` `transfer/src/bisync/os/shared/preview.rs:237`, Sperre `:279`, Schreiben über `single_recorded::apply_one` `:281-290`; die Planung nimmt die Sperre mit `acquire_wait(&id, Default::default(), cancel)` (`:70`, Wartezeit 0). Folgebefund N6-01 (lesende Sperre ist typgleich mit der schreibenden). |
| B5-02 schreibende Wege außerhalb von `run_project_job` | teilweise | Regel (b) eingearbeitet: X schreibt während eines Auftrags nur nach `confirmed` (`plan.md:407-426`); bestätigt wird nur nach Marke und frei vorgefundener Paarsperre, das gilt für jeden schreibenden Nehmer (`:383-390`); `unconfirmed` sperrt (`:415-417`); Laufmarker entfällt (`:390`); Matrix `:993`; M4-Fälle `:1119`. Für ein Hauptgerät, das X erreichen **und** von X erreicht werden kann, trägt die Begründung (Abschnitt 5.1). Offen → B6-01 (P1): die Ausnahme `hub_unreachable` (`:418-420`) trifft genau den Anlassfall von B5-02 „Hauptgerät ohne Dienst“, weil der Share-Host im Dienst läuft (`engine/src/daemon/os/shared/run_loop.rs:88`, `:115`). Hinweis: Vorschlag (b) aus Runde 5 enthielt dieselbe Einschränkung („solange die Antwortdatei lesbar ist“, `vier-augen-plan-review-5.md:123`); der Beleg zum Share-Host war in Runde 5 nicht geprüft. |
| B5-03 unlesbarer Zustand von X | behoben | Schritt 2 `plan.md:433-437`: Lauf nur nach gültigem Lesen in diesem Vorgang; Zeitgrenze, Übertragungsfehler, ungültige Signatur, kleinere Folgenummer, „fehlt nach gültigem Lesen“ → kein Lauf, `Cancelled`; die 30-s-Überspringliste gilt hier nicht (`:431-432`); Schritt 5 „nicht lesbar → keine Antwort, X bleibt gesperrt“ (`:443-445`); C5 `:597-599`; D `member_state::read_fresh` mit `Valid { seq, frozen } \| Missing { ever_valid } \| Unreadable` (`:1075-1076`); M2-Fall `:1117`, M4-Fall `:1119`. Folgebefunde: C5 nennt die Ausnahme „nie gültig gelesen“ nicht (N6-02 Nr. 2); Wiederholung je Durchgang ohne Rückstellung (B6-05 (3)); Wiederbeitritt (B6-04 (2)). |
| B5-04 Uhren bei `lebt` | behoben | Laufmarker entfällt (`plan.md:390`); die Bestätigung stützt sich auf die Dateisperre, die ein schlafender Halter weiter hält (das Betriebssystem gibt sie erst beim Ende des Halters frei, `transfer/src/bisync/os/shared/pair_lock.rs:4-6`). Lebenszeichen uhrunabhängig (`plan.md:824-827`); M4-Fall „Uhr von X 5 min vor“ (`:1119`). |
| B5-05 zwei lesende Nehmer fehlen | behoben | `plan.md:471-473` mit Grund; Rückgabe `PairLock`, damit `pending_merge_relatives` sie annimmt (`:465-466`, `merge_resume.rs:65-71`); U26 `:858`; Matrix `:992`; M4-Dateien und Fall „Desktop-Lauf … nicht `Failed`“ (`:1119`). Am Code: beide Stellen lesen nur (`gui/src/app/os/shared/sync_manual_run.rs:62-90`, `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:30-49`). |
| B5-06 unterbrochenes `both` | behoben | `plan.md:663-674`; Schritt in `run_project_job` (`:573-575`); Feld `conflicts` der Antwortdatei (`:596`); M4-Fall (`:1119`). Am Code: `pending_merge_for_key` `merge_resume.rs:9-60`; Ablehnung abweichender Eingaben `merge_recorded.rs:145-152`; „The repeat uses the exact stored bytes“ `sync_merge_recovery.rs:71`. Folgebefund N6-02 Nr. 6 (gespeicherte Art `Write`). |
| B5-07 Vertrag `run_project_job` | teilweise | Behoben: `started` vom Aufrufer und `Heartbeat::Own` (`plan.md:556-564`); vollständige Verzweigung vor `job.rs:31` in `run_from_daemon` (`:454-462`, D `:1071-1072`); `own_writes::forget`/`Observer`/`succeeded` (`:569-573`); Ausgang der 10-s-Wartezeit `pending` (`:439-440`); nur lokale Schritte unter der Store-Sperre, Wartegrenze 5 s (`:379-382`). Offen → B6-05: Verzweigungsort Android/Desktop gegen „bestehende Erneuerung“; `last_verify`/`verify_cursor`; Wiederholung bei „nicht lesbar“. |
| B5-08 Frische, Zwischenspeicher, Folgenummer | behoben | `plan.md:407-411`: direktes `open_read`; der Beleg trägt: `open_read` → `open_reader` → je Aufruf eine Anfrage `FsRequest::Read` (`engine/src/share/core/backend.rs:189-191`, `peer_request.rs:284-292`). Zwischenspeicher an die Folgenummer gebunden, bei `start` verworfen (`:405`, `:410-411`); Folgenummer größer/gleich/kleiner (`:599-601`); M2-Fall `:1117`. Folgebefund B6-03: im Hook (ein Prozess je Werkzeugaufruf) hat ein 5-s-Zwischenspeicher ohne Ablage keine Wirkung. |
| B5-09 `tool_use_id` in PreToolUse | behoben | Zuordnung im PostToolUse (`plan.md:691-711`); Beleg trägt: `cli/src/cli/mcp/call_mark.rs:8-9` („hands the same id to a `PostToolUse` hook as `tool_use_id`“), Auswertung `cli/src/cli/hook.rs:105-113`. Der Ablauf ist folgerichtig: `project_guard` legt `calls/<tool_use_id>.json` vor der Werkzeugantwort an, PostToolUse folgt der Antwort; Matcher der synchronen Gruppe `:704`; M7-Fall mit Testeingabe nach dem Doku-Beispiel `:1122`. |
| N5-01 Zustände | behoben | `plan.md:354-361`: `Idle`, `Active`, `Submitting` (Schreibregel und Stop wie `Active`, Fortsetzung nach Abbruch), `Submitted`, `Conflicts { paths, waiting_for_hub }`, kein `Starting`; Einfrierstände; D `:1046-1047`; M1 `:1116`; C6 `:715-720`. Restpunkte: Schreibregel in `Submitted`, `start` in `Submitted`/`Conflicts` (B6-04 (1), (4)); Einfrierstand der Paare in `Submitting` (N6-02 Nr. 10). |
| N5-02 Umzug der Marke `hub` | behoben | Ausnahme Umzug durch den Takt bei `Active` (`plan.md:377-378`); eigener `Active` → kein Lauf (`:446-448`); M4-Fall (`:1119`). Für Mitgliedsmarken fehlt die Rücknahme von `confirmed` beim Kennungswechsel (B6-02 (3)). |
| N5-03 Entfernen der Marke `member-<X>` | behoben | Folgenummer-Regel unter der Sperre ohne Wartefrist (`plan.md:370-374`); Schritt 4 entfernt vor dem Lauf (`:441-442`); M4-Fälle „Takt-Lesung mit kleinerer Folgenummer entfernt keine Marke `member-<X>`“ und „`start` und `submit` auf X binnen 10 s → übertragen“ (`:1119`). Folgebefund: „n gleich → nichts ändern“ heilt eine fehlende Marke nicht (B6-02 (1)). |

## 2. Neue Befunde

### P1

**B6-01 (P1) – Die Ausnahme `hub_unreachable` öffnet den Anlassfall von B5-02 wieder: ein Hauptgerät ohne Dienst hat
keinen Share-Host, X schreibt, während Prozesse des Hauptgeräts in seine Arbeitsordner schreiben.**
Planabschnitt: C4 „Regel auf Mitglied X“ (`plan.md:407-426`, besonders `:415-424`), „Wer bestätigt“ (`plan.md:398-402`),
C9 „Abhängigkeit vom Dienst“ (`plan.md:822-827`), Matrix „Bestätigung des Einfrierens“ (`plan.md:993`), M4-Fälle
(`plan.md:1119`: „Hauptgerät ohne Dienst, X startet → `unconfirmed`; `project status` auf dem Hauptgerät → Marke und
`confirmed`“, „Desktop-Lauf ohne Dienst, nach dem X einfriert → … danach `confirmed`“), Tabelle Runde 5 Zeile B5-02
(`plan.md:973`).
Beleg: Der Hintergrunddienst betreibt den Share-Host des Geräts: `engine/src/daemon/os/shared/run_loop.rs:88`
(`ShareHost::new(generation)`), `:115` (`live::serve(&share_host)`); beim Beenden zieht er ihn zurück
(`run_loop_stop.rs:11`, `:18` `share_host.shutdown_lan()`); das Auto-Update fragt ihn ab (`auto_update.rs:5`, `:30`).
Annahme (außerhalb des Lesebereichs, nicht geprüft): kein anderer Prozess des Hauptgeräts (Desktop, CLI, MCP-Server)
betreibt einen Share-Host, solange der Dienst nicht läuft. Unter dieser Annahme gilt:
1. Läuft auf dem Hauptgerät kein Dienst, scheitert jeder Leseversuch von X an der Antwortdatei; X setzt nach
   `plan.md:418-419` `hub_unreachable` und schreibt.
2. Der Plan setzt zugleich voraus, dass Prozesse des Hauptgeräts **ohne** Dienst die Share-Orte der Mitglieder öffnen:
   `status` und `write_check` lesen ohne Dienst die Zustände der Mitglieder (`plan.md:398-401`), ein Desktop-Lauf ohne
   Dienst gleicht mit X ab (M4 `plan.md:1119`). Dann können auf dem Hauptgerät ohne Dienst alle schreibenden Nehmer,
   die den Zustand von X nicht lesen, in die Arbeitsordner von X schreiben, solange keine Marke liegt: Konfliktfenster
   (`transfer/src/bisync/os/shared/resolve.rs:111`), Zusammenführung (`merge_recorded.rs:72`),
   Versionswiederherstellung (`gui/src/app/os/shared/sync_versions_task.rs:73`,
   `mobile/src/mobile/os/shared/domains/sync_versions.rs:103`), „Datei synchronisieren“ (`preview.rs:279`) und
   Nutzer-Setups mit denselben beiden Wurzeln über Desktop „Jetzt“. Die Marke setzt ohne Dienst erst das nächste
   `run_project_job`, `status` oder `write_check` auf dem Hauptgerät (`plan.md:398-401`, `:438`) – das Zeitfenster ist
   unbegrenzt.
3. Der benannte Restfall (`plan.md:419-420`: „das Hauptgerät erreicht X, X aber das Hauptgerät nicht, und ein vor dem
   Einfrieren begonnener Nehmer schreibt bis zu seinem Ende“) ist zweifach zu eng: die Lage „Hauptgerät erreicht X, X
   das Hauptgerät nicht“ ist der gewöhnliche Betriebsfall „Hauptgerät ohne Dienst“, und es schreiben nicht nur vor dem
   Einfrieren begonnene Nehmer, sondern jeder später begonnene Weg aus Nr. 2. Die Begründung `plan.md:422-424` („Damit
   schreibt X nur dann, wenn auf dem Hauptgerät kein Nehmer mehr in die Arbeitsordner von X schreiben kann – außer im
   benannten Restfall“) ist damit falsch.
4. Der Fall „Hauptgerät erreichbar, Dienst läuft nicht → `unconfirmed`“ (`plan.md:415-417`, Matrix `:993`, M4 `:1119`)
   tritt unter der Annahme nicht ein; die Suite mit lokalen Ordnern als Geräte (`plan.md:1119`, Ort `file`) zeigt ihn
   trotzdem grün. Der Hinweis „Dienst des Hauptgeräts: <Stand des Lebenszeichens>“ (`plan.md:416-417`, `:824-827`) und
   der Ausweg „dort `project status` ausführen“ (`:417`, `:425-426`) erreichen X ohne Share-Host des Hauptgeräts nie.
Trifft die Annahme nicht zu, oder können Prozesse ohne Dienst keine `share://`-Orte öffnen, entfällt der Datenverlustpfad;
dann sind die Fälle `plan.md:398-401` und M4 „Desktop-Lauf ohne Dienst“ bzw. „`project status` … → `confirmed`“ nicht
umsetzbar. Fehlendes Faktum: welche Prozesse einen Share-Host betreiben und welche Prozesse ohne Dienst `share://`-Orte
öffnen.
Folge: T4 („In dem Moment wird der lokale Stand … eingefroren“) ist im Betriebsfall „Hauptgerät ohne Dienst“ verletzt;
der Ablauf aus B3-02 („gelesen, ersetzt, aus dem alten Stand zurückgeschrieben“) überschreibt still die Fassung der
Gegenseite (nur über die Versionierung von 30 Tagen zurückholbar).
Verlangte Änderung:
1. Faktum im Plan mit Datei:Zeile belegen (Share-Host je Prozess; Öffnen von `share://` ohne Dienst).
2. „Erreichbar“ festlegen: jede Antwort des Share-Hosts des Hauptgeräts (auch „nicht gefunden“, „kein Zugriff“,
   „Freigabe nicht sichtbar“) gilt als erreichbar; nur Verbindungsfehler und Zeitgrenze gelten als nicht erreichbar.
3. Eine Regel wählen, die „X erreicht das Hauptgerät nicht“ nicht als Beleg für „das Hauptgerät schreibt nicht in
   die Ordner von X“ nimmt. Jede der folgenden genügt: (a) der Share-Host von X lehnt während `Active` Schreib-,
   Umbenenn- und Löschanfragen des Hauptgeräts in die Arbeitsordner des Projekts ab (X erzwingt das Einfrieren selbst;
   dann trägt die Freiheit bei `hub_unreachable`; Freigaben bleiben unverändert, C8); oder (b) jeder schreibende Weg
   auf einem Mitgliedspaar außerhalb des Dienstes (Konfliktfenster, Zusammenführung, Versionswiederherstellung,
   „Datei synchronisieren“, Desktop- und Android-Lauf eines Nutzer-Setups mit denselben Wurzeln) liest vorher den
   Zustand von X und setzt die Marke wie `run_project_job` Schritte 1–3 (Variante (a) aus B5-02, Ort: Aufrufer in
   `gui`/`mobile` oder ein Port nach `AGENTS.md` „native Rust architecture“); oder (c) `hub_unreachable` entfällt
   (X sperrt bis zur ersten Antwort) – mit der dokumentierten Folge, dass auf X ohne erreichbares Hauptgerät nicht
   gearbeitet werden kann.
4. Restfall und Begründung `plan.md:418-424`, Matrix `:993`, C9 `:822-827`, M4-Fälle und Doku an die gewählte Regel
   anpassen. Suite-Fälle: Hauptgerät ohne Share-Host, ein Prozess des Hauptgeräts löst einen Konflikt des Paars, während
   X eingefroren ist → bei (a) Ablehnung durch X, bei (b) „Eingefroren: …“, bei (c) X gesperrt; Hauptgerät antwortet
   „Freigabe nicht sichtbar“ → `unconfirmed`, nicht `hub_unreachable`.

### P2

**B6-02 (P2) – `confirmed` ist nicht an das Vorhandensein der Marke unter der aktuellen Kennung gebunden.**
Planabschnitt: C4 „Reihenfolge“ Marke `member-<X>` (`plan.md:370-374`), „Bestätigung“ (`plan.md:383-390`), „Wer
bestätigt“ (`plan.md:398-402`), „Kennung der Marke“ (`plan.md:320-327`), „Lauf eines Mitgliedspaars“ Schritt 3
(`plan.md:438-440`), C3 „Aufräumen“ (`plan.md:246-250`), C9 Takt (`plan.md:812-818`).
Beleg und Lücken:
1. Setzen sind zwei lokale Schritte „Zustand speichern und Marke setzen“ (`plan.md:371-372`). Bricht der Prozess
   zwischen beiden ab oder scheitert `freeze_marks::set` (E/A-Fehler), ist die Folgenummer n gespeichert, die Marke
   fehlt. Jede spätere Lesung mit n gilt als „gleich → nichts ändern“ (`:372`); Takt, `status`, `write_check` und
   Schritt 3 finden danach die Sperre frei und schreiben `confirmed` (`:399-401`, `:438-440`), ohne dass eine Marke
   liegt. Der Abgleich des Takts entfernt nur Marken ohne Grund (`:249-250`) und setzt keine fehlende. Folge: X schreibt
   (`confirmed`), während Einzeldatei-Wege und Nutzer-Setups mit denselben Wurzeln auf dem Hauptgerät ohne Marke in die
   Arbeitsordner von X schreiben (`PairLock::acquire` findet nichts, `pair_lock.rs:32-49`). Umgekehrt lässt ein Abbruch
   zwischen „Zustand (nicht eingefroren) speichern“ und „Marke entfernen“ die Marke liegen; ohne Dienst entfernt sie
   nur `cleanup`, bis dahin enden alle Läufe des Paars als „eingefroren“ und die Abgabe von X wird nicht übertragen.
2. Anlegen mit `create_new` (`plan.md:316`) scheitert bei vorhandener Datei mit `AlreadyExists` (zwei gleichzeitige
   Setzer, Marke eines vorigen Auftrags). Dass das als „gesetzt“ gilt, steht nicht im Plan.
3. Kennungswechsel einer Mitgliedsmarke (`plan.md:322-324`): die neue Marke wird gesetzt, die Antwort an X bleibt
   `confirmed` aus der alten Kennung. Die Versionswiederherstellung bildet die Kennung aus den aktuellen Endpunkten
   (`gui/src/app/os/shared/sync_versions_task.rs:64`, `:73`) und braucht keinen aufgezeichneten Lauf; zwischen
   Kennungswechsel und Takt-Durchgang (ohne Dienst: bis zum nächsten `status`) schreibt sie unter der neuen Kennung ohne
   Marke in den Ordner von X, während X `confirmed` hält. Läufe und Vorschau sind geschützt (die Identitätsmigration
   nimmt die alten Kennungen mit `PairLock::acquire`, `backend_identity_migration.rs:86-92`); Konfliktlösung und
   „Datei synchronisieren“ prüfen die Kennung des Zustands gegen die aktuellen Endpunkte und lehnen ab
   (`single_recorded.rs:15-26`).
4. Ob ein schon bestätigtes Paar in jedem Takt erneut mit `try_acquire_ignoring_freeze` geprüft wird und bei besetzter
   Sperre auf `pending` zurückfällt, legt `plan.md:398-401` nicht fest. Lesende Nehmer (`:463-473`) und abgelehnte
   schreibende Nehmer (sie halten die Sperre zwischen `try_lock` und Markenprüfung, `:331-334`) besetzen sie kurz;
   ohne Festlegung wechselt X grundlos zwischen erlaubt und gesperrt.
Verlangte Änderung: Invariante festschreiben: „`confirmed` für Folgenummer n nur, wenn `freeze_marks::reasons(<aktuelle
Kennung>)` die Marke enthält und die Sperre danach frei vorgefunden wurde; solange die Marke unter der aktuellen
Kennung liegt, bleibt `confirmed`; fehlt sie oder wechselt die Kennung, fällt die Antwort auf `pending` zurück, bis
unter der neuen Kennung bestätigt ist.“ Folgenummer-Regel um „n gleich → Marke an den gespeicherten Zustand angleichen
(setzen bzw. entfernen)“ ergänzen oder die Reihenfolge „Marke setzen, dann Zustand speichern“ (Entfernen: „Zustand
speichern, dann Marke entfernen“) festlegen; `AlreadyExists` = gesetzt. Das Restfenster aus Nr. 3 vor dem ersten
Takt-Durchgang nach dem Kennungswechsel als Grenze dokumentieren (oder durch B6-01 Regel (a) schließen). Suite-Fälle:
Zustand mit n gespeichert, Marke fehlt → nächster Durchgang setzt die Marke vor `confirmed`; Kennungswechsel bei
`confirmed` → Antwort `pending`; lesender Halter bei bestätigtem Paar → Antwort bleibt `confirmed`.

**B6-03 (P2) – Leseweg, Zeitgrenze und Zwischenspeicher der Schreibprüfung in Hook und MCP sind nicht festgelegt.**
Planabschnitt: C4 „Regel auf Mitglied X“ (`plan.md:407-412`, `:418-421`), „Wer bestätigt“ (`plan.md:398-401`),
„Reihenfolge“ letzter Punkt (`plan.md:379-382`), „Fehlerverhalten“ (`plan.md:509-514`), C2 „Erreichbarkeit“
(`plan.md:200-201`), D `write_check` und Hooks (`plan.md:1059-1066`).
Beleg: `se hook` läuft je Werkzeugaufruf als neuer Prozess, PreToolUse mit Matcher `*`
(`cli/src/cli/hook_install.rs:168`), Zeitgrenze 30 s (`:36-37`, Kommentar „it answers in milliseconds“) und
`onFailure: "block"` (`:113-134`). Die Regel auf X verlangt bei jeder Schreibprüfung während `Active` die Antwort des
Hauptgeräts über Share (`open_read` → je Aufruf `FsRequest::Read`, `engine/src/share/core/backend.rs:189-191`,
`peer_request.rs:284-292`; Verbindungsaufbau `self.node.open_stream_until`, `peer_request.rs:258`). Offen:
1. Zeitgrenze dieses Lesens in Hook und `project_guard` (C2 nennt 3 s nur für die Projektsicht, `plan.md:200-201`).
2. Wie ein Hook-Prozess Share erreicht (eigener Knoten je Aufruf oder über den Dienst von X) – fehlendes Faktum
   außerhalb des Lesebereichs.
3. Wo das 5-s-Ergebnis (`plan.md:410-411`) und der Vermerk „seit `start` schon einmal gelesen“ (`:418-421`) zwischen
   Hook-Prozessen liegen; M1 (`:1116`) und D (`:1043-1085`) nennen dafür kein Feld. Die 30-s-Überspringliste ist eine
   „Merkliste im Prozess“ (`:200-201`) und im Hook bei jedem Aufruf leer.
4. `write_check` auf dem Hauptgerät liest bei jedem Schreiben die Zustände aller Mitglieder über Share
   (`plan.md:398-401`, `:1059-1061`), je Mitglied bis 3 s: bei zehn nicht erreichbaren Mitgliedern 30 s allein für die
   Lesevorgänge, zuzüglich bis 5 s Wartezeit auf die Store-Sperre (`:380-381`).
Folge: (a) eine Überschreitung der 30 s sperrt über `onFailure: "block"` jedes Werkzeug der Sitzung – entgegen „der
Projektteil des Hooks scheitert nie“ (`plan.md:509-514`); (b) scheitert das Lesen im Hook regelmäßig (Verbindungsaufbau
länger als die Zeitgrenze), gilt auf X dauerhaft `hub_unreachable`, und die Sperre bis `confirmed` ist für die
Host-Werkzeuge `Write`, `Edit`, `MultiEdit`, `NotebookEdit`, `apply_patch` wirkungslos (verstärkt B6-01).
Verlangte Änderung: Der Takt des Dienstes von X holt die Antwortdatei ab und legt Ergebnis, Lesezeit und „erreichbar
ja/nein“ lokal unter `<AD>/projects/` ab; Hook und `project_guard` lesen nur diese lokale Ablage (ein direktes Lesen,
falls vorgesehen, höchstens 3 s; Gesamtbudget des Projektteils im Hook unter 10 s; Ausgang bei Überschreitung nach der
Regel „zuletzt gelesenes Ergebnis“). Ohne Dienst auf X gilt das nur, wenn belegt ist, dass X dann keinen Share-Host hat
(Faktum aus B6-01). `write_check` des Hauptgeräts bestätigt nur eigene Paare (Marken `hub`, lokal) und liest keine
Mitgliedszustände über Share. Felder in M1/D. Suite-Fälle: Hook-Aufruf bei blockierendem Share-Backend endet unter
10 s mit dem letzten Stand; `write_check` des Hauptgeräts mit zehn nicht erreichbaren Mitgliedern endet unter 10 s.

**B6-04 (P2) – Zustandsdatei von X: Anfragen werden überschrieben, Wiederbeitritt bleibt stehen, eine gelöschte Datei
hält das Paar an; `start` in `Submitted`/`Conflicts` und die Schreibregel in `Submitted` fehlen.**
Planabschnitt: C1 Folgenummern, Beitritt, `leave` (`plan.md:130-151`), C4 Schritt 2 (`plan.md:433-437`),
„Arbeitszustände“ (`plan.md:354-361`), „Schreibregeln“ (`plan.md:484-494`), C5 Antwortdatei (`plan.md:597-602`),
Mitglied X (`plan.md:603-610`), Lösen (`plan.md:650-651`).
Beleg und Lücken:
1. Abgabe- und Lösungsanfragen stehen in der einen Zustandsdatei `.se-project/state/<X>.json` (`plan.md:603`,
   `:650-651`); jedes Schreiben ersetzt sie mit neuer Folgenummer. Schreibt X eine zweite Anfrage oder `frozen: true`
   (nächstes `start`), bevor das Hauptgerät die erste gelesen hat (Takt alle 5 s; Hauptgerät nicht erreichbar beliebig
   lange), ist die erste verloren. Was `start` im Zustand `Submitted` tut (Ergebnis steht aus, `:608-609`), legt der
   Plan nicht fest. Folge: die Abgabe wird nicht ausgeführt, X erhält kein Ergebnis, übertragen wird erst mit der
   nächsten Abgabe (kein Datenverlust; T7 „Mit Beendigung des Arbeitsauftrags werden die Dateien wieder gesüngt“ in
   diesem Ablauf nicht erfüllt); eine zweite Lösungsanfrage verdrängt die erste.
2. Wiederbeitritt: `leave` schreibt `left: true` mit Folgenummer s (`plan.md:150`); `join` schreibt nur `member.json`
   (Folgenummer m > s, `:137-142`). Für die zuletzt verarbeitete Folgenummer nach `add_member` nennt der Plan zwei
   Regeln: „setzt sie … zurück“ (`:133-134`) und „auf die Folgenummer der gerade geprüften `member.json`“ (`:601-602`).
   Mit „auf m“ wird die liegengebliebene Zustandsdatei (s < m) verworfen, und nach `:433-435` („kleinere Folgenummer …
   → kein Lauf“) läuft das Paar nie, bis X `start` oder `submit` aufruft. Mit „zurücksetzen“ wird `left: true` angenommen
   und das Hauptgerät entfernt das eben hinzugefügte Mitglied beim nächsten Takt (`:150-151`). Gleiches nach
   `remove_member` ohne `leave` von X (dann ohne `left`, aber mit s < m).
3. Löscht ein anderer Schreiber in der Freigabe von X (C8, `plan.md:774-780`) die Zustandsdatei, gilt „Datei fehlt,
   nachdem schon eine gültige gelesen wurde → kein Lauf“ (`:433-435`) dauerhaft; X schreibt die Datei laut Plan nur bei
   `start`, `submit`, `resolve` und `leave`.
4. Die Schreibregeln (`plan.md:484-494`) kennen „aktiver Auftrag“ und „kein Auftrag“; `Submitted` ist keinem zugeordnet.
   `start` im Zustand `Conflicts` ist nicht geregelt (eine Lösungsanfrage läuft danach nur nach einem frischen Lauf, der
   bei eingefrorenem X ausfällt, `plan.md:650-652`).
Verlangte Änderung: Die Zustandsdatei trägt alle offenen Anfragen mit eigener Kennung, bis die Antwortdatei sie
quittiert; `start` in `Submitted` wartet auf das Ergebnis oder lehnt mit „Abgabe läuft noch – Ergebnis abwarten“ ab;
`join` schreibt eine frische Zustandsdatei (`frozen: false`, Folgenummer größer als die von `member.json`); eine Regel
für `add_member` (C1 und C5 gleich); der Takt von X schreibt seine Zustandsdatei neu, wenn sie fehlt oder ungültig ist;
Schreibregel in `Submitted` (Vorschlag: wie „kein Auftrag“) und `start` in `Conflicts` festlegen. Suite-Fälle: `submit`
und sofort `start` auf X → Abgabe ausgeführt oder `start` abgelehnt; `leave`, erneuter `join` und `add_member` → Lauf;
gelöschte Zustandsdatei → nach dem nächsten Takt von X wieder Lauf.

**B6-05 (P2) – Restlücken im Vertrag von `run_project_job` (Folge von B5-07).**
Planabschnitt: C5 „Lauf mit Konfliktliste und Läuferkennung“ (`plan.md:554-587`), C4 Schritt 2 (`plan.md:433-435`),
„Eingefrorene Setups im Hintergrund“ (`plan.md:454-462`), D „Dateigrößen“ (`plan.md:1099-1102`), M4-Dateien
(`plan.md:1119`), Matrix „Laufkennzeichen-Erneuerung“ (`plan.md:997`).
Beleg und Lücken:
1. Android: M4 verzweigt Projekt-Setups „vor dem Kennzeichen `:31`“ (`plan.md:1119`). In
   `mobile/src/mobile/os/shared/domains/sync_attempt.rs` liegen Kennzeichen (`:38-45`) und Erneuerung (Faden
   `android-sync-mark`, `:52-67`, Erneuerung `:63`) beide im selben `acquire` (`:19`) nach `:31`. C5 sagt dagegen,
   Android gebe den Wert, „mit dem ihre bestehende Erneuerung arbeitet (`sync_attempt.rs:63`)“ (`plan.md:560-561`) –
   nach der Verzweigung gibt es diese Erneuerung nicht. Desktop: Kennzeichen in `execute`
   (`gui/src/app/os/shared/sync_manual_run.rs:180`, `:203`), Erneuerung `:432-465`; der Ort der Verzweigung
   (`plan.md:1101-1102`, „Verzweigung“ in M4) ist nicht genannt. Folge: entweder kein `alive` (nach 180 s „nicht
   laufend“, `transfer/src/syncjobs/os/shared/job_state.rs:21`, `:89`) oder ein Kennzeichen vor der Projektsperre
   (widerspricht `plan.md:534`, `:583-585`).
2. `run_for` bestimmt vor dem Lauf `host_cursor` (`engine/src/daemon/os/shared/job.rs:71`) und schreibt nach einem
   erfolgreichen Lauf mit Ursache `Verify`, `Startup` oder `CatchUp` `last_verify` und `verify_cursor` (`job.rs:79-91`).
   Die Schrittfolge `plan.md:564-575` enthält das nicht; `run_from_daemon` verzweigt vor diesen Zeilen
   (`plan.md:454-456`). Annahme (Wirkung nicht gelesen, `run_loop.rs:216`, `due.rs:195`): `last_verify` steuert die
   Planung von Prüfläufen; ohne Aktualisierung stieße der Dienst Prüfläufe verwalteter Setups wiederholt an.
3. „Zustand von X nicht lesbar“ ist `Cancelled` ohne Rückstellung (`plan.md:434-435`); ein `Cancelled` gilt dem Aufseher
   als „nicht gelaufen“ und der Auslöser bleibt (`vier-augen-plan-review-5.md:58`, dort `job_supervisor.rs:218`,
   `realtime.rs:101-106`). Je Paar eines nicht erreichbaren Mitglieds folgt damit je Durchgang der Hauptschleife ein
   Fadenstart mit einem Share-Lesen bis 3 s (die 30-s-Liste gilt ausdrücklich nicht, `plan.md:431-432`). Ob Status und
   Protokollzeile je Versuch geschrieben werden, ist nicht festgelegt (für „eingefroren“: einmal beim Übergang,
   `plan.md:459-460`). Heute endet ein nicht erreichbarer Ort im Dienst als `Failed` (Beispiel
   `FailureKind::Unreachable`, `job.rs:130-134`); dass darauf eine Rückstellung folgt, stützt sich auf Runde 5
   (`vier-augen-plan-review-5.md:180-181`, `job_state_policy.rs:53-57`, hier nicht erneut gelesen).
Verlangte Änderung: Desktop und Android verzweigen vor ihrem Kennzeichen und übergeben `Heartbeat::Own` (oder der Plan
nennt den Verzweigungsort nach Kennzeichen und Erneuerung und lässt `run_project_job` für diese Läufer kein eigenes
Kennzeichen schreiben, mit angepasster Begründung `plan.md:583-585`); `host_cursor`, `last_verify` und `verify_cursor`
in die Schrittfolge aufnehmen oder das Weglassen begründen; für „nicht lesbar“: Status einmal beim Übergang, keine
Protokollzeile je Versuch, Mindestabstand zwischen Versuchen (z. B. 30-s-Liste im Dienst oder Rückstellung ohne
Fehlerzählung). Matrix `plan.md:997` und M4-Fälle entsprechend.

**N6-01 (P2) – Lesende Sperre und Probe-Sperren sind vom Typ `PairLock` und damit Schreibnachweise.**
Planabschnitt: C4 „Lesende Nehmer“ (`plan.md:463-466`), „Prüfung in der Paarsperre“ (`plan.md:335-337`), D
(`plan.md:1078-1080`).
Beleg: `acquire_for_reading` liefert „eine gewöhnliche `PairLock`“ (`plan.md:465-466`); offen ist der Rückgabetyp von
`try_acquire_ignoring_freeze` und `acquire_ignoring_freeze_wait`. Schreibende Funktionen nehmen `&PairLock` als
Nachweis der gehaltenen Sperre (Suche 1): `transfer/src/bisync/os/shared/single_recorded.rs:47` (`apply_one`),
`version_restore.rs:14`, `versions.rs:185`, `:208`, `:221`, `version_ops.rs:36`, `:141`, `:150`, `:158`, `:170`,
`replica_state.rs:38`, `:46`, `resolve.rs:163`, `backend_identity_migration.rs:13`. Ein Aufrufer mit lesender oder
Probe-Sperre kann damit ohne Markenprüfung schreiben; der Compiler verhindert es nicht. Heute schreibt keiner der fünf
lesenden Nehmer in Nutzerordner (geprüft: `sync_manual_run.rs:62-90`, `sync_merge_recovery.rs:30-49`,
`merge_resume.rs:9-60`, `recorded_paths.rs:17-49`; die Vorschau-Planung `preview.rs:66-107` schreibt nur
Zustandsdaten über `migrate`/`import`, `backend_identity_migration.rs:95-114`, und legt keine Kennungsdateien an,
`replica::identify(…, false)` `preview.rs:73`).
Folge: Die Zusage „nur rein lesende Nehmer nehmen sie ohne Markenprüfung“ (`plan.md:353`) hängt allein an der Sorgfalt
späterer Aufrufer.
Änderung: eigener Typ (z. B. `PairReadLock`, `PairProbe`) ohne Umwandlung in `PairLock`; `pending_merge_relatives` und
`orchestration_plan::protect_pending_spelled` (`preview.rs:100-107`) nehmen beide Arten; oder ein Modusfeld, das jede
schreibende Funktion prüft (Ablehnung „lesende Sperre“). Test: Schreibfunktion mit lesender Sperre → Fehler bzw. nicht
übersetzbar.

**N6-02 (P2) – Widersprüche und Reste in Fassung 6.**
1. M2 (`plan.md:1117`) nennt die Antwortdatei „mit `answer`/`running`/`result`/`conflicts`“; C5 (`plan.md:594-596`) kennt
   nur `answer`, `result`, `conflicts`; `running` stammt aus dem entfallenen Laufmarker (`plan.md:390`). Änderung:
   `running` in M2 streichen.
2. C5 `plan.md:597-599` („kein Lauf des Paars startet“) nennt die Ausnahme aus C4 `plan.md:435-437` („Datei fehlt und es
   wurde nie eine gültige gelesen → weiter wie ‚nicht eingefroren‘“) nicht. Änderung: Ausnahme in C5 aufnehmen.
3. „Marke `hub`: entfernen nur `submit`, `leave` des Hauptgeräts sowie Takt und `cleanup`“ (`plan.md:375-377`) – es
   fehlen `remove_member` (`plan.md:149`) und das Entfernen der alten Marke nach dem Umzug (`plan.md:323-324`, `:378`).
4. C1 `plan.md:133-134` und C5 `plan.md:601-602` regeln die Folgenummer nach `add_member` verschieden (Folge B6-04 (2)).
5. Matrix `plan.md:1001` „für Projekt-Paare während eines Auftrags abgelehnt“ gilt erst ab dem Setzen der Marke; vorher
   laufen diese Wege, und X ist gesperrt (`plan.md:391-397`). Änderung: „ab dem Setzen der Marke abgelehnt; davor ist X
   bis `confirmed` gesperrt“.
6. C5 `plan.md:663-674` nennt jede unterbrochene Zusammenführung „unterbrochenes ‚beide behalten‘“ und lässt sie mit
   `resolve both` wiederholen. Gespeichert sein kann auch eine Zusammenführung der Art `Write` aus Desktop oder Android
   (`RecordedMergeChoice::Write`, `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:67-70`); dann ist der Text
   falsch, und `resolve both` wiederholte eine andere Wahl als angefragt. Änderung: Bezeichnung nach der gespeicherten
   Wahl; bei `Write` wiederholt `resolve` mit den gespeicherten Bytes unabhängig von `this`/`other`/`both` oder lehnt mit
   Hinweis auf die Wiederaufnahme im Konfliktfenster ab.
7. „Grenzen des Einfrierens“ (`plan.md:478-483`) nennt `se cp`, nicht aber das unmittelbare Schreiben über `share://`
   mit den se-Schreibwerkzeugen (CLI und MCP auf dem Hauptgerät) in den Arbeitsordner eines Mitglieds; auch diese Wege
   nehmen keine Paarsperre. Änderung: Grenze ergänzen.
8. `start` meldet bei besetzter Paarsperre „Lauf von <Setup> läuft“ (`plan.md:439-440`, `:450-452`); Halter kann auch
   ein lesender Nehmer sein (Vorschau-Planung, Liste offener Zusammenführungen, `plan.md:467-473`). Änderung: Ursache
   „Paarsperre belegt“ oder Art des Halters.
9. Nicht dokumentiert: „Hauptgerät nach `start` einmal erreicht, vor der Bestätigung nicht mehr erreichbar“ → X bleibt
   bis zur Rückkehr gesperrt (`plan.md:421`); Ausweg `submit` und neues `start`. Änderung: Grenze in C4 und Doku.
10. Einfrierstand der Paare im Zustand `Submitting` (Marken `hub` schon entfernt, `plan.md:368-369`) ist nicht
    festgelegt; damit ist offen, ob „Schreibregel wie `Active`“ (`plan.md:355`) Schreiben im Arbeitsordner während der
    Abgabeläufe erlaubt (`confirmed` bleibt stehen) oder sperrt. Änderung: festlegen und begründen.

**N6-03 (P2) – Prozesse älterer Fassung auf dem Hauptgerät fehlen in der Matrix.**
Matrix „Ältere se-Fassung auf einem Gerät“ (`plan.md:1026`) betrachtet nur Mitglieder. Ein Prozess des Hauptgeräts, der
vor dem Update der Fassung mit Project Sync gestartet wurde (Desktop, Android-App), kennt keine Marken:
`PairLock::acquire` der alten Fassung prüft nichts (`pair_lock.rs:32-49`), sein Desktop „Jetzt“ hat keinen
Projektzweig. Er liest die verwalteten Setups aus `sync/jobs/` (unbekannte Schlüssel werden ignoriert, U4
`plan.md:836`) und schreibt in die Arbeitsordner eines bestätigt eingefrorenen Mitglieds. Annahme, nicht geprüft: das
Auto-Update startet laufende Desktop-Prozesse nicht neu. Änderung: Matrixzeile mit Grenze („nach dem Update alle
se-Prozesse neu starten“, Hinweis in `create`/`status`) oder eine Prüfung, die alte Prozesse erkennt, falls der Bestand
das erlaubt.

**N6-04 (P2) – Dateien, die ein Halter vor der Bestätigung ersetzt, werden dem Agenten nach `confirmed` nicht gemeldet.**
Planabschnitt: C4 „Unbestätigt“ (`plan.md:391-397`), „Mitglied X startet“ (`plan.md:403-406`), „Hauptgerät startet“
(`plan.md:449-453`), D `StartReport` (`plan.md:1056`).
Beleg: Der Hinweis „danach betroffene Dateien neu lesen“ steht nur in der Ablehnung eines Schreibversuchs
(`plan.md:396-397`). Wartet `start` auf X (bis 60 s) oder auf dem Hauptgerät (bis 120 s) einen Halter ab und meldet
danach `confirmed`, erfährt der Agent nicht, dass der Halter Dateien ersetzt hat, die er vor `start` gelesen hat.
Annahme (nicht geprüft, `cli/src/cli/mcp/file_write.rs` außerhalb des Lesebereichs): se-`write` ersetzt die Zieldatei
ohne Prüfung des zuvor gelesenen Stands. Folge: Ablauf B3-02 nach `confirmed`.
Änderung: `StartReport` bzw. die Antwort nennt, ob vor der Bestätigung ein Halter abgewartet wurde, mit „vor dem Ändern
neu lesen“ (bei Läufen die übertragenen Pfade aus dem `Outcome`); M4-Fall.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt | Hauptgerät, Direktkontakte, Zustimmung, signierte Projektdateien; gegenüber Runde 5 nur die Folgenummer nach `add_member` uneinheitlich (N6-02 Nr. 4, B6-04 (2)). |
| T2 | C2 | erfüllt | Unverändert gegenüber Runde 5: Vereinigung, „gleich einmal“, Transparenz je Befehl, Erreichbarkeit, Maskenschutz (`plan.md:171-216`). |
| T3 | C3 | erfüllt | Unverändert: eingebaute Ausschlüsse, `!`-Wiedereinschluss, `src`-Ausnahme, `fixed` vor `keep` in Walk und Echtzeit-Filter, keine Verschachtelung (`plan.md:218-307`). |
| T4 | C4 | teilweise | Ziel und Grund Pflicht (`plan.md:310`); Reihenfolge Zustand → Marken unter der Store-Sperre (`:362-382`); Bestätigung über Marke und freie Paarsperre für jeden schreibenden Nehmer (`:383-390`); X schreibt erst nach `confirmed` (`:407-426`). Einfrieren umgehbar im Betriebsfall „Hauptgerät ohne Dienst“ über `hub_unreachable` (B6-01, P1); `confirmed` ohne Marke nach Abbruch oder Kennungswechsel (B6-02); alte Prozesse auf dem Hauptgerät (N6-03); ersetzte, zuvor gelesene Dateien (N6-04). |
| T5 | C2, C9 | erfüllt | Unverändert: feste Lebensdauer, Aufräumen ohne Leser, Grenze dokumentiert (`plan.md:205-216`, `:819-821`). |
| T6 | C4 | erfüllt mit Befund | Ablehnung außerhalb der Arbeitsordner in MCP und Host-Hooks (`plan.md:484-508`). Zeitbudget des Hooks bei Share-Lesen offen; Überschreitung sperrt jedes Werkzeug (B6-03). |
| T7 | C5, C4 | erfüllt mit Befund | `submit`, Konfliktrückgabe, `this`/`other`/`both`, Sicherheitsstopps, unterbrochenes `both` (B5-06 behoben). Überschriebene Anfragen und Wiederbeitritt (B6-04); Art `Write` einer unterbrochenen Zusammenführung (N6-02 Nr. 6); Vertragsrest (B6-05). |
| T8 | C6 | erfüllt | Stop-Hook mit beteiligten Sitzungen, Zuordnung im PostToolUse belegt (B5-09), `Submitting` hält fest, `Submitted` und `waiting_for_hub` frei (`plan.md:715-720`). Ein Agent auf X in `Active`/`unconfirmed` hat Auswege: `wait` (`:723-725`), `submit` (`Submitted`, `:719`), Grenze von 8 Blockaden (`:726-728`). |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, kein Checkout, kein Ghost-Dateisystem (`plan.md:310-313`). |
| T10 | C7 | erfüllt | Unverändert: alle Oberflächen, begründete Ausnahmen (`plan.md:750-767`). |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync-Walk, Host-Walk, Paarsperre, Laufklassifikation, Hintergrundläufe eingefrorener
Projekt-Setups, Auto-Update und Beenden, Pause und Laufzustand, Laufkennzeichen (`RunMark`), Einzeldatei-Wege neben
Projektläufen, Sync-Setups (Datei), Bearbeiten und Entfernen verwalteter Setups, Sicherheitsstopps, Sync-Läufe,
überschneidende Nutzer-Setups, Echtzeit-Auslöser, Arbeitsordner-Liste, Maskensperre und Host-Einstellungen,
Ortsauflösung, CLI/MCP-Auflösung, MCP-Maskenschutz, VFS-Scheme, Mount/Ordnerwähler, Daemon, MCP-Schreibwerkzeuge,
verwaltete Hook-Installation, MCP-Serveranweisungen, Share-Freigaben, Projektdateien, Dateien der Nutzer,
ausgeschlossene Inhalte, Lesecache, Android als Mitglied, Plattformen.

Falsch oder unvollständig:
- „Lesende Nehmer der Paarsperre“ (`plan.md:992`): Einordnung jetzt richtig (B5-01, B5-05); die Zusage hängt an der
  Typgleichheit von lesender und schreibender Sperre (N6-01).
- „Bestätigung des Einfrierens und Antworten“ (`plan.md:993`): der Fall „Hauptgerät ohne Dienst, X startet →
  `unconfirmed`“ tritt bei Share-Host im Dienst nicht ein; „Hauptgerät seit `start` nie erreichbar → Schreiben erlaubt“
  deckt dann den Fall ab, in dem Prozesse des Hauptgeräts in die Ordner von X schreiben (B6-01).
- „Laufkennzeichen-Erneuerung und eigene Schreibvorgänge“ (`plan.md:997`): „Desktop und Android erneuern selbst“ gilt
  nicht, wenn Android vor `sync_attempt.rs:31` verzweigt (B6-05 (1)).
- „Konfliktfenster, Zusammenführung, Versionswiederherstellung“ (`plan.md:1001`): Ablehnung erst ab der Marke
  (N6-02 Nr. 5).
- „Hooks“ (`plan.md:1019`): kein Schutz gegen Überschreiten der 30 s durch Share-Lesen im Hook (B6-03).
- „Ältere se-Fassung auf einem Gerät“ (`plan.md:1026`): nur Mitglieder betrachtet (N6-03).

Fehlende Zeilen:
- Prüfläufe (`Verify`, `Startup`, `CatchUp`) verwalteter Setups: `last_verify`/`verify_cursor` (`job.rs:79-91`;
  B6-05 (2)).
- Wiederholung eines Mitgliedspaars bei unlesbarem Zustand je Durchgang (heute: `Failed`, laut Runde 5 mit Rückstellung; B6-05 (3)).
- Wiederbeitritt eines Mitglieds nach `leave` bzw. `remove_member` (B6-04 (2)).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

### 5.1 Begründung der Regel „X schreibt erst nach `confirmed`“
Die Kette `plan.md:383-390`, `:422-424` lautet: Marke liegt → Hauptgerät findet die Paarsperre danach frei → jeder
spätere Nehmer mit Markenprüfung sieht die Marke, jeder frühere hat geendet → `confirmed` → X schreibt. Sie trägt unter
fünf Voraussetzungen; geprüft:
1. Jeder schreibende Nehmer des Paars nimmt die Sperre mit Markenprüfung – im Bestand erfüllt (5.2); nicht erzwungen
   (N6-01).
2. Die Marke liegt bei der Bestätigung – nicht festgelegt (B6-02 (1), (2)).
3. Marke und schreibender Nehmer verwenden dieselbe Kennung – für Läufe und Einzeldatei-Wege mit aufgezeichnetem
   Zustand erfüllt (Migration nimmt alte Kennungen mit Markenprüfung, `backend_identity_migration.rs:86-92`;
   `validate_state` lehnt fremde Kennungen ab, `single_recorded.rs:15-26`); offen für die Versionswiederherstellung beim
   Kennungswechsel (B6-02 (3)). M4-Fall „Kennung der Marke … gleich der Kennung des Laufs“ (`plan.md:1119`) vorhanden.
4. X liest `confirmed` frisch und zur Folgenummer des Auftrags – erfüllt (B5-08); im Hook ohne Ablage offen (B6-03).
5. Ohne `confirmed` schreibt X nicht – durchbrochen durch `hub_unreachable` (B6-01).

### 5.2 Schreibende Nehmer ohne Markenprüfung (Suche 1)
- Mit Markenprüfung nach dem Plan (`PairLock::acquire`/`acquire_wait`): Lauf `orchestration.rs:194` (Dienst, Desktop,
  Android, Ad-hoc-Abgleich), Konfliktlösung `resolve.rs:111`, Zusammenführung `merge_recorded.rs:72`, „Datei
  synchronisieren“ `preview.rs:279`, Versionen `gui/src/app/os/shared/sync_versions_task.rs:73` und
  `mobile/src/mobile/os/shared/domains/sync_versions.rs:103`, einfacher Sync `transfer/src/sync/os/shared/sync_run.rs:20`,
  alte Kennungen in Lauf und Vorschau `backend_identity_migration.rs:91`, Tresor-Vergleich
  `engine/src/vault/os/shared/compare_actions.rs:301`, `:320` (Tresor-Paare haben andere Kennungen), Einhängepunkt-Speicher
  `snapshot_mounts.rs:75` (Kennung aus `token(…)`, kein Paar).
- Ohne Markenprüfung, lesend (Plan `:463-473`): `preview.rs:70`, `recorded_paths.rs:25`, `merge_resume.rs:17`,
  `sync_manual_run.rs:68`, `sync_merge_recovery.rs:37` – alle ohne Schreiben in Nutzerordner (N6-01, Beleg dort).
- Ohne Markenprüfung, Proben: `try_acquire_ignoring_freeze`, `acquire_ignoring_freeze_wait` (`plan.md:335-337`) – nur
  Projektmodul, kein Schreiben vorgesehen; Typ offen (N6-01).
- Testcode: `version_provider_policy.rs:250`, `merge_task_fixture.rs:37`, `sync_reliability_task_fixture.rs:211`.
- U11 (`plan.md:843`) nennt `backend_identity_migration.rs:91`, `compare_actions.rs:301`, `:320` und
  `snapshot_mounts.rs:75` nicht; ohne Folge für die Regel (alle mit Markenprüfung), nur Vollständigkeit.
- Schreiber ohne Paarsperre: Ad-hoc-Abgleich und Nutzer-Setups mit anderen Wurzeln, `se cp` (dokumentiert,
  `plan.md:478-483`), unmittelbares Schreiben über `share://` mit se-Schreibwerkzeugen (nicht dokumentiert,
  N6-02 Nr. 7), Prozesse älterer Fassung (N6-03).
Ergebnis: Im Bestand gibt es keinen schreibenden Nehmer der Paarsperre, der nach dem Plan ohne Markenprüfung bliebe.

### 5.3 Folgenummer-Regel beim Setzen und Entfernen von `member-<X>`
Die Regel `plan.md:370-374` verhindert, dass ein Leser mit älterem Stand eine frische Marke entfernt (Vergleich unter der
geräteweiten Sperre, Prozess-Mutex plus Dateisperre `engine/src/project/os/shared/store.rs:25`, `:209-223`). Lücken:
„n gleich → nichts ändern“ heilt eine nach Abbruch fehlende oder liegengebliebene Marke nicht (B6-02 (1)); `AlreadyExists`
(B6-02 (2)); Folgenummer nach `add_member` zweifach geregelt und Wiederbeitritt blockiert (B6-04 (2), N6-02 Nr. 4);
Anfragen gehen beim Überschreiben der Zustandsdatei verloren (B6-04 (1)).

### 5.4 Zeitraum vor `confirmed`
Vor `confirmed` kann das Hauptgerät in die Arbeitsordner von X schreiben (Halter aus der Zeit vor der Marke, Einzeldatei-
Wege bis zum Setzen der Marke); X sperrt in dieser Zeit `project_guard` und die Host-Schreibwerkzeuge (`plan.md:391-397`,
`:491-492`). Nicht gesperrt sind Shell- und Build-Befehle (dokumentiert, `plan.md:528-529`). Zuvor gelesene, in dieser
Zeit ersetzte Dateien meldet der Plan dem Agenten nur bei einem abgelehnten Schreibversuch (N6-04). Die Sperre auf X
setzt voraus, dass die Schreibprüfung im Hook die Antwort rechtzeitig liest (B6-03).

### 5.5 Abhängigkeit vom Dienst des Hauptgeräts
Der Dienst betreibt den Share-Host (`run_loop.rs:88`, `:115`). Damit hängt für X nicht nur die Bestätigung, sondern die
Erreichbarkeit des Hauptgeräts überhaupt am Dienst; „Hauptgerät erreichbar, Dienst läuft nicht“ (`plan.md:415-417`,
`:993`) und die Bestätigung über `status` ohne Dienst (`:398-401`) erreichen X nicht (B6-01). Ein pausierter Dienst
(`sync_enabled`/`permit_mutation` aus) hält den Takt-Faden an keiner Stelle an (`plan.md:803-807` steuert nur den
Lauf-Faden); Bestätigungen laufen weiter – richtig.

### 5.6 Ausnahme `hub_unreachable`
Für ein Hauptgerät, das auch X nicht erreicht (ausgeschaltetes Notebook), ist die Ausnahme sicher: ohne Verbindung
schreibt das Hauptgerät nicht in die Ordner von X. Unsicher ist sie für jede Lage, in der das Hauptgerät X erreicht,
X das Hauptgerät aber nicht; diese Lage ist mit „Hauptgerät ohne Dienst“ der gewöhnliche Fall (B6-01). Die Einordnung
„Leseversuch scheiterte“ unterscheidet nicht zwischen Verbindungsfehler und Fehlerantwort des Hosts (B6-01 Änderung 2).

### 5.7 Zusammenfassung
Datenverlust: stilles Überschreiben der Fassung der Gegenseite über `hub_unreachable` bei Hauptgerät ohne Dienst
(B6-01, P1); nach Abbruch zwischen Zustand und Marke oder beim Kennungswechsel (B6-02); durch Prozesse älterer Fassung
(N6-03); durch Schreiben aus vor der Bestätigung gelesenem Stand (N6-04). Sicherheit: keine neue Lücke; die Signaturen
(C1) schützen Anfragen und Antworten; ein weiterer Schreiber in der Freigabe von X kann die Zustandsdatei löschen und
das Paar anhalten (B6-04 (3), kein Datenverlust). Nebenläufigkeit: Zeitbudget im Hook (B6-03), überschriebene Anfragen
(B6-04 (1)), Wiederholung je Durchgang (B6-05 (3)).

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- Genaue Dateien: M1, M2, M3, M5, M6, M7, M8, M9, M10, M11, M12 benannt. Je nach Entscheidung zu B6-01 fehlen in M4: bei
  Regel (a) die Datei des Share-Hosts, die Schreibanfragen annimmt (Pfad außerhalb des Lesebereichs, nicht ermittelt);
  bei Regel (b) die Aufrufer `gui/src/app/core/bisync_conflicts.rs`, `gui/src/app/os/shared/sync_merge_task.rs`,
  `gui/src/app/os/shared/sync_versions_task.rs`, `gui/src/app/core/preview_core.rs`,
  `mobile/src/mobile/os/shared/domains/sync_conflicts.rs`, `mobile/src/mobile/os/shared/domains/sync_versions.rs` oder
  ein Port in `core/src/ports.rs`. Für B6-05 (1) fehlt die Angabe des Verzweigungsorts in `sync_manual_run.rs` und die
  Korrektur bei `sync_attempt.rs`. Für N6-01 die Typänderung in `transfer/src/bisync/os/shared/pair_lock.rs` und in
  den Annehmern (`merge_resume.rs`, `orchestration_plan.rs`). Die Zeilenzahlen in D „Dateigrößen“ stimmen mit `wc -l`
  überein (17 Dateien geprüft, Suche 6).
- Prüfbare Abnahmesignale: für jeden Meilenstein vorhanden. Fehlende Fälle: B6-01 (Hauptgerät ohne Share-Host,
  Konfliktlösung eines Prozesses des Hauptgeräts während X eingefroren; Fehlerantwort des Hosts → `unconfirmed`), B6-02
  (fehlende Marke bei gespeichertem n; Kennungswechsel bei `confirmed`; lesender Halter bei bestätigtem Paar), B6-03
  (Hook unter 10 s bei blockierendem Share-Backend; `write_check` mit zehn nicht erreichbaren Mitgliedern), B6-04
  (`submit` und sofort `start`; Wiederbeitritt; gelöschte Zustandsdatei), B6-05 (Android-/Desktop-Projektlauf länger
  als 180 s gilt als laufend; Prüflauf schreibt `last_verify`; „nicht lesbar“ ohne Protokollzeile je Versuch), N6-01
  (Schreibfunktion mit lesender Sperre), N6-04 (`StartReport` mit Hinweis nach abgewartetem Halter). Der vorhandene M4-Fall
  „Hauptgerät ohne Dienst, X startet → `unconfirmed`“ (`plan.md:1119`) prüft mit lokalen Ordnern als Geräte eine Lage,
  die es bei Share-Host im Dienst nicht gibt (B6-01 Nr. 4).
- Vertrag D: es fehlen die Ablage der Antwort und des Vermerks „seit `start` erreicht“ auf X samt Lesefunktion mit
  Erreichbarkeitseinordnung (B6-01, B6-03), der Typ der lesenden und der Probe-Sperre (N6-01), die Anfragekennungen in
  der Zustandsdatei (B6-04), der Hinweis in `StartReport` (N6-04); M2 nennt noch das Feld `running` (N6-02 Nr. 1).

## 7. Bedingung für „approved“

B6-01 ist im Plan behoben: das fehlende Faktum (Share-Host je Prozess, Öffnen von `share://` ohne Dienst) ist mit
Datei:Zeile belegt, „erreichbar“ ist festgelegt, eine Regel nach B6-01 Änderung 3 ist gewählt und begründet, Restfall,
Matrix, C9, Dateien in M4 und Suite-Fälle sind angepasst. Die P2-Befunde B6-02 bis B6-05 und N6-01 bis N6-04 werden
eingearbeitet oder als Auflagen mit Grund benannt (Auflage = vor Tor 2 umzusetzen oder als Grenze zu dokumentieren).
