# Vier-Augen-Prüfung der Umsetzung (Tor 2) – Nachbesserung nach Suite-Lauf 1, Runde 2

Gegenstand sind die zwei Commits, die die Befunde des Protokolls `vier-augen-umsetzung-review-suite1.md` (Kandidat
`b8e0abf1`, Urteil `revisions`) beheben:
- `32ac0521`: Code und Suite:
  - `native/crates/engine/src/project/os/shared/cache.rs`;
  - `native/crates/engine/src/project/os/shared/pair_gate.rs`;
  - neu `native/crates/engine/src/project/os/shared/pair_gate_signature_tests.rs`;
  - `docs/tests/register.tsv`;
  - `native/test-project-sync-task.py`.
- `45a123c5`: Doku:
  - `docs/oberflaechen/project-sync.md`;
  - `docs/plaene/2026-12-08-project-sync/fortschritt.md`;
  - `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`;
  - `docs/TODO.md`;
  - das Protokoll `vier-augen-umsetzung-review-suite1.md`.

- **Datum:** 2026-12-09.
- **Kandidat:** `main` bei `45a123c5c19c7552e5118b9198bccdfe6467879f`.
  - `git rev-parse HEAD` gab diesen Stand aus.
  - `git diff --stat 32ac0521..45a123c5 -- native` ist leer, der Code bei `45a123c5` gleicht also dem bei `32ac0521`.
- **Geprüft:**
  - `git diff b8e0abf1..45a123c5` (10 Dateien);
  - unveränderter Code, von dem eine Aussage abhängt (Liste in Abschnitt 9);
  - alle seit `v0.5.220` geänderten Zeilen in `native/crates/cli`, `native/crates/gui`, `native/crates/mobile`,
    `native/src` und `native/tests` sowie alle seit `e9dec013` geänderten Zeilen in `native/crates/core`, `storage`,
    `transfer` und `engine`, jeweils auf Clippy-Muster (Abschnitt 3.3);
  - die Protokolle des Laufs 48181885213 unter `/tmp/suite48181885213/art/`.
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Ein Werkzeug `skill_message` gab es in dieser Sitzung nicht: Die Werkzeugsuche nach „skill_message arbeitsweise“
    fand keines.
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet.
  - Grundlage sind der Auftrag `/tmp/aw/t2s2/brief.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle:
  - Read, `sed`, `grep`, `cat`, `wc`, `ls`;
  - `git diff`, `git show`, `git log`, `git grep`, `git rev-parse`;
  - Python-Auswertungen über die Standardeingabe (`python3 -I -`), die nur Git-Ausgaben und Protokolldateien lesen
    (Einzelheiten in Abschnitt 3.3 und 3.4).

  Nicht verwendet:
  - `cargo`, `rustc`, `rustfmt`, `clippy`;
  - Tests, Installationen;
  - Commits, Pushes, Agenten.

  Außer diesem Protokoll habe ich keine Datei angelegt oder geändert.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check -p smart_explorer_engine --lib --tests` unter Linux bei `32ac0521`: Exit 0, keine Warnung in einer
    geänderten Datei;
  - `cargo check --workspace --all-targets` unter Linux und für `x86_64-pc-windows-gnu` bei `c334bfd4`: grün;
  - `python3 native/test-register.py`: 7359 Tests, jeder registriert;
  - rustfmt (Edition 2021): kein Unterschied in den geänderten Rust-Dateien;
  - `python3` liest `native/test-project-sync-task.py` ohne Syntaxfehler;
  - Clippy ist auf dem Rechner nicht installiert und lief nicht;
  - kein Test lief lokal;
  - dass `--cap-lints warn` auch Clippys Werkzeug-Lints deckelt, ist eine Annahme des Hauptagenten.
- **Kürzel:**
  - Dateien:
    - `S` = `native/test-project-sync-task.py`;
    - `P/` = `native/crates/engine/src/project/os/shared/`;
    - `M/` = `native/crates/mobile/src/mobile/os/shared/`;
    - `PS` = `docs/oberflaechen/project-sync.md`;
    - `FS` = `docs/plaene/2026-12-08-project-sync/fortschritt.md`;
    - `SZ` = `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`;
    - `R n` = Zeile n von `docs/tests/register.tsv`.
  - Ordner unter `/tmp/suite48181885213/art/`:
    - `GL` = `project-sync-gate-Linux-e9dec013…-1/`;
    - `GW` = `project-sync-gate-Windows-e9dec013…-1/`;
    - `FL` = `project-sync-functional-Linux-e9dec013…-1/`;
    - `FW` = `project-sync-functional-Windows-e9dec013…-1/`.
  - Zeilenangaben gelten für `45a123c5`.

## 1. Urteil

Urteil: revisions

- Offen: 0 × P0, 1 × P1 (RS2-B-01), 2 × P2 (RS2-N-01, RS2-N-02).
- Grund: Clippy erreicht jetzt `cli`, `gui` und `mobile` (RS1-B-02 Punkt 2). Damit meldet es nach meiner Prüfung auf
  der geänderten Zeile `M/domains/project.rs:281` den Standardbefund `clippy::redundant_closure`. Dann scheitert der
  Job `gate` unter Linux im zweiten Lauf (RS2-B-01). Behoben ist das nicht, weil RS1-B-02 Punkt 3 (die Befunde in
  `cli`, `gui`, `mobile` beheben) nicht umgesetzt ist.
- RS1-B-01 und alle vier P2-Hinweise RS1-N-01 bis RS1-N-04 sind behoben.

## 2. Status der RS1-Befunde

| Befund | Status | Beleg bei `45a123c5` |
|---|---|---|
| RS1-B-01 (P1) | behoben | `P/cache.rs` hat 499 Zeilen und 18 923 Byte (`git show 45a123c5:… \| wc -l -c`). Die `use`-Zeile in `read_all` ist entfernt; `P/cache.rs:309` ruft `std::io::Read::read_to_end(&mut stream, &mut bytes)?` voll benannt auf. |
| RS1-B-02 (P1) | offen (Punkt 3) | Punkt 1 behoben: `S:161` erkennt jede Zeile `error:`/`<pfad>:Z:S: error:`/`error[E…]:`; `S:164` verlangt Exitcode 0. Punkt 2 behoben: `S:60-65`, beide Läufe mit `-- --cap-lints warn` (unter der Annahme in Abschnitt 3.2). Punkt 4 in der Sache behoben: `FS:482-485` nennt den Abbruch; `SZ:506-508` vermerkt, dass Lauf 1 den M9-Fall „`cargo check` beider Ziele“ für `cli`, `gui`, `mobile` und das Wurzelpaket nicht belegte. Die Zeile `SZ:327` blieb stehen; ab Lauf 2 trifft sie zu, weil Clippy `gui` dann übersetzt. Punkt 3 offen: In `cli`, `gui` und `mobile` ist kein Befund behoben, und mindestens einer ist zu erwarten (RS2-B-01). |
| RS1-N-01 (P2) | behoben | `PS:399`, `FS:293-306`: verwaltete Setups immer „Größe und Zeit“ (`P/jobs.rs:77` `wanted`, `:94` `SyncJob::new`; `native/crates/transfer/src/syncjobs/core/types.rs:228` `compare: CompareMode::MtimeSize`); M4-83 für kein Projekt-Setup; der Test prüft nur den Mechanismus; Mitgliedsseite „nicht geprüft“. |
| RS1-N-02 (P2) | behoben | `PS:38`: `work.rs:81` (`is_frozen`) und `work.rs:118` (`holds_sessions`); `PS:193`: `work.rs:118`. `native/crates/engine/src/project/core/work.rs:81` ist `pub fn is_frozen`, `:118` ist `pub fn holds_sessions`. |
| RS1-N-03 (P2) | behoben | `P/pair_gate_signature_tests.rs:8-45`, eingebunden in `P/pair_gate.rs:417-419`, Registerzeile R 7360. Ein Rest steht in RS2-N-02. |
| RS1-N-04 (P2) | behoben | `PS:283`: „die Datei fehlt jetzt und war damals da oder umgekehrt“. |

## 3. Frage 1 – RS1-Befunde, Clippy-Logik, Risiken des nächsten `gate`

### 3.1 RS1-B-01, RS1-N-01 bis RS1-N-04

Siehe Tabelle in Abschnitt 2. Zu RS1-N-01 habe ich die neuen Aussagen am Code nachgeprüft:
- `P/jobs.rs:94`: `wanted` erzeugt jedes Setup mit `SyncJob::new` und setzt `compare` nie.
- `P/jobs.rs:130-146`: `apply` speichert die Fassung aus `wanted` und übernimmt aus dem gespeicherten Setup nur
  `enabled` und `last_run`.
- `native/crates/transfer/src/syncjobs/os/shared/persistence.rs:363-367`: Speichern lehnt jedes Setup mit `project`
  ab, solange `<project>.conf` existiert.

Die Doku formuliert „Speichern einer anderen Einstellung lehnt … ab“. Abgelehnt wird jedes Speichern, also auch eine
andere Vergleichsart. Die Aussage ist damit richtig.

### 3.2 RS1-B-02: neue Logik in `CLIPPY_RUNS` und `stage_clippy`

- **Reihenfolge der Argumente:**
  - `S:60-65` übergibt `cargo clippy --locked … --message-format short -- --cap-lints warn`. Alles nach `--` gehört
    zum Linter (Clippy-README, vom Hauptagenten zitiert). Die Cargo-Optionen stehen alle davor.
  - Eine doppelte Angabe `--cap-lints` entsteht nicht. Cargo gibt `--cap-lints allow` nur Paketen aus Registry oder
    Git mit. Workspace-Mitglieder bekommen es nicht, und nur bei ihnen hängt `clippy-driver` die Argumente nach `--`
    an. Das ist eine Annahme aus meiner Kenntnis von `clippy-driver`; den Quelltext habe ich hier nicht gelesen.
- **Muster für Fehlerzeilen** (`S:161`, `re.match(r"(\S+:\d+:\d+: )?error(\[E\d+\])?:", line)`, nach
  `replace("\\", "/")`): Ich habe es auf die Clippy-Protokolle von Lauf 1 angewandt.
  - GL: 5 Treffer, alle echte Fehler:
    - `:857` und `:1554` `views.rs:292:9: error: this loop never actually loops`;
    - `:1075`, `:1257` und `:1755` `error: could not compile`.
    - Keine der 1072 `warning:`-Zeilen trifft.
  - GW: 6 Treffer, alle echte Fehler:
    - `:1019-1021` `crates/core/src/local_access/os/windows/access_fixtures.rs:69:29`, `:76:17`, `:93:17`;
    - `:1025` und `:1791` `could not compile`;
    - `:1588` `views.rs:292:9`.
    - Keine der 490 `warning:`-Zeilen trifft.

  Die Windows-Pfade passen erst nach dem Ersetzen der Rückstriche. Pfade mit Laufwerksbuchstaben (`C:/…:69:29:`)
  passen ebenfalls, weil `\S+` den Doppelpunkt nach dem Laufwerk einschließt.
- **Exitcode:** `S:164` verlangt `code == 0` für beide Läufe.
  - Mit gedeckelten Lints endet Cargo nur dann ungleich 0, wenn einer dieser Fälle eintritt: Übersetzungsfehler,
    Fehler eines Build-Skripts, Fehler der Sperrdatei unter `--locked`, interner Compilerfehler.
  - Eine Zeitüberschreitung liefert `None` (`native/test-speed-setup-task.py`, `run`) und scheitert ebenfalls.
  - Warnungen allein führen nicht zu einem Fehlschlag.
- **Abhängigkeiten vom alten Verhalten:** keine.
  - `git grep "CLIPPY_RUNS\|stage_clippy\|compiles under clippy\|cap-lints"` findet außer `S` nur Doku, und zwar
    genau diese Stellen:
    - `FS:483`, `:503`;
    - `SZ:41`;
    - die zwei Prüfprotokolle `vier-augen-umsetzung-review-r4-runde3.md:264` und `vier-augen-umsetzung-review-suite1.md`.
  - `.github/workflows/project-sync-task.yml:74-79` ruft nur `S --job gate` auf und lädt das Protokollverzeichnis hoch.
  - Den Docstring `S:12-15` und `SZ:39-43` hat der Commit mitgeändert (AGENTS.md: Wächter in Skript und Doku
    zusammen).
- **Annahme `--cap-lints warn` deckelt Clippy-Lints:** Nach der rustc-Doku deckelt `--cap-lints` die Stufe aller
  Lints. Clippy meldet seine Lints in derselben Lint-Verwaltung an.
  - Annahme, durch keinen Lauf belegt: Auch `clippy::never_loop` und `clippy::not_unsafe_ptr_arg_deref` werden zu
    Warnungen.
  - Trifft sie nicht zu, scheitert der Job jetzt sichtbar an `S:164` (Exit 101), nicht mehr unbemerkt.
- **Befundabgleich:** `S:166-171` ist unverändert.
  - Die vorher verweigerten Befunde stehen auf ungeänderten Zeilen und zählen deshalb nicht:
    - `git diff --stat v0.5.220..45a123c5 -- native/crates/engine/src/masks/core/views.rs
      native/crates/core/src/local_access/os/windows/access_fixtures.rs` ist leer.
  - Nebenbefund ohne Wirkung auf diesen Lauf: Ein Befund in einer Datei, die über `#[path = "../…"]` eingebunden ist,
    trägt `..` im Pfad und trifft nie den Schlüssel aus `git diff`. Keine der 23 so eingebundenen Dateien ist seit
    `v0.5.220` geändert (Python-Abgleich).

### 3.3 Wahrscheinliche Clippy-Befunde auf geänderten Zeilen (`cli`, `gui`, `mobile`)

**Kalibrierung:** Clippy-Kette des Läufers aus Lauf 1. Lints, die er standardmäßig meldet:
- in GL belegt (Auswahl): `redundant_closure`, `unnecessary_map_or`, `manual_is_multiple_of`, `io_other_error`,
  `unnecessary_lazy_evaluations`, `unnecessary_sort_by`, `manual_contains`, `doc_lazy_continuation`,
  `field_reassign_with_default`, `too_many_arguments`, `question_mark`, `explicit_auto_deref`;
- dazu die rustc-Warnung „use of deprecated method `fetch_update`“ (57 Zeilen in GL).

Nicht gemeldet hat er:
- `uninlined_format_args`, obwohl `native/crates/core/src/format/core/format.rs:7` `format!("{} B", n)` enthält;
- `needless_borrows_for_generic_args` an `native/crates/transfer/src/bisync/os/shared/snapshot_keyed_tests.rs:218`
  (`std::fs::write(&changed, …)`, `changed` danach ungenutzt);
- `needless_borrows_for_generic_args` an `native/crates/engine/src/autostart/os/linux_os.rs:335` (dasselbe Muster).

**Vorgehen:** Ein Python-Abgleich hat jede geänderte Zeile (Umfang im Kopf) auf textuelle Muster von 60 Lints
geprüft, darunter:
- `redundant_closure`, `len_zero`, `bool_assert_comparison`, `bool_comparison`, `unwrap_or_default`;
- `map_clone`, `get_first`, `unnecessary_map_or`, `err_expect`, `map_entry`, `unnecessary_lazy_evaluations`;
- `manual_repeat_n`, `manual_contains`, `manual_is_multiple_of`, `io_other_error`,
  `manual_pattern_char_comparison`, `single_char_add_str`;
- `double_ended_iterator_last`, `single_match`, `question_mark`, `box_default`, `search_is_some`,
  `redundant_pattern_matching`, `unnecessary_to_owned`, `new_without_default`, `wrong_self_convention`;
- `useless_format`, `to_string_in_format_args`, `useless_vec`, `manual_split_once`, `unnecessary_sort_by`,
  `borrow_deref_ref`/`explicit_auto_deref`, `assign_op_pattern`;
- über mehrere Zeilen: `too_many_arguments`, `let_and_return`, `needless_return`, `collapsible_else_if`,
  `field_reassign_with_default`, `items_after_test_module`, `doc_lazy_continuation` (Liste und Zitat),
  `empty_line_after_doc_comments`.

Den Erkenner für `doc_lazy_continuation` habe ich an beiden bekannten Befunden aus GL geprüft:
- `native/crates/engine/src/daemon/os/shared/backend_ranges.rs:19-20` (Liste);
- `native/crates/engine/src/screen/core/sharp_mode.rs:4-5` (Zitat).

Er findet beide. Dazu kommt mein Lesen der geänderten Dateien von `cli`, `gui` und `mobile` (Liste in Abschnitt 9).

**Ergebnis:**

| Datei:Zeile | Lint | Einschätzung |
|---|---|---|
| `M/domains/project.rs:281` | `clippy::redundant_closure` (style, Standard `warn`) | wahrscheinlich, siehe RS2-B-01 (P1) |

**Geprüft, aber nicht zu erwarten** (je mit Grund):
- `native/crates/cli/src/cli/hook_managed.rs:229`: `find(|g| hook_install::is_se_codex_group(g))`. `g` ist
  `&&toml_edit::Table`, die Funktion (`hook_install.rs:449`) nimmt `&Table`. Die Deref-Anpassung verhindert
  `redundant_closure`.
- `native/crates/cli/src/cli/hook_project_stop.rs:197`: Der Rumpf ist `std::fs::metadata(path).ok()`, also kein
  bloßer Aufruf.
- `bool_assert_comparison` scheidet aus:
  - an `native/crates/cli/src/cli/plugin/codex_hooks.rs:320-321` und `M/domains/project_tests.rs:213`, `:261`,
    `:267`, `:284`, `:309`, weil der Wert `serde_json::Value` ist und `Not` nicht implementiert;
  - an `native/crates/cli/src/cli/hook_managed_tests.rs:365`, `:372` und
    `native/crates/gui/src/app/os/shared/sync_exit_gate_task_tests.rs:350`, weil dort kein Bool-Literal verglichen
    wird.
- `.then(|| …)` an `native/crates/cli/src/cli/hook_project.rs:194`, `hook_project_stop.rs:92`,
  `native/crates/gui/src/app/core/projects_jobs.rs:37`, `projects_state_tests.rs:279`, `projects_ui_detail.rs:282` und
  `P/cleanup_setups.rs:163`: Die Rümpfe rufen `format!`, `join`, `Arc::new` oder `to_owned` auf und sind damit nicht
  „billig“.
- `iter().any(…)` an `hook_project_stop.rs:60` und `native/crates/gui/src/app/core/projects_state.rs:296`, `:355`:
  Verglichen wird ein Feld, nicht das Element. `manual_contains` greift nicht.
- `_ => {}` an `projects_state.rs:406` und `projects_ui.rs:69`: Die `match`-Ausdrücke haben mehr als zwei Arme.
  `single_match` greift nicht.
- `&*` an `native/crates/cli/src/cli/mcp/mask_layer_guard.rs:332`, `:359`, `:363` und
  `native/crates/gui/src/app/os/shared/sync_manual_project.rs:129`: Das Ziel ist `&dyn Backend`. Dasselbe Muster
  meldete GL nicht.
- `post.get(0)` an `codex_hooks.rs:293`: Der Empfänger ist `toml_edit::ArrayOfTables`, keine Slice. `get_first`
  greift nicht.
- `std::fs::write(&work, …)` an `native/crates/cli/src/cli/hook_project_tests.rs:357`: Dasselbe Muster meldete Lauf 1
  nicht (Kalibrierung oben).
- `.clone()` auf geänderten Zeilen:
  - `BlockKind`, `WorkState` und `RunMark` sind nicht `Copy`
    (`native/crates/transfer/src/syncjobs/os/shared/job_state.rs:197`, `:295`; `work.rs:53`).
  - `clone_on_copy` scheidet damit aus.
- rustc-Warnungen: Die Build-Protokolle FL und FW übersetzen `cli`, `gui` und `mobile` mit demselben Crate-Umfang wie
  der erste Clippy-Lauf. Sie zeigen keine Warnung auf einer bis `e9dec013` geänderten Zeile (Python-Abgleich der
  `-->`-Stellen mit `git diff -U0 v0.5.220 e9dec013`). `fetch_update` kommt auf keiner geänderten Zeile vor.

**Nicht ausschließbar** durch Lesen, weil die Lints Typen auswerten:
- `needless_borrow`, `useless_conversion`, `unnecessary_cast`, `explicit_auto_deref` in anderen Formen als oben;
- `type_complexity`, `large_enum_variant`, `result_large_err`.

Ich habe keinen konkreten Kandidaten dafür gefunden.

### 3.4 Risiken, dass `gate` im nächsten Lauf nicht wegen Project-Sync-Code scheitert

1. **Wechselnde Rust-Kette:** `.github/actions/native-setup/action.yml:42` nimmt `dtolnay/rust-toolchain@stable` ohne
   feste Version.
   - Erscheint vor Lauf 2 eine neue stabile Version, können neue Standard-Lints oder Veraltungen auf geänderten Zeilen
     greifen. Lauf 1 zeigt, dass die Kette des Läufers Befunde kennt, die der lokale `cargo check` nicht meldete:
     `fetch_update`, `manual_is_multiple_of` an `native/crates/engine/src/daemon/os/shared/project_tick.rs:140`.
   - Ein interner Fehler von Clippy in den erstmals geprüften Crates endet ebenfalls mit Exit 101.
   - Unbekannt: ob zwischen Lauf 1 (2026-12-08) und Lauf 2 eine neue stabile Rust-Version erscheint.
2. **Annahme zu `--cap-lints`** (Abschnitt 3.2): Trifft sie nicht zu, scheitert `gate` auf beiden Systemen an
   `views.rs:292` und unter Windows auch an `access_fixtures.rs:69`, `:76`, `:93`.
3. **Erste Clippy-Prüfung unter Windows:** Lauf 1 brach unter Windows ab, bevor Clippy diese Ziele prüfte:
   - die Testziele von `core`, `storage`, `transfer` und `engine`;
   - alle Ziele von `cli` und `gui`;
   - das Wurzelpaket.

   Davon unabhängig ist das Modul `mobile` unter Windows nicht übersetzt (`native/crates/mobile/src/lib.rs:12`
   `cfg(any(target_os = "android", all(unix, test)))`).

   Geänderter Windows-eigener Code ist nur:
   - `native/crates/engine/src/project/os/windows.rs` (`fold_case`, ohne Befund; im zweiten Windows-Lauf von Lauf 1
     als Teil der Engine-Bibliothek schon geprüft);
   - die Auswahl in `native/crates/engine/src/project/os/mod.rs:6-11`.

   Die `#[cfg(unix)]`-Blöcke in `native/crates/cli/src/cli/mcp/project_guard_tests.rs` und `P/store_tests.rs` sind
   unter Windows nicht übersetzt. Restrisiko: typabhängige Lints (Abschnitt 3.3) auf geänderten Zeilen, deren Typen
   sich unter Windows unterscheiden. Einen Kandidaten habe ich nicht gefunden.
4. **Laufzeit:** Clippy prüft jetzt alle Crates samt Testzielen.
   - Lauf 1 brauchte für die zwei Clippy-Läufe 186 s und 49 s unter Linux, 179 s und 151 s unter Windows (Abbruch).
   - Der Testbau von `functional` (mit Codeerzeugung) brauchte 1786 s unter Linux und 2871 s unter Windows.
   - Annahme: Clippy ohne Codeerzeugung bleibt darunter und damit weit unter der Schrittgrenze von 220 min
     (`.github/workflows/project-sync-task.yml:76`).
5. **Build-Skripte und Systembibliotheken:** kein Risiko.
   - `gate` und `functional` laufen auf denselben Abbildern (`ubuntu-24.04`, `windows-2025`) ohne zusätzliche Pakete.
   - `functional` hat `gui`, `cli` und `mobile` in Lauf 1 auf beiden Systemen übersetzt (FL/FW `build.log`).
6. **MSVC gegen `x86_64-pc-windows-gnu`:** Der Hauptagent prüfte `windows-gnu`, der Läufer übersetzt für MSVC. Das
   Risiko ist gering:
   - `git grep target_env` in `native/src`, `native/crates/cli`, `native/crates/gui` und den Build-Skripten findet
     nichts.
   - `native/src`, `native/tests`, `native/Cargo.toml`, `native/Cargo.lock` und die Manifeste von `cli`, `gui` und
     `mobile` sind seit `v0.5.220` unverändert.
   - Nicht geprüft: die Übersetzung des Wurzelpakets für MSVC in diesem Stand (Restrisiko, schon in
     `vier-augen-umsetzung-review-suite1.md` Abschnitt 7 offen).

## 4. Frage 2 – der neue Test

**Jede Zusicherung gegen `P/pair_gate.rs:341-361` (`signature_unchanged`) und `:326-331` (`signature_text`):**
- `hashed` gegen `recorded(hashed)`: gleicher Text, `:342` → `true`. Hält.
- `hashed` gegen `recorded(plain)` = `"21:1700000000123:0000000000000000"`: Größe und Zeit gleich, `hash == 0`, `:360`
  → `true`. Hält.
- `plain` gegen `recorded(hashed)`: `now.hash == 0` → `true`. Hält.
- `None` gegen `"-"`: `signature_text(None)` ist `"-"` → `true`. Hält.
- `hashed` gegen `recorded(other_hash)`: beide Hashes ungleich 0 und verschieden → `false`. Hält.
- `plain` gegen Größe 22 und gegen Zeit `…124`: `:360` → `false`. Hält.
- `Some(&plain)` gegen `"-"`: `splitn(3, ':')` liefert nur ein Teil, `:349-351` → `false`. Hält.
- `None` gegen `recorded(plain)`: Text ungleich, `:345-346` → `false`. Hält.
- `sig(3, -5_000, 7)` gegen `recorded(sig(3, -5_000, 0))` = `"3:-5000:0000000000000000"`: Die drei Teile sind
  `"3"`, `"-5000"` und `"0000000000000000"`, `i64` liest `-5000`, der Hash ist 0 → `true`. Hält.
- `""`, `"21"`, `"21:1"`: weniger als drei Teile → `false`.
- `"21:x:0"`: `parse::<i64>` scheitert → `false`.
- `"21:1:zz"`: `from_str_radix` scheitert → `false`.
- Alle Zusicherungen halten.
- `Sig` ist `Copy` (`native/crates/storage/src/vfs/core/sync_signature.rs:9`). `recorded(hashed)` mit anschließendem
  `Some(&hashed)` übersetzt also; die Übersetzung hat der Hauptagent mit `cargo check -p smart_explorer_engine --lib
  --tests` belegt.

**Grenze des Tests** (RS2-N-02): Die Fälle `"21:1"` und `"21:1:zz"` haben die Zeit 1 statt `1_700_000_000_123`. Sie
wären also auch ohne Lesefehler „geändert“. Kein Fall mit passender Größe und Zeit prüft für sich, dass ein
unlesbarer Hash oder eine unlesbare Größe als Änderung gilt.

**Registerzeile R 7360:**
- Datei, Testname, Urteil `behalten`, Kategorie `K3/K5` und Suite `crates-task` stimmen.
- Der Text nennt genau die geprüften Fälle: gleicher Text, einseitiger Hash, zwei Hashes, Größe, Zeit, beide
  Richtungen „vorhanden/fehlend“, fehlerhafter Text, Zeit vor 1970.
- Sechs Spalten wie die Kopfzeile.
- Der Name beginnt mit `project_sync_task_` (`S:50` `TEST_PREFIX`), also führt ihn auch der Job `functional` aus.
- Der Test braucht keine App-Daten und hat kein `#[ignore]`.

**Größenregel** (`S:130-151`: eine seit `v0.5.220` neue Datei unter 500 Zeilen und 50 KiB):
- `P/cache.rs`: 499 Zeilen, 18 923 Byte;
- `P/pair_gate.rs`: 419 Zeilen, 15 106 Byte;
- `P/pair_gate_signature_tests.rs`: 45 Zeilen, 1 864 Byte.

Alle drei Rust-Dateien erfüllen die Regel. `S` ist keine Rust-Datei.

## 5. Frage 3 – Doku

- **A-54** (`PS:399`, `FS:293-306`): zutreffend, belegt in Abschnitt 3.1.
  - Der Pfad `daemon/os/shared/remote_watch.rs` folgt der schon vorhandenen Schreibweise von A-54
    (`daemon/os/shared/own_writes.rs`) für `engine/src/daemon/…`. Beide Dateien existieren.
  - Die Registerzeile R 7332 sagt „mit Inhaltsvergleich des Setups (… A-54)“ und passt dazu.
- **C5-11** (`PS:283`): zutreffend nach `P/pair_gate.rs:342-352` (fehlend jetzt: `:345-346`; fehlend damals: `"-"`
  scheitert an `:349-351`).
- **Zeilenverweise:**
  - `PS:38` und `PS:193` stimmen (Abschnitt 2).
  - Der Kopf `PS:7` „Zeilennummern gelten für Commit `32ac0521`“ ist richtig. `32ac0521` entfernte in `P/cache.rs`
    nur Zeile 308 und hängte an `P/pair_gate.rs` am Ende an.
  - Alle `cache.rs`-Verweise in PS liegen unter Zeile 308: `:29`, `:31-34`, `:64`, `:71`, `:83-90`, `:101`,
    `:113-116`, `:127-128`, `:221`, `:277`, `:290`.
  - Alle `pair_gate.rs`-Verweise in PS liegen vor dem Anhang.
- **Clippy-Aussagen:**
  - `SZ:39-43` beschreibt `S:60-65` und `S:161-164` richtig.
  - `FS:482-485` beschreibt den Abbruch von Lauf 1 richtig: `never_loop` und `not_unsafe_ptr_arg_deref` gehören zu
    Clippys Gruppe „correctness“ und sind standardmäßig verweigert.
  - `SZ:506-508` ist richtig.
- **Tabelle „Tor 2 der Nachbesserung“** (`FS:495-507`):
  - Die Zeilen zu RS1-B-01 und RS1-N-01 bis RS1-N-04 stimmen.
  - Die Zeile RS1-B-02 (`FS:503`) nennt „behoben“, obwohl RS1-B-02 Punkt 3 offen ist. Die Zeile schränkt selbst ein
    („Befunde dort auf geänderten Zeilen sind möglich“). Dazu RS2-N-01.
  - „Doku-Commit Suite 1“ ist `45a123c5`. Die Tabelle kann ihren eigenen Hash nicht nennen; die Umschreibung ist
    eindeutig.
- **TODO-Zeile** (`docs/TODO.md:52`): Die Angaben stimmen. Wie FS:503 sagt sie „behoben in `32ac0521`“ ohne den Rest
  zu Punkt 3 (RS2-N-01).

## 6. Frage 4 – Regression, Datenverlust, Sicherheit, Projektregeln

- **Produktverhalten:** unverändert.
  - `P/cache.rs:306-311` `read_all` ist `#[cfg(test)]`.
  - `P/pair_gate.rs:417-419` bindet nur ein Testmodul ein.
  - `git diff b8e0abf1..45a123c5 -- native` ändert keinen Produktionspfad.
- **Datenverlust, Sicherheit:** keine Wirkung. Die Suite wird strenger (Exit 0 nötig, mehr Crates geprüft), nicht
  laxer.
- **Projektregeln:**
  - Registerzeile im selben Commit wie der Test (`32ac0521`). Ein Test mit demselben Verhalten existiert nicht:
    `P/resolve_tests.rs` prüft den Ablauf von `resolve`, nicht die Regel für sich.
  - Größenregel erfüllt (Abschnitt 4).
  - Neuer CI-Wächter in Skript und Doku zusammen (`S:12-15`, `S:56-59`, `SZ:39-43`).
  - Kein lokaler Build und kein lokaler Test laut Belegen des Hauptagenten.
  - Ohne neuen Befund: Die Graph-Auffrischung fehlt, begründet in `docs/TODO.md:52` („Werkzeug für diesen Nutzer
    nicht installiert“).

## 7. Befunde

### RS2-B-01 (P1) – `redundant_closure` auf der geänderten Zeile `M/domains/project.rs:281` lässt `gate` unter Linux scheitern

- **Beleg:**
  - `M/domains/project.rs:281`: `rt.drop_backends(&|key| crate::project::is_project_locator(key));`.
  - `M/runtime.rs:254`: `pub(crate) fn drop_backends(&self, matches: &dyn Fn(&str) -> bool)`.
  - `native/crates/engine/src/project/core/locator.rs:66`: `pub fn is_project_locator(locator: &str) -> bool`, nicht
    generisch.
  - Der Abschluss reicht seinen Parameter vom Typ `&str` unverändert an eine Funktion mit genau diesem Parametertyp
    weiter. Das ist der Grundfall von `clippy::redundant_closure` (Gruppe „style“, Standard `warn`).
  - Kalibrierung: GL meldet diesen Lint an `native/crates/engine/src/share/core/transport_purpose.rs:376` und
    `native/crates/storage/src/vfs/os/shared/confined_local_extensions.rs:142`. Nicht meldet er ähnliche Abschlüsse
    mit Deref-Anpassung (`&String` → `&str`, z. B. `native/crates/engine/src/elevate/core/helper_args.rs:155`).
  - Die Datei ist seit `v0.5.220` neu (angelegt in `626ac060`), jede Zeile gilt als geändert.
  - Das Modul übersetzt unter Linux mit `--tests` (`native/crates/mobile/src/lib.rs:12`), also im ersten Lauf von
    `CLIPPY_RUNS`.
  - Einschätzung: sicher genug für P1. Clippy lief nicht.
- **Fehlerfall:**
  - Lauf 2 meldet unter Linux eine Zeile der Form `crates/mobile/src/mobile/os/shared/domains/project.rs:281:…:
    warning: redundant closure …`. Der Wortlaut ist eine Annahme nach dem Muster aus GL.
  - `S:166-171` zählt sie als Befund auf einer geänderten Zeile.
  - Die Prüfung „no clippy finding on a line changed since v0.5.220“ scheitert, und der Job `gate` (Linux) ist rot.
  - Unter Windows ist das Modul nicht übersetzt, dort bleibt der Befund aus.
  - Folge: ein dritter Lauf derselben Suite.
- **Nötige Änderung:** `M/domains/project.rs:281` ändern in `rt.drop_backends(&crate::project::is_project_locator);`.
  Das Verhalten bleibt gleich, denn die Funktion erfüllt `for<'a> Fn(&'a str) -> bool`. Danach `FS:503` und die
  TODO-Zeile mit dem Commit ergänzen (RS2-N-01).

### RS2-N-01 (P2) – `FS:503` und `docs/TODO.md:52` nennen RS1-B-02 „behoben“, Punkt 3 ist offen

- **Beleg:**
  - `FS:503`: „RS1-B-02 (P1) | behoben: … Befunde dort auf geänderten Zeilen sind möglich“.
  - `docs/TODO.md:52`: „behoben in `32ac0521`“.
  - RS1-B-02 verlangte in Punkt 3, die danach erscheinenden Befunde in `cli`, `gui` und `mobile` zu beheben.
    `32ac0521` ändert dort keine Datei.
- **Fehlerfall:** Ein Leser hält RS1-B-02 für vollständig erledigt und erwartet einen grünen `gate`. Die Zeile selbst
  warnt aber vor möglichen Befunden. Kein Datenverlust.
- **Nötige Änderung:**
  - In `FS:503` „behoben (Punkte 1, 2, 4); Punkt 3 mit RS2-B-01 in `<Commit>`, weitere Befunde erst im Lauf
    sichtbar“ schreiben.
  - In `docs/TODO.md:52` entsprechend ergänzen.

### RS2-N-02 (P2) – Der neue Test prüft das Lesen von Größe und Hash nicht für sich

- **Beleg:** `P/pair_gate_signature_tests.rs:42-44`.
  - Die fehlerhaften Texte `"21:1"` und `"21:1:zz"` tragen die Zeit 1, `plain` hat `1_700_000_000_123`. `"21:1:zz"`
    ist deshalb über `:360` auch dann `false`, wenn das Lesen des Hashes nicht scheiterte.
  - Für die Größe gibt es keinen fehlerhaften Fall.
- **Fehlerfall:**
  - Eine spätere Änderung ersetzt in `P/pair_gate.rs:356` `u64::from_str_radix(hash, 16)` durch eine Form, die einen
    unlesbaren Hash als 0 nimmt. Ebenso möglich ist eine Form, die eine unlesbare Größe hinnimmt.
  - Der Test bleibt grün, und `signature_unchanged(Some(&plain), "21:1700000000123:zz")` wäre `true`.
  - Ein beschädigter Konfliktdatensatz würde dann eine geänderte verlierende Datei als unverändert durchlassen.
    Beschädigt sein müsste der Text, den `signature_text` schreibt.
  - Folge: `resolve` überschreibt sie. Die Versionierung des Setups sichert die überschriebene Fassung (PS C5-11).
- **Nötige Änderung (Empfehlung):** in `:42` die Fälle `"21:1700000000123:zz"` und `"x:1700000000123:0"` aufnehmen.
  Beide müssen `false` ergeben.

## 8. Offene Fragen und Annahmen

- **Annahme:** `cargo clippy … -- --cap-lints warn` deckelt auch `clippy::never_loop` und
  `clippy::not_unsafe_ptr_arg_deref` auf `warn`, und `clippy-driver` hängt die Option nur bei Workspace-Mitgliedern an
  (Abschnitt 3.2). Kein Lauf belegt das.
- **Annahme:** RS2-B-01 feuert. Grundlage sind die Kalibrierung an Lauf 1 und der Grundfall des Lints; Clippy lief
  nicht.
- **Offen:** Weitere Befunde auf geänderten Zeilen in `cli`, `gui` und `mobile` aus typabhängigen Lints (Abschnitt
  3.3, „nicht ausschließbar“). Ein Kandidat ist mir nicht bekannt.
- **Unbekannt:** welche stabile Rust-Version Lauf 2 bekommt (Abschnitt 3.4 Nr. 1).
- **Offen (aus `vier-augen-umsetzung-review-suite1.md` übernommen):**
  - ob Schreibvorgänge eines Laufs auf der Mitgliedsseite beim Wächter des Hauptgeräts ankommen
    (`engine/src/daemon/os/shared/remote_watch.rs` nicht gelesen);
  - ob das Wurzelpaket für MSVC übersetzt.

## 9. Gelesene und geschriebene Dateien

Gelesen:
- **Auftrag und Vorprotokoll:**
  - `/tmp/aw/t2s2/brief.md`;
  - `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-suite1.md`, vollständig.
- **Suite und Workflow:**
  - `native/test-project-sync-task.py`, Ausschnitte: Kopf, `TEST_PREFIX`, `CLIPPY_RUNS`, `stage_sizes`,
    `stage_clippy`, `job_gate`;
  - `native/test-speed-setup-task.py`, Ausschnitte: `Ran`, `run`, `changed_lines`;
  - `.github/workflows/project-sync-task.yml:1-140`;
  - `.github/actions/native-setup/action.yml`.
- **Lauf 48181885213:**
  - `GL/clippy.log`, `GL/summary.md`, `GL/summary.json`;
  - `GW/clippy.log`, `GW/summary.md`, `GW/summary.json`;
  - `FL/build.log` und `FW/build.log`, per Skript ausgewertet.
- **Geänderter Code:**
  - `P/cache.rs` (Diff, Zeilen 305-311, Zählung);
  - `P/pair_gate.rs:326-361`, `:410-419`;
  - `P/pair_gate_signature_tests.rs`;
  - die Diffs von `c334bfd4` an `native/crates/engine/src/daemon/os/shared/job_project_tests.rs`,
    `P/resolve_tests.rs` und `P/resolve_course.rs`;
  - `native/crates/engine/src/daemon/os/shared/project_tick.rs:136-142`;
  - den Diff von `P/store.rs`.
- **Code zu den Doku-Aussagen:**
  - `P/jobs.rs:77-160`, `:280-292`;
  - `native/crates/transfer/src/syncjobs/core/types.rs:199-235`;
  - `native/crates/transfer/src/syncjobs/os/shared/persistence.rs:355-372`;
  - `native/crates/engine/src/project/core/work.rs` (Treffer `is_frozen`, `holds_sessions`, `WorkState`);
  - `native/crates/cli/src/cli/hook_project_stop.rs` (Treffer `stop_in`, `stop_decision`);
  - `native/crates/storage/src/vfs/core/sync_signature.rs:1-18`;
  - `native/crates/engine/src/project/os/mod.rs:1-40`;
  - `native/crates/engine/src/project/os/windows.rs`.
- **`cli`, `gui`, `mobile`** (Clippy-Durchsicht; außer den genannten Zeilenbereichen ganz oder als Diff seit
  `v0.5.220`):
  - `cli`:
    - `hook_project.rs`, `hook_project_places.rs`, `hook_project_stop.rs`, `hook.rs`, `hook_install.rs`,
      `hook_policy.rs`;
    - `hook_managed.rs:222-232`, `mod.rs`, `target.rs`, `view_cmds.rs`, `project_cli.rs`, `project_cli_output.rs`;
    - `sync_jobs/compare.rs`;
    - `mcp.rs`, `mcp/catalog.rs`, `mcp/file_tools.rs`, `mcp/file_write.rs`, `mcp/patch_tool.rs`,
      `mcp/replace_tool.rs`, `mcp/replace_tool_journal.rs`;
    - `mcp/root_path.rs`, `mcp/root_tool.rs`, `mcp/transfer_tools.rs`, `mcp/mask_layer_guard.rs`, `mcp/server.rs`,
      `mcp/targets.rs`;
    - `mcp/project_guard.rs`, `mcp/project_tool.rs`, `mcp/project_tool_args.rs`;
    - `plugin/codex_hooks.rs`;
    - `hook_project_tests.rs:345-400`.
  - `gui`:
    - `projects_drafts.rs`, `projects_open.rs`, `projects_jobs.rs`, `projects_state.rs` (mit `:385-410`),
      `projects_ui.rs` (mit `:50-72`);
    - `projects_ui_detail.rs`, `projects_ui_text.rs`, `sync_manual_project.rs`;
    - `projects_state_tests.rs`, `sync_exit_gate_task_tests.rs`, `sync_manual_project_tests.rs`;
    - die Diffs von `bisync_ui.rs` (mit `:236-242`), `error_report.rs`, `frame_layout.rs`, `init.rs`,
      `menus_sync.rs`, `preview_core.rs`;
    - die Diffs von `state.rs`, `sync_core.rs`, `sync_run_state.rs`, `mod.rs`, `dialog_geometry_store.rs`,
      `sync_exit_gate.rs`, `sync_manual_run.rs`.
  - `mobile`:
    - `lib.rs`, `crumbs.rs`, `location.rs`;
    - `domains/mod.rs`, `domains/project.rs` (mit `:276-284`), `domains/project_tests.rs:1-170`;
    - `domains/sync_merge_recovery.rs`, `domains/sync_run.rs`, `pool.rs`, der Diff von `domains/sync_attempt.rs`,
      `domains/sync_run_project.rs`, `domains/sync_attempt_tests.rs` (Treffer);
    - `runtime.rs:254`.
- **Typen und Kalibrierung:**
  - `native/crates/engine/src/project/core/locator.rs:66`;
  - `native/crates/transfer/src/syncjobs/os/shared/job_state.rs:196-199`, `:294-297`;
  - `native/crates/engine/src/share/core/transport_purpose.rs:374-378`;
  - `native/crates/storage/src/vfs/os/shared/confined_local_extensions.rs:140-144`;
  - `native/crates/engine/src/elevate/core/helper_args.rs:148-160`;
  - `native/crates/engine/src/apps/os/linux_os/catalog.rs:118-125`;
  - `native/crates/engine/src/gdrive/core/sync_projection_names.rs:20-26`;
  - `native/crates/engine/src/daemon/os/shared/backend_ranges.rs:14-22`;
  - `native/crates/engine/src/screen/core/sharp_mode.rs:1-6`;
  - `native/crates/transfer/src/bisync/os/shared/snapshot_keyed_tests.rs:214-260`;
  - `native/crates/engine/src/autostart/os/linux_os.rs:330-360`.
- **Doku:**
  - die Diffs von `PS`, `FS`, `SZ` und `docs/TODO.md` (`b8e0abf1..45a123c5`);
  - `PS` (Treffer `cache.rs`, Zeilen 7, 38, 193, 230, 283, 399);
  - `SZ:320-332`;
  - `docs/tests/register.tsv` (Kopf, R 7332, R 7359, R 7360);
  - `docs/plaene/2026-12-08-project-sync/plan.md` (Treffer „C3“).
- **Per Skript** (Python über die Standardeingabe, nur lesend): alle seit `v0.5.220` geänderten Zeilen der Rust-Dateien
  in `native/crates/cli`, `gui`, `mobile`, `native/src` und `native/tests`, alle seit `e9dec013` geänderten Zeilen in
  `native/crates/core`, `storage`, `transfer` und `engine` sowie die Ziele der 23 Attribute `#[path = "../…"]`.

Geschrieben:
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-suite1-runde2.md` (dieses Protokoll), sonst
  nichts.
