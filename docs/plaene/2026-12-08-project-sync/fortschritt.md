# Project Sync – Fortschritt

Stand: 2026-12-08. Plan: `plan.md` (Fassung 8). Tor 1: Runde 7 `approved` (0 P0/P1, 8 P2 eingearbeitet).

## Meilensteine

| M | Stand | Commit | Abweichungen |
|---|---|---|---|
| M1 | umgesetzt (Kern: Typen, Arbeitszustand, Regeln über `KeepRules`, Schreibregeln, signierte Dateien); Übersetzungsprüfung lokal | `14a14a2c` | A-02, A-07 |
| M2 | umgesetzt (Speicher, Cache, signierte Projektdateien, Mitgliedszustand, Antwortdatei); Übersetzungsprüfung lokal | `14a14a2c` | A-08 |
| M3 | umgesetzt (Auftrag D: Ort `project://`, `Scheme::Project`, `ProjectViewBackend` mit Vereinigung, `@<Gerät>`, Abfragegrenze und Lesecache; `se ls`/`stat`/`cat` und MCP `list`/`stat`/`read` über die Sicht); Übersetzungsprüfung lokal | `5da014e9` | A-21 |
| M4 | umgesetzt (Sync-Schicht durch Auftrag B; Dienst: `env`, `jobs`, `freeze`, `pair_gate`, `work`, `start`, `submit`, `requests`, `member_reply`, `tick`, `service`, `run_lock`; Mitglieder und Aufräumen durch Auftrag E; Freigabeprüfung durch Auftrag F; Schutz im Share-Host durch Auftrag C; Lösen durch Auftrag G; Dienst-Fäden `project_tick`, `job_project`; Desktop- und Android-Zweig); Übersetzungsprüfung lokal für Linux und `x86_64-pc-windows-gnu` mit allen Zielen; keine Tests ausgeführt | `46433c85` (Sync-Schicht), `5da014e9` (Rest), `ce23fd01` (Aufrufnotizen C6) | A-03, A-04, A-09 bis A-20, A-22, A-23 |
| M5 | umgesetzt (Auftrag A: Setup-Felder `project`/`keep`/`fixed`, `KeepRules`, Walk, Host-Muster, Echtzeitfilter, Schutz verwalteter Setups; Änderungsstrom und Fingerabdruck durch den Hauptagenten) | `46433c85` | A-01, A-02, A-03, A-05, A-06 |
| M6 | umgesetzt (Auftrag H: Werkzeug `project` mit Anleitung, `project_guard` an allen MCP-Schreibstellen mit Hinweis `project_hint`, Arbeitswurzel `project://`, Aufrufnotizen für den Stop-Hook, Abschnitt in SKILL.md); Übersetzungsprüfung lokal | `358a2743` | A-24, A-25 |
| M7 | umgesetzt (Auftrag I: Stop-Hook, Projekt-PostToolUse-Gruppe, PreToolUse-Projektprüfung, Installation Claude/Codex auch verwaltet; Freigabe nach 8 Blockaden im Status durch den Hauptagenten); Übersetzungsprüfung lokal | `6de90904` | A-26, A-27 |
| M8 | umgesetzt (Auftrag J: `se project` mit 14 Unterbefehlen, Text und JSON); Übersetzungsprüfung lokal | `95282327` | A-28 |
| M9 | umgesetzt (Auftrag K: Fenster „Projekte“; Freigaben von Starten/Lösen an Engine und Android angeglichen durch den Hauptagenten); Übersetzungsprüfung lokal für Linux und `x86_64-pc-windows-gnu` | `c87110d9` | A-29 |
| M10 | umgesetzt (Auftrag L: Brückendomäne `project.*`, Ereignis `projects`, Seite „Projekte“; `CoreEvent.Projects` durch den Hauptagenten); Rust lokal übersetzt, Kotlin erst in der Suite | `626ac060` | A-30 |
| Nachtrag | umgesetzt („Projekt öffnen“ auf Desktop und Android, Auftrag P; Planlücken W-1 bis W-8 der Statusmeldungen, Auftrag Q; beide lokal übersetzt für Linux und `x86_64-pc-windows-gnu`) | `28197c19`, `49e6ccdf` | A-31 bis A-38 |
| M11 | in Arbeit (Suite `native/test-project-sync-task.py` mit `.github/workflows/project-sync-task.yml` `1b2235e3`; Doku `docs/oberflaechen/project-sync.md`, INDEX, ARCHITEKTUR, TODO; Graph-Auffrischung nicht möglich: `graphify` für diesen Nutzer nicht installiert) | `1b2235e3` | – |
| M12 | offen | – | – |

## Abweichungen vom Plan (`A-01..`) für Tor 2

- **A-01 (M1/M5, Regeldarstellung im Setup):** Plan C3 „Darstellung im Setup“ nennt `keep` als Liste der
  Wiedereinschlüsse. Zwei getrennte Listen `ignore`/`keep` können den Vorrang der Projektregeln vor den eingebauten
  Regeln (C3 „Semantik“, M1-Fall `src/gen/build/`) nicht ausdrücken. Umsetzung: `keep` ist eine geordnete Liste von
  Regelzeilen nach `ignore` (`!<glob>` schließt ein, `<glob>` schließt aus); je Ebene entscheidet der letzte Treffer
  der Folge `ignore`, `keep`; die tiefste Ebene mit Treffer gilt. Das Projektmodul schreibt eingebaute Ausschlüsse
  nach `ignore`, eingebaute Wiedereinschlüsse und alle Projektregeln in Reihenfolge nach `keep` und die
  Projekt-Ausschlüsse zusätzlich nach `ignore` (für ältere se-Fassungen, die `keep=` nicht kennen; das Duplikat
  steht immer vor seinem Zwilling in `keep` und entscheidet daher nie). Wirkung: dieselbe Semantik wie C3, eine
  Darstellung statt zwei.
- **A-02 (M1/M5, Bedeutung von `*`):** Plan C3 sagt „`*` trifft kein `/`“ (gitignore). Die Zeilen `ignore`, `keep`
  und `fixed` eines Setups werden mit derselben globset-Grundeinstellung übersetzt wie jede bestehende
  `ignore`-Zeile (`*` trifft auch `/`), und das Projektmodul entscheidet mit genau diesem Regelwerk
  (`syncjobs::JobIgnore::compile_lists`, `bisync::KeepRules`), damit Sicht und Abgleich nie verschieden
  entscheiden. Wirkung: nur Muster mit `*` zwischen zwei `/` weichen von gitignore ab (`docs/*.md` schließt auch
  `docs/a/b.md` aus); dokumentiert als Grenze in M11.
- **A-03 (M4/M5, Auslagerungen):** Plan M4 nennt `daemon/os/shared/job_tests.rs` und `mobile/…/sync_mirror.rs` als
  Auslagerungen. `job.rs` (490 Zeilen) und `sync_run.rs` (491 Zeilen) bleiben unter 500 Zeilen, weil die
  Filterbildung in `JobIgnore::walk_filter` wanderte; `pool_origin_tests.rs:51` liest `sync_run.rs` per
  `include_str!`. Auslagerung erst, wenn M4/M10 dort Code hinzufügt. Nachtrag M4: `job.rs` gab seine Tests an
  `job_tests.rs` und den Tresor-Versuch an `job_vault.rs` ab (458 Zeilen); `sync_run.rs` wuchs nicht (491 Zeilen),
  `sync_mirror.rs` entfällt.
- **A-04 (M4, Erkennung abgelehnter Schreibvorgänge):** Ein `FrozenPair` aus einem Schreibfehler eines Laufs erreicht
  `Outcome` nur als Text in `errors`; `orchestration::take_frozen_errors` erkennt ihn am Text („Eingefroren…“ am
  Anfang oder nach „: “) und setzt `Outcome.frozen`. Zusätzlich geändert außerhalb der Liste in Plan M4:
  `bisync/os/shared/replacement_recovery.rs` (`relatives`/`collect_owned` generisch über `PairHeld`).
- **A-05 (M5, betretener ausgeschlossener Ordner):** Ein ausgeschlossener Ordner, den eine verankerte `!`-Regel
  betritt (z. B. `node_modules` bei `!node_modules/pkg`), gilt im Walk als gewöhnlicher Ordner (kein
  `Filtered`-Auslass, sonst fiele der wieder eingeschlossene Inhalt aus dem Baum). Folge: Hat eine Seite nur
  ausgeschlossenen Inhalt darin, kann die andere einen leeren Ordner `node_modules` erhalten; der Echtzeitfilter
  lässt Ereignisse dieses Ordners selbst durch (gelegentlich ein zusätzlicher Lauf).
- **A-06 (M4, Meldung verwaister Setups):** `syncjobs::upsert`/`remove` erlauben ein verwaistes Projekt-Setup
  (Projektdatei fehlt) und schreiben „verwaistes Projekt-Setup …“ ins Dienstprotokoll statt in den Rückgabewert,
  damit die Signaturen der bestehenden Aufrufer bleiben. `save_managed`/`remove_managed` umgehen die Prüfung.
- **A-07 (M1, Regelgrenze):** höchstens 1000 Projektregeln (jede ergibt bis zu zwei Globs; `ignore` und `keep` eines
  Setups fassen je 4096 Zeilen); der Plan nennt keine Zahl.
- **A-08 (M2, Antwortdatei):** Das Hauptgerät hält den Inhalt jeder Antwortdatei in seinem Arbeitszustand
  (`WorkFile.replies`) und schreibt die signierte Datei daraus; Lesen-Ändern-Schreiben unter der Store-Sperre
  geschieht an dieser Kopie, nicht durch Zurücklesen der eigenen Datei aus dem Projektordner (eine fremd
  veränderte Datei kann so keinen Teil verdrängen).

- **A-09 (M4, Dateiaufteilung):** Zusätzlich zu den Dateien aus Plan M4 entstanden `project/os/shared/env.rs`
  (Schlüssel, Kontakte, Gerätename), `pair_gate.rs` (C4 Schritte 1–5 und Konfliktliste), `member_reply.rs`
  (Übernahme der Antwort beim Mitglied), `requests.rs` (Anfragen im Lauf-Faden), `start.rs`, `members_join.rs`,
  `members_place.rs`, `resolve_course.rs`, `daemon/os/shared/job_project_run.rs` und `job_vault.rs`, jeweils
  damit jede Datei unter 500 Zeilen bleibt.
- **A-10 (M4, eigener Zustand des Mitglieds):** `write_check` schreibt die eigene Zustandsdatei des Mitglieds nicht
  neu; das tun Takt und `status` (`tick::ensure_own_state`: fehlt die Datei oder ist ihre Signatur ungültig, wird
  sie neu veröffentlicht).
- **A-11 (M4, `StartReport`):** Feld `state` (Arbeitszustand) statt `status`.
- **A-12 (M4, neue Felder):** `WorkFile.conflicts` (Konfliktliste des Geräts), `WorkFile.hub_beat_seq` und
  `hub_beat_since_ms` (Lebenszeichen des Hauptgeräts mit eigener Uhr, C9), `RequestResult.waiting` (Anfrage bleibt
  offen, solange das Hauptgerät arbeitet oder pausiert), `PairFreeze.previous_lock_id` (Marke unter der alten
  Kennung bis zur Bestätigung unter der neuen).
- **A-13 (M4, verwaistes Setup):** Ein verwaltetes Setup ohne Projekteintrag läuft nicht; der Lauf endet als
  `Skipped` mit dem Hinweis `project cleanup`.
- **A-14 (M4, Ergebnisliste):** Ergebnisse älter als 7 Tage werden nicht gelöscht; die Liste hält höchstens 20
  Ergebnisse.
- **A-15 (M4, Laufkontext):** `ProjectRunContext` hat `lock_wait` (0 s oder 600 s) und `confirmed:
  Option<ProjectConfirmation>` (Art, Quelle, Ziel) statt `confirmed: bool`; `run_project_job_in` nimmt ein `Env`
  (Tests); `ProjectRunReport.run` (`RunHandle`) trägt das `bisync::Outcome` des Laufs zu Desktop und Android.
- **A-16 (M4, Ankündigung des Host-Tors):** `host_gate::announce` läuft in `write_heartbeat`, also zuerst in
  `run_loop.rs:87` vor `ShareHost::new` und danach mit jedem Herzschlag; kein zusätzlicher Aufruf nach
  `ShareHost::new`.
- **A-17 (M4, Signaturregel bei `resolve`):** Nach einer Ablehnung wegen geänderter verlierender Seite hat der
  frische Lauf die neuen Signaturen schon gespeichert; ein sofort wiederholtes `resolve` besteht die Regel ohne
  neue Abgabe.
- **A-18 (M4, Mitglieder während eines Auftrags):** `add_member`, `set_work_folders` und `set_rules` werden bei
  `Active` und `Submitting` abgelehnt; `remove_member` entfernt zusätzlich die Marke `hub` unter den Paarkennungen
  des Mitglieds und dessen Paare aus `work.pairs`/`work.lock_ids`.
- **A-19 (M4, Android):** Verzweigung in `Lease::acquire` (für Läufe von Projekt-Setups ein Halter ohne
  Laufkennzeichen über `Lease::unmarked`, 3 Zeilen) und am Anfang von `run_job`; Konfliktprüfung, Lösung und Zusammenführung
  eines Projekt-Setups behalten das Android-Kennzeichen. Ein Projektlauf meldet keinen Fortschritt je Datei, nur
  „Synchronisiere…“ und die Zusammenfassung.
- **A-20 (M4, Desktop):** Startet ein Projektlauf nicht, zeigt der Desktop bei belegter Projektsperre (`WouldBlock`)
  oder schon laufendem Setup den Besetzt-Hinweis gewöhnlicher Setups (Tor 2 R4-N-04); bei jedem anderen Fehler der
  Projektsperre (die Sperrdatei `<sync-daten>/locks/project-<id>.lock` lässt sich nicht öffnen oder sperren) und bei
  unlesbarem Zustand, verwaistem oder übersprungenem Setup „Sync nicht gestartet: <Text>“ als Fehlermeldung, beim
  Sperrfehler mit dem Text „Projektsperre: <Fehler>“ (Tor 2 R42-B-03; die Engine meldet nur `WouldBlock` als `Busy`,
  Android zeigt denselben Text mit der Fehlerart `sync_failed`), ein eingefrorenes Paar als Hinweis mit dem
  Text der Marke. Die Paarumgebung für Konfliktlösung und Zusammenführung wird nach dem Lauf neu geöffnet. Im
  Hintergrunddienst endet derselbe Sperrfehler (nicht `WouldBlock`) als Fehlschlag: der Dienst lässt das Setup danach
  300 s lang nicht erneut laufen (`job_supervisor.rs` `finish`), ein Nachhollauf meldet den Fehlschlag, der
  Job-Zustand des Setups trägt keinen Eintrag; das Protokoll des Dienstes nennt die Ursache nicht (der Nachhollauf
  protokolliert nur die Zahl der Läufe), sie zeigt erst ein Desktop-„Jetzt“ oder ein Android-Lauf desselben Setups
  („Sync nicht gestartet: Projektsperre: <Fehler>“) (Tor 2 R43-N-01, R44-N-01).
- **A-21 (M3, Sicht nur zum Lesen):** Nur `se ls`/`stat`/`cat` und MCP `list`/`stat`/`read` öffnen in einem
  Projektordner die Projektsicht (`Access::View`); `grep`, `search`, Kopieren und Schreiben bleiben lokal
  (`Access::Plain`). `storage/src/vfs/core/dispatch.rs` (`VAULT_PREFIXES`) bleibt unverändert.
- **A-22 (M4, Freigabeprüfung):** Leser zählen nur bei Freigaben, die den ganzen Projektordner enthalten. Seit Tor 2
  Runde 2 warnt `check_hub` je Mitglied ohne angenommenen Grant oder ohne Sicht der Freigabe (A-47).
- **A-23 (M4, Lösen per Anfrage):** Der Lauf-Faden führt eine Lösungsanfrage über
  `resolve::member_request_result` aus; ein Ergebnis `waiting` lässt die Anfrage offen (wann sie läuft: A-52). Ein
  Android-Hauptgerät ohne „Zugriff auf alle Dateien“ führt Anfragen der Mitglieder nicht aus; es antwortet `waiting`
  mit „Abgabe wartet – Hauptgerät: Dateizugriff fehlt: Zugriff auf alle Dateien erlauben.“ (bei Lösungen „Lösung
  wartet – …“). Die Anfrage bleibt offen und läuft, sobald der Zugriff zurück ist (Tor 2 R22-N-04).

- **A-24 (M6, Wartezeiten im MCP-Aufruf):** `start`, `submit` und `resolve` laufen im Werkzeugaufruf bis zum Ende
  (`resolve` wartet bis 600 s auf die Paarsperre). Codex bricht Werkzeugaufrufe nach seiner Standardgrenze von
  60 s ab. Kein Job-Modell; Grenze in der Doku.
- **A-25 (M6, Grenzen der Schreibprüfung):** `shell` mit der Arbeitswurzel `project://` endet mit einem Fehler (die
  Wurzel leeren); ein teilweise angewendeter `apply_patch` endet als Fehler ohne Aufrufnotiz, die Sitzung gilt
  dann nicht als beteiligt; die Notiz von `replace undo` entsteht erst am Jobende und kann nach dem PostToolUse-Hook
  kommen (verwaist, nach 1 h entfernt).
- **A-26 (M7, Fehler im Schreibcheck des Hooks):** Ein `Err` aus der Schreibprüfung ergibt „keine Entscheidung“
  (Meldung auf stderr), keine Ablehnung (Plan C4/M7 „unlesbarer Projektzustand → Werkzeug erlaubt“).
- **A-27 (M7, doppelte Stop-Läufe):** Plugin- und verwalteter Hook laufen beide; die Antwort eines Stop-Ereignisses
  wird unter `<AD>/projects/stops/` 30 s lang einmal wiederholt, damit eine Kopie keine zweite Blockade zählt.
  Bestehende verwaltete Installationen gelten nach dem Update einmal als veraltet (ein Elevationsdialog).
- **A-28 (M8, CLI):** `folders` verlangt mindestens einen Wert; `rules` verlangt mindestens eine Regel oder
  `--clear`, das alle eigenen Regeln entfernt (seit `308faf40`, Tor 2 R3-N-08); so leert die CLI Regeln nur
  ausdrücklich und Arbeitsordner nie. `resolve` endet mit Code 1, wenn der Bericht `ok: false` meldet.
- **A-29 (M9, Desktop):** Starten in `Idle` und `Conflicts`, Lösen in `Idle` und `Conflicts` (wie Engine und
  Android); Lesecache und „Mitglied entfernen“ nur auf dem Hauptgerät, auch während eines Auftrags. Seit Tor 2
  R4-B-07 und R42-N-04 hält jede laufende Projektaktion das Schließen der App wie ein Sync-Lauf
  (`ProjectsUi::open_runs`): „Abbrechen und schließen“ bricht „Auftrag starten“, „Abgeben“ und „Konflikt lösen“ ab;
  die acht übrigen (Arbeitsordner, Regeln und Lesecache speichern, Mitglied hinzufügen und entfernen, Verlassen,
  Anlegen, Beitreten) haben kein Abbruchsignal und werden abgewartet, damit ein Prozessende sie nicht zwischen zwei
  Schritten beendet (ein gespeichertes Projekt ohne seine Sync-Setups). „Beitreten“ und „Mitglied hinzufügen“ an
  einem nicht erreichbaren Gerät halten das Schließen, bis der Hintergrund-Worker aufgibt (Versuche bis 45 s, der
  Aufruf wartet höchstens 75 s); nach 10 s bietet das Tor „Weiter warten“ und „Fenster offen lassen“ (Tor 2
  R43-N-02). „Abgeben“ ist in `Submitting` nur auf dem Hauptgerät und nur bei `submit_interrupted` freigegeben (A-49).
- **A-30 (M10, Android):** Ordnerangaben als Textfeld (kein Ordnerwähler); der Status eines Mitglieds wird nur auf
  Abruf gelesen (jede Abfrage ist eine Aufgabe).
- **A-31 (C2, „Projekt öffnen“, nach M10):** Desktop öffnet die zusammengeführte Sicht in einem neuen Tab
  (Sitzung mit Präfix `project://<ID>`), „Ordner öffnen“ den lokalen Projektordner; beide Knöpfe bleiben während
  einer laufenden Aktion bedienbar. Android: `project://` ist ein Ort der Dateien-Seite (`LocKind::Project`);
  die Seite „Projekte“ setzt `project://<ID>/` aus der Projektkennung ihrer Antwort zusammen, wie die
  Tresor-Seite `vault://` (Ausnahme von „Kotlin baut nie selbst Orte“, im Brückenvertrag §2 vermerkt).
  Commit `28197c19`.
- **A-32 (W-1, C3 „Sichtbarkeit“):** Mehrdeutige Build-Namen (`target`, `build`, `bin`, `obj`, `dist`) werden
  relativ zum Arbeitsordner beurteilt (vorher fälschlich relativ zum Projekt); jeder Eintrag in `ambiguous` trägt
  seine Regel „mit `!<regel>` einschließen“ (`!/<name>` oben, `!<a/b>` tiefer); Grenzen Tiefe 6 und 10 000 Einträge
  für alle Arbeitsordner zusammen, ein Abbruch steht in `warnings`. Desktop und Android zeigen je Eintrag eine Zeile.
- **A-33 (W-2, C3 „Aufräumen“):** `status` nennt verwaiste Setups und grundlose Marken in `warnings` statt in einem
  eigenen Feld; der Bericht nimmt die Paarkennungen aus der Arbeitsdatei und öffnet keine Share-Verbindung.
  Behoben: eine Marke mit unlesbarem Inhalt wurde als „unbekanntes Projekt“ entfernt, solange die Paarkennungen
  eines Projekts unbestimmbar waren; sie bleibt jetzt mit Hinweis.
- **A-34 (W-3, C9):** Der 60-s-Schritt des Mitglieds-Takts wiederholt die Freigabeprüfung C8; ins Protokoll kommt
  nur eine Änderung des Ergebnisses und „wieder vollständig“.
- **A-35 (W-4, N7-03 Nr. 9):** Jeder neue `start` eines Mitglieds zieht nicht quittierte Lösungsanfragen zurück
  (auch aus `Idle`, nicht nur aus `Conflicts`), meldet sie und schreibt je Anfrage ein Ergebnis `ok:false`; das
  Hauptgerät beantwortet eine Lösungsanfrage eines eingefrorenen Mitglieds mit „abgelehnt: eingefroren“.
- **A-36 (W-6, C1 B3-14):** „nicht verbunden: <Grund>“ bei fehlendem angenommenem Direktkontakt, Kontakt eines
  anderen Geräts, Projektsicht als Ort, fehlendem Ort des Hauptgeräts und Freigabelücke des selbst bedienten Paars.
  Grenze: ob dieses Gerät die Freigabe eines anderen Mitglieds Y sieht, prüft `status` nicht (das verlangte eine
  Share-Abfrage, N7-03 Nr. 2 schließt sie aus).
- **A-37 (W-7, N6-03):** Kein Erkennen älterer se-Prozesse; `start` und die Schreibprüfung nennen bei veraltetem
  Host-Tor bzw. fehlendem Dienst den Neustart aller se-Prozesse (Hintergrunddienst, Desktop-Fenster, `se mcp`,
  Android-App) (`policy::STALE_GATE`).
- **A-38 (W-5, C1):** `join` und `add_member` nehmen außer einem Share-Direkt-Ort auch einen lokalen absoluten Pfad
  an (Tests, direkt erreichbare Ordner, `members_place.rs` `Spot::Local`); die Identität bleibt geschützt, weil
  `member.json` auch dort vom Gerät des Kontakts stammen und mit dessen Schlüssel signiert sein muss.
- W-8 (C3, `ConflictMode::FileLevel`, Versionen 30 Tage) ist erfüllt: `SyncJob::new` setzt beides; der Test
  `project_managed_setups_follow_work_folders_members_and_rules` prüft es jetzt.

- **A-39 (Tor 2 R2-B-02, Folge von A-38):** `Spot::Local` bleibt in allen Bauten erlaubt (Tests der Engine,
  CLI und Oberflächen nutzen lokale Mitgliedsorte; ein Nutzer kann ein direkt erreichbares Laufwerk wählen). Folge,
  in `docs/oberflaechen/project-sync.md` „Grenzen aus Tor 2“ genannt: bei einem lokalen, UNC- oder Netzlaufwerksort
  schreibt das Hauptgerät am Share-Host des Mitglieds vorbei; das Einfrieren schützt nur gegen neue Läufe.
  `project status` des Hauptgeräts warnt für jedes solche Mitglied mit Name, Geräte-ID, Ort und Folge und nennt den
  Direktkontakt-Ort als Abhilfe (Tor 2 R2-B-02, `connection::local_locations`).
- **A-40 (Tor 2 R2-N-01, Folge von A-04):** Die Texterkennung „Eingefroren“ gilt für jedes Setup; ein eigenes
  Kennzeichen im Fehlereintrag verlangte eine Änderung des Fehlerwegs vom Share-Client bis `Outcome`, die über diese
  Nacharbeit hinausgeht.
- **A-41 (Tor 2 R2-N-02):** Vom Host abgelehnte gewöhnliche Setups enden `Cancelled` ohne Rückstellung (plan-konform
  nach B3-03/B7-04); dokumentiert, Last nicht bewertet.
- **A-42 (Tor 2 R2-N-03):** Ein unlesbarer Markenordner sperrt jede Paarsperre (sicherer Ausfall); dokumentiert.
- **A-43 (Tor 2 R2-N-05, Folge von A-18):** `remove_member` entfernt die Marke `hub` auch für Nutzer-Setups mit
  denselben Wurzeln; ein verwaister Job-Zustand nach einem Entfernen aus dem Takt ist möglich. `project cleanup`
  entfernt den Job-Zustand jeder verwalteten Setup-ID ohne Setup, `status` nennt ihn vorher (Tor 2 R22-N-02); ohne
  `project cleanup` übernimmt ein erneut hinzugefügtes Mitglied mit demselben Gerät und Ordner den alten Zustand
  (letztes Ergebnis, Fehlerserie, Wiederholungszeit, gespeicherter Sicherheitsstopp). Ein Zustand ohne gespeichertes
  Ergebnis wird nicht gefunden.
- **A-44 (Tor 2 R1-N-02 Nr. 2):** Ein unlesbarer Projekteintrag ist für das Host-Tor unbekannt; sein Ordner lässt sich
  aus der kaputten Datei nicht bestimmen. `status` jedes Projekts und `project cleanup` nennen den Eintrag zuerst
  unter ihren Aufräum-Funden, mit ungeschützten Arbeitsordnern und dem Rat, ihn vor `project cleanup` zu reparieren
  (Tor 2 R12-N-03); ein Lauf eines seiner Setups endet `Skipped` mit demselben Text statt mit „Setup verwaist
  (`project cleanup`)“, die Meldung zu einem nicht gefundenen Projektnamen nennt ihn (Tor 2 R13-N-03). `project
  list` zeigt unlesbare Einträge nicht: die Liste besteht aus Projektzusammenfassungen (Name, Rolle, Ziel), die ein
  unlesbarer Eintrag nicht liefert, und ein eigener Hinweis verlangte eine geänderte Ausgabe von CLI, MCP und Android
  `project.list`; diese Änderung ist in diesem Stand nicht gemacht (Entscheidung des Umfangs, Tor 2 R14-N-01).
- **A-45 (Tor 2 R1-N-05):** Ein abschließender `/` einer Projektregel heißt nicht „nur Ordner“; ebenso trifft jeder
  eingebaute Ausschluss eines Ordnernamens auch eine Datei dieses Namens. Begründung: Die Folge ist nur ein
  zusätzlicher Ausschluss – die Datei bleibt auf ihrem Gerät unverändert, nichts wird gelöscht oder überschrieben –,
  und `!<name>` nimmt sie zurück. Ein reines Ordnermuster verlangte andere Globs in allen drei Setup-Listen
  (`ignore`, `keep`, `fixed`); wie eine ältere se-Fassung ohne `keep=` und der Durchlauf am Host
  (`KeepRules::host_regexes`) ein Muster mit abschließendem `/` behandeln, ist nicht geprüft.
- **A-46 (Tor 2 R3-N-06):** Zeitfenster zwischen Schreibprüfung und Schreiben in MCP und Hook; dokumentiert, wie
  der Prüfer verlangt.
- **A-47 (Tor 2 R1-N-06, Folge von A-22), in Runde 2 behoben:** `check_hub` warnt je Mitglied ohne angenommenen
  Grant, mit gesperrtem oder neu zu bestätigendem Grant oder ohne Sicht einer Freigabe mit dem Projektordner, mit
  nächstem Schritt und Folge (`share_check::member_gaps`, Test
  `project_sync_task_hub_warns_about_members_without_access`).
- **A-48 (Tor-1-Auflage N7-03 Nr. 8, Tor 2 R2-B-01, R22-B-01):** `status` und die Schreibprüfung bilden die
  Paarkennung nicht selbst aus den Endpunkten neu (jede Schreibprüfung müsste dafür beide Endpunkte jedes Paars
  auflösen). Neu gebildet wird sie im Takt des Hintergrunddienstes für jedes Mitglied, dessen Zustand der Durchgang
  gültig gelesen hat, in jedem Durchgang (alle 5 s), während der eigene Auftrag läuft oder das Mitglied arbeitet,
  sonst im 60-s-Schritt (Tor 2 R23-B-01: das Auflösen öffnet den Ort des Mitglieds, bei einem nicht erreichbaren
  Gerät bis 45 s, deshalb nur nach gültigem Lesen; die Arbeitsdatei wird nur bei geänderter Kennung geschrieben),
  in einem beitretenden `start` (`follow_lock_ids`) und außerhalb eines
  Auftrags in jedem Lauf eines verwalteten Setups (`job_project_run.rs` schreibt `lock_ids` vor dem Mitgliedstor);
  während des eigenen Auftrags endet jeder Lauf vorher (`own_order_text`). `status`, Schreibprüfung und Takt folgen
  einer geänderten Kennung in `lock_ids`: das Paar fällt auf `pending` und wird unter der neuen Kennung bestätigt
  (`freeze::needs_confirm`, `confirm_locked`); die Marke unter der alten Kennung geht danach (`finish_move`), die
  Marke unter einer Zwischenkennung, unter der das Paar nie bestätigt war, sofort (`move_pair`, R22-N-01). Arbeitet
  das Mitglied, setzt der Takt seine Marken `member-<X>` im selben Durchgang unter den neuen Kennungen, bevor er
  dessen Bestätigung gibt (Tor 2 R24-N-01, `a3f89ba8`); das Auflösen selbst hat keine eigene Zeitgrenze (R24-N-04).
  Folge:
  Bis die neue Kennung gebildet ist – mit laufendem Dienst bis zum nächsten Durchgang, der das Mitglied gültig liest
  (alle 5 s; ein nicht lesbares Mitglied überspringt der Takt 30 s), ohne laufenden Dienst bis zum nächsten
  beitretenden `project start` –, hält die Marke unter der alten Kennung Schreiber unter der neuen
  Kennung nicht auf: Konfliktfenster, Versionswiederherstellung, „Datei synchronisieren“ und ein Nutzer-Setup mit
  denselben beiden Wurzeln. Abhilfe für Agenten: nach einem Wechsel des Kontaktwegs eines Mitglieds `project start`
  erneut aufrufen.
- **A-49 (Tor 2 R4-B-02):** Die Fenster (Desktop-Abfrage alle 5 s, Android `project.status`) lesen den Status mit
  `status_view`: ein Hauptgerät in `Submitting` ohne Sperrhalter meldet `submit_interrupted` und die Warnung
  „Abgabe unterbrochen – „Abgabe fortsetzen“ setzt sie fort.“, statt die Abgabe in der Abfrage fortzusetzen; in
  `Submitting` ist der Knopf auf dem Hauptgerät nur bei `submit_interrupted` freigegeben, heißt dann „Abgabe
  fortsetzen“ und läuft als abbrechbare Aktion bzw. Aufgabe; solange ein anderer Prozess noch abgibt, ist „Abgeben“
  gesperrt („Die Abgabe läuft noch – Ergebnis abwarten.“), weil eine zweite Abgabe auf die Projektsperre warten und
  danach jedes Paar erneut abgleichen würde (Tor 2 R42-B-02; Desktop `projects_state::allowed`, Android
  `actionsOf`). `status` von CLI und MCP setzt die Abgabe weiter fort
  (Plan C4 „Arbeitszustände“).
- **A-50 (Tor-1-Auflage N7-02, Tor 2 R1-B-09, R12-N-05):** Die Fälle von B7-02 (b) und (d) prüfen das Host-Tor über
  den Share-Zugriff im Prozess (`FsAccess`, `server_stage_ranges_tests.rs`, `fs_guard_gate_task_tests.rs`) und seit
  Runde 2 zusätzlich über den Draht zweier Knoten im Prozess: `project_sync_task_wire_range_stage_accepted_before_start_writes_no_further`
  und `project_sync_task_wire_capabilities_unchanged_while_frozen` (`engine/src/share/core/fs_guard_gate_wire_tests.rs`,
  `CopyPastePeerFixture`). Der Host beantwortet Anfragen auf eigenen Fäden, die der Thread-Hook der Prozess-Tests
  (`project/os/shared/host_gate.rs`) nicht erreicht; sein Tor liest dann die Projektliste des Prozesses
  (`check_remote_change` → `default_store`). Die Drahttests tragen ihr Projekt dort ein und laufen nur in der Suite
  `project-sync-task`, je allein in ihrem Prozess. Die frühere Begründung („für diesen Weg fehlt eine Vorrichtung“)
  war falsch. Ein Test über zwei getrennte Geräte fehlt weiter.
- **A-51 (Tor 2 R1-N-01):** Das Host-Tor filtert Projekte vor dem Identitätsvergleich nach der Schreibweise
  (`host_gate_target.rs`): ein Projekt bleibt Kandidat, wenn der gespeicherte oder aufgelöste Projektordner oder ein
  über einen Link erreichter Arbeitsordner auf dem Pfad liegt; verglichen wird ohne Groß/Klein (`near` über
  `policy::within(.., true)`, Rusts `to_lowercase`), `SRC` gegen `src` erkennt er also. Genau drei Fälle erkennt der
  Filter nicht (Tor 2 R12-N-05): derselbe Ordner unter zwei aufgelösten Pfaden (Linux-Bind-Mounts); Namen, die sich
  nur in der Unicode-Normalform unterscheiden (NFC gegen NFD); Namen, die das Dateisystem anders faltet als
  `to_lowercase` (bekannt: `ß` gegen `ss` bei voller Unicode-Faltung, Linux `casefold`; weitere Fälle nicht
  ermittelt). Dort lässt das Tor ein Schreiben bei `Active` zu.
- **A-52 (M4, wartende Lösungsanfrage):** Eine Lösungsanfrage eines Mitglieds, die das Hauptgerät während seines
  Auftrags mit `waiting` beantwortet (A-23), bleibt in der Zustandsdatei des Mitglieds offen; der Takt des Dienstes
  führt sie nach der Abgabe aus, sobald vier Bedingungen erfüllt sind (Tor 2 R22-N-03): (1) der Dienst des
  Hauptgeräts läuft und ist nicht pausiert (pausiert antwortet er weiter `waiting`); (2) der Takt kann die
  Zustandsdatei des Mitglieds lesen (ein unlesbares Mitglied überspringt er 30 s lang, `pair_gate::RETRY_AFTER`);
  (3) der Lauf-Faden ist frei (eine Anfrage nach der anderen); (4) die Projektsperre wird binnen 600 s frei
  (`requests::RUN_WAIT`). Begründung: `submit` des Hauptgeräts kennt aus seiner Arbeitsdatei (`work.replies`) nur
  Kennung und Art einer wartenden Anfrage und führt deshalb nur wartende Abgabeanfragen selbst aus
  (`submit::waiting_requests`); Pfad und Wahl einer Lösungsanfrage stehen nur in der Zustandsdatei des Mitglieds, die
  der Takt über Share liest. Plan C5 „die Lösung läuft, sobald es abgibt“ gilt damit erst, wenn diese Bedingungen
  erfüllt sind.
- **A-53 (Tor 2 R13-B-01, Folge von R12-N-01):** `submit` des Hauptgeräts speichert `Submitting` erst unter der
  Projektsperre, auf die es bis 600 s wartet. Hält ein anderer Lauf die Sperre, bleibt der Zustand so lange
  `Active`, und ein `project start` in dieser Zeit tritt dem Auftrag bei, den die Abgabe danach beendet. Begründung:
  `Submitting` vor dem Warten zu speichern ließe eine noch laufende Abgabe für jede Statusabfrage wie eine
  unterbrochene aussehen (R12-N-01); ein eigener Vermerk „Abgabe angefordert“ in der Arbeitsdatei bräuchte einen
  eigenen Aufräumweg für jedes Prozessende. Eine Absichtssperre als Dateisperre je Projekt (wie die Projektsperre,
  die das Betriebssystem mit dem Prozess freigibt, also ohne Aufräumweg), die `start` prüft, schlösse den Fall; sie
  ist in diesem Stand nicht umgesetzt (Tor 2 R14-N-02). Wirkung je Ausgang der Abgabe: endet sie in `Idle`, bringt
  das nächste Schreiben der beigetretenen Sitzung in einem Arbeitsordner den Hinweis „Kein Arbeitsauftrag aktiv …“
  (`policy.rs`); endet sie in `Conflicts`, erlaubt die Schreibprüfung das Schreiben ohne Hinweis, und erst der
  Stop-Hook hält die Sitzung mit dem Text der offenen Konflikte bis `project resolve` (ihr Vermerk trägt die Nummer
  des Auftrags, die auch die Konfliktnummer ist). Erkennen kann die beigetretene Sitzung die wartende Abgabe nicht:
  bis zum Ende des Wartens bleibt der Zustand `Active`, und `status` hat kein Feld dafür; eine Abhilfe für Agenten
  gibt es in diesem Stand nicht. Datenverlust ist nicht zu erwarten (Annahme, nicht durch einen Test belegt:
  Änderungen auf beiden Seiten enden über den Konfliktmodus `FileLevel` als Konflikt). Die wartende Abgabe vermerkt
  ihre Sitzung in diesem Fall mit der laufenden Nummer (Zustand `Active`); den Vermerk −2 (R33-N-01) setzt nur eine
  Abgabe aus `Idle`.
- **A-54 (Suite-Lauf 48181885213, M4-83):** Der Echtzeit-Wächter erkennt eine vom Lauf geschriebene Datei nur an
  ihrem Inhalts-Hash als eigenen Schreibvorgang (`own_writes.rs` `matches`, `candidate`). Mit „Größe und Zeit“
  bildet die Engine nach dem Code keinen Hash, wenn keine Seite Inhalts-Hashes liefert (`snapshot_hash.rs`
  `hash_mode`; lokaler Ordner und Share-Peer liefern keine). Nach einem Lauf, der auf dem Hauptgerät Dateien
  geschrieben hat, startet der Wächter daher einen Folgelauf (Annahme aus dem Code, durch keinen Lauf belegt: er
  schreibt nichts, also folgt kein weiterer). Das gilt für jedes Setup mit diesem Vergleich gleich und bleibt
  unverändert. Verwaltete Setups haben immer „Größe und Zeit“ (`jobs.rs` `wanted` über `SyncJob::new`, C3-2; eine
  andere Einstellung lehnt `syncjobs/os/shared/persistence.rs` beim Speichern ab, `jobs::apply` setzt die Vorgabe
  wieder); M4-83 gilt damit für kein Projekt-Setup. Begründung: eine Erkennung ohne Hash (nur Größe und Zeit) würde
  die bestehende Regel von `own_writes.rs` für alle Setups lockern. Der Test
  `project_sync_task_background_run_takes_the_supervisor_start_and_marks_own_writes` prüft nur den Mechanismus
  (Übergabe von `started`, Generation) mit einem im Test gesetzten Inhaltsvergleich; im Suite-Lauf 48181885213
  scheiterte er ohne ihn. Nicht geprüft: ob Schreibvorgänge des Laufs auf der Seite des Mitglieds beim Wächter des
  Hauptgeräts ankommen und dort ebenfalls einen Folgelauf auslösen (`remote_watch.rs` nicht gelesen; Tor 2 RS1-N-01).
- **A-55 (Suite-Lauf 48181885213, C5-11):** Die Engine bildet den Inhalts-Hash nur auf Verlangen von Vergleichsart
  oder Gegenseite oder bei gleicher Größe beider Seiten (`compare.rs` `worth_hashing`). Dieselbe unveränderte
  verlierende Datei stand daher im Konfliktlauf ohne Hash und im frischen Lauf von `resolve` mit Hash, und `resolve`
  lehnte mit „wurde seit der Abgabe geändert“ ab (Suite-Lauf 48181885213, `resolve_tests.rs`
  `project_sync_task_resolve_this_other_and_both_settle_conflicts`). Jetzt gilt sie als unverändert bei gleicher
  Größe und Änderungszeit, wenn einer der beiden Läufe keinen Hash gebildet hat; haben beide einen, müssen sie
  gleich sein (`pair_gate.rs` `signature_unchanged`). Eine Änderung bei gleicher Größe und Änderungszeit erkennt die
  Regel nur mit zwei Hashes, dieselbe Grenze wie „Größe und Zeit“ des Setups. Der Plansatz „auf dieselbe Weise
  gemessen“ (C5) traf für den Hash nicht zu.

## Tor-2-Nacharbeit

| Befund | Ergebnis | Commit |
|---|---|---|
| R1-B-01 (P1) | behoben: Regeln je Arbeitsordner (`ProjectRules::compile_in`); ein Arbeitsordner in `src` behält `target`, `build`, `bin`, `obj`, `dist` im Abgleich | `b4aa7dde` |
| R3-B-01 (P1) | behoben: `SessionMark.order`, `WorkFile.conflict_order`; der Stop-Hook hält nur Vermerke des Auftrags, den der Zustand betrifft | `59379734` |
| R3-N-04 | behoben: PostToolUse von Claude Code ohne Hinweis nach einem gescheiterten Schreiben | `308faf40` |
| R3-N-07 | behoben: Hook liest den Projektnamen getrimmt | `308faf40` |
| R3-N-08 | behoben: `se project rules --clear` | `308faf40` |
| W-9 (Oberflächendoku) | behoben: Ziel- und Grundfelder im Desktop-Fenster auch in `Conflicts` | `308faf40` |
| R3-N-03 | behoben: Hook-Verträge in `docs/refs/project-sync-vorbilder-2026-12-08.md` §8 (bis Runde 2 als zweites §7 nummeriert) | `562647ec` |
| R2-N-06 | behoben: Ablehnungstext verlangt neues Lesen vor dem erneuten `resolve`; Folge in der Oberflächendoku | `930b1800` |
| R1-B-10, R2-B-06, R3-N-02 | Oberflächendoku committet und angeglichen (W-1, W-4, W-6, W-9, A-11, A-28, C4-5); R3-N-02 war damit nur teilweise behoben (der Satz zu langen Aufrufen in Werkzeugbeschreibung und Skill fehlte, Rest in Runde 2) | `562647ec`, Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R1-B-02 | behoben: `status.overlapping` vergleicht normierte Arbeitsordner (`.` = ganzer Projektordner) | `930b1800` |
| R1-B-03 | behoben: Cache-Feger löscht unbeschriebene Datendateien erst nach 60 s | `930b1800` |
| R1-B-04 | behoben: ein verkürzter Abruf verwirft die Stufe und meldet einen Fehler | `930b1800` |
| R1-B-05 | behoben: `..` gilt auch zwischen `\` als Aufstieg (`locator::climbs`) | `930b1800` |
| R1-B-08 | behoben: Signatur gilt mit jedem angenommenen Kontakt des Geräts; doppelte Kontakte als Warnung | `930b1800` |
| R1-N-03 | behoben: `view_path` liegt in `project/core/locator.rs` | `930b1800` |
| R1-N-04, R3-N-01 | behoben: Grenzen von B7-01 im Plugin-Skill | `85bc6f82` |
| R2-B-01 | behoben: Paar zieht bei Kennungswechsel mit (`move_pair`, `follow_lock_ids`); Rest als A-48 | `930b1800` |
| R2-B-02 | als A-39 dokumentiert | `562647ec`, Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R2-B-03 | behoben: `begin_run` mit `SeqCst`, Beenden verliert keinen beginnenden Lauf | `930b1800` |
| R2-B-04 | behoben: nicht gespeichertes Ergebnis endet `Failed` wie `run_for` | `930b1800` |
| R2-B-05 | behoben: ruhiges Überspringen über `record_quiet_attempt` ohne Protokollzeile | `930b1800` |
| R2-B-07 | behoben: nicht erreichte Paare unter `skipped`, Mitgliedsabgabe bleibt offen | `930b1800` |
| R2-N-01, R2-N-02, R2-N-03, R2-N-05 | als A-40 bis A-43 dokumentiert | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R2-N-04 | behoben: gleichzeitiges Lesen eines Mitgliedszustands meldet keine ungültige Datei mehr (`record_seen`) | `930b1800` |
| R3-N-05 | behoben: Maskensperre prüft die Ordnerangaben des Werkzeugs `project` | `85bc6f82` |
| R3-N-06 | als A-46 dokumentiert | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R3-N-09 | behoben: MCP-Schreibprüfung lehnt bei unlesbarer Projektliste ab | `85bc6f82` |
| R1-N-02 Nr. 2, R1-N-05, R1-N-06 | als A-44, A-45, A-47 dokumentiert | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R1-B-06 | behoben: Nachprüfungen nach abgeschlossener Operation über `write_ungated` (ohne Host-Tor) | `74c7feea` |
| R1-B-07 | behoben: `put_batch` hält je berührtem Projekt eine Host-Sperre (`HostWriteHold::absorb`) | `74c7feea` |
| R1-B-09 | behoben: Fälle B7-02 (b) und (d); Drahtweg als A-50 begründet | `74c7feea`, Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R1-N-01 | behoben: Vorfilter nach Schreibweise (`host_gate_target.rs`); Grenzen als A-51 | `74c7feea`, Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R1-N-02 Nr. 1 | behoben: aufsteigende Schreibweise zählt als berührt | `74c7feea` |
| R2-B-01 Rest (N7-03 Nr. 8) | als A-48 begründet und dokumentiert | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R4-B-02 | behoben: `status_view` ohne Fortsetzung für die Fenster, „Abgabe fortsetzen“ (A-49) | `930b1800` |
| R4-B-03 | behoben: `hold_storage` für die Android-Aufgaben `submit`/`resolve`, `storage_guards` im Anfragefaden des Dienstes | `930b1800`, `c419dc7b` |
| R4-B-01 (P1) | behoben: Desktop-Fälle (bestätigter Sicherheitsstopp im Projektlauf, Kontext `Desktop`/`Own`); eine Bestätigung für andere Seiten lehnt der Lauf vor dem Laufkennzeichen ab (Fund beim Testen) | `a8df3253`, `c419dc7b` |
| R4-N-04 | behoben: belegt → Besetzt-Hinweis; A-20 angepasst | `a8df3253` |
| R4-B-02 (Desktop, Android) | behoben: Fenster lesen mit `status_view`, Knopf „Abgabe fortsetzen“ | `2b0de4b1`, `c419dc7b`, `19445c28` |
| R4-B-04 | behoben: Desktop lädt „Sync-Setups“ nach jeder Projektaktion und bei „Sync-Setups öffnen“ neu | `2b0de4b1` |
| R4-B-05 | behoben: Android sendet nach Projektaktionen `projects` und `jobs` | `c419dc7b` |
| R4-B-06, R4-N-10, R4-N-11 | behoben: `api.md` §3 und §4.17 | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R4-B-07 | behoben: Start, Abgabe und Lösen halten das Ausgangstor; A-29 angepasst | `2b0de4b1` |
| R4-N-01, R4-N-02, R4-N-06 | behoben: Android-Regeln mit `trimEnd`, Neu-Lesen-Hinweis nach `start`, JVM-Test `ProjectSyncActionsTest` | `19445c28` |
| R4-N-03 | behoben: Desktop-Text und Testkommentar | `2b0de4b1` |
| R4-N-07 | behoben: `suite-zuordnung.md` | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R4-N-13 | dokumentiert: Kosten der 5-s-Abfrage eines Mitglieds in `project-sync.md` C7-5 | Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
| R4-N-05 | behoben: `Env.runner`, `submit_as`/`resolve_as`; Fenster laufen als `Desktop` bzw. `Android` | `930b1800`, `2b0de4b1`, `c419dc7b` |
| R4-N-12 | behoben: Panik im Versuch eines Projektlaufs wird als `Failed` aufgezeichnet | `930b1800` |
| R4-N-08 | offen: Graph-Auffrischung braucht `graphify`, für diesen Nutzer nicht installiert (M11) | – |
| R4-N-09 | festgehalten: `gui/src/app/core/state.rs` hat 500 Zeilen; die nächste Zeile verlangt eine Auslagerung | – |
| Suite-Lücken aus `suite-zuordnung.md` (R4-N-07) | geschlossen: 28 Tests für 22 Fälle der M4-Planzeile und 4 Zeilen der Tor-1-Auflagen B7-02/B7-03; Test-Einhängepunkt `bisync::merge_hooks` (M4-76); Aufteilungen ohne Verhaltensänderung in `project_tick.rs` und `job_project.rs` für Tests; Restlücken im Nachtrag von `suite-zuordnung.md`; A-52 | Commit „Suite-Lücken“ |


## Tor-2-Nacharbeit Runde 2

Protokolle `vier-augen-umsetzung-review-r1-runde2.md` bis `-r4-runde2.md`. „Doku-Commit Runde 2“ ist der Commit, der
diese Tabelle einführt.

| Befund | Ergebnis | Commit |
|---|---|---|
| R12-B-01 | behoben: ein Link eines anderen Geräts wird ganz gelesen und nie aus dem Cache wiederverwendet | `0c6cf452` |
| R12-N-01, R42-B-02 (Engine) | behoben: `submit_hub` nimmt die Projektsperre vor `Submitting` und prüft unter ihr die Auftragsnummer; eine laufende Abgabe gilt nicht als unterbrochen | `472cc7b6` |
| R42-B-02 (Fenster) | behoben: „Abgeben“ in `Submitting` nur bei `submit_interrupted` (Desktop, Android); A-49 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R12-N-02 | behoben: ein Arbeitsordner `Src`/`SRC` gilt als `src`, wo die Plattform Namen ohne Groß/Klein vergleicht | `0c6cf452` |
| R12-N-03 | behoben: `status` und `cleanup` nennen einen unlesbaren Projekteintrag zuerst, mit ungeschützten Arbeitsordnern; A-44 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R12-N-04 | behoben: Rückstrich-Aufstieg, Warnung bei mehreren Kontakten und Längenfehler des Caches in der Oberflächendoku; Zeilenangaben nachgeführt | Doku-Commit Runde 2 |
| R12-N-05 | behoben: A-45 begründet, A-47 behoben statt dokumentiert, A-50 Begründung berichtigt und Drahttests ergänzt, A-51 auf drei Fälle eingegrenzt | `0c6cf452`, Doku-Commit Runde 2 |
| R1-N-06 (A-47) | behoben: `check_hub` warnt je Mitglied ohne Grant oder Sicht der Freigabe | `0c6cf452` |
| R12-N-06 | behoben: Test der Regeln je Arbeitsordner in den verwalteten Setups | `0c6cf452` |
| R12-N-07 | behoben: der Link-Test meldet unter Windows ohne Link-Recht (Fehler 1314) die ungeprüften Fälle und scheitert bei jedem anderen Fehler | `0c6cf452` |
| R2-B-02 Rest | behoben: `status` des Hauptgeräts warnt bei lokalem, UNC- oder Netzlaufwerksort eines Mitglieds; A-39 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R22-B-01 | behoben: der Takt bildet die Paarkennung in jedem Durchgang neu; A-48 berichtigt | `0c6cf452`, Doku-Commit Runde 2 |
| R22-N-01 | behoben: die Marke unter einer Zwischenkennung geht sofort | `0c6cf452` |
| R22-N-02 | behoben: `project cleanup` entfernt Job-Zustände ohne Setup, `status` nennt sie; A-43 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R22-N-03 | behoben: A-52 nennt die vier Bedingungen und die Begründung; Kopfzeile und Überschrift der Oberflächendoku bis A-52 | Doku-Commit Runde 2 |
| R22-N-04 | behoben: ein Android-Hauptgerät ohne Dateizugriff antwortet `waiting` mit dem Grund; A-23 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R22-N-05 | behoben: Tests für nicht gespeichertes Ergebnis, Panik mit Aufzeichnung, abgebrochene Mitgliedsabgabe, Ablehnungen von `resolve`; `project_sync_task_member_state_decides_whether_its_pair_runs` läuft ohne `#[ignore]` | `0c6cf452` |
| R3-N-02 Rest | behoben: Werkzeugbeschreibung `project` und Plugin-Skill nennen lange Aufrufe von `start`, `submit`, `resolve` („erst `status` lesen, nicht wiederholen“) | `0c6cf452` |
| R32-N-01 | behoben: `submit` ohne laufenden Auftrag vermerkt offen bzw. mit Konfliktnummer und bindet die Vermerke an seine Nummer | `0c6cf452` |
| R32-N-02 | behoben: ein offener Startvermerk bindet höchstens 1 h (`work_sessions.rs`); C6-10 beschreibt Frist und Folge | `0c6cf452`, Doku-Commit Runde 2 |
| R32-N-03 | behoben: Abschnitt 4.5 Nr. 7, C6-10, A-28, Kommentar `hook_project_stop.rs` (Codex-Annahme), Referenz §8 | `0c6cf452`, Doku-Commit Runde 2 |
| R32-N-04 | behoben: K-15 nennt die Prüfung von `hub_folder` und `member_folder` | `0c6cf452`, Doku-Commit Runde 2 |
| R32-N-05 | behoben: Engine-Tests für das Binden der Vermerke bei `start` (Hauptgerät, Mitglied neu und beitretend) und `submit` mit verbleibenden Konflikten | `0c6cf452` |
| R42-B-01 (P1) | behoben: das Listing der Suite erkennt Modulsperren der Crates (`module_gates`) | `fffcc202` |
| R42-B-03 | behoben: nur eine gehaltene Projektsperre ist `Busy`; jeder andere Sperrfehler endet `Failed` mit „Projektsperre: <Fehler>“; A-20 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R42-N-01 | behoben: `stage_ignored` startet jeden ignorierten Test allein in seinem Prozess | `fffcc202` |
| R42-N-02 | behoben: Nr. 2 (Zugriff über `Lease::admit`) und Nr. 3 (Panik über `record_attempt`) mit Tests; Nr. 1 und Nr. 4 Registerzeilen auf das Geprüfte gekürzt (der Zweig in `sync_manual_run.rs` `execute` vor dem Laufkennzeichen bleibt ohne eigenen Test) | `0c6cf452` |
| R42-N-03 | behoben: `project-sync.md` (A-29-Beleg, Zeilenangaben), `suite-zuordnung.md` (fünf Aussagen), `TODO.md` (A-52) | Doku-Commit Runde 2 |
| R42-N-04 | behoben: das Ausgangstor wartet jede laufende Projektaktion ab, nur Start, Abgabe und Lösen werden abgebrochen; A-29 ergänzt | `0c6cf452`, Doku-Commit Runde 2 |
| R4-N-08 | offen: Graph-Auffrischung braucht `graphify`, für diesen Nutzer nicht installiert | – |

## Tor-2-Nacharbeit Runde 3

Protokolle `vier-augen-umsetzung-review-r1-runde3.md` bis `-r4-runde3.md` (Urteile: R1 approved, R2 revisions mit
R23-B-01 und R23-B-02, R3 approved, R4 revisions mit R43-B-01). „Doku-Commit Runde 3“ ist der Commit, der diese
Tabelle einführt.

| Befund | Ergebnis | Commit |
|---|---|---|
| R23-B-01 (P1) | behoben: der Takt bildet Paarkennungen nur für Mitglieder, die er im selben Durchgang gültig gelesen hat (während des eigenen Auftrags, während das Mitglied arbeitet, im 60-s-Schritt); das Öffnen des Mitgliedsorts wartet höchstens 3 s (`member_open.rs`); A-39, A-48, C9-7, Takt-Zeile berichtigt | `54ba88dc`, Doku-Commit Runde 3 |
| R23-B-02 (P1) | behoben: der Brückentest stellt die unterbrochene Abgabe ohne Sperrhalter her und prüft getrennt, dass eine wartend abgebrochene Abgabe `Active` lässt | `54ba88dc` |
| R23-N-01 | behoben: `answer_waiting` beantwortet unter der Store-Sperre nur eine noch offene Anfrage und schreibt nichts bei gleicher Antwort; der Test prüft die unveränderte Arbeitsdatei | `0f5d7e21` |
| R23-N-02 | behoben: Fehler beim Umzug der Kennungen und beim Entfernen grundloser Marken werden ins Protokoll geschrieben, der Durchgang geht weiter | `54ba88dc` |
| R43-B-01 (P1) | behoben: der Test des Ausgangstors hält das Fenster nach der abgebrochenen Abgabe offen, bis das Speichern der Einstellung endet | `05cdf149` |
| R43-N-01 | dokumentiert: A-20 nennt die Wirkung im Hintergrunddienst (Fehlschlag, 300 s, Nachholbericht, kein Job-Zustand) | Doku-Commit Runde 3 |
| R43-N-02 | dokumentiert: A-29 nennt die Wartezeit von „Beitreten“ und „Mitglied hinzufügen“ und die Bedingung `submit_interrupted` | Doku-Commit Runde 3 |
| R12-N-07 | behoben: der Link-Test des Vorfilters ist `#[ignore]` für die Suite `project-sync-task` und scheitert ohne Link-Recht | `0f5d7e21` |
| R13-B-01 (P2) | als A-53 dokumentiert | Doku-Commit Runde 3 |
| R13-N-01 | behoben: `begin_hub` liefert `Stop`; Fehler beim Lesen, Speichern und Entfernen der Marken enden mit „– Abgabe erneut aufrufen“; ein unter der Sperre gefundenes `Submitting` heißt „unterbrochene Abgabe“ | `54ba88dc` |
| R13-N-02 | behoben: `src` und die Regellisten der Projekt-Setups vergleichen auf jeder Plattform ohne Groß/Klein wie die Paare; C3-6 ergänzt | `0f5d7e21`, Doku-Commit Runde 3 |
| R13-N-03 | behoben: ein Lauf eines Setups eines unlesbaren Eintrags und die Meldung zu einem nicht gefundenen Projektnamen nennen den Eintrag (A-44) | `0f5d7e21`, Doku-Commit Runde 3 |
| R13-N-04 | behoben: (a) „`join`“ in A-22/A-47 gestrichen, (b) „zuerst unter den Aufräum-Funden“, (c) Zeile `cleanup` nennt Job-Zustände, (d) Test prüft den Rat | `0f5d7e21`, Doku-Commit Runde 3 |
| R33-N-01 | behoben: `submit` in `Idle` vermerkt `SUBMITTING_ORDER` (−2), den nur eine Abgabe bindet; C6-10 und 4.5 Nr. 7 ergänzt | `54ba88dc`, Engine-Tests `0f5d7e21`, Doku-Commit Runde 3 |
| R33-N-02 | behoben: eigener Hook-Test unterscheidet Konfliktnummer und offenen Vermerk (`hook_project_marks_tests.rs`) | `54ba88dc` |
| R33-N-03 | behoben: 4.5 Nr. 7 nennt den Vermerk von `start` mit laufendem Auftrag | Doku-Commit Runde 3 |
| Eigenbefund nach Runde 3 (Mitgliedsseite von R23-B-01) | behoben: der Takt eines Mitglieds öffnete den Ort des Hauptgeräts für Antwortdatei (jeder Durchgang) und Lebenszeichen (60-s-Schritt) ohne Zeitgrenze; ein nicht erreichbares Hauptgerät hielt so jeden Durchgang bis zu 45 s auf, auch die Projekte, in denen das Gerät selbst Hauptgerät ist. Jetzt je höchstens 3 s für Öffnen und Lesen (`member_reply::poll_within`, `tick::watch_heartbeat`); `member_open` sperrt je Gerät und Ort statt je Gerät, damit zwei Projekte desselben Geräts und parallele Tests nicht aufeinander warten; `project status` holt die Antwort weiter ohne Grenze ab; Takt-Zeile und C9-7 ergänzt | `8337dc56` |
| R4-N-08 | offen: Graph-Auffrischung braucht `graphify`, für diesen Nutzer nicht installiert | – |

## Tor-2-Nacharbeit Runde 4

Protokolle `vier-augen-umsetzung-review-r1-runde4.md` bis `-r4-runde4.md` (Kandidat `1d10cb50`): R1, R3, R4 `approved`
mit P2-Befunden, R2 `revisions` wegen R24-B-01 (P1). „Doku-Commit Runde 4“ ist der Commit, der diese Tabelle anlegt.

| Befund | Ergebnis | Commit |
|---|---|---|
| R24-B-01 (P1) | behoben: nur der Takt öffnet ein Mitglied über `member_open` (höchstens 3 s, ein laufendes Öffnen desselben Orts wird nicht wiederholt); Läufe, `resolve` und Prüfungen öffnen den Ort selbst ohne Zeitgrenze wie vor Runde 3, das Lesen bleibt auf 3 s begrenzt (`pair_gate::Reader`); ein laufendes Öffnen des Takts beantwortet einen Lauf nie mit „Verbindungsaufbau läuft noch“ und setzt dadurch keinen 30-s-Merker (den Merker nach einem gescheiterten Lesen teilen Takt und Läufe des Dienstes weiter, Plan C4 Schritt 1, R25-N-01); Test `project_sync_task_run_reads_a_member_while_the_tick_opens_it`; Takt-Zeile, Zeile „Läufe verwalteter Setups“, C4-23 und C9-7 ergänzt | `ff461c52`, Doku-Commit Runde 4 |
| R24-N-01 | behoben: arbeitet das Mitglied, folgen seine Marken `member-<X>` einer geänderten Kennung im selben Durchgang vor der Bestätigung (`relocate_member`); A-48 ergänzt; kein eigener Test | `a3f89ba8`, Doku-Commit Runde 4 |
| R24-N-02 | teilweise: Registerzeile 7347 nennt jetzt, was der Test nicht prüft; der neue Test zu R24-B-01 deckt „Lauf neben einem Öffnen des Takts“; ein Takt-Test mit einem nicht zu öffnenden Mitglied neben einem lesbaren fehlt weiter | `ff461c52` |
| R24-N-03 | behoben mit R24-B-01: Läufe öffnen wieder ohne Zeitgrenze | `ff461c52` |
| R24-N-04 | dokumentiert: das Auflösen der Kennungen eines eben gelesenen Mitglieds hat keine eigene Zeitgrenze (C9-7, Takt-Zeile, A-48) | Doku-Commit Runde 4 |
| R14-N-01 | behoben: (a) Zeile „Läufe verwalteter Setups“ nennt den unlesbaren Eintrag; (b) Zeilenangaben ohne Symbolnamen nach den Listen der Prüfer berichtigt und alle Angaben über die Code-Änderungen seit `8337dc56` auf `a3f89ba8` nachgeführt; (c) Kommentare `rules.rs` und `Stop::Failed`; (d) doppelte Zeile aus der Tabelle der Runde 2 entfernt; (e) A-44 begründet `list`; (f) Dateiname aus `ProjectStore::record_file_name` | `7f2c10d0`, Doku-Commit Runde 4 |
| R14-N-02 | dokumentiert: A-53 nennt die Wirkung je Ausgang, streicht die nicht ausführbare Abhilfe, nennt die Dateisperre als nicht umgesetzte Lösung; Satz zum Vermerk −2 auf den Fall `Idle` beschränkt | Doku-Commit Runde 4 |
| R14-N-03 | dokumentiert: C3-6 nennt die Faltung jedes eingebauten Ausschlusses (`pods`, Rücknahme `!pods`) | Doku-Commit Runde 4 |
| R14-N-04 | teilweise: Tests für `SUBMIT_LEFT_OVER` (`project_sync_task_hub_submit_names_an_interrupted_submit_under_the_lock`) und für `web/Bin` in `ambiguous`; die Zweige `Stop::Failed` bleiben ohne Test | `7f2c10d0` |
| R34-N-01 | dokumentiert in C6-10 (nicht behoben): ein gescheiterter `start` in `Conflicts` gibt die Sitzung frei | Doku-Commit Runde 4 |
| R34-N-02 | behoben: Zeilenangabe `hook_project.rs`, Commit der Engine-Tests in der Zeile R33-N-01; ein Engine-Test für das Binden von −2 auf dem Hauptgerät fehlt weiter | Doku-Commit Runde 4 |
| R44-N-01 | dokumentiert: A-20 sagt, dass das Protokoll des Dienstes die Ursache nicht nennt und wo sie erscheint | Doku-Commit Runde 4 |
| R44-N-02 | offen: der Brückentest stellt nicht sicher, dass die Abgabe beim Abbruch auf die Projektsperre wartet | – |
| R44-N-03 | behoben mit R14-N-01 (b) | Doku-Commit Runde 4 |
| R44-N-04 | behoben: doppelte Zeile entfernt; `suite-zuordnung.md` führt den Kennungstest unter den geänderten Registerzeilen | Doku-Commit Runde 4 |
| R4-N-08 | offen: Graph-Auffrischung braucht `graphify`, für diesen Nutzer nicht installiert | – |

## Tor-2-Nacharbeit Runde 5

Protokoll `vier-augen-umsetzung-review-r2-runde5.md` (Kandidat `a547e14b`): R2 `approved`; R1, R3, R4 ohne neue P0/P1,
ihre Urteile aus Runde 4 (`approved`) gelten. Damit sind alle vier Bereiche `approved`, offen sind nur P2-Befunde.
„Doku-Commit Runde 5“ ist der Commit, der diese Tabelle anlegt.

| Befund | Ergebnis | Commit |
|---|---|---|
| R25-N-01 | dokumentiert: Takt und Läufe des Dienstes teilen das 30-s-Gedächtnis (Plan C4 Schritt 1); C4-23, Zeile „Läufe verwalteter Setups“, Kommentar `Reader::Run` und Zeile R24-B-01 der Runde-4-Tabelle sagen das jetzt statt „nie unlesbar“ | `f3f6d885`, Doku-Commit Runde 5 |
| R25-N-02 | offen: R24-N-01 ohne Test | – |
| R25-N-03 | behoben: Registerzeile 7347 in Fortschritt und Suite-Zuordnung, Kommentar `Stop::Failed` nennt alle Fehler | `f3f6d885`, Doku-Commit Runde 5 |
| R25-N-04 | offen: `relocate_member` setzt Marken `member-<X>` aus der früher im Durchgang gelesenen Fassung; eine überzählige Marke bleibt bis zum nächsten gültigen Lesen, `project cleanup` entfernt sie | – |
| R24-N-02 | offen (teilweise): Takt-Test mit einem nicht zu öffnenden Mitglied neben einem lesbaren fehlt | – |

## Nachbesserung nach Suite-Lauf 1

Lauf 48181885213 der Suite `project-sync-task` mit Stand `e9dec013`: `android` grün; `gate` rot auf Linux (Größenregel,
rustfmt, Clippy) und Windows (Clippy); `functional` rot auf Linux und Windows mit je zwei Tests (Linux 164 von 166,
Windows 157 von 159 der `project_sync_task_`-Tests grün). Die übrigen Prüfungen meldeten grün; der Schritt `clippy`
meldete „compiles under clippy“ aber zu Unrecht als grün: Clippy brach an Befunden ab, die es standardmäßig
verweigert (`never_loop` in `masks/core/views.rs`, unter Windows `not_unsafe_ptr_arg_deref` in den
Zugriffs-Fixtures von `core`), und prüfte `cli`, `gui`, `mobile` und das Wurzelpaket nicht (Tor 2 RS1-B-02).

| Befund | Ergebnis | Commit |
|---|---|---|
| Größe: `cli/src/cli/mod.rs` (549 → 553 Zeilen) bekam 6 Zeilen über die Modulverdrahtung hinaus (erlaubt 4) | `se ls`, `se stat`, `se cat` nach `cli/src/cli/view_cmds.rs` ausgelagert; `mod.rs` hat 539 Zeilen, weniger als vor dem Stapel | `ff914885` |
| rustfmt: `engine/src/lib.rs` Zeile 49, `project/os/shared/calls.rs` Zeilen 29 und 39 | mit rustfmt formatiert | `ff914885` |
| Clippy auf geänderten Zeilen: `project_tick.rs` (2× `is_multiple_of`), `work.rs` (Rück-Export `STARTING_MAX_MS` nur für Tests), `answers_tests.rs` (Feldzuweisung nach `Default`), `backend_read.rs` (`is_multiple_of`), `cache.rs` (`Read` nur in Tests), `cleanup_setups.rs` (Deref), `requests.rs` (8 Argumente, `allow` wie an 29 Stellen in 22 Dateien der Engine bei `e9dec013`), `share_check.rs` (`Option::map`), `store.rs` (`sort_by_key`), `transfer/src/bisync/core/keep.rs` (`contains`) | behoben, ohne Verhaltensänderung | `ff914885` |
| Test `project_sync_task_background_run_takes_the_supervisor_start_and_marks_own_writes`: „the run's own write would start a follow-up run“ | Testfehler: ohne Inhalts-Hash erkennt der Wächter keinen eigenen Schreibvorgang (A-54); der Test setzt den Inhaltsvergleich | `c334bfd4` |
| Test `project_sync_task_resolve_this_other_and_both_settle_conflicts`: `this` abgelehnt, „die Fassung von Laptop wurde seit der Abgabe geändert“ | Produktfehler der Signaturregel bei einseitigem Hash (A-55), behoben; der Test hält die gleiche Größe als Absicht fest | `c334bfd4` |

### Tor 2 der Nachbesserung

Protokoll `vier-augen-umsetzung-review-suite1.md` (Kandidat `b8e0abf1`): `revisions` mit RS1-B-01 und RS1-B-02 (P1).
„Doku-Commit Suite 1“ ist der Commit, der diese Tabelle anlegt.

| Befund | Ergebnis | Commit |
|---|---|---|
| RS1-B-01 (P1) | behoben: `cache.rs` wieder 499 Zeilen (`std::io::Read::read_to_end` voll benannt statt eigener `use`-Zeile) | `32ac0521` |
| RS1-B-02 (P1) | Punkte 1, 2 und 4 behoben, Punkt 3 (Befunde in `cli`, `gui`, `mobile`) mit RS2-B-01 (Runde 2): die Suite ruft Clippy mit `-- --cap-lints warn` auf, sodass ein verweigerter Befund in einer ungeänderten Datei die Crates darüber nicht mehr stoppt, und wertet jeden Ausgang ungleich 0 sowie jede Zeile `error:` als Fehler (`native/test-project-sync-task.py` `CLIPPY_RUNS`, `stage_clippy`). Damit prüft der nächste Lauf erstmals `cli`, `gui`, `mobile` und das Wurzelpaket, unter Windows auch die Testziele; Befunde dort auf geänderten Zeilen sind möglich | `32ac0521` |
| RS1-N-01 | behoben: A-54 nennt, dass verwaltete Setups immer „Größe und Zeit“ haben, M4-83 für kein Projekt-Setup gilt und die Mitgliedsseite ungeprüft ist | Doku-Commit Suite 1 |
| RS1-N-02 | behoben: `work.rs:81` (`is_frozen`), `:118` (`holds_sessions`) | Doku-Commit Suite 1 |
| RS1-N-03 | behoben: Test `pair_gate_signature_tests.rs::project_sync_task_signature_rule_ignores_only_a_one_sided_hash` mit Registerzeile | `32ac0521` |
| RS1-N-04 | behoben: C5-11 nennt „die Datei fehlt jetzt und war damals da oder umgekehrt“ | Doku-Commit Suite 1 |

### Tor 2 der Nachbesserung, Runde 2

Protokoll `vier-augen-umsetzung-review-suite1-runde2.md` (Kandidat `45a123c5`): `revisions` mit RS2-B-01 (P1); alle
RS1-Befunde außer Punkt 3 von RS1-B-02 behoben. „Doku-Commit Suite 1 Runde 2“ ist der Commit, der diese Tabelle anlegt.

| Befund | Ergebnis | Commit |
|---|---|---|
| RS2-B-01 (P1) | behoben: `mobile/src/mobile/os/shared/domains/project.rs` `notify` übergibt `&crate::project::is_project_locator` statt einer Hülle (`clippy::redundant_closure`) | `dd3d1c21` |
| RS2-N-01 | behoben: Zeile RS1-B-02 oben und Zeile PROJECT-SYNC in `docs/TODO.md` nennen Punkt 3 getrennt | Doku-Commit Suite 1 Runde 2 |
| RS2-N-02 | behoben: Fälle `21:1700000000123:zz` und `x:1700000000123:0` mit Größe und Zeit von `plain` | `dd3d1c21` |

### Tor 2 der Nachbesserung, Runde 3

Protokoll `vier-augen-umsetzung-review-suite1-runde3.md` (Kandidat `5854c167`): `approved`, RS2-B-01, RS2-N-01 und
RS2-N-02 behoben; offen nur P2.

| Befund | Ergebnis | Commit |
|---|---|---|
| RS3-N-01 | offen (P2, empfohlen): ein Fall, der eine unlesbare Größe als 0 läse, fehlt im Test der Signaturregel (wirkt nur bei einer leeren Datei) | – |
| RS3-N-02 | behoben: Zeile PROJECT-SYNC in `docs/TODO.md` nennt RS2-B-01 einen beim Lesen erwarteten Befund und weitere mögliche Befunde in `cli`, `gui`, `mobile` | Doku-Commit Suite 1 Runde 3 |

## Suite-Lauf 2

Lauf 48203551718 der Suite `project-sync-task` mit Stand `77ff995d` (Code gleich `dd3d1c21`): alle fünf Jobs grün.
- `gate` Linux: Register (7359 Tests), Größe und rustfmt auf 235 geänderten Rust-Dateien, Clippy mit
  `--cap-lints warn` (beide Läufe Ausgang 0; geprüft auch `cli`, `gui`, `mobile` und das Wurzelpaket), kein
  Clippy-Befund auf einer geänderten Zeile.
- `gate` Windows: Clippy wie unter Linux, beide Läufe Ausgang 0, kein Befund auf einer geänderten Zeile. Die vorher
  verweigerten Befunde (`masks/core/views.rs:292`, `access_fixtures.rs:69`) stehen jetzt als Warnung im Protokoll;
  die Annahme zu `--cap-lints warn` ist damit belegt.
- `functional` Linux: 23 Prüfungen grün, 176 `project_sync_task_`-Tests in der Liste; Windows: 21 Prüfungen grün,
  169 in der Liste, 7 auf Linux beschränkt.
- `android`: grün.

## Release (M12)

Release-Lauf 48209294563 von `.github/workflows/release.yml` mit `source_sha` `3bc381ee` und `dry_run=false`: alle
13 Jobs grün; Release-Commit `0f353ddb` auf `main` mit Tag `v0.5.221`, `native/Cargo.toml` 0.5.221. Die GitHub-Release
„Smart Explorer v0.5.221“ (veröffentlicht 2026-12-09 02:40 UTC, kein Entwurf) trägt 28 Assets, darunter
`Smart.Explorer.Setup.0.5.221.exe`, `smart-explorer-android.apk`, `release-manifest` und `release-manifest.sig`;
`releases/latest/download/version.txt` antwortet 0.5.221 (geprüft 2026-12-09). Ein Praxistest auf Geräten mit echter
Share-Verbindung fand nicht statt (AGENTS.md: kein Release-Hindernis).

## Offene Punkte aus der Integration

- Die Tests aus M1–M5 liefen zuerst im Suite-Lauf 48181885213 (siehe „Nachbesserung nach Suite-Lauf 1“). Die Tests von Projekt,
  Setups und Marken schreiben Setups und Marken in den echten App-Datenordner (`sync/jobs/`, `project-frozen/`)
  und räumen sie am Testende ab.
- `bisync::Outcome.frozen` erscheint jetzt im Job-Protokoll (`run_log_lines::outcome_lines`) und im Desktop
  (`bisync_ui.rs`).
