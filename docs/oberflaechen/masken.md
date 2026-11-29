# Maskenlisten und Agenten-Sperre

Stand 2026-11-28 (Plan `docs/plaene/2026-11-28-ersetzen-masken-shell/plan.md`, Abschnitte „S1 — Vollsperre“ und „S2 — Maskenlisten“; Befunde `docs/refs/agenten-sperre-elevation-2026-11-28.md` §1–2 und §5). Eine Maskenliste ersetzt Werte (wörtlich, Regex, unscharf mit Toleranz) in jeder Ausgabe von Smart Explorer an einen KI-Agenten durch Platzhalter `⟦Bezeichnung-N⟧` und führt Platzhalter in den Eingaben des Agenten auf die echten Werte zurück. Schützt eine aktive Liste einen Ordner (Schutzpfad), gilt die **Agenten-Sperre**: Claude Code und Codex dürfen dann nur noch die Smart-Explorer-Werkzeuge und Werkzeuge ohne Datei- oder Prozesszugriff nutzen. Pfade unten sind relativ zu `native/crates/`.

## Kern

| Fähigkeit | Verhalten | Beleg |
|---|---|---|
| Listen, Einträge, Schutzpfade, Sperre | Speicher, Rechte je Handelndem (`Agent`, `Cli`, `Gui`, `VerifiedUser`), Klartext nur für `Gui` | `engine/src/masks/mod.rs`, Rechte `engine/src/masks/core/rights.rs`, Verwaltung `engine/src/masks/os/shared/store_admin.rs` (Paket P1) |
| Zustand für den Hook | `lockdown_state()`: `Off`, `On`, `Unknown` (Speicher vorhanden, aber nicht lesbar: wie `On`) ohne Schlüssel | `engine/src/masks/os/shared/store.rs:59` |
| Kodierungen | Einträge jeder Art (wörtlich, Regex, unscharf) werden in UTF-8, UTF-16LE/BE (BOM oder Nullbyte-Muster), Windows-1252, unter Windows zusätzlich in der ANSI- und OEM-Codepage des Systems (auch Doppelbyte) und in JSON-Escapes (`\uXXXX` in beiden Schreibweisen, Surrogatpaare, doppelt maskiert, `\n`/`\r\n` in unscharfen Treffern) gefunden, in `read` (Text und Base64), Schreibwegen und Befehlsausgaben; der Platzhalter steht in UTF-16-Text als UTF-16, sonst als UTF-8; `unmask_bytes` schreibt jeden Wert in der Kodierung seines Fundorts zurück; reines UTF-8 ohne Treffer bleibt Byte für Byte gleich (Plan Teil E, R1) | `engine/src/masks/core/views.rs`, `layout.rs`, `encodings.rs`, `render.rs`, Codepages `engine/src/masks/os/codepages_windows.rs` |
| Erlaubte fremde MCP-Server | Namensliste ohne Geheimnis in `<App-Daten>/ai-plugins/lockdown-servers.json`; fehlt sie oder ist sie beschädigt, ist kein fremder Server erlaubt | `cli/src/cli/hook_servers.rs:19` (`allowed`), `:51` (`valid`), `:85` (`change`) |

## Agenten-Sperre (Hook `se hook`)

| Fähigkeit | Verhalten | Beleg |
|---|---|---|
| Aufruf | `se hook claude` / `se hook codex` (versteckt) liest die `PreToolUse`-Eingabe (Claude Code zusätzlich `PreSkillShellCommand`) von stdin | `cli/src/cli/hook.rs:40` (`HookArgs`), `:54` (`run`) |
| Sperre aus | keine Ausgabe, Exit 0: der Host entscheidet wie bisher | `cli/src/cli/hook.rs:84` (`decide_bytes`) |
| Sperre an oder Zustand unbekannt | Ablehnung `hookSpecificOutput.permissionDecision = "deny"` mit Grund, der das passende se-Werkzeug nennt (Read → `read`, Edit/Write/NotebookEdit → `edit`/`write`/`apply_patch`, Glob/LS → `search`/`list`, Grep → `grep`, Bash/PowerShell/Monitor → `shell`, Ausgabe von Hintergrund-Shells → `job_status`); Exit 2 mit Grund auf stderr, wenn stdout nicht schreibbar ist; `PreSkillShellCommand` immer Exit 2 | `cli/src/cli/hook.rs:114` (`emit`), Gründe `cli/src/cli/hook_policy.rs:82` (`instead`) |
| Abgelehnt | jedes native Datei-, Shell-, Notebook- und LSP-Werkzeug, `BashOutput`/`TaskOutput`, jedes unbekannte Werkzeug (fail-closed), jedes fremde MCP-Werkzeug außer den erlaubten Servern, MCP-Ressourcen fremder Server, `WebFetch` auf Loopback, private, Link-Local-, CGNAT- (100.64/10), unbestimmte und Multicast-Adressen, Namen ohne Punkt, `.local`/`.localhost`/`.internal`/`.lan`/`.home.arpa`/`.intranet`, jedes andere Schema als http/https (auch `file:`); Namen werden aufgelöst und jede Adresse geprüft | `cli/src/cli/hook_policy.rs:116` (`decide_tool`), `:160` (`decide_mcp`); `cli/src/cli/hook_web.rs:9` (`check_url`), `:98` |
| Erlaubt | se-Werkzeuge: Claude Code `mcp__plugin_smart-explorer_se__*` mit `mcp_server.source = "plugin"` (gleichnamige Nutzer-Server zählen nicht), Codex `mcp__smart-explorer__*`; Claude Code ohne Datei- oder Prozesszugriff: Agent, Task, AskUserQuestion, TodoWrite, TaskCreate/Update/List/Get/Stop, KillShell, KillBash, ExitPlanMode, EnterPlanMode, WebSearch, Skill, ToolSearch, SlashCommand, EndConversation, CronCreate/Delete/List, SendMessage, REPL (jeder Unteraufruf von Code Mode kommt einzeln am Hook an); Codex: update_plan, spawn_agent, Agent, send_input, wait, close_agent, resume_agent, request_user_input | `cli/src/cli/hook_policy.rs:42` (`CLAUDE_SAFE`), `:70` (`CODEX_SAFE`) |

## Plugin `se plugin`

| Fähigkeit | Verhalten | Beleg |
|---|---|---|
| Claude Code | erzeugtes Plugin enthält `hooks/hooks.json` mit `PreToolUse` und `PreSkillShellCommand` (Matcher `*`), Handler mit `onFailure: "block"`, Timeout 30 s; Linux/macOS `[ -x '<se>' ] \|\| exit 0; exec '<se>' hook claude`, Windows `shell: "powershell"` mit `Test-Path`, der Pfad in einfachen Anführungszeichen, darin jedes Zeichen doppelt, das PowerShell als einfaches Anführungszeichen liest (U+0027, U+2018 bis U+201B): ein deinstalliertes se legt den Host nicht lahm, ein fehlschlagender Hook blockiert | Datei `cli/src/cli/plugin/files.rs:102`, Handler `cli/src/cli/hook_install.rs:113` (`claude_handler`), `:85` (`powershell_command`), `:47` (`ps_quote`) |
| Codex | eine Gruppe `[[hooks.PreToolUse]]` (Matcher `*`, `command` über die Sitzungsshell mit `-c`, ohne sie `$SHELL -lc`; `commandWindows` als eine Zeile für beide Shells, in denen Codex sie startet: PowerShell (`-NoProfile -Command`, Sitzungsshell unter Windows) und cmd.exe (`%COMSPEC% /C "…"`, wenn der Zug keine einzelne lokale Umgebung hat). PowerShell liest den cmd-Teil als Blockkommentar `<# … #>`, cmd.exe beendet die Zeile mit `&& rem` vor dem PowerShell-Teil (nach einem Fehler läuft `rem` nicht, der Exitstatus des Programms bleibt), die Zeile beginnt mit `` set se_hook=`" <#" ``, damit `<` für cmd.exe in Anführungszeichen steht; im cmd-Teil steht jedes `%` außerhalb der Anführungszeichen, bei verzögerter Erweiterung laut Registry (`DelayedExpansion`) sind `!` und `^` maskiert; Laufwerkspfad ohne `\\?\`) in `config.toml` samt `[hooks.state."<Datei>:pre_tool_use:<i>:0"] trusted_hash` nach der Normalisierung von Codex 0.166.0, damit der Hook ohne Freigabe in `/hooks` läuft; nur die eigene Gruppe und der eigene Vertrauenseintrag werden geändert oder entfernt | `cli/src/cli/plugin/codex_hooks.rs:41` (`apply`), `:124` (`remove`), `:165` (`status`); Hash `cli/src/cli/hook_install.rs:186`, Zeile `:99` (`windows_command`), `:66` (`cmd_quote`), Pfad `:164` (`cmd_program`), Registry `cli/src/cli/os/windows.rs:107` (`cmd_delayed_expansion`) |
| Programm des Hooks | das installierte CLI der Installation (`<Installationsordner>/se`, nicht der MCP-Starter, der nur `mcp` annimmt), sonst das registrierte se | `cli/src/cli/hook_install.rs:29` (`hook_program`) |
| Entfernen | `se plugin uninstall` entfernt Hook-Datei, Codex-Gruppe und die verwalteten Einträge; bei aktiver Sperre erst nach Bestätigung im Systemdialog | `cli/src/cli/plugin/claude.rs:68`, `cli/src/cli/plugin/codex.rs:270`, `:306` |
| Zustand | `se plugin status --json`: Codex-Feld `server.hook` mit `present`, `current`, `trusted` | `cli/src/cli/plugin/codex.rs:403` |

## Härtung über verwaltete Einstellungen

| Fähigkeit | Verhalten | Beleg |
|---|---|---|
| Claude Code | `managed-settings.d/90-smart-explorer.json` im Systemordner (`/etc/claude-code/`, `/Library/Application Support/ClaudeCode/`, `C:\Program Files\ClaudeCode\`): derselbe Hook plus `Read(//…)`/`Edit(//…)`-Ablehnungen für die lokalen Schutzpfade aktiver Listen und die se-App-Daten (wirkt auch auf @-Erwähnungen und IDE-Kontext); Nutzer-Settings (`disableAllHooks`) und Mods schalten ihn nicht ab | `cli/src/cli/hook_managed.rs:55`, `:94` (`deny_rules`), `:116` (`claude_document`) |
| Codex | Gruppe in `requirements.toml` (`/etc/codex/`, `%ProgramData%\OpenAI\Codex\`); verwaltete Hooks gelten als vertraut; alle übrigen Schlüssel, Gruppen und Kommentare bleiben | `cli/src/cli/hook_managed.rs:67`, `:125` (`codex_document`), `:153` |
| Erhöhung | `se elevated managed-hooks apply <hex>` / `remove <claude\|codex\|all>` mit Administratorrechten über `engine::elevate` (UAC, polkit, `sudo -n`) | `cli/src/cli/hook_managed.rs:345` (`run_elevated`), Start `cli/src/cli/hook_elevate.rs` |
| Wann | beim ersten Aktivieren einer Liste mit Schutzpfad und bei jeder Änderung der Schutzpfade (`se masks scope add/remove`, `enable`, `disable`, `delete`, desktop ebenso); nur wenn der Inhalt abweicht, sonst kein Dialog; ohne lokalen Schutzpfad und ohne frühere Einträge nichts | `cli/src/cli/hook_harden.rs:84` (`refresh_if_needed`) |
| Zustand | `current`, `outdated`, `absent`, `unreadable`, `conflict` je Host | `cli/src/cli/hook_managed.rs:209` (`state_for`), `cli/src/cli/hook_harden.rs:65` |

## CLI `se masks`

| Fähigkeit | Einstieg | Beleg |
|---|---|---|
| Listen anzeigen | `se masks list`, `se masks show <Liste>` (Kennung oder Name): Kennung, Name, aktiv, gesperrt, Schutzpfade, Einträge mit Kennung, Art, Bezeichnung, Toleranz, Groß/Klein, ganzes Wort; **nie ein Wert**; `--json` | `cli/src/cli/masks_cli.rs:49` (`MasksCommand`), Ausgabe `cli/src/cli/masks_cli_print.rs` |
| Anlegen und Erweitern | `se masks create <Name>`; `se masks add <Liste> [--kind literal\|regex\|fuzzy] [--label] [--tolerance off\|low\|medium\|high\|<Kürzung>/<Fehler innen>] [--case-sensitive true\|false] [--whole-word true\|false] [--whole-input]`, Werte von stdin, je Zeile einer | `cli/src/cli/masks_cli.rs:241` (`execute`) |
| Ändern | `se masks update <Liste> <Eintrag> [Optionen] [--value-stdin]` | ebd. |
| Schutzpfade | `se masks scope add\|remove <Liste> <Ziel>` (lokaler Pfad oder se-Ziel, auch entfernt) | ebd. |
| Sperren, Aktivieren | `se masks lock\|unlock\|enable\|disable\|delete <Liste>`, `se masks remove-entry <Liste> <Eintrag>` | ebd. |
| Fremde MCP-Server | `se masks servers list\|allow <Name>\|remove <Name>` | `cli/src/cli/masks_cli.rs:357` |
| Zustand, Härtung | `se masks status` (Sperre, Listenzahl, erlaubte Server, Härtung je Host), `se masks harden` | `cli/src/cli/masks_cli.rs:380` |
| Bestätigung | schwächende Änderungen (entsperren, deaktivieren, entfernen, löschen, Wert ändern, Toleranz senken, Server erlauben) und **jede** Änderung einer gesperrten Liste fragen erst über den Systemdialog (`engine::elevate::confirm_user_presence`), dann als `VerifiedUser`; so kann ein Agent über eine Shell nichts schwächen | `cli/src/cli/masks_cli_store.rs:96` (`change`) |

## Desktop-GUI

| Fähigkeit | Bedienweg | Beleg |
|---|---|---|
| Seite | Einstellungen → „Maskenlisten“ (eigener Bereich nach „Integration“) | `gui/src/app/core/settings_navigation.rs:14`, `gui/src/app/core/settings_ui.rs:139` |
| Zustand | Agenten-Sperre an/aus/unbekannt, Härtung je Host mit Pfad, „Härtung jetzt verankern“ | `gui/src/app/core/settings_masks.rs:177` (`status_section`) |
| Listen | anlegen, aktivieren/deaktivieren, sperren/entsperren, löschen | `gui/src/app/core/settings_masks.rs:279` (`list_body`) |
| Einträge | Wert verdeckt („••••••“), „Anzeigen“ liest ihn als `Actor::Gui`, „Verbergen“; Bearbeiten, Entfernen | `gui/src/app/core/settings_masks.rs:364` (`entry_row`) |
| Eintragsformular | Art (wörtlich, Regex, unscharf), Wert verdeckt mit „sichtbar“, Bezeichnung, Toleranz als Stufe (aus, gering, mittel, hoch) oder Zahlen (Kürzung, Fehler innen), Groß/Klein, nur ganzes Wort | `gui/src/app/core/settings_masks_form.rs:161` (`form_ui`) |
| Schutzpfade | „Ordner wählen …“ öffnet die In-App-Ordnerauswahl mit dem Zweck „Ordner schützen“ (lokale und entfernte Orte) oder ein Ziel als Text (`@nas:/pfad`, `sftp://…`, `share://…`); Freigeben | `gui/src/app/core/settings_masks.rs:177`, `:333`, Zweck `gui/src/app/core/picker_types.rs:29` |
| Erlaubte MCP-Server | Liste, Erlauben (Systemdialog über `se masks servers allow`), Entfernen | `gui/src/app/core/settings_masks.rs:177` |
| Bestätigung | Änderung als `Actor::Gui`; lehnt der Speicher sie als schwächend ab, Systemdialog, dann als `VerifiedUser` | `gui/src/app/core/settings_masks_work.rs:91` (`as_user`) |
| Härtung nach Änderung | nach Schutzpfad-, Aktiv- und Löschänderungen `se masks harden` | `gui/src/app/core/settings_masks_work.rs:43` (`touches_scopes`), `:181` (`run`) |

## MCP `se mcp`

| Fähigkeit | Einstieg | Beleg |
|---|---|---|
| Werkzeug `masks` | `list` (ohne Werte), `create`, `add`, `add_path`; gesperrte Listen lehnen jede Änderung ab; Entsperren, Deaktivieren, Entfernen nur für den Nutzer | `cli/src/cli/mcp/masks_tool.rs` (Paket P4a), Katalog `cli/src/cli/mcp/catalog.rs` |
| Maskierung | jede Ausgabe mit allen aktiven Listen maskiert, jede Eingabe zurückgeführt | `cli/src/cli/mcp/mask_layer.rs` (Paket P4a) |
| Eigene Daten und Programme | bei aktiver Liste lehnen die se-Werkzeuge Zugriffe auf die App-Daten von se, die Konfiguration der Agent-Hosts und das Installationsverzeichnis von se ab (verwaltete Installation ganz, lose Kopie: die Programme `se`, App, Starter, Updater); die Wortprüfung von `shell` und `exec` auf diesem Gerät prüft Wörter und die ganze Befehlszeile; Job-Zusammenfassungen, Fortschritt und Muster erscheinen maskiert; die Vorschau von `replace` stammt aus dem ganz maskierten Inhalt (Plan Teil E, R2) | `engine/src/masks/os/shared/guarded.rs:41`, `:75`, `cli/src/cli/mcp/shell_tool_guard.rs`, `cli/src/cli/mcp/replace_tool_preview.rs` |

## Lücken und Ausnahmen

- **Android:** keine Maskenlisten-Oberfläche. Grund: Android führt keinen MCP-Server aus; Maskenlisten wirken nur dort, wo ein Agent `se mcp` nutzt.
- **Absichtliche Umgehung über die se-Shell:** ein Agent, der die Ausgabe in der se-Shell umkodiert (Base64, Hex), Daten hochlädt und öffentlich wieder abruft, ein se-Programm über Umwege ersetzt, die die Wortprüfung nicht erkennt (relative Namen, Windows-Kurznamen, Links), oder andere Agentenprogramme startet, umgeht die Maskierung; sie trifft Bytes, nicht ihre Bedeutung, und ohne Isolation durch das Betriebssystem kann eine Shell jede Umformung ausführen (Plan S1, Teil E).
- **Kodierungen:** UTF-16 ohne BOM wird nur am Nullbyte-Muster erkannt (kyrillischer oder CJK-Text ohne Nullbytes nicht); bei Big-Endian ohne BOM nach anderen Bytes ist kein Wert sichtbar, der Platzhalter kann aber um ein Byte verschoben stehen; ein Platzhalter für Codepage-Bytes lässt sich nur über den Bytepfad zurückführen (`unmask` für Text meldet `NotText`).
- **Ströme:** ein Regex-Eintrag ohne obere Länge, dessen Treffer in einer Befehlsausgabe über 64 KiB Fenster plus 4 MiB Rückhalt hinausreicht, wird im Strom nicht erkannt; `read` maskiert die ganze Datei.
- **Codex:** Hooks sind fail-open (ein abstürzender Hook lässt den Aufruf laufen); `write_stdin` in eine vor dem Aktivieren geöffnete Shell erreicht keinen Hook (Ref. §2.1–2.2). Die Vertrauens-Hash-Bildung folgt Codex 0.166.0; weicht die Pfadschreibweise der Konfigurationsdatei ab, zeigt `/hooks` den Hook zur Freigabe, und die verwaltete Gruppe in `requirements.toml` gilt ohnehin.
- **Claude Code:** Mods können Plugin-Hooks übergehen, verwaltete `PreToolUse`-Hooks nicht (Ref. §1.6); ein vorhandenes MDM- oder Server-Profil ersetzt die Dateiquelle der verwalteten Einstellungen (CC-managed „Precedence within the managed tier“).
- **Kosten:** jeder Werkzeugaufruf startet `se hook` einmal; unter Windows startet Claude Code dafür PowerShell.
