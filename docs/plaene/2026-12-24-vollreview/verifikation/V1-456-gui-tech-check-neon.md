# V1-456 · Technischer Code- und Fakten-Gegencheck der GUI-Berichte R1-4, R1-5 und R1-6 (Neon)

Stand: 2026-12-24 · Basis-Stand des geprüften Quelltextes: Repository `smart-explorer` (`v0.5.231`)  
Prüfinstanz: Technischer Code-Verifikations-Ingenieur (`agy/gemini-4-neon`, strikt zero-compute)  
Geprüfte Quellberichte (exklusiv erstellt durch `gpt-6.3-astra`):
- `docs/plaene/2026-12-24-vollreview/befunde/R1-4-gui-design-windows-astra.md` (20 Befunde: `R1-4-001` bis `R1-4-020`)
- `docs/plaene/2026-12-24-vollreview/befunde/R1-5-gui-design-linux-astra.md` (29 Befunde: `R1-5-001` bis `R1-5-029`)
- `docs/plaene/2026-12-24-vollreview/befunde/R1-6-gui-design-android-astra.md` (29 Befunde: `R1-6-001` bis `R1-6-029`)

## Abgrenzung und Prüfmethodik

1. **Striktes Design-Verbot eingehalten:** Dieser Bericht enthält ausschließlich technische Fakten-, Quelltext-, Rechen-, Erreichbarkeits-, Duplikat- und P1-Kompatibilitätsprüfungen. Es werden keinerlei ästhetische, farbliche, typografische oder gestalterische UX-Urteile und keine eigenen Designvorschläge abgegeben. Bei jedem Befund, dessen Lösung eine gestalterische oder sprachliche Festlegung erfordert, ist dies ausdrücklich mit `(Designentscheidung verbleibt bei Astra D-SYN)` gekennzeichnet.
2. **Prüfverfahren:** Alle 78 IDs wurden direkt am aktuellen Quelltext (`native/crates/gui/src/`, `native/app.manifest`, `native/Cargo.toml`, `native/Cargo.lock`, `install-linux.sh`, `android/app/src/main/java/app/smartexplorer/android/`, `android/app/src/main/res/`) sowie gegen `docs/plaene/2026-12-24-vollreview/review-parameter.md` (P1, P7, P8), `docs/ARCHITEKTUR.md` und `docs/TODO.md` verifiziert. Für externe Bibliotheksversionen aus `native/Cargo.lock` (`egui 0.29.1`, `egui-winit 0.29.1`, `winit 0.30.13`) wurde das belegte Upstream-Verhalten zusätzlich per Primärquellen-Recherche abgeglichen.
3. **Unbekannte Laufzeitgrößen (offen ausgewiesen):** Es erfolgten gemäß Zero-Compute-Regel weder lokale Builds noch Laufzeitmessungen auf realen Windows-, Linux- oder Android-Geräten. Alle Bewertungen beruhen ausschließlich auf statischer Quelltext-, Ressourcen-, Manifest-, Lockfile- und Arithmetik-Prüfung.

---

## (a) Zusammenfassungstabelle je Bericht und Gesamt

### Urteilsverteilung (P8-Gegencheck)

| Bericht | Plattform | Geprüfte IDs | `BESTÄTIGT` | `ABGESTUFT` | `WIDERLEGT` | `BEWUSSTE_GRENZE` |
|---|---|---:|---:|---:|---:|---:|
| `R1-4` | Windows Desktop-GUI | 20 | 19 | 1 | 0 | 0 |
| `R1-5` | Linux Desktop-GUI | 29 | 29 | 0 | 0 | 0 |
| `R1-6` | Android-App & Launcher | 29 | 29 | 0 | 0 | 0 |
| **Gesamt** | **Alle 3 GUI-Berichte** | **78** | **77** | **1** | **0** | **0** |

### Schweregradvergleich (Astra-Eingang vs. Final nach V1-456)

| Bericht | Astra K0 | Astra K1 | Astra K2 | Astra K3 | Final K0 | Final K1 | Final K2 | Final K3 | Änderung |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `R1-4` | 0 | 9 | 10 | 1 | 0 | 9 | 9 | 2 | `R1-4-017`: K2 → K3 (`ABGESTUFT`) |
| `R1-5` | 0 | 13 | 14 | 2 | 0 | 13 | 14 | 2 | unverändert |
| `R1-6` | 1 | 11 | 16 | 1 | 1 | 11 | 16 | 1 | unverändert |
| **Gesamt (roh)** | **1** | **33** | **40** | **4** | **1** | **33** | **39** | **5** | **1 Abstufung** |

### Deduplizierte Arbeitsbilanz für `D-SYN`

- **Desktop-Rohbefunde (`R1-4` + `R1-5`):** 49 IDs (`20 + 29`).
- **Gemeinsame Desktop-Duplikat-Cluster (`DUP-01` bis `DUP-15`):** 15 Cluster bündeln 33 Roh-IDs (`16` aus `R1-4` + `17` aus `R1-5`), reduzieren also um 18 Mehrfachnennungen.
- **Einzelmeldungen ohne Gegenstück im Schwesterbericht (`R1-4` oder `R1-5`):** 16 IDs (`4` aus `R1-4`: `R1-4-002`, `R1-4-003`, `R1-4-015`, `R1-4-020`; `12` aus `R1-5`: `R1-5-001`, `R1-5-003`, `R1-5-004`, `R1-5-013`, `R1-5-019`, `R1-5-020`, `R1-5-021`, `R1-5-023`, `R1-5-024`, `R1-5-025`, `R1-5-026`, `R1-5-029`). Davon haben 7 IDs gemeinsame `app/core/`- oder `app/os/shared/`-Ursachen und wirken technisch auf Windows und Linux gleichzeitig (siehe Abschnitt b.2).
- **Deduplizierte Desktop-Arbeitspunkte gesamt:** 31 (`15` Cluster + `16` Einzelmeldungen).
- **Android-Arbeitspunkte (`R1-6`, ohne Desktop-Code-Überlappung):** 29.
- **Konsolidierte GUI-Gesamtmenge für `D-SYN`:** 60 eigenständige technische Arbeitspunkte (aus 78 Roh-IDs).

---

## (b) Desktop-Duplikat-Mapping (`R1-4` ↔ `R1-5`)

### b.1 Gemeinsame `app/core/`- und `app/os/shared/`-Cluster (`DUP-01` bis `DUP-15`)

| Cluster-ID | Typ | `R1-4` (Windows) | `R1-5` (Linux) | Konsolidierter Grad | Gemeinsame Code-Ursache & Unterschied der Berichte |
|---|---|---|---|---|---|
| `DUP-01` | Teil-Duplikat | `R1-4-001` (K1) | `R1-5-006` (K1) | K1 | `lib.rs:150-151` (`min_inner_size([900.0, 600.0])`), `frame_update.rs:75-79` (einmaliges `Maximized`). `R1-4-001` deckt zusätzlich `screen_launch.rs:34` (`min_inner_size([640.0, 400.0])` für Viewer/Raster) ab. |
| `DUP-02` | Teil-Duplikat | `R1-4-004` (K1) | `R1-5-012` (K1) | K1 | `quickshare_send_dialog.rs:49-58,146-150,182-260` (kein `.vscroll(true)` im Sendedialog; `R1-4-004` prüft langen Text mit `desired_rows(4)`, `R1-5-012` prüft ungescrollte Empfängerliste und ergänzt zusätzlich `quickshare_ui.rs:30-41,241-293` ungescrolltes Angebotsbanner). |
| `DUP-03` | Exaktes 1:1 | `R1-4-005` (K1) | `R1-5-002` (K1) | K1 | `frame_keyboard.rs:458-479` (`blocks_explorer_shortcuts` fehlt `self.quickshare.send_dialog.open`) → `Entf` löst `delete_actions.rs:24-36,140-169` (`trash_selected`/`start_local_recycle`) aus. |
| `DUP-04` | 2:1-Duplikat | `R1-4-006` (K1) + `R1-4-009` (K1) | `R1-5-009` (K1) | K1 | `folder_conflict_ui.rs:44-119` (`R1-4-006`) und `content_replace_confirm.rs:86-158,189-198,281-369` (`R1-4-009`), in `R1-5-009` zu einem Befund gebündelt: beide zentrierten Fenster verdrängen Abschlussaktionen ohne Gesamtbildlauf. |
| `DUP-05` | Exaktes 1:1 | `R1-4-007` (K1) | `R1-5-010` (K1) | K1 | `share_apps_ui.rs:108-124` + `share_apps_catalog.rs:41-115`: separates Desktop-Programmkatalog-Fenster ohne `.vscroll(true)` zeigt 12 Karten (≥ 624–648 pt). |
| `DUP-06` | Exaktes 1:1 | `R1-4-008` (K1) | `R1-5-011` (K1) | K1 | `family_viewer.rs:24` (`min_inner_size([320.0, 200.0])`) + `family_viewer_ui.rs:67-188`: nicht scrollendes, nicht resizierbares Menü mit „Verbindung trennen“ (Zeile 184) jenseits von 200 pt. |
| `DUP-07` | 1:3-Duplikat | `R1-4-010` (K2) | `R1-5-007` (K1) + `R1-5-008` (K1) + `R1-5-014` (K2) | K1 | Gemeinsame fehlende Hauptfenster-Budgetierung: (1) `frame_layout.rs:45-67` + `central_tabs.rs:46-76,197-238` (Split-Clip-Überlauf bei `set_clip_rect`, `R1-5-007` K1); (2) `content_search_results_ui.rs:252-290` (`0.8 * screen_rect().height()` verdrängt Dateiliste + schneidet `×` ab, `R1-5-008` K1); (3) `shell_toolbar.rs:32-88` + `shell_commands.rs:5-86` (einziger Überlaufschritt bei 1150 pt, `R1-5-014` K2). |
| `DUP-08` | Exakte Ursache (Teilmenge/Obermenge) | `R1-4-011` (K2) | `R1-5-015` (K2) | K2 | `dialog_geometry_store.rs:44-55,65-68,113-174` (`KEYS` verwirft unregistrierte Schlüssel). **Korrekturhinweis:** `R1-5-015` nennt alle 7 fehlenden Schlüssel vollständig (`content_search.dialog`, `picker.mask_scope`, `mount_recovery`, `mount_discard`, `sync_partner_editor`, `sync_partner_review`, `sync_exit_gate.rdp`); `R1-4-011` übersah `picker.mask_scope` (`picker_types.rs:62`). |
| `DUP-09` | Teil-Duplikat | `R1-4-012` (K2) | `R1-5-016` (K2) | K2 | `job_editor_ui.rs:55` (`screen_rect().height() - 200.0`) und `sync_partner_editor.rs:170` (`screen_rect().height() - 230.0`) messen relativ zum Bildschirm statt zum Dialog. `R1-4-012` ergänzt zusätzlich `share_access_dialog_ui.rs:395-436` und `share_access_room_ui.rs:121-161`. |
| `DUP-10` | Identische Ursache | `R1-4-013` (K2) | `R1-5-018` (K2) | K2 | `frame_keyboard.rs:31-37` konsumiert `Escape` für `self.settings.open` vor `blocks_explorer_shortcuts()` (`show_connect`, `R1-4-013`) und vor `any_popup_open()` (`ComboBox` bei `< 572 pt` in `settings_ui.rs:62`, `R1-5-018`). |
| `DUP-11` | Exaktes 1:1 | `R1-4-014` (K2) | `R1-5-017` (K2) | K2 | `quickshare_send_dialog.rs:47,57,59,249-259`: lokale Kopie `open` bleibt `true` und überschreibt `send_dialog.open = false` der Schaltfläche „Schließen“ im selben Frame. |
| `DUP-12` | Exaktes 1:1 | `R1-4-016` (K2) | `R1-5-022` (K2) | K2 | `Color32::RED` (`#FF0000`) auf hellem Hintergrund (`#FFFFFF`: 4,00:1; `#F5F5F5`: 3,67:1) unterschreitet 4,5:1 (`share_apps_ui.rs:253`, `share_rdp_ui.rs:148,175`, `share_tcp_ui.rs:206,276`). **Zusatzfund V1-456:** 4 weitere Dateien im selben Crate nutzen ebenfalls `Color32::RED` (`family_picker.rs:112`, `login_viewer.rs:231`, `share_rdp_this_device.rs:134`, `share_rdp_sessions.rs:34,73`). |
| `DUP-13` | Exaktes 1:1 | `R1-4-017` (K2 → K3) | `R1-5-028` (K3) | K3 | `central_tabs.rs:297-305` zeigt „Alt+9 — zu diesem Tab“ an Tab 9, `frame_keyboard.rs:421-425` springt bei `n == 8` zum letzten Tab, `omni_accel.rs:80-84,99` wählt bei Alt-Tipp `9` Index 8, `prefs_tabs.rs:215-241` scrollt Tabbar nicht mit. |
| `DUP-14` | Teil-Duplikat | `R1-4-018` (K2) | `R1-5-027` (K2) | K2 | `shell_commands.rs:63-80` (`selectable_label(self.show_share, "Share-Server")`) und `share_window_ui.rs:4-11` (leitet auf letzten `share_tab` um und löscht `show_share` sofort). `R1-4-018` ergänzt `menus_sync.rs:32-40` („Share-Server verbinden“). |
| `DUP-15` | Teil-Duplikat | `R1-4-019` (K2) | `R1-5-005` (K1) | K1 | `desktop_surface_grid_ui.rs:33,344-396` (`room_flyout` ohne Scroll und ohne Clamping; `max_width = 416` fasst mit `item_spacing.x = 6` nur 3 Spalten je Zeile statt 4). `R1-5-005` deckt zusätzlich den Desktop-Raster-Spaltenüberlauf in `desktop/core/layout.rs:208-221,257` ab. |

### b.2 Einzelmeldungen mit gemeinsamer `app/core/`- oder `app/os/shared/`-Ursache (beide Desktop-OS betroffen)

Folgende 7 Einzelbefunde wurden nur in `R1-4` oder nur in `R1-5` gemeldet, liegen aber technisch im gemeinsamen Code (`native/crates/gui/src/app/core/` bzw. `app/os/shared/`) und betreffen Windows und Linux gleichermaßen:

1. `R1-4-003` (K1) — Ungekürzte `egui::Window`-Titel in `dialogs.rs:12`, `text_view_ui.rs:40`, `merge_ui.rs:14` (betrifft auch Linux).
2. `R1-4-015` (K2) — Drop-Overlay verspricht `Umschalt = verschieben` auf Remote-Zielen (`shell_toolbar.rs:13-22`, `drag_drop.rs:9-17`, `transfer_route.rs:127-143,265-267`; betrifft auch Linux).
3. `R1-5-001` (K1) — `desktop_surface_grid_ui.rs:105-108` + `desktop_surface_input_ui.rs:56-82`: `Strg+A` und `Entf` im Suchfeld des Desktop-Programmkatalogs markieren und löschen alle Desktop-Dateikacheln (betrifft auch Windows).
4. `R1-5-013` (K1) — `frame_keyboard.rs:231-233,378-382` (`Strg+Umschalt+E`) + `omni_accel.rs:169,276-282` + `view_selection.rs:106-108`: entfernter Pfad wird ohne Prüfung auf `self.remote.is_some()` an `reveal_path_in_file_manager` übergeben (betrifft auch Windows).
5. `R1-5-019` (K2) — `filterbar.rs:135-150` + `omni_accel.rs:121-126`: Tastaturauswahl `omni_sel` im Omni-Dropdown scrollt nicht in Sicht (betrifft auch Windows).
6. `R1-5-023` (K2) — `screen_tile_face.rs:85-89,188-206`: Kachelname übermalt Statuspunkt und veröffentlicht kein AccessKit-Label (betrifft auch Windows).
7. `R1-5-029` (K3) — `shell_commands.rs:70-71` + `omni_accel.rs:97`: Alt-Badge `S` ankert an „Ansicht“ und schaltet Split (betrifft auch Windows).
*(Hinweis zu `R1-4-020` K3: Die ASCII-Umlaute in `windows/shell_menus.rs:128,136` sind Windows-exklusiv, die `Ctrl`/`Strg`-Uneinheitlichkeit in `shell_commands.rs`/`dialogs.rs`/`family_viewer_ui.rs` sowie das fehlende `Strg+Umschalt+H` in `dialogs.rs:236-246` liegen in `app/core/` und betreffen auch Linux.)*

---

## (c) Kompakte Übersichtstabelle aller 78 IDs

### Teil 1: `R1-4` (Windows Desktop-GUI, 20 IDs)

| ID | Astra-Grad | Neon-Technik-Urteil | Finaler Grad | Duplikat-Ref | Kernbegründung (technischer Faktenabgleich) |
|---|---|---|---|---|---|
| `R1-4-001` | K1 | `BESTÄTIGT` | K1 | `DUP-01` (`R1-5-006`) | `lib.rs:150-151` (min 900×600), `screen_launch.rs:34` (min 640×400); 1920×1080@150 % Halb-Snap (960 px) < 1350 px, 1366×768@150 % (512 pt) < 600 pt. |
| `R1-4-002` | K1 | `BESTÄTIGT` | K1 | — (Windows) | `Cargo.lock` bestätigt `egui-winit 0.29.1` / `winit 0.30.13` (`Size::Physical` bleibt bei `WM_DPICHANGED`), 0 `ViewportCommand::MinInnerSize`-Aufrufe in `native/crates/gui/src/`. |
| `R1-4-003` | K1 | `BESTÄTIGT` | K1 | — (`app/core/`) | `dialogs.rs:12` (zentriert, nicht verschiebbar), `text_view_ui.rs:40`, `merge_ui.rs:14` setzen ungekürzte Titel bei `Heading = 18 pt` (`theme.rs:88`) mit `Extend`. |
| `R1-4-004` | K1 | `BESTÄTIGT` | K1 | `DUP-02` (`R1-5-012`) | `quickshare_send_dialog.rs:49-58,146-150,202-260`: direktes `egui::Window` ohne `.vscroll(true)`, `desired_rows(4)` ist kein Maximum, PIN/Aktionen unten abgeschnitten. |
| `R1-4-005` | K1 | `BESTÄTIGT` | K1 | `DUP-03` (`R1-5-002`) | `frame_keyboard.rs:458-479` prüft `quickshare.send_dialog.open` nicht; `Order::Middle` umgeht `menu_open`; `Entf` ruft `trash_selected()` → `start_local_recycle()`. |
| `R1-4-006` | K1 | `BESTÄTIGT` | K1 | `DUP-04` (`R1-5-009`) | `folder_conflict_ui.rs:69-119`: zentriertes `egui::Window` ohne `.vscroll(true)` und ohne `.open(...)`, unbegrenzte `samples`/`omitted_paths` vor `Übernehmen`/`Abbrechen`. |
| `R1-4-007` | K1 | `BESTÄTIGT` | K1 | `DUP-05` (`R1-5-010`) | `share_apps_ui.rs:117-123` + `share_apps_catalog.rs:41-115`: 12 Karten (32-pt-Icon + `collapsing("App-ID")` + Rahmen ≥ 624–648 pt) ohne Scroll; > 614 pt bei 1366×768@125 %. |
| `R1-4-008` | K1 | `BESTÄTIGT` | K1 | `DUP-06` (`R1-5-011`) | `family_viewer.rs:24` erlaubt 320×200; `family_viewer_ui.rs:90-188` baut nicht scrollendes Menü (> 200 pt) mit „Verbindung trennen“ zuletzt; bei Steuerung fängt `CloseRequested` (215-220) Schließen ab. |
| `R1-4-009` | K1 | `BESTÄTIGT` | K1 | `DUP-04` (`R1-5-009`) | `content_replace_confirm.rs:86-158,192-198,281-369`: zentriertes, nicht resizierbares Fenster ohne Gesamtbildlauf; voller `job.root`/`replacement` + 2× 160-pt-Listen vor Fuß. |
| `R1-4-010` | K2 | `BESTÄTIGT` | K2 | `DUP-07` (`R1-5-007`/`008`/`014`) | `frame_layout.rs:47-63` (300+360 pt), `central_tabs.rs:50-75,197-238` (115,5 pt/Pane bei 900 pt), `content_search_results_ui.rs:259` (`0.8 * Höhe`), `shell_commands.rs:5-27` (1150-pt-Stufe). |
| `R1-4-011` | K2 | `BESTÄTIGT` | K2 | `DUP-08` (`R1-5-015`) | `dialog_geometry_store.rs:44-55,66,113-174` verwirft alle 6 genannten Schlüssel; Zusatzbefund: `picker.mask_scope` (`picker_types.rs:62`) fehlt als 7. Schlüssel ebenfalls. |
| `R1-4-012` | K2 | `BESTÄTIGT` | K2 | `DUP-09` (`R1-5-016`) | `job_editor_ui.rs:55` (`screen_rect - 200`), `sync_partner_editor.rs:170` (`screen_rect - 230`), `share_access_dialog_ui.rs:395-436`, `share_access_room_ui.rs:121-161` hängen Fuß hinter Inhalt. |
| `R1-4-013` | K2 | `BESTÄTIGT` | K2 | `DUP-10` (`R1-5-018`) | `settings_ui.rs:98-100` setzt `show_connect`; `frame_keyboard.rs:31-37` konsumiert Escape für `settings.open` vor `blocks_explorer_shortcuts()` und `any_popup_open()`. |
| `R1-4-014` | K2 | `BESTÄTIGT` | K2 | `DUP-11` (`R1-5-017`) | `quickshare_send_dialog.rs:47,57,59,257-259`: lokale Variable `open` bleibt `true` und überschreibt `send_dialog.open = false` der Schaltfläche „Schließen“ im selben Frame. |
| `R1-4-015` | K2 | `BESTÄTIGT` | K2 | — (`app/core/` + `os/shared/`) | `shell_toolbar.rs:13-22` zeigt `(Umschalt = verschieben)` für alle `drop_target()` inkl. Remote (`drag_drop.rs:9-17`), obwohl `transfer_route.rs:127-143,265-267` Remote-Move ablehnt. |
| `R1-4-016` | K2 | `BESTÄTIGT` | K2 | `DUP-12` (`R1-5-022`) | `Color32::RED` (`#FF0000`) auf `#FFFFFF` = 4,00:1 (< 4,5:1); genaue Zeilen `share_tcp_ui.rs:206,276`; zusätzlich 4 `Color32::RED`-Dateien (`family_picker.rs:112`, `login_viewer.rs:231`, `share_rdp_this_device.rs:134`, `share_rdp_sessions.rs:34,73`). |
| `R1-4-017` | K2 | `ABGESTUFT` | **K3** | `DUP-13` (`R1-5-028`) | Reale Tooltip-/Scroll-Inkonsistenz (`central_tabs.rs:297-305`, `frame_keyboard.rs:421-425`, `omni_accel.rs:80-99`, `prefs_tabs.rs:215-241`), aber F1 (`dialogs.rs:253`) dokumentiert `Alt+9` korrekt; nach P8 K3 (identisch zu `R1-5-028`). |
| `R1-4-018` | K2 | `BESTÄTIGT` | K2 | `DUP-14` (`R1-5-027`) | `menus_sync.rs:32-40` („Share-Server verbinden“) + `shell_commands.rs:63-80` (`selectable_label`) leiten via `share_window_ui.rs:4-11` auf letzten `share_tab` um und löschen `show_share` sofort `(Designentscheidung verbleibt bei Astra D-SYN)`. |
| `R1-4-019` | K2 | `BESTÄTIGT` | K2 | `DUP-15` (`R1-5-005`) | `desktop_surface_grid_ui.rs:33,344-396`: `room_flyout` ohne Scroll/Clamping; bei `max_width = 416` und `item_spacing.x = 6` passen real nur 3 Spalten (21 Mitglieder = 7 Zeilen = 756 pt). |
| `R1-4-020` | K3 | `BESTÄTIGT` | K3 | — (Windows + `dialogs.rs`) | `windows/shell_menus.rs:128,136` nutzt ASCII-Umlaute trotz UTF-16 `InsertMenuW`; `Ctrl`/`Strg`-Mix; `Ctrl+Shift+H` (`frame_keyboard.rs:147-149`) fehlt in `dialogs.rs:236-246` `(Designentscheidung verbleibt bei Astra D-SYN)`. |

### Teil 2: `R1-5` (Linux Desktop-GUI, 29 IDs)

| ID | Astra-Grad | Neon-Technik-Urteil | Finaler Grad | Duplikat-Ref | Kernbegründung (technischer Faktenabgleich) |
|---|---|---|---|---|---|
| `R1-5-001` | K1 | `BESTÄTIGT` | K1 | — (`app/core/`) | `desktop_surface_grid_ui.rs:105-108` ruft `input::keyboard` vor `windows::show(ctx)` auf; `desktop_surface_input_ui.rs:56-82` prüft `ctx.wants_keyboard_input()` nicht → `Strg+A`/`Entf` im App-Suchfeld löscht Desktop-Kacheln. |
| `R1-5-002` | K1 | `BESTÄTIGT` | K1 | `DUP-03` (`R1-4-005`) | Exaktes Duplikat zu `R1-4-005` (`frame_keyboard.rs:458-479` fehlt `quickshare.send_dialog.open`). |
| `R1-5-003` | K1 | `BESTÄTIGT` | K1 | — (Linux X11) | `x11_monitors.rs:47-52` liefert RandR-Pixel; `desktop_surface_app.rs:351-352` übergibt sie direkt an `ViewportBuilder` (Punkte × `ppp`); `x11_surface.rs` korrigiert Geometrie nie (`0` `configure_window`-Aufrufe). |
| `R1-5-004` | K1 | `BESTÄTIGT` | K1 | — (Linux GNOME) | `gnome_dbus.rs:255-259` liefert logische Pixel (`1280×720`); `linux_os/mod.rs:221-225` liefert `None` für Wayland-`work_area`; `desktop_surface_grid_ui.rs:154-164` teilt erneut durch `ppp = 2` → `640×360` (3 statt 6 Reihen). |
| `R1-5-005` | K1 | `BESTÄTIGT` | K1 | `DUP-15` (`R1-4-019`) | `desktop/core/layout.rs:208-221,257` (`LayoutOp::Grid` begrenzt nur Zeilen, Spalte 13 beginnt bei `x = 1364 > 1280`) + ungescrolltes `room_flyout` (`desktop_surface_grid_ui.rs:344-396`). |
| `R1-5-006` | K1 | `BESTÄTIGT` | K1 | `DUP-01` (`R1-4-001`) | `lib.rs:150-151` (`min_inner_size([900.0, 600.0])`) + `frame_update.rs:75-79` überschreitet 640×700, 800×550 und 1366×768@150 % (512 pt). |
| `R1-5-007` | K1 | `BESTÄTIGT` | K1 | `DUP-07` (`R1-4-010`) | `central_tabs.rs:50-75,197-238`: bei 800 pt mit 300+360 erzwingt `.max(80.0)` `80+9+80 = 169 > 140 pt`, `ui.set_clip_rect(rect)` überschreibt Eltern-Clip und `pane_rects` überlappt Summary. |
| `R1-5-008` | K1 | `BESTÄTIGT` | K1 | `DUP-07` (`R1-4-010`) | `content_search_results_ui.rs:259-289`: `0.8 * 550 = 440 pt` verdrängt `CentralPanel`-Dateiliste auf 0 pt; einzeiliges `ui.horizontal` schneidet `×` bei schmalem Dock oder `notice` ab. |
| `R1-5-009` | K1 | `BESTÄTIGT` | K1 | `DUP-04` (`R1-4-006`+`009`) | Kombiniert `folder_conflict_ui.rs:44-119` und `content_replace_confirm.rs:86-158,189-198,281-369`; beide verdrängen Abschlussaktionen ohne Gesamtbildlauf. |
| `R1-5-010` | K1 | `BESTÄTIGT` | K1 | `DUP-05` (`R1-4-007`) | Exaktes Duplikat zu `R1-4-007` (`share_apps_ui.rs:108-124` + `share_apps_catalog.rs:41-115`, 12 Karten ohne Scroll). |
| `R1-5-011` | K1 | `BESTÄTIGT` | K1 | `DUP-06` (`R1-4-008`) | Exaktes Duplikat zu `R1-4-008` (`family_viewer.rs:24` + `family_viewer_ui.rs:67-188`). |
| `R1-5-012` | K1 | `BESTÄTIGT` | K1 | `DUP-02` (`R1-4-004`) | `quickshare_send_dialog.rs:49-58,182-260` (ungescrollte Peer-Liste) + `quickshare_ui.rs:30-41,241-293` (ungescrollte Eingangsangebote). |
| `R1-5-013` | K1 | `BESTÄTIGT` | K1 | — (`app/core/`) | `frame_keyboard.rs:231-233,378-382` (`Strg+Umschalt+E`) + `omni_accel.rs:169,276-282` → `view_selection.rs:106-108` → `linux_os.rs:36-42,51-65` (`xdg-open`) ohne `self.remote.is_some()`-Prüfung (verletzt P1.1). |
| `R1-5-014` | K2 | `BESTÄTIGT` | K2 | `DUP-07` (`R1-4-010`) | `shell_toolbar.rs:34,62-64` + `shell_commands.rs:5-27,63-86`: unter 1150 pt wechselt nur „Share-Server“ in `»`; bei 480 pt bleiben ≤ 224 pt für 7 Befehle. |
| `R1-5-015` | K2 | `BESTÄTIGT` | K2 | `DUP-08` (`R1-4-011`) | `dialog_geometry_store.rs:44-45,65-68,113-174`: alle 7 genannten Schlüssel inkl. `picker.mask_scope` (`picker_types.rs:62`) fehlen in `KEYS`. |
| `R1-5-016` | K2 | `BESTÄTIGT` | K2 | `DUP-09` (`R1-4-012`) | `job_editor_ui.rs:55` (`screen_rect - 200`) und `sync_partner_editor.rs:170` (`screen_rect - 230`); durch Außenbildlauf erreichbar, aber nicht ortsfest (K2). |
| `R1-5-017` | K2 | `BESTÄTIGT` | K2 | `DUP-11` (`R1-4-014`) | Exaktes Duplikat zu `R1-4-014` (`quickshare_send_dialog.rs:47,57,59,249-259`). |
| `R1-5-018` | K2 | `BESTÄTIGT` | K2 | `DUP-10` (`R1-4-013`) | `settings_ui.rs:62` schaltet `< 572 pt` auf `ComboBox`; `frame_keyboard.rs:31-37` konsumiert Escape für `settings.open` vor `any_popup_open()`. |
| `R1-5-019` | K2 | `BESTÄTIGT` | K2 | — (`app/core/`) | `filterbar.rs:135-150` ruft kein `scroll_to_me` für `omni_sel` auf; `omni_accel.rs:121-126` führt unsichtbaren Eintrag per Enter aus. |
| `R1-5-020` | K2 | `BESTÄTIGT` | K2 | — (Linux) | `dialogs.rs:288` nennt `Alt+Eingabe` = Eigenschaften; `linux_os.rs:117` `show_properties_for_path` ist leerer No-Op `{}` ohne Meldung oder Doku-Grenze. |
| `R1-5-021` | K2 | `BESTÄTIGT` | K2 | — (Linux) | `view_selection.rs:97-104` ersetzt `/` unbedingt durch `\` und verbindet mit `\r\n` (`\tmp\Probe` auf Linux), im Gegensatz zu `omni_accel.rs:284-288`. |
| `R1-5-022` | K2 | `BESTÄTIGT` | K2 | `DUP-12` (`R1-4-016`) | Exaktes Duplikat zu `R1-4-016` mit exakten Zeilen `share_tcp_ui.rs:206,276`; plus `family_picker.rs:112`, `login_viewer.rs:231`, `share_rdp_this_device.rs:134`, `share_rdp_sessions.rs:34,73`. |
| `R1-5-023` | K2 | `BESTÄTIGT` | K2 | — (`app/core/`) | `screen_tile_face.rs:85-89,188-206` zeichnet Namen ungekürzt über Statuspunkt (`rect.max.x - 10.0`) und setzt kein AccessKit-Label an `response`. |
| `R1-5-024` | K2 | `BESTÄTIGT` | K2 | — (Linux Wayland) | `gnome_dbus.rs:255-259` liefert logische Rechtecke → `desktop_surface_host.rs:268-280` → `desktop_surface_wallpaper_ui.rs:54-64` teilt logische Fläche/Versatz erneut durch `ppp = 2` (betrifft auch `LayerHost`). |
| `R1-5-025` | K2 | `BESTÄTIGT` | K2 | — (Linux Installer) | `install-linux.sh:85,102,505` schreibt `Exec=$APP_BIN` ohne XDG-Quoting/Feldcode-Maskierung in `smart-explorer.desktop`. |
| `R1-5-026` | K2 | `BESTÄTIGT` | K2 | — (Linux Desktop) | `install-linux.sh:500-511` setzt kein `StartupWMClass`; `lib.rs:149-155` übergibt kein `.with_app_id(...)` am Hauptfenster (anders als `screen_launch.rs`, `family_viewer.rs`, `desktop_surface_app.rs`). |
| `R1-5-027` | K2 | `BESTÄTIGT` | K2 | `DUP-14` (`R1-4-018`) | `shell_commands.rs:63-83` + `share_window_ui.rs:4-11`: `show_share` sofort gelöscht, Ziel variiert mit letztem `share_tab` `(Designentscheidung verbleibt bei Astra D-SYN)`. |
| `R1-5-028` | K3 | `BESTÄTIGT` | K3 | `DUP-13` (`R1-4-017`) | Exaktes Duplikat zu `R1-4-017` (`central_tabs.rs:297-305`, `frame_keyboard.rs:419-428`, `omni_accel.rs:78-100`). |
| `R1-5-029` | K3 | `BESTÄTIGT` | K3 | — (`app/core/`) | `shell_commands.rs:70-71` legt Alt-Badge `'S'` auf „Ansicht“-Menürechteck mit `AccelAct::Split` (`omni_accel.rs:97`) `(Designentscheidung verbleibt bei Astra D-SYN)`. |

### Teil 3: `R1-6` (Android-App & Launcher, 29 IDs)

| ID | Astra-Grad | Neon-Technik-Urteil | Finaler Grad | Duplikat-Ref | Kernbegründung (technischer Faktenabgleich) |
|---|---|---|---|---|---|
| `R1-6-001` | K0 | `BESTÄTIGT` | **K0** | — (Android) | `FilesScreen.kt:190-192` bindet `SecureWindow()` nur an `vm.activeTab`; Fokuswechsel auf zweiten Nicht-Tresor-Pane entlässt `FLAG_SECURE` (`SecureWindow.kt:32-40`) bei sichtbarem Tresor-Pane; `TabsSheet` (`FilesSheets.kt:48-63`) ohne `SecureOn`. |
| `R1-6-002` | K1 | `BESTÄTIGT` | K1 | — (Android) | `VaultSyncSheet.kt:47-68,76-90,94-105`: Wechsel von `"site"` auf `"location"` löscht `with` nicht; Abbruch des Pickers lässt `"Einrichten"` aktiv und sendet `other.site` als `"location"`. |
| `R1-6-003` | K1 | `BESTÄTIGT` | K1 | — (Android) | `VersionsScreen.kt:42-43,88-117`: `legacySide` überdauert Schließen/Neuöffnen, Dialogtext ohne `verticalScroll`; verdecktes `"b"` wird still an `SyncApi.restoreVersion` übergeben. |
| `R1-6-004` | K1 | `BESTÄTIGT` | K1 | — (Android) | `AppRoot.kt:108-109,150-161` + `FilesScreen.kt:84-85,193-197,238-263`: Rail (80) + Places (280) + 2 Panes gleichzeitig bei 840 dp → 240 dp/Pane (< 288 dp für 6 `SelectionTopBar`-Buttons in `FilesTopBar.kt:139-171`). |
| `R1-6-005` | K1 | `BESTÄTIGT` | K1 | — (Android) | `FileRow.kt:71,74,78,81,92,99,139`: feste `.height(44/60.dp)`, 32-dp-Klappziel, unbegrenzter `(depth * 16).dp`-Einzug (Tiefe 13 bei 360 dp → 0 dp für Dateinamen). |
| `R1-6-006` | K1 | `BESTÄTIGT` | K1 | — (Android) | `FilesScreen.kt:235,282-299` (`BottomBars` ohne Scroll) + `FilesBars.kt:57-76` (`EditCard`) + `FilesViewModel.kt:233` (bis 100 geänderte Dateien) verdrängen Liste und `PasteBar`. |
| `R1-6-007` | K1 | `BESTÄTIGT` | K1 | — (Android) | `FilesSheets.kt:103-137,145-178`: `ViewOptionsSheet` und `PropertiesSheet` nutzen ungescrollte `Column` in `ModalBottomSheet`; `PropertiesSheet:156` druckt unbegrenzte `locations`. |
| `R1-6-008` | K1 | `BESTÄTIGT` | K1 | — (Android) | `VaultSettingsScreen.kt:187-224`, `VaultUnlockSheet.kt:158-207`, `VaultSyncSheet.kt:53-93`: alle drei `ModalBottomSheet`-Inhalte nutzen ungescrollte `Column`. |
| `R1-6-009` | K1 | `BESTÄTIGT` | K1 | — (Android) | `LoginViewScreen.kt:58-90`: ungescrollte `Column` rendert 8 `Text`-Elemente + 2 Button-`Row`s vor `AndroidView(LoginCanvas, weight(1f))` → 0 dp Zeichenfläche bei 412 dp / IME. |
| `R1-6-010` | K1 | `BESTÄTIGT` | K1 | — (Android) | `ScreenViewScreen.kt:354-356,648-650,689-703` + `ScreenTouch.kt:30-85`: Resize clampt `panX/panY` nicht (`1200×800@3×` → `360×640` ergibt `left = +840 > 360` → `hiddenSinceFrame`) und `.pointerInput(Unit)` bindet veraltete Maße. |
| `R1-6-011` | K1 | `BESTÄTIGT` | K1 | — (Android) | `SeLayers.kt:106,112,123-153` + `WidgetPicker.kt:135,141,164-174`: ungewichtete `LazyColumn` vor Fuß-`Row` in höhenbegrenzter `Surface` (`0.8 * screenHeightDp`) verdrängt „Hinzufügen“/„Schließen“ auf 0 dp. |
| `R1-6-012` | K1 | `BESTÄTIGT` | K1 | — (Android) | `FileDialogs.kt:149-196` (`DeleteDialog`): ungescrollte `Column` in `AlertDialog.text`; bei `count == 0` (nur Ordner markiert) schneidet Pflicht-Checkbox `withFolders` bei 412 dp / 200 % ab. |
| `R1-6-013` | K2 | `BESTÄTIGT` | K2 | — (Android) | `FolderSearch.kt:174,221`, `ContentSearchPage.kt:135-137`, `TrashScreen.kt:184,204,224`: `WindowInsets(0,0,0,0)` ohne untere `navigationBarsPadding`/Rest-Insets bei Rail-Layout (`FolderSearch` zudem ohne `imePadding`). |
| `R1-6-014` | K2 | `BESTÄTIGT` | K2 | — (Android) | `ScreenViewScreen.kt:739-752` zeichnet zwei `BottomCenter`-Flächen übereinander (`ended != null && immersive && barVisible`); `FamilyScreen.kt:41` (`padding(8.dp)`) und `ScreenTilesScreen.kt:75-96` ohne Cutout-/NavBar-Insets. |
| `R1-6-015` | K2 | `BESTÄTIGT` | K2 | — (Android) | `HomeScreen.kt:119-120,375` übergibt Rohmaße an `ItemMenu.kt:148-165`; 7 Zeilen = 352 dp überragen 320 dp Höhe ohne `verticalScroll` und ohne Insets. |
| `R1-6-016` | K2 | `BESTÄTIGT` | K2 | — (Android) | `themes.xml:9-19` transparentes Wallpaper, `HomePager.kt:65-90` zeichnet `Color.White` ohne Kontrastfläche (1:1 auf Weiß) und `.requiredHeight(48.dp)` in 32-dp-Band (`GridGeometry.kt:28`) `(Designentscheidung verbleibt bei Astra D-SYN)`. |
| `R1-6-017` | K2 | `BESTÄTIGT` | K2 | — (Android) | `SubPageScaffold` (`MoreParts.kt:94-116`) hat keinen `BackHandler`; `LanguagePacksScreen`, `VaultCompareDetail` und `VaultMergeRows` registrieren keinen eigenen `BackHandler` → Eltern-Handler überspringt Zwischenebenen. |
| `R1-6-018` | K2 | `BESTÄTIGT` | K2 | — (Android) | `AppRoot.kt:98,122-127` ignoriert `CoreEvent.ShareRequest` im gesamten `MainTab.Share` („Einstellungen“) und setzt `shareRequests = 0` schon beim Tab-Eintritt ohne Ansicht der Anfragen. |
| `R1-6-019` | K2 | `BESTÄTIGT` | K2 | — (Android) | `SharePeers.kt:161-231` (`AccessSection`): `val current = facts ?: return` (193) blendet Erstfehler aus; erfolgreicher Folgelauf löscht `failure` nicht; Leerfilter (196) lässt `reconfirm` und `workerError` aus. |
| `R1-6-020` | K2 | `BESTÄTIGT` | K2 | — (Android) | Unscrollbare `AlertDialog`-Texte in `ConfirmDialog.kt:27` (genutzt von `VaultOpenPolicy.kt:98,118-119`), `ConnectionsScreen.kt:240`, `MirrorDialog.kt:81,133-148`, `FamilyScreen.kt:80-84` (sowie `BlockDialog.kt`, `AppDetailDialog.kt`, `FamilyTargetsDialog.kt`). |
| `R1-6-021` | K2 | `BESTÄTIGT` | K2 | — (Android) | `StartupScreens.kt:58-67` (`ErrorCard` vor Aktionszeile) und `ScanPages.kt:114-135` (alle Meldungszeilen vor „Abbrechen“) nutzen ungescrollte `Column`. |
| `R1-6-022` | K2 | `BESTÄTIGT` | K2 | — (Android) | `ConnectionForm.kt:70-74,106-110,176-188` (5 Protokolle = 65,6 dp; 2 Auth-Segmente = 164 dp, `maxLines = 1`), `BackgroundSettings.kt:140-154` (3 Modi, `maxLines = 1`), `AnalysisOverview.kt:35-41` (`Row`), `ScreenTilesScreen.kt:78-88` (`Row`). |
| `R1-6-023` | K2 | `BESTÄTIGT` | K2 | — (Android) | `TreemapView.kt:102-139`: Canvas-Hit-Test nutzt exakte Kachelfläche (1 % von 328×240 = 787,2 dp² < 2304 dp²), Semantik beschreibt nur Gesamt-Canvas; `ChildRow` (`AnalysisParts.kt:150-168`) bietet Alternativliste (K2). |
| `R1-6-024` | K2 | `BESTÄTIGT` | K2 | — (Android) | `TextViewer.kt:216-238` (`FindBar`): 336 dp Breite für 4 Ziele à ≥ 48 dp (= 192 dp) + „Regex“ + „Groß/Klein“ + „Zurück“/„Weiter“ + `Text(note, weight(1f), maxLines = 1)` drängt Treffermeldung weg. |
| `R1-6-025` | K2 | `BESTÄTIGT` | K2 | — (Android) | `ScreenSession.kt:170-175` + `ScreenViewDelivery.kt:34-54` + `ScreenChainInfoText.kt:17-39`: `stats = event.body` wird nur auf `!= null` geprüft; `frameTiming` und `stations` sind in `ui/screen/` unreferenziert (offen in `docs/TODO.md:91`). |
| `R1-6-026` | K2 | `BESTÄTIGT` | K2 | — (Android) | `devices_widget_info.xml` (`minResizeWidth = 110dp`), `devices_widget.xml` (padding 8 dp), `devices_widget_row.xml` (`minHeight = 40dp`, `row_state` `wrap_content` vor `row_name` `weight=1`): 68 dp Restbreite für Status + Name `(Designentscheidung verbleibt bei Astra D-SYN)`. |
| `R1-6-027` | K2 | `BESTÄTIGT` | K2 | — (Android) | `MoreScreen.kt:110-119` konsumiert `ShowUpdate`/`ShowBackgroundSettings`/`ShowLauncherSettings`; `SettingsScreen.kt:90-106` setzt `area`, löscht aber `languagesOpen` nicht → `LanguagePacksScreen` bleibt vor Scroll-Effekt (121-135) aktiv. |
| `R1-6-028` | K2 | `BESTÄTIGT` | K2 | — (Android) | `ShareScreen.kt:131-137` schluckt `CoreException` bei `ScreenApi.devices()` still; `SharePeers.kt:66-68,97-103,273,367` blendet Bildschirm-Menüeinträge kommentarlos aus oder hält veraltete Daten ohne Hinweis. |
| `R1-6-029` | K3 | `BESTÄTIGT` | K3 | — (Android) | `ShareDeviceCard.kt:79` nennt „Einstellungen → Share-Server“ (nicht in `SettingsNavigation.kt:22-25`, real unter „Dieses Gerät“ `ShareScreen.kt:212`); `SettingsScreen.kt:141` lässt SMB aus (`ConnApi.kt:94`); „Direct-Code“ vs. „Direkt-Code“ (`SharePeers.kt:205`) `(Designentscheidung verbleibt bei Astra D-SYN)`. |

---

## (d) Detailverifikation: Alle K0/K1-Befunde, Abstufungen, Zusatzfunde und P1-Prüfliste

### d.1 Verifizierter K0-Befund (1 ID)

#### `R1-6-001` · `BESTÄTIGT` (K0 — Verletzung der Sicherheitsgrenze S6 / `FLAG_SECURE`)
- **Geprüfte Code-Belege:**
  - `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesScreen.kt:190-192,238-263,339-346`: `if (vm.activeTab?.listing?.location?.startsWith("vault://") == true) SecureWindow()` hängt ausschließlich am aktiven Tab (`vm.activeTab`). Im Zweispaltmodus (`wide`, ab 840 dp) zeigt `PaneView` beide Spalten gleichzeitig; Tippen auf die nicht-verschlüsselte Nachbarspalte schaltet `vm.activePane` um.
  - `android/app/src/main/java/app/smartexplorer/android/ui/vaults/SecureWindow.kt:25-41`: Beim Verlassen der Komposition ruft `DisposableEffect.onDispose` `SecureFlags.release(window)` auf. Sinkt der Referenzzähler auf 0, wird `WindowManager.LayoutParams.FLAG_SECURE` entfernt, obwohl die zweite Spalte weiterhin entschlüsselte Tresor-Dateinamen sichtbar auf dem Bildschirm darstellt.
  - `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesSheets.kt:48-63`: `TabsSheet` öffnet ein `ModalBottomSheet` (eigenes Android-Fenster) ohne `ModalBottomSheetProperties(securePolicy = SecureFlagPolicy.SecureOn)` und rendert Titel sowie Speicherorte sämtlicher geöffneter Tabs.
- **Erreichbarkeit & Absicherung:** Kein globaler Schutz auf Activity-Ebene und kein zweites `SecureWindow()` in `FilesScreen.kt` (verifiziert per Vollsuche `SecureWindow|SecureOn|FLAG_SECURE` im gesamten Android-Quellbaum). Der Auslösepfad ist unmittelbar reproduzierbar.

---

### d.2 Verifizierte Desktop-K1-Befunde (`R1-4` und `R1-5`)

1. **`R1-4-001` / `R1-5-006` (`DUP-01`) · `BESTÄTIGT` (K1):**
   - `native/crates/gui/src/lib.rs:150-151` setzt `.with_inner_size([1400.0, 900.0]).with_min_inner_size([900.0, 600.0])`; `frame_update.rs:75-79` sendet einmalig `ViewportCommand::Maximized(true)`; `screen_launch.rs:33-34` setzt `.with_inner_size([1280.0, 800.0]).with_min_inner_size([640.0, 400.0])`.
   - **Rechenprüfung:** Bei 1920×1080@150 % (`ppp = 1.5`) verlangt der Explorer `1350×900` physische Clientpixel (Halb-Snap `960×1040 px` ist 390 px zu schmal; Viewer `960×600 px` füllt die volle Halbzone vor Rahmen). Bei 1366×768@150 % beträgt die gesamte physische Monitorhöhe 768 px (`512 pt < 600 pt` Mindesthöhe). Auf Linux-Tiling-WMs unterschreiten `640×700` und `800×550` das Minimum direkt.

2. **`R1-4-002` · `BESTÄTIGT` (K1):**
   - `native/Cargo.lock` belegt exakt `eframe 0.29.1`, `egui 0.29.1`, `egui-winit 0.29.1`, `winit 0.30.13`.
   - Vollsuche `MinInnerSize|with_min_inner_size` in `native/crates/gui/src/` liefert exakt 0 Aufrufe von `ViewportCommand::MinInnerSize` und 4 statische `with_min_inner_size`-Stellen (`lib.rs:151`, `screen_launch.rs:34`, `family_viewer.rs:24`, `access_consent_ui.rs:54`).
   - Bestätigtes Upstream-Verhalten: `egui-winit 0.29.1` konvertiert `min_inner_size` über `ppp` in `winit::dpi::PhysicalSize`, und `winit 0.30.13` behält `Size::Physical` bei `WM_DPICHANGED`/`WM_GETMINMAXINFO` unverändert bei. Ein bei 200 % gestarteter Explorer behält `1800×1200 px` physisches Minimum auf einem 100-%-1080p-Monitor (`1200 > 1080`).

3. **`R1-4-003` · `BESTÄTIGT` (K1, betrifft Windows und Linux):**
   - `dialogs.rs:11-16` (`Umbenennen: {title}`, `.anchor(Align2::CENTER_CENTER, [0.0, 0.0])`), `text_view_window.rs:141` → `text_view_ui.rs:40` (`"{self.name} – Ansicht"`), `merge_ui.rs:14` (`"Zeilenvergleich: {m.rel}"`).
   - `theme.rs:88` setzt `TextStyle::Heading = 18.0 pt`. `egui::Window` misst die Titelzeile mit `TextWrapMode::Extend` (unbegrenzte Breite), wodurch lange Dateinamen/Relativpfade die Fensterbreite über `max_size` hinaus aufdehnen. Durch `.anchor(CENTER_CENTER)` bei `Umbenennen` ragen die rechtsbündigen Schaltflächen „Umbenennen“/„Abbrechen“ (`dialogs.rs:32-38`) aus dem Viewport und das Fenster ist nicht verschiebbar.

4. **`R1-4-004` / `R1-5-012` (`DUP-02`) · `BESTÄTIGT` (K1):**
   - `quickshare_send_dialog.rs:49-58` öffnet ein direktes `egui::Window` ohne `.vscroll(true)`; `TextEdit::multiline` nutzt nur `.desired_rows(4)` (Zeilen 146-150, keine Maximalhöhe); die Empfängerschleife (Zeilen 182-198) besitzt keine `ScrollArea`; PIN, Status und Aktionszeile folgen am Ende (Zeilen 202-260).
   - `quickshare_ui.rs:30-41,241-293` rendert eingehende Quick-Share-Angebote ebenfalls ohne `ScrollArea` nacheinander.

5. **`R1-4-005` / `R1-5-002` (`DUP-03`) · `BESTÄTIGT` (K1):**
   - `quickshare_send_dialog.rs:19-30` (`open_quickshare_send_selected`) behält `self.selection` aktiv.
   - `frame_keyboard.rs:458-479` (`blocks_explorer_shortcuts`) listet `self.quickshare.send_dialog.open` nicht. Da der Dialog ein reguläres `egui::Window` (`Order::Middle`) ist, greift `menu_open` (`frame_keyboard.rs:45-56`, prüft `any_popup_open()` und `Order::Foreground`) nicht. Ein `Entf`-Druck im Dateimodus ohne fokussiertes Textfeld ruft `KbdAct::TrashSel` → `self.trash_selected()` → `start_local_recycle()` (`delete_actions.rs:24-36,140-169`) auf der Explorer-Auswahl im Hintergrund aus; ebenso schließt `Strg+W` den Explorer-Tab.

6. **`R1-4-006` + `R1-4-009` / `R1-5-009` (`DUP-04`) · `BESTÄTIGT` (K1):**
   - `folder_conflict_ui.rs:69-119`: zentriertes `egui::Window` ohne `.vscroll(true)` und ohne `.open(...)`; Zeilen 101 und 107 iterieren alle `folder.samples` und `folder.omitted_paths` ohne Begrenzung vor „Übernehmen“/„Abbrechen“ (Zeilen 110-114).
   - `content_replace_confirm.rs:86-158,192-198,281-369`: zentriertes, nicht resizierbares Fenster ohne Gesamtbildlauf; `confirm_lines` gibt vollen `job.root` und `job.replacement` aus, danach folgen zwei `CollapsingHeader` mit je `ScrollArea::max_height(160.0)` (= 320 pt, Zeilen 313-336) vor der Entscheidungszeile (Zeilen 340-369).

7. **`R1-4-007` / `R1-5-010` (`DUP-05`) · `BESTÄTIGT` (K1):**
   - `share_apps_ui.rs:117-123` (`surface_windows`) nutzt ein direktes `egui::Window` ohne `.vscroll(true)`. `share_apps_catalog.rs:41-115` rendert 12 Einträge pro Seite mit 32-pt-Icon, eigener `collapsing("App-ID")`-Zeile und Gruppenrahmen (mindestens `12 × (32 + 20) = 624 pt` vor Rahmen, Suche, Seitennavigation und Titelleiste; übersteigt 614 pt auf 1366×768@125 %).

8. **`R1-4-008` / `R1-5-011` (`DUP-06`) · `BESTÄTIGT` (K1):**
   - `family_viewer.rs:24` erlaubt `min_inner_size([320.0, 200.0])`. `family_viewer_ui.rs:90-188` baut ein nicht resizierbares, nicht scrollendes `egui::Window` mit Titel, Verbindung, Steuerungsstatus, Erklärzeilen, Fokus, Größenübernahme, Programm schließen, Aktualisieren und Diagnose vor „Verbindung trennen“ (Zeile 184). Zusätzliche Verschärfung am Code verifiziert: Bei aktiver Steuerung (`self.control && self.can_control()`) bricht `family_viewer.rs:215-220` das OS-Fensterschließen ab (`CancelClose`) und öffnet stattdessen `self.menu` — wodurch die abgeschnittene Schaltfläche „Verbindung trennen“ der einzige reguläre Trennweg ist.

9. **`R1-5-001` · `BESTÄTIGT` (K1, betrifft Linux und Windows):**
   - `desktop_surface_grid_ui.rs:105-108` führt `input::keyboard(ctx, &mut cx, &model)` vor `windows::show(ctx)` aus (`windows::show` öffnet den Programmkatalog mit Suchfeld in `share_apps_catalog.rs:28`).
   - `desktop_surface_input_ui.rs:56-82` bricht ausschließlich bei `cx.state.rename.is_some()` ab und prüft weder `ctx.wants_keyboard_input()` noch offene Overlay-Fenster. `Strg+A` gefolgt von `Entf` im Suchfeld des Programmkatalogs markiert alle Desktop-Dateikacheln und löst `DesktopOp::Recycle` für alle Desktop-Dateien aus.

10. **`R1-5-003` · `BESTÄTIGT` (K1, Linux X11):**
    - `x11_monitors.rs:47-52` liest physische RandR-Koordinaten (`crtc_info`). `desktop_surface_app.rs:351-352` übergibt diese ohne Teilung durch `ppp` an `ViewportBuilder::with_position` und `with_inner_size` (egui-Punkte, die `egui-winit` mit `ppp` multipliziert). Vollsuche in `native/crates/gui/src/desktop/os/linux_os/` bestätigt 0 `configure_window`-Aufrufe in `x11_surface.rs`.

11. **`R1-5-004` · `BESTÄTIGT` (K1, Linux GNOME Wayland):**
    - `gnome_dbus.rs:255-259` liefert bereits logische Maße (`1280×720` für 2560×1440@2×). `linux_os/mod.rs:221-225` liefert unter Wayland `None` für `work_area`. `desktop_surface_host.rs:358-363` fällt auf `monitor_rect` (`1280×720`) zurück. `desktop_surface_grid_ui.rs:154-164` vergleicht `screen.size() * ppp` (`2560×1440`) mit `work_size` (`1280×720`), stellt Differenz `> 2.0` fest und teilt `work_size` ein zweites Mal durch `ppp = 2.0` → `640×360` (ergibt 3 statt 6 Kachelreihen). `layer_shell/host.rs:62-64` liefert `None`, daher ist `LayerHost` von diesem Pfad nicht betroffen (wohl aber von `R1-5-024`).

12. **`R1-5-005` (`DUP-15` mit `R1-4-019`) · `BESTÄTIGT` (K1):**
    - `desktop/core/layout.rs:208-221,257` begrenzt `LayoutOp::Grid` nur auf `rows` und legt unbegrenzt Spalten nach rechts an (Spalte 13 beginnt bei `12 + 13 × 104 = 1364 > 1280` und ist off-screen unerreichbar).
    - Zusätzlich enthält `R1-5-005` das ungescrollte `room_flyout` (`desktop_surface_grid_ui.rs:33,344-396`, identisch zu `R1-4-019`). Rechenpräzisierung: `max_width = FLYOUT_COLUMNS * CELL.x = 416.0` fasst mit `item_spacing.x = 6.0` maximal 3 Spalten (`4 × 104 + 3 × 6 = 434 > 416`), sodass 21 Mitglieder 7 Zeilen (`756 pt`) und 29 Mitglieder 10 Zeilen (`1080 pt`) vor Kopf und Rand beanspruchen.

13. **`R1-5-007` (`DUP-07` mit `R1-4-010`) · `BESTÄTIGT` (K1):**
    - `central_tabs.rs:50-75`: Bei 800 pt Breite mit 300 pt Seitenleiste + 360 pt Zusammenfassung bleibt `full.width() = 140 pt`. `half = ((140 - 9) / 2).max(80.0) = 80.0` → zwei Spalten + 9 pt Trenner benötigen `169 pt > 140 pt`. Zeile 74 ruft `ui.set_clip_rect(rect)` auf, was das Eltern-Clip-Rechteck ersetzt statt schneidet; die rechte Spalte malt über das rechte `SidePanel` und `self.pane_rects` (Zeile 68) überlappt die Zusammenfassung als Drop-Ziel. Bei 640 pt (190+280 → 80,5 pt/Spalte) schneidet `ui_pane_search` (Zeilen 197-238) Modus- und Löschschaltfläche ab.

14. **`R1-5-008` (`DUP-07` mit `R1-4-010`) · `BESTÄTIGT` (K1):**
    - `content_search_results_ui.rs:259-289`: `max = (ctx.screen_rect().height() * 0.8).max(120.0)`. Bei 800×550 darf das untere Panel 440 pt einnehmen und verdrängt das nachgelagerte `CentralPanel` (Dateiliste) auf 0 pt. Die einzeilige `ui.horizontal`-Kopfzeile (Zeilen 265-286) schiebt `×` („Ausblenden“) bei geringer Dockbreite oder gesetzter `self.notice` rechts aus dem sichtbaren Bereich.

15. **`R1-5-013` · `BESTÄTIGT` (K1, betrifft Linux und Windows):**
    - `frame_keyboard.rs:231-233,378-382` (`Strg+Umschalt+E` → `KbdAct::RevealInExplorer`) und `omni_accel.rs:169,276-282` (`OmniCmd::Reveal`) rufen `self.open_in_explorer(&p)` (`view_selection.rs:106-108`) → `reveal_path_in_file_manager` (`linux_os.rs:36-42,51-65` `xdg-open`) auf, ohne `self.remote.is_some()` zu prüfen. Ein Remote-Pfad wie `/tmp/x` auf SFTP/Share wird dadurch als lokaler Pfad `/tmp` an den lokalen Dateimanager übergeben (Verstoß gegen den P1.1-Remote-Lokator-Vertrag).

---

### d.3 Verifizierte Android-K1-Befunde (`R1-6-002` bis `R1-6-012`)

1. **`R1-6-002` · `BESTÄTIGT` (K1):** `VaultSyncSheet.kt:47-68,76-90,94-105` setzt bei Klick auf „Ordner“ `target = "location"; picking = true`, ohne `with` (zuvor durch Klick auf eine Tresor-Site auf `other.site` gesetzt) zurückzusetzen. Abbruch des Ordnerwählers setzt nur `picking = false`; die Primäraktion (`enabled = with != null`) sendet `VaultApi.syncCreate(siteId, "location", other.site, direction)`.
2. **`R1-6-003` · `BESTÄTIGT` (K1):** `VersionsScreen.kt:42-43,88-117` behält `legacySide` in `remember { mutableStateOf("a") }` über Dialog-Schließen und -Wiederöffnen hinweg; `AlertDialog.text` besitzt kein `verticalScroll`. Eine zuvor gewählte Seite `"b"` bleibt beim nächsten Legacy-Eintrag aktiv, auch wenn die Auswahlzeile im Textslot abgeschnitten ist.
3. **`R1-6-004` · `BESTÄTIGT` (K1):** `AppRoot.kt:108-109,150-161` (`NavigationRail`, 80 dp) und `FilesScreen.kt:84-85,193-197,238-263` (`PlacesPanel` 280 dp + zwei Panes) schalten alle gleichzeitig bei `840 dp` ein. Rechenprüfung: `(840 - 80 - 280) / 2 = 240 dp` (bei 915 dp: `277,5 dp`), während `SelectionTopBar` (`FilesTopBar.kt:139-171`) 6 `IconButton`s (`6 × 48 = 288 dp`) plus Titeltext rendert.
4. **`R1-6-005` · `BESTÄTIGT` (K1):** `FileRow.kt:71,74,78,81,92,99,139` kombiniert feste `.height(44/60.dp)`, ein 32-dp-Klappziel und unbegrenzten `(entry.depth * 16).dp`-Einzug. Rechenprüfung bei 360 dp Breite und Tiefe 13: `8 + 208 + 32 + 56 + 8 + 48 = 360 dp` → `0 dp` Restbreite für den Dateinamen.
5. **`R1-6-006` · `BESTÄTIGT` (K1):** `FilesScreen.kt:235,282-299` rendert `BottomBars` als ungescrollte `Column`; `FilesBars.kt:57-76` zeichnet eine volle `EditCard` je geänderter Datei aus `FilesViewModel.kt:233` (bis zu 100 Einträge) und verdrängt Dateiliste und `PasteBar`.
6. **`R1-6-007` · `BESTÄTIGT` (K1):** `FilesSheets.kt:103-137` (`ViewOptionsSheet`) und `145-178` (`PropertiesSheet`) nutzen ungescrollte `Column` in `ModalBottomSheet`; `PropertiesSheet:156` gibt `state.locations.joinToString("\n")` unbegrenzt vor Größe und Kopieraktion aus.
7. **`R1-6-008` · `BESTÄTIGT` (K1):** `VaultSettingsScreen.kt:187-224`, `VaultUnlockSheet.kt:158-207` und `VaultSyncSheet.kt:53-93` nutzen ungescrollte `Column` in `ModalBottomSheet`; bei 412 dp Querformat oder aktiver IME + 200 % Schrift liegen Bestätigungs- und Eingabeaktionen außerhalb des sichtbaren Bereichs.
8. **`R1-6-009` · `BESTÄTIGT` (K1):** `LoginViewScreen.kt:58-90` platziert 8 `Text`-Zeilen und 2 Button-`Row`s in einer ungescrollten `Column` oberhalb von `AndroidView(LoginCanvas, Modifier.weight(1f))`; bei erschöpfter Höhe schrumpft die Fernbildfläche auf 0 dp.
9. **`R1-6-010` · `BESTÄTIGT` (K1):** `ScreenViewScreen.kt:354-356,648-650,689-703` + `ScreenTouch.kt:30-85`: Resize ruft `transform.clamp(...)` nicht auf (Rechenprüfung: `1200×800` @ Zoom 3 mit `panX = +1200` nach Resize auf `360×640` → `left = (360 - 1080)/2 + 1200 = +840 > 360`, Schnittrechteck leer → `hiddenSinceFrame = true` + `releaseInputs()`). Zusätzlich bindet `.pointerInput(Unit)` veraltete `viewW`, `viewH`, `aspect` und `nativePixels`.
10. **`R1-6-011` · `BESTÄTIGT` (K1):** `SeLayers.kt:106,112,123-153` und `WidgetPicker.kt:135,141,164-174` setzen eine ungewichtete `LazyColumn` vor die Fußzeile (`Hinzufügen`/`Schließen`) in eine durch `0.8 * screenHeightDp` begrenzte `Surface`; bei 412 dp Bildschirmhöhe (`maxHeight = 329,6 dp`) verdrängen bereits 8 Einträge (`8 × 48 = 384 dp`) die Fußzeile auf 0 dp.
11. **`R1-6-012` · `BESTÄTIGT` (K1):** `FileDialogs.kt:149-196` (`DeleteDialog`) nutzt eine ungescrollte `Column` in `AlertDialog.text`; bei rein ausgewählten Ordnern in gefilterter rekursiver Ansicht (`count == 0`) bleibt `Löschen` (`enabled = total > 0`) deaktiviert, solange die potenziell abgeschnittene Checkbox `withFolders` nicht erreichbar ist.

---

### d.4 Abstufungen, Widerlegungen, Bewusste Grenzen und Präzisierungen

#### Einzige Abstufung (`ABGESTUFT`): `R1-4-017` (K2 → K3)
- **Befund:** `central_tabs.rs:297-305` zeigt am neunten Tab (`i == 8`) den Tooltip „Alt+9 — zu diesem Tab“, während `frame_keyboard.rs:421-425` bei `n == 8` zum letzten Tab springt, `omni_accel.rs:80-84,99` beim Alt-Tipp `9` Index 8 ausführt und `prefs_tabs.rs:215-241` die horizontale Tabbar beim Tastaturwechsel nicht in Sicht scrollt.
- **Technische Begründung der Abstufung:** Alle Funktionen arbeiten fehlerfrei; die F1-Hilfe (`dialogs.rs:253`) dokumentiert „Alt+1..9 → Tab 1..8 / letzter Tab“ bereits korrekt. Der identische Sachverhalt wurde im Schwesterbericht `R1-5-028` von Astra selbst zutreffend als **K3 (Niedrig)** eingestuft. Nach P8 („kleinere Konsistenzverbesserung“) ist K3 die konsistente Einstufung für beide Berichte.

#### `WIDERLEGT` (0 IDs) und `BEWUSSTE_GRENZE` (0 IDs)
- Kein einziger der 78 Befunde erwies sich als False Positive (alle zitierten Codepfade sind real vorhanden und erreichbar; kein Befund kollidiert mit einer in `docs/TODO.md` oder `docs/ARCHITEKTUR.md` geschlossenen Nutzerentscheidung).
- **Geprüfte Sonderfälle gegen `BEWUSSTE_GRENZE`:**
  - `R1-5-020` (`linux_os.rs:117` `show_properties_for_path` leer): Keine dokumentierte Ausnahme; gleichzeitig bewirbt F1 (`dialogs.rs:288`) `Alt+Eingabe` als Eigenschaften. Daher `BESTÄTIGT` (K2).
  - `R1-6-025` (`frameTiming`/`stations` in Android Screen-UI): `docs/TODO.md:91` (`VERB-ANDROID-STATISTIK`, Status `⬜`) führt dies als offenen Paritätsrückstand, nicht als geschlossene Grenze. Zudem korrigiert `R1-6-025` präzise den überholten Teil des Board-Eintrags (`stats = event.body`, `chainVirtualDisplay`, `chainRateCeilingKbps`, `DeliveryReport` sind bereits angebunden). Daher `BESTÄTIGT` (K2).

#### Fünf sachliche Präzisierungen und Zusatzfunde aus V1-456 für `D-SYN`
1. **7. unregistrierter Dialogschlüssel (`R1-4-011` vs. `R1-5-015`):** `R1-4-011` behauptet, alle neun Picker-Schlüssel seien registriert. Tatsächlich definiert `picker_types.rs:62` den 10. Picker-Schlüssel `picker.mask_scope`, der in `dialog_geometry_store.rs` `KEYS` fehlt (von `R1-5-015` korrekt als 7. fehlender Schlüssel erfasst).
2. **Vier zusätzliche `Color32::RED`-Stellen (`R1-4-016` / `R1-5-022`):** Neben `share_apps_ui.rs:253`, `share_rdp_ui.rs:148,175` und `share_tcp_ui.rs:206,276` (in `R1-4-016` grob als `156–206` referenziert) verwenden vier weitere Dateien in `native/crates/gui/src/app/core/` festes `Color32::RED`: `family_picker.rs:112`, `login_viewer.rs:231`, `share_rdp_this_device.rs:134` und `share_rdp_sessions.rs:34,73`.
3. **Spaltenzahl im Raum-Flyout (`R1-4-019` / `R1-5-005`):** Mit `CELL.x = 104.0`, `FLYOUT_COLUMNS = 4.0` (`max_width = 416.0`) und `item_spacing.x = 6.0` passen real nur 3 Kacheln je Zeile (`4 × 104 + 3 × 6 = 434 > 416`), wodurch die vertikale Überlaufhöhe noch größer ausfällt als in den Berichten überschlagen (21 Mitglieder = 7 Zeilen = 756 pt; 29 Mitglieder = 10 Zeilen = 1080 pt).
4. **Zusätzliche `LayerHost`-Betroffenheit (`R1-5-024`):** `desktop_surface_wallpaper_ui.rs:54-64` teilt `span_area` auch für `LayerHost` (wlr-layer-shell) durch `ppp`, obwohl `Monitor.rect` dort ebenfalls in logischen Koordinaten vorliegt.
5. **Zusätzlicher Back-Pfad in `SettingsScreen.kt:107-110` (`R1-6-017`):** Ist `area == SettingsArea.Vaults` innerhalb von `SettingsScreen` aktiv, greift `VaultsHost`'s `BackHandler` nur bei `page != VaultPage.List`; auf `VaultPage.List` verlässt System-Zurück ganz `SettingsScreen` statt wie der Pfeil (`onBack = { area = SettingsArea.ThisDevice }`) zu `ThisDevice` zurückzukehren.

---

### d.5 P1-Null-Regressions-Prüfliste (verbindliche technische Schranken für `D-SYN`)

Jeder Umsetzungsplan aus `D-SYN` muss folgende am Quelltext verifizierte P1-Invarianten zwingend wahren:

1. **Windows-Manifest-DPI vs. Desktop-Wächter (`native/app.manifest` + `desktop/os/windows/monitors.rs:7-13`, relevant für `R1-4-002`):** `native/app.manifest` deklariert bisher nur `<longPathAware>true</longPathAware>`, kein `<dpiAwareness>`. Der fensterlose Windows-Desktop-Wächter verlässt sich dokumentiert darauf, nicht DPI-bewusst zu sein, damit ein DPI-Wechsel als geändertes `rcMonitor` erkannt wird (C1.2-DPI-Regel). Eine Manifest-Umstellung auf `PerMonitorV2` darf nur zusammen mit einer Anpassung der Monitor-/DPI-Änderungserkennung im Desktop-Wächter erfolgen.
2. **Persistenzformat `dialog_geometry.json` v1 (`dialog_geometry_store.rs`, relevant für `R1-4-011` / `R1-5-015`):** Ergänzung der 7 fehlenden Schlüssel behält Version 1 sowie bestehende Schlüsselnamen (einschließlich Alt-Schlüssel `share_window_ui.0`), speichert niemals Titel oder Pfade und schreibt temporäres Viewport-Clamping nicht als Benutzergröße zurück.
3. **Persistenz `ui_state` / `show_summary` / Panel-Entkopplung (`frame_layout.rs`, `settings_ui.rs`, `status_errors.rs`, relevant für `R1-4-001`, `R1-4-010`, `R1-5-006`, `R1-5-007`, `R1-5-008`, `R1-5-014`):** Responsives Einklappen von Seitenleiste oder Zusammenfassung sowie vertikales Split-Stapeln dürfen gespeicherte Präferenzen nicht überschreiben. Dialog-Auslöser, die bisher im Renderpfad von Seitenleiste (Tresor-Dialoge) oder Statusleiste (Hostschlüssel-/Rechte-Dialoge) hängen, müssen vor dem responsiven Ausblenden entkoppelt werden.
4. **Persistenz `DesktopLayout` (`desktop/core/layout.rs`, relevant für `R1-5-005` / `R1-4-019`):** Projektion oder Seitenwechsel überbreiter Desktop-Zellen darf gespeicherte Zellkoordinaten nicht überschreiben.
5. **Remote-Lokator- und Sicherheitsvertrag (`R1-4-015`, `R1-5-013`, `R1-5-021`):** Kein stilles Umwandeln eines verweigerten Remote-Move in Kopieren (P1.2); Beibehaltung lokaler Windows-Pfadausgabe mit Rückstrich in `copy_paths_to_clipboard` bei gleichzeitiger Korrektur für POSIX- und Remote-Pfade; konsequente Trennung nach `self.remote.is_some()` bei `RevealInExplorer` und `OmniCmd::Reveal`.
6. **Share-Tab-Nummern 0–9, 14 Einstellungsbereiche, Kürzel und Navigationsklicks (`R1-4-013`, `R1-4-017`, `R1-4-018`, `R1-5-018`, `R1-5-027`, `R1-5-028`, `R1-5-029`):** Keine Änderung an gespeicherten Tab-Nummern 0–9 (`share_window_ui.rs:17-91`), an den 14 Bereichen von `settings_navigation.rs`, an `Alt+9` (letzter Tab) oder Alt-Tipp `9` (Index 8); Navigationsklicks wie „Share-Server“ dürfen niemals automatisch eine Netzwerkverbindung starten (P1.2).
7. **X11 `WM_CLASS` vs. Wayland `app_id` (`R1-5-026`) und `install-linux.sh` (`R1-5-025`):** Wayland-`app_id` auf `smart-explorer` angleichen, aber bestehende X11-`WM_CLASS` für bestehende Nutzer-WM-Regeln beibehalten und nur deren verifizierten Wert in `StartupWMClass` eintragen.
8. **Android `FLAG_SECURE`-Referenzzählung (`R1-6-001`):** `SecureWindow()` über alle gleichzeitig sichtbaren Panes auswerten (nicht nur `vm.activeTab`) und `SecureFlagPolicy.SecureOn` auf `TabsSheet` (sowie jedem Overlay mit Tresorpfaden) setzen, ohne den Referenzzähler in `SecureFlags` aus dem Gleichgewicht zu bringen.
9. **Android-Bestandsverträge (`AppPrefs`, `AppNav`, `MainTab.Share`, `MoreRequests`, `GridGeometry`, `DeleteDialog`, `VaultSyncSheet`, `VersionsScreen`):**
   - `AppNav.kt:128` dekodiert `selectTab` über `MainTab.entries.firstOrNull { it.name == value }`: `MainTab.Share` sowie alle `AppNav`-Token (`openLocation`, `selectTab`, `showTransfers`, `openJobConflicts`, `showShareRequests`, `showUpdate`, `showBackgroundSettings`, `openScreen`, `openApps`, `showScreenGrid`, `openVaultCompare`, `showLauncherSettings`) dürfen nicht umbenannt werden.
   - `AppPrefs`-Schlüssel bleiben unverändert.
   - Eine Erhöhung von `GridGeometry.INDICATOR_DP` (`32f` → `48f` in `R1-6-016`) verringert `areaH` um 16 dp; `GridGeometry.placeLayout` (`GridGeometry.kt:98-168`) ist nachgewiesen verlustfrei und überschreibt das gespeicherte Layout nicht.
   - Korrekturen an `DeleteDialog` (`R1-6-012`), `VaultSyncSheet` (`R1-6-002`) und `VersionsScreen` (`R1-6-003`) dürfen bestehende sichere Vorbelegungen (`withFolders = false`, `legacySide = "a"` bei jedem Öffnen, `with = null` bei Zielwechsel) bewahren und keine zusätzlichen Bestätigungsdialoge einführen (P1.2).

---

## Lese- und Schreibprotokoll

- **Einzige erstellte/geschriebene Datei:** `docs/plaene/2026-12-24-vollreview/verifikation/V1-456-gui-tech-check-neon.md`.
- **Unveränderte Dateien:** Keine Produktiv-, Test-, Befund- oder Board-Dateien geändert; keine Build-, Test-, Gradle-, Cargo- oder Git-Schreibbefehle ausgeführt; keine Subagenten gestartet.
- **Gelesene Quellen (vollständige Aufzählung):**
  - Dokumentation und Befunde: `docs/plaene/2026-12-24-vollreview/review-parameter.md`, `docs/plaene/2026-12-24-vollreview/befunde/R1-4-gui-design-windows-astra.md`, `docs/plaene/2026-12-24-vollreview/befunde/R1-5-gui-design-linux-astra.md`, `docs/plaene/2026-12-24-vollreview/befunde/R1-6-gui-design-android-astra.md`, `docs/ARCHITEKTUR.md`, `docs/TODO.md`.
  - Wurzeldateien: `native/app.manifest`, `native/Cargo.toml`, `native/Cargo.lock`, `install-linux.sh`.
  - Rust-Quellen unter `native/crates/gui/src/`: `lib.rs`, `app/core/{access_consent_ui,central_tabs,content_replace_confirm,content_search_dialog,content_search_results_ui,delete_actions,desktop_surface_app,desktop_surface_grid_ui,desktop_surface_host,desktop_surface_input_ui,desktop_surface_menu_ui,desktop_surface_tile_ui,desktop_surface_wallpaper_ui,desktop_surface_windows,dialog_geometry,dialogs,family_viewer,family_viewer_ui,filterbar,folder_conflict_ui,frame_keyboard,frame_layout,frame_update,job_editor_ui,menus_sync,merge_ui,omni_accel,picker_types,prefs_tabs,quickshare_send_dialog,quickshare_ui,screen_launch,screen_render_app,screen_tile_face,screen_tile_grid,settings_ui,share_access_dialog_ui,share_access_room_ui,share_apps_catalog,share_apps_ui,share_rdp_ui,share_window_ui,shell_commands,shell_toolbar,sync_partner_editor,sync_partners_ui,table,text_view_ui,text_view_window,theme,transfer_route,view_selection}.rs`, `app/os/shared/{dialog_geometry_store,drag_drop,file_actions}.rs`, `app/os/windows/shell_menus.rs`, `app/os/linux_os.rs`, `shell_menu/os/windows.rs`, `desktop/core/{layout,tiles}.rs`, `desktop/os/windows/monitors.rs`, `desktop/os/linux_os/{gnome_dbus,mod,x11_monitors,x11_surface,layer_shell/host}.rs`, `desktop/os/shared/wallpaper_image.rs`.
  - Android-Quellen unter `android/app/src/main/java/app/smartexplorer/android/`: `MainActivity.kt`, `ui/{AppNav,AppRoot}.kt`, `ui/vaults/{SecureWindow,VaultCompareDetail,VaultCompareScreen,VaultMerge,VaultOpenPolicy,VaultSettingsScreen,VaultSyncSheet,VaultUnlockSheet,VaultsScreen}.kt`, `ui/files/{ContentSearchPage,FileDialogs,FileRow,FilesBars,FilesScreen,FilesSheets,FilesTopBar,FilesViewModel,FolderSearch}.kt`, `ui/sync/{BlockDialog,MirrorDialog,VersionsScreen}.kt`, `ui/login/LoginViewScreen.kt`, `ui/screen/{FamilyScreen,ScreenChainInfoText,ScreenSession,ScreenTilesScreen,ScreenTouch,ScreenViewBars,ScreenViewDelivery,ScreenViewScreen}.kt`, `ui/settings/{BackgroundSettings,LanguagePacksScreen,SettingsForm,SettingsNavigation,SettingsScreen}.kt`, `ui/more/{MoreParts,MoreScreen}.kt`, `ui/share/{FamilyTargetsDialog,ShareDeviceCard,SharePeers,ShareScreen}.kt`, `ui/connections/{ConnectionDraft,ConnectionForm,ConnectionsScreen}.kt`, `ui/onboarding/StartupScreens.kt`, `ui/common/{ConfirmDialog,Feedback}.kt`, `ui/analytics/{AnalysisOverview,AnalysisParts,AppDetailDialog,ScanPages,TreemapView}.kt`, `ui/trash/TrashScreen.kt`, `ui/viewer/TextViewer.kt`, `launcher/se/SeLayers.kt`, `launcher/widgets/WidgetPicker.kt`, `launcher/ui/{HomePager,HomeScreen,ItemMenu}.kt`, `launcher/shortcuts/Shortcuts.kt`, `launcher/model/GridGeometry.kt`.
  - Android-Ressourcen unter `android/app/src/main/res/`: `values/themes.xml`, `values/strings.xml`, `xml/devices_widget_info.xml`, `xml-v31/devices_widget_info.xml`, `layout/devices_widget.xml`, `layout/devices_widget_row.xml`.
  - Statische Volltext-Prüfungen (`rg`) in `native/crates/gui/src/` (`MinInnerSize|with_min_inner_size|with_app_id`, `dialog_geometry::window`, `Color32::RED`, `pixels_per_point|ScaleFactor|MinInnerSize`, `configure_window|with_position|with_inner_size`) und `android/app/src/main/java/app/smartexplorer/android/` (`SecureWindow|SecureOn|FLAG_SECURE`, `frameTiming|frame_timing|stations`, `\.stats\b|PROTOCOLS\b`).
