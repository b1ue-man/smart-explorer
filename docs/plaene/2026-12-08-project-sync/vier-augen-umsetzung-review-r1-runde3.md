# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R1, Runde 3

Urteil: approved

Offene Befunde des Bereichs R1: P0 = 0, P1 = 0, P2 = 6 (R12-N-07, R13-B-01, R13-N-01, R13-N-02, R13-N-03,
R13-N-04). Von den 9 Befunden der Runde 2 dieses Bereichs (R12-B-01, R12-N-01 bis R12-N-07, dazu R1-N-06 als A-47)
sind 7 behoben, R12-N-02 ist für das Szenario des Befunds behoben (Restfall als R13-N-02), R12-N-07 ist offen.
Runde 2 hatte aus Runde 1 keinen Befund offen gelassen.

## 0. Rahmen

- Rolle: unabhängiger Prüfer des Bereichs R1 (Engine-Kern, Projektdateien und Signaturen, Store, Cache, Sicht
  `project://`, Host-Tor und Freigabeprüfung, Mitgliedsstatus; Meilensteine M1, M2, M3), delegiert vom Hauptagenten.
- Arbeitsweise: Das MCP-Werkzeug `skill_message` gibt es in dieser Umgebung nicht (Werkzeugsuche nach
  `skill_message` ohne Treffer). Der Aufruf des Skills `arbeitsweise` wurde von den Berechtigungsregeln abgelehnt.
  Der Lader `adapter.mjs read` wurde nicht ausgeführt, weil keine eigene Lauf-ID vorliegt (Vorgabe des Auftrags).
- Kandidat: `main` bei `413c155691cf7b2df3b16dbe829353f96a85fe11` (lokal, nicht gepusht). Kandidat der Runde 2:
  `3837426b140fb1fcad2de7adbbc297a1a0631cc5`. Die 6 Commits dazwischen: `fffcc202`, `472cc7b6`, `0c6cf452` (Code),
  `23dd38b9`, `733d5434`, `413c1556` (Dokumentation).
- Belege des Hauptagenten (zitiert, nicht wiederholt): bei `0c6cf452` `cargo check --workspace --all-targets` mit
  Exit 0 und 0 Fehlern unter Linux und für `x86_64-pc-windows-gnu` (2026-12-08); die Commits nach `0c6cf452` ändern
  nur Dokumentation; `python3 native/test-register.py` meldet 7353 Tests, jeder registriert; rustfmt auf jede
  geänderte Rust-Datei angewandt. Kein Test ist gelaufen: die Remote-Suite `.github/workflows/project-sync-task.yml`
  lief nicht, weil der Kandidat nicht gepusht werden kann.
- Vorgehen: nur Lesen am Kandidaten (`git diff`, `git show`, `git log`, `git grep`, Dateien lesen); kein Build, kein
  Test, keine andere Datei geändert. Verhalten ist aus dem Code beurteilt.
- Zeilenangaben gelten für `413c1556`. Pfade ohne Präfix liegen unter `native/crates/`.

## 1. Befunde der Runde 2

| Befund (Schwere R2) | Ergebnis | Beleg bei `413c1556` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R12-B-01 (P2) Link eines anderen Geräts über die Sicht nie lesbar | behoben (`0c6cf452`) | `engine/src/project/os/shared/cache.rs:113` (kein Wiederverwenden bei `remote.is_symlink`), `:134` (Längenvergleich nur ohne Link), `:143` (Beschreibung mit der kopierten Länge). Der Share-Client behält `is_symlink` des Hosts: `engine/src/share/core/backend.rs:453-467` (`From<FsMeta> for VfsMeta`), `engine/src/share/core/wire.rs:255` (`FsMeta.is_symlink`); damit ist Frage 1 der Runde 2 beantwortet | `project_sync_task_cache_refuses_a_fetch_of_another_length` (`cache.rs:448-498`, Zeile 7291) | Behoben nach der ersten verlangten Variante. Ein Link wird bei jedem Lesen ganz abgerufen; die alte Datendatei geht dabei (`cache.rs:155-163`), es bleibt kein Rest. Die Sicht meldet in `stat`/`list` weiter die Größe des Links selbst; das verlangte der Befund nicht. |
| R12-N-01 (P2) laufende Abgabe kurz als unterbrochen gemeldet, doppelte Abgabe | behoben (`472cc7b6`) | `engine/src/project/os/shared/submit.rs:93-97` (Auftrag vor dem Warten gelesen), `:98-143` (alles unter `with_project_lock`), `:103` (`begin_hub`), `:141` (`finish_hub` unter der Sperre), `:182-217` (`begin_hub`: Prüfung der Auftragsnummer, `Submitting` und Entfernen der Marken unter der Store-Sperre), `:220-250` (`finish_hub`); einzige Stelle, die `Submitting` schreibt: `submit.rs:214`; `interrupted` `service.rs:284-292` | `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` (`submit_flow_tests.rs:413-467`, Zeile 7341) | Behoben: `Submitting` ohne Sperrhalter heißt jetzt immer „Prozess endete“, eine zweite Abgabe hinter der ersten wird abgelehnt. Sperrreihenfolge Projektsperre → Store-Sperre eingehalten (Abschnitt 6). Folgen: R13-B-01 (Beitritt während des Wartens), R13-N-01 (Fehlerklassen in `begin_hub`). |
| R12-N-02 (P2) `src` je Groß/Klein nur exakt erkannt | für das Szenario des Befunds behoben (`0c6cf452`); Restfall als R13-N-02 | `engine/src/project/core/rules.rs:170` (Parameter `fold`), `:183-189` (`in_src` mit `to_lowercase` bei `fold`); `engine/src/project/os/shared/jobs.rs:86`, `:90`; `engine/src/project/os/shared/ambiguous.rs:57`, `:60`; Plattformwert `engine/src/project/os/windows.rs:6-8` (`true`), `engine/src/project/os/linux_os.rs:7-9` (`false`, auch Android) | `project_rules_keep_sources_named_like_build_output_inside_src` (`rules_tests.rs:49-56`, Zeile 7180) | Ein Windows-Hauptgerät behandelt den Arbeitsordner `Src` jetzt wie `src`. Gefaltet wird nach der Plattform des Hauptgeräts, das Paar faltet aber auf jeder Plattform (R13-N-02). |
| R12-N-03 (P2) A-44 ohne Laufzeitsignal | behoben (`0c6cf452`, Doku `23dd38b9`) | `engine/src/project/os/shared/cleanup.rs:175` (unlesbare Einträge zuerst in `orphans_in`), `:182-187` (`unreadable_entry`: „seine Arbeitsordner sind ungeschützt … vor `project cleanup` reparieren“), `:203-209`; `engine/src/project/os/shared/cleanup_setups.rs:66-72` (Zusatz „, Projekteintrag unlesbar“ an seinen Setups), `:165-167` (an seinen Job-Zuständen) | `project_sync_task_status_names_an_unreadable_project_entry_unprotected` (`cleanup_tests.rs:171-226`, Zeile 7343) | Behoben, wie verlangt. Lücken des Signals: R13-N-03 (Laufmeldung rät zu `cleanup`; ohne lesbares Projekt nennt keine Oberfläche den Eintrag vorher). Der Test prüft den Rat „reparieren“ nicht (Abschnitt 4). |
| R12-N-04 (P2) Oberflächendokument: Zeilen veraltet, drei Meldungen fehlen | behoben (Doku `23dd38b9`, `413c1556`) | `docs/oberflaechen/project-sync.md:24` (`..` zwischen Rückstrichen), `:26` (Längenfehler mit Wortlaut, Link), `:123` (Warnung bei mehreren Kontakten mit Wortlaut); nachgeprüft: alle Zeilenangaben der Zeilen `:24`, `:26`, `:117`, `:123`, `:132`, C1-5 (`:207`), C3-6 (`:234`), C3-13 (`:241`), C3-14 (`:242`) treffen das genannte Symbol | kein Test (Dokument) | Behoben. Neue Ungenauigkeiten: R13-N-04. |
| R12-N-05 (P2) Begründungen von A-44, A-45, A-47, A-50, A-51 | behoben (`0c6cf452`, Doku `23dd38b9`) | A-45 begründet: `docs/plaene/2026-12-08-project-sync/fortschritt.md:193-198`; A-47 behoben statt dokumentiert: `fortschritt.md:201-204`; A-50 berichtigt: `fortschritt.md:228-236`, `docs/oberflaechen/project-sync.md:395`; A-51 auf drei Fälle eingegrenzt: `fortschritt.md:237-244`, `project-sync.md:396` | A-50: `project_sync_task_wire_range_stage_accepted_before_start_writes_no_further` (Zeile 7344), `project_sync_task_wire_capabilities_unchanged_while_frozen` (Zeile 7345) | Behoben. Bewertung je Abweichung in Abschnitt 3. |
| R12-N-06 (P2) Verdrahtung der Regel je Arbeitsordner ohne Test | behoben (`0c6cf452`) | `engine/src/project/os/shared/jobs.rs:293-310` | `project_managed_setups_follow_work_folders_members_and_rules` (Zeile 7221) | Behoben: das Setup des Arbeitsordners `src` lässt `bin` und `tools/target` zu, das von `docs` schließt `bin` aus. Ein Rückfall auf `compile` in `wanted` ließe `!decides(job, "bin")` scheitern. |
| R12-N-07 (P2) Link-Test des Vorfilters ohne Kernaussage unter Windows ohne Link-Recht | offen (teilweise behoben, `0c6cf452`) | `engine/src/share/core/fs_guard_gate_task_tests.rs:414-427`: ohne Link-Recht (Fehler 1314) meldet der Test die ungeprüften Fälle auf stderr und kehrt mit „ok“ zurück; jeder andere Fehler lässt ihn scheitern (`:419-422`) | Zeile 7282 (nennt die Grenze) | Die Registerzeile ist jetzt ehrlich, und ein anderer Fehler fällt auf. Der Test besteht aber weiter ohne seine Kernaussage, wo das Link-Recht fehlt; `AGENTS.md` „test register“: „an ordinary `cargo test` never fails or passes vacuously for want of that environment“. Weder die verlangte Junction noch `#[ignore]` sind umgesetzt. Ein Muster für eine Junction ohne Recht gibt es im selben Crate: `engine/src/share/os/shared/fs_vault_task_tests.rs:120-140` (`mklink /J`). Verlangte Änderung unverändert: Junction über den Windows-Adapter anlegen (Annahme: Rusts `FileType::is_symlink` meldet eine Junction als Link, so dass `through_link` sie erkennt) oder den Link-Teil als eigenen Test mit `#[ignore = "<Link-Recht>; Suite project-sync-task"]` führen. Annahme: der Windows-Runner der Suite hat das Link-Recht, dort prüft der Test vollständig. |
| R1-N-06 (P2, Runde 1; A-47) Hauptgerät meldet fehlenden Zugang eines Mitglieds nicht | behoben (`0c6cf452`) | `engine/src/project/os/shared/share_check.rs:176-188` (`check_hub_in` ruft `member_gaps` je Mitglied, nur wenn eine Freigabe den Projektordner enthält), `:258-282` (`member_gaps`: kein Grant, gesperrt, neu zu bestätigen, ohne Sicht; je mit Folge `MEMBER_EFFECT` `:47-48`), `:286-296` (`grant_of`, gleiche Wahl wie vorher in `hub_gaps`) | `project_sync_task_hub_warns_about_members_without_access` (`share_check_tests.rs:240-299`, Zeile 7354) | Behoben. Die Warnungen stehen nur in `warnings`, nicht in `missing`; `connection` (`connection.rs:165-171`) und der Takt des Mitglieds (`tick.rs:298`, nur `check_member`) ändern ihr Verhalten nicht. |
| R2-B-02 Rest (Grenze zu R2, im Auftrag diesem Bereich zugewiesen) | behoben (`0c6cf452`) | `engine/src/project/os/shared/connection.rs:128-150` (`local_locations`: jeder Mitgliedsort ohne `://`), Aufruf `service.rs:227`; nur auf dem Hauptgerät (`connection.rs:129-131`) | `project_sync_task_status_warns_about_a_member_location_past_its_share_host` (Zeile 7348) | Behoben. Die Unterscheidung stimmt mit den angenommenen Orten überein: `members_place.rs` `spot` nimmt nur `share://direct/…` oder einen absoluten Pfad ohne `://` an. |

R22-N-02 (Befund von R2, hier nur die Seite von R1): `cleanup_setups.rs:97-145` entfernt Job-Zustände nur im Bereich
`scope`; ein Zustand einer Kennung, deren Projekteintrag unlesbar ist, trägt „Projekteintrag unlesbar“
(`cleanup_setups.rs:165-166`) und geht bei `project cleanup` wie die Setups dieses Eintrags; ein Zustand eines
Projekts, das dieses Gerät nicht kennt, fällt unter `scope("")` und steht damit in `status` jedes Projekts
(`cleanup.rs:144`). Kein Befund auf der Seite von R1.

## 2. Neue Befunde

### Defekte

**R13-B-01 (P2) – Während `submit` des Hauptgeräts auf die Projektsperre wartet, tritt ein `start` dem Auftrag bei,
den diese Abgabe gleich beendet.**
- Planabschnitt: C4 „Arbeitszustände“ (`Submitting`: „die Abgabe läuft“, `start` dann abgelehnt); Folge der
  Behebung von R12-N-01 (`472cc7b6`); `AGENTS.md` „preserve existing behavior“.
- Beleg:
  - `engine/src/project/os/shared/submit.rs:93-97` liest den Auftrag, `:98-102` wartet bis 600 s auf die
    Projektsperre (`requests::RUN_WAIT`); `Submitting` speichert erst `begin_hub` unter der Sperre (`:214`).
    Während des Wartens bleibt der Zustand `Active`.
  - `engine/src/project/core/policy.rs:216-223` (`check_start`) lehnt nur `Submitted` und `Submitting` ab.
  - `engine/src/project/os/shared/start.rs:197` (`check_start`), `:201` (`joined`), `:219` (`bind_starting(seq)`),
    `:224` (`set_hub_marks`): ein `start` in `Active` tritt bei und bindet die Sitzung an die laufende Nummer.
  - `begin_hub` (`submit.rs:187-191`) nimmt `Active { seq }` mit der erwarteten Nummer an und gibt ab.
  - Bei `3837426b` speicherte `submit_hub` `Submitting` vor dem Warten; ein `start` in diesem Fenster wurde mit
    „Abgabe läuft noch – Ergebnis abwarten (`project status`).“ abgelehnt.
- Fehlerszenario: Hauptgerät in `Active { seq: 5 }`. Ein Lauf eines verwalteten Setups, der vor dem `start` begann,
  hält noch die Projektsperre. Agent A ruft `project submit`; die Abgabe wartet. Agent B (andere Sitzung, MCP) ruft
  `project start` → „Auftrag läuft bereits – beigetreten“, seine Sitzung ist an Auftrag 5 gebunden. Die Sperre wird
  frei, die Abgabe beendet Auftrag 5 → `Idle` (oder `Conflicts`). B arbeitet weiter in der Annahme eines laufenden
  Auftrags; seine Arbeitsordner sind nicht mehr eingefroren, die Echtzeit-Setups gleichen wieder ab. Bei `Conflicts`
  hält der Stop-Hook B wegen Konflikten einer Abgabe, die B nicht gemacht hat. Kein Datenverlust erkannt
  (Annahme: Änderungen auf beiden Seiten enden über `ConflictMode::FileLevel` als Konflikt, nicht als Überschreiben).
  Das Fenster dauert so lange, wie ein anderer Halter die Projektsperre hält (bis 600 s); vor `472cc7b6` war es nur
  der Augenblick zwischen Lesen und Speichern.
- Verlangte Änderung: Entweder eine wartende Abgabe sichtbar machen (z. B. unter der Store-Sperre vor dem Warten
  einen Vermerk „Abgabe angefordert“ mit Nummer in der Arbeitsdatei speichern, den `check_start` wie `Submitting`
  ablehnt und `begin_hub`/`finish_hub` sowie ein Prozessende wieder aufheben), oder das Verhalten als Abweichung
  führen: Zeile `submit` auf dem Hauptgerät (`docs/oberflaechen/project-sync.md:117`) und C4 nennen, dass der
  Zustand während des Wartens `Active` bleibt und ein `start` dann dem Auftrag beitritt, den diese Abgabe beendet;
  Werkzeugbeschreibung und Skill raten, nach `start` den Zustand mit `status` zu lesen.

### Hinweise

**R13-N-01 (P2) – `begin_hub` meldet Fehler nach dem Speichern von `Submitting` als „abgelehnt“ und nennt eine
unterbrochene Abgabe „läuft gerade“.**
- Planabschnitt: C4 „Arbeitszustände“ (Fortsetzung einer unterbrochenen Abgabe); R12-N-01.
- Beleg:
  - `submit.rs:103`: jeder Fehler von `begin_hub` wird `Stop::Refused`; `:147` gibt ihn ohne den Zusatz
    „– Abgabe erneut aufrufen (`project submit`)“ zurück.
  - `submit.rs:172-177`: laut Kommentar deckt `Stop::Failed` auch „while saving it“; `:215`
    (`set_work_file_locked`) und `:216` (`clear_hub_marks`, nach dem Speichern von `Submitting`) enden aber als
    `Refused`.
  - `submit.rs:197-199`: `Submitting` mit anderer oder ohne erwartete Nummer → „Abgabe läuft noch … Ein anderer
    Vorgang gibt gerade ab.“ Unter der gehaltenen Projektsperre kann keine andere Abgabe laufen, weil nur
    `submit.rs:214` `Submitting` schreibt und zwar unter dieser Sperre; der Zustand stammt dann von einem beendeten
    Prozess.
- Fehlerszenario: `freeze::clear_hub_marks` scheitert an einer Marke unter `<AD>/project-frozen/` (z. B. Zugriff
  verweigert). Der Zustand ist `Submitting`, die Sperre wird frei, der Aufrufer bekommt nur den Markenfehler ohne den
  Rat zum erneuten Aufruf. `status` (CLI, MCP) setzt die Abgabe fort, die Fenster zeigen „Abgabe fortsetzen“; kein
  Datenverlust.
- Empfehlung: `begin_hub` gibt `Result<(), Stop>` zurück; Fehler aus `:215` und `:216` werden `Stop::Failed`. Den
  Text in `:198` auf „Eine unterbrochene Abgabe liegt vor – `project status` setzt sie fort.“ ändern oder die
  unterbrochene Abgabe fortsetzen.

**R13-N-02 (P2) – Die Erkennung von `src` faltet nach der Plattform des Hauptgeräts, die verwalteten Paare falten
auf jeder Plattform; Statusanzeige und Paar vergleichen Groß/Klein verschieden.**
- Planabschnitt: C3 („nur außerhalb eines Ordners namens `src`“, „Sichtbarkeit“); A-32; Rest von R12-N-02.
- Beleg:
  - Das Paar faltet: `engine/src/daemon/os/shared/job.rs:232-233` (`checked_ignore_for(pair_key_policy(..).fold_case)`),
    `transfer/src/bisync/os/shared/orchestration.rs:89-94`, `transfer/src/bisync/core/keys.rs:158-162` (faltet,
    wenn eine Seite nicht `case_sensitive_paths` meldet). Vorgabe `false` in `storage/src/vfs/core/core.rs:312-314`;
    weder `LocalBackend` noch der Share-Client überschreiben sie (`git grep "fn case_sensitive_paths"` am Kandidaten
    ohne Treffer in `storage/src/vfs/os/shared/local.rs` und `engine/src/share/core/backend.rs`). Jedes verwaltete
    Paar (Hauptgerät lokal ↔ `share://direct/…` oder lokaler Ort) faltet damit.
  - `in_src` faltet nur mit `platform::fold_case()`, also nur unter Windows (`jobs.rs:86`, `rules.rs:183-189`,
    `linux_os.rs:7-9`).
  - `ProjectRules::from_setup` gleicht ohne Faltung ab (`rules.rs:230-235`, `compile_lists(.., false)`); `ambiguous`
    entscheidet damit (`ambiguous.rs:88`). Der Kommentar `rules.rs:105-107` („so the view and the sync agree“)
    trifft für Groß/Klein nicht zu.
- Fehlerszenario:
  - (a) Linux- oder Android-Hauptgerät, Arbeitsordner `Src` mit `Src/tools/bin/run.sh`: Im Setup von `Src` ist der
    Pfad `tools/bin`; `in_src` ist falsch, `bin` bleibt ausgeschlossen. Derselbe Baum unter dem Arbeitsordner `.`
    wird über die gefaltete Rücknahme `!**/src/**/bin` abgeglichen. Das ist das Szenario von R12-N-02 auf einem
    Nicht-Windows-Hauptgerät.
  - (b) Jedes Hauptgerät, Arbeitsordner `.` mit `Src/tools/bin`: Das Paar gleicht `Src/tools/bin` ab (gefaltet),
    `status` nennt es aber als ausgeschlossen „Src/tools/bin – mit `!Src/tools/bin` einschließen“ (ungefaltet).
  - Kein Datenverlust; Folge ist ein fehlender bzw. ein unnötig empfohlener Abgleich.
- Empfehlung: Für Projekt-Setups `src` immer ohne Groß/Klein erkennen (`compile_in(.., true)` in `wanted` und
  `ambiguous`) und `ambiguous` mit gefaltetem Abgleich entscheiden lassen, wie das Paar; alternativ C3-6 und A-32 um
  diese Grenze ergänzen. In `docs/oberflaechen/project-sync.md` C3-6 (`:234`) die Regel für `Src`/`SRC` nennen,
  die der Code seit `0c6cf452` hat.

**R13-N-03 (P2) – Das Laufzeitsignal von A-44 fehlt, wo es am nötigsten ist: die Laufmeldung rät zu
`project cleanup`, und ohne lesbares Projekt nennt keine Oberfläche den unlesbaren Eintrag.**
- Planabschnitt: B7-03; A-44; Folge der Behebung von R12-N-03 (Rat „vor `project cleanup` reparieren“).
- Beleg:
  - `engine/src/daemon/os/shared/job_project.rs:327-335`: jeder Fehler von `read_record`, auch ein unlesbarer
    Eintrag (`store.rs:179-188`), ergibt „Projekt nicht mehr auf diesem Gerät – Setup verwaist (`project cleanup`)“.
  - `engine/src/project/os/shared/service.rs:90-113` (`list_in`) zeigt nur `load.projects`, unlesbare Einträge
    (`store.rs:106-108`, `load.broken`) nicht.
  - Der neue Hinweis steht nur in `status` eines lesbaren Projekts (`cleanup.rs:160-180` über `service.rs:236`) und
    in der Ausgabe von `project cleanup` nach dem Entfernen (`cli/src/cli/project_cli_output.rs:170-174`).
- Fehlerszenario: Ein Hauptgerät hat genau ein Projekt; `<AD>/projects/<id>.conf` ist nach einem Stromausfall
  abgeschnitten. `se project list` ist leer, `se project status <Name>` findet das Projekt nicht. Das Protokoll der
  verwalteten Setups zeigt „Projekt nicht mehr auf diesem Gerät – Setup verwaist (`project cleanup`)“. Der Nutzer
  folgt dem Rat; `project cleanup` entfernt die Setups und nennt erst danach „Soll das Projekt bleiben, den Eintrag
  vor `project cleanup` reparieren“. Die Arbeitsordner sind währenddessen ungeschützt (A-44). Annahme: Nach der
  Reparatur legt der Takt die Setups mit denselben Kennungen neu an; `remove_managed`
  (`transfer/src/syncjobs/os/shared/persistence.rs:318-333`) entfernt Setup-Datei, Tresor-Eintrag, offene
  Basislinien-Migration und Job-Zustand, nicht nachgelesen ist, ob die Basislinie des Paars bleibt.
- Empfehlung: In `job_project.rs` einen unlesbaren Eintrag von einem fehlenden unterscheiden und dann den Text von
  A-44 ohne Rat zu `cleanup` melden; `list` (und die Fehlermeldung von `find` für einen unbekannten Namen) nennt
  unlesbare Einträge mit demselben Text.

**R13-N-04 (P2) – Vier Ungenauigkeiten in Dokument und Register zu A-22, A-44, A-47 und `cleanup`.**
- Planabschnitt: `AGENTS.md` „documentation hygiene“, „test register“; Nachfolge von R12-N-04.
- Beleg und Fehlerszenario:
  - (a) `docs/oberflaechen/project-sync.md:354` (A-22) und `:392` (A-47) sagen, das Hauptgerät warne „in `status`,
    `add_member` und `join`“. `join` läuft auf dem Mitglied und ruft `check_member`
    (`engine/src/project/os/shared/members_join.rs:158`); `check_hub` rufen nur `add_member` (`:296`) und `status`
    (`service.rs:310`). Ein Agent sucht die Warnung im Ergebnis von `join` und findet sie nicht.
  - (b) A-44 (`project-sync.md:389`, `fortschritt.md:191`) sagt, `status` und `project cleanup` nennten den Eintrag
    „zuerst“. In `status` stehen die Funde von `orphans` hinter den übrigen Warnungen (`service.rs:236` nach
    `:162-233`); `se project cleanup` gibt entfernte Setups und Marken vor den Hinweisen aus
    (`project_cli_output.rs:172-174`). „Zuerst“ gilt nur innerhalb der Aufräum-Funde.
  - (c) Die Zeile `cleanup` (`project-sync.md:132`) nennt nicht, dass `cleanup` jetzt Job-Zustände ohne Setup
    entfernt (`cleanup_setups.rs:97-145`, Hinweis „Job-Zustand ohne Setup entfernt: …“ `cleanup.rs:154`); nur A-43
    und die Zeile `status` nennen es.
  - (d) Registerzeile 7343 behauptet „mit … dem Rat, ihn vor `project cleanup` zu reparieren“; der Test prüft nur
    `starts_with("Projekteintrag <id>.conf unlesbar")` und „Arbeitsordner sind ungeschützt“
    (`cleanup_tests.rs:195-199`).
- Empfehlung: (a) „und `join`“ streichen; (b) „zuerst unter den Aufräum-Funden“ schreiben bzw. die Reihenfolge der
  CLI-Ausgabe nennen; (c) Zeile `cleanup` ergänzen; (d) im Test `contains("vor `project cleanup` reparieren")`
  prüfen oder die Zeile kürzen.

## 3. Abweichungen des Bereichs

| Abweichung | Stand in Runde 3 | Bewertung |
|---|---|---|
| A-22 (Leser nur bei Freigaben mit dem ganzen Projektordner) | ergänzt um die Warnungen je Mitglied (A-47) | Begründung unverändert tragfähig; Wirkung genannt. Ort `join` falsch genannt (R13-N-04 a). |
| A-39 (Mitgliedsort als lokaler Pfad) | ergänzt um die Warnung in `status` des Hauptgeräts (`connection.rs:128-150`), Wortlaut in `project-sync.md:384` | Begründung tragfähig (Tests und direkt erreichbare Laufwerke brauchen `Spot::Local`); Wirkung und Abhilfe für Nutzer und Agenten genannt. Der Wortlaut im Dokument stimmt mit dem Code überein (ohne Bezeichnung steht nur die Geräte-ID, `connection.rs:139-143`). |
| A-44 (unlesbarer Projekteintrag) | Laufzeitsignal in `status` und `cleanup` | Begründung tragfähig (Ordner aus kaputter Datei nicht bestimmbar); Wirkung genannt. Lücken R13-N-03, Wortlaut „zuerst“ R13-N-04 b. |
| A-45 (abschließender `/`, eingebaute Ordnernamen treffen Dateien) | begründet (`fortschritt.md:193-198`) | Tragfähig: nur zusätzlicher Ausschluss, nichts gelöscht oder überschrieben, `!<name>` nimmt zurück; die ungeprüften Punkte (ältere se-Fassung ohne `keep=`, `KeepRules::host_regexes`) sind als ungeprüft benannt. |
| A-47 (Zugang der Mitglieder) | behoben (`share_check.rs:258-282`) | Wirkung und nächster Schritt in jeder Warnung; dass die Spalte „verbunden“ unberührt bleibt, ist im Dokument genannt (`project-sync.md:392`). Ort `join` falsch genannt (R13-N-04 a). |
| A-50 (Drahtweg des Host-Tors) | Begründung berichtigt, zwei Drahttests (`engine/src/share/core/fs_guard_gate_wire_tests.rs`, Deklaration `engine/src/share/mod.rs:545-547`) | Tragfähig: der Host antwortet auf eigenen Fäden, sein Tor liest die Projektliste des Prozesses (`engine/src/project/os/shared/host_gate.rs:133-140`, Arbeitszustand je Prüfung frisch gelesen `:228-231`). Die Tests tragen ihr Projekt dort ein, räumen es beim Drop aus (`fs_guard_gate_wire_tests.rs:45-49`) und laufen nur in der Suite, je allein (`native/test-project-sync-task.py:266-284`, App-Daten isoliert `:288-292`). Grenze „kein Test über zwei getrennte Geräte“ genannt. |
| A-51 (Vorfilter des Host-Tors) | auf drei Fälle eingegrenzt | Tragfähig für den Vergleich ohne Groß/Klein (`host_gate_target.rs:114-128`). „Genau drei Fälle“ setzt voraus, dass der wirksame Pfad aufgelöst ist (Annahme aus Runde 2, in dieser Runde nicht erneut geprüft, Abschnitt 8 Frage 3). |

## 4. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft er, was die Zeile behauptet? |
|---|---|---|
| `project_rules_keep_sources_named_like_build_output_inside_src` | 7180 | Ja (`Src` und `native/SRC` mit Faltung, `Src` ohne Faltung, `node_modules` bleibt). |
| `project_managed_setups_follow_work_folders_members_and_rules` | 7221 | Ja. `decides` gleicht ungefaltet ab (`jobs.rs:296-305`), das Paar gefaltet (R13-N-02); für die geprüften Kleinbuchstaben-Pfade gleichwertig. |
| `project_sync_task_cache_refuses_a_fetch_of_another_length` | 7291 | Ja (Link mit Größe 19, Ziel 2000 Byte, zweimal ganz gelesen, jedes Mal neu abgerufen: `fetches` 3). |
| `project_sync_task_host_prefilter_keeps_a_linked_work_folder` | 7282 | Ja, einschließlich der genannten Windows-Grenze; die Grenze selbst verletzt die Regel aus `AGENTS.md` (R12-N-07). |
| `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` | 7341 | Ja. Die Ablehnungsfälle ruft der Test über `begin_hub` direkt, ohne gehaltene Projektsperre; dass die Prüfung unter der Sperre läuft, zeigt nur der Teil mit `try_lock` und wartender Abgabe (Zustand bleibt `Active`, kein `submit_interrupted`, danach `Ran` und `Idle`). Der Zweig `Submitting` mit fremder Nummer ist ungeprüft; die Zeile behauptet ihn nicht. |
| `project_sync_task_cleanup_removes_job_states_without_setup` | 7342 | Ja (Grenze zu R2). R1-Seite: der Bereich `scope` schützt den Zustand eines Projekts außerhalb (`other`), der Zustand eines gespeicherten Setups bleibt; den Zusatz „Projekteintrag unlesbar“ an Job-Zuständen prüft er nicht, die Zeile behauptet ihn nicht. |
| `project_sync_task_status_names_an_unreadable_project_entry_unprotected` | 7343 | Überwiegend. Der Rat „vor `project cleanup` reparieren“ wird nicht geprüft (R13-N-04 d). |
| `project_sync_task_wire_range_stage_accepted_before_start_writes_no_further` | 7344 | Ja. `#[ignore = "…; Suite project-sync-task"]` (`fs_guard_gate_wire_tests.rs:128`), Spalte Suite `project-sync-task`. |
| `project_sync_task_wire_capabilities_unchanged_while_frozen` | 7345 | Ja. `#[ignore = "…; Suite project-sync-task"]` (`:155`), Spalte Suite `project-sync-task`. |
| `project_sync_task_status_warns_about_a_member_location_past_its_share_host` | 7348 | Ja (Hauptgerät warnt mit Name, Geräte-ID, Ort, „nur neue Läufe“; Mitglied nicht; UNC und Netzlaufwerk ja, `share://direct/…` nein). |
| `project_sync_task_hub_warns_about_members_without_access` | 7354 | Ja (vier Mitglieder mit Lücke je einmal, `MEMBER_EFFECT` viermal, Mitglied mit Zugang nicht, ohne Freigabe nur `missing`). |
| `project_sync_task_status_and_start_follow_the_own_service` | 7327 | Ja; der Mangel aus Runde 2 ist behoben: für die veraltete `host-gate.json` prüft der Test jetzt auch `Idle` und `STALE_GATE` in `status` (`service_status_tests.rs:101-111`). |

## 5. Projektregeln für die geänderten Dateien

- Schichtung: Kein Verweis auf `crate::project` in den Crates `core`, `storage` und `transfer` (`git grep` am
  Kandidaten ohne Treffer). `cleanup_setups.rs` nutzt `crate::syncjobs` (Crate `transfer`, tiefer) – zulässig.
- `core/` ohne Plattformcode: `engine/src/project/core/rules.rs` bekommt die Faltung als Parameter `fold`, die
  Plattform entscheidet in `project/os/{windows,linux_os}.rs`. In `rules.rs`, `rules_tests.rs` und
  `engine/src/share/core/fs_guard_gate_wire_tests.rs` kein `cfg(windows)`, `cfg(unix)`, `target_os`, `std::os::`,
  `windows_sys` oder `winreg`. Einzige Stelle bleibt `cfg!(windows)` im Test `fs_guard_gate_task_tests.rs:420`.
- `unwrap`/`expect`/`panic!`: In den Diffs der Produktionsdateien `cache.rs`, `rules.rs`, `jobs.rs`, `ambiguous.rs`,
  `cleanup.rs`, `cleanup_setups.rs`, `share_check.rs`, `connection.rs`, `service.rs`, `submit.rs` keine neue Stelle
  außerhalb von Testmodulen (die Treffer in `cache.rs` und `jobs.rs` liegen in `mod tests`).
- Größe (Zeilen, Byte): `cleanup.rs` 492 / 18 620, `share_check.rs` 484 / 19 622, `cache.rs` 499 / 18 908,
  `submit_flow_tests.rs` 467 / 18 024, `fs_guard_gate_task_tests.rs` 432 / 16 648, `submit.rs` 381 / 13 640,
  `service.rs` 374 / 13 664, `jobs.rs` 322 / 12 936, `share_check_tests.rs` 299 / 11 681, `rules.rs` 262 / 9 362,
  `service_status_tests.rs` 234 / 8 691, `cleanup_tests.rs` 226 / 8 339, `connection.rs` 218 / 8 448,
  `cleanup_setups.rs` 175 / 6 893, `fs_guard_gate_wire_tests.rs` 174 / 6 932, `rules_tests.rs` 153 / 5 861,
  `ambiguous.rs` 127 / 4 847 – alle unter 500 Zeilen und 50 KiB. `cache.rs` (499) und `cleanup.rs` (492) liegen
  knapp darunter; die nächste Ergänzung verlangt eine Auslagerung. `engine/src/share/mod.rs` hat 623 Zeilen
  (bestehende Überschreitung); die Runde fügt nur die dreizeilige Testmodul-Deklaration `:545-547` hinzu, keinen
  Code.
- Register: Jeder Test aus Abschnitt 4 hat eine Zeile; dazu der Beleg des Hauptagenten (`test-register.py`).

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- Bestehende Setups und ihre gespeicherte Bedeutung:
  - Nur verwaltete Setups `prj-…` ändern sich. Auf einem Windows-Hauptgerät erhält ein Arbeitsordner mit einem
    Pfadteil `Src`/`SRC` beim nächsten `apply` die Rücknahmen `!<name>`/`!**/<name>` statt `!**/src/**/<name>`; die
    Build-Namen darunter werden dann abgeglichen (verlangte Behebung von R12-N-02). Nutzer-Setups sind unberührt.
  - `cleanup` entfernt jetzt Job-Zustände verwalteter Kennungen ohne Setup; nur Kennungen der Form
    `prj-<12 Zeichen>-<8 Hex>` (`cleanup_setups.rs:147-151`), nur im Bereich `scope`, und gar nicht, wenn eine
    Setup-Datei ohne Kennung unlesbar ist (`:106-112`). Zustände werden vor den Setups gelesen (`:35-36`), ein
    zwischendurch gespeichertes Setup behält seinen Zustand.
- Bisync-Walk und Basislinie: im Bereich keine Änderung am Crate `transfer`.
- Wiederholungen: Ein Längenfehler hinterlässt weiter nichts (Test Zeile 7291); ein Link wird bei jedem Lesen neu
  abgerufen. Eine gescheiterte Abgabe nach `Submitting` bleibt fortsetzbar (`submit.rs:148-154`; zu den
  Fehlerklassen R13-N-01).
- Abbruch: Ein Abbruch während des Wartens auf die Projektsperre lässt jetzt den Zustand `Active` unverändert
  (`submit.rs:148-154`, `with_project_lock` ohne Sperre); bei `3837426b` blieben `Submitting` und entfernte Marken
  `hub` zurück. Das ist eine Verbesserung.
- Rechte: Die Freigabeprüfung erzeugt nur Warnungen (`share_check.rs:184-187`); `missing` und damit
  „nicht verbunden“ ändern sich nicht.
- Sicherungen und Konfliktkopien: im Bereich nicht berührt.
- Plattformen: Faltung von `src` nur unter Windows; Android nutzt `linux_os.rs` (R13-N-02). Die Projektsperre nutzt
  `File::try_lock` (flock unter Linux und Android, `LockFileEx` unter Windows); `interrupted` öffnet eine eigene
  Datei, erkennt also auch einen Halter im selben Prozess.
- Datenverlust: in den geänderten Pfaden nicht gefunden.
- Sicherheit: Ein Link auf einem anderen Gerät wird nur gelesen, wenn der Host ihm folgt; dessen Regel ist
  unverändert (Linkziel in der Freigabe, `engine/src/share/os/shared/fs_host_policy.rs`). Die neuen Warnungen geben
  nur Geräte-IDs, Namen und Freigabe-Bezeichnungen aus, die `status` schon zeigte.
- Nebenläufigkeit:
  - Sperrreihenfolge Projektsperre → Store-Sperre: `submit_hub` nimmt die Store-Sperre nur innerhalb der
    Projektsperre (`begin_hub` `submit.rs:183`, `finish_hub` über `update_work`). Kein Weg wartet mit gehaltener
    Store-Sperre auf die Projektsperre: `start.rs:195`, `:249`, `:324`, `members.rs:108`, `:140`, `:219`, `:332`,
    `members_join.rs:127`, `:260`, `:333`, `tick.rs:96` und `cleanup.rs:224-225` nehmen keine Projektsperre;
    `resolve.rs:111-117` liest den Zustand ohne Sperre und nimmt dann die Projektsperre; `service.rs:292` nimmt sie
    nur ohne Warten.
  - Zwei Abgaben hintereinander: die zweite wird unter der Sperre abgelehnt (Test Zeile 7341).
  - Beitritt während des Wartens: R13-B-01.

## 7. Gelesene Dateien

Planung, Register, Dokumente:
- `/tmp/aw/t2r3/full_r1.md` (Auftrag)
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r1-runde2.md`
- `docs/plaene/2026-12-08-project-sync/fortschritt.md` (Zeilen 100-359)
- `docs/plaene/2026-12-08-project-sync/plan.md` (Abschnitte C4 „Arbeitszustände“ `:366-382`, „Reihenfolge“
  `:480-490`, C5 „Projektsperre“ `:670-690`, Zeilen der Meilensteine M1, M4; durchsucht)
- `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md` (Abschnitt „Nachtrag: Tor 2 Runde 2“)
- `docs/oberflaechen/project-sync.md` (Zeilen 1-26, 93-143, 180-242, 268, 273-275, 350-421, 436; durchsucht)
- `docs/superpowers/plans/2026-09-25-android-apk/api.md` (durchsucht, §4.17 `warnings`)
- `docs/tests/register.tsv` (Zeilen 7180, 7212, 7221, 7282, 7291, 7327, 7341-7345, 7348, 7354; durchsucht)
- `AGENTS.md` (im Kontext)
- `auftrag.md` und `vier-augen-plan-review-7.md` wurden in dieser Runde nicht erneut gelesen; die Bezüge stammen aus
  dem Protokoll der Runde 2 und aus `plan.md`.

Code am Kandidaten (Diffs `3837426b..413c1556` und Dateien), unter `engine/src/project/`:
- `core/rules.rs`, `core/rules_tests.rs` (Diff), `core/locator.rs` (Zeilen 1-100), `core/policy.rs` (`check_start`,
  `check_resolve`), `core/types.rs` (Zeilen 24-28, 236), `core/work.rs` (`WorkState`, `order_seq`)
- `os/mod.rs`, `os/linux_os.rs`, `os/windows.rs`
- `os/shared/`: `cache.rs`, `jobs.rs`, `ambiguous.rs`, `cleanup.rs`, `cleanup_setups.rs`, `cleanup_tests.rs` (Diff),
  `share_check.rs` (Diff und Zeilen 25-160, 356-380), `share_check_tests.rs` (Diff), `connection.rs`, `service.rs`
  (Diff und Zeilen 85-118, 284-320), `service_status_tests.rs` (Diff), `submit.rs` (Zeilen 1-260 und Diffs von
  `472cc7b6`, `0c6cf452`), `submit_flow_tests.rs` (Diff von `472cc7b6`), `start.rs` (Zeilen 180-340), `resolve.rs`
  (Zeilen 100-135), `run_lock.rs` (Zeilen 1-100), `backend_read.rs` (Zeilen 150-260), `host_gate_target.rs`,
  `host_gate.rs` (durchsucht), `members_join.rs` (Zeilen 25-80, Funktionsköpfe), `members_place.rs` (Zeilen 1-80),
  `store.rs` (Zeilen 95-200)

Code am Kandidaten, weitere Orte:
- `engine/src/share/core/fs_guard_gate_task_tests.rs` (Diff), `engine/src/share/core/fs_guard_gate_wire_tests.rs`,
  `engine/src/share/mod.rs` (Diff), `engine/src/share/core/fs.rs` (Zeilen 420-460),
  `engine/src/share/core/backend.rs` (Zeilen 440-470), `engine/src/share/core/wire.rs` (Zeilen 250-268),
  `engine/src/share/core/copy_paste_task_fixture.rs` (Zeilen 60-90),
  `engine/src/share/os/shared/fs_vault_task_tests.rs` (Zeilen 118-140)
- `engine/src/daemon/os/shared/job.rs` (Zeilen 220-245), `engine/src/daemon/os/shared/job_project.rs` (Zeilen
  125-160, 320-345), `engine/src/daemon/os/shared/project_tick.rs` (Zeilen 240-300)
- `transfer/src/bisync/os/shared/orchestration.rs` (Zeilen 60-130), `transfer/src/bisync/core/keys.rs`
  (`for_pair`), `transfer/src/syncjobs/core/validation.rs` (`compile_lists`, `checked_ignore_for`),
  `transfer/src/syncjobs/os/shared/job_state_store.rs` (Zeilen 280-310), `transfer/src/syncjobs/os/shared/results.rs`
  (Zeilen 45-75), `transfer/src/syncjobs/os/shared/persistence.rs` (`remove_managed`)
- `storage/src/vfs/core/core.rs` (Zeilen 300-320), `storage/src/vfs/core/scheme.rs` (Zeilen 15-19)
- `cli/src/cli/project_cli_output.rs` (durchsucht, Zeilen 160-175)
- `native/test-project-sync-task.py` (Zeilen 255-320)

Geschrieben: nur diese Datei.

## 8. Offene Fragen

1. Hat der Windows-Runner der Suite `project-sync-task` das Recht, Verzeichnis-Links anzulegen? Annahme ja; dann
   prüft der Test aus Zeile 7282 dort vollständig, und R12-N-07 betrifft nur lokale Windows-Läufe.
2. Behält ein nach `project cleanup` neu angelegtes verwaltetes Setup (gleiche Kennung) die Basislinie seines Paars?
   `remove_managed` entfernt sie nicht ausdrücklich (`persistence.rs:318-333`); wo die Basislinie liegt, ist nicht
   nachgelesen. Hängt an R13-N-03 (Folge des Aufräumens bei unlesbarem Eintrag).
3. Ist der wirksame Pfad, den das Host-Tor mit dem Vorfilter vergleicht, aufgelöst (unter Windows auch 8.3-Kurznamen
   zu Langnamen)? Davon hängt die Aussage „genau drei Fälle“ in A-51 ab. In Runde 2 angenommen, in dieser Runde nicht
   erneut geprüft.
4. Erzeugt der Abgleich für Dateien, die nach R12-N-02 unter einem Windows-Arbeitsordner `Src` neu einbezogen sind und
   auf beiden Seiten mit anderem Inhalt liegen, eine Konfliktkopie statt einer Überschreibung? Annahme ja
   (`ConflictMode::FileLevel`, übliche Behandlung „neu auf beiden Seiten“); im Crate `transfer` nicht nachgelesen.
