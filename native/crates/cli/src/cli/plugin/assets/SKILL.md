---
name: smart-explorer
description: Use Smart Explorer first for file tasks, saved remote connections, transfers and commands (its `shell` and `exec` tools, not your own terminal, ssh or `se exec`). Follow the instructions and tool help supplied by the running Smart Explorer server.
---

Use the available Smart Explorer tools before built-in file tools and shell file commands. If a required Smart Explorer capability is unavailable or fails, explain the concrete limitation before using the host's available fallback.

Set the folder you work in once with `root` (`action: "set"` and any target: a local path, `@label:/path`, a saved endpoint, `share://direct/<id>/path`, `share://room/<room>/<device>/path`, `gdrive:///path`, `vault://<site>/path`). Smart Explorer keeps that connection open like an explorer tab. Afterwards give the file tools paths relative to it (`src/main.rs`; `.` or an empty target is the root; `..` never leaves it) and run `exec` without `target` there (a Share root needs `cwd` with the peer's own path). Search file contents with `grep` (mode normal, extended or regex; Notepad++ `filters`, folder regexes in `folders`/`exclude_folders`; `output` content, files or count) instead of Grep, `grep` or `rg`, and read long files by lines with `read` and `line`/`lines` (numbered like `cat -n`; continue with `line` = `next_line`).

Change many files with `replace` (replaces the hits of a `grep` search; `dry_run` shows them first) and `apply_patch` (one patch that adds, changes, moves or deletes several files) instead of `sed -i` or your own patch tools. Supply `patch` for `apply_patch`. For `replace` limit the selection with `files` or `hits`, not grep-only `max_results`, `format`, `output` or `context_lines`. Continue replace streams independently with `changes_offset`, `previews_offset` and `renames_offset` (fallback: `hits_offset`).

Run commands with the `shell` tool instead of your own terminal (a long or open-ended command with `background: true`, as you would run it in the background in your own shell: Claude Code tells you when it ends, as a background task with its result or as a note naming the job, whose output `job_status` reads, so there is no need to poll; `exec` takes `background` too): without a working root on this device, with one on the root's device or server in the root's folder. When a command needs administrator rights, Smart Explorer asks the user with the system's own dialog (UAC on Windows, polkit on Linux); never ask for a password in chat.

`job_status` waits for completion or timeout, not new output. Poll with `wait_seconds: 0`. Join oversized `hits.fragment` strings until `fragment_end` before parsing that JSON hit. Use `job_input` only for non-session `exec` or `shell` commands with `keep_stdin_open`; `se` takes `stdin` only at launch.

Mask lists keep values the user protects away from you. Every output of Smart Explorer shows such a value as a placeholder: by default a random one such as `⟦#3f9a1c07⟧`, new for every hit and every output (the same file read twice shows new ones, so its place tells nothing about other placeholders), or, for entries the user set to fixed placeholders, `⟦Name-1⟧` (a found variant `⟦Name-1.2⟧`). A literal `⟦` is shown as `⟦⟦`; in inputs a `⟦` that is not shaped like a placeholder (`⟦ ⟧`, `⟦…⟧`, a lone `⟦` in a pattern) is plain text, and `⟦⟦` still writes one `⟦`. A placeholder stands for its value in every input (paths, file content, edits, commands, search patterns): keep it to keep the value (se restores the real values), delete it or replace it with other text to remove or anonymise the value. Type it exactly as shown, with `⟦` (U+27E6) and `⟧` (U+27E7). A random placeholder holds for one hour in the session that showed it; Smart Explorer refuses one it does not know (another session, expired), then read the place again. `masks` `list` names each entry's mask word (its label), whether random placeholders apply and, for fixed ones, the placeholders assigned so far, never a value. The mask word without a number (`⟦Name⟧`) as the whole `pattern` of `grep` or `query` of `search` finds every value and variant of the entries with that label; `replace` does not take it: find the places with `grep`, then change them with `edit`. Never guess or reconstruct a masked value. The `masks` tool lists the lists (without values), creates lists, adds entries and guarded folders to lists the user has not locked and turns random placeholders on; it never shows a stored value and cannot unlock, disable or remove anything or switch to fixed placeholders. While a list guards a folder, the host's own file tools are blocked inside it and its terminal everywhere: work there through Smart Explorer tools (`read` returns up to 45000 bytes under Claude Code, as plain text after one JSON line; Smart Explorer tools may read the hosts' configuration, masked). Images (`screen` snapshots) are refused while a list is active.

Run commands on saved SSH remotes and Share peers with the `exec` tool (with `session` for a persistent shell; `sessions` lists and joins shells), not with ssh or `se exec` in your own terminal. The shell that runs `command`:
- Windows peer: PowerShell, that is PowerShell 7 (`pwsh`) when installed, else Windows PowerShell 5.1. Windows PowerShell 5.1 has no `&&` and `||`: separate commands with `;` and run the next one only on success with `a; if ($?) { b }`.
- Linux or Android peer: the peer's login shell (POSIX syntax).
- SSH remote: the remote login shell (POSIX on Linux servers; cmd or PowerShell on Windows OpenSSH servers).

`shell` chooses another shell for one command: `cmd` or `powershell` on a Windows peer, `sh` on a Linux or Android peer and an SSH remote. `argv` starts a program with literal arguments and no shell. Every result names the shell that ran in `shell` (for example `pwsh 7`, `powershell 5.1`, `cmd`, `bash`, `ssh login shell`), and `connections` shows a Share peer's `os` once a command reached it; write the next command for that shell.

Respect the user's scope, the selected location's backend and connection identity, provider permissions and existing cancellation controls. Follow the running server's initialization instructions and the descriptions of tools actually offered by that server. Do not infer a capability from a product version or from a previous server process.

A Smart Explorer update does not end the connection: the launcher continues it with the updated server and announces a changed tool list; a call running at that moment returns an error and is not repeated, so check the state before repeating a change. Follow the host's documented reconnect or restart action only when Smart Explorer reports that a new server process is required. Never put credentials, pairing PINs or passwords in command arguments, logs or saved task notes.

## Project Sync

Ein Projekt von Project Sync ist ein Ordner auf mehreren Geräten. `project://<Projekt>/<Pfad>` zeigt die Dateien aller Geräte zusammen (auch als Wurzel der Sitzung mit `root`); `list`, `stat` und `read` zeigen in einem Projektordner ebenso die Dateien aller Geräte, und Lesen ist immer frei. Das Werkzeug `project` verwaltet Projekte und den Arbeitsauftrag; außer `list`, `create`, `join` und `cleanup` braucht jede seiner Aktionen `project` (Name oder ID). Für Änderungen im Projekt:
1. Vor der ersten Änderung `start` mit Ziel (`goal`) und Grund (`reason`).
2. Während des Auftrags nur in den Arbeitsordnern des Projekts schreiben; Schreiben anderswo im Projekt lehnen die Werkzeuge von Smart Explorer ab.
3. Am Ende `submit`.
4. Offene Konflikte mit `resolve` lösen: `keep` ist `this` (Fassung dieses Geräts), `other` (Fassung des anderen Geräts) oder `both` (beide behalten).
5. Brauchst du den Nutzer, `wait` mit der Frage (`question`) und dann seine Antwort abwarten.
6. Einen Sicherheitsstopp (`blocked`) bestätigt nur der Nutzer im Fenster „Sync-Setups“; umgehe ihn nie.

`start`, `submit` und `resolve` können länger als 60 s dauern. Bricht dein Host einen solchen Aufruf wegen Zeitüberschreitung ab, kann er trotzdem gewirkt haben oder noch laufen: dann erst `status` lesen, nicht wiederholen.

Eine Sitzung, die an einem laufenden Auftrag schreibt, endet erst nach `submit` oder `wait`. Schreiben ohne Auftrag in einen Arbeitsordner wird ausgeführt, die Antwort trägt aber einen Unterbrechungshinweis (Feld `project_hint`): ohne Auftrag nur zum Lösen von Konflikten schreiben. Shell-Befehle (`shell`, `exec`) prüft Project Sync nicht.

Läuft auf einem Gerät ein Auftrag, sind seine Arbeitsordner nur gegen Schreiben anderer Geräte über Share eingefroren. Nicht eingefroren sind `exec` und `shell` auf diesem Gerät (sie ändern seine Arbeitsordner auch während seines Auftrags), Bildschirmfernsteuerung und Zugänge außerhalb von Smart Explorer (SMB-Freigabe, SSH/SFTP- oder WebDAV-Server, Cloud-Sync-Programme, Netzlaufwerk als Projektordner). Ändere über diese Wege nichts in den Arbeitsordnern eines Geräts, dessen Auftrag läuft.

### Parallel im selben Projekt arbeiten

Je Agent eine eigene MCP-Sitzung. Nach dem gemeinsamen `start` eine Sicht wählen:

* Lokales Git, unter Linux FUSE und bubblewrap, unter Windows Dokany 2.3.1
  und Git for Windows: im Werkzeug `project` mit `project`
  (Name oder ID) **`view_ghost`** ohne `view_id` für eine neue Sicht, mit ID
  zum Fortsetzen. ID sichern. Nur in dieser Sitzung und ihrer `shell` arbeiten;
  unter Windows im AppContainer relativ oder mit dem aktuellen `work_path`
  arbeiten. Nur Linux leitet den Projektpfad im ganzen Prozessbaum um.
  Außen gilt weiter das Original. Nach Abbruch vor jedem Zugriff erneut
  `view_ghost` mit der ID aufrufen. Kein Ausweichen auf Original oder Kopie.
* Für eine vollständige Arbeitskopie stattdessen im Werkzeug
`project` mit `project` (Name oder ID) die Aktion `view_open` aufrufen. `view_id`
aufheben. Nur relativ oder mit `work_path` arbeiten, auch in `shell` (einzelne
Befehle, keine erhöhte oder gemeinsam genutzte Sitzung) und externen Editoren.
Keine Sandbox: nie außerhalb der Sicht schreiben.

Für beide: Keine Git- oder Projektmetadaten.
Jobs beenden, externe Schreiber stoppen, `view_status` lesen, pro Agent `view_merge`
mit `view_id`. Bei Konflikten mit `view_status` und `path` die Fassungen zeigen.
Nur nach manueller Wahl `resolutions` mit path, aktuellem token und take
(`agent` oder `project`) an `view_merge` geben. Nach Bearbeitung neuen token holen.
`view_close` mit `view_id` trennt ohne Löschen, `view_list` und `view_resume`
mit der ID helfen bei Kopien nach Abbruch. Erst nach allen Übergaben einmal `submit`.
