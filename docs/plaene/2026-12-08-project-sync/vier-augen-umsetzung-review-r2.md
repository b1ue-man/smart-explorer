# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R2

Bereich R2: Arbeitsaufträge und Abgleich – Anlegen, Beitreten, Mitglieder, Verlassen/Auflösen, Aufräumen, Start Work
mit Einfrieren und Paarmarken, Submit Work, Konflikte und Lösen, Anfragen und Antworten der Mitglieder, Projekt-Takt,
Projektläufe des Dienstes, `keep`/`fixed`-Regeln im bisync-Walk, eingefrorene Paare, Speicherung der Sync-Setups
(Meilensteine M4 und M5).

- Kandidat: `9856e813..35732f0c4ba01b0a1c2b179d599e8a33ced30b0b` auf `main` (lokal, nicht gepusht).
- Prüfer: unabhängiger Prüfer (delegierte Prüfung), 2026-12-08. Das Arbeitsweise-Werkzeug `skill_message` stand in
  dieser Umgebung nicht zur Verfügung (ToolSearch ohne Treffer; der Skill `arbeitsweise` wurde von den
  Berechtigungsregeln blockiert); der Lader `adapter.mjs read` wurde laut Auftrag nicht ausgeführt.
- Grundlage: `auftrag.md`, `plan.md` (Fassung 8: C1, C4, C5, C9, U, Zerstörungsfreiheits-Matrix, D/M4/M5),
  `vier-augen-plan-review-7.md` §7, `fortschritt.md` (A-01..A-38), `docs/oberflaechen/project-sync.md` (Stand
  Arbeitsbaum, siehe R2-B-06), `AGENTS.md`.
- Vom Hauptagenten übernommene Belege (nicht wiederholt): `cargo check --workspace --all-targets` für Linux und
  `x86_64-pc-windows-gnu` ohne Fehler; die sechs gemeldeten Warnungen bestehen unverändert seit `9856e813`;
  `python3 native/test-register.py` meldet 7276 registrierte Tests; rustfmt angewendet. Kein Test ist gelaufen; das
  Verhalten ist hier aus dem Code beurteilt.
- Ausgeführt habe ich nur Lesebefehle (`git diff`, `git show`, `git ls-tree`, `cat`, `grep`, `wc`), keinen Build und
  keinen Test.

**Urteil: approved**

Offene Befunde im Bereich R2: 0 × P0, 0 × P1, 13 × P2 (7 Mängel `R2-B-01..07`, 6 Hinweise `R2-N-01..06`). Die
P2-Befunde sind vor dem Release zu beheben oder als Abweichung `A-..` mit Grenze in `fortschritt.md` und
`docs/oberflaechen/project-sync.md` einzutragen; keiner verhindert die Freigabe von Tor 2 für R2.

## 1. Befunde

Zeilenangaben beziehen sich auf den Kandidaten `35732f0c`, Pfade relativ zu `native/crates/`.

### Mängel

**R2-B-01 (P2) – Kennungswechsel eines Hauptgerät-Paars wird in der Bestätigung überschrieben; N7-03 Nr. 8 nicht
umgesetzt.**
- Plan: C4 „Kennung der Marke“, „Bestätigung auf dem Hauptgerät“ (Fehlt die Marke oder wechselt die Kennung, fällt das
  Paar auf `pending` zurück); Tor-1-Auflage N7-03 Nr. 8 („`status`/`write_check` des Hauptgeräts bilden die Kennung aus
  den aktuellen Setups lokal neu, Marke unter alter Kennung → `pending`“).
- Beleg: `engine/src/project/os/shared/freeze.rs:195-200` setzt bei `work.lock_ids[job] != pair.lock_id` den Stand
  `Pending { "Paarkennung gewechselt" }`; die unmittelbar folgende Zuordnung `:201-216` prüft die Marke unter der
  **alten** `pair.lock_id`, trifft den Zweig `(Pending, Ok(true))`, probt die alte Paarsperre und setzt `Confirmed`. Die
  Erkennung in `:196-200` bleibt damit wirkungslos. `write_check` (`engine/src/project/os/shared/work.rs:68-73`) und
  `status` (`engine/src/project/os/shared/service.rs:161`) bilden die Kennungen nicht neu, sie rufen nur
  `freeze::confirm` mit den gespeicherten `lock_ids`. Ein beitretendes `start` (`start.rs:198-200`) schreibt frische
  Kennungen nach `work.lock_ids`, lässt aber `work.pairs` unverändert (`:201-213` nur ohne Beitritt) und setzt die
  Marken unter den alten Kennungen (`:219`).
- Fehlerfall: Hauptgerät im Zustand `Active`; die Backend-Identität eines Paars ändert sich (neue Paarkennung N statt
  A); ein zweiter Agent ruft `start` (Beitritt) → `lock_ids[job] = N`, `pair.lock_id = A`, Marke `hub` nur unter A. Der
  nächste `write_check` bestätigt das Paar unter A (`Confirmed`), und der Agent schreibt in den Arbeitsordner. Jeder
  schreibende Nehmer unter der Kennung N (Konfliktfenster, Versionswiederherstellung, „Datei synchronisieren“,
  Nutzer-Setup mit denselben Wurzeln) findet keine Marke und schreibt gleichzeitig in denselben Arbeitsordner des
  Hauptgeräts. Der Zustand hält bis zum nächsten 60-s-Schritt des Takts (`tick.rs:86-98` → `relocate_locked`); ohne
  laufenden Dienst hält er für den ganzen Auftrag. Projektläufe selbst bleiben angehalten (`job_project_run.rs:32`, `job_project.rs:317-324`).
- Geforderte Änderung: In `confirm_locked` ein Paar mit abweichender aktueller Kennung nicht unter der alten Kennung
  bestätigen (Stand `Pending` beibehalten oder dieselbe Umzugslogik wie `relocate_locked`: Marke unter neuer Kennung
  setzen, alte als `previous_lock_id` merken); den Beitrittszweig von `start_hub` die Paare ebenfalls umziehen lassen;
  N7-03 Nr. 8 in `status`/`write_check` umsetzen (lokale Neubildung über `freeze::current_lock_ids`) oder als
  Abweichung `A-..` mit Grenze eintragen. Suite-Fall „Kennungswechsel eines bestätigten Hauptgerät-Paars → `pending`
  bis zur Bestätigung unter der neuen Kennung“ ergänzen um den Weg über `write_check` ohne Takt.

**R2-B-02 (P2) – A-38: ein lokaler Mitgliedsort umgeht den Schutz im Share-Host des Mitglieds; die Folge ist nicht
dokumentiert.**
- Plan: C4 „Zwei Seiten des Einfrierens“ Nr. 1 („Ein Mitglied wird von anderen Geräten nur über seinen Share-Host
  beschrieben … Damit erzwingt das Mitglied sein Einfrieren selbst“), C4-Grenze B7-01; Abweichung A-38.
- Beleg: `engine/src/project/os/shared/members_place.rs:49-51` (`Spot::Local` für jeden absoluten Pfad ohne `://`,
  auch `\\server\freigabe\…` und `Z:\…`), `members_join.rs:252-257` (Ort unverändert als `Member.location`),
  `jobs.rs:84-86` (Ziel des Setups = `folder_location(&member.location, folder)`).
- Fehlerfall: Der Nutzer (oder ein Agent) gibt bei `add_member` als Ort des Mitglieds X ein eingebundenes Netzlaufwerk
  oder einen UNC-Pfad zu X an. Die Setups des Hauptgeräts schreiben dann direkt über SMB in den Ordner von X, nicht über
  dessen Share-Host. X ruft `start`: `host_quiet` gilt sofort, weil kein Halter die Host-Sperre von X hält, und der
  Agent auf X schreibt, während ein vor dem `start` begonnener Lauf des Hauptgeräts noch in denselben Arbeitsordner von
  X schreibt (Fall „gelesen, vom Lauf ersetzt, aus dem alten Stand zurückgeschrieben“, C4 B3-02). Bis der Takt den
  Zustand von X liest (bis 5 s), schreiben auch Konfliktfenster und Versionswiederherstellung des Hauptgeräts ohne Marke
  `member-<X>` in diesen Ordner. Die überschriebene Fassung sichert nur die Versionierung des Setups auf der Seite, auf
  die geschrieben wird.
- Geforderte Änderung: `Spot::Local` auf Testbauten beschränken (`cfg(any(test, feature = "test-support"))`) oder
  ausdrücklich als Grenze dokumentieren („Mitgliedsort als lokaler Pfad oder Netzlaufwerk: das Einfrieren von X schützt
  nur gegen neue Läufe, nicht gegen laufende“) und `status` bei einem solchen Mitglied warnen lassen.

**R2-B-03 (P2) – Beenden des Dienstes kann einen gerade beginnenden Lauf des Lauf-Fadens verlieren und bis zu 600 s
blockieren.**
- Plan: C9 „Beim Beenden des Dienstes werden beide Fäden abgebrochen und verbunden“; Matrixzeile „Auto-Update und
  Beenden des Dienstes“.
- Beleg: `engine/src/daemon/os/shared/project_tick.rs:162-168` (`run_loop`: prüft `stop`, setzt danach
  `CANCEL_RUN = false` und führt aus); `:88-93` (`stop_and_join`: setzt `stop` und `CANCEL_RUN = true`, verbindet).
- Fehlerfall: `stop_and_join` läuft zwischen der Prüfung von `stop` (Zeile 163) und `CANCEL_RUN.store(false)` (Zeile
  166). Das Abbruchkennzeichen ist danach zurückgesetzt, `execute` wartet bis 600 s auf die Projektsperre
  (`requests::RUN_WAIT`) und führt die Abgabe ganz aus; `stop_daemon` (`run_loop_stop.rs`) wartet so lange im `join`.
  Dasselbe Fenster gilt für `set_permitted(false)`; dort heilt es der nächste Durchgang der Hauptschleife.
- Geforderte Änderung: Abbruch des Laufs aus `stop || CANCEL_RUN` bilden (eigenes Kennzeichen je Lauf, das `stop`
  einschließt) oder `stop` nach dem Zurücksetzen erneut prüfen.

**R2-B-04 (P2) – Projektläufe behandeln ein nicht gespeichertes Laufergebnis anders als `run_for`.**
- Plan: C5 „Lauf mit Konfliktliste und Läuferkennung“ („Aufzeichnung (wie `persist`, `job.rs:73`) → bei Erfolg im
  Dienstprozess `own_writes::succeeded`“); Matrixzeile „Laufkennzeichen-Erneuerung und eigene Schreibvorgänge“.
- Beleg: `engine/src/daemon/os/shared/job.rs:67-73` macht bei gescheitertem `persist` aus dem Ergebnis `Failed`
  („Ergebnis konnte nicht sicher gespeichert werden …“) und ruft `own_writes::succeeded` nur danach bei `Success`.
  `engine/src/daemon/os/shared/job_project_run.rs:115-125` hängt bei `stored == false` nur „(Ergebnis nicht
  gespeichert)“ an den Text, behält `Success`, ruft `own_writes::succeeded`, und `run_from_daemon`
  (`job_project.rs:202-251`) schreibt `last_verify` (`job_project.rs:244`).
- Fehlerfall: Zustandsordner des Jobs nicht beschreibbar → ein Projekt-Setup gilt im Dienst als erfolgreich, obwohl
  Ergebnis, Fehlerserie und Auslöser nicht gespeichert sind; ein gewöhnliches Setup wird im selben Fall `Failed` und
  erneut versucht.
- Geforderte Änderung: dieselbe Zuordnung wie `job.rs:67-70` in `run_locked` vor `own_writes::succeeded`.

**R2-B-05 (P2) – Ruhiges Überspringen schreibt beim Übergang eine Zeile ins Job-Protokoll.**
- Plan: C4 „Eingefrorene Setups im Hintergrund“ (B4-04: „ohne Laufkennzeichen, ohne Zustandsschreiben und ohne
  Protokollzeile. Den Status … schreibt es einmal beim Übergang“); Matrix-Suite-Fall „kein Laufkennzeichen, keine
  Protokollzeile, ein Statuswechsel“.
- Beleg: `engine/src/daemon/os/shared/job_project.rs:180-198` (`note_once` → `persist`) →
  `transfer/src/syncjobs/os/shared/job_state_store.rs:226-235` (`record_attempt` schreibt
  `job_log_line(id, "Ergebnis", …)`).
- Fehlerfall: eingefrorenes Paar mit dauerndem Auslöser → je Übergang (eingefroren / wieder frei / anderer Text) eine
  Protokollzeile „Ergebnis“; der geplante Suite-Fall „keine Protokollzeile“ schlägt fehl, falls er das Job-Protokoll
  prüft.
- Geforderte Änderung: Status ohne `record_attempt` schreiben (nur `update_job_state` mit Ergebnisnotiz) oder die eine
  Zeile je Übergang als Abweichung `A-..` eintragen und den Suite-Fall angleichen.

**R2-B-06 (P2) – Dokumentation der Abweichungen des Bereichs ist veraltet und nicht im Kandidaten.**
- Plan: M11 („Doku nennt alle Grenzen aus C1–C9“); Prüfpunkt (b) dieses Protokolls.
- Beleg: `docs/oberflaechen/project-sync.md` ist im Kandidaten nicht enthalten (`git ls-tree 35732f0c
  docs/oberflaechen/` ohne Treffer; im Arbeitsbaum unverfolgt). Der Abschnitt „Abweichungen ohne Kennung“ beschreibt
  W-4 noch als offen („`start_member` behält sie“), der Code zieht sie seit A-35 zurück
  (`engine/src/project/os/shared/start.rs:318-337`, `:356-376`). W-5 nennt nur den lokalen Pfad, nicht seine Folge
  (R2-B-02). A-11 (`StartReport.state` statt `status`) steht nur in `fortschritt.md`, nicht in der Oberflächendoku, obwohl
  MCP und CLI das Feld ausgeben.
- Geforderte Änderung: Datei committen; W-1..W-8 auf die Kennungen A-32..A-38 umstellen und W-4 berichtigen; die Folge
  von A-38 und den Feldnamen aus A-11 aufnehmen.

**R2-B-07 (P2) – Abbruch einer Abgabe des Hauptgeräts zwischen zwei Paaren meldet die fehlenden Paare nicht.**
- Plan: C5 `SubmitReport` („je Paar Zahlen und Fehler … übersprungene Geräte mit Grund“).
- Beleg: `engine/src/project/os/shared/requests.rs:39-41` bricht die Schleife bei gesetztem `cancel` ohne Bericht für
  die übrigen Setups ab; `runs_text` (`:65-97`) bildet `ok` nur aus den gelaufenen Paaren; `submit.rs:125-135` setzt
  danach `Idle`/`Conflicts` und ein Ergebnis `ok`. Für die Abgabe-Anfrage eines Mitglieds schreibt `execute` dasselbe
  Ergebnis (`requests.rs:179-188`) und quittiert die Anfrage (`:215`, `last_request_id`); sie wird nicht wiederholt.
- Fehlerfall: Abgabe mit drei Paaren, Abbruch nach dem ersten erfolgreichen Paar → Ergebnis `ok: true` mit einem Paar,
  Zustand `Idle`, zwei Paare nicht abgeglichen und nicht genannt. Beim Mitglied: `Submitted` folgt dem Ergebnis `ok`,
  die quittierte Anfrage läuft nicht erneut, die zwei Paare gleicht erst der nächste Hintergrundlauf ab.
- Geforderte Änderung: die nicht gelaufenen Paare als „abgebrochen“ melden und `ok` dann falsch setzen.

### Hinweise

**R2-N-01 (P2) – A-04 erkennt eingefrorene Schreibfehler am Text, für jedes Setup.** Beleg:
`transfer/src/bisync/os/shared/orchestration.rs:406-422` (`take_frozen_errors` im `finish` jedes Laufs),
`transfer/src/bisync/core/frozen.rs:93-99`. Fehlerfall: ein Fehlertext, der mit „Eingefroren“ beginnt oder „:
Eingefroren“ enthält (z. B. ein Dateiname „Eingefroren….md“ am Anfang der Meldung), wird auch bei gewöhnlichen Setups
als `frozen` gezählt: Fehlerzahl gesenkt, Einordnung `Cancelled` ohne Rückstellung und ohne Fehlermeldung. Die Grenze
steht in der (noch nicht committeten) Oberflächendoku. Empfehlung: Erkennung über ein eigenes Kennzeichen im
Fehlereintrag statt über den Text.

**R2-N-02 (P2) – Vom Host abgelehnte Läufe gewöhnlicher Setups laufen ohne Rückstellung wieder.** Beleg:
`transfer/src/syncjobs/os/shared/job_state_classify.rs:29`. Ein Nutzer-Setup des Hauptgeräts mit anderen Wurzeln in den
Arbeitsordner eines eingefrorenen Mitglieds wird bei jeder Host-Ablehnung `Cancelled` (Auslöser bleibt) und läuft bei
jedem Auslöser erneut vollständig über Share, solange X arbeitet; vorher endete es `Failed` mit Rückstellung.
Plan-konform (B3-03/B7-04), Last nicht bewertet; in der Doku als Folge nennen.

**R2-N-03 (P2) – Unlesbarer Markenordner sperrt jede Paarsperre.** Beleg: `transfer/src/bisync/os/shared/pair_lock.rs:93-99`
gibt jeden Lesefehler von `freeze_marks::reasons` zurück; `freeze_marks.rs:89-96` → `all()` `:100-109` reicht Fehler
außer `NotFound` weiter. Ist `<sync-daten>/project-frozen/` unlesbar (Rechte), scheitert jeder Lauf, jede Konfliktlösung und jede
Wiederherstellung **aller** Setups, auch ohne Projekt. Sicher („lieber nicht schreiben“), weicht aber von der
Matrixzeile „Paarsperre: ohne Marke unverändert“ ab; in `docs/GOTCHAS.md` oder der Doku nennen.

**R2-N-04 (P2) – Gleichzeitiges Lesen eines Mitgliedszustands erzeugt eine falsche Meldung „ungültige Projektdatei“.**
Beleg: `engine/src/project/os/shared/member_state.rs:234-236`; `pair_gate.rs:88-100` liest außerhalb der Store-Sperre
und vergleicht darunter neu. Lesen Takt und Lauf-Faden dieselbe neue Datei, verarbeitet der erste sie, der zweite
findet sie unter der Sperre als „kleiner“ und vermerkt „Folgenummer … kleiner als die zuletzt verarbeitete“ in `status`,
obwohl keine Datei verworfen wurde. Gleiche Folgenummer (`Equal`) wäre der richtige Fall; Empfehlung: nur echte
Rückschritte melden.

**R2-N-05 (P2) – A-18: `remove_member` während eines Auftrags des Hauptgeräts entfernt die Marke `hub` auch für
Nutzer-Setups mit denselben Wurzeln.** Beleg: `engine/src/project/os/shared/members.rs:139-158`. Ein Nutzer-Setup mit
genau den Wurzeln eines Paars des entfernten Mitglieds (N3-02) verliert damit das Einfrieren während des laufenden
Auftrags. Läuft `remove_member` aus dem Takt (`tick.rs:130-136`, `left`), während der Lauf-Faden ein Paar desselben
Mitglieds ausführt, schreibt `persist_as` danach einen Job-Zustand für das bereits entfernte Setup (verwaister Zustand,
kein Datenverlust). Folge von A-18 in die Doku aufnehmen.

**R2-N-06 (P2) – A-17 schwächt die Signaturregel.** Beleg: `engine/src/project/os/shared/resolve_course.rs:78-92` prüft
gegen den gespeicherten Konflikt, den der frische Lauf zuvor über `record_conflicts`
(`job_project_run.rs:162-177`, Aufruf nach dem Lauf) schon ersetzt hat. Ein sofort wiederholtes `resolve` überschreibt die
inzwischen geänderte verlierende Seite, die der Agent nicht neu gelesen hat; die Fassung sichert die Versionierung des
Setups (30 Tage). Begründung in `fortschritt.md` ist nachvollziehbar und die Grenze ist in der Oberflächendoku genannt;
die Ablehnungsmeldung sollte „vor dem erneuten `resolve` die Datei neu lesen“ enthalten.

## 2. Prüfung (a): Vollständigkeit gegen Plan und Tor-1-Auflagen

| Plananforderung | Stand im Code | Urteil |
|---|---|---|
| C1 Hauptgerät, ein Setup je Paar und Arbeitsordner, Basis nur auf dem Hauptgerät | `jobs.rs:72-106` (`wanted`; Seite A Hauptgerät `:85`, Seite B Mitgliedsort `:86`) | erfüllt |
| C1 nur Direktkontakte, Identität über `member.json` | `members_join.rs:236-253`, `members_place.rs:22-55`, `:60-106` (Absender = `remote_device_id`, Signatur mit Kontaktschlüssel) | erfüllt; Ausnahme lokaler Ort R2-B-02 |
| C1 `join` schreibt `member.json`, dann frische Zustandsdatei mit größerer Folgenummer | `member_state.rs:124-172` | erfüllt |
| C1 `add_member` setzt Folgenummern aus `member.json` (B6-04 Nr. 2) | `member_state.rs:249-258`, `members_join.rs:283-286` | erfüllt |
| C1 `remove_member`, `leave`, Auflösen | `members.rs:103-170`, `:175-207`, `:210-292`; Mitglied setzt `dissolved` um: `members_join.rs:359-364` | erfüllt |
| C1 Änderungen nur auf dem Hauptgerät | `members.rs:348-360` | erfüllt |
| C3 „Aufräumen“ (A-33) | `cleanup.rs:113-261`; Kennungen für `status` ohne Share-Verbindung `:357-391` | erfüllt |
| C4 Einfrier-Marken je Ursache, `create_new`, `AlreadyExists` = gesetzt | `transfer/src/bisync/os/shared/freeze_marks.rs:61-86` | erfüllt |
| C4 Prüfung in der Paarsperre nach `try_lock`, `FrozenPair` Art `Other`, `acquire_wait` sofort zurück | `pair_lock.rs:89-121`, `:198-223` | erfüllt |
| C4 `PairReadLock`, `PairProbe`, Trait `PairHeld` versiegelt, schreibende Funktionen nur `&PairLock` | `pair_lock.rs:26-81`; lesende Nehmer `preview.rs:73`, `recorded_paths.rs:26`, `merge_resume.rs:18`; `PairProbe` ohne `PairHeld` | erfüllt |
| C4 Reihenfolge Zustand → Marken (Hauptgerät `start`, `submit`) | `start.rs:194-221`, `:237-266`; `submit.rs:75-88` | erfüllt; Beitrittszweig R2-B-01 |
| C4 Marke `member-<X>` nach Folgenummer-Regel unter der Store-Sperre | `pair_gate.rs:96-113`, `member_state.rs:219-244` | erfüllt |
| C4 Bestätigung auf dem Hauptgerät, `pending`/`confirmed` | `freeze.rs:185-228`, `work.rs:56-109`, `tick.rs:117-122` | teilweise: R2-B-01 |
| C4 Mitglied startet (Schritte 1–4), `StartReport` mit `host_quiet`, Antwort, Neu-Lesen-Hinweis | `start.rs:83-136`, `:291-350` | erfüllt |
| C4 Lauf eines Mitgliedspaars Schritte 1–5, 30-s-Sperre nach Fehlschlag | `pair_gate.rs:22`, `:41-50`, `:70-166`; `job_project_run.rs:54-72` | erfüllt |
| C4 kein Lauf bei eigenem `Active` des Hauptgeräts | `job_project.rs:317-324`, `job_project_run.rs:32` | erfüllt |
| C4 eingefrorene Setups im Hintergrund vor dem Laufkennzeichen | `job.rs:33-36`, `job_project.rs:167-251` | erfüllt; Protokollzeile R2-B-05 |
| C5 Projektsperre vor Laufkennzeichen und Paarsperre, Wartezeiten 0 s / 600 s | `run_lock.rs`, `job_project.rs:133-162`, `:295-311`; Paarsperre über `AttemptWith.lock_wait` (`job_project_run.rs:111`, `job.rs:245-247`) | erfüllt |
| C5 `run_project_job` mit `started` des Aufrufers, `Heartbeat::Own`, `own_writes` nur im Dienst | `job_project.rs:256-385`, `job.rs:248-272` | erfüllt; Speicherfehler R2-B-04 |
| C5 Abgabe Hauptgerät, wartende Abgaben der Mitglieder | `submit.rs:69-155` | erfüllt; Abbruch R2-B-07 |
| C5 Abgabe Mitglied (`Submitted`, Anfrage, 10 min Warten) | `submit.rs:201-274`, `member_reply.rs:103-167` | erfüllt |
| C5 Antwortdatei mit mehreren Schreibern unter der Store-Sperre (A-08) | `answers.rs:29-69` | erfüllt |
| C5 Anfragenliste, jede `id` höchstens einmal | `requests.rs:102-223`, `core/work.rs:345-365` | erfüllt |
| C5 Sonderfälle „Hauptgerät arbeitet“, „pausiert“ | `requests.rs:136-176`, `resolve.rs:228` | erfüllt |
| C5 Sicherheitsstopps nur im Bericht, Bestätigung nur durch den Nutzer | `job_project_run.rs:92-104`, `:135-147`; `project` bestätigt nicht | erfüllt |
| C5 Konflikte aus Hintergrundläufen | `pair_gate.rs:222-288`, `job_project_run.rs:157-177` | erfüllt |
| C5 Lösen `this`/`other`/`both`, Signaturregel, 16 MiB | `resolve.rs:212-296`, `resolve_course.rs:26-140`, `resolve_both.rs:44-124` | erfüllt; A-17 R2-N-06 |
| C5 unterbrochenes `both` mit gespeicherten Eingaben | `resolve_course.rs:29-34`, `:96-122`; `resolve_both.rs:125-190`; `job_project_run.rs:187-230` | erfüllt |
| C9 zwei Fäden, Steuerkennzeichen, `runs_active`, Beenden | `project_tick.rs`, `run_loop.rs` (+2 Zeilen), `run_loop_stop.rs:26`, `auto_update.rs:49` | erfüllt; Wettlauf R2-B-03 |
| C9 Takt Hauptgerät (Zustände, Marken, Antworten, `left`, Lebenszeichen, Kennungen) | `tick.rs:73-158`, `confirm_member` `:161-215` | erfüllt |
| C9 Takt Mitglied (Antwort, `project.json`, `dissolved`, Freigabeprüfung, eigene Zustandsdatei, Lebenszeichen) | `tick.rs:217-239`, `ensure_own_state` `:243-277`, `watch_heartbeat` `:281-…`; Übernahme von `project.json`/`dissolved` über `members_join.rs:314-365` | erfüllt |
| M5 `KeepRules` im Walk, Host-Muster, Echtzeitfilter, Fingerabdruck nur mit Regeln | `bisync/core/keep.rs`, `snapshot.rs:39-50`, `incremental_collect.rs:420`, `job_triggers.rs:28-46`, `incremental_index_commit.rs:353-358`, `syncjobs/core/validation.rs:46-110`, `:243-292` | erfüllt |
| Setup-Felder, Codec nur bei gesetzten Werten, Schutz verwalteter Setups | `syncjobs/core/types.rs:175-183`, `persistence_codec.rs:22-37`, `:238-240`, `persistence.rs:275-372` | erfüllt |

Tor-1-Auflagen im Bereich R2:

| Auflage | Stand | Urteil |
|---|---|---|
| B7-02 (g) `start` wartet ohne Store-Sperre auf die Host-Sperre | `start.rs:107`, `:139-153` (Warten außerhalb jeder Store-Sperre; Eintrag `host_quiet` danach unter der Sperre) | erfüllt |
| B7-02 Frist der Paar-Halter (120 s) außerhalb der Store-Sperre | `start.rs:227-231`, `freeze.rs:234-254` | erfüllt |
| B7-04 Einordnung einer Host-Ablehnung als `frozen` | `orchestration.rs:200-204`, `:217-221` (Paarsperre und alte Kennungen), `:406-422` (Schreibfehler), `job_state_classify.rs:29`, `:68-79`; Gegenstück im Client (`FsErrorKind::Frozen` → `PermissionDenied` mit `FrozenPair`) gehört zu einem anderen Bereich; der Vertrag (`frozen_pair` erkennt jede `ErrorKind`, Text beginnt mit „Eingefroren“) ist in `frozen.rs:46-59`, `:84-99` erfüllt | erfüllt; R2-N-01 |
| N7-03 Nr. 2 `status` liest keine Mitgliedszustände; Marke `member-<X>` nur aus dem Takt | `service.rs` ruft weder `read_member` noch `read_fresh`; Marken nur über `pair_gate::read_member` aus Takt und Läufen | erfüllt |
| N7-03 Nr. 3 `running` gestrichen | `HubReplyFile`-Felder `answer`/`result` (`answers.rs:29-57`, `requests.rs:210`, `tick.rs:204-215`) | erfüllt |
| N7-03 Nr. 4 eine Fassung von `start` | `start.rs:51-69` (Feld `state`, A-11) | erfüllt |
| N7-03 Nr. 5 „unterbrochene Zusammenführung (beide behalten)“ | `pair_gate.rs:324-331`, `job_project_run.rs:227`, `resolve_both.rs:185` | erfüllt |
| N7-03 Nr. 8 Neubildung der Kennung in `status`/`write_check`, alte Kennung → `pending` | nicht umgesetzt | R2-B-01 |
| N7-03 Nr. 9 `start` zieht Lösungsanfragen zurück; „abgelehnt: eingefroren“ | `start.rs:318-337`, `:356-376`; `resolve.rs:254-255`, `:297-312` | erfüllt (A-35) |
| N7-03 Nr. 10 `migrate` nimmt alte Kennungen lesend | `backend_identity_migration.rs:15-19`, `:94`; `PairHeld::acquire_alongside` (`pair_lock.rs:69-80`) | erfüllt |

## 3. Prüfung (b): Abweichungen

| Abw. | Begründet | Wirkung für Nutzer/Agenten dokumentiert | Bemerkung |
|---|---|---|---|
| A-03 | ja: `job.rs` 458 Zeilen nach Auslagerung von `job_tests.rs` und `job_vault.rs` | intern, keine Nutzerwirkung | – |
| A-04 | ja (der Host-Fehler erreicht `Outcome` nur als Text) | ja, Oberflächendoku „A-04“ (nicht committet, R2-B-06) | R2-N-01 |
| A-05 | ja | ja | – |
| A-06 | ja (Signaturen bestehender Aufrufer) | ja | – |
| A-09 | ja (500-Zeilen-Regel) | intern | – |
| A-10 | ja | ja | – |
| A-11 | ja | nein, nur `fortschritt.md` | R2-B-06 |
| A-12 | ja | intern | – |
| A-13 | ja | ja | – |
| A-14 | ja (Liste ≤ 20 statt Zeitgrenze) | ja | – |
| A-15 | ja | intern | – |
| A-17 | vertretbar (Versionierung sichert) | ja | R2-N-06 |
| A-18 | ja für `add_member`/`folders`/`rules` | teilweise: Folge für Nutzer-Setups mit denselben Wurzeln fehlt | R2-N-05 |
| A-23 | ja | ja | – |
| A-33 (Aufräumen) | ja; unlesbare Marke bleibt mit Hinweis (`cleanup.rs:406-424`) | ja | – |
| A-34 (Takt) | ja; nur Änderungen protokolliert (`tick.rs:227-231`) | ja | – |
| A-35 | ja, setzt N7-03 Nr. 9 um und geht darüber hinaus (auch aus `Idle`) | nein: Oberflächendoku beschreibt noch den alten Stand (W-4) | R2-B-06 |
| A-38 | für Tests begründet; für Nutzer nicht | nein: Folge für das Einfrieren fehlt | R2-B-02 |

## 4. Prüfung (c): Zerstörungsfreiheits-Matrix (Zeilen des Bereichs)

| Matrixzeile | Befund am Code | Urteil |
|---|---|---|
| bisync Walk (`keep: None` = bisher) | `snapshot.rs:42-50`: ohne Regeln dieselbe Prüfung wie vorher; `WalkFilter::new` setzt `keep: None` (`:58`); `incremental_collect.rs:420` gleichwertig; Fingerabdruck ändert sich nur mit Regeln (`incremental_index_commit.rs:353-358`) | erhalten |
| Host-Walk (Teilmenge) | `keep.rs:130-160`: nur Ausschlüsse, die keine `!`-Zeile erreichen, plus `fixed`; bei Platzhaltern in `!`-Zeilen nur `fixed` | erhalten |
| Paarsperre | ohne Marke unverändert (`pair_lock.rs:89-110`), außer bei unlesbarem Markenordner | erhalten; R2-N-03 |
| Lesende Nehmer | `PairReadLock` ohne Markenprüfung; Einzelaktion der Vorschau, `resolve.rs`, `merge_recorded.rs`, Versionen bleiben `PairLock` (unverändert) | erhalten |
| Laufklassifikation | ohne `frozen` identische Verzweigung und Texte (`job_state_classify.rs:29-80`) | erhalten; R2-N-01, R2-N-02 |
| Hintergrundläufe eingefrorener Projekt-Setups | ohne Laufkennzeichen (`job_project.rs:209-212`) | erfüllt bis auf R2-B-05 |
| Auto-Update und Beenden | `Activity.project_runs`; Fäden in `stop_daemon` verbunden | erfüllt; R2-B-03 |
| Laufkennzeichen-Erneuerung, eigene Schreibvorgänge | `admit` (`job.rs:93-121`) für `Runner::Daemon` mit derselben Zulassungsregel wie vorher; Beobachter nur im Dienst (`job.rs:248-272`) | erhalten; R2-B-04 |
| Pause | `set_permitted(sync_enabled && permit_mutation)` je Durchgang (`run_loop.rs:148`), Antwort „pausiert“ (`requests.rs:136-137`) | erhalten |
| `RunMark` | Projektsperre vor `admit` (`job_project.rs:295-312`) | erhalten |
| Einzeldatei-Wege | unverändert, nur Paarsperre | erhalten |
| Sync-Setups (Datei) | Schlüssel `project=`, `keep=`, `fixed=` nur bei gesetzten Werten (`persistence_codec.rs:22-37`); `record_result` schreibt über denselben Codec (`results.rs:133`), verliert die Felder nicht | erhalten |
| Bearbeiten/Entfernen verwalteter Setups | `upsert`/`remove` lehnen bei vorhandener `<AD>/projects/<id>.conf` ab (`persistence.rs:277`, `:311`, `:344-372`); verwaiste erlaubt (A-06); Migrationen und Ergebnisschreiben nutzen `write_job` ohne Prüfung | erhalten |
| Sicherheitsstopps | `confirm_block` unverändert; Projektlauf prüft Quelle/Ziel der Bestätigung (`job_project_run.rs:89-104`) | erhalten |
| Sync-Läufe parallel | Setups ohne `project` gehen unverändert durch `run_for` (`job.rs:33-36` nur für `project`) | erhalten |
| Echtzeit-Auslöser | ohne Regeln bisherige Prüfung (`job_triggers.rs:40-46`) | erhalten |
| Retries / Rückstellung | `frozen` und „Zustand nicht lesbar“ → `Cancelled`, keine Rückstellung | wie geplant; R2-N-02 |
| Abbruch | `cancel` bis in `attempt`, Projektsperre und Paarsperre (`run_lock.rs:68-87`, `pair_lock.rs:198-223`) | erhalten; R2-B-03, R2-B-07 |
| Rechte | Freigaben werden nur gelesen; Setups nur über `save_managed`/`remove_managed` | erhalten |
| Backups und Konfliktkopien | `resolve_recorded`/`merge_recorded_for_key` mit Versionierung des Setups (30 Tage, `SyncJob::new`, Test `jobs.rs:206-211`); `both` legt die Konfliktkopie an | erhalten |
| Basis | nur ein Setup je Paar mit Basis auf dem Hauptgerät; fehlgeschlagene Schreibschritte bleiben aus der Basis (unveränderter Ablauf vor `finish`) | erhalten |
| Windows/Linux/Android | Groß/Klein über `platform::fold_case()` (`resolve_course.rs:235-245`, `work.rs:62`); Trennzeichen in `jobs.rs:46-61`; `Spot::Local` nimmt Windows-Laufwerks- und UNC-Pfade (R2-B-02) | erhalten |

## 5. Prüfung (d): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

- **Sperrreihenfolge:** Unter der Store-Sperre stehen nur lokale Schritte; die Lesevorgänge über Share
  (`pair_gate.rs:89-94`, `members_join.rs:324-332`, `member_reply.rs:36-48`, `tick.rs:285-297`) laufen davor. Die
  Veröffentlichungen unter der Sperre (`answers.rs:43-53`, `member_state.rs:52-79`) schreiben in den eigenen Ordner.
  Proben der Paarsperre unter der Store-Sperre warten nicht (`freeze.rs:211`, `tick.rs:178`). Kein Verstoß gefunden.
- **Marken:** Setzen und Entfernen geschehen überall unter der Store-Sperre (`start.rs:219`, `submit.rs:87`,
  `pair_gate.rs:110`, `freeze.rs:220`, `relocate_locked` `:260-292`, `:294-305`, `members.rs:154-158`, `:253-277`, `cleanup.rs:180-200`, `:243`). Eine halb
  geschriebene Marke zählt als Marke (`freeze_marks.rs:127-131`, `pair_lock.rs:93-108`).
- **Fälschung und Wiederholung:** Anfragen, Zustände und Antworten werden mit dem Schlüssel des Direktkontakts geprüft
  und nach Folgenummer gefiltert; ein Mitglied kann nur eigene Konfliktpfade lösen (`resolve_course.rs:163-197`) und nur
  eigene Paare abgeben lassen (`requests.rs:179` mit Filter `:37`). Pfade werden normalisiert (`resolve_course.rs:225-232`).
- **Doppelte Ausführung:** Jede Anfrage läuft unter der Projektsperre; `last_request_id` wird je Schleifendurchgang neu
  gelesen (`requests.rs:119-128`); quittierte Anfragen entfernt das Mitglied als Präfix (`core/work.rs:354-365`).
  `withdraw_resolves` entfernt aus der Mitte; `open_requests` behandelt eine nicht gefundene `id` als „alle offen“, was
  nur noch nicht ausgeführte Anfragen enthält. Kein Fall doppelter Ausführung gefunden.
- **Datenverlust:** Ohne lokalen Mitgliedsort (R2-B-02) und ohne Kennungswechsel (R2-B-01) fand ich keinen Weg, auf dem
  ein Lauf oder eine Lösung in einen eingefrorenen Arbeitsordner schreibt. Überschreibende Wege sichern über die
  Versionierung.
- **Nebenläufigkeit im Dienst:** R2-B-03 (Beenden), R2-N-04 (falsche Meldung), R2-N-05 (verwaister Job-Zustand).

## 6. Prüfung (e): Vertrags- und Projektregeln

- **Schichten:** `transfer` nennt kein Modul von `engine` (`grep "crate::project|crate::daemon|crate::share::"` in
  `transfer/src/bisync`, `transfer/src/syncjobs`: keine Treffer). Der Schutz verwalteter Setups liest nur das Vorhandensein
  von `<AD>/projects/<id>.conf` (`persistence.rs:337-339`), kein Modul aus `engine`.
- **`core/` ohne Plattformcode:** `transfer/src/bisync/core/keep.rs`, `core/frozen.rs` ohne `cfg(windows)`,
  `cfg(target_os)` oder `std::os::*`.
- **`unwrap`/`expect`/`panic!`:** in den Produktionspfaden der gelesenen Dateien keine; Treffer nur in Tests
  (`jobs.rs:194`, `:216`, `run_lock.rs:95-103`, `frozen.rs:120`). Mutex-Vergiftung wird mit `into_inner` behandelt
  (`project_tick.rs`, `pair_gate.rs`, `job_project.rs`).
- **Dateigrößen (`wc -l`/`wc -c`) aller im Bereich geänderten Rust-Dateien:** größte `members.rs` 499 Zeilen / 18 685
  Byte, `run_loop.rs` 486 / 19 534, `cleanup.rs` 483 / 18 026, `daemon/mod.rs` 474 / 17 324, `host_gate.rs` 472 /
  17 409, `persistence.rs` 467 / 15 914; jede Datei unter 500 Zeilen und 50 KiB.
- **Testregister:** 59 Tests in den Dateien des Bereichs (`project/os/shared/{answers,cleanup,freeze,jobs,member_state,
  members*,member_reply,pair_gate,requests,resolve*,run_lock,start,submit,tick,work}*.rs`,
  `daemon/os/shared/{job_project,job_project_run,project_tick,job_tests,job_triggers,auto_update,job_vault,job}.rs`,
  `bisync/core/{frozen,keep,keep_tests}.rs`,
  `bisync/os/shared/{freeze_marks_tests,pair_lock_tests,project_freeze_task_tests,snapshot_keep_tests}.rs`,
  `syncjobs/core/project_sync_task_keep_tests.rs`, `syncjobs/os/shared/{persistence_managed_tests,job_state_classify}.rs`);
  jeder hat eine Zeile in `docs/tests/register.tsv`.

## 7. Gelesene Dateien

- Planung: `docs/plaene/2026-12-08-project-sync/plan.md` (C1, C4, C5, C9, U, Tor-1-Runde 7, Matrix, D, M1–M12),
  `fortschritt.md`, `vier-augen-plan-review-7.md` §7, `docs/oberflaechen/project-sync.md` (Abschnitt 6, Arbeitsbaum).
- Projektmodul (`native/crates/engine/src/project/`): `mod.rs` (Exporte), `os/shared/answers.rs`, `cleanup.rs`,
  `freeze.rs`, `jobs.rs`, `member_state.rs`, `member_reply.rs`, `members.rs`, `members_join.rs`, `members_place.rs`
  (Zeilen 1–100), `pair_gate.rs`, `requests.rs`, `resolve.rs`, `resolve_course.rs`, `resolve_both.rs`, `run_lock.rs`,
  `start.rs`, `submit.rs`, `tick.rs`, `work.rs`, `service.rs` (Zeilen 120–290, für `status`), `core/work.rs`
  (`mark_processed`, `all_confirmed`, `open_requests`, `acknowledge`), `core/policy.rs` (`check_start`, `check_resolve`).
- Dienst (`native/crates/engine/src/daemon/`): `mod.rs` (Änderung), `os/shared/job.rs` (Änderung und `persist`),
  `job_project.rs`, `job_project_run.rs`, `project_tick.rs`, Änderungen in `run_loop.rs`, `run_loop_stop.rs`,
  `auto_update.rs`, `state.rs`, `job_triggers.rs`, `ipc_protocol_mount.rs`, `mount_client_host.rs`.
- Abgleich (`native/crates/transfer/src/`): `bisync/os/shared/pair_lock.rs`, `freeze_marks.rs`, `bisync/core/frozen.rs`,
  `bisync/core/keep.rs`, Änderungen in `bisync/mod.rs`, `orchestration.rs`, `orchestration_plan.rs`,
  `backend_identity_migration.rs`, `merge_resume.rs`, `preview.rs`, `recorded_paths.rs`, `replacement_recovery.rs`,
  `incremental_collect.rs`, `incremental_index_commit.rs`, `run_log_lines.rs`, `snapshot.rs`; `syncjobs/core/types.rs`,
  `validation.rs`, `syncjobs/mod.rs`, `os/shared/job_state_classify.rs`, `persistence.rs`, `persistence_codec.rs`
  (Änderungen), `job_state_store.rs` (Zeilen 160–236).
- Zur Klärung einzelner Befunde: `native/crates/core/src/support_dirs.rs:8-13`,
  `native/crates/core/src/creds/os/private_storage_{unix,windows}.rs` (`create_file`), Aufrufer von `syncjobs::upsert`/
  `remove` (`grep`), `docs/tests/register.tsv` (Abgleich der Testnamen).

## 8. Offene Fragen

- Ob die Desktop- und Android-Oberfläche für `add_member` einen lokalen Pfad oder ein Netzlaufwerk anbieten (Bereich
  der Oberflächen, nicht geprüft) – davon hängt ab, wie wahrscheinlich R2-B-02 im Alltag ist.
- Ob der geplante Suite-Fall „keine Protokollzeile“ das Job-Protokoll oder das Dienstprotokoll prüft (R2-B-05); die
  Suite `native/test-project-sync-task.py` gehört nicht zu meinem Lesebereich.
- Ob `job_supervisor.rs` (Aufzeichnung abgestürzter Läufe, Zeilen 184–201) eine Laufmarke `Runner::Daemon` des
  Lauf-Fadens mit eigenem `started` als abgestürzt wertet; nicht im Lesebereich, nicht geprüft.
