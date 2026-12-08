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
- **A-20 (M4, Desktop):** Startet ein Projektlauf nicht, zeigt der Desktop bei belegter Projektsperre oder schon
  laufendem Setup den Besetzt-Hinweis gewöhnlicher Setups (Tor 2 R4-N-04), bei unlesbarem Zustand, verwaistem oder
  übersprungenem Setup „Sync nicht gestartet: <Text>“ als Fehlermeldung, ein eingefrorenes Paar als Hinweis mit dem
  Text der Marke. Die Paarumgebung für Konfliktlösung und Zusammenführung wird nach dem Lauf neu geöffnet.
- **A-21 (M3, Sicht nur zum Lesen):** Nur `se ls`/`stat`/`cat` und MCP `list`/`stat`/`read` öffnen in einem
  Projektordner die Projektsicht (`Access::View`); `grep`, `search`, Kopieren und Schreiben bleiben lokal
  (`Access::Plain`). `storage/src/vfs/core/dispatch.rs` (`VAULT_PREFIXES`) bleibt unverändert.
- **A-22 (M4, Freigabeprüfung):** `check_hub` prüft nicht, ob jedes Mitglied auf dem Hauptgerät einen angenommenen
  Grant hat; Leser zählen nur bei Freigaben, die den ganzen Projektordner enthalten.
- **A-23 (M4, Lösen per Anfrage):** Der Lauf-Faden führt eine Lösungsanfrage über
  `resolve::member_request_result` aus; ein Ergebnis `waiting` lässt die Anfrage offen.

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
- **A-28 (M8, CLI):** `folders` und `rules` verlangen mindestens einen Wert (kein versehentliches Leeren);
  `resolve` endet mit Code 1, wenn der Bericht `ok: false` meldet.
- **A-29 (M9, Desktop):** Starten in `Idle` und `Conflicts`, Lösen in `Idle` und `Conflicts` (wie Engine und
  Android); Lesecache und „Mitglied entfernen“ nur auf dem Hauptgerät, auch während eines Auftrags. Seit Tor 2
  R4-B-07 halten laufende Aktionen „Auftrag starten“, „Abgeben“ und „Konflikt lösen“ das Schließen der App wie ein
  Sync-Lauf (Abbruch über „Abbrechen und schließen“, Schließen nach ihrem Ende); die übrigen Projektaktionen enden
  beim Schließen ohne Warten.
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
- **A-40 (Tor 2 R2-N-01, Folge von A-04):** Die Texterkennung „Eingefroren“ gilt für jedes Setup; ein eigenes
  Kennzeichen im Fehlereintrag verlangte eine Änderung des Fehlerwegs vom Share-Client bis `Outcome`, die über diese
  Nacharbeit hinausgeht.
- **A-41 (Tor 2 R2-N-02):** Vom Host abgelehnte gewöhnliche Setups enden `Cancelled` ohne Rückstellung (plan-konform
  nach B3-03/B7-04); dokumentiert, Last nicht bewertet.
- **A-42 (Tor 2 R2-N-03):** Ein unlesbarer Markenordner sperrt jede Paarsperre (sicherer Ausfall); dokumentiert.
- **A-43 (Tor 2 R2-N-05, Folge von A-18):** `remove_member` entfernt die Marke `hub` auch für Nutzer-Setups mit
  denselben Wurzeln; ein verwaister Job-Zustand nach einem Entfernen aus dem Takt ist möglich; dokumentiert.
- **A-44 (Tor 2 R1-N-02 Nr. 2):** Ein unlesbarer Projekteintrag ist für das Host-Tor unbekannt; sein Ordner lässt sich
  aus der kaputten Datei nicht bestimmen; dokumentiert.
- **A-45 (Tor 2 R1-N-05):** Ein abschließender `/` einer Projektregel heißt nicht „nur Ordner“; dokumentiert.
- **A-46 (Tor 2 R3-N-06):** Zeitfenster zwischen Schreibprüfung und Schreiben in MCP und Hook; dokumentiert, wie
  der Prüfer verlangt.
- **A-47 (Tor 2 R1-N-06, Folge von A-22):** Das Hauptgerät prüft den Zugang der Mitglieder zu seiner Freigabe nicht;
  dokumentiert.
- **A-48 (Tor-1-Auflage N7-03 Nr. 8, Tor 2 R2-B-01):** `status` und die Schreibprüfung bilden die Paarkennung nicht
  selbst aus den Endpunkten neu (jede Schreibprüfung müsste dafür beide Endpunkte jedes Paars auflösen). Neu gebildet
  wird sie in jedem Lauf eines verwalteten Setups (`job_project_run.rs` schreibt `lock_ids` vor dem Mitgliedstor) und
  in einem beitretenden `start` (`freeze::current_lock_ids`, `follow_lock_ids`). `status`, Schreibprüfung und Takt
  folgen einer geänderten Kennung in `lock_ids`: das Paar fällt auf `pending` und wird unter der neuen Kennung
  bestätigt (`freeze::needs_confirm`, `confirm_locked`); die Marke unter der alten Kennung geht danach
  (`finish_move`).
- **A-49 (Tor 2 R4-B-02):** Die Fenster (Desktop-Abfrage alle 5 s, Android `project.status`) lesen den Status mit
  `status_view`: ein Hauptgerät in `Submitting` ohne Sperrhalter meldet `submit_interrupted` und die Warnung
  „Abgabe unterbrochen – „Abgabe fortsetzen“ setzt sie fort.“, statt die Abgabe in der Abfrage fortzusetzen; der
  Knopf „Abgeben“ ist in `Submitting` auf dem Hauptgerät freigegeben, heißt bei `submit_interrupted` „Abgabe
  fortsetzen“ und läuft als abbrechbare Aktion bzw. Aufgabe. `status` von CLI und MCP setzt die Abgabe weiter fort
  (Plan C4 „Arbeitszustände“).
- **A-50 (Tor-1-Auflage N7-02, Tor 2 R1-B-09):** Die Fälle von B7-02 (b) und (d) prüfen das Host-Tor über den
  Share-Zugriff im Prozess (`FsAccess`, `server_stage_ranges_tests.rs`, `fs_guard_gate_task_tests.rs`), nicht über
  den Drahtweg zweier Geräte (`CopyPastePeerFixture`); für diesen Weg fehlt eine Vorrichtung eines Share-Hosts im
  Prozess. Der Drahtweg der Ablehnung (`response()`, `into_io`) ist wie bisher einzeln geprüft.
- **A-51 (Tor 2 R1-N-01):** Das Host-Tor filtert Projekte vor dem Identitätsvergleich nach der Schreibweise
  (`host_gate_target.rs`): ein Projekt bleibt Kandidat, wenn der gespeicherte oder aufgelöste Projektordner oder ein
  über einen Link erreichter Arbeitsordner auf dem Pfad liegt. Zwei Fälle erkennt der Filter nicht mehr: derselbe
  Ordner unter zwei aufgelösten Pfaden (Linux-Bind-Mounts) und Namen, die nur nach der Groß/Klein- oder
  Unicode-Faltung des Dateisystems gleich sind (Linux `casefold`, NFD), nicht nach Rusts Kleinschreibung. Dort lässt
  das Tor ein Schreiben bei `Active` zu.
- **A-52 (M4, wartende Lösungsanfrage):** Eine Lösungsanfrage eines Mitglieds, die das Hauptgerät während seines
  Auftrags mit `waiting` beantwortet (A-23), führt der nächste Takt nach der Abgabe des Hauptgeräts aus (höchstens
  5 s, die Anfrage bleibt in der Zustandsdatei des Mitglieds offen). `submit` des Hauptgeräts führt nur wartende
  Abgabeanfragen selbst aus (`submit.rs:189-203` `waiting_requests`). Plan C5 „die Lösung läuft, sobald es abgibt“
  gilt damit mit bis zu einem Takt Verzug.

## Tor-2-Nacharbeit

| Befund | Ergebnis | Commit |
|---|---|---|
| R1-B-01 (P1) | behoben: Regeln je Arbeitsordner (`ProjectRules::compile_in`); ein Arbeitsordner in `src` behält `target`, `build`, `bin`, `obj`, `dist` im Abgleich | `b4aa7dde` |
| R3-B-01 (P1) | behoben: `SessionMark.order`, `WorkFile.conflict_order`; der Stop-Hook hält nur Vermerke des Auftrags, den der Zustand betrifft | `59379734` |
| R3-N-04 | behoben: PostToolUse von Claude Code ohne Hinweis nach einem gescheiterten Schreiben | `308faf40` |
| R3-N-07 | behoben: Hook liest den Projektnamen getrimmt | `308faf40` |
| R3-N-08 | behoben: `se project rules --clear` | `308faf40` |
| W-9 (Oberflächendoku) | behoben: Ziel- und Grundfelder im Desktop-Fenster auch in `Conflicts` | `308faf40` |
| R3-N-03 | behoben: Hook-Verträge in `docs/refs/project-sync-vorbilder-2026-12-08.md` §7 | `562647ec` |
| R2-N-06 | behoben: Ablehnungstext verlangt neues Lesen vor dem erneuten `resolve`; Folge in der Oberflächendoku | `930b1800` |
| R1-B-10, R2-B-06, R3-N-02 | behoben: Oberflächendoku committet und angeglichen (W-1, W-4, W-6, W-9, A-11, A-28, C4-5) | `562647ec`, Doku-Commit „Tor-2-Nacharbeit Runde 1“ |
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

## Offene Punkte aus der Integration

- Keiner der Tests aus M1–M5 lief bisher; sie laufen in der Aufgabensuite (M11/M12). Die Tests von Projekt,
  Setups und Marken schreiben Setups und Marken in den echten App-Datenordner (`sync/jobs/`, `project-frozen/`)
  und räumen sie am Testende ab.
- `bisync::Outcome.frozen` erscheint jetzt im Job-Protokoll (`run_log_lines::outcome_lines`) und im Desktop
  (`bisync_ui.rs`).
