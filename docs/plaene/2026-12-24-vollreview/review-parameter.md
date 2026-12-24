# Smart Explorer — Qualitäts- und Review-Parameter-Charta

Stand: 2026-12-24 · Basis-Release: `v0.5.231` (Commit `45209f42`)  
Geltungsbereich: Gesamtes Repository `smart-explorer` (`native/`, `android/`, `share-server/`, `se-agent/`, `install-linux.sh`, `.github/workflows/`, `docs/oberflaechen/`).

Diese Charta definiert verbindlich, was eine erstklassige Codebase für Smart Explorer ausmacht und nach welchen messbaren Parametern jede Review-, Gegencheck-, Design- und Umsetzungs-Einheit arbeitet. **Kein Reviewer darf Befunde außerhalb dieser Maßstäbe werten; kein Umsetzer darf Änderungen gegen das Null-Regressions-Veto (P1) vornehmen.**

---

## 1. Leitbild: Was eine exzellente Codebase ausmacht

Eine erstklassige Codebase für ein plattformübergreifendes, sicherheits- und datenkritisches Werkzeug wie Smart Explorer erfüllt gleichzeitig sieben technische Eigenschaften:

1. **Verlässliche Rückwärtskompatibilität (Zero-Regression & Update-Sicherheit)**: Ein Update ersetzt Binaries und Assets nahtlos, ohne bestehende Daten, Verbindungen, Sync-Setups, Tresore, Freigaben, Einstellungen oder Gegenstellen zu brechen und ohne dem Nutzer neue Bestätigungen oder Konfigurationsschritte aufzuzwingen.
2. **Klare, durchgesetzte Architektur- und Plattformgrenzen**: Schichten (`core` → `storage` → `transfer` → `engine` → `gui`/`cli`/`mobile`) und Plattformadapter (`core/` vs. `os/shared/` vs. `os/{windows,linux_os,android}/`) erzwingen saubere Abhängigkeitsrichtungen; Geschäftslogik existiert genau einmal als Single Source of Truth.
3. **Verteidigung in der Tiefe (Defense-in-Depth Security)**: Sicherheitsgrenzen (Dateisystem-Confinement, Link-/Reparse-Schutz, Kryptografie, Authentifizierung, Rechte-Entzug, IPC-Proof, Update-Signatur, `unsafe`/FFI-Invarianten, DoS-Budgets) sind im Kern erzwungen und nicht umgehbar, ohne die Bedienung zu erschweren.
4. **Null-Fehler-Toleranz in Operationen**: Jede Operation ist atomar oder sauber wiederanlaufbar, frei von stillen Fehlern, Deadlocks, Race Conditions, Ressourcenlecks und Abstürzen im Produktivpfad; Störungen werden deterministisch abgefangen, klar gemeldet und nach Möglichkeit selbst geheilt.
5. **Vollständige Edge-Case-Beherrschung**: Dateisystem-, OS-, Netzwerk-, Encoding-, Größen-, Rechte- und Nebenläufigkeits-Grenzfälle sind explizit behandelt statt implizit vorausgesetzt.
6. **Lückenlose Oberflächen-Parität & Plug-and-Play-Ergonomie**: Desktop-GUI, CLI (`se`), MCP-Server (`se mcp` und `native/mcp-http-bridge/`) sowie Android-App/Bridge teilen dieselben Kernverträge, liefern konsistente Ergebnisse und funktionieren ohne manuelle Vorarbeit sofort.
7. **Plattformgerechte, skalierungsfeste GUI-Qualität**: Unter Beibehaltung des bestehenden visuellen Grunddesigns (Farbpalette, nüchterne Dichte, Material-3-Identität auf Android) verhalten sich alle Fenster, Dialoge, Menüs und Hauptansichten auf jedem Betriebssystem, jeder Bildschirmgröße, jedem Multi-Monitor-Setup und jeder Skalierungsstufe konsistent, lesbar und vollständig bedienbar.

---

## 2. Verbindliche Review-Parameter (P1 bis P8)

### P1 — Null-Regressions- und Update-Plug-and-Play-Vertrag (Oberstes Veto-Kriterium)

Jeder Befund und jeder Lösungsvorschlag scheitert am Veto, wenn er eine der vier Regeln verletzt:

- **P1.1 Bestandsdaten- und Konfigurations-Kontinuität**: Nach einem Update funktionieren alle bestehenden persistierten Dateien ohne Datenverlust und ohne Nutzereingriff weiter. Vollständige Liste der geschützten Bestände:
  - Sync-Jobs (`sync/jobs/*.conf`), Sync-Baselines, Checkpoints, Indizes, Versionsarchive und Job-Logs
  - Geheimnisspeicher (`secrets-v1/`, `keyring-v2`, `secrets-v1.kek`, Windows Credential Manager, Android Keystore `SecretsKey`)
  - Gespeicherte Verbindungen, Favoriten, Verlauf, SSH-Hostschlüssel (`known_hosts_sftp.txt`)
  - Share-Identität, Share-Profile, Kontakte, Räume, Grants, `share_code_renewal.json`, Partner-Setups, Project-Sync-Metadaten
  - Tresor-Konfigurationen und Laufwerk-Einhängekonfigurationen (Dokany/FUSE/Gerätebaum)
  - Maskenlisten, UI-Zustand (`ui_state`), Desktop-Shell-Einstellungen, Android-`AppPrefs` und `update_startup_check.txt`
- **P1.2 Keine neuen Nutzer-Checks, Prompts oder Freigaben**: Keine Änderung darf zusätzliche manuelle Freigaben, Bestätigungsdialoge, Einrichtungs-Schritte oder restriktivere Standardwerte einführen, die bestehende Nutzer-Workflows unterbrechen. Dokumentierte Nutzerentscheidungen aus `docs/plaene/` (darunter E11 Tresore, E12/E20 Update-Signatur, E13 MCP `--yes`, E14/E15 kein Drittanbieter-Server/DNS, E17 Code-Erneuerung, E18 Altclients-Schlüsselnachweis, E19 Server ohne Geräteliste, Direkt-Freigaben standardmäßig „Lesen und Schreiben“) gelten verbindlich weiter.
- **P1.3 Protokoll-, IPC- und Versions-Koexistenz**: Änderungen an Share-/Screen-/Exec-/Agent-/Partner-/Quick-Share-/Daemon-IPC-/Hostprozess-/Android-Bridge-Protokollen müssen additiv und abwärtskompatibel bleiben (`#[serde(default)]`, explizite Capability-Aushandlung, geordneter Fallback auf Gegenstellen bis v0.5.231).
- **P1.4 Automatischer Update- und Neustart-Pfad**: Stündliche Hintergrund-Updateprüfung, automatische Installation im Hintergrund (Desktop & Android), Daemon-Handoff (`--updated`, `--resume-background`), MCP-Stopp-Signal und Rollback bleiben vollautomatisch.

### P2 — Codebase-Struktur und Architektur-Hygiene

- **P2.1 Crate-Schichten & Port-Disziplin**: Strikte Einhaltung der Schichtenhierarchie (`cli` → `gui` → `engine` → `transfer` → `storage` → `core`; `mobile` → `engine`; Root `smart_explorer` nur Binaries und Fassade). Rückwärtsaufrufe laufen ausschließlich über `declare_port!`/`provide_port!`.
- **P2.2 Strikte `core/`- vs. `os/`-Trennung**:
  - `*/core/` enthält keinerlei OS-spezifische Importe (`std::os::windows`, `std::os::unix`, `windows`, `windows_sys`, `winreg`), FFI, Shell-/Registry-/Clipboard-APIs oder OS-`#[cfg]` im Produktionscode.
  - `*/os/shared/` enthält ausschließlich portablen Host-Code ohne direkte Windows-/Unix-Imports, Syscalls, `CommandExt`, Registry oder plattformspezifische Reparse-Point-Logik.
- **P2.3 Datei- und Modul-Kohäsion**:
  - Neue und wesentlich geänderte Rust-Dateien bleiben unter 500 Zeilen und unter 50 KiB; bestehende Übergrößen (Stand v0.5.231: 8 Rust-Dateien > 500 Zeilen) und überfrachtete Kotlin-/JS-Dateien werden bei Eingriffen kohärent nach Verhalten (Domäne, Parser/Wire, Persistenz, Orchestrierung, UI, OS-Adapter) geschnitten.
  - Minimale öffentliche Modulflächen (`mod.rs` re-exportiert nur die gewollte API); typisierte Domänen-Typen statt ungetypter Strings/Booleans.
- **P2.4 Single Source of Truth**: Keine kopierte Geschäfts-, Pfad-, Filter-, Rechte- oder Formatlogik zwischen GUI, CLI, MCP und Android-Bridge.
- **P2.5 Abhängigkeiten, Totcode & Testregister**: Keine toten Codepfade, keine doppelten Wrapper, sauber plattform-gescopte Cargo-Dependencies, vollständige Konsistenz mit `docs/tests/register.tsv`.

### P3 — Sicherheit (Defense-in-Depth ohne neue Nutzer-Hürden)

- **P3.1 Dateisystem-Confinement & Link-Schutz**:
  - Kein Entkommen aus autorisierten Wurzeln (Shares, Mounts, Agent-Roots, Project-Sync, Ghost-Sichten, Sync-Zielen, Entpacken/ZipFS, Quick-Share-Quarantäne) über Symlinks, Windows-Junctions, Reparse-Points, `..`-Segmente, Laufwerks-/UNC-Präfixe, NUL/CR/LF-Bytes, Unicode-/Case-Kollisionen oder TOCTOU-Rennen.
  - Handle-basierte Zugriffe über `local_access/`; rekursives Löschen folgt niemals Links; entsperrte Tresor-Einhängepunkte bleiben in jeder Pfadschreibweise für Shares gesperrt (E11).
- **P3.2 Kryptografie, Authentifizierung & Geheimnisschutz**:
  - Korrekte Verwendung von TLS 1.3, Ed25519, X25519MLKEM768, ChaCha20-Poly1305/AEAD, UKEY2 P-256 + `D2DConnectionContextV1`, Cryptomator Format 8, HMAC/Constant-Time-Vergleichen und CSPRNG.
  - Kein Leak von Tokens, Passwörtern, Schlüsseln, Session-Secrets oder geschützten Masken-Inhalten in Logs, Fehlertexten, Temp-Dateien, Prozess-Argumenten oder ungeschützten Verzeichnissen.
  - Einhaltung der Update-Signatur- und SHA-256-Bindung (auch bei elevated Helpers), Daemon-`ipc_proof`, SSH-Hostschlüssel-Prüfung (`@revoked` vor Pin) und des Drittanbieter-/DNS-Verbots (E14/E15).
- **P3.3 Autorisierung, Rechte-Entzug & Isolationsgrenzen**:
  - Discovery- und Statuskanäle (mDNS, Presence, BLE) gewähren keine Daten-, Exec- oder Uplink-Rechte.
  - Widerruf von Kontakten, Räumen, Exec-/Screen-/TCP-Grants oder Code-Erneuerung beendet betroffene aktive Verbindungen, Pools und Sitzungen deterministisch.
  - Exec-Programmlisten, Kontowechsel, Umgebungssäuberung, Maskenlisten-Schutz (`se hook` und MCP `mask_layer`), Project-Protect und Ghost-Sandboxen haben keine Umgehungswege (Aliases, Encoding, relative/kanonisierte Pfade, Batch-Operationen, Symlink-Ziele).
- **P3.4 `unsafe`- und FFI-Speichersicherheit**:
  - Überprüfung aller sicherheitsrelevanten `unsafe`-Blöcke (Win32, D3D11/DXGI/WGC/MediaFoundation, PipeWire/X11/VA-API/Pulse, Dokany/FUSE, JNI, ConPTY/PTY, `local_access`) auf Pointer-Gültigkeit, Pufferlängen, Alignment, Lebensdauern, Thread-Sicherheit, Fehlerpfad-Cleanup und RAII-Ressourcenfreigabe.
- **P3.5 DoS-, Parser- und Ressourcen-Härtung**:
  - Strikte Längen-, Tiefen-, Raten- und Speicherbudgets bei allen externen Eingaben (Share-Server, Iroh-Accept, QUIC/UDP/TCP-Screen-Frames, Quick-Share-Protobuf, WebDAV/FTP/SFTP/SMB-Antworten, IPC, MCP-JSON-RPC, HTTP-Bridge, ZipFS).

### P4 — Verlässlichkeit, Nebenläufigkeit und Null-Fehler-Toleranz in Operationen

- **P4.1 Atomarität, Reversibilität und Crash-Konsistenz**:
  - Alle zustandsverändernden Dateien (Configs, Baselines, Indizes, Journale, Stages, Secrets, Bindings, Manifeste) werden atomar (Stage → Flush/Sync → atomares Rename/No-Replace + Namespace-Confirm) geschrieben.
  - In Sync, Bisync, Mount-Flush, Transfer, Replace und Project Sync darf ein fehlgeschlagener Teilschritt niemals als abgeschlossen verbucht werden; Überschreiben/Löschen darf nie erfolgen, wenn Backup oder Konfliktkopie scheitert.
- **P4.2 Concurrency-, Lock- und Prozess-Lebenszyklus**:
  - Keine Deadlocks (keine invertierten Lock-Reihenfolgen, keine langlaufende I/O oder Netzwerkaufrufe unter gehaltenen Mutexes/RwLocks), keine panickenden Lock-Poisoning-Ketten.
  - Keine geleakten Threads, Tokio-Tasks, Sockets, File-Handles, temporären Dateien, Kindprozesse oder verwaisten PID-Namespaces/Job-Objects bei regulärem Ende, Abbruch (`cancel`) oder Absturz.
- **P4.3 Abbrechbarkeit, Timeouts und Budgets**:
  - Alle potenziell langen Operationen (Scan, Suche, Ersetzen, Transfer, Sync, Analyse, Exec, Dial, Mount, Screen, IPC) prüfen Cancellation zeitnah, setzen explizite Timeouts/Backoffs und halten Speicher-/Pufferbudgets ein.
- **P4.4 Selbstheilung und Zustands-Wiederanlauf**:
  - Automatische Erholung bei abgestürztem Daemon oder Screen-Host-Worker, verwaisten Stage-Dateien, toten Laufmarken, abgebrochenen Netzwerkpfaden, IP-/Interface-Wechsel, System-Ruhemodus (Suspend/Resume) und abgelaufenen Leases/Tokens.

### P5 — Edge-Case-Handling und Fehlerhandling

- **P5.1 Absturzfreiheit im Produktionspfad**:
  - Systematische Eliminierung vermeidbarer `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, `unimplemented!()`, ungeschützter Slice-Indizes und Integer-Overflows/Underflows in Rust-Produktionscode (sowie `!!` und ungefangen propagierender JNI-/IO-Exceptions in Kotlin und unhandled Rejections in `native/mcp-http-bridge/`).
  - Akzeptiert werden ausschließlich beweisbar unverletzbare Invarianten (mit Begründung) oder explizite, dokumentierte Prozess-Startup-Fatals ohne sinnvolle Wiederherstellung.
- **P5.2 Keine stillen Fehler und klare Fehlerpropagierung**:
  - Kein verdecktes Verwerfen (`let _ =`, `.ok()`, leere `catch`-Blöcke) bei Schreib-, Persistenz-, Sicherheits-, Netzwerk-, Cleanup- oder Zustands-Fehlern.
  - Fehler tragen genaue Ursache, betroffene Ressource/Pfad/Backend und Handlungshinweis; Fehlerketten gehen zwischen Kern, Daemon-IPC, GUI, CLI (Exit-Code + stderr/JSON), MCP (`structuredContent`/Error) und Android-Bridge nicht verloren.
- **P5.3 Vollständige Daten-, Pfad-, OS- und Netzwerk-Grenzfälle**:
  - Prüfliste: 0-Byte-Dateien, >4-GiB-Dateien, >260-Zeichen-Pfade (Windows Long Paths), Sonderzeichen/Unicode/NFC vs. NFD/Trailing-Dots-und-Spaces/reservierte Windows-Gerätenamen, Case-Kollisionen (NTFS/ext4/Android-FUSE), Nicht-UTF-8-Pfade unter Unix, Read-Only-Dateien/Quellen, volle Platte (`ENOSPC`), gesperrte Dateien (Windows Sharing Violation), zirkuläre oder tote Symlinks/Junctions, Windows-Daten-Reparse-Points (z. B. Cloud/OneDrive) vs. umleitende Links, reguläre `node_modules`-Ordner (nie pauschal ausschließen), abgeschnittene/korrupte Netzwerk-Frames, Uhrensprünge, leere Verzeichnisse, sehr große Verzeichnisse (>100.000 Einträge), Cross-Remote-Paare mit gleichem relativem Pfad auf unterschiedlichen Remotes.

### P6 — Plug-and-Play-Funktionalität und vollständige Oberflächen-Parität (GUI ↔ CLI ↔ MCP ↔ Android)

- **P6.1 Vollständige Paritäts-Matrix**:
  - Jede Fähigkeit, Aktion, Option, Statusinformation und Einstellung muss über alle anwendbaren Oberflächen erreichbar und semantisch identisch sein:
    1. **Desktop-GUI** (`native/crates/gui/src/app/`, `desktop/`)
    2. **CLI `se`** (`native/crates/cli/src/cli/`, `native/src/bin/se.rs`, Text + `--json` + Shell-Completions)
    3. **MCP-Server `se mcp` + `native/mcp-http-bridge/`** (`native/crates/cli/src/cli/mcp/`, `catalog.rs`, dedizierte Tools + `se`-Tool + `status`)
    4. **Android-App & Bridge** (`native/crates/mobile/`, `native/android-bridge/`, `android/.../ui/`, `android/.../api/`)
  - Abgleich gegen `docs/oberflaechen/INDEX.md` und alle 16 Teildokumente. Jede dokumentierte Ausnahme muss real begründet sein; jede nicht dokumentierte Lücke oder divergierende Semantik ist ein Befund.
- **P6.2 Plug-and-Play-Out-of-the-Box-Vertrag**:
  - Kein manuelles Starten von Hintergrunddiensten, kein manuelles Editieren von Konfigurationsdateien, keine versteckten Vorbedingungen.
  - Identische Ziel-/Pfad-Syntax (`EndpointSpec` / `resolve_endpoint`) über Explorer, Ordnerwähler, Sync-Setups, CLI und MCP; Remote-Lokatoren verlieren niemals ihren Backend-/Verbindungs-Präfix.
  - MCP-Tools sind selbstbeschreibend (vollständige Schemas, klare Fehler mit nächstem Schritt, Multi-Session-Isolation über HTTP-Bridge, verlässliche Job-/Spool-Steuerung, konsistente Masken-/Project-Protect-Hinweise).
  - CLI liefert konsistente Exit-Codes, maschinenlesbares `--json`, vollständige `--help`-Texte und aktuelle Shell-Vervollständigungen.
  - Installer/Deinstaller (Windows NSIS `installer.nsi`, Linux `install-linux.sh`, Login-Service-Skripte) funktionieren ohne manuelle Nacharbeiten.

### P7 — GUI-Design, Fenster-, Skalierungs-, Multi-Monitor- und Informationsarchitektur

**Exklusive Zuständigkeit**: Ausschließliche Bearbeitung durch `codex` / `gpt-6.3-astra` (Design-Verbot für alle `agy`-Modelle).  
**Grunddesign-Erhaltungsgebot**: Die bestehende visuelle Identität (Desktop: dunkle/helle nüchterne Palette in `native/crates/gui/src/app/core/theme.rs`, klare funktionale Dichte; Android: Material-3-Dynamic-Color und blaue Fallback-Palette in `android/.../ui/theme/Theme.kt`) bleibt erhalten. Überarbeitet werden Layout, Fensterverhalten, Skalierung, Multi-Monitor-Handling, Menü- und Hauptfensterstruktur sowie OS-spezifische Ergonomie.

- **P7.1 Fenstergrößen, Mindestgrößen, Clamping und Geometrie-Persistenz**:
  - Hauptfenster und sämtliche Dialoge/Subfenster (vollständige Abdeckung aller Fenster in `frame_layout.rs`, `screen_viewer_app.rs`, `screen_tile_grid.rs`, `desktop/`, `access_consent`) besitzen auflösungs- und inhaltsangepasste Default-, Min- und Max-Größen und werden zuverlässig in den sichtbaren Arbeitsbereich geclampt.
  - Gespeicherte Fensterpositionen/-größen werden beim Start gegen die aktuell vorhandenen Monitore validiert (kein Start im Off-Screen-Bereich nach Monitor-Trennung).
  - Keine starr zu großen Mindestgrößen (z. B. Überprüfung von `min_inner_size([900.0, 600.0])` auf 1366×768 bei 125 %–150 % Skalierung oder 1080p-Split-Screen); nutzbar von kompakten Viewports (~640–800 logische px Breite) bis 4K/Ultrawide (3840×2160, 5120×1440).
  - Alle Dialoge haben sichtbare, erreichbare Fußzeilen/Primäraktionen (ScrollArea im Inhalt, fixe Action-Bar unten, kein Herausdrücken von Buttons bei kleiner Höhe).
- **P7.2 Skalierung und Multi-Monitor je Betriebssystem**:
  - **Windows (Windows 11 / Fluent-Ergonomie)**: Korrekte `PerMonitorV2`-DPI-Awareness (`native/app.manifest` + Laufzeit), nahtlose Reaktion beim Verschieben zwischen Monitoren mit unterschiedlichen Skalierungsfaktoren (100 %, 125 %, 150 %, 175 %, 200 %, 225 %, 250 %), konsistente Umrechnung logischer/physischer Pixel inkl. Screen-Viewer-Child-Window/D3D11-Swapchain, Windows-Snap-Layouts (`Win+Z`), keine verschwommenen oder abgeschnittenen Icons/Texte/Tabellenspalten.
  - **Linux (GNOME HIG / KDE HIG / Wayland & X11 / Tiling-WMs)**: Sauberes Verhalten bei Wayland Fractional Scaling (125 %, 150 %, 175 %, 200 % unter Mutter und KWin) sowie X11 Mixed-DPI, sauberes Reflow bei engen Tiling-Fenstern (Sway/Hyprland/i3/KWin-Tiling), korrekte Skalierung von Schrift, Abständen, Scrollbars und Popups, Desktop-Integrations-Konformität.
  - **Android (Material 3 Adaptive Layouts)**: Unterstützung aller Window Size Classes (`Compact <600dp`, `Medium 600–840dp`, `Expanded ≥840dp`), Portrait & Landscape, Tablets & Foldables, lückenlose Edge-to-Edge-Insets (`safeDrawing`, Cutouts, Navigation Bar, IME), vollständige Nutzbarkeit bei System-Schriftgrößen 85 % bis 200 % (keine festen Containerhöhen, die Text abschneiden; Umbruch/Scroll statt Clipping), Touch-Targets ≥ 48dp.
- **P7.3 Hauptfenster- und Menü-Struktur (Informationsarchitektur)**:
  - Hauptfenster: Klare Priorisierung zwischen Tabbar, Toolbar, Adress-/Breadcrumb-Leiste, klappbarer Filter-/Suchleiste, Sidebar, Haupt-Dateiliste/Split-View, Summary-Panel, Textsuch-Dock und Statusleiste; keine visuelle Überfrachtung, responsives Einklappen/Umbrechen bei schmaler Breite.
  - Menüs, Kontextmenüs und Einstellungs-/Share-/Sync-Strukturen: Logische Gruppierung, flache und auffindbare Navigation, konsistente deutsche Terminologie (keine englisch/deutsch-Mischlabels, keine abgeschnittenen Beschriftungen), eindeutige Primär- vs. Sekundäraktionen, konsistente Tastenkürzel, Alt-Accelerators, Fokus-/Tab-Reihenfolge und ausreichender Kontrast (WCAG AA) im hellen und dunklen Modus.

### P8 — Befund-Qualitätsstandard und Anti-Overreporting-Gate

Jeder Befund in einem Review-Bericht MUSS zwingend folgende Struktur haben, sonst gilt er als unvollständig:

1. **ID**: `<Welle>-<Bereich>-<Laufnummer>` (z. B. `R1-1-001`)
2. **Parameter**: Exakte Zuordnung zu mindestens einem Parameter aus `P1.1`–`P7.3`
3. **Schweregrad**:
   - `K0 (Blocker)`: Datenverlust, ausnutzbare Sicherheitslücke, Absturz im regulären Pfad, Update-/Bestands-Regression, vollständiger Ausfall einer Kernfunktion.
   - `K1 (Hoch)`: Realer Fehler in Edge-Cases/Concurrency/Fehlerhandling, fehlende Parität einer Kernfunktion zwischen GUI/CLI/MCP/Android, unbedienbares oder abgeschnittenes Fenster/UI bei realistischer Skalierung/Bildschirmgröße.
   - `K2 (Mittel)`: Verletzung der Architektur-/Plattformgrenzen (`core/`/`os/shared/`/Schichten), inkonsistentes Fehlerhandling, struktureller Menü-/Layout-/UX-Mangel, unvollständige Plug-and-Play-Ergonomie.
   - `K3 (Niedrig)`: Lokale Wartbarkeit, Dateigrößen-Überschreitung (>500 Zeilen), kleinere Konsistenzverbesserung.
4. **Code-Beleg**: Exakter Dateipfad, Zeilennummern, Funktions-/Symbolname und nachvollziehbare Auslösekette.
5. **Realer Auslösepfad & Auswirkung**: Konkretes Szenario, das den Defekt tatsächlich auslöst, und beobachtbare Auswirkung.
6. **Prüfung auf bestehende Absicherung**: Kurzer Nachweis, warum kein Caller, Guard, Port oder OS-Mechanismus das Problem bereits verhindert — und dass es keine in `docs/TODO.md` oder `docs/ARCHITEKTUR.md` dokumentierte bewusste Nutzerentscheidung/Hardwaregrenze ist.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**: Konkreter Fix-Ansatz mit Begründung, dass Bestandsdaten, Protokolle und Nutzer-Workflows ohne neue Freigaben unverändert weiterlaufen.

#### Verbotene Nicht-Befunde (werden im Gegencheck als `WIDERLEGT` aussortiert)
- Spekulative „könnte irgendwann passieren“-Warnungen ohne belegten erreichbaren Codepfad.
- Vorschläge, die neue Nutzer-Bestätigungen, zusätzliche Freigaben oder strengere Defaults entgegen P1.2 einführen.
- Reine Stil- oder Geschmackskommentare ohne funktionalen, strukturellen, ergonomischen oder sicherheitstechnischen Nutzen.
- Bereits dokumentierte bewusste Nutzerentscheidungen (z. B. E13, E19) oder reine Hardware-Testlücken ohne Code-Defekt.

#### Pflicht-Gegencheck-Urteile (Neon-Verifikationsgate für alle Astra-6.3-Befunde)
Jeder Befund eines `gpt-6.3-astra`-Reviewers erhält nach Prüfung am realen Quelltext genau eines von vier Urteilen:
- `BESTÄTIGT`: Beleg, Auslösepfad und Schweregrad sind am Quelltext verifiziert.
- `ABGESTUFT`: Befund ist real, aber Schweregrad oder Wirkungsbereich ist kleiner (neuer Schweregrad + Begründung).
- `WIDERLEGT`: False Positive (durch anderen Codepfad bereits geschützt, unerreichbar oder Fehlinterpretation; Beleg mit Datei:Zeile).
- `BEWUSSTE_GRENZE`: Dokumentierte Nutzerentscheidung oder bewusste Plattformgrenze; wird nicht gegen P1.2 umgebaut.
