# Vier-Augen-Prüfprotokoll der Umsetzung „Windows-Bildrate“ (Tor 2)

| Runde | Datum | Geprüfter Stand | Ergebnis |
|---|---|---|---|
| 1 | 2026-12-04 | Umsetzung M1–M6 im Arbeitsbaum | Keine Freigabe: drei Kompilierfehler `B-01` bis `B-03`; elf Abweichungen `A-01` bis `A-11` geprüft und zerstörungsfrei; Beobachtungen `O-01` bis `O-07`. Protokoll unverändert ab Abschnitt 0. |
| 2 | 2026-12-04 | Arbeitsbaum nach Einarbeitung von `B-01`–`B-03`, `O-01`, `O-02`, `O-05`, `O-06` und Dokumentation von `A-01`–`A-11` in `plan.md` | **Freigabe für Remote-Testsuite und Release** (Abschnitt R2) |
| 3 | 2026-12-04 | Arbeitsbaum über `d4025c1c` mit den Nachbesserungen nach Remote-Suite-Lauf `47392223559` (`host_pipeline_actor_wait.rs`, `bildkette_chain_credit_task_tests.rs`, `bildkette_capture_phase_task_tests.rs`, `plan.md`, `docs/tests/register.tsv`) | **Keine Freigabe im unveränderten Arbeitsbaum: ein P0-Kompilierfehler `B-04`** (privater `MonitorInfo`-Import in `bildkette_chain_credit_task_tests.rs:81`); Produktfix, `Grid15Ms625`-Präzisierung, Plan- und Registernachführung sind inhaltlich zerstörungsfrei und wirksam; **nach mechanischer Import-Korrektur `B-04` freigegeben für Bestätigungslauf der Remote-Suite und Release** (Abschnitt R3) |
| 4 | 2026-12-04 | Gesamtstand `4364530c` → Arbeitsbaum über `f5b96913` (`main`): Commit `f5b96913` (`host_pipeline_actor_wait.rs`, `bildkette_chain_credit_task_tests.rs` mit behobenem `B-04`) und unversionierte Änderungen nach Remote-Suite-Lauf `47413216976` (`dxgi_wait.rs` mit `Cadence::jitter`, 24-Proben-Fenster, `wake_slop`; `bildkette_capture_phase_task_tests.rs`; `plan.md`; `docs/tests/register.tsv`) | **Freigabe für den Bestätigungslauf von `.github/workflows/crates-task.yml` und danach für genau ein Release über `.github/workflows/release.yml`.** Kein Sperrbefund; `B-04` behoben; neue Beobachtungen `O-09` bis `O-11` ohne Sperrwirkung (Abschnitt R4) |
| 5 | 2026-12-04 | Gesamtstand `4364530c` → Arbeitsbaum über `2f1e2628` (`main`): unversionierte Nachbesserung nach Remote-Suite-Lauf `47435351718` (Linux-Befund `content_search_task_host_limit_holds_over_the_whole_search`) in `host_content_search_local.rs`, `host_content_search.rs`, `host_content_search_task_tests.rs`, `plan.md` §8.5 und `docs/tests/register.tsv` | **Freigabe für genau einen Bestätigungslauf von `.github/workflows/crates-task.yml` und danach für genau ein Release über `.github/workflows/release.yml`.** Kein Sperrbefund; Fix lokal wirksam nachgewiesen (alter Stand mit neuem Test `50/50` Fehlschläge, neuer Stand `0/200`); neue Beobachtungen `O-12` und `O-13` ohne Sperrwirkung, beide vorbestehend (Abschnitt R5) |

---

## R5. Gesamtabnahme des Umsetzungsstands über `2f1e2628` (Runde 5)

Prüfgegenstand:
1. Der gesamte Umsetzungsstand von Basis-Commit `4364530c` bis zum aktuellen Arbeitsbaum (60 Dateien laut `git diff --stat 4364530c`) gegen [`plan.md`](plan.md).
2. Commit `2f1e2628` (`dxgi_wait.rs`, `bildkette_capture_phase_task_tests.rs`, `plan.md`, `register.tsv`, dieses Protokoll): Er enthält genau den in Runde 4 abgenommenen Stand (`git diff --stat f5b96913 2f1e2628`: fünf Dateien; `dxgi_wait.rs` `241` Zeilen, `bildkette_capture_phase_task_tests.rs` `422` Zeilen wie in R4-5). Seit `2f1e2628` ist unter `native/crates/engine/src/screen` nichts geändert (`git diff 2f1e2628 -- native/crates/engine/src/screen`: `0` Zeilen). Die Urteile aus Runde 1 bis 4 zu M1–M6, `B-01`–`B-04`, `A-01`–`A-11` und `O-01`–`O-11` gelten unverändert.
3. Neu in dieser Runde ist die unversionierte Nachbesserung nach Lauf `47435351718` (`git status --short`: genau fünf Dateien): [`host_content_search_local.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search_local.rs), [`host_content_search.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search.rs), [`host_content_search_task_tests.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search_task_tests.rs), [`plan.md`](plan.md) (Kopfzeile, §8.2 `A-10`, neuer §8.5) und [`docs/tests/register.tsv`](../../tests/register.tsv) (eine Zeile).
4. Mitgelesen und unverändert: [`ordered_walk.rs`](../../../native/crates/storage/src/agent_proto/os/shared/ordered_walk.rs), [`content_walk.rs`](../../../native/crates/storage/src/agent_proto/os/shared/content_walk.rs), [`content_file.rs`](../../../native/crates/storage/src/agent_proto/os/shared/content_file.rs), [`host_content_search_remote.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search_remote.rs), [`host_content_search_tree.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search_tree.rs), [`host_content_search_ignore.rs`](../../../native/crates/engine/src/share/os/shared/host_content_search_ignore.rs) und `host_stream.rs` (`emit`).

Schreibumfang dieser Gegenprüfung: ausschließlich diese Datei. `git status --short` vor und nach der Prüfung bis auf diese Datei identisch. Prüfhilfen lagen außerhalb des Repositorys: Zielordner `/var/tmp/se-local-check` (wiederverwendet) und eine Kopie von `2f1e2628` unter `/var/tmp/se-r5-head` (nach der Prüfung gelöscht).

### R5-1. Abnahmeurteil

> [!IMPORTANT]
> **Freigabe für genau einen Bestätigungslauf von `.github/workflows/crates-task.yml` (Mindest-Timeout 30 Minuten) und danach für genau ein Release über `.github/workflows/release.yml` mit der vollständigen `main`-SHA.** Es besteht kein Sperrbefund (kein P0, kein P1).
>
> - **Kompilierbarkeit:** Der unveränderte Arbeitsbaum kompiliert ohne Fehler auf Linux (`--workspace --all-targets`) und auf `x86_64-pc-windows-gnu` (`--workspace --all-targets`), jeweils Rückgabewert `0`. In den drei geänderten `.rs`-Dateien erscheint auf keinem der beiden Ziele eine Warnung (R5-5).
> - **Wirksamkeit:** Der neue Test wurde lokal gegen beide Stände ausgeführt. Stand `2f1e2628` mit dem neuen Test: `50` von `50` Läufen schlagen fehl (`host_content_search_task_tests.rs:176`, Runde `0`, `max_hits = 1`: `0` gesendete Trefferzeilen bei `summary.hits == 1`). Das ist dieselbe Fehlerklasse wie im Linux-Befund aus Lauf `47435351718` (`1` statt `2`). Arbeitsbaum: `0` von `200` Läufen schlagen fehl (je `24` Mehrthread-Suchen, also `4800` Suchen mit `12` Threads), und alle sieben Tests von `host_content_search` sind grün (R5-2).
> - **Zerstörungsfreiheit:** `shared.cancel`, geschlossener Stream bzw. Sendefehler, Rechteentzug, Remote-Backend-Suche, `max_hits = 0` und die `FLUSH_LINES = 128`-Grenze verhalten sich wie vorher oder korrekter. Jeder Pfad ist in R5-3 einzeln belegt. `ordered_walk.rs` und der Remote-Pfad sind unverändert. Am Bildschirmpfad ist seit Runde 4 nichts geändert.
> - **Plan-, Dateigrößen- und Registerkonsistenz:** §8.5 stimmt mit Code und Test überein, und alle zitierten Zeilennummern des Altstands treffen zu. `A-10` nennt die realen Zeilenzahlen. `python3 native/test-register.py` meldet `7141 tests`, Rückgabewert `0` (R5-5).
> - **Beobachtungen ohne Sperrwirkung:** `O-12` (Mehrteil-Datei ohne `last = true`, wenn ein anderer Thread das Limit erreicht) und `O-13` (Rechteentzug genau nach dem Limit). Beide bestehen schon seit `4364530c` und sind durch die Änderung nicht entstanden (R5-4).
> - **Grenzen:** Die Testläufe fanden lokal auf Linux statt (`cargo test` mit genau einem Testfilter bzw. dem Modulfilter `host_content_search`, Ausnahme in `AGENTS.md` vom 2026-11-28; Produktivdienste wurden nicht berührt). Kein Windows-Testlauf, kein MSVC, keine Android-Ziele, keine reale Zwei-Rechner-Hardware. Für Lauf `47435351718` wurde über die öffentliche GitHub-API nur der Jobstand geprüft: `15` Jobs, davon `14` erfolgreich und `workspace (ubuntu-24.04)` fehlgeschlagen im Schritt „Every crate, every test“, `head_sha` `2f1e2628…`. Das Joblog selbst ist ohne Anmeldung nicht abrufbar; den Testnamen und die Werte `1`/`2` in §8.5 habe ich daraus nicht gelesen. Diese Fehlerklasse ist aber lokal reproduziert. Der Praxistest der Bildrate bleibt im Release-Bericht als ungeprüft auszuweisen und blockiert das Release nach `AGENTS.md` nicht.

### R5-2. Ursache und Wirksamkeitsnachweis

1. **Ursache am Altstand bestätigt:** `local::search` übergab `&shared.halt` als `cancel` an `ordered_walk` (`2f1e2628:host_content_search_local.rs:70`). `Shared::reserve` setzt beim Erreichen von `max_hits` `limited` und `halt` (`host_content_search.rs:165-168`), noch bevor der reservierende Thread seine gepufferten `Hits` aus `Sink.events` gesendet hat. Ein zweiter Thread in `Pool::take` sah `cancel == true` und rief `pool.fail(Interrupted)` auf (`ordered_walk.rs:96-102`). Der reservierende Thread brach darauf am Schleifenanfang ab (`ordered_walk.rs:192`), ohne `out.flush()` (`:198`) zu erreichen. `summary.hits` zählte die reservierten Zeilen trotzdem mit. Deshalb weichen gesendete Treffer von der Summenzeile ab.
2. **Behebung:** Als `cancel` geht jetzt `shared.cancel` an den Walk, also der echte Stream-Abbruch wie in `content_walk.rs:153`. Beim Limit endet der Walk daher regulär. Jeder Worker leert seine restlichen Aufträge ohne Lesezugriff: `folder()` und `file()` liefern bei `limited()` sofort `Ok(())`, und die Dateischleife bricht nach `limited()` ab. Vor `take()` sendet jeder Worker seinen Puffer (`ordered_walk.rs:198`). Danach schließt `run()` mit `Done` ab (`host_content_search.rs:404-419`). Gesendete Treffer und `summary.hits` sind damit gleich.
3. **Messung (lokal, `cargo 1.97.0`, Testprofil, `nice -n 15 ionice -c3`, `12` vCPUs, `walk_threads() = 12`):**

   | Stand | Test `content_search_task_host_limit_holds_over_the_whole_search` | Ergebnis |
   |---|---|---|
   | `2f1e2628` + neue Testdatei (Kopie außerhalb des Repositorys) | `50` Einzelläufe | **`50/50` fehlgeschlagen**, jeweils in Zeile `176` (`round 0 (limit 1): []`, links `0`) |
   | Arbeitsbaum | `200` Einzelläufe | **`0/200` fehlgeschlagen** |
   | Arbeitsbaum | Modulfilter `host_content_search` (`7` Tests: Rechte, Limit, Stream-Ende, Ignorierdateien, drei `ignore_files::rest_tests`) | `7 passed; 0 failed` |

   Der alte Stand fällt im Mehrthread-Teil deterministisch durch. Der neue Testteil prüft also die Ursache und nicht bloß einen seltenen Zufall. Der ursprüngliche Testteil (`max_hits = 2`, Zeile `140`) lief in diesen 50 Läufen vor dem Abbruch durch; das passt zu einem Fehler, der auf Linux-CI nur gelegentlich auftritt.
4. **`FLUSH_LINES`-Grenze:** `content_file.rs:266` sendet nach `128` Zeilen einen Teil mit `last = false`. `search_reader` hält `max_hits` zusätzlich je Datei (`content_file.rs:107-112`) und hängt nach dem Halt nur noch ein leeres Abschluss-`Hits` mit `last = true` an. `Sink::wire` verwirft dieses Abschlussereignis wegen `limited()`. Im Altstand blieb die Datei deshalb ohne `last = true` und ohne `files_matched`. Mit `last |= reached` (`host_content_search.rs:247`) schließt der 128-Zeilen-Teil die Datei ab. `FLUSH_BYTES = 256 KiB` greift bei `140` Zeilen `needle` nicht vorher (`128 × 46 B ≈ 5,9 KiB`). Der Testteil prüft also tatsächlich die Zeilengrenze.

### R5-3. Zerstörungsfreiheit der Abbruch- und Fehlerpfade

| Pfad | Vorher (`2f1e2628`) | Jetzt (Arbeitsbaum) | Urteil |
|---|---|---|---|
| **`shared.cancel`** (Client weg) | `check()` setzt `halt`, `take()` sah `halt` und brach ab; `ordered_walk` → `Err(Interrupted)`; `run()` → `Err` | `take()` sieht `cancel` direkt (`ordered_walk.rs:96-102`), `check()` → `Err(Interrupted)`, `emit` verweigert (`host_stream.rs:98-100`); Rückgabe `Err(Interrupted)` (`ordered_walk.rs:241-244`), da `ended_at_limit()` bei `cancel` falsch ist | gleich; Test `content_search_task_host_search_ends_with_its_stream` (erster Teil) grün |
| **Geschlossener Stream / Sendefehler** (`tx` ohne Empfänger, `cancel` nicht gesetzt) | `push` setzt `failed` und `halt` → `take()` brach über `halt` ab | Sendefehler in `flush` → `pool.fail` (`ordered_walk.rs:198-200`); in `push` gemerkter Fehler → `sink.failure()?` in `file()` (`host_content_search_local.rs:250`) bzw. neues `reader.sink.failure()` am Ende von `folder()` (`:215`) → `pool.fail`; andere Threads: `check()` mit `halt && !limited` → `Err(Interrupted)` (`host_content_search.rs:109-112`), laufende Leseoperation endet über `Watched::read` (`host_content_search_local.rs:280-282`) → `check()?` im Fehlerzweig (`host_content_search_local.rs:262`) | gleich, kein Hängen (jeder Thread endet über `pool.stopped`, `check()` oder `take()`); Test `…_ends_with_its_stream` (zweiter Teil) grün; das neue `reader.sink.failure()` deckt zusätzlich den Sendefehler nach erreichtem Limit ab, bei dem `check()` nicht greift |
| **Rechteentzug** ohne Limit | `check_read()` → `PermissionDenied` → `pool.fail` → `Err` | unverändert; zusätzlich prüft `folder()` am Ende `shared.check()?` (`host_content_search_local.rs:214`), sodass der Fehler früher greift | gleich |
| **Rechteentzug genau nach dem Limit** | `Err` des Walks wurde in `local::search` zu `Ok` umgedeutet | `Err` wandert über `visit` nach `run()`, das ihn per `ended_at_limit()` übergeht (`host_content_search.rs:400-403`); in der Containerschleife (`:453-456`) endet nur die ohnehin wirkungslose Folge der Geschwister (jede weitere `visit` liefert bei `limited()` sofort `Ok`) | gleichwertig; siehe `O-13` |
| **Wegfall der Umdeutung `Err(_) if ended_at_limit() → Ok`** in `local::search` | nötig, weil `halt` als `cancel` den Walk beim Limit immer mit `Interrupted` beendete | Beim Limit mit laufendem Stream kann ein Worker nur bei `cancel` oder Rechteentzug einen Fehler liefern: `check()` übergeht `halt` bei `limited`, `file()` übergeht Lese-Abbrüche bei `limited()`, `tools()` scheitert nie, weil `run()` die Abfrage vorher übersetzt (`:384`). Einziger Aufrufer ist `visit` (`:485`), und `run()` übergeht Fehler am Limit weiterhin | zerstörungsfrei |
| **Remote-Backend-Suche** (`host_content_search_remote.rs`, `_tree.rs`) | Backend erhält `&shared.halt` als `cancel`; ein einziger Verbraucherfaden leitet alles an einen `Sink` weiter | unverändert; `reserve` ist privat und nur über `Sink::wire` erreichbar; `last \|= reached` schließt jetzt auch dort einen exakt am Limit endenden Teil ab | zerstörungsfrei, Randfall korrekter |
| **`max_hits = 0`** | `reserve` → `wanted` | `reserve` → `(wanted, false)`; `granted == 0 && wanted > 0` ist dort nur bei `wanted == 0` erreichbar und greift dann nicht | gleich |
| **Ereignis mit nur Kontextzeilen oder leerem Abschluss** (`wanted == 0`) | durchgereicht (weil `granted < wanted` falsch war) | durchgereicht (Bedingung `granted == 0 && wanted > 0` falsch); `reached` nur im Wettlauf mit einem gleichzeitig reservierenden Thread wahr und markiert dann die ohnehin endende Datei | gleich |
| **Kosten nach dem Limit** | Walk brach sofort ab | Restaufträge werden ohne Datei-I/O geleert: je Ordnerauftrag ein `check()` (Atomics plus `check_read`), je Dateiauftrag ein Aufruf von `file()` mit sofortigem `Ok` und danach `break`; `portion` und Unterordner werden wegen `stopped()` nicht mehr eingereiht (`host_content_search_local.rs:145-147`, `:211`) | vernachlässigbar |

Die Sichtbarkeit `pub(super) cancel` öffnet das Feld nur für die Untermodule von `host_content_search` (`local`, `remote`, `tree`, `ignore_files`, Tests); die öffentliche Oberfläche bleibt gleich.

### R5-4. Neue Beobachtungen (ohne Sperrwirkung)

| ID | Prio | Fundstelle | Befund | Bewertung / Empfehlung |
|---|---|---|---|---|
| `O-12` | P3 | [`host_content_search.rs:236-238`](../../../native/crates/engine/src/share/os/shared/host_content_search.rs#L236-L238) mit `content_file.rs:262-268` | Eine Datei, deren erste `FLUSH_LINES`-Teile (`last = false`) schon gesendet sind und deren Rest erst nach dem Limit eines **anderen** Threads eintrifft, erhält kein Ereignis mit `last = true` und zählt nicht in `files_matched`. | Besteht schon seit `4364530c` und ist durch diese Änderung nicht entstanden. Betrifft nur Dateien mit mehr als `128` Trefferzeilen oder mehr als `256 KiB` Trefferzeilentext bei gesetztem `max_hits`; die gesendeten Treffer und `summary.hits` bleiben gleich. Der Test verwendet für diesen Teil kleine Dateien mit genau einem Ereignis und bleibt deterministisch. Möglicher späterer Weg: bei `limited()` für eine bereits angefangene Datei ein leeres Abschlussereignis mit `last = true` senden. |
| `O-13` | P3 | [`host_content_search.rs:400-403`](../../../native/crates/engine/src/share/os/shared/host_content_search.rs#L400-L403) mit `ordered_walk.rs:192` | Wird das Recht **genau nach** dem Erreichen von `max_hits` entzogen, endet ein Worker mit `PermissionDenied` → `pool.fail`. Die übrigen Worker brechen dann ohne `flush` ab, und `run()` sendet wegen `ended_at_limit()` trotzdem `Done`, dessen `hits` reservierte, aber ungesendete Zeilen enthalten kann. | Besteht schon seit `4364530c`; vorher trat das bei **jedem** Limit auf, jetzt nur noch bei diesem Wettlauf mit einem Rechteentzug. Keine Sperrwirkung. |

### R5-5. Kompilierbarkeit, Formatierung, Dateigrößen, Register- und Plankonsistenz

1. **Kompilierprüfung auf dem Server** (unveränderter Arbeitsbaum, `CARGO_INCREMENTAL=0`, `nice -n 15 ionice -c3`, Zielordner `/var/tmp/se-local-check`, `cargo 1.97.0` aus `~/.cargo/bin`; `/usr/bin/cargo` kann das `Cargo.lock` Version 4 nicht lesen):

   | Aufruf | Ergebnis |
   |---|---|
   | `cargo check --workspace --all-targets --keep-going` (Linux) | `Finished`, Rückgabewert `0`, `0` Fehler |
   | `cargo check --workspace --all-targets --keep-going --target x86_64-pc-windows-gnu` | `Finished`, Rückgabewert `0`, `0` Fehler |
   | `cargo test -p smart_explorer_engine --lib --no-run` (Linux) | `Finished`, Rückgabewert `0` |

   In `host_content_search.rs`, `host_content_search_local.rs` und `host_content_search_task_tests.rs` erscheint auf keinem Ziel eine Warnung. Die gemeldeten Warnungen liegen in nicht berührten Dateien.
2. **Formatierung:** `rustfmt --check --edition 2021` für die drei geänderten `.rs`-Dateien: Rückgabewert `0`.
3. **Dateigrößen (`wc -l -c`):** `host_content_search.rs` `499` Zeilen / `17 018` Bytes, `host_content_search_task_tests.rs` `317` / `11 829`, `host_content_search_local.rs` `286` / `9 592`. Alle liegen unter `500` Zeilen und `50 KiB`, und die Zahlen stimmen mit `plan.md` §8.2 `A-10` und §8.5 überein. `host_content_search.rs` liegt eine Zeile unter der Grenze; eine weitere Zeile dort verlangt eine Aufteilung.
4. **Register:** `python3 native/test-register.py` → `test register: 7141 tests, every one in the code and every one registered`, Rückgabewert `0`. Die Zeilenzahl von `docs/tests/register.tsv` bleibt `7142`. Die geänderte Zeile hält das 6-Spalten-Schema ein und beschreibt genau die Testinhalte: Gleichheit von gesendeten Treffern und `summary.hits`, `files_matched`, `last = true` und die 128-Zeilen-Grenze.
5. **Plan:** Die Kopfzeile nennt Lauf `47435351718`. Die zitierten Altstellen in §8.5 treffen am Stand `2f1e2628` zu: `host_content_search_local.rs:70` (`&shared.halt`), `host_content_search.rs:166-167` (`limited`/`halt`), `:241-247` (alte `wire`-Logik), `ordered_walk.rs:96-102`, `:192`, `:198` und `content_walk.rs:153` (`cancel,`). Laut Jobliste waren außer `workspace (ubuntu-24.04)` alle `14` Jobs erfolgreich, darunter `workspace (windows-2025)`; das stimmt mit „vollständig grün“ in §8.5 überein. Die Behebungspunkte 1–3 entsprechen dem Code. Abweichung vom freigegebenen Action Plan ist die Änderung der Inhaltssuche selbst. Sie ist als automatisch aufgenommener Befund in §8.5 dokumentiert und mit dieser Runde nach dem Vier-Augen-Prinzip auf Zerstörungsfreiheit (R5-3) und Wirksamkeit (R5-2) gegengeprüft. Auf die Bildrate wirkt sie nicht. Sie ist aber nötig, damit die Remote-Suite vor dem Release grün wird.
6. **Aufräumen:** Die Quellkopie `/var/tmp/se-r5-head` und die Protokolle unter `/tmp` sind gelöscht. `/var/tmp/se-local-check` ist durch die beiden Testbauten von `9.0G` auf `16G` gewachsen; keine Inkrementalcaches (`debug/incremental` leer); freier Platz auf `/` `382G`.

### R5-6. Reihenfolge bis zum Release

1. Die fünf unversionierten Änderungen und dieses Protokoll als Nachbesserungs-Commit auf `main` committen und pushen.
2. Genau einen bestätigenden Lauf von `.github/workflows/crates-task.yml` auf Remote-CI starten (Mindest-Timeout 30 Minuten). Tritt dort ein neuer Befund auf, bleibt er im selben Kandidaten und in derselben Version.
3. Nach grünem Suite-Lauf genau einmal `.github/workflows/release.yml` mit der vollständigen `main`-SHA starten und bis zur geprüften Veröffentlichung aller 28 Release-Assets begleiten. Der Praxistest auf zwei Windows-Rechnern ist im Release-Bericht als ungeprüft auszuweisen.

---

## R4. Gesamtabnahme des Umsetzungsstands über `f5b96913` (Runde 4)

Prüfgegenstand:
1. Der gesamte Umsetzungsstand von Basis-Commit `4364530c` bis zum aktuellen Arbeitsbaum (57 Dateien laut `git diff --stat 4364530c`) gegen [`plan.md`](plan.md).
2. Im Einzelnen neu gegenüber Runde 2 (`d4025c1c`):
   - Commit `f5b96913`: [`host_pipeline_actor_wait.rs`](../../../native/crates/engine/src/screen/core/host_pipeline_actor_wait.rs) (`PipelineActor::settle`), [`bildkette_chain_credit_task_tests.rs`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs) (mit behobenem `B-04`), `bildkette_capture_phase_task_tests.rs` (`Grid15Ms625`-Präzisierung), `plan.md`, `register.tsv`.
   - Unversionierter Arbeitsbaum (`git status --short`: genau vier Dateien): [`dxgi_wait.rs`](../../../native/crates/engine/src/screen/os/windows/dxgi_wait.rs), [`bildkette_capture_phase_task_tests.rs`](../../../native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs), [`plan.md`](plan.md) (Kopfzeile, M2-Punkt 3, Prüfergebnis, §8.2 `A-10`, neuer §8.4), [`docs/tests/register.tsv`](../../tests/register.tsv) (Zeile des Tests `win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter`).
3. Die in Runde 1 bis 3 geprüften Teile (M1 bis M6, `B-01` bis `B-03`, `A-01` bis `A-11`, `O-01` bis `O-08`) wurden auf unveränderten Stand gegen die damaligen Urteile abgeglichen; seit Runde 3 hat sich daran außer den oben genannten Dateien nichts geändert (`git diff --stat d4025c1c` und `git status --short`).

Schreibumfang dieser Gegenprüfung: ausschließlich diese Datei. `git status --short` vor und nach der Prüfung bis auf diese Datei identisch. Prüfhilfen lagen außerhalb des Repositorys (Simulationsprogramm unter `/root/.gemini/antigravity-cli/brain/6e025ecd-ab8c-422f-98ea-c71f484a644c/scratch/simcheck`, Zielordner `/var/tmp/se-local-check` und `/var/tmp/se-local-simcheck`).

### R4-1. Abnahmeurteil

> [!IMPORTANT]
> **Freigabe für genau einen Bestätigungslauf von `.github/workflows/crates-task.yml` (Mindest-Timeout 30 Minuten) und danach für genau ein Release über `.github/workflows/release.yml` mit der vollständigen `main`-SHA.** Es besteht kein Sperrbefund (kein P0, kein P1).
>
> - **Kompilierbarkeit:** Der unveränderte Arbeitsbaum kompiliert ohne Fehler auf Linux (`--workspace --all-targets`), auf `x86_64-pc-windows-gnu` (`--workspace --all-targets`) und als `-p smart_explorer --all-targets`, jeweils Rückgabewert `0`, `0` Warnungen in den Runde-4-Dateien (R4-5).
> - **`B-04`:** behoben, exakt wie in R3-2 vorgegeben (`bildkette_chain_credit_task_tests.rs:79-81`).
> - **Wirksamkeit des neuen `Cadence::jitter`-Fixes:** Eine wörtliche Übertragung von `dxgi_wait.rs` (alt = `f5b96913`, neu = Arbeitsbaum) und der Testfunktion `simulate` in ein eigenständiges Programm reproduziert den Windows-Fehlschlag aus Lauf `47413216976` exakt (alt: `PollJitter1Ms` `119` Abholungen / `80` ausgelieferte Bilder / `40` Leerabfragen) und bestätigt für den neuen Stand alle Erwartungswerte des Tests (R4-2). Ausgelieferte Bilder bei realem Poll-Jitter steigen von `80/120` auf `119/120` (±1 ms) und von `86/120` auf `118/120` (p95 3,3 ms).
> - **Zerstörungsfreiheit:** Der Fix ändert ausschließlich die Vorlaufzeit `lead` im Zweig ohne offene Abfrage und die Medianbildung von `Cadence::interval`; die Schutzgarantien `N-01` (keine Doppelabholung, `served`-Untergrenze), `F-03` (`timeout_ms >= 1`) und die Begrenzung `lead <= interval` bleiben unberührt. Bestandstests `bildkette_task_win_capture_cadence_follows_requests` und `bildkette_task_win_capture_schedule_reads_before_due` erfüllen ihre unveränderten Erwartungen auch mit der neuen Medianbildung (in der Simulation nachgerechnet, R4-3).
> - **Plan- und Registerkonsistenz:** `plan.md` und `register.tsv` stimmen mit dem Code überein; `python3 native/test-register.py` meldet `7141 tests`, Rückgabewert `0` (R4-5).
> - **Beobachtungen ohne Sperrwirkung:** `O-09` (Graphics-Capture-`MinUpdateInterval` folgt dem unverzerrten Median), `O-10` (vorübergehender Vollvorlauf nach Ratenanstieg oder Einzel-Wiederholabfrage), `O-11` (veraltete Modulkommentare) (R4-4).
> - **Grenzen:** Kein lokaler `cargo test` (`AGENTS.md`); die Testfunktion `simulate` wurde außerhalb des Repositorys auf Linux ausgeführt, nicht der Windows-Testlauf selbst. MSVC, Android-Ziele und reale Zwei-Rechner-Windows-Hardware wurden nicht geprüft; der Praxistest ist im Release-Bericht als ungeprüft auszuweisen und blockiert das Release nach `AGENTS.md` nicht. Die Angabe „2746 Engine-Tests grün“ in `plan.md` §8.4 stammt aus dem Remote-Lauf `47413216976` und wurde hier nicht erneut nachgeprüft.

### R4-2. Wirksamkeitsnachweis des `Cadence::jitter`-Fixes (Simulation)

Methode: `dxgi_wait.rs` des Arbeitsbaums und von `f5b96913` wurden wörtlich übernommen; ersetzt wurden nur `pub(in crate::screen::os)` durch `pub` und `FIRST_FRAME_WAIT` durch seinen Wert `Duration::from_secs(1)` (`capture_source.rs:37`). Die Funktion `simulate` (Zeilen `39-164` von `bildkette_capture_phase_task_tests.rs`) wurde unverändert per `include!` gegen beide Fassungen übersetzt (`cargo 1.97.0`, `--release`, niedrige Priorität). Die Simulation enthält keine Wanduhrabhängigkeit; alle Zeiten sind relativ zu einem `Instant`.

| Modus (120 Zyklen) | Neu: Abholungen / ausgeliefert / leer | Testerwartung | Alt (`f5b96913`): Abholungen / ausgeliefert / leer |
|---|---|---|---|
| `Grid15Ms625` (ohne `ProcessTimer`) | `118 / 106 / 14` | `118`, `106` | `118 / 106 / 14` |
| `HighRes1Ms` | `120 / 118 / 2` | `120`, `118`, leer `<= 2` | `120 / 117 / 3` |
| `PollJitter1Ms` (±1 ms) | `120 / 119 / 1` | `120`, `119`, leer `<= 2` | **`119 / 80 / 40`** (= Fehlschlag aus Lauf `47413216976`) |
| `PollJitterReal3Ms3` (p95 3,3 ms) | `120 / 118 / 2` | `120`, `118`, leer `<= 2` | `120 / 86 / 34` |

- Die alte Fassung ergibt genau die in `plan.md` §8.4 beschriebene Signatur (`119` statt `120`, `40` Leerabfragen, `80` ausgelieferte, also `39` überschriebene Bilder). Die Übertragung bildet das Windows-Verhalten damit getreu ab.
- **Langlauf ohne Drift** (neue Fassung): `1200` Zyklen ergeben `1200/1195/5` (`HighRes1Ms`), `1200/1197/3` (`PollJitter1Ms`), `1200/1198/2` (`PollJitterReal3Ms3`) und `1198/1073/127` (`Grid15Ms625`); keine Schlafjagd (`guard`-Schranke nie verletzt), keine Doppelabholung (Abholungen `<=` Zyklen).
- **Bedeutung für die Bildrate:** Auf dem Pfad mit `ProcessTimer` (M1 erwirbt ihn in jedem `screen-host-worker`) liefert die Aufnahme nach dem Fix bei realem Poll-Jitter `98–99 %` der angefragten Bilder rechtzeitig aus statt `67–72 %`. Zusammen mit M1/M2 (1–4 B/s → Zielrate) und M4 (TCP_NODELAY) ist die Wirkung auf die Bildrate massiv und auf die Steuerlatenz positiv. Der Fall ohne `ProcessTimer` bleibt bei `106/120` ausgelieferten Bildern (88 %) und tritt nur ein, wenn `timeBeginPeriod` scheitert.

### R4-3. Zerstörungsfreiheit und Randfälle des `dxgi_wait.rs`-Fixes

1. **Begrenzung und Doppelabholung:** `cadence.jitter()` ist stets `<= interval` (Rückgabe `interval.saturating_sub(min_gap)` mit `min_gap <= interval`), und `lead = self.lead().saturating_add(cadence.jitter()).min(interval)` (`dxgi_wait.rs:221`) bleibt wie bisher auf `interval` begrenzt. Damit gilt weiterhin `start = due - lead >= last` (`last` = letzte Anfrage); die Anhebung von `due` über `self.served` und `open_after` (`:198-212`) und der Zweig `open_poll` (`:184-189`) sind unverändert. Eine Doppelabholung ist strukturell ausgeschlossen wie in Runde 1 (`N-01`) belegt.
2. **Neue Medianbildung von `Cadence::interval` (`:65-81`):** Ab `4` Proben Mittelwert der beiden mittleren Werte der jüngsten `8` Abstände, darunter wie bisher unterer Median. Nachgerechnet:
   - `bildkette_task_win_capture_cadence_follows_requests` (Abstände `10, 10, 10, 20, 10` ms nach Burst-Filter) → `10 ms`; Pause `5 s` → `MAX_INTERVAL`. Unverändert erfüllt.
   - `bildkette_task_win_capture_schedule_reads_before_due` (eine Probe, `jitter() == 0` wegen `len < 2`) → alle sieben Erwartungen unverändert erfüllt.
   - `bildkette_task_win_capture_thread_sets_the_frame_interval` (Erwartung `5..=60 ms` bei 10-ms-Abfragen) ist von der Medianform nicht berührt.
   - Der Ringpuffer (`JITTER_WINDOW = 24`, `head`, `len`) läuft nach 100 Abständen korrekt um (`interval() == 10 ms`, `jitter() == 0`). Die frühere `Vec`-Allokation je `interval()`-Aufruf entfällt; `Cadence` bleibt `Clone + Default` (Arrays bis 32 Elemente).
3. **Randfälle von `Cadence::jitter` (`:86-114`), in der Simulation geprüft:**
   - Burst `< MIN_INTERVAL`, einzeln übersprungener Takt, Ratenabsenkung `120 → 30 B/s` (jeder Zwischenschritt) und Pause `5 s`: `jitter() == 0`. Das entspricht den neuen Testerwartungen.
   - Ratenanstieg `30 → 120 B/s` und eine einzelne Wiederholabfrage `2 ms` nach einer regulären Abfrage ergeben einen vorübergehenden Vollvorlauf (`O-10`), ohne Bildverlust und ohne Doppelabholung.
4. **`wake_slop` über `JITTER_WINDOW = 24`:** `lead()` nimmt das Maximum über 24 statt 8 Weckverspätungen. Eine einzelne Weckspitze wirkt dadurch etwa 0,3 s statt 0,1 s nach (früheres Aufwachen, durch `min(interval)` begrenzt). Das kostet keine Bilder; der Faden wartet ereignisgesteuert in `AcquireNextFrame` bzw. auf `FrameArrived`.
5. **Rechenaufwand je Schritt:** höchstens zwei `interval()`-Aufrufe (Sortieren von 8 Werten auf dem Stapel) und eine Schleife über 24 Werte unter der Slot-Sperre in `capture_thread.rs:100-104`; vernachlässigbar gegenüber einem Bildintervall.
6. **Commit `f5b96913`:** `PipelineActor::settle` ist inhaltlich identisch mit dem in R3-3 als zerstörungsfrei und wirksam bewerteten Stand (Diff `d4025c1c..f5b96913` nur `ok @ WorkCompletion::Snapshot(Ok(())) => ok` samt Kommentar). Der Unit-Test kompiliert jetzt (R4-5).

### R4-4. Neue Beobachtungen (ohne Sperrwirkung)

| ID | Prio | Fundstelle | Befund | Bewertung / Empfehlung |
|---|---|---|---|---|
| `O-09` | P2 | [`capture_thread.rs:102, 132-137`](../../../native/crates/engine/src/screen/os/windows/capture_thread.rs#L100-L138) → `capture_wgc.rs:298-301` → `capture_retirement.rs:161-166` (`SetMinUpdateInterval`) | `state.cadence.interval()` wird auch als `MinUpdateInterval` der Graphics-Capture-Sitzung gesetzt. Die neue unverzerrte Medianbildung liefert unter symmetrischem Jitter den wahren Abfrageabstand statt des bisher tendenziell kleineren unteren Medians. Wenn die Pipeline genau mit der Bildwiederholrate des Monitors anfragt (z. B. 60 B/s bei 60 Hz), liegt `MinUpdateInterval` dadurch näher an oder knapp über dem Bildwiederholabstand, und Windows kann einzelne Kompositorbilder auslassen. | Kein Sperrgrund: Der Hauptpfad für Monitore ist Desktop Duplication (Graphics Capture ist dort Rückfall, B-12); bei der Zielrate 76 B/s (`13,158 ms < 16,667 ms`) tritt der Effekt nicht auf; der alte untere Median hatte dieselbe Grenzlage, nur seltener. Empfehlung für eine spätere Runde: für `set_frame_interval` einen Abschlag (z. B. `interval * 7 / 8`) oder den kleinsten jüngsten Abstand verwenden. |
| `O-10` | P3 | [`dxgi_wait.rs:86-114`](../../../native/crates/engine/src/screen/os/windows/dxgi_wait.rs#L86-L114) | Nach einem Ratenanstieg (`30 → 120 B/s`) liefert `jitter()` für die ersten drei kurzen Abstände `25 ms`; eine einzelne Wiederholabfrage `2 ms` nach einer regulären Abfrage bei 76 B/s ergibt `jitter() == 11,158 ms` für die folgenden `24` Abstände (≈ 0,3 s). In beiden Fällen sättigt `lead` auf `interval`: Der Faden holt direkt nach der letzten Anfrage ab und wartet ereignisgesteuert bis `due`. | Kein Bildverlust und keine Doppelabholung (R4-3, Punkt 1); im ungünstigsten Fall ist das ausgelieferte Bild bis zu einem Intervall älter (Latenz, nicht Bildrate). Wiederholabfragen unter 1 ms werden wie bisher verworfen. `plan.md` M2-Punkt 3 beschreibt den Schutz gegen frühere höhere Raten zutreffend, erwähnt den Ratenanstieg aber nicht; kein Korrekturbedarf vor dem Release. |
| `O-11` | P3 | `bildkette_capture_phase_task_tests.rs:1-4`, `bildkette_chain_credit_task_tests.rs:5-6` | Der Modulkommentar der Phasentests nennt nur „±1 ms poll jitter“, nicht den neuen Modus `PollJitterReal3Ms3` und die Auslieferungsprüfung; `O-08` (veralteter Satz „Not registered yet“) besteht fort. | Rein dokumentarisch; kann bei Gelegenheit geglättet werden. |

### R4-5. Kompilierbarkeit, Formatierung, Dateigrößen, Register- und Plankonsistenz

1. **Kompilierprüfung auf dem Server** (unveränderter Arbeitsbaum, `CARGO_INCREMENTAL=0`, `nice -n 15 ionice -c3`, Zielordner `/var/tmp/se-local-check`, `cargo 1.97.0`, Gesamtdauer 5 min):

   | Aufruf | Ergebnis |
   |---|---|
   | `cargo check --workspace --all-targets --keep-going` (Linux) | `Finished`, Rückgabewert `0`, `0` Fehler |
   | `cargo check --workspace --all-targets --keep-going --target x86_64-pc-windows-gnu` | `Finished`, Rückgabewert `0`, `0` Fehler |
   | `cargo check -p smart_explorer --all-targets` | `Finished`, Rückgabewert `0`, `0` Fehler |

   In `dxgi_wait.rs`, `bildkette_capture_phase_task_tests.rs`, `host_pipeline_actor_wait.rs`, `bildkette_chain_credit_task_tests.rs`, `capture_thread.rs`, `capture_thread_slot.rs` und `host_capture_snapshot.rs` erscheint keine Warnung. Die gemeldeten Warnungen liegen ausschließlich in nicht berührten Dateien.
2. **Formatierung:** `rustfmt --check --edition 2021` für `dxgi_wait.rs`, `bildkette_capture_phase_task_tests.rs`, `host_pipeline_actor_wait.rs` und `bildkette_chain_credit_task_tests.rs`: Rückgabewert `0`.
3. **Dateigrößen (`wc -l -c`):** `dxgi_wait.rs` `241` Zeilen / `9 721` Bytes, `bildkette_capture_phase_task_tests.rs` `422` / `14 851`, `host_pipeline_actor_wait.rs` `245` / `9 602`, `bildkette_chain_credit_task_tests.rs` `202` / `8 225`. Alle unter `500` Zeilen und `50 KiB`; deckungsgleich mit `plan.md` M2-Prüfergebnis (`241 Z.`, `422 Z.`) und §8.2 `A-10`.
4. **Register:** `python3 native/test-register.py` → `test register: 7141 tests, every one in the code and every one registered`, Rückgabewert `0`. Die geänderte Zeile für `win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter` hält das 6-Spalten-Schema ein und nennt genau die geprüften Werte (`118/106`, `120/118`, `120/119`, `120/118`, `jitter() == 0` bei Burst, übersprungenem Takt und Ratenabsenkung `120 → 30 B/s`); alle stimmen mit Test und Simulation überein.
5. **Plan:** Kopfzeile (Läufe `47392223559` und `47413216976`, `B-01`–`B-04`), M2-Punkt 3 (`Cadence`-Fenster, Median, `jitter`, `wake_slop` über `JITTER_WINDOW`, `lead`-Formel), Prüfergebnis M2, §8.2 `A-10` und §8.4 (Befund, Ursache, Behebung, Testwerte) stimmen mit `dxgi_wait.rs:11-15, 58-114, 136-158, 221` und dem Test überein. Abweichung vom freigegebenen Action Plan: die `Cadence::jitter`-Erweiterung selbst; sie ist als automatisch aufgenommener Befund in §8.4 dokumentiert und mit dieser Runde nach dem Vier-Augen-Prinzip auf Zerstörungsfreiheit (R4-3) und Wirksamkeit (R4-2) gegengeprüft.
6. **Aufräumen:** Keine Inkrementalcaches (`debug/incremental` leer), `/var/tmp/se-local-check` unverändert `9.0G`, freier Platz auf `/` `390G`. Der Zielordner der Simulation `/var/tmp/se-local-simcheck` wurde nach der Prüfung gelöscht.

### R4-6. Reihenfolge bis zum Release

1. Die vier unversionierten Änderungen und dieses Protokoll als Nachbesserungs-Commit auf `main` committen und pushen.
2. Genau ein bestätigender Lauf von `.github/workflows/crates-task.yml` auf Remote-CI (Mindest-Timeout 30 Minuten). Ein dort neu auftretender Befund bleibt im selben Kandidaten und derselben Version.
3. Nach grünem Suite-Lauf genau ein Dispatch von `.github/workflows/release.yml` mit der vollständigen `main`-SHA bis zur geprüften Veröffentlichung aller 28 Release-Assets; der Praxistest auf zwei Windows-Rechnern ist im Release-Bericht als ungeprüft auszuweisen.

---

## R3. Gegenprüfung der Nachbesserungen nach Remote-Suite-Lauf `47392223559` (Runde 3)

Prüfgegenstand: die fünf unversionierten Arbeitsbaum-Änderungen über Commit `d4025c1c` (`main`) nach Remote-Suite-Lauf `47392223559` (`windows-2025`):
1. [`host_pipeline_actor_wait.rs`](../../../native/crates/engine/src/screen/core/host_pipeline_actor_wait.rs) (`PipelineActor::settle`),
2. [`bildkette_chain_credit_task_tests.rs`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs) (`win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish`),
3. [`bildkette_capture_phase_task_tests.rs`](../../../native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs) (`win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter`),
4. [`plan.md`](plan.md) (Kopfzeile, M2-Prüfergebnis (a), `A-10`, `A-11` und §8.3),
5. [`docs/tests/register.tsv`](../../tests/register.tsv) (Zeilen `7132` und `7142`).

Schreibumfang dieser Gegenprüfung: ausschließlich diese Datei (`git status --short` vor und nach der Prüfung abgesehen von `vier-augen-umsetzung-review.md` identisch).

### R3-1. Abnahmeurteil

> [!CAUTION]
> **Keine Freigabe im vorliegenden unveränderten Arbeitsbaum: Kompilierfehler `B-04` (P0) verhindert das Übersetzen von `smart_explorer_engine (lib test)` auf Linux und Windows.**
>
> - **`B-04` (P0):** In [`bildkette_chain_credit_task_tests.rs:81`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs#L81) importiert der neue Test `MonitorInfo` aus `crate::screen::core::wire_hello`, wo `MonitorInfo` nur privat per `use super::window_list::{MonitorInfo, SourceId};` (`wire_hello.rs:16`) eingebunden ist (`error[E0603]: struct import 'MonitorInfo' is private`, Rückgabewert `101` auf Linux und `x86_64-pc-windows-gnu`). Damit würde der Bestätigungslauf von `.github/workflows/crates-task.yml` beim Übersetzen der Engine-Tests abbrechen.
> - **Inhaltliche Gegenprüfung (Produktcode, Tests, Plan, Register):** Sämtliche fachlichen Änderungen sind **zerstörungsfrei, wirksam, format- und größenkonform sowie registerkonsistent**:
>   - Der Fix in `PipelineActor::settle` (`host_pipeline_actor_wait.rs:58-63`) beseitigt den `Snapshot`-Doppelversand nach `gop.finish()`, erhält das Retry-Verhalten für jeden vor `gop.finish()` abgebrochenen `Snapshot(Err(_))` vollständig und führt in `host_session.rs` sowie `PipelineActor::apply` zu keiner Regression (R3-3).
>   - Die Präzisierung für `WakeMode::Grid15Ms625` (`118` von `120` Abholungen in `cycles - 4..=cycles`) in `bildkette_capture_phase_task_tests.rs:146-167` gibt die tatsächliche Arithmetik von `Schedule::step` auf dem 15,625-ms-Systemraster ohne `ProcessTimer` exakt wieder und trennt den Beitrag von M2 (`1–4` → `118/120`, keine Phasenjagd, keine Doppelabholung) sauber vom Beitrag von M1 (`118/120` → `120/120` ab Zyklus 1) (R3-4).
>   - `plan.md` und `docs/tests/register.tsv` (`7141` Tests, `python3 native/test-register.py` Rückgabewert `0`) stimmen exakt mit dem Code überein (R3-5).
> - **Bedingte Freigabe ohne weitere Vier-Augen-Runde:** Die Korrektur von `B-04` verschiebt ausschließlich `MonitorInfo` um zwei Zeilen in den bereits direkt darüber stehenden `window_list`-Import (R3-2), ändert kein Verhalten und keine Zeilenzahl (`202` Zeilen, `rustfmt --check` fehlerfrei) und kompiliert in Lauf B auf Linux und `x86_64-pc-windows-gnu` mit Rückgabewert `0` und `0` neuen Warnungen (R3-5). **Unmittelbar nach Einarbeitung von `B-04` ist der Stand freigegeben für den Bestätigungslauf von `.github/workflows/crates-task.yml` und danach für genau ein Release über `.github/workflows/release.yml`.**

### R3-2. Vor dem Bestätigungslauf zu behebender Befund (`B-04`) und Randbeobachtung (`O-08`)

| ID | Prio | Fundstelle | Befund (Beleg) | Vorgegebene Korrektur |
|---|---|---|---|---|
| **`B-04`** | **P0** | [`bildkette_chain_credit_task_tests.rs:79-81`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs#L79-L81) (`win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish`) | Lauf A (`CARGO_INCREMENTAL=0`, Linux und `x86_64-pc-windows-gnu`, jeweils `--workspace --all-targets --keep-going`): `error[E0603]: struct import 'MonitorInfo' is private` bei `use crate::screen::core::wire_hello::{HostPlatform, MonitorInfo};`. Öffentlich definiert ist `pub struct MonitorInfo` in [`window_list.rs:82`](../../../native/crates/engine/src/screen/core/window_list.rs#L82). Betroffen ist ausschließlich das Testziel `smart_explorer_engine (lib test)`; `smart_explorer_engine (lib)` und `-p smart_explorer --all-targets` kompilieren bereits fehlerfrei. | In `bildkette_chain_credit_task_tests.rs:79-81` `MonitorInfo` in den vorhandenen `window_list`-Import aufnehmen:<br>`use crate::screen::core::window_list::{ListSource, MonitorInfo, SourceId, WindowList};`<br>`use crate::screen::core::wire_control::ControlBlock;`<br>`use crate::screen::core::wire_hello::HostPlatform;`<br>Zeilenzahl bleibt `202`, `rustfmt --check --edition 2021` fehlerfrei, Lauf B auf Linux und `x86_64-pc-windows-gnu` jeweils Rückgabewert `0` und `0` Warnungen in den R3-Dateien. |
| `O-08` | P3 (ohne Sperrwirkung) | [`bildkette_chain_credit_task_tests.rs:5-6`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs#L5-L6) | Vorbestehender Modulkommentar aus Basis-Commit `4364530c` lautet weiterhin `Not registered yet (docs/tests/register.tsv): the manager adds the rows.`, obwohl alle drei Tests dieser Datei in `docs/tests/register.tsv` eingetragen sind (`test-register.py` Rückgabewert `0`). | Kein Release-Hindernis; kann unverändert bleiben oder bei Gelegenheit geglättet werden. |

### R3-3. Gegenprüfung 1: `Snapshot`-Doppelversand-Fix in `PipelineActor::settle` und neuer Unit-Test

1. **Ursachen- und Wirksamkeitsbeweis (`host_capture_snapshot.rs` + `host_pipeline_actor_wait.rs` + `node_screen_still_tests.rs`):**
   - In [`Pipeline::snapshot_epoch`](../../../native/crates/engine/src/screen/core/host_capture_snapshot.rs#L62-L187) endet jeder Abbruch- oder Fehlerpfad vor dem Stromabschluss mit `Err(...)` (`:69-73`, `:93-98`, `:109-115`, `:157-160`, `:171-176` mit `gop.reset()`, `:182-185` mit `gop.reset()`).
   - Ausschließlich im Erfolgszweig `:178-180` (`Ok(_) => { gop.finish(); Ok(()) }`) — unmittelbar nachdem `:171` `!work.current(work_epoch)` noch als `false` geprüft hatte — ruft `GopWriter::finish` (`gop_stream.rs:481-483`) `self.send.finish()` auf dem `StreamKind::Snapshot`-QUIC-Uni-Strom auf. Damit sind sämtliche Datensätze einschließlich FIN unumkehrbar an den QUIC-Sendepuffer übergeben.
   - Fällt ein `work.interrupt()` in das Fenster zwischen `:171`/`:179` und `PipelineActor::settle` — insbesondere durch `self.watch_route()` direkt am Beginn von `PipelineActor::poll()` ([`host_pipeline_actor.rs:207`](../../../native/crates/engine/src/screen/core/host_pipeline_actor.rs#L207), noch vor dem Pollen von `self.job` in `:210`) beim Loopback-Routenwechsel in [`node_screen_still_tests.rs:103-140`](../../../native/crates/engine/src/share/core/node_screen_still_tests.rs#L103-L140) — gilt in `settle` (`host_pipeline_actor_wait.rs:54`) `overtaken == true`.
   - Vor dem Fix überschrieb `WorkCompletion::Snapshot(_)` in `:58` auch `Ok(())` mit `Err(Interrupted)` und reihte `self.job_snapshot` (`640×360`) in `:79` erneut in `self.pending.snapshot` ein, sodass der Gastgeber vor der zweiten Betrachteranforderung (`max_size = Some(320×200)`) ein zweites `640×360`-Standbild schickte (`node_screen_still_tests.rs:132`).
   - Mit `ok @ WorkCompletion::Snapshot(Ok(())) => ok` (`host_pipeline_actor_wait.rs:60`) bleibt `completion` auf `Ok(())`, `cancelled` (`:67-72`) ist `false`, `self.job_snapshot` wird geleert (`:81`), `self.pending.snapshot` wird nicht erneut belegt, und `self.completion` liefert regulär `Some(WorkCompletion::Snapshot(Ok(())))`. Der Doppelversand ist damit an seiner Wurzel beseitigt.

2. **Zerstörungsfreiheit — Vollständiger Erhalt des Retry-Verhaltens bei abgebrochenem `Snapshot(Err(_))`:**
   - Wurde der Snapshot tatsächlich vor `gop.finish()` durch `interrupt()` abgebrochen (`ErrorKind::Interrupted` aus `snapshot_epoch:70, 95, 110, 173`) oder scheiterte er während eines gleichzeitigen `interrupt()` mit einem beliebigen Fehler `Err(_)`, trifft in `host_pipeline_actor_wait.rs:61-63` der Zweig `WorkCompletion::Snapshot(Err(_))` zu und bildet das Ergebnis wie bisher auf `WorkCompletion::Snapshot(Err(PipelineError::capture(io::Error::from(io::ErrorKind::Interrupted))))` ab.
   - Dadurch wird `cancelled = true` (`:67-72`); sofern `!self.stopped && self.pending.snapshot.is_none()` gilt (`:73-80`), übernimmt `self.pending.snapshot = self.job_snapshot.take()` den abgebrochenen Auftrag für den nächsten Bilddurchlauf (ohne eine inzwischen eingetroffene neuere `Snapshot`-Anforderung in `self.pending.snapshot` zu überschreiben), und `if !cancelled` (`:82-84`) unterdrückt `self.completion`, sodass der Betrachter keinen fälschlichen `HostFrame::Error` erhält.
   - Bei `overtaken == false` und `Snapshot(Err(failure))` bleibt `cancelled == false` (Prüfung aller `capture_snapshot`-Implementierungen in `host_backend.rs:118`, `host_worker_source.rs:299`, `host_worker_main.rs:384`, `portal_session.rs:454`, `host_admission.rs:207` und `capture_prepared_lifetime.rs:170`: keine liefert ohne `WorkControl::interrupt()` ein `io::ErrorKind::Interrupted`), sodass echte Aufnahmefehler unverändert über `self.completion` als `HostFrame::Error` an den Betrachter gemeldet werden.

3. **Zerstörungsfreiheit — Keine Regression in `host_session.rs` und `PipelineActor::apply`:**
   - In [`Session::produce_with`](../../../native/crates/engine/src/screen/core/host_session.rs#L330-L370) führt `Some(WorkCompletion::Snapshot(Ok(())))` zu `completed = true` und `next = None`: Es wird kein Fehlerrahmen gesendet (`:336`), bei aktiver Fensterfamilie läuft wie bei jedem regulären Abschluss `family_snapshot(false)` (`:355-365`), und anschließend startet `begin_chained()` bzw. `begin_tick()` (`:366-370`) den nächsten Bildauftrag (einschließlich eines gegebenenfalls bereits in `pending.snapshot` wartenden Folge-Standbilds).
   - Sowohl in `PipelineActor::poll()` (`host_pipeline_actor.rs:212-215`) als auch in `PipelineActor::finished()` (`host_pipeline_actor_wait.rs:210-212`) folgt auf `settle` unmittelbar `self.apply()`. Alle vom überholenden Ereignis gesetzten `pending`-Einträge (`route_reset`, `source`, `expect`, `mode`, `visible`, `active`, `invalidate`, `rebind`, `keyframe`, `layout_keyframe`) werden unverändert auf `pipeline` angewendet, und `self.blocked = self.stopped` (`:307`) gibt den Akteur wieder frei. Da `snapshot_epoch:121` beim Öffnen des Standbildstroms bereits `self.reset_stream()` ausgeführt hat (`gop.is_none()`, `keyframe_due == true`), beginnt auch nach einem `watch_route()`-Überholer der nächste Video-Tick mit einem frischen Schlüsselbild in einer neuen Gruppe.
   - Der Zweig `WorkCompletion::Tick(_)` bei `overtaken == true` (`Ok(Produced::Reset)`) und der `JoinError`-Zweig (`:86-93`) sind unverändert.

4. **Aussagekraft und Determinismus des neuen Tests (`bildkette_chain_credit_task_tests.rs:60-202`):**
   - Der Test prüft `PipelineActor::settle` direkt und ohne Wanduhr-Schlafzeiten (lediglich ein äußeres `tokio::time::timeout(Duration::from_secs(10), ...)` um den Loopback-Verbindungsaufbau) in allen drei relevanten Fällen:
     1. Überholtes `Snapshot(Err(_))` → `completion.is_none()`, `pending.snapshot == Some(full)`, `job_snapshot == None`.
     2. Überholtes `Snapshot(Ok(()))` bei leerem `pending.snapshot` → `completion` liefert `Some(WorkCompletion::Snapshot(Ok(())))`, `pending.snapshot == None`, `job_snapshot == None`.
     3. Überholtes `Snapshot(Ok(()))` bei bereits eingereihtem Folgeauftrag `pending.snapshot = Some(small)` → `completion` liefert `Some(WorkCompletion::Snapshot(Ok(())))`, `pending.snapshot` behält `Some(small)`.
   - Nach Behebung von `B-04` kompiliert und deckt dieser Test die Fehlerursache deterministisch ab.

### R3-4. Gegenprüfung 2: Präzisierung der `Grid15Ms625`-Prüfaussage in `bildkette_capture_phase_task_tests.rs`

- **Unabhängige Nachrechnung von `simulate(WakeMode::Grid15Ms625, 120)` ([`bildkette_capture_phase_task_tests.rs:30-168`](../../../native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs#L30-L168)) gegen [`dxgi_wait.rs`](../../../native/crates/engine/src/screen/os/windows/dxgi_wait.rs#L103-L178):**
  - Bei 76 B/s beträgt das Verbraucherintervall `interval = 13 158 µs` (`cost = 450 µs`), während ein einzelnes Weckquant des groben Systemrasters ohne `ProcessTimer` `15 625 µs` (`> interval`) lang ist.
  - Liegt bereits ein frisches Bild im Slot (`fresh == true`), entnimmt der nächste Verbraucher-Poll dieses Bild planmäßig ohne `notify_all` (`capture_thread.rs:325-330`, in `simulate` abgebildet durch `!fresh` in Zeile `112`), sodass `Step::Sleep` bis zum nächsten `15 625 µs`-Systemtick durchschläft.
  - Während `wake_slop` in den ersten Zyklen von `0` über `450 µs` und `8 301 µs` bis `>= 13 158 µs` anwächst, überholt das `15 625 µs`-Raster genau zweimal ein `13 158 µs`-Intervall (`2` ausgelassene Zyklen).
  - Sobald `lead = self.lead().min(interval)` (`dxgi_wait.rs:106, 169`) auf `interval` (`13 158 µs`) sättigt, gilt nach jedem bedienten Takt `start = due - interval = last <= now`: `Schedule::step` gibt kein `Step::Sleep` mehr aus, sondern geht direkt in das ereignisgesteuerte `Step::Acquire` (`AcquireNextFrame`), womit sämtliche verbleibenden Zyklen bis Zyklus `120` ohne Phasenjagd und ohne Doppelabholung exakt einmal bedient werden (`118` von `120` insgesamt).
  - Mit `ProcessTimer` (M1, `WakeMode::HighRes1Ms` und `WakeMode::PollJitter1Ms`) bleibt das Prüfergebnis unverändert `120 == 120` ab Zyklus 1.
- **Bewertung:** Die Präzisierung schwächt keine Schutzgarantie (`N-01` Doppelabholungsfreiheit, `F-03` `timeout_ms >= 1`, `guard <= cycles * 8` gegen Schlafjagd) ab, sondern korrigiert eine im ursprünglichen Test zu eng gefasste Erwartung für den isolierten M2-Fall ohne `ProcessTimer` (`118/120` statt `1–4` vor M2) und weist zugleich den eigenständigen Zusatznutzen von M1 (`118/120` → `120/120`) nach.

### R3-5. Kompilierbarkeit, Dateigrößen, Formatierung, Schichtgrenzen und Registerkonsistenz

1. **Kompilierprüfung auf dem Server (`CARGO_INCREMENTAL=0`, `nice -n 15 ionice -c3`, Zielordner `/var/tmp/se-local-check`, `cargo 1.97.0`):**

   | Lauf & Aufruf | Ergebnis |
   |---|---|
   | **Lauf A (unveränderter Arbeitsbaum):** `cargo check --workspace --all-targets --keep-going` (Linux) | **Rückgabewert `101`**: genau 1 Fehler (`B-04`: `E0603` privater `MonitorInfo`-Import in `bildkette_chain_credit_task_tests.rs:81`) in `smart_explorer_engine (lib test)`; alle übrigen Crates und Ziele im Workspace fehlerfrei |
   | **Lauf A (unveränderter Arbeitsbaum):** `cargo check --workspace --all-targets --keep-going --target x86_64-pc-windows-gnu` | **Rückgabewert `101`**: identischer einzelner Fehler (`B-04`) in `smart_explorer_engine (lib test)`; `smart_explorer_engine (lib)` und alle übrigen Crates und Ziele fehlerfrei |
   | **Lauf A (unveränderter Arbeitsbaum):** `cargo check -p smart_explorer --all-targets` | `Finished`, **Rückgabewert `0`**, `0` Fehler |
   | **Lauf B (isolierte Kopie `/var/tmp/se-local-review-src` mit Korrektur `B-04`, danach gelöscht):** `cargo check -p smart_explorer_engine --all-targets` (Linux) | `Finished`, **Rückgabewert `0`**, `0` Fehler, `0` Warnungen in den R3-Dateien |
   | **Lauf B (isolierte Kopie `/var/tmp/se-local-review-src` mit Korrektur `B-04`, danach gelöscht):** `cargo check -p smart_explorer_engine --all-targets --target x86_64-pc-windows-gnu` | `Finished`, **Rückgabewert `0`**, `0` Fehler, `0` Warnungen in den R3-Dateien |

   - **Bereinigung und Plattenplatz:** Keine eigenen Protokolldateien in `/var/tmp/se-local-check/` angelegt; die temporäre Prüfkopie `/var/tmp/se-local-review-src` wurde unmittelbar per `EXIT`-Trap entfernt (`! -e /var/tmp/se-local-review-src` bestätigt). `debug/incremental` und `x86_64-pc-windows-gnu/debug/incremental` stehen wegen `CARGO_INCREMENTAL=0` weiter bei je `4.0K` (`/var/tmp/se-local-check` gesamt `9.0G`, freier Platz auf `/` `74G`).

2. **Dateigrößen (`< 500 Zeilen`, `< 50 KiB`), Formatierung und Schichtgrenzen:**
   - Alle **50** seit Basis-Commit `4364530c` geänderten bzw. neuen `.rs`-Dateien liegen unter `500 Zeilen` (Maximum: `bildkette_chain_task_tests.rs` mit `498` Zeilen) und unter `50 KiB` (Maximum: `mf_encoder.rs` mit `20 007` Bytes).
   - Die drei in Runde 3 geänderten `.rs`-Dateien messen:
     - `host_pipeline_actor_wait.rs`: `245` Zeilen / `9 602` Bytes,
     - `bildkette_chain_credit_task_tests.rs`: `202` Zeilen / `8 227` Bytes (mit Korrektur `B-04`: `202` Zeilen / `8 225` Bytes),
     - `bildkette_capture_phase_task_tests.rs`: `362` Zeilen / `12 794` Bytes.
     Dies stimmt exakt mit den Angaben in `plan.md` `A-10` (`:399`) überein; eine erneute Anpassung von `plan.md` für `B-04` ist nicht erforderlich.
   - `rustfmt --check --edition 2021` läuft für alle drei geänderten `.rs`-Dateien (sowie in Lauf B für die um `B-04` korrigierte Datei) ohne Abweichung durch.
   - `host_pipeline_actor_wait.rs` und `bildkette_chain_credit_task_tests.rs` in `screen/core/` sind vollständig frei von Plattformimporten, FFI und `#[cfg(windows/linux/android)]`.

3. **Register- und Plankonsistenz:**
   - `python3 native/test-register.py` meldet: `test register: 7141 tests, every one in the code and every one registered` (Rückgabewert `0`; Zuwachs von `7140` auf `7141` durch `win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish`).
   - Beide geänderten bzw. neuen Zeilen in `docs/tests/register.tsv` (`:7132` und `:7142`) halten das 6-Spalten-Schema (`Datei`, `Test`, `behalten`, `K5`, `Schützt`, `crates-task`) ein und geben den geprüften Schutzgegenstand präzise wieder.
   - `plan.md` führt den Befund aus Remote-Suite-Lauf `47392223559` in Kopfzeile, M2-Prüfergebnis (a), `A-10`, `A-11` (`255-ms-Takt`) und §8.3 widerspruchsfrei nach.

4. **Grenzen dieser Prüfung:**
   - Gemäß `AGENTS.md` wurde lokal kein `cargo test` ausgeführt; der Laufzeitnachweis der 7141 Tests einschließlich `win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish`, `screen_task_ipc_still_snapshot_roundtrip` und `win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter` erfolgt im Bestätigungslauf von `.github/workflows/crates-task.yml`.
   - Windows wurde lokal gegen `x86_64-pc-windows-gnu` typgeprüft (MSVC baut auf dem Remote-Runner); Android-NDK-Ziele und reale Zwei-Rechner-Windows-Hardware wurden lokal nicht geprüft (kein Release-Blocker nach `AGENTS.md`).

### R3-6. Reihenfolge bis zum Release

1. `B-04` in [`bildkette_chain_credit_task_tests.rs:79-81`](../../../native/crates/engine/src/screen/core/bildkette_chain_credit_task_tests.rs#L79-L81) exakt wie in R3-2 angegeben beheben.
2. Nachbesserungs-Commit erstellen und auf `main` pushen.
3. Genau ein bestätigender Lauf von `.github/workflows/crates-task.yml` auf Remote-CI (Mindest-Timeout 30 Minuten).
4. Nach grünem Suite-Lauf genau ein Dispatch von `.github/workflows/release.yml` mit der vollständigen `main`-SHA bis zur geprüften Veröffentlichung aller 28 Release-Assets.

---

## R2. Abschließende Gegenprüfung (Runde 2)

### R2-1. Abnahmeurteil

> [!IMPORTANT]
> **Freigabe für den einmaligen Lauf von `.github/workflows/crates-task.yml` und danach für genau ein Release über `.github/workflows/release.yml`.** Tor 2 ist damit abgeschlossen.
>
> **Befunde und Abweichungen:**
> - `B-01`, `B-02` und `B-03` sind wie vorgegeben behoben.
> - `O-01`, `O-02`, `O-05` und `O-06` sind eingearbeitet. Die Einarbeitung ist zerstörungsfrei; der einzige verbleibende Rest ist eine kosmetische Formatabweichung (R2-2).
> - `A-01` bis `A-11` stehen in `plan.md` §8.2 und decken sich mit Abschnitt 4 dieses Protokolls.
>
> **Kompilierbarkeit:** Der gesamte Workspace kompiliert ohne Fehler (R2-3): Linux, `x86_64-pc-windows-gnu` (jeweils alle Ziele) und `-p smart_explorer`.
>
> **Keine neuen Fehler:** Die Einarbeitung erzeugt keinen neuen Fehler und keine neue Compiler-Warnung.
>
> **Grenzen:**
> - Es lief kein Test (`AGENTS.md`); die Tests laufen in der Remote-Suite.
> - Windows wurde als `-gnu` geprüft, nicht als MSVC.
> - Es gab keine Prüfung für ein Android-Ziel und keine Messung auf Windows-Hardware.
> - Ein ausbleibender Praxistest blockiert das Release nicht. Er ist im Release-Bericht als ungeprüft auszuweisen.

### R2-2. Nachprüfung der Befunde und Beobachtungen

| Punkt | Urteil | Beleg im Arbeitsbaum |
|---|---|---|
| `B-01` | erledigt | [`capture_thread.rs`](../../../native/crates/engine/src/screen/os/windows/capture_thread.rs) `exact_frame`: `let image = image.clone();` vor `state.open_poll = false;`, danach `return Ok(SourceFrame::Frame(image));`. Gleiche Semantik wie vorgegeben. Kompiliert unter Windows (R2-3). |
| `B-02` | erledigt | [`ipc_listener_tests.rs`](../../../native/crates/engine/src/daemon/os/shared/ipc_listener_tests.rs): `tx.send(nodelay.ok())`, `assert_eq!(client.nodelay().ok(), Some(true))`, `assert_eq!(rx.recv_timeout(…).unwrap(), Some(true))`. Die Prüfaussage (`TCP_NODELAY` auf beiden Seiten) ist unverändert. |
| `B-03` | erledigt | [`screen_view_epoch.rs:16, 37, 43`](../../../native/crates/mobile/src/mobile/os/shared/domains/screen_view_epoch.rs#L16-L43): `begin_connection`, `note_pong` und `rtt_ms` sind `pub(in super::super)`, wie `send_fallback`/`send` in derselben Datei. Sichtbar ist das nur innerhalb von `screen_view`; die öffentliche Oberfläche wächst nicht. |
| `O-01` | erledigt | `InputMapper::has_backlog` ist aus [`screen_input_map.rs`](../../../native/crates/gui/src/app/core/screen_input_map.rs) entfernt. Es gibt keinen Aufrufer im Workspace (`grep` ergibt keinen Treffer). Die `dead_code`-Warnung aus Runde 1 tritt im Lauf nicht mehr auf. `plan.md` M5 nennt die Datei. |
| `O-02` | erledigt bis auf einen kosmetischen Rest | `rustfmt --check --edition 2021` ist ohne Abweichung für `capture_thread.rs`, `host_mode.rs` (jetzt 416 Zeilen), `mf_encoder.rs` (Reihenfolge der `mod`-Zeilen), `screen_view.rs`, `bildkette_win_fps_stats_task_tests.rs`, `bildkette_capture_phase_task_tests.rs`, `chain_meter.rs`, `screen_view_epoch.rs`, `screen_input_map.rs`, `capture_thread_slot.rs`, `mf_encode_trace.rs` und `screen_view_rtt_task_tests.rs`. **Rest:** `ipc_listener_tests.rs:246` wünscht die durch `B-02` umbrochene `assert_eq!`-Zeile wieder einzeilig. Die CI prüft die Formatierung nicht. Kein Release-Hindernis; bei Gelegenheit `rustfmt` auf diese Datei anwenden. |
| `O-05` | erledigt, Test jetzt aussagekräftig | Siehe Absatz unter dieser Tabelle. |
| `O-06` | erledigt | [`chain_meter.rs:281-300`](../../../native/crates/engine/src/screen/core/chain_meter.rs#L281-L300): Bei `Δt > CAPTURE_COUNTERS_STALE_US` wird `counters_rates = None` gesetzt, und der neue Stand wird nur zur Basis. Damit erscheint keine über die Pause verdünnte Rate; spätestens mit dem nächsten Stand (etwa 1 s) steht wieder die richtige Rate. Siehe Absatz unter dieser Tabelle. |
| `O-03`, `O-04`, `O-07` | bewusst nicht eingearbeitet, zulässig | Nicht Teil des Auftrags dieser Runde und nach Runde 1 keine Release-Hindernisse. `O-04` ist in der Remote-Suite durch `--test-threads=1` (`test-crates-task.py:468`) entschärft. |

**`O-05` im Einzelnen** ([`bildkette_capture_phase_task_tests.rs`](../../../native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs)):
- Der Test stellt einen Takt von etwa 255 ms ein. Das liegt über `MAX_BLOCK` (100 ms) und unter `MAX_INTERVAL`.
- Er synchronisiert über einen neuen Zähler `gpu_ready` im Fake-Grabber, statt fest zu schlafen. Die zweite GPU-Abholung ist also sicher veröffentlicht, bevor die zweite Abfrage kommt.
- Gegenprobe ohne den `open_poll`-Weckpfad:
  1. Nach der zweiten Abfrage schläft `screen-capture` bis kurz vor `due` (≈ 255 ms) in Abschnitten von höchstens `MAX_BLOCK`.
  2. `exact_frame` setzt bei +100 ms `renew`, und `reopen` erhöht `reopened` auf 1.
  3. `assert_eq!(reopened, 0)` schlägt dann fehl.
- Mit dem Weckpfad holt der Faden das Bild 42 sofort ab. Der Test unterscheidet damit alt und neu.
- Zeitreserve: Der Zubringer liefert nach 10 ms, die Frist liegt bei 100 ms (Faktor 10, wie in `N-08` als zulässig festgelegt).
- Die Zählerprüfung am Ende ist unverändert (`O-04`, siehe Tabelle).

**`O-06` im Einzelnen** ([`bildkette_win_fps_stats_task_tests.rs`](../../../native/crates/engine/src/screen/core/bildkette_win_fps_stats_task_tests.rs)):
- **Verträglichkeit mit `R3-2`:** „nicht gemeldet“ erscheint weiterhin erst nach mehr als 2,5 s ohne Stand. Die Grenze 2,5 s selbst wird noch gerechnet; die Abfrage ist `>`, nicht `>=`.
- **Test, Nachrechnung:**
  1. Eine Lücke von 3,5 s ergibt `None`.
  2. Der folgende Stand nach 1 s ergibt (381 − 305) / 1 s = 76/s.
  3. Ein Zurücksetzen auf 0 innerhalb von höchstens 2,5 s ergibt `Some(0)` (`saturating_sub`), danach wieder 76/s.
  4. Die Prüfungen 1,013 s, 2-s-Lücke, 2 500 000 µs und 2 500 001 µs aus Runde 1 sind unverändert.
- **Zerstörungsfreiheit:** Nur die neue Statistikzeile ist betroffen. Keine Steuerentscheidung hängt an diesen Raten.

### R2-3. Kompilierbarkeit (Nachweis)

Alle Läufe auf dem unveränderten Arbeitsbaum, also ohne Kopie und ohne Korrekturen des Prüfers. Bedingungen:
- `CARGO_INCREMENTAL=0`;
- `nice -n 15 ionice -c3`;
- Zielordner `/var/tmp/se-local-check`;
- Toolchain `cargo 1.97.0`.

| Aufruf | Ergebnis |
|---|---|
| `cargo check --workspace --all-targets --keep-going` (Linux; deckt die Crate-Tests aus `cargo test --workspace --exclude smart_explorer_android --exclude smart_explorer` und die Programme ab) | `Finished`, Rückgabewert 0, 0 Fehler |
| `cargo check --workspace --all-targets --keep-going --target x86_64-pc-windows-gnu` | `Finished`, Rückgabewert 0, 0 Fehler |
| `cargo check -p smart_explorer --all-targets` (Programme ohne `test-support` der Crate-Dev-Abhängigkeiten) | Rückgabewert 0, 0 Fehler |

**Warnungen:** In den berührten Dateien bleiben nur drei Warnungen. Alle bestanden schon auf `4364530c` und stammen nicht aus dieser Umsetzung:
- `worker_wire.rs:29` (`StageEncoder` ungenutzt);
- `worker_wire.rs:36` (`MAX_RECORD_BYTES` ungenutzt);
- `screen_view_widget.rs:39` (Feld `picture` wird nicht gelesen).

**Bereinigung eigener Prüfdateien:**
- Alle eigenen Protokolle `/var/tmp/se-local-check/review*.log` aus Runde 1 und Runde 2 sind gelöscht.
- Die Prüfkopie `/var/tmp/se-local-review-src` aus Runde 1 ist gelöscht.
- Wegen `CARGO_INCREMENTAL=0` sind keine Inkrementalcaches entstanden (`debug/incremental` und `x86_64-pc-windows-gnu/debug/incremental` je 4 KB).
- Freier Platz auf `/` danach: 78 GB.

### R2-4. Zerstörungsfreiheit, Dateigrößen, Register, Wirksamkeit

- **Zerstörungsfreiheit:**
  - Seit Runde 1 haben sich nur `capture_thread.rs`, `ipc_listener_tests.rs`, `screen_view_epoch.rs`, `screen_input_map.rs`, `chain_meter.rs`, `host_mode.rs`, `mf_encoder.rs`, `screen_view.rs`, `bildkette_win_fps_stats_task_tests.rs` und `bildkette_capture_phase_task_tests.rs` geändert. Grundlage: Änderungszeit der Dateien und Durchsicht der Diffs.
  - `host_mode.rs`, `mf_encoder.rs` und `screen_view.rs` enthalten nur Formatierung bzw. die Reihenfolge der Modulzeilen.
  - `mf_encoder_restart.rs` ist inhaltlich unverändert gegenüber Runde 1 (`self.trace.reset()`, `A-01`).
  - Die Bewertungen der Abschnitte 5.2 bis 5.5 aus Runde 1 gelten unverändert: Nebenläufigkeit, Lebensdauern, Oberflächen-Gleichstand, Rückwärtskompatibilität und Schichtgrenzen.
- **Dateigrößen:** Alle 48 berührten bzw. neuen `.rs`-Dateien liegen unter 500 Zeilen und unter 50 KiB. Die größten:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `bildkette_chain_task_tests.rs` | 498 | 16 303 |
  | `mf_encoder.rs` | 496 | 20 007 |
  | `screen_view_run.rs` | 493 | 19 241 |
  | `screen_view_widget.rs` | 493 | 19 026 |
  | `screen_input_map.rs` | 493 | 18 535 |
  | `screen_view.rs` | 491 | 19 046 |
  | `os/mod.rs` | 482 | 16 527 |
  | `host_worker_encode.rs` | 479 | 18 891 |

  Weitere: `capture_thread.rs` 403, `bildkette_capture_phase_task_tests.rs` 352, `bildkette_win_fps_stats_task_tests.rs` 216, `chain_meter.rs` 433. Die größte Bytezahl beträgt 20 007 B. `plan.md` `A-10` stimmt mit diesen Werten überein.
- **Register:**
  - `python3 native/test-register.py` meldet: „test register: 7140 tests, every one in the code and every one registered“, Rückgabewert 0.
  - Es kommen keine Tests hinzu und keine entfallen; Namen und Dateien sind gegenüber Runde 1 gleich.
  - Die Register-Aussagen zu `win_fps_fix_task_exact_frame_wakes_sleeping_capture_via_open_poll` und `win_fps_fix_task_capture_counters_wire_and_r3_2_elapsed_rates` decken die verschärften Prüfungen inhaltlich ab.
- **Wirksamkeit** (Modellrechnung, unverändert gegenüber Runde 1):
  - M1 + M2 beseitigen die Phasenjagd. Bei bewegtem Inhalt steigt die Bildrate von 1–4 B/s auf die Zielrate, zunächst etwa 76 B/s.
  - M4 entfernt die Verzögerung aus Nagle-Algorithmus und verzögerter Bestätigung auf der lokalen Bild- und Eingabeverbindung (`Latenz p95` unter 50 ms erwartet).
  - M6 macht die Begrenzungsstelle sichtbar: `Aufnahme-Takt`, `begrenzt durch Quelle` und `Umlaufzeit`. `O-06` hält die Zeile `Aufnahme-Takt` auch nach Pausen frei von verdünnten Raten.
  - Erwartete Nachweissignatur und Toleranz: Abschnitt 7.

### R2-5. Hinweis zu `plan.md`

Die Statuszeile von `plan.md` lautet schon vor dieser Runde „Tor 2 abgenommen“. Mit diesem Urteil trifft die Aussage jetzt zu. Eine Änderung an `plan.md` ist nicht nötig.

### R2-6. Nächste Schritte (unverändert aus Abschnitt 8)

1. Meilenstein-Commits erstellen und pushen.
2. Genau ein Lauf von `crates-task.yml` mit mindestens 30 Minuten Timeout; Befunde im selben Kandidaten beheben.
3. Genau ein Dispatch von `release.yml` mit der vollständigen `main`-SHA bis zur geprüften Veröffentlichung aller 28 Assets.

---

# Protokoll Runde 1 (unverändert)

Prüfgegenstand: die gesamte Umsetzung im Arbeitsbaum (Basis-Commit `4364530c`, `main`, unversioniert; 45 geänderte und 7 neue Dateien) gegen den Action Plan [`plan.md`](plan.md) und die Freigabevorgabe `R3-2` aus [`vier-augen-plan-review.md`](vier-augen-plan-review.md). Prüfer: unabhängiger Zweitprüfer, nicht der Umsetzer. Datum: 2026-12-04.

Schreibumfang dieses Prüfschritts: ausschließlich diese Datei. Quell-, Test-, Oberflächen-, Register- und übrige Plandateien blieben unverändert (`git status` vor und nach der Prüfung gleich).

## 0. Methode und Grenzen

1. **Diff-Abgleich:** Jede geänderte und neue Datei wurde mit `git diff` gegen `4364530c` gelesen und Punkt für Punkt gegen M1 bis M6, Abschnitt 3 (U1–U7, F-01–F-10, N-01–N-09, `R3-2`), Abschnitt 4 (Zerstörungsfreiheit, Oberflächen, Dateigrößen) und Abschnitt 6 (Register, Tests) des Plans gehalten.
2. **Kompilierprüfung auf dem Server** (zulässig nach `AGENTS.md`, Ausnahme vom 2026-11-28: `cargo check` für Linux und das Windows-Ziel, alle Ziele, niedrige Priorität, Zielordner `/var/tmp/se-local-check` außerhalb des Repositorys):
   - Lauf A, unveränderter Arbeitsbaum: `cargo check --workspace --all-targets` (Linux) und `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`.
   - Lauf B, Kopie des Arbeitsbaums außerhalb des Repositorys (`/var/tmp/se-local-review-src`, danach gelöscht) mit den drei minimalen Korrekturen aus Abschnitt 1, `--keep-going`, beide Ziele; zusätzlich `cargo check -p smart_explorer --all-targets` (Programme ohne das `test-support`-Feature der Crate-Dev-Abhängigkeiten).
3. **Statische Prüfungen:** `python3 native/test-register.py`, `wc -l -c` aller berührten `.rs`-Dateien, `rustfmt --check` auf den berührten Dateien, Durchsicht von `core/` und `os/shared/` auf Plattformimporte und `#[cfg]`.
4. **Grenzen:** Kein Testlauf (`cargo test` bleibt nach `AGENTS.md` der Remote-Suite vorbehalten). Das Windows-Ziel wurde als `x86_64-pc-windows-gnu` geprüft, nicht als MSVC (der Release-Runner baut MSVC; Unterschiede betreffen Linker und Toolchain, nicht die Rust-Typprüfung). Android wurde nicht für ein Android-Ziel geprüft (Ziel und NDK nicht installiert); die geänderten Android-Dateien (`os/android/chain_info.rs`, `crates/mobile/...`) sind plattformneutral bzw. kompilieren in Lauf B auf dem Linux-Host. Keine Windows-Hardware-Messung.
5. **Nebenwirkung der Prüfung (offengelegt):** Lauf B füllte das Wurzeldateisystem des Servers kurzzeitig bis auf 50 MB (der vorhandene Cache `/var/tmp/se-local-check` belegte 80 GB). Behoben durch Löschen der reinen Inkrementalcaches (`debug/incremental`, `x86_64-pc-windows-gnu/debug/incremental`, `x86_64-unknown-linux-gnu/debug/incremental`, zusammen 75 GB); danach 80 GB frei. Repository und Produktionsdienste wurden nicht berührt. Empfehlung für künftige lokale Prüfläufe: `CARGO_INCREMENTAL=0`.

---

## 1. Abschließendes Tor-2-Urteil

> [!CAUTION]
> **Keine Freigabe für Remote-Suite und Release im vorliegenden Stand.** Die Umsetzung kompiliert nicht:
> - **B-01 (P0):** Die Windows-Produktbibliothek `smart_explorer_engine` kompiliert nicht (Borrow-Fehler in `exact_frame`). Damit bricht jeder Windows-Build ab: Suite, Installer und Release.
> - **B-02 (P0):** Der neue M4-Test kompiliert auf allen Plattformen nicht (`io::Error` hat kein `PartialEq`).
> - **B-03 (P0):** Der neue M6-Android-Test kompiliert nicht (private Methoden aus einem Geschwistermodul aufgerufen).
>
> Die drei Korrekturen sind je eine bis drei Zeilen und ändern kein Verhalten (Abschnitt 2). Mit genau diesen Korrekturen kompiliert der gesamte Workspace in Lauf B fehlerfrei: Linux und `x86_64-pc-windows-gnu`, alle Ziele, sowie `-p smart_explorer` ohne `test-support`.
>
> **Nach Behebung von B-01 bis B-03 gilt die Umsetzung als freigegeben für die Remote-Suite** (`.github/workflows/crates-task.yml`) **und danach für das Release.** Eine weitere Vier-Augen-Runde ist dafür nicht nötig: Die Korrekturen sind mechanisch und hier vollständig vorgegeben. Abschnitt 4 nennt die Planabweichungen; alle sind geprüft und als zerstörungsfrei und wirksam bewertet, keine braucht eine weitere Gegenprüfung.

**Sachliche Bewertung jenseits der Kompilierfehler:**
- Die Umsetzung entspricht M1 bis M6 einschließlich `N-01` bis `N-09` und `R3-2` inhaltlich vollständig.
- Die Taktlogik (M2) ist widerspruchsfrei und frei von Doppelabholungen.
- Die Rückwärtskompatibilität von Netz, Daemon-IPC und Worker-Pipe ist gewahrt.
- Schichtgrenzen, Dateigrößen und Register sind eingehalten.

**Wirksamkeit (Modellrechnung wie in Tor 1, keine Hardwaremessung):**
- M1 + M2 heben die Bildrate bei bewegtem Inhalt von 1–4 B/s auf die Zielrate, zunächst etwa 76 B/s.
- M4 baut die Verzögerung aus Nagle-Algorithmus und verzögerter Bestätigung auf beiden Richtungen der lokalen Verbindung ab.
- M6 macht die Begrenzungsstelle in der Statistik sichtbar.

Der Praxistest auf zwei Windows-Rechnern bleibt ungeprüft und blockiert das Release nach `AGENTS.md` nicht.

---

## 2. Vor dem Remote-Lauf zu behebende Befunde

| ID | Prio | Fundstelle | Befund (Beleg) | Vorgegebene Korrektur |
|---|---|---|---|---|
| **B-01** | **P0** | [`capture_thread.rs:272-276`](../../../native/crates/engine/src/screen/os/windows/capture_thread.rs#L272-L276) (`ThreadedGrabber::exact_frame`) | Lauf A, Windows: `capture_thread.rs:274:21: error[E0502]: cannot borrow 'state' as mutable because it is also borrowed as immutable`. `image` leiht aus `state.last`, danach schreibt `state.open_poll = false`. Betroffen ist die Produktbibliothek (nicht nur Tests): Kein Windows-Programm, kein Installer und kein Release lässt sich bauen. Linux ist nicht betroffen (die Datei wird nur unter Windows übersetzt), deshalb fiel der Fehler bei einer reinen Linux-Prüfung nicht auf. | Das Bild vor dem Schreibzugriff klonen: `let image = image.clone(); state.open_poll = false; return Ok(SourceFrame::Frame(image));`. Gleiche Semantik. In Lauf B geprüft. |
| **B-02** | **P0** | [`ipc_listener_tests.rs:240, 248, 249`](../../../native/crates/engine/src/daemon/os/shared/ipc_listener_tests.rs#L240-L249) (`win_fps_fix_task_ipc_listener_and_proof_enable_tcp_nodelay`) | Lauf A, Linux und Windows: `error[E0369]: binary operation '==' cannot be applied to type Result<bool, std::io::Error>` (zweimal). `std::io::Error` implementiert kein `PartialEq`. Dadurch kompiliert das Testziel von `smart_explorer_engine` auf keiner Plattform, und die gesamte Engine-Testsuite fällt aus. | Zeile 240: `tx.send(nodelay.ok())`. Zeile 248: `assert_eq!(client.nodelay().ok(), Some(true));`. Zeile 249: `assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), Some(true));`. In Lauf B geprüft. |
| **B-03** | **P0** | [`screen_view_epoch.rs:16, 37, 43`](../../../native/crates/mobile/src/mobile/os/shared/domains/screen_view_epoch.rs#L16-L43); Aufrufer [`screen_view_rtt_task_tests.rs:56-91`](../../../native/crates/mobile/src/mobile/os/shared/domains/screen_view_rtt_task_tests.rs#L56-L91) | Lauf A, Linux: acht Fehler `error[E0624]: method 'begin_connection' / 'rtt_ms' / 'note_pong' is private`. `epoch` ist ein Kindmodul von `run`, deshalb ist `pub(super)` nur in `run` sichtbar. Der Test liegt aber nach `N-04` in `screen_view::rtt_tests`, einem Geschwister von `run`. Dadurch kompiliert das Testziel von `smart_explorer_mobile` nicht (Teil von `cargo test --workspace --exclude smart_explorer_android --exclude smart_explorer`). | Die drei Methoden auf `pub(in super::super)` heben, wie das bestehende `send_fallback`/`send` in derselben Datei (`:77`, `:88`). In Lauf B geprüft. |

Kein weiterer Kompilierfehler: In Lauf B endeten `cargo check --workspace --all-targets --keep-going` (Linux: `LINUX EXIT 0`, Windows-gnu: `WIN EXIT 0`) und `cargo check -p smart_explorer --all-targets` (`EXIT 0`) fehlerfrei.

---

## 3. Abgleich der Meilensteine M1 bis M6 (einschließlich `R3-2`)

### M1 — `ProcessTimer` im `screen-host-worker`: **planmäßig umgesetzt**
- [`timer_resolution.rs`](../../../native/crates/engine/src/screen/os/windows/timer_resolution.rs):
  - `pub struct ProcessTimer { _period: Option<TimerPeriod> }`.
  - `acquire()` ruft `TimerPeriod::begin()` und `honour_timer_resolution()` auf.
  - Beim Drop gibt `TimerPeriod::drop` die Periode mit `timeEndPeriod` paarweise frei.
- [`timer_resolution_other.rs`](../../../native/crates/engine/src/screen/os/shared/timer_resolution_other.rs): leerer Gegenpart.
- [`host_worker_run.rs:201`](../../../native/crates/engine/src/screen/os/shared/host_worker_run.rs#L201): `let _process_timer = ...` direkt nach dem Abzweig `queries::requested()`, gehalten bis zum Ende von `run()`.
- `screen_launch.rs` und `os/mod.rs:312-318` sind unverändert.
- Bei `std::process::exit` (Update-Stopp) entfällt der Drop. Windows gibt die Timerauflösung beim Prozessende selbst frei, deshalb ist das unschädlich.
- Test `win_fps_fix_task_process_timer_acquires_and_nests_cleanly`: deterministisch (`period_ms >= 1`, Schachtelung), ohne Wanduhrschwelle (F-09).

### M2 — Phasenjagd-freie Taktung, `exact_frame`, `timeout_ms`, Zähler: **planmäßig umgesetzt, bis auf B-01**

**Modultrennung:** [`capture_thread_slot.rs`](../../../native/crates/engine/src/screen/os/windows/capture_thread_slot.rs) (227 Zeilen) enthält:
- `Meta`, `Slot` (neu: `open_poll`, `taken_at`), `Shared`, `lock`, `wait`, `idle`, `release`, `publish`;
- die Atomzähler `CaptureCounters` (`acquires`, `frames`, `empty_polls`, `active`).

Die Zähler werden in `start()` zurückgesetzt und aktiviert (`reset_counters`). Deaktiviert werden sie, wenn der Faden nicht startet, und in `Drop` nach `join`.

**Priorität und Weckung:**
- `raise_priority()` steht am Anfang von `run()` (`capture_thread.rs:80`).
- `capture_picture`:
  - trägt `poll_at` in `cadence` ein;
  - bei `fresh.take()`: `open_poll = false`, `taken_at = Some(poll_at)`;
  - ohne frisches Bild: `open_poll = true` und `notify_all`, wenn nicht gelesen wird;
  - bei `Unchanged`: `note_empty_poll`.
- `exact_frame` setzt beim Eintritt `open_poll = true` und ruft `notify_all`. Das `renew` nach `MAX_BLOCK` ist unverändert.
- Vor `capture_waiting_picture` folgen `note_acquire()` und `open_poll = false`. `publish` zählt `frames`.

**`N-01`:** `taken_at` geht vor jedem `step` in `schedule.served(taken_at)` ein ([`capture_thread.rs:97-99`](../../../native/crates/engine/src/screen/os/windows/capture_thread.rs#L97-L99)). [`Schedule::step`](../../../native/crates/engine/src/screen/os/windows/dxgi_wait.rs#L119-L178) liefert bei `open_poll` sofort `Acquire { wait: interval.min(MAX_BLOCK), due: Some(last) }`. **`served < last` gibt es nicht.** Gegenprüfung des Ablaufs:
1. Eine bediente Abfrage meldet `served = cadence.last`.
2. Der nächste Fälligkeitszeitpunkt `last + interval` liegt immer danach.
3. Eine Abfrage bei `due + ε` findet `fresh` vor und löst keinen zweiten Abruf aus.
4. Ein Abruf im Zweig `open_poll` endet mit `served(last)`. Der nächste `step` ohne offene Abfrage zielt auf `last + interval`.

**Vorlauf und Rundung:**
- `wake_slop` im Vorlauf: `lead = max_cost + max_wake_slop`, begrenzt auf `MAX_INTERVAL`; in `step` zusätzlich auf `interval`.
- `idle` misst die Überschreitung nur bei abgelaufener Wartezeit, nicht beim vorzeitigen Wecken.
- `timeout_ms` per `div_ceil(1_000_000)`, `0 → 0`.
- `served(due)` folgt auch nach einem `Unchanged`, wenn die Wartezeit mindestens 1 ms betrug.

**Tests:**
- Bestandstest `bildkette_task_win_capture_schedule_reads_before_due` ist auf `step(…, false)` angepasst.
- Neue Datei [`bildkette_capture_phase_task_tests.rs`](../../../native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs):
  - (a) Simulation über 120 Zyklen mit Weckraster 15,625 ms, 1 ms + 0–1 ms Weckverspätung und ±1 ms Abfrage-Jitter. Erwartet ist genau ein Abruf je Zyklus. Die Abbruchschranke `guard <= cycles × 8` erkennt eine Dauer-Schlafjagd.
  - (b) Grenzwerte von `timeout_ms` wie im Plan.
  - (c) `exact_frame` über beobachtbaren Zustand (`reopened == 0`, CPU-Bild `42`, `acquires` gestiegen).

### M3 — Teilstufenmessung: **planmäßig umgesetzt**
- [`mf_encode_trace.rs`](../../../native/crates/engine/src/screen/os/windows/mf_encode_trace.rs) (188 Zeilen):
  - ausgelagertes `await_input`;
  - Ringpuffer mit 64 Proben ohne Heap-Allokation im Bildpfad (die Formatierung der Protokollzeile allokiert nur im gedrosselten Ausgabefall);
  - Nearest-Rank-`p50`/`p95`;
  - Ausgabe alle 120 Bilder, höchstens alle 5 s.
- [`mf_encoder.rs`](../../../native/crates/engine/src/screen/os/windows/mf_encoder.rs) misst `need_input_us`, `sample_submit_us`, `have_output_us` (Summe aller `next_event`-Wartezeiten nach der Eingabe) und `process_output_us`.
- `EVENT_DEADLINE = 2 s` und `EVENT_POLL` sind unverändert; `amf_encode.rs` ist nicht berührt. Der Test prüft `EVENT_DEADLINE == 2 s`.
- `deliver` ist nach [`host_worker_encoding.rs`](../../../native/crates/engine/src/screen/os/shared/host_worker_encoding.rs) verschoben, bytegleich.
- `prepare_owned_us` wird ab `encode_us >= 8 000` höchstens alle 5 s protokolliert (`log_slow_encode`).
- Die Rechenwerte des Tests stimmen (Nachrechnung: Fenster 57–120, Rang 32 → 880, Rang 61 → 1170).

### M4 — `TCP_NODELAY` und gebündeltes `write_relay`: **planmäßig umgesetzt, bis auf B-02**
- `set_nodelay(true)` direkt nach `accept()` ([`ipc_listener.rs:136`](../../../native/crates/engine/src/daemon/os/shared/ipc_listener.rs#L136)) und nach `connect_timeout` ([`ipc_proof.rs:168`](../../../native/crates/engine/src/daemon/os/shared/ipc_proof.rs#L168)).
- [`write_relay`](../../../native/crates/engine/src/daemon/os/shared/ipc_protocol_screen_relay.rs#L126-L146):
  - bis 4096 B Kopf und Nutzlast in einem Stapelpuffer (4101 B) mit einem `write_all`;
  - darüber `write_all(&head[5])` plus `write_all(payload)`;
  - danach `flush`.
- Die Bytes auf dem Draht sind gleich; das bestätigt der Spy-Test mit Rücklesung über `read_relay_budgeted` (0, 1, 128, 4096 / 4097, 16 384 B).

### M5 — `ViewWidget::flush`: **planmäßig umgesetzt**
- `flush(&mut self, session)` leert alle fertigen Batches.
- `release_input` und der reguläre Eingabepfad rufen `flush(session)` auf.
- `request_repaint` bei Rückstand entfällt folgerichtig, weil nach `flush` kein Rückstand bleibt.
- `ViewerSession::send` ist ein unbegrenzter Kanal (`outbox.send`), es geht also keine Eingabe verloren.
- `screen_d3d11_window.rs` ist unverändert. 493 Zeilen (Ziel: unter 496).

### M6 — `fps_limit`, Umlaufzeit, 1-Hz-Aufnahmezähler, `R3-2`: **planmäßig umgesetzt, bis auf B-03**

**`fps_limit`** ([`chain_meter.rs:108-122`](../../../native/crates/engine/src/screen/core/chain_meter.rs#L108-L122)):
- Rangfolge `source`/`link` → `encode_time` → `viewer`, nur mit bestehenden Feldern und Kennungen.
- Test mit den Werten aus Primärbeleg A: `source`, `link`, `encode_time`, `viewer`.
- Der Bestandstest bleibt gültig (Nachweis in Tor 1, R2-2 Ä-10).

**Umlaufzeit:**
- `pong_rtt_ms` in `core/metrics.rs` über `ClockSync::on_pong`, gerundet, `None` bei rückwärts laufender Uhr.
- Desktop: `HostFrame::Pong` setzt `info.rtt_ms`; `new_epoch` setzt es zurück.
- Android: `AtomicU32` mit `u32::MAX` als Kennwert, Rücksetzen in `begin_connection`, `note_pong`. Alle vier Aufrufer von `stats_fields(…, rtt_ms)` sind nachgeführt.
- Es gibt kein neues Relay-Tag (F-05 vermieden).

**Aufnahmezähler:**
- `ChainReport` hat drei neue optionale Felder mit `serde(default, skip_serializing_if)`.
- Neue Struktur `CaptureThreadTotals`.
- Worker-Pipe:
  - `CAPTURE_COUNTERS = 31` mit `tag_limit … => Some(24)` (`N-02`);
  - `send_capture_counters` über `write_message`;
  - `decode_capture_counters` mit Längenprüfung.
- `StreamWire`: `#[serde(default)] capture_counters`; der Daemon setzt `true` ([`host_worker_stream.rs:198`](../../../native/crates/engine/src/screen/os/shared/host_worker_stream.rs#L198)).
- Versand aus `capture_loop` neben `flush_cursor` höchstens einmal je Sekunde, unabhängig von gesendeten Bildern (`N-03`).

**`R3-2`, Nachweis vollständig:**
1. Der Daemon stempelt jeden Rahmen in [`host_worker_reader.rs:143-152`](../../../native/crates/engine/src/screen/os/shared/host_worker_reader.rs#L143-L152) beim Lesen mit `now_us()`. Die Warteschlange ist auf 8 Einträge begrenzt.
2. `ChainMeter::on_capture_counters` rechnet `Δ × 1 000 000 / Δt_µs` mit `saturating_sub` in `u128`, begrenzt auf `u32`. Bei `Δt = 0` bleibt die alte Rate erhalten.
3. `report_at` zeigt die Raten bis einschließlich 2,5 s nach dem letzten Stand, danach `None`.
4. `Pipeline::second` ([`host_mode.rs:340-346`](../../../native/crates/engine/src/screen/core/host_mode.rs#L340-L346)) leert `drain_chain` auch in Sekunden ohne Bild. Die Sperrreihenfolge ist wie in `host_capture.rs:106` Messwerk → `StreamClient` → Zählerwarteschlange, deshalb gibt es kein Verklemmungsrisiko.
5. Der Test prüft 1,013 s (76/s), eine 2-s-Lücke (weiter angezeigt, danach 76/s statt doppelter Rate), die Grenze 2 500 000 µs (angezeigt) gegen 2 500 001 µs (`None`) sowie das Zurücksetzen auf 0 (`Some(0)`, danach wieder 76/s).
6. Das Testbild löscht die drei Felder in `publish`.

**Oberflächen:** siehe Abschnitt 5.3.

---

## 4. Abweichungen vom Action Plan und ihre Bewertung

Jede Abweichung ist geprüft. Keine betrifft Architektur, Draht- oder Pipe-Format oder bestehendes Verhalten. Keine braucht deshalb eine weitere Vier-Augen-Runde.

| Nr. | Abweichung | Zerstörungsfreiheit | Wirksamkeit |
|---|---|---|---|
| A-01 | M3: [`mf_encoder_restart.rs`](../../../native/crates/engine/src/screen/os/windows/mf_encoder_restart.rs) ruft `self.trace.reset()` beim Neustart des Kodierers. Die Datei steht nicht in der M3-Dateiliste, nur in Plan §8. | Eine Zeile, nur Diagnosezustand. | Verhindert, dass Proben vor dem Neustart in die Perzentile danach eingehen. Sinnvoll. |
| A-02 | M3: Die gedrosselte Ausgabe von `prepare_owned_us` liegt als `log_slow_encode` in `host_worker_encoding.rs`, nicht in `host_worker_encode.rs`. Ausgegeben werden zusätzlich `convert_us` und `encode_us`. | Nur Ort und Umfang der Protokollzeile. Höchstens eine Zeile alle 5 s. | Hält `host_worker_encode.rs` bei 479 Zeilen (Plan: unter 480). Die zusätzlichen Werte dienen der Klärung von F-06. |
| A-03 | M4: Der Socket-Test liegt in `ipc_listener_tests.rs` (nur in Plan §8 genannt, nicht in der M4-Dateiliste). | Nur Test. | Wie geplant (`nodelay` auf beiden Seiten), nach B-02. |
| A-04 | M2: In `capture_picture` wird `notify_all` nur beim Übergang `open_poll: false → true` gerufen, nicht bei jeder leeren Abfrage. | Der Wartende wurde beim ersten Setzen schon geweckt. Weitere Aufrufe wären wirkungslos. | Gleiche Wirkung, weniger Aufrufe. |
| A-05 | M2: `exact_frame` setzt `open_poll` bei jedem Aufwachen erneut auf `true` und am Ende auf `false` (bei Fehler, Bild, Pause und Fristende). | Kein offener Zustand bleibt zurück. Siehe Beobachtung O-03. | Hält die Abholung während des gesamten Wartens auf das exakte Bild offen, wie Ä-07 verlangt. |
| A-06 | M2: `command(reset)` (`reopen`, Deaktivieren) löscht zusätzlich `open_poll` und `taken_at`. | Verhindert eine Abholung für eine alte Sitzung. | Folgerichtig. |
| A-07 | M2: Zusätzlich deaktiviert `deactivate_counters()` die Zähler, wenn der Aufnahmefaden nicht startet, und in `Drop` nach `join`. | Liefert `None` statt eingefrorener Werte. | Erfüllt `N-03` (niemals Alt-Wert). |
| A-08 | M6: `on_capture_counters` behält bei `Δt = 0` die letzte Rate und stempelt sie neu. Die Ereigniswarteschlange im Daemon ist auf 8 Stände begrenzt. | Schutz gegen Division durch null und unbegrenztes Wachstum. | Kein Einfluss auf die Rate (Stände gehen höchstens einmal je Sekunde ein, `drain` mindestens einmal je Sekunde). |
| A-09 | M6: In [`bildkette_chain_task_tests.rs`](../../../native/crates/engine/src/screen/os/shared/bildkette_chain_task_tests.rs) wurden zwei mehrzeilige Doc-Kommentare zu je einer Zeile gekürzt, damit die Datei mit dem neuen Feld `capture_counters: false` bei 498 Zeilen bleibt. | Nur Kommentar. Die Beschreibung des Rig-Parameters `control` entfiel; der Inhalt bleibt aus dem Code lesbar. | Erfüllt die Dateigrößengrenze. |
| A-10 | Abweichung zwischen Planbudget (Tabelle 4.3) und Ist bei den Zeilenzahlen: `capture_thread.rs` 402 (Plan ~340), `mf_encoder.rs` 496 (Plan ~470), Phasentest 337 (Plan ~170). | Alle unter 500 Zeilen und unter 50 KiB. | `mf_encoder.rs` hat noch 3 Zeilen Reserve. Jede weitere Änderung dort braucht vorher eine Auslagerung (`AGENTS.md`). |
| A-11 | Plan §8 meldet „Vollständig umgesetzt … bereit für Tor 2“, obwohl der Stand unter Windows nicht kompiliert (B-01) und zwei Testziele nicht kompilieren (B-02, B-03). | Betrifft nur die Aussage im Plan. | Nach Behebung von B-01 bis B-03 trifft die Aussage zu. Die Plan-Statuszeile ist beim Commit nachzuführen. |

---

## 5. Hochkritische Querschnittsprüfung

### 5.1 Kompilierbarkeit auf allen Zielplattformen und Testaufrufen

| Aufruf (`AGENTS.md`) | Stand im Arbeitsbaum | Stand nach B-01 bis B-03 |
|---|---|---|
| Windows (`x86_64-pc-windows-gnu`), `--workspace --all-targets` | **Fehler** in `smart_explorer_engine` (lib): B-01; Testziel: B-02. Nachfolgende Crates wurden wegen des Abbruchs nicht geprüft. | fehlerfrei (Lauf B) |
| Linux, `--workspace --all-targets` (entspricht `cargo test --workspace --exclude smart_explorer_android --exclude smart_explorer` plus den beiden Programm-Crates) | **Fehler**: `smart_explorer_engine` (lib test) B-02, `smart_explorer_mobile` (lib test) B-03 | fehlerfrei (Lauf B) |
| `cargo check -p smart_explorer --all-targets` (Programme ohne `test-support`) | nicht separat geprüft | fehlerfrei (Lauf B) |
| Android-Ziel | nicht prüfbar (kein Ziel, kein NDK) | Die geänderten Android-Pfade sind plattformneutral und kompilieren auf dem Host. `os/android/chain_info.rs` ist trivial (liefert `None`). Restrisiko: gering; die Suite prüft es auf ihrem Android-Runner (`--part android`). |

**`test-support`-Grenze:** Die Änderung führt keine Testhelfer ein, die eine höhere Crate nutzt.
- Neue Testmodule hängen an `#[cfg(test)]`.
- `ProcessTimer::period_ms` ist `#[cfg(test)]`.
- `report_at` und `on_capture_counters` sind öffentliche Produktfunktionen und brauchen kein Feature.

**Warnungen:** Genau eine neue Warnung stammt aus der Änderung: `screen_input_map.rs:136: method 'has_backlog' is never used` (Folge von M5). Die Suite verweigert Warnungen nicht (kein `-D warnings`, kein `clippy` in `crates-task.yml`). Die Warnungen in `worker_wire.rs:29/36` und `screen_view_widget.rs:39` bestanden schon auf `4364530c`. → Beobachtung O-01.

**Formatierung:** `rustfmt --check` meldet Abweichungen in `capture_thread.rs:275`, `host_mode.rs:339`, `mf_encoder.rs:54` (Reihenfolge der `mod`-Zeilen), `screen_view.rs:484` und `bildkette_win_fps_stats_task_tests.rs:124/169`. Die CI prüft die Formatierung nicht. → Beobachtung O-02 (kosmetisch). `host_mode.rs` würde durch die Formatierung um 4 Zeilen auf 416 wachsen, weiter unter 500.

### 5.2 Nebenläufigkeit und Lebensdauern

- **Aufnahmefaden:**
  - Alle Zustandswechsel an `open_poll`/`taken_at` laufen unter `shared.slot`.
  - Der Abruf selbst läuft ohne diese Sperre (unter `shared.grabber`), wie bisher.
  - Das in Tor 1 (R3-3) beschriebene schmale Fenster zwischen Abrufbeginn und `reading = true` besteht weiter und erzeugt höchstens einen zusätzlichen Abruf. Die Grenze von zwei Bildern bleibt (`release()` unverändert).
- **Kein Leerlauf-Spin:**
  - `open_poll` wird vor jedem Abruf gelöscht und nur von Verbraucherabfragen (höchstens im Sitzungstakt) oder von `exact_frame` gesetzt.
  - `AcquireNextFrame` wartet ereignisgesteuert, und `timeout_ms` liefert für positive Wartezeiten mindestens 1.
  - Ausnahme siehe O-03.
- **Zähler:** prozessglobal, `Relaxed` für Zählwerte, `Release`/`Acquire` für `active`. Die Annahme „ein `ThreadedGrabber` je Worker“ (`N-09`) ist in der Produktion belegt:
  - `host_worker_prepare.rs` lehnt ein zweites `Prepare` ab („worker source was already prepared“);
  - `planned.take()` erlaubt genau ein `Activate`;
  - `thread::start` wird nur aus `WindowsSource::activated` gerufen.
  Folge für Tests: siehe O-04.
- **Worker-Ausgabe:** `flush_capture_counters` schreibt unter `shared.output` wie `flush_cursor` und `deliver`. Jeder Rahmen wird vollständig unter der Sperre geschrieben, deshalb vermischen sich keine Rahmen.
- **Daemon:** Der Leser-Faden schreibt in die `Counters`-Warteschlange. `drain_stream_chain` entnimmt nach Freigabe der `StreamClient`-Sperre. Die Sperrreihenfolge ist durchgehend Messwerk → Client → Warteschlange, ohne Umkehrung.
- **Lebensdauern:**
  - `ProcessTimer` lebt so lange wie `run()`.
  - `TimerPeriod` wird paarweise freigegeben.
  - Der Stapelpuffer in `write_relay` ist 4101 B groß (unkritisch für Fadenstapel).
  - Die Borrow-Konflikte sind ausschließlich B-01.

### 5.3 Oberflächen-Gleichstand nach `docs/oberflaechen/bildschirm.md`

| Oberfläche | Umsetzung | `bildschirm.md` |
|---|---|---|
| Desktop-Betrachter und Fernfenster (`view_lines`) | Zeile `Aufnahme-Takt: Kompositor … B/s, Abholungen …/s, leere Abfragen …/s` bzw. `Aufnahme-Takt: nicht gemeldet` direkt unter `Aufnahme …`; `Umlaufzeit N ms` aus `PONG`; `fps_limit` in neuer Rangfolge | Abschnitt 4 nachgeführt (Feldtabelle, Zeilenliste, Rangfolge `fps_limit`); die Zeile „Desktop / Umlaufzeit zeigt –“ der Lückenliste ist zu Recht entfernt |
| CLI `se screen sessions` / `bench` (Text und JSON), MCP über `se` | Text: drei Felder hinten an `chain_text` (Präfixprüfungen bleiben gültig); JSON automatisch über `ChainReport` | nachgeführt |
| Android-Kernereignis `stats` | `rttMs` gefüllt, `chain.captureCompositorFps` / `captureAcquiresFps` / `captureEmptyPollsFps` / `fpsLimit` | ehrlich nachgeführt (`N-07`): Die Kotlin-App hat weiterhin keine Statistik-Ansicht |
| Tab 9 „Geräte & Freigaben“ | Bedienung unverändert; `TCP_NODELAY` wirkt über `accept_loop` und `connect_with_token` | keine Änderung nötig |

Gleichstand ist gegeben. Die bestehende Android-Anzeigelücke ist dokumentiert und wird weder größer noch kleiner.

### 5.4 Rückwärtskompatibilität

- **Netz (`HostStats`/`ChainReport`):** Die neuen Felder sind optional und werden bei `None` weggelassen. `ChainReport` hat kein `deny_unknown_fields`. Ältere Betrachter ignorieren die Felder; ältere Gastgeber liefern `None` → „nicht gemeldet“.
- **Daemon-IPC:** keine Bytes geändert, kein neues Relay-Tag.
- **Worker-Pipe:**
  - Neuer Daemon mit altem Worker: Der alte Worker ignoriert `capture_counters` (kein `deny_unknown_fields`) und sendet nie Tag 31 → `None`.
  - Alter Daemon mit neuem Worker: `capture_counters` fehlt → `serde(default) = false` → der Worker sendet nichts, der alte Daemon sieht also kein unbekanntes Tag.
  - Beide Richtungen sind im Test belegt (`legacy` ohne Feld → `false`).
- **`fps_limit`:** gleiche Kennungen und Übersetzungen, nur Anzeige (keine Steuerentscheidung, Tor 1 R2-2).

### 5.5 Schichtgrenzen (`core/`, `os/shared/`)

- **`core/`** (`chain_meter.rs`, `frame_timing.rs`, `metrics.rs`, `host_mode.rs`, `worker_wire.rs`, `worker_request_wire.rs`, neuer Test): keine Plattformimporte, kein `#[cfg(windows)]`/`target_os`. `host_mode.rs` erreicht den Worker nur über die Schnittstelle `HostStage::drain_chain`.
- **`os/shared/`** (`host_worker_*`, `timer_resolution_other.rs`, `bildkette_chain_task_tests.rs`): kein FFI, keine OS-Crates. Der Zugriff auf die Zähler läuft über `crate::screen::os::capture_counters()`, ausgewählt über das bestehende `cfg_attr`-Paar in `os/mod.rs:468-472`.
- **Windows-spezifisch** bleibt in `os/windows/`. Die Crate-Schichten sind nicht berührt.

### 5.6 Dateigrößen (`< 500 Zeilen`, `< 50 KiB`)

Alle 47 berührten bzw. neuen `.rs`-Dateien liegen darunter (`wc -l -c`). Die größten:

| Datei | Zeilen | Bytes |
|---|---|---|
| `bildkette_chain_task_tests.rs` | 498 | 16 303 |
| `mf_encoder.rs` | 496 | 20 007 |
| `screen_view_run.rs` | 493 | 19 241 |
| `screen_view_widget.rs` | 493 | 19 026 |
| `screen_view.rs` | 491 | 19 046 |
| `os/mod.rs` | 482 | 16 527 |
| `host_worker_encode.rs` | 479 | 18 891 |

Die größte Bytezahl beträgt 20 007 B. Mit den Korrekturen B-01 bis B-03 wachsen `capture_thread.rs` um 1 Zeile (403) und die anderen beiden Dateien um 0 Zeilen.

### 5.7 Testregister

- `python3 native/test-register.py` meldet: „test register: 7140 tests, every one in the code and every one registered“, Rückgabewert 0.
- Elf neue Tests sind mit `behalten⇥K5⇥Windows-Bildrate-Fix 2026-12-04 (<Meilenstein>) …⇥crates-task` eingetragen.
- Die geänderten Tests sind nachgeführt: `bildkette_task_stats_limits_name_the_holding_station`, `bildkette_task_win_capture_schedule_reads_before_due`, `bildkette_task_stats_viewer_lines_name_every_station`, `screen_task_android_view_bridge_shapes` und `delivery_task_cli_chain_text_names_transport_and_measured_rate`.
- Der verschobene Test `wahlgilt_named_codec_offers_no_tiles_to_the_host` hat jetzt die neue Datei als `Datei`.
- Die Kategorien der Bestandstests (`K4`, `K1`) sind erhalten.

---

## 6. Beobachtungen ohne Release-Blockade

Diese Punkte können im selben Kandidaten mit behoben werden. Für die Freigabe sind sie nicht erforderlich.

| ID | Prio | Beobachtung | Empfehlung |
|---|---|---|---|
| O-01 | P3 | `ScreenInputMap::has_backlog` (`screen_input_map.rs:136`) ist seit M5 unbenutzt. Das erzeugt eine neue `dead_code`-Warnung. | Methode entfernen oder `#[cfg(test)]`, falls ein Test sie braucht (zurzeit keiner). |
| O-02 | P3 | `rustfmt`-Abweichungen in sechs Stellen (Abschnitt 5.1). | Beim Commit `rustfmt` auf genau diese Dateien anwenden (kein CI-Gate). |
| O-03 | P2 | Während `exact_frame` (höchstens `MAX_BLOCK + FIRST_FRAME_WAIT`, selten: nur bei einem Schlüsselbild aus einem GPU-Bild nach W1) erneuert `exact_frame` `open_poll` nach jeder Veröffentlichung, auch nach `Unchanged`. Bei schneller Zeigerbewegung kehrt `AcquireNextFrame` vorzeitig mit „nur Zeiger“ zurück. Daraus entsteht für diese Zeitspanne eine erhöhte Abrufrate (bis zur Zeiger-Update-Rate). Funktional korrekt, nur kurzzeitig mehr CPU. | Keine Änderung nötig. Bei Bedarf `open_poll` in `exact_frame` nur nach einer Bildveröffentlichung erneuern. |
| O-04 | P2 | Test (c) prüft am Ende die prozessglobalen Zähler (`capture_counters().expect(…)`, `acquires >= 3`). In der Remote-Suite laufen Crate-Tests mit `--test-threads=1` (`test-crates-task.py:468`), dort ist das deterministisch. Bei einem lokalen `cargo test` mit parallelen Testfäden können andere Tests mit `thread::start` (`bildkette_capture_thread_task_tests.rs`, `bildkette_input_task_tests.rs`) die Zähler zurücksetzen oder per `Drop` deaktivieren → möglicher Fehlschlag. | Die Zählerprüfung in Test (c) über einen gemeinsamen Test-Mutex der `thread::start`-Tests absichern oder auf `if let Some(totals)` abschwächen. |
| O-05 | P3 | Test (c) unterscheidet alt und neu nur schwach: Auch ohne `open_poll` hätte der Faden bei einem Takt von etwa 80 ms vor `MAX_BLOCK` (100 ms) abgerufen. Den Kern von U1 und N-01 belegt Test (a) deterministisch. | Optional: Takt über 100 ms einstellen, damit nur der `open_poll`-Weckpfad vor `renew` greift. |
| O-06 | P3 | Nach einer längeren Pause der Aufnahmestufe (`> 2,5 s`, z. B. `quiet`) bildet der erste Stand danach die Rate über die ganze Pause. Er zeigt für eine Sekunde einen zu niedrigen Wert; danach stimmt die Rate. `R3-2` schreibt dazu nichts vor. | Optional: in `on_capture_counters` `counters_prev` verwerfen, wenn `Δt > CAPTURE_COUNTERS_STALE_US`. |
| O-07 | P3 | Desktop und Android behalten die letzte Umlaufzeit, wenn `PONG` ausbleibt, bis zum nächsten Epochenwechsel. | Unkritisch (die Pings laufen dauerhaft im `PING_INTERVAL`). |

Kein weiterer neu gefundener Fehler im bestehenden Code. U7 (NVENC/LTR) bleibt planmäßig ohne Eingriff.

---

## 7. Erwartete Nachweissignatur nach dem Release (unverändert aus Plan 6.2, mit Toleranz aus R3-3)

| Zustand | Kompositor | Abholungen | gesendet | begrenzt durch |
|---|---|---|---|---|
| bewegter Inhalt | ≈ Ziel | ≈ Ziel, kleiner Überschuss zulässig; ein Verhältnis Abholungen/gesendet nahe 2 wäre ein Befund | ≈ Ziel (zunächst ~76 B/s) | `Kodierzeit` oder `Wunsch des Betrachters` |
| ruhiger Bildschirm | ≈ 0 | ≈ Takt | ≈ 0 | `Quelle` |

Zusätzlich erwartet:
- `Latenz p95` unter 50 ms;
- `Umlaufzeit` als Millisekundenwert;
- Zeilen `screen encoder … stages` im Host-Protokoll (M3), mit denen sich die offene Ursache der 12,9 ms Kodierzeit (U2/F-06) klären lässt.

Ein fehlender Live-Lauf ist im Release-Bericht als ungeprüft auszuweisen.

## 8. Reihenfolge bis zum Release

1. B-01, B-02 und B-03 wie in Abschnitt 2 vorgegeben beheben. Optional O-01, O-02 und O-04 im selben Kandidaten.
2. Plan-Statuszeile (`plan.md` Kopf und §8) auf „Tor 2 abgenommen nach Behebung B-01 bis B-03“ nachführen.
3. `python3 native/test-register.py` ausführen (ändert sich durch die Korrekturen nicht).
4. Meilenstein-Commits erstellen und pushen.
5. Genau ein Lauf von `.github/workflows/crates-task.yml`; Befunde im selben Kandidaten beheben.
6. Genau ein Dispatch von `.github/workflows/release.yml` mit der vollständigen `main`-SHA.
