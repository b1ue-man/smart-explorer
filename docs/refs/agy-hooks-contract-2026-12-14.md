# Antigravity (AGY) Lifecycle Hooks & Tool Contract

Stand: **2026-12-14** · Primärquelle: lokale Antigravity-CLI-Built-in-Spezifikation (`agy-customizations/SKILL.md` und `agy-customizations/docs/hooks.md`, geprüft am 2026-12-14) sowie beobachtete Laufzeit-Hook-Struktur (`~/.gemini/config/hooks.json`).

---

## 1. Fundorte & Ausführungsmodell (`hooks.json`)

- **Global (benutzerbezogen):** `~/.gemini/config/hooks.json` (gilt für alle Workspaces im jeweiligen `$HOME`; isolierte Sitzungs-Homes müssen ihre eigene `hooks.json` bereitstellen).
- **Workspace-bezogen:** `.agents/hooks.json`, `.agent/hooks.json`, `_agents/hooks.json`, `_agent/hooks.json` (vom `cwd` aufwärts bis zur Repo-Wurzel).
- **Top-Level-Struktur:** JSON-Objekt mit Hook-Namen als Schlüssel (z. B. `"smart-explorer"`). Mehrere benannte Hooks werden pro Event gemergt und sequenziell ausgeführt. Optional `"enabled": false` deaktiviert den gesamten benannten Hook.
- **Handler-Ausführung:**
  - `type`: `"command"` (einzig unterstützter Typ, optional, Default `"command"`).
  - `command`: Shell-Befehl — läuft via `sh -c` auf Unix und **`cmd /c`** auf Windows (nicht PowerShell!). Das Arbeitsverzeichnis des Hook-Prozesses ist der Ordner, der `hooks.json` enthält (nicht das Agenten-`cwd`!).
  - `timeout`: Sekunden (optional, Default `30`).
  - Alle Hooks laufen **synchron** (kein Async-/Rewake-Modus).

### Event-Struktur in `hooks.json`

| Event | Struktur in `hooks.json` | Matcher |
|---|---|---|
| `PreToolUse` | **Gruppiert:** `[{ "matcher": "...", "hooks": [ { "type": "command", "command": "...", "timeout": 30 } ] }]` | Regex gegen Toolnamen (`"*"` oder `""` = alle Tools) |
| `PostToolUse` | **Gruppiert:** `[{ "matcher": "...", "hooks": [ ... ] }]` | Regex gegen Toolnamen |
| `Stop` | **Flach:** `[ { "type": "command", "command": "...", "timeout": 30 } ]` | N/A (ignoriert) |
| `SessionStart`, `PreInvocation`, `PostInvocation` | **Flach:** `[ { ... } ]` | N/A |

### Beispiel-`hooks.json` für Smart Explorer

Unix (`hook_program` via `sh_quote`, fehlendes Binary lässt durch wie bei Claude):

```json
{
  "smart-explorer": {
    "PreToolUse": [
      {
        "matcher": "*",
        "hooks": [
          {
            "type": "command",
            "command": "[ -x '/usr/local/bin/se' ] || exit 0; exec '/usr/local/bin/se' hook agy",
            "timeout": 30
          }
        ]
      }
    ],
    "PostToolUse": [
      {
        "matcher": "write_file|edit_file|write_to_file|replace_file_content|multi_replace_file_content|apply_patch|call_mcp_tool|mcp_.*smart.explorer.*",
        "hooks": [
          {
            "type": "command",
            "command": "[ -x '/usr/local/bin/se' ] || exit 0; exec '/usr/local/bin/se' hook agy",
            "timeout": 30
          }
        ]
      }
    ],
    "Stop": [
      {
        "type": "command",
        "command": "[ -x '/usr/local/bin/se' ] || exit 0; exec '/usr/local/bin/se' hook agy",
        "timeout": 30
      }
    ]
  }
}
```

Windows (`cmd /c`, `hook_program` via `cmd_quote`):

```json
{
  "smart-explorer": {
    "PreToolUse": [
      {
        "matcher": "*",
        "hooks": [
          {
            "type": "command",
            "command": "if not exist \"C:\\Program Files\\Smart Explorer\\se.exe\" exit /b 0 & \"C:\\Program Files\\Smart Explorer\\se.exe\" hook agy",
            "timeout": 30
          }
        ]
      }
    ],
    "PostToolUse": [
      {
        "matcher": "write_file|edit_file|write_to_file|replace_file_content|multi_replace_file_content|apply_patch|call_mcp_tool|mcp_.*smart.explorer.*",
        "hooks": [
          {
            "type": "command",
            "command": "if not exist \"C:\\Program Files\\Smart Explorer\\se.exe\" exit /b 0 & \"C:\\Program Files\\Smart Explorer\\se.exe\" hook agy",
            "timeout": 30
          }
        ]
      }
    ],
    "Stop": [
      {
        "type": "command",
        "command": "if not exist \"C:\\Program Files\\Smart Explorer\\se.exe\" exit /b 0 & \"C:\\Program Files\\Smart Explorer\\se.exe\" hook agy",
        "timeout": 30
      }
    ]
  }
}
```

---

## 2. Input-/Output-Vertrag (striktes camelCase-Protojson)

- Alle JSON-Schlüssel in `stdin` und `stdout` sind **camelCase** (protojson).
- `stdout` wird **strikt** mit protojson geparst: unbekannte Top-Level-Schlüssel oder fehlerhafte Struktur führen zu Deserialisierungsfehlern.
- **Fehlerbehandlung in AGY:**
  - User- und Workspace-Hooks (`hooks.json`): Nicht-Null-Exit, fehlendes Binary, Timeout oder ungültiges JSON werden geloggt und **fail-open** behandelt!
  - Organization-Required `PreToolUse`-Hooks, Sandbox-Refusals und MCP/SDK-Policy-Hooks bleiben **fail-closed** (und verlangen bei nicht-leerem JSON ein explizites `decision`-Feld).
  - Konsequenz für `se hook agy`:
    - `PreToolUse` Erlaubnis: **`{"decision":"allow"}` + Exit 0** (funktioniert für User-/Workspace- UND Organization-Required-Hooks).
    - `PreToolUse` Verweigerung: **`{"decision":"deny","reason":"..."}` + Exit 0** (stderr + Exit 2 ausschließlich als letzter Fallback, wenn `stdout` nicht beschreibbar ist).
    - `PostToolUse`: **`{}` + Exit 0** (niemals Claude-`{"decision":"block"}`!).
    - `Stop` Erlaubnis: **`{"decision":"allow"}` + Exit 0** (`decision` ist im `Stop`-Schema required; jeder Wert außer `"continue"` erlaubt den Stop).
    - `Stop` Blockade: **`{"decision":"continue","reason":"..."}` + Exit 0**.
    - Sonstige Events (`SessionStart`, `PreInvocation`, `PostInvocation`): **`{}` + Exit 0**.

### Gemeinsame Eingabefelder (`stdin`)

```json
{
  "conversationId": "ec33ebf9-0cba-4100-8142-c61503f6c587",
  "workspacePaths": ["/path/to/workspace"],
  "transcriptPath": "/path/to/home/.gemini/antigravity-cli/brain/id/.system_generated/logs/transcript.jsonl",
  "artifactDirectoryPath": "/path/to/home/.gemini/antigravity-cli/brain/id",
  "modelName": "auto",
  "lastUserInput": "Fix the failing unit test",
  "hookEventName": "PreToolUse",
  "cwd": "/path/to/workspace"
}
```

- `cwd` ist das Arbeitsverzeichnis des Agenten (wo Befehle per Default laufen), **nicht** das Prozess-`cwd` des Hooks (das auf den Ordner von `hooks.json` zeigt).

### `PreToolUse` & `PostToolUse` Eingabe

```json
{
  "hookEventName": "PreToolUse",
  "conversationId": "ec33ebf9-0cba-4100-8142-c61503f6c587",
  "cwd": "/path/to/workspace",
  "workspacePaths": ["/path/to/workspace"],
  "toolCall": {
    "id": "toolu_01",
    "name": "run_command",
    "args": {
      "CommandLine": "npm test"
    }
  },
  "stepIdx": 19
}
```

Bei `PostToolUse` zusätzlich `"error": "exit status 1"` (nicht-leerer String, wenn das Tool fehlgeschlagen ist).

### `Stop` Eingabe

```json
{
  "hookEventName": "Stop",
  "conversationId": "ec33ebf9-0cba-4100-8142-c61503f6c587",
  "cwd": "/path/to/workspace",
  "executionNum": 1,
  "terminationReason": "NO_TOOL_CALL",
  "error": "",
  "fullyIdle": true,
  "continuationActive": false
}
```

`terminationReason`-Werte, die niemals durch einen `Stop`-Hook in eine Schleife gezwungen werden dürfen:
`USER_CANCELED`, `ERROR`, `MAX_INVOCATIONS`, `MAX_FORCED_INVOCATIONS`, `MAX_TOKEN_BUDGET_EXCEEDED`, `TERMINAL_STEP_TYPE`, `TERMINAL_CUSTOM_HOOK`, `INJECTED_RESPONSE`.

---

## 3. AGY-Toolnamen & Argumentfelder

| Kategorie | Toolnamen | Relevante Felder in `toolCall.args` |
|---|---|---|
| Host-Schreibtools | `write_file`, `edit_file`, `write_to_file`, `replace_file_content`, `multi_replace_file_content`, `apply_patch` | `Path`, `path`, `file_path`, `TargetFile`, `AbsolutePath`; bei `apply_patch`: `patch`, `Patch`, `input`, `command` |
| Host-Lese-/Suchtools | `read_file`, `view_file`, `view_file_outline`, `view_code_item`, `view_image`, `list_dir`, `find_by_name`, `grep_search` | `Path`, `path`, `file_path`, `AbsolutePath`, `File`, `DirectoryPath`, `dir_path`, `SearchDirectory`, `SearchPath` |
| Host-Shell / Ausführung | `run_command`, `send_command_input`, `manage_task`, `run_workflow` | `run_command`: `CommandLine`/`command`/`cmd`, `Cwd`/`cwd`/`workdir`; `send_command_input`: `Input`/`input`/`CommandLine`; `manage_task`: `Action` (`send_input` vs. `list`/`status`/`kill`), `Input`, `TaskId`; `run_workflow`: `Cwd`/`cwd`, `ScriptPath`, `Script` |
| Terminal-Abfrage | `command_status`, `read_terminal` | Reine Status-/Ausgabeabfrage (im Masken-Lockdown gesperrt wie `BashOutput`; im Projektschutz frei) |
| Web-Tool | `read_url_content` | `Url`/`url` (im Masken-Lockdown wie `WebFetch`) |
| Konfigurierte MCP-Tools | Eager: `mcp_<server>_<tool>` / `mcp__<server>__<tool>`; Lazy: `call_mcp_tool`; Ressourcen: `list_resources`, `read_resource` | `call_mcp_tool`: `ServerName`, `ToolName`, `Arguments` |
| Datei-/prozessfreie UI-Tools (`AGY_SAFE` für Masken-`Unknown`) | `ask_question`, `update_steps` | Delegation/Orchestrierung (`invoke_subagent`, `define_subagent`, `manage_subagents`, `swarm`, `schedule`, `send_message`, `run_workflow`) werden ausdrücklich **nicht** als `AGY_SAFE` eingestuft. |
