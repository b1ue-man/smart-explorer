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
| M6 | offen | – | – |
| M7 | offen | – | – |
| M8 | offen | – | – |
| M9 | offen | – | – |
| M10 | offen | – | – |
| M11 | offen | – | – |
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
- **A-20 (M4, Desktop):** Startet ein Projektlauf nicht (Projektsperre belegt, Zustand nicht lesbar, verwaist),
  zeigt der Desktop „Sync nicht gestartet: <Text>“ als Fehlermeldung; ein eingefrorenes Paar als Hinweis mit dem
  Text der Marke. Die Paarumgebung für Konfliktlösung und Zusammenführung wird nach dem Lauf neu geöffnet.
- **A-21 (M3, Sicht nur zum Lesen):** Nur `se ls`/`stat`/`cat` und MCP `list`/`stat`/`read` öffnen in einem
  Projektordner die Projektsicht (`Access::View`); `grep`, `search`, Kopieren und Schreiben bleiben lokal
  (`Access::Plain`). `storage/src/vfs/core/dispatch.rs` (`VAULT_PREFIXES`) bleibt unverändert.
- **A-22 (M4, Freigabeprüfung):** `check_hub` prüft nicht, ob jedes Mitglied auf dem Hauptgerät einen angenommenen
  Grant hat; Leser zählen nur bei Freigaben, die den ganzen Projektordner enthalten.
- **A-23 (M4, Lösen per Anfrage):** Der Lauf-Faden führt eine Lösungsanfrage über
  `resolve::member_request_result` aus; ein Ergebnis `waiting` lässt die Anfrage offen.

## Offene Punkte aus der Integration

- Keiner der Tests aus M1–M5 lief bisher; sie laufen in der Aufgabensuite (M11/M12). Die Tests von Projekt,
  Setups und Marken schreiben Setups und Marken in den echten App-Datenordner (`sync/jobs/`, `project-frozen/`)
  und räumen sie am Testende ab.
- `bisync::Outcome.frozen` erscheint jetzt im Job-Protokoll (`run_log_lines::outcome_lines`) und im Desktop
  (`bisync_ui.rs`).
