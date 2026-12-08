# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R1, Runde 2

Urteil: approved

Offene Befunde des Bereichs R1: P0 = 0, P1 = 0, P2 = 8 (R12-B-01, R12-N-01, R12-N-02, R12-N-03, R12-N-04, R12-N-05,
R12-N-06, R12-N-07). Von den 16 Befunden der Runde 1 (R1-B-01 bis R1-B-10, R1-N-01 bis R1-N-06) ist keiner offen:
13 sind behoben, R1-N-05 und R1-N-06 sind als Abweichung dokumentiert, R1-N-02 ist in Nr. 1 behoben und in Nr. 2 als
Abweichung dokumentiert. Der einzige P1 der Runde 1 (R1-B-01) ist behoben.

## 0. Rahmen

- Rolle: unabhängiger Prüfer des Bereichs R1 (Engine-Kern, Projektdateien und Signaturen, Store, Cache, Sicht
  `project://`, Host-Tor und Freigabeprüfung, Mitgliedsstatus), delegiert vom Hauptagenten.
- Arbeitsweise: Das MCP-Werkzeug `skill_message` gibt es in dieser Umgebung nicht (Werkzeugsuche nach `skill_message`
  ohne Treffer); es wurde nicht aufgerufen. Der Lader `adapter.mjs read` wurde nicht ausgeführt, weil keine eigene
  Lauf-ID vorliegt.
- Kandidat: `main` bei `3837426b140fb1fcad2de7adbbc297a1a0631cc5` (lokal, nicht gepusht). Kandidat der Runde 1:
  `35732f0c4ba01b0a1c2b179d599e8a33ced30b0b`. Die 14 Commits dazwischen: `562647ec`, `308faf40`, `b4aa7dde`,
  `59379734`, `74c7feea`, `85bc6f82`, `930b1800`, `a8df3253`, `2b0de4b1`, `c419dc7b`, `19445c28`, `f9970604`,
  `38f5712e`, `3837426b`.
- Belege des Hauptagenten (zitiert, nicht wiederholt): `cargo check --workspace --all-targets` am Kandidaten mit
  Exit 0 und 0 Fehlern unter Linux und für `x86_64-pc-windows-gnu` (2026-12-08); `python3 native/test-register.py`
  meldet jeden Test registriert; rustfmt auf jede geänderte Rust-Datei angewandt. Kein Test ist gelaufen: die eine
  Remote-Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann.
- Vorgehen: nur Lesen am Kandidaten (`git show`, `git grep`, `git diff`, `git log`); kein Build, kein Test, keine
  andere Datei geändert. Verhalten ist aus dem Code beurteilt.
- Zeilenangaben gelten für `3837426b`. Pfade ohne Präfix liegen unter `native/crates/`.

## 1. Befunde der Runde 1

| Befund (Schwere R1) | Ergebnis | Beleg bei `3837426b` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R1-B-01 (P1) Build-Namen unter Arbeitsordner `src` ausgeschlossen | behoben (`b4aa7dde`) | `engine/src/project/core/rules.rs:163-217` (`compile_in`), `:179` (`in_src`), `:180-188` (Rücknahme `!name`/`!**/name` in `src`, sonst `!**/src/**/<name>`); Verdrahtung je Arbeitsordner `engine/src/project/os/shared/jobs.rs:84-92`; Statusanzeige je Arbeitsordner `engine/src/project/os/shared/ambiguous.rs:57-61` | `project_rules_keep_sources_named_like_build_output_inside_src` (`rules_tests.rs:18-48`, Zeile 7180); `project_sync_task_status_names_ambiguous_build_folders_within_limits` (Zeile 7276) | Behoben für die Schreibweise `src`. Folgebefunde: Groß/Klein von `src` (R12-N-02); die Verdrahtung in `jobs::wanted` hat keinen eigenen Test (R12-N-06). |
| R1-B-02 (P2) `overlapping` übersieht Setups bei Arbeitsordner `.` | behoben (`930b1800`) | `engine/src/project/os/shared/service.rs:334-351` (`overlapping`), `:357-366` (`side_touches`, `policy::normalize` `:360`) | `project_sync_task_status_overlapping_compares_normalized_work_folders` (Zeile 7292) | Behoben. |
| R1-B-03 (P2) Feger löscht frische Datendatei | behoben (`930b1800`) | `engine/src/project/os/shared/cache.rs:245`, `:250` (unbenannte Datendatei nur bei `older_than_a_sweep`), `:259` (Alter nach mtime, 60 s) | `project_sync_task_cache_sweep_spares_a_data_file_about_to_be_described` (Zeile 7290) | Behoben. |
| R1-B-04 (P2) verkürzter Abruf als gültiger Eintrag | behoben (`930b1800`) | `cache.rs:130-133` (`copied != remote.size` → Fehler), `:189-200` (`length_error`: `UnexpectedEof` bei weniger, `InvalidData` bei mehr Bytes) | `project_sync_task_cache_refuses_a_fetch_of_another_length` (Zeile 7291) | Behoben. Die Prüfung trifft auch Links auf dem anderen Gerät: Folgedefekt R12-B-01. |
| R1-B-05 (P2) `..\` verlässt unter Windows die Sicht | behoben (`930b1800`) | `engine/src/project/core/locator.rs:60` (`climbs` trennt an `/` und `\`), `:97` (`parse`); `engine/src/project/os/shared/backend.rs:307-319` (`clean`); jeder Einstieg (`list_merged`, `stat_view`, `read_view`, `writable`, `local_path_of`) läuft über `place` (`backend.rs:224-249`) | `project_sync_task_view_refuses_parent_steps_with_backslash` (Zeile 7289); `project_locator_parses_view_and_device_forms` (Zeile 7173) | Behoben. Das Oberflächendokument nennt den Rückstrich nicht (R12-N-04). |
| R1-B-06 (P2) Nachprüfung nach abgeschlossener Operation enthält das Tor | behoben (`74c7feea`) | `engine/src/share/core/fs_guard_backend.rs:64-70` (`write_ungated`), `:249` (`server_copy_to_stage`), `:412` (`put_batch`); `engine/src/share/core/fs_guard_extensions.rs:37`, `:49`, `:99`, `:136` | `project_sync_task_host_completed_operation_is_not_reported_frozen` (Zeile 7279) | Behoben. `write_ungated` prüft weiter Live-Recht und `TargetPolicy::write`, nur ohne Tor. |
| R1-B-07 (P2) `put_batch` hält je Eintrag einen eigenen Sperrgriff | behoben (`74c7feea`) | `engine/src/project/os/shared/host_gate.rs:82` (`HostWriteHold::absorb`, eine `ProjectLock` je Projekt); `engine/src/share/core/fs_guard_hold.rs:21-31` (`all_held` absorbiert); `fs_guard_backend.rs:405` | `project_sync_task_host_batch_holds_one_lock_per_project` (Zeile 7280); `project_sync_task_host_gate_nested_projects_whole_folder_and_spelling` (Zeile 7214) | Behoben. Das Schließen eines verworfenen Doppelgriffs gibt die behaltene Sperre nicht frei (flock gilt je offener Dateibeschreibung, `LockFileEx` je Griff). |
| R1-B-08 (P2) Signatur nur mit erstem Kontakt, Statusmeldung fehlt | behoben (`930b1800`) | `engine/src/project/os/shared/signed_io.rs:60-80` (Datei gilt, wenn ein Kandidatenschlüssel sie bestätigt); `engine/src/project/os/shared/share_keys.rs:105-110` (`public_keys` aus `contacts_of`); `engine/src/project/os/shared/connection.rs:85` (`duplicate_contacts`), Aufruf `service.rs:222` | `project_sync_task_signature_of_any_contact_of_the_sender_counts` (Zeile 7294); `project_sync_task_status_warns_about_several_contacts_of_one_device` (Zeile 7293) | Behoben nach der ersten verlangten Variante (alle Kontakte prüfen und warnen). Sicherheitsbewertung in Abschnitt 6. Das Oberflächendokument beschreibt die Warnung nicht (R12-N-04). |
| R1-B-09 (P2) Fälle von B7-02 und N7-02 fehlen | behoben im Prozess; Drahtweg als A-50 (`74c7feea`, `f9970604`) | `engine/src/share/core/server_stage_ranges.rs:370-394` (`write_range` prüft jeden Block und den Abschluss), `:421` (`finish_stage` lehnt ab und verwirft); Fähigkeitsabfragen ohne Tor `fs_guard_backend.rs:293-316` | `project_sync_task_range_stage_accepted_before_start_writes_no_further` (Zeile 7283); `project_sync_task_host_capabilities_unchanged_while_frozen` (Zeile 7281) | Behoben für B7-02 (b) und (d) über `GuardedBackend` im Prozess, wie N7-02 es zulässt (`vier-augen-plan-review-7.md`, N7-02 „Verlangte Änderung“). Begründung von A-50 sachlich falsch (R12-N-05). |
| R1-B-10 (P2) Oberflächendokument widerspricht dem Code, nicht eingecheckt | behoben (`562647ec`, `f9970604`) | `docs/oberflaechen/project-sync.md` ist eingecheckt; W-1, W-6, W-7 und C4-5 stimmen mit dem Code überein | kein Test (Dokument) | Inhaltlich behoben. Durch die späteren Codeänderungen sind Zeilenangaben wieder veraltet, und drei neue Meldungen fehlen (R12-N-04). |
| R1-N-01 (P2) Identitätsvergleich aller Projekte bei jedem Schreiben | behoben (`74c7feea`), Grenzen als A-51 | `engine/src/project/os/shared/host_gate_target.rs:60-72` (Vorfilter nur für `Resolved { own: None }`), `:114-128` (`near`: gespeicherter und aufgelöster Projektordner, über Link erreichte Arbeitsordner, Vergleich ohne Groß/Klein über `policy::within(.., true)`), `:134-148` (`through_link`) | `project_sync_task_host_prefilter_keeps_a_linked_work_folder` (Zeile 7282) | Behoben. Unter Windows ohne Link-Recht prüft der Test nichts Wesentliches (R12-N-07). Wortlaut von A-51 zu weit (R12-N-05). |
| R1-N-02 (P2) Nr. 1: aufsteigende Schreibweise zugelassen | behoben (`74c7feea`) | `host_gate_target.rs:176-181` (`spelled_within`: nicht vergleichbare Schreibweise `_ => true`) | Zeile 7214 (Teil „eine über die Wurzel aufsteigende Schreibweise berührt beide Projekte und wird bei Active abgelehnt“) | Behoben. |
| R1-N-02 (P2) Nr. 2: unlesbarer Projekteintrag ungeschützt | als Abweichung dokumentiert: A-44 | `engine/src/project/os/shared/store.rs:106-109` (`load.broken`); `fortschritt.md:175-176`; `docs/oberflaechen/project-sync.md:389` | kein Test | Begründung tragfähig: der Ordner lässt sich aus der unlesbaren Datei nicht bestimmen. Wirkung für Nutzer ist genannt. Das in Runde 1 verlangte Mindestmaß („in `status` und Dienstprotokoll melden, dass ein Projekt ungeschützt ist“) fehlt: R12-N-03. |
| R1-N-03 (P2) `connect/core` ruft `project/os/shared` | behoben (`930b1800`) | `engine/src/project/core/locator.rs:43` (`view_path`); Aufruf `engine/src/connect/core/location_project.rs:16` | `project_locator_parses_view_and_device_forms` (Zeile 7173) | Behoben. |
| R1-N-04 (P2) Grenze B7-01 im Skill verkürzt | behoben (`85bc6f82`) | `cli/src/cli/plugin/assets/SKILL.md` Absatz zu den Grenzen von B7-01 (eingefügt in `85bc6f82`) | kein Test (Dokument) | Behoben. |
| R1-N-05 (P2) `build/` trifft auch eine Datei | als Abweichung dokumentiert: A-45 | `engine/src/project/core/rules.rs` (`rule_globs` entfernt den abschließenden `/`); `fortschritt.md:177`; `docs/oberflaechen/project-sync.md:390` | kein Test | Wirkung für Nutzer ist genannt (`build/` trifft auch eine Datei `build`). Folge ist nur ein zusätzlicher Ausschluss, kein Löschen. Begründung fehlt in `fortschritt.md` (nur „dokumentiert“): R12-N-05. |
| R1-N-06 (P2) Hauptgerät meldet fehlenden Zugang eines Mitglieds nicht | als Abweichung dokumentiert: A-47 | `fortschritt.md:180-181`; `docs/oberflaechen/project-sync.md:392` | kein Test | Wirkung für Nutzer ist genannt (nur das Mitglied sieht „Antwort des Hauptgeräts: <Fehler>“). Begründung fehlt in `fortschritt.md` (nur „dokumentiert“): R12-N-05. |

## 2. Neue Befunde

### Defekte

**R12-B-01 (P2) – Eine Datei, die auf einem anderen Gerät ein symbolischer Link ist, lässt sich über die Sicht nie
lesen.**
- Planabschnitt: C2 „Zusammengeführte Sicht und Zeit-Cache“; Folge der Behebung von R1-B-04; `AGENTS.md` „preserve
  existing behavior“.
- Beleg:
  - `engine/src/project/os/shared/cache.rs:130-133` vergleicht die kopierte Länge mit `remote.size`.
  - `remote` kommt aus `stat` des anderen Geräts: `backend_read.rs:173` (`ask_one(.., backend.stat ..)`) und `:181`
    (`remote_stat`), weitergereicht über `read_remote` (`:220-234`), das nur `meta.is_dir` prüft.
  - Der Share-Host beantwortet `stat` über `engine/src/share/core/fs.rs:117-118` → `GuardedBackend`
    (`read_delegate!(stat ..)`, `engine/src/share/core/fs_guard_backend.rs:252`) → `LocalBackend::stat` mit
    `symlink_metadata` (`storage/src/vfs/os/shared/local.rs:209-212`); die Größe ist `meta.len()` des Links selbst
    (`local.rs:41`).
  - `open_read` folgt dem Link (`local.rs:222-223`, „a link to a file is followed“), wenn das Ziel in der Freigabe liegt
    (`engine/src/share/os/shared/fs_host_policy.rs:80-108`).
  - Am Kandidaten der Runde 1 kopierte `cache.rs:128` ohne Längenvergleich; der Inhalt wurde angezeigt.
- Fehlerszenario: Mitglied L (Linux) hat im Arbeitsordner `src/config.rs` als symbolischen Link auf
  `../shared/config.rs` (Ziel 2000 Byte, Link 19 Byte = Länge des Zielpfads). Links sind geschützte Auslassungen des
  Abgleichs; die Datei gibt es daher nur auf L. Das Hauptgerät öffnet `project://Demo/@L/src/config.rs` (oder
  `project://Demo/src/config.rs`, wenn die eigene Fassung fehlt) → `io::copy` liefert 2000 Byte, `remote.size` ist 19
  → Fehler `InvalidData` „src/config.rs: 2000 von 19 Byte übertragen – die Übertragung brach ab oder die Datei hat
  sich geändert; erneut lesen.“ Jeder neue Versuch scheitert gleich. Unter Windows ist die Linkgröße nach
  `symlink_metadata` 0 (Annahme, siehe Abschnitt 8 Frage 4); dann scheitert jeder nichtleere verlinkte Inhalt mit
  „N von 0 Byte“. Kein Datenverlust; die Sicht ist nur lesend.
- Verlangte Änderung: In `cache.rs` den Längenvergleich nur anwenden, wenn `remote.is_symlink` falsch ist, und die
  Beschreibung bei einem Link mit der tatsächlich kopierten Länge schreiben (oder vor dem Abruf die Größe des
  Linkziels erfragen). Einen Fall „`remote.is_symlink = true` mit abweichender Länge wird gelesen“ zum Test in
  Zeile 7291 hinzufügen und die Zeile anpassen.

### Hinweise

**R12-N-01 (P2) – `interrupted()` meldet eine laufende Abgabe in kurzen Fenstern als unterbrochen.**
- Planabschnitt: C4 „Arbeitszustände“; A-49 (Grenze zu R4, das `submit_interrupted` anzeigt).
- Beleg:
  - `engine/src/project/os/shared/service.rs:283-292`: `interrupted` = Zustand `Submitting` und
    `run_lock::try_lock` gelingt.
  - `engine/src/project/os/shared/submit.rs:88-101` speichert `Submitting` unter der Store-Sperre; erst danach nimmt
    `:102-104` die Projektsperre (`with_project_lock(RUN_WAIT)`).
  - `engine/src/daemon/os/shared/job_project.rs:133-150` → `engine/src/project/os/shared/run_lock.rs:67-85`
    (`lock_wait`) versucht alle 200 ms (`RETRY`).
  - Nach den Läufen gibt `submit_hub` die Projektsperre frei, bevor `update_work` (`submit.rs:150`) den Endzustand
    schreibt.
- Fehlerszenario:
  - (a) Ein Fenster fragt `status_view` zwischen `submit.rs:101` und `:102` oder zwischen Sperrfreigabe und
    `submit.rs:150` ab → `submit_interrupted = true`, Warnung `SUBMIT_INTERRUPTED` und Knopf „Abgabe fortsetzen“ für
    eine Abfrage, obwohl die Abgabe läuft.
  - (b) Wartet die Abgabe auf die Projektsperre, weil ein Lauf des Dienstes sie hält, ist die Sperre nach diesem Lauf
    bis zu 200 ms frei, bevor `lock_wait` erneut versucht. Ein `se project status` oder das MCP-Werkzeug (`status_in`,
    resume = true, `service.rs:141-143`, `:294-305`) startet in diesem Fenster `submit_in` ein zweites Mal. Beide
    Abgaben führen nacheinander unter der Projektsperre alle Paare aus; den Endzustand schreibt die zuletzt fertige.
  - Datenverlust ist nicht erkannt. Annahme: ein zweites Ausführen der Paare wirkt wie ein weiterer Lauf.
- Empfehlung: Die Projektsperre vor dem Speichern von `Submitting` nehmen und bis nach `update_work` halten. Dabei die
  Sperrreihenfolge Projektsperre → Store-Sperre gegen `resolve` und `start` prüfen. Alternativ in `interrupted` eine
  Abgabe des eigenen Prozesses erkennen, z. B. über eine Prozessmarke im Arbeitszustand.

**R12-N-02 (P2) – Die Erkennung eines Arbeitsordners in `src` unterscheidet Groß/Klein, die Rücknahme auf faltenden
Paaren nicht.**
- Planabschnitt: C3 („nur außerhalb eines Ordners namens `src`“); Folge von R1-B-01.
- Beleg: `engine/src/project/core/rules.rs:179` (`part == "src"`); die Rücknahme `!**/src/**/<name>`
  (`rules.rs:186-188`) wird auf faltenden Paaren ohne Groß/Klein abgeglichen
  (`engine/src/daemon/os/shared/job.rs:233`, `checked_ignore_for(pair_key_policy(..).fold_case)`).
- Fehlerszenario: Ein Windows-Hauptgerät hat den Arbeitsordner `Src` und die Datei `Src/tools/bin/run.cmd`.
  - Im Setup des Arbeitsordners `Src` ist der relative Pfad `tools/bin/run.cmd`. `in_src` ist falsch, der eingebaute
    Ausschluss `bin` bleibt, und `!**/src/**/bin` trifft `tools/bin` nicht → die Datei wird nicht abgeglichen.
  - Derselbe Baum unter dem Arbeitsordner `.` (Pfad `Src/tools/bin/run.cmd`) wird über die faltende Rücknahme
    abgeglichen.
  - `status` nennt `tools/bin` als mehrdeutigen Ordner (gleiche Regel in `ambiguous.rs:57-61`); der Nutzer sieht die
    Lücke also.
- Empfehlung: `src` ohne Groß/Klein erkennen, wo das Paar faltet. `compile_in` bekommt dazu das Faltverhalten als
  Parameter oder vergleicht immer ohne Groß/Klein. Einen Fall `Src` in `rules_tests.rs` ergänzen.

**R12-N-03 (P2) – A-44 hat kein Laufzeitsignal; `status` nennt die Setups des unlesbaren Projekts als verwaist und
empfiehlt ihr Entfernen.**
- Planabschnitt: B7-03; A-44; Verlangte Änderung von R1-N-02 Nr. 2.
- Beleg:
  - `engine/src/project/os/shared/service.rs:90-110` (`list_in` zeigt nur `load.projects`).
  - `service.rs:235-238` übernimmt `cleanup::orphans` in die Warnungen.
  - `engine/src/project/os/shared/cleanup.rs:120-127`: der Bereich `!known.contains(id)` schließt das unlesbare
    Projekt ein.
  - `cleanup.rs:137-148` (`orphans_in`) gibt nur `removed_setups` und `removed_marks` weiter. Die Notiz
    „Projekteintrag … unlesbar … seine Setups gelten als verwaist“ (`cleanup.rs:164-170`) fällt dabei weg.
- Fehlerszenario: `<AD>/projects/<id>.conf` von Projekt B wird unlesbar (z. B. eine abgeschnittene Datei nach einem
  Stromausfall).
  - Die Arbeitsordner von B sind bei `Active` nicht gegen Schreibanfragen anderer Geräte geschützt.
  - `se project list` zeigt B nicht.
  - `se project status A` zeigt „Verwaistes Setup prj-… – `project cleanup` entfernt es.“ ohne Ursache.
  - Folgt der Nutzer dem Hinweis, entfernt `project cleanup` die Setups von B. Annahme nach dem Notiztext
    `cleanup.rs:168-170`; `remove_orphaned_setups` wurde nicht einzeln gelesen.
- Empfehlung: `orphans_in` gibt `report.notes` mit aus, und der Text nennt, dass die Arbeitsordner dieses Projekts
  ungeschützt sind. A-44 im Oberflächendokument (`project-sync.md:389`) um diese Meldung ergänzen.

**R12-N-04 (P2) – Das Oberflächendokument hat wieder veraltete Zeilenangaben und beschreibt drei neue Meldungen
nicht.**
- Planabschnitt: `AGENTS.md` „documentation hygiene“; Nachfolge von R1-B-10.
- Beleg (`docs/oberflaechen/project-sync.md`):
  - C1-5 (`:207`) nennt `connection.rs:33` `devices`, `:73` `connection`, `:94` `reach` und `:114`
    `location_reach`. Am Kandidaten stehen sie bei `:35`, `:124`, `:145` und `:165`.
  - C1-5 (`:207`) nennt außerdem `service.rs:183`; der Aufruf von `connection::devices` steht bei `service.rs:215`.
  - C3-6 (`:234`) nennt `rules.rs:82` und `:162-164`. `AMBIGUOUS_BUILD_NAMES` steht bei `rules.rs:85`, `compile_in`
    bei `:163-217`.
  - C3-13 (`:241`) nennt `service.rs:194-195`; der Aufruf von `ambiguous` steht bei `service.rs:231-232`.
  - Zeile 24 sagt nur „`..` wird abgelehnt“; dass `..` auch zwischen `\` abgelehnt wird (R1-B-05), fehlt.
  - Die Warnung bei mehreren angenommenen Kontakten einer Geräte-ID (R1-B-08, `connection.rs:85`) und die Fehlermeldung
    des Caches bei abweichender Länge (R1-B-04, `cache.rs:189-200`) kommen im Dokument nicht vor.
- Fehlerszenario: Ein Agent folgt `connection.rs:73` und landet nicht bei `connection`. Ein Nutzer, der die Warnung
  zu mehreren Kontakten oder „N von M Byte übertragen“ sieht, findet im Dokument keine Erklärung.
- Empfehlung: Verweise auf Symbolnamen statt Zeilen umstellen oder die Zeilen berichtigen. Die drei Meldungen in den
  Zeilen zu `project://` (`:24`) und `status` (`:123`) ergänzen.

**R12-N-05 (P2) – Begründungen der neuen Abweichungen sind lückenhaft oder ungenau (A-44, A-45, A-47, A-50, A-51).**
- Planabschnitt: Abweichungsregister `fortschritt.md` und „Grenzen aus Tor 2“.
- Beleg:
  - `docs/oberflaechen/project-sync.md:382` sagt „`fortschritt.md` führt sie mit Begründung“. A-45
    (`fortschritt.md:177`) und A-47 (`:180-181`) enden aber mit „dokumentiert“ ohne Grund. A-44 (`:175-176`) nennt
    einen Grund.
  - A-50 (`fortschritt.md:195-198`) begründet den fehlenden Drahtweg mit „für diesen Weg fehlt eine Vorrichtung eines
    Share-Hosts im Prozess“. `CopyPastePeerFixture` (`engine/src/share/core/copy_paste_task_fixture.rs:1`, `:20-60`)
    ist genau ein Paar authentifizierter Loopback-Knoten im Prozess, und N7-02 nennt es selbst. Die Suite setzt
    `SMART_EXPLORER_COPY_PASTE_TASK=1` (`native/test-project-sync-task.py:246-248`). Die Abweichung selbst ist
    zulässig, weil N7-02 den Weg „über `GuardedBackend` direkt“ erlaubt; nur die Begründung ist falsch.
  - A-51 (`project-sync.md:396`) sagt, ein Name, der „nur nach der Groß/Klein- oder Unicode-Faltung … gleich ist“,
    werde nicht erkannt. `near` vergleicht aber ohne Groß/Klein (`host_gate_target.rs:118-119` →
    `policy::within(.., true)`, `engine/src/project/core/policy.rs:105-124`, Unicode-`to_lowercase`). Nicht erkannt
    werden nur Bind-Mounts, Unterschiede der Unicode-Normalform (NFC/NFD) und Faltungen, die `to_lowercase` nicht
    abbildet (z. B. `ß`/`ss`).
- Folge: Ein Leser hält gewöhnliche Groß/Klein-Unterschiede (`SRC` gegen `src`) für ungeschützt. Bei A-45 und A-47
  fehlt die Abwägung, warum nicht behoben wurde.
- Empfehlung: A-45 und A-47 begründen. Für A-45 etwa: nur zusätzlicher Ausschluss, kein Löschen. Für A-47 etwa: der
  Grant-Zustand eines Mitglieds ist auf dem Hauptgerät nicht ohne Rückfrage lesbar, falls das der Grund ist. Den
  Grund von A-50 berichtigen und A-51 auf die drei tatsächlichen Fälle einengen.

**R12-N-06 (P2) – Die Verdrahtung der Regel je Arbeitsordner in den verwalteten Setups hat keinen eigenen Test.**
- Planabschnitt: C3; Behebung von R1-B-01.
- Beleg: `engine/src/project/os/shared/jobs.rs:84-92` kompiliert je Arbeitsordner mit `compile_in`. Der Test
  `project_managed_setups_follow_work_folders_members_and_rules` (`jobs.rs:252`, Zeile 7221) prüft für keinen
  Arbeitsordner in `src` die Rücknahme der Build-Namen. Die Tests in Zeile 7180 und 7276 prüfen `compile_in` und
  `ambiguous`, nicht `wanted`.
- Fehlerszenario: Eine spätere Änderung setzt in `wanted` wieder `compile` ein (Arbeitsordner `.`, `rules.rs:153-155`).
  R1-B-01 ist dann für alle verwalteten Setups zurück, ohne dass ein Test scheitert.
- Empfehlung: Im Test von Zeile 7221 einen Arbeitsordner `src` aufnehmen und prüfen, dass die Regeln des erzeugten
  Setups `bin` unter diesem Arbeitsordner zulassen; die Zeile anpassen.

**R12-N-07 (P2) – Der Test des Vorfilters für einen verlinkten Arbeitsordner besteht unter Windows ohne Link-Recht
ohne seine Kernaussage.**
- Planabschnitt: `AGENTS.md` „test register“ („an ordinary `cargo test` never fails or passes vacuously for want of
  that environment“); R1-N-01.
- Beleg:
  - `engine/src/share/core/fs_guard_gate_task_tests.rs:406-409` kehrt unter Windows zurück, wenn der Link nicht
    entsteht.
  - Der Link entsteht über `std::os::windows::fs::symlink_dir` (`engine/src/share/os/windows/fs_path_adapter.rs:113-116`),
    das ohne Recht scheitert.
  - Die Ablehnungen durch den Link und am Linkziel (`:411-413`) laufen dann nicht. Zeile 7282 behauptet sie ohne
    Einschränkung.
  - Dasselbe Muster besteht schon vor dieser Runde in `fs_host_policy_task_tests.rs` (`:60`, `:89`, `:94`).
- Fehlerszenario: Auf einem Windows-Entwicklungsrechner ohne Link-Recht meldet der Test „ok“. Ein Rückfall von
  `through_link` unter Windows bliebe dort unbemerkt; auf einem CI-Runner mit Link-Recht (Annahme) nicht.
- Empfehlung: Unter Windows eine Junction anlegen, die kein Recht braucht. Annahme: Rusts `FileType::is_symlink`
  meldet Junctions unter Windows als Link, sodass `through_link` sie erkennt. Alternativ den Fall als
  `#[ignore = "<Link-Recht>; Suite project-sync-task"]` führen.

## 3. Abweichungen des Bereichs

| Abweichung | Stand in Runde 2 | Bewertung |
|---|---|---|
| A-01, A-02, A-07, A-08, A-16, A-21, A-22, A-33 (Statusseite), A-34 (Seite der Freigabeprüfung), A-37 | inhaltlich unverändert gegenüber Runde 1 | Bewertung aus `vier-augen-umsetzung-review-r1.md` Abschnitt 3 gilt weiter. |
| A-32 (Sichtbarkeit mehrdeutiger Ordner) | jetzt je Arbeitsordner mit derselben Regel wie die Setups (`ambiguous.rs:57-61`) | Tragfähig. Groß/Klein-Lücke siehe R12-N-02. |
| A-36 (andere Mitglieder ohne eigenen Kontakt) | ergänzt um die Warnung bei mehreren Kontakten einer Geräte-ID (`connection.rs:85`, `service.rs:222`) | Tragfähig. Die Warnung fehlt im Dokument (R12-N-04). |
| A-44 | neu | Begründung tragfähig, Wirkung genannt; Laufzeitsignal fehlt (R12-N-03). |
| A-45 | neu | Wirkung genannt; Begründung fehlt (R12-N-05). |
| A-47 | neu | Wirkung genannt; Begründung fehlt (R12-N-05). |
| A-48 (Grenze zu R2) | `work.rs:71-75` (`freeze::needs_confirm` in der Schreibprüfung); Test `project_sync_task_hub_pair_confirms_only_under_its_current_lock_id` (Zeile 7295) | Begründung tragfähig, Wirkung genannt (`project-sync.md:393`). Inhalt des Tests gehört zu R2 und wurde hier nur auf Bezug und Registerzeile geprüft. |
| A-49 (Grenze zu R4) | `status_view`/`status_view_in` (`service.rs:149-156`) überspringen nur die Fortsetzung; `SUBMIT_INTERRUPTED` (`:137`) und `submit_interrupted` (`:81`, `:167-174`) bilden den Vertrag zu R4 | Vertrag stimmt. `status_view` schreibt weiter `note_quiet`, `work::confirm`, `ensure_own_state` des Mitglieds und `member_reply::poll`; das ist wie in Runde 1 für `status`. Fenster mit falscher Meldung siehe R12-N-01. |
| A-50 | neu | Abweichung zulässig nach N7-02; Begründung sachlich falsch (R12-N-05). |
| A-51 | neu | Abweichung tragfähig, weil der eigene Exportort über die aufgelöste Schreibweise erfasst wird. Der Wortlaut ist zu weit (R12-N-05). |

`Env.runner`/`with_runner` (`engine/src/project/os/shared/env.rs:26`, `:60-62`): Vorgabe `Runner::Cli` (`env.rs:40`,
`:55`). `with_runner` setzt den Runner der aufrufenden Oberfläche; Einstiege mit Runner-Parameter sind
`submit.rs:55` und `resolve.rs:90-93`. Keine Änderung bestehender Bedeutung gefunden.

## 4. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft er, was die Zeile behauptet? |
|---|---|---|
| `project_rules_keep_sources_named_like_build_output_inside_src` | 7180 | Ja (Arbeitsordner `src`, `native/src`, `native`; Projektregel `/bin` schlägt die Rücknahme). |
| `project_sync_task_status_names_ambiguous_build_folders_within_limits` | 7276 | Ja (Arbeitsordner `src` nennt nichts, Arbeitsordner `app` nennt `app/build` mit „mit `!/build` einschließen“). |
| `project_locator_parses_view_and_device_forms` | 7173 | Ja, einschließlich `..` hinter `\`. |
| `project_sync_task_view_refuses_parent_steps_with_backslash` | 7289 | Ja (`stat`, `open_read`, `list_dir`, `open_write`, `local_path_of`). |
| `project_sync_task_cache_sweep_spares_a_data_file_about_to_be_described` | 7290 | Ja. |
| `project_sync_task_cache_refuses_a_fetch_of_another_length` | 7291 | Ja. Ein Fall mit Link fehlt (R12-B-01). |
| `project_sync_task_status_overlapping_compares_normalized_work_folders` | 7292 | Ja. „Groß-/Kleinschreibung nur bei faltender Plattform“ ist als Parameter `fold` von `side_touches` nachgebildet (`service_tests.rs:43-46`), nicht über die echte Plattform. |
| `project_sync_task_status_warns_about_several_contacts_of_one_device` | 7293 | Ja. |
| `project_sync_task_signature_of_any_contact_of_the_sender_counts` | 7294 | Ja. |
| `project_sync_task_host_gate_nested_projects_whole_folder_and_spelling` | 7214 | Ja, einschließlich `absorb` und der aufsteigenden Schreibweise. |
| `project_sync_task_host_completed_operation_is_not_reported_frozen` | 7279 | Ja. |
| `project_sync_task_host_batch_holds_one_lock_per_project` | 7280 | Ja. |
| `project_sync_task_host_capabilities_unchanged_while_frozen` | 7281 | Ja. |
| `project_sync_task_host_prefilter_keeps_a_linked_work_folder` | 7282 | Unter Linux ja; unter Windows ohne Link-Recht nicht (R12-N-07). |
| `project_sync_task_range_stage_accepted_before_start_writes_no_further` | 7283 | Ja. |
| `project_sync_task_start_waits_for_the_host_lock_without_the_store_lock` | 7338 | Ja. Zeitspielraum etwa 0,5 s innerhalb einer Wartezeit von 1,5 s; auf einem überlasteten Runner knapp, aber nicht falsch. |
| `project_sync_task_start_reports_a_transfer_that_outlasts_its_host_wait` | 7339 | Ja. |
| `project_sync_task_host_gate_keeps_its_project_list_until_a_conf_file_changes` | 7340 | Ja. `#[ignore = "…; Suite project-sync-task"]`, Spalte Suite `project-sync-task`. |
| `project_sync_task_status_and_start_follow_the_own_service` | 7328 | Überwiegend ja. Die Zeile behauptet für „ohne oder mit veralteter host-gate.json“ sowohl „Zustand bleibt Idle“ als auch „status meldet STALE_GATE“. Der Test prüft beides nur für die fehlende Datei (`service_status_tests.rs:83-94`); für die veraltete Datei prüft er nur die Ablehnung von `start` (`:101`). `#[ignore]` mit Suite `project-sync-task`; Spalte Suite `project-sync-task`. |
| `project_sync_task_status_confirms_a_freed_pair_and_a_reader_keeps_it` | 7329 | Ja (M4-72: `pending` mit „Paarsperre“, nach Freigabe `Confirmed` durch `status`; M4-53: lesender Halter schließt die Probe aus, Paar bleibt `Confirmed`, Schreibprüfung erlaubt). |
| `project_sync_task_member_conflicts_keep_the_submitted_order` | 7278 | Überwiegend ja. Der Teil „start bindet nur Sitzungen mit project start“ wird über `bind_starting` direkt geprüft, nicht über `start`. |
| `project_sync_task_hub_pair_confirms_only_under_its_current_lock_id` | 7295 | Grenze zu R2: Zeile und Bezug vorhanden, Inhalt nicht im Einzelnen geprüft. |

Die Suite führt die ignorierten `project_sync_task_`-Tests über `stage_ignored` mit `--ignored --test-threads=1` aus
und findet sie selbst über `speed.list_tests(.., ignored=True)` (`native/test-project-sync-task.py:245-254`). Die
Zeilen 7328 und 7340 laufen damit in der Suite, die ihre Spalte nennt.

## 5. Projektregeln für die geänderten Dateien

- Schichtung: Kein Verweis auf `crate::project` in den Crates `core`, `storage` und `transfer` (`git grep` am
  Kandidaten).
- `core/` ohne Plattformcode: Die geänderten Dateien unter `core/` sind `engine/src/project/core/locator.rs`,
  `rules.rs`, `rules_tests.rs`, `work.rs` und `engine/src/share/core/fs_guard_backend.rs`, `fs_guard_extensions.rs`,
  `fs_guard_gate_task_tests.rs`, `fs_guard_hold.rs`, `server_stage_ranges.rs`, `server_stage_ranges_tests.rs`. Kein
  `cfg(windows)`, `cfg(unix)`, `target_os`, `std::os::`, `windows_sys` oder `winreg`. Die einzige Ausnahme ist
  `cfg!(windows)` im Test `fs_guard_gate_task_tests.rs:407` (siehe R12-N-07).
  `engine/src/connect/core/location_project.rs:16` ruft `crate::project::view_path`, das jetzt in
  `project/core/locator.rs:43` liegt statt in `project/os/shared/view.rs`.
- `unwrap`/`expect`/`panic!`: In den geänderten Produktionsdateien des Bereichs gibt es keine außerhalb von
  Testmodulen.
- Größe: Alle 53 geänderten Rust-Dateien unter `engine/src/project`, `engine/src/connect`, `engine/src/share`,
  `engine/src/masks`, `engine/src/mount/os/shared/host_session.rs` und `storage/src/vfs/core/scheme.rs` liegen unter
  500 Zeilen und 50 KiB. Die größten sind
  `share/core/fs_guard_backend.rs` (488 Zeilen, 17 237 Byte), `project/os/shared/cache.rs` (480 Zeilen,
  18 035 Byte), `project/os/shared/backend.rs` (465 Zeilen, 16 061 Byte), `project/core/work.rs` (460 Zeilen,
  16 275 Byte) und `share/core/server_stage_ranges.rs` (453 Zeilen, 16 566 Byte).
- Register: Jeder in Abschnitt 4 genannte Test hat eine Zeile. Dazu kommt der Beleg des Hauptagenten
  (`test-register.py`).

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- Bestehende Setups und ihre gespeicherte Bedeutung:
  - Nur verwaltete Setups `prj-…` werden je Arbeitsordner neu kompiliert (`jobs.rs:84-92`); Nutzer-Setups sind
    unberührt.
  - Ein verwaltetes Setup eines Arbeitsordners in `src` gleicht nach dem nächsten `apply` `target`, `build`, `bin`,
    `obj` und `dist` darunter ab. Das ist die verlangte Behebung von R1-B-01.
  - Bisher nur lokal liegende Dateien dort erscheinen auf der Gegenseite. Liegt auf beiden Seiten eine Datei mit
    anderem Inhalt, greift die übliche Behandlung „neu auf beiden Seiten“ des Abgleichs (Annahme, siehe Abschnitt 8
    Frage 3).
- Bisync-Walk und Basislinie: Im Bereich keine Änderung am Crate `transfer`. Der Watch-Filter prüft zuerst jeden
  Vorfahren (`transfer/src/watch/os/shared/service.rs:253-287`); die Regel in `src` vervielfacht keine Ereignisse.
- Wiederholungen: Der Längenfehler des Caches hinterlässt weder Beschreibung noch Datendatei (Test Zeile 7291); ein
  neuer Versuch ruft neu ab. Ausnahme: R12-B-01.
- Abbruch: Im Bereich unverändert. `resume_submit` (`service.rs:294-305`) läuft wie in Runde 1 mit eigenem, nie
  gesetztem Abbruch-Flag. Die Fenster umgehen das über `status_view` (A-49).
- Rechte: `write_ungated` und `destructive` (`fs_guard_backend.rs:64-76`) behalten Live-Recht und
  `TargetPolicy::write`/`destructive`; nur das Tor fehlt in den Nachprüfungen. Der Kinderlauf beim Löschen prüft jedes
  Kind weiter über `policy.write` (`engine/src/share/os/shared/fs_host_destructive.rs:39`, unverändert).
- Sicherungen und Konfliktkopien: Im Bereich nicht berührt.
- Plattformen:
  - Die Host-Sperre nutzt `File::lock_shared`/`try_lock` der Standardbibliothek: flock unter Linux und Android,
    `LockFileEx` unter Windows. `absorb` ist auf beiden korrekt (Abschnitt 1, R1-B-07).
  - Unter Windows fehlt dem Test aus Zeile 7282 ohne Link-Recht die Kernaussage (R12-N-07).
  - Unter Windows liefert ein verlinkter Inhalt über die Sicht immer den Längenfehler (R12-B-01).
- Datenverlust: In den geänderten Pfaden nicht gefunden.
- Sicherheit:
  - Die Ablehnung von `..` zwischen `\` schließt den Ausweg aus der Sicht unter Windows (R1-B-05).
  - R1-B-08 erweitert die Menge der Prüfschlüssel: Eine Datei gilt, wenn irgendein angenommener Kontakt mit der
    Geräte-ID des Absenders sie bestätigt.
  - Annahme: Die Geräte-ID eines Kontakts stammt aus seiner eigenen Präsenzmeldung
    (`engine/src/share/core/direct_relation.rs:459-461`) und ist nicht an den Schlüssel gebunden.
  - Folge: Ein vom Nutzer angenommener Kontakt, der die Geräte-ID von Mitglied X angibt, kann Projektdateien von X
    signieren.
  - Gegengewicht: Das setzt die Annahme dieses Kontakts durch den Nutzer voraus. `status` nennt beide Kontakte
    (`connection.rs:85`, `service.rs:222`). Die Sicht liest über den Ort des ersten Kontakts (`view.rs:151-153`).
  - Ob jeder Leseweg signierter Dateien den ersten Kontakt nutzt, ist nicht geprüft (Abschnitt 8 Frage 2). Kein neuer
    Befund.
- Nebenläufigkeit:
  - Sperrreihenfolge Host-Sperre gegen Store-Sperre: geprüft durch Zeile 7338.
  - Feger gegen Beschreibung: R1-B-03 behoben.
  - Falsch gemeldete Unterbrechung und doppelte Abgabe in kurzen Fenstern: R12-N-01.

## 7. Gelesene Dateien

Planung und Register:
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r1.md`
- `docs/plaene/2026-12-08-project-sync/fortschritt.md`
- `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md`
- `docs/plaene/2026-12-08-project-sync/vier-augen-plan-review-7.md` (Auflagen B7-01, B7-02, B7-03, N7-01, N7-02,
  N7-03)
- `docs/superpowers/plans/2026-09-25-android-apk/api.md` (durchsucht)
- `docs/oberflaechen/project-sync.md`
- `docs/tests/register.tsv`
- `AGENTS.md`
- `auftrag.md` und `plan.md` wurden in dieser Runde nicht erneut gelesen; die Planbezüge stammen aus dem Protokoll der
  Runde 1, aus `fortschritt.md` und aus `vier-augen-plan-review-7.md`.

Code am Kandidaten, unter `engine/src/project/`:
- `mod.rs`
- `os/mod.rs`, `os/linux_os.rs`, `os/windows.rs`
- `core/locator.rs`, `core/policy.rs`, `core/rules.rs`, `core/rules_tests.rs`, `core/work.rs`
- `os/shared/`: `ambiguous.rs`, `ambiguous_tests.rs`, `backend.rs`, `backend_read.rs`, `backend_tests.rs`, `cache.rs`,
  `cleanup.rs`, `connection.rs`, `connection_tests.rs`, `env.rs`, `host_gate.rs`, `host_gate_lock_tests.rs`,
  `host_gate_target.rs`, `host_gate_tests.rs`, `jobs.rs`, `member_reply.rs`, `member_reply_tests.rs`, `run_lock.rs`,
  `service.rs`, `service_status_tests.rs`, `service_tests.rs`, `share_keys.rs`, `signed_io.rs`, `signed_io_tests.rs`,
  `start.rs`, `store.rs`, `submit.rs`, `view.rs`, `work.rs`, `work_tests.rs`

Code am Kandidaten, unter `engine/src/share/`:
- `core/`: `backend.rs`, `copy_paste_task_fixture.rs`, `direct_relation.rs`, `fs.rs`, `fs_access.rs`,
  `fs_guard_backend.rs`, `fs_guard_extensions.rs`, `fs_guard_gate_task_tests.rs`, `fs_guard_hold.rs`, `server_fs.rs`,
  `server_stage_ranges.rs`, `server_stage_ranges_tests.rs`
- `os/shared/`: `fs_host_policy.rs`, `fs_host_destructive.rs`, `fs_host_policy_task_tests.rs`
- `os/windows/fs_path_adapter.rs`, `os/linux_os/fs_path_adapter.rs`

Code am Kandidaten, weitere Orte:
- `engine/src/connect/core/location_project.rs`
- `engine/src/mount/os/shared/host_session.rs`
- `engine/src/daemon/os/shared/job_project.rs`, `engine/src/daemon/os/shared/job.rs`
- `storage/src/vfs/core/scheme.rs`, `storage/src/vfs/os/shared/local.rs`
- `transfer/src/bisync/core/keep.rs`, `transfer/src/syncjobs/core/validation.rs`,
  `transfer/src/watch/os/shared/service.rs`
- `cli/src/cli/plugin/assets/SKILL.md`, `cli/src/cli/project_cli.rs`
- `gui/src/app/core/projects_ui.rs`
- `native/test-project-sync-task.py`

## 8. Offene Fragen

1. Behält der Share-Client `is_symlink` und `size` des Hosts auf dem ganzen Weg bei? Annahme ja, über die Umwandlung
   `FsMeta` → `VfsMeta` (`engine/src/share/core/fs.rs:443-458`). Hängt R12-B-01 daran: Ohne `is_symlink` muss die
   Behebung die Größe des Linkziels beim Host erfragen.
2. Ist die Geräte-ID eines Direktkontakts kryptografisch an seinen Schlüssel gebunden? Annahme nein
   (`direct_relation.rs:459-461`). Nutzen alle Lesewege signierter Projektdateien (`member.json`, signiertes
   `project.json`, Antwortdatei des Hauptgeräts) den Ort des ersten Kontakts? Belegt ist das nur für die Sicht
   (`view.rs:151-153`).
3. Erzeugt der Abgleich für die nach R1-B-01 neu einbezogenen Dateien unter `src/**/{target,build,bin,obj,dist}`, die
   auf beiden Seiten mit anderem Inhalt liegen, eine Konfliktkopie statt einer Überschreibung? Annahme ja (übliche
   Behandlung „neu auf beiden Seiten“); in dieser Runde nicht im Crate `transfer` nachgelesen.
4. Liefert `std::fs::symlink_metadata(..).len()` unter Windows für einen Datei-Link 0? Annahme ja; nicht am Code
   belegt. Ändert nur die Zahl in der Fehlermeldung von R12-B-01, nicht den Befund.
5. Wird ein Stufenrest einer Bereichsstufe auf dem Drahtweg entfernt, wenn der Client nach der Ablehnung durch das Tor
   abbricht? Im Prozess prüft das Zeile 7283 (`finish_stage` verwirft). Der Drahtweg ist A-50 und nicht geprüft.
