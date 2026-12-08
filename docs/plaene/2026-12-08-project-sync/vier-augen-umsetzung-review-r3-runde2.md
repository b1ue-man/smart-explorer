# Tor 2 – Umsetzungsprüfung Bereich R3 (Agenten-Oberflächen), Runde 2

Datum: 2026-12-08. Prüfer: unabhängiger Prüfer (delegierte Vier-Augen-Prüfung, Bereich R3 von R1–R4, Runde 2).
Kandidat: `main` bei `3837426b140fb1fcad2de7adbbc297a1a0631cc5` (lokal, nicht gepusht). Kandidat der Runde 1:
`35732f0c4ba01b0a1c2b179d599e8a33ced30b0b`; geprüft sind `git diff 35732f0c..3837426b` und die 14 Commits
`562647ec`, `308faf40`, `b4aa7dde`, `59379734`, `74c7feea`, `85bc6f82`, `930b1800`, `a8df3253`, `2b0de4b1`,
`c419dc7b`, `19445c28`, `f9970604`, `38f5712e`, `3837426b`, soweit sie Dateien des Bereichs R3 oder die Behebung von
R3-B-01 berühren. Alle `Datei:Zeile`-Angaben gelten für `3837426b`. Pfade ohne Präfix liegen unter
`native/crates/cli/src/cli/`; `engine/…` steht für `native/crates/engine/src/…`.

Bereich R3: MCP-Werkzeug `project`, `project_guard` an den MCP-Schreibstellen mit Hinweis, Arbeitswurzel
`project://`, Aufrufnotizen, Claude-Code- und Codex-Hooks (PreToolUse-Projektprüfung, PostToolUse-Projektgruppe,
Stop-Hook mit Sitzungsvermerken und Freigabe nach Blockaden), Installation auch verwaltet, CLI `se project …`
(M6, M7, M8).

Arbeitsweise: Das Werkzeug `skill_message` des Arbeitsweise-MCP war in dieser Umgebung nicht aufrufbar (Werkzeugsuche
nach `skill_message` ohne Treffer). Den Lader `adapter.mjs read` habe ich auftragsgemäß nicht ohne eigene Lauf-ID
ausgeführt. Die Prüfung folgt deshalb nur dem Auftrag und `AGENTS.md`.

Grundlage, nicht wiederholt (Angaben des Hauptagenten, 2026-12-08): `cargo check --workspace --all-targets` bei
`3837426b` ohne Fehler für Linux und `x86_64-pc-windows-gnu`; `python3 native/test-register.py` meldet jeden Test als
registriert; rustfmt auf jede geänderte Rust-Datei angewendet. Kein Test lief (die Remote-Suite
`.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann). Das Verhalten ist
aus dem Quelltext beurteilt. Ich habe nichts gebaut, nichts ausgeführt außer lesenden `git`-, `grep`-, `sed`-,
`wc`-Befehlen und einer Längenmessung der Werkzeugbeschreibung mit `python3` (Textauszug, kein Compiler).

## Urteil

**Urteil: approved**

Offen im Bereich R3 nach Runde 2: P0 = 0, P1 = 0, P2 = 6 (Rest von R3-N-02, R32-N-01, R32-N-02, R32-N-03, R32-N-04,
R32-N-05). Der einzige P1 der Runde 1 (R3-B-01) ist behoben; die drei Fehlerfälle aus Runde 1 enden jetzt mit „Stop
frei“. Neue Defekte der Stufe P0 oder P1 (`R32-B-..`) habe ich nicht gefunden.

## 1. Befunde der Runde 1

| Befund | Ergebnis | Beleg bei `3837426b` | Test und Registerzeile (`docs/tests/register.tsv`) |
|---|---|---|---|
| R3-B-01 (P1) Sitzungsvermerke ohne Auftrag | **behoben** (Reste als R32-N-01, R32-N-02 P2) | Vermerk trägt den Auftrag: `engine/project/core/work.rs:155` (`STARTING_ORDER = -1`), `:161-165` (`SessionMark.order`, `#[serde(default)]`), `:250-253` (`WorkFile.conflict_order`), `:293-303` (`order_key`: `Active`/`Submitting`/`Submitted` → Folgenummer, `Conflicts` → `conflict_order`, `Idle` → keiner), `:305-309` (`holds`: Zustand hält Sitzungen, Vermerk > 0 und gleich `order_key`), `:311-318` (`bind_starting`), `:320-332` (`key_conflicts`). Hook: `hook_project.rs:224-228` (`start` → `Mark::Start`), `:304-311` (Vermerk = laufende Folgenummer bzw. `-1` bei `start`, sonst `order_key` oder 0). Stop: `hook_project_stop.rs:114-131` (nur ein Vermerk des betroffenen Auftrags hält; der eigene Vermerk geht, wenn er zu keinem solchen Auftrag gehört), `:151-159` (`prune`: fremde Vermerke früherer Aufträge gehen, ein `-1`-Vermerk bleibt 1 h, `:34-35`). Engine: Hauptgerät `start.rs:216-219`, Mitglied beitretend `:329-341`, Mitglied neu `:349-357`; Abgabe des Hauptgeräts `submit.rs:153-163`; Antwort an das Mitglied `member_reply.rs:116-151`; Hintergrundlauf `pair_gate.rs:275-286`. Alle Schreibstellen unter der Store-Sperre (`hook_project.rs:323-336`, `hook_project_stop.rs:73`, `start.rs:195`, `:324`, `member_reply.rs:81`, `pair_gate.rs:268` `update_work_locked`, `submit.rs:150` `update_work`). Fehlerfälle der Runde 1 nachgespielt: (1) Vermerk 5, neuer Auftrag 8 → `holds` falsch (5 ≠ 8), Vermerk entfernt; (2) Unterbrechung ohne Stop → derselbe Weg beim nächsten Stop; (3) Konflikte eines Hintergrundlaufs → eigene Nummer `next_seq(0)` (`work.rs:330`), kein alter Vermerk hält. Die Liste `sessions` wächst nicht mehr ohne Grenze: jeder Stop einer vermerkten Sitzung entfernt fremde Vermerke früherer Aufträge. | `hook_project_tests.rs:139` `project_sync_task_hook_stop_holds_only_taking_part_sessions`, Fall R3-B-01 `:189-206` (Registerzeile 7256); `engine/project/os/shared/member_reply_tests.rs:37` `project_sync_task_member_conflicts_keep_the_submitted_order` (Registerzeile 7278). Der verlangte Suite-Fall (beteiligt an n, `Submitted` → `Idle` ohne Stop, neuer Auftrag n+1 → Stop frei) steht in `hook_project_tests.rs:193-197`, mit einer Nachbildung der Engine im Testaufbau (`:43-61`), nicht über die CLI; Lücke der Engine-Aufrufe siehe R32-N-05. |
| R3-N-01 (P2) Grenzen des Einfrierens aus B7-01 im Skill | **behoben** | `plugin/assets/SKILL.md:39` (Einfrieren nur gegen Share-Schreiben anderer Geräte; nicht eingefroren: `exec`/`shell` auf dem arbeitenden Gerät, Bildschirmfernsteuerung, Zugänge außerhalb von se mit SMB, SSH/SFTP, WebDAV, Cloud-Sync, Netzlaufwerk; Handlungsregel); Werkzeugbeschreibung `mcp/project_tool.rs:54-55` (Shell-Teil). | `mcp/project_tool_tests.rs:24`, Abschnitt `:79-90` (Registerzeile 7254) |
| R3-N-02 (P2) Wirkung von A-24, A-25, A-27, A-28 für Nutzer und Agenten | **teilweise behoben, Rest offen (P2)** | Erledigt: `docs/oberflaechen/project-sync.md` ist im Kandidaten (`git ls-tree 3837426b`), ohne Platzhalter `BELEG-FOLGT` (0 Treffer), mit A-24 `:356`, A-25 `:357`, A-27 `:359` (Elevationsdialog), A-28 `:360`. Offen: der in Runde 1 verlangte Satz in der Werkzeugbeschreibung von `project` („`start`, `submit`, `resolve` können länger als 60 s dauern; nach einer Zeitüberschreitung erst `status` lesen, nicht wiederholen“) fehlt in `mcp/project_tool.rs:36-55` und in `plugin/assets/SKILL.md:27-39`. Platz ist vorhanden: die Beschreibung hat 1 754 Byte bei einer Grenze von 2 048 Byte (`project_tool_tests.rs:59`). `fortschritt.md:223` meldet R3-N-02 dennoch als „behoben“. Folge unverändert wie in Runde 1: ein Codex-Agent hält einen nach 60 s abgebrochenen `resolve` für gescheitert und wiederholt ihn. | – |
| R3-N-03 (P2) Host-Verträge ohne Beleg in der Referenz | **behoben** (Rest in R32-N-03) | `docs/refs/project-sync-vorbilder-2026-12-08.md:622-654`: Punkt 1 PostToolUse `decision: "block"` und `tool_use_id` (`:628-634`), Punkt 2 Plugin- und verwaltete Kopie getrennt (`:635-637`), Punkt 3 Codex `config.toml` und `requirements.toml` als **Annahme** mit Folge (`:647-651`), Punkt 4 Codex-PostToolUse-Block ersetzt die Ausgabe (`:644-646`), Punkt 5 Matcher `apply_patch` trifft den kanonischen Namen (`:640-641`), daher keine Matcheränderung nötig. Rest: `hook_project_stop.rs:15-16` nennt Punkt 3 weiter als Tatsache; die Referenz hat zwei Abschnitte „## 7.“ (`:599`, `:622`). | – (Dokumentation) |
| R3-N-04 (P2) PostToolUse-Hinweis nach gescheitertem Schreiben | **behoben** | `hook_project.rs:180-185`: bei Claude Code und `tool_response` als Zeichenkette keine Ausgabe. Gegenprobe Context7 `/websites/code_claude` (abgerufen 2026-12-08, „PostToolUse input“): „For a failed call, `tool_response` is the error text as a string.“; „PostToolUse hooks from managed settings also run after some failed calls“. Codex sendet für gescheiterte Werkzeuge kein PostToolUse (Referenz `:642-643`). | `hook_project_tests.rs:366`, Fall `:389-396` (Registerzeile 7260) |
| R3-N-05 (P2) Maskensperre prüft die Ordnerangaben von `project` nicht | **behoben** (Rest als R32-N-04) | `mcp/project_tool.rs:67-75` (vor der Aktion, nur bei `create`, `join`, `folders`, `resolve`, `:77-86`), `:97-124` (`create`: Projektordner als Baum und Arbeitsordner; `join`: Projektordner; `folders`: Arbeitsordner unter dem eigenen Projektordner; `resolve`: Datei als Eintrag), `:126-149`; `mcp/mask_layer_guard.rs:54-63` (`guard` unverändert, delegiert), `:70-99` (`guard_path`, gleiche Meldung wie vorher). Doku `docs/oberflaechen/project-sync.md:413` (K-15). | `mcp/project_tool_tests.rs:207` `project_sync_task_mask_lock_checks_the_folders_and_files_project_names` (Registerzeile 7285) |
| R3-N-06 (P2) Zeitfenster zwischen Prüfung und Schreiben | **als Abweichung dokumentiert: A-46** | `fortschritt.md:178-179`; `docs/oberflaechen/project-sync.md:391`. Begründung trägt (Runde 1 verlangte nur die Doku); Wirkung für Nutzer und Agenten genannt: Datei außerhalb der Arbeitsordner während `Active` bzw. Schreiben nach `start` vor `confirmed`, Fenster im Millisekundenbereich, Abgleich mit Versionen. | – |
| R3-N-07 (P2) Hook liest `project` ungekürzt | **behoben** | `hook_project.rs:212-216` (`str::trim` wie `mcp/project_tool_args.rs:195-197`). | `hook_project_tests.rs:139`, Fall `:207-221` (Registerzeile 7256) |
| R3-N-08 (P2) CLI kann Regeln nicht leeren | **behoben** | `project_cli.rs:172-186` (`rules` nur ohne `--clear` Pflicht, `--clear` schließt Regeln aus), `:386-388` (leere Liste an `members::set_rules`, wie MCP `rules: []`); Doku `docs/oberflaechen/project-sync.md:360`. `fortschritt.md:122-123` (A-28) nennt noch den alten Stand (R32-N-03). | `project_cli_tests.rs:104`, Fälle `:150-153` und `:176` (Registerzeile 7268) |
| R3-N-09 (P2) `project_guard` lässt bei unlesbarer Projektliste alles zu | **behoben** | `mcp/project_guard.rs:112-114` (`check_list` vor jeder lokalen Prüfung), `:136-153` (Lesefehler der Liste oder ein unlesbarer Eintrag → Ablehnung mit Ursache; fehlende Liste → erlaubt, `engine/project/os/shared/store.rs:89-92`). Doku K-14 `docs/oberflaechen/project-sync.md:412`. `project://`-Ziele prüft weiter die Sicht (`project_guard.rs:89-91`, `check_view` ohne `check_list`). | `mcp/project_guard_tests.rs:233` `project_sync_task_guard_refuses_writes_while_the_project_list_cannot_be_read` (Registerzeile 7284) |

## 2. Neue Befunde

Defekte (`R32-B-..`): keine.

### R32-N-01 (P2) – Eine Sitzung, die ohne laufenden Auftrag `submit` aufruft, wird von den Konflikten dieser Abgabe nicht mehr festgehalten

- Planstelle: C6 „Beteiligte Sitzungen“ (a) (`plan.md:842`: `submit` macht beteiligt) und C6 Ausgabe bei `Conflicts`
  (`plan.md:870-875`); C4 „Schreibregeln“ (`plan.md:620-626`: ohne Auftrag in Arbeitsordnern schreiben, um Konflikte
  zu lösen).
- Beleg:
  - Der Hook vermerkt `submit` mit `order_key()` des Zustands vor der Abgabe (`hook_project.rs:308`): in `Conflicts`
    die alte Konfliktnummer K, in `Idle` 0.
  - Das Hauptgerät nimmt für eine Abgabe aus `Idle` oder `Conflicts` eine neue Nummer N (`submit.rs:96`) und schlüsselt
    verbleibende Konflikte mit N (`submit.rs:153-163`); das Mitglied ebenso (`submit.rs:257-260`,
    `member_reply.rs:116-151`).
  - Beim Stop gilt nur ein Vermerk mit der Nummer des Zustands (`work.rs:305-309`); ein Vermerk K ≠ N wird entfernt
    (`hook_project_stop.rs:123-130`). Nur `start` bindet einen offenen Vermerk (`work.rs:311-318`), `submit` nicht.
- Fehlerfall (Zustand → falsches Ergebnis): Hauptgerät `Conflicts` mit `conflict_order = 7`, Sitzung A mit Vermerk 7
  wird festgehalten. A löst eine Datei durch Schreiben (Plan C4, ohne Hinweis nach B-21) und ruft `project submit`, um
  den Stand abzugleichen. Die Abgabe läuft als `Submitting{N}`; ein Paar meldet weiter Konflikte → `Conflicts` mit
  `conflict_order = N`. Stop von A → frei, Vermerk entfernt; A endet mit offenen Konflikten aus seiner eigenen Abgabe.
  Ebenso: `submit` in `Idle` ergibt Vermerk 0; wird diese Abgabe unterbrochen (`Submitting{N}`, A-49), hält der Stop A
  nicht fest. In Runde 1 hielt der Hook beide Sitzungen fest (jeder Vermerk zählte). Kein Datenverlust; die Konflikte
  stehen in `status`, im Desktop-Fenster und auf der Android-Seite.
- Verlangte Änderung: `submit` ohne laufenden Auftrag wie `start` als offenen Vermerk eintragen und in `submit_hub`
  bzw. `submit_member` unter der Store-Sperre an die genommene Nummer N binden (`Submitting{N}`, `Submitted{N}`); dazu
  ein Fall in `hook_project_tests.rs` („`submit` in `Conflicts`, Konflikte bleiben → Stop hält“) und eine
  Registerzeilenänderung.

### R32-N-02 (P2) – Ein offener Startvermerk wird vom nächsten Start eines beliebigen Aufrufers gebunden, auch nach Ablauf seiner Stunde

- Planstelle: C6 „Beteiligte Sitzungen“ (`plan.md:866-869`: „So werden fremde Sitzungen nie über Vermutungen
  festgehalten.“; „Ein Auftrag, der über CLI/Desktop/Android gestartet wurde, hält erst die Sitzungen fest, die danach
  in Arbeitsordnern schreiben.“); Rest von R3-B-01.
- Beleg:
  - PreToolUse vermerkt `project start` vor der Ausführung mit `-1` (`hook_project.rs:306-311`). Claude Code führt
    PreToolUse auch für Aufrufe aus, die der Nutzer danach ablehnt (Context7 `/websites/code_claude`, abgerufen
    2026-12-08, „PostToolUseFailure“: „Permission denials fire `PreToolUse` but not this event“). `Stop` läuft bei
    Unterbrechung durch den Nutzer nicht, bei API-Fehlern läuft `StopFailure` (Referenz `:111-112`).
  - `bind_starting` bindet jeden `-1`-Vermerk an die Nummer des Starts, gleich welcher Aufrufer startet (Hauptgerät
    `start.rs:219`, Desktop und Android rufen dieselbe Engine), und ohne Altersprüfung (`work.rs:311-318`).
  - Die Frist `STARTING_MAX_MS` (1 h) prüft nur `prune` (`hook_project_stop.rs:151-159`), und `prune` läuft nur beim
    Stop einer Sitzung, die in diesem Projekt einen Vermerk hat. Der Kommentar `hook_project_stop.rs:34` („A mark of a
    start that no order bound goes after this time“) trifft damit nicht zu, solange keine andere vermerkte Sitzung
    stoppt.
- Fehlerfall (Annahme, nicht am Host durchgespielt: die Ablehnung einer Berechtigungsabfrage mit Unterbrechung beendet
  den Zug ohne `Stop`): Hauptgerät `Idle`. Sitzung A ruft `project start`; PreToolUse vermerkt A mit `-1`. Der Nutzer
  lehnt die Berechtigungsabfrage ab und unterbricht. Später startet der Nutzer den Auftrag im Desktop-Fenster →
  `bind_starting` bindet A. Fragt der Nutzer A danach etwas anderes, endet A mit der Blockade „… ist aktiv und diese
  Sitzung arbeitet daran – erst `project submit` …“; folgt A, gibt A den Auftrag des Nutzers vorzeitig ab (T9: alle
  Agenten des Geräts teilen den Auftrag). Gleiches nach einem `StopFailure` im Zug mit `project start`. Kein
  Datenverlust; Freigabe nach `wait` oder 8 Blockaden. Stufe P2, weil der Fall einen Zug ohne `Stop` nach einem nicht
  ausgeführten Start und einen fremden Start vor dem nächsten Stop von A verlangt.
- Verlangte Änderung: Einen offenen Vermerk nur vom Start der eigenen Sitzung binden lassen. Möglich ist z. B.: der
  MCP-Server notiert den Aufruf `start` unter seiner `tool_use_id` (vorhandener Weg `calls::note_call`) und gebunden
  wird nur ein so belegter Vermerk; für Codex ohne Aufrufkennung mindestens die Altersgrenze auch in `bind_starting`
  prüfen (ältere `-1`-Vermerke verwerfen statt binden) und die Frist auf die längste Startdauer mit Abstand
  verkürzen. Den verbleibenden Fall in `docs/oberflaechen/project-sync.md` C6-10 nennen. Testfall: `-1`-Vermerk ohne
  Stop, Start aus einer anderen Quelle → Stop der Sitzung frei.

### R32-N-03 (P2) – Doku, Fortschritt und Kommentar beschreiben die Behebungen nicht oder falsch

- Planstelle: R3-N-02 (Wirkung für Nutzer und Agenten dokumentieren), `AGENTS.md` „documentation hygiene“.
- Beleg:
  1. `docs/oberflaechen/project-sync.md:159` (Abschnitt 4.5 Nr. 7) beschreibt nur das Entfernen in `Idle`; `:302`
     (C6-10) sagt „ein abgelehntes `start` … bleibt die Sitzung vermerkt“. Weder 4.5 noch C6 nennen
     `SessionMark.order`, `conflict_order`, den offenen Startvermerk mit seiner Stunde, das Binden durch den Start
     und das Entfernen fremder Vermerke früherer Aufträge (`work.rs:155-165`, `:250-253`, `:293-332`;
     `hook_project_stop.rs:114-159`).
  2. `fortschritt.md:122-123` (A-28): „`folders` und `rules` verlangen mindestens einen Wert (kein versehentliches
     Leeren)“ – seit `308faf40` leert `se project rules --clear` die Regeln (`project_cli.rs:183-185`); die
     Oberflächen-Doku `:360` ist richtig.
  3. `fortschritt.md:223` meldet R3-N-02 als „behoben“, obwohl der Satz in der Werkzeugbeschreibung fehlt (Abschnitt 1).
  4. `hook_project_stop.rs:15-16` nennt als Tatsache, dass Codex die Hooks aus `config.toml` und `requirements.toml`
     beide ausführt; die Referenz führt das als Annahme (`docs/refs/project-sync-vorbilder-2026-12-08.md:647-651`).
  5. Die Referenz hat zwei Abschnitte mit der Nummer 7 (`:599` „Offene Punkte“, `:622` „Nachtrag Tor 2“).
- Fehlerfall: Ein Leser von 4.5/C6 erwartet, dass jeder vermerkte Agent bis zum Ende jedes späteren Auftrags
  festgehalten wird (Stand Runde 1), und findet die Reste R32-N-01 und R32-N-02 nicht als Grenze.
- Verlangte Änderung: 4.5 Nr. 7 und C6-10 auf das Verhalten von `3837426b` bringen (Auftragsnummer im Vermerk,
  Startvermerk `-1` mit Bindung und Frist, Konfliktnummer, Entfernen früherer Vermerke, Reste R32-N-01/R32-N-02);
  A-28 in `fortschritt.md` angleichen; den R3-N-02-Eintrag der Tabelle „Tor-2-Nacharbeit“ auf den offenen Rest
  setzen; Kommentar `hook_project_stop.rs:15-16` als Annahme kennzeichnen; den zweiten Abschnitt der Referenz
  umnummerieren.

### R32-N-04 (P2) – Die Maskensperre von `project` lässt lokale Orte in `member_folder` und `hub_folder` aus

- Planstelle: Matrix „MCP-Maskenschutz“ (B2-03), R3-N-05; A-38/A-39 (lokaler Pfad als Mitglieds- oder
  Hauptgeräteort).
- Beleg: `mcp/project_tool.rs:93-95` begründet das Auslassen mit „`hub_folder` and `member_folder` lie on other
  devices“; die Doku K-15 (`docs/oberflaechen/project-sync.md:413`) nennt sie „Orte anderer Geräte“. Die Engine nimmt
  dort aber auch einen lokalen absoluten Pfad an (`engine/project/os/shared/members_place.rs:49-50` → `Spot::Local`;
  `members_join.rs:252-256` für `add_member`), und die verwalteten Setups des Hauptgeräts schreiben dann direkt in
  diesen lokalen Ordner (A-39, `docs/oberflaechen/project-sync.md:384`).
- Fehlerfall (Annahme, nicht durchgespielt: im lokalen Ordner liegt eine gültig signierte `member.json` des Kontakts,
  z. B. ein eingebundenes Laufwerk des Mitglieds, `members_place.rs:60` `read_member_file`): bei aktiver Maskenliste
  `project add_member` mit `member_folder` = ein Ordner, der eine Agenten-Host-Konfiguration enthält → keine
  Ablehnung; der nächste Lauf des Hauptgeräts schreibt Projektdateien hinein. Ein direktes MCP-Schreiben an diesen Ort
  lehnt die Maskensperre ab (`mask_layer_guard.rs:70-99`).
- Verlangte Änderung: In `guard_places` einen lokalen absoluten `member_folder` mit `Reach::Tree` und einen lokalen
  absoluten `hub_folder` mit `Reach::LookTree` prüfen, oder Kommentar und K-15 auf „lokale Pfade dort werden nicht
  geprüft“ ändern.

### R32-N-05 (P2) – Die Engine-Aufrufe der Behebung von R3-B-01 prüft kein Test

- Planstelle: M7-Abnahmesignale (`suite-zuordnung.md`, M7 „Stop einer beteiligten Sitzung …“), verlangter Suite-Fall
  aus R3-B-01; `AGENTS.md` „test register“.
- Beleg: Die fünf Aufrufstellen `start.rs:219`, `:336`, `:356` (`bind_starting`), `submit.rs:163` und `pair_gate.rs:286`
  (`key_conflicts`) ruft kein Test auf. `hook_project_tests.rs:43-61` bildet sie im Testaufbau nach
  (`set_state` ruft `key_conflicts` und `bind_starting` selbst); `member_reply_tests.rs:37-71` deckt nur
  `member_reply::follow` ab und ruft `bind_starting` direkt. Eine Suche nach `conflict_order`, `STARTING_ORDER`,
  `bind_starting` und `key_conflicts` in allen `*_tests.rs` unter `native/crates` findet nur diese beiden Dateien.
  Die Registerzeile 7278 sagt „`start` bindet nur Sitzungen mit `project start`“; der Test prüft das an der Methode,
  nicht an `start`.
- Fehlerfall: Entfällt beim nächsten Umbau der Aufruf in `submit_hub` (`submit.rs:163`), bleibt `conflict_order` nach
  einer Abgabe mit Konflikten leer oder alt; der Stop-Hook hält dann keine Sitzung des Auftrags mehr fest (C6) – kein
  Test schlägt fehl.
- Verlangte Änderung: Je ein Engine-Test für den Start des Hauptgeräts (offener Vermerk → Nummer des Auftrags), den
  beitretenden Start eines Mitglieds, die Abgabe des Hauptgeräts mit verbleibenden Konflikten (`conflict_order` =
  Auftragsnummer) und `record_conflicts` aus `Idle` (eigene Nummer), etwa in den bestehenden Dateien
  `submit_flow_tests.rs`/`start_tests.rs`; oder die Registerzeile 7278 auf „an `WorkFile::bind_starting`“ und
  „Mitglied“ eingrenzen.

## 3. Abweichungen A-24 bis A-28 und A-46

| Abweichung | Begründung trägt? | Wirkung für Nutzer/Agenten dokumentiert? |
|---|---|---|
| A-24 Wartezeiten im MCP-Aufruf | ja, unverändert (kein Datenverlust; Abbruch über `context.ct`, `mcp/server.rs:319-333`) | Doku ja (`project-sync.md:356`, mit „nicht belegt“ zur Codex-Abbruchmeldung und Verweis auf `status`); für Agenten nein – Rest von R3-N-02 |
| A-25 Grenzen der Schreibprüfung | ja | ja (`project-sync.md:357`); die Zeilenangaben dort gelten laut Kopf (`project-sync.md:7`) für `49e6ccdf` |
| A-26 `Err` im Hook → keine Entscheidung | ja (C4 „Fehlerverhalten“) | ja (C4-17 `project-sync.md:263`, A-26 `:358`) |
| A-27 doppelte Stop-Läufe, Elevationsdialog | ja; Grundlage jetzt in der Referenz (`:635-637` belegt, Codex-Teil `:647-651` als Annahme mit Folge „keine Schutzlücke“) | ja (`project-sync.md:359`) |
| A-28 CLI `folders`/`rules`, `resolve` Code 1 | ja; seit `308faf40` mit `--clear` gleich zu MCP | Doku ja (`project-sync.md:360`); `fortschritt.md:122-123` veraltet (R32-N-03) |
| A-46 Zeitfenster Prüfung → Schreiben | ja (Runde 1 verlangte nur die Doku) | ja (`project-sync.md:391`, `fortschritt.md:178-179`) |

## 4. Prüfung der geänderten Stellen auf Rückschritte

| Bereich | Ergebnis | Beleg |
|---|---|---|
| MCP-Schreibwerkzeuge ohne Projekte | erhalten | `project_guard.rs:136-142`: fehlende Liste → `Ok`; Test `project_guard_tests.rs:266` (Registerzeile 7253) prüft auch, dass kein Projektspeicher entsteht. |
| MCP-Schreibwerkzeuge mit unlesbarem Projekteintrag | geändert, bewusst und dokumentiert: jedes lokale MCP-Schreiben auf dem Gerät wird abgelehnt (fail-closed), mit Eintrag, Ursache und Reparaturhinweis | `project_guard.rs:143-152`; K-14 `project-sync.md:412`. Die Host-Hooks lassen bei einem Fehler weiter zu (A-26). |
| MCP-Maskenschutz der übrigen Werkzeuge | unverändert | `mask_layer_guard.rs:54-63` gegen `35732f0c`: gleicher Frühausgang, gleiche Pfadwahl, gleiche Meldung, nur ausgelagert nach `guard_path` `:70-99`. |
| `project` ohne aktive Maskenliste | unverändert erlaubt | `project_tool.rs:98-100`; Test `project_tool_tests.rs:231-233`. Die Maskenliste liest `MaskLayer::open().set()` (`:71`) aus demselben Speicher wie `prepare` jedes Aufrufs (`mcp/server.rs:121-134`); ist er unlesbar, scheitert schon `prepare`. |
| Hooks (Masken-PreToolUse, Job-PostToolUse), Installation Claude/Codex, verwaltete Installation | unverändert | `hook.rs`, `hook_install.rs`, `hook_managed.rs`, `plugin/codex_hooks.rs` sind nicht im Diff. |
| Persistierte Bedeutung des Arbeitszustands | verträglich | `SessionMark.order` `#[serde(default)]` (`work.rs:164`), `conflict_order` `default` und `skip_serializing_if` (`work.rs:252`); ein Zustand ohne die Felder hält keine Sitzung (Vermerk 0). Annahme: kein veröffentlichtes Release enthält Project Sync (Kandidat lokal, nicht gepusht), also gibt es keine installierten Arbeitsdateien älterer Form. |
| Folgenummern (C1) | erhalten | `key_conflicts` nimmt `next_seq(0)` (`work.rs:330`, `:273-277`): ein Wert über `last_seq`, danach bleibt jede Nummer größer; Empfänger vergleichen nur „größer“ (`work.rs:279-287`). |
| Bestehende Sync-Setups, bisync-Walk und Baseline, Wiederholungen, Backups und Konfliktkopien | nicht berührt | Die R3-Diffs und die R3-B-01-Teile in `start.rs`, `submit.rs`, `member_reply.rs`, `pair_gate.rs` schreiben nur `WorkFile.sessions` und `WorkFile.conflict_order`. |
| Abbruch | unverändert | Die Maskenprüfung von `project` läuft vor der Aktion ohne Warten; Abbruchwege `mcp/server.rs:319-333`, `project_cli.rs` unverändert. |
| Rechte | unverändert | `guard_places` liest nur (`mask_layer_guard.rs` `effective` mit `canonicalize`); Test `project_tool_tests.rs:229-230` (`!own.exists()`). |
| Nebenläufigkeit | in Ordnung | Jede neue Schreibstelle unter der Store-Sperre (Abschnitt 1, R3-B-01); `check_list` ohne Sperre, ein Lesefehler zwischen `check_list` und `write_check_local_in` (zweites `load`) fiele auf „ohne Projekt“ zurück – Fenster eines gleichzeitigen E/A-Fehlers, kein eigener Befund. |
| Windows/Linux/Android | in Ordnung | `guard_below` trennt an `/` und `\` (`project_tool.rs:142-149`, Test `:250-253`); Engine-Teile ohne `cfg`; Android hat weder Hook noch CLI, seine Starts rufen `bind_starting` ohne eigene Vermerke (Folge für Agentenvermerke desselben Geräts: R32-N-02). |

## 5. Projektregeln der geänderten Dateien

- Schichten: `hook_project.rs` nutzt `project::STARTING_ORDER` der Engine (abwärts); neue Engine-Teile nennen kein
  Modul von `cli` oder `gui` (Suche nach `crate::cli`, `smart_explorer_cli`, `crate::gui` in `engine/src/project`:
  keine Treffer in den geänderten Dateien).
- `core/`: `engine/project/core/work.rs` enthält keinen Plattformcode (kein `cfg`, kein `std::os`).
- `unwrap`/`expect`/`panic!` in Produktionspfaden: keiner in `hook_project.rs`, `hook_project_stop.rs`,
  `mcp/project_guard.rs`, `mcp/project_tool.rs`, `mcp/mask_layer_guard.rs` (bis `#[cfg(test)]`), `project_cli.rs`,
  `work.rs` (`order_key`, `holds`, `bind_starting`, `key_conflicts`).
- Größen (`wc -l`, `wc -c`): `hook_project.rs` 494 Z./17 386 B, `hook_project_stop.rs` 267/10 420,
  `hook_project_tests.rs` 464/17 719, `mcp/project_tool.rs` 209/9 121, `mcp/mask_layer_guard.rs` 370/15 457,
  `mcp/project_guard.rs` 275/10 576, `mcp/project_tool_tests.rs` 267/10 061, `mcp/project_guard_tests.rs` 284/13 296,
  `project_cli.rs` 441/15 600, `project_cli_tests.rs` 232/8 697, `engine/project/core/work.rs` 460/16 275,
  `start.rs` 407/15 134, `submit.rs` 311/10 596, `member_reply.rs` 179/6 367, `member_reply_tests.rs` 71/2 583,
  `pair_gate.rs` 347/12 218 – alle unter 500 Zeilen und 50 KiB. `hook_project.rs` steht 6 Zeilen vor der Grenze; die
  Änderung aus R32-N-01 braucht dort vorher eine Auslagerung.
- Testregister: jeder neue oder geänderte Test `project_sync_task_*` hat genau eine Zeile (Abschnitt 6).

## 6. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft der Test, was die Zeile sagt? |
|---|---|---|
| `hook_project_tests.rs:139` `project_sync_task_hook_stop_holds_only_taking_part_sessions` (geändert) | 7256 | ja: Vermerk gehört zu seinem Auftrag (`:193-197`), Konflikte eines Hintergrundlaufs halten ihn nicht (`:198-204`), wer sie löst, wird gehalten (`:205-206`), Name getrimmt (`:207-221`). Einschränkung: die Engine ist im Testaufbau nachgebildet (`:43-61`, R32-N-05). |
| `hook_project_tests.rs:366` `project_sync_task_hook_post_tool_use_hint_after_write_without_order` (geändert) | 7260 | ja (`:389-396`, Fehlertext als `tool_response` → keine Ausgabe). |
| `mcp/project_guard_tests.rs:233` `project_sync_task_guard_refuses_writes_while_the_project_list_cannot_be_read` (neu) | 7284 | ja für unlesbaren Eintrag (Ziel außerhalb und innerhalb des Projekts, `check` als Baum), Rückkehr zum Erlauben nach dem Entfernen und eine Liste, die kein Ordner ist (nur Unix, `#[cfg(unix)]`). „ohne Projektliste läuft Schreiben wie bisher“ prüft nicht dieser Test, sondern `project_guard_tests.rs:266` (Zeile 7253). |
| `project_cli_tests.rs:104` `project_sync_task_cli_parses_documented_arguments` (geändert) | 7268 | ja (`rules Demo --clear` angenommen mit leerer Liste `:150-153`; `rules Demo` und `rules Demo *.tmp --clear` abgelehnt `:175-176`). Den Lauf mit `--clear` gegen `members::set_rules` prüft er nicht (Zeile behauptet es auch nicht). |
| `mcp/project_tool_tests.rs:24` `project_sync_task_tools_list_offers_project_with_the_guide` (geändert) | 7254 | ja für den Skill (vier Textstellen `:79-89`); für die Beschreibung prüft er nur den Shell-Satz (`:90`); Bildschirmfernsteuerung und Zugänge außerhalb von se stehen nur im Skill, die Zeile sagt „Skill und Beschreibung nennen die Grenzen“. |
| `mcp/project_tool_tests.rs:207` `project_sync_task_mask_lock_checks_the_folders_and_files_project_names` (neu) | 7285 | ja für Projektordner von `create` und `join` (innen und umfassend), Arbeitsordner von `folders`, Datei von `resolve` mit `/` und `\`, „ohne aktive Liste nichts abgelehnt“. Nicht geprüft: ein Arbeitsordner von `create`, der allein einen geschützten Ort berührt (die Zeile nennt ihn), und die Verdrahtung in `project()` (`names_local_places`, `MaskLayer::open`, `:67-75`). |
| `engine/project/os/shared/member_reply_tests.rs:37` `project_sync_task_member_conflicts_keep_the_submitted_order` (neu) | 7278 | teilweise: Konfliktnummer nach der Abgabe, Beibehalten bei offenen Konflikten, eigene Nummer aus `Idle` – nur für das Mitglied (`follow`); „`start` bindet“ prüft er an `bind_starting` direkt (R32-N-05). |

Die übrigen fünf Tests in `hook_project_tests.rs` sind unverändert; ich habe sie gegen die neue Vermerklogik
nachgespielt (`:225`, `:305`, `:339`, `:408`, `:439`): ihre Erwartungen gelten weiter, weil jeder Vermerk dort in
`Active` mit der Nummer 7 entsteht.

## 7. M4-70 (`project_guard` bei gehaltener Store-Sperre), Teilabdeckung

Für den Bereich R3 vertretbar. `project_guard::check_local` gibt den Fehler von `write_check_local_in` unverändert mit
`?` weiter (`mcp/project_guard.rs:114`); die Meldung der belegten Sperre prüft
`store_tests.rs::project_store_lock_reports_busy_after_its_wait` (`suite-zuordnung.md:221`). Ein eigener Test müsste
die prozessweite Schreibsperre 5 s lang halten und liefe im gemeinsamen Testprozess gegen andere Tests. `check_list`
nimmt keine Sperre (`project_guard.rs:136-153`) und ändert diesen Weg nicht.

## 8. Externe Verträge (Code gegen `docs/refs/project-sync-vorbilder-2026-12-08.md`)

- `hook_project.rs:180-184` (Claude: verwalteter PostToolUse auch nach Fehlern, `tool_response` als Fehlertext; Codex:
  kein PostToolUse nach Fehlern) – gestützt durch `:628-632`, `:642-643`.
- `hook_project_stop.rs:13-15` (Plugin- und verwaltete Kopie desselben Handlers laufen getrennt) – gestützt durch
  `:635-637`.
- `hook_project_stop.rs:15-16` (Codex führt `config.toml` und `requirements.toml` beide aus) – **nicht gestützt**: die
  Referenz nennt es Annahme (`:647-651`); siehe R32-N-03 Nr. 4.
- `hook_project.rs:9-11` (Codex sendet keine Aufrufkennung) – unverändert seit Runde 1, in der Doku als Annahme
  geführt (C6-2 `project-sync.md:294`).
- Codex-Matcher `apply_patch` (`hook_install.rs`, unverändert) – gestützt durch `:640-641`.

## 9. Gelesene Dateien

- Auftrag `/tmp/aw/t2r2/full_r3.md`.
- Planung: `docs/plaene/2026-12-08-project-sync/auftrag.md` (Anfang), `vier-augen-umsetzung-review-r3.md` (ganz),
  `fortschritt.md` (ganz), `plan.md` (C4 `:618-630`, C5 `:670-700`, C6 und C7 `:833-923`, Suche „Idle“/„B-21“),
  `vier-augen-plan-review-7.md` (Suche N7-03), `suite-zuordnung.md` (M6–M8 `:274-316`, Zeile M4-70 `:221`, Nachtrag
  `:395-421`).
- Referenz und Doku: `docs/refs/project-sync-vorbilder-2026-12-08.md` (Überschriften, §1.3 `:109-133`, Nachtrag
  `:622-654`), `docs/oberflaechen/project-sync.md` (Kopf `:1-8`, 4.5 `:146-162`, C6 `:293-302`, Grenzen
  `:352-413`, Ablagen `:431-432`, Suchen), `docs/tests/register.tsv` (Zeilen der Tests in Abschnitt 6, Diff).
- Code R3 (unter `native/crates/cli/src/cli/`): `hook_project.rs`, `hook_project_stop.rs`, `hook_project_tests.rs`
  (ganz), `mcp/project_guard.rs` (ganz), `mcp/project_guard_tests.rs` (`:1-82`, `:229-284`), `mcp/project_tool.rs`
  (ganz), `mcp/project_tool_tests.rs` (Diff), `mcp/mask_layer_guard.rs` (`:30-160`, Fassung `35732f0c` `:40-90`),
  `mcp/mask_layer.rs` (`:84-170`), `mcp/server.rs` (`:100-150`, `:315-345`), `mcp/project_tool_args.rs` (Suche),
  `project_cli.rs` (`:158-186`, `:386-420`, Diff), `project_cli_tests.rs` (Diff), `plugin/assets/SKILL.md` (`:12`,
  `:20-39`).
- Engine (nur für R3-B-01 und Befunde): `project/core/work.rs` (`:50-200`, `:240-380`), `project/core/policy.rs`
  (`:216-236`), `project/os/shared/start.rs` (`:150-240`, `:288-380`), `submit.rs` (`:60-300`), `member_reply.rs`
  (`:60-160`), `member_reply_tests.rs` (Diff), `pair_gate.rs` (`:245-295`), `service.rs` (`:195-225`, `:270-305`),
  `store.rs` (`:87-217`, `:257-272`), `members.rs` (`:423-448`), `members_place.rs` (`:10-60`), `members_join.rs`
  (`:230-275`), `env.rs` (Suche `runner`); `native/crates/core/src/support_dirs.rs` (`:55-79`).
- Extern: Context7 `/websites/code_claude` (Claude-Code-Hooks: PostToolUse, PostToolUseFailure), abgerufen 2026-12-08.

## 10. Offene Fragen

1. Beendet die Ablehnung einer Berechtigungsabfrage in Claude Code den Zug ohne `Stop` (Grundlage des Fehlerfalls
   R32-N-02)? Die Referenz belegt das Auslassen von `Stop` nur für die Unterbrechung durch den Nutzer und für
   API-Fehler (`:111-112`).
2. Sendet Codex bei Ablauf von `tool_timeout_sec` eine MCP-Abbruchmeldung (`notifications/cancelled`)? Weiter offen
   (Referenz `:652-654`); davon hängt ab, ob ein abgebrochener `submit` oder `resolve` im Server weiterläuft (A-24).
3. Führt Codex Hooks aus `config.toml` und `requirements.toml` gemeinsam aus? Weiter Annahme (Referenz `:647-651`);
   Folge laut Referenz, falls nicht: keine Schutzlücke.
