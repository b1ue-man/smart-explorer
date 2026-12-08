# Project Sync – Fortschritt

Stand: 2026-12-08. Plan: `plan.md` (Fassung 8). Tor 1: Runde 7 `approved` (0 P0/P1, 8 P2 eingearbeitet).

## Meilensteine

| M | Stand | Commit | Abweichungen |
|---|---|---|---|
| M1 | umgesetzt (Kern: Typen, Arbeitszustand, Regeln über `KeepRules`, Schreibregeln, signierte Dateien); Übersetzungsprüfung lokal | – | A-02, A-07 |
| M2 | umgesetzt (Speicher, Cache, signierte Projektdateien, Mitgliedszustand, Antwortdatei); Übersetzungsprüfung lokal | – | A-08 |
| M3 | offen | – | – |
| M4 | Teil Sync-Schicht umgesetzt (Auftrag B: Einfrier-Marken, `PairLock`-Prüfung, lesende Nehmer, `Outcome.frozen`); Rest offen | – | A-04 |
| M5 | umgesetzt (Auftrag A: Setup-Felder `project`/`keep`/`fixed`, `KeepRules`, Walk, Host-Muster, Echtzeitfilter, Schutz verwalteter Setups; Änderungsstrom und Fingerabdruck durch den Hauptagenten) | – | A-01, A-02, A-03, A-05, A-06 |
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
  `include_str!`. Auslagerung erst, wenn M4/M10 dort Code hinzufügt.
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

## Offene Punkte aus der Integration

- `bisync::Outcome.frozen` erscheint noch in keinem Protokoll: `run_log_lines::outcome_lines` (Job-Protokoll) und
  `gui/src/app/core/bisync_ui.rs:241` (Ad-hoc-Abgleich zeigt ein eingefrorenes Ergebnis als „ok“). Umsetzung in
  M4 (Protokoll) und M9 (Desktop).
