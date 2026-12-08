# Project Sync: Agenten-Hooks, Vorbilder und Standard-Ausschlüsse (abgerufen 2026-12-08)

Zweck: belegte Grundlage für das Merkmal „Project Sync“ (Nutzervorgabe vom 2026-12-08, Spracheingabe).
Die Nutzerpunkte sind hier mit Kürzeln benannt, damit jede Technik unten einem Punkt zugeordnet werden kann:

| Kürzel | Nutzerpunkt (aus den wörtlichen Auszügen) |
|---|---|
| N1 | Projektordner auf zwei oder mehr Geräten, der gesynct wird; „ähnlich“ wie TFS/TFVC (zentral, auschecken, bearbeiten, einchecken), „aber nicht gleich“. |
| N2 | Ein Agent im Project-Sync-Ordner sieht jede Datei, auch wenn sie nicht lokal liegt; es werden immer alle verbundenen Stände abgefragt; gleiche Dateien werden nicht doppelt übertragen. |
| N3 | Zusatzinstallationen (Node und vergleichbare Abhängigkeiten) bleiben lokal, sind standardmäßig ausgeschlossen und manuell einschließbar „wie ein Standard-Gitignore“. |
| N4 | `StartWork` mit Angabe des Ziels; in dem Moment wird der lokale Stand des Ordners eingefroren. |
| N5 | Nicht lokal liegende Dateien werden nicht dauerhaft gecacht, sondern nach einer festen Zeit verworfen. |
| N6 | `SubmitWork`: Die Dateien werden wieder gesynct; Konflikte gehen an den Agenten zurück, er muss sie lösen. |
| N7 | Ein eigener Hook stellt zusätzlich zu den Anweisungen sicher, dass ein Agent, der stoppt, während ein Arbeitsauftrag aktiv ist, wieder angestoßen wird. |
| N8 | Jetzt kein zusätzliches Checkout/Check-in und kein „Ghost“-Dateisystem; Platzhalter-Dateisystem ist „eine Überlegung für später“. |

Kennzeichnung in dieser Datei: **Belegt** = Primärquelle mit Fundstelle genannt. **Beobachtet** = Aufruf auf
dem Ubuntu-24.04-Server (Kernel 6.8.0-149, x86_64) am 2026-12-08 mit Ergebnis. **Unbelegt** = Lücke; die
genaue fehlende Tatsache steht dabei. **Folgerung** = eigene Ableitung aus belegten Aussagen, keine Quelle.
Ohne Kennzeichnung gilt eine Aussage als belegt durch die im Abschnittskopf genannte Quelle.

## 0. Quellen

Alle Quellen am 2026-12-08 abgerufen oder gelesen.

| Kürzel | Quelle | Version / Stand |
|---|---|---|
| CC-hooks | `https://code.claude.com/docs/en/hooks.md` | Doku-Stand 2026-12-08 (keine Versionsangabe auf der Seite; einzelne Merkmale nennen Mindestversionen) |
| CC-guide | `https://code.claude.com/docs/en/hooks-guide.md` | Doku-Stand 2026-12-08 |
| CC-tools | `https://code.claude.com/docs/en/tools-reference.md` | Doku-Stand 2026-12-08 |
| CC-env | `https://code.claude.com/docs/en/env-vars.md` | Doku-Stand 2026-12-08 |
| CC-plugref | `https://code.claude.com/docs/en/plugins-reference.md` | Doku-Stand 2026-12-08 |
| CC-bin | installierte Claude Code: `/usr/local/bin/claude` → `/opt/creativehub-provider-tools/releases/claude/2.1.339/claude`, `claude --version` = `2.1.339 (Claude Code)` | beobachtet 2026-12-08 |
| CX-hooks | `https://learn.chatgpt.com/docs/hooks.md` (Ziel der Weiterleitung von `https://developers.openai.com/codex/hooks`) | Doku-Stand 2026-12-08; die Seite nennt sich „release behavior reference“ |
| CX-src | `github.com/openai/codex`, Tag `rust-v0.174.0` (neuestes Release, veröffentlicht 2026-12-04T02:05:06Z), Commit `2d42293d1d32079068f1e4ed8aa70fdbf146ec01`; Dateien `codex-rs/hooks/schema/generated/stop.command.{input,output}.schema.json`, `codex-rs/hooks/src/events/stop.rs`, `codex-rs/hooks/src/events/common.rs`, `codex-rs/protocol/src/hooks.rs`, `codex-rs/core/src/session/turn.rs`, `codex-rs/features/src/lib.rs` | gelesen 2026-12-08; installiert ist `codex-cli 0.166.0` (beobachtet) |
| VORREF | `docs/refs/agenten-sperre-elevation-2026-11-28.md` (Claude Code 2.1.332, Codex 0.166.0) | nur für `NotebookEdit`-Eingabefelder übernommen |
| TFVC-ws | `https://learn.microsoft.com/en-us/azure/devops/repos/tfvc/decide-between-using-local-server-workspace?view=azure-devops` | Azure DevOps Services / Server / Server 2022; `updated_at` 2026-05-07 |
| TFVC-co | `…/repos/tfvc/checkout-or-edit-command?view=azure-devops` | wie oben, `updated_at` 2026-05-07 |
| TFVC-ci | `…/repos/tfvc/checkin-command?view=azure-devops` | wie oben, `updated_at` 2026-05-07 |
| TFVC-get | `…/repos/tfvc/get-command?view=azure-devops` | wie oben, `updated_at` 2026-05-07 |
| TFVC-res | `…/repos/tfvc/resolve-command?view=azure-devops` | wie oben, `updated_at` 2026-05-07 |
| TFVC-ign | `…/repos/tfvc/add-files-server?view=azure-devops`, Abschnitt „Customize which files version control ignores“ | wie oben, `updated_at` 2026-05-07 |
| P4-edit | `https://help.perforce.com/helix-core/server-apps/cmdref/current/Content/CmdRef/p4_edit.html` | P4 CLI Documentation 2026.2 (veröffentlicht 2026-12-01) |
| P4-sub | `…/CmdRef/p4_submit.html` | 2026.2 |
| P4-res | `…/CmdRef/p4_resolve.html` | 2026.2 |
| P4-sync | `…/CmdRef/p4_sync.html` | 2026.2 |
| P4-ign | `…/CmdRef/P4IGNORE.html` | 2026.2 |
| GIT-ign | `github.com/git/git`, Tag `v2.56.1`, `Documentation/gitignore.adoc` | Git 2.56.1 |
| GIT-merge | `github.com/git/git`, Tag `v2.56.1`, `Documentation/git-merge.adoc` und `Documentation/git-merge-file.adoc` | Git 2.56.1 |
| ST-ign | `https://docs.syncthing.net/users/ignoring.html` | „Written for v2.1.0“, Fußzeile `v2.1.0-26-gf020590` |
| ST-sync | `https://docs.syncthing.net/users/syncing.html` | v2.1.0 |
| ST-ver | `https://docs.syncthing.net/users/versioning.html` | v2.1.0 |
| ST-cfg | `https://docs.syncthing.net/users/config.html` | v2.1.0 |
| UN | `github.com/bcpierce00/unison`, Tag `v2.54.0` (veröffentlicht 2026-05-01): `doc/unison-manual.tex`, `src/files.ml` Z. 90–135, `src/recon.ml` Z. 169–179, `src/stasher.ml` Z. 27–33 und 122–127, `src/path.ml` Z. 195–201 | Unison 2.54.0; die frühere Handbuch-URL `cis.upenn.edu/~bcpierce/unison/download/releases/stable/unison-manual.html` antwortet HTTP 404 |
| MUT-doc | `https://mutagen.io/documentation/synchronization` und `…/synchronization/ignores` | Seiten ohne Versionsangabe |
| MUT-src | `github.com/mutagen-io/mutagen`, Tag `v0.18.1` (neuestes Release, 2025-02-24): `pkg/synchronization/core/ignore/ignore_vcs.go` Z. 9–15, `pkg/synchronization/version.go` Z. 29–36 und 135–153, `cmd/mutagen/sync/create.go` Z. 723 | Mutagen 0.18.1 |
| OD | `https://support.microsoft.com/en-us/office/save-disk-space-with-onedrive-files-on-demand-for-windows-0e6860d3-d9f3-4971-b321-7092438fb38e` | ohne Datum auf der Seite |
| SS | `https://learn.microsoft.com/en-us/windows/configuration/storage/storage-sense` | `ms.date` 2025-07-10, `updated_at` 2026-02-03 |
| CFAPI | `https://learn.microsoft.com/en-us/windows/win32/cfapi/build-a-cloud-file-sync-engine` | `ms.date` 2025-05-12 |
| DBX | `https://help.dropbox.com/sync/make-files-online-only` (aktualisiert 2026-09-15) und `https://help.dropbox.com/sync/admins-online-only-settings` (aktualisiert 2025-06-20) | Dropbox-Hilfe |
| PFS | `https://learn.microsoft.com/en-us/windows/win32/projfs/projected-file-system` und `…/projfs/cache-state` | `updated_at` 2025-04-15 bzw. 2025-03-13 |
| VFSG | `https://github.com/microsoft/VFSForGit` (README) | README-Stand 2026-12-08; die Seite zeigt keine Release-Nummer |
| GI | `github.com/github/gitignore`, Commit `34e7fdd2349595fbbdfa2fb4958a1bd2fb0d9303` (2026-12-04T21:49:54Z); Dateien siehe Abschnitt 4 | gelesen 2026-12-08 |
| FL | `github.com/flutter/flutter`, Commit `9a767ddae8a865c5f5713cf6bb8d45f7e7f5b45e` (2026-12-08T07:57:29Z): `packages/flutter_tools/templates/app/.gitignore.tmpl`, `packages/flutter_tools/templates/app/ios.tmpl/.gitignore` | offizielle Vorlage von `flutter create` |
| IGN | Crate `ignore` 0.4.32 (gesperrt in `native/Cargo.lock`, Anforderung `ignore = "0.4"` in `native/Cargo.toml` Z. 140): `https://docs.rs/ignore/0.4.32/ignore/gitignore/struct.GitignoreBuilder.html`, `…/struct.Gitignore.html`, `…/ignore/overrides/struct.OverrideBuilder.html`, `…/ignore/struct.WalkBuilder.html`; Signaturen aus dem veröffentlichten Crate `https://static.crates.io/crates/ignore/ignore-0.4.32.crate` (`src/gitignore.rs`, `src/overrides.rs`, `src/walk.rs`, `src/lib.rs`) | docs.rs-Seiten antworteten HTTP 200 |
| GS | Crate `globset` 0.4.18 (gesperrt in `native/Cargo.lock`, Anforderung `globset = "0.4"` in `native/Cargo.toml` Z. 122): `https://docs.rs/globset/0.4.18/globset/struct.GlobSetBuilder.html`, `…/struct.GlobBuilder.html`; Signaturen aus `https://static.crates.io/crates/globset/globset-0.4.18.crate` (`src/lib.rs`, `src/glob.rs`, `src/pathutil.rs`) | docs.rs-Seiten antworteten HTTP 200 |

## 1. Claude Code (Doku-Stand 2026-12-08, installiert 2.1.339)

### 1.1 Konfigurationsorte (CC-hooks „Hook locations“, CC-plugref „hooks“)

| Ort | Geltung |
|---|---|
| `~/.claude/settings.json` | alle Projekte des Nutzers |
| `.claude/settings.json` | ein Projekt, eincheckbar |
| `.claude/settings.local.json` | ein Projekt, nicht eingecheckt |
| Managed Policy Settings | organisationsweit |
| Plugin `hooks/hooks.json` | solange das Plugin aktiv ist |
| Skill-Frontmatter, Subagent-Frontmatter | während Skill bzw. Subagent läuft; ein `Stop`-Hook in Subagent-Frontmatter wird zu `SubagentStop` umgewandelt |

- Form in `settings.json`: `{"hooks": {"<Ereignis>": [{"matcher": "…", "hooks": [{"type": "command", "command": "…"}]}]}}`;
  drei Ebenen Ereignis → Matcher-Gruppe → Handler. Einträge aller Ebenen werden zusammengeführt, nicht ersetzt.
- Plugin: `hooks/hooks.json` trägt die Ereignistabelle unter einem obersten Schlüssel `"hooks"`; eine Datei ohne
  diesen Rahmen lädt nicht. Das Manifestfeld `hooks` in `.claude-plugin/plugin.json` nimmt einen Pfad, ein
  Inline-Objekt (ohne Rahmen) oder ein Array davon und wird **zusätzlich** zu `hooks/hooks.json` geladen.
  `${CLAUDE_PLUGIN_ROOT}` wird in `command` und in jedem `args`-Element ersetzt (Exec-Form ohne Shell, wenn
  `args` gesetzt ist).
- Hooks aus Settings, Managed Settings und Plugins laufen auch in Subagenten; deren Eingabe trägt `agent_id`
  und `agent_type`. `allowManagedHooksOnly` in Managed Settings sperrt Nutzer-, Projekt-, Local- und
  Plugin-Hooks (außer von Managed Settings zwangsaktivierten Plugins).
- Handler-Felder (Auswahl): `command`, `args`, `async`, `asyncRewake`, `shell`, `onFailure`
  (`"continue"`/`"block"`, ab 2.1.295), `timeout`.

### 1.2 Exit-Codes und JSON-Ausgabe (CC-hooks „Exit code output“, „JSON output“)

- Exit 0: JSON auf stdout wird angewendet (nur ein JSON-Objekt, sonst Klartext oder Parsefehler).
- Exit 2: „Blocking error“; auf blockierfähigen Ereignissen wird die Aktion gestoppt, stderr ist der Grund.
  Gibt der Hook zusätzlich JSON mit einer Blockentscheidung aus, gilt deren `reason`.
- Andere Exit-Codes: nicht blockierender Fehler, die Aktion läuft weiter, außer `onFailure: "block"`.
- Universelle Felder: `continue` (Standard `true`; `false` beendet die Verarbeitung), `stopReason`,
  `suppressOutput` („Has no effect“), `systemMessage`, `terminalSequence`.
- `additionalContext`, `systemMessage`, `initialUserMessage` und Klartext-stdout sind je auf 10 000 Zeichen
  begrenzt; darüber speichert Claude Code den Text in eine Datei und gibt Pfad plus 2 000 Zeichen Vorschau.
- Sonderregel für `Stop`, `SubagentStop`, `TaskCompleted`, `TeammateIdle` und Plugin-`UserPromptSubmit`: Ist stdout
  leer und enthält stderr `No such file` oder `can't open` (beliebige Schreibung), gilt Exit 2 als fehlendes
  Skript und damit als **nicht** blockierend. Die Doku empfiehlt dort JSON `decision: "block"` mit `reason` und
  Exit 0.

### 1.3 `Stop` (N7) (CC-hooks „Stop“, „Stop input“, „Stop decision control“; CC-guide „Stop hook hits the block cap“; CC-env)

- Auslöser: Der Hauptagent hat seine Antwort beendet. Läuft **nicht** bei Unterbrechung durch den Nutzer; bei
  API-Fehlern läuft stattdessen `StopFailure` (Ausgabe und Exit-Code werden dort ignoriert).
- Matcher: keiner („no matcher support“, feuert immer).
- Eingabe: gemeinsame Felder (`session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`,
  weitere gemeinsame Felder laut „Common input fields“) plus `stop_hook_active`, `last_assistant_message`,
  `background_tasks`, `session_crons`. `stop_hook_active` ist `true`, wenn Claude Code bereits wegen eines
  Stop-Hooks weiterläuft. `background_tasks`-Einträge: `id`, `type` (`shell`, `subagent`, `monitor`,
  `workflow`, `teammate`, `cloud session`, `MCP task`), `status`, `description`, `command`, `agent_type`,
  `server`, `tool`, `name`. `session_crons`-Einträge: `id`, `schedule`, `recurring`, `prompt`.
- Ausgabe, damit Claude **weiterarbeitet**:
  - `{"decision": "block", "reason": "…"}` – `reason` ist Pflicht bei `block` und sagt Claude, warum es
    weitermachen soll; oder
  - `{"hookSpecificOutput": {"hookEventName": "Stop", "additionalContext": "…"}}` – „Non-error feedback“, die
    Unterhaltung läuft weiter, das Transkript zeigt `Stop hook says: …`; oder
  - Exit 2 mit stderr; stderr wird wie `reason` an Claude gegeben.
  - `continue: false` hat Vorrang vor Exit 2: Claude beendet dann den Zug.
- Schleifenschutz: Nach acht aufeinanderfolgenden Fortsetzungen durch Stop-Hooks überstimmt Claude Code den
  nächsten Block und beendet den Zug; der Zähler wird bei jedem Werkzeugaufruf von Claude zurückgesetzt.
  `CLAUDE_CODE_STOP_HOOK_BLOCK_CAP` setzt die Grenze (Standard 8, `0` schaltet sie ab) und gilt für `Stop` und
  `SubagentStop`. Die Doku empfiehlt, `stop_hook_active` zu prüfen, um nicht auf eine Bedingung zu blockieren,
  die nie eintritt.
- Eingebaut: `/goal` ist eine sitzungsgebundene, promptbasierte Stop-Hook-Abkürzung.

### 1.4 `SubagentStop` (CC-hooks „SubagentStop“)

- Auslöser: ein Subagent hat geantwortet; Matcher auf `agent_type` (gleiche Werte wie `SubagentStart`). Ein
  Matcher mit Agententypen trifft keinen leeren `agent_type`; ein leerer, `""`- oder `"*"`-Matcher trifft auch
  Claude-Code-interne Agenten (Prompt-Vorschläge, `/btw`).
- Eingabe: gemeinsame Felder plus `stop_hook_active`, `agent_id`, `agent_type`, `agent_transcript_path`,
  `last_assistant_message`, `background_tasks`, `session_crons` (letztere zwei auf die Elternsitzung bezogen).
- Fortsetzung: wie `Stop` (`decision: "block"` mit `reason` oder `hookSpecificOutput.additionalContext` mit
  `hookEventName: "SubagentStop"`); der Subagent erhält den Text. Für den eingebauten `web-fetch`-Subagenten
  laufen `SubagentStop`-Hooks nur aus Managed Settings.

### 1.5 Ein ruhender Agent wird geweckt: `asyncRewake` (CC-hooks „Command hook fields“, „Limitations“)

- `asyncRewake: true` lässt einen Command-Hook im Hintergrund laufen; endet er mit Exit 2, wird Claude
  geweckt, „even when the session is idle“; stderr (oder stdout, wenn stderr leer ist) erscheint als
  System-Reminder. Ohne `asyncRewake` wartet Hintergrund-Ausgabe bis zur nächsten Nutzerinteraktion.
- Unbelegt: ob `asyncRewake` auf dem Ereignis `Stop` erlaubt ist; die Doku beschränkt das Feld nicht
  ausdrücklich auf bestimmte Ereignisse und nennt auch keine Erlaubnis für `Stop`.

### 1.6 `PreToolUse`-Ablehnung für eigene Dateiwerkzeuge und Shell (CC-hooks „PreToolUse“, CC-tools)

- Ausgabe zum Ablehnen:

  ```json
  {"hookSpecificOutput": {"hookEventName": "PreToolUse",
    "permissionDecision": "deny", "permissionDecisionReason": "…"}}
  ```

  `permissionDecisionReason` wird bei `deny` Claude gezeigt. Exit 2 mit stderr wirkt wie `deny`. Werte:
  `allow`, `deny`, `ask`, `defer` (`defer` nur mit `-p`); Vorrang bei mehreren Hooks `deny` > `defer` > `ask` >
  `allow`. `updatedInput` ersetzt die gesamte Eingabe. Die alten Top-Level-Felder `decision`/`reason` sind
  für `PreToolUse` veraltet (`approve`→`allow`, `block`→`deny`). `continue: false` blockiert einen
  `PreToolUse`-Aufruf **nicht**; dafür zusätzlich `deny` zurückgeben.
- Matcher: nur Buchstaben, Ziffern, `_`, `-`, Leerzeichen, `,`, `|` → exakte Liste; sonst unverankerter
  JavaScript-RegExp (`Edit.*` trifft auch `NotebookEdit`). `Bash` trifft auf `PreToolUse` auch
  Monitor-Befehle.
- Dateiwerkzeuge in der aktuellen Werkzeugliste (CC-tools): `Write`, `Edit`, `NotebookEdit`; Shell: `Bash`
  und `PowerShell`. Unter Windows ohne Git Bash gibt es kein `Bash`-Werkzeug; die Doku rät zu
  `Bash|PowerShell`.
- `tool_input`:

  | Werkzeug | Felder | Quelle |
  |---|---|---|
  | `Write` | `file_path` (absolut), `content` | CC-hooks „Write“ |
  | `Edit` | `file_path` (absolut), `old_string`, `new_string`, `replace_all` | CC-hooks „Edit“ |
  | `NotebookEdit` | `notebook_path`, `cell_id`, `new_source`, `cell_type`, `edit_mode` | VORREF (Schema-Zeichenkette in 2.1.332); in CC-hooks nicht beschrieben |
  | `Bash` | `command`, `description`, `timeout`, `run_in_background` | CC-hooks „Bash“ |
  | `PowerShell` | `command`, `description`, `timeout`, `run_in_background` | CC-hooks „PowerShell“ |

  Für `Write`, `Edit`, `Read` ist `file_path` immer absolut; `~` und relative Pfade werden vorher aufgelöst;
  unter Windows mit Backslash.
- `MultiEdit`: CC-tools (2026-12-08) führt **kein** Werkzeug `MultiEdit`. Beobachtet: `strings` über die
  2.1.339-Binärdatei findet die Zeichenkette `MultiEdit` einmal (und `MultiEditsleep` einmal); welche Rolle
  sie hat, ist unbelegt. Ein Matcher, der `MultiEdit` zusätzlich nennt, schadet nicht.
- Vorbild in Claude Code selbst: `CLAUDE_CODE_PERFORCE_MODE=1` lässt `Edit`, `Write` und `NotebookEdit` an
  Dateien ohne Owner-Schreibbit mit dem Hinweis `p4 edit <file>` scheitern (CC-tools „Protect read-only files
  in Perforce“, CC-env).

### 1.7 Kontext beim Start und je Prompt (CC-hooks „SessionStart“, „UserPromptSubmit“)

- `SessionStart`: Matcher auf `startup`, `resume`, `clear`, `compact`, `fork`. Ausgabe
  `hookSpecificOutput.additionalContext` (oder Klartext-stdout) wird vor dem ersten Prompt in den Kontext
  gegeben; weitere Felder `initialUserMessage` (nur `-p`), `sessionTitle`, `watchPaths`, `reloadSkills`.
  Exit 2 blockiert nicht (stderr nur an den Nutzer).
- `UserPromptSubmit`: kein Matcher. Klartext-stdout oder `hookSpecificOutput.additionalContext` wird als
  System-Reminder neben dem Prompt eingefügt; `decision: "block"` mit `reason` weist den Prompt ab (`reason`
  geht an den Nutzer, nicht in den Kontext); Exit 2 blockiert ebenfalls.

## 2. OpenAI Codex CLI 0.174.0 (CX-hooks, CX-src)

### 2.1 Ereignisse und Konfiguration

- Ereignisse: während eines Zuges `PreToolUse`, `PermissionRequest`, `PostToolUse`, `PreCompact`,
  `PostCompact`, `UserPromptSubmit`, `SubagentStop`, `Stop`; je Modellanfrage `PreModelRequest`,
  `PostModelRequest`; bei Nutzerunterbrechung `Interrupt` (nicht für Subagenten); beim Start `SessionStart`,
  `SubagentStart`; am Ende des Hauptthreads `SessionEnd`. Feature `hooks` ist `Stage::Stable`,
  `default_enabled: true` (`codex-rs/features/src/lib.rs` Z. 1659–1664).
- Orte: `hooks.json` in `/etc/codex/`, `%ProgramData%\OpenAI\Codex\`, `$CODEX_HOME/` (Standard `~/.codex/`),
  `.codex/` vertrauter Projekte; in jedem dieser Ordner alternativ `[hooks]` in `config.toml` (beides in einer
  Ebene: beide werden geladen, Startwarnung). Plugins: `hooks/hooks.json` im Plugin-Ordner oder Manifestfeld
  `hooks` in `.codex-plugin/plugin.json` (dann **statt** der Standarddatei); Umgebungsvariablen `PLUGIN_ROOT`,
  `PLUGIN_DATA`, `CLAUDE_PLUGIN_ROOT`, `CLAUDE_PLUGIN_DATA`.
- TOML-Form (CX-hooks „Config shape“):

  ```toml
  [[hooks.Stop]]

  [[hooks.Stop.hooks]]
  type = "command"
  command = '…'
  timeout = 30
  ```

  `timeout` in Sekunden, Standard 600 (bei `SessionEnd`/`Interrupt` 1, höchstens 3). `command_windows` bzw.
  `commandWindows` als Windows-Ersatz. Handlertypen `command` und `mcp_tool` laufen; `prompt` und `agent`
  werden geparst und übersprungen.
- Vertrauen: Nicht verwaltete Hooks laufen erst, wenn der Nutzer die exakte Definition in `/hooks` vertraut
  hat (Hash); neue oder geänderte Hooks werden bis dahin übersprungen; bei Plugins verlangt auch eine
  geänderte Skriptdatei eine neue Prüfung. `--dangerously-bypass-hook-trust` hebt das für einen Aufruf auf.
- Mehrere passende Command-Hooks eines Ereignisses starten **gleichzeitig**.
- `onFailure` (`"continue"` Standard, `"block"`): im Quelltext vorhanden (`codex-rs/protocol/src/hooks.rs`
  Z. 164–167, Enum `HookFailurePolicy` Z. 213–219; angewendet in `hooks/src/events/common.rs`
  `apply_failure_policy` Z. 75–90), in CX-hooks nicht beschrieben.

### 2.2 `Stop` und `SubagentStop` (N7)

- `Stop`: Matcher wird ignoriert. Eingabe-Schema, alle Felder Pflicht: `session_id`, `turn_id`,
  `transcript_path` (nullable), `cwd`, `hook_event_name` (`"Stop"`), `model`, `permission_mode`
  (`default|acceptEdits|plan|dontAsk|bypassPermissions`), `stop_hook_active`, `last_assistant_message`
  (nullable).
- Ausgabe-Schema: `continue`, `stopReason`, `systemMessage`, `suppressOutput`, `decision` (`"block"`),
  `reason`. Bei Exit 0 erwartet `Stop` JSON; Klartext ist ungültig.
- Fortsetzung: `{"decision": "block", "reason": "…"}` „doesn't reject the turn. Instead, it tells Codex to
  continue and automatically creates a new continuation prompt that acts as a new user prompt, using your
  `reason` as that prompt text.“ Alternativ Exit 2 mit dem Fortsetzungstext auf stderr; Exit 2 ohne stderr
  meldet einen Fehler („did not write a continuation prompt to stderr“, `stop.rs` Z. 340–350). Gibt ein
  passender Hook `continue: false` zurück, hat das Vorrang vor allen Fortsetzungen; Fortsetzungstexte
  mehrerer blockierender Hooks werden zusammengeführt (`stop.rs` `aggregate_results` Z. 407–441).
- Im Kern (`core/src/session/turn.rs` Z. 870–925): Blockiert der Stop-Hook, wird der Fortsetzungsprompt als
  Element aufgezeichnet, `stop_hook_active = true` gesetzt und die Schleife des Zuges fortgesetzt; ohne Text
  warnt Codex „Stop hook requested continuation without a prompt; ignoring the block.“
- `SubagentStop`: Matcher auf `agent_type`; Eingabe zusätzlich `agent_id`, `agent_type`,
  `agent_transcript_path`, `stop_hook_active`, `last_assistant_message`; Fortsetzung wie `Stop`.
- Hintergrund-Hooks (`async: true`): „If no turn is active, Codex waits until the next user turn. Finishing a
  background hook doesn't start a new turn.“ Sie können keine Fortsetzung auslösen.

### 2.3 Was es in Codex 0.174.0 nicht gibt (belegt durch Fehlen in Schema oder Doku, Fundstelle genannt)

- Kein `hookSpecificOutput`/`additionalContext` für `Stop` (Ausgabe-Schema `stop.command.output.schema.json`
  enthält es nicht); Fortsetzungstext geht nur über `reason` oder stderr.
- Keine Obergrenze für aufeinanderfolgende Stop-Fortsetzungen: In `turn.rs` steht kein Zähler; nur
  `stop_hook_active` wird nach der ersten Fortsetzung `true` und bleibt es für den Zug (Folgerung aus dem
  Quelltext; die Doku nennt keine Grenze). Den Schleifenschutz muss der Hook selbst leisten.
- Kein Wecken einer ruhenden Sitzung durch einen Hook (kein Gegenstück zu `asyncRewake`, siehe 2.2).
- Kein Matcher für `Stop`, `UserPromptSubmit`, `Interrupt`, `PreModelRequest`, `PostModelRequest`.
- `PreToolUse`: `permissionDecision: "ask"`, `decision: "approve"`, `continue: false`, `stopReason`,
  `suppressOutput` werden geparst, als Fehler gewertet, **und der Werkzeugaufruf läuft weiter**.
- Keine eigenen Werkzeuge `Write`, `Edit`, `MultiEdit`, `NotebookEdit`: Dateiänderungen laufen über
  `apply_patch` (Matcher-Aliasse `Edit` und `Write`, `tool_name` bleibt `"apply_patch"`,
  `tool_input.command` enthält den Patch). Shell und `exec_command` laufen als `Bash`. Gehostete Werkzeuge
  (`WebSearch`) haben keinen `PreToolUse`; `write_stdin` löst keinen neuen `PreToolUse` aus. CX-hooks: „Treat
  tool hooks as a useful guardrail, not a complete enforcement boundary.“
- `PreToolUse`-Ablehnung (zum Vergleich mit 1.6): `hookSpecificOutput.permissionDecision: "deny"` mit
  `permissionDecisionReason`, alt `decision: "block"` mit `reason`, oder Exit 2 mit stderr.
- `SessionStart` (Matcher `startup|resume|clear|compact|fork`) und `UserPromptSubmit` geben Klartext-stdout
  oder `hookSpecificOutput.additionalContext` als „extra developer context“ weiter; `UserPromptSubmit`
  blockiert mit `decision: "block"` oder Exit 2.

## 3. Vorbilder und ihre Techniken

### 3.1 TFVC (Team Foundation Version Control, Azure DevOps)

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Server-Arbeitsbereich: nicht ausgecheckte Dateien sind schreibgeschützt; `tf checkout`/`tf edit` setzt den Status „edit“; Option `/lock:(none\|checkin\|checkout)` | TFVC-co | N1 (zentrales Modell), N8 (genau dieses Checkout will der Nutzer nicht) | Braucht Serververbindung; offline muss die Lösung „offline“ genommen und Schreibschutz manuell überschrieben werden (TFVC-ws) |
| Lokaler Arbeitsbereich: Bearbeitung checkt automatisch aus („automatically checked out“), unveränderte Fassung jeder Datei wird lokal gehalten; Check-out-Sperren sind dann nicht durchsetzbar; ausstehende Änderungen anderer sind nicht sichtbar; Leistung sinkt ab etwa 100 000 Elementen | TFVC-ws, TFVC-co | N1, N4 (lokale Basis = eingefrorener Stand), N8 (kein explizites Checkout) | Basiskopie kostet Plattenplatz; keine Sichtbarkeit paralleler Arbeit |
| `tf checkin /comment:"…"` erzeugt einen Changeset; `/validate` prüft Richtlinien und listet Konflikte ohne einzuchecken; standardmäßig „AutoResolve All“, abschaltbar mit `/noautoresolve` | TFVC-ci | N4 (Ziel als Kommentar), N6 | Kommentar erst beim Einchecken, nicht beim Beginn |
| `tf get` holt den neuesten Stand (`/version:T` Standard) oder einen Changeset; überschreibt keine beschreibbaren Dateien ohne `/overwrite`; Konflikte können `get` blockieren | TFVC-get | N2 (verbundene Stände holen), N6 | Nur ein Server, keine Gerät-zu-Gerät-Abfrage |
| `tf resolve` mit `/auto:AutoMerge\|TakeTheirs\|KeepYours\|OverwriteLocal\|DeleteConflict\|KeepYoursRenameTheirs`; „You must resolve conflicts before you can check in“ | TFVC-res | N6 (Konflikte zurück an den Bearbeiter) | Binärdateien und überlappende Änderungen bleiben manuell |
| `.tfignore`: `#` Kommentar, `*`/`?`, rekursiv außer mit Präfix `\`, `!` negiert; wirkt rekursiv, Unterordner-Dateien überstimmen Elterndateien; Standard ignoriert bestimmte Typen „such as *.dll“ | TFVC-ign | N3 | Vollständige Standardliste nicht dokumentiert (unbelegt) |

### 3.2 Perforce P4 (Helix Core), Doku 2026.2

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| `p4 sync`: „Newly synced files are read-only“; zum Bearbeiten geöffnete Dateien werden nicht überschrieben, sondern müssen vor `submit` mit `p4 resolve` aufgelöst werden; `-n` Vorschau | P4-sync | N2, N6 | Ein zentraler Server |
| `p4 edit [-c changelist] …`: öffnet zum Bearbeiten, setzt OS-Schreibrecht, ordnet einer Changelist zu; „should be given before the file is actually edited“ | P4-edit | N1, N8 (genau das ausdrückliche Checkout) | Ohne `p4 edit` kein Schreibzugriff |
| `p4 submit`: Beschreibung (`Description:`) muss vom Standardtext abweichen; `-d` setzt sie auf der Kommandozeile (nur Default-Changelist); atomar („either all … or none“); scheitert, wenn Dateien unaufgelöst sind | P4-sub | N4 (Ziel = Changelist-Beschreibung), N6 | Beschreibung erst beim Absenden Pflicht |
| `p4 resolve`: Dreiwegemerge aus yours/theirs/base; `-as` sicher, `-am` mergen ohne Konflikte, `-af` mit Konfliktmarken, `-at`, `-ay`, `-n` Liste | P4-res | N6 | Konfliktmarken müssen von Hand entfernt werden |
| `P4IGNORE` (Standard `.p4ignore`, dann `p4ignore.txt`, ab Server 2023.2): eine Regel je Zeile, `#` Kommentar, `!` schließt aus und überstimmt frühere Regeln, abschließendes `/` nur Ordner, führendes `/` relativ zur Datei, `*` ohne Pfadtrenner, `**` mit; Regel gilt im Ordner der Datei und darunter, Unterordner können Elternregeln überstimmen; gilt für `p4 add` und `p4 reconcile`; `p4 ignores -v -i <pfad>` zeigt die greifende Regel | P4-ign | N3 | Ob `p4 status` P4IGNORE beachtet, nennt die Seite nicht (unbelegt) |
| Claude Code `CLAUDE_CODE_PERFORCE_MODE=1` (siehe 1.6) | CC-tools | N7-Umfeld | Wirkt nur auf `Edit`/`Write`/`NotebookEdit`, nicht auf `Bash` |

### 3.3 Git 2.56.1

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Konflikt im Arbeitsbaum mit Marken `<<<<<<<`, `=======`, `>>>>>>>`; `merge.conflictStyle` `diff3`/`zdiff3` zeigt zusätzlich die Basis (`\|\|\|\|\|\|\|`) | GIT-merge „HOW CONFLICTS ARE PRESENTED“ | N6 (Konflikt als Datei an den Agenten) | Nur Textdateien sinnvoll |
| Index hält bei Konflikt bis zu drei Fassungen: Stufe 1 gemeinsamer Vorfahr, Stufe 2 `HEAD`, Stufe 3 `MERGE_HEAD`; Auflösung = Datei bearbeiten, `git add`, `git commit`; Abbruch `git merge --abort` | GIT-merge Z. 194–196, „HOW TO RESOLVE CONFLICTS“ | N4 (Basis = eingefrorener Stand), N6 | – |
| `git merge-file` führt einen Dreiwegemerge auf Dateiebene aus; Exit-Wert = Anzahl Konflikte (höchstens 127), 0 = sauber, negativ = Fehler | GIT-merge `git-merge-file.adoc` Z. 6, 48–50 | N6 (Merge ohne Repository) | – |
| `.gitignore`-Semantik | Abschnitt 5 | N3 | Abschnitt 5 |

### 3.4 Syncthing v2.1.0

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| `.stignore` im Wurzelordner, wird **nie** synchronisiert (per `#include` kann eine synchronisierte Datei eingebunden werden); **erste** passende Regel entscheidet; `!` schließt ein; `(?i)` ohne Groß/Klein; `(?d)` erlaubt Löschen, wenn die Datei das Löschen eines Elternordners blockiert; `//` Kommentar; `/foo` nur Wurzel; `*`, `**`, `?`, `[a-z]`, `{a,b}`; abschließendes `/` trifft Inhalt, nicht den Ordner | ST-ign | N3 | Andere Reihenfolgeregel als Git (erste statt letzte Regel gewinnt) |
| Negation unterhalb der Wurzel zwingt Syncthing, sonst ignorierte Ordner zu scannen und zu überwachen; Ordner, die vor der ersten Negation ignoriert werden, werden übersprungen; verankerte `!/baz` lösen das nicht aus | ST-ign | N3 (Wiedereinschluss kostet Scan) | – |
| `defaults.ignores` (ab 1.19.0): Vorlage, die in `.stignore` kopiert wird, wenn ein Ordner automatisch angenommen wird; die GUI füllt damit das Feld beim manuellen Anlegen | ST-ign, ST-cfg | N3 (Standardliste) | Inhalt der mitgelieferten Vorlage nicht dokumentiert (unbelegt) |
| Konflikt: `<filename>.sync-conflict-<date>-<time>-<modifiedBy>.<ext>`; die Datei mit der **älteren** Änderungszeit wird umbenannt, bei Gleichstand die des Geräts mit dem größeren Wert der ersten 63 Bit der Geräte-ID; bei Änderung gegen Löschung gewinnt Löschung → geänderte Datei wird Konfliktkopie; `maxConflicts` Standard 10, `-1` unbegrenzt, `0` keine Konfliktkopien (ST-cfg; das Beispiel im Ordner-Abschnitt zeigt `-1`) | ST-sync, ST-cfg | N6 | Kein Merge; beide Fassungen liegen als Dateien nebeneinander |
| Blöcke 128 KiB bis 16 MiB mit SHA-256 je Block; fehlende Blöcke werden zuerst lokal aus anderen Dateien mit gleichem Blockhash kopiert, sonst angefordert; jeder Block wird vor dem Schreiben geprüft | ST-sync | N2 (gleiche Inhalte nicht doppelt übertragen) | – |
| Versionierung je Ordner und Gerät, Standard aus; nur für Änderungen von **anderen** Geräten: Trash Can, Simple (`keep`), Staggered (`maxAge`), External; Ablage `.stversions`; `cleanoutDays` für Trash Can und Simple | ST-ver | N6 (Rückweg) | Lokale Änderungen werden nie archiviert |

### 3.5 Unison 2.54.0

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Archiv je Replik mit dem Zustand der letzten Synchronisation; Konflikt = in einer Replik geändert, in der anderen der Pfad oder ein Nachfahre geändert, Inhalte ungleich; gleiche Änderungen auf beiden Seiten („false conflicts“) werden stillschweigend als synchron markiert; Konflikte werden nur angezeigt, der Nutzer wählt | UN `unison-manual.tex` Z. 925–957 | N2 (gleiche Dateien nicht doppelt), N4 (Archiv = Basis), N6 | Zwei Repliken je Lauf |
| `prefer = <root>\|newer\|older` entscheidet Konflikte automatisch (außer Pfade unter `merge`); `merge = <PATHSPEC> -> <MERGECMD>` ruft ein externes Merge-Programm | UN `recon.ml` Z. 169–179; Handbuch Z. 1608–1625 | N6 | – |
| `copyonconflict` (Standard `false`): Kopie der sonst überschriebenen oder gelöschten Datei; Name `<name> (conflict_on_JJJJ-MM-TT)<.ext>`, bei Kollision ` #n`, bei Löschung Zusatz `_was_deleted`; Suffix steht vor der Endung (`Path.addToFinalName`) | UN `files.ml` Z. 90–98, 113–135; `path.ml` Z. 195–201 | N6 | – |
| `ignore`/`ignorenot`: Prüfung von der Wurzel abwärts; trifft ein Kind ein `ignore`-Muster und kein `ignorenot`-Muster, ist der ganze Teilbaum ignoriert; Warnung: Wird ein Ordner mit ignorierten Dateien umbenannt, gehen die ignorierten Dateien verloren (Umbenennen = Löschen + Anlegen) | UN Handbuch Z. 2000–2035 | N3 | Datenverlust beim Umbenennen eines Ordners mit ignoriertem `node_modules` |
| Sicherungen: `maxbackups` Standard 2, `backuploc` `central` oder `local` | UN `stasher.ml` Z. 27–33, 122–127 | N6 | – |

### 3.6 Mutagen 0.18.1

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Modi `two-way-safe` (Standard; Konflikte nur ohne Datenverlust automatisch), `two-way-resolved` (Alpha gewinnt), `one-way-safe`, `one-way-replica`; Dreiwegemerge mit dem zuletzt vereinbarten Stand als Vorfahr; ungelöste Konflikte stehen im Sitzungszustand (`mutagen sync list`) und werden gelöst, indem man die Seite löscht, die verlieren soll | MUT-doc, MUT-src `version.go` Z. 29–36 | N4 (vereinbarter Stand), N6 | Sitzung verbindet genau zwei Endpunkte |
| Ignore-Syntax „almost identical to Git's“: `!` negiert frühere Treffer, abschließendes `/` nur Ordner; Syntax wählbar `--ignore-syntax=mutagen\|docker`, Standard `mutagen` | MUT-doc, MUT-src `create.go` Z. 723, `version.go` Z. 135–142 | N3 | Keine eingebauten Standardausschlüsse außer VCS-Gruppe |
| VCS-Gruppe (`--ignore-vcs`): `.git`, `.svn`, `.hg`, `.bzr`, `_darcs`; **Standard ist „propagate“** (VCS-Ordner werden synchronisiert), nicht „ignore“ | MUT-src `ignore_vcs.go` Z. 9–15, `version.go` Z. 144–153 | N3 | – |

### 3.7 OneDrive Files On-Demand und Windows Cloud Files API

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Drei Zustände: online-only (blaue Wolke, kein Platz), lokal verfügbar, „Always keep on this device“ (grüner Kreis); alle Dateien sind im Explorer sichtbar; Öffnen lädt herunter; „Free up space“ macht wieder online-only | OD | N2 (sehen ohne lokal), N5 | Nur Windows/macOS-Clients |
| Speicheroptimierung: Schwelle für Cloud-Inhalte „minimum number of days a file must remain unaccessed before it's offloaded“; Richtlinie `ConfigStorageSenseCloudContentDehydrationThreshold`, Wert 0–365 Tage; Takt 0 (nur bei wenig Platz, Standard), 1, 7, 30 | SS | N5 (feste Zeit, danach verwerfen) | Gilt für „lokal verfügbar“, nicht für angeheftete Dateien (OD) |
| Cloud Files API (ab Windows 10 1709): Platzhalter 1 KB, Zustände Placeholder / Full file („could be dehydrated by the system if space is needed“) / Pinned full file; Minifilter `cldflt.sys` nur auf NTFS; Hydrationsrichtlinien Always full > Full > Progressive > Partial, Standard progressive, wirksam `max(App, Provider)` | CFAPI | N2, N5, N8 (später) | Nur Windows/NTFS; Synchronisationslogik und Merges liegen beim Anbieter |

### 3.8 Dropbox online-only

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| Online-only-Datei: Platzhalter im Dropbox-Ordner, kein Speicherplatz, beim Öffnen automatischer Download; „Make online-only“, „Manage hard drive space“, Standard-Synceinstellung „Online-only“ für neue Elemente in der Wurzel | DBX (make-files-online-only) | N2, N5 | – |
| Admin-Einstellung „Save hard drive space automatically“: „makes files that team members haven't opened in a few months automatically become online-only“; Teamtarife; nicht für Dropbox for macOS on File Provider | DBX (admins-online-only-settings) | N5 | Schwelle nur „a few months“, keine Zahl (unbelegt) |

### 3.9 VFS for Git und ProjFS (N8, „für später“)

| Technik | Quelle | Nutzerpunkt | Grenze |
|---|---|---|---|
| ProjFS: ein Anbieterprozess projiziert Daten als Dateien; Zustände Virtual (nur bei Aufzählung synthetisiert), Placeholder, Hydrated placeholder, Dirty placeholder, Full file/directory, Tombstone (verbirgt lokal gelöschte projizierte Elemente) | PFS | N2, N8 | „designed for use with high-speed backing data stores“; kein Fortschritt, kein Online/Offline-Status; für langsame Speicher verweist Microsoft auf die Cloud Files API |
| VFS for Git: virtualisiert das Dateisystem unter einem Git-Repository, lädt Objekte erst bei Bedarf; Windows 10 1607 oder neuer; Filtertreiber PrjFlt | VFSG | N2, N8 | README: „for new deployments, we strongly recommend you consider Scalar instead of VFS for Git“ |

## 4. Standardausschlussliste für Abhängigkeits-, Build- und Cache-Ordner (N3)

Quellen: GI (Commit `34e7fdd2…`), FL (Commit `9a767dd…`). Zeilennummern beziehen sich auf diese Commits.
Spalte „Art“: **A** = Abhängigkeits- oder Paketcache (eindeutig erzeugt), **B** = Build-Ausgabe,
**C** = Werkzeugcache, **E** = Editor-/IDE-Zustand, **O** = Betriebssystemdatei. Spalte „Mehrdeutig“: Name
kommt in fremden Projekten auch als Quellordner vor (Folgerung aus dem Namen, keine Quelle).

| Ökosystem | Muster (wörtlich) | Datei:Zeile | Art | Mehrdeutig |
|---|---|---|---|---|
| Node | `node_modules/` | `Node.gitignore`:41 | A | nein |
| Node | `jspm_packages/` | `Node.gitignore`:42 | A | nein |
| Node | `bower_components` | `Node.gitignore`:32 | A | nein |
| Node | `web_modules/` | `Node.gitignore`:45 | A | nein |
| Node | `.npm` | `Node.gitignore`:51 | A | nein |
| Node | `.pnpm-store` | `Node.gitignore`:132 | A | nein |
| Node | `.yarn/*` mit `!.yarn/patches`, `!.yarn/plugins`, `!.yarn/releases`, `!.yarn/sdks`, `!.yarn/versions` | `Node.gitignore`:136–141 | A | nein |
| Node | `.pnp.*` | `Node.gitignore`:135 | A | nein |
| Node | `*.tsbuildinfo` | `Node.gitignore`:48 | B | nein |
| Node | `.next`, `.nuxt`, `.svelte-kit/`, `.astro/`, `.docusaurus`, `.output`, `.nitro/` | `Node.gitignore`:78, 82, 102, 149, 111, 84, 87 | B | nein |
| Node | `dist`, `out` | `Node.gitignore`:83, 79 | B | ja |
| Node | `.cache`, `.cache/`, `.parcel-cache`, `.vite/`, `.turbo`, `.nx/cache`, `.eslintcache`, `.stylelintcache` | `Node.gitignore`:74, 90, 75, 146, 152, 155, 54, 57 | C | nein |
| Node | `coverage`, `.nyc_output` | `Node.gitignore`:22, 26 | C | `coverage` ja |
| Rust | `target` | `Rust.gitignore`:4 | B | ja |
| Rust | `debug` | `Rust.gitignore`:3 | B | ja |
| Rust | `**/*.rs.bk` | `Rust.gitignore`:7 | C | nein |
| Python | `__pycache__/`, `*.py[codz]` | `Python.gitignore`:2, 3 | B | nein |
| Python | `.venv`, `venv/`, `env/`, `ENV/`, `env.bak/`, `venv.bak/` | `Python.gitignore`:157–162 | A | `env/` ja |
| Python | `__pypackages__/`, `.pixi/*` (mit `!.pixi/config.toml`), `.pdm-build/` | `Python.gitignore`:132, 128–129, 121 | A | nein |
| Python | `*.egg-info/`, `.eggs/`, `wheels/`, `build/`, `dist/` | `Python.gitignore`:24, 16, 22, 11, 13 | B | `build/`, `dist/` ja |
| Python | `.tox/`, `.nox/`, `.pytest_cache/`, `.mypy_cache/`, `.ruff_cache/`, `.hypothesis/`, `.ipynb_checkpoints` | `Python.gitignore`:41, 42, 52, 178, 214, 51, 82 | C | nein |
| .NET | `[Bb]in/`, `[Oo]bj/` | `Dotnet.gitignore`:21, 22 | B | `bin/` ja |
| .NET | `[Dd]ebug/`, `[Rr]elease/`, `x64/`, `x86/`, `artifacts/` | `Dotnet.gitignore`:11, 13, 15, 16, 29 | B | ja |
| .NET | `*.nupkg`, `*.snupkg` | `Dotnet.gitignore`:35, 37 | B | nein |
| .NET/Visual Studio | `.vs/` | `VisualStudio.gitignore`:57 | E | nein |
| .NET/Visual Studio | `**/[Pp]ackages/*` | `VisualStudio.gitignore`:231 | A | ja |
| Java | `*.class` | `Java.gitignore`:2 | B | nein |
| Gradle | `.gradle`, `**/build/`, `!**/src/**/build/` | `Gradle.gitignore`:1–3 | C/B | `build/` ja (die Vorlage nimmt `src/**/build/` selbst wieder aus) |
| Gradle/Kotlin | `.kotlin/` | `Kotlin.gitignore`:27, `Android.gitignore`:4 | C | nein |
| Maven | `target/` | `Maven.gitignore`:1 | B | ja |
| Go | `*.test`, `*.out`, `coverage.txt` | `Go.gitignore`:12, 15, 17 | B | nein |
| Go | `vendor/` (nur als Kommentar `# vendor/`) | `Go.gitignore`:23 | A | ja; die Vorlage schließt es **nicht** aus |
| Dart | `.dart_tool/`, `build/` | `Dart.gitignore`:4, 5 | C/B | `build/` ja |
| Flutter | `.dart_tool/`, `.pub-cache/`, `.pub/`, `/build/`, `/coverage/`, `.flutter-plugins-dependencies`, `.widget_preview/` | FL `app/.gitignore.tmpl`:29, 31, 32, 33, 34, 30, 48 | A/B/C | `/build/` ja |
| Flutter iOS | `**/Pods/`, `**/.symlinks/`, `**/DerivedData/`, `Flutter/ephemeral/` | FL `app/ios.tmpl/.gitignore`:13, 14, 11, 22 | A/B | nein |
| Android | `.gradle/`, `build/`, `.cxx/`, `.externalNativeBuild/`, `captures/`, `local.properties` | `Android.gitignore`:2, 3, 15, 14, 13, 7 | C/B | `build/` ja |
| iOS/Xcode | `xcuserdata/` | `Global/Xcode.gitignore`:2, `Swift.gitignore`:6 | E | nein |
| iOS/Swift | `.build/`, `Carthage/Build/` | `Swift.gitignore`:32, 50 | A/B | nein |
| iOS/CocoaPods | `Pods/` (nur als Kommentar; Hinweis „We recommend against adding the Pods directory to your .gitignore“) | `Swift.gitignore`:34–40 | A | nein |
| VS Code | `.vscode/*` mit `!.vscode/settings.json`, `!.vscode/tasks.json`, `!.vscode/launch.json`, `!.vscode/extensions.json`, `!.vscode/*.code-snippets` | `Global/VisualStudioCode.gitignore`:2–7 | E | nein |
| JetBrains | `.idea/**/workspace.xml`, `.idea/**/tasks.xml`, `.idea/**/usage.statistics.xml`, `.idea/**/shelf`, `.idea/caches/build_file_checksums.ser`, `cmake-build-*/`, `out/`, `*.iws` | `Global/JetBrains.gitignore`:5, 6, 7, 9, 80, 44, 53, 50 | E/B | `out/` ja |
| Vim | `[._]*.sw[a-p]` | `Global/Vim.gitignore`:5 | E | nein |
| macOS | `.DS_Store`, `._*`, `.Spotlight-V100`, `.Trashes`, `.fseventsd`, `.TemporaryItems`, `__MACOSX/` | `Global/macOS.gitignore`:2, 10, 15, 17, 14, 16, 4 | O | nein |
| Windows | `Thumbs.db`, `ehthumbs.db`, `[Dd]esktop.ini`, `$RECYCLE.BIN/` | `Global/Windows.gitignore`:2, 4, 11, 14 | O | nein |
| Linux | `*~`, `.fuse_hidden*`, `.directory`, `.Trash-*`, `.nfs*` | `Global/Linux.gitignore`:1, 4, 7, 11, 14 | O | nein |

Hinweise zu den Vorlagen (belegt, Fundstelle in der Tabelle): Die Node-Vorlage schließt auch `.env` und `.env.*`
aus (`Node.gitignore`:69–71) und die Android-Vorlage `*.jks`, `*.keystore`, `google-services.json`
(`Android.gitignore`:28, 29, 32); das sind Geheimnisse, keine Abhängigkeiten. Die Python-Vorlage lässt die
Sperrdateien `uv.lock`, `poetry.lock`, `pdm.lock`, `pixi.lock`, `Pipfile.lock` ausdrücklich eingecheckt
(nur als Kommentar, `Python.gitignore`:98, 104, 111, 118, 125). `DerivedData/` steht in keiner der gelesenen
github/gitignore-Dateien (`Swift.gitignore`, `Objective-C.gitignore`, `Global/Xcode.gitignore`), nur in der
Flutter-iOS-Vorlage.

## 5. gitignore-Semantik „standardmäßig ausgeschlossen, manuell wieder einschließbar“ und die Rust-Crates

### 5.1 Git 2.56.1 (GIT-ign)

- Reihenfolge der Quellen, höchste zuerst: Kommandozeile; `.gitignore` im selben Ordner oder in Elternordnern
  (tiefere überstimmen höhere); `$GIT_COMMON_DIR/info/exclude`; `core.excludesFile`. Innerhalb einer Ebene
  entscheidet das **letzte** passende Muster.
- `!` negiert: Eine durch ein früheres Muster ausgeschlossene Datei wird wieder eingeschlossen. „It is not
  possible to re-include a file if a parent directory of that file is excluded. Git doesn't list excluded
  directories for performance reasons, so any patterns on contained files have no effect, no matter where they
  are defined.“ Ein literales `!` am Anfang wird mit `\!` geschrieben.
- Trenner am Anfang oder in der Mitte verankert das Muster relativ zum Ort der `.gitignore`; sonst trifft es auf
  jeder Ebene darunter. Muster aus `info/exclude` und `core.excludesFile` gelten als an der Wurzel definiert.
- Abschließendes `/` = nur Ordner. `*` und `?` treffen kein `/`. `**/foo` = überall; `abc/**` = alles darin;
  `a/**/b` = null oder mehr Ordner dazwischen.
- Wiedereinschluss eines Inhalts eines ausgeschlossenen Ordners geht nur, wenn der Ordner selbst nicht
  ausgeschlossen ist, sondern sein Inhalt (Beispiel der Doku):

  ```gitignore
  /*
  !/foo
  /foo/*
  !/foo/bar
  ```

  Folgerung für N3: Steht `node_modules/` in der Standardliste, kann ein Nutzer `node_modules/meinpaket/` nur
  wiederherstellen, indem die Regel auf `node_modules/*` geändert und `!node_modules/meinpaket/` angehängt
  wird. Ein einfaches `!node_modules/meinpaket/` nach `node_modules/` wirkt in Git nicht.
- Folgerung für N3: Die Standardliste entspricht der Ebene `core.excludesFile`/`info/exclude` (niedrigste
  Priorität); eine projekt- oder nutzereigene Datei auf höherer Ebene kann sie mit `!` überstimmen.

### 5.2 Crate `ignore` 0.4.32 (IGN)

Aufbau aus Zeilen im Speicher **und** einer Datei: ja. Signaturen (aus `src/gitignore.rs`, `src/lib.rs`,
`src/overrides.rs`, `src/walk.rs` des veröffentlichten Crates):

```rust
// ignore::gitignore
impl GitignoreBuilder {
    pub fn new<P: AsRef<Path>>(root: P) -> GitignoreBuilder;
    pub fn add<P: AsRef<Path>>(&mut self, path: P) -> Option<Error>;            // Datei im gitignore-Format
    pub fn add_line(&mut self, from: Option<PathBuf>, line: &str)
        -> Result<&mut GitignoreBuilder, Error>;                                // eine Zeile aus dem Speicher
    pub fn build(&self) -> Result<Gitignore, Error>;
    pub fn build_global(mut self) -> (Gitignore, Option<Error>);
    pub fn case_insensitive(&mut self, yes: bool) -> Result<&mut GitignoreBuilder, Error>; // Standard aus
    pub fn allow_unclosed_class(&mut self, yes: bool) -> &mut GitignoreBuilder; // Standard an
}
impl Gitignore {
    pub fn new<P: AsRef<Path>>(gitignore_path: P) -> (Gitignore, Option<Error>);
    pub fn empty() -> Gitignore;
    pub fn matched<P: AsRef<Path>>(&self, path: P, is_dir: bool) -> Match<&Glob>;
    pub fn matched_path_or_any_parents<P: AsRef<Path>>(&self, path: P, is_dir: bool) -> Match<&Glob>;
    pub fn num_ignores(&self) -> u64;
    pub fn num_whitelists(&self) -> u64;
}
impl Glob {  // ignore::gitignore::Glob
    pub fn from(&self) -> Option<&Path>;
    pub fn original(&self) -> &str;
    pub fn actual(&self) -> &str;
    pub fn is_whitelist(&self) -> bool;
    pub fn is_only_dir(&self) -> bool;
}
// ignore
pub enum Match<T> { None, Ignore(T), Whitelist(T) }
// ignore::overrides
impl OverrideBuilder {
    pub fn new<P: AsRef<Path>>(path: P) -> OverrideBuilder;
    pub fn add(&mut self, glob: &str) -> Result<&mut OverrideBuilder, Error>;
    pub fn build(&self) -> Result<Override, Error>;
}
// ignore::WalkBuilder
pub fn add_ignore<P: AsRef<Path>>(&mut self, path: P) -> Option<Error>;
pub fn add_custom_ignore_filename<S: AsRef<OsStr>>(&mut self, file_name: S) -> &mut WalkBuilder;
pub fn overrides(&mut self, overrides: Override) -> &mut WalkBuilder;
pub fn git_ignore(&mut self, yes: bool) -> &mut WalkBuilder;
pub fn standard_filters(&mut self, yes: bool) -> &mut WalkBuilder;
pub fn filter_entry<P>(&mut self, filter: P) -> &mut WalkBuilder
    where P: Fn(&DirEntry) -> bool + Send + Sync + 'static;
```

Verhalten (aus dem Quelltext, Zeilen in `src/gitignore.rs`):

- `add_line` (Z. 458–539): Zeilen mit `#` und leere Zeilen werden übersprungen; `!` setzt `is_whitelist`;
  führendes `/` verankert; abschließendes `/` setzt `is_only_dir`; ein Muster ohne `/` bekommt `**/` vorangestellt;
  `…/**` wird zu `…/**/*`; gebaut mit `GlobBuilder::literal_separator(true)` und `backslash_escape(true)`.
  `add` (Z. 403–436) liest die Datei zeilenweise, entfernt ein UTF-8-BOM in Zeile 1 und ruft `add_line` mit
  dem Dateipfad als `from`; Teilfehler werden gesammelt, gültige Zeilen bleiben.
- `matched` (Z. 202–212, Kern `matched_stripped` Z. 258–282): prüft **nur den übergebenen Pfad**, nicht seine
  Elternordner; unter allen passenden Mustern gewinnt das zuletzt hinzugefügte (Iteration rückwärts);
  `is_only_dir`-Muster zählen nur bei `is_dir == true`.
- `matched_path_or_any_parents` (Z. 234–256): prüft den Pfad und läuft dann aufwärts; das **erste** Ergebnis
  ungleich `Match::None` von unten gewinnt. Folgerung: Eine Whitelist-Regel, die die Datei selbst trifft
  (`!node_modules/meinpaket/**`), gewinnt hier gegen das ausgeschlossene Elternverzeichnis `node_modules/` –
  anders als in Git (5.1). Die Methode panikt, wenn der Pfad nicht unter der Wurzel liegt.
- `WalkBuilder` überspringt ein als `Ignore` erkanntes Verzeichnis vollständig (`should_skip_entry`,
  `src/walk.rs` Z. 2085–2096); Dateien darin werden nicht besucht. Folgerung: Ein Walk verhält sich hier wie
  Git (kein Wiedereinschluss unter einem ausgeschlossenen Ordner).
- `Override`-Semantik ist umgekehrt (`src/overrides.rs` Z. 18–23, 84–90): ein Glob ohne `!` ist eine
  Whitelist; gibt es mindestens eine Whitelist, gilt jede nicht passende Datei als ignoriert.
- Pfadtrenner: `globset` normalisiert auf Nicht-Unix-Systemen jeden Trenner zu `/`
  (`globset/src/pathutil.rs` Z. 72–85), Windows-Pfade passen also zu `/`-Mustern.

### 5.3 Crate `globset` 0.4.18 (GS)

```rust
impl GlobSetBuilder {
    pub fn new() -> GlobSetBuilder;
    pub fn add(&mut self, pat: Glob) -> &mut GlobSetBuilder;
    pub fn build(&self) -> Result<GlobSet, Error>;
}
impl GlobSet {
    pub fn new<I, G>(globs: I) -> Result<GlobSet, Error> where I: IntoIterator<Item = G>, G: AsRef<Glob>;
    pub fn builder() -> GlobSetBuilder;
    pub fn is_match<P: AsRef<Path>>(&self, path: P) -> bool;
    pub fn matches<P: AsRef<Path>>(&self, path: P) -> Vec<usize>;
}
impl Glob {
    pub fn new(glob: &str) -> Result<Glob, Error>;
    pub fn compile_matcher(&self) -> GlobMatcher;
}
impl<'a> GlobBuilder<'a> {
    pub fn new(glob: &'a str) -> GlobBuilder<'a>;
    pub fn build(&self) -> Result<Glob, Error>;
    pub fn case_insensitive(&mut self, yes: bool) -> &mut GlobBuilder<'a>;
    pub fn literal_separator(&mut self, yes: bool) -> &mut GlobBuilder<'a>;   // Standard false: `*` trifft `/`
    pub fn backslash_escape(&mut self, yes: bool) -> &mut GlobBuilder<'a>;
    pub fn empty_alternates(&mut self, yes: bool) -> &mut GlobBuilder<'a>;
}
```

`globset` kennt weder Negation (`!`) noch Ordner-only-Muster, Verankerung relativ zu einer Datei oder
„letzte Regel gewinnt“; das liefert erst `ignore::gitignore` auf Basis von `globset`. Eine Datei liest
`globset` nicht; Muster kommen nur als `&str` (Folgerung aus den Signaturen).

## 6. Folgerungen für Project Sync (keine Quelle; Ableitung aus 1–5)

1. N7 Claude Code: Ein `Stop`-Hook (und `SubagentStop`, falls Subagenten im Ordner arbeiten) prüft über `se`,
   ob für `cwd` ein Arbeitsauftrag aktiv ist, und gibt dann `{"decision":"block","reason":"…"}` mit Exit 0
   aus. Die eingebaute Grenze von acht Fortsetzungen ohne Werkzeugaufruf beendet einen Leerlauf; ein eigener
   Zähler je `session_id` im se-Zustand ist dennoch nötig, falls `CLAUDE_CODE_STOP_HOOK_BLOCK_CAP=0` gesetzt
   ist. Nach Nutzerunterbrechung läuft `Stop` nicht; das passt dazu, dass der Nutzer dann eingreift.
2. N7 Codex: Gleiches Verfahren mit `[[hooks.Stop]]`; der `reason` wird dort zum neuen Nutzerprompt. Codex hat
   keine eingebaute Grenze, der Zähler im se-Zustand ist Pflicht. Der Hook läuft erst nach Vertrauen in
   `/hooks`; ohne Vertrauen bleibt nur die Anweisung im Skill.
3. Ein Agent, der bereits ruht, lässt sich nur in Claude Code durch einen Hook wecken (`asyncRewake`, mit der
   offenen Frage aus 1.5); in Codex nicht.
4. N4/N6: Das „Einfrieren“ beim `StartWork` entspricht der Basis eines Dreiwegemerges (Git Stufe 1, P4 base,
   Unison-Archiv, Mutagen-Vorfahr); `SubmitWork` kann sich an `tf checkin /validate` bzw. `p4 submit`
   orientieren (atomar, scheitert bei unaufgelösten Konflikten) und Konflikte als Dateien mit Marken
   (`git merge-file`, Exit = Anzahl Konflikte) oder als Konfliktkopie (Syncthing-, Unison-Namensschema) an den
   Agenten zurückgeben. Das Ziel aus `StartWork` entspricht dem Changeset-Kommentar bzw. der
   Changelist-Beschreibung, wird aber anders als bei TFVC/P4 schon am Anfang verlangt.
5. N3: Standardliste als niedrigste Ebene (wie `core.excludesFile`), Nutzerdatei darüber. Für den Einbau
   reicht `ignore::gitignore::GitignoreBuilder`: Standardliste per `add_line(None, …)`, Nutzerdatei per `add`,
   eine `build()`-Instanz; Reihenfolge der Aufrufe = Priorität (letzte Regel gewinnt). Ob ein Wiedereinschluss
   unter einem ausgeschlossenen Ordner möglich sein soll, ist eine Entscheidung: Walk von oben (Git-Verhalten)
   oder `matched_path_or_any_parents` (Datei-Whitelist gewinnt). Für die Standardliste ist `node_modules/*`
   statt `node_modules/` die Form, die den Git-konformen Wiedereinschluss einzelner Pakete erlaubt. Mehrdeutige
   Namen aus Abschnitt 4 (`build/`, `dist/`, `out/`, `bin/`, `target`, `debug`, `env/`, `vendor/`) gefährden
   Quellordner fremder Projekte.
6. N3 und Umbenennen: Unison verliert ignorierte Dateien beim Umbenennen des Elternordners (3.5). Ein
   Project-Sync-Umbenennen darf lokal ausgeschlossene Inhalte (zum Beispiel `node_modules`) nicht als gelöscht
   behandeln; das deckt sich mit der Regel „Child links/junctions are protected omissions“ in `AGENTS.md`.
7. N2: Blockweise SHA-256 wie Syncthing (Blöcke aus lokalen Dateien wiederverwenden) und die Unison-Regel
   „beide Seiten gleich = kein Konflikt“ decken „gleiche Dateien nicht doppelt“ ab.
8. N5: Speicheroptimierung (0–365 Tage ohne Zugriff) und Dropbox („a few months“) verwerfen nach Zeit ohne
   Zugriff; angeheftete Dateien bleiben. N8: Cloud Files API (Windows/NTFS) oder ProjFS sind der spätere Weg
   für ein Platzhalter-Dateisystem; ProjFS ist laut Microsoft nur für schnelle Speicher gedacht.

## 7. Offene Punkte (genaue fehlende Tatsache)

- Claude Code 2.1.339: welche Rolle die Zeichenkette `MultiEdit` in der Binärdatei hat; CC-tools führt kein
  solches Werkzeug.
- Claude Code: ob `asyncRewake` auf dem Ereignis `Stop` zulässig ist und dort wirkt.
- Claude Code: Eingabefelder von `NotebookEdit` sind in CC-hooks für 2.1.339 nicht beschrieben; übernommen aus
  der 2.1.332-Binärdatei (VORREF).
- Codex 0.174.0: ob `Stop` nach einer Nutzerunterbrechung (`Interrupt`) läuft; CX-hooks sagt das nicht, der
  Quelltext wurde dafür nicht verfolgt.
- Codex 0.174.0: `onFailure` steht nur im Quelltext, nicht in CX-hooks; Verhalten für `Stop` bei
  `onFailure = "block"` (Fortsetzung mit welchem Text) wurde nur bis `apply_failure_policy` gelesen,
  `ConfiguredHandler::failure_block_reason` (`hooks/src/engine/mod.rs` Z. 216) nicht.
- Codex: installiert ist 0.166.0, beschrieben ist 0.174.0; Abweichungen zwischen beiden für `Stop` wurden
  nicht geprüft.
- TFVC: vollständige Liste der standardmäßig ignorierten Dateitypen (die Doku nennt nur „such as .dll“).
- Perforce: ob `p4 status` P4IGNORE beachtet.
- Syncthing: Inhalt der mitgelieferten `defaults.ignores` (die Doku beschreibt nur den Mechanismus).
- Dropbox: Zahl hinter „a few months“ für „Save hard drive space automatically“.
- OneDrive: die in der Windows-Einstellungsoberfläche angebotenen Tageswerte für „Locally available cloud
  content“ (SS nennt nur den Richtlinienbereich 0–365).
- Mutagen: Die Doku-Seiten tragen keine Version; Aussagen zu Standards stammen aus dem Quelltext 0.18.1.
- VFS for Git: Release-Nummer und Wartungsstatus über die README-Empfehlung für Scalar hinaus.

## 8. Nachtrag Tor 2: Hook-Verträge, die der Code voraussetzt (abgerufen 2026-12-08 über Context7)

Anlass: Tor-2-Befund R3-N-03 (`docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r3.md`) nannte
fünf Annahmen des Codes ohne Beleg in diesem Dokument.

**Claude Code** (Quelle `https://code.claude.com/docs/en/hooks`, über Context7 `/websites/code_claude`):
- „PostToolUse input“: Eingabe mit `tool_input`, `tool_response` und `tool_use_id` (Beispiel mit
  `"tool_use_id": "toolu_01ABC123..."`); „For a failed call, `tool_response` is the error text as a string.“
- „PostToolUse“: „Runs immediately after a tool completes successfully. In the main conversation, `PostToolUse`
  hooks from managed settings also run after some failed calls, so write them to handle both.“ Fehlgeschlagene
  Aufrufe meldet sonst das eigene Ereignis `PostToolUseFailure`.
- „PostToolUse decision control“: `decision: "block"` „adds the `reason` next to the tool result. Claude still sees
  the original output; to replace it, use `updatedToolOutput`“.
- „Hook handler fields“: „If you define the same handler in more than one settings file, it runs once. A plugin's or
  skill's copy of the same handler stays separate.“ Plugin-Hook und Hook der verwalteten Einstellungen laufen also
  beide.

**Codex** (Quelle `github.com/openai/codex`, Zweig `main`, über Context7 `/openai/codex`):
- `codex-rs/core/src/tools/hook_names.rs`: `apply_patch()` hat den kanonischen Namen `apply_patch`; `Write` und
  `Edit` sind nur zusätzliche Matcher-Aliasse. Ein Matcher `apply_patch` trifft also den kanonischen Namen.
- `codex-rs/core/src/tools/registry.rs` (`function_post_tool_use_payload`): bei `!result.success_for_logging()` gibt
  es kein PostToolUse-Ereignis; fehlgeschlagene Werkzeuge erreichen PostToolUse-Hooks nicht.
- `codex-rs/core/src/tools/registry.rs` (`dispatch_any_with_state`): blockiert ein PostToolUse-Hook
  (`should_block`), wird das Werkzeugergebnis verworfen und das Modell sieht nur den Grund; eine Rückmeldung ohne
  Block ersetzt die für das Modell sichtbare Ausgabe ebenfalls durch den Text.
- `codex-rs/config/src/requirements_layers/stack_tests.rs` (`hooks_append_groups_and_reject_conflicting_managed_dirs`):
  Hook-Gruppen der Anforderungsschichten werden angehängt, nicht ersetzt. Dass Hooks aus `config.toml` und aus
  `requirements.toml` beide laufen, folgt daraus nur für Anforderungsschichten untereinander; für die Kombination
  mit `config.toml` bleibt es eine **Annahme** (Folge, falls falsch: die verwaltete Installation ersetzt die
  Nutzer-Installation statt sie zu ergänzen; beide tragen dieselben Hooks, also keine Schutzlücke).
- `codex-rs/config/src/mcp_types.rs`: `tool_timeout_sec` ist die Zeitgrenze je MCP-Werkzeugaufruf eines Servers.
  Ob Codex beim Ablauf eine MCP-Abbruchmeldung (`notifications/cancelled`) an den Server sendet, ist dort nicht
  belegt und bleibt **offen** (betrifft A-24: ein abgebrochener `submit` oder `resolve` läuft im Server weiter).
