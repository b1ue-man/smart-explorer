# Vier-Augen-Prüfung der Umsetzung (Tor 2) – Nachbesserung nach Suite-Lauf 1, Runde 3

Gegenstand sind die zwei Commits, die die Befunde des Protokolls `vier-augen-umsetzung-review-suite1-runde2.md`
(Kandidat `45a123c5`, Urteil `revisions`) beheben:
- `dd3d1c21`: Code:
  - `native/crates/mobile/src/mobile/os/shared/domains/project.rs` (`notify`);
  - `native/crates/engine/src/project/os/shared/pair_gate_signature_tests.rs` (zwei neue Fälle fehlerhafter Texte).
- `5854c167`: Doku:
  - `docs/plaene/2026-12-08-project-sync/fortschritt.md` (Zeile RS1-B-02 und neuer Abschnitt „Tor 2 der
    Nachbesserung, Runde 2“);
  - `docs/TODO.md` (Zeile PROJECT-SYNC);
  - das Protokoll `vier-augen-umsetzung-review-suite1-runde2.md`.

- **Datum:** 2026-12-09.
- **Kandidat:** `main` bei `5854c16756dd7d221e7050c1fe7293a7ca3225f6`.
  - `git rev-parse HEAD` und `git rev-parse origin/main` gaben beide diesen Stand aus. `origin/main` ist die lokale
    Verfolgungsreferenz; den Stand auf GitHub selbst habe ich nicht abgefragt.
  - `git status --short` war leer.
- **Geprüft:** `git diff 45a123c5..5854c167` (5 Dateien) und der unveränderte Code, von dem eine Aussage abhängt (Liste in
  Abschnitt 8). Frühere Runden habe ich nicht erneut geprüft.
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Ein Werkzeug `skill_message` gab es in dieser Sitzung nicht: Die Werkzeugsuche nach „skill_message“ fand keines.
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet.
  - Grundlage sind der Auftrag `/tmp/aw/t2s3/brief.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle: Read, `sed`, `awk`, `grep`, `cat`, `wc`, `ls`; `git diff`, `git show`, `git log`,
  `git grep`, `git rev-parse`, `git status`.

  Nicht verwendet: `cargo`, `rustc`, `rustfmt`, `clippy`; Tests, Installationen; Commits, Pushes, Agenten.

  Außer diesem Protokoll habe ich keine Datei angelegt oder geändert.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check -p smart_explorer_mobile -p smart_explorer_engine --lib --tests` unter Linux bei `dd3d1c21`: Exit 0,
    keine Warnung und kein Fehler in einer geänderten Datei. Das belegt, dass `&crate::project::is_project_locator` in
    `&dyn Fn(&str) -> bool` umgewandelt wird.
  - rustfmt (Edition 2021): kein Unterschied in den zwei geänderten Rust-Dateien.
  - Clippy ist auf dem Rechner nicht installiert und lief nicht.
  - Kein Test lief lokal (AGENTS.md: Tests nur in der Remote-Suite).
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`;
  - `M/` = `native/crates/mobile/src/mobile/os/shared/`;
  - `FS` = `docs/plaene/2026-12-08-project-sync/fortschritt.md`;
  - `SZ` = `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`;
  - `R n` = Zeile n von `docs/tests/register.tsv`.
  - Zeilenangaben gelten für `5854c167`.

## 1. Urteil

Urteil: approved

- Offen: 0 × P0, 0 × P1, 2 × P2 (RS3-N-01, RS3-N-02).
- Grund: RS2-B-01, RS2-N-01 und RS2-N-02 sind behoben. Die Änderung in `notify` lässt das Verhalten gleich, die zwei
  neuen Testfälle halten gegen `signature_unchanged`, und auf keiner geänderten Zeile ist ein Clippy-Befund zu erwarten.
  Die zwei P2-Hinweise betreffen eine Restlücke des Tests und den Wortlaut der TODO-Zeile.

## 2. Status der RS2-Befunde

| Befund | Status | Beleg bei `5854c167` |
|---|---|---|
| RS2-B-01 (P1) | behoben | `M/domains/project.rs:281` lautet `rt.drop_backends(&crate::project::is_project_locator);`. Der Abschluss `\|key\| crate::project::is_project_locator(key)` ist entfernt; die Zeile enthält keinen Abschluss mehr, `clippy::redundant_closure` hat keinen Ansatzpunkt. Gleiches Verhalten: Abschnitt 3.1. |
| RS2-N-01 (P2) | behoben | `FS:503` beginnt mit „Punkte 1, 2 und 4 behoben, Punkt 3 (Befunde in `cli`, `gui`, `mobile`) mit RS2-B-01 (Runde 2)“ und endet weiter mit „Befunde dort auf geänderten Zeilen sind möglich“. `docs/TODO.md:52` nennt „(RS1-B-02 Punkt 3, ein Clippy-Befund in `mobile`, mit RS2-B-01 in `dd3d1c21`)“. Die Spalte „Commit“ von `FS:503` nennt weiter nur `32ac0521`; `dd3d1c21` steht in der Zeile RS2-B-01 (`FS:516`) direkt darunter, auf die `FS:503` verweist. Das genügt. Rest zum Wortlaut der TODO-Zeile: RS3-N-02. |
| RS2-N-02 (P2) | behoben | `P/pair_gate_signature_tests.rs:49` `"21:1700000000123:zz"` und `:50` `"x:1700000000123:0"`, beide in der Schleife `:42-53` mit `assert!(!signature_unchanged(Some(&plain), text), "{text}")`. Genau die zwei Fälle, die RS2-N-02 empfahl. Beide halten (Abschnitt 3.2). Restlücke beim Größenfall: RS3-N-01. |

## 3. Frage 1 – Behebung, Verhalten von `notify`, neue Testfälle, Registerzeile

### 3.1 `notify`: gleiches Prädikat auf jedem Schlüssel

- **Vorher** (`45a123c5`, gleiche Zeile 281): `rt.drop_backends(&|key| crate::project::is_project_locator(key));`.
- **Nachher** (`M/domains/project.rs:281`): `rt.drop_backends(&crate::project::is_project_locator);`.
- **Ziel des Aufrufs:**
  - `M/runtime.rs:254-256`: `drop_backends(&self, matches: &dyn Fn(&str) -> bool)` ruft
    `self.inner.pool.retain(|key| !matches(key))`.
  - `M/pool.rs:115-117`: `retain(&self, keep: impl Fn(&str) -> bool)` ruft `lock(&self.entries).retain(|key, _|
    keep(key))`, also das Prädikat genau einmal je Schlüssel des Pools.
- **Die Funktion:** `native/crates/engine/src/project/core/locator.rs:66-68`
  `pub fn is_project_locator(locator: &str) -> bool { rest_of(locator).is_some() }`.
  - Nicht generisch, keine Seiteneffekte; `rest_of` (`:70-73`) liest nur den Text.
  - Erreichbar als `crate::project::is_project_locator` über `native/crates/engine/src/project/mod.rs:50-53`
    (`pub use self::core::locator::{is_project_locator, …}`), `native/crates/engine/src/lib.rs:46` (`pub mod project;`)
    und `native/crates/mobile/src/lib.rs:7` (`pub use smart_explorer_engine::*;`). Derselbe Pfad stand schon im
    Abschluss.
- **Ergebnis:** Der alte Abschluss gab seinen Parameter unverändert an dieselbe Funktion weiter und fing nichts ein.
  Beide Formen liefern für jeden Schlüssel denselben Wert. Das Verhalten von `notify` ist unverändert: Pool-Einträge
  mit Schema `project://` (ohne Rücksicht auf Groß- und Kleinschreibung, `:72`) schließen, danach die Ereignisse
  `projects` (`:282`) und `jobs` (`:283`).
- **Übersetzung:** Die Umwandlung des Funktionselements in `&dyn Fn(&str) -> bool` belegt der `cargo check` des
  Hauptagenten (Kopf). Das Modul `mobile` ist unter Linux nur in Testbauten übersetzt
  (`native/crates/mobile/src/lib.rs:12` `cfg(any(target_os = "android", all(unix, test)))`); der Beleg lief mit
  `--tests` und deckt die Zeile damit ab. Für Android ist der Code derselbe; die Umwandlung hängt nicht vom Ziel ab.

### 3.2 Die zwei neuen Testfälle gegen `P/pair_gate.rs:341-361`

Ausgangswerte: `plain = sig(21, 1_700_000_000_123, 0)` (`P/pair_gate_signature_tests.rs:17`);
`signature_text(Some(&plain))` ist nach `P/pair_gate.rs:328` `"21:1700000000123:0000000000000000"`.

- **`"21:1700000000123:zz"`:**
  - `:342`: Text ungleich, weiter.
  - `:345-347`: `now` ist `Some`, weiter.
  - `:348-352`: `splitn(3, ':')` liefert `"21"`, `"1700000000123"`, `"zz"`, drei Teile.
  - `:353-358`: `u64::from_str_radix("zz", 16)` scheitert → `false`.
  - `assert!(!false)` hält.
  - Trennschärfe: Größe und Zeit gleichen `plain`, und weil `plain.hash == 0` ist, ergäbe `:360` für jeden beliebigen
    Ersatzwert des Hashes `true`. Jede Änderung, die einen unlesbaren Hash hinnimmt (gleich welcher Ersatzwert), macht
    den Test rot. Das ist der in RS2-N-02 genannte Fehlerfall.
- **`"x:1700000000123:0"`:**
  - `:342`: Text ungleich (`"0"` statt `"0000000000000000"`, `"x"` statt `"21"`), weiter.
  - `:348-352`: drei Teile `"x"`, `"1700000000123"`, `"0"`.
  - `:354`: `"x".parse::<u64>()` scheitert → `false`.
  - `assert!(!false)` hält.
  - Trennschärfe: Zeit gleich, Hash 0. Eine Änderung, die die Größe bei Lesefehler nicht vergleicht oder `now.size`
    einsetzt, ergäbe `true` und macht den Test rot. Eine Änderung, die eine unlesbare Größe als 0 liest, ergäbe
    `21 == 0` → `false` und bliebe unentdeckt (RS3-N-01).
- **Kommentar `:48`** „Size and time as `plain`: only the unreadable part differs.“: trifft auf beide Fälle zu. Beim
  zweiten Fall ist der Hash `"0"` dem Wert nach gleich dem Hash von `plain`.
- **Übrige Fälle** `:43-47` sind unverändert; ihre Prüfung steht im Protokoll der Runde 2, Abschnitt 4.
- **Kopfkommentar `:1-4`** („… and a malformed text are“ eine Änderung) bleibt richtig.

### 3.3 Registerzeile R 7360

- Testname und Datei sind unverändert (`project_sync_task_signature_rule_ignores_only_a_one_sided_hash`,
  `P/pair_gate_signature_tests.rs`). Eine Änderung der Zeile ist nach AGENTS.md („test register“) nicht nötig: kein
  Test hinzugefügt, entfernt, umbenannt oder verschoben.
- Der Text nennt „ein fehlerhafter Text gelten als geändert“. Die zwei neuen Fälle sind fehlerhafte Texte; die Zeile
  deckt den Rumpf weiter vollständig ab.
- Die neuen Fälle stehen im bestehenden Test statt in einem neuen Test (AGENTS.md: gleiches Verhalten wird ein Fall des
  vorhandenen Tests).
- `SZ:502-504` („fehlerhafter Text geändert“) passt ebenfalls weiter.

## 4. Frage 2 – Clippy, Regression, Projektregeln

### 4.1 Clippy auf den geänderten Zeilen

Clippy lief nicht; die Einschätzung beruht auf Lesen. Geänderte Zeilen sind `M/domains/project.rs:281` und
`P/pair_gate_signature_tests.rs:42-51`. Beide Dateien sind seit `v0.5.220` neu (`git log --diff-filter=A`: `626ac060`
und `32ac0521`), die Suite wertet also jede ihrer Zeilen als geändert.

- **`M/domains/project.rs:281`:**
  - `redundant_closure`: kein Abschluss mehr.
  - `needless_borrow`: greift nicht. Der Parameter `matches` hat den Typ `&dyn Fn(&str) -> bool`; ohne `&` übersetzte
    der Aufruf nicht, das `&` ist also nötig.
  - `needless_borrows_for_generic_args`: greift nicht, `drop_backends` ist nicht generisch (`M/runtime.rs:254`).
  - Einen Standard-Lint, der ein geliehenes Funktionselement als `&dyn Fn` beanstandet, kenne ich nicht (Annahme,
    nicht durch einen Lauf belegt).
- **`P/pair_gate_signature_tests.rs:42-51`:** ein Array aus sieben `&str` als Schleifenquelle und eine
  Kommentarzeile. Kein Standard-Lint mit Ansatzpunkt; `for … in [ … ]` über ein Array ist in Edition 2021 Iteration
  nach Wert. Die Zeile `:52` mit `"{text}"` ist unverändert.
- **rustc-Warnungen:** keine in einer geänderten Datei (Beleg des Hauptagenten).

Ergebnis: Ich erwarte keinen neuen Clippy-Befund auf einer geänderten Zeile.

### 4.2 Regression, Datenverlust, Sicherheit

- Produktverhalten: unverändert (Abschnitt 3.1). Die Testdatei ist nur in Testbauten übersetzt
  (`P/pair_gate.rs:417-419`: `#[cfg(test)]`, `#[path = "pair_gate_signature_tests.rs"]`, `mod signature_tests;`;
  `git diff --stat 45a123c5..5854c167` für `pair_gate.rs` ist leer).
- Der Test wird strenger, nicht laxer; beide neuen Fälle halten gegen den heutigen Code (Abschnitt 3.2). Der Job
  `functional` führt ihn über den Präfix `project_sync_task_` aus, `crates-task` über die Registerzeile; ein
  Fehlschlag durch die neuen Fälle ist nicht zu erwarten.
- Datenverlust, Sicherheit: keine Wirkung.

### 4.3 Projektregeln

- **Dateigrößen** (`git show 5854c167:<Datei> | wc -l -c`):
  - `P/pair_gate_signature_tests.rs`: 54 Zeilen, 2 042 Byte;
  - `M/domains/project.rs`: 298 Zeilen, 11 796 Byte.

  Beide unter 500 Zeilen und 50 KiB.
- **Crate-Schichten:** `mobile` nennt `crate::project` aus `engine` über den Rück-Export
  `native/crates/mobile/src/lib.rs:7`; `mobile` → `engine` ist die erlaubte Richtung (AGENTS.md, D13). Der Pfad stand
  schon vorher in der Zeile. Die Testdatei liegt in `engine` und nennt nur `super::*` und `crate::vfs::Sig`
  (`:5-6`, unverändert).
- **`core`/`os`:** Keine Plattform-Imports in den geänderten Zeilen.
- **Commits:** `dd3d1c21` enthält genau die zwei Rust-Dateien, `5854c167` genau die drei Doku-Dateien
  (`git show --stat`).
- **Graph-Auffrischung:** nach AGENTS.md nach jeder Änderung an nativem Quelltext fällig. `docs/TODO.md:52` begründet
  das Fehlen mit „Werkzeug für diesen Nutzer nicht installiert“. Das ist kein neuer Befund dieser Runde; ob das Werkzeug
  fehlt, habe ich nicht geprüft.

## 5. Frage 3 – Doku

- **`FS:503`** (Zeile RS1-B-02): richtig. Punkte 1, 2 und 4 behoben (Protokoll Runde 2, Abschnitt 2), Punkt 3 über
  RS2-B-01; der Satz „Befunde dort auf geänderten Zeilen sind möglich“ bleibt. Spalte „Commit“: siehe Tabelle in
  Abschnitt 2, Zeile RS2-N-01.
- **`FS:509-512`:** richtig. Kandidat `45a123c5` und `revisions` mit RS2-B-01 (P1) stimmen mit dem Protokoll der
  Runde 2 (Kopf, Abschnitt 1) überein; „alle RS1-Befunde außer Punkt 3 von RS1-B-02 behoben“ entspricht dessen
  Abschnitt 1. „Doku-Commit Suite 1 Runde 2“ ist `5854c167`; die Umschreibung ist eindeutig.
- **`FS:516`** (RS2-B-01): richtig, Datei, Funktion, neuer Ausdruck und Commit `dd3d1c21` stimmen. Der Pfad ist relativ
  zu `native/crates/` wie die übrigen Zeilen der Tabellen ab `FS:489`.
- **`FS:517`** (RS2-N-01): richtig, beide genannten Stellen nennen Punkt 3 getrennt.
- **`FS:518`** (RS2-N-02): richtig, beide Fälle stehen in `P/pair_gate_signature_tests.rs:49-50` und tragen Größe und
  Zeit von `plain`.
- **`docs/TODO.md:52`:** die Angaben stimmen: `dd3d1c21` behebt RS2-B-01; „Offen: Tor 2 dieser Behebung, zweiter Lauf
  derselben Remote-Suite `.github/workflows/project-sync-task.yml`, Release“ gilt bei `5854c167` weiter. Zum Wortlaut
  „ein Clippy-Befund in `mobile`“: RS3-N-02.
- **Protokoll der Runde 2** (`vier-augen-umsetzung-review-suite1-runde2.md`): bei `5854c167` vollständig eingecheckt
  (530 Zeilen, endet mit dem Abschnitt „Geschrieben“). Urteil, Befund-IDs und Stufen stimmen mit `FS:511-518` und
  `docs/TODO.md:52` überein. Seinen Inhalt habe ich nicht erneut geprüft (Auftrag: frühere Runden nicht erneut
  prüfen). Seine Zeilenangaben zu `P/pair_gate_signature_tests.rs` (`:8-45`, `:42-44`) gelten laut seinem Kopf für
  `45a123c5` und sind dort richtig.
- **Weitere Verweise:** `git grep` nach `pair_gate_signature`, `signature_rule_ignores`, `domains/project.rs:28`,
  `redundant_closure`, `21:1:zz` und `1700000000123` in `docs` (ohne die Prüfprotokolle) und
  `native/test-project-sync-task.py` findet nur `FS:506`, `FS:516`, `FS:518`, `SZ:502` und R 7360. Keine dieser Stellen
  nennt eine Zeilennummer der Testdatei. Die einzige Zeile in `M/domains/project.rs` wurde ersetzt, nicht eingefügt;
  Verweise auf andere Zeilen dieser Datei (`docs/oberflaechen/project-sync.md:306` `domains/project.rs:12-13`) bleiben
  richtig.

## 6. Befunde

### RS3-N-01 (P2) – Der Fall `"x:1700000000123:0"` entdeckt eine als 0 gelesene unlesbare Größe nicht

- **Beleg:** `P/pair_gate_signature_tests.rs:50` prüft den Text gegen `plain` mit Größe 21 (`:17`). `P/pair_gate.rs:360`
  vergleicht `now.size == size`.
- **Fehlerfall:**
  - Eine spätere Änderung ersetzt in `P/pair_gate.rs:354` `size.parse::<u64>()` durch eine Form, die bei Lesefehler 0
    nimmt (`unwrap_or(0)` oder `unwrap_or_default()`).
  - Der Fall `:50` ergibt dann `21 == 0` → `false`, der Test bleibt grün.
  - Falsch ist dann nur der Fall einer jetzt leeren verlierenden Datei (Größe 0) mit gleicher Änderungszeit und einem
    beschädigten Konfliktdatensatz, dessen Größenteil unlesbar ist. `signature_unchanged` hielte sie für unverändert,
    `resolve` überschriebe sie; die Versionierung des Setups sichert die überschriebene Fassung (C5-11).
  - Kein heutiger Fehler: Der Code bei `5854c167` lehnt jede unlesbare Größe ab (`:353-358`).
- **Nötige Änderung (Empfehlung, keine Bedingung):** einen Fall mit leerer Datei aufnehmen, z. B.
  `assert!(!signature_unchanged(Some(&sig(0, 1_700_000_000_123, 0)), "x:1700000000123:0"));`. Er muss `false` ergeben.
  Unterbleibt er, bleibt nur die beschriebene Lücke.

### RS3-N-02 (P2) – `docs/TODO.md:52` nennt RS2-B-01 „ein Clippy-Befund“ ohne Hinweis, dass Clippy ihn nicht meldete und weitere möglich sind

- **Beleg:**
  - `docs/TODO.md:52`: „behoben in `32ac0521` (RS1-B-02 Punkt 3, ein Clippy-Befund in `mobile`, mit RS2-B-01 in
    `dd3d1c21`)“.
  - Das Protokoll der Runde 2 leitet RS2-B-01 durch Lesen ab („Einschätzung: sicher genug für P1. Clippy lief nicht.“,
    Abschnitt 7) und nennt weitere typabhängige Befunde in `cli`, `gui`, `mobile` „nicht ausschließbar“ (Abschnitt
    3.3).
  - `FS:503` behält „Befunde dort auf geänderten Zeilen sind möglich“; die TODO-Zeile hat keinen solchen Satz.
- **Fehlerfall:** Ein Leser der TODO-Zeile hält Punkt 3 für mit einem von Clippy gemeldeten Befund abgeschlossen und
  erwartet, dass Clippy im zweiten Lauf in `cli`, `gui`, `mobile` nichts mehr findet. Die Zeile nennt den zweiten Lauf
  weiter als offen; niemand überspringt ihn deswegen. Kein Datenverlust.
- **Nötige Änderung:** in `docs/TODO.md:52` „ein Clippy-Befund in `mobile`“ ersetzen durch „ein durch Lesen erwarteter
  Clippy-Befund (`redundant_closure`) in `mobile`; ob Clippy in `cli`, `gui`, `mobile` weitere meldet, zeigt erst der
  zweite Lauf“.

## 7. Offene Fragen und Annahmen

- **Annahme:** Kein Standard-Lint von Clippy beanstandet `&crate::project::is_project_locator` als Argument vom Typ
  `&dyn Fn(&str) -> bool` und keiner die Zeilen `P/pair_gate_signature_tests.rs:42-51` (Abschnitt 4.1). Clippy lief
  nicht.
- **Annahme:** Clippy meldete `redundant_closure` an der alten Zeile 281 tatsächlich (RS2-B-01). Für das Urteil ist das
  ohne Belang, weil die neue Zeile in jedem Fall keinen Abschluss mehr hat.
- **Aus Runde 2 übernommen, in dieser Runde nicht erneut geprüft:**
  - weitere Clippy-Befunde typabhängiger Lints auf geänderten Zeilen in `cli`, `gui`, `mobile` (Protokoll Runde 2,
    Abschnitt 3.3);
  - die Risiken des nächsten `gate` (Protokoll Runde 2, Abschnitt 3.4: Rust-Kette `stable` ohne feste Version, Annahme
    zu `--cap-lints warn`, erste Clippy-Prüfung unter Windows, Laufzeit, MSVC gegen `x86_64-pc-windows-gnu`);
  - ob Schreibvorgänge eines Laufs auf der Mitgliedsseite beim Wächter des Hauptgeräts ankommen;
  - ob das Wurzelpaket für MSVC übersetzt.
- **Unbekannt:** ob der Stand `5854c167` auf GitHub liegt; geprüft habe ich nur die lokale Referenz `origin/main`
  (Kopf).

## 8. Gelesene und geschriebene Dateien

Gelesen:
- **Auftrag und Vorprotokoll:**
  - `/tmp/aw/t2s3/brief.md`, vollständig;
  - `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-suite1-runde2.md`, vollständig.
- **Diffs und Commits:** `git diff 45a123c5..5854c167` (alle 5 Dateien; das Protokoll der Runde 2 nur über
  `git diff --stat` und `wc -l`), `git show --stat` von `dd3d1c21` und `5854c167`, `git log --diff-filter=A
  v0.5.220..5854c167` für die zwei Rust-Dateien.
- **Code:**
  - `P/pair_gate_signature_tests.rs`, vollständig;
  - `P/pair_gate.rs:320-365`, `:412-419`;
  - `M/domains/project.rs:268-290`;
  - `M/runtime.rs:245-275`;
  - `M/pool.rs:115-127`;
  - `native/crates/engine/src/project/core/locator.rs:66-73`;
  - `native/crates/engine/src/project/mod.rs:40-60`;
  - `native/crates/engine/src/lib.rs:46` (Treffer `pub mod project`);
  - `native/crates/mobile/src/lib.rs:1-13`;
  - Treffer `drop_backends` in `native/crates/mobile/src` (`M/domains/connections.rs:216`, `M/domains/locations.rs:57`,
    `M/domains/gdrive.rs:112`, `M/runtime.rs:254`, `M/domains/project.rs:281`).
- **Doku:**
  - `FS:476-522`;
  - `SZ:496-508`;
  - `docs/TODO.md:52` (über den Diff);
  - `docs/tests/register.tsv` (Kopfzeile, R 7360);
  - Treffer in `docs/oberflaechen/project-sync.md` zu `project.rs` und den in Abschnitt 5 genannten Suchbegriffen.

Geschrieben:
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-suite1-runde3.md` (dieses Protokoll), sonst nichts.
