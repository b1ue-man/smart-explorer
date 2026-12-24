# Smart Explorer — Organisations-, Department- und Wellenplan der Vollreview

Stand: 2026-12-24 · Basis-Release: `v0.5.231` (Commit `45209f42`)  
Verbindliche Prüfrubrik: `docs/plaene/2026-12-24-vollreview/review-parameter.md`

---

## 1. Bestandsumfang der Codebase (Faktenbasis v0.5.231)

| Bereich | Dateien | Codezeilen | Rolle |
|---|---:|---:|---|
| `native/crates/core` | 134 | 24.007 | Basis-Typen, `local_access`, `creds`, `cryptomator`, `host`, `ports` |
| `native/crates/storage` | 421 | 84.534 | `vfs`, `agent_proto`, `analytics`, `ftp`, `scanner`, `rscan`, `cloud`, `source_media`, `apptrash`, `host_trash`, `filter`, `android_fs` |
| `native/crates/transfer` | 671 | 151.993 | `bisync`, `transfer`, `sftp`, `copy`, `agent`, `smb`, `syncjobs`, `sync`, `watch`, `zipfs` |
| `native/crates/engine` | 2.943 | 666.411 | `share`, `screen`, `daemon`, `mount`, `project`, `vault`, `gdrive`, `login`, `rdp`, `masks`, `quickshare`, `mcp_launcher`, `updater`, `webdav`, `remote_window`, `partner`, `apps`, `textview`, `elevate`, `connect`, `net`, `folder_index`, `autostart`, `http_resume`, `keep_awake`, `notify_desktop` |
| `native/crates/gui` | 701 | 157.816 | `app` (egui Desktop-GUI), `desktop` (se Desktop/Launcher), `virtual_clipboard`, `shell_*`, `dragout`, `icons` |
| `native/crates/cli` | 399 | 104.117 | `se` CLI, `cli/mcp` (MCP-Server), `cli/shell_session`, `cli/plugin`, `cli/share`, `cli/screen`, `cli/vault`, `cli/hook*` |
| `native/crates/mobile` + `native/android-bridge` | 165 | 36.117 | Android-Rust-Fassade & JNI-Bibliothek |
| `native/src` + `native/mcp-http-bridge` + `native/explorer-command` | 36 | 9.484 | Binaries, Fassade, Multi-Session-MCP-HTTP-Bridge, Windows-Kontextmenü-DLL |
| `native/(root)` + `native/tests` + `native/rdt_task` + `install-linux.sh` + `.github/` | 170 | 64.294 | Installer (`installer.nsi`, `install-linux.sh`, Login-Service-Skripte), Release-/Task-Skripte, Integrationstests, CI-Workflows |
| `android/` | 489 | 85.912 | Android Kotlin/Compose App (`ui`, `launcher`, `api`, `screen`, `system`, `service`, `core`, `update`, `widget`, `prefs`, `work`) |
| `share-server/` + `se-agent/` | 87 | 19.487 | Signalisierungs-/Relay-/Adressdienst-Server und Remote-SSH-Agent |
| **Gesamt** | **6.216** | **1.403.772** | **Vollständige Abdeckung über alle 4 Departments** |

---

## 2. Organisations- und Department-Architektur

Um bei 1,4 Mio. Zeilen Code weder Qualitätsabstriche noch Koordinations- oder RAM-Konflikte zu riskieren, wird die Arbeit unter **1 zentralen Programmleitung** in **4 spezialisierte Fach-Departments** plus **1 querschnittliches Verifikations-Gate** gegliedert (alle organisatorisch im Projekt-Department `smart-explorer`, keine verwaisten globalen Telefonbuch-Abteilungen):

1. **Programmleitung (Gesamtmanager)**: `agy` / `gemini-4-neon` (`xhigh`)
   - Verantwortet Parameter-Charta, Wellen-Orchestrierung, Konfliktfreiheit der Dateigrenzen, Triage-Endentscheidung, Integration, lokale `cargo check`-Vorprüfungen (gemäß `AGENTS.md`-Ausnahme), Remote-Task-Suite und terminalen Remote-Release.
2. **Department 1 — Core, Storage, Transfer & Sync-Integrität**
   - Zuständig für `native/crates/core`, `native/crates/storage`, `native/crates/transfer`, `se-agent`.
   - Kernziele: Dateisystem-/Confinement-Sicherheit, Kryptografie/Geheimnisse, Atomarität/Reversibilität bei Sync & Transfer, Protokoll-Backends (FTP, SFTP, SMB, ZipFS), Zero-Error-Toleranz.
3. **Department 2 — Engine, P2P-Share, Netzwerk, Dienste & Share-Server**
   - Zuständig für `native/crates/engine`, `share-server`, `vendor/SMART_EXPLORER_*.md`.
   - Kernziele: P2P-/QUIC-/UDP-/TCP-Sicherheit und -Stabilität, Daemon/IPC, Mounts (Dokany/FUSE), Tresore, Screen-Host/Viewer-Pipeline, Login/RDP/Elevate, Project Sync, Partner-Setups, Maskenlisten, Quick Share, Updater/Autostart, Share-Server-Härtung.
4. **Department 3 — Oberflächen-Parität, CLI, MCP, Mobile-Bridge & Packaging**
   - Zuständig für `native/crates/cli`, `native/mcp-http-bridge`, `native/src`, `native/crates/mobile`, `native/android-bridge`, Android-Runtime (`core`, `api`, `service`, `system`, `work`, `screen`, `update`, `prefs`, `widget`), Installer/Updater-Skripte (`installer.nsi`, `install-linux.sh`, `install-login-service.*`, `native/publish-*`), `docs/oberflaechen/`.
   - Kernziele: Lückenlose Parität zwischen Desktop-GUI, CLI, MCP und Android, Plug-and-Play-Out-of-the-Box-Betrieb, Multi-Session-MCP-Isolation, Update- & Installations-Kompatibilität.
5. **Department 4 — Plattform-GUI-Design & GUI-Codequalität (Windows, Linux, Android)**
   - **Design-Einheiten (strikt `codex` / `gpt-6.3-astra`, `xhigh`; `agy` ausgeschlossen)**:
     - **4A Windows-GUI-Designer**: Windows-11/Fluent-Ergonomie, `app.manifest` Per-Monitor DPI v2, Skalierungen 100 %–250 %, Multi-Monitor, Snap-Layouts, Fenstergrößen/Clamping, Menü- & Hauptfensterstruktur, `explorer-command`, Desktop-Shell.
     - **4B Linux-GUI-Designer**: GNOME/KDE HIG, Wayland Fractional Scaling (125 %–200 %), X11 Mixed-DPI, Tiling-WMs, enge Viewports, Fenstergrößen/Clamping, Menü- & Hauptfensterstruktur, XDG/Desktop-Integration.
     - **4C Android-GUI-Designer**: Material 3 Adaptive Layouts (`Compact`/`Medium`/`Expanded`, Tablets/Foldables/Landscape), Edge-to-Edge WindowInsets, Schriftgrößen 85 %–200 %, Touch-Targets ≥ 48dp, Navigation/Menü-/Dialogstruktur.
   - **Code-Struktur- & Operations-Einheit (4D, `agy` / `gemini-4-carbon`, `high`)**:
     - Rein technische Code-Review von `native/crates/gui/src/` (State-Lifecycle, Concurrency, Fehlerhandling, `unwrap`/`unsafe`, Virtual Clipboard, Dragout, Screen-Decode-Guard — ausdrücklich kein visuelles Design).
6. **Querschnitts-Gate — Unabhängige Befund-Verifikation (Anti-Overreporting)**
   - **Modell**: `agy` / `gemini-4-neon` (`xhigh` / `high`).
   - **Regel**: Jeder Befundbericht eines `gpt-6.3-astra`-Reviewers wird vor Übernahme in den Maßnahmenplan Punkt für Punkt am realen Quelltext gegengecheckt (`BESTÄTIGT` / `ABGESTUFT` / `WIDERLEGT` / `BEWUSSTE_GRENZE`).

---

## 3. Verbindliche Modell-Governance

| Aufgabe | Provider / Modell | Effort | Zulässigkeit |
|---|---|---|---|
| Gesamtmanager / Koordination | `agy` / `gemini-4-neon` | `xhigh` | Aktiv |
| Tiefen-Reviews (Security, Parität, Edge-Cases, große Subsysteme) | `codex` / `gpt-6.3-astra` | `xhigh` | Pflicht-Gegencheck durch `gemini-4-neon` |
| Tiefen-Reviews (Struktur, Transfer/Sync, Daemon/Storage-Services, Mobile/GUI-Code) | `agy` / `gemini-4-carbon` | `high` (Maximum von Carbon) | Unabhängige Zweitfamilie |
| Befund-Gegencheck für alle Astra-Berichte | `agy` / `gemini-4-neon` | `xhigh` / `high` | Pflicht-Gate gegen Overreporting |
| GUI-Design-Review, Design-Konzept & GUI-Design-Umsetzung (Win/Linux/Android) | **Exklusiv** `codex` / `gpt-6.3-astra` | `xhigh` / `high` | **`agy` strikt ausgeschlossen** |
| Komplexe Code-Umsetzungen (Core/Engine/Sync/Security/Architektur) | `agy` / `gemini-4-carbon` (`high`) oder `codex` / `gpt-6.3-astra` (`xhigh`) | `high` / `xhigh` | Carbon nur für komplexe Umsetzungen |
| Standard-Code-Umsetzungen (kleine Fixes, Parität, Tests, Doku) | `agy` / `gemini-4-neon` (`high`) oder `codex` / `gpt-6.3-astra` (`high`) | `high` | Kein Carbon-Verbrauch für einfache Fixes |

---

## 4. Phasen- und Wellenplan (Concurrency-Limit: max. 7 direkte Subagenten)

### Phase 0 — Parameter & Organisation (abgeschlossen vor Review-Start)
- `review-parameter.md` und `organisationsplan.md` erstellt.
- Programmmanager-Rolle und Live-Status aktiviert.

### Phase 1 — Review-Welle R1 (6 parallele Subagenten)
| ID | Department | Modell / Effort | Zugewiesener Lese-Scope | Ausgabedatei |
|---|---|---|---|---|
| `R1-1` | Dept 1A (Core & Storage) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/crates/core/src/`, `native/crates/storage/src/`, `se-agent/src/` | `befunde/R1-1-core-storage-astra.md` |
| `R1-2` | Dept 1B (Transfer & Sync) | `agy` / `gemini-4-carbon` (`high`) | `native/crates/transfer/src/` | `befunde/R1-2-transfer-sync-carbon.md` |
| `R1-3` | Dept 3A (CLI, MCP & Parität) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/crates/cli/src/`, `native/mcp-http-bridge/`, `native/src/`, `docs/oberflaechen/` | `befunde/R1-3-cli-mcp-parity-astra.md` |
| `R1-4` | Dept 4A (Windows-GUI-Designer) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/app.manifest`, `native/crates/gui/src/lib.rs`, `native/crates/gui/src/app/core/`, `native/crates/gui/src/app/os/windows/`, `native/crates/gui/src/desktop/`, `native/explorer-command/` | `befunde/R1-4-gui-design-windows-astra.md` |
| `R1-5` | Dept 4B (Linux-GUI-Designer) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/crates/gui/src/lib.rs`, `native/crates/gui/src/app/core/`, `native/crates/gui/src/app/os/linux_os/`, `native/crates/gui/src/desktop/os/linux_os/` | `befunde/R1-5-gui-design-linux-astra.md` |
| `R1-6` | Dept 4C (Android-GUI-Designer) | `codex` / `gpt-6.3-astra` (`xhigh`) | `android/app/src/main/java/app/smartexplorer/android/ui/`, `android/.../launcher/`, `android/.../MainActivity.kt`, `android/app/src/main/res/` | `befunde/R1-6-gui-design-android-astra.md` |

### Phase 2 — Review-Welle R2 + Erste Neon-Gegenchecks V1 (gestaffelt max. 7 parallel)
| ID | Department | Modell / Effort | Zugewiesener Lese-Scope | Ausgabedatei |
|---|---|---|---|---|
| `R2-1` | Dept 2A (Share, Quick Share, Net, Share-Server) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/crates/engine/src/{share,quickshare,net}/`, `share-server/src/`, `vendor/SMART_EXPLORER_*.md` | `befunde/R2-1-share-net-server-astra.md` |
| `R2-2` | Dept 2B (Daemon, Mount, Vault, Cloud, Updater) | `agy` / `gemini-4-carbon` (`high`) | `native/crates/engine/src/{daemon,mount,vault,gdrive,webdav,connect,updater,autostart,keep_awake,notify_desktop,folder_index,http_resume}/` | `befunde/R2-2-daemon-mount-vault-updater-carbon.md` |
| `R2-3` | Dept 2C (Screen, Login, RDP, Project, Masks) | `codex` / `gpt-6.3-astra` (`xhigh`) | `native/crates/engine/src/{screen,login,login_entry.rs,rdp,elevate,remote_window,apps,project,partner,masks,textview}/` | `befunde/R2-3-screen-login-project-masks-astra.md` |
| `R2-4` | Dept 3B (Mobile-Bridge, Android-Runtime, Installer) | `agy` / `gemini-4-carbon` (`high`) | `native/crates/mobile/src/`, `native/android-bridge/src/`, `android/.../{core,api,service,system,work,screen,update,widget,prefs,SmartExplorerApp.kt}`, `native/installer.nsi`, `install-linux.sh`, `native/install-login-service.*`, `native/publish-*.ps1`, `native/publish-*.sh` | `befunde/R2-4-mobile-runtime-installer-carbon.md` |
| `R2-5` | Dept 4D (Desktop-GUI Code-Qualität/Operations) | `agy` / `gemini-4-carbon` (`high`) | `native/crates/gui/src/` (nur Struktur, State, Concurrency, Fehlerhandling, `unwrap`/`unsafe`, Clipboard/Dragout — kein visuelles Design) | `befunde/R2-5-gui-code-reliability-carbon.md` |
| `V1-1` | Verifikations-Gate (Gegencheck R1-1) | `agy` / `gemini-4-neon` (`xhigh`) | `befunde/R1-1-core-storage-astra.md` + betroffene Dateien in `core`, `storage`, `se-agent` | `verifikation/V1-1-core-storage-neon.md` |
| `V1-3` | Verifikations-Gate (Gegencheck R1-3) | `agy` / `gemini-4-neon` (`xhigh`) | `befunde/R1-3-cli-mcp-parity-astra.md` + betroffene Dateien in `cli`, `mcp-http-bridge`, `native/src`, `docs/oberflaechen` | `verifikation/V1-3-cli-mcp-parity-neon.md` |

### Phase 3 — Verifikations-Welle V2 (Gegencheck aller übrigen Astra-Berichte)
- `V2-1` (`agy` / `gemini-4-neon`, `xhigh`): Gegencheck `R2-1` (Share, Quick Share, Net, Share-Server)
- `V2-3` (`agy` / `gemini-4-neon`, `xhigh`): Gegencheck `R2-3` (Screen, Login, RDP, Project, Masks)
- `V1-456` (`agy` / `gemini-4-neon`, `high`): Rein technische Code-/Fakten- & Null-Regressions-Verifikation der Code-Belege aus `R1-4`, `R1-5` und `R1-6` (prüft ausschließlich technische Korrektheit der genannten Zeilen/APIs und P1-Kompatibilität; fällt keinerlei gestalterisches Design-Urteil!).
- Design-Synthese `D-SYN` (`codex` / `gpt-6.3-astra`, `xhigh`): Führt die konsolidierte, konfliktfreie **Desktop-GUI-Design-Spezifikation (Windows + Linux gemeinsam auf egui)** und **Android-Design-Spezifikation** zusammen, sodass Windows- und Linux-Vorgaben in geteiltem `app/core/`-Code harmonieren.

### Phase 4 — Konsolidierter Maßnahmen- & Meilensteinplan (Stufe 1 + Stufe 2 nach `AGENTS.md`)
- Priorisierung aller verifizierten Befunde (`K0` → `K1` → `K2`, gezielte `K3`).
- Explizite Zuordnung jedes Meilensteins zu Dateien, Abhängigkeiten, Null-Regressions-Beleg und konkreter Test-Erwartung.
- Zweite Detail-Recherche bei verbleibenden API-/Plattform-Lücken vor dem ersten Produktiv-Edit.

### Phase 5 — Koordinierte Umsetzung (gestaffelte, dateidisjunkte Pakete)
- Komplexe Core-/Storage-/Transfer-/Engine-/Security-Fixes: `agy` / `gemini-4-carbon` (`high`) und `codex` / `gpt-6.3-astra` (`xhigh`).
- GUI-Design-Überarbeitungen (Windows, Linux, Android): ausschließlich `codex` / `gpt-6.3-astra` (`xhigh`/`high`).
- Kleinere/standardisierte Fixes, Paritäts-Nachzüge, Test- & Doku-Pflege: `agy` / `gemini-4-neon` (`high`) und `codex` / `gpt-6.3-astra` (`high`).
- Jeder kohärente Meilenstein wird separat und sauber committet; `docs/tests/register.tsv`, `docs/oberflaechen/*.md` und der `graphify-out/`-Graph werden aktuell gehalten.
- Hauptagent führt bei Bedarf gezielte lokale `cargo check`-Prüfungen (`nice -n 15 ionice -c3`, Zielverzeichnis `/var/tmp/se-local-*`) für Linux und `x86_64-pc-windows-gnu` aus, um Kompilierfehler vor dem Push abzufangen.

### Phase 6 — Eine automatisierte Remote-Task-Suite + Terminaler Remote-Release
- Aktualisierung/Erweiterung der einen automatisierten Task-Suite für alle Meilensteine und Regressionsverträge.
- Push und Ausführung über Remote-CI (GitHub Actions, Timeout ≥ 30 Min.), Fehlerbehebung bis grün.
- Genau ein vollständiger terminaler Remote-Release über `.github/workflows/release.yml` mit vollem `main`-SHA, Prüfung aller 28 Release-Assets, Manifest-Signatur und `releases/latest/download/version.txt`.
