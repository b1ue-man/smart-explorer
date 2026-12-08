# Project Sync – Zuordnung Abnahmefall → Test

Stand: 2026-12-08. Anlass: Tor-2-Befund R4-N-07 (`vier-augen-umsetzung-review-r4.md`); `AGENTS.md` „mandatory
workflow“ Schritt 7 verlangt, dass die eine Suite jeden geplanten Meilenstein seinem erwarteten Ergebnis zuordnet.

## Zweck und Grenzen

- Diese Datei ordnet jeden Abnahmefall der Meilensteine M1 bis M11 den Tests zu, die ihn prüfen, und nennt jeden
  Fall ohne Test. Sie sagt nichts über Ergebnisse: am 2026-12-08 ist keiner der genannten Tests gelaufen
  (`fortschritt.md`, „Offene Punkte aus der Integration“).
- M12 (Suite grün, Tor 2, Release) hat keine Testfälle und fehlt hier.

## Quellen der Fälle

- `plan.md` Abschnitt D, Meilensteintabelle, Spalte „Abnahmesignal (in die eine Suite)“, Zeilen 1311 bis 1321
  (M1 bis M11).
- Tor-1-Auflagen B7-01 bis B7-05 aus `vier-augen-plan-review-7.md` §7. §7 nennt je Auflage Anforderungen, keine
  Testfälle; jede dort genannte Anforderung steht als eigene Zeile: B7-02 bis B7-05 im Abschnitt „M4 –
  Tor-1-Auflagen“, B7-01 im Abschnitt M11.
- Teilungsregel: Ein Fall endet an jedem Semikolon der Planzeile und an jedem Komma, das eine Aussage mit eigenem
  Gegenstand abtrennt. Kommas, die Folgen derselben Bedingung aufzählen, bleiben in einem Fall. Jeder Fall steht
  gekürzt in der ersten Spalte; der volle Text steht in `plan.md`.

## Quellen der Tests

- `docs/tests/register.tsv` in der Arbeitskopie vom 2026-12-08 (Basis-Commit `19445c28`, Datei mit noch nicht
  committeten Zeilen): jede Zeile, deren Testname mit `project_sync_task_` beginnt (133 Zeilen: 129 Rust,
  4 Kotlin), und jede Zeile, deren Beschreibung Project Sync nennt oder die in `native/crates/engine/src/project/`
  liegt.
- Drei Registertests, deren Beschreibung Project Sync nicht nennt, die aber den Fall prüfen (beim Lesen der
  Testdatei festgestellt): `catalog_tests.rs::mcp_task_catalog_is_complete_and_within_host_limits`,
  `catalog_tests.rs::mcp_masks_task_catalog_registers_shell_replace_patch_and_masks` (M6) und
  `hook_managed_tests.rs::masks_lock_task_managed_claude_document_hook_and_deny_rules` (M7).
- Schreibweise `<Dateiname>::<Testfunktion>`; den vollen Pfad nennt `docs/tests/register.tsv`.
- **(M)** = Test ohne Präfix `project_sync_task_`: die Suite führt ihn nur über den Modulfilter aus (siehe unten),
  und der Schritt `listing` prüft sein Vorhandensein nicht.

## Wie die Suite Tests auswählt (`native/test-project-sync-task.py`)

- Job `gate` (Linux und Windows): Schritt `clippy` mit zwei Läufen (Crates des Workspace ohne
  `smart_explorer_android` und `smart_explorer` mit `--lib --tests`; Wurzelpaket `smart_explorer` mit `--lib --bins
  --tests`); ein Übersetzungsfehler scheitert, ein clippy-Befund scheitert nur auf einer seit `v0.5.220` geänderten
  Zeile. Nur unter Linux zusätzlich: `register` (`native/test-register.py`: jeder Rust- und Kotlin-Test hat genau
  eine Registerzeile), `size` (Größenregel aus `AGENTS.md` für jede seit `v0.5.220` geänderte Rust-Datei), `fmt`
  (rustfmt auf den geänderten Zeilen). `size` und `fmt` prüfen keinen Abnahmefall von M1 bis M11; die Größenregel
  gehört zur Abnahme von M12 (Tor 2 mit `wc -l`).
- Job `functional` (Linux und Windows): Bibliothekstests der Workspace-Crates im Entwicklungsprofil mit isoliertem
  App-Datenordner (`XDG_DATA_HOME`/`XDG_CONFIG_HOME` bzw. `APPDATA`/`LOCALAPPDATA` in einem temporären Ordner).
  Schritt `listing`: jede Funktion namens `project_sync_task_…` in den Quellen steht in der Testliste (außer sie ist
  auf die andere Plattform gesperrt). Schritt `unit`: jeder Test mit diesem Präfix besteht; danach läuft jeder Test
  der Module `project::`, `bisync::`, `syncjobs::`, `daemon::`, `share::`, `masks::`, `connect::`,
  `vfs::core::scheme`, `cli::`, `mobile::`, `app::`. Ein scheiternder Test dieser Module lässt die Suite nicht
  scheitern, wenn derselbe Test auf `v0.5.220` ebenfalls scheitert (`stage_baseline`); ein scheiternder Test, den
  `v0.5.220` nicht hat, lässt sie immer scheitern.
- Job `android` (Linux): `android/test-android-task.sh android-build` (NDK-Prüfung der Brücke mit der Domäne
  `project.*`, APKs mit der Kotlin-Seite „Projekte“, JVM-Unit-Tests); jede JVM-Testklasse mit `ProjectSync` im
  Dateinamen muss eine Ergebnisdatei haben und ohne Fehler gelaufen sein.

## Wertung in der Spalte „Anmerkung“

- „abgedeckt“: die genannten Tests prüfen jede Aussage des Falls.
- „teilweise: …“: die genannten Tests prüfen einen Teil; der Rest der Anmerkung nennt den ungeprüften Teil.
- „kein Test“ (in der Spalte „Test(s)“): keine Aussage des Falls wird von einem Test geprüft; die Anmerkung nennt,
  was fehlt, die Abweichung `A-xx` aus `fortschritt.md`, die den Fall beschreibt, und verwandte Tests, die ein
  anderes Verhalten prüfen.
- „Suite-Schritt“: der Fall wird nur durch einen Schritt der Suite geprüft, nicht durch einen Testfall.
- „Annahme: …“ kennzeichnet eine nicht belegte Gleichsetzung von Planfall und Testinhalt.

## Übersicht

| M | Fälle | abgedeckt | teilweise | Suite-Schritt | kein Test |
|---|---|---|---|---|---|
| M1 | 19 | 18 | 1 | 0 | 0 |
| M2 | 18 | 18 | 0 | 0 | 0 |
| M3 | 10 | 8 | 2 | 0 | 0 |
| M4 (Planzeile) | 83 | 39 | 22 | 0 | 22 |
| M4 (Tor-1-Auflagen B7-02 bis B7-05) | 19 | 10 | 3 | 0 | 6 |
| M5 | 9 | 8 | 0 | 1 | 0 |
| M6 | 7 | 6 | 1 | 0 | 0 |
| M7 | 19 | 18 | 1 | 0 | 0 |
| M8 | 2 | 2 | 0 | 0 | 0 |
| M9 | 2 | 1 | 0 | 1 | 0 |
| M10 | 3 | 2 | 0 | 1 | 0 |
| M11 (Planzeile) | 2 | 0 | 0 | 1 | 1 |
| M11 (Tor-1-Auflage B7-01) | 1 | 0 | 1 | 0 | 0 |

## M1 – Kernmodell

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| `native/src/bin/se.rs` nicht ausgeschlossen | `rules_tests.rs::project_rules_keep_sources_named_like_build_output_inside_src` (M); `keep_tests.rs::project_sync_task_keep_deepest_level_and_line_order_decide` | abgedeckt |
| `native/target` ausgeschlossen | `rules_tests.rs::project_rules_keep_sources_named_like_build_output_inside_src` (M); `keep_tests.rs::project_sync_task_keep_deepest_level_and_line_order_decide`; `snapshot_keep_tests.rs::project_sync_task_walk_enters_reincluded_folders_only` | abgedeckt |
| `!tools/node_modules` und `!node_modules/pkg` wirken | `rules_tests.rs::project_rules_take_dependencies_back_by_rule_and_enter_anchored_keeps` (M); `keep_tests.rs::project_sync_task_keep_reincludes_below_an_excluded_folder` | abgedeckt |
| Projektregel `src/gen/build/` schließt `src/gen/build` aus | `rules_tests.rs::project_rules_beat_built_in_rules_and_never_take_back_fixed_paths` (M); `keep_tests.rs::project_sync_task_keep_deepest_level_and_line_order_decide` | abgedeckt |
| `.claude/settings.json` bleibt auch mit `!.claude/settings.json` ausgeschlossen | `rules_tests.rs::project_rules_beat_built_in_rules_and_never_take_back_fixed_paths` (M); `keep_tests.rs::project_sync_task_keep_fixed_wins_over_every_include`; `snapshot_keep_tests.rs::project_sync_task_fixed_host_setting_is_never_transferred` | abgedeckt |
| Schreibentscheidung je Zustand inkl. Hinweisfall | `policy_tests.rs::project_write_decision_follows_the_work_state` (M); `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt (ohne Auftrag im Arbeitsordner erlaubt mit Hinweis „Kein Arbeitsauftrag“) |
| Hauptgerät `Active` + Paar `pending` → gesperrt | `policy_tests.rs::project_write_decision_follows_the_work_state` (M); `work_tests.rs::project_sync_task_hub_write_waits_for_its_pair_confirmation`; `start_tests.rs::project_sync_task_hub_start_reports_a_held_pair_as_pending` | abgedeckt |
| Mitglied `Active` ohne `host_quiet` → gesperrt | `policy_tests.rs::project_write_decision_follows_the_work_state` (M); `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt |
| Mitglied `Active` mit `host_quiet` → erlaubt | `policy_tests.rs::project_write_decision_follows_the_work_state` (M); `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt |
| `Submitting` → gesperrt | `policy_tests.rs::project_write_decision_follows_the_work_state` (M) | teilweise: außerhalb der Arbeitsordner prüft der Test `allowed == false`; im Arbeitsordner nur, dass der Hinweis „Abgabe läuft“ enthält, nicht `allowed == false` |
| `Submitted` → wie ohne Auftrag | `policy_tests.rs::project_write_decision_follows_the_work_state` (M); `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt (im Arbeitsordner mit Hinweis, außerhalb erlaubt) |
| `start` in `Submitted` abgelehnt | `policy_tests.rs::project_start_and_resolve_follow_the_work_state` (M); `start_tests.rs::project_sync_task_member_start_without_hub_answer_still_allows_work` | abgedeckt |
| `resolve` während `Active` abgelehnt | `policy_tests.rs::project_start_and_resolve_follow_the_work_state` (M); `resolve_tests.rs::project_sync_task_resolve_refuses_changed_loser_large_both_and_running_order` | abgedeckt |
| gleiche Dateien einmal, abweichende markiert | `merge.rs::project_merge_shows_equal_files_once_and_marks_differences` (M); `merge.rs::project_merge_counts_a_file_against_a_folder_as_different` (M); `backend_tests.rs::project_sync_task_view_lists_the_union_of_three_folders` | abgedeckt |
| Ortsparser | `locator.rs::project_locator_parses_view_and_device_forms` (M) | abgedeckt |
| signierte Bytefolge enthält Kennung, Dateiart und Empfänger, unabhängig von der Feldreihenfolge | `signed.rs::project_signed_bytes_bind_domain_kind_and_recipient_independent_of_field_order` (M) | abgedeckt |
| Arbeitsordner `.` und `src` abgelehnt | `policy_tests.rs::project_work_folders_are_relative_unique_and_not_nested` (M); `members_tests.rs::project_sync_task_create_publishes_signed_project_file` | abgedeckt |
| `src` und `docs` angenommen | `policy_tests.rs::project_work_folders_are_relative_unique_and_not_nested` (M) | abgedeckt |
| `src` und `SRC/x` unter Windows-Regel abgelehnt | `policy_tests.rs::project_work_folders_are_relative_unique_and_not_nested` (M) | abgedeckt (unter Linux-Regel angenommen) |

## M2 – Speicher und Cache

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| Rundlauf aller Dateien | `shared_files_tests.rs::project_signed_files_round_trip_at_their_places` (M); `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M); `store_tests.rs::project_store_keeps_records_and_work_files_and_finds_folders` (M); `answers_tests.rs::project_hub_publishes_project_and_heartbeat_for_everyone` (M) | abgedeckt (`project.json`, `member.json`, `heartbeat.json`, Antwortdatei, Zustandsdatei, Geräteteil, Arbeitszustand) |
| gefälschte Signatur verworfen | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M) | abgedeckt |
| wiederholte Folgenummer verworfen | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M) | abgedeckt. Annahme: „wiederholt“ heißt eine zurückgelegte ältere Datei (Folgenummer kleiner als die verarbeitete); der Test legt eine Datei mit Folgenummer 4 nach 6 zurück |
| Datei einer Art am Ort einer anderen Art verworfen | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M); `signed.rs::project_signed_file_checks_kind_project_sender_and_recipient` (M) | abgedeckt |
| Folgenummer nach Verlust des Geräteteils größer als die letzte | `store_tests.rs::project_sequence_numbers_grow_after_the_device_part_is_lost` (M) | abgedeckt |
| Cache-Wiederverwendung/Ablauf | `cache.rs::project_cache_reuses_fresh_entries_and_drops_expired_ones` (M) | abgedeckt |
| zwei parallele Leser derselben Datei | `cache.rs::project_cache_serves_two_parallel_readers_of_one_file` (M) | abgedeckt |
| neuer Abruf bei geöffneter alter Datendatei gelingt, die alte bleibt lesbar | `cache.rs::project_cache_reuses_fresh_entries_and_drops_expired_ones` (M) | abgedeckt |
| `SRC\main.rs` unter Windows-Regel im Arbeitsordner `src` | `store_tests.rs::project_paths_compare_without_letter_case_under_the_windows_rule` (M) | abgedeckt |
| Verknüpfung im Arbeitsordner, die hinaus zeigt → Schreiben über sie abgelehnt | `store_tests.rs::project_write_through_a_link_out_of_the_work_folder_is_refused` (M) | abgedeckt |
| zwei Schreiber der Antwortdatei → keiner verliert seinen Teil | `answers_tests.rs::project_two_writers_of_the_reply_file_keep_both_parts` (M) | abgedeckt |
| dieselbe Datei mit gleicher Folgenummer erneut gelesen → unverändert, keine Meldung | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M); `member_state_tests.rs::project_smaller_sequence_number_under_the_lock_keeps_the_last_state` (M) | abgedeckt |
| zwei Anfragen vor dem Lesen → beide in `requests`, jede `id` genau einmal ausgeführt | `member_state_tests.rs::project_requests_stay_until_acknowledged_and_run_once` (M) | abgedeckt |
| `join` schreibt nach `member.json` eine frische Zustandsdatei mit größerer Folgenummer, ersetzt `left: true` | `member_state_tests.rs::project_join_replaces_a_left_state_and_add_member_adopts_its_number` (M); `members_tests.rs::project_sync_task_join_writes_member_file_and_fresh_state` | abgedeckt |
| kleinere Folgenummer → verworfen und gemeldet | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M); `member_state_tests.rs::project_smaller_sequence_number_under_the_lock_keeps_the_last_state` (M) | abgedeckt (Ablehnung mit Grund „kleiner“) |
| `member_state::read_fresh` unterscheidet `Valid`, `Missing { ever_valid }`, `Unreadable` (Zeitgrenze über blockierendes Test-Backend) | `member_state_tests.rs::project_member_state_read_tells_valid_missing_and_unreadable_apart` (M) | abgedeckt |
| fehlende oder ungültige Zustandsdatei von X → letzter gültiger Zustand gilt weiter | `member_state_tests.rs::project_member_state_read_tells_valid_missing_and_unreadable_apart` (M) | abgedeckt |
| `add_member` setzt die Folgenummer aus `member.json` | `member_state_tests.rs::project_join_replaces_a_left_state_and_add_member_adopts_its_number` (M) | abgedeckt |

## M3 – Ort `project://` und Projektsicht

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| drei lokale Ordner als Geräte-Ersatz zeigen die Vereinigung | `backend_tests.rs::project_sync_task_view_lists_the_union_of_three_folders` | abgedeckt |
| Mitglied ohne Kontakt zu Y zeigt Y als „nicht verbunden“ | `view_tests.rs::project_sync_task_view_shows_a_member_without_contact_as_unconnected`; `connection_tests.rs::project_sync_task_status_names_unconnected_devices` | abgedeckt (Sicht: unter `unreachable`; `status`: „nicht verbunden: <Grund>“) |
| Lesen einer nur entfernten Datei über den Cache | `backend_tests.rs::project_sync_task_view_reads_a_remote_only_file_through_the_cache` | abgedeckt |
| `@gerät`-Lesen | `backend_tests.rs::project_sync_task_view_reads_one_devices_version` | abgedeckt |
| Schreiben landet im eigenen Ordner | `backend_tests.rs::project_sync_task_view_writes_only_in_the_own_folder` | abgedeckt |
| `validate_sync_endpoints` lehnt `project://` ab | `location_project.rs::project_sync_task_sync_endpoints_refuse_project_views` | abgedeckt |
| `se ls <lokaler Projektpfad> --json` enthält die entfernte Datei | `mask_layer_guard.rs::project_sync_task_ls_in_a_project_folder_lists_remote_files` | teilweise: der Test prüft die Auflösung `target::resolve_view` und die Auflistung der Sicht; die JSON-Ausgabe des Befehls `se ls` prüft kein Test |
| `se grep` im Projektordner liest nur lokale Dateien | `mask_layer_guard.rs::project_sync_task_grep_in_a_project_folder_stays_local` | abgedeckt (Ziel bleibt lokal über `Access::Plain`, A-21) |
| blockierendes Geräte-Backend nach 3 s als `unreachable` gemeldet | `backend_tests.rs::project_sync_task_view_reports_a_blocking_device_as_unreachable` | teilweise: der Test setzt die Grenze auf 500 ms; dass die eingestellte Grenze 3 s beträgt, prüft kein Test |
| aktive Maskenliste: MCP `write <Projektpfad>/.claude/settings.json` abgelehnt wie ohne Projekt | `mask_layer_guard.rs::project_sync_task_mask_guard_checks_project_targets_at_their_local_path` | abgedeckt |

## M4 – Dienst (Planzeile)

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| 1 Setups entstehen je Arbeitsordner | `jobs.rs::project_managed_setups_follow_work_folders_members_and_rules` (M); `members_tests.rs::project_sync_task_add_member_creates_member_and_setups` | abgedeckt |
| 2 Kennung der Marke aus dem Projektmodul gleich der Kennung des Laufs | `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | teilweise: der Takt setzt die Marken über das Projektmodul, der Lauf desselben Jobs (`run_project_job_in`) endet `Frozen`; einen direkten Vergleich beider Kennungen enthält kein Test |
| 3 Mitglied eingefroren → Lauf endet mit `Outcome.frozen` | `project_freeze_task_tests.rs::project_sync_task_run_on_frozen_pair_is_frozen_and_writes_nothing`; `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | abgedeckt |
| 4 `classify_run` ergibt `Cancelled` mit Status „eingefroren“ | `project_freeze_task_tests.rs::project_sync_task_run_on_frozen_pair_is_frozen_and_writes_nothing`; `job_state_classify.rs::review_task_classification_follows_the_engine_outcome` (M) | abgedeckt |
| 5 `PairLock::acquire` liefert `FrozenPair` | `pair_lock_tests.rs::project_sync_task_pair_lock_refuses_a_frozen_pair_at_once` | abgedeckt |
| 6 `acquire_wait` kehrt sofort zurück | `pair_lock_tests.rs::project_sync_task_pair_lock_refuses_a_frozen_pair_at_once` | abgedeckt |
| 7 Marke über Testeinhängepunkt zwischen `try_lock` und Prüfung → Lauf schreibt nicht | `project_freeze_task_tests.rs::project_sync_task_mark_set_between_try_lock_and_check_stops_the_run`; `pair_lock_tests.rs::project_sync_task_pair_lock_checks_marks_after_try_lock` | abgedeckt |
| 8 `start` auf X während eines Paarlaufs → Antwort des Hauptgeräts `pending` „Paarsperre belegt“ | `start_tests.rs::project_sync_task_hub_start_reports_a_held_pair_as_pending` | teilweise: geprüft ist `start` auf dem Hauptgerät bei gehaltener Paarsperre (`pending` mit „Paarsperre“); `start` auf einem Mitglied X und die Antwort des Hauptgeräts an X prüft kein Test |
| 9 `host_quiet`, sobald der offene Schreiber schließt | `host_gate_tests.rs::project_sync_task_host_gate_quiet_waits_for_an_open_holder`; `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_open_writer_keeps_the_host_lock`; `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt |
| 10 danach Schreiben auf X erlaubt | `work_tests.rs::project_sync_task_write_check_follows_order_host_lock_and_pair_confirmation` | abgedeckt |
| 11 Schreibanfragen des Laufs auf X abgelehnt (N7-03 Nr. 1) | `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder`; `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_open_writer_keeps_the_host_lock` | abgedeckt. Annahme: die Schreibanfragen des Paarlaufs erreichen den Host von X wie jede Share-Schreibanfrage; der Test treibt sie über `GuardedBackend` im Prozess, nicht über den Draht (A-50) |
| 12 `start` auf X ohne Antwort des Hauptgeräts → `host_quiet`, Schreiben erlaubt, `StartReport` „ausstehend“ mit Neu-Lesen-Hinweis | `start_tests.rs::project_sync_task_member_start_without_hub_answer_still_allows_work` | abgedeckt |
| 13 Submit überträgt | `submit_tests.rs::project_sync_task_hub_submit_transfers_and_thaws`; `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | abgedeckt |
| 14 beidseitige Änderung → Konflikt mit Signaturen | `resolve_tests.rs::project_sync_task_resolve_this_other_and_both_settle_conflicts` | abgedeckt (Hilfsfunktion `conflicts` prüft beide Signaturen in der Konfliktliste des Hauptgeräts) |
| 15 zusammengeführte Fassung lokal geschrieben → `resolve this` gelingt | `resolve_tests.rs::project_sync_task_resolve_this_other_and_both_settle_conflicts` | abgedeckt |
| 16 `resolve other` | `resolve_tests.rs::project_sync_task_resolve_this_other_and_both_settle_conflicts` | abgedeckt |
| 17 `resolve both` legt die Konfliktkopie an | `resolve_tests.rs::project_sync_task_resolve_this_other_and_both_settle_conflicts` | abgedeckt |
| 18 `resolve both` über 16 MiB → „Datei zu groß“ | `resolve_tests.rs::project_sync_task_resolve_refuses_changed_loser_large_both_and_running_order` | abgedeckt |
| 19 geänderte verlierende Seite → Ablehnung | `resolve_tests.rs::project_sync_task_resolve_refuses_changed_loser_large_both_and_running_order` | abgedeckt |
| 20 Fall B-01: Änderung auf X übertragen, danach Änderung und Löschung auf dem Hauptgerät, erneuter Lauf → kein Konflikt, keine Wiederherstellung | kein Test | fehlt: ein Lauf mit dieser Folge; keine Abweichung `A-xx` nennt den Fall |
| 21 Abgabe von X bei aktivem Auftrag des Hauptgeräts → „Hauptgerät arbeitet“, X `Submitted`, nach Abgabe des Hauptgeräts übertragen | kein Test | fehlt; `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` prüft die Abgabe von X nur ohne Auftrag des Hauptgeräts. A-12 (`RequestResult.waiting`) beschreibt das Verhalten |
| 22 Konflikt aus einem Hintergrundlauf erscheint auf X als `Conflicts` | `member_reply_tests.rs::project_sync_task_member_conflicts_keep_the_submitted_order` | teilweise: der Test übernimmt Konflikte aus einer Antwortdatei; `Conflicts` prüft er ausdrücklich nur nach der Antwort auf eine Abgabe, für Konflikte aus `Idle` nur die eigene Auftragsnummer; ein echter Hintergrundlauf läuft nicht |
| 23 Abgabe mit Löschung über der Grenze → Stopp im Bericht, nach `confirm_block` übertragen | kein Test | fehlt; `sync_manual_project_tests.rs::project_sync_task_desktop_run_consumes_confirmed_safety_stop` prüft einen bestätigten Stopp im Desktop-„Jetzt“, nicht in `submit` |
| 24 pausierter Dienst führt keine Abgabeanfrage aus | kein Test | fehlt; `project_tick_tests.rs::project_sync_task_run_start_keeps_stop_and_permission_signals` prüft nur das Kennzeichen „pausiert“ beim Laufbeginn |
| 25 Takt-Lauf und Hintergrundlauf desselben Jobs → einer „besetzt“, Kennzeichen des anderen unverändert | `run_lock.rs::project_lock_excludes_a_second_holder_until_released` (M) | teilweise: geprüft ist nur der Ausschluss eines zweiten Nehmers der Projektsperre; das Ergebnis „besetzt“ und das unveränderte Laufkennzeichen prüft kein Test |
| 26 zwei Projekt-Setups laufen nacheinander | `submit_tests.rs::project_sync_task_cancelled_submit_names_unreached_pairs_and_stays_open` | abgedeckt (Setups der Arbeitsordner `src` und `lib` unter einer Projektsperre, beide `Ran`). Annahme: `requests::run_pairs` führt die Setups nacheinander aus |
| 27 Takt entfernt abgelaufenen Cache-Eintrag ohne lesenden Prozess | `cache.rs::project_cache_reuses_fresh_entries_and_drops_expired_ones` (M); `cache.rs::project_sync_task_cache_sweep_spares_a_data_file_about_to_be_described` | teilweise: die Tests rufen den Feger direkt auf, nicht über den Takt |
| 28 `add_member` mit abweichender Geräte-ID abgelehnt | `members_tests.rs::project_sync_task_add_member_refuses_other_device_or_key` | abgedeckt |
| 29 gefälschte Abgabeanfrage (falscher Schlüssel) verworfen | `shared_files_tests.rs::project_forged_repeated_and_misplaced_files_are_refused` (M) | abgedeckt (Zustandsdatei mit fremdem Schlüssel verworfen). Annahme: die Abgabeanfrage reist in der signierten Zustandsdatei (`requests`, Plan M1) |
| 30 zweiter Direktkontakt mit Schreibrecht → Warnung mit Namen | `share_check_tests.rs::project_sync_task_member_warns_about_second_direct_writer_by_name` | abgedeckt |
| 31 Raumgerät abgelehnt | `members_tests.rs::project_sync_task_unknown_contact_is_refused_as_room_device` | abgedeckt |
| 32 Codec-Rundlauf `project`/`keep` | `persistence_managed_tests.rs::project_sync_task_codec_roundtrips_project_keep_and_fixed` | abgedeckt |
| 33 `upsert` (Bearbeiten, Ein/Aus) und `remove` verwalteter Setups abgelehnt | `persistence_managed_tests.rs::project_sync_task_managed_setups_change_only_through_the_project` | abgedeckt |
| 34 verwaistes Setup speicher- und entfernbar | `persistence_managed_tests.rs::project_sync_task_managed_setups_change_only_through_the_project` | abgedeckt (A-06) |
| 35 gewöhnliche Setups unverändert | `persistence_managed_tests.rs::project_sync_task_managed_setups_change_only_through_the_project` | abgedeckt |
| 36 verwaltetes Setup läuft weiter im Hintergrund und über Desktop „Jetzt“ | `sync_manual_project_tests.rs::project_sync_task_desktop_run_consumes_confirmed_safety_stop` | teilweise: geprüft ist der Desktop-„Jetzt“-Lauf; einen Hintergrundlauf im Dienst (`run_from_daemon`) prüft kein Test |
| 37 `cleanup` entfernt verwaiste Setups und Marken ohne Grund | `cleanup_tests.rs::project_sync_task_cleanup_removes_orphaned_setup_and_mark` | abgedeckt |
| 38 Dienst läuft nicht → Meldung in `status` | kein Test | fehlt |
| 39 Lebenszeichen älter als 3 min → Meldung | kein Test | fehlt; A-12 (`hub_beat_seq`, `hub_beat_since_ms`) beschreibt die Umsetzung |
| 40 Auflösen entfernt Setups, Mitglieder löschen ihren Geräteteil | `members_tests.rs::project_sync_task_dissolve_removes_setups_and_members_drop_their_part` | abgedeckt |
| 41 Konfliktlösung auf markiertem Paar → „Eingefroren: …“ | `project_freeze_task_tests.rs::project_sync_task_readers_work_and_resolution_refuses_on_frozen_pair`; `frozen.rs::project_sync_task_frozen_pair_text_and_recognition` | abgedeckt |
| 42 Runden 4 bis 6: X `Active`, Hauptgerät ohne Dienst → X schreibt | `start_tests.rs::project_sync_task_member_start_without_hub_answer_still_allows_work` | abgedeckt. Annahme: „Hauptgerät ohne Dienst“ entspricht im Test einem Hauptgerät, das nicht antwortet |
| 43 Konfliktlösung, Zusammenführung, Versionswiederherstellung, „Datei synchronisieren“, Nutzer-Setup mit denselben Wurzeln und se `write` über `share://` vom Hauptgerät in den Arbeitsordner von X → Ablehnung durch den Host von X, Dateien unverändert | `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder` | teilweise: geprüft sind Schreiben, Anlegen, Löschen, Umbenennen und Kopieren in den eingefrorenen Arbeitsordner über `GuardedBackend` im Prozess; die sechs genannten Wege treibt kein Test einzeln, den Drahtweg zweier Geräte prüft kein Test (A-50) |
| 44 Lesen über `share://` möglich | `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder` | abgedeckt (Hostseite über `GuardedBackend`; Drahtweg nicht, A-50) |
| 45 Schreiber vor `start` geöffnet → `host_quiet` erst nach seinem Schließen, danach jede neue Schreibanfrage abgelehnt | `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_open_writer_keeps_the_host_lock`; `host_gate_tests.rs::project_sync_task_host_gate_quiet_waits_for_an_open_holder` | abgedeckt |
| 46 frischer Herzschlag ohne frische `host-gate.json` → `start` abgelehnt | `host_gate_tests.rs::project_sync_task_host_gate_note_older_than_heartbeat_is_stale`; `policy_tests.rs::project_write_decision_follows_the_work_state` (M) | teilweise: geprüft sind die Regel „veraltet“ und die Ablehnung des Schreibens bei veraltetem Host-Tor; die Ablehnung von `start` prüft kein Test |
| 47 Schreiben anderer Geräte außerhalb der Arbeitsordner und in Projekte ohne Auftrag unverändert | `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder`; `host_gate_tests.rs::project_sync_task_host_gate_refuses_frozen_work_folders_and_their_ancestors` | abgedeckt |
| 48 nach einem Takt-Durchgang des Hauptgeräts Marke `member-<X>` gesetzt (`status` liest keine Mitgliedszustände über Share) | `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | teilweise: geprüft ist die Folge (Lauf `Frozen` nach dem Takt); die Marke liest der Test nicht direkt; dass `status` nicht über Share liest, prüft kein Test |
| 49 danach dieselben Wege auf dem Hauptgerät → „Eingefroren: …“ ohne Schreibversuch | `project_freeze_task_tests.rs::project_sync_task_readers_work_and_resolution_refuses_on_frozen_pair`; `pair_lock_tests.rs::project_sync_task_pair_lock_refuses_a_frozen_pair_at_once`; `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | teilweise: geprüft sind Konfliktlösung (`resolve_recorded`), jeder schreibende `PairLock` und der Lauf; Zusammenführung, Versionswiederherstellung, „Datei synchronisieren“ und ein Nutzer-Setup treibt kein Test einzeln |
| 50 Zustand mit Folgenummer n gespeichert, Marke fehlt → nächste Lesung mit n setzt sie | kein Test | fehlt |
| 51 `AlreadyExists` beim Setzen → gesetzt | `freeze_marks_tests.rs::project_sync_task_freeze_marks_set_clear_and_list` | abgedeckt |
| 52 Kennungswechsel eines bestätigten Hauptgerät-Paars → `pending` bis zur Bestätigung unter der neuen Kennung | `work_tests.rs::project_sync_task_hub_pair_confirms_only_under_its_current_lock_id` | abgedeckt (A-48) |
| 53 lesender Halter bei bestätigtem Paar → bleibt `confirmed` | `pair_lock_tests.rs::project_sync_task_probe_and_read_lock_ignore_marks_and_exclude_writers` | teilweise: geprüft ist nur die Sperrebene (`PairReadLock` trotz Marke); den Projektzustand `confirmed` bei einem lesenden Halter prüft kein Test |
| 54 fremd gelöschte Zustandsdatei von X → X schreibt sie neu, danach wieder Lauf | `member_state_tests.rs::project_member_state_read_tells_valid_missing_and_unreadable_apart` (M) | teilweise: geprüft ist nur `Missing { ever_valid: true }` beim Lesen; das Neuschreiben durch X (A-10, `tick::ensure_own_state`) und den Lauf danach prüft kein Test |
| 55 `leave`, erneuter `join` und `add_member` → Lauf | `members_tests.rs::project_sync_task_leave_and_rejoin_issue_greater_sequence_numbers` | teilweise: geprüft sind die größeren Folgenummern; den Lauf danach prüft kein Test |
| 56 `submit` und sofort `start` auf X → `start` abgelehnt, Abgabe ausgeführt | `policy_tests.rs::project_start_and_resolve_follow_the_work_state` (M); `start_tests.rs::project_sync_task_member_start_without_hub_answer_still_allows_work` | teilweise: geprüft ist die Ablehnung von `start` in `Submitted`/`Submitting`; dass die Abgabe danach ausgeführt wird, prüft kein Test in dieser Folge |
| 57 Zustand „nicht lesbar“ → Status einmal, keine Protokollzeile je Versuch, Gerät 30 s nicht erneut gelesen | kein Test | fehlt; `job_project_tests.rs::project_sync_task_quiet_skip_writes_status_without_log_line` prüft „Status einmal, keine Protokollzeile“ nur für ein eingefrorenes Setup; die 30-s-Sperre prüft kein Test |
| 58 Desktop- und Android-Lauf eines Projekt-Setups → genau ein Kennzeichen (`Heartbeat::Own`), nach 200 s weiter laufend | `sync_manual_project_tests.rs::project_sync_task_desktop_context_runs_as_desktop_with_own_heartbeat`; `sync_attempt_tests.rs::project_sync_task_android_project_run_context_is_its_own_android_mark`; `sync_attempt_tests.rs::project_sync_task_android_project_run_lease_holds_without_run_mark` | teilweise: geprüft sind der Laufkontext des Desktops (`Runner::Desktop`, `Heartbeat::Own`), der Laufkontext von Android (`Runner::Android`, `Heartbeat::Own`) und dass der Android-Lease eines Projektlaufs kein eigenes Laufkennzeichen schreibt; „nach 200 s weiter laufend“ prüft kein Test |
| 59 Prüflauf (`Verify`) eines Projekt-Setups im Dienst schreibt `last_verify` | kein Test | fehlt; `job_project_run_tests.rs::project_sync_task_unstored_result_fails_like_run_for` prüft nur den Gegenfall (kein `last_verify` bei nicht gespeichertem Ergebnis) |
| 60 `PairReadLock`/`PairProbe` ohne Umwandlung in `PairLock`, schreibende Funktionen nehmen `&PairLock` | kein Test | laut Plan Prüfung in Tor 2 per `rg`, kein Testfall vorgesehen |
| 61 Desktop-Lauf ohne Dienst, nach dem X einfriert → Lauf endet nicht `Failed`, danach `confirmed` | `project_freeze_task_tests.rs::project_sync_task_frozen_write_refusal_makes_the_run_frozen` | teilweise: geprüft ist, dass eine Host-Ablehnung den Lauf `frozen` statt fehlerhaft enden lässt (Transferebene); den Desktop-Lauf und „danach `confirmed`“ prüft kein Test |
| 62 Zustand von X läuft in die Zeitgrenze, Freigabe erreichbar → kein Lauf, Ordner von X unverändert, „nicht lesbar“ | `member_state_tests.rs::project_member_state_read_tells_valid_missing_and_unreadable_apart` (M) | teilweise: geprüft ist `Unreadable` bei Zeitgrenze; „kein Lauf“ und „Ordner unverändert“ prüft kein Test |
| 63 Zustandsdatei von X fehlt und war nie gültig → Lauf | `member_state_tests.rs::project_member_state_read_tells_valid_missing_and_unreadable_apart` (M) | teilweise: geprüft ist `Missing { ever_valid: false }`; den Lauf danach prüft kein Test |
| 64 Takt-Lesung mit kleinerer Folgenummer entfernt keine Marke `member-<X>` | `member_state_tests.rs::project_smaller_sequence_number_under_the_lock_keeps_the_last_state` (M) | teilweise: geprüft ist, dass der letzte Zustand bleibt; die Marke prüft kein Test |
| 65 `start` und `submit` auf X binnen 10 s → übertragen | `submit_tests.rs::project_sync_task_member_submit_runs_through_the_hub_tick` | abgedeckt. Annahme: die Folge `start` → Schreiben → `submit` ohne Pause im Test liegt binnen 10 s |
| 66 Marke `hub` jünger als 60 s bleibt beim Takt-Abgleich | kein Test | fehlt |
| 67 Kennungswechsel bei `Active` → Marke `hub` umgezogen | `work_tests.rs::project_sync_task_hub_pair_confirms_only_under_its_current_lock_id`; `start_tests.rs::project_sync_task_joining_start_moves_pairs_to_the_current_lock_id` | abgedeckt (A-48) |
| 68 `run_project_job` startet bei eigenem `Active` keinen Lauf | kein Test | fehlt |
| 69 Uhr von X 5 min vor → Lebenszeichen gilt weiter als frisch | kein Test | fehlt; A-12 (`hub_beat_since_ms` mit eigener Uhr) beschreibt die Umsetzung |
| 70 Store-Sperre länger als 5 s gehalten → `project_guard` antwortet „Projektzustand gerade belegt“ | `store_tests.rs::project_store_lock_reports_busy_after_its_wait` (M) | teilweise: geprüft ist die Meldung der Store-Sperre; die Antwort von `project_guard` prüft kein Test |
| 71 `submit` setzt `Submitting` vor dem Entfernen der Marken | kein Test | fehlt |
| 72 `status` ohne Dienst bestätigt ein `pending`-Paar, sobald die Paarsperre frei ist | `work_tests.rs::project_sync_task_hub_write_waits_for_its_pair_confirmation` | teilweise: geprüft ist die Bestätigung durch die Schreibprüfung; die Bestätigung durch `status` prüft kein Test |
| 73 eingefrorenes Paar mit dauerndem Änderungsauslöser → kein Laufkennzeichen, keine Protokollzeile, ein Statuswechsel | `job_project_tests.rs::project_sync_task_quiet_skip_writes_status_without_log_line` | abgedeckt |
| 74 Vorschau-Planung und Listen offener Zusammenführungen (Desktop, Android) auf eingefrorenem Paar gelingen | `project_freeze_task_tests.rs::project_sync_task_readers_work_and_resolution_refuses_on_frozen_pair` | abgedeckt. Annahme: Desktop und Android rufen dieselben Transferfunktionen (`recorded_original_paths_for_key`, `pending_merge_for_key`, Vorschau-Planung), die der Test prüft |
| 75 `resolve` von X während eines Auftrags des Hauptgeräts → „Hauptgerät arbeitet“, `waiting_for_hub` | kein Test | fehlt; A-23 beschreibt die offen bleibende Lösungsanfrage (`waiting`) |
| 76 `resolve both` nach dem ersten Schreiben abgebrochen → `status` und `SubmitReport` nennen „unterbrochene Zusammenführung (beide behalten)“, erneutes `resolve both` schließt ab | kein Test | fehlt |
| 77 laufender Projekt-Lauf → `Activity.project_runs` wahr | kein Test | fehlt |
| 78 Beenden des Dienstes verbindet beide Projekt-Fäden | kein Test | fehlt; `project_tick_tests.rs::project_sync_task_run_start_keeps_stop_and_permission_signals` prüft nur, dass ein Beenden vor dem Laufbeginn keinen Lauf startet |
| 79 `submit` und `resolve` warten bis 600 s auf eine kurz gehaltene Paarsperre statt „besetzt“ | kein Test | fehlt; A-15 (`lock_wait` 0 s oder 600 s) und A-24 beschreiben die Umsetzung |
| 80 bestätigter Sicherheitsstopp wird im Projektlauf verbraucht | `sync_manual_project_tests.rs::project_sync_task_desktop_run_consumes_confirmed_safety_stop`; `sync_attempt_tests.rs::project_sync_task_android_project_run_context_is_its_own_android_mark` | teilweise: den Verbrauch prüft nur der Desktop-Test; der Android-Test prüft die Ursache `Confirmed` im Laufkontext nach `sync.confirmBlock`, nicht den Verbrauch; den Weg im Dienst prüft kein Test |
| 81 Lauf-Faden-Lauf länger als 180 s gilt weiter als laufend (`Heartbeat::Own`) | kein Test | fehlt |
| 82 Hintergrundlauf eines Projekt-Setups nutzt das `started` des Aufsehers | kein Test | fehlt |
| 83 eigene Schreibvorgänge eines Projektlaufs im Dienst lösen keinen Folgelauf aus | kein Test | fehlt; `job_project_run_tests.rs::project_sync_task_unstored_result_fails_like_run_for` prüft nur, dass ein nicht gespeichertes Ergebnis keine eigenen Schreibvorgänge vermerkt |

## M4 – Tor-1-Auflagen B7-02 bis B7-05 (`vier-augen-plan-review-7.md` §7)

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| B7-02: alle Wege zu `TargetPolicy::write` nennen | kein Test | Auflage an Plan und Doku; Prüfung am Text in Tor 2 |
| B7-02: Halter für Bereichsstufen | `server_stage_ranges_tests.rs::project_sync_task_range_stage_accepted_before_start_writes_no_further` | abgedeckt (Register: B7-02 (b)) |
| B7-02: Halter für den Schutzgang | kein Test | fehlt; `fs_guard_gate_task_tests.rs::project_sync_task_host_guard_refuses_writes_into_a_frozen_work_folder` prüft nur die Ablehnung von Löschen und Umbenennen, nicht den Halter während des Schutzgangs (`fs_host_destructive.rs`) |
| B7-02: Fähigkeitsabfragen ohne Tor | `fs_guard_gate_task_tests.rs::project_sync_task_host_capabilities_unchanged_while_frozen` | abgedeckt (Register: B7-02 (d)) |
| B7-02: Aufräumen fremder Stufen | `server_stage_ranges_tests.rs::project_sync_task_range_stage_accepted_before_start_writes_no_further` | teilweise: der Test prüft, dass die vor `start` angenommene Stufe nach dem abgelehnten Abschluss entfernt ist. Annahme: „fremde Stufe“ heißt die Stufe eines anderen Geräts auf dem Host |
| B7-02: Meldung | `fs_guard_gate_task_tests.rs::project_sync_task_host_refusal_reaches_the_client_as_frozen_pair`; `frozen.rs::project_sync_task_frozen_pair_text_and_recognition` | abgedeckt. Annahme: „Meldung“ heißt der Ablehnungstext, der beim Client gleich ankommt |
| B7-02: Sperrreihenfolge | kein Test | fehlt |
| B7-02: Frist | kein Test | fehlt. Annahme: gemeint ist die Wartefrist von `start` auf `host_quiet` |
| B7-03: Pfadvergleich für Groß/Klein | `host_gate_tests.rs::project_sync_task_host_gate_nested_projects_whole_folder_and_spelling`; `store_tests.rs::project_paths_compare_without_letter_case_under_the_windows_rule` (M) | abgedeckt (Grenzen der Faltung: A-51) |
| B7-03: Pfadvergleich ohne effektiven Pfad (`None`) | `host_gate_tests.rs::project_sync_task_host_gate_nested_projects_whole_folder_and_spelling` | abgedeckt |
| B7-03: verschachtelte Projekte | `host_gate_tests.rs::project_sync_task_host_gate_nested_projects_whole_folder_and_spelling` | abgedeckt |
| B7-03: unlesbarer Zustand | `host_gate_tests.rs::project_sync_task_host_gate_unreadable_state_and_empty_list` | abgedeckt (unlesbarer Projekteintrag: A-44) |
| B7-03: Zwischenspeicher | kein Test | fehlt. Annahme: gemeint ist ein Zwischenspeicher der Projektliste im Host-Tor; keine Registerbeschreibung nennt ihn |
| B7-04: eigene Kennung der Ablehnung | `fs_guard_gate_task_tests.rs::project_sync_task_host_refusal_reaches_the_client_as_frozen_pair` | abgedeckt (`FsErrorKind::Frozen`, ältere Gegenstellen lesen `Unknown`) |
| B7-04: Einordnung als `frozen` | `project_freeze_task_tests.rs::project_sync_task_frozen_write_refusal_makes_the_run_frozen` | abgedeckt (A-04, A-40) |
| B7-05: je Oberfläche ein Verzweigungsort | kein Test | Bauauflage (Ort der Verzweigung im Code); Prüfung am Code in Tor 2 (R4-B-01). Die Wirkungen prüfen die drei folgenden Zeilen |
| B7-05: ohne Verlust der Speicheranmeldung | `sync_attempt_tests.rs::project_sync_task_android_project_run_lease_holds_without_run_mark`; `jobs.rs::project_sync_task_storage_guards_cover_every_managed_setup` | abgedeckt (Android `sync.run`: die Verzweigung des Projektlaufs liegt nach der Speicheranmeldung und ihren Prüfungen; unter Linux meldet `register_storage_run` nichts an, der Test prüft die Reihenfolge über den Abbruch einer Aufgabe. `jobs::storage_guards`/`hold_storage`: eine Anmeldung je verwaltetem Setup eines Hauptgeräts für die Android-Aufgaben `submit`/`resolve` und den Anfragefaden des Dienstes, Tor 2 R4-B-03) |
| B7-05: ohne Verlust des Wachhaltens | `sync_attempt_tests.rs::project_sync_task_android_project_run_lease_holds_without_run_mark` | teilweise: geprüft ist Android (der Lease hält das Gerät wach, `keep_awake::Reason::SyncRun`); den Desktop-Projektlauf prüft kein Test |
| B7-05: ohne Verlust der Bestätigung | `sync_manual_project_tests.rs::project_sync_task_desktop_run_consumes_confirmed_safety_stop`; `sync_manual_project_tests.rs::project_sync_task_desktop_context_runs_as_desktop_with_own_heartbeat`; `sync_attempt_tests.rs::project_sync_task_android_project_run_context_is_its_own_android_mark` | teilweise: den Verbrauch des Stopps prüft nur der Desktop-Test; auf Android prüft der Test die Ursache `Confirmed` im Laufkontext |

## M5 – `KeepRules` im Walk und im Echtzeit-Filter

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| Walk lässt `node_modules` aus und nimmt `node_modules/pkg` bei `!node_modules/pkg` auf | `snapshot_keep_tests.rs::project_sync_task_walk_enters_reincluded_folders_only`; `keep_tests.rs::project_sync_task_keep_reincludes_below_an_excluded_folder` | abgedeckt (betretener ausgeschlossener Ordner: A-05) |
| Host-Muster ohne `node_modules` bei solcher Regel | `keep_tests.rs::project_sync_task_keep_host_patterns_never_cover_an_include`; `project_sync_task_keep_tests.rs::project_sync_task_host_patterns_leave_reincluded_names_to_this_device` | abgedeckt |
| Host-Muster nie mit `target`/`build`/`bin`/`obj`/`dist` | `keep_tests.rs::project_sync_task_keep_host_patterns_never_cover_an_include` | abgedeckt |
| `.claude/settings.json` im Arbeitsordner nicht übertragen, auch mit `!.claude/settings.json` | `snapshot_keep_tests.rs::project_sync_task_fixed_host_setting_is_never_transferred` | abgedeckt |
| Echtzeit-Filter: Änderung in `node_modules/pkg` bei `!node_modules/pkg` löst aus | `job_triggers.rs::project_sync_task_realtime_filter_applies_keep_and_fixed` | abgedeckt |
| Echtzeit-Filter: Änderung in `node_modules/other` löst nicht aus | `job_triggers.rs::project_sync_task_realtime_filter_applies_keep_and_fixed` | abgedeckt |
| Echtzeit-Filter: `.claude/settings.json` löst nie aus | `job_triggers.rs::project_sync_task_realtime_filter_applies_keep_and_fixed` | abgedeckt |
| `fixed`-Muster stehen auch in `ignore` (Codec-Rundlauf) | `rules_tests.rs::project_rules_write_the_setup_lists_in_decision_order` (M); `persistence_managed_tests.rs::project_sync_task_codec_roundtrips_project_keep_and_fixed` | abgedeckt |
| bisherige Walk- und Auslöser-Tests unverändert | Job `functional`, Schritt `unit` (Modulfilter `bisync::`, `daemon::`, Vergleich gegen `v0.5.220` in `stage_baseline`) | Suite-Schritt |

## M6 – MCP

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| `tools/list` enthält `project` mit Schema (Feld `project` Pflicht außer `list`/`create`/`join`/`cleanup`) | `project_tool_tests.rs::project_sync_task_tools_list_offers_project_with_the_guide`; `project_tool_tests.rs::project_sync_task_project_is_required_except_for_list_create_join_and_cleanup` | teilweise: das Schema verlangt nur `action` (der erste Test prüft `required == ["action"]`); die Pflicht von `project` prüft der zweite Test am Parser `project_tool_args::parse`, nicht im Schema |
| Werkzeugbeschreibung nennt `start`, `submit`, `resolve`, `wait` und Sicherheitsstopps | `project_tool_tests.rs::project_sync_task_tools_list_offers_project_with_the_guide` | abgedeckt |
| bestehende Längentests von `INSTRUCTIONS` grün | `catalog_tests.rs::mcp_task_catalog_is_complete_and_within_host_limits` (M); `catalog_tests.rs::mcp_masks_task_catalog_registers_shell_replace_patch_and_masks` (M) | abgedeckt (beide prüfen die Länge von `INSTRUCTIONS` gegen 2 048 Byte) |
| Schreiben außerhalb der Arbeitsordner bei aktivem Auftrag abgelehnt | `project_guard_tests.rs::project_sync_task_guard_refuses_writes_outside_the_work_folders_of_an_order` | abgedeckt |
| Schreiben ohne Auftrag ausgeführt mit Hinweis | `project_guard_tests.rs::project_sync_task_guard_runs_writes_without_an_order_with_the_hint` | abgedeckt |
| `copy` aus Arbeitsordner erlaubt | `project_guard_tests.rs::project_sync_task_guard_checks_the_destination_of_a_copy_and_both_ends_of_a_move` | abgedeckt |
| ohne Projekte unverändert | `project_guard_tests.rs::project_sync_task_guard_changes_nothing_without_projects` | abgedeckt |

## M7 – Hooks

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| Stop einer beteiligten Sitzung bei aktivem Auftrag → `decision:block` | `hook_project_tests.rs::project_sync_task_hook_stop_holds_only_taking_part_sessions` | abgedeckt |
| Stop einer nicht beteiligten Sitzung → keine Ausgabe (Claude) bzw. `{}` (Codex) | `hook_project_tests.rs::project_sync_task_hook_stop_holds_only_taking_part_sessions` | abgedeckt |
| `SubagentStop`-Eingabe → keine Ausgabe | `hook_tests.rs::project_sync_task_hook_routes_events` | abgedeckt (`SubagentStop` → `Route::Silent`) |
| Beteiligung durch PreToolUse `project start` | `hook_project_tests.rs::project_sync_task_hook_sessions_take_part_by_writes` | abgedeckt |
| Beteiligung durch `Write`/`MultiEdit` in einen Arbeitsordner | `hook_project_tests.rs::project_sync_task_hook_sessions_take_part_by_writes` | abgedeckt |
| Beteiligung durch se `write` (Claude: `calls/<tool_use_id>.json`, PostToolUse nach dem Doku-Beispiel, auch relativer Pfad) | `hook_project_tests.rs::project_sync_task_hook_sessions_take_part_by_writes`; `project_guard_tests.rs::project_sync_task_guard_notes_calls_into_running_orders_for_the_stop_hook`; `calls.rs::project_sync_task_call_notes_are_taken_once` | abgedeckt (Testeingabe mit `session_id`, `hook_event_name`, `tool_name`, `tool_input`, `tool_response`, `tool_use_id`) |
| Codex: se `write` mit relativem Pfad nicht beteiligt, mit absolutem Pfad oder `project://` beteiligt | `hook_project_tests.rs::project_sync_task_hook_sessions_take_part_by_writes` | abgedeckt |
| Stop im Zustand `Submitted` → frei | `hook_project_tests.rs::project_sync_task_hook_wait_frees_one_stop_and_blocks_are_limited`; `hook_project_tests.rs::project_sync_task_hook_stop_holds_only_taking_part_sessions` | abgedeckt |
| nach `wait` dieser Sitzung einmal frei | `hook_project_tests.rs::project_sync_task_hook_wait_frees_one_stop_and_blocks_are_limited` | abgedeckt |
| nach 8 Blockaden frei | `hook_project_tests.rs::project_sync_task_hook_wait_frees_one_stop_and_blocks_are_limited` | abgedeckt (doppelte Stop-Läufe: A-27) |
| unlesbarer Projektzustand → Werkzeug erlaubt, Stop erlaubt | `hook_project_tests.rs::project_sync_task_hook_unreadable_state_allows_tool_and_stop` | abgedeckt (A-26) |
| PostToolUse `Write` im Arbeitsordner ohne Auftrag → `decision:block` „Änderung ausgeführt.“ | `hook_project_tests.rs::project_sync_task_hook_post_tool_use_hint_after_write_without_order` | abgedeckt |
| PostToolUse se `shell` → bisheriger Job-Weg | `hook_tests.rs::project_sync_task_hook_routes_events` | abgedeckt (`shell` und `exec` → `Route::JobPost`) |
| PreToolUse `Write` außerhalb der Arbeitsordner bei aktivem Auftrag und ausgeschalteter Maskensperre → Ablehnung | `hook_project_tests.rs::project_sync_task_hook_refuses_outside_work_folders_with_lockdown_off` | abgedeckt |
| ohne Projekt keine Ausgabe | `hook_project_tests.rs::project_sync_task_hook_without_project_reads_only_the_list` | abgedeckt |
| Claude-Hooks enthalten `Stop` und die synchrone PostToolUse-Gruppe | `hook_managed_tests.rs::project_sync_task_claude_hooks_have_stop_and_project_post_tool_use` | abgedeckt |
| Codex `[[hooks.Stop]]` (ohne Matcher) und `[[hooks.PostToolUse]]` mit Hash nach der Codex-Formel und Schlüssel `…:stop:<i>:0` bzw. `…:post_tool_use:<i>:0` | `hook_managed_tests.rs::project_sync_task_codex_stop_and_post_tool_use_hash_keys_and_managed`; `codex_hooks.rs::project_sync_task_codex_user_hooks_stop_and_post_tool_use` | abgedeckt |
| verwaltete Installation enthält die neuen Gruppen | `hook_managed_tests.rs::project_sync_task_codex_stop_and_post_tool_use_hash_keys_and_managed`; `hook_managed_tests.rs::masks_lock_task_managed_claude_document_hook_and_deny_rules` (M) | abgedeckt (Codex `requirements.toml`; Claude-Dokument mit `Stop` und der Projekt-PostToolUse-Gruppe) |
| Deinstallation entfernt alle | `codex_hooks.rs::project_sync_task_codex_user_hooks_stop_and_post_tool_use`; `hook_managed_tests.rs::project_sync_task_codex_stop_and_post_tool_use_hash_keys_and_managed` | teilweise: geprüft ist Codex (`config.toml` und verwaltete `requirements.toml`); die Deinstallation der Claude-Gruppen nennt keine Registerzeile |

## M8 – CLI `se project`

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| `se project --help` listet die Unterbefehle | `project_cli_tests.rs::project_sync_task_cli_help_lists_every_subcommand` | abgedeckt |
| `create`/`status --json` Rundlauf in temporärem App-Datenordner | `project_cli_tests.rs::project_sync_task_cli_create_and_status_json_round_trip` | abgedeckt (Projektliste über `ProjectStore::at` in einem temporären Ordner; Setups und Marken im App-Datenordner, den der Job `functional` isoliert) |

## M9 – Desktop-Fenster „Projekte“

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| `cargo check` beider Ziele | Job `gate`, Schritt `clippy` (Linux und Windows) | Suite-Schritt. Welches Windows-Ziel der Windows-Läufer übersetzt, steht in `.github/workflows/project-sync-task.yml` (nicht gelesen; unbekannt) |
| Test der Zustandslogik (Aktionsfreigabe je Rolle/Zustand) | `projects_state_tests.rs::project_sync_task_desktop_order_actions_follow_work_state`; `projects_state_tests.rs::project_sync_task_desktop_settings_only_on_hub_outside_orders`; `projects_state_tests.rs::project_sync_task_desktop_action_locks_until_fresh_status`; `projects_state_tests.rs::project_sync_task_desktop_poll_keeps_selection_and_timing` | abgedeckt (A-29) |

## M10 – Android-Seite „Projekte“

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| Rust-Test der Domäne: `project.list`/`project.status` Rundlauf | `project_tests.rs::project_sync_task_bridge_list_and_status_round_trip` | abgedeckt |
| Rust-Test der Domäne: Ereignis bei `start` | `project_tests.rs::project_sync_task_bridge_start_runs_as_task_and_emits_projects` | abgedeckt (genau ein Ereignis `{"type":"projects"}`) |
| Kotlin-Kompilierung in der Suite | Job `android`, Schritt `android` (`android/test-android-task.sh android-build`) | Suite-Schritt; derselbe Job verlangt die JVM-Tests `ProjectSyncActionsTest.kt` grün (siehe „Tests ohne Meilensteinfall“) |

## M11 – Doku, Testregister, Suite

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| Register vollständig (`native/test-register.py`) | Job `gate` (Linux), Schritt `register` | Suite-Schritt |
| Doku nennt alle Grenzen aus C1–C9 | kein Test | nicht automatisiert; Prüfung am Text in Tor 2 (`vier-augen-umsetzung-review-r4.md` §8) |

Tor-1-Auflage B7-01 (`vier-augen-plan-review-7.md` §7):

| Abnahmefall (Plan) | Test(s) | Anmerkung |
|---|---|---|
| B7-01: Aussage zu Share-Exec und fremden Zugängen berichtigen, Grenze dokumentieren | `project_tool_tests.rs::project_sync_task_tools_list_offers_project_with_the_guide` | teilweise: der Test prüft, dass Werkzeugbeschreibung und `SKILL.md` die Grenzen des Einfrierens aus B7-01 nennen; `docs/oberflaechen/project-sync.md` prüft kein Test |

Die Graph-Auffrischung (Spalte „Dateien“ von M11) ist kein Abnahmefall; ihr Stand steht in `fortschritt.md` (R4-N-08).

## Tests ohne Meilensteinfall

Jeder Registertest `project_sync_task_…`, den keine Tabelle oben in der Spalte „Test(s)“ einem Fall zuordnet, mit
dem Befund oder Planabschnitt, den seine Registerbeschreibung nennt, und der Abweichung `A-xx` aus `fortschritt.md`,
die dasselbe Verhalten beschreibt (38 Tests):

- `keep_tests.rs::project_sync_task_keep_compile_rejects_bad_lines_and_is_none_when_empty` – Regelgrenzen von `KeepRules::compile`, leere Listen wie bisher; die Beschreibung nennt weder Planabschnitt noch Befund.
- `freeze_marks_tests.rs::project_sync_task_freeze_marks_unreadable_content_still_freezes` – Plan C4 (Marke mit unlesbarem Inhalt sperrt); die Beschreibung nennt keinen Tor-2-Befund.
- `freeze_marks_tests.rs::project_sync_task_freeze_marks_reject_path_syntax` – Grund und `lock_id` der Marke ohne Pfadtrenner, Punkt und `..`; die Beschreibung nennt weder Planabschnitt noch Befund.
- `project_sync_task_keep_tests.rs::project_sync_task_setup_checks_project_id_and_rule_lines` – Plan C3, M5 (Prüfung von Projekt-ID und `keep`/`fixed`-Zeilen); die Beschreibung nennt keinen Tor-2-Befund.
- `view_tests.rs::project_sync_task_view_opens_only_inside_registered_project_folders` – Plan C2; die Beschreibung nennt keinen Tor-2-Befund.
- `members_tests.rs::project_sync_task_work_folders_refused_during_active_order` – Plan C3, C4; Abweichung A-18.
- `share_check_tests.rs::project_sync_task_member_without_matching_export_is_missing` – Plan C8; die Beschreibung nennt keinen Tor-2-Befund.
- `share_check_tests.rs::project_sync_task_member_with_read_write_export_and_hub_write_is_complete` – Plan C8, C9; Abweichung A-34.
- `share_check_tests.rs::project_sync_task_member_lists_room_whose_members_may_write` – Plan C8, Tor-1-Befund B2-04.
- `share_check_tests.rs::project_sync_task_hub_names_readers_that_are_not_members` – Plan C8, Tor-1-Befund B2-11.
- `project_guard_tests.rs::project_sync_task_guard_masks_its_hint_like_the_answer` – Plan M6, Masken-Vertrag 4; die Beschreibung nennt keinen Tor-2-Befund.
- `project_cli_tests.rs::project_sync_task_cli_parses_documented_arguments` – Plan C7, M8; Abweichung A-28.
- `projects_open.rs::project_sync_task_desktop_open_view_session_at_project_location` – Plan C2, C7; Abweichung A-31.
- `location.rs::project_sync_task_android_loc_project_kind` – Plan C2, C7; Abweichung A-31.
- `ambiguous_tests.rs::project_sync_task_status_names_ambiguous_build_folders_within_limits` – Plan C3 „Sichtbarkeit“; Abweichung A-32.
- `project_tick_tests.rs::project_sync_task_run_start_keeps_stop_and_permission_signals` – Tor 2 R2-B-03.
- `job_project_run_tests.rs::project_sync_task_unstored_result_fails_like_run_for` – Tor 2 R2-B-04.
- `backend_tests.rs::project_sync_task_view_refuses_parent_steps_with_backslash` – Tor 2 R1-B-05.
- `cache.rs::project_sync_task_cache_refuses_a_fetch_of_another_length` – Tor 2 R1-B-04.
- `service_tests.rs::project_sync_task_status_overlapping_compares_normalized_work_folders` – Tor 2 R1-B-02.
- `connection_tests.rs::project_sync_task_status_warns_about_several_contacts_of_one_device` – Tor 2 R1-B-08.
- `signed_io_tests.rs::project_sync_task_signature_of_any_contact_of_the_sender_counts` – Tor 2 R1-B-08.
- `project_guard_tests.rs::project_sync_task_guard_refuses_writes_while_the_project_list_cannot_be_read` – Tor 2 R3-N-09.
- `project_tool_tests.rs::project_sync_task_mask_lock_checks_the_folders_and_files_project_names` – Tor 2 R3-N-05.
- `job_project_run_tests.rs::project_sync_task_panicking_attempt_is_recorded_as_failed` – Tor 2 R4-N-12.
- `submit_tests.rs::project_sync_task_status_view_reports_an_interrupted_submit_without_resuming` – Tor 2 R4-B-02; Abweichung A-49.
- `fs_guard_gate_task_tests.rs::project_sync_task_host_completed_operation_is_not_reported_frozen` – Tor 2 R1-B-06.
- `fs_guard_gate_task_tests.rs::project_sync_task_host_batch_holds_one_lock_per_project` – Tor 2 R1-B-07.
- `fs_guard_gate_task_tests.rs::project_sync_task_host_prefilter_keeps_a_linked_work_folder` – Tor 2 R1-N-01; Abweichung A-51.
- `ProjectSyncActionsTest.kt::project_sync_task_actions_per_role_and_state` – Tor 2 R4-N-06, R4-B-02 (Job `android`).
- `ProjectSyncActionsTest.kt::project_sync_task_actions_wait_for_a_running_action_and_a_listed_conflict` – Tor 2 R4-N-06 (Job `android`).
- `ProjectSyncActionsTest.kt::project_sync_task_rule_lines_keep_leading_blanks` – Tor 2 R4-N-01 (Job `android`).
- `ProjectSyncActionsTest.kt::project_sync_task_start_message_names_the_reread_hint` – Tor 2 R4-N-02 (Job `android`).
- `sync_manual_project_tests.rs::project_sync_task_desktop_refusals_map_like_ordinary_runs` – Tor 2 R4-N-04; Abweichung A-20.
- `sync_attempt_tests.rs::project_sync_task_android_other_leases_write_the_android_run_mark` – Tor 2 R4-B-01 Nr. 2; Abweichung A-19.
- `project_tests.rs::project_sync_task_bridge_status_reports_an_interrupted_submit` – Tor 2 R4-B-02, R4-B-03, R4-B-05.
- `projects_state_tests.rs::project_sync_task_desktop_exit_gate_counts_cancellable_actions` – Tor 2 R4-B-07.
- `sync_exit_gate_task_tests.rs::project_sync_task_close_waits_for_cancelled_project_action` – Tor 2 R4-B-07.

Außerdem ohne Meilensteinfall, ohne Präfix (nur über den Modulfilter ausgewählt):
`policy_tests.rs::project_tree_changes_reach_into_and_beyond_work_folders` (Plan C4),
`rules_tests.rs::project_rules_refuse_too_many_long_or_broken_rules` (Regelgrenzen; Abweichung A-07),
`member_state_tests.rs::project_member_state_fails_closed_on_a_broken_work_file` (Zustandsdatei bei unlesbarem
Arbeitszustand) und `root_path_tests.rs::mcp_root_task_share_mounts_and_namespace_roots` (Plan M6, Wurzel
`project://`).
