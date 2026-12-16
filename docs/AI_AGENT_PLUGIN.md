# Smart Explorer für KI-Agenten (`se mcp`, `se plugin`)

Quellstand: 2026-10-26; die neue Generationsverwaltung wartet noch auf die
gemeinsame Remote-Abnahme und den terminalen Release. Aktueller Vertrag:
[`P13/P29`](plaene/2026-10-24-batches/agentenvertrag.md).
Historische Planung und Entscheidungen:
[`docs/plaene/2026-10-12-ki-agenten-plugin/plan.md`](plaene/2026-10-12-ki-agenten-plugin/plan.md),
Vorrang vor den Datei-Werkzeugen des Hosts sowie dauerhafte Shell-Sitzungen und Anhängen
(Abschnitt R4):
[`docs/plaene/2026-10-14-analyse-id-plugin-vorrang/plan.md`](plaene/2026-10-14-analyse-id-plugin-vorrang/plan.md).
Echte Terminalsitzungen in `se shell` (PTY, Anhängen von Terminals, Agenten nur an Befehlssitzungen):
[`docs/plaene/2026-10-14-echtes-terminal/plan.md`](plaene/2026-10-14-echtes-terminal/plan.md).
Hostverträge: [`refs/claude-code-plugins-mcp-2026-10-12.md`](refs/claude-code-plugins-mcp-2026-10-12.md),
[`refs/codex-mcp-spec-rmcp-2026-10-12.md`](refs/codex-mcp-spec-rmcp-2026-10-12.md).

Die Terminalversion `se` bringt einen MCP-Server mit (Model Context Protocol). KI-Agenten wie
Claude Code oder Codex starten ihn selbst und bekommen damit dieselben gespeicherten
Verbindungen, Zugangsdaten, Share-Peers und denselben Hintergrunddienst wie die App: Dateien auf
allen Remotes, Übertragungen, Namenssuche, Befehle auf entfernten Rechnern und jeden weiteren
`se`-Befehl. Android ist ausgenommen (siehe „Grenzen“).

## Installieren

| Befehl | Wirkung |
|---|---|
| `se plugin install` | in jeden gefundenen Host (Claude Code und/oder Codex) |
| `se plugin install claude` | nur Claude Code |
| `se plugin install codex` | nur Codex |
| `se plugin install agy [--path <PFAD>]` | Antigravity-Hooks (`hooks.json`, Standard `~/.gemini/config/hooks.json`; idempotent, Fremdeinträge bleiben erhalten) |
| `se plugin status [--json]` | gefundene Host-CLIs, installierter Stand, ob die erzeugten Dateien zu diesem `se` passen |
| `se plugin uninstall [claude\|codex\|agy]` | Plugin/Servereintrag bzw. AGY-Hook-Eintrag entfernen und nur die von `se` erzeugten Dateien löschen; Ordner, die dadurch leer werden, entfernt `se` mit, Ordner mit eigenen Dateien des Nutzers bleiben |
| `se plugin config <claude\|codex\|generic\|vscode\|opencode\|agy-hooks>` | Konfiguration bzw. AGY-`hooks.json`-Vorlage mit absolutem Pfad ausgeben |

Danach eine neue Agent-Sitzung starten.

Dieselben Schritte bietet die Desktop-App unter **Einstellungen → Integration → KI-Agenten
(Claude Code, Codex)**: Status je Host, „In alle gefundenen installieren“, „Nur Claude Code“,
„Nur Codex“, „Entfernen“ und „Konfiguration zeigen“ für die übrigen MCP-Clients. Die App führt dafür
das neben ihr installierte `se` mit `plugin …` aus, sodass GUI und Terminal dieselben Dateien und
Host-Einträge erzeugen (`native/src/app/core/settings_ai_plugin.rs`). Auf Android gibt es kein `se`
und damit keinen MCP-Server.

- **Claude Code:** `se` schreibt einen lokalen Plugin-Marketplace nach
  `<App-Daten>/smart_explorer/ai-plugins/claude/` (Plugin `smart-explorer` mit `.mcp.json` →
  absoluter Pfad des geprüften Installationsstarters + `mcp`, bei einer bisherigen
  Nur-Terminal-Installation ohne Managed-Manifest der vorhandene lokale `se`-Pfad,
  Skill `smart-explorer`) und ruft
  `claude plugin marketplace add <Ordner> --scope user` sowie
  `claude plugin install smart-explorer@smart-explorer --scope user -y`. Claude Code lädt Plugins
  lokaler Marketplaces bei jedem Sitzungsstart direkt aus dem Ordner. Die Tools heißen
  `mcp__plugin_smart-explorer_se__<tool>`; dauerhaft erlauben lassen sie sich mit der
  Berechtigungsregel `mcp__plugin_smart-explorer_se__*` in den eigenen Claude-Code-Einstellungen
  (Plugins dürfen keine Regeln mitbringen).
- **Codex:** formatwahrende Änderung von `mcp_servers.smart-explorer` in
  `$CODEX_HOME/config.toml`, ohne `CODEX_HOME` in `~/.codex/config.toml`, sowie der
  Skill unter `~/.agents/skills/smart-explorer/SKILL.md`. Der Eintrag startet den
  geprüften Installationsstarter mit `mcp`; ohne Managed-Manifest bleibt der
  vorhandene absolute lokale `se mcp`-Einstieg verwendbar. Eigentumsfingerprints schützen die
  verwalteten Felder `command` und `args`; Kommentare, unbekannte Schlüssel,
  Toolfilter und vorhandene `env`-Werte bleiben erhalten. Ein neu angelegter
  Eintrag übernimmt auf Linux die gesetzten Werte `XDG_DATA_HOME`, `XDG_RUNTIME_DIR` und
  `DBUS_SESSION_BUS_ADDRESS`. Ein beobachteter Bearbeitungskonflikt erscheint
  als `integration_conflict`; er löst kein Entfernen und erneutes Anlegen aus.
- **Andere Clients** (Cursor, VS Code, Gemini CLI/Antigravity, OpenCode, Claude Desktop):
  `se plugin config generic|vscode|opencode` ausgeben und in deren MCP-Konfiguration eintragen.

Jedes Release bringt einen eigenen Starter (`mcp/launchers/<SHA-256>/`); nach
dem Update lässt der Manifest nur noch dessen Hash zu (`allowed_launcher_hashes`),
und die Profilauffrischung trägt ihn in die eigenen Profile ein. Ein vom Host
gestarteter Starter startet seit 0.5.197 keine Runtime selbst: Er hält die
stdio-Verbindung und startet den bestätigten Starter der Installation als Kind
(Abschnitt „Updates“). Ein noch eingetragener älterer Starter ab 0.5.197 erreicht
so ebenfalls die bestätigte Generation.
Neue Serverprozesse wählen die bestätigte Generation der Installation.
Die Basisskill-Datei bleibt versionsunabhängig; der laufende MCP-Server liefert
seine maßgeblichen Anweisungen und seinen Werkzeugkatalog. Die Migration eines
alten Eintrags setzt einen belegten verwalteten Zustand voraus. Manuell
bearbeitete Einträge werden bei einem Konflikt erhalten.

## Vorrang vor den Datei-Werkzeugen des Hosts

Ab 0.5.178 empfiehlt sich das Plugin dem Agenten selbst als erste Wahl für jede Dateiaufgabe,
lokal wie entfernt:

- **Server-Anweisungen** (`instructions` der MCP-Initialisierung): Der erste Absatz verlangt, die
  Smart-Explorer-Tools (seit 2026-11-27 mit `root` und `grep`) vor den eingebauten
  Datei-Werkzeugen (Read, Write, Edit, Glob, Grep, LS) und vor Shell-Dateibefehlen (`ls`, `cat`,
  `find`, `grep`, `cp`, `mv`, `rm`, `scp`, `rsync`) zu nutzen. Auf diese weicht der Agent nur
  aus, wenn ein Smart-Explorer-Tool scheitert oder die Funktion fehlt. Der Absatz ist mit 504
  Zeichen in den ersten 512 Zeichen vollständig, die Codex auswertet.
- **Befehle statt Terminal:** Der zweite Absatz der Anweisungen verlangt, Befehle auf
  SSH-Remotes und Share-Peers mit `exec` auszuführen statt mit `ssh` oder `se exec` im Terminal
  des Agenten, und nennt die Shell je Ziel (Abschnitt „Remote-Ausführung“, „Shell je Ziel“),
  dass Windows PowerShell 5.1 kein `&&`/`||` kennt (`a; if ($?) { b }`), die Wahl mit `shell`
  bzw. `argv`, dass Ergebnisse die Shell in `shell` nennen und `connections` je Share-Peer `os`.
  Der dritte Absatz nennt die Ziele, das Arbeitsziel (`root`), `grep` und `read` nach Zeilen.
  Die Anweisungen haben 2 034 Byte (Grenze von Claude Code: 2 048).
- **Vorab geladen in Claude Code:** `connections`, `root`, `list`, `stat`, `read`, `write`,
  `edit`, `mkdir`, `remove`, `copy`, `move`, `search`, `grep`, `exec`, `job_status`,
  `job_input`, `job_cancel` und `sessions` tragen `_meta["anthropic/alwaysLoad"]: true`. Claude Code zeigt sie damit ohne
  Tool-Suche, ohne den Sitzungsstart aufzuhalten. `exec`, `job_input`, `job_cancel` und
  `sessions` sind seit 2026-11-25 dabei (Nutzermeldung: Agenten fanden die verzögerten
  Befehls-Tools nicht und nutzten `se exec` und `ssh` in ihrem Terminal). `status`, `se`,
  `screen`, `screen_window`, `screen_input`, `tcp_forward`, `apps`, `rdp` und `login` bleiben
  verzögert; die Anweisungen nennen die Suche nach `smart-explorer`. Wer alle Tools verzögert
  haben will, setzt im eigenen Servereintrag `"alwaysLoad": false` (ab Claude Code v2.1.287).
- **Tool-Beschreibungen** nennen jeweils das ersetzte Werkzeug, zum Beispiel „Use it instead of
  Read or `cat`“.
- **Skill und Manifest:** Die Skill-Beschreibung (Auslöser in Claude Code und Codex) beginnt mit
  dem Vorrang und nennt `exec` statt `ssh` oder `se exec` im Terminal. Der Skill
  (`native/crates/cli/src/cli/plugin/assets/SKILL.md`) nennt den Vorrang, die Shell je Ziel von
  `exec` (Windows-Peer: PowerShell 7, sonst Windows PowerShell 5.1 ohne `&&`/`||`;
  Linux-/Android-Peer und SSH-Remote: Login-Shell), die Wahl mit `shell` bzw. `argv`, das
  Ergebnisfeld `shell` und `os` in `connections`. Die Plugin-Beschreibung in
  `plugin.json`/`marketplace.json` nennt den Vorrang ebenfalls.
- Inhaltssuche in Dateien übernimmt seit 2026-11-27 `grep` (vorher blieb sie beim Host, weil
  `search` nur Namen sucht); lokale Builds bleiben beim Host.

Nach der Migration zum Installationsstarter wählen neue Serverprozesse die neue
Runtime ohne erneute Registrierung. Eine laufende kompatible Verbindung behält
ihren bisherigen Katalog. Ein Dateirefresh allein lädt keine neuen Tools in
einen bereits initialisierten Hostprozess.

## Tools

| Tool | Zweck | Markierung |
|---|---|---|
| `status` | Version, Installation, Zugangsdatenspeicher, Hintergrunddienst, Share-Zustand, Plugin-Dateien | nur lesend |
| `connections` | gespeicherte Remotes und Share-Peers mit `target`-Präfix und `exec`-Art (`ssh`/`share`); je Share-Peer `os` (`windows`, `linux`, `android`, `null` vor dem ersten Exec-Start dort) | nur lesend |
| `root` | Arbeitsziel der Sitzung setzen (`set`, jede Zielart; prüft per `stat`, dass es ein erreichbarer Ordner ist, und meldet `kind`, Gerät bzw. Server, `via` und bei Share-Peers die aktuelle `route`), zeigen (`show`), entfernen (`clear`) | nur lesend |
| `list`, `stat`, `read` | Verzeichnis (seitenweise, `type` `file`/`dir`/`symlink`/`special`), Metadaten mit `etag`, Inhalt ab Byte-Offset (Text oder base64; über einen Link der Inhalt seines Ziels mit `size`/`etag` = null und `through_link: true`) oder mit `line`/`lines` nummerierte Zeilen wie `cat -n` (Zeilennummer, Tabulator, Text; weiter mit `line` = `next_line`, `total_lines` am Ende, `crlf`, `cut_lines` für Zeilen länger als die Seite) | nur lesend |
| `write`, `edit` | Datei anlegen/ersetzen, exakte Textersetzungen; `if_match` = `etag` schützt vor verlorenen Änderungen; nie durch einen Link als Datei hindurch | zerstörend |
| `apply_patch` | Mehrdatei-Änderung im Patchformat von Codex (Hinzufügen, Löschen, Aktualisieren, Verschieben); der ganze Patch wird zuerst berechnet, jede Datei ganz oder gar nicht veröffentlicht, gebunden an das gelesene `etag` (`mcp/patch_tool.rs`) | zerstörend |
| `mkdir`, `remove` | Ordner anlegen; löschen wie `se rm --force` (Wurzeln nur mit `allow_root`) | ändernd / zerstörend |
| `copy`, `move` | wie `se cp`/`se mv` zwischen beliebigen Zielen, als Job; Ergebnis mit `omitted` (übersprungene Links/Sonderdateien) und `kept_directories` (beim Verschieben behaltene Quellordner) | zerstörend (Überschreiben) |
| `search` | Namenssuche (Text oder Glob), Treffer seitenweise, als Job; Links und Sonderdateien als eigene Treffer (`symlink`, `special`), nie betreten | nur lesend |
| `grep` | Inhaltssuche wie „Suchen in Dateien“ von Notepad++ (`mode` normal/extended/regex, `match_case`, `whole_word`, `dot_matches_newline`, `filters` = Filterfeld, `folders`/`exclude_folders` = Regex auf den relativen Ordnerpfad, `subfolders`, `hidden`, `context_lines`), als Job; `output` content (`rel:zeile:text`), files oder count (`rel:anzahl`), `format` json (JSON-Zeilen mit `rel`, `line`, `text`, `ranges`); seitenweise über `hits_offset`; Ergebnis mit `files_searched`, `files_matched`, `hits`, `skipped` (+ `skipped_items`), `limited`, `searched_at` (`local`, `agent`, `host`, `reading`); ein ungültiges Muster scheitert sofort | nur lesend |
| `replace` | Ersetzen in Dateien wie Notepad++ „Replace in Files“ (Felder von `grep` plus `replacement`, `files`/`hits`, `dry_run`, `undo`, `history`), als Job; Original jeder geänderten Datei verschlüsselt im Journal (`mcp/replace_tool.rs`) | zerstörend |
| `shell` | Befehl durch Smart Explorer statt der eigenen Shell des Agenten: ohne Arbeitsziel lokal, sonst auf dem Gerät oder Server des Arbeitsziels in dessen Ordner; `session` für eine dauerhafte Shell (lokal auch); `elevated` erhöht (Windows UAC, Linux polkit, ohne polkit-Agenten `sudo -n`; unter Linux startet als root nur eine Kopie von `se` in einem neuen Ordner, der root gehört, wenn ihr SHA-256 dem anfragenden Programm entspricht, `engine/src/elevate/os/linux_os/checked_start.sh`; SSH `sudo`, Passwort lokal abgefragt; Share-Peer fragt dort) (`mcp/shell_tool.rs`, `engine/src/elevate/`) | zerstörend |
| `exec` | Befehl auf gespeichertem SFTP-Remote (SSH) oder Share-Peer, als Job; mit `session` in einer dauerhaften Shell; `shell` wählt die Shell, das Ergebnis nennt sie in `shell`; `elevated` wie bei `shell`; unter einem Share-Arbeitsziel startet es im Share-Ordner (Feld `share_cwd`, Fähigkeit `exec_share_cwd_v1`) | zerstörend |
| `sessions` | dauerhafte Shell-Sitzungen auflisten (mit `kind` `commands` oder `terminal`, `dialect` und `shell`), einer mit `se shell -T --attachable` geöffneten Befehlssitzung beitreten (`attach`; Terminalsitzungen werden abgelehnt), Aktivität der anderen lesen (`activity`), schließen bzw. lösen (`close`) | ändernd |
| `masks` | Maskenlisten des Geräts: anzeigen (nie Werte), anlegen, Einträge und Schutzpfade hinzufügen; Sperren und Schwächen nur für den Nutzer (`mcp/masks_tool.rs`, [`oberflaechen/masken.md`](oberflaechen/masken.md)) | ändernd |
| `job_status`, `job_input`, `job_cancel` | Jobs verfolgen (Ausgabe ab Offset), stdin senden, abbrechen | lesend / ändernd |
| `screen` | Geräte, Bildschirmfähigkeit, Quellen und begrenzte Standbilder; `audio` mit `on` speichert die Toneinstellung des Betrachters | ändernd (nur `audio` mit `on`), sonst lesend |
| `screen_input` | Eingabe über den autorisierten Bildschirmvertrag | ändernd |
| `screen_window` | Nativen Fensterbetrachter mit gebundener Quelle öffnen | ändernd |
| `tcp_forward` | Autorisierten TCP-Tunnel starten, anzeigen und schließen | ändernd |
| `apps` | Installierten Hostkatalog lesen und eine ausdrücklich freigegebene Kataloganwendung starten | lesend / ändernd |
| `rdp` | Authentifizierten Dienstbestand und vorhandene Clients verwenden; Client und Lease gemeinsam besitzen | lesend / ändernd |
| `login` | Explizites gepinntes Maschinenziel und autorisierte Login-Sitzung; keine Loginpixel in JSON | lesend / ändernd |
| `se` | jeder weitere `se`-Befehl als Kindprozess (Share-Verwaltung, Verbindungen anlegen, Laufwerke, Update, Diagnose) | zerstörend |

Die neuen Fernzugriffsanschlüsse sind im laufenden Kandidaten registriert
(`native/src/cli/mcp/catalog.rs`, `server.rs`); die Tabelle ist kein
Releasebeleg. Rechte, Besitz und Plattformausnahmen stehen in
[`oberflaechen/fernzugriff.md`](oberflaechen/fernzugriff.md).

**Ziele** folgen der `se`-Grammatik: `@label:/pfad`, gespeicherte `sftp://`/`ftp://`/`ftps://`/
`webdav://`-Endpunkte, `share://direct/<id>/pfad`, `share://room/<raum>/<gerät>/pfad`,
`gdrive:///pfad`, `vault://<site>/pfad`, lokale und UNC-Pfade. Ohne Arbeitsziel müssen lokale
Pfade absolut sein: das Arbeitsverzeichnis des Servers bestimmt der Agent-Host.

**Arbeitsziel** (seit 2026-11-27, `native/crates/cli/src/cli/mcp/root_tool.rs`, `root_path.rs`,
`targets.rs`): `root` mit `set` macht ein Ziel jeder Art zum Arbeitsziel der Sitzung, wie ein
offener Tab im Explorer. Danach nehmen alle Datei-Tools (`list`, `stat`, `read`, `write`, `edit`,
`apply_patch`, `mkdir`, `remove`, `copy`, `move`, `search`, `grep`, `replace`) relative Pfade darunter (`src/main.rs`; `.`
und ein leeres Ziel sind das Arbeitsziel selbst); `..` darf innerhalb klettern, aber nie darüber
hinaus (Fehlermeldung). Das Feld heißt `target`: Nennt ein Aufruf den Eintrag stattdessen als
`path`, `file_path`, `filePath`, `file` oder `filename`, scheitert er mit dem Hinweis auf `target`,
statt still das Arbeitsziel zu meinen (seit 2026-12-15). `copy` und `move` verlangen eine
genannte `source` (`.` ist das Arbeitsziel); leer oder fehlend scheitern sie mit dieser Meldung.
Fehler von `edit` und `grep` beginnen mit dem betroffenen Pfad. `grep` im `mode` normal sucht das
Muster wörtlich; bleibt ein Muster mit Regex-Zeichen (`.*`, `|`, `\`, Klammern) dabei ohne
Treffer, nennt das Ergebnis das im Feld `note`. Ein absolutes Ziel, das das Arbeitsziel selbst oder einen Pfad darunter
schreibt, wird genauso behandelt; jedes andere absolute Ziel bleibt gültig. Das Arbeitsziel selbst
löscht `remove` nur mit `allow_root`. `exec` ohne `target` läuft auf dem SSH-Remote des
Arbeitsziels in dessen Ordner (ein relatives `cwd` liegt darunter) bzw. auf dessen Share-Peer im
Share-Ordner des Arbeitsziels: der Peer übersetzt den Share-Pfad innerhalb der Freigabe in seinen
Plattenpfad (seit 2026-11-28, `share_cwd`); ein absolutes `cwd` ist der Plattenpfad des Peers.
`shell` läuft ohne Arbeitsziel lokal, mit einem lokalen Arbeitsziel in dessen Ordner und sonst wie
`exec`. Bei Zielarten ohne Shell (FTP, WebDAV, SMB-Anmeldung, Google Drive, Tresor) melden beide das.

**Maskenlisten** (seit 2026-11-28, [`oberflaechen/masken.md`](oberflaechen/masken.md)): Jede aktive
Liste maskiert jede Ausgabe des MCP an den Agenten (Inhalte, Namen, Pfade, Treffer, Befehlsausgaben,
Fehlertexte) mit Platzhaltern `⟦Bezeichnung-N⟧` (Abwandlung `⟦Bezeichnung-N.V⟧`, ein `⟦` des Originals
als `⟦⟦`); Platzhalter in jeder Eingabe werden auf die echten Werte zurückgeführt, lokal wie entfernt.
Gefunden werden die Einträge auch in UTF-16, Windows-1252, den Windows-Codepages des Systems und in
JSON-Escapes; App-Daten, Host-Konfiguration und Installationsverzeichnis von se sind für die
se-Werkzeuge dann gesperrt.
Schützt eine aktive Liste einen Pfad, lehnen die Hooks des Plugins (`se hook`, auch in den verwalteten
Einstellungen von Claude Code und Codex) jedes eigene Datei-, Shell-, LSP- und fremde MCP-Werkzeug des
Agenten-Programms ab: der Agent arbeitet nur über die Smart-Explorer-Werkzeuge.

**Verbindungen wie ein Tab** (`tab_cache.rs`): Die Sitzung hält je gespeicherter SFTP-, FTP-,
FTPS- und WebDAV-Verbindung eine Anmeldung, je SSH-Remote eine SSH-Anmeldung für `exec`, je
Share-Freigabe eines Peers (`/<freigabe>` bzw. `/Verbindungen/<name>`) eine Verbindung und für das
Arbeitsziel bei SMB, Windows-Freigaben, UNC-Pfaden, Google Drive und Tresoren dessen Verbindung für
alle Pfade darunter. Gleichzeitige erste Aufrufe öffnen eine Verbindung genau einmal. Scheitert ein
Aufruf an der Verbindung (Fehlerart Verbindungsabbruch, Zeitüberschreitung, Host nicht erreichbar;
bei unklarer Fehlerart prüft ein `stat` des Pfads, an dem die Verbindung geöffnet wurde), wird sie
verworfen und der nächste Aufruf öffnet sie genau einmal neu. Absolute Ziele bei SMB,
Windows-Freigaben, UNC-Pfaden, Google Drive und Tresoren außerhalb des Arbeitsziels werden wie
bisher je Aufruf geöffnet.

## Agentensichten im Projektordner

Das Werkzeug `project` kann je MCP-Sitzung eine eigene Sicht auf den lokalen
Ordner eines registrierten Projekts öffnen. Jede Sitzung braucht einen eigenen
MCP-Serverprozess (bei der HTTP-Bridge getrennte Sessions). Es werden weder
Branches noch Worktrees angelegt. Es gibt zwei ausdrücklich getrennte Wege.

### Ghost-Sicht (Linux und Windows)

`{"action":"view_ghost","project":"Demo"}` öffnet eine neue Sicht, derselbe
Aufruf **mit** `view_id` setzt sie nach `view_close` oder einem Abbruch fort.
Die Kennung sichern. Vor der Bestätigung keine Dateioperationen senden.
Kein automatischer Ersatz durch Kopie oder Original. Bei einem Runtimewechsel
endet die Relaisverbindung nach einem Ghost-Aufruf absichtlich. In einer
neuen Verbindung zuerst die Bindung mit der ID wiederherstellen. Der
Verbindungspool eines fremden Hosts kennt diese Bindung nicht von selbst.

- Beide Systeme benötigen ein lokales Git-Projekt mit gültigem Commit.
- Windows: lokales NTFS oder ReFS, Git for Windows im Standardpfad unter
  `Program Files`, Dokany 2.3.1 (`se drive install-runtime`) und ein freier
  Laufwerksbuchstabe. Eine Öffnung erhält einen eigenen Ordner auf einem
  sitzungslokalen Laufwerk. Beispiel nach `view_close`:
  `se project view-run Demo SICHT-ID -- cmd.exe /D /C type src\main.rs`.
  Beim ersten Werkzeugstart legt ein SE-Helfer für diese Öffnung ein lokales
  AppContainer-Profil ohne Netzwerkfähigkeiten an. Er entfernt das Profil beim
  Schließen der Sicht oder nach Verbindungsverlust zum Sichtprozess. Bricht
  auch der Helfer ab, kann das Windows-Profil zurückbleiben. Davon getrennt
  bleiben privates Home und Temp unter `.cache` bis `view_discard` in der
  Sicht. Installierte Programme
  müssen dem AppContainer zugänglich sein. Kein Fallback auf die Host-Shell.
  Für Skripte und Kindprozesse relative Namen oder den aktuellen `work_path`
  verwenden. SE übersetzt beim Start wörtliche Projektpfade in Argumenten,
  Shell-Zeile und Umgebungswerten. Windows leitet später im Programm gebildete
  absolute Pfade nicht um. Bei lesbarem Originalordner verweigert SE den Start.
  Keine Übergabe über Geräte- oder Kurznamen, abweichende Schreibweisen,
  Umleitungen, Mehrfachlinks, Zusatzdatenströme oder abweichende Besitzer und
  Rechte. Reine Änderungen der Groß-/Kleinschreibung sind nicht unterstützt.
- Linux: Git im System, FUSE 3 samt Zugriffsrecht und für die Shell bubblewrap mit
  erlaubten Benutzer- und Mount-Namensräumen. Werkzeugstart nur als regulärer
  Benutzer (kein root, kein Setuid-bwrap) über `/usr/bin/bwrap`, ohne Netzwerk,
  mit privatem Home und Temp. Systemwerkzeuge unter `/usr` und `/opt` und
  unterstützte Rust-Toolchains sind nur lesbar. Keine vorhandenen Cargo-Caches,
  Host-Zugangsdaten oder Hintergrunddienste einplanen.
- Beide Systeme: keine Submodule, ausgelagerten Git-Verzeichnisse
  oder Teilklone. Vor der Aufnahme Schreibvorgänge am Original anhalten.
  Obergrenzen: 256 MiB je Datei, 16 384 unversionierte Eingabepfade
  (zusammen höchstens 64 MiB unversionierte Dateien), 250 000 Quellpfade
  und 500 000 Paketeinträge. Quell-Links werden ausgelassen. Ganze
  Quellverzeichnisbäume lassen sich nicht mit einem Schritt umbenennen.
- Unter [Ubuntu 24.04](https://documentation.ubuntu.com/release-notes/24.04/#unprivileged-user-namespace-restrictions)
  kann AppArmor die Einrichtung des privaten Netzwerks verhindern, etwa mit
  `bwrap: loopback: Failed RTM_NEWADDR`. Dann die Freigabe für `/usr/bin/bwrap`
  durch die Administration prüfen lassen. Die SE-Prüfung lädt bei Bedarf nur
  auf der kurzlebigen GitHub-VM das Ubuntu-Profil `bwrap-userns-restrict`
  aus `apparmor-profiles` und vergleicht den Netzwerk-Namensraum des Werkzeugs
  mit dem des Hosts (Stand 13.12.2026). SE selbst ändert keine Systemrichtlinien
  und weicht bei Fehlern nicht auf die normale Shell aus.
- Unveränderte Quellen stammen aus dem festgehaltenen Git-Stand. Erlaubte
  abweichende Arbeitsdateien (auch nicht ignorierte neue Dateien) belegen
  gemeinsamen Platz unter `ghost-bases`. Das Einlesen und Prüfen kostet I/O
  und RAM, erzeugt aber keinen privaten Lese- oder Projektbaum. Pro Sicht
  entstehen Steuerdaten und eine private Änderungsdatenbank. Keine
  automatischen Git-Referenzen: benötigte Objekte nicht wegräumen, bis alle
  betroffenen Sichten abgegeben sind. Fehlende Basis ist ein Fehler.
  Fällt der Git-Leseprozess aus, die Sicht mit `view_close` schließen und mit
  `view_ghost` und derselben `view_id` wieder öffnen. Das startet den Leser neu,
  ohne die Basis zu wechseln oder private Änderungen zu verwerfen.
- Vorinstallierte `node_modules` sind gemeinsame Leseeingaben. Ersetzt,
  ergänzt oder entfernt der Host Pakete während eine Sicht offen ist (etwa
  `npm install`), zeigt die Sicht beim nächsten Nachschlagen oder Auflisten
  den neuen Stand, auch für noch nie gelesene Dateien. Ein vorher geöffneter
  Dateihandle liest nie Bytes einer anderen Fassung: Hat der Host die Datei
  ersetzt oder überschrieben, endet er mit `ESTALE`; erneut öffnen.
  Workspace-Links sind für die Shell gedacht;
  die MCP-Dateiwerkzeuge folgen keinen Links. Private Ausgaben wie ignorierte
  Buildordner und TypeScript-Inkrementalstände zählen nicht als Quelländerungen.
  Cargo kann einen neuen privaten `target`-Ordner durch Umbenennen eines
  benachbarten temporären Ordners anlegen. Dieser darf nur die gültige
  Cache-Markierung `CACHEDIR.TAG` enthalten, keine Quelldateien. Ordner und
  Markierung müssen seit dem Öffnen direkt unter ihren Namen neu entstanden
  sein. Der Präfix `target` allein macht einen Ordner nicht privat.
  Neu erzeugte, beim Öffnen Git-ignorierte Namen bleiben privat. Eine bereits
  erfasste, versionierte Quelle bleibt dagegen eine Quelle. Regeln während
  der Arbeit nicht wechseln. Ändert die Sicht selbst eine `.gitignore`,
  prüft SE die betroffenen Namen auch mit den vorgeschlagenen Regeln.
  Bei Widerspruch bleibt die Übergabe gesperrt: die private Ausgabe entfernen
  oder die Regeländerung korrigieren, dann den Status erneut lesen.
- Dateien, Einzelbefehle und ihre Kinder benutzen die Sicht. **Nur im unter Linux
  durch Smart Explorer gestarteten Werkzeugprozess** bezeichnet der gewöhnliche
  absolute Projektpfad die private Sicht. Beispiel für eine getrennte Sicht
  ohne aktive MCP-Lease: `se project view-run Demo SICHT-ID -- node node_modules/typescript/bin/tsc --noEmit`.
  Der Prozess gibt weder Änderungen ab noch verwirft er sie. Ein bereits
  laufender Dienst, eine IDE am Original oder ein fremder MCP landet nicht
  automatisch in dieser Sicht. `work_path` ist der kurzlebige Mount dieser
  Öffnung und darf nicht als dauerhafte Adresse gespeichert werden.
- Windows bindet den Werkzeugbaum an einen Job mit Abbruch beim Schließen.
  Nach der Trennung gilt nur die ID, nicht der Laufwerksbuchstabe.
- Linux: `job_cancel` und das Ende von `se mcp` beenden den ganzen PID-Namensraum
  eines Shell-Befehls, auch Hintergrund-, `setsid`- und doppelt geforkte
  Kinder (`docs/refs/bubblewrap-pid1.md`). SIGTERM, SIGINT und SIGHUP beenden
  `se mcp` geordnet wie das Ende der Eingabe: laufende Jobs enden, die
  Ghost-Mounts werden ausgehängt, die Sicht bleibt mit ihrer ID fortsetzbar.
  Nach SIGKILL bleibt ein getrennter Mount stehen, bis `view_ghost` mit
  derselben ID ihn aushängt.
- Für Status und Übergabe gelten Schritte 3–5 unten, **außer** dass Ghost
  immer mit `view_ghost` und ID fortgesetzt wird. `view_discard` entfernt
  die private Datenbank und nach der letzten Sicht auch die gemeinsame
  Basis des Projekts, nicht die Sicherungen. Vorher alle Schreiber
  beenden. Ein geöffneter Schreibzugriff blockiert die Übergabe. Unsichere
  Ersetzungen werden abgelehnt; die Meldung nennt den Projektpfad und jede
  zutreffende Bedingung: Zusatzattribute samt Namen (Zugriffslisten sind
  `system.posix_acl_*`), Sonderbits setuid/setgid/sticky, Schreibschutz,
  fehlendes Schreibrecht des Kontos von se, kein regulärer Eintrag,
  Mehrfachlinks samt Linkanzahl oder ein fremder Besitzer. Nach einem
  Zielkonflikt kann eine zusätzliche Entscheidung zur Löschung des alten
  Namens erforderlich sein. Dieselben `resolutions` lassen
  sich hier mit `view_status` ohne Übergabe vorab prüfen, auch mit `path` oder
  `offset` für Folgeseiten. Bei einem Sichtwechsel während eines MCP-Aufrufs
  erst die aktuelle Bindung prüfen, statt den Vorgang blind zu wiederholen.

### Arbeitskopie (ohne Git-Anforderung)

1. Für einen geräteübergreifenden Auftrag einmal `start` koordinieren. Dann je
   Agent z. B. `{"action":"view_open","project":"Demo"}`. Antwort: `view_id`,
   `work_path` und ausgelassene Links/Sonderdateien. Ein späterer Start sieht
   schon abgegebene, aber keine privaten Änderungen anderer Agenten.
2. `root show` nennt den Arbeitsordner. Die MCP-Dateiwerkzeuge verwenden ihn
   auch für absolute Ziele unter dem ursprünglichen Projektpfad und für
   `project://Demo/…` auf diesem Gerät. Keine entfernten Ziele, kein Wechsel
   mit `root set`, kein `exec` und kein `se` in der Sicht. `shell` startet
   Einzelbefehle darin, auch mit Unterordner als `cwd`. Kinder erben den Ordner.
   Für externe Read-/Write-Werkzeuge `work_path` als Arbeitsordner einstellen.
   **Keine Sandbox**: keine fremden oder absoluten Originalpfade in Befehlen,
   keine abgekoppelten Schreiber. Ein externer Zugriff aufs Original bleibt
   ein Zugriff aufs Original. Das Betriebssystem trennt hier keine Benutzer.
3. Vor Übergabe Jobs beenden und externe Schreiber anhalten, auch am Original.
   `{"action":"view_status","project":"Demo"}` zeigt Differenzen, ggf. mit
   `offset` ab `next_offset` weiterblättern. Mit `path` relativ zum Projekt
   erscheinen die Textfassungen (Basis, Agent, Projekt, ggf. Kombination).
   `{"action":"view_merge","project":"Demo","view_id":"…"}` übernimmt alle
   Änderungen, wenn es keine ungeklärten Konflikte gibt. Nicht auf andere
   Agenten warten: ihr Stand bleibt bis zu ihrer eigenen Abgabe unverändert.
4. Überlappungen, widersprüchliche Neuanlagen, geänderte Binärdateien gegen
   weitere Änderungen und Löschung gegen Änderung: erst manuell entscheiden.
   Eigene Fassung ggf. bearbeiten, dann Status erneut lesen. Zu `view_merge`
   z. B. `"resolutions":[{"path":"src/a","token":"…","take":"agent"}]`
   hinzufügen (`project` behält stattdessen den aktuellen Projektstand). Ein
   veralteter Token gilt nicht. Keine Konfliktmarken im Original.
5. Bei `merged:true` ist die Sicht für weitere Änderungen gesperrt. `view_close`
   mit Projekt und ID trennt sie und stellt das frühere Arbeitsziel wieder her.
   Nach allen Übergaben den Auftrag einmal mit `submit` abschließen. Nach
   Verbindungsabbruch `view_list` und `view_resume` mit Projekt und ID nutzen.
   Nur eine Sitzung kann dieselbe Sicht halten. `view_discard` mit Projekt,
   ID und `confirm_discard:true` löscht die getrennte Arbeitskopie **auch mit
   nicht übernommenen Änderungen**. Sicherungen bleiben erhalten.

Die Kopie belegt Platz neben den App-Daten (`smart_explorer-views/<ID>`).
Projektregeln gelten, Git- und Projektmetadaten sowie geschützte Hosteinstellungen
bleiben draußen. Nur reguläre Dateien zählen, nicht leere Verzeichnisse. Eine
Umbenennung zählt als Anlegen und Löschen. Keine rekursive Löschung im Projekt.
Bis zu 250 000 Einträge, 128 Verzeichnisebenen; automatischer Textvergleich
für UTF-8 ohne NUL bis 2 MiB und 100 000 Zeilen je Fassung. Kein atomarer
Snapshot gegenüber unkoordinierten Schreibern. Die Projekt-Sperre koordiniert
Smart Explorer, nicht fremde Programme. Vor Ersetzen/Löschen gibt es geprüfte
Sicherungskopien und Pfadzuordnungen unter den App-Daten in
`agent-views/<ID>/backups`. Ein Fehler während der Übernahme kann einzelne
Dateien bereits veröffentlicht haben. `view_status` prüfen und dieselbe Übergabe
erneut versuchen; bei unklarem Stand Sicherung und Projekt manuell vergleichen.

## Lange Vorgänge, Ausgaben, Antwortgrößen

- `shell` und `exec` laufen im Hintergrund wie Shell-Aufrufe des Hosts (Plan
  `docs/plaene/2026-11-29-namen-sperre-mcp/plan.md`, D21): Ein Client mit der Erweiterung
  `io.modelcontextprotocol/tasks` (Claude Code ab 2.1.319) bekommt mit `background: true` sofort
  eine MCP-Task (`resultType: "task"`); Claude Code führt sie als Hintergrundaufgabe (`/tasks`)
  und meldet dem Modell das Ergebnis, sobald der Befehl endet. Ohne `background` wartet der Aufruf
  `wait_seconds` und antwortet mit einer Task, wenn der Befehl dann noch läuft. `tasks/get` liefert
  den Stand oder die Antwort, die der Aufruf am Ende gegeben hätte (maskiert), `tasks/cancel`
  bricht den Befehl ab (`native/crates/cli/src/cli/mcp/task_view.rs`). Ein Client ohne die
  Erweiterung (Codex) bekommt mit `background: true` sofort die `job_id`. Strg+B schiebt in Claude
  Code nur Bash und Agenten in den Hintergrund, keine MCP-Aufrufe (Doku `interactive-mode`, geprüft
  2026-11-30). Claude Code meldet die Erweiterung nur, solange Anthropics Schalter
  `tengu_glowing_lark` für das Konto an ist (Code von 2.1.332, `zC`, geprüft 2026-12-01; auf einem
  Gerät stand er am 2026-12-01 aus); nur dann verschiebt es auch einen MCP-Aufruf, der nach
  2 Minuten noch läuft.
- Ohne die Erweiterung meldet Claude Code das Ende über einen Hook (D22): Claude Code schickt bei
  jedem `tools/call` die Kennung des Aufrufs in `_meta["claudecode/toolUseId"]`. Lässt eine Antwort
  von `shell` oder `exec` ihren Job laufen, hält der Job bis zu seinem Ende eine Sperre auf
  `calls/<Kennung>.lock` im Sitzungsordner und schreibt dann `calls/<Kennung>.end` (Job-ID, Art,
  Status, Exit-Code; kein Befehlstext, keine Ausgabe). Der `PostToolUse`-Hook des Plugins
  (`se hook claude`, Matcher `^mcp__plugin_smart-explorer_se__(shell|exec)$`, `async` und
  `asyncRewake`, seit mindestens Claude Code 2.1.299) wartet ohne Abfrageschleife auf die Sperre
  und weckt das Modell mit Exit 2 und einem Hinweis auf `job_status`, wie das Ende eines
  Bash-Hintergrundlaufs. Eine Antwort, eine Task, `job_status` oder `job_cancel`, die das Ende
  schon zeigten, ziehen die Marke zurück; der Hook bleibt dann still
  (`native/crates/cli/src/cli/mcp/call_mark.rs`). Ein schlichtes `claude -p "…"` endet nach seiner
  ersten Antwort und beendet dabei `se mcp` samt Job; der Hook meldet dann, dass der Server vor dem
  Job endete und das Ergebnis verloren ist. Die Frist des Hooks (2 000 000 s) liegt unter
  der Grenze eines JavaScript-Zeitgebers (2^31-1 ms).
- Protokoll 2026-07-28 stellt `notifications/tools/list_changed` nur auf einem Strom von
  `subscriptions/listen` zu (D23). se bestätigt diesen Strom für Änderungen der Werkzeugliste;
  bisher scheiterte er, und Claude Code versuchte ihn laufend neu. Nach einem Update beendet das
  Relais des Starters den Strom mit der alten Runtime, Claude Code öffnet ihn auf der neuen und
  liest die Werkzeugliste neu.
- Ein anderer Job-Aufruf wartet höchstens `wait_seconds` (Standard 30 s = halbe dokumentierte
  Codex-Standardfrist von 60 s) und liefert sonst `status: running` mit `job_id`. `job_status`
  liefert Zustand, Fortschritt, Ergebnis und je Ausgabestrom die nächste Seite ab
  `stdout_offset`/`stderr_offset`/`hits_offset`; ohne `job_id` listet es alle Jobs der Sitzung.
- Während des Wartens gehen bei vorhandenem `progressToken` alle 10 s Fortschrittsmeldungen
  hinaus (Claude Code setzt damit seine 30-min-Leerlauffrist zurück).
- Ausgaben werden vollständig in Dateien der Sitzung geschrieben
  (`<App-Daten>/smart_explorer/mcp/sessions/<pid>-<zeit>-<nr>/`); es gibt wie bei `se exec` keine
  Standardgrenze für Laufzeit oder Ausgabe. Die Dateien enthalten nur Chiffrat: jeder angehängte
  Block ist ein AES-256-GCM-Datensatz unter einem Schlüssel, der nur im Speicher dieses Jobs liegt
  (`native/crates/cli/src/cli/mcp/spool.rs`). So bleibt auch die Ausgabe von `se cat vault://…` aus einem
  entsperrten Tresor nie im Klartext auf der Platte (Ort K49 der Klartextgrenze). Parallele Starts
  mehrerer `se mcp`-Instanzen synchronisieren das Anlegen, das Sperren von `session.lock` und das
  Aufräumen verwaister Ordner über die Geschwister-Sperrdatei `<App-Daten>/smart_explorer/mcp/sessions.lock`
  neben `sessions/`, damit `sessions/` nach dem Ende aller Sitzungen vollständig leer bleibt
  (`native/crates/cli/src/cli/mcp/session.rs`). Beim Sitzungsende werden laufende Jobs abgebrochen
  und der Ordner gelöscht; Ordner abgestürzter Sitzungen (Sperrdatei frei) entfernt der nächste
  Start.
- Jede Antwort enthält standardmäßig höchstens 20 000 Byte Nutzinhalt (`max_bytes` hebt das an),
  unter Claude Code (`clientInfo.name` `claude-code`) 45 000 Byte als Vorgabe und Obergrenze:
  Codex kürzt jede Tool-Ausgabe bei 10 000 Token, Claude Code lagert ein Textergebnis über
  50 000 Zeichen oder 25 000 Token in eine Datei aus. Das vollständige Ergebnis steht in
  `structuredContent` (Codex zeigt dem Modell nur diesen Teil) und als JSON-Text; `read` zeigt im
  Text eine JSON-Zeile mit den übrigen Feldern und danach den Dateitext, wie er ist (D17).
- Ein vom Client abgebrochener Aufruf bricht den von ihm gestarteten Job mit ab (der Client kennt
  dessen `job_id` noch nicht); ein abgebrochenes `job_status` lässt den Job laufen.

## Remote-Ausführung

- **Shell je Ziel (seit 2026-11-25):** `command` ist eine Befehlszeile für die Shell des Ziels.
  - Windows-Share-Peer: PowerShell, und zwar PowerShell 7 (`pwsh.exe`), wenn es im `PATH` des
    Auftrags (auch als App-Ausführungsalias einer Store-Installation) oder in
    `%ProgramFiles%\PowerShell\7` liegt, sonst Windows PowerShell 5.1
    (`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`). Der Host
    (`native/crates/engine/src/share/os/windows/exec_shell_select.rs`) startet sie mit
    `-NoLogo -NoProfile -NonInteractive -InputFormat None -Command <Skript>`. Das Skript
    (`native/crates/engine/src/share/core/exec_shell.rs`) stellt UTF-8-Ausgabe ein, prüft den
    Befehl zuerst mit dem PowerShell-Parser und meldet einen Syntaxfehler als
    `se: PowerShell cannot parse line <Zeile>, column <Spalte>: <Meldung von PowerShell>` (an `&&`
    oder `||` mit dem Hinweis auf `;` und `if ($?) { ... }`), führt ihn sonst aus und endet mit
    demselben Exitcode wie eine Sitzung: 1 nach einem Syntax- oder abbrechenden Fehler, sonst ein
    von 0 verschiedenes `$LASTEXITCODE`, sonst 1 nach einem Fehlerdatensatz eines Cmdlets, sonst
    `$LASTEXITCODE` oder 0. `-InputFormat None` lässt die Standardeingabe den Programmen, die der
    Befehl startet (`$input` bleibt leer), und eine nie geschlossene Eingabe hält PowerShell nicht
    vor dem Befehl an. Windows PowerShell 5.1 kennt `&&` und `||` nicht: Befehle mit `;` trennen
    und den nächsten nur bei Erfolg ausführen mit `a; if ($?) { b }`. Ein Befehl, dessen Skript
    die Befehlszeilengrenze von Windows (32 767 Zeichen) überschreitet, wird mit dem Rat abgelehnt,
    ihn in eine Skriptdatei zu schreiben.
  - Linux-Share-Peer: die Login-Shell (`<Shell> -lc`, mit dem absoluten `SHELL` der
    Auftragsumgebung, sonst `/bin/sh`); Android-Share-Peer: `/system/bin/sh -c`.
  - SSH-Remote: die Login-Shell des Remote-Benutzers wie bisher (POSIX auf Linux-Servern, cmd oder
    PowerShell auf Windows-OpenSSH-Servern).
  - `shell` wählt für einen Befehl eine andere Shell: `powershell` oder `cmd` auf Windows-Peers,
    `sh` (die Login-Shell) auf Linux- und Android-Peers und SSH-Remotes. Jede andere Kombination
    lehnt das Ziel mit einer Meldung ab, die die erlaubten Werte nennt. Eine Sitzung nimmt nur die
    Shell an, in der sie läuft; `cmd` geht nur ohne `session`. `argv` startet ein Programm mit
    wörtlichen Argumenten ohne Shell; `shell` gilt dafür nicht.
  - Jedes Ergebnis nennt die Shell in `shell`: `pwsh 7`, `powershell 5.1`, `cmd`, den Dateinamen
    der Login-Shell eines Linux- oder Android-Peers (bei `/bin/bash` also `bash`), `login shell`
    für einen Linux-Peer vor `exec_shell_v1`, `ssh login shell` für SSH-Remotes und `none` für
    `argv`; `null`, wenn kein Befehl lief. `connections` nennt je Share-Peer `os` (`windows`,
    `linux`, `android`), sobald ein Exec-Start ihn erreichte (der Provider seiner Antwort,
    gemerkt je Gerät in `<App-Daten>/smart_explorer/exec-peer-os.json`), vorher `null`.
  - Draht: `ExecStart.shell` (`standard`, `powershell`, `cmd`, `sh`) und `ExecTerminal.shell`
    sind optional; ein Host mit der Fähigkeit `exec_shell_v1` in seinem Hello versteht sie. Einem
    älteren Peer sendet der Client den Start ohne `shell`, denn der ältere Peer verwirft das
    unbekannte Feld und lehnt dann die Prüfsumme des Starts ab. Der ältere Peer führt `command`
    wie bisher in `cmd.exe` (Windows) bzw. der Login-Shell aus, und das Ergebnis nennt diese Shell
    nach dem Provider seiner Antwort (`cmd`, `login shell`, `sh`). Ein Start ohne `shell` (ältere
    Clients, die Android-App, die Startzeile der Shell-Sitzungen) läuft auch auf einem neuen
    Windows-Host in `cmd.exe`.
  - CLI: `se exec ZIEL --shell BEFEHL` trifft dieselbe Wahl, `--shell-kind powershell|cmd|sh`
    überschreibt sie, `--verbose` nennt die Shell auf stderr (`se: ran in <Shell>`, mit `--json`
    das Ereignis `{"event":"shell","shell":"<Shell>"}`).
- **SFTP-Remotes:** eigener SSH-Exec-Kanal auf der gespeicherten Anmeldung, Ausführung durch die
  Login-Shell des Remote-Benutzers wie `ssh host 'befehl'`. `argv`, `cwd` und `env` werden
  POSIX-gequotet (`cd -- '…' || exit $?; export N='…'; …`); Windows-OpenSSH-Ziele verwenden die
  Form `command` in ihrer eigenen Shell-Syntax. Abbruch und Zeitlimit senden die Kanalanfrage
  `signal` TERM, nach 10 s KILL, dann wird der Kanal geschlossen; OpenSSH ≥ 7.9 stellt sie mit
  `killpg` an die Prozessgruppe des Befehls zu (nicht bei Forced Command/Subsystem). Dieselbe
  Funktion bietet die CLI: `se exec @label[:/dir] -- …`. Ein noch unbekannter Hostschlüssel wird
  seit 2026-10-16 nie still gespeichert: der Aufruf scheitert mit Schlüsseltyp und
  SHA-256-Fingerabdruck. Bestätigen soll ihn der Mensch nach Vergleich mit dem Server, im
  Terminal per Rückfrage von `se` oder mit
  `se connections trust-host-key HOST:PORT --fingerprint SHA256:…`; ein Agent, der den
  Fingerabdruck aus derselben Fehlermeldung übernimmt, prüft nichts.
- **Share-Peers:** derselbe Weg wie `se exec PEER` über den Hintergrunddienst; das Zielgerät muss
  diesem Gerät Exec erlaubt haben (`se share grants exec enable` dort). Ein Grant kann ein Konto
  (`--run-as`, Linux-Host mit root-Worker) und eine Programmliste (`--allow-program`, dann weder
  Shell noch Sitzung) festlegen. Bei einer Programmliste muss `argv[0]` ein gelistetes Programm
  sein (gefunden über einen absoluten Pfad oder den festen Suchpfad des Hosts, nie über ein
  mitgesendetes `PATH`), und `env` darf nur `LANG`, `LC_*` und `TERM` enthalten; jede andere
  Variable lehnt den Start mit ihrem Namen ab. Die Liste ist keine Sandbox: ein gelisteter
  Interpreter oder Befehlsläufer entspricht einer vollen Shell. Das Zielgerät protokolliert jeden
  Start dauerhaft (`se share exec log`). Prozessbaum-Eingrenzung, Entzug und Verlauf:
  [`REMOTE_EXECUTION_PLAN.md`](REMOTE_EXECUTION_PLAN.md).
- **FTP, WebDAV, SMB, Drive:** keine Befehlsausführung möglich; `exec` meldet das.

## Dauerhafte Shell-Sitzungen und Anhängen

Ab 0.5.178 läuft Remote-Ausführung auf Wunsch wie eine SSH-Sitzung: Jeder Befehl kehrt mit
Ergebnis zurück, Arbeitsverzeichnis, Umgebung, Variablen und Funktionen bleiben erhalten.
Es gibt zwei Arten von Sitzungen (Feld `kind`): **Befehlssitzungen** (`commands`: die Sitzungen
der Agenten, `se shell -T`, `se shell` ohne Terminal und der Rückfall bei einer Gegenstelle ohne
PTY) und **Terminalsitzungen** (`terminal`:
`se shell` in einem Terminal, mit PTY auf der Gegenstelle). Agenten arbeiten nur in
Befehlssitzungen.

- **Agent:** `exec` mit `session: "<name>"` (Buchstaben, Ziffern, `-`, `_`, `.`). Der erste Aufruf
  öffnet die Sitzung auf `target` (ein Pfad in `@label:/ordner` ist das Startverzeichnis), spätere
  Aufrufe brauchen kein `target`; ein angegebenes `target` muss zum Ziel der Sitzung passen.
  `cwd`/`env` ändern den Sitzungszustand vor dem Befehl, `stdin` wird als Eingabe übergeben
  (POSIX als Heredoc mit ergänztem Zeilenende, PowerShell als `$input`); `keep_stdin_open` gibt es
  hier nicht. Das Ergebnis enthält `exit_code`, `cwd`, `session` und `session_ended`. Die Sitzung
  ist immer eine Befehlssitzung ohne PTY.
- **Terminal (Terminalsitzung):**
  `se shell [ZIEL] [--cwd DIR] [--env N=W]… [--name NAME] [--attachable] [-e ZEICHEN|none]`.
  Sind Standardeingabe und Standardausgabe Terminals und fehlt `-T`, verhält sich `se shell` wie
  `ssh HOST`: Die Gegenstelle gibt der Login-Shell ein PTY, das lokale Terminal läuft im
  Rohmodus, und Tasten und Ausgabe gehen unverändert durch (einzige Ausnahme: die Anforderung des
  win32-input-mode, siehe „Sicherheit“). Damit funktionieren Formatierung,
  Vollbildprogramme (nvim, claude, codex), die Tab-Vervollständigung der Shell der Gegenstelle,
  Passwortabfragen, Strg+C an das Vordergrundprogramm und die Fenstergröße. Die Sitzung endet, wenn
  die Shell der Gegenstelle endet. Exitcode: der Exitstatus dieser Shell (`exit N` ergibt N, Signal
  n ergibt 128+n); 130 nach `~.` des Besitzers, 0 nach `~.` eines angehängten Terminals; 125 bei
  Fehler, Verbindungsverlust, Entzug der Exec-Freigabe und Update-Stopp; 128+n nach lokalem
  SIGTERM, SIGHUP, SIGQUIT oder SIGINT (Windows: 130 nach Strg+Untbr, Schließen des Fensters,
  Abmelden und Herunterfahren). Escape-Folgen wie `ssh(1)` nur am Zeilenanfang: `~.` verlässt die
  Sitzung, `~~` sendet ein `~`, `~?` listet sie; `-e ZEICHEN` setzt ein anderes ASCII-Zeichen (nicht
  `.`, `?`, Wagenrücklauf, Zeilenvorschub), `-e none` schaltet sie ab. Andere `ssh`-Folgen (`~^Z`, `~#`,
  `~&`, `~B`, `~C`, `~R`, `~V`, `~v`, `~I`) gibt es nicht.
- **Zeilenmodus (Befehlssitzung):** Mit `-T`/`--no-tty`, ohne Terminal an Standardeingabe oder
  Standardausgabe (Pipe) und bei einer Gegenstelle ohne PTY läuft `se shell` als Befehlssitzung. Im
  Terminal zeigt der Prompt `ziel:cwd$` auf stderr, eine Zeile mit abschließendem `\` (PowerShell:
  `` ` ``) wird fortgesetzt, Eingaben während eines eigenen Befehls gehen an diesen Befehl
  (POSIX). Mit Pipe ist jede Zeile ein Befehl ohne eigene Eingabe. Exitcode: der des letzten
  Befehls oder von `exit N`; 130 nach Strg+C, 125 bei Fehler der Sitzung. Rückfall: Lehnt ein
  SSH-Server das PTY ab (`PermitTTY no`), meldet ein Share-Host die Fähigkeit `exec_terminal_v1`
  nicht, oder kann das lokale Terminal nicht in den Rohmodus (mintty/Git Bash unter Windows hat
  eine Pipe als Standardeingabe), schreibt `se` den Grund in einer Zeile auf stderr und öffnet
  diesen Modus.
- **Ablauf der Terminalsitzung:** `se` prüft Name, lokale Fenstergröße und `TERM` (das lokale
  `TERM`, wenn es 1 bis 64 Zeichen aus `A-Za-z0-9._+-` hat, sonst `xterm-256color`), baut die
  Verbindung auf und setzt erst danach das lokale Terminal in den Rohmodus. SSH-Ziel: ein Kanal mit
  `pty-req` (feste Terminalmodi VINTR=3, VQUIT=28, VERASE=127, VKILL=21, VEOF=4, VSUSP=26,
  IUTF8=1) und `shell`; Größenänderungen gehen als `window-change`. Share-Ziel: derselbe
  Exec-Weg wie bei `exec` (Grant, ALPN `smart-explorer/share-exec/2`, Registry, Containment) mit
  dem Befehl `Login` und einer Terminalanforderung (`TERM`, Größe); Größenänderungen gehen als Rahmen
  RESIZE. Der Host legt das PTY an (Linux und Android: POSIX-PTY mit `setsid`/`TIOCSCTTY`; Windows:
  ConPTY) und startet die Login-Shell darin: Linux das absolute `SHELL` der Job-Umgebung
  (Dienstumgebung plus `--env`), sonst `/bin/sh`, mit `argv[0]` `-<Name>` (Login-Konvention wie
  `sshd`); Android `/system/bin/sh`, ebenfalls mit `argv[0]` `-sh`; Windows
  `powershell.exe -NoLogo` ohne `TERM`. Startverzeichnis und Umgebung (`--cwd`, `--env`, Ordner im
  Ziel) setzt `se` beim Start. Die Ausgabe ist der unveränderte Byte-Strom des PTY; Marken, Nonce
  und der Befehlsstrom der Befehlssitzung gibt es hier nicht.
- **Ablauf der Befehlssitzung:** Auf einem SSH-Ziel erkennt eine Probe in der Login-Shell
  (`echo %OS%;$PSVersionTable`) cmd.exe bzw. PowerShell (dann
  `powershell.exe -NoLogo -NoProfile -NonInteractive -Command -`) oder eine POSIX-Shell (dann
  `bash -l`, sonst `sh -l`). Auf einem Share-Peer startet ein einziger Start ohne `shell` (also in
  `cmd.exe` bzw. der Login-Shell) die Sitzungsshell: unter Windows PowerShell 7 (`pwsh.exe` im
  `PATH` oder in `%ProgramFiles%\PowerShell\7`), sonst `powershell.exe`, jeweils mit
  `-NoLogo -NoProfile -NonInteractive -Command -`; sonst `bash -l` bzw. `sh -l`. Der erste Befehl
  der Sitzung nennt ihre Shell (`shell` in `sessions` und in jedem Ergebnis: `pwsh 7`,
  `powershell 5.1`, `bash`, `sh`). PowerShell-Befehle laufen durch dieselbe Anweisung wie
  Einzelbefehle auf Windows-Peers: ein Syntaxfehler kommt als Meldung von PowerShell mit Zeile und
  Spalte statt als Ausnahme von `[ScriptBlock]::Create`, der Exitcode folgt derselben Regel. Jeder
  Befehl endet mit Marken, die Exitcode und Arbeitsverzeichnis tragen und eine zufällige Nonce je
  Sitzung enthalten.
- **Anhängen, Shell an Sitzung:** `se shell --list [--json]` zeigt die anhängbaren Sitzungen des
  Benutzers (Name, ID, Dialekt oder `-`, Ziel, Besitzer, Art `terminal` oder `commands`; in
  `--json` hat jeder Eintrag `kind` immer und `dialect` nur, wenn er bekannt ist),
  `se shell --attach NAME|ID` tritt bei. Befehlssitzungen von Agenten sind anhängbar, solange der
  Agent nicht `attachable: false` setzt; Befehle und Ausgaben der anderen erscheinen mit
  `[se mcp (pid …)] $ …`, `--attach` arbeitet dort im Zeilenmodus, Strg+D löst sich, die Sitzung
  läuft weiter. Eine Terminalsitzung (`se shell ZIEL --attachable` im Terminal) tritt ein zweites
  Terminal bei, wenn Standardeingabe und Standardausgabe Terminals sind und `-T` fehlt (sonst
  Meldung und Exitcode 125): Alle Teilnehmer sehen dieselbe Ausgabe und tippen in dasselbe PTY, die
  Größe des PTY folgt dem zuletzt aktiven Teilnehmer (Eingabe, Größenänderung oder Beitritt), und
  eine Hinweiszeile „attached/detached“ geht an alle. `~.` löst einen Angehängten, `~.` des
  Besitzers beendet die Sitzung für alle.
- **Anhängen, Sitzung an Shell:** Eine mit `se shell ZIEL -T --attachable` geöffnete Shell (oder
  `se shell … --attachable` ohne Terminal) ist eine Befehlssitzung; der Agent übernimmt sie mit
  `sessions` `{"action": "attach", "session": "<name>"}` und arbeitet dann mit `exec` und
  `session: "<name>"` darin; `sessions` `activity` liefert, was die anderen dort seitdem
  ausgeführt und ausgegeben haben (höchstens 64 KiB je Sitzung). `close` beendet eine eigene
  Sitzung oder löst eine übernommene. Eine Terminalsitzung kann der Agent nicht übernehmen:
  `sessions` listet sie mit `kind` `terminal`, `attach` meldet einen Fehler mit dem Hinweis auf
  `se shell ZIEL -T --attachable`.
- **Gemeinsamer Zustand (Befehlssitzung):** Befehle aller Teilnehmer laufen nacheinander in
  derselben Shell. Ein Abbruch (`job_cancel`, `timeout_seconds`, Strg+C) beendet die ganze Sitzung
  für alle, weil der Exec-Strom keinen Signalweg zu einem einzelnen Befehl hat; ebenso `exit`. Das
  Ende des MCP-Servers beendet seine Sitzungen; angehängte Terminals erfahren das. In einer
  Terminalsitzung geht Strg+C als Byte 3 an das Vordergrundprogramm der Gegenstelle und beendet die
  Sitzung nicht.

## Sicherheit

- Der Server läuft mit den Rechten des angemeldeten Benutzers und sieht alle gespeicherten
  Verbindungen. Ob ein Tool ohne Rückfrage läuft, entscheidet der Agent-Host anhand seiner
  Einstellungen und der Tool-Markierungen; die Codex-Sandbox gilt für MCP-Server nicht.
- Kein Tool nimmt Passwörter entgegen. Gespeicherte Zugangsdaten werden automatisch verwendet;
  neue Passwort-Anmeldungen legt der Benutzer im Terminal an
  (`se connections add … --password-stdin`), Schlüssel-Anmeldungen kann der Agent über das
  `se`-Tool anlegen.
- Der Skill weist den Agenten an, Share-Vertrauen (Anfragen annehmen, Exec-Grants, Auffindbarkeit,
  neue Peers/Räume) nur auf ausdrücklichen Wunsch des Benutzers zu ändern.
- Der JSON-RPC-Strom läuft über ein Duplikat der ursprünglichen Standardausgabe; die
  Standardausgabe des Prozesses zeigt auf stderr, damit keine Ausgabe den Protokollstrom stört.
- Sitzungen erweitern keine Rechte: Sie laufen über dieselbe SSH-Anmeldung bzw. denselben
  freigegebenen Share-Exec wie `exec`; entzieht die Gegenstelle die Exec-Freigabe, endet die
  Sitzung für alle.
- Anhängen: Der besitzende Prozess (`se mcp` oder `se shell`) bedient seine Sitzungen über einen
  Dienst nur auf `127.0.0.1`. Jeder Client weist im ersten Rahmen binnen 5 s ein Token aus 32
  Zufallsbytes nach (Vergleich in konstanter Zeit); das Anhängetoken steht nur im
  besitzergeschützten Eintrag `<App-Daten>/smart_explorer/shell-sessions/<id>.json` (Unix 0700/0600,
  Windows private DACL), das Besitzertoken nie auf der Platte. Listen zeigen weder Port noch Token.
  Eine `se shell` ist nur mit `--attachable` gelistet; ohne Zustimmung des Menschen kann kein Agent
  sie übernehmen. Der Skill weist den Agenten an, nur auf Wunsch des Nutzers beizutreten.
- Angehängte Clients dürfen Befehle einreihen, Eingabe nur an ihren eigenen laufenden Befehl
  senden, abbrechen und sich lösen; schließen kann nur der Besitzer. Bezeichner und gezeigte
  Befehlstexte anderer Teilnehmer werden ohne Steuerzeichen angezeigt.
- Terminalsitzungen (`se shell` im Terminal) bringen kein neues Recht: Sie nutzen dieselbe
  SSH-Anmeldung bzw. denselben Exec-Grant wie `exec`; entzieht die Gegenstelle die Freigabe, endet
  die Sitzung für alle (Exitcode 125, Terminal wiederhergestellt). Ein Share-Host startet ein
  Terminal nur mit der Fähigkeit `exec_terminal_v1`; der Client sendet keinen Terminal-Start an einen
  Host ohne sie, und ein Host ohne PTY lehnt ihn mit `terminal_unsupported` ab. Gleiche ALPN,
  Protokollversion und Rahmen ohne Terminal: ältere Clients und Hosts arbeiten wie bisher.
- Agenten tippen nie in Terminalsitzungen: `sessions` `attach` lehnt sie ab, denn Eingaben eines
  Agenten träfen jedes gerade laufende Programm (nvim, `sudo`, einen Interpreter) und den halb
  getippten Text des Menschen. Das Anhängen eines Terminals ist nur mit `--attachable` möglich (ohne
  das Flag gibt es kein Anhängetoken) und verlangt ein Terminal an Standardeingabe und
  Standardausgabe; Kindprozesse des MCP-Tools `se` haben Pipes und können keiner Terminalsitzung
  beitreten. Das Anhängeprotokoll Version 1 (ältere `se`) wird von Terminalsitzungen nach der
  Tokenprüfung abgelehnt; ältere Besitzer bleiben für Befehlssitzungen erreichbar.
- Die Eingabe eines Teilnehmers erreicht nur das PTY, nie die anderen Teilnehmer; diese sehen
  allein, was die Gegenstelle zurückschreibt (bei Passwortabfragen kein Echo). Die Ausgabe der
  Gegenstelle gelangt wie bei `ssh` unverändert an das lokale Terminal, mit einer Ausnahme: `se`
  entfernt den Parameter 9001 (win32-input-mode) aus jeder Folge `ESC[?…h` bzw. `ESC[?…l` und
  verwirft die Folge, wenn kein anderer Parameter bleibt. Diese Anforderung schreibt das ConPTY
  eines Windows-Hosts beim Start; befolgte sie eine Windows-Konsole, meldete sie jede Taste als
  Steuerfolge, und `~.`, `~?` und `~~` wirkten nicht. Von einer über zwei Ausgabestücke geteilten
  Folge hält `se` höchstens 64 Byte zurück; eine längere Folge geht unverändert durch. Die übrigen
  Steuersequenzen der Gegenstelle (Fenstertitel, Zwischenablage über OSC 52, Terminalabfragen)
  gelten mit demselben Vertrauensmodell wie bei `ssh`. Eigene Texte von `se` (Hinweise, Namen
  anderer Teilnehmer, Fehler) enthalten keine Steuerzeichen. Terminalinhalt steht in keiner
  Protokolldatei; die Exec-Historie des Hosts zeigt `<shell>`.
- Terminalzustand: Der Rohmodus wird erst nach erfolgreichem Verbindungsaufbau gesetzt und bei
  normalem Ende, Fehler, Panik, SIGTERM, SIGHUP, SIGQUIT, SIGINT (Unix), Strg+Untbr, Schließen des
  Fensters, Abmelden, Herunterfahren (Windows) und Update-Stopp wiederhergestellt. Wie `ssh` setzt
  `se` Modi, die ein Programm der Gegenstelle gesetzt hat (Alternativbildschirm, Mausmeldung,
  geklammertes Einfügen), nicht zurück.
- Grenzen gegen Missbrauch: Fenstergrößen 1 bis 32767 Spalten und Zeilen, `TERM` 1 bis 64 Zeichen
  aus `A-Za-z0-9._+-` (Client und Host prüfen); RESIZE-Rahmen höchstens 256 Byte, Datenrahmen
  höchstens 64 KiB; höchstens 8 angehängte Terminals; ein Angehängter, dessen Warteschlange 30 s
  voll bleibt, wird getrennt.

## Updates

Nach dem ersten Selbstupdate einer bisherigen Nur-Terminal-Installation kann
das Managed-Manifest noch fehlen: Der alte Updater ersetzte ausschließlich `se`.
`se plugin install claude`, `se plugin install codex` und
`se plugin config generic` verwenden dann den vorhandenen absoluten CLI-Pfad.
Diese lokale Auflösung benötigt keinen zusätzlichen Download. Der am
Prozessstart erfasste Imagehash verhindert dabei, dass eine inzwischen ersetzte
alte CLI ihre Vorlagen für neue Programmbytes zurückschreibt. Ein späteres
reguläres Managed-Update stellt die Launcher-/Runtimegeneration bereit und kann
die eigenen Profile über denselben Eigentumsnachweis auf den Starter migrieren.
Der alte Updateabschluss und dessen Rollback erhalten keine neue Voraussetzung.
Legacy-Plugininstallation und Profilauffrischung öffnen die vorhandene CLI
lesend und benötigen keine Schreibrechte im Installationsverzeichnis.
Während der Vorlagenerzeugung verhindert ihre Imagelease unter Linux einen
parallelen aktuellen Terminal-Swap; Windows hält das Image ohne Schreib-/
Löschfreigabe offen. Eine vorhandene historische Update-Lockdatei wird nur
gelesen. Die reine Konfigurationsausgabe erzeugt keine Sperrdatei.

Unveränderte mit v0.5.184 erzeugte Claude-/Codex-Profile lassen sich mit
`se plugin uninstall claude` beziehungsweise `se plugin uninstall codex`
unmittelbar entfernen. Eine vorherige Migration ist dafür nicht erforderlich.
Die Migration erkennt die drei früher auf Linux vom Produkt gesetzten
XDG-/DBus-Schlüssel als eigene Werte; zusätzliche Benutzerschlüssel und
Toolfilter bleiben geschützt. Bei neuen Eigentumsnachweisen werden auch die
aufgezeichneten Envwerte vor der Entfernung verglichen. Auf Windows gelten
manuell hinzugefügte Unix-Envwerte weiterhin als Benutzereinstellungen.

Windows-Installer, Linux-Installer und Desktop-Updater verwenden denselben
hashgebundenen Helfereinstieg. Unter dem Installationsstamm liegen
`mcp/launchers/<SHA-256>/`, `mcp/runtimes/<SHA-256>/` und der bestätigte Zeiger
`mcp/current.v1.json`. Der Starter prüft Manifest, Pfad, Dateischutz und Hash
vor dem Start; eine laufende Generationsdatei wird nicht überschrieben.

Eine aktive Operation oder dauerhafte Shell verschiebt den Updatebeginn.
Eine kompatible ruhende Sitzung kann ihre Generation behalten, wenn deren
konkreter Runtimehash, IPC-Vertrag und Speichervertrag ausdrücklich zulässig
sind. Während des Austauschs bleiben daemonabhängige Aufrufe gesperrt und
handeln danach die bestätigte Daemongeneration neu aus. Eine unterbrochene
Mutation wird nicht automatisch wiederholt. Unversionierte oder inkompatible
Prozesse benutzen den bisherigen geordneten Stopweg. Ein verwaister
vorbereiteter Austausch bleibt als `update_recovery_required` gesperrt, bis
der reguläre Updateweg ihn bestätigt zurücknimmt oder abschließt. Die Richtung
bestimmen die installierten Programmdateien: alle auf dem vorherigen Stand →
Rücknahme, alle auf dem Zielstand → Abschluss nach Startbeweis, gemischt →
Ablehnung mit jeder Datei (`update_recovery_refused`, siehe
[RELEASING.md](RELEASING.md), „Unfinished update transaction“).

`se plugin status --json`, das MCP-Tool `status` und die Desktopseite zeigen
die installierte Generation, `next_runtime_sha256`, die aktiven Server des
aktuellen Benutzerprofils und Profilkonflikte. `active_runtime_sha256` ist
außerhalb eines tatsächlichen Runtimeprozesses `null`.
`reconnect_required` bezeichnet eine nicht mehr zugelassene Generation;
`new_process_for_new_capabilities` zeigt neue Fähigkeiten bei weiterhin
kompatibler alter Sitzung. `busy` allein verlangt kein Neuverbinden.
Ein fehlgeschlagenes oder unterbrochenes Update steht daneben als
`update_failure` (MCP `status`: `mcp.update_failure`, auch im gesperrten
Zustand; `se plugin status --json`: Bericht `runtime`) mit `error`, `reason`,
`next_action` und `pending`, denselben Texten wie `se update --check`; die
Desktopseite zeigt „Letztes Update: <Grund>“ und „Als Nächstes: <Schritt>“.
Ohne Fehler ist der Wert `null`.

Seit 0.5.197 überdauert die Verbindung eines Agenten ein Update (Ursache U2 der
Pluginprüfung vom 2026-11-14). Grund: Claude Code startet einen
stdio-Server, dessen Prozess in einer interaktiven Sitzung endet, nicht selbst
neu, sondern markiert ihn als fehlgeschlagen; erst „Reconnect“ in `/mcp` startet
ihn wieder (nur `claude -p` und das Agent SDK starten ihn beim nächsten
Werkzeugaufruf neu). Für Codex dokumentiert die Herstellerseite keinen Neustart.
Quelle: <https://code.claude.com/docs/en/mcp>, Abschnitte „Stdio servers that
exit or fail to start“ und „Dynamic tool updates“, sowie
<https://learn.chatgpt.com/docs/extend/mcp>, beide abgerufen 2026-11-14.

Ablauf: Der vom Host gestartete Starter (`se-mcp-launcher mcp`) ist ein Relais
(`native/crates/engine/src/mcp_launcher/os/shared/relay.rs`, Buchführung in
`core/relay.rs`). Er startet den bestätigten Starter der Installation mit
`SE_MCP_RELAY_CHILD=1` als Kind; dieses Kind lässt wie bisher genau eine
Runtime zu (`launch`). Kind und Runtime lesen die Marke je einmal und entfernen
sie aus ihrer Umgebung (`relay::relayed`, für die Runtime in
`admit_cli_process`); das Kind gibt sie seiner Runtime ausdrücklich mit. Kein
Prozess, den eine Runtime startet (Hintergrunddienst, Auftrag, ein darin
gestartetes Agentenprogramm), erbt sie; sonst hielte sich dessen eingetragener
Starter für das Kind eines Relais und endete wieder mit seiner Runtime. Das
Relais reicht die zeilengetrennten JSON-RPC-Nachrichten
unverändert durch und merkt sich offene Anfragen, Anfragen der Runtime an den
Host und den `initialize`-Handshake. Zusätzlich merkt es sich ab Eingang der
ersten wörtlichen Aktion `project` → `view_ghost` dauerhaft, dass es diese
Verbindung nicht wiederherstellen darf, auch bei einer wartenden Anfrage,
einem Fehler oder nach `view_close`. Bei einem Runtime-Ende weist es offene
und wartende Anfragen ab und trennt die Verbindung. Das Kind gibt die
Fähigkeitsmarke `SE_MCP_RELAY_GHOST_GUARD=1` nur von einem solchen Relais
weiter; fehlt sie beim Relaisbetrieb, verweigert die Runtime die Ghost-Aktion.

Für alle anderen Verbindungen gilt: Das Ende der Runtime ist das Ende ihrer
Ausgabe oder, wenn ein von ihr gestarteter Prozess diese Leitung noch hält, das
Ende ihres Prozesses (die schon geschriebenen Zeilen werden dann noch 2 Sekunden
gelesen). Endet die Runtime, während der Host verbunden bleibt (Update-Stopp
oder Prozessende):
- erhält jede an sie gegangene, unbeantwortete Anfrage eine Fehlerantwort (Code
  -32001); sie wird nicht erneut gesendet, denn ihre Wirkung ist unbekannt;
- wartet das Relais, solange die Installation `update_in_progress`,
  `update_recovery_required` oder eine belegte Steuersperre meldet (höchstens
  15 Minuten); in dieser Zeit beantwortet es `ping` selbst, andere Anfragen
  warten und gehen an die nächste Runtime; zieht der Host eine wartende Anfrage
  zurück (`notifications/cancelled` mit ihrer Kennung), erreicht weder sie noch
  die Rücknahme eine Runtime;
- startet es den dann bestätigten Starter, gibt dessen Runtime das
  aufgezeichnete `initialize` unter eigener ID (die Antwort darauf verbraucht
  das Relais) und `notifications/initialized` und meldet dem Host
  `notifications/tools/list_changed`; der Server erklärt dafür
  `tools.listChanged`, und das Relais sendet die Meldung nur, wenn eine an den
  Host weitergeleitete Antwort diese Fähigkeit erklärt hat (nach einem Rollback
  auf eine Runtime bis 0.5.196 also nicht). Ein Host im zustandslosen
  Lebenszyklus 2026-07-28 braucht keine Wiederholung;
- beendet es die Verbindung nach fünf schnellen Fehlstarts in Folge (Runtime
  ohne Antwort in weniger als 10 Sekunden beendet, Wartezeit 1, 2, 4 und 8
  Sekunden) oder, bevor der Host eine Anfrage gestellt hat, schon nach dem ersten.

Grenzen: Claude Code holt nach `list_changed` die Werkzeugliste neu; ob Codex
`list_changed` auswertet, belegt dessen Dokumentation nicht, er behält dann die
alte Liste, Aufrufe gehen an die neue Runtime. Die Server-Anweisungen
(`instructions`) liest ein Host nur beim Handshake; sie bleiben bis zu einer
neuen Sitzung die der ersten Runtime. Ein Starter bis 0.5.196 kennt das Relais
nicht; eine Sitzung, die einer dieser Starter trägt, endet beim nächsten Update
wie bisher. Smart Explorer startet bei einer administrativen Installation keinen
Benutzer-MCP-Server mit Administratorrechten.

Profilauffrischung nach dem Update: Ein erhöhter Helfer (Administrator, unter
Linux root) schreibt keine Profile eines anderen Kontos. Gehört die Installation
dem Konto, unter dem der erhöhte Helfer läuft (root aktualisiert die
Installation von root), frischt er sie seit 0.5.197 auf
(`mcp_launcher::profile_refresh_deferred`); vorher blieb der Eintrag auf dem
nicht mehr zugelassenen Starter, und kein MCP-Start über ihn erreichte die
aufgeschobene Auffrischung. Die Auffrischung schreibt unter das Heimverzeichnis
der Umgebung des Helfers; deshalb müssen auch dieses Verzeichnis und jede
gesetzte Abweichung davon (`CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `XDG_DATA_HOME`)
dem Konto des Helfers gehören. Läuft root mit dem Heimverzeichnis eines anderen
Kontos (etwa `sudo -E`), bleibt die Auffrischung aufgeschoben. Unter Windows
bleibt ein erhöhter Helfer bei der Aufschiebung.

Welche Plugindateien aufgefrischt werden (am Code geprüft 2026-11-25):
`se plugin refresh` (`native/crates/cli/src/cli/plugin/files.rs`, `refresh`)
schreibt für jeden Host, dessen Eigentumsmarke `.se-generated.json` vorliegt,
jede eigene Datei neu. Claude Code: den lokalen Marketplace unter
`<App-Daten>/smart_explorer/ai-plugins/claude` mit
`.claude-plugin/marketplace.json`, `smart-explorer/.claude-plugin/plugin.json`
(mit der neuen Version), `smart-explorer/.mcp.json` (Befehl und Argumente des
Starters) und `smart-explorer/skills/smart-explorer/SKILL.md`; ein relatives
Plugin eines lokalen Marketplace lädt Claude Code bei jedem Sitzungsstart aus
diesem Ordner, ohne Kopie im Plugin-Cache
([`refs/claude-code-plugins-mcp-2026-10-12.md`](refs/claude-code-plugins-mcp-2026-10-12.md),
Abschnitt 2). Codex (`native/crates/cli/src/cli/plugin/codex.rs`, `refresh`):
den Eintrag `mcp_servers.smart-explorer` in `config.toml` (Befehl), die
Eigentumsdatei `.se-smart-explorer.v1.json` und
`~/.agents/skills/smart-explorer/SKILL.md`. Die Auffrischung läuft
1. bei einer verwalteten Installation (`mcp/current.v1.json`) nach jedem Update
   im Updater mit dem installierten neuen `se`
   (`native/src/bin/smart_explorer_updater/installer.rs`, `refresh_after_commit`
   → `mcp_launcher::refresh_installed_profile`), außer ein erhöhter Helfer
   schiebt sie auf (siehe oben);
2. bei jedem Start von `se mcp` (`native/crates/cli/src/cli/mcp/server.rs` →
   `plugin::refresh_generated_files`; in einer Starter-Runtime über
   `mcp_launcher::refresh_current_profile`), also auch nach einer
   aufgeschobenen Auffrischung;
3. bei einer Nur-Terminal-Installation ohne Manifest nicht im Update selbst:
   `se update` (`native/crates/cli/src/cli/update.rs`) ruft die Auffrischung im
   alten Prozess auf, und dessen beim Start erfasster Imagehash passt nicht mehr
   zur ersetzten Datei, sodass `files::refresh` keine alten Vorlagen schreibt;
   die Dateien frischt der nächste Start von `se mcp` mit dem neuen `se` auf.
   Liest die Claude-Code-Sitzung, die diesen Start auslöst, den Skill vor der
   Auffrischung, sieht sie den neuen Skill erst in der folgenden Sitzung.

Kein Host und keine Datei bleibt damit ohne Auffrischung. Werkzeugliste,
Beschreibungen, `alwaysLoad` und Anweisungen liefert immer der laufende Server:
eine Claude-Code-Sitzung, deren Verbindung ein Update überdauert, erhält die
neue Werkzeugliste über `list_changed`, die neuen Anweisungen und den neuen
Skill aber erst in ihrer nächsten Sitzung.

Daemon außerhalb der Installation (Befund U1): Läuft der Hintergrunddienst des
Kontos aus einer App-Kopie, neben der kein `mcp/` liegt (etwa ein von Hand nach
`/usr/local/bin` kopiertes `smart_explorer`), antwortet er seit 0.5.197 auf
`RuntimeHello` mit `daemon_outside_installation`; die Runtime wiederholt das
Hello mit dem Stamm ihrer Installation (`installation_root`), und der Daemon
lässt sie nach denselben Prüfungen wie `Installation::load` (Verzeichnisbaum,
Besitzer, Installations-ID, `permits`) zu; der genannte Stamm muss ein absoluter
Pfad sein, und eine Installation mit `mcp/uninstall.v1.json` lehnt er ab, wie
ein Daemon aus der Installation es tut. Jede gebundene Anfrage trägt diesen
Stamm, die Betriebssperre (`operations.lock`) nimmt der Daemon in dieser
Installation. Bis 0.5.196 lehnte ein solcher Daemon jedes Hello mit
`reconnect_required` ab; jeder Werkzeugaufruf, der den Hintergrunddienst
braucht, scheiterte dann mit `reconnect_required: reconnect_required`.

Die reguläre Windows-Deinstallation entfernt die nachgewiesen eigenen
Runtimekopien, Launcher, Manifeste und Installationsmetadaten, bevor sie die
Hauptprogramme löscht. Die Prozesse dieser Installation müssen zuvor regulär
geschlossen sein. Eine belegte aktive Nutzung, ein ungeklärter Prozessbesitz,
eine offene Updatewiederherstellung oder ein Löschfehler beendet den Versuch mit
einer Meldung und erhält den Deinstallationseintrag für die Wiederholung.
Fremde Dateien und Benutzerprofile bleiben erhalten. Ein begonnenes Entfernen
sperrt neue Starts aus der betroffenen MCP-Installation und wird nach einem
Teilfehler gegen dieselben ursprünglichen Dateihashes fortgesetzt.

## HTTP-Bridge für parallele MCP-Sessions

Für HTTP-basierte MCP-Clients und Multi-Agent-Gateways stellt das Repository unter
`native/mcp-http-bridge/` eine abhängigkeitsfreie Node.js-Bridge (`>= 20`, ESM) bereit
(`http-bridge.mjs`, `session-pool.mjs`, `stdio-child.mjs`, Tests in `http-bridge.test.mjs`).

- **Prozess-pro-Session-Isolation:** Jede logische HTTP-Session erhält einen eigenen `se mcp`-Kindprozess
  im verwalteten Pool. Dadurch bleiben `WorkRoot` (`root`), offene Tab-/Login-Verbindungen (`TabCache`),
  Jobs/Spools, persistente Shells (`ShellRegistry`), Masken-Platzhalter (`MaskLayer`),
  Masken-Integritätssperre, Client-Seitenbudget (`clientInfo`) und Login-Viewer vollständig voneinander
  getrennt. Parallele Erstaufrufe derselben Session teilen sich genau einen Start (`initPromise`).
- **Session-Auflösung (Präzedenz):** `X-CH-Agent-Session-Id` > `Mcp-Session-Id` (sendet ein Client die
  Kennung der Fallback-Session zurück, bleibt er auf `__default__`) > `X-Hub-Gateway-Session` >
  frisch vergebene `Mcp-Session-Id` (UUID) bei `initialize` ohne Session-Header > Fallback-Session
  `__default__`. Ungültige, leerzeichenhaltige oder widersprüchliche kommagetrennte Session-Header
  lehnt die Bridge vor jeder Pool-Änderung mit HTTP `400` (JSON-RPC `-32600`) ab.
- **Pool-Grenzen & Lebenszyklus:** `MCP_MAX_SESSIONS` (Standard `16`, geklemmt `1..64`),
  `MCP_SESSION_IDLE_MS` (Standard `1800000` ms = 30 min), `MCP_REAPER_INTERVAL_MS` (Standard `60000` ms),
  `MCP_REQUEST_TIMEOUT_MS` (Standard `180000` ms), `MCP_SHUTDOWN_GRACE_MS` (Standard `15000` ms),
  `MCP_PREWARM_DEFAULT` (Standard `true`; nimmt `__default__` vom Leerlauf-Reaping aus). Ist der Pool
  voll, verdrängt die Bridge nur die älteste **inaktive** Session (LRU); laufen auf allen Plätzen gerade
  Aufträge, antwortet sie mit HTTP `503` (`Retry-After: 2`, JSON-RPC `-32000`) ohne laufende Aufträge
  abzubrechen. `DELETE /mcp` beendet die adressierte explizite Session sofort (`204`). Beim Beenden eines
  Kindprozesses schließt die Bridge zuerst `stdin` (regulärer `se mcp`-Shutdown inkl. `session.close`),
  wartet bis `MCP_SHUTDOWN_GRACE_MS` und eskaliert erst danach auf `SIGTERM` und `SIGKILL`.
  `notifications/cancelled` übersetzt `params.requestId` auf die interne Anfrage-ID des Kindprozesses.
- **Sicherheit & Endpunkte:** `MCP_LISTEN_HOST` (Standard `127.0.0.1`), `MCP_LISTEN_PORT`
  (Standard `19879`), `SMART_EXPLORER_BIN` (Standard `se`), `SMART_EXPLORER_MCP_TOKEN_FILE`
  (Standard `mcp.token` neben `http-bridge.mjs`). Auf `/mcp` gelten `Origin`-Sperre (`403`),
  zeitkonstante Bearer-Prüfung (`401`), Body-Grenze `8 MiB` (`413`, `Connection: close`) und
  `POST`/`DELETE` (`405` sonst). `GET /health` liefert Pool-Zähler ohne Geheimnisse oder Session-IDs.
- **Gateway-Voraussetzung:** Ein vorgeschalteter Multi-Agent-HTTP-Gateway muss je Agenten-Sitzung einen
  sitzungsspezifischen Header (`X-CH-Agent-Session-Id`, `Mcp-Session-Id` oder `X-Hub-Gateway-Session`)
  an die Bridge weiterreichen. Fehlen Session-Header beim vorgeschalteten Gateway, landen Aufrufe aus
  Kompatibilitätsgründen gemeinsam in `__default__`.

## Grenzen

- `grep` meldet in `searched_at`, wo nach der Verbindungsart gesucht wurde (`local`, `host` bei
  Share-Peers, `agent` bei SFTP mit se-agent, sonst `reading`); eine ältere Gegenstelle ohne
  Inhaltssuche wird ebenfalls durch Lesen durchsucht, ohne dass `searched_at` das unterscheidet.
- Volltextsuche und Vorschau für Binär- und Office-Dateien gibt es nicht (Nutzer 2026-11-27:
  „bleibt erstmal aus“); `grep` überspringt Dateien mit NUL-Bytes und nennt sie in `skipped_items`.

- **Android:** kein `se mcp`. Agenten in Termux könnten zwar lokale Programme starten, die Daten
  der Android-App sind aber app-privat; ein Anschluss bräuchte eine exportierte App-Schnittstelle
  (offen in `docs/TODO.md`, AIPLUG-ANDROID).
- Abbrechen eines `se`-Tool-Jobs fragt unter Linux per SIGINT (wie Strg+C) und beendet nach 10 s;
  unter Windows läuft das Kind ohne Konsolenfenster und wird direkt beendet.
- `copy`/`move` übernehmen die Grenzen von `se cp`: höchstens 1 000 000 Einträge, 128 MiB
  Pfadtext, Tiefe 512, und lesen jede Quelldatei vor dem Veröffentlichen in einen lokalen Spool.
- Links: Links innerhalb eines kopierten Ordners werden nie verfolgt oder neu angelegt (kein
  Backend kann Links anlegen); ein als `source`/`destination` genannter Link wird verfolgt, Links
  auf Ordner nur bei lokalen Pfaden. Die serverseitige Suche von SSH-Agenten und Share-Peers
  überspringt Links; nur die Ordnerdurchsuchung meldet sie.
- SSH-Server ohne `signal`-Unterstützung sehen beim Abbruch nur das Schließen des Kanals.
- Agenten-Sitzungen (Befehlssitzungen, auch `se shell -T`): kein PTY (Vollbildprogramme und
  Passwortabfragen funktionieren nicht) und kein Abbruch einzelner Befehle (`EXEC-PTY` in
  `docs/TODO.md`). Höchstens 8 angehängte Clients und 64 wartende Befehle je Sitzung, je Befehl
  höchstens 1 MiB Befehl und Eingabe. Der PowerShell-Dialekt ist nur lokal unter Windows geprüft
  (`EXECSESS-WIN`). Die Shell-Wahl vom 2026-11-25 (PowerShell-Einzelbefehle, `pwsh.exe` in
  Share-Sitzungen, `shell`, `os`) lief noch gegen keinen echten Windows-Peer (`PLUGIN-NUTZBAR`).
- Alle Sitzungen: keine Wiederanbindung nach Verlust der Verbindung bzw. des Exec-Stroms (auch
  `ssh` kann das nicht; `EXEC-PTY`). Jede Sitzung, auch eine Terminalsitzung, belegt einen
  SSH-Kanal (OpenSSH erlaubt standardmäßig 10 je Verbindung) bzw. einen der zwei Exec-Plätze, die
  eine Share-Gegenstelle je Gerät gleichzeitig zulässt.
- Terminalsitzungen: Escape-Folgen nur `~.`, `~~`, `~?`. Fenstergrößen 1 bis 32767. Ein Windows-Host
  braucht Windows 10 1809 bzw. Server 2019 (ConPTY); ältere Versionen melden `exec_terminal_v1`
  nicht, `se shell` fällt dann in den Zeilenmodus zurück. Ein lokales Terminal unter Windows ohne
  Konsole (mintty/Git Bash mit Pipe als Standardeingabe) läuft im Zeilenmodus. Nach `~.` meldet
  `se shell` das Ende sofort. Eine SSH-Gegenstelle endet über Abbruchsignale (TERM, nach 10 s KILL)
  und das Schließen des Kanals bzw. der Verbindung (der Server sendet SIGHUP an die Sitzung); das
  kann bis etwa 20 s dauern, und mit `nohup` gestartete Prozesse überleben wie bei `ssh`. Auf einem
  Share-Host beendet das Containment (systemd-cgroup, Job Object, Android-Subreaper) den
  gesamten Prozessbaum, auch mit `nohup` gestartete Prozesse.
  Nicht geprüft: Android-Host auf einem Gerät, Windows-OpenSSH als SSH-Ziel, Linux-Client gegen
  Windows-Host und Windows-Client gegen Linux-Host (`ETERM-ANDROID`, `AIPLUG-WINSSH`,
  `ETERM-XHOST` in `docs/TODO.md`). `se exec -t` (ein einzelner Befehl mit PTY) und lesendes
  Beobachten durch Agenten gibt es nicht (`ETERM-EXEC-T`, `ETERM-AGENT-VIEW`).

## Projektordner-Schutz (Claude Code, Codex, Antigravity)

Projektordner können gegen direkte Änderungen außerhalb der Smart-Explorer-Tools bzw. außerhalb
geöffneter Ghost-/Agentensichten geschützt werden — über alle fünf Project-Sync-Arbeitszustände
(`idle`, `active`, `submitting`, `submitted`, `conflicts`) hinweg und ohne Warn-und-Erlauben-Ausnahme.

| Stufe | Direktes Host-Schreiben / Host-Shell | Direkte `se mcp`-Dateitools / `shell` | Host-Lesen | Geöffnete Ghost-/Agentensicht (`view_ghost`/`view_open` + `view_merge`) |
|---|---|---|---|---|
| `off` | erlaubt (klassischer Project Sync) | erlaubt | erlaubt | erlaubt |
| `se-only` | blockiert | erlaubt | erlaubt | erlaubt |
| `ghost-only` | blockiert | blockiert (nur über gebundene Sicht) | erlaubt | erlaubt (bei gültiger Projekt-+Kontobindung) |
| `strict` | blockiert | blockiert (nur über gebundene Sicht) | blockiert | erlaubt (bei gültiger Projekt-+Kontobindung) |

- **Weniger harsch als Masken-Lockdown:** Normale Host-Shells und Dateizugriffe außerhalb
  geschützter Projektordner und SE-/Host-Control-Planes bleiben frei nutzbar. Alle konfigurierten
  MCP-Tools (`mcp__*`, AGY `mcp_*`, `call_mcp_tool`, MCP-Ressourcen) erhalten im Projektschutz-Hook
  per Default **kein** Veto (auch in `strict` oder bei `Unreadable`/`Broken`); Masken-Lockdown und
  die serverseitigen `se mcp`-Schranken gelten unverändert.
- **3-Provider-Hooks (`se hook claude|codex|agy`):** Antigravity (`agy`) wird über
  `se plugin install agy [--path <PFAD>]` bzw. `se plugin config agy-hooks` eingebunden (striktes
  camelCase-Protojson, `Exit 0` auf `PreToolUse` `deny`, `terminationReason`/`continuationActive`
  im `Stop`-Hook). Isolierte Sitzungs-HOMEs brauchen die `hooks.json` in ihrem jeweiligen `$HOME`.
- **Multi-User-Schutz (Linux/Windows):** Systemweite geschützte Pfade liegen unter
  `/etc/smart-explorer/protected-projects.json` (Linux, `uid == 0`, `0o644`, `nlink == 1`,
  `O_NONBLOCK`) bzw. `%ProgramData%\Smart Explorer\protected-projects.json` (Windows, geschützte
  Admin-DACL). Ist die System-Schutzliste oder lokale Projektliste beschädigt/unvertrauenswürdig,
  schaltet der Schutz für Host-Tools fail-closed.
- **Verwaltung im Terminal (für Agenten über `se_admin_refusal` gesperrt):**
  - `se project protect <PROJEKT> <off|se-only|ghost-only|strict> [--system] [--confirm-change <CODE>] [--json]`
  - `se project protect-system list | add <ORDNER> <se-only|ghost-only|strict> [--name <NAME>] [--project-id <ID> --owner <KONTO>] | remove <ORDNER> [--confirm-change <CODE>] [--json]`
  - `se project protect-status [--agy-path <PFAD>] [--json]` (zeigt `local_mode`, `system_mode`,
    `effective_mode`, `binding_conflict`, `hook_program` und getrennte Host-Diagnose für Claude Code,
    Codex und Antigravity ohne fremde Dateien zu verändern).
  - Abschwächen, Entfernen oder Umbinden bestehender Einträge erfordert interaktive Bestätigung oder
    im Headless-Betrieb `--confirm-change <sha256-16(action || old_binding || target_binding)>`.

## Fehlersuche

`status` aufrufen (Hintergrunddienst, Share-Verbindung, Zugangsdatenspeicher), `se plugin status`
im Terminal (Host-CLIs, installierter Stand, Aktualität), `se mcp --help`. Fehlermeldungen des
Servers stehen in den MCP-Protokollen des Hosts (stderr).
