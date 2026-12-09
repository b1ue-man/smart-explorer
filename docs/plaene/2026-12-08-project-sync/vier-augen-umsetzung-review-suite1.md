# Vier-Augen-Prüfung der Umsetzung (Tor 2) – Nachbesserung nach Suite-Lauf 1

Gegenstand: die drei Commits nach dem ersten Lauf der Remote-Suite `project-sync-task` (GitHub-Actions-Lauf
48181885213 auf `e9dec013250da33e082f8acf4b88135b8bfc48c4`):
- `ff914885`: Befunde des Jobs `gate` (Größenregel, rustfmt, Clippy);
- `c334bfd4`: die zwei gescheiterten Tests (A-54, A-55);
- `b8e0abf1`: Dokumentation dazu.

- **Datum:** 2026-12-09.
- **Kandidat:** `main` bei `b8e0abf1180ed810d95632b8d9da218ae629af50`. `git rev-parse HEAD` gab diesen Stand aus;
  `git status --short` war vor dem Schreiben dieses Protokolls leer. `git diff c334bfd4..b8e0abf1 -- native` ist leer:
  der Code bei `b8e0abf1` gleicht dem Code bei `c334bfd4`.
- **Geprüft:** `git diff e9dec013..b8e0abf1` (23 Dateien) und unveränderter Code, von dem eine Aussage abhängt
  (Liste in Abschnitt 8); dazu die Protokolle des Laufs in `/tmp/suite48181885213/` (`failed.log`, `art/*/summary.md`,
  `summary.json`, `unit.log`, `clippy.log`, `fmt.log`, `build.log`).
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:** Das MCP-Werkzeug `skill_message` stand nicht zur Verfügung (die Werkzeugsuche nach
  „skill_message arbeitsweise“ fand kein Werkzeug). Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der
  Auftrag ihn ohne eigene Lauf-ID verbietet. Grundlage sind der Auftrag `/tmp/aw/t2s1/brief.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle: Read, `sed`, `grep`, `cat`, `wc`, `ls`, `find`, `git diff`, `git show`, `git log`,
  `git grep`, `git rev-parse`, `git status`, `git tag --contains`; dazu zwei Python-Auswertungen über die
  Standardeingabe (`python3 -I`): eine zählt Byte-Längen von Testtexten, die andere wendet die Regel `stage_sizes`
  aus `native/test-project-sync-task.py:123-144` nur lesend (Git-Ausgaben und Dateiinhalte) auf `HEAD` an. Nicht
  verwendet: `cargo`, `rustc`, `rustfmt`, Tests, Installationen, Commits, Pushes, Agenten.
  Abweichung vom Schreibumfang: Ich habe einmal die Ausgabe von `git diff --name-status` in die Datei
  `/tmp/aw/t2s1_changed.txt` umgeleitet und diese Datei im nächsten Schritt wieder gelöscht. Sonst habe ich nur
  dieses Protokoll angelegt.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check --workspace --all-targets` unter Linux und für `x86_64-pc-windows-gnu` (ohne den Android-Crate) bei
    `c334bfd4`: Exit 0, keine Warnung in einer geänderten Datei;
  - `python3 native/test-register.py`: 7358 Tests, jeder registriert;
  - rustfmt (Edition 2021) meldet für jede geänderte Rust-Datei keinen Unterschied;
  - Clippy lief lokal nicht.
- **Kein Test ist gelaufen.** Aussagen über Verhalten stammen aus dem Lesen des Codes.
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `T/` = `native/crates/transfer/src/bisync/os/shared/`
  - `TC/` = `native/crates/transfer/src/bisync/core/`
  - `C/` = `native/crates/cli/src/cli/`
  - `R nnnn` = Zeile nnnn in `docs/tests/register.tsv`
  - `PS:nnn` = Zeile in `docs/oberflaechen/project-sync.md`; `FS:nnn` = Zeile in
    `docs/plaene/2026-12-08-project-sync/fortschritt.md`; `SZ:nnn` = Zeile in `.../suite-zuordnung.md`;
    `PL:nnn` = Zeile in `.../plan.md`
  - `GL/` = `/tmp/suite48181885213/art/project-sync-gate-Linux-e9dec013250da33e082f8acf4b88135b8bfc48c4-1/`,
    `GW/` = dasselbe für `gate-Windows`, `FW/` = dasselbe für `functional-Windows`
  - Zeilenangaben im Repository gelten für `b8e0abf1`.

## Urteil

Urteil: revisions

Offen nach dieser Prüfung: P0 = 0, P1 = 2, P2 = 4.
- P1: RS1-B-01, RS1-B-02.
- P2: RS1-N-01, RS1-N-02, RS1-N-03, RS1-N-04.

Begründung:
- **RS1-B-01 (P1):** `ff914885` macht `P/cache.rs` 500 Zeilen lang (vorher 499). Die Datei ist seit `v0.5.220` neu;
  die Regel verlangt für eine neue Datei weniger als 500 Zeilen (`AGENTS.md`, `native/test-project-sync-task.py:134`).
  Der Schritt `size` des nächsten Suite-Laufs scheitert daran.
- **RS1-B-02 (P1):** Clippy hat im Lauf 48181885213 die Crates `smart_explorer_cli`, `smart_explorer_gui`,
  `smart_explorer_mobile` und das Wurzelpaket `smart_explorer` (unverändert im Stapel) auf keinem der beiden Systeme
  geprüft, unter Windows dazu kein Testziel. Ursache sind
  verweigernde Clippy-Befunde (`deny`) in ungeänderten Dateien: unter Linux und Windows einer in der Engine, unter
  Windows zusätzlich drei im Core. Die Prüfung „the workspace compiles under clippy“ meldete trotzdem `pass`, mit
  „exit codes [101, 101]“. Der Fehler stammt nicht aus den Nachbesserungen. Er macht aber den Satz „Alle weiteren
  Prüfungen der Jobs waren grün“ (FS:478) und die Zuordnung SZ:39-41 und SZ:326 in der Sache falsch. Ein zweiter Lauf
  prüft deshalb auch die neue Datei `C/view_cmds.rs` und 75 im Stapel geänderte Rust-Dateien in `cli`, `gui` und
  `mobile` nicht mit Clippy.
- Die übrigen Fragen sind ohne P0/P1 beantwortet:
  - `ff914885` ändert kein Verhalten;
  - jeder gemeldete Clippy-Befund ist behoben;
  - beide Testfehler sind nach dem Code behoben;
  - die Regel von A-55 ist nicht schwächer als der eigene Vergleich „Größe und Zeit“ der Engine;
  - A-54 ist als Abweichung von M4-83 vertretbar.

## 1. Frage 1 – Ist `ff914885` ohne Verhaltensänderung, sind die Befunde behoben, gilt die Größenregel?

### 1.1 Verhalten

Jede Änderung ist gleichwertig; geprüft je Stelle:
- **`se ls`, `se stat`, `se cat`** (`C/mod.rs:444-446`, `C/view_cmds.rs:8-29`): Die drei Zweige sind wörtlich in
  `view_cmds::ls`, `stat` und `cat` verschoben, mit derselben Auflösung `target::resolve_view(&args.target,
  OperationOrigin::User)`, demselben frühen Rücksprung `ls_recursive::list(&t, args.json)` bei `-R` und demselben
  `Ok(0)`. Die Argumenttypen passen zu den Varianten (`Ls(LsArgs)` `C/mod.rs:191`, `Stat(PathArg)` `:193`,
  `Cat(PathArg)` `:195`). `LsArgs` und `PathArg` sind privat in `cli` (`C/mod.rs:261`, `:267`); das Kindmodul
  `view_cmds` darf sie und ihre Felder nutzen. `pub(super)` macht die Funktionen nicht sichtbarer als diese Typen.
- **`share_check::changed_note`** (`P/share_check.rs:103-105`): `before.map(|_| …)` ergibt `None` genau dann, wenn
  `before` `None` ist, sonst denselben Text wie vorher. `before` wird danach nicht mehr gebraucht.
- **Sortierung in `store.rs`** (`P/store.rs:111-112`): `sort_by_key(|record| record.name.to_lowercase())` ordnet nach
  demselben Schlüssel wie der alte Vergleicher und ist wie `sort_by` stabil; die Reihenfolge ist gleich.
- **`keep.rs`** (`TC/keep.rs:311`): `self.names` ist `Vec<String>` (`TC/keep.rs:263`), `folded` ist `String`
  (`fold`, `TC/keep.rs:197`). `contains(&folded)` vergleicht mit demselben `==` wie das alte `iter().any(…)`.
- **Rück-Export in `work.rs`** (`native/crates/engine/src/project/core/work.rs:13-15`): `STARTING_MAX_MS` nutzt außerhalb
  von Tests nur das Modul `sessions` selbst (`work_sessions.rs:26`, `:66`). Über `work::` nennt die Konstante nur
  `P/session_marks_tests.rs:12`, und dieses Modul ist `#[cfg(test)]` (`P/start.rs:405-407`). `project::core` ist privat
  (`native/crates/engine/src/project/mod.rs:18`), und der öffentliche Rück-Export `mod.rs:66-69` nennt die Konstante
  nicht; kein höherer Crate kann sie nennen. `C/hook_project_stop.rs:151` nennt sie nur als Text in einem Kommentar.
- **Importe in `cache.rs`** unter jeder Konfiguration (`P/cache.rs:16`, `:306-311`): Die Datei hat keine
  plattformabhängige Bedingung. Außerhalb von Tests ruft sie keine Methode des Traits `Read` auf; `.take(20)` in `:87`
  gehört zu einem Iterator. Der Test `:359` ruft `read_to_end` auf einem `ReadStream` (`Box<dyn Read + Send>`, `:26`)
  ohne `Read` im Gültigkeitsbereich auf. Laut `cargo check --all-targets` des Hauptagenten übersetzt das; die Methode
  des Trait-Objekts braucht keinen Import.
- **Übrige Stellen:**
  - `project_tick.rs:141`, `:159`: `pass` ist `u32` (`D/project_tick.rs:132`), `SLOW_EVERY` ist `12`
    (`:17`, nie 0), also ist `is_multiple_of` gleich `% == 0`;
  - `backend_read.rs:357`: `u128` mit 1000, gleich;
  - `cleanup_setups.rs:163`: `id` ist `&&str` aus `BTreeMap<&str, &ProjectRecord>` (`P/cleanup_setups.rs:18`, `:161`);
    die Deref-Koerzion ergibt dasselbe `&str`;
  - `requests.rs:156`: nur das Attribut `#[allow(clippy::too_many_arguments)]`, wie an 29 Stellen in 22 Dateien der
    Engine bei `e9dec013` (nachgezählt mit `git grep -c`);
  - `answers_tests.rs:58-70`: nur Test, gleicher Wert;
  - `engine/src/lib.rs:35-36`, `:46`: nur Reihenfolge der `mod`-Zeilen, ohne `#[macro_use]`;
  - `calls.rs:29-31`, `:41-44`: nur Formatierung.

### 1.2 Clippy-Befunde aus dem Lauf

Jeder der elf Befunde unter Linux (`GL/summary.json`, Prüfung „no clippy finding …“) und der zehn unter Windows
(`GW/summary.json`; der Befund in `answers_tests.rs` fehlt dort) entfällt nach dem Code:
- `project_tick.rs:140`, `:156` und `backend_read.rs:357` (`manual_is_multiple_of`): ersetzt (`D/project_tick.rs:141`,
  `:159`; `P/backend_read.rs:357`);
- `work.rs:13` (unbenutzter Import): Rück-Export nur noch unter `#[cfg(test)]`, dort benutzt (siehe 1.1);
- `answers_tests.rs:59` (`field_reassign_with_default`): Strukturausdruck mit `..WorkFile::default()`;
- `cache.rs:16` (unbenutzter Import `Read`): aus dem Kopf entfernt;
- `cleanup_setups.rs:163` (`explicit_auto_deref`): `scope(id)`;
- `requests.rs:156` (`too_many_arguments`): unterdrückt, nicht behoben;
- `share_check.rs:104` (`question_mark`): das Muster `if x.is_none() { return None; }` ist weg;
- `store.rs:111` (`unnecessary_sort_by`): `sort_by_key`;
- `keep.rs:311` (`manual_contains`): `contains`.

Neue Befunde auf geänderten Zeilen erwarte ich nach Lesen der Stellen nicht. Gelesen habe ich diese Stellen:
- in `ff914885`: jede geänderte Zeile;
- in `c334bfd4`: `P/pair_gate.rs:333-361`, `P/resolve_course.rs:75-85`, `D/job_project_tests.rs:177-184`,
  `P/resolve_tests.rs:198-204`.

Clippy lief nicht; das ist eine Annahme aus dem Lesen. Für `C/view_cmds.rs` und `C/mod.rs` wird der nächste Lauf sie
nicht prüfen: Clippy erreicht den Crate `smart_explorer_cli` nicht (RS1-B-02).

### 1.3 Größenregel

- `C/mod.rs`: bei `v0.5.220` 549 Zeilen, jetzt 539. `stage_sizes` prüft eine schon übergroße Datei nur, wenn sie
  wächst (`native/test-project-sync-task.py:138`); sie schrumpfte, die Regel gilt.
- `C/view_cmds.rs`: neu, 29 Zeilen, 964 Bytes; die Regel gilt.
- Nicht erfüllt: `P/cache.rs`, neu seit `v0.5.220`, hat jetzt 500 Zeilen (18 925 Bytes) und verletzt die Regel
  „neue Datei unter 500 Zeilen“ (`:134`: `lines >= NEW_FILE_LINES`). Das ergab die nur lesende Anwendung von
  `stage_sizes` auf alle 234 seit `v0.5.220` hinzugefügten oder geänderten Rust-Dateien; es war der einzige Verstoß.
  Siehe RS1-B-01.

## 2. Frage 2 – Bestehen beide Tests jetzt unter Linux und Windows?

### 2.1 `project_sync_task_background_run_takes_the_supervisor_start_and_marks_own_writes`

**Ursache bestätigt.** Den Hash ungleich 0 verlangen:
- `own_writes::matches`: `sig.hash != 0` (`D/own_writes.rs:176`) und den Inhalts-Hash der Datei (`:179-181`);
- `own_writes::candidate` (`:142`).

Mit „Größe und Zeit“ zwischen zwei lokalen Ordnern gilt:
- `hash_mode` ist `None` (`T/snapshot_hash.rs:254-264`; ein lokaler Ordner liefert keine Inhalts-Hashes, Vorgabe
  `false` in `native/crates/storage/src/vfs/core/core.rs:368-370`);
- `digest_use` wählt `Unused` (`T/apply_transaction.rs:196-215`);
- die Kopie läuft im Kern ohne Digest (`T/apply_stage.rs:180-186`);
- `Actions::hashed` setzt den Hash auf 0 (`T/apply_actions.rs:40-50`).

Der Beobachter speichert deshalb eine Signatur mit Hash 0 (`D/own_writes.rs:79-81`), und `matches` liefert `false`.
Die Meldung im Lauf (`unit.log`, Linux `:2363-2364`, Windows `:2233-2234`) passt dazu.

**Weg mit `CompareMode::Checksum`** (`D/job_project_tests.rs:184`):
- Der Lauf nimmt die Vergleichsart aus dem übergebenen Job: `run_from_daemon_with` → `run_project_job_in`
  (`D/job_project.rs:315-356`) → `run_locked` (`D/job_project_run.rs:15`). `pair_gate::setup_of` sucht das Setup nur
  über die ID (`P/pair_gate.rs:400-411`). Den Job übernimmt `PreparedJob`; `compare: self.compare` steht in
  `native/crates/transfer/src/syncjobs/core/types.rs:345`.
- `hash_mode` ist `FullFresh` (`T/snapshot_hash.rs:257`).
- `digest_use` ergibt `Needed`, also keine Kernkopie. Die Bytes werden gestreamt und mit MD5 gehasht.
- Die Stufe bekommt die Änderungszeit vor der Veröffentlichung (`T/apply_stage.rs:326-330`).
- Nach der Veröffentlichung liest `current_like` die Metadaten (`T/replacement_publish.rs:86-88`).
  `destination.mtime_ms` ist die Zeit der veröffentlichten Datei; `destination.hash` ist `staged.bytes.hash()`
  (`:132-147`) = `md5_to_u64` des Digests (`T/transfer_stream.rs:15-17`).
- `Actions::hashed` lässt den Hash stehen (`T/apply_actions.rs:258-259`).
- Die frühe Kopie (`T/early_copy.rs:390-421`, `:439-446`) läuft über dieselbe `apply_transaction::copy` mit
  derselben Regel.
- `CheckpointSink` reicht jede Meldung an den Beobachter weiter (`T/checkpoint_run.rs:398-400`). Der Beobachter
  speichert `Written::File(sig)` für Seite A (das Hauptgerät; Kopie von B) mit Endpunkt `job.source`
  (`D/own_writes.rs:44-48`, `:79-81`) und Generation `state.last_attempt` (`D/job.rs:260`). Diesen Wert setzt `admit`
  auf `started` (`D/job.rs:115`; Aufruf `D/job_project_run.rs:93`).
- Nach Erfolg ruft `record_attempt` `own_writes::succeeded(&job.id, context.started)` auf
  (`D/job_project_run.rs:131-150`, `:219-220`).

In `matches` sind damit gleich:
- Größe;
- Änderungszeit;
- Hash: `current_content_signature` = `hash_file` (`native/crates/transfer/src/bisync/mod.rs:327`) =
  `md5_hex_to_u64` → `md5_to_u64` (`T/snapshot_hash.rs:17-34`), dieselbe Kodierung wie oben.

Die Prüfung `:223-226` besteht deshalb nach dem Code. `:228-229` (Nutzerschrift mit 20 statt 12 Bytes) liefert über
die andere Größe `false`. Diese Zeile lief in keinem Lauf, weil der Test vorher abbrach. Plattformabhängige Zweige
gibt es auf diesem Weg nicht; unter Windows gilt derselbe Weg (Annahme aus dem Code).

### 2.2 `project_sync_task_resolve_this_other_and_both_settle_conflicts`

**Ursache bestätigt:**
- Im Konfliktlauf haben `a.txt` des Hauptgeräts 10 Bytes und `a.txt` des Mitglieds 21 Bytes (`P/resolve_tests.rs:126-132`;
  nachgezählt). `worth_hashing` verlangt gleiche Größe (`TC/compare.rs:190-199`), also gibt es keinen Hash, und
  `ConflictRecord` speichert `21:<mtime>:0000000000000000` (`P/pair_gate.rs:326-331`, `:383-384`).
- Die zusammengeführte Fassung hat 21 Bytes, schon bei `e9dec013` (derselbe Text). Im frischen Lauf von `resolve`
  sind beide Seiten 21 Bytes groß. `both_changed` gibt deshalb `Decision::Verify` zurück (`TC/plan_decide.rs:151-154`;
  `can_hash`, weil beide lokal sind, `T/orchestration_plan.rs:34-36`). Beide Seiten werden gehasht, und der
  Konflikt trägt Hashes.
- Der alte Textvergleich schlug fehl (`unit.log`, Linux `:2373-2374`, Windows `:2247-2248`).

**Neue Regel:** `signature_unchanged` (`P/pair_gate.rs:341-361`) nimmt den Verlierer als unverändert:
- gleiche Größe (21), gleiche Änderungszeit (Datei des Mitglieds unberührt), gespeicherter Hash 0 → `true`;
- danach überschreibt `resolve_recorded` mit dem frischen Konflikt als erwarteter Signatur (`T/resolve.rs:99-252`).

Die Prüfung `:206` besteht nach dem Code.

**Weitere Schritte des Tests** (liefen in keinem Lauf):
- `other` für `b.txt` (`:212-216`): Verlierer ist das Hauptgerät mit 10 Bytes, Gegenseite 21 Bytes. Keiner der beiden
  Läufe hasht, die Texte sind gleich. Besteht nach dem Code.
- `both` für `c.txt` (`:218-228`): Der Weg `resolve_both::keep_both` ist von den Nachbesserungen unberührt. Annahme,
  nicht geprüft: Er besteht wie im ähnlichen Test `project_sync_task_interrupted_both_is_named_and_finished_by_the_next_both`
  (`P/resolve_tests.rs:343-395`), der im Lauf grün war und dieselben Prüfungen auf Inhalt und Zahl der Kopien macht.

Unter Windows gilt derselbe Weg (Annahme aus dem Code; alle Zeiten stammen aus `stat` derselben Datei).

### 2.3 Andere Aufrufer und Tests

`signature_unchanged` hat einen Aufrufer: `Course::check_loser` (`P/resolve_course.rs:85`). `git grep` findet keinen
weiteren Vergleich von `own_signature` oder `other_signature`. Die neue Regel gibt immer `true`, wenn die alte
`true` gab (gleicher Text, `:342-344`). Tests, die eine erfolgreiche Lösung erwarten, bleiben also erfolgreich:
- `P/resolve_tests.rs`;
- `P/resolve_flow_tests.rs:169`, `:242`, `:261`.

Eine Ablehnung durch die Signaturregel erwartet nur `P/resolve_tests.rs:255`. Dort hat der Verlierer eine andere
Größe (21 → 40 Bytes), also lehnt `resolve` weiter ab. Der Zweig `Keep::Both` ruft `check_loser` nicht auf
(`P/resolve_course.rs:40-51`).

## 3. Frage 3 – Sicherheit von A-55

- **Wo die neue Regel mehr annimmt als die alte:** nur bei einem Verlierer mit genau gleicher Größe und genau
  gleicher Änderungszeit, wenn genau einer der beiden Läufe einen Hash gebildet hat (`P/pair_gate.rs:360`). Haben
  beide Läufe gehasht, gilt der genaue Vergleich (`:342`). Einen Hash bilden beide Läufe immer in zwei Fällen:
  - Vergleichsart „Inhalt“ (`FullFresh`);
  - eine Seite liefert Inhalts-Hashes (`NativeOnly` oder `Full`, `T/snapshot_hash.rs:256-262`).
  Dort ändert sich nichts. Einseitig kann der Hash nur bei „Größe und Zeit“ sein, wenn beide Seiten lokal sind
  (`can_hash`, `T/orchestration_plan.rs:34-36`), über `Decision::Verify` bei gleicher Größe (`TC/plan_decide.rs:119-123`,
  `:151-154`, `:256`, `:275`). Für ein Paar mit Share-Peer ist `can_hash` falsch; kein Lauf hasht.
- **Fall, den die alte Regel fing:** Der Verlierer wurde mit gleicher Größe und gleicher Änderungszeit inhaltlich
  geändert, und nur ein Lauf hat gehasht. Die alte Regel lehnte dann ab, allerdings bei jedem einseitigen Hash, auch
  ohne Änderung. Die neue Regel überschreibt.
- **Kann der Vergleich der Engine diesen Fall fangen?** Nein. Im Lauf ohne Hash kennt die Engine nur Größe und Zeit
  (`TC/compare.rs`, `same_entry`); mit beiden gleich gilt die Datei als unverändert. Der Fall, nach dem der Auftrag
  fragt, kommt also nicht vor: dass die alte Regel fing **und** der eigene Vergleich der Engine gefangen hätte.
- **Folge, falls der Fall eintritt:** Die überschriebene Fassung landet in der Versionierung des Setups:
  - `opts.reversible = true` in `T/resolve.rs:241`;
  - Sicherung vor dem Ersetzen: `T/apply_transaction.rs:100-117`;
  - 30 Tage laut PL:812-813.
  Kein Datenverlust; der Fall ist umkehrbar.
- **Lesen des gespeicherten Textes:**
  - `-` gegen eine vorhandene Datei: `splitn` liefert nur ein Teilstück, die Regel gibt `false` (`:349-352`); das
    ist richtig, denn die Datei fehlte damals.
  - Fehlende Datei gegen gespeicherten Text: `false` (`:345-347`).
  - Negative Zeit: `parse::<i64>` liest `-5000`. `:` kommt in keinem Teil vor; `splitn(3, ':')` trennt also richtig.
  - Fehlerhafter Text (leerer Teil, mehr als 16 Hex-Zeichen, zusätzlicher `:` im dritten Teil): Ein Parse-Fehler
    ergibt `false`, also Ablehnung (`:353-359`). Die Ablehnung frischt den Konflikt auf; das ist die sichere Seite.
  - Ein führendes `+` nehmen `parse` und `from_str_radix` an. Ohne Folge: `signature_text` schreibt nie eins.
  - 0 ist kein echter Hashwert: `md5_to_u64` hebt 0 auf 1 (`T/snapshot_hash.rs:11-15`).
- Ohne eigenen Test bleiben der Ablehnungszweig mit zwei verschiedenen Hashes und das Lesen fehlerhafter Texte; das
  steht in SZ:501-502. Siehe RS1-N-03.

## 4. Frage 4 – Stimmen A-54 und A-55, und ist A-54 eine zulässige Abweichung?

- **A-55** (PS:400, FS:303-311) stimmt mit dem Code überein:
  - `hash_mode`, `worth_hashing` und die Regel `signature_unchanged` sind richtig beschrieben;
  - der Satz zur Grenze („nur mit zwei Hashes, dieselbe Grenze wie ‚Größe und Zeit‘“) stimmt, siehe Abschnitt 3;
  - der zitierte Plansatz steht in PL:813-814.
  - Die Aufzählung „nur, wenn Vergleichsart oder Gegenseite ihn verlangen oder beide Seiten gleich groß sind“
    nennt nicht, dass der Fall „gleich groß“ zusätzlich `can_hash` braucht (beide Seiten lokal oder mit
    Inhalts-Hashes). Die Aussage bleibt richtig, denn sie nennt nur notwendige Bedingungen.
  - Die geänderte Grenze C5-11 (PS:283) lässt in ihrer Aufzählung „andere Größe, andere Änderungszeit oder … ein
    anderer Hash“ die Fälle „Datei fehlt jetzt“ und „Datei fehlte damals“ aus (RS1-N-04).
- **A-54** (PS:399, FS:293-302):
  - Richtig:
    - `matches` und `candidate` verlangen einen Hash ungleich 0;
    - `hash_mode` ergibt bei „Größe und Zeit“ `None` für einen lokalen Ordner und für einen Share-Peer
      (`PeerBackend` überschreibt `provides_content_hash` nicht);
    - die Annahme zum Folgelauf ist als Annahme gekennzeichnet.
  - Unvollständig in zwei Punkten (RS1-N-01):
    1. Kein verwaltetes Setup kann einen Inhaltsvergleich haben:
       - `wanted` baut jedes Setup aus `SyncJob::new` (`P/jobs.rs:94`), Vorgabe `CompareMode::MtimeSize`
         (`native/crates/transfer/src/syncjobs/core/types.rs:228`);
       - `apply` übernimmt aus dem gespeicherten Setup nur `enabled` und `last_run` (`P/jobs.rs:137-139`);
       - Speichern durch den Nutzer wird abgelehnt
         (`native/crates/transfer/src/syncjobs/os/shared/persistence.rs:363-367`, C3-2 PS:230).

       Der Satz „M4-83 gilt damit nur für ein Setup mit Inhaltsvergleich“ heißt daher: Für Projekt-Setups gilt M4-83
       nie. Der Test prüft den Mechanismus mit einer Einstellung, die es für Projekt-Setups nicht gibt.
    2. Der Text nennt nur Schreibvorgänge auf dem Hauptgerät. Der Wächter beobachtet auch die Mitgliedsseite
       (`D/realtime.rs:160-184`, `remote_watch::start`), und auch dort fehlt der Hash. Ob ein Share-Peer für die
       Schreibvorgänge des Laufs Ereignisse liefert, habe ich nicht geprüft.
- **Ist A-54 eine zulässige Abweichung? Ja,** nach „preserve existing behavior“ in `AGENTS.md`:
  - Der Produktcode bleibt unverändert. Projekt-Setups verhalten sich wie jedes andere Setup mit „Größe und Zeit“.
    Die Regel B22 („suppress only the successful, scoped written content“, `D/own_writes_tests.rs:1-5`) bleibt
    unangetastet.
  - Die Alternative „Erkennung nur über Größe und Zeit“ würde diese bestehende Schutzregel für alle Setups lockern.
    Eine Nutzeränderung mit gleicher Größe und Zeit würde dann als eigener Schreibvorgang verschluckt.
  - Die Alternative „Digest bei Läufen des Dienstes immer bilden“ würde die Kernkopie für alle lokalen Setups
    abschalten.
  - Kosten: nach jedem Lauf, der geschrieben hat, ein weiterer Lauf. Er hält die Projektsperre ohne Warten
    (`D/job_project.rs:345-355`), schreibt nach dem Code nichts und löst keinen weiteren aus (Annahme, wie in A-54).
  - Bedingung: RS1-N-01 nachtragen, damit kein Leser M4-83 für Projekt-Setups für erreichbar hält.

## 5. Frage 5 – Projektregeln für die geänderten Dateien

- **Schichten der Crates:**
  - `C/view_cmds.rs:4-5` nennt nur `super::…` und `crate::share` (Rück-Export der tieferen Crates);
  - `D/job_project_tests.rs:184` nennt `crate::bisync` (transfer, tiefer);
  - `P/pair_gate.rs:341` nennt `crate::vfs::Sig` (storage, tiefer).
  Kein tieferer Crate nennt einen höheren.
- **`core/` ohne Plattformcode:** Geändert sind zwei Dateien unter `core/`:
  - `native/crates/engine/src/project/core/work.rs:13-15`: nur `#[cfg(test)]`, keine Plattform;
  - `TC/keep.rs:311`: kein Plattformbezug.
- **Kein `unwrap`, `expect` oder `panic!` in Produktionswegen:**
  - neu: `P/pair_gate.rs:341-361`, `P/resolve_course.rs:79-93`, `C/view_cmds.rs`, `P/share_check.rs:104`;
  - keine dieser Stellen enthält eines davon. `unwrap` steht nur in Tests.
- **Größe:** Neue oder stark geänderte Dateien, Zeilen/Bytes:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `C/view_cmds.rs` | 29 | 964 |
  | `P/pair_gate.rs` | 415 | 15 030 |
  | `P/resolve_course.rs` | 247 | 9 729 |
  | `P/resolve_tests.rs` | 396 | 13 968 |
  | `D/job_project_tests.rs` | 443 | 16 520 |
  | `P/cache.rs` | 500 | 18 925 |

  `P/cache.rs` verletzt „unter 500 Zeilen“ (RS1-B-01). `C/mod.rs` (539) ist alte Übergröße und schrumpfte.
- **Registerzeilen geänderter `project_sync_task_`-Tests:**
  - `project_sync_task_resolve_this_other_and_both_settle_conflicts`: R 7230, im selben Commit `c334bfd4` angepasst,
    nennt A-55;
  - `project_sync_task_background_run_takes_the_supervisor_start_and_marks_own_writes`: R 7332, angepasst, nennt
    A-54 und den Inhaltsvergleich.
  - Der in `ff914885` geänderte Test `project_two_writers_of_the_reply_file_keep_both_parts` (ohne Präfix) hat
    genau eine Registerzeile; sein Name blieb.
  - Laut Beleg des Hauptagenten sind alle 7358 Tests registriert.

## 6. Neue Befunde

### RS1-B-01 (P1) – `P/cache.rs` hat 500 Zeilen; der Schritt `size` des nächsten Suite-Laufs scheitert

- **Beleg:**
  - `git show e9dec013:…/cache.rs | wc -l` = 499, bei `b8e0abf1` 500 (18 925 Bytes). Die Zeile kam mit `ff914885`
    hinzu (`use std::io::Read;` in `P/cache.rs:308`).
  - `git diff --name-status v0.5.220 b8e0abf1` meldet die Datei als `A`.
  - `native/test-project-sync-task.py:133-135` meldet für eine neue Datei mit `lines >= 500` einen Verstoß; `AGENTS.md`
    verlangt für neue Dateien „under 500 lines“.
  - Die nur lesende Anwendung von `stage_sizes` auf `HEAD` meldet genau diesen einen Verstoß.
- **Fehlerfall:** Der zweite Lauf der Suite endet im Job `gate` unter Linux mit
  `size: … native/crates/engine/src/project/os/shared/cache.rs: new file with 500 lines, 18925 bytes`. Danach folgt
  noch ein Nachbesserungs- und Suite-Durchgang.
- **Nötige Änderung:** `P/cache.rs` unter 500 Zeilen bringen. Zwei Wege:
  - Zeile `:308` (`use std::io::Read;`) streichen. Beleg, dass das übersetzt: `:359` ruft `read_to_end` auf
    demselben Typ `ReadStream` ohne `Read` im Gültigkeitsbereich auf, und `cargo check --all-targets` des
    Hauptagenten bestand. Annahme: `:310` übersetzt dann ebenso.
  - Oder Zeile `:308` streichen und Zeile `:310` als `std::io::Read::read_to_end(&mut stream, &mut bytes)?;`
    schreiben; Zeile `:309` (`let mut bytes = Vec::new();`) bleibt.

  Danach `wc -l` < 500 prüfen.

### RS1-B-02 (P1) – Clippy brach im Lauf 48181885213 unter der Engine ab; die Prüfung „compiles under clippy“ meldete trotzdem `pass`, und `cli`, `gui`, `mobile` sowie unter Windows alle Testziele blieben ungeprüft

Der Befund stammt nicht aus den Nachbesserungen; er bestimmt aber die Antwort auf Frage 1.
- **Beleg:**
  - Linux:
    - `GL/clippy.log:1`: erster Lauf mit „exit 101“; `:857`: `crates/engine/src/masks/core/views.rs:292:9: error: this
      loop never actually loops`; `:1075`, `:1257`: „could not compile `smart_explorer_engine` (lib)“ bzw. „(lib test)“;
    - `:1259`, `:1554`, `:1755`: zweiter Lauf, gleicher Abbruch;
    - `grep -c 'crates/cli/\|crates/gui/\|crates/mobile/'` = 0.
  - Windows:
    - `GW/clippy.log:1019-1021`: `crates\core\src\local_access\os\windows\access_fixtures.rs:69`, `:76`, `:93` „error:
      this public function might dereference a raw pointer …“;
    - `:1025`: „could not compile `smart_explorer_core` (lib)“ im ersten Lauf; damit kein Testziel eines Crates;
    - `:1588`, `:1791`: Abbruch an `views.rs:292` im zweiten Lauf;
    - kein Treffer für `cli`, `gui` oder `mobile`.
  - Beide Stellen sind nicht im Stapel geändert:
    - `views.rs` zuletzt in `f8236ba8`, enthalten seit `v0.5.210`;
    - die vier Fehler erscheinen nicht in der Liste „changed lines“.
  - `native/test-project-sync-task.py:154-157` zählt als Übersetzungsfehler nur Zeilen mit `error[E…]` und prüft vom
    Exitcode nur, ob er nicht `None` ist. Ein verweigernder Clippy-Befund, der die Übersetzung abbricht, zählt nicht.
    `GL/summary.json` und `GW/summary.json` melden daher „ok: true, exit codes [101, 101]“.
  - Gegen diesen Stand stehen in der Doku:
    - SZ:39-41: „ein Übersetzungsfehler scheitert“;
    - SZ:326: M9 „`cargo check` beider Ziele“ belegt durch „Job `gate`, Schritt `clippy` (Linux und Windows)“;
    - FS:478: „Alle weiteren Prüfungen der Jobs waren grün“.
  - Übersetzt wurden `gui`, `mobile` und `cli` nur im Job `functional` (`FW/build.log:1851`, `:3173-3174`), ohne
    Clippy.
  - `git diff --name-only v0.5.220 b8e0abf1 -- native/crates/cli native/crates/gui native/crates/mobile` nennt
    75 Rust-Dateien, darunter `C/view_cmds.rs` und `C/mod.rs`.
- **Fehlerfall:** Der zweite Lauf erreicht diese Crates wieder nicht; die Stellen `views.rs:292` und
  `access_fixtures.rs` sind unverändert. Damit gilt:
  - Ein Clippy-Befund auf einer geänderten Zeile in `cli`, `gui` oder `mobile` (unter Windows auch in jedem Test)
    lässt den Job `gate` nicht scheitern.
  - Der Job meldet „compiles under clippy: pass“.
  - Der Hauptagent gibt das Release aufgrund eines grünen `gate` frei, dessen Clippy-Abnahme für 75 geänderte Dateien
    nicht stattfand.
- **Nötige Änderung:**
  1. `stage_clippy` (`native/test-project-sync-task.py:154-157`) muss scheitern bei einem Exitcode ungleich 0 oder
     einer Zeile `error: could not compile`, nicht nur bei `error[E…]`.
  2. Clippy muss jeden Crate erreichen. Dafür entweder die verweigernden Befunde an den ungeänderten Stellen beheben:
     - `native/crates/engine/src/masks/core/views.rs:292`: die Schleife endet in jedem Zweig mit `return`; `if` statt
       `while` ändert kein Verhalten;
     - `native/crates/core/src/local_access/os/windows/access_fixtures.rs:69`, `:76`, `:93`.

     Oder die Clippy-Läufe mit `-- --cap-lints warn` aufrufen. Annahme, nicht geprüft: Diese rustc-Option senkt
     `deny` auf `warn`, ohne andere Befunde zu ändern.
  3. Die Befunde auf geänderten Zeilen, die danach in `cli`, `gui`, `mobile` und in Windows-Tests erscheinen,
     beheben.
  4. SZ:326 auf den Beleg aus `functional` (Übersetzung der Crates) berichtigen und FS:478 um den Abbruch ergänzen.

### RS1-N-01 (P2) – A-54 verschweigt, dass kein Projekt-Setup einen Inhaltsvergleich haben kann, und nennt nur Schreibvorgänge auf dem Hauptgerät

- **Beleg:** Abschnitt 4. Betroffen sind:
  - Code: `P/jobs.rs:94`, `:137-139`; `native/crates/transfer/src/syncjobs/core/types.rs:228`;
    `native/crates/transfer/src/syncjobs/os/shared/persistence.rs:363-367`; `D/realtime.rs:160-184`;
  - Doku: PS:399, FS:293-302, SZ:498, R 7332.
- **Fehlerfall:** Ein Leser von PS:399 („M4-83 gilt damit nur für ein Setup mit Inhaltsvergleich“) nimmt an, ein
  Projekt-Setup ließe sich auf Inhaltsvergleich stellen. Speichern lehnt `persistence.rs:366` ab („vom Projekt …
  verwaltet“), und `jobs::apply` setzt die Vorgabe wieder. Kein Datenverlust.
- **Nötige Änderung:** A-54 in PS:399 und FS:293-302 ergänzen:
  - Verwaltete Setups haben immer „Größe und Zeit“ (`SyncJob::new`, C3-2); M4-83 gilt damit für kein Projekt-Setup;
    der Test prüft nur den Mechanismus (Übergabe von `started`, Generation) mit einem im Test gesetzten
    Inhaltsvergleich.
  - Auch Schreibvorgänge des Laufs auf der Mitgliedsseite erkennt der Wächter nicht als eigene (Annahme, ob dort
    Ereignisse ankommen).

### RS1-N-02 (P2) – Zeilendrift in `project-sync.md` nach `ff914885`

- **Beleg:** `work.rs` wuchs in `ff914885` um 2 Zeilen (`:13-15`). Diese Verweise blieben stehen:
  - PS:38 nennt `is_frozen` an `work.rs:79`; die Funktion steht jetzt an `:81`;
  - PS:38 und PS:193 nennen `holds_sessions` an `work.rs:116`; die Funktion steht jetzt an `:118`.

  Die übrigen geprüften Verweise in PS auf die geänderten Dateien zeigen auf ihr Symbol:
  - `work.rs:19`, `:55`, `:133`, `:183`, `:243`, `:248`, `:256`, `:347`, `:354`;
  - `requests.rs:157`, `:191-200`;
  - `resolve_course.rs:89`, `:103-118`, `:164`;
  - `share_check.rs:72`, `:77`, `:89`, `:114`, `:123`, `:163`;
  - `calls.rs:16-18`, `:41-44`, `:49`, `:67`, `:77`;
  - `project_tick.rs:144-148`, `:170`, `:228`;
  - `pair_gate.rs:23`, `:44`, `:108`, `:155`, `:193-195`, `:256`.
- **Fehlerfall:** Ein Leser springt zu `work.rs:79` bzw. `:116` und findet `is_frozen` bzw. `holds_sessions` zwei
  Zeilen tiefer.
- **Nötige Änderung:** PS:38 `work.rs:79` → `:81`, `work.rs:116` → `:118`; PS:193 `work.rs:116` → `:118`.

### RS1-N-03 (P2) – Die Regel `signature_unchanged` hat keinen eigenen Test für Ablehnung und Lesen

- **Beleg:** SZ:501-502 nennt den Ablehnungszweig mit zwei verschiedenen Hashes als ungetestet. Kein Test ruft
  `signature_unchanged` mit `-`, negativer Zeit oder fehlerhaftem Text auf (`git grep signature_unchanged`: nur
  `P/pair_gate.rs` und `P/resolve_course.rs`).
- **Fehlerfall:** Eine spätere Änderung lässt den Teil `(now.hash == 0 || hash == 0)` in `:360` weg oder kehrt ihn
  um. Dann überschreibt `resolve` einen Verlierer mit gleicher Größe und Zeit, aber anderem Inhalt, auch wenn beide
  Läufe gehasht haben. Kein Test fällt dabei aus: `P/resolve_tests.rs:255` ändert die Größe.
- **Nötige Änderung (Empfehlung):** einen reinen Test ohne App-Daten neben `P/pair_gate.rs` mit Registerzeile.
  Fälle:
  - gleicher Text;
  - einseitiger Hash;
  - zwei verschiedene Hashes bei gleicher Größe und Zeit → `false`;
  - `-` gegen vorhanden;
  - vorhanden gegen fehlend;
  - negative Zeit;
  - fehlerhafter Text → `false`.

### RS1-N-04 (P2) – C5-11 zählt die Änderungsarten unvollständig auf

- **Beleg:** PS:283: „(andere Größe, andere Änderungszeit oder, wenn beide Läufe einen Inhalts-Hash gebildet haben,
  ein anderer Hash; A-55)“. Die Regel lehnt auch ab, wenn die verlierende Datei damals fehlte und jetzt da ist, und
  wenn sie damals da war und jetzt fehlt (`P/pair_gate.rs:342-352`).
- **Fehlerfall:** Ein Leser hält die Aufzählung für vollständig und erwartet, dass `resolve` eine inzwischen
  gelöschte verlierende Datei überschreibt. Tatsächlich lehnt `resolve` ab. Kein Datenverlust.
- **Nötige Änderung:** In PS:283 „die Datei fehlt jetzt oder fehlte damals“ in die Aufzählung aufnehmen.

## 7. Offene Fragen und Annahmen

- **Annahme:** Clippy findet auf den geänderten Zeilen in `core`, `storage`, `transfer` und `engine` keinen neuen
  Befund. Grundlage ist nur das Lesen; Clippy lief nicht.
- **Annahme:** Die Teile der beiden Tests nach den früheren Abbruchstellen bestehen nach dem Code:
  - `D/job_project_tests.rs:228-229`;
  - `P/resolve_tests.rs:212-235`.
  Sie liefen in keinem Lauf. Für `both` (`:218-228`) stützt sich das auf einen ähnlichen grünen Test, nicht auf eine
  Prüfung des Weges `resolve_both::keep_both`.
- **Offen:** Liefert ein Share-Peer dem Wächter Ereignisse für die Schreibvorgänge eines Laufs auf der Mitgliedsseite
  (`D/remote_watch.rs`, nicht gelesen)? Davon hängt ab, ob A-54 auch dort einen Folgelauf auslöst (RS1-N-01).
- **Offen:** Senkt `-- --cap-lints warn` unter `cargo clippy` nur die Stufe der Befunde, wie in RS1-B-02 als Weg 2
  angenommen? Nicht nachgeprüft.
- **Offen (nicht geprüft):** Ob das MSVC-Ziel unter Windows die Programme des Wurzelpakets `smart_explorer` übersetzt.
  Weder `functional` (schließt `smart_explorer` aus) noch `gate` (Abbruch an der Engine) übersetzte sie im Lauf. Der
  Stapel ändert `native/src` nicht (`git diff --stat v0.5.220 b8e0abf1 -- native/src native/tests` ist leer). Der
  Hauptagent prüfte `x86_64-pc-windows-gnu`.

## 8. Gelesene und geschriebene Dateien

Gelesen:
- Auftrag und Suite:
  - `/tmp/aw/t2s1/brief.md`;
  - `/tmp/suite48181885213/failed.log`;
  - `GL/summary.md`, `GL/summary.json`, `GL/clippy.log`, `GL/fmt.log` (Kopf);
  - `GW/summary.md`, `GW/summary.json`, `GW/clippy.log`;
  - `summary.md` und `unit.log` beider `functional`-Ordner (Ausschnitte);
  - `FW/build.log` (Ausschnitte);
  - `native/test-project-sync-task.py:1-180`;
  - `.github/workflows/project-sync-task.yml:55-80`.
- CLI und Engine-Kern:
  - `C/mod.rs` (Ausschnitte), `C/view_cmds.rs`, `C/hook_project_stop.rs:148-153`;
  - `native/crates/engine/src/lib.rs` (Diff);
  - `native/crates/engine/src/project/mod.rs:18-69`;
  - `native/crates/engine/src/project/core/work.rs` (Ausschnitte);
  - `native/crates/engine/src/masks/core/views.rs:280-305`.
- Engine, Projekt (`P/`):
  - `answers_tests.rs:55-90`, `backend_read.rs:354-361`, `cache.rs` (Ausschnitte), `calls.rs` (Diff),
    `cleanup_setups.rs:145-175`, `jobs.rs:77-160`, `:275-300`, `pair_gate.rs:300-415`, `requests.rs:150-170`;
  - `resolve_course.rs:1-140`, `resolve_tests.rs:1-300`, `:330-396`, `resolve_flow_tests.rs` (Treffer);
  - `session_marks_tests.rs:1-20`, `share_check.rs:80-115`, `start.rs:400-410`, `store.rs:85-116`.
- Engine, Dienst (`D/`):
  - `job_project_tests.rs`, `job_project.rs:244-420`, `job_project_run.rs:15-160`, `:205-240`;
  - `job.rs:60-125`, `:230-300`, `own_writes.rs`, `own_writes_tests.rs:1-60`;
  - `project_tick.rs` (Diff), `realtime.rs:150-190`, `:270-390`.
- Transfer:
  - `T/snapshot_hash.rs`, `T/apply_actions.rs`, `T/apply_transaction.rs:20-230`, `T/apply_stage.rs:100-470`;
  - `T/replacement_publish.rs:1-150`, `T/transfer_stream.rs:1-30`, `T/early_copy.rs:1-30`, `:380-450`;
  - `T/early_copy_record.rs:60-95`, `T/checkpoint_run.rs:370-402`, `T/checkpoint_commit.rs:60-112`;
  - `T/orchestration_plan.rs:25-80`, `T/resolve.rs:99-290`;
  - `TC/compare.rs:1-40`, `:185-203`, `TC/plan_decide.rs:110-200`, `TC/keep.rs:285-320`;
  - `native/crates/transfer/src/syncjobs/core/types.rs` (Treffer), `native/crates/transfer/src/syncjobs/os/shared/persistence.rs:360-368`.
- Storage und Share:
  - `native/crates/storage/src/vfs/core/core.rs:365-370`;
  - `native/crates/engine/src/share/core/fs_guard_backend.rs:325-332`;
  - `native/crates/engine/src/share/core/backend.rs` (Treffer).
- Doku:
  - `docs/oberflaechen/project-sync.md` (Diff und Zeilen 38, 193, 230, 283, 395-400);
  - `docs/plaene/2026-12-08-project-sync/fortschritt.md:280-340`, `:474-490`;
  - `.../suite-zuordnung.md:30-50`, `:320-330`, `:489-502`;
  - `.../plan.md:805-820`;
  - `.../vier-augen-umsetzung-review-r2-runde5.md:1-80` (Form);
  - `docs/TODO.md` (Diff);
  - `docs/tests/register.tsv` (Diff, R 7230, R 7332).

Geschrieben:
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-suite1.md` (dieses Protokoll);
- außerdem die Hilfsdatei `/tmp/aw/t2s1_changed.txt`, angelegt und sofort wieder gelöscht (siehe Kopf, „Mittel“).
