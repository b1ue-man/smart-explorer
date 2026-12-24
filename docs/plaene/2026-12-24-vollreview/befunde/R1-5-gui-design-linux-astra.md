# R1-5 · Smart Explorer unter Linux: Fenster, Skalierung und Bedienung

**Dept 4B · Astra 6.3 · 24.12.2026 · statische Quellprüfung · Ausgangsstand `45209f42`**

**Entscheidung:** Zuerst Tastaturziele und Koordinaten korrigieren, dann die Mindestgröße senken – erst zusammen mit einer Aufteilung, die Platz für Dateiliste und Dialogaktionen sichert. Keine neue Oberfläche, keine neue Freigabe. Die helle und dunkle Palette sowie die kompakte Informationsdichte aus `theme.rs` bleiben der Maßstab.

| K0 Blocker | K1 Hoch | K2 Mittel | K3 Niedrig | Gesamt |
|---:|---:|---:|---:|---:|
| 0 | 13 | 14 | 2 | 29 |

**Dringend:** Ein Textfeld im Programmkatalog und der Quick-Share-Sender schützen die Dateiauswahl im Hintergrund nicht zuverlässig vor Entf (001–002). Die Desktop-Flächen verwenden X11-Pixel und logische GNOME-Rechtecke wie dieselbe Einheit (003–004). Bei 640 Punkten Breite lassen die beiden Seitenleisten in Standardbreite nur 170 Punkte für die gesamte Mitte (007). Die Punkte 009–012 betreffen Aktionen, die bei geringer Höhe aus dem sichtbaren Bereich rutschen. Kein belegter unwiederbringlicher Datenverlust. Keine vorgreifenden Urteile für den unabhängigen Gegencheck.

## 1. Maßstab, Leseumfang und Grenzen

- Verbindlich: `docs/plaene/2026-12-24-vollreview/review-parameter.md:28–39,111–156`, `docs/oberflaechen/INDEX.md`, `docs/oberflaechen/einstellungen.md`, `docs/oberflaechen/desktop-launcher.md`. Abgleich mit `docs/ARCHITEKTUR.md` und `docs/TODO.md`. Letztere Datei bleibt das Aufgabenboard; dieser Bericht ist ein Prüfdokument.
- Im Folgenden sind alle Pfade relativ zum Repository. **G** = `native/crates/gui/src/`, **C** = G + `app/core/`, **A** = G + `app/os/shared/`, **L** = G + `desktop/os/linux_os/`, **D** = G + `desktop/core/`, **S** = G + `desktop/os/shared/`. Die Matrix nennt die gelesenen Fenstereinstiege, die Einzelbelege zusätzlich die zugehörigen Aufrufer und Adapter. Geprüft: `native/Cargo.toml`, G/`lib.rs`, G/`app/mod.rs`, G/`app/os/linux_os.rs`, fokussierte Quellsuche in C, A, G/`app/os/linux_os/`, D, L und S, Desktop-Entry mit Startpfad und Icon in `install-linux.sh`. Graphify nur als Lesehilfe für GUI-Verbindungen; ausschlaggebend sind Quellzeilen.
- Keine laufende Anwendung, keine Messung, keine Bildschirmaufnahme, kein Build, kein Test, kein Commit. Nur als Quellbelege gelesen: C/`gui_design_task_ui.rs:51,116,187–214,224` (900×600 und 1400×900), C/`batches_dialog_task_tests.rs:13–30,41–60` (synthetische 360×300), S/`wallpaper_image_tests.rs:63–76` (Platzierung mit Faktor 1). Daraus folgt kein Laufzeitnachweis für Tiling oder Monitorwechsel.
- **Annahmen der Zahlenbeispiele:** Zoom 1, Maß in egui-Punkten; bei nativer Skalierung entspricht ein Punkt einem logischen Pixel. `ppp = pixels_per_point` meint tatsächliche Renderpixel pro egui-Punkt einschließlich Zoom. Physische Beispielauflösungen geteilt durch den angegebenen Faktor, gerundet; Panels, Rahmen und Teilungsfugen des Fenstermanagers sind noch nicht abgezogen. Nur die vom Client angeforderte Geometrie und die im Code berechneten Rechtecke sind belegt. Ob ein bestimmter WM eine Anforderung übernimmt, ist nicht gemessen.
- **D0 – Gegencheck für Feld 6 jedes Befunds:** `docs/ARCHITEKTUR.md:35,93,128,149,159,165,174,179,204–206,218,223–231` und `docs/TODO.md:98,124,142–145,187–198,214,219,231,270–278,363,377` sowie thematische Suche in beiden Dokumenten: keine dokumentierte Nutzerentscheidung oder Hardwaregrenze verlangt die jeweils benannte Fehlwirkung. Die dokumentierten Grenzen bleiben bestehen: kein erzwingbarer Desktop-Layer auf einem nicht unterstützenden WM, keine Windows-Registry-Integration oder Sprungliste unter Linux, keine Ausweitung von Layer-Eingabemethoden, externem Drag-and-drop, X11-INCR, GNOME-XML-Hintergründen oder unterstützten Shell-Versionen. Die offene kopflose GNOME-Variante und der Quick-Share-Hardwareabgleich sind keine Befunde. Tiling des Explorers unter i3 ist unabhängig vom Support für eine Desktop-Fläche.
- **N0 – Bestandteil von Feld 7 jedes Befunds:** ausschließlich Darstellung, lokale Bedienungszuordnung oder ausdrücklich benannte OS-Übersetzung. Keine Migration von Tabs, Orten, Zugangsdaten, Berechtigungen, Aufträgen, Konfliktentscheidungen, Backups, Protokollen, Desktop-Layout oder Updatezustand. Backend, Verbindung, Objekt-ID und Pfad bleiben zusammen; keine Gleichsetzung identischer Pfadtexte auf verschiedenen Gegenstellen. Keine neuen Bestätigungen, Kontrollen, Einrichtungsdialoge, restriktiveren Defaults oder abweichenden Freigaberegeln. Keine Änderung von IPC, Wire-Formaten, Altclient-Fallback, Updateprüfung, automatischer Installation, Fensterpräsenz, Handoff, Stopp, Wiederanlauf oder Rollback. Die Begründung je Vorschlag ist ein Entwurfsnachweis, keine Behauptung über eine bereits getestete Umsetzung.

## 2. Diagnosematrix

### 2.1 Skalierung, Monitorwechsel, Start

| Beispiel | 125 % | 150 % | 175 % | 200 % |
|---|---:|---:|---:|---:|
| 1366×768, ganzer Bildschirm | 1093×614 | 911×512 | 781×439 | 683×384 |
| 1920×1080, halbe Breite | 768×864 | 640×720 | 549×617 | 480×540 |
| 3840×2160, ganzer Bildschirm | 3072×1728 | 2560×1440 | 2194×1234 | 1920×1080 |
| Layer-Skalierungszähler bei Nenner 120 | 150 | 180 | 210 | 240 |
| Renderbreite für 640 Punkte bei effektivem Faktor | 800 px | 960 px | 1120 px | 1280 px |

**Einordnung:** Mutter/GNOME und KWin/Plasma sind für alle vier Faktoren zu berücksichtigen. Auf Wayland sind die tatsächlichen Größen- und Skalensignale zu verwenden, nicht pauschal der Wert im Systemeinstellungsdialog. Der [Fractional-Scale-Vertrag](https://wayland.app/protocols/fractional-scale-v1) definiert die 120stel; [xdg-shell](https://wayland.app/protocols/xdg-shell) erlaubt es, Größenhinweise zu übergehen. Keine pauschale Behauptung, eframe benutze denselben Renderweg wie die eigene Layer-Shell. Auf X11 sind RandR-Position und Fensterfaktor getrennte Eingaben; kein vorausgesetztes Per-Monitor-DPI-Ereignis. Quellenstand der externen Abgleiche: 24.12.2026.

| Fenster/Bereich | Beleg | Bruchpunkt oder bestehender Schutz | Ziel |
|---|---|---|---|
| Hauptfenster, Sway, Hyprland, i3, KWin-Tiling, GNOME-Hälfte | G/lib.rs:148–165; C/frame_update.rs:66–79 | 1400×900, mindestens 900×600, Maximierungswunsch; 640×700 und 800×550 unterschreiten das Minimum. | Tatsächliche Innenfläche führt; Startpräferenz ohne Rückkampf gegen zugewiesene Kachel. 006 |
| Hauptfenster nach Abziehen eines Monitors | C/prefs_tabs.rs:61–68; native/Cargo.toml:437; C/dialog_geometry.rs:17–45 | Kein Beleg für von der App restaurierte absolute Hauptfensterkoordinaten. Dialoge speichern Größen, nicht globale Positionen. | WM-Platzierung beibehalten, Größen gegen neue Innenfläche prüfen, nicht jede Verkleinerung speichern. 015 |
| se Desktop, X11 mit EWMH | L/x11_monitors.rs:47–51,98–125; C/desktop_surface_app.rs:320–355; L/x11_surface.rs:184–287 | Pixel werden zu Punktangaben; Fehler ab Faktor ungleich 1. | Physisches Zielrechteck einschließlich negativem Ursprung einmal anwenden. 003 |
| se Desktop, GNOME-Erweiterung | L/gnome_dbus.rs:223–260; C/desktop_surface_grid_ui.rs:147–165 | Logische Breite und Höhe erneut durch ppp geteilt. | Bei Zoom 1 exakt ein logischer Arbeitsbereich; Layoutzustand nicht mit falschen Zeilenzahlen belasten. 004 |
| se Desktop, Layer-Shell | L/layer_shell/registry.rs:20–92, surface.rs:54–73,96–123, state.rs:98–131,247–248, view.rs:161–185, render.rs:239–280, host.rs:53–84 | Eigener Buffer-/Viewport-Pfad; kein Work-Area-Abzug ohne Rechteck. Keine Gleichsetzung mit GNOME. | Bei Wechsel der bevorzugten Skala Buffer, Viewport-Ziel, Eingabe- und Zeichenrechtecke im selben Frame aktualisieren. |
| Desktop-Raster, Raum, Hintergrund | C/desktop_surface_grid_ui.rs:167–211,344–396; C/desktop_surface_wallpaper_ui.rs:54–64,107–148; S/wallpaper_image.rs:195–246 | Zeilen, aber keine Spaltenbegrenzung. Spannfläche verwendet logische Output-Koordinaten wie Pixel. | Überlauf erreichbar, Spannfläche nahtlos; Monitor-Key und Zellpräferenzen behalten. 005, 024 |
| Schrift, Symbole, Scrollen | C/theme.rs:27–57,81–110,138–150; C/frame_layout.rs:138–155; C/desktop_surface_grid_ui.rs:119–144 | 13 Body/Button, 11,5 klein, 18 Titel, 12 Mono; Raster 6×3, Bedienelementhöhe 22, solide Leiste 10. Ubuntu-Light mit Hack als zusätzlichem Fallback; Texturfilter linear; Nachzeichnen beim Scrollen. | Kein globaler DPI-Multiplikator. Messen mit aktiver Font-Galley; Linien und Icons am endgültigen Pixelraster ausrichten. Keine belegte generelle Unschärfe oder fehlende Glyphe. |

### 2.2 Hauptfenster, Navigation und Viewer

| Bereich | Datei:Zeile | Engstelle oder Schutz | Ziel |
|---|---|---|---|
| Tabbar, Alt-Hinweise | C/frame_layout.rs:18–23; C/central_tabs.rs:281–345; C/omni_accel.rs:78–112 | Horizontaler Scroll vorhanden; sichtbarer Ausschnitt und Tastaturziel fallen bei vielen Tabs auseinander. | Aktiven Tab bei Tastaturwechsel einblenden, keine DnD-Verschiebung im laufenden Drag. 028–029 |
| Navigation, Breadcrumbs, Menüs | C/shell_toolbar.rs:32–124; C/shell_commands.rs:5–86 | Pfadrest mindestens 60, sieben Symbolplätze; unter 1150 wandert nur Share nach »; Verbindung und Sync haben eigenen Scroll. | Erst Navigation, Eingabepfad, Abbruch, Überlauf sichern; Befehlsgruppen dynamisch umhängen. 014, 027 |
| Filter und Status | C/filterbar.rs:10,109–151,165,229; C/status_errors.rs:55–148 | Umbruch statt Einzelzeilenverlust; aktive Filter, Fortschritt, Auswahl und Fehler verbrauchen Höhe. | Aktive Kriterien als Kurzzeile, direkt erreichbare Abbrüche und Fehler; Detailbereich scrollbar. 008, 019 |
| Seitenleisten, Split, Dateitabelle | C/frame_layout.rs:45–67; C/central_tabs.rs:46–76,197–238; C/table.rs:5–7,51–69; C/table_scroll.rs:1–14 | Links 150–300, rechts optional 220–360. Horizontaler Tabellenscroll schützt keine Pane-Suchleiste. | Seitenleisten reversibel einblenden; Pane-Clip und Drop-Ziel auf Sichtfläche begrenzen. 007 |
| Suchdock, erneute Suche | C/text_tools.rs:440–480; C/content_search_results_ui.rs:252–344; C/content_search_panel_menu.rs:160 | 220 Standard, 80 Minimum, Maximum 80 % des ganzen Fensters. | Höhenbudget nach tatsächlicher Kopf-/Statushöhe; Kopfaktionen erreichbar. 008 |
| Lokaler und entfernter Kontext | C/table.rs:390–425; C/table_interaction.rs:97–110; C/remote_context_menu.rs:46–112,121–185; G/app/os/linux_os.rs:215–220 | Lokal wird der Ordner geöffnet, Hintergrundaktion leer; Remote hat ein eigenes Menü. | Lokalen Direktweg erhalten, zusätzlich dieselben App-Aktionen an Menütaste/Umschalt+F10 und sichtbarem Menü anbieten. Keine Shell-Extensions nachbauen. 013, 020–021 |
| Screen-Viewer und Gerätegruppe | C/screen_launch.rs:29–34,106–164,189–229; C/screen_viewer_app.rs:118–155,199–241,278–289 | 1280×800, Minimum 640×400; Fehlerfenster 480×160, Auswahl 560×200. 640×700 und 800×550 erfüllen Viewer-Minimum, 480×540 nicht. | Verfügbare Innenfläche für Bilder, lange Fehlermeldung unabhängig von Entscheidungszeile scrollen. |
| Viewer-Leiste, Wahl und Bild | C/screen_toolbar_wrap.rs:113–179,244–261; C/screen_viewer_choice.rs:24–74; C/screen_viewer_view.rs:248–301; C/screen_view_widget.rs:282–339 | Höhenreservierung, Overlay und Pan vorhanden; Schwellwerte der Größenanpassung nicht als Layoutverlust einstufen. | Zeilenumbruch vor Bildgeometrie messen; Auswahl und Eingabesperre beim Umbruch erhalten. |
| Zeiger und Bildkoordinaten | C/screen_viewport.rs:21–121; C/screen_cursor.rs:53–118 | Tatsächliche Größe berücksichtigt ppp, Bildursprung gerundet. Cursorform und Hotspot folgen Ziel-/Quellmaß; lokale Steuerung und Hostposition unterschieden. | Kein zweites Multiplizieren. Fit, 1:1, Pan und Übergang 125→200→150 % müssen dasselbe Quellpixel treffen; Zielabweichung höchstens ein Quellpixel bei 1:1. |
| Kachelansicht | C/screen_tile_grid.rs:31–32,337–365,392–425; C/screen_tile_face.rs:84–90,177–229 | Umbruch und Scroll, 160–480; Titel ohne Platzabzug für Statuspunkt. | Vollname semantisch, gemessene Kurzfassung sichtbar. 023 |
| Fernprogramm, Diagnose, Auswahlfehler | C/family_viewer.rs:20–24,315; C/family_viewer_ui.rs:67–188; C/family_picker.rs:202 | Fernprogramm 960×640, Minimum 320×200. Menüinhalt passt am Minimum nicht. | Lokale Eingabesperre halten, Menübody scrollen, Trennen sichtbar. 011 |
| Zugriffsentscheidung | C/access_consent_ui.rs:50–64,136–219,244–289 | 520×400, Minimum 420×320. Liste mit Aktionen je Anfrage scrollbar. | Keine globale Entscheidung. Aktive Anfrage mit ihren Aktionen zusammenhalten; 1200-ms-Schutz, erneute Aktivierung, Ablehnung beim Schließen und gesonderten Update-Stopp erhalten. |

### 2.3 Dialoginventar

**D** in dieser Tabelle (C/dialog_geometry.rs:17–45; C/theme.rs:158–166): `dialog_geometry::window` mit begrenzter Startgröße, erreichbarem Rechteck und voreingestelltem vertikalen Scroll; kein automatischer fester Fuß. **W**: direkter `egui::Window`-Einstieg; der [egui-Standard](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/containers/window.rs#L62-L95) aktiviert keinen Inhaltsscroll. W ist allein kein Fehler. Größen sind Wünsche, keine garantierten Außenmaße. Alle Dateien ohne Präfix hier unter C.

| Fensterfamilie | Einstiegspunkte | Verhalten bei 640×700 / 800×550 und Ziel |
|---|---|---|
| Umbenennen, Update bereit, Hinweis, Kürzel, unsigniertes Update | D dialogs.rs:12,61,156,197; update_unsigned_ui.rs:28 | Hinweis sperrt den Aufbau der Oberfläche bereits in frame_layout.rs:5–13. Lange Texte scrollen; Entscheidung unten lassen, keine Änderung der bisherigen Sperre. |
| Fehler, Lizenzen, SSH, Verbindungen | D error_log_ui.rs:16; licenses_ui.rs:85; host_key_ui.rs:71; connect_dialog_ui.rs:54 | 520×480 Verbindung nahe Höhenbudget; Schlüssel und Meldung vollständig kopierbar, Entscheidung getrennt. |
| Einstellungen und Share | D settings_ui.rs:51; share_access_dialog_ui.rs:385; share_access_room_ui.rs:111; share_rights_ui.rs:150; share_screen_codec_ui.rs:351,381 | Wunschgröße 640×400; Kategorieauswahl unter 44 Schriftgrößen kompakt. Keine zweite Share-Fensterebene. 018, 027 |
| Maschinenanmeldung, Programme | W share_login_ui.rs:100; share_apps_ui.rs:117 | Größenlimit der Anmeldung relativ zur Fläche; Programmliste dagegen ohne Gesamtscroll. 010 |
| Quick Share | W quickshare_send_dialog.rs:49; quickshare_ui.rs:30,241–293 | Sender 480×400, Eingangsbereich rechts oben mit 380 Breitenwunsch. Lange Listen von Aktionen trennen. 002, 012, 017 |
| Picker, Kopieren, Übertragungen, Zielordner | D picker_impl.rs:48,64–80,269–294; copy_dialog.rs:16; transfer_window.rs:99; W folder_conflict_ui.rs:69 | Picker-Baum anteilig bis 220 und umbrochene Fußzeile; Kopieren 600×380. Keine Pfadverkürzung im Datenmodell. 009, 015 |
| Dateisuche, Binnenabfrage, Ersetzen, Verlauf | D content_search_dialog.rs:312; W content_search_panel_menu.rs:160; content_replace_confirm.rs:192; content_replace_history.rs:291,328 | Suche 560×500. Bei Verlauf mit Breitenwunsch 640 Innenbreite prüfen. Listen-Scroll im Verlauf schützt nicht die Bestätigung. 009, 015 |
| Textansicht | W text_view_ui.rs:40,105,183,228,330 | Inhalt begrenzt, Kopf umbrochen, Text-/Markdown-Scroll getrennt vom Fenster. Resthöhe nach Suche und Werkzeugen neu bestimmen. |
| Projekte, Speicheranalyse, Freigabe von Speicher | D projects_ui.rs:52,113–135,217; analytics_ui.rs:111,314–344; reclaim_ui.rs:68 | Wünsche 720×560, 880×600, 920×640 übersteigen Teilflächen. Projektreihen umbrechen, Liste begrenzt; Diagramm mit zugänglicher Liste erhalten. |
| Sync-Setups, Protokolle, Stopp, Versionen | D menus_sync_jobs.rs:12,64; sync_job_log_ui.rs:102; sync_job_state_ui.rs:276; sync_versions_ui.rs:129 | Breite Tabellen und Logtext im Körper scrollen; Stoppentscheidung nicht an Listenende binden. |
| Job, Gegenstück, Prüfung, Beenden | D job_editor_ui.rs:39; sync_partner_editor.rs:155; sync_partners_ui.rs:248; A/sync_exit_gate.rs:126,168 | Innenhöhe vom Dialog ableiten, Status und Seitenwechsel erhalten. 015–016 |
| Vergleich, Konflikte, Zeilenvergleich | D bisync_ui.rs:11; bisync_conflict_ui.rs:31; merge_ui.rs:14,43–68 | 680×460, 700×460, 900×600; vorhandene Resthöhenlogik und virtualisierte Diff-Zeilen behalten. Seitenauswahl und Abschluss trennen. |
| Laufwerke | D mount_ui.rs:258; mount_ui_draft.rs:139; mount_recovery_ui.rs:30,130 | Recovery und Verwerfen getrennt halten; Ziel und Auswirkungen lesbar, keine geänderte Auswahl beim Reflow. 015 |
| Tresore | D vault_actions_ui.rs:156; vault_add_ui.rs:102; vault_check_ui.rs:183; vault_compare_ui.rs:337,369; vault_create_ui.rs:231; vault_settings_ui.rs:145; vault_sync_editor_ui.rs:127; vault_unlock_ui.rs:163,261 | Lange Vergleichs-, Prüf- und Einstellungsinhalte separat scrollen. Passworteingabe, Sperren, Entsperren, Austragen und Sync nie aus der Geometrie rekonstruieren. |
| Fernprogramm-Menü, Diagnose und Auswahlfehler | W family_viewer_ui.rs:90; family_viewer.rs:315; family_picker.rs:202 | Nutzbarer Bereich des eigenen Viewports zählt, nicht die Größe des Explorers. 011 |

## 3. Überarbeitungskonzept für die gemeinsame Desktop-Synthese

**Planstufe 1:** Vom tatsächlichen Viewport aus planen, nicht von der Monitorauflösung. Drei Zustände getrennt führen: gewünschte Anordnung, momentan verfügbare Fläche, Fokusziel. Erst Ort und Eingabe eindeutig zuordnen, dann die Flächenaufteilung ändern. Als Leitlinien dienen [GNOME: adaptive Layouts](https://developer.gnome.org/hig/guidelines/adaptive.html), [GNOME: Tastatur](https://developer.gnome.org/hig/guidelines/keyboard.html) und [KDE: Layout und Navigation](https://develop.kde.org/hig/layout_and_nav/). Die kompakten Projektziele sind keine pauschalen GNOME- oder KDE-Mindestmaße. Kein Wechsel auf GTK, Qt oder eine neue Titelleiste.

**Planstufe 2 – konkrete Entwurfswerte und Abnahmesignale, nicht ausgeführt:**

| Schritt, Abhängigkeit | Änderung | Erwartetes Ergebnis |
|---|---|---|
| M1 · Fokus und Orte, unabhängig | C/frame_keyboard, desktop_surface_input_ui, view_selection; G/app/os/linux_os. Fokusbesitzer vor Tastenkürzeln bestimmen: Sicherheitsdialog → oberstes Popup → Eingabefeld → aktives Werkzeug → Dateibereich. Ortsaktion aus typisiertem Ziel, nicht aus Text. | Entf, Einfügen, Esc und Eingabe erreichen jeweils genau ein Ziel. Lokales und entferntes `/tmp` bleiben unterscheidbar. |
| M2 · Einheiten, unabhängig | G/app/os und L liefern physische X11-Rechtecke oder logische Wayland-Rechtecke typisiert an C/desktop_surface_host. Umrechnung vor Raster und Wallpaper zentralisieren; bei Output-, Arbeitsbereichs- und Skalenwechsel gemeinsam neu bestimmen. | X11 mit effektiven Faktoren 1 und 1,5, GNOME mit 2, Layer mit 150/120 und 210/120: Kacheln und Eingabe deckungsgleich, Monitorabzug erzeugt keine verlorenen Objekte. |
| M3 · Flächenbudget, nach M1 | C/frame_layout, shell_toolbar, central_tabs, content_search_results_ui; G/lib.rs. Pro Pass erst erforderliche Zeilen messen, dann feste Regionen reservieren. Vorgeschlagener Mindesthinweis höchstens 480×320; im Betrieb auch kleinere Zuweisungen akzeptieren. | 640×700, 800×550, 900×600: Scanabbruch, Dateizeilen, Suche, Split und Zielwechsel per Maus und Tastatur erreichbar. 1400×900, 3840×2160 und 5120×1440 behalten die dichte Breitansicht. |
| M4 · Dialograhmen, nach M1 und M3 | C/dialog_geometry, A/dialog_geometry_store und die in 2.3 genannten Aufrufer. Kopf, Aktion und Meldungszeile messen, dazwischen ein primärer Scrollbereich. Individuelle Tabellen behalten horizontalen Scroll. | Beim Verkleinern, Wechsel 200→125 % und erneutem Öffnen bleiben Abbrechen sowie primäre Entscheidung im Sichtbereich. Alle sieben fehlenden Größenarten laden gespeicherte Maße ohne neue Datenfelder. |
| M5 · Informationsarchitektur, nach M1 und M3 | C/shell_commands, settings_navigation, share_window_ui, job_editor_pages, screen_tile_face. Ein Befehlsmodell für Menü, Überlauf, Alt-Hinweis und Tastaturhilfe. | Bestehende Seiten-IDs, externe Sprungziele, Tabchords und Auswahl stimmen; Name, Rolle, Fokus, Zustand und Fehler bleiben ohne Farberkennung verständlich. |
| M6 · Linux-Integration und Sichtprüfung, nach M2–M5 | Desktop-Entry und Hauptfensterkennung, Layer-/X11-Adapter. Spätere gemeinsame Abnahme: GNOME/Mutter, Plasma/KWin, Sway, Hyprland, i3; bei letzterem die App unabhängig von der Desktop-Fläche. | Start aus Pfad mit Leerzeichen, richtiges Programm-Icon, keine Änderung der Spezialflächen-ID; Wechsel 125→150→175→200→100 %, unterschiedlich skalierte Nachbarausgaben links/rechts, Rotation, Abziehen und Wiederanschließen ohne Geometrie- oder Eingabeversatz. |

**Aufteilungsvorschlag, keine gemessenen Ist-Schwellen:** Verfügbare Breite minus 2× Innenrand; einzelne Liste mindestens 320 Punkte als Ziel, zwei Suchköpfe je 280 plus 9 Trennfuge. Seitenflächen nur dauerhaft einplanen, wenn ihre tatsächliche Breite zusätzlich passt. Zuerst Zusammenfassung, dann Navigation in direkt schaltbare Einblendungen verschieben. Bei 640 Breite bleiben ohne angedockte Seiten und mit 16 Punkten Innenrand 615 Punkte für zwei Spalten nach Abzug der Fuge. Reicht das nicht, beide Dateibereiche übereinander mit eigener Kopfzeile; bei extremer Höhe aktiven Bereich groß, zweiten als sofort umschaltbares Ziel mit Drag-Hover. Kein Schreiben an `show_summary`, Split, gespeicherte Breiten oder Filterzustand durch diesen Wechsel. F6, Kopfmenüs, Tab-Reihenfolge, Drag-Hitboxen und Sync-Paar beibehalten.

**Höhenregel:** Erst flexible Filterdetails und Statusdetails in eigene aufklappbare Bereiche legen; aktive Filter, Fortschritt, Fehler und Abbruch sichtbar markieren. Für das Dock `max(0, verbleibende Höhe − Listenheader − 3 × Zeilenhöhe − Eingabezeile)` veranschlagen. Passt der minimale Dockkopf nicht, eine direkt umschaltbare Vollflächenansicht des Docks anbieten; keine versteckte laufende Suche. Footer mit Zeilenumbruch **vor** der Körperhöhe messen. Bei physisch unmöglicher Gesamthöhe muss wenigstens eine letzte Gesamtscrollmöglichkeit bleiben. Tastaturfokus stets ins Sichtfeld scrollen.

**Linux-Desktop und Starter:** C/desktop_settings_ui.rs:99–128,184–255 und C/desktop_settings_gnome_ui.rs:23–77 führen unter Einstellungen → Integration → se Desktop zu Zustand, Komponenten, Darstellung, Hintergrunddienst-Hinweis und expliziter DING-Übernahme. Reihenfolge erhalten, Statusfehler direkt bei der Komponente darstellen. Keine automatische Übernahme von GNOME-Symbolen. Der Hinweis auf erneute Anmeldung bleibt vom laufenden Aktivitätsstatus getrennt. „se Launcher“ bezeichnet die Android-Oberfläche, keine zusätzliche Linux-App (`docs/oberflaechen/desktop-launcher.md:14–16,55–58`). Unter Linux startet die Desktop-Datei den Explorer. `install-linux.sh:99–102,487–516` nennt hicolor/256x256/apps, optionalen Icon-Abruf, StartupNotify und die KDE-Wayland-Schnittstelle, keine erzwungene Skalierungsvariable. Die tatsächliche WM_CLASS und das bei fehlgeschlagenem Icon-Abruf angezeigte Ersatzsymbol sind nicht gemessen. Viewer-ID `app.smartexplorer.screen` (C/screen_launch.rs:17,32), Fernprogramm-ID `app.smartexplorer.family` (C/family_viewer.rs:22) und Flächen-ID `app.smartexplorer.desktop` (C/desktop_surface_app.rs:52–54) getrennt lassen.

**Monitorwechsel:** C/desktop_surface_host.rs:268–285,319–324,358–363 hält pro Eframe-Fläche eine Monitorliste, liest den Arbeitsbereich nach Display-Signal neu und beschreibt den Neustart der Flächen bei geänderter Liste. D/layout.rs:303–329 übernimmt die Elemente entfallener Ausgaben absichtlich dauerhaft am Primärmonitor. Diese Übernahme bleibt bestehen; nur vorübergehende Engstellen durch Skalierung oder Seitenwechsel dürfen keine zusätzliche dauerhafte Umsortierung auslösen. L/layer_shell/registry.rs:73–93 liefert dagegen logische Ursprünge und Größen je Output. Ein fehlender automatischer Rücksprung zum abgezogenen Ausgang ist kein eigener Fehler.

**Menü- und Seitenschema:** Navigation und Ordnerwahl links, Breadcrumb/Pfadeingabe flexibel in der Mitte, Aktualisieren/Abbrechen und Favorit daneben. Gruppen Neu, Verbindung, Sync, Einstellungen, Share, Ansicht und » nach gemessener Breite. Im Überlauf gleiche Reihenfolge und derselbe Handler; Dateibefehle nach „Öffnen und anzeigen“, „Kopieren und verschieben“, „Freigeben“ und „Verwalten“ ordnen. Risikoaktionen mit Abstand, nicht mit neuen Rückfragen. Remote-Kontext weiter auf gültige Verbindungsidentität und vorhandene Rechte begrenzen. Keine dauerhafte zweite Menüleiste.

- **Einstellungen** (C/settings_navigation.rs:5–46, settings_ui.rs:50–89): Reihenfolge erhalten. Vier optische Gruppen: „Geräte und Netz“ = Dieses Gerät, Geräte, Räume, Verbindungen; „Daten“ = Sync, Tresore, Laufwerke; „Arbeitsumgebung“ = Integration, Maskenlisten, Darstellung, Sprachpakete; „Betrieb“ = Updates, Hintergrund, Diagnose und Protokolle. Breit bei ausreichender Restbreite einspaltige Kategorien links, kompakt bestehende Auswahl mit aktiver Kategorie. Anfragenzähler und Direktsprung sichtbar lassen. Storage-Alias weiterhin Diagnose.
- **Share** ist in diesen Einstellungen eingebettet, kein separates dauerhaftes Fenster (C/share_window_ui.rs:4–90, share_pages_ui.rs:13–51,80–99). Reihenfolge und IDs erhalten: Dieses Gerät [8,2], Geräte [0,6,7,9], Räume [1], Verbindungen [4], Diagnose [3,5]; 5 nur bei verfügbarem Hostpapierkorb. Quick Share bleibt unter Netzwerk. Externe Sprünge, Zurück und offene Anfragen dürfen die Auswahl gezielt setzen.
- **Sync** (C/job_editor_pages.rs:18–36,68–110,150–158): Allgemein → Zeitplan → Vergleich & Versionen → Filter → Übertragung & Befehle. Kompakt Seitenauswahl plus Fehlerziel, Quelle/Ziel jeweils über dem zugehörigen Feld und der Durchsuchen-Aktion. Kein Assistent mit Pflichtfolge. Gegenstück-Regeln, Validierung aller Seiten und Auftragsstatus unverändert.
- **Barrierefreiheit und Schärfe:** Für gezeichnete Elemente den zugänglichen Namen und die Rolle am interaktiven Element anmelden, nicht nur beim Hover. Fokusrahmen aus den vorhandenen Akzentfarben, Status zusätzlich in Text. Zoom nicht durch kleinere Schriften kompensieren. Rasterlinien am finalen Gerätepixel ausrichten; für das 10-Punkte-Scrollfeld Hitbox nicht auf den gerundeten Strich reduzieren. Für 1,25/1,5/1,75/2 die Zeichen ◀ ▶ ↑ ✎ ⟳ ☆ ★ ×, Umlaute und Mono-Pfade mit beiden Paletten beurteilen. Keine Zusage zu LCD-Subpixel-Antialiasing oder zum aktiven AT-SPI-Dienst aus dem Quelltext. `native/Cargo.toml:437,470–476` belegt die vorgesehenen egui-/eframe-Features, keine Laufzeitmessung. Rendererwahl und bestehende Fallbacks erhalten.

## 4. Einzelbefunde nach P8

Alle Auslösepfade sind aus dem Quelltext abgeleitet. D0 und N0 aus Abschnitt 1 gelten jeweils zusätzlich zur konkreten Prüfung und Lösung. Die angegebenen Beispielzustände sind Bedingungen des jeweiligen Szenarios, keine Behauptungen über die lokale Sitzung.

### R1-5-001 · Entf im Programmsuchfeld erreicht die Desktop-Dateien

1. **ID:** R1-5-001
2. **Parameter:** P7.3, P1.1
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/desktop_surface_menu_ui.rs:125–149` device_menu → `native/crates/gui/src/app/core/desktop_surface_grid_ui.rs:76–109,188–211` show_surface/grid → `native/crates/gui/src/app/core/desktop_surface_input_ui.rs:56–97` keyboard → `native/crates/gui/src/app/core/desktop_surface_menu_ui.rs:415–448` recycle_selected → `native/crates/gui/src/app/core/desktop_surface_actions.rs:162–180,212–242` perform. Erst danach `native/crates/gui/src/app/core/desktop_surface_windows.rs:4–8` → `native/crates/gui/src/app/core/share_apps_ui.rs:108–123,300–301` → `native/crates/gui/src/app/core/share_apps_catalog.rs:17–31` Suchfeld.
5. **Realer Auslösepfad & Auswirkung:** „Programme auf diesem Gerät …“ öffnen, das Suchfeld fokussieren, Strg+A und anschließend Entf zum Leeren drücken. Das Raster wählt ebenfalls die Einträge aus und sendet DesktopOp::Recycle für ausgewählte Dateien. Der Papierkorbpfad ist belegt, endgültige Löschung nicht.
6. **Prüfung auf bestehende Absicherung:** keyboard prüft die Umbenennung, nicht Textfokus oder das darüberliegende Werkzeug. Es liest das Ereignis vor dem Katalog. Die Filterung auf Dateien verhindert die falsche Adressierung nicht. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Tastatur nur beim aktiven Raster auswerten, Fokuswechsel und semantische Clipboard-Ereignisse einbeziehen. Nach Rückkehr bleiben Auswahl, Dateioperation und Papierkorbverhalten erhalten. N0.

### R1-5-002 · Quick-Share-Sender lässt Dateikürzel im Explorer durch

1. **ID:** R1-5-002
2. **Parameter:** P7.3, P1.1
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/shell_commands.rs:170–180` → `native/crates/gui/src/app/core/quickshare_send_dialog.rs:12–59` → `native/crates/gui/src/app/core/frame_update.rs:25–27` update_keyboard vor update_layout → `native/crates/gui/src/app/core/frame_keyboard.rs:31–55,89,184–224,323,458–479` blocks_explorer_shortcuts/TrashSel → `native/crates/gui/src/app/core/delete_actions.rs:24–42` trash_selected/start_local_recycle. Darstellung erst in `native/crates/gui/src/app/core/frame_layout.rs:122–123`.
5. **Realer Auslösepfad & Auswirkung:** Lokale Datei bei freiem Löschslot auswählen, per » den Sender öffnen, Menü schließen lassen, im Dateimodus ohne Textfokus Entf drücken. Statt ein Element im Versandkontext zu bearbeiten, wird der Papierkorbbefehl für die ursprüngliche Explorer-Auswahl ausgelöst.
6. **Prüfung auf bestehende Absicherung:** Der Sender ist ein normales Fenster, kein Foreground-Menü. Die Ausnahmeliste kennt den Sender nicht; der Schutz für Texteingabe greift ohne Textfokus nicht. Das Öffnen kopiert die Pfade, es räumt die Explorer-Auswahl nicht aus. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den aktiven Sender als Eigentümer der Eingabe registrieren. Die Liste im Hintergrund erst nach explizitem Fokuswechsel wieder adressieren. Originalauswahl, Palettenbefehle, Versand und bisherige Löschregeln bleiben bestehen. N0.

### R1-5-003 · X11-Desktop fordert bereits skalierte RandR-Pixel als Punkte an

1. **ID:** R1-5-003
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/desktop/os/linux_os/x11_monitors.rs:47–51,89–125` list_monitors → `native/crates/gui/src/app/core/desktop_surface_app.rs:232–247,320–355` viewport_for → [egui-winit 0.29.1, Fensterattribute](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1539-L1585) und [Anwendung am Fenster](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1645-L1689).
5. **Realer Auslösepfad & Auswirkung:** X11-Desktop auf zweitem Output, linke Kante 1920 px, Breite 1920 px, effektiver Faktor 1,5. Als Punkte übergeben ergibt das eine Anforderung für x=2880 px und 2880 px Breite. Übernimmt der WM diese Anforderung, liegt ein Teil der Fläche außerhalb des Outputs.
6. **Prüfung auf bestehende Absicherung:** C/desktop_surface_host.rs:297–325 EframeHost::new → L/mod.rs:210–218 → L/x11_surface.rs:129–149,184–287: EWMH-Attribute und Änderungsbeobachtung, keine garantierte nachträgliche Korrektur des physischen Rechtecks. Der Kommentar zur exakten Platzierung allein reicht nicht. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** X11-Rechteck physisch typisieren, im X11-Adapter beim Anlegen und beim Wechsel des Outputs exakt einmal setzen beziehungsweise in den richtigen Fensterfaktor übersetzen. Ursprünge mit Vorzeichen, DESKTOP-Typ, Ausgabeschlüssel, GNOME-Platzierung und Layer-Rolle behalten. N0.

### R1-5-004 · GNOME-Raster verkleinert die logische Arbeitsfläche ein zweites Mal

1. **ID:** R1-5-004
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/desktop/os/linux_os/gnome_dbus.rs:223–260` logical_monitors → `native/crates/gui/src/desktop/os/linux_os/mod.rs:140–145,164–201,221–224` → `native/crates/gui/src/app/core/desktop_surface_host.rs:205–211,319–324,358–363` work_area → `native/crates/gui/src/app/core/desktop_surface_grid_ui.rs:147–165,181–196` work_area/rows_for.
5. **Realer Auslösepfad & Auswirkung:** GNOME-Fläche mit 2560×1440 physisch, Skalierung 2, 1280×720 logische Innenfläche. Der DBus-Adapter meldet 1280×720. Der Vergleich mit 2560×1440 misslingt, erneute Division ergibt 640×360. Daraus folgen drei statt sechs Rasterzeilen und eine verkleinerte Hintergrund-Trefferfläche.
6. **Prüfung auf bestehende Absicherung:** Nur X11 liefert hier eine separate Work-Area. EframeHost fällt auf das bereits logische Monitorrechteck zurück. Der Zwei-Pixel-Vergleich erkennt diesen Fall nicht. L/layer_shell/host.rs:53–84 hat diesen spezifischen Fallback nicht. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bei logischem Vollmonitor ohne separate Insets das lokale Bildschirmrechteck nehmen; logische Teilbereiche nur um den Nutzerzoom korrigieren. X11 bleibt physisch. LayoutOp::Grid erst aus der gültigen Innenfläche ableiten, Format und manuelle Positionen behalten. N0.

### R1-5-005 · Desktop-Raster und Raumliste besitzen keinen erreichbaren Überlauf

1. **ID:** R1-5-005
2. **Parameter:** P7.1, P7.2, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/desktop_surface_tile_ui.rs:14` CELL → `native/crates/gui/src/app/core/desktop_surface_grid_ui.rs:30–36,90–108,167–211,344–396` cell_rect/grid/room_flyout; `native/crates/gui/src/desktop/core/layout.rs:98–111,207–225,241–259,303–329,388–406`; `native/crates/gui/src/app/core/desktop_surface_view_model.rs:158–172` visible → `native/crates/gui/src/app/core/desktop_surface_input_ui.rs:70–81,98–119`.
5. **Realer Auslösepfad & Auswirkung:** Bei 1280×720, 12 Rand und 104×108 pro Kachel passen sechs Reihen und zwölf volle Spalten. Eine gespeicherte Zelle in Spalte 13 beginnt bei x=1364. Sie ist nach Breitenverlust vollständig unsichtbar. Ein geöffneter Raum mit 29 Mitgliedern braucht bei höchstens vier Spalten mindestens 864 Punkte Höhe vor Kopf und Abstand.
6. **Prüfung auf bestehende Absicherung:** Grid erhält eine Zeilenzahl, keine sichtbare Spaltenzahl. visible filtert Gruppen, nicht die Bildschirmkante. Pfeilnavigation verschiebt keinen Ausschnitt. Umbruch im Raum erzeugt keinen vertikalen Scrollbereich. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Überbreite Zellen auf erreichbare Seiten projizieren, zur fokussierten Seite wechseln und Drag-Kanten zum Blättern nutzen. Raumliste am verfügbaren Rand spiegeln und scrollen. Projektion nicht in gespeicherte Zellpositionen zurückschreiben. N0.

### R1-5-006 · Das Hauptfenster verlangt mehr Platz als die zugewiesene Kachel

1. **ID:** R1-5-006
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/lib.rs:148–165` NativeOptions/ViewportBuilder → `native/crates/gui/src/app/core/screen_render_app.rs:39–61` run_native → `native/crates/gui/src/app/core/frame_update.rs:66–79` update_background.
5. **Realer Auslösepfad & Auswirkung:** 640×700 unterschreitet das Minimum um 260 Punkte Breite, 800×550 um 100 Breite und 50 Höhe. Selbst 1366×768 bei 150 % bietet vor Panels nur rund 512 Punkte Höhe. Ein WM, der das Minimum durchsetzt, kann diese Größen nicht regulär zuteilen.
6. **Prüfung auf bestehende Absicherung:** Der initiale Maximierungswunsch schafft keine zusätzliche Höhe und kann eine kleinere Zuweisung nicht absichern. Ein WM darf das Minimum ignorieren; dann bleiben 007–008 unabhängig bestehen. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Mit M3 den Mindesthinweis verkleinern, die normale Maximierungspräferenz auf freier Fläche erhalten und eine erkennbare Tiling-Zuweisung nicht überschreiben. Keine absolute Wayland-Position erzwingen, keine zusätzliche Startoption verlangen. N0.

### R1-5-007 · Split-Suchköpfe geraten aus dem Clip; Drop-Rechtecke überschreiten die Mitte

1. **ID:** R1-5-007
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/frame_layout.rs:45–67` update_layout → `native/crates/gui/src/app/core/central_tabs.rs:9–18,46–76,100–115,197–238` ui_central/ui_pane_search. [egui Ui::set_clip_rect](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/ui.rs#L671-L686).
5. **Realer Auslösepfad & Auswirkung:** 640 breit mit 190 links und 280 rechts lässt vor Rändern 170 und nach der Fuge höchstens 80,5 je Seite für „Suche“, Feld, Modus und Löschen. Bei 800 und 300+360 bleiben 140, die zwei erzwungenen 80 plus 9 benötigen 169. Bereits 900 mit maximalen Seiten lässt nur 115,5 je Seite vor Rändern.
6. **Prüfung auf bestehende Absicherung:** Die harte Clip-Grenze löst das ursprüngliche Übermalen durch breite Tabellen, nicht die zu kleine Kopfzeile. set_clip_rect ersetzt den Clip. Die gespeicherten pane_rects verwenden ebenfalls die erzwungene Breite. C/table_scroll.rs:1–14 schützt nur die Tabelle. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Die in M3 beschriebene Projektion vor dem Erzeugen der Pane-Rechtecke wählen. Clip mit Elternrechteck schneiden, identisches Rechteck für Treffer und Drop. Tabzustand, Filter je Pane, F6, Kontext-Sync und Drag zwischen Zielen unverändert. N0.

### R1-5-008 · Suchdock kann die Dateiliste verdrängen und eigene Aktionen abschneiden

1. **ID:** R1-5-008
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/frame_layout.rs:18–67` → `native/crates/gui/src/app/core/filterbar.rs:10,165,229` und `native/crates/gui/src/app/core/status_errors.rs:85–148` → `native/crates/gui/src/app/core/text_tools.rs:440–442` → `native/crates/gui/src/app/core/content_search_results_ui.rs:252–290,303–344` show/body.
5. **Realer Auslösepfad & Auswirkung:** Bei 800×550 Filter aufklappen, Statusdetails und laufende Dateisuche anzeigen, Dock nach oben ziehen. Das Limit von 440 lässt rechnerisch 110 für Tabbar, Toolbar, Filter, Status und Liste. Schon 26+28+22 und drei Bedienzeilen à 22 überschreiten 110. Bei 640 und zwei Seitenflächen reicht auch der Dockkopf nicht für Titel, Abbrechen, Leeren, Rückgängig und Schließen.
6. **Prüfung auf bestehende Absicherung:** Das [Panel-Limit in egui](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/containers/panel.rs#L670-L716) begrenzt auf verbleibende Fläche, reserviert aber keine Liste für das folgende CentralPanel. Nur body scrollt; der Kopf bleibt horizontal. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Resthöhe nach M3 budgetieren. Abbrechen und Schließen vor den Detailaktionen reservieren, Meldung umbrechen. Nutzerhöhe bei Rückkehr wieder nutzen. Ausblenden beendet keinen Lauf; Treffer, Rückgängig und Binnenabfrage bleiben erhalten. N0.

### R1-5-009 · Ordnerkonflikt und Ersetzvorschau drängen die Entscheidung aus dem Fenster

1. **ID:** R1-5-009
2. **Parameter:** P7.1, P1.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/transfer_jobs.rs:71–72` → `native/crates/gui/src/app/core/folder_conflict_ui.rs:44–119,205–236` Admission::show; `native/crates/gui/src/app/core/text_tools.rs:444–480` → `native/crates/gui/src/app/core/content_replace_confirm.rs:86–155,189–198,281–369` confirm_lines/show/ui_ready.
5. **Realer Auslösepfad & Auswirkung:** Bei 800×550 einen tief verschachtelten Zielordner mit langen Quell-/Zielnamen, Beispielen und ausgelassenen Pfaden prüfen. Übernehmen/Abbrechen stehen nach sämtlichen Zeilen. Beim Ersetzen beide gefüllten Abschnitte für Umbenennungen und Auslassungen ausklappen: bis zu 320 Höhe nur für Listen, zusätzlich mehrere umgebrochene Hinweiszeilen, Titel und Abschluss.
6. **Prüfung auf bestehende Absicherung:** Beide Fenster sind zentriert, ohne Scroll für den gesamten variablen Teil. Größenänderung beim Ordner erzeugt keinen Scroll. Das Ersetzen-Fenster ist nicht resizierbar; die 160er-Grenzen gelten je Liste, nicht für die Gesamthöhe. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Variablen Inhalt einschließlich langer Erläuterungen oberhalb einer festen Entscheidungszeile scrollen. Abbrechen als Fokus, „Beide behalten“-Verfügbarkeit, Auswahl für verbleibende Ordner, Auslassungen, Vorschau, Sicherung und Journal unverändert. Keine zusätzliche Nachfrage. N0.

### R1-5-010 · Abgesetzter Programmkatalog verliert die unteren Startaktionen

1. **ID:** R1-5-010
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/desktop_surface_menu_ui.rs:146–148` open_surface → `native/crates/gui/src/app/core/desktop_surface_windows.rs:4–7` → `native/crates/gui/src/app/core/share_apps_ui.rs:108–124,192–200,234–238,300–301` surface_windows/panel → `native/crates/gui/src/app/core/share_apps_catalog.rs:17–31,41–68,78–115` show.
5. **Realer Auslösepfad & Auswirkung:** Desktop-Gerät → Programme; Seite mit zwölf Einträgen und geladenen 32er-Icons öffnen. Pro Eintrag folgen App-ID-Kopf und Gruppenränder; aufgeklappte IDs und Gründe erhöhen den Bedarf weiter. Schon zwölf Zeilen aus 32er-Icon und 22er-Kopf benötigen 648 Punkte, ohne Suche, Seitennavigation oder Rand.
6. **Prüfung auf bestehende Absicherung:** Die Seitengröße schützt Speicher und Abrufe. Das separate 520 Punkte breite Fenster hat weder den Scrollbereich der Einstellungen noch einen eigenen Listenscroll. Seitenwechsel erreicht keinen abgeschnittenen Eintrag derselben Seite. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Suche und Seitenwechsel stehen lassen, nur die aktuelle Seite scrollen, Titel umbrechen und Starten für jede Zeile reservieren. Zwölfereinheit, Icon-Limit, Berechtigungen und Schutz vor Doppelstart beibehalten. N0.

### R1-5-011 · „Verbindung trennen“ liegt im Fernprogramm-Menü unterhalb der Mindesthöhe

1. **ID:** R1-5-011
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/family_viewer.rs:20–24` ViewportBuilder → `native/crates/gui/src/app/core/family_viewer_ui.rs:67–95,96–188` FamilyViewerApp::menu.
5. **Realer Auslösepfad & Auswirkung:** Fernprogramm auf 320×200 verkleinern, Nur-Ansehen-Sitzung, Strg+Alt+M. Titel, Verbindung, Steuern, Erklärung, Fokus, Größenübertragung, Programm schließen, fehlendes Schließrecht, Aktualisieren und Diagnose stehen vor Trennen. Das übersteigt 200 Punkte.
6. **Prüfung auf bestehende Absicherung:** Das Menü ist nicht resizierbar und scrollt nicht. local_block, release_input und disarm schützen den Fernrechner, nicht die Erreichbarkeit lokaler Aktionen. Das native Schließen ersetzt nicht die Bedienbarkeit der Menüeinträge. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Lokale Menüfläche auf ihren Viewport begrenzen, Trennen fest unten, Status und Operationen darüber scrollbar. Eingabefreigabe, Berechtigungsprüfung und die Trennung zwischen Programm schließen und Sitzung beenden beibehalten. N0.

### R1-5-012 · Quick-Share-Geräte und Angebote verdrängen PIN und Entscheidungen

1. **ID:** R1-5-012
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/frame_layout.rs:122–123` → `native/crates/gui/src/app/core/quickshare_send_dialog.rs:43–59,90–135,168–259` render_send_dialog_body; `native/crates/gui/src/app/core/quickshare_ui.rs:24–42,241–293` ui_quickshare_banner.
5. **Realer Auslösepfad & Auswirkung:** Im Dateimodus mit gefüllter Dateiliste und vielen sichtbaren Zielen wächst der Sender über 550 Höhe. Beispielzustand: 20 Gerätezeilen à 22 plus 19 Abstände à 3 benötigen 497 vor Payload, PIN, Status und Fuß. Bei mehreren Eingängen wachsen die Angebotsblöcke ebenfalls nacheinander.
6. **Prüfung auf bestehende Absicherung:** constrain_to begrenzt die Lage, nicht den Listeninhalt. Der Dateiscroller umfasst keine Peers. Der Empfänger verwendet einen eigenen ungescrollten Fensterpfad. Die maximal erreichbare Peerzahl im Betrieb ist nicht gemessen; die GUI iteriert den gesamten Snapshot. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Peer- und Angebotslisten im Restplatz scrollen; selektiertes Ziel, zugehörige PIN, aktueller Fortschritt und Abbruch sichtbar halten. Annahme und Ablehnung exakt der jeweiligen Anfrage zuordnen. Keine automatische Annahme, kein Wechsel der Sichtbarkeit. N0.

### R1-5-013 · „Im Explorer anzeigen“ behandelt eine entfernte Auswahl als lokalen Pfad

1. **ID:** R1-5-013
2. **Parameter:** P7.3, P1.1
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `native/crates/gui/src/app/core/table.rs:339–341,390–395` → `native/crates/gui/src/app/os/shared/file_actions.rs:7–14` focus_path → `native/crates/gui/src/app/core/frame_keyboard.rs:231–233,378–382` RevealInExplorer bzw. `native/crates/gui/src/app/core/omni_accel.rs:167–170,276–281` → `native/crates/gui/src/app/core/view_selection.rs:106–108` open_in_explorer → `native/crates/gui/src/app/os/linux_os.rs:36–42,51–63` reveal_path_in_file_manager.
5. **Realer Auslösepfad & Auswirkung:** In einem entfernten Verzeichnis eine Datei mit backendrelativem Pfad /tmp/x fokussieren, Strg+Umschalt+E auslösen. Der Prozess bekommt den lokalen Elternpfad /tmp, nicht den Ordner der Gegenstelle. Ohne lokalen Treffer scheitert die Aktion statt zum Ziel zu navigieren.
6. **Prüfung auf bestehende Absicherung:** focus_path liefert nur Text. Die getrennte Behandlung im Rechtsklickpfad C/table.rs:402–425 schützt den Tastaturpfad nicht. Path::parent und xdg-open erhalten keine Verbindungs-ID. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Vor dem lokalen Adapter nach tatsächlicher Location verzweigen. Lokal weiterhin Dateimanager öffnen, entfernt den Elternort derselben Verbindung in Smart Explorer zeigen und das Objekt markieren. Keine temporäre Kopie, keine neue Verbindung, gespeicherte Locator nicht verändern. N0.

### R1-5-014 · Die Werkzeugleiste besitzt nur einen Überlaufschritt

1. **ID:** R1-5-014
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/shell_toolbar.rs:32–88` ui_toolbar → `native/crates/gui/src/app/core/shell_commands.rs:5–86` toolbar_commands_width/ui_commandbar; [egui menu::bar](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/menu.rs#L71-L90).
5. **Realer Auslösepfad & Auswirkung:** Bei einer 480 Punkte breiten 1080p-Hälfte mit 200 % reserviert die Rechnung allein für sieben Symbolplätze à 22+6 und den Pfad 256 Punkte. In den verbleibenden höchstens 224 müssen Rekursiv, Neu, Verbindung, Sync, Einstellungen, Ansicht und » mit Abständen stehen. Die rechte Befehlsgruppe passt nicht vollständig in diese Zeile.
6. **Prüfung auf bestehende Absicherung:** Die Breitenmessung verkleinert nur die Adresse bis 60. Nur Share wechselt unter 1150 in ». Der Breadcrumb-Scroll liegt im Pfad, nicht um die Befehle; die Menüleiste läuft horizontal ohne Umbruch. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Überlauf zuerst vermessen, Gruppen vom Ende her anhand ihrer tatsächlichen Breiten verschieben. Bei ausgeklapptem Menü Befehls-ID und Fokus halten. Bisherige Direktaktionen auf breiten Fenstern, Abbruch, Alt-Ziele und Favoriten erhalten. N0.

### R1-5-015 · Sieben Dialogschlüssel werden beim Speichern oder Laden verworfen

1. **ID:** R1-5-015
2. **Parameter:** P7.1, P1.1
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/dialog_geometry.rs:17–28,38–45,98–109` DialogWindow::show → `native/crates/gui/src/app/os/shared/dialog_geometry_store.rs:44–45,55–67,113–174` load/save/KEYS. Erzeuger: `native/crates/gui/src/app/core/content_search_dialog.rs:221,312`; `native/crates/gui/src/app/core/picker_types.rs:51–62` → `native/crates/gui/src/app/core/picker_impl.rs:30,48`; `native/crates/gui/src/app/core/sync_partner_editor.rs:155`; `native/crates/gui/src/app/core/sync_partners_ui.rs:248`; `native/crates/gui/src/app/os/shared/sync_exit_gate.rs:168`; `native/crates/gui/src/app/core/mount_recovery_ui.rs:30,130`.
5. **Realer Auslösepfad & Auswirkung:** Größe von „In Dateien suchen“ mit der Maus ändern, loslassen, neu starten. content_search.dialog fehlt in KEYS. Ebenso fehlen picker.mask_scope, sync_partner_editor, sync_partner_review, sync_exit_gate.rdp, mount_recovery und mount_discard. Die gewünschte Größe wird nicht dauerhaft übernommen.
6. **Prüfung auf bestehende Absicherung:** Beim Laden filtert retain; beim Speichern kehrt save vor dem Schreibversuch zurück. Weder die Warnung für Schreibfehler noch die egui-Sitzung ersetzt die Persistenz. Der Alt-Schlüssel share_window_ui.0 ist kein Ersatz. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Gemeinsame typisierte Schlüsselquelle samt sieben Einträgen. Bestehende Namen und v1-Zahlenpaare lesen, Schreibsperre, privates Zusammenführen und Schutz unbekannter Dateiversionen erhalten. Keine Titel oder Pfade speichern; temporäres Clamping nicht als Benutzer-Resize werten. N0.

### R1-5-016 · Sync-Editoren reservieren den Abschluss relativ zum Bildschirm statt zum Dialog

1. **ID:** R1-5-016
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/job_editor_ui.rs:39–90` ui_job_editor → `native/crates/gui/src/app/core/job_editor_pages.rs:26–36,95–110,150–158`; `native/crates/gui/src/app/core/sync_partner_editor.rs:155–185` show; `native/crates/gui/src/app/core/dialog_geometry.rs:17–28,185–190`.
5. **Realer Auslösepfad & Auswirkung:** Bei 900 Höhe einen Editor auf rund 300 Höhe ziehen, eine lange Seite mit Validierungsfehler anzeigen. Der innere Bereich darf bis 700 beziehungsweise 670 hoch werden; darunter folgen Fehlermeldung, ggf. Laufstatus und Speichern/Abbrechen. Die Entscheidung scrollt aus dem sichtbaren Bereich.
6. **Prüfung auf bestehende Absicherung:** Die Grenzen Bildschirmhöhe minus 200 bzw. 230 und Untergrenzen 180 bzw. 160 folgen nicht dem Fenster. Der äußere Scroll macht die Aktionen wieder erreichbar, daher K2 und nicht K1. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Vom verfügbaren Dialoginhalt die gemessene Seitenwahl, Validierung und Fußzeile abziehen. Nur Felder scrollen; ein Fehlerlink wechselt zur richtigen Seite und fokussiert das Feld. Rechte, Busy-Sperre, Entwurf und Speicherprüfung nicht ändern. N0.

### R1-5-017 · „Schließen“ im Quick-Share-Sender wird im selben Frame zurückgesetzt

1. **ID:** R1-5-017
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/quickshare_send_dialog.rs:43–59` ui_quickshare_send_dialog → `native/crates/gui/src/app/core/quickshare_send_dialog.rs:249–259` render_send_dialog_body → Rückschreiben des lokalen open.
5. **Realer Auslösepfad & Auswirkung:** Im geöffneten Sender die untere Schaltfläche „Schließen“ betätigen. Der Body setzt send_dialog.open auf false; nach show schreibt die äußere Funktion ihr unverändertes true zurück. Der Sender erscheint im nächsten Frame wieder.
6. **Prüfung auf bestehende Absicherung:** Nur das Fenster-X verändert den lokalen Wert. Das X bleibt ein Ausweg, repariert aber nicht die beschriftete Schaltfläche. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Schließabsicht als Rückgabewert mit dem Fenster-X zusammenführen und genau einmal schreiben. Keine laufende Übertragung abbrechen, PIN- und Statusverfolgung nicht löschen. N0.

### R1-5-018 · Esc schließt Einstellungen vor der geöffneten Kategorieauswahl

1. **ID:** R1-5-018
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/settings_ui.rs:50–78` ui_settings/settings_area → `native/crates/gui/src/app/core/frame_update.rs:25–27` → `native/crates/gui/src/app/core/frame_keyboard.rs:31–55` update_keyboard; verschachtelter Picker `native/crates/gui/src/app/core/picker_impl.rs:58–61`.
5. **Realer Auslösepfad & Auswirkung:** Einstellungen unter 572 Punkte Inhaltsbreite bringen, Kategorienliste öffnen und Esc drücken. Der globale Handler setzt settings.open auf false, bevor die ComboBox die Taste erhält. Erwartet ist zunächst die Rückkehr zur aktiven Kategorie.
6. **Prüfung auf bestehende Absicherung:** Die Popup- und Foreground-Abfrage steht unter dem frühzeitigen Rücksprung für Einstellungen. Ein nachgelagerter Handler kann die verbrauchte Taste nicht zurückholen. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Esc zuerst an Popup oder oberstes Unterfenster geben. Ohne Unterebene schließt Esc weiterhin die Einstellungen. Auswahl, Entwürfe und Fokus am Auslöser behalten. N0.

### R1-5-019 · Unsichtbar gewordene Omni-Auswahl bleibt per Eingabe ausführbar

1. **ID:** R1-5-019
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/filterbar.rs:109–151` omni_sel/omni_results → `native/crates/gui/src/app/core/omni_accel.rs:120–138,191–205` build_omni_items/execute_omni.
5. **Realer Auslösepfad & Auswirkung:** Ordnersuche mit mindestens 25 Treffern öffnen und mit Pfeil ab bis Treffer 25 gehen. Bei maximal 360 Höhe ist die Auswahl außerhalb des anfänglichen Ausschnitts. Eingabe löst das unsichtbare Ziel aus.
6. **Prüfung auf bestehende Absicherung:** Der Fokus bleibt am Texteingabefeld. selectable_label erhält nur die Markierung, keine Aufforderung zum Scrollen; der vertikale Scroll reagiert nicht auf die bloße Indexänderung. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bei Tastaturwechsel nur die aktive Zeile ins Sichtfeld scrollen, bei aktualisierten Treffern die Identität erneut zuordnen. Manuelles Scrollen, Eingabefokus, Zielauflösung und Enter-Semantik beibehalten. N0.

### R1-5-020 · Die Hilfe verspricht Eigenschaften; Alt+Eingabe endet im leeren Linux-Adapter

1. **ID:** R1-5-020
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/dialogs.rs:288` → `native/crates/gui/src/app/core/frame_keyboard.rs:228–230,376` KbdAct::Properties → `native/crates/gui/src/app/os/shared/file_actions.rs:16–22` show_properties → `native/crates/gui/src/app/os/linux_os.rs:117` show_properties_for_path.
5. **Realer Auslösepfad & Auswirkung:** Eine lokale Datei fokussieren und das in F1 genannte Alt+Eingabe verwenden. Der Adapter kehrt ohne Fenster, Anzeige oder Status zurück.
6. **Prüfung auf bestehende Absicherung:** focus_path liefert das Ziel, aber keine Ausweichanzeige. G/app/os/linux_os.rs:215–220 öffnet beim lokalen Rechtsklick nur den Ordner. Die dokumentierte Ausnahme für Windows-Registry-Integration betrifft nicht die interne Informationsanzeige. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bei verfügbarer lokaler Desktop-Integration die bestehende Auswahl anzeigen, sonst eine nichtmodale Eigenschaftsansicht aus verfügbaren Metadaten. Für Remote nur passende Metadaten der Verbindung. Keine neuen Zugriffsrechte, keine Änderung des bisherigen Ordner-Direktwegs. N0.

### R1-5-021 · „Pfade kopieren“ ersetzt Linux-Trennzeichen durch Rückstriche

1. **ID:** R1-5-021
2. **Parameter:** P7.3, P1.1
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/frame_keyboard.rs:188–212,322` CopyPathsText → `native/crates/gui/src/app/core/view_selection.rs:97–104` copy_paths_to_clipboard; Vergleich `native/crates/gui/src/app/core/omni_accel.rs:284–288` OmniCmd::CopyPath.
5. **Realer Auslösepfad & Auswirkung:** Eine lokale Datei /tmp/Probe auswählen und Strg+Umschalt+C drücken. Der Clipboard-Text lautet `\tmp\Probe`. Beim Einsetzen in die Linux-Pfadeingabe bezeichnet das nicht den absoluten Ausgangspfad.
6. **Prüfung auf bestehende Absicherung:** Die Behandlung semantischer Copy-Ereignisse verhindert eine doppelte Dateiaktion, nicht die unbedingte Ersetzung. Der Omni-Befehl für den Ordner kopiert dagegen root_path direkt. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Die Darstellung anhand der Location formatieren: POSIX-Schrägstriche und literale Namenszeichen erhalten, Windows-Ausgabe nicht ändern. Mehrfachauswahl bleibt eine Zeile pro Ziel, Dateiclipboard und gespeicherte Locator unverändert. N0.

### R1-5-022 · Fehlermeldungen der Geräteansicht unterschreiten im hellen Modus AA

1. **ID:** R1-5-022
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/share_device_page_ui.rs:363–378` uses_card → `native/crates/gui/src/app/core/share_apps_ui.rs:251–253` sowie `native/crates/gui/src/app/core/share_rdp_ui.rs:147–149,173–175` und `native/crates/gui/src/app/core/share_tcp_ui.rs:206,276` Color32::RED; `native/crates/gui/src/app/core/theme.rs:27–57,81–110` Palette::new/style.
5. **Realer Auslösepfad & Auswirkung:** Im hellen Fenster einen Programmabruf mit Fehler anzeigen. Normale rote Schrift #ff0000 auf #ffffff hat (1,0+0,05)/(0,2126+0,05) ≈ 4,00:1. Das unterschreitet 4,5:1 für normalen Text nach [WCAG 2.2, Kontrastminimum](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html).
6. **Prüfung auf bestehende Absicherung:** Die vorhandene error_fg_color greift nicht bei explizitem colored_label mit RED. Die helle Panel-Farbe #f5f5f5 verbessert den Wert nicht. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bestehendes theme::danger(ui) durchgängig verwenden (#ad2632 hell, #ff9a9e dunkel), Beschriftung mit Fehlergrund belassen. Farbschema und Fehlerbehandlung bleiben unverändert. N0.

### R1-5-023 · Gerätekacheln übermalen den Status und geben den Namen nicht semantisch aus

1. **ID:** R1-5-023
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/screen_tile_grid.rs:31–32,337–365,392–425` show/controls → `native/crates/gui/src/app/core/screen_tile_face.rs:64–90,177–229` draw_tile; Vergleich `native/crates/gui/src/app/core/table_accessibility.rs:20–36,` `native/crates/gui/src/app/core/analytics_ui.rs:314–344`.
5. **Realer Auslösepfad & Auswirkung:** Breite 160 wählen, zwei lange Gerätenamen mit identischem Anfang anzeigen. Text ab x+6 läuft über den Punkt bei rechts−10 und wird am Rand beschnitten. Die im Namen unterscheidbare Endung fehlt; die Interaktionsfläche veröffentlicht diesen gezeichneten Namen nicht als beschriftetes Steuerelement.
6. **Prüfung auf bestehende Absicherung:** painter_at begrenzt nur auf die gesamte Kachel. Der vorhandene Hovertext ist eine Sitzungsmeldung. Das aktivierte AccessKit-Feature in native/Cargo.toml:437 erzeugt aus Painter-Text keine explizite Beschriftung der Response. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Raum für Statuspunkt abziehen, gemessen in der Mitte kürzen, vollständigen Namen und Status bei Fokus und Hover anbieten. Semantische Rolle, Name, Auswahl und zulässige Aktion an dieselbe Response binden. Öffnen, Retry, Drag, Vorschaupausen und Rechte unverändert. N0.

### R1-5-024 · „Spannen“ halbiert den virtuellen GNOME-Hintergrund bei Faktor zwei

1. **ID:** R1-5-024
2. **Parameter:** P7.2
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/desktop/os/linux_os/gnome_dbus.rs:223–260` logical_monitors → `native/crates/gui/src/desktop/os/linux_os/wallpaper.rs:178–203,269–272` gsettings_desktop → `native/crates/gui/src/desktop/os/shared/wallpaper_image.rs:60–67,97–126` from_gnome/spec_for → `native/crates/gui/src/app/core/desktop_surface_host.rs:268–280` virtual_desktop und `native/crates/gui/src/app/core/desktop_surface_wallpaper_ui.rs:54–64,107–148` span_area/paint → `native/crates/gui/src/desktop/os/shared/wallpaper_image.rs:195–246` place.
5. **Realer Auslösepfad & Auswirkung:** Systemhintergrund mit picture-options=spanned und Bild 2560×720 auf zwei nebeneinanderliegenden logischen 1280×720-Ausgaben, ppp=2. Die gemeinsame Fläche wird 1280×360. Auf der linken Fläche füllt das Bild nur die obere Hälfte, rechts ist zusätzlich der Ursprung um 640 statt 1280 verschoben.
6. **Prüfung auf bestehende Absicherung:** place arbeitet für Span mit dem gelieferten Rechteck in Punkten. Es korrigiert nur Center und Tile über ppp. Der Befund betrifft System/Span, nicht das normale benutzerdefinierte Bild mit Fill. Das Raster aus 004 ist nicht der Aufrufer. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Virtuelle Grenzen und lokalen Monitorursprung gemeinsam aus der in M2 typisierten Geometrie in Punkte umsetzen. Spannen, Füllen, Einpassen, Strecken, Zentrieren und Kacheln sowie Farb-Fallback und Bilddecoder unverändert lassen. N0.

### R1-5-025 · Desktop-Entry zerlegt den ausführbaren Pfad bei Leerzeichen

1. **ID:** R1-5-025
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `install-linux.sh:85–102,487–516` APP_BIN → Heredoc für smart-explorer.desktop, Exec=$APP_BIN; [Desktop Entry Specification: Exec](https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html).
5. **Realer Auslösepfad & Auswirkung:** Beispiel: Installationsverzeichnis „/home/max/Meine Apps/Smart“. Der Eintrag enthält Exec=/home/max/Meine Apps/Smart/smart_explorer. Die Desktop-Entry-Argumentzerlegung sieht kein einzelnes ausführbares Ziel; der Menüstart adressiert nicht das installierte Programm.
6. **Prüfung auf bestehende Absicherung:** Die Shell-Variablenzuweisung bewahrt Leerzeichen bis zur Dateierzeugung. Das erzeugte Feld enthält danach weder Desktop-Entry-Quoting noch Schutz vor Feldcodes. chmod und Datenbankaktualisierung ändern den Inhalt nicht. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den absoluten Programmpfad als genau ein Exec-Argument nach XDG-Regeln serialisieren: reservierte Zeichen quotieren, Backslash-Ebenen beachten, literales Prozent als %% ausgeben. Kein sh -c. Dateiname, CLI-only-Zweig und etablierte Standardpfade unverändert. N0.

### R1-5-026 · Hauptfenster und Linux-Starter haben keine gemeinsam gesetzte Anwendungskennung

1. **ID:** R1-5-026
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `install-linux.sh:99–102,500–511` smart-explorer.desktop/Icon → `native/crates/gui/src/lib.rs:148–165` ViewportBuilder ohne app_id → [egui-winit: with_name nur bei app_id](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1577-L1586). Gegenbeispiel `native/crates/gui/src/app/core/desktop_surface_app.rs:52–58,320–348` APP_ID.
5. **Realer Auslösepfad & Auswirkung:** Beim regulären Start ist der Desktop-Dateistamm smart-explorer, das Programm heißt smart_explorer, der Titel „Smart Explorer“. Der Hauptfenster-Builder übergibt den Desktop-Dateistamm nicht als Kennung. Eine explizite Zuordnung für gruppierte Fenster und Launcher-Icon fehlt. Ein tatsächlich doppeltes Dock-Icon ist nicht nachgewiesen.
6. **Prüfung auf bestehende Absicherung:** Ein Fenster-Icon ist keine Wayland-App-ID. [xdg-shell](https://wayland.app/protocols/xdg-shell) empfiehlt den Desktop-Dateistamm. [StartupWMClass](https://specifications.freedesktop.org/desktop-entry/latest/recognized-keys.html) ist optional; sein Fehlen allein ist kein Verstoß. Die Spezialflächen-ID gilt nicht für das Hauptfenster. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Unter Wayland dem Hauptfenster smart-explorer zuordnen. Für X11 die bisherige effektive WM_CLASS bewahren und nur deren verifizierten Wert als StartupWMClass ergänzen. Keine Änderung von Starterdateiname, Desktop-Flächen-ID, Icon-Name oder Skalierungsvariablen. N0.

### R1-5-027 · „Share-Server“ kennzeichnet einen Sprung zu wechselnden Einstellungsseiten als Schalter

1. **ID:** R1-5-027
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `native/crates/gui/src/app/core/shell_commands.rs:63–83` ui_commandbar → `native/crates/gui/src/app/core/frame_layout.rs:119–123` → `native/crates/gui/src/app/core/share_window_ui.rs:4–11,17–90` ui_share → `native/crates/gui/src/app/core/settings_navigation.rs:5–46` for_share_tab; `native/crates/gui/src/app/core/init.rs:462`.
5. **Realer Auslösepfad & Auswirkung:** Bei initialem Tab 0 öffnet „Share-Server“ die Geräteseite. Nach einem Besuch von Räume kann derselbe Eintrag zu Räume führen. Der als ausgewählt darstellbare Befehl verliert seinen Schaltzustand sofort, obwohl das Ziel offen ist.
6. **Prüfung auf bestehende Absicherung:** show_share ist ein einmaliger Navigationsauftrag. Das Zurücksetzen ist für die bestehende Seitenweiterleitung korrekt; weder im breiten noch im schmalen Menü beschreibt der Schalter das tatsächliche Ziel. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Als Aktion „Share öffnen …“ mit Ziel im Hinweis darstellen, bisherigen Suchbegriff „Share-Server“ als Alias erhalten. Aktuellen Tab und Anfragenzähler aus der geöffneten Seite lesen. Seiten-IDs, Direktsprünge und Rückkehr zur letzten Auswahl bleiben identisch. N0.

### R1-5-028 · Tab neun verspricht den Tastengriff für den letzten Tab

1. **ID:** R1-5-028
2. **Parameter:** P7.3
3. **Schweregrad:** K3 (Niedrig)
4. **Code-Beleg:** `native/crates/gui/src/app/core/central_tabs.rs:281–345` ui_tabbar → `native/crates/gui/src/app/core/frame_keyboard.rs:163–181,419–428` KbdAct::SelectTab; `native/crates/gui/src/app/core/omni_accel.rs:78–100` accel_all/exec_accel.
5. **Realer Auslösepfad & Auswirkung:** Zehn Tabs öffnen. Der neunte meldet „Alt+9 — zu diesem Tab“. Alt+9 schaltet zu Tab zehn. Alt loslassen und im Overlay 9 drücken adressiert dagegen Tab neun.
6. **Prüfung auf bestehende Absicherung:** Die Bedingung n == 8 im direkten Tastaturpfad ist beabsichtigt. Der Tooltip unterscheidet den gleichzeitigen Tastengriff nicht von der Overlay-Folge. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Alt+9 am letzten Tab erklären, am neunten gegebenenfalls „Alt, dann 9“ anzeigen. Beim Wechsel den aktiven Tab ins Sichtfeld scrollen. Beide Tastenwege und die Tabreihenfolge unverändert. N0.

### R1-5-029 · Alt-Hinweis S liegt auf „Ansicht“, löst aber direkt Split aus

1. **ID:** R1-5-029
2. **Parameter:** P7.3
3. **Schweregrad:** K3 (Niedrig)
4. **Code-Beleg:** `native/crates/gui/src/app/core/shell_commands.rs:70–71,212–218` ui_commandbar/ui_view_menu → `native/crates/gui/src/app/core/omni_accel.rs:78–112` exec_accel/draw_accel_overlay.
5. **Realer Auslösepfad & Auswirkung:** Alt-Overlay öffnen: S erscheint direkt am Menü „Ansicht“. S öffnet nicht das Menü, sondern wechselt die geteilte Ansicht. Der sichtbare Anker und das ausführbare Ziel haben verschiedene Bedeutungen.
6. **Prüfung auf bestehende Absicherung:** Das Overlay speichert das Menürechteck für AccelAct::Split, nicht die Zielbeschriftung. Die Zuordnung wird beim Rendern erneut so aufgebaut. D0.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Im Badge bzw. dessen zugänglichem Namen „S · Zwei Bereiche“ zeigen und an der erreichbaren Ansicht-Gruppe verankern. Der Direktbefehl und der Anklickweg über das Menü bleiben bestehen. N0.
