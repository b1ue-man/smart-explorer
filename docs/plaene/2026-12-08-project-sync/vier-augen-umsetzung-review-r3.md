# Tor 2 – Umsetzungsprüfung Bereich R3 (Agenten-Oberflächen)

Datum: 2026-12-08. Prüfer: unabhängiger Prüfer (delegierte Vier-Augen-Prüfung, Bereich R3 von R1–R4).
Kandidat: `9856e813..35732f0c4ba01b0a1c2b179d599e8a33ced30b0b` auf `main` (lokal, nicht gepusht). Alle
`Datei:Zeile`-Angaben beziehen sich auf den Stand `35732f0c`; Pfade ohne Präfix liegen unter
`native/crates/cli/src/cli/`.

Bereich R3: MCP-Werkzeug `project`, `project_guard` an den MCP-Schreibstellen mit Hinweis, Arbeitswurzel
`project://`, Aufrufnotizen, Claude-Code- und Codex-Hooks (PreToolUse-Projektprüfung, PostToolUse-Projektgruppe,
Stop-Hook mit Sitzungsvermerken und Freigabe nach Blockaden), Installation auch verwaltet, CLI `se project …`
(M6, M7, M8).

Arbeitsweise: Das Werkzeug `skill_message` des Arbeitsweise-MCP war in dieser Umgebung nicht aufrufbar (Suche nach
dem Werkzeug ohne Treffer; der Skill `arbeitsweise` war durch die Rechteregeln gesperrt). Den Lader `adapter.mjs read`
habe ich auftragsgemäß nicht ohne eigene Lauf-ID ausgeführt. Die Prüfung folgt deshalb nur diesem Auftrag und
`AGENTS.md`.

Grundlage, nicht wiederholt: `cargo check --workspace --all-targets` Linux und `x86_64-pc-windows-gnu` ohne Fehler,
die sechs Warnungen bestehen unverändert seit `9856e813`, `python3 native/test-register.py` meldet 7276 registrierte
Tests, rustfmt angewendet (alles laut Hauptagent, 2026-12-08). Kein Test lief; das Verhalten ist aus dem Quelltext
beurteilt.

## Urteil

**Urteil: revisions**

Zählung: P0 = 0, P1 = 1 (R3-B-01), P2 = 9 (R3-N-01 bis R3-N-09).

## 1. Befunde

### R3-B-01 (P1) – Sitzungsvermerke sind an keinen Auftrag gebunden; eine Sitzung aus einem früheren Auftrag wird im nächsten Auftrag festgehalten

- Planstelle: C6 „Beteiligte Sitzungen (B2-15, B3-12)“: „Ein Auftrag, der über CLI/Desktop/Android gestartet wurde,
  hält erst die Sitzungen fest, die danach in Arbeitsordnern schreiben.“ und „So werden fremde Sitzungen nie über
  Vermutungen festgehalten.“; Modulkommentar `hook_project_stop.rs:7-8` („In `Idle` the session's mark is dropped, so
  the next order holds only the sessions that take part in it.“).
- Beleg:
  - Ein Vermerk entsteht in `hook_project.rs:283-302` (`mark`) und trägt weder Folgenummer noch Startzeit des Auftrags
    (`engine/src/project/core/work.rs:155-173`, `SessionMark`: nur `session_id`, `host`, `stop_blocks`,
    `free_next_stop`, `last_ms`, `released_ms`).
  - Entfernt wird ein Vermerk an genau einer Stelle: beim Stop derselben Sitzung im Zustand `Idle`
    (`hook_project_stop.rs:117-121`). Eine Suche nach `.sessions` in `engine/src/project` und `cli/src/cli` findet
    keine weitere entfernende Stelle; `start` setzt `WorkState::Active` und behält `sessions`
    (`engine/src/project/os/shared/start.rs:195-215` Hauptgerät, `:316-330` Mitglied).
  - `stop_decision` hält jede vermerkte Sitzung fest, sobald `holds_sessions()` gilt (`hook_project_stop.rs:109-137`;
    `work.rs:112-120`: `Active`, `Submitting`, `Conflicts` ohne `waiting_for_hub`).
- Fehlerfall (Eingabe/Zustand → falsches Ergebnis):
  1. Mitglied X, Sitzung A: `project start`, Schreiben, `project submit` → Zustand `Submitted`. Stop von A in
     `Submitted` → frei, Vermerk bleibt (`hook_project_stop.rs:117-121` entfernt nur in `Idle`). Das Hauptgerät
     antwortet, X wird `Idle`. Bevor A erneut stoppt, startet der Nutzer im Desktop-Fenster (oder Sitzung B) einen neuen
     Auftrag → `Active`. Der Nutzer stellt Sitzung A danach eine fremde Frage; A stoppt → Blockade „… ist aktiv und diese
     Sitzung arbeitet daran – erst `project submit` …“, obwohl A am neuen Auftrag nicht beteiligt ist.
  2. Dasselbe nach einer Nutzerunterbrechung: Claude Code führt `Stop` bei Unterbrechung nicht aus
     (`docs/refs/project-sync-vorbilder-2026-12-08.md` §1.3), der Vermerk wird dann nie in `Idle` entfernt.
  3. Konflikte eines Hintergrundlaufs ohne Auftrag (`work.rs:64`: „Open conflicts of the last submit or a background
     run“) halten ebenfalls jede Sitzung mit einem alten Vermerk fest.
  Folge: Die Begründung des Hooks weist die fremde Sitzung an, `project submit` auszuführen; das gibt den Auftrag eines
  anderen Agenten oder des Nutzers vorzeitig ab (T9: alle Agenten des Geräts teilen den Auftrag). Kein unmittelbarer
  Datenverlust (Abgleich mit Versionen), aber ein Verstoß gegen eine ausdrückliche Planentscheidung mit einer
  schädlichen Handlungsanweisung; die Liste `sessions` wächst zudem ohne Grenze (jede beendete Sitzung bleibt).
- Verlangte Änderung: Vermerke an den Auftrag binden und alte Vermerke beim Stop nicht mehr werten. Randbedingung: Der
  Vermerk für `project start` entsteht im PreToolUse **vor** dem Start (`hook_project.rs:115-117`); ein einfaches Leeren
  von `sessions` in `start` würde die startende Sitzung verlieren. Möglich ist z. B.: Vermerk trägt die Folgenummer des
  laufenden Auftrags (bei `start` im Vermerk „offen“, beim nächsten Stop oder Hookaufruf derselben Sitzung auf die dann
  laufende Folgenummer gesetzt), und `stop_decision` hält nur Vermerke mit der Folgenummer des laufenden Auftrags bzw.
  bei `Conflicts` mit der Folgenummer des abgegebenen Auftrags; Vermerke älterer Folgenummern werden entfernt.
  Zusätzlich ein Suite-Fall: A beteiligt an Auftrag n, Zustand `Submitted` → `Idle` ohne Stop von A, neuer Auftrag n+1
  über CLI → Stop von A frei.

### R3-N-01 (P2) – Plugin-Skill nennt die Grenzen des Einfrierens aus B7-01 nicht

- Planstelle: Tor-1-Bedingung B7-01, Einarbeitung `plan.md:1165`: „Share-Exec (auch MCP `exec`/`shell` mit entferntem
  Ziel), Bildschirmfernsteuerung und Zugänge außerhalb von se als Grenze in Doku und Skill (M6, M11)“.
- Beleg: `plugin/assets/SKILL.md:27-37` nennt nur „Shell-Befehle (`shell`, `exec`) prüft Project Sync nicht.“
  (`:37`). Das ist die Grenze der Schreibregeln (B-14), nicht die Grenze des Einfrierens anderer Geräte. Die
  Werkzeugbeschreibung `mcp/project_tool.rs:26-44` enthält ebenfalls nichts dazu. Die Oberflächen-Doku nennt die
  Grenze (`docs/oberflaechen/project-sync.md` C4-1), ist aber nicht Teil des Kandidaten (R3-N-02).
- Fehlerfall: Agent auf dem Hauptgerät führt per MCP `exec` mit Ziel `share://direct/<X>/…` einen Formatierer im
  Arbeitsordner des eingefrorenen Mitglieds X aus; der Skill sagt ihm nicht, dass dieser Weg das Einfrieren umgeht.
- Verlangte Änderung: Ein Satz in SKILL.md (und knapp in der Werkzeugbeschreibung, sofern die Länge es erlaubt):
  „Das Einfrieren eines anderen Geräts schützt nur vor Dateizugriffen über Share; `exec`/`shell` mit entferntem Ziel,
  Bildschirmsteuerung und Zugänge außerhalb von se werden nicht eingefroren – in einem eingefrorenen Arbeitsordner eines
  anderen Geräts nichts über diese Wege ändern.“

### R3-N-02 (P2) – Die Auswirkungen von A-24, A-25, A-27 und A-28 sind für Nutzer und Agenten nicht dokumentiert

- Planstelle: Abweichungen A-24 („Grenze in der Doku“), A-25, A-27, A-28 (`fortschritt.md:109-122`).
- Beleg:
  - `docs/oberflaechen/project-sync.md` ist im Arbeitsbaum unverfolgt (`git status`: `?? docs/oberflaechen/project-sync.md`;
    `git ls-tree 35732f0c` enthält die Datei nicht), obwohl `docs/ARCHITEKTUR.md:148` und `docs/TODO.md:52` des
    Kandidaten auf sie verweisen. Die Fassung im Arbeitsbaum meldet M6–M10 als offen (`project-sync.md:5`) und trägt
    für R3 nur Platzhalter `BELEG-FOLGT-M6`, `-M7`, `-M8` (z. B. `:94`, `:95`, `:149`, `:165-188`).
  - A-24: `resolve` wartet bis 600 s (`engine/src/project/os/shared/run_lock.rs:17`), `submit` auf einem Mitglied bis
    600 s (`submit.rs:23`); Codex bricht nach 60 s ab. Die Werkzeugbeschreibung `mcp/project_tool.rs:26-44` warnt nicht
    (anders als `WAIT` in `mcp/catalog.rs:86` für die Job-Werkzeuge).
  - A-27: der einmalige Elevationsdialog nach dem Update steht nur in `fortschritt.md:118-120`.
  - A-28: dass `se project rules` die Regeln nicht leeren kann, steht nirgends (siehe R3-N-08).
- Fehlerfall: Ein Codex-Agent ruft `project resolve`; nach 60 s meldet Codex einen Fehler, die Aktion läuft im Server
  weiter (oder wird abgebrochen, falls Codex eine Abbruchmeldung sendet – nicht belegt). Der Agent hält die Lösung für
  gescheitert und wiederholt sie.
- Verlangte Änderung: `project-sync.md` in den Kandidaten aufnehmen, Platzhalter für M6–M8 durch `Datei:Zeile`
  ersetzen und je Abweichung A-24, A-25, A-27, A-28 eine Grenze eintragen; in der Werkzeugbeschreibung von `project`
  ein Satz zu langen Aktionen („`start`, `submit`, `resolve` können länger als 60 s dauern; nach einer Zeitüberschreitung
  erst `status` lesen, nicht wiederholen“).

### R3-N-03 (P2) – Aussagen zu Host-Verträgen, die die Referenz `project-sync-vorbilder-2026-12-08.md` nicht stützt

Die Referenz behandelt für Claude Code nur `Stop`, `SubagentStop`, `asyncRewake`, PreToolUse und
SessionStart/UserPromptSubmit (§1.2–§1.7), für Codex nur Ereignisse, Konfiguration, `Stop`/`SubagentStop` und
Fehlendes (§2.1–§2.3). Nicht gestützt sind:

1. Claude Code PostToolUse-Ausgabe `{"decision":"block","reason":…}` und das Eingabefeld `tool_use_id`
   (`hook.rs:206-219`, `hook_project.rs:255-267`). Eigene Gegenprobe (Context7 `/websites/code_claude`, abgerufen
   2026-12-08, Seite `code.claude.com/docs/en/hooks`, „PostToolUse decision control“, „PostToolUse hook input JSON
   payload“): `decision: "block"` fügt `reason` neben das Werkzeugergebnis, `tool_use_id` steht in der Eingabe. Die
   Aussage ist damit belegt, aber nicht in der Referenz festgehalten.
2. „A plugin's or skill's copy of the same handler stays separate“ (`hook_project_stop.rs:10-12`, Begründung von
   A-27): in der Referenz nicht enthalten, von mir nicht geprüft.
3. Codex führt Hooks aus `config.toml` und `requirements.toml` gemeinsam aus (`hook_project_stop.rs:12-13`): die
   Referenz nennt nur `hooks.json`/`config.toml` je Ebene und „Mehrere passende Command-Hooks … starten gleichzeitig“
   (§2.1); `requirements.toml` kommt nicht vor (sie steht in `docs/refs/agenten-sperre-elevation-2026-11-28.md`, nicht
   in meinem Lesebereich).
4. Codex PostToolUse mit `decision: "block"` ersetzt die Werkzeugausgabe (`plan.md:648-652`, `hook_project.rs:12-14`):
   Planaussage mit Quelltextbeleg, in der Referenz nicht enthalten.
5. Codex-Matcher `apply_patch` (`hook_install.rs:271-273`): Die Referenz nennt nur die Matcher-Aliasse `Edit` und
   `Write` und „`tool_name` bleibt `apply_patch`“ (§2.3); ob der Matchertext `apply_patch` selbst trifft, steht dort
   nicht.
- Verlangte Änderung: Die Referenz um die Punkte 1–5 mit Quelle und Abrufdatum ergänzen; Punkt 5 am Codex-Quelltext
  klären und, falls nur die Aliasse treffen, den Matcher auf `apply_patch|Edit|Write` ändern (Hash und Schlüssel folgen
  dann automatisch, `hook_install.rs:323-349`).

### R3-N-04 (P2) – PostToolUse meldet „Änderung ausgeführt.“ auch nach einem gescheiterten Host-Schreibwerkzeug

- Planstelle: C4 „Stellen Host-Hooks“ Nr. 2 („Unterbrechungshinweis nach ausgeführtem Schreiben“).
- Beleg: `hook_project.rs:163-194` wertet `tool_response` nicht aus. Laut Claude-Code-Doku (Context7, 2026-12-08,
  „PostToolUse hook input JSON payload“) gilt: „for a failed call, tool_response is the error text as a string“.
- Fehlerfall: `Edit` in `src/a.rs` ohne Auftrag scheitert (z. B. `old_string` nicht gefunden) → Hook antwortet
  „Änderung ausgeführt. Project Sync: Kein Arbeitsauftrag aktiv …“; der Agent liest eine falsche Erfolgsmeldung.
- Verlangte Änderung: Bei `tool_response` als Zeichenkette (Fehlertext) bzw. einem Fehlerkennzeichen keine Ausgabe,
  oder den Satz „Änderung ausgeführt.“ nur bei erkennbarem Erfolg voranstellen.

### R3-N-05 (P2) – Die Maskensperre prüft die Ordnerangaben des Werkzeugs `project` nicht

- Planstelle: Matrix „MCP-Maskenschutz“ (Projektziele wie lokale Ziele geprüft, B2-03); Abschnitt (d) dieses Auftrags.
- Beleg: `mcp/server.rs:319-333` ruft `project_tool::project` ohne `mask_layer_guard::check`; `folder`,
  `hub_folder`, `member_folder` (`mcp/project_tool_args.rs:298-307`, `:257`) gehen ungeprüft an
  `members::create`/`join`/`add_member`; dort keine Maskenprüfung (Suche nach `masks`/`guard` in `members.rs`,
  `members_join.rs`: nur `host_setting_tails` und Store-Sperren). Lesen einer Fassung eines anderen Geräts über
  `project://…` ist frei, weil sie keinen `local_path` hat (`mcp/mask_layer_guard.rs:57-61`).
- Fehlerfall (Annahme, nicht durchgespielt: ein zweites Gerät mit angenommenem Direktkontakt und `join` dort, etwa
  per `exec` auf dem Peer): Agent legt bei aktiver Maskenliste ein Projekt mit `folder` = geschützter Ordner und
  Arbeitsordner `.` an, das Mitglied gleicht ihn ab, der Agent liest die Kopie des Mitglieds über die Projektsicht.
  Annahme, nicht geprüft: ein gleichartiger Weg besteht schon über `se sync` im Werkzeug `se`
  (`mask_layer_guard.rs:153-187` prüft dort nur se-Daten und Host-Einstellungen).
- Verlangte Änderung: Bei aktiver Maskenliste `folder` von `create`/`join` mit `Reach::Tree` gegen die geschützten
  Orte prüfen (wie Schreibziele), oder die Grenze in Doku und Werkzeugbeschreibung nennen.

### R3-N-06 (P2) – Zeitfenster zwischen Schreibprüfung und Schreiben

- Planstelle: C4 „Schreibregeln“, Matrix „MCP-Schreibwerkzeuge“.
- Beleg: `mcp/project_guard.rs:103-120` prüft vor dem Schreiben ohne Sperre über das Schreiben hinweg
  (`file_write.rs` `write`: Prüfung, danach Veröffentlichung); ebenso der PreToolUse-Hook vor dem Host-Werkzeug.
- Fehlerfall: MCP `write` in `docs/x.md` (kein Arbeitsordner) wird in `Idle` erlaubt; zwischen Prüfung und
  Veröffentlichung startet eine andere Sitzung einen Auftrag; die Datei entsteht während `Active` außerhalb der
  Arbeitsordner. Auf dem Hauptgerät kann ebenso ein Schreiben in einen Arbeitsordner nach `start`, aber vor
  `confirmed` landen. Kein Datenverlust (Abgleich mit Versionen), nur eine Regelverletzung im Millisekundenfenster.
- Verlangte Änderung: Als Grenze dokumentieren (Hook und MCP gleichermaßen); keine Codeänderung verlangt.

### R3-N-07 (P2) – Hook und Werkzeug lesen `project` unterschiedlich

- Planstelle: C6 „Zuordnung zum Projekt (B3-12)“.
- Beleg: Das Werkzeug kürzt Leerraum (`mcp/project_tool_args.rs:314-320`), der Hook nicht
  (`hook_project.rs:206`, `store.find(name)` mit ungekürztem Wert, Fehler still verworfen `:213-215`).
- Fehlerfall: `project start` mit `project: "Demo "` startet den Auftrag, die Sitzung wird nicht vermerkt und beim Stop
  nicht festgehalten (solange sie danach nur über se-Werkzeuge mit relativem Pfad unter Codex schreibt, auch nie).
- Verlangte Änderung: Im Hook `trim()` wie im Werkzeug.

### R3-N-08 (P2) – A-28: Die CLI kann die Regeln nicht leeren; MCP verhält sich anders

- Planstelle: A-28, C7 (gleiche Fähigkeiten je Oberfläche).
- Beleg: `project_cli.rs:172-182` (`rules`, `required = true, num_args = 1..`) und `:159-170` (`folders`);
  `mcp/project_tool_args.rs:330-333` (`required_list`) nimmt eine leere Liste `[]` an.
- Fehlerfall: Ein Nutzer will alle eigenen Regeln entfernen und nur die Standardliste behalten: `se project rules Demo`
  wird abgelehnt, ein leerer Wert `""` wird als Regel übergeben; über MCP gelingt `rules: []`.
- Verlangte Änderung: In der CLI eine ausdrückliche Form zum Leeren (z. B. `--clear`) oder die Abweichung als Grenze
  dokumentieren; MCP und CLI gleich verhalten lassen.

### R3-N-09 (P2) – `project_guard` lässt bei unlesbarer Projektliste alles zu

- Planstelle: C4 „Schreibregeln“, Fehlerverhalten; Oberflächen-Doku C4-16 (Schreibprüfung lehnt bei belegter Sperre ab).
- Beleg: `project_guard.rs:104` stützt sich auf `write_check_local_in`, das über `ProjectStore::containing_all` geht;
  dieses gibt bei einem Lesefehler der Liste eine leere Liste zurück (`engine/src/project/os/shared/store.rs:157-159`),
  die Prüfung meldet „außerhalb jedes Projekts“ und erlaubt. Der Hook unterscheidet dagegen den Lesefehler
  (`hook_project.rs:321-326`).
- Fehlerfall: Ein beschädigter Projekteintrag macht `load()` fehlerhaft; während eines Auftrags erlaubt MCP `write`
  außerhalb der Arbeitsordner ohne Meldung.
- Verlangte Änderung: Für die Schreibprüfung eine Variante, die den Lesefehler als `Err` liefert (Schnittstelle zu R1/R2,
  Engine); mindestens als Grenze dokumentieren.

## 2. Prüfung (a): Vollständigkeit gegen Plan und Tor-1-Bedingungen

| Planstelle | Stand | Beleg |
|---|---|---|
| C4 „Stellen MCP“: `project_guard::check(target, Change)` an allen Schreibstellen, `copy` nur Ziel, `move` Quelle und Ziel, Hinweis vorangestellt | erfüllt | `mcp/file_tools.rs` (`mkdir` Entry, `remove` Tree), `mcp/file_write.rs` (`write`, `edit` Entry), `mcp/patch_tool.rs` `Plan::file` (Add/Update Entry, Delete und Quelle eines Moves Tree, Ziel Entry), `mcp/replace_tool.rs` (Tree, nicht bei `dry_run`), `mcp/replace_tool_journal.rs` `undo_guarded` (Tree), `mcp/transfer_tools.rs` → `project_guard.rs:89-99`; Hinweis `project_guard.rs:177-194`, `:219-238`; Aufruf je Werkzeugaufruf `mcp/server.rs:139-150` |
| C4 „Stellen Host-Hooks“ Nr. 1–3, Fehlerverhalten, Werkzeuge, Ausgabe | erfüllt mit R3-N-04 | Ablauf `hook.rs:92-150`; Projektteil vor dem Masken-Frühausgang `hook.rs:135`, `:155-167`; `catch_unwind` `hook_project.rs:86-100` (wirksam, `panic = "unwind"` in `native/Cargo.toml:490`); Werkzeuge `hook_policy.rs:98-125`, `hook_project.rs:360-387`, `apply_patch`-Kopfzeilen `:450-477` |
| C6 Stop-Hook: Reihenfolge, `SubagentStop` stumm, Beteiligung (a)(b)(c), Zustände, Ausgabe frei, `wait`, Endlosschutz 8, Fehler → frei, Handler ohne `onFailure`, Installation | erfüllt mit R3-B-01 | `hook.rs:92-129`; (a) `hook_project.rs:197-222`; (b) `:126-154`; (c) Claude `:255-267` mit `project_guard.rs:208-216`, Codex `:227-252`; Entscheidung `hook_project_stop.rs:109-137`; Ausgabe `hook.rs:223-232`, `hook_project.rs:77-82`; `hook_install.rs:193-200` (Stop-Handler ohne `onFailure`); Claude `hook_install.rs:218-232`; verwaltet `hook_managed.rs:129-144`, `:149-181`; Codex Benutzer `plugin/codex_hooks.rs:76-160`, `:178-221` |
| C7 MCP-Zeile: 15 Aktionen, `project` Pflicht außer 4, Anleitung in Beschreibung und Skill, `INSTRUCTIONS` unverändert, `root set project://` | erfüllt mit R3-N-01 | `mcp/project_tool_args.rs:130-149`, `:239-321`; `mcp/project_tool.rs:26-44`; `plugin/assets/SKILL.md:27-37`; `INSTRUCTIONS` im Diff unberührt, Längentest `mcp/catalog_tests.rs:53`; `mcp/root_path.rs:219-221`, `mcp/root_tool.rs:129-132` |
| C7 CLI-Zeile: 14 Unterbefehle ohne `wait`, `--json` | erfüllt (A-28 siehe R3-N-08) | `project_cli.rs:57-90`, `:52-54` |
| M6 Abnahmesignale | im Code angelegt | Tests `mcp/project_tool_tests.rs`, `mcp/project_guard_tests.rs` (sechs Fälle, u. a. „ohne Projekte unverändert“, `copy` aus Arbeitsordner) |
| M7 Abnahmesignale | im Code angelegt | `hook_project_tests.rs` (sieben Fälle inkl. Codex relativ/absolut/`project://`, `Submitted` frei, `wait`, 8 Blockaden, unlesbarer Zustand), `hook_tests.rs` (Routen inkl. `SubagentStop`, se `shell` → Job-Weg), `hook_managed_tests.rs`, `plugin/codex_hooks.rs:275-330` |
| M8 Abnahmesignale | im Code angelegt | `project_cli_tests.rs` (`--help`, Argumente, `create`/`status --json`) |
| N7-03 (Teile mit Wirkung in R3) | erfüllt | Nr. 4: eine Fassung `StartReport` (`engine/.../start.rs:53-69`), CLI-Ausgabe `project_cli_output.rs:182-199`, MCP gibt den Bericht als JSON (`mcp/project_tool.rs:97-101`, `:117-119`); Nr. 9: zurückgezogene Lösungsanfragen stehen in `notes` (`start.rs:331-335`) und werden in CLI („Hinweis“) und MCP ausgegeben; Nr. 2: `status` liest keine Mitgliedszustände – die CLI/MCP-Ausgabe zeigt nur den Bericht. Nr. 1, 3, 5–8, 10 betreffen keine Datei von R3. |
| B7-01 (Skill-Anteil, zu M6) | nicht erfüllt | R3-N-01 |

## 3. Prüfung (b): Abweichungen A-24 bis A-28

| Abweichung | Begründet | Wirkung dokumentiert für Nutzer/Agenten |
|---|---|---|
| A-24 Wartezeiten im MCP-Aufruf (`start`, `submit`, `resolve` blockierend; Abbruch über `context.ct`, `mcp/server.rs:319-333`) | vertretbar: kein Datenverlust; ein Abbruch erreicht die Engine (`cancel` bis in `submit.rs`, `resolve.rs`) | nein – R3-N-02 |
| A-25 Grenzen der Schreibprüfung (`shell` mit `project://`-Wurzel, teilweiser `apply_patch`, Notiz von `replace undo` nach dem Hook) | begründet; `apply_patch` prüft alle Dateien vor dem ersten Schreiben (`patch_tool.rs` `Plan::file`), ein Teilfehler entsteht erst beim Veröffentlichen | nur in `fortschritt.md` – R3-N-02 |
| A-26 `Err` der Schreibprüfung im Hook → keine Entscheidung | begründet, folgt C4 „Fehlerverhalten“ und M7 („unlesbarer Projektzustand → Werkzeug erlaubt“); Umsetzung `hook_project.rs:139-159` | Oberflächen-Doku C4-17 (Datei nicht im Kandidaten, R3-N-02) |
| A-27 doppelte Stop-Läufe, Wiederholung der Antwort 30 s | begründet; Umsetzung unter Store-Sperre (`hook_project_stop.rs:68-88`, `:188-215`); Herleitung stützt sich auf Aussagen außerhalb der Referenz (R3-N-03 Nr. 2, 3); Elevationsdialog nach Update | Dialog nur in `fortschritt.md` – R3-N-02 |
| A-28 CLI `folders`/`rules` mit mindestens einem Wert, `resolve` Code 1 bei `ok: false` | Code 1 begründet (`project_cli.rs:408-416`); Pflichtwert verhindert das Leeren ganz | nein – R3-N-08 |

## 4. Prüfung (c): Zerstörungsfreiheits-Matrix für die Zeilen von R3

| Matrixzeile | Erhalten? | Beleg |
|---|---|---|
| MCP-Schreibwerkzeuge (ohne Projekte erlaubt) | ja | `project_guard.rs:103-106`: ohne enthaltendes Projekt `Ok(())`; Test `project_sync_task_guard_changes_nothing_without_projects`. Einschränkung R3-N-09 (Lesefehler = „ohne Projekt“). |
| MCP-Maskenschutz (Projektziele am eigenen lokalen Pfad) | ja | `mcp/mask_layer_guard.rs:53-74`; bisherige lokale Ziele unverändert (`local_path` ist bei allen bisherigen Konstruktoren `None`, `target.rs:57`, `:102`, `:141`, `:200`, `:233`). Lücke der Ordnerangaben R3-N-05. |
| CLI/MCP-Auflösung | ja | Sicht nur `ls`/`stat`/`cat` (`mod.rs` `Command::Ls/Stat/Cat`) und MCP `list`/`stat`/`read` (`mcp/file_tools.rs`), alle übrigen mit `Access::Plain` (`target.rs:164-167`, `mcp/targets.rs:85-89`); Job-Auflösung `resolve_for` unverändert `Plain`. |
| Ortsauflösung `project://` | ja | `target.rs:204-206`, `:238-265`; Arbeitswurzel teilt keine Verbindung (`mcp/root_path.rs:58-63`), jede Anfrage löst neu auf. |
| Hooks (Masken-PreToolUse, Job-PostToolUse) | ja | Maskenentscheidung unverändert hinter `decide_input` (`hook.rs:155-180`, alter Inhalt von `run`); Job-Hook nur noch für `shell`/`exec` (`hook.rs:96-105`) – bisher war nur diese Gruppe installiert (`hook_install.rs:166-178`), daher ohne Wirkung auf bestehende Installationen; ohne Projekt keine Ausgabe (`hook_project.rs:123-125`, `:177-179`). |
| Verwaltete Hook-Installation | ja | `hook_managed.rs:129-144` (Claude: bisherige `PreToolUse`-Gruppe unverändert, zwei neue Gruppen), `:149-181` (Codex: fremde Gruppen bleiben, nur se-Gruppen ersetzt), Entfernen `:183-214`; Zustand `outdated` bei alten Installationen (A-27). |
| Bestehende Codex-Benutzerinstallation | ja | Besitzsatz der `PreToolUse`-Gruppe bleibt auf oberster Ebene (`plugin/codex_hooks.rs:12-14`, `:35-41`, `:92-100`); Fingerprint einer Gruppe mit Matcher unverändert (`hook_install.rs:398-434`); fremde `Stop`-Gruppen bleiben (Test `codex_hooks.rs:279-326`). |
| MCP-Serveranweisungen ≤ 2 048 Byte | ja | `INSTRUCTIONS` nicht geändert; Test `mcp/catalog_tests.rs:53`. |
| Bestehende Sync-Setups, bisync-Walk und Baseline, Wiederholungen, Backups/Konfliktkopien | nicht berührt | R3 schreibt keine Setups und keinen Abgleichszustand; `se project` und MCP `project` rufen nur die Engine-API (`project_cli.rs:325-420`, `mcp/project_tool.rs:61-114`). `sync_jobs/compare.rs` (12 Zeilen geändert) liegt außerhalb der in diesem Auftrag genannten Matrixzeilen; nicht vertieft. |
| Abbruch | ja | MCP: `context.ct` → `AtomicBool` (`mcp/server.rs:319-333`); CLI: Strg+C setzt das Flag nur für `start`/`submit`/`resolve` (`project_cli.rs:310-321`); die Engine prüft es in ihren Warteschleifen (`submit.rs:54-108`, `resolve.rs:95-121`). |
| Rechte | ja | Hook schreibt nur unter `<AD>/projects/` (`stops/`, `calls/` über Engine, Arbeitsdatei unter Sperre); Kennung `tool_use_id` gegen Pfadangriffe geprüft (`engine/.../calls.rs:26-40`); Sitzungskennung nur als SHA-256 im Dateinamen (`hook_project_stop.rs:179-185`). |
| Windows/Linux/Android | ja | Groß/Klein-Vergleich im Hook `cfg!(windows)` (`hook_project.rs:347-356`) wie Engine `platform::fold_case`; Hook-Befehle je Plattform unverändert (`hook_install.rs:93-142`, `:236-244`); Android hat weder Hook noch CLI (C7). |

## 5. Prüfung (d): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

- Datenverlust: keiner gefunden. Die Schreibprüfung lehnt vor jedem Schreiben ab; `apply_patch` prüft alle Dateien vor
  der Veröffentlichung; `remove`/`move`-Quelle/`replace` prüfen als Baum (`Change::Tree`), sodass ein Baum, der
  `.se-project` enthält, abgelehnt wird (`engine/src/project/core/policy.rs:144-148`, `:161-165`).
- Sicherheit: R3-N-05 (Maskensperre und Ordnerangaben von `project`). Notiz-Dateinamen geprüft; Hook liest nur
  `<AD>/projects/` und – im Stop – die Länge der Datei `transcript_path` aus der Eingabe
  (`hook_project_stop.rs:168-177`, nur `metadata`).
- Nebenläufigkeit:
  - Sitzungsvermerke und Stop-Entscheidungen unter der Store-Sperre mit höchstens 5 s Wartezeit
    (`hook_project.rs:306-319`, `hook_project_stop.rs:68`); Kopien eines Stop-Ereignisses werden unter derselben
    Sperre einmal wiederholt.
  - Zeitfenster Prüfung → Schreiben: R3-N-06.
  - Codex setzt einen Zug nach einer Blockade fort (`stop_hook_active` bleibt `true`, Referenz §2.2); haben zwei
    aufeinanderfolgende Stops desselben Zuges dieselbe Eingabe und ändert sich die Länge der Transkriptdatei nicht
    (z. B. `transcript_path` = `null`), gilt der zweite als Kopie des ersten (`hook_project_stop.rs:168-201`) und
    zählt keine Blockade. Folge: höchstens eine verzögerte Freigabe nach 8 Blockaden; kein Befund.
  - Stale-Vermerke: R3-B-01.

## 6. Prüfung (e): Vertrag und Projektregeln

- Schichten: Alle neuen Dateien liegen in `crates/cli` (oberste Bibliotheksschicht) und nutzen `crate::project`
  (Engine) abwärts. Eine Suche nach `crate::cli`, `smart_explorer_cli`, `crate::gui` in `engine/src/project` ergibt
  keinen Treffer.
- `core/`: R3 enthält kein `core/`-Verzeichnis; die genutzte Entscheidung `engine/src/project/core/policy.rs` enthält
  keinen Plattformcode (`fold` als Parameter).
- `unwrap`/`expect`/`panic!` in Produktionspfaden: keiner in den geänderten R3-Dateien außerhalb von
  `#[cfg(test)]` (Suche je Datei; `patch_tool.rs`, `replace_tool_journal.rs`, `hook_install.rs`, `mcp/server.rs`
  vollständig). `codex_trust_hash` nutzt weiter `unwrap_or_default` (`hook_install.rs:340`, unverändert seit vorher).
- Dateigrößen (`wc -l`, `wc -c`, Stand `35732f0c`): alle neuen oder wesentlich geänderten Dateien unter 500 Zeilen und
  50 KiB; größte: `target.rs` 491 Z./17 078 B, `mcp/server.rs` 479/20 086, `hook_project.rs` 477/16 505,
  `hook_managed_tests.rs` 474/20 358, `hook_install.rs` 452/18 263. Ausnahme `mod.rs` 553 Zeilen (vorher 549, +4
  Zeilen = im Plan M8 erlaubte Ausnahme „≤ 4 Zeilen“).
- Testregister: alle 25 Tests `project_sync_task_*` in den R3-Dateien haben genau eine Zeile in
  `docs/tests/register.tsv` mit Suite `crates-task`: `hook_managed_tests.rs` (2), `hook_project_tests.rs` (7),
  `hook_tests.rs` (1), `mcp/mask_layer_guard.rs` (3), `mcp/project_guard_tests.rs` (6), `mcp/project_tool_tests.rs`
  (2), `plugin/codex_hooks.rs` (1), `project_cli_tests.rs` (3).

## 7. Gelesene Dateien

- Planung: `docs/plaene/2026-12-08-project-sync/auftrag.md`, `plan.md` (C4 `:560-670`, C6 `:833-904`, C7 `:905-923`,
  Tor-1-Tabelle Runde 7 `:1161-1172`, Matrix `:1174-1219`, M6–M8 in D), `vier-augen-plan-review-7.md` (N7-03 und
  Abschnitte 3–4), `fortschritt.md` (`:1-30`, `:95-166`); `docs/refs/project-sync-vorbilder-2026-12-08.md` (§1.2–§1.6,
  §2, §6, §7); `docs/oberflaechen/project-sync.md` (Arbeitsbaum, nur Suche); `docs/tests/register.tsv` (Suche).
- Code R3: `hook.rs`, `hook_install.rs`, `hook_managed.rs` (Diff), `hook_policy.rs` (Diff und Konstanten),
  `hook_project.rs`, `hook_project_stop.rs`, `hook_tests.rs`/`hook_project_tests.rs` (Suche), `plugin/codex_hooks.rs`,
  `plugin/assets/SKILL.md` (Diff), `mcp/project_guard.rs`, `mcp/project_tool.rs`, `mcp/project_tool_args.rs`,
  `mcp/server.rs`, `mcp/file_tools.rs`, `mcp/file_write.rs`, `mcp/patch_tool.rs`, `mcp/replace_tool.rs`,
  `mcp/replace_tool_journal.rs`, `mcp/transfer_tools.rs`, `mcp/catalog.rs`, `mcp/catalog_tests.rs`,
  `mcp/root_path.rs`, `mcp/root_tool.rs`, `mcp/targets.rs`, `mcp/mask_layer_guard.rs` (Diffs), `mcp.rs`, `mod.rs`,
  `target.rs` (Diffs), `project_cli.rs`, `project_cli_output.rs` (`start_lines`, `submit_lines`).
- Engine (nur Definitionen, denen ein Befund folgt): `engine/src/project/core/work.rs` (`:60-173`, `:180-300`),
  `core/policy.rs` (`:1-236`), `os/shared/work.rs`, `os/shared/store.rs` (`:140-200`), `os/shared/calls.rs`
  (`:26-70`), `os/shared/start.rs` (`:53-78`, `:190-230`, `:310-335`), `os/shared/service.rs` (`:160-190`),
  `os/shared/submit.rs`/`resolve.rs` (Suche `cancel`), Konstanten `run_lock.rs:17`, `submit.rs:23`;
  `native/Cargo.toml` (`:479-492`).
- Extern: Context7 `/websites/code_claude` (Claude-Code-Hooks, PostToolUse), abgerufen 2026-12-08.

## 8. Offene Fragen

1. Sendet Codex bei Überschreiten seiner Werkzeug-Zeitgrenze eine MCP-Abbruchmeldung (`notifications/cancelled`), die
   `context.ct` auslöst? Davon hängt ab, ob ein abgebrochener `resolve`/`submit` im Server weiterläuft (A-24).
2. Trifft der Codex-Matcher `apply_patch` selbst oder nur seine Aliasse `Edit`/`Write` (R3-N-03 Nr. 5)?
3. Führt Claude Code identische Handler aus Plugin und Managed Settings getrennt aus (A-27, R3-N-03 Nr. 2)?
4. Besteht der in R3-N-05 angenommene Weg über `se sync` mit einem geschützten Ordner schon vor diesem Kandidaten
   (dann ist R3-N-05 keine neue Lücke, sondern eine bestehende, die `project` verbreitert)?
