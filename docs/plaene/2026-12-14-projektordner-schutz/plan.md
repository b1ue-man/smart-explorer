# Action Plan: Projektschutz gegen direkte Agentenzugriffe (Claude Code, Codex, AGY) & Multi-User-Sichtbarkeit

Stand: **2026-12-14 (Revision 4 — alle Erstbefunde T1-01..T1-18 und alle Restbefunde R2-A..R2-J inkl. R3-Präzisierungen zu R2-C/D/F aus [`vier-augen-plan-review.md`](vier-augen-plan-review.md) eingearbeitet)** · Basis-Commit: `7bb76475` (`main`, `v0.5.226`) · Planer & Umsetzer: `agy / gemini-4-neon` (`xhigh`) · AGY-Vertragsauszug: [`docs/refs/agy-hooks-contract-2026-12-14.md`](../../refs/agy-hooks-contract-2026-12-14.md) · Regeln: [`AGENTS.md`](../../../AGENTS.md)

---

## 1. Auftrag, Nutzervorgaben und Vertrauensgrenzen

### 1.1 Ausgangsproblem & ehrliche Vertrauensgrenze (T1-01, R2-A)

Auf einem Linux-Server liegen Arbeitsprojekte wie `/home/CodeProjects/Creativetoolshub/CreativeToolsHub` im privaten Projekt-Store des Accounts `claude` (`/home/claude/.local/share/smart_explorer/projects/<id>.conf`) und werden regulär über isolierte Ghost-Dateisichten (`view_ghost`) bearbeitet. Ein Nicht-Ghost-Agent (z. B. ein als `uid=0 (root)` unter AGY laufender Alltagsassistent mit pro-Sitzung isoliertem `HOME=/var/lib/creativehub-ch-agent/sessions/<uuid>/agy-home`) konnte dennoch direkt im Host-Projektordner Dateien ändern und committen.

**Verbindliche Abgrenzung der Vertrauensgrenze:**
- `se hook` + `se mcp`-Guards bilden eine **verbindliche Anwendungs-Schutzschicht** für alle Sitzungen, deren Host den Hook ausführt bzw. die `se mcp` nutzen.
- Sie sind **keine** Kernel-/OS-Sandbox gegen privilegierte Prozesse (`root`/Administrator können selbst root-/Admin-eigene Dateien ändern oder entfernen), keine Grenze gegen Prozesse ohne geladenen Hook und keine Grenze gegen fremde MCP-Server mit eigenen OS-Rechten (da konfigurierte MCP-Tools nach direkter Nutzervorgabe per Default im Projekthook erlaubt bleiben).
- Private Daten fremder OS-Konten (wie `/home/claude/.local/share/smart_explorer/projects`, `0700`) werden **niemals** von anderen Konten geöffnet.
- Die Systemliste verleiht **weder Projektmitgliedschaft noch eine Sicht- oder Merge-Berechtigung**: Ein ungebundener Systemeintrag sperrt direkte Zugriffe, erteilt aber niemals allein wegen Pfadgleichheit eine Publikationsfreigabe. Öffnen, Fortsetzen und Publizieren einer Sicht verlangen den lokalen `ProjectRecord` im **berechtigten Projektkonto** (`owner_account` + `project_id`, siehe § 2.2 & § 2.5); zudem lehnt der Linux-Ghost-Starter (`ghost/launch.rs:27-39`) `uid=0`/`gid=0` ab.

### 1.2 Verbindliche Nutzervorgaben (inkl. direkter Korrekturen)

1. **Strikter Projektordner-Schutz gegen direkte Zugriffe ohne SE-Tools / außerhalb offener Ghost-/Agentensichten** — in **allen fünf** `WorkState`-Zuständen (`Idle`, `Active`, `Submitting`, `Submitted`, `Conflicts`), **ohne Ausnahmeregel / ohne Warn-und-Erlauben-Bypass**.
2. **Kein pauschales Zerstören von Shell-Tools außerhalb geschützter Projekte** — normale Shell-, Android- und Alltagsarbeit außerhalb geschützter Projekte bleibt voll nutzbar.
3. **Weniger harsch als Masken-Lockdown & alle konfigurierten MCP-Tools per Default erlaubt (direkte Nutzervorgabe):**
   - Der Projektschutz-Hook legt gegen **alle konfigurierten MCP-Tools** (`mcp__*`, AGY `mcp_*`, AGY `call_mcp_tool`, MCP-Ressourcen) **niemals ein Veto ein** — auch nicht in `Strict` oder bei `Unreadable`/`Broken`, unabhängig vom Argumenttext.
   - Masken-Lockdown und klassische SE-Notizen laufen **danach** vollständig unverändert weiter (keine frühe Gesamterlaubnis).
   - Host-Lese-/Suchtools bleiben in `se_only` und `ghost_only` erlaubt und werden nur in `strict` (sowie fail-closed bei `Unreadable`/`Broken`) blockiert.
4. **Wiederverwendung aus Masken & Bestand — NULL doppelte Codeführung (direkte Nutzervorgabe):**
   - Bestehende Primitiven aus `masks`, `share/os/...`, `hook_paths`, `hook_install`, `hook_elevate` und `mcp/catalog` werden über erreichbare, kleine Schnittstellen geteilt; alle vier bestehenden Pfad-/Vorfahren-Resolver und der doppelte Patch-Parser werden auf jeweils eine einzige Quelle konsolidiert (R2-I).
5. **Vollständige 3-Provider-Unterstützung (`claude`, `codex`, `agy`)**, fälschungssichere Multi-User-Sichtbarkeit (Linux & Windows), Rückwärtskompatibilität, Plattformparität (Linux, Windows, Android) und verbindliches 4-Augen-Prinzip (Tor 1 Plan + Tor 2 Code).

---

## 2. Architekturentscheidungen & geschlossene Verträge

### 2.1 Schutzstufen (`ProjectProtection`) & Zugriffsmatrix

Ein einziger Typ `ProjectProtection` in `engine/src/project/core/types.rs` (`#[serde(rename_all = "snake_case")]`, Default `Off`, Ordnung `Off < SeOnly < GhostOnly < Strict`):

| Modus | Host-Writes im Projekt (`se hook`) | Host-Shells & `PreSkillShell` mit Projektbezug (`se hook`) | Host-Shells **außerhalb** geschützter Projekte | Konfigurierte MCP-Tools (`se hook`) | Host-Lesen/Suchen im Projekt (`se hook`) | Control-Plane-Schutz (Host + `se mcp`) | `se mcp` Direkt-Schreiben / lokale Shell / `se`-CLI **ohne** berechtigte Sicht | `se mcp` **mit** berechtigter Sicht (`view_ghost`/`view_open`) + `view_merge` |
|---|---|---|---|---|---|---|---|---|
| `off` | klass. Project Sync | erlaubt | erlaubt | erlaubt | erlaubt | nur bei Masken | klass. Project Sync | erlaubt |
| `se_only` | **BLOCKIERT** (immer) | **BLOCKIERT** (immer) | erlaubt | **kein Veto** | erlaubt | **AKTIV** | klass. Project Sync (keine Sichtpflicht) | erlaubt |
| `ghost_only` *(für „nur über offene Sicht“)* | **BLOCKIERT** (immer) | **BLOCKIERT** (immer) | erlaubt | **kein Veto** | erlaubt | **AKTIV** | **BLOCKIERT** (verlangt berechtigte Sicht) | **erlaubt** (gebundenes `MergeAuthority`, § 2.5) |
| `strict` | **BLOCKIERT** (immer) | **BLOCKIERT** (immer) | erlaubt | **kein Veto** | **BLOCKIERT** (inkl. rekursiver Elternsuche) | **AKTIV** | **BLOCKIERT** (verlangt berechtigte Sicht) | **erlaubt** (gebundenes `MergeAuthority`, § 2.5) |
| `unreadable` / `broken` *(fail-closed)* | **BLOCKIERT** | **BLOCKIERT** | **BLOCKIERT** (lokal) | **kein Veto** | **BLOCKIERT** (mögl. `Strict`) | **AKTIV** | **BLOCKIERT** (lokal) | **BLOCKIERT** |

**Zustands-Invarianten:**
- **Strengster Modus bei konsistenter Zuordnung:** Bei kompatibler Zuordnung gilt `effective_mode(path) = max(matching_modes)`. Haben zwei Einträge für dieselbe Wurzel **widersprüchliche** `project_id` oder `owner_account`, wird dieser Konflikt **nicht** durch ein Modus-Maximum „geheilt“: direkte Zugriffe bleiben gesperrt und Sicht-Öffnen/Fortsetzen/Publizieren wird mit Konfliktfehler abgelehnt (R2-A).
- **Unabhängigkeit von `WorkState` (T1-07, R2-J):** Die Projektschutz-Entscheidung läuft vor `guarded`, `no_projects`, klassischem Project Sync und Masken-`Off`-Early-Exit. In keinem der fünf `WorkState`s (`Idle`, `Active`, `Submitting`, `Submitted`, `Conflicts`) ändert sich eine Schreibverweigerung durch Wiederholung, `wait` oder Stop-Zähler.
- **Defekter Schutzspeicher vs. defekter `WorkState` (T1-07):** Unlesbare/manipulierte Systemliste (`SystemProtection::Unreadable`) oder unlesbarer/defekter lokaler Store (`LocalProtection::Broken`, inkl. `!load.broken.is_empty()` und unbekanntem `protection`-Wert) schalten den Schutz fail-closed (inkl. Host-Lesen wegen möglichem `Strict`). Ein fehlender `projects/`-Ordner ist `LocalProtection::Empty`. Ein defektes `work.json` bei nachgewiesenem `Off` bleibt der bisherige Project-Sync-Fehlerpfad.
- **Bestehende Sichten überstehen Moduswechsel (T1-14):** `ProjectRecord.protection` hat `#[serde(default, skip_serializing_if = "ProjectProtection::is_off")]`. `agent.rs::check_record` prüft `fresh.structural_eq(record)` (alle Felder `id`, `name`, `root`, `role`, `hub_device_id`, `members`, `shared`, nur ohne das veränderliche `protection`). Bei jedem `command()` und `reconcile()`/`view_merge` wird die aktuelle effektive Policy live neu geprüft.

### 2.2 Systemweite Trusted-Registry, Windows-DACL, Linux-Härtung & Schreibsperre (T1-06, T1-08, R2-A, R2-F)

Wiederverwendung der bestehenden Adapter über **0 Nettozeilen** in den knappen `exec.rs`-Dateien (`share/mod.rs`: `pub(crate) mod platform_exec;`, `share/os/linux_os/exec.rs`: `pub(crate) mod exec_binary_copy;`, `share/os/windows/exec.rs`: `pub(crate) mod exec_account_{config,files,security};`; `share/os/android/exec.rs` erhält 0 Linux-Imports). Bestehende Kontodienst-Funktionen bleiben unberührt.

| Plattform | Pfad & stabile Schreibsperre | Härtung im wiederverwendeten Adapter |
|---|---|---|
| **Linux** (`#[cfg(target_os = "linux")]`) | Datei: `/etc/smart-explorer/protected-projects.json`<br>Lock: `/etc/smart-explorer/.protected-projects.lock` (`0o600`, `root:root`, `O_NOFOLLOW \| O_CLOEXEC`, `flock(LOCK_EX)`) | Neue `pub(crate)`-Funktionen in `exec_binary_copy.rs`:<br>1. Interner Kern `read_strict_trusted_below(root_anchor, path, expected_uid, limit)` (Produktivpfad immer `root_anchor = "/"`, `expected_uid = 0`): prüft Großeltern ab `parent.parent()` bis `root_anchor` (`is_dir`, kein Symlink, `uid == expected_uid`, `mode & 0o022 == 0`); dann `symlink_metadata(parent)`: `NotFound` → `Ok(None)` (`Absent`), vorhanden aber unsicher → `Err(untrusted)` (`Unreadable` auch bei fehlendem Blatt!). Öffnet `path` mit `O_NOFOLLOW \| O_CLOEXEC \| O_NONBLOCK` (kein Blockieren auf FIFO/Spezialdatei!): `NotFound` → `Ok(None)` (`Absent`); am offenen FD: `is_file() && uid == expected_uid && mode & 0o022 == 0 && nlink == 1`, Limit `1 MiB + 1` Prüfbyte.<br>2. Schreiben: prüft existierendes Verzeichnis zuerst streng (keine stille Reparatur bei unsicherem Zustand!), legt nur tatsächlich fehlendes Verzeichnis als `0o755 root:root` an, schreibt atomisch `0o644` + `fsync` + `rename` unter stabilem Lock.<br>3. `remove_strict_trusted_file`: prüft vor Löschen dieselbe Vertrauenskette. |
| **Windows** (`#[cfg(windows)]`) | Datei: `%ProgramData%\Smart Explorer\protected-projects.json` via `SHGetKnownFolderPath(FOLDERID_ProgramData)`<br>Lock: `%ProgramData%\Smart Explorer\.protected-projects.lock` (`LockFileEx`, Admin-only SDDL) | Neue `pub(crate)`-Funktionen in `exec_account_files.rs` + `exec_account_security.rs` (R2-F):<br>1. **Positiver DACL-Prüfer `trusted_dacl(path, handle)`** am offenen Handle: ruft `GetSecurityInfo(OWNER \| DACL)` + `GetSecurityDescriptorControl`; verlangt `SE_DACL_PRESENT`, **`SE_DACL_PROTECTED`** (keine ungeschützte Vererbung!) und `dacl != null`. Iteriert alle ACEs (`GetAclInformation(AclSizeInformation)` + `GetAce`):<br>• `ACCESS_DENIED_ACE_TYPE`: zulässig;<br>• `ACCESS_ALLOWED_ACE_TYPE`: für `WinLocalSystemSid`/`WinBuiltinAdministratorsSid` jede Maske zulässig; für **alle anderen SIDs** ausschließlich Bits aus `FILE_READ_DATA \| FILE_LIST_DIRECTORY \| FILE_READ_EA \| FILE_READ_ATTRIBUTES \| FILE_TRAVERSE \| READ_CONTROL \| SYNCHRONIZE` (jede andere Maske → `Err(untrusted)`);<br>• **jede andere/unbekannte ACE-Form** (`OBJECT`, `CALLBACK`, …) → `Err(untrusted)` (fail-closed!).<br>2. **Kein stilles Sanieren beim Prüfen/Schreiben:** `trusted_dir_strict` prüft `%ProgramData%` (kein Reparse-Point) und das existierende `%ProgramData%\Smart Explorer` (kein Reparse-Point, Ordner, Owner SYSTEM/Admins UND `trusted_dacl`) **ohne** `SetSecurityInfo` aufzurufen! Existiert ein unsicherer Ordner, scheitern Lesen, Locken, Schreiben und Entfernen sofort mit `Err(untrusted)` (auch bei fehlendem Blatt!). Nur ein **tatsächlich fehlender** Ordner wird beim Schreiben unter vertrauenswürdigem `%ProgramData%` neu mit `DATA_DIR_SDDL` angelegt und danach streng geprüft.<br>3. `read_strict_trusted(path, limit)`: nach `trusted_dir_strict` Datei mit `FILE_FLAG_OPEN_REPARSE_POINT` öffnen; `!is_link && !is_dir && nNumberOfLinks == 1 && trusted_owner && trusted_dacl`, Limit `1 MiB + 1` Prüfbyte.<br>4. Lock-Datei `.protected-projects.lock` mit Admin-only SDDL (`O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)`), vor Nutzung ebenfalls mit `nlink == 1 && trusted_owner && trusted_dacl` geprüft.<br>5. `remove_strict_trusted(path)`: prüft vor Entfernen dieselbe Vertrauenskette. |
| **Android / andere** | `None` (System-Schreibbefehle liefern klaren Fehler ohne simulierten Erfolg; lokale `ProjectStore`-Einträge funktionieren weiter). | Alle Linux-Root-Importe und -Funktionen strikt unter `#[cfg(target_os = "linux")]`. |

**Dateiformat (`protected-projects.json`, Schema 1) & Kontobindung (R2-A):**
```json
{
  "schema": 1,
  "projects": [
    {
      "root": "/home/CodeProjects/Creativetoolshub/CreativeToolsHub",
      "canonical_root": "/home/CodeProjects/Creativetoolshub/CreativeToolsHub",
      "mode": "ghost_only",
      "name": "CreativeToolsHub",
      "project_id": "2324fdef2f0920d417d258ef0c94ebc0",
      "owner_account": "uid:1001"
    }
  ]
}
```
- `owner_account`: auf Unix `"uid:<u32>"` (z. B. `"uid:1001"`), auf Windows `"sid:<S-1-...>"` (via `current_user_sid()`).
- `se project protect <PROJEKT> <MODE>` setzt automatisch `project_id` (aus dem lokalen `ProjectRecord`) + `owner_account` (aktuelles OS-Konto).
- `se project protect-system add <PFAD> <MODE>` ohne `--project-id`/`--owner` erzeugt einen **rein sperrenden, ungebundenen Eintrag** (`project_id: None`, `owner_account: None`): blockiert alle direkten Zugriffe, erteilt aber **niemals** eine Sicht-/Merge-Freigabe.
- Validierung in `project/core/protect.rs`: `schema == 1`, `root`/`canonical_root` absolut, kein `..`, kein NUL/CR/LF, keine Dateisystemwurzel, `mode != Off`, `project_id` (falls gesetzt) 32-stelliges Hex, `owner_account` (falls gesetzt) gültiges `uid:<u32>` oder `sid:S-1-...`, keine widersprüchlichen Bindungen für dieselbe normalisierte Wurzel (sonst `Unreadable` / Konflikt!).

**Serialisierung, Zustandsvergleich & an Zielzustand gekoppelte Autorisierung bei Abschwächung (T1-08, R2-F):**
- Jede Änderung an der Systemliste läuft unter dem stabilen Lock `.protected-projects.lock` als `Lock → Strict-Read & Validate → Old-Binding-Compare → Action/Target-Auth-Check → Apply → Atomic Write + fsync → Strict Re-Read & Verify → Unlock`.
- Eine unlesbare/beschädigte Registry wird bei `add`/`remove` **niemals** mit einer leeren überschrieben.
- **Abschwächung / Bindungsänderung** = Modus sinkt, Eintrag wird entfernt, oder `project_id`/`owner_account`/`root`/`canonical_root` eines bestehenden Eintrags ändert sich (auch bei gleichem Modus!).
- **Klare Trennung von Zustandsvergleich (Altwert) und Autorisierung (Aktion + Altwert + Zielzustand):**
  - **Interaktiver Desktop-/Terminalpfad:** Verlangt zwingend Benutzerbestätigung (`confirm_user_presence` bzw. interaktive Terminal-Bestätigung, wenn kein GUI-Dialog existiert), die **konkrete Aktion, vollständige alte Bindung `(root, canonical_root, mode, project_id, owner_account)` UND konkreten Zielzustand** nennt. Der interne Auftrag an `se elevated project-protect` überträgt beide Prüfwerte getrennt (`expected_old_binding` + `authorized_action_and_target`).
  - **Nicht-interaktiver / Headless-Pfad (ohne GUI-Dialog und ohne TTY):** Ein bloßer Altwert-Fingerprint reicht **niemals** als Freigabe! Ohne interaktive Bestätigung ist eine Abschwächung nur mit expliziter, an **Aktion, alte Bindung UND konkreten Zielzustand** gekoppelter Auftragsfreigabe zulässig (`--confirm-change <sha256-16(action || old_binding || target_binding)>`) — bei identischem Ausgangszustand gilt eine Freigabe für Ziel A niemals für Ziel B! Fehlt diese vollständige Autorisierung, wird die Abschwächung hart abgelehnt.
  - Nach Lock-Erwerb wird die frisch gelesene alte Bindung **separat** gegen `expected_old_binding` geprüft — jede parallele Änderung (auch bei gleichem Modus!) bricht ab!
  - `se project protect` schwächt niemals automatisch einen strengeren Systemeintrag ab. Bei Ablehnung, fehlgeschlagenem Rücklesen oder Teilpublikation (nur lokal oder nur systemweit geschrieben) meldet die CLI ehrlich den tatsächlichen Status (`partial` / `unverified_after_write` + Exit non-zero), niemals „unverändert“ oder „OK“.
  - Agenten sind über `se_admin_refusal` (in `se hook`, `mcp/shell_tool_guard.rs` und `mcp/cli_tool.rs`) ausdrücklich von `se project protect` und `se project protect-system` (außer `list`/`--help`) ausgeschlossen.

### 2.3 Eine einzige Engine-OS-Quelle für Pfadidentität (T1-09, R2-I)

Neues Engine-OS-Modul `native/crates/engine/src/project/os/shared/path_id.rs` (von `masks`, `project` und `cli` genutzt; keine Engine→CLI-Abhängigkeit):
- **Komponentenweise Linkauflösung OHNE vorzeitiges `..`-Wegkürzen:** expandiert optional `~`, löst relative Pfade ab expliziter absoluter Basis auf, traversiert ab Wurzel (Unix `/`; Windows typisiert Disk/UNC/`\\?\`-Disk/`\\?\UNC\`; unklare Gerätepfade `\\.\...`/`\??\...` → `Unresolved`), folgt Symlinks/Junctions (relative Linkziele ab Link-Eltern, Zyklusgrenze 40 → `Unresolved(SymlinkLoop)`).
- **Exakte Unterscheidung:**
  - `Resolved { lexical, canonical, dangling_target: Option<PathBuf> }` (unterscheidet neue Kinder unter auflösbarem Link wie `L/neu.rs` von Dangling-Symlinks `L -> ../P/missing`, deren Ziel ebenfalls geprüft wird!),
  - `Unresolved { lexical, reason }` (`SymlinkLoop`, `PermissionDenied`, unklarer Gerätepfad → relevante Schreibziele werden bei aktivem Projektschutz **niemals als frei** eingestuft).
- **Komponentenvergleich (`components_within(path, root, fold_case)`):** prüft stets **beide** Wurzelformen (`root` und `canonical_root`), auf Windows case-insensitive + Win32-trailing `.`/Spaces, auf Unix case-sensitive ohne Shell-Normalisierung auf literalen Dateinamen; keine Präfix-Geschwister-Verwechslung (`/arbeit/CreativeToolsHub-notes` ≠ `/arbeit/CreativeToolsHub`).
- **Vollständige Ablösung aller 4 bestehenden Duplikat-Resolver (R2-I):**
  1. `project/os/shared/store.rs::resolve_existing`,
  2. `masks/os/shared/guarded.rs::resolve_existing` & `guarded_overlap`,
  3. `cli/mcp/mask_layer_guard.rs::effective`,
  4. `cli/hook_paths_resolve.rs::resolve_links`
  werden sämtlich auf dünne Adapter über `path_id` umgestellt, unter vollständiger Wahrung der jeweiligen Masken- vs. Projekt-Semantik!

### 2.4 Klassifizierter Control-Plane-Katalog aus echten Adaptern (T1-02, T1-16, R2-B)

1. **`masks::host_setting_tails()` bleibt 100 % unverändert** (Bestand in `guarded.rs:31-38`: `.claude/settings.json`, `.claude/settings.local.json`, `.claude.json`, `.codex/config.toml`, `.codex/hooks.json`, `.codex/requirements.toml`) — Verbraucher bleiben unverändert `project/core/rules.rs` (feste Sync-Excludes) und `project/os/ghost/mod.rs` (Ghost-Deny). Null Änderung an `Off`-Baselines!
2. **Projektschutz-Control-Plane-Katalog (`project::protect::control_planes()` + `HOST_HOOK_CONFIG_TAILS`):**
   - **Workspace-/Profil-Tails:** umfasst **alle** Einträge aus `masks::host_setting_tails()` (inkl. `.claude.json` und `.codex/requirements.toml`) plus `.claude/hooks.json`, `.gemini/config/hooks.json`, `.gemini/config/config.json`, `.agents/hooks.json`, `.agent/hooks.json`, `_agents/hooks.json`, `_agent/hooks.json`.
   - **Absolute Pfade aus den echten Adaptern:**
     - System-Schutzdatei + Elternordner (`system_protected_path()` + `.parent()`),
     - `<app_data>/projects` und `<app_data>/agent-views`,
     - Smart-Explorer-Installation + effektiver Launcher (`masks::installation_paths()` + `hook_program(current_exe)` falls abweichend),
     - Alle realen systemweiten Host-Managed-Ordner direkt über `masks::host_managed_dirs()` (`platform::system_agent_config_dirs()`: Linux `/etc/claude-code`, `/etc/codex`; macOS `/Library/Application Support/ClaudeCode`; Windows `%ProgramFiles%\ClaudeCode`, `%ProgramData%\ClaudeCode`, `%ProgramData%\OpenAI\Codex`!),
     - Profil-Steuerdateien **inklusive beliebiger Override-Verzeichnisse ohne Standard-Endung**:
       - `CLAUDE_CONFIG_DIR` (falls gesetzt): `<dir>/settings.json`, `<dir>/settings.local.json`, `<dir>/hooks.json`, `<dir>/.claude.json` (plus `$HOME/.claude.json`), sonst `$HOME/.claude/{settings.json,settings.local.json,hooks.json}` + `$HOME/.claude.json`.
       - `CODEX_HOME` (falls gesetzt): `<dir>/config.toml`, `<dir>/hooks.json`, `<dir>/requirements.toml`, sonst `$HOME/.codex/{config.toml,hooks.json,requirements.toml}`.
       - `$HOME/.gemini/config/hooks.json` (belegter AGY-Hook-Pfad) sowie vorsorglich `$HOME/.gemini/config/config.json` (vorsorglich geschützter Konfigurationspfad, ausdrücklich kein Hook-Installationsnachweis).
   - **Gegenprobe:** Normale Profildateien (`~/.claude/skills`, `~/.claude/projects`, `~/.gemini/antigravity-cli/brain/...`), unabhängige Geschwister und `Off`-Projekte bleiben unberührt!
   - **Durchgängige Prüfung ab `SeOnly` (auch bei Masken=`Off`):** aktiv für Host-Writes, Host-Shells/`PreSkillShell`/`run_workflow`, alle lokalen `se mcp`-Dateitools (`write`, `edit`, `apply_patch`, `mkdir`, `remove`, `copy`, `move`, `replace`, `replace undo`), `view_merge`, `se mcp shell`/`exec`/`job_input`/`se`-CLI und `project`-Aktionen — nach Demaskierung und Pfadauflösung, vor jeder Nebenwirkung (inkl. Ersetzen über Eltern, Quelllöschung, Umbenennung und neue Kinder)!

### 2.5 Durchgängige `se mcp`-Schutzschicht: Wirkliches Ziel, gebundene Sicht & echte Sitzung (R2-A, R2-C, R2-D, R2-E)

1. **Ziel- & Verzeichnisidentitätsbindung vor Start UND bis zum Eingriff (T1-03, R2-C):**
   - `AccessReach`: `Entry` (Einzelpfad), `Tree` (bidirektionale Überlappung `target <= protected || protected <= target`).
   - **Gebundene Elternverzeichnis-Identität (`crate::local_access::ConfinedDirectory::open_root` + `.identity()`):** Bei allen lokalen Schreib-, Umbenenn-, Transfer-, Replace- und Löschoperationen reicht kein bloßer zweiter String-Pfadvergleich. Dort, wo der endgültige lokale Zielname feststeht, werden frische Policy-Prüfung und die OS-Identität (`dev/ino` bzw. `volume_serial/file_index`) des geprüften Elternverzeichnisses gemeinsam gebunden und vor dem tatsächlichen Veröffentlichen, Umbenennen oder Entfernen erneut verifiziert — ein Austausch des Elternverzeichnisses trotz identischer Pfadschreibweise bricht die Operation ab!
   - `write`, `edit`, `mkdir`: `Entry` + gebundene Eltern-Identität; `remove`: `Tree` + gebundene Eltern-Identität; `apply_patch`: bestehende Vorplanung aller Hunks (`Add`/`Update`/`Move to` = `Entry`, `Delete`/Move-Quelle = `Tree`) vor dem ersten Publish erhalten **und** unmittelbar vor jedem Publish/Remove aktuelle Policy + Eltern-Identität prüfen.
   - `copy` / `move` (`transfer_tools.rs` + nachgelagerte lokale Ops):
     - Vor Job-Start (fast-fail): `Move` prüft `source` als `Tree`; `copy`/`move` prüfen `destination` (`Entry` + falls existierender Ordner das abgeleitete Kind `destination/<source_basename>`).
     - **Im Worker mit frischem `ProjectGuard` genau dort, wo der endgültige lokale Name feststeht** (inkl. aufgelöstem Ordnerziel, `keep-both`-Name, `update`-Zielen, Linksemantik von Copy vs. Move): aktuelle Policy + `ConfinedDirectory`-Elternidentität unmittelbar vor dem Schreiben/Umbenennen und bei `Move` erneut unmittelbar vor dem Entfernen der tatsächlichen Quelle verifizieren — **ohne** unveränderte freie Geschwister unter `/arbeit` zu sperren!
   - `replace` / `replace undo` (`replace_tool.rs`, `replace_tool_run.rs`, `replace_tool_journal.rs`):
     - Vor Job-Start: `target` (`Tree` bei `Choice::All`, konkrete Pfade `target/<rel>` bei `Files`/`Hits`).
     - **Im Worker mit frischem `ProjectGuard`:** sowohl für reguläres `replace` (vor Eingriff und pro konkret geänderter/umbenannter Datei inkl. Eltern-Identität) als auch für `undo` (pro aufgelöstem Journal-Ort inkl. Eltern-Identität) wird die aktuelle Policy frisch erneut gebunden!
   - **`project://` zweistufig & fail-closed:**
     - In `ProjectGuard::check`: jedes `target` mit `local_path` läuft durch `check_local` (nicht das fehlerlose `check_view`!); bei `Scheme::Project` ohne `local_path` (außer read-only `@other`) wird ein Fehler gemeldet.
     - Zweite Schranke direkt in `ProjectViewBackend::writable` (`backend.rs`): prüft effektiven Projektschutz **getrennt** von den klassischen `WorkState`-Regeln in `work.rs`!
2. **Kontogebundene Sicht- & Merge-Berechtigung (`MergeAuthority`, T1-01, T1-05, R2-A):**
   - `view_open` / `view_ghost` / `view_resume` (`agent_tool.rs`) prüfen vor dem Öffnen/Fortsetzen, ob für `record.root` ein widersprüchlicher oder fremd-/ungebundener Systemeintrag existiert (kein Öffnen einer Sicht für ein fremdes Projektkonto!).
   - `view_status` (`publish == false`) verleiht keine Schreibberechtigung.
   - `view_merge` (`publish == true`): bei `Off` ohne einschlägige Schutzwurzel bleibt der klassische Merge unverändert erhalten! Sobald ein umschließender Schutzbereich (oder `Unreadable`/`Broken`) existiert, erstellt `view_merge` `MergeAuthority` aus verifizierter aktiver `&View` (`project_id`, `project_root_canonical`, `view_id`, `is_ghost`, `owner_account = current_os_account()`, verifizierte `original` Dir-Identity + `Slot::generation`). `reconcile` ruft `authorize` im Vorlauf **und** unmittelbar vor jeder Veröffentlichung (bestehender `agent_plan.rs`-Vertrag + `agent_apply.rs` Backup/Bestandsprüfung erhalten!).
   - `check_local_for_merge(path, &auth)` erlaubt die Veröffentlichung **nur**, wenn:
     1. `path` innerhalb `auth.project_root_canonical` liegt und frei von Control-Plane-Pfaden ist,
     2. die innerste (spezifischste) geschützte Wurzel, die `path` enthält, exakt `auth.project_root_canonical` ist (kein Durchgriff in ein geschütztes Unterprojekt, keine fremde Sicht),
     3. bei vorhandenem Systemeintrag für diese Wurzel **`entry.project_id == Some(auth.project_id)` UND `entry.owner_account == Some(auth.owner_account)`** exakt übereinstimmen (ungebundener oder fremdgebundener Systemeintrag → **DENY**!),
     4. Masken, `.se-project`, alle `WorkState`s und Konfliktlogik unverändert zustimmen.
   - **Ghost vs. Snapshot bei `shell`:** Nur im erfolgreich aufgebauten Ghost-Namespace (`is_ghost()`) gilt die Umleitung des gebundenen Projektpfads (andere geschützte Projekte + Control-Planes bleiben gesperrt); in einer Snapshot-Sicht (`!is_ghost()`) blockiert `shell_refusal` weiterhin alle geschützten Projekte inkl. des eigenen Original-Hostpfads.
3. **Atomare Bindung von Prüfung & Ausführung an denselben Port & Job (`mcp/shell_protect.rs`, T1-04, R2-D):**
   - `Port` in `shell_registry.rs` trägt unveränderliches `PortOrigin::{ LocalOwned { generation, attachable }, RemoteOwned { target_key }, AttachedExternal }` plus ein Per-Port-Execution-Lock (`exec_lock: Mutex<PortExecState { verified_cwd, env_tainted }>`).
   - **Kein Name-TOCTOU:** `exec_tool.rs` verlässt sich **nicht** mehr auf vorab geratenes `here == Some(false)`! Stattdessen:
     - Bei Einmal-Remote-Aufrufen (`session_name.is_none()`): `exec_ssh_job` / `exec_share_job` sind nachgewiesen entfernt (`JobScope::Remote`).
     - Bei jedem `session`-Aufruf (`shell` oder `exec` mit `session`): Vor dem Öffnen prüft der Aufrufer lokale Startparameter (fast-fail); **unmittelbar vor `port.client.submit(...)` im Worker (`exec_session_job.rs::run`) — unter `port.exec_lock` auf exakt dem verbindlich ausgewählten `Arc<Port>`** — wird die aktuelle `ProtectionSnapshot` live geladen und entschieden:
       - `PortOrigin::RemoteOwned` → frei vom lokalen Projektschutz!
       - `PortOrigin::AttachedExternal` → bei aktivem `GhostOnly`/`Strict`/`Unreadable`/`Broken` (oder `SeOnly` bei potenziell lokalem Ziel) **gezielt verweigert** (fremde Teilnehmer/unbekannter Ort/Zustand; Verweis auf prüfbaren Einmalaufruf oder explizites Remote-`target`).
       - `PortOrigin::LocalOwned { attachable, .. }`:
         - Bei `GhostOnly`/`Strict`/`Unreadable`/`Broken`: wenn `attachable == true`, oder `verified_cwd.is_none()`, oder `env_tainted == true` (nach Fehler, Abbruch, Alias-/Funktions-/Eval-/Source-Definition oder Start vor Schutzaktivierung ohne `cwd`-Nachweis!) → **gezielt verweigert** mit Verweis auf prüfbaren Einmalaufruf (`shell` ohne `session`)! Nur für eine private (`attachable == false`), untainted eigene lokale Session mit verifiziertem `verified_cwd` außerhalb geschützter Projekte wird der konkrete Befehl inkl. effektivem `request.cwd` (relativ zum verifizierten Stand), geerbter Session-`env` und `stdin` unter demselben `port.exec_lock` bis zur Ergebnisübernahme durch `shell_refusal` geprüft.
         - Bei `SeOnly`: gebundene Prüfung am `Port` für Control-Plane + `se`-Admin (fremd-attachte/tainted lokale Sessions mit Control-Plane-Risiko abgelehnt).
       - Nach `sink.wait()` noch unter `port.exec_lock`: `verified_cwd` auf `outcome.cwd` aktualisieren (bei Fehler/Abbruch/fehlendem `cwd` → `None`); bei Alias-/Funktions-/Eval-/Source-Befehlen → `env_tainted = true`.
   - **`JobScope` aus der tatsächlichen Startentscheidung (`jobs.rs` + `shell_protect.rs`):**
     - Standard vor Start: `JobScope::LocalUnverified` (fail-closed!). Erst der tatsächliche Starter setzt `JobScope::Remote`, `JobScope::GhostSandbox { view_generation }` oder `JobScope::LocalPlain`.
     - `job_view::input_tool`: erlaubt immer `eof: true` ohne `data`, `JobScope::Remote` und unverändertes `JobScope::GhostSandbox` (`gen == current_gen`). Nicht-leere `data` an jeden `LocalPlain`/`LocalUnverified` Job (oder nach Sichtwechsel / vor Schutzaktivierung gestartet) werden bei `GhostOnly`/`Strict`/`Unreadable`/`Broken` gezielt verweigert (bei `SeOnly`: Control-Plane- + `se`-Admin-Check). `job_status`, `job_cancel`, `sessions list|activity|close` bleiben immer frei!
4. **Identische typisierte Aktionsprüfung für `mcp/project_tool.rs` UND `mcp/cli_tool.rs` (`mcp/project_action_guard.rs`, R2-E):**
   - **Eine gemeinsame Quelle** klassifiziert alle Projektaktionen aus `project_tool_args::Action` und `project_cli.rs` für beide Eingänge (MCP `project` und MCP `se project ...`; die 8 `view_*`-Sichtaktionen bleiben separat im Sicht-Routing `agent_route.rs`/`agent_tool.rs`):
     - Rein lesend / Hilfe: `List`, `Help`, `ProtectStatus`, `ProtectSystemList` → immer erlaubt.
     - Legitime Sync-Fortsetzung/Abgabe: `Status` (dokumentiert: kann unterbrochene Sync-Abgabe fortsetzen), `Start`, `Submit`, `Wait`, `Cache`, `Cleanup` (löscht niemals geschützte Einträge oder Systemeinträge) → erlaubt.
     - Schutz-/Pfadgeprüft vor Nebenwirkung (inkl. `project://` & `stdin`):
       - `Create` (inkl. `--protect` über MCP `se` verweigert) & `Join`: Überlappung mit lokal/systemweit geschützten Projekten (vor `create_dir_all`!) oder Control-Plane → **DENY**.
       - `Leave`: **projektbezogen** (nach Auflösung von Name/ID/Präfix!) — verweigert nur wenn **dieses** Zielprojekt geschützt ist oder `Unreadable`/`Broken` (sperrt kein ungeschütztes Projekt!).
       - `AddMember` (lokaler `member_folder`): Überlappung mit geschütztem Projekt oder Control-Plane → **DENY**.
       - `RemoveMember`, `Folders`, `Rules`: bei `GhostOnly`/`Strict` oder `Unreadable`/`Broken` über Agent-MCP **DENY** (kein Aufweichen von Arbeitsordnern/Regeln/Mitgliedern eines geschützten Projekts); ab `SeOnly` Control-Plane-Check auf alle Pfade!
       - `Resolve`: Control-Plane-Check ab `SeOnly` (legitime Sync-Konfliktlösung bleibt zulässig).
       - `Protect`, `ProtectSystem (add|remove)`, `ViewRun`: über MCP `se` **immer DENY** (Benutzerhoheit).
   - Für sonstige schreibende `se`-CLI-Unterbefehle (`se cp|mv|rm|mkdir|write|edit|replace|shell|exec`, inkl. `stdin`) in `mcp/cli_tool.rs`: prüft lokale/`project://`-Ziele durch denselben `ProjectGuard` + Control-Plane (`se shell`/`se exec` bei aktivem `GhostOnly`/`Strict`/`Unreadable` über das `se`-Tool abgelehnt mit Verweis auf die dedizierten MCP-Tools); echte Remote-Ziele und lesende Befehle (`se doctor`, `se share status`, `se ls`) bleiben frei!

### 2.6 Präzises, budgetbegrenztes Shell-Modell (`project/core/shell_scan.rs`, T1-10, R2-G)

OS-freier Kern (`ShellDialect::{Posix, PowerShell, Cmd}` und `fold_case: bool` als Daten):
- **`Argv` vs. Shell-String getrennt** (keine Shell-Normalisierung auf Unix-Literalnamen).
- **Festes Budget (fail-closed bei Überlauf):** Max. 512 Tokens, 64 Commands, 16 Verzeichnis-Zustände, 64 Vars → Überlauf = `ScanOutcome::Uncertain` → **DENY**.
- **Kontrollfluss-genaues Verzeichnis-Tracking (R2-G):**
  - `cd <d> && next`: `next` läuft nur bei Erfolg → `next` sieht nur `[<d>]` (keine Überblockade bei Wechsel zurück in freie Ordner!).
  - `cd <d>; next` (POSIX/PowerShell `;`, cmd `&`): `cd` kann fehlschlagen → `next` sieht konservativ `{old_dirs ∪ [<d>]}`!
  - `cd <d> || next`: `next` läuft nur bei Fehlschlag → `next` sieht `old_dirs`!
  - `pushd`/`popd` (Stack), Subshells `(...)` (isolierte Kopie), befehlslokales `-C`/`--chdir`/`--work-tree`/`--cwd` (wirkt nur für genau dieses eine Kommando inkl. mehrfacher `-C`-Verkettung).
- **Quoting, Variablen, Umleitungen, Datei-URLs, `run_workflow` & eingebettete Skripte:**
  - Angrenzende Quotes (`Creative''ToolsHub`), Inline-Zuweisungen, Expansion `~`/`$VAR`/`${VAR}`/`%VAR%`/`$env:VAR`, Umleitungen `>`/`>>`/`<>`/`1>`/`2>`/`&>`/`<`, angehängte Kurzoptionen (`-C/P`, `-f/P`, `-o/P`), `key=val`, `file://`.
  - Eingebettete Shells (`sh -c`, `bash -c`, `pwsh -c`, `cmd /c`) rekursiv im Budget geparst; Skripte (`python -c`, `node -e`, `perl -e`, `ruby -e`, `run_workflow.Script`) prüfen absolute Pfade via `masks::refers_to_any_path` **und** relative Pfadliterale gegen `cmd_dirs`; `run_workflow.ScriptPath` wird zusätzlich als Dateipfad geprüft!
  - **Archiv- & Transfer-Richtung (R2-G):** Lesequelle (`tar -cf /tmp/a.tar /arbeit`, `cp /arbeit/free.txt /tmp/x`) ≠ Schreib-/Extraktionsziel (`tar -xf in.tar -C /arbeit`, `unzip in.zip -d /arbeit`): Extraktion/Schreiben in Vorfahren von `P` → **DENY ab `SeOnly`**; rekursives Archivieren/Suchen über Vorfahren (`tar -cf ... /arbeit`, `find`/`rg`/`grep -r`/`ls -R`/`tree`) → **DENY nur in `Strict`**; nicht-rekursive Abfragen (`ls /arbeit`, `df -h /`) & freie Ziele (`N`, `adb`, `/tmp/*.log`, `git commit -m "... P ..."`) bleiben frei!
- **Glob-Schnittmenge (`glob_could_overlap`):** statische Präfix-Linkauflösung + Schnittmenge mit festem Suffix nach Wildcard (`Creative*/src/a` trifft `P = /arbeit/CreativeToolsHub` → **DENY**).
- **Zentrale `se`-Admin-Klassifikation (T1-15, R2-F):** eine Funktion `se_admin_refusal` für `se hook`, `mcp/shell_tool_guard.rs` und `mcp/cli_tool.rs` — erhält alle bisherigen Regeln (`masks` außer `list`/`status`/`--help`, `elevated`, `hook`, `plugin uninstall|retire-installation`, `project view-run`, Optionen, `.exe` case-insensitive, Leseausnahmen) **und** schließt die neuen Schutzverwaltungsbefehle `project protect` sowie `project protect-system` (außer `list`/`--help`; `project protect-status` bleibt frei) ausdrücklich ein!
- **Ehrliche Grenze:** Statische Analyse deckt konkrete/relative/gequotete/variablenexpandierte/Glob-Pfade und unaufgelöste relevante Ziele (fail-closed) ab, leistet aber keine Vollständigkeitszusage gegen dynamische Laufzeit-Konstruktion in beliebigen Programmen.

### 2.7 3-Provider-Vertrag (`Claude`, `Codex`, `Agy`), `PreSkillShellCommand` & MCP-Herkunft (T1-11, T1-12, T1-13, R2-D, R2-H)

1. **Verifizierter AGY-Vertrag ([`docs/refs/agy-hooks-contract-2026-12-14.md`](../../refs/agy-hooks-contract-2026-12-14.md)):**
   - Einmalige Normalisierung in `HookCall::parse(host, &Value)` vor Routing (`EventKind::{PreToolUse, PreSkillShell, PostToolUse, Stop, SubagentStop, Other}`).
   - **Pro-Host-Ausgabe & Fallback bei defektem Input (R2-H):**
     - `Claude`/`Codex`: bestehende `hookSpecificOutput`-/`decision: block`-/`{}`-Verträge 100 % unverändert; `PreSkillShellCommand` verweigert per stderr + Exit 2 (außerhalb geschützter Projekte erlaubt; bei Masken global blockiert).
     - `Agy`: `PreToolUse` → `{"decision":"allow"}` oder `{"decision":"deny","reason":"..."}` + **Exit 0** (auch bei unlesbarem/kaputtem Input wenn `is_enforcing()`, da Nicht-Null-Exit bei AGY User-/Workspace-Hooks fail-open wäre!); `PostToolUse` → `{}` + Exit 0 (kein Claude-Job-Wait, kein Erfolg bei nicht-leerem `error`); `Stop` → `terminationReason` (`USER_CANCELED`/`ERROR`/`MAX_*`/`TERMINAL_*`/`INJECTED_RESPONSE`) + `continuationActive` vor Markenverbrauch, provider-isolierter Session-Key `agy:<id>`, Antwort `{"decision":"allow"}` bzw. `{"decision":"continue","reason":"..."}` + Exit 0; sonstige Events → `{}` + Exit 0.
   - **AGY `cwd`-Regel:** primär `Cwd`/`cwd`/`workdir` (relativ ab `input.cwd`); sekundär `input.cwd`; fehlt `input.cwd`, konservativ alle `workspacePaths` prüfen (nie blind `workspacePaths[0]` oder Hook-Prozess-`cwd`!); fehlen beide bei aktivem Schutz → fail-closed DENY.
   - **Unbelegbare lokale Host-Fortsetzungen ab `SeOnly` (R2-D):** AGY `send_command_input` (`Input`/`input`/`CommandLine`), AGY `manage_task` (`Action == "send_input"` mit nicht-leerem `Input`; `list`/`status`/`kill` frei!), Codex `write_stdin` (nicht-leere `chars`) sind **Host**-Shell-Eingaben (keine SE-Werkzeuge!) — für sie gilt **bereits ab `SeOnly`** (also in `SeOnly`, `GhostOnly`, `Strict`, `Unreadable` und `Broken`) derselbe Projekt- und Steuerdateischutz wie für den ersten Host-Shell-Aufruf! Da der Hook das aktuelle Arbeitsverzeichnis der fremden laufenden Host-Shell nicht belegen kann (Agenten-`cwd` beweist kein fremdes Task-`cwd`), werden nicht-leere ausführbare Host-Fortsetzungen ohne belegten freien Prozesskontext ab `SeOnly` gezielt verweigert; Status, Abbruch, leere Eingaben, neue prüfbare Einmal-Shell-Aufrufe außerhalb geschützter Projekte sowie alle konfigurierten MCP-Tools bleiben 100 % frei!
2. **Saubere Trennung „MCP im Projekthook erlaubt“ vs. „eindeutiger SE-Server für Masken“ (T1-13, R2-H):**
   - Projektschutz-Hook: alle konfigurierten MCP-Tools (`mcp__*`, AGY `mcp_*`, `call_mcp_tool`, Ressourcen) → **immer ohne Veto**, auch unter `Strict`/`Unreadable`/`Broken`.
   - Danach unveränderter Masken-Lockdown (`Off`/`Rules`/`Unknown`) + klassische Notizen.
   - `se_tool(HookHost::Agy, call)` akzeptiert für Masken/Notizen **ausschließlich strukturell eindeutige** Formen gegen den vollständigen autoritativen Katalog `catalog::ALL_TOOL_NAMES` (alle 32 Tools, per Unit-Test gegen `catalog::tools()` geprüft!):
     - `call_mcp_tool` mit `ServerName ∈ ["smart-explorer", "smart_explorer"]`, `ToolName ∈ ALL_TOOL_NAMES` und `Arguments.is_object()` (übergibt die echten `Arguments`!),
     - `mcp__smart-explorer__<tool>` / `mcp__smart_explorer__<tool>` (Doppel-Unterstrich, `<tool> ∈ ALL_TOOL_NAMES`).
     - **Jeder Einzel-Unterstrich-Name (`mcp_...`, auch `mcp_smart-explorer_...`)** gilt im Masken-Lockdown mangels eindeutiger Trennung als fremdes MCP-Tool (kein Trust-Bypass im Masken-Lockdown, kein Projektveto im Projekthook!).
   - `AGY_SAFE` (für Masken-`Unknown`): ausschließlich `["ask_question", "update_steps"]`.
3. **Hook-Installation & ehrliche Profil-Diagnose (T1-01, R2-H):**
   - `hook_install_agy.rs`: generiert `hooks.json` (gruppierte `PreToolUse`/`PostToolUse`, flaches `Stop`, stabiler Pfad über `hook_program`, Quoting über `sh_quote`/`cmd_quote` aus `hook_install.rs`).
   - `se plugin config agy-hooks` + idempotentes `se plugin install|uninstall agy [--path <hooks.json>]` (Standardpfad: belegtes `$HOME/.gemini/config/hooks.json`, kein erfundenes `AGY_HOME`; erhält fremde Einträge, erkennt `"enabled": false`).
   - `se project protect-status [--json]` weist getrennt aus: `local_mode`, `system_mode`, `effective_mode`, `binding_conflict`, `hook_program` (inkl. Vertrauensprüfung), und je Host getrennt `profile_hook` (bei Claude inkl. separater `skill_shell_hook`-Ausweisung vs. Managed Drop-in `managed-settings.d/90-smart-explorer.json`), `managed_hook` sowie ehrlichen Hinweis auf isolierte Sitzungs-Homes / fehlende Abdeckung. Bestehendes Masken-Drop-in `90-smart-explorer.json` wird für reinen Projektschutz nicht verändert.

---

## 3. Dateibudget-, Schnittstellen- & Plattformplan (T1-15, T1-18, R2-I, R2-J)

Jede neue oder wesentlich bearbeitete `.rs`-Datei bleibt `< 500` Zeilen und `< 50 KiB`:
- `share/os/linux_os/exec.rs` (499 Z.), `share/os/windows/exec.rs` (471 Z.), `mcp/server.rs` (498 Z.): **0 Nettozeilen**.
- `project/os/shared/members.rs` (499 Z.): vor jeder Änderung `refuse_taken` + Überlappungsprüfung in `members_protect.rs` extrahieren (`members.rs` schrumpft `< 485` Z.).
- `mcp/jobs.rs` (476 Z.) & `mcp/shell_registry.rs` (469 Z.): `JobScope`, `PortOrigin`, `PortExecState` & Session-Guard-Logik in neues Modul `mcp/shell_protect.rs` auslagern (beide `< 490` Z.).
- `hook_elevate.rs:12`: `pub(in crate::cli) fn run_elevated_program` + `hook.rs`: `pub(in crate::cli) mod hook_elevate;` (direkt erreichbar aus `project_protect_cli.rs`!).
- `mcp/catalog.rs`: `pub(in crate::cli) const ALL_TOOL_NAMES: &[&str]` (alle 32 Tools, getestet gegen `tools()`).
- `hook_paths_tests.rs` (497), `hook_project_tests.rs` (477), `hook_managed_tests.rs` (474): 0 neue Tests dort; alle neuen Tests in eigene `< 500`-Zeilen-Testdateien.
- `share/os/android/exec.rs` & `project/os/linux_os.rs`: strikte `#[cfg(target_os = "linux")]` / `#[cfg(not(target_os = "android"))]` Trennung.
- Hilfetexte (`mcp/project_tool.rs::DESCRIPTION`, `mcp/shell_tool.rs::DESCRIPTION`, `docs/AI_AGENT_PLUGIN.md`) aktualisieren; bestehende `Off`-Ausgabeformate bleiben unverändert.

---

## 4. Meilensteinplan (`M1` bis `M6`) & Nachweismatrix

### M1 — Engine-Fundament (`native/crates/engine/`)
- `masks/os/shared/guarded.rs` + `masks/mod.rs`: `refers_to_any_path`, `installation_paths`, `host_managed_dirs` exportieren; `resolve_existing`/`guarded_overlap` auf `path_id` delegieren (`HOST_SETTING_TAILS` unverändert!).
- `share/mod.rs`, `share/os/linux_os/{exec.rs, exec_binary_copy.rs}`, `share/os/windows/{exec.rs, exec_account_files.rs, exec_account_security.rs}`: `pub(crate)`-Brücke (0 neue Zeilen in `exec.rs`), Linux `read_strict_trusted_below`/`remove_strict_trusted_file`/`lock_root_file`, Windows `trusted_dacl`/`trusted_dir_strict`/`read_strict_trusted`/`remove_strict_trusted`/`lock_strict_trusted`.
- `project/core/{types.rs, protect.rs (NEU), shell_scan.rs (NEU)}`: `ProjectProtection`, `ProjectRecord.protection` + `structural_eq`, `ProtectedProjectsDoc` (inkl. `canonical_root`, `project_id`, `owner_account`, Bindungs-Fingerprint), `AccessReach`, `HOST_HOOK_CONFIG_TAILS`, `glob_could_overlap`, OS-freier Dialekt-/Budget-Shell-Scanner + `se_admin_refusal`.
- `project/os/shared/{path_id.rs (NEU), protect.rs (NEU), store.rs, agent.rs, members_protect.rs (NEU), members.rs, members_join.rs, backend.rs, service.rs}` + `project/os/{linux_os.rs, windows.rs}` + `project/mod.rs`: einheitliches `path_id` (auch in `store.rs`), `ProtectionSnapshot`, `control_planes`, `shell_refusal`, serialisierte Registry-Operationen mit Bindungs-Re-Check unter Lock, `agent.rs::check_record` via `structural_eq`, Vorab-Überlappungsprüfung vor `create_dir_all`, zweite Schranke in `ProjectViewBackend::writable`, Struct-Literale in `engine`/`gui`/`mobile`/`cli`.

### M2 — 3-Provider-Hook (`HookHost::Agy`), `HookCall`, Konsolidierung & AGY-Installer (`native/crates/cli/`)
- `mcp/catalog.rs`: `ALL_TOOL_NAMES` (alle 32 Tools + Test).
- `mcp/mask_layer_guard.rs`: `effective` auf `path_id` delegieren.
- `hook_policy.rs`, `hook_paths_resolve.rs`, `hook_paths.rs`, `hook_project_places.rs`, `hook_elevate.rs`, `hook.rs`: `HookHost::Agy`, `HookCall::parse`, `EventKind::PreSkillShell`, eindeutiges AGY `se_tool`, `AGY_SAFE`, ein Patch-Parser `patch_raw_paths`, `path_id`-Adapter, zweistufige Pipeline + Host-Fallback bei defektem Input, strikte AGY-Protojson-Ausgaben, erreichbares `hook_elevate::run_elevated_program`.
- `hook_install.rs`, `hook_install_agy.rs` *(NEU)*, `plugin/{config.rs, mod.rs}`: `agy_hooks`, `se plugin config agy-hooks`, idempotentes `se plugin install|uninstall agy [--path ...]`.

### M3 — Projektschutz im Hook (`hook_project_protect.rs (NEU)`, `hook_project.rs`, `hook_project_stop.rs`)
- Projektschutz-Entscheidung für `PreToolUse` & `PreSkillShell` (MCP-Tools stets ohne Veto; `Unreadable`/`Broken` fail-closed inkl. Host-Lesen; Control-Plane ab `SeOnly`; Host-Writes, Host-Shells, `PreSkillShell`, `run_workflow` inkl. `ScriptPath`+`Script`, unbelegbare Host-Fortsetzungen `send_command_input`/`manage_task(send_input)`/`write_stdin`; Host-Lesen/rekursive Elternsuche nur in `Strict`; normale Shells außerhalb frei).
- AGY `PostToolUse` (respektiert `error`, kein Claude-Job-Wait) und `Stop` (`terminationReason` + `continuationActive` vor Markenverbrauch, Namespace `agy:<id>`).

### M4 — Durchgängige serverseitige `se mcp`-Schutzschicht (`native/crates/cli/src/cli/mcp/`)
- `project_guard.rs`, `project_action_guard.rs` *(NEU)*, `shell_protect.rs` *(NEU)*: `AccessReach`, `MergeAuthority` (Konto + ID + Wurzel + Lease + Generation), einheitlicher Aktionsguard für `project_tool.rs` und `cli_tool.rs`, `PortOrigin`/`PortExecState`/`JobScope`.
- `transfer_tools.rs`, `replace_tool.rs`, `replace_tool_run.rs`, `replace_tool_journal.rs`, `patch_tool.rs`, `file_tools.rs`, `file_write.rs`: Vorprüfung + Worker-Re-Bindung mit frischem `ProjectGuard` vor Eingriff/Quellentfernung.
- `agent_tool.rs`, `project_tool.rs`, `shell_registry.rs`, `exec_session_job.rs`, `shell_tool.rs`, `shell_tool_guard.rs`, `shell_tool_local.rs`, `exec_tool.rs`, `sessions_tool.rs`, `jobs.rs`, `job_view.rs`, `cli_tool.rs`.

### M5 — CLI-Verwaltung, Status-Diagnose & Elevated-Helfer (`native/crates/cli/`)
- `project_protect_cli.rs` *(NEU)*, `project_cli.rs`, `project_cli_output.rs`, `elevated.rs`: `se project protect`, `se project protect-system list|add|remove`, `se project protect-status`, `se elevated project-protect` (interaktive Desktop-/Terminal-Bestätigung über Aktion + alte Bindung + Zielzustand, im nicht-interaktiven Headless-Pfad nur mit vollständiger Auftragsfreigabe `--confirm-change <sha256-16(action || old_binding || target_binding)>`, separater Altwert-Re-Check unter Lock, ehrlicher `partial`/`unverified_after_write`-Status, pro-Host-Diagnose).

### M6 — Eine eingecheckte Remote-Suite, Abdeckungsmatrix, Doku, Tor 2 & Release (R2-J)

**Genau eine eingecheckte Task-Suite:** `native/test-project-protect-task.py` + `.github/workflows/project-protect-task.yml` (gebunden an exakten `candidate_sha`, Job-Timeout >= 60 min):
- **Job `linux` (`ubuntu-24.04`, mit `fuse3` + `bubblewrap` wie `agent-views-task.yml`):** `test-register.py`, `rustfmt --check`, Größenregel (`< 500` Z. / `< 50 KiB`), `clippy` auf geänderten Crates, alle `project_protect_task_*`-Tests (expliziter Nachweis pro gefordertem Test- und Rechtefall statt bloßem Gesamtzähler, kein stilles Überspringen!), die direkt betroffenen Bestandsmodule (Masken, Project Sync, Agentensichten, Hooks, MCP-Guards), GUI-/Mobile-Compile-Check, plus expliziter `#[ignore = "requires root; Suite project-protect-task"]`-Lauf für den echten `uid == 0`-Trust-Check in einem isolierten `$RUNNER_TEMP`-Pfad (nie `/etc`).
- **Job `windows` (`windows-2025`):** alle `project_protect_task_*`-Tests + betroffene Bestandsmodule + expliziter `#[ignore = "requires Windows admin; Suite project-protect-task"]`-Lauf für echte Windows-DACL-/Junction-/Lock-Negativtests in `$RUNNER_TEMP` (nie produktives `%ProgramData%`).
- **Job `android` (`ubuntu-24.04`):** Android-NDK-Compile-Check des Android-Crate/Bridge (wie `project-sync-task.yml`).

**Verbindliche Abdeckungsmatrix (alle T1-01..T1-18 & R2-A..R2-J):**

| Gruppe | Testdatei (`< 500` Z.) | Abgedeckte Fälle (Positiv, Negativ & Gegenproben) |
|---|---|---|
| Bindung, Lock, Bestätigung & Status (T1-01, T1-08, R2-A, R2-F) | `cli/project_protect_cli_tests.rs`, `engine/project/os/shared/protect_os_tests.rs` | Aktivierung; getrennte Host-Diagnose (`claude` Plugin vs. `90-smart-explorer.json`, `codex`, `agy` inkl. `enabled: false`, Fremdeinträge, Re-Install, Uninstall); unvollständiges Setup / Teilpublikation / Rücklesefehler != OK; parallele Registry-Änderungen an verschiedenen Wurzeln (kein Verlust); parallele Änderung derselben Bindung bei gleichem Modus (Altwert-Check unter Lock lehnt ab!); Zustimmung für Ziel A bei identischem Ausgangszustand gilt nicht für Ziel B (`--confirm-change`-Bindung an Aktion + Altwert + Zielzustand; bloßer Altwert-Fingerprint headless abgelehnt!); `se_admin_refusal` blockiert `se project protect` & `se project protect-system` (außer `list`/`--help`); beschädigte Registry nie überschrieben; Merge mit gleicher Wurzel + fremder ID/fremdem Konto/ungebundenem Systemeintrag abgelehnt; gültige Konto+ID-Sicht erlaubt; klassischer `Off`-Merge erhalten; Moduswechsel `Off ↔ GhostOnly ↔ Strict` erhält offene & getrennte Ghost-/Snapshot-Sichten inkl. `resume`, `view_merge` & Konflikt. |
| OS-Vertrauenskette (T1-06, R2-F, R2-J) | `engine/project/os/shared/protect_os_tests.rs` | Linux (abgegrenzter Testanker + isolierter Root-Lauf in CI): reguläre Datei OK, FIFO (`O_NONBLOCK` hängt nicht), Symlink, Hardlink `nlink=2`, `0o664`, fremde UID, manipulierter Elternordner bei fehlendem Blatt → `Unreadable`, Übergröße `> 1 MiB`, fehlendes Blatt bei sauberem Elternordner → `Absent`. Windows (`windows-2025`): `CONFIG_SDDL` OK; Admin-Owner + schreibbare DACL (`Everyone:F`/`Users:M`), ungeschützte/vererbte DACL, abweichende ACE-Form, unsichere Lock-Datei, Reparse-Point, manipuliertes Verzeichnis ohne Blatt → `Unreadable` (ohne Sanierung!). |
| Control-Plane & `Off`-Erhalt (T1-02, T1-16, R2-B) | `cli/hook_project_protect_tests.rs`, `cli/mcp/mcp_protect_tests.rs` | Reale Quellen (`CLAUDE_CONFIG_DIR` frei benannt, `CODEX_HOME`, `.claude.json`, `.codex/requirements.toml`, `%ProgramFiles%\ClaudeCode`, `%ProgramData%\OpenAI\Codex`, AGY `~/.gemini/config/hooks.json`, Systemliste + Ordner, `<AD>/projects`, `<AD>/agent-views`, SE-Install/Launcher) ab `SeOnly` bei Masken=`Off` über Host, SE-Dateitools, Shell & Merge geschützt; Gegenproben: normale Profildateien, Skills, AGY-`brain/`, `HOST_SETTING_TAILS`/`Off`-Baselines unverändert. |
| Reichweite, Worker-Re-Bindung, Sessions & Parität (T1-03..05, R2-C..E) | `cli/mcp/mcp_protect_tests.rs` | `remove`/`move`/`replace`/`replace undo` auf Elternordner; `copy`/`move` mit `keep-both`, `update`, Ordnerziel & Worker-Re-Check inkl. gebundener Elternverzeichnis-Identität (`ConfinedDirectory`: Austausch des Elternverzeichnisses trotz identischem Pfad bricht ab; Quellentfernung erneut geprüft; unverändertes freies Geschwister unter `/arbeit` erlaubt); `apply_patch` atomar; lokale `project://` fail-closed + zweite Schranke in `backend.rs`; identische gesperrte & erlaubte Projektaktionen über MCP `project` UND MCP `se project ...` (`leave` projektbezogen, `create`/`join`/`add_member`/`remove_member`/`folders`/`rules`/`resolve`/`status`/`list`, `stdin`, `se rm`/`se cp`/`se shell`); Port-gebundene Session-Prüfung (tatsächlich ausgewählter Port, `request.cwd` relativ zum verifizierten Stand, Umgebung & `stdin` unter `port.exec_lock` bis Ergebnisübernahme; gleichnamige Neueröffnung, noch öffnende Sitzung, konkurrierende Aufträge, `attachable: true`, `AttachedExternal`, `env_tainted`, Fehler ohne `cwd`, Sicht-/Policy-Wechsel, vor Aktivierung gestarteter Job); `job_input` vs. `eof`/Remote/Ghost; echte Fremdgeräte unberührt. |
| Pfadidentität, Shell-Dialekte & Resolver-Reuse (T1-09, T1-10, R2-G, R2-I) | `engine/project/core/{protect_tests.rs, shell_scan_tests.rs}`, `engine/project/os/shared/path_id_tests.rs` | Alle Tor-1-Abnahmefälle: relatives `L`, neues Kind `L/neu.rs`, Dangling-Link in `P`, `L` als `cwd`/`workdir`, `cd /arbeit && rm P/a`, `cd /tmp; ...` (Fehlschlag-Fallback) vs. `cd /tmp && ...` (Erfolgs-Freigabe), `Creative''ToolsHub`, Glob `Creative*/src/a`, befehlslokales `-C`, Umleitung `>/P/a`, `tar -xf` vs. `tar -cf`, `python -c` relativ/absolut, `run_workflow` (`ScriptPath` + `Script`), `rm -rf /arbeit`, Strict rekursiv `rg x /arbeit`, Budget-Überlauf fail-closed; Gegenfälle: `N`, freies `cwd` nach `-C`, `ls /arbeit`, `df -h /`, `adb`, `/tmp/*.log`, `git commit -m "... P ..."`, Windows `\\?\`/UNC/Case/Junction; gleicher Pfadfall mit Masken- vs. Projektschutz-Adapter über `path_id`. |
| 3 Provider, 5 WorkStates, MCP-Allow & Masken-Trennung (T1-07, T1-11..13, R2-H, R2-J) | `cli/hook_agy_tests.rs`, `cli/hook_project_protect_tests.rs` | Alle 4 Modi × alle 5 `WorkState`s (`Idle`, `Active`, `Submitting`, `Submitted`, `Conflicts`) vor & nach Stop/`wait`; `Unreadable`/`Broken` blockiert inkl. Host-Lesen & defektem Input (AGY `deny` Exit 0, Claude/Codex `deny`); defekter `WorkState` bei `Off` unverändert; `PreSkillShellCommand` (Projekt vs. frei vs. Masken); unbelegbare Host-Fortsetzungen (`send_command_input`, `manage_task(send_input)`, Codex `write_stdin`) bereits bei ausschließlich `SeOnly` + Masken-`Off` gezielt verweigert vs. Abfragen (`list`/`status`/`kill`), leere Eingaben & nachgewiesen freie Einmal-Shells erlaubt; alle konfigurierten MCPs (Claude/Codex/AGY) ohne Projektveto auch in `Strict`/`Unreadable`; Masken-Lockdown unverändert (`Off`/`Rules`/`Unknown`, AGY-Einzel-Unterstrich als fremd, `call_mcp_tool` mit echten `Arguments`, `AGY_SAFE`); `catalog::ALL_TOOL_NAMES == catalog::tools()`; Claude-/Codex-Regressionen (`SubagentStop`, Job-Post, stiller Stop, Codex `{}`, `notebook_path`, `cmd/workdir`, `argv`, alle 4 Patch-Header); getrennte Konten / isoliertes `HOME`. |

**Ausführungsreihenfolge (`AGENTS.md`):**
1. **Tor 1 (Re-Review Revision 3):** Freigabe durch unabhängigen Prüf-Agenten einholen.
2. **Umsetzung (`M1` → `M6`):** Implementierung inkl. `docs/AI_AGENT_PLUGIN.md`, `docs/tests/register.tsv`, `native/test-project-protect-task.py`, `.github/workflows/project-protect-task.yml`, Root-`graphify`-Refresh.
3. **Lokale Compile-Vorprüfung (explizite `AGENTS.md`-Ausnahme 2026-11-28, kein lokales Funktions-Gate!):**
   - `CARGO_TARGET_DIR=/var/tmp/se-local-check nice -n 15 ionice -c3 cargo check --manifest-path native/Cargo.toml --workspace --exclude smart_explorer_android --all-targets`
   - `CARGO_TARGET_DIR=/var/tmp/se-local-win nice -n 15 ionice -c3 cargo check --manifest-path native/Cargo.toml --target x86_64-pc-windows-gnu --workspace --exclude smart_explorer_android --all-targets`
   - `python3 native/test-register.py`, `wc -l -c`.
4. **Tor 2 (Code-/Diff-Review):** Unabhängige Vieraugenprüfung auf Code, Diff, Dateibudgets (`< 500` Z. / `< 50 KiB`), OS-freies `core/` und Abdeckungsmatrix; alle berechtigten Befunde schließen.
5. **Remote-CI & einmaliges Remote-Release:** Commit + Push auf `origin main`, einmaliger Lauf von `.github/workflows/project-protect-task.yml` für den exakten SHA, danach einmaliger Dispatch von `.github/workflows/release.yml` (`source_sha=<main SHA>`, `dry_run=false`, Statusabfrage höchstens alle 30 Minuten).
