# R2-5 — Technischer Zuverlässigkeits-, Concurrency-, Fehlerhandlings- und FFI-Audit von `native/crates/gui` (Carbon)

- **Welle / Abteilung**: Review-Welle R2 · Dept 4D (Desktop-GUI Code-Reliability, ohne visuelles Design)
- **Prüfer-Rolle**: R2-5 GUI Code Reliability & FFI Auditor (`agy/gemini-4-carbon`)
- **Basis-Stand**: `v0.5.231` (Commit `45209f42`) · Prüfdatum: `2026-12-24`
- **Geprüfter Geltungsbereich (vollständiger Umfang)**:
  1. Referenz- und Vertragsdokumente (4 Dateien): `docs/plaene/2026-12-24-vollreview/review-parameter.md`, `docs/ARCHITEKTUR.md`, `docs/TODO.md`, `AGENTS.md`
  2. Crate-Manifest (1 Datei): `native/crates/gui/Cargo.toml`
  3. Gesamter Rust-Quellbaum unter `native/crates/gui/src/` (701 `.rs`-Dateien gesamt, davon 566 Produktions-Quelldateien und 135 Test-/Harness-Quelldateien, verteilt über alle 9 Wurzelbereiche: `lib.rs`, `app/`, `desktop/`, `virtual_clipboard/`, `shell_clipboard/`, `shell_menu/`, `shell_register/`, `dragout/`, `icons/`)
- **Strikte Mandatsabgrenzung**: Dieser Bericht bewertet ausschließlich die nicht-gestalterische Laufzeit-, Zustands-, Fehlerhandlings-, Concurrency-, Architektur- und `unsafe`/FFI-Qualität gemäß den Parametern `P1.1`–`P1.4`, `P2.1`–`P2.5`, `P3.1`–`P3.5`, `P4.1`–`P4.4`, `P5.1`–`P5.3` und `P8`. Jegliche Bewertung von visuellem GUI-Design, Layout, Fenstergrößen, Skalierung, Farbgebung, Typografie, Abständen und Menü-Gestaltung (`P7.1`–`P7.3`) ist auftragsgemäß vollständig ausgeschlossen.

---

## 1. Quantitative Gesamtinventur von `native/crates/gui/src/`

1. **Produktions-Absturzpunkte (`P5.1`, vollständiger Umfang im kompilierten Nicht-Test-Produktionscode)**:
   - `.unwrap()`: **0** Vorkommen im kompilierten Produktionscode (alle 69 textuellen `.unwrap()`-Treffer außerhalb von `*_tests.rs`-Dateinamen liegen in `#[cfg(test)]`-Blöcken oder in ausschließlich unter `#[cfg(test)]` eingebundenen Test-Hilfsmodulen: `gui_design_task_capture.rs`, `gui_design_task_ui.rs`, `gui_design_task_ui_visuals.rs`, `windows_analysis_ui_task.rs`, `sync_paths_task_fixture.rs`, `gnome_test_support.rs`, `x11_task_surface.rs`, `virtual_clipboard/os/remote/test_fakes.rs`, `virtual_clipboard/os/remote/test_support.rs`, `virtual_clipboard/os/remote/tests_resilience.rs`).
   - `.expect(...)`: **1** Vorkommen im kompilierten Produktionscode (`desktop/os/linux_os/layer_shell/state.rs:226` in `ShmHandler::shm_state`; durch die Initialisierungsreihenfolge vor `queue.roundtrip` in `startup.rs:122, 137` als Trait-Invariante abgesichert).
   - `panic!(...)` / `unreachable!(...)`: **5** Vorkommen im kompilierten Produktionscode:
     1. `lib.rs:52` (`panic!("remote-exec supervisor failed: {error}")` — vermeidbarer Prozess-Panic, siehe `R2-5-005`)
     2. `lib.rs:87` (`capture_update_startup_ack` `panic!("{error}")` — vermeidbarer Startup-Panic, siehe `R2-5-005`)
     3. `app/core/frame_update.rs:34` (`acknowledge_update_startup` `panic!("{error}")` — vermeidbarer Laufzeit-Panic im ersten GUI-Frame, siehe `R2-5-005`)
     4. `app/core/remote_context_menu.rs:236` (`unreachable!()` nach vorheriger erschöpfender Behandlung von `NewFolder` und `NewFile` in `remote_context_menu.rs:211-227`)
     5. `app/core/screen_direct.rs:54` (`unreachable!("no surface is ever made here")` im Nicht-Windows-Stub `DirectWindow::surface`, dessen Konstruktor `DirectWindow::create` stets `None` liefert)
2. **`unsafe`- und FFI-Oberfläche (`P3.4`, vollständiger Umfang)**:
   - **64** `.rs`-Dateien mit insgesamt **391** `unsafe`-Schlüsselwort-Vorkommen über Win32/COM/OLE/STA (`virtual_clipboard`, `dragout`, `shell_clipboard`, `shell_menu`, `shell_register`, `icons`, `desktop/os/windows`, `app/os/windows`), D3D11/DXGI/OpenGL (`screen_d3d11_*`, `screen_render_glow.rs`) sowie Linux-libc/Wayland/wgpu/xkbcommon-dl (`desktop/os/linux_os`).
3. **Architektur- und Dateigrößen-Hygiene (`P2.2`, `P2.3`, vollständiger Umfang)**:
   - Dateien über 500 Zeilen oder 50 KiB: genau **1** Datei (`app/core/text_tools.rs` mit **503 Zeilen** / 19.656 Bytes, siehe `R2-5-019`).
   - Produktionsdateien unter `app/core/` mit plattformspezifischen `#[cfg]`/`cfg!`-Verzweigungen oder direktem FFI: genau **20** Dateien (siehe `R2-5-017`; `desktop/core/` und `icons/core/` haben **0** Verstöße).
   - Produktionsdateien unter `*/os/shared/` mit plattformspezifischen `#[cfg]`-Verzweigungen: genau **4** Dateien (siehe `R2-5-018`).

---

## 2. Abgegrenzte dokumentierte Grenzen (`BEWUSSTE_GRENZE` laut `docs/TODO.md` / `docs/ARCHITEKTUR.md`)

Die folgenden in `native/crates/gui/src/` sichtbaren technischen Grenzen sind in `docs/TODO.md` oder durch bestehende Architekturtests explizit als bewusste Entscheidungen dokumentiert und werden gemäß `P8` **nicht** als Fehlverhalten gewertet:

1. **Erhalt sauberer `RemoteEdit`-Temp-Kopien beim Beenden (`app/os/shared/vault_open.rs:61-62`, `app/os/shared/remote_helpers/recovery_manifest_task_tests.rs:66-74`)**: Nicht-Tresor-Temp-Kopien geöffneter Remote-Dateien bleiben beim Schließen des Fensters absichtlich erhalten, damit Single-Instance-Editoren ihre Arbeitsdatei nicht während des Öffnens verlieren; die Bereinigung erfolgt beim Start nachfolgender Sitzungen.
2. **Dokumentierte offene Ausbaupunkte in `docs/TODO.md`**: `DESKTOP-SURFACE-GLOW` (fehlender `glow`-Fallback in `desktop_surface_app.rs`), `DESKTOP-LINUX-DRAGOUT` / `DESKTOP-WAYLAND-DND` (kein Drag-Out unter Linux/Wayland), `DESKTOP-X11-CLIPBOARD-INCR` (16-MiB-Grenze ohne X11-`INCR` in `x11_clipboard.rs`), `DESKTOP-LAYER-SOFTWARE` (kein Software-Renderer im Wayland-Layer-Backend), `ALTGR-VIEWER`, `SETTINGS-PARITY-RELOAD`, `DUP1` und `MEDIANAV-REMOTE`.

---

## 3. Befundübersicht (`K0` → `K1` → `K2` → `K3`)

| ID | Schweregrad | Parameter | Kurztitel |
| :--- | :--- | :--- | :--- |
| `R2-5-001` | `K0 (Blocker)` | `P3.1`, `P5.3`, `P1.1` | Verlust der Remote-Backend-Identität und Linux-Remote-Escape-Falle bei lokaler Navigation, Verlauf und Split-Ansicht |
| `R2-5-002` | `K0 (Blocker)` | `P3.4`, `P5.1` | Ungeprüfte Null-Pointer-Dereferenzierung (UB/Absturz), `HGLOBAL`-Leck und NUL-Pfadsplitting im Windows-OLE-Drag-Out |
| `R2-5-003` | `K0 (Blocker)` | `P4.2`, `P4.3`, `P1.4` | Unbegrenzte Endlosschleifen ohne Timeout in `RdpExitGate` und `App::finish_exit` blockieren Schließen und Auto-Update dauerhaft |
| `R2-5-004` | `K1 (Hoch)` | `P4.1`, `P4.2`, `P1.4` | Losgelöste Schreib-/Umbenennungs-Threads von „Text ersetzen“ umgehen `SyncExitGate`, `prepare_for_exit` und Auto-Update-Stopp |
| `R2-5-005` | `K1 (Hoch)` | `P5.1`, `P1.4` | Unbedingter `panic!` beim GUI-Start und im ersten Frame bei I/O-Fehlern der Update-Startbestätigung |
| `R2-5-006` | `K1 (Hoch)` | `P3.4`, `P5.2` | `CMIC_MASK_UNICODE` mit `lpVerbW == NULL` führt falschen Shell-Befehl aus; zusätzlich `OleInitialize`- und `HMENU`-Lecks |
| `R2-5-007` | `K1 (Hoch)` | `P3.4`, `P4.2` | Vorzeitiges STA-Thread-Ende (`OleUninitialize`) während aktivem `ReadStream`, uninitialisierter `HGLOBAL` und COM-Marshal-Leck |
| `R2-5-008` | `K1 (Hoch)` | `P4.2`, `P5.2` | Tab-übergreifende Entführung asynchroner Remote-/Cloud-/Tresor-Verbindungen (`connect_rx`) und verworfene Hintergrund-Tab-Scanfehler |
| `R2-5-009` | `K1 (Hoch)` | `P4.2`, `P5.2` | Permanenter Kanal-Deadlock und endlose 750-ms-Repaint-Schleife in Quick Share bei `TryRecvError::Disconnected` |
| `R2-5-010` | `K1 (Hoch)` | `P3.3`, `P5.2` | Stille Fehler bei `screen_stop`, fehlender Row-Shift-Schutz im Bildschirm-Tab und permanente Button-Sperre im Consent-Fenster |
| `R2-5-011` | `K1 (Hoch)` | `P5.3`, `P3.1` | Dateiaktions-Grenzfälle: Windows-Explorer-`/select,`-Kommabruch, defektes Remote-Root-Rename, Linux-`\`-Bruch und Remote-Lokator in `confirm_copy` |
| `R2-5-012` | `K1 (Hoch)` | `P4.1`, `P5.2`, `P3.5`, `P4.4` | Fehlende Ledger-First-Sicherung, unbegrenzter Thread-Spawn auf `desktop.sock` und permanenter Ausfall von `gnome-accept` |
| `R2-5-013` | `K1 (Hoch)` | `P4.2`, `P4.3` | Synchroner Dateibaum-Walk (`recovery_session_count`) in jedem Render-Frame sowie synchrone Daemon-IPC auf dem UI-Thread |
| `R2-5-014` | `K1 (Hoch)` | `P5.2`, `P1.1`, `P3.1` | Verlust von `default_manager_backup.txt` bei Registry-Fehler in `shell_register` und `remove_dir_all` ohne `local_access` in `DesktopDir` |
| `R2-5-015` | `K2 (Mittel)` | `P4.2`, `P4.3`, `P3.5` | Stream-Leck bei `screen-viewer-send`-Spawn-Fehler, unbegrenzter Input-Kanal, unabbrechbares `clip-prepare` und X11-Watch-Thread-Leck |
| `R2-5-016` | `K2 (Mittel)` | `P5.2`, `P4.1` | Stilles Verwerfen von `write_session_marker`-Fehlern und nicht-atomares Schreiben der Temp-Sitzungsmarke |
| `R2-5-017` | `K2 (Mittel)` | `P2.2` | Plattform-`#[cfg]`-, `cfg!`- und Inline-GL-FFI-Lecks in 20 Produktionsdateien unter `app/core/` |
| `R2-5-018` | `K2 (Mittel)` | `P2.2` | Plattformspezifische `#[cfg]`-Verzweigungen in 4 Produktionsdateien unter `*/os/shared/` |
| `R2-5-019` | `K3 (Niedrig)` | `P2.3` | Dateigrößen-Überschreitung über 500 Zeilen in `app/core/text_tools.rs` (503 Zeilen) |
| `R2-5-020` | `K3 (Niedrig)` | `P3.4`, `P4.2` | Permanente Prozess-weite Änderung der Standard-Handle-Vererbung (`SetHandleInformation`) in `desktop::os::windows::process` |

**Zusammenfassung nach Schweregrad**: `K0`: **3** · `K1`: **11** · `K2`: **4** · `K3`: **2** · **Gesamt**: **20** Befunde.

---

## 4. Detaillierte Befunde (P8-Format)

### `R2-5-001` — Verlust der Remote-Backend-Identität und Linux-Remote-Escape-Falle bei lokaler Navigation, Verlauf und Split-Ansicht

- **ID**: `R2-5-001`
- **Parameter**: `P3.1`, `P5.3`, `P1.1`
- **Schweregrad**: `K0 (Blocker)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/scanning.rs:39-44, 71, 85-92, 143, 152-174, 193` (`App::navigate`, `App::start_scan`, `App::go_back`, `App::go_forward`, `App::go_up`)
  - `native/crates/gui/src/app/os/shared/remote_helpers.rs:52-65` (`is_local_style`)
  - `native/crates/gui/src/app/core/sidebar_locations.rs:38, 45, 61` (`App::ui_sidebar_quick_access`, `App::ui_sidebar_drives`, `App::ui_sidebar_recent`)
  - `native/crates/gui/src/app/core/landing.rs:55-62` (`App::navigate_to_landing_page`)
  - `native/crates/gui/src/app/core/prefs_tabs.rs:250-262` (`App::toggle_split` im Kontrast zu `native/crates/gui/src/app/core/central_tabs.rs:160-169` `App::new_tab`)
  - `native/crates/gui/src/app/core/drains_connect.rs:250` (`App::drain_connect`)
- **Realer Auslösepfad & Auswirkung**:
  1. **Linux-Remote-Escape-Falle**: `App::start_scan` (`scanning.rs:85-92`) entscheidet allein anhand von `let stay_remote = self.remote.is_some() && !is_local_style(&self.root_path);`, ob die aktive Remote-Verbindung beibehalten wird. Unter Linux gibt `is_local_style` (`remote_helpers.rs:52-57`) für jeden lokalen POSIX-Pfad (wie `"/home/anna/Downloads"` oder `"/"`) stets `false` zurück, weil kein Windows-Laufwerksbuchstabe `X:` und kein `//`-Präfix vorliegt (in `remote_helpers.rs:60` sogar als Kommentar vermerkt). Klickt ein Linux-Nutzer bei geöffneter SFTP-, FTP-, FTPS-, WebDAV-, Google-Drive-, Share- oder Tresor-Ansicht in der Seitenleiste auf „Persönlicher Ordner“, „Downloads“, das lokale Laufwerk `/` oder einen Eintrag unter „Zuletzt verwendet“ (`sidebar_locations.rs:38, 45, 61`), bleibt `self.remote` aktiv und Smart Explorer öffnet `/home/anna/Downloads` **auf dem Remote-Server** statt lokal. Existiert auf einem SFTP- oder Share-Host derselbe Benutzerpfad, zeigt und löscht die Ansicht Remote-Dateien, während der Nutzer glaubt, lokal zu arbeiten.
  2. **Verlust der Verbindungs-Identität in `history` und `forward`**: `self.history` und `self.forward` speichern nur `String`-Pfade ohne zugehörigen `Option<RemoteState>` (`scanning.rs:39-44`). Navigiert der Nutzer von Remote A (`/srv/prod`) auf die Startseite (`navigate_to_landing_page` in `landing.rs:58` setzt `self.remote = None`), unter Windows auf `C:/Users/...`, oder von Remote A auf Remote B, und betätigt **Zurück** (`go_back`, `scanning.rs:152-162`), wird `"/srv/prod"` gegen das **lokale Dateisystem** oder gegen **Remote B** aufgelöst; bei `self.remote == None` wird der fremde Remote-Pfad zudem in den persistierten lokalen Verlauf `recent.txt` (`scanning.rs:91`) geschrieben.
  3. **Split-Ansicht verliert Remote-Kontext**: `App::toggle_split` (`prefs_tabs.rs:255-260`) klont bei genau einem geöffneten Remote-Tab `self.root_path` ohne `self.remote.is_some()`-Prüfung (anders als `App::new_tab` in `central_tabs.rs:160-169`) in einen zweiten Tab mit `remote: None`, scannt den Remote-Pfad lokal und verschmutzt `recent.txt`.
  4. **Windows-`PathBuf`-Round-Trip verfälscht literale `\` in Remote-Pfaden**: `scanning.rs:71, 143, 159, 171, 193` und `drains_connect.rs:250` konvertieren Remote-Pfade über `PathBuf` + `local_path_text` (unter Windows `.replace('\\', "/")`), wodurch gültige Remote-Ordnernamen mit literalem Backslash `\` auf SFTP/WebDAV/Google Drive in Unterpfade aufgespalten werden.
- **Prüfung auf bestehende Absicherung**: Weder `ui_sidebar_quick_access`, `ui_sidebar_drives` noch `ui_sidebar_recent` setzen `self.remote = None` vor `self.navigate(...)`. `TabState` (`state.rs:64-65`) definiert `history: Vec<String>` und `forward: Vec<String>` ohne Backend-Bindung. In `docs/TODO.md` und `docs/ARCHITEKTUR.md` ist dies nicht als Grenze dokumentiert; `AGENTS.md` fordert im Gegenteil ausdrücklich die Bewahrung der Backend- und Verbindungs-Identität über alle Navigationspfade.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Explizite Trennung von `navigate_local(&mut self, path: PathBuf)` (setzt `self.remote = None`, genutzt von lokalen Sidebar-Einträgen, lokalen Laufwerken, lokalen `recent.txt`-Einträgen und `~/`-Omnibox-Pfaden) und `navigate_in_current_backend(&mut self, remote_or_local_path: &str)` (ohne `PathBuf`-Konvertierung für Remote-Pfade).
  2. Speicherung typisierter Verlaufsziele `NavEntry { path: String, remote: Option<RemoteState> }` in `history` und `forward` (In-Memory-Laufzeitzustand, keine Änderung am Dateiformat von `recent.txt` oder `tabs.txt`).
  3. Übernahme der `cur_is_remote`-Prüfung aus `central_tabs.rs:160-169` in `prefs_tabs.rs:255`.
  - **Null-Regression (`P1.1`–`P1.4`)**: Bestehende `recent.txt`- und `ui_state`-Dateien bleiben unverändert lesbar; es entstehen keinerlei neue Dialoge oder Rückfragen (`P1.2`).

---

### `R2-5-002` — Ungeprüfte Null-Pointer-Dereferenzierung (UB/Absturz), `HGLOBAL`-Leck und NUL-Pfadsplitting im Windows-OLE-Drag-Out

- **ID**: `R2-5-002`
- **Parameter**: `P3.4`, `P5.1`
- **Schweregrad**: `K0 (Blocker)`
- **Code-Beleg**:
  - `native/crates/gui/src/dragout/os/windows.rs:39-67` (`build_hdrop`)
  - `native/crates/gui/src/dragout/os/windows.rs:84-116` (`FileData_Impl::GetData`, `FileData_Impl::QueryGetData`)
  - Kontrast-Belege im selben Crate: `native/crates/gui/src/virtual_clipboard/os/windows.rs:123` (`pformatetcin.is_null()`-Guard) und `native/crates/gui/src/shell_clipboard/os/windows/write.rs:55` (`encode_utf16().any(|u| u == 0)`-Guard).
- **Realer Auslösepfad & Auswirkung**:
  1. Zieht der Nutzer lokale Dateien aus dem Smart-Explorer-Hauptfenster (`app/os/shared/drag_drop.rs:201`) oder von der `se Desktop`-Fläche (`desktop/os/windows/shell_actions.rs:105`) in ein fremdes Programm oder auf den Windows-Desktop, ruft `DoDragDrop` im Prozesskontext von Smart Explorer die COM-Methoden `IDataObject::QueryGetData` und `IDataObject::GetData` für jedes überfahrene Drop-Target und jede registrierte Drag-Drop-Shell-Extension auf. `dragout/os/windows.rs:90` (`let req = &*pformatetcin;`) und `dragout/os/windows.rs:109` (`let req = &*pformatetc;`) erzeugen aus den rohen Eingabezeigern sofort Rust-Referenzen ohne `is_null()`-Prüfung. Übergibt ein Drop-Target oder Hook `NULL`, führt dies unmittelbar zu Undefined Behavior und zum Absturz des GUI- bzw. `se Desktop`-Prozesses.
  2. Schlägt in `build_hdrop` (`dragout/os/windows.rs:51-55`) `GlobalLock(hglobal)` fehl (`base.is_null()`), kehrt die Funktion mit `Err(...)` zurück, ohne den zuvor mit `GlobalAlloc` allokierten `hglobal` über `GlobalFree(hglobal)` freizugeben.
  3. Enthält ein übergebener Pfadstring ein eingebettetes NUL-Zeichen (`\0`), schreibt `build_hdrop` (`dragout/os/windows.rs:42-46`) dieses ungeprüft in die `DROPFILES`-UTF-16-Sequenz, wodurch die doppel-NUL-terminierte `CF_HDROP`-Liste vorzeitig abbricht oder in zwei getrennte Pfade gespalten wird.
- **Prüfung auf bestehende Absicherung**: Die generierten `windows`-Crate-COM-Trampoline übergeben `*const FORMATETC` ungeprüft an `GetData` und `QueryGetData` (weshalb `virtual_clipboard/os/windows.rs:123` diese Null-Prüfung explizit selbst durchführt). Kein Caller vor `build_hdrop` filtert `\0` aus `files: &[String]`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `GetData` und `QueryGetData` vor der Dereferenzierung `if pformatetcin.is_null() { return Err(Error::from_hresult(E_INVALIDARG)); }` (bzw. `DV_E_FORMATETC`) ergänzen.
  2. In `build_hdrop` bei `base.is_null()` vor der Fehlerrückgabe `let _ = GlobalFree(hglobal);` aufrufen und Pfade mit `p.encode_utf16().any(|u| u == 0)` analog zu `shell_clipboard/os/windows/write.rs:55` mit `E_INVALIDARG` abweisen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Gültige Drag-Out-Vorgänge verhalten sich identisch zu bisher; es gibt keine Konfigurations-, Protokoll- oder UX-Änderung.

---

### `R2-5-003` — Unbegrenzte Endlosschleifen ohne Timeout in `RdpExitGate` und `App::finish_exit` blockieren Schließen und Auto-Update dauerhaft

- **ID**: `R2-5-003`
- **Parameter**: `P4.2`, `P4.3`, `P1.4`
- **Schweregrad**: `K0 (Blocker)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/os/shared/rdp_exit_gate.rs:66-83, 112-145` (`RdpExitGate::poll`, `RdpExitGate::finish`, `Drop for RdpExitGate`)
  - `native/crates/gui/src/app/os/shared/sync_exit_gate.rs:72, 90-94, 167-181` (`App::sync_exit_gate_frame`, `App::ui_rdp_exit_wait`)
  - `native/crates/gui/src/app/core/shutdown.rs:7-22, 45` (`App::finish_exit`, `App::prepare_for_exit`)
- **Realer Auslösepfad & Auswirkung**:
  1. Hat die GUI-Sitzung mindestens eine RDP-Sitzung besessen (`crate::rdp::begin_owned_shutdown() == true`) und liefert `crate::rdp::shutdown_owned_sessions()` anschließend dauerhaft `Err(...)` (beispielsweise weil der Hintergrund-Daemon abgestürzt ist, seine IPC-Pipe nicht antwortet oder ein Lease-Abbau fehlschlägt), läuft der Hintergrundthread `rdp-gui-exit` (`rdp_exit_gate.rs:68-83`) in einer unbegrenzten `loop` alle 250 ms ohne Timeout und ohne Abbruchflag weiter.
  2. Auf dem UI-Thread bricht `sync_exit_gate_frame` (`sync_exit_gate.rs:72, 90-94`) jeden Schließwunsch mit `ViewportCommand::CancelClose` ab, überspringt durch `return true;` die gesamte Hauptoberfläche und zeigt ausschließlich das modale Fenster `ui_rdp_exit_wait` (`sync_exit_gate.rs:167-181`). Im Gegensatz zu `sync_exit_gate.0` (`sync_exit_gate.rs:119-155`, 10 s `SYNC_EXIT_WAIT` plus Aktionsbuttons) besitzt `ui_rdp_exit_wait` **weder ein Timeout noch einen Button zum Offenlassen oder Schließen**.
  3. Wird `on_exit` (`App::finish_exit`, `shutdown.rs:7-22`) oder `Drop for RdpExitGate` (`rdp_exit_gate.rs:137-145`) erreicht, wartet `RdpExitGate::finish` zuerst unbegrenzt in `worker.join()` und tritt danach in eine zweite unbegrenzte `loop` (`rdp_exit_gate.rs:118-133`) ein; unmittelbar dahinter enthält `App::finish_exit` (`shutdown.rs:10-21`) eine dritte unbegrenzte `loop` um `self.prepare_for_exit(false)` (das in Zeile 45 abermals `crate::rdp::shutdown_owned_sessions()?` aufruft). Damit hängen sowohl das normale Beenden durch den Nutzer als auch das automatische Schließen für Hintergrund-Updates (`ExitIntent::Stop` / `ExitIntent::Update`, bei dem der Updater-Helper nach 30 s abbricht, `update_stop_ui.rs:6`) dauerhaft fest.
- **Prüfung auf bestehende Absicherung**: Weder `RdpExitGate` noch `App::finish_exit` besitzen eine Deadline oder einen Iterationszähler. In `docs/TODO.md` existiert kein Eintrag, der ein endloses Blockieren des Prozessendes legitimiert.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Einführung einer festen Obergrenze (beispielsweise `RDP_EXIT_TIMEOUT = Duration::from_secs(10)` analog zu `SYNC_EXIT_WAIT` in `sync_exit_gate.rs:7`) inklusive `Arc<AtomicBool>`-Abbruchsignal für `rdp-gui-exit`.
  2. Nach Ablauf von `RDP_EXIT_TIMEOUT` im interaktiven `ExitIntent::Close`/`Update`-Pfad Freigabe von „Fenster offen lassen“ (ruft `rdp.resume`) und geordnetem Fallback-Abschluss mit Protokollierung bei `ExitIntent::Stop` sowie in `RdpExitGate::finish()` und `App::finish_exit()` (mit festem Maximal-Wait statt Endlosschleife, damit `on_exit` und Auto-Updates innerhalb des 30-s-Updater-Fensters garantiert terminieren).
  - **Null-Regression (`P1.1`–`P1.4`)**: Solange `shutdown_owned_sessions()` regulär gelingt, ändert sich der Ablauf um 0 ms; bei gestörtem Daemon/IPC bleiben Auto-Update-Handoff (`P1.4`) und Beendbarkeit erhalten, ohne im Normalpfad neue Nutzerabfragen einzuführen (`P1.2`).

---

### `R2-5-004` — Losgelöste Schreib-/Umbenennungs-Threads von „Text ersetzen“ umgehen `SyncExitGate`, `prepare_for_exit` und Auto-Update-Stopp

- **ID**: `R2-5-004`
- **Parameter**: `P4.1`, `P4.2`, `P1.4`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/content_replace_run.rs:149-168, 252-270` (`App::start_content_replace_apply`, `App::start_content_replace_undo`)
  - `native/crates/gui/src/app/core/content_replace_history.rs:249-280` (`App::start_replace_history_undo`, `App::start_replace_history_discard`)
  - `native/crates/gui/src/app/core/sync_run_state.rs:39-48, 65-77` (`App::desktop_sync_active`, `App::cancel_desktop_sync`)
  - `native/crates/gui/src/app/core/shutdown.rs:28-108` (`App::prepare_for_exit`)
  - `native/crates/gui/src/app/core/frame_update.rs:212-265` (`App::update_repaint`)
- **Realer Auslösepfad & Auswirkung**:
  1. Alle vier schreibenden Worker-Threads des Text-Ersetzen-Subsystems (`content-replace`, `content-replace-undo`, `replace-history-undo`, `replace-discard`) überschreiben Dateiinhalte, benennen Dateien und Verzeichnisse um und schreiben Rückgängig-Journale, verwerfen ihr `JoinHandle` jedoch unmittelbar bei `spawn` (`match spawn { Ok(_) => ... }`) und rufen `track_desktop_sync_worker` nicht auf.
  2. Schließt der Nutzer das Fenster während eines mehrsekündigen Massenersatzes oder Journal-Undos — oder löst ein bereitstehendes Hintergrund-Update `ExitIntent::Stop` (`update_stop_ui.rs:91`) bzw. Install-on-Close (`sync_exit_gate.rs:230-258`) aus — erkennt weder `desktop_sync_active()` noch `prepare_for_exit()` den laufenden Schreibvorgang. Der Prozess terminiert sofort mitten im Dateischreib- oder Umbenennungslauf und hinterlässt einen halb angewendeten Dateibaum bzw. ein halb zurückgerolltes Journal.
  3. Zusätzlich fehlen `content_replace.run`, `content_replace.undo` und `replace_history.task` in `App::update_repaint` (`frame_update.rs:212-265`), sodass Fortschritts- und Abschlussmeldungen bei ruhender Maus verzögert dargestellt werden.
- **Prüfung auf bestehende Absicherung**: Eine Volltextprüfung über `native/crates/gui/src/app/` bestätigt, dass `track_desktop_sync_worker` für `sync_manual_run.rs`, `sync_core.rs`, `preview_core.rs`, `bisync_merge.rs`, `bisync_conflicts.rs` und `sync_versions_ui.rs` aufgerufen wird, jedoch an keiner Stelle für `content_replace_run.rs` oder `content_replace_history.rs`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Übergabe des `JoinHandle<()>` und des vorhandenen `cancel: Arc<AtomicBool>` (für `ReplaceHistory::start_discard` Ergänzung eines kooperativen `Arc<AtomicBool>`) an `self.track_desktop_sync_worker(worker, cancel)`, sodass das bestehende `SyncExitGate` und `prepare_for_exit` laufende Ersetzungs- und Journal-Schritte identisch zu Sync- und Projekt-Läufen schützen.
  2. Aufnahme von `self.content_replace.busy() || self.replace_history.busy()` in die Repaint-Bedingung von `App::update_repaint` (`frame_update.rs:220`) oder Übergabe von `ctx.request_repaint()` beim Abschluss des Workers.
  - **Null-Regression (`P1.1`–`P1.4`)**: Nutzt ausschließlich den bereits vorhandenen `SyncExitGate`-Mechanismus ohne neue Konfigurationsdateien und ohne neue Bestätigungsschritte während normaler Bedienung.

---

### `R2-5-005` — Unbedingter `panic!` beim GUI-Start und im ersten Frame bei I/O-Fehlern der Update-Startbestätigung

- **ID**: `R2-5-005`
- **Parameter**: `P5.1`, `P1.4`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/frame_update.rs:32-35` (`App::update`)
  - `native/crates/gui/src/lib.rs:51-53, 86-87` (`run_gui`)
  - Kontrast-Beleg in derselben Datei: `native/crates/gui/src/lib.rs:190-195` (`resume_background`)
- **Realer Auslösepfad & Auswirkung**:
  1. Startet Smart Explorer nach einem Update mit `--updated`, setzt `App::new` `self.update_startup_ack_pending = true`. Im ersten egui-Frame führt `frame_update.rs:32-35` `if let Err(error) = crate::updater::acknowledge_update_startup() { panic!("{error}"); }` aus. Tritt beim Schreiben der Startbestätigungsdatei ein vorübergehender Dateisystemfehler auf (unter Windows typischerweise `ERROR_SHARING_VIOLATION` durch Echtzeit-Virenscanner unmittelbar nach dem Ersetzen der `.exe`), stürzt das frisch aktualisierte Hauptfenster sofort per `panic!` ab, woraufhin der wartende Updater-Helper das ansonsten intakte Update unnötig als fehlgeschlagen wertet und zurückrollt.
  2. Ebenso stürzt `lib.rs:87` bei einem Lesefehler in `updater::capture_update_startup_ack(just_updated)` per `panic!("{error}")` ab, und `lib.rs:52` bricht `share::run_exec_supervisor_if_requested` per `panic!` mit Stack-Unwind ab (während `lib.rs:30-34` und `lib.rs:37-40` Helper-Fehler sauber über `eprintln!` + `std::process::exit(1)` beenden).
- **Prüfung auf bestehende Absicherung**: `resume_background` (`lib.rs:191-194`) ruft exakt dasselbe `updater::acknowledge_update_startup()` auf und fängt `Err(error)` ohne `panic!` über `daemon::log_worker` und Exit-Code `1` ab — ein direkter Beleg, dass hier keine unverletzbare Invariante vorliegt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `frame_update.rs:32-35` bei `Err(error)` keinen `panic!` auslösen, sondern `update_startup_ack_pending = true` für einen zeitlich begrenzten Retry in den nächsten Frames (z. B. bis zu 5 s mit kurzem Backoff) beibehalten, den Fehler über `daemon::log_worker` protokollieren und bei endgültigem Fehlschlag in `self.error_msg` anzeigen.
  2. In `lib.rs:86-87` bei `Err(error)` von `capture_update_startup_ack` protokollieren (`daemon::log_worker` + `eprintln!`) und im `--updated`-Fall geordnet mit Exit-Code `1` beenden (bzw. bei regulärem Start `just_updated == false` mit `false` fortfahren); in `lib.rs:51-53` `eprintln!` + `std::process::exit(1)` analog zu den übrigen Helper-Zweigen verwenden.
  - **Null-Regression (`P1.1`–`P1.4`)**: Der Rollback-Vertrag des Updater-Helpers (`update_startup_check.txt`, `P1.1` / `P1.4`) bleibt vollständig erhalten, während transiente Sharing-Violations beim ersten Frame selbstheilend überbrückt werden.

---

### `R2-5-006` — `CMIC_MASK_UNICODE` mit `lpVerbW == NULL` führt falschen Shell-Befehl aus; zusätzlich `OleInitialize`- und `HMENU`-Lecks

- **ID**: `R2-5-006`
- **Parameter**: `P3.4`, `P5.2`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/shell_menu/os/windows.rs:60-67, 170-204, 218, 293` (`init_com`, `track_and_invoke`, `show_for_paths`, `show_background_menu`)
  - `native/crates/gui/src/lib.rs:158` (`shell_menu::init_com`)
- **Realer Auslösepfad & Auswirkung**:
  1. Wählt der Nutzer im Windows-Explorer-Kontextmenü („Weitere Optionen“ im Hauptfenster oder auf der `se Desktop`-Fläche) einen Drittanbieter-Eintrag aus, erstellt `track_and_invoke` (`shell_menu/os/windows.rs:190-198`) ein `CMINVOKECOMMANDINFOEX` mit `fMask: CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE` und `lpVerb: PCSTR(verb_id as usize as *const u8)`, lässt `lpVerbW` jedoch durch `..Default::default()` auf `PCWSTR::null()` (`0`). In Win32 gilt `IS_INTRESOURCE(0) == TRUE` (`(0 >> 16) == 0`) mit Befehls-Offset `0`. Unicode-auswertende `IContextMenu`-Shell-Extensions, die bei gesetztem `CMIC_MASK_UNICODE` `lpVerbW` lesen, sehen dadurch **Befehls-Offset `0` statt `verb_id`** (führen also den ersten Menübefehl der Extension statt des angeklickten Befehls aus) oder brechen mit Fehler ab; Zeile 199 (`let _ = cmenu.InvokeCommand(...)`) verwirft das `HRESULT` zudem stillschweigend (`P5.2`).
  2. `show_for_paths` (Zeile 218) und `show_background_menu` (Zeile 293) rufen bei jedem Rechtsklick `init_com()` (`OleInitialize(None)`) ohne zugehöriges `OleUninitialize()` auf. Da `OleInitialize` pro Thread referenzgezählt ist, erhöht jeder geöffnete Rechtsklick den Thread-OLE-Referenzzähler dauerhaft um 1.
  3. Das in Zeile 170 erzeugte `HMENU` (`CreatePopupMenu()?`) besitzt keinen RAII-Guard vor `DestroyMenu(hmenu)` (Zeile 184), sodass ein vorzeitiger Fehler-Return nach Zeile 170 das Win32-Menü-Handle leakt.
- **Prüfung auf bestehende Absicherung**: `verb_id` liegt im Bereich `1..0x7EEF` (`cmd >= ID_SHELL_FIRST && cmd < ID_OWN_OPEN`, Zeilen 185–188), sodass für `verb_id > 1` `lpVerb` (`verb_id - 1`) und `lpVerbW` (`0`) auseinanderfallen. In `docs/TODO.md` ist dies nicht als Grenze vermerkt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `CMINVOKECOMMANDINFOEX` bei numerischem Befehls-Offset ebenfalls `lpVerbW: PCWSTR(verb_id as usize as *const u16)` (`MAKEINTRESOURCEW(verb_id)`) setzen und ein fehlerhaftes `HRESULT` von `InvokeCommand` (außer `ERROR_CANCELLED`) als `Err` an den Aufrufer propagieren (`app/os/windows/platform.rs` und `desktop/os/windows/shell_actions.rs` zeigen `Err` bereits sauber an).
  2. Einen RAII-Guard `OleScope` (balanciert `OleInitialize`/`OleUninitialize` bei `S_OK`/`S_FALSE` analog zu `ComApartment` in `desktop/os/windows/mod.rs:95-110`) sowie einen `MenuGuard(HMENU)` für `DestroyMenu` einsetzen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Eigene Menüpunkte (`ID_OWN_*`) und ANSI- wie Unicode-Shell-Extensions funktionieren nahtlos ohne zusätzliche Abfragen.

---

### `R2-5-007` — Vorzeitiges STA-Thread-Ende (`OleUninitialize`) während aktivem `ReadStream`, uninitialisierter `HGLOBAL` und COM-Marshal-Leck

- **ID**: `R2-5-007`
- **Parameter**: `P3.4`, `P4.2`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/virtual_clipboard/os/windows.rs:69-77, 85-89, 136-162` (`VirtualFilesDataObject`, `build_descriptor_hglobal`, `VirtualFilesDataObject_Impl::GetData`)
  - `native/crates/gui/src/virtual_clipboard/os/local_worker.rs:28-34, 66, 116-123, 140-150` (`LifeGuard`, `run`, `marshal`, `pump`)
  - `native/crates/gui/src/virtual_clipboard/os/read_stream.rs:23-40, 239-249` (`ReadStream`, `IStream_Impl::Clone`)
  - `native/crates/gui/src/virtual_clipboard/os/remote/worker.rs:220-231` (`marshal`)
  - Kontrast-Beleg im selben Modul: `native/crates/gui/src/virtual_clipboard/os/remote/data_object.rs:57, 99` und `native/crates/gui/src/virtual_clipboard/os/remote/stream.rs:43, 361` (geteiltes `Arc<LifeToken>` über DataObject und alle Streams).
- **Realer Auslösepfad & Auswirkung**:
  1. **Vorzeitiger STA-Abbruch bei lokalem gefiltertem Virtual-Clipboard**: Kopiert der Nutzer unter Windows eine gefilterte oder rekursive lokale Dateiauswahl (`start_filtered_preparation`) und fügt sie im Windows-Explorer ein, marshalt `local-virtual-files` (`local_worker.rs`) `VirtualFilesDataObject` und pro Datei einen `ReadStream` aus seinem STA-Apartment. Anders als `RemoteStream` hält `ReadStream` (`read_stream.rs:23-29`) **keinen** `Arc<LifeGuard>` des STA-Threads; allein `VirtualFilesDataObject` (`windows.rs:73`) besitzt den `LifeGuard`. Sobald während eines größeren Kopiervorgangs irgendein Programm neuen Text in die Zwischenablage schreibt (oder der Zielprozess `IDataObject` nach Erhalt des `IStream`-Proxys freigibt), droppt `VirtualFilesDataObject`, `LifeGuard::drop` postet `WM_QUIT`, und der STA-Thread ruft `OleUninitialize()` auf (`local_worker.rs:66`), während Explorer noch aus dem `IStream`-Proxy liest — der Kopiervorgang bricht mitten in der Datei mit `CO_E_OBJNOTCONNECTED` / `RPC_E_SERVER_DIED` ab.
  2. **Uninitialisierter `HGLOBAL` & `HGLOBAL`-Leck (`virtual_clipboard/os/windows.rs:85-89, 150-160`)**: Im `preferred_effect`-Zweig von `GetData` (Zeilen 150–160) wird bei `GlobalLock(h).is_null()` der 4-Byte-Puffer nicht beschrieben, aber trotzdem `Ok(STGMEDIUM { hGlobal: h, ... })` mit uninitialisiertem Speicher an OLE zurückgegeben! In `build_descriptor_hglobal` (Zeilen 85–89) fehlt bei `ptr.is_null()` der Aufruf von `GlobalFree(hglobal)`.
  3. **COM-Stub- und STA-Thread-Leck bei `Seek`-Fehler nach `CoMarshalInterface` (`remote/worker.rs:220-231` und `local_worker.rs:116-123`)**: Schlägt `stream.Seek(0, STREAM_SEEK_SET, None)?` nach erfolgreichem `CoMarshalInterface` fehl, wird `CoReleaseMarshalData(&stream)` nicht aufgerufen; die in der COM-Stub-Tabelle gehaltene Referenz auf das DataObject verhindert dauerhaft das Droppen von `LifeToken`/`LifeGuard` und leakt den STA-Thread.
- **Prüfung auf bestehende Absicherung**: `virtual_clipboard/os/remote/stream.rs:43, 361` beweist, dass das Projekt genau dieses STA-Lebensdauerproblem für Remote-Streams bereits erkannt und per `Arc<LifeToken>` gelöst hat, die identische Korrektur in `read_stream.rs` für lokale virtuelle Streams jedoch fehlt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. `LifeGuard` in `Arc<LifeGuard>` fassen und sowohl in `VirtualFilesDataObject` als auch in `ReadStream::from_path_with_chunk` und `ReadStream::Clone` mitführen, damit der STA-Thread erst endet, wenn DataObject **und** alle offenen `ReadStream`-Instanzen freigegeben sind.
  2. In `virtual_clipboard/os/windows.rs:152-158` bei `GlobalLock(h).is_null()` `GlobalFree(h)` aufrufen und `Err` zurückgeben (ebenso `GlobalFree(hglobal)` in Zeile 87); in `marshal` (`remote/worker.rs:228`, `local_worker.rs:120`) bei `Seek`-Fehler `let _ = CoReleaseMarshalData(&stream);` vor der Rückgabe ausführen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Reine Lebensdauer- und Fehlerpfad-Härtung innerhalb des Windows-Virtual-Clipboards ohne Schnittstellenänderung.

---

### `R2-5-008` — Tab-übergreifende Entführung asynchroner Remote-/Cloud-/Tresor-Verbindungen (`connect_rx`) und verworfene Hintergrund-Tab-Scanfehler

- **ID**: `R2-5-008`
- **Parameter**: `P4.2`, `P5.2`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/drains_connect.rs:47-70, 179-256` (`App::drain_inactive_tabs`, `App::start_connect`, `App::drain_connect`)
  - `native/crates/gui/src/app/core/cloud_ui_core.rs:35-65` (`App::open_gdrive_location`)
  - `native/crates/gui/src/app/os/shared/vault_open.rs:170-191` (`App::open_vault_location`)
  - `native/crates/gui/src/app/core/share.rs:331-338, 396-410` (`App::share_open_context_key`, `App::drain_share_events`)
- **Realer Auslösepfad & Auswirkung**:
  1. Startet der Nutzer in Tab 0 eine SFTP-, FTP-, FTPS-, WebDAV-, SMB-, Google-Drive- oder Tresor-Verbindung (`start_connect`, `open_gdrive_location`, `open_vault_location`), legt `App` den Empfänger in `self.connect_rx` ohne Zuordnung zur Ursprungs-Tab-Identität ab. Wechselt der Nutzer während des mehrsekündigen Handshakes auf Tab 1, weist `drain_connect` (`drains_connect.rs:249-251`) `self.remote = Some(state)` und `self.start_scan(...)` **dem gerade aktiven Tab 1** zu und überschreibt dessen Ansicht, während Tab 0 unverändert bleibt. Beim Share-Öffnen (`share.rs:331-338`) prüft `share_open_context_key` nur den Pfadtext (z. B. `"local|"` auf der Startseite), sodass zwei Startseiten-Tabs kollidieren und ein Tab-Wechsel auf einen lokalen Ordner das Öffnen still verwirft.
  2. In `App::drain_inactive_tabs` (`drains_connect.rs:48-57`) wird für jeden Hintergrund-Tab `let mut err = None;` an `drain_scan_channel_with_denied` übergeben und am Ende der Iteration verworfen (`TabState` besitzt kein `error_msg`-Feld); auch `note_scan_finished` wird nicht aufgerufen. Schlägt der Verzeichnis-Scan eines Hintergrund-Tabs fehl (Netzwerkabbruch, Berechtigungsfehler, Timeout), sieht der Nutzer beim Zurückwechseln auf diesen Tab keinerlei Fehlermeldung (`P5.2`).
- **Prüfung auf bestehende Absicherung**: `TabState` (`state.rs:58-77`) besitzt zwar bereits ein eigenes `scan_handle`, aber weder ein `error_msg: Option<String>` noch eine stabile `tab_id: u64` für `connect_rx` und `share_open_rx`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Vergabe einer monotonen `tab_id: u64` je `TabState` sowie Ergänzung von `TabState.error_msg: Option<String>` (das beim Tab-Wechsel in `save_active_tab` / `load_tab` synchronisiert wird).
  2. Bindung von `connect_rx` und `share_open_rx` an die auslösende `tab_id`: Ist der Ziel-Tab beim Eintreffen aktiv, wird `self.remote` + `self.start_scan` ausgeführt; ist er inaktiv, werden `tab.remote`, `tab.root_path` und `tab.scan_handle` (bzw. bei Fehler `tab.error_msg`) direkt auf dem Ziel-Tab aktualisiert; wurde der Ziel-Tab inzwischen geschlossen, wird das Ergebnis sauber verworfen.
  3. Speicherung von `err` in `tab.error_msg` in `drain_inactive_tabs`.
  - **Null-Regression (`P1.1`–`P1.4`)**: Reine In-Memory-Tab-Zuordnung; `tabs.txt` und alle Nutzer-Workflows bleiben unverändert kompatibel.

---

### `R2-5-009` — Permanenter Kanal-Deadlock und endlose 750-ms-Repaint-Schleife in Quick Share bei `TryRecvError::Disconnected`

- **ID**: `R2-5-009`
- **Parameter**: `P4.2`, `P5.2`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/quickshare_state.rs:138-145, 150-201, 228-236, 246-257` (`QuickShareUiState::is_active`, `QuickShareUiState::drain`, `QuickShareUiState::spawn_cmd`)
- **Realer Auslösepfad & Auswirkung**:
  1. `QuickShareUiState::drain` (Zeilen 156–164) und `QuickShareUiState::spawn_cmd` (Zeilen 247–256) tragen `self.poll_rx = Some(rx)` bzw. `self.cmd_rx = Some(rx)` ein, **bevor** `std::thread::Builder::new()...spawn(...)` aufgerufen wird, und ignorieren das `spawn`-Resultat mit `let _ =`.
  2. Beim Abholen der Ergebnisse behandeln Zeilen 167–178 und 179–196 ausschließlich `if let Ok(result) = rx.try_recv()`, nicht jedoch `Err(mpsc::TryRecvError::Disconnected)`.
  3. Schlägt `spawn` unter Ressourcenknappheit fehl (sodass `tx` sofort beim Verlassen von `spawn_cmd`/`drain` gedroppt wird) oder bricht der Worker-Thread durch eine Panic ab, bleibt `cmd_rx` bzw. `poll_rx` für die gesamte restliche Programmlaufzeit `Some(...)` im Zustand `Disconnected`: `busy()` (`self.cmd_rx.is_some()`, Zeile 229) sperrt dauerhaft jede weitere Quick-Share-Aktion, `poll_rx` startet nie wieder einen Status-Poll, `self.error` bleibt leer (`P5.2`), und `is_active()` (Zeile 143) erzwingt über `frame_update.rs:254` bis zum Beenden der App alle 750 ms unnötige UI-Repaints.
- **Prüfung auf bestehende Absicherung**: `QuickShareUiState::reset_for_hide` (`quickshare_state.rs:238-240`) leert nur `send_target_label` und `pin_input`, nicht jedoch `cmd_rx` oder `poll_rx`; selbst Schließen und Wiederöffnen des Quick-Share-Fensters hebt die Blockade nicht auf.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. `spawn`-Rückgabewert in `drain` und `spawn_cmd` auswerten: erst bei `Ok(_)` `poll_rx`/`cmd_rx` setzen, bei `Err(e)` sofort `self.error = Some(format!("Quick Share Worker konnte nicht starten: {e}"))` setzen.
  2. In `drain()` sowohl für `poll_rx` als auch für `cmd_rx` explizit auf `Ok(result)`, `Err(TryRecvError::Empty)` und `Err(TryRecvError::Disconnected)` matchen und bei `Disconnected` den jeweiligen Receiver auf `None` zurücksetzen sowie bei `cmd_rx` eine klare Fehlermeldung in `self.error` eintragen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Ändert kein Protokoll und keine Einstellung; behebt ausschließlich den permanenten UI-Lockout im Fehlerfall.

---

### `R2-5-010` — Stille Fehler bei `screen_stop`, fehlender Row-Shift-Schutz im Bildschirm-Tab und permanente Button-Sperre im Consent-Fenster

- **ID**: `R2-5-010`
- **Parameter**: `P3.3`, `P5.2`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/share_screen_tab_ui.rs:115-130, 190-205` (`show`, `decide`, `stop`)
  - `native/crates/gui/src/app/core/access_consent_ui.rs:112-134, 215-218, 280-289` (`ConsentWindow::answer`, `ConsentWindow::buttons`, `ConsentWindow::on_exit`)
- **Realer Auslösepfad & Auswirkung**:
  1. **Stiller Fehlschlag beim Entzug einer aktiven Bildschirm-/Steuerungssitzung (`P3.3`, `P5.2`)**: Klickt der überwachte Nutzer im Tab „Freigeben → Bildschirm“ bei einer laufenden Sitzung auf **„Beenden“**, verwirft `share_screen_tab_ui::stop` (`share_screen_tab_ui.rs:199-205`) sowohl den Thread-Spawn-Fehler als auch das `Result` von `crate::daemon::screen_stop(session)` per `let _ =` ohne Rückkanal an `TabState.error` und ohne UI-Wakeup. Schlägt der Daemon-IPC-Aufruf fehl, bleibt die fremde Bildschirmübertragung oder Fernsteuerung aktiv, ohne dass dem Nutzer ein Fehler gemeldet wird. Dasselbe gilt für `decide` (`share_screen_tab_ui.rs:190-197`, `let _ = crate::daemon::decide_access_approval(...)`).
  2. **Fehlende `ARM_DELAY`- und Kontextprüfung im eingebetteten Bildschirm-Tab (`P3.3`)**: Während das separate Consent-Fenster (`access_consent_ui.rs:188, 216`) „Diesmal erlauben“ und „Immer erlauben“ erst freischaltet, wenn `approval_context_complete(request)` erfüllt ist **und** `ARM_DELAY` (400 ms) abgelaufen ist, rendert `share_screen_tab_ui.rs:117-125` beide Erlauben-Buttons sofort scharf und ungeprüft, obwohl derselbe Tab jede Sekunde (`POLL_INTERVAL = 1 s`, Zeile 23) neu befüllt wird und neue Anfragen die Zeilen unter dem Mauszeiger verschieben können.
  3. **Permanente Sperre des Consent-Fensters bei Spawn-Fehler (`access_consent_ui.rs:118-133, 283`)**: `ConsentWindow::answer` setzt `self.state.sending = Some(decision)` **vor** `let _ = Builder::new()...spawn(...)`. Scheitert `spawn`, bleibt `sending` dauerhaft `Some(...)`, deaktiviert alle drei Buttons (`busy == true`) und verhindert beim Schließen des Fensters in `on_exit` (Zeile 283: `if self.state.sending.is_none()`) sogar das automatische `AllowDecision::Deny`.
- **Prüfung auf bestehende Absicherung**: `TabState` in `share_screen_tab_ui.rs:28-33` besitzt bereits ein `error: Option<String>`-Feld (Zeile 32, gerendert in Zeile 87), das von `stop` und `decide` jedoch überhaupt nicht angebunden wird.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `share_screen_tab_ui.rs` Ergebnisse von `screen_stop` und `decide_access_approval` über einen Ergebnis-Kanal an `TabState` zurückmelden, bei `Err` in `state.error` anzeigen und sofort einen neuen Poll anstoßen.
  2. Im Bildschirm-Tab dieselbe `approval_context_complete(&request)`-Prüfung und ein `first_seen_at: HashMap<String, Instant>` mit 400 ms `ARM_DELAY` für neu erschienene Anfrage-IDs anwenden wie in `access_consent_ui.rs:216`.
  3. In `ConsentWindow::answer` `self.state.sending` erst nach erfolgreichem `spawn` setzen und bei `Err(error)` `self.state.sending = None` sowie `self.state.error = Some(...)` setzen, damit „Ablehnen“ und `on_exit`-Auto-Deny funktionsfähig bleiben.
  - **Null-Regression (`P1.1`–`P1.4`)**: Keine neue Nutzerhürde (`P1.2`, gleiches 400-ms-Arming wie im bestehenden Consent-Dialog) und keine Änderung am IPC-Protokoll (`P1.3`).

---

### `R2-5-011` — Dateiaktions-Grenzfälle: Windows-Explorer-`/select,`-Kommabruch, defektes Remote-Root-Rename, Linux-`\`-Bruch und Remote-Lokator in `confirm_copy`

- **ID**: `R2-5-011`
- **Parameter**: `P5.3`, `P3.1`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/os/windows/platform.rs:67-72` (`reveal_in_os_explorer`)
  - `native/crates/gui/src/app/os/shared/file_actions.rs:331-355, 386-390, 400-434` (`App::commit_rename`, `App::confirm_copy`)
  - `native/crates/gui/src/app/core/copy_dialog.rs:39-48` (`App::ui_copy_dialog`)
- **Realer Auslösepfad & Auswirkung**:
  1. **Windows „Im Explorer zeigen“ bei Pfaden mit Komma (`app/os/windows/platform.rs:67-72`)**: `Command::new("explorer.exe").arg(format!("/select,{}", p))` übergibt `/select,<Pfad>` als einzelnes Prozessargument. Enthält der Ordner- oder Dateiname ein Komma (etwa `C:\Projekte\Bericht, Q4.pdf`), umschließt Rusts `Command::arg` wegen des Leerzeichens das gesamte Token inklusive `/select,` mit Anführungszeichen bzw. trennt `explorer.exe` intern am Komma, woraufhin Windows Explorer nicht die Datei markiert, sondern den Standardordner öffnet.
  2. **Remote-Umbenennen im Wurzelverzeichnis `"/"` und fehlende `.`/`..`-Abweisung (`file_actions.rs:331-345`)**: Für einen Eintrag direkt unter `"/"` (z. B. `old = "/bericht.txt"`) liefert `old_fwd.rsplit_once('/')` `Some(("", "bericht.txt"))`. Zeile 334 (`if parent.is_empty() { draft.clone() }`) erzeugt daraus `new_fwd = "neu.txt"` **ohne führenden `/`**, sodass `backend.rename("/bericht.txt", "neu.txt")` auf SFTP/WebDAV/Share/Vault entweder abgewiesen wird oder die Datei in das relative Arbeitsverzeichnis des Remote-Servers verschiebt. Außerdem blockiert Zeile 320 zwar `/` und `\`, lässt aber `draft == "."` und `draft == ".."` ungeprüft an das Remote-Backend durch.
  3. **Lokales Umbenennen unter Linux bei Dateinamen mit `\` (`file_actions.rs:386-390`)**: Nach erfolgreichem lokalem `rename_no_replace` konvertieren Zeilen 386–387 `old_pb` und `new_pb` pauschal mit `.replace('\\', "/")` statt mit `local_path_text`, wodurch unter Linux gültige Dateinamen mit literalem `\` im Selektions- und Cursor-Zustand verfälscht werden.
  4. **Manuelle Eingabe eines Remote-Lokators in „Kopieren/Verschieben nach…“ (`file_actions.rs:400-434`)**: Tippt oder fügt der Nutzer in das Textfeld `copy_dest` (`copy_dialog.rs:39`) direkt einen Remote-Lokator wie `sftp://server/ziel` oder `share://...` ein (ohne über „Durchsuchen…“ `copy_dest_place` zu setzen), fällt `confirm_copy` in Zeile 416 auf `TransferPlace::local()` zurück und ruft `LocalBackend::create_dir_all("sftp://server/ziel")` auf — unter Linux wird dadurch im aktuellen Arbeitsverzeichnis ein lokaler Ordner `./sftp:/server/ziel` angelegt!
- **Prüfung auf bestehende Absicherung**: `copy_dialog.rs:39-41` setzt `self.copy_dest_place = None`, sobald das Textfeld editiert wird, löst den eingegebenen Text in `confirm_copy` aber nicht über `connect::resolve_endpoint` auf.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `app/os/windows/platform.rs:67-72` die Win32-Shell-API `SHParseDisplayName` + `SHOpenFolderAndSelectItems` (mit `CoTaskMemFree`/`ILFree`) verwenden, die beliebige Sonderzeichen, Leerzeichen, Kommas und Unicode-Pfade exakt adressiert.
  2. In `commit_rename` (`file_actions.rs:320, 331-339`) `draft == "." || draft == ".."` abweisen, bei `old_fwd.starts_with('/') && parent.is_empty()` `format!("/{draft}")` bilden und in Zeilen 386–387 `local_path_text(&old_pb)` / `local_path_text(&new_pb)` verwenden.
  3. In `confirm_copy` (`file_actions.rs:405-425`) bei `copy_dest_place.is_none()` prüfen, ob `dest` ein bekanntes Remote-Schema (`://`) trägt: falls ja, über `crate::connect::resolve_endpoint(&dest)` asynchron/sauber als `TransferPlace::remote` auflösen (oder vor lokalem `create_dir_all` abfangen), niemals an `LocalBackend::create_dir_all` übergeben.
  - **Null-Regression (`P1.1`–`P1.4`)**: Lokale Pfade und der Ordnerwähler funktionieren unverändert; eingegebene Remote-Lokatoren erfüllen nun zusätzlich den gemeinsamen `EndpointSpec`-Vertrag.

---

### `R2-5-012` — Fehlende Ledger-First-Sicherung, unbegrenzter Thread-Spawn auf `desktop.sock` und permanenter Ausfall von `gnome-accept`

- **ID**: `R2-5-012`
- **Parameter**: `P4.1`, `P5.2`, `P3.5`, `P4.4`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/desktop/os/linux_os/gnome_steward.rs:174-218, 255-279` (`GnomeSteward::ensure`, `GnomeSteward::take_over_foreign`, `GnomeSteward::record`, `GnomeSteward::forget`)
  - `native/crates/gui/src/desktop/os/linux_os/gnome_channel.rs:88-111` (`GnomeListener::bind_with`)
  - Kontrast-Beleg im Windows-Adapter: `native/crates/gui/src/desktop/os/windows/shell_parts.rs:5-9, 108-140` (`ShellParts::apply_nav_pane`)
- **Realer Auslösepfad & Auswirkung**:
  1. **Ledger-nach-Mutation und verworfene Schreibfehler (`P4.1`, `P5.2`)**: Im Windows-Adapter (`shell_parts.rs:108-135`) wird jeder Ledger-Eintrag zwingend **vor** der Systemänderung unter `state.lock` nach `state.json` geschrieben und bei Schreibfehler keine Systemänderung vorgenommen. Im Linux-GNOME-Adapter installiert `GnomeSteward::ensure` (`gnome_steward.rs:179-184`) dagegen zuerst die Extension und deaktiviert in `take_over_foreign` (`gnome_steward.rs:208-212`) zuerst die fremde Desktop-Icons-Extension des Nutzers per D-Bus, um erst hinterher `self.record(entry)` aufzurufen. `record` (Zeilen 256–268) und `forget` (Zeilen 272–278) brechen bei einem `lock()`-Fehler kommentarlos ab und verwerfen `self.dir.write_state(&state)` mit `let _ =`! Scheitert `lock()` oder `write_state()`, ist die Desktop-Icons-Extension des Nutzers abgeschaltet, fehlt aber in `state.ledger`, sodass weder `restore_foreign()` noch `se desktop disable` / `se desktop remove` den ursprünglichen GNOME-Zustand jemals wiederherstellen.
  2. **Unbegrenzter Thread-pro-Verbindung-Spawn, `EMFILE`-CPU-Spin und permanenter Listener-Ausfall (`gnome_channel.rs:91-110`, `P3.5`, `P4.4`)**:
     - `for stream in listener.incoming().flatten()` (Zeile 101) dreht bei File-Descriptor-Erschöpfung (`EMFILE`/`ENFILE`) ohne Schlafpause mit 100 % CPU-Last, weil `incoming()` fortlaufend `Some(Err(...))` liefert.
     - Jede eingehende Verbindung auf `desktop.sock` startet ohne Obergrenze einen neuen OS-Thread `gnome-hello` (der bis zu `HELLO_WAIT = 5 s` lebt). Schlägt ein einziger `thread::Builder::spawn` fehl (`if spawned.is_err() { return; }`, Zeilen 106–108), **beendet sich der `gnome-accept`-Thread endgültig**, während `GnomeSteward.listener` `Some(...)` bleibt (`gnome_steward.rs:149: if self.listener.is_some() { return true; }`). Danach kann sich kein GNOME-Flächenprozess mehr verbinden, ohne dass `GnomeSteward` den toten Listener erkennt oder neu bindet.
- **Prüfung auf bestehende Absicherung**: `RuntimeFiles::socket_path()` liegt unter `$XDG_RUNTIME_DIR/smart-explorer/desktop.sock`; Prozesse derselben UID (einschließlich lokaler Hilfsprozesse) können `desktop.sock` erreichen. Weder ein Semaphore/Counter für `gnome-hello` noch eine Überwachung des `gnome-accept`-Threads existiert.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `GnomeSteward` exakt das Ledger-First-Muster aus `desktop/os/windows/shell_parts.rs:108-135` übernehmen: vor `install` und vor `take_over` unter `self.dir.lock()` den `LedgerEntry` nach `state.json` persistieren (bei Fehler abbrechen und in `shell.log` protokollieren statt `let _ =`).
  2. In `GnomeListener::bind_with` die Anzahl gleichzeitiger `gnome-hello`-Handshakes begrenzen (z. B. maximal 16 gleichzeitige Handshakes über `Arc<AtomicUsize>`), bei `incoming()`-Fehlern kurz pausieren (50 ms Backoff gegen `EMFILE`-Spin), bei `spawn`-Fehler nur den einzelnen `stream` schließen statt `gnome-accept` mit `return;` zu beenden, und das Socket-Verzeichnis vor `UnixListener::bind` bereits mit Modus `0o700` sicherstellen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Das `desktop.sock`-Greeting-Protokoll (`PROTOCOL = 1`) und `state.json`-Schema bleiben 100 % unverändert (`P1.1`, `P1.3`).

---

### `R2-5-013` — Synchroner Dateibaum-Walk (`recovery_session_count`) in jedem Render-Frame sowie synchrone Daemon-IPC auf dem UI-Thread

- **ID**: `R2-5-013`
- **Parameter**: `P4.2`, `P4.3`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/temp_recovery_ui.rs:14-16` (`App::ui_temp_recovery_settings_row`)
  - `native/crates/gui/src/app/os/shared/remote_helpers/recovery.rs:88-90, 128-184` (`recovery_session_count`, `recovery_inventory`, `session_has_payload`)
  - `native/crates/gui/src/app/os/shared/vault_open.rs:50, 199, 298, 332, 340` (`vault_drive_for_edit`, `open_vault_location`, `drain_vault_mount`, `open_vault_in_system_explorer`)
  - `native/crates/gui/src/app/core/quickshare_state.rs:241-244` (`QuickShareUiState::release_lease_on_exit`)
- **Realer Auslösepfad & Auswirkung**:
  1. Ist in den Einstellungen der Speicher-Abschnitt geöffnet, ruft `ui_temp_recovery_settings_row` (`temp_recovery_ui.rs:15`) **in jedem einzelnen Render-Frame** synchron `recovery_session_count()` → `recovery_inventory()` auf. `recovery_inventory()` traversiert das System-Temp-Verzeichnis, prüft für jede verwaiste `se-*`-Sitzung per `session_has_payload` rekursiv bis zu `MAX_WALK_ENTRIES = 100_000` Dateisystemeinträge und führt für leere Verzeichnisse synchron `remove_owned_tree` mitten im UI-Frame aus — auf langsamen SSDs, Antivirus-überwachten Temp-Ordnern oder großen Temp-Sitzungen ruckelt oder friert die GUI massiv ein.
  2. In `vault_open.rs` führt der UI-Thread synchrone Daemon-IPC-Aufrufe (`daemon::mount_path_for` in Zeilen 50, 199, 332 und `daemon::list_mounts` in Zeile 340) sowie mitten in der Frame-Drain-Funktion `drain_vault_mount` (Zeile 298) einen blockierenden nativen OS-Dialog `confirm_yes_no` aus (der die gesamte egui-Event-Loop und Repaints einfriert). Beim Beenden ruft `quickshare_state.rs:242` zudem synchron `daemon::quickshare_release_discovery_lease` auf dem UI-Thread auf.
- **Prüfung auf bestehende Absicherung**: `recovery_session_count()` besitzt keinerlei Caching oder Hintergrund-Worker (anders als `open_temp_recovery_dialog` in `temp_recovery_ui.rs:34`, das ebenfalls synchron `recovery_inventory()` aufruft, aber zumindest nur einmal beim Klick).
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Die Ermittlung von `recovery_session_count` / `recovery_inventory` in einen gecachten Hintergrund-Task verlagern (einmalig beim Öffnen der Einstellungsseite sowie nach Abschluss eines Bereinigungslaufs aktualisiert, niemals pro Render-Frame).
  2. In `vault_open.rs` `mount_path_for` / `list_mounts` in den bereits vorhandenen asynchronen Worker-Pfad (`connect_rx` / `vault_mount_rx`) verschieben und anstelle des synchronen OS-Modaldialogs `confirm_yes_no` in `drain_vault_mount` einen nicht-blockierenden egui-Zustand im bestehenden Tresor-UI verwenden (mit identischem Wortlaut, ohne neuen zusätzlichen Dialogfall einzuführen); `quickshare_release_discovery_lease` mit kurzem Timeout bzw. über bestehenden Hintergrund-Abbau entkoppeln.
  - **Null-Regression (`P1.1`–`P1.4`)**: Gleiche Funktionalität ohne UI-Freezes und ohne neue Nutzerabfragen.

---

### `R2-5-014` — Verlust von `default_manager_backup.txt` bei Registry-Fehler in `shell_register` und `remove_dir_all` ohne `local_access` in `DesktopDir`

- **ID**: `R2-5-014`
- **Parameter**: `P5.2`, `P1.1`, `P3.1`
- **Schweregrad**: `K1 (Hoch)`
- **Code-Beleg**:
  - `native/crates/gui/src/shell_register/os/windows.rs:47-54, 152-213` (`backup_path`, `enable_default_manager`, `disable_default_manager`)
  - `native/crates/gui/src/desktop/os/shared/store.rs:218-229` (`DesktopDir::delete_all`)
- **Realer Auslösepfad & Auswirkung**:
  1. **Unwiederbringlicher Verlust des vorherigen Windows-Ordner-Handlers (`shell_register/os/windows.rs:180-213`, `P1.1`, `P5.2`)**: Schaltet der Nutzer „Als Standard-Dateimanager“ wieder aus (oder läuft `--unregister`), ignoriert `disable_default_manager` alle Fehler beim Zurückschreiben des gesicherten vorherigen Handlers (`let _ = cmd.set_value("", prev);`, Zeile 193) und beim Entfernen des `Directory\shell\open`-Schlüssels (`let _ = hkcu.delete_subkey_all(...)`, Zeile 197), **löscht danach in Zeile 210 (`let _ = std::fs::remove_file(bp);`) aber trotzdem bedingungslos die Sicherungsdatei `default_manager_backup.txt`**, und gibt `Ok(())` zurück! Tritt während des Registry-Zugriffs ein Fehler auf (z. B. Policy-/GPO-Sperre oder geöffneter exklusiver Handle), meldet die GUI Erfolg, während das Backup des ursprünglichen Dateimanagers (etwa Total Commander, Directory Opus oder ein eigener Explorer-Wrapper) endgültig gelöscht ist. Zusätzlich ermittelt `backup_path()` (Zeilen 47–54) den Pfad manuell über `std::env::var_os("APPDATA")` und schreibt mit nicht-atomarem `std::fs::write` (Zeile 161), statt `crate::support_dirs::app_data_file` und `write_private_atomic` zu nutzen.
  2. **Rekursives Löschen ohne `local_access`-Confinement und Windows-Directory-Symlink-Fehler (`desktop/os/shared/store.rs:218-229`, `P3.1`)**: `DesktopDir::delete_all` ruft direkt `std::fs::remove_dir_all(&self.root)` auf, statt den projektspezifischen Handle-/Reparse-gesicherten Löscher `crate::local_access::remove_owned_tree` zu verwenden (`AGENTS.md`: „Recursive delete code must never follow symlink, junction, or reparse-point children out of the authorized root“). Ist `&self.root` unter Windows selbst ein Directory-Symlink (`FileType::is_symlink_dir()`, für den `meta.is_dir()` in Rust `false` liefert), ruft Zeile 224 `std::fs::remove_file(&self.root)` (`DeleteFileW`) auf, was unter Windows auf Verzeichnis-Symlinks mit `ERROR_ACCESS_DENIED` fehlschlägt.
- **Prüfung auf bestehende Absicherung**: `app/os/shared/remote_helpers/recovery.rs:116` nutzt bereits `crate::local_access::remove_owned_tree` genau für diesen Zweck; `desktop/os/shared/store.rs` umgeht diese Funktion.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `shell_register/os/windows.rs` Fehler von `set_value` und `delete_subkey_all` (außer `ErrorKind::NotFound`) sammeln und als `Err` zurückgeben; `default_manager_backup.txt` **nur dann** löschen, wenn die Wiederherstellung beider Registry-Klassen (`Directory` und `Drive`) vollständig erfolgreich war. Für `backup_path()` `crate::support_dirs::app_data_file("default_manager_backup.txt")` mit Lese-Fallback auf den alten `%APPDATA%\SmartExplorer\default_manager_backup.txt`-Pfad und `write_private_atomic` beim Schreiben verwenden.
  2. In `DesktopDir::delete_all` `crate::local_access::remove_owned_tree(&self.root)` verwenden (sowie einen Verzeichnis-Link an `&self.root` plattformgerecht als Link ohne Traversierung entfernen).
  - **Null-Regression (`P1.1`–`P1.4`)**: Bestehende `default_manager_backup.txt`-Dateien unter `%APPDATA%\SmartExplorer` werden durch den Lese-Fallback weiterhin gefunden (`P1.1`).

---

### `R2-5-015` — Stream-Leck bei `screen-viewer-send`-Spawn-Fehler, unbegrenzter Input-Kanal, unabbrechbares `clip-prepare` und X11-Watch-Thread-Leck

- **ID**: `R2-5-015`
- **Parameter**: `P4.2`, `P4.3`, `P3.5`
- **Schweregrad**: `K2 (Mittel)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/screen_decode_run.rs:55, 136-162` (`run`, `spawn_sender`)
  - `native/crates/gui/src/app/core/screen_session.rs:327` (`ViewerSession::open`)
  - `native/crates/gui/src/app/os/shared/clipboard_lifecycle.rs:36-40, 88-98, 283-288` (`App::cancel_clipboard_preparation`, `App::start_filtered_preparation`, `prepare_filtered_clipboard`)
  - `native/crates/gui/src/app/os/shared/clipboard_materialize.rs:22-30` (`App::materialize_long_clipboard`)
  - `native/crates/gui/src/desktop/os/linux_os/x11_surface.rs:252, 273-290` (`watch`)
- **Realer Auslösepfad & Auswirkung**:
  1. Schlägt in `screen_decode_run::spawn_sender` (`screen_decode_run.rs:143-162`) `thread::Builder::spawn` fehl (`let _ =`), wird der Schließ-Callback `close` unaufgerufen gedroppt; der Netzwerk-Stream bleibt offen und `screen-viewer-decode` blockiert in `stream.next()`. Zudem nutzt `ViewerSession::open` (`screen_session.rs:327`) einen unbegrenzten `mpsc::channel()` für ausgehende `ViewerFrame`-Nachrichten, sodass sich Mausbewegungs-Events bei stockendem Socket unbegrenzt im Speicher ansammeln können.
  2. `prepare_filtered_clipboard` (`clipboard_lifecycle.rs:287`) übergibt ein konstantes `&AtomicBool::new(false)` an `collect_recursive_with_access`. Bricht `cancel_clipboard_preparation()` eine laufende Vorbereitung ab (etwa weil der Nutzer `Strg+C` auf einer neuen Auswahl drückt), laufen `clip-prepare` (bis zu 1.000.000 Dateien) und `clip-long-paths` (`download_clipboard_snapshot`) unabbrechbar im Hintergrund weiter.
  3. `x11_surface::watch` (`x11_surface.rs:252, 273-290`) abonniert `EventMask::STRUCTURE_NOTIFY` auf dem X11-Fenster, ignoriert aber `Event::DestroyNotify` (`_ => {}`), sodass seine separate `RustConnection` (die `root`-Events abonniert hat) bei Fensterzerstörung innerhalb eines weiterlaufenden Prozesses endlos weiterläuft.
- **Prüfung auf bestehende Absicherung**: Keiner der drei Pfade besitzt derzeit ein verbundenes `AtomicBool`-Abbruchflag bzw. einen `DestroyNotify`-Ausstieg.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. In `spawn_sender` `close` außerhalb oder über einen `ScopeGuard` halten, sodass `(close)()` bei `spawn`-Fehler sofort ausgeführt wird, und den ausgehenden Viewer-Kanal kapazitätsbegrenzt gestalten (mit Koaleszierung/Drop veralteter `PointerMove`-Frames bei vollem Puffer, während Tasten-Releases und `Bye` erhalten bleiben).
  2. Ein `Arc<AtomicBool>` in `ClipboardPreparation` speichern, in `cancel_clipboard_preparation()` und `prepare_for_exit()` auf `true` setzen und an `collect_recursive_with_access` sowie `download_clipboard_snapshot` durchreichen.
  3. In `x11_surface::watch` bei `Event::DestroyNotify(event) if event.window == window` geordnet mit `return Ok(())` beenden.
  - **Null-Regression (`P1.1`–`P1.4`)**: Keine Protokoll- oder Bedienungsänderung; reduziert ausschließlich Speicher-, Socket- und Hintergrund-I/O-Verbrauch.

---

### `R2-5-016` — Stilles Verwerfen von `write_session_marker`-Fehlern und nicht-atomares Schreiben der Temp-Sitzungsmarke

- **ID**: `R2-5-016`
- **Parameter**: `P5.2`, `P4.1`
- **Schweregrad**: `K2 (Mittel)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/os/shared/remote_helpers/temp.rs:15-21, 56-68` (`init_temp_session`, `write_session_marker`)
  - `native/crates/gui/src/app/os/shared/remote_helpers/recovery.rs:139-145` (`recovery_inventory`)
- **Realer Auslösepfad & Auswirkung**:
  1. `init_temp_session` (`temp.rs:19`) verwirft Schreibfehler beim Anlegen von `.se-session.txt` mit `let _ = write_session_marker(&dir);`, und `write_session_marker` (`temp.rs:66`) schreibt nicht-atomar mit `std::fs::write(&path, body)`.
  2. Fehlt `.se-session.txt` oder liegt sie nach einem Crash halbgeschrieben vor, kann `session_marker_is_live(&path)` (`recovery.rs:139`) die PID-/Prozess-Lebensprüfung nicht durchführen und fällt ausschließlich auf das Verzeichnis-Änderungsdatum (`!session_dir_is_fresh(&path)`) zurück: eine noch laufende, länger geöffnete Smart-Explorer-Instanz ohne lesbare Sitzungsmarke kann dadurch von einer zweiten Instanz fälschlich als verwaiste Fremdsitzung inventarisiert werden.
- **Prüfung auf bestehende Absicherung**: `write_session_marker` wird nur einmalig pro `SESSION_TEMP_DIR`-Initialisierung aufgerufen und bei Fehler nie wiederholt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. `write_session_marker` über `crate::support_dirs::write_private_atomic` schreiben und bei einem Fehler in `init_temp_session` protokollieren sowie beim Anlegen eines Sitzungs-Unterordners (`session_temp_subdir`) bei fehlender `.se-session.txt` das Schreiben der Marke nachholen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Format von `.se-session.txt` (`pid=...`, `started_ms=...`) bleibt identisch.

---

### `R2-5-017` — Plattform-`#[cfg]`-, `cfg!`- und Inline-GL-FFI-Lecks in 20 Produktionsdateien unter `app/core/`

- **ID**: `R2-5-017`
- **Parameter**: `P2.2`
- **Schweregrad**: `K2 (Mittel)`
- **Code-Beleg** (vollständiger Umfang aller **20** betroffenen Produktionsdateien unter `native/crates/gui/src/app/core/`):
  1. `native/crates/gui/src/app/core/app_models.rs:7` (`#[cfg(windows)]`)
  2. `native/crates/gui/src/app/core/desktop_surface_actions.rs:149` (`#[cfg(target_os = "linux")]`)
  3. `native/crates/gui/src/app/core/desktop_surface_app.rs:82, 108, 129, 265, 287` (`#[cfg(target_os = "linux")]`, `#[cfg(not(target_os = "linux"))]`)
  4. `native/crates/gui/src/app/core/desktop_surface_host.rs:125, 194, 198` (`#[cfg_attr(not(windows), ...)]`, `#[cfg(target_os = "linux")]`)
  5. `native/crates/gui/src/app/core/desktop_surface_settings_ui.rs:60, 122` (`cfg!(target_os = "linux")`)
  6. `native/crates/gui/src/app/core/mount_runtime_ui.rs:28, 66` (`cfg!(windows)`, `cfg!(target_os = "linux")`)
  7. `native/crates/gui/src/app/core/mount_ui.rs:441, 461` (`cfg!(windows)`)
  8. `native/crates/gui/src/app/core/mount_ui_cache_settings.rs:28` (`cfg!(windows)`)
  9. `native/crates/gui/src/app/core/mount_ui_draft.rs:188` (`cfg!(windows)`)
  10. `native/crates/gui/src/app/core/mount_ui_helpers.rs:131` (`cfg!(windows)`)
  11. `native/crates/gui/src/app/core/mount_ui_open.rs:16, 47, 54` (`#[cfg(windows)]`, `#[cfg(target_os = "linux")]`)
  12. `native/crates/gui/src/app/core/screen_direct.rs:39, 42, 217, 267` (`#[cfg(windows)]`, `cfg!(windows)`)
  13. `native/crates/gui/src/app/core/screen_input_paste.rs:17, 20, 23, 87` (`#[cfg(windows)]`, `#[cfg(target_os = "linux")]`, `cfg!(windows)`)
  14. `native/crates/gui/src/app/core/screen_present.rs:165` (`cfg!(windows)`)
  15. `native/crates/gui/src/app/core/screen_refresh.rs:8, 11, 14` (`#[cfg(windows)]`, `#[cfg(target_os = "linux")]`)
  16. `native/crates/gui/src/app/core/screen_render_glow.rs:21-38, 148-155` (rohe `extern "system" fn`-GL-FFI-Typen und `unsafe { std::mem::transmute(...) }` direkt in `app/core/`)
  17. `native/crates/gui/src/app/core/screen_toolbar_codec.rs:216, 253` (`cfg!(windows)`)
  18. `native/crates/gui/src/app/core/screen_toolbar_state.rs:396, 416, 463` (`cfg!(windows)`)
  19. `native/crates/gui/src/app/core/settings_devices_ui.rs:102, 245, 252` (`#[cfg(windows)]`, `cfg!(windows)`, `cfg!(target_os = "linux")`)
  20. `native/crates/gui/src/app/core/share_screen_tab_ui.rs:132` (`#[cfg(target_os = "linux")]`)
- **Realer Auslösepfad & Auswirkung**:
  - `P2.2` und `AGENTS.md` schreiben vor, dass `*/core/` strikt plattformunabhängig bleibt und weder OS-`#[cfg]`/`cfg!` im Produktionscode noch FFI enthält. Durch die 20 Lecks in `app/core/` (im Kontrast zu `desktop/core/`, das 0 Verstöße aufweist) sind Plattformverzweigungen über UI-, Mount-, Screen- und Desktop-Surface-Core-Module verstreut und plattformübergreifend nicht ohne Zielplattform-Kompilierung isoliert prüfbar.
- **Prüfung auf bestehende Absicherung**: Es existiert kein automatischer Lint/Test auf `app/core/` analog zur sauberen Trennung in `desktop/core/`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Verlagerung der `#[cfg(...)] #[path = "../os/..."]`-Modulauswahlen aus `screen_direct.rs`, `screen_input_paste.rs` und `screen_refresh.rs` nach `app/mod.rs`.
  2. Auslagerung des `unsafe`-GL-Proc-Loaders aus `app/core/screen_render_glow.rs` in einen Adapter unter `app/os/` sowie Kapselung der Plattformfakten (z. B. `MountPlatformCaps`, `ScreenPlatformCaps`, `zip_extract_supported()`) als typisierte Werte/Funktionen aus `app/os/{windows,linux_os}.rs`.
  - **Null-Regression (`P1.1`–`P1.4`)**: Reine interne Modulgrenzen-Bereinigung mit bitgleicher fachlicher Laufzeitsemantik auf Windows und Linux.

---

### `R2-5-018` — Plattformspezifische `#[cfg]`-Verzweigungen in 4 Produktionsdateien unter `*/os/shared/`

- **ID**: `R2-5-018`
- **Parameter**: `P2.2`
- **Schweregrad**: `K2 (Mittel)`
- **Code-Beleg** (vollständiger Umfang aller **4** betroffenen Produktionsdateien unter `native/crates/gui/src/*/os/shared/`):
  1. `native/crates/gui/src/app/os/shared/remote_zip.rs:29` (`#[cfg(windows)] pub(in crate::app) fn start_zip_extract`)
  2. `native/crates/gui/src/app/os/shared/screen_visibility.rs:2, 5, 8` (`#[cfg(windows)]`, `#[cfg(target_os = "linux")]`)
  3. `native/crates/gui/src/app/os/shared/watchers.rs:6, 8` (`#[cfg(windows)]`, `#[cfg(not(windows))]`)
  4. `native/crates/gui/src/desktop/os/shared/supervisor_gnome.rs:19, 41, 46, 53, 58, 78, 89, 101, 108, 116, 120` (`#[cfg(target_os = "linux")]`, `#[cfg(not(target_os = "linux"))]`)
- **Realer Auslösepfad & Auswirkung**:
  - Laut `P2.2` und `AGENTS.md` darf `*/os/shared/` ausschließlich echt portablen Host-Code ohne plattformspezifische Verzweigungen enthalten. Die vier genannten Dateien nutzen `os/shared/` stattdessen als `#[cfg]`-Dispatcher in `os/windows/` und `os/linux_os/`.
- **Prüfung auf bestehende Absicherung**: Keine bestehende statische Prüfung erzwingt die `#[cfg]`-Freiheit von `gui/src/*/os/shared/`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. `start_zip_extract` portabel in `remote_zip.rs` bereitstellen (oder den Windows-spezifischen Einstieg nach `app/os/windows/` verschieben), die Adapterauswahl für `screen_visibility` und `watchers` in `app/mod.rs` vornehmen, und die GNOME-Bridge-Methoden als einheitliche Adapter-Schnittstelle in `desktop/os/linux_os/mod.rs` und `desktop/os/windows/mod.rs` (dort als `#[cfg]`-freier No-Op-Typ) exportieren.
  - **Null-Regression (`P1.1`–`P1.4`)**: Reine Strukturverschiebung ohne Verhaltensänderung.

---

### `R2-5-019` — Dateigrößen-Überschreitung über 500 Zeilen in `app/core/text_tools.rs` (503 Zeilen)

- **ID**: `R2-5-019`
- **Parameter**: `P2.3`
- **Schweregrad**: `K3 (Niedrig)`
- **Code-Beleg**:
  - `native/crates/gui/src/app/core/text_tools.rs:1-503` (503 Zeilen, 19.656 Bytes)
- **Realer Auslösepfad & Auswirkung**:
  - `app/core/text_tools.rs` vereint Such-Panel (`ui_content_search_panel`, Zeilen 24–253), Ersetzen-Panel (`ui_content_replace_panel`, Zeilen 255–385) und Treffer-/Vorschauliste (`ui_content_hit_list`, Zeilen 387–503) in einer einzigen Datei und überschreitet damit als einzige Datei in `native/crates/gui/src/` die verbindliche 500-Zeilen-Grenze aus `P2.3` und `AGENTS.md`.
- **Prüfung auf bestehende Absicherung**: Alle übrigen 700 `.rs`-Dateien in `native/crates/gui/src/` liegen unterhalb von 500 Zeilen (nächstgrößte Produktionsdateien: `app/core/screen_viewer_app.rs` mit 489 Zeilen und `app/os/shared/sync_manual_run.rs` mit 481 Zeilen).
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Kohärenter Verhaltensschnitt von `text_tools.rs` in `text_search_ui.rs` (`ui_content_search_panel` + `ui_content_hit_list`) und `text_replace_ui.rs` (`ui_content_replace_panel`), jeweils deutlich unter 400 Zeilen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Keine Verhaltens- oder Sichtbarkeitsänderung außerhalb von `crate::app`.

---

### `R2-5-020` — Permanente Prozess-weite Änderung der Standard-Handle-Vererbung (`SetHandleInformation`) in `desktop::os::windows::process`

- **ID**: `R2-5-020`
- **Parameter**: `P3.4`, `P4.2`
- **Schweregrad**: `K3 (Niedrig)`
- **Code-Beleg**:
  - `native/crates/gui/src/desktop/os/windows/process.rs:29-38, 136-150` (`spawn_detached`, `clear_standard_handle_inheritance`)
  - `native/crates/gui/src/desktop/os/windows/integration.rs:59` (`WindowsIntegration::clear_jump_list`)
- **Realer Auslösepfad & Auswirkung**:
  - `spawn_detached` ruft vor `Command::spawn()` `clear_standard_handle_inheritance()?` auf, welches `SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0)` direkt auf `io::stdin()`, `io::stdout()` und `io::stderr()` des **eigenen** Prozesses anwendet. Erstens bleibt diese Mutation global für alle später im selben Prozess gestarteten Kindprozesse bestehen; zweitens bricht `spawn_detached` mit `Err(io::Error::last_os_error())` komplett ab, falls einer der drei Standard-Handles ein Konsolen-Pseudo-Handle oder ungültiger Handle-Wert (ungleich `NULL` und ungleich `INVALID_HANDLE_VALUE`) ist, auf dem `SetHandleInformation` `ERROR_INVALID_HANDLE` liefert — wodurch das Starten von `--desktop-shell` oder `--desktop-jumplist-clear` unnötig scheitert. (Annahme: In modernen Windows-10/11-Builds sind reguläre Pipe-/Datei-Standardhandles Kernel-Objekte, jedoch können spezielle Host-/Subsystem-Umgebungen nicht-konfigurierbare Standard-Handles übergeben.)
- **Prüfung auf bestehende Absicherung**: `clear_standard_handle_inheritance` propagiert jeden `SetHandleInformation == 0`-Fehler ungefiltert über `?` in Zeile 30 und stellt die vorherigen `GetHandleInformation`-Flags nach `spawn()` nicht wieder her.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
  1. Vor dem Löschen von `HANDLE_FLAG_INHERIT` die aktuellen Flags per `GetHandleInformation` lesen (schlägt `GetHandleInformation` mit `ERROR_INVALID_HANDLE` fehl, Handle überspringen statt `spawn_detached` abzubrechen) und den ursprünglichen Zustand über einen lokalen RAII-Guard unmittelbar nach `Command::spawn()` unter Prozess-Lock wiederherstellen.
  - **Null-Regression (`P1.1`–`P1.4`)**: Bewahrt den Schutz vor Pipe-Hängern in Automations-Hosts (Kommentar Zeile 27–28) und verhindert Fehlstarts sowie Seiteneffekte im aufrufenden Prozess.
