# R1-4 · Smart Explorer unter Windows 11 – Fenster, Skalierung und Bedienung

**Stand 24.12.2026 · Quellstand `45209f42` · Dept 4A · Astra 6.3**  
**20 Befunde: K0 0 · K1 9 · K2 10 · K3 1.** Das größte Bedienrisiko besteht beim Löschen hinter dem Quick-Share-Sendedialog (005). Für Windows Snap müssen Mindestmaße **und** Layout zusammen geändert werden (001, 002, 010). Den bestehenden D3D11-Koordinatenpfad beibehalten.

Statische Prüfung nach P1, P7.1–P7.3 und P8. Keine Ausführung der App, keine Screenshots, Builds, Tests oder Messungen an Monitoren. Die Fälle unten sind aus Code und Geometrie hergeleitete reproduzierbare Szenarien, keine Beobachtungen an Hardware. Der Bericht ändert keine Implementierung. **P1 für sämtliche Vorschläge:** Ausschließlich Anordnung, Maßberechnung, Eingabezuordnung, Beschriftung und Speicherung bereits vorgesehener Größen ändern. Alle Bestandsformate und Verbindungsidentitäten bleiben lesbar. Keine Änderung der Rechte, Standardentscheidungen, Drahtformate, IPC-Verträge, Update-, Neustart- oder Rücksetzpfade. Keine neue Bestätigung. Die separate Gegenprüfung vergibt die P8-Urteile.

## 1 · Prüfbereich und Maßstab

- **Stufe 1:** Charta `docs/plaene/2026-12-24-vollreview/review-parameter.md`, `docs/oberflaechen/INDEX.md`, `einstellungen.md` und `desktop-launcher.md` aus demselben Verzeichnis; anschließend Aufrufstellen, Graphify-Abfrage zu `update_layout`, `dialog_geometry`, `ui_settings` und `ui_quickshare_send_dialog`, Quellabgleich mit `docs/ARCHITEKTUR.md` und `docs/TODO.md`. Suchumfang: `native/app.manifest`, `native/Cargo.toml`, `native/Cargo.lock`, `G/lib.rs`, `G/app/mod.rs`, `G/app/os/windows.rs`, `C/`, `S/`, `W/`, `G/desktop/`, `G/shell_menu/` und `native/explorer-command/`. Die Einzeldateien für die Befunde stehen in den Tabellen und Belegen. Im freigegebenen GUI-Bereich wurden alle produktiven Aufrufe von `ViewportBuilder`, `egui::Window::new` und `dialog_geometry::window` sowie Größen-, Begrenzungs- und Ankerangaben abgeglichen. Nicht gezählt: Fixture-Fenster, der Datentyp `vault_compare_ui::Window` und Kommentarstellen.
- **Stufe 2:** Erst Größenbudgets und Bedienwege planen, dann gegen die konkreten Framework-Versionen, Win32-Arbeitsflächen und Kontrastvorgaben prüfen. Zweiter Abgleich: physische Mindestmaße nach DPI-Wechsel, Titelbreite trotz Größenlimit, tatsächliche Speicherung, verschachteltes Scrollen, Tastaturreihenfolge und native Schutzpfade. Ergebnis: Umsetzungsplan in Abschnitt 4 und Einzelbelege in Abschnitt 5.
- **P8.6 – Dokumentenabgleich für jeden Befund:** `docs/ARCHITEKTUR.md:8–19,108–111,149,206–223` beschreibt Verbindungswege, Bildübertragung, Geräteprogramme, Quick Share und Schichten. `docs/TODO.md:217–219,270–275,363,403–404` schützt gerätebezogene Rechte, übersichtliche Einstellungsformulare, die Menüstruktur und die Windows-Desktopgrenze; reale Quick-Share-Hardware ist ein eigener Prüfpunkt. Die gezielte Suche in beiden Dokumenten ergibt **keine Vorgabe** für den jeweiligen Fehlzustand 001–020. Keine Hardwarelücke wird als Produktfehler gewertet. Die Absicherungszeile jedes Befunds verweist mit **D** auf diesen Abgleich und nennt zusätzlich den konkreten Schutz im Code.
- **Pfadschlüssel in Tabellen und Konzept:** `G/` = `native/crates/gui/src/`; `C/` = `G/app/core/`; `S/` = `G/app/os/shared/`; `W/` = `G/app/os/windows/`; `DWin/` = `G/desktop/os/windows/`. Alle Maße der Oberfläche in egui-Punkten (pt), Hardwaremaße in physischen px. Ein Punkt entspricht bei App-Zoom 1 dem Windows-DIP. **Annahme für die Rechnung:** App-Zoom 1; Betriebssystem-Skalierung wie angegeben. Keine Annahme konstanter Titelleisten- oder Taskleistenhöhe.

### Größenmatrix und Folgerungen

`Obergrenze in pt = physische Pixel / (DPI / 96 × App-Zoom)`. Die Tabelle rundet nur zur Anzeige. Vollbildwerte sind Obergrenzen **vor** Taskleiste und Fensterrahmen; der Snap-Beispielfall ist eine äußere Zone. Je HWND zählt der tatsächliche Client. Die Zielprofile richten sich nicht nach Gerätekategorien.

| Anzeige in px | Skalierung | Obergrenze in pt | Konsequenz für die Gestaltung |
|---|---:|---:|---|
| 1366×768 | 100 % | 1366×768 | 1400×900 und 1280×800 brauchen Höhenbegrenzung. |
| 1366×768 | 125 % | 1093×614 | Nur 14,4 pt über der heutigen Mindesthöhe, noch ohne Rahmen und Taskleiste. |
| 1366×768 | 150 % | 911×512 | Mindesthöhe 600 schon ohne Abzüge zu hoch. |
| 1920×1080 | 125 % | 1536×864 | 900 pt Starthöhe nicht erzwingen. |
| 1920×1080 | 150 % | 1280×720 | Bildbetrachter und Explorer an die Arbeitshöhe anpassen. |
| 1920×1080 | 175 % | 1097×617 | Kurze Dialogvariante; Fenstermodus darf unter 600 pt. |
| 960×1040 Snap-Zone | 150 % | 640×693 | Explorer 900 zu breit; Viewer 640 innen ohne Reserve für den Rahmen. |
| 2560×1440 | 125 % | 2048×1152 | Volle Werkzeugleiste und Split bei ausreichender Mitte. |
| 2560×1440 | 150 % | 1707×960 | Gespeicherte bevorzugte Breiten bei Platz wiederherstellen. |
| 3840×2160 | 150 % | 2560×1440 | Keine künstliche Obergrenze für Tabellen, Bild und Split. |
| 3840×2160 | 200 % | 1920×1080 | Wechsel zu 100 % mit identischen UI-Maßen prüfen. |
| 3840×2160 | 225 % | 1707×960 | Bruchteilige Kanten genau einmal runden. |
| 3840×2160 | 250 % | 1536×864 | Gleicher logischer Fall wie 1080p bei 125 %, doppelte Pixelzahl je Achse. |
| 5120×1440 | 100 % **(Annahme, keine Skalierung vorgegeben)** | 5120×1440 | Formulare begrenzen, Datenflächen ausnutzen; Drittel ca. 1707 pt. |

## 2 · Fensterinventar

### 2.1 Native Fenster – acht Builder-Stellen

Keine Stelle setzt `with_max_inner_size`. „–“ bedeutet keine durch die Anwendung festgelegte Mindestgröße, nicht grenzenlose Win32-Größe. Die Sollwerte sind **Vorschläge**, keine Ist-Werte. Regel **N** aus Abschnitt 4 gilt für alle normalen Fenster.

| Fenster | Datei:Zeile | Ist: Start / Min / Verhalten | Klein oder skaliert → Ziel |
|---|---|---|---|
| Explorer, Ort, Seiteneinstieg | G/lib.rs:124–179; C/frame_update.rs:72–79 | 1400×900 / 900×600; einmal maximiert | Snap blockiert → N, bevorzugt 1400×900, Min 460×320, Maximieren beim bisherigen Startpfad bewahren. |
| Zugriff bestätigen | C/access_consent_ui.rs:41–65,173–240,245–273 | 520×400 / 420×320; aktiv, immer oben, vertikaler Stapel | Drei Aktionen in einer Zeile je Anfrage → N, Min beibehalten, Entscheidungszeile je Anfrage umbrechen und der richtigen Identität zuordnen. |
| Bildschirm und Bildschirme (Gerät, Raum, alle Geräte; wgpu/Glow) | C/screen_launch.rs:29–35,45–88,106–131 | 1280×800 / 640×400 | N, Min 460×300, Bild und Raster teilen das Fenster; Kachelbreite an verfügbare Breite anpassen. |
| Bildschirm-Startfehler | C/screen_launch.rs:134–164 | 480×160 / –; Text vor „Schließen“ | Lange Fehler ohne Scrollbereich → N, Min 300×140, Text scrollbar, Fuß fest. |
| Renderer-Fehler mit Wahl | C/screen_launch.rs:97–102,189–229 | 560×200 / –; Glow, Wahl und Schließen nebeneinander | N, Min 320×160, zweizeilige Aktionen ermöglichen; kein stiller Rendererwechsel. |
| Fernfenster/Fensterfamilie | C/family_viewer.rs:16–67 | 960×640 / 320×200; Vollbild gemäß Ziel, wgpu/Glow | N, Min 320×200 behalten, lokales Menü innerhalb des Clients scrollbar. |
| se Desktop im Fenstermodus (Hilfsmodus) | C/desktop_surface_app.rs:56,232–246,320–330 | 1024×768 / – | N, Min 320×240, kein Erzwingen des Monitorrechtecks. |
| se Desktop je Monitor | C/desktop_surface_app.rs:332–355; DWin/surface_window.rs:61–68,130–166,209–226 | Position und Größe aus Monitorrechteck, rahmenlos, unterstes Werkzeugfenster ohne Taskleisteneintrag; Win32 korrigiert auf `rcWork` | Sonderfall: kein N-Snap, keine normale Geometriewiederherstellung; ausschließlich Arbeitsfläche des zugeordneten Monitors, keine doppelte Skalierung. |

**Abgrenzung:** `G/lib.rs:72–79` beendet den früheren Indikator absichtlich ohne Fenster. `C/screen_chain_window.rs:1–16,29–37` enthält Zeitstichproben, kein HWND. `C/share_window_ui.rs:4–11` routet in die Einstellungen. `C/text_view_window.rs:111–141,213–217` verwaltet Dokument und ID, das Fenster entsteht in `text_view_ui.rs`. `W/drive_events.rs:43–57` erzeugt ein unsichtbares 0×0-Ereignisfenster, keinen Dialog. Das D3D11-Kind folgt in Abschnitt 3.

### 2.2 Eingebettete Fenster – 49 Aufrufe des gemeinsamen Helfers und zwölf direkte Aufrufe

- **G** in der Maßspalte = gemeinsamer Builder `C/dialog_geometry.rs:12–44,117–182,212–218`: 340×420 ohne Vorgabe, Min `min((220,96),L)`, Max **L**, veränderbar, vertikales Scrollen über den gesamten Inhalt. Gespeicherte Größe vor Startwert, begrenzt auf L. **L** = `max((1,1), Client − (32,32) − innere/äußere Rahmenränder − (0,Titelhöhe))` nach `C/theme.rs:158–167`. Bewegungsbereich: je Kante min(16, Achse/4); **16** = explizit um 16 eingerückt, **Z** = mittig verankert. Wiederholte `max_size(L)` ändern G nicht. **∅** = fehlender Speicherschlüssel (011).
- **E** = direkter [egui-0.29.1-Builder](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/containers/window.rs#L50-L68): 340×420, Min 96×32 vor Titel, ohne eigene Maximalgröße, kein automatisches Scrollen; Standard-Bewegungsgrenze Client. **fix** = manuelles Resize aus, kein Versprechen konstanter Inhaltsgröße. Fensterrahmen, Titel und intrinsische Widgetbreiten bleiben zu berücksichtigen. Werte sind Startwünsche für den Inhalt, nicht garantierte Außenmaße.
- **Soll:** **F** Formular/Entscheidung mit festem Fuß, **LST** Kopf mit scrollbarer Liste und nur vorhandenen Aktionen, **V** flächenfüllende Ansicht mit lokalem Werkzeug- und Statusbereich, **B** Benachrichtigung ohne Fokusübernahme. Alle vier folgen dem Dialogvertrag in Abschnitt 4. Nicht abweichend genannte Startmaße bleiben bevorzugt. Eine Tabellenzeile zählt eine Aufrufstelle, auch bei mehreren Modi oder Zielgeräten.

| Fenster | Datei:Zeile | Ist in pt / Grenzen | Kleinverhalten → Ziel |
|---|---|---|---|
| Speicher-Analyse / Treemap | C/analytics_ui.rs:111 | G 880×600 16 | Min-Breite min(440,L.x); Resthöhe für Karte → V, Legende umbrechen. |
| Sync-Konflikte | C/bisync_conflict_ui.rs:31 | G 700×460 16 Z | Listenreserve eine Zeile → LST, Konfliktentscheidungen getrennt halten. |
| Vergleich (Vorschau) | C/bisync_ui.rs:11 | G 680×460 16 | Listenreserve drei bzw. eine Zeile → LST mit erreichbarer Ausführung. |
| Neue Verbindung / Verbindung bearbeiten | C/connect_dialog_ui.rs:54 | G 520×480 16 Z | Lange Felder, Fuß scrollt mit → F, Schlüsseldatei und Verbindungsabbruch erreichbar. |
| Wirklich ersetzen? | C/content_replace_confirm.rs:192 | E 340×420 Z fix | Zwei Teil-Listen zu höchstens 160, kein Gesamtscroll → F, 560×420, Abbrechen vorfokussiert. |
| Ersetzen-Verlauf | C/content_replace_history.rs:291 | E 640×420 | Liste max. 360, Meldungen außerhalb → LST, Rückgängig und Verwerfen je Lauf. |
| In Dateien suchen / ersetzen | C/content_search_dialog.rs:312 | G 560×500 ∅ | Breites Raster und fünf mögliche Aktionen → F, Verlauf sowie laufenden Abbruch bewahren. |
| In diesen Ergebnissen suchen | C/content_search_panel_menu.rs:160 | E 340×420 fix | Suchfeld 300, kein Dialogscroll → F, Suchoptionen umbrechen. |
| Kopieren / Verschieben | C/copy_dialog.rs:16 | G 600×380 16 Z | Ziel umbricht, Fuß im Inhalt → F, Filter und Konfliktauswahl behalten. |
| Umbenennen | C/dialogs.rs:12 | G 440×140 Z | Langer Name im zentrierten Titel → F, kurzer Titel und vollständiger Entwurf. |
| Update bereit | C/dialogs.rs:61 | G 340×420 Z | Zentrierte Entscheidung → F, bestehende Updatewege unverändert. |
| Hinweis & Haftungsausschluss | C/dialogs.rs:156 | G 560×480 Z | Vordergrund, Text mit zwei Zeilen Reserve → F, modale Sperre unverändert. |
| Tastenkürzel | C/dialogs.rs:197 | G 600×520 Z | Lange Beschreibungen in Gruppen → LST, schmal Taste über Erklärung. |
| Fehler-Protokoll | C/error_log_ui.rs:16 | G 700×480 16 Z | Liste mit einer Aktionszeile Reserve → LST, vollständiger Pfad und Meldung. |
| Programmfenster konnte nicht geöffnet werden | C/family_picker.rs:202 | E 340×420 | Freitext ohne Scrollbereich → LST, vollständige Ursache lesbar. |
| Fensterdiagnose | C/family_viewer.rs:315 | E 340×420 | Fenster und Einschränkungen fortlaufend → LST, Schließen erreichbar. |
| Fenstermenü · Strg+Alt+M | C/family_viewer_ui.rs:90 | E 340×420 fix | Befehle über Mindesthöhe → F, Trennen fest, Fokus lokal. |
| Zielordner entscheiden | C/folder_conflict_ui.rs:69 | E 520×420 Z | Beispiele und Auslassungen vor Aktion → F, Auswahlzustand und Abbruch sichtbar. |
| SSH-Hostschlüssel prüfen | C/host_key_ui.rs:71 | G 340×420 | Fingerprint im Inhalt → F, vollständiger Wert kopierbar, keine Vorauswahl ändern. |
| Neues Sync-Setup / bearbeiten | C/job_editor_ui.rs:39 | G 600×520 16 | Fünf Seiten und Höhenformel für Gesamtclient → F mit stabiler Validierung. |
| Lizenzen von Drittanbietern | C/licenses_ui.rs:85 | G 720×520 16 | Suchzeile, zweiachsige Liste → LST, Suche am Kopf. |
| Sync-Protokoll / Hintergrunddienst | C/menus_sync_jobs.rs:12 | G 640×380 | Vertikale Textansicht → LST, Kopf darf umbrechen. |
| Sync-Setups | C/menus_sync_jobs.rs:64 | G 640×440 16 | Laufkarten in Liste → LST, Status, Einzelaktionen und Gegenstücke erhalten. |
| Zeilenvergleich | C/merge_ui.rs:14 | G 900×600 16 | Zwei Seiten und Pfad im Titel → V, gekoppelte Zeilen und erreichbarer Speicherbereich. |
| Laufwerksänderungen sichern | C/mount_recovery_ui.rs:30 | G 560×420 ∅ | Inhalt je Änderung → LST, Sicherungsziele und Fehler vollständig. |
| Gecachte Änderungen löschen | C/mount_recovery_ui.rs:130 | G 480×420 ∅ | Löschentscheidung → F, nicht als Standardaktion setzen. |
| Smart-Explorer-Laufwerke | C/mount_ui.rs:258 | G 600×420 | Laufwerksliste → LST, Status und Wiederherstellung je Laufwerk. |
| Remote als Laufwerk | C/mount_ui_draft.rs:139 | G 600×420 16 | Optionen im Gesamtscroll → F, Buchstabe und Ziel vollständig anzeigen. |
| Ordnerwähler, neun Zwecke | C/picker_impl.rs:48 | G 760×(160+Kopf+Fuß) 16 | Orte 30 %, max. 220; Liste zunächst 160, gemessener Fuß → F, Orte schmal als Umschalter. |
| Projekte | C/projects_ui.rs:52 | G 720×560 | Projektliste max. 160, Details folgen → LST, Auswahl und Bearbeitungsentwurf stabil. |
| Über Quick Share senden | C/quickshare_send_dialog.rs:49 | E 480×400 16 | Dateien max. 100, Text und Empfänger offen → F, PIN und Abbruch im Sichtbereich. |
| Quick Share · Eingang | C/quickshare_ui.rs:30 | E 380×420 16 rechts oben −16/+40 | Alle Angebote im Stapel → B, Karten scrollen, Entscheidungen an Angebot binden. |
| Speicher-Analyse / Bereinigung | C/reclaim_ui.rs:68 | G 920×640 16 | Min-Breite min(500,L.x); Ergebnisliste → V, Evidenz und Auswahl sichtbar lassen. |
| Einstellungen inkl. Share | C/settings_ui.rs:51 | G 640×400 16 | Unter 44 Schriftgrößen Combo, sonst Umbruch → LST, Bereich und Unterseite sichtbar. |
| Zugriff für Gerät | C/share_access_dialog_ui.rs:385 | G 480×420 | Rechte und Hinweise vor Aktion → F, Revision und Sperrgrund behalten. |
| Zugriff für Raummitglieder | C/share_access_room_ui.rs:111 | G 480×420 | Namen, Rechte und Aktionsumfang → F, Mitgliederzahl am Fuß wiederholen. |
| Programme auf Gerät (Desktopfläche) | C/share_apps_ui.rs:117 | E 520×420 | Zwölf Gruppen je Seite, kein Scrollbereich → LST, Startbeleg je Ziel erhalten. |
| Maschinenanmeldung | C/share_login_ui.rs:100 | E 960×760 | Max. 95 % des Clients, Bildhöhe bis 480 → V, Bedienelemente vor Bild einpassen. |
| Rechte des Direkt-Codes / der Verbindung | C/share_rights_ui.rs:150 | G 340×420 | Dynamischer Titel und lange Optionen → F, Geltungsbereich sichtbar. |
| Bildschirm – Lizenzen | C/share_screen_codec_ui.rs:351 | G 680×520 | Text mit einer Reservezeile → LST, Lizenzwahl am Kopf. |
| OpenH264 – Lizenz von Cisco | C/share_screen_codec_ui.rs:381 | G 680×520 | Text mit einer Reservezeile → LST, Aktionen getrennt. |
| Sync-Protokoll je Auftrag | C/sync_job_log_ui.rs:102 | G 900×520 | Zweiachsiges Log → LST, langer Auftragsname im Inhalt. |
| Sicherheitsstopp bestätigen | C/sync_job_state_ui.rs:276 | G 340×420 | Entscheidungsinhalt → F, vorhandene Prüfung behalten. |
| Gegenstück bearbeiten | C/sync_partner_editor.rs:155 | G 640×520 16 ∅ | Höhe vom Gesamtclient → F, gesperrte Werte und Gründe erhalten. |
| Koordinator: Setup löschen / Sicherheitsstopp | C/sync_partners_ui.rs:248 | G 340×420 ∅ | Gemeinsamer Prüfdialog → F, Aktion und Auftrag eindeutig. |
| Versionen | C/sync_versions_ui.rs:129 | G 780×500 | 52-pt-Zeilen → LST, Auswahl und Wiederherstellung zugänglich. |
| Textansicht pro Datei | C/text_view_ui.rs:40 | E 820×600 | Start min(820×600,L), Max L, Fenster-Scroll aus → V, Dokument-Scroll und Status behalten. |
| Übertragungen | C/transfer_window.rs:99 | G 640×440 16 | Listen mit ein bzw. zwei Reservezeilen → LST, Einzel- und Gesamtabbruch trennen. |
| Unsigniertes Update | C/update_unsigned_ui.rs:28 | G 340×420 Z | Größenschlüssel wie Update bereit, eigene ID → F, bestehende Entscheidung unverändert. |
| Tresor austragen? | C/vault_actions_ui.rs:156 | G 340×420 Z | Zentrierte Frage → F, Austragen vom Löschen unterscheidbar. |
| Tresor hinzufügen | C/vault_add_ui.rs:102 | G 340×420 Z | Ziel und Angaben im Scrollbereich → F, vollständiger Ort. |
| Tresorprüfung / gewählte Korrektur | C/vault_check_ui.rs:183 | G 340×420 Z | Titel je Schaltfläche → F, genaue Wirkung sichtbar. |
| Tresor vergleichen | C/vault_compare_ui.rs:337 | G 980×560 | Vergleichsliste und Detail → V, schmal übereinander. |
| Aktion ausführen? / Alle Konflikte auflösen? | C/vault_compare_ui.rs:369 | G 340×420 Z | Einzel- oder Sammelfrage → F, Umfang am Fuß. |
| Neuer Tresor | C/vault_create_ui.rs:231 | G 340×420 Z | Assistent im Gesamtscroll → F, Entwurf beim Umbruch behalten. |
| Tresor-Eigenschaften | C/vault_settings_ui.rs:145 | G 620×400 | Lange Bezeichnung im Titel → F, Name und Sperrregeln sichtbar. |
| Synchronisieren – Tresor | C/vault_sync_editor_ui.rs:127 | G 340×420 Z | Optionen im Gesamtscroll → F, beide Endpunkte ausweisen. |
| Tresor sperren? | C/vault_unlock_ui.rs:163 | G 340×420 Z | Zentrierte Frage → F, bisherige Wahlmöglichkeiten erhalten. |
| Tresor entsperren | C/vault_unlock_ui.rs:261 | G 340×420 Z | Eingabe im Gesamtscroll → F, Fokus und Geheimnisbehandlung behalten. |
| Synchronisierung abschließen | S/sync_exit_gate.rs:126 | G 340×420 Z | Wartestatus vor Entscheidung → F, Abbruchabschluss abwarten. |
| RDP-Sitzungen schließen | S/sync_exit_gate.rs:168 | G 340×420 Z ∅ | Wartestatus ohne Auswahl → B, kein zusätzlicher Klick. |

Die neun Schlüssel unter `C/picker_types.rs:51–61` sind `picker.source`, `picker.target`, `picker.open`, `picker.analytics`, `picker.reclaim`, `picker.mirror`, `picker.bisync`, `picker.copy`, `picker.save`. Messkorrektur bei frischem Picker: `C/dialog_geometry.rs:45–55,83–97,195–210`. Die Fenster-ID und der gespeicherte Größenschlüssel sind nicht zwingend identisch.

### 2.3 Flächen, Popups und Systemdialoge

| Oberfläche | Aufruf und heutiger Platz | Ziel und Schutz |
|---|---|---|
| Hauptfenster | C/frame_layout.rs:18–67: Tabs min. 26, Toolbar min. 28, Filter klappbar, Status min. 22, Seitenleiste 190 (150–300), Zusammenfassung 280 (220–360); C/content_search_results_ui.rs:259–287: Dock 220 (80 bis max(120, 80 % Clienthöhe)) | Abschnitt 4: gemeinsame Breiten- und Höhenrechnung vor Platzvergabe. |
| Omni-Vorschläge | C/filterbar.rs:58–69,128–152: Feld 140–560, Popup links unter Feld +3, vertikal 80–360 | Zur Seite mit ausreichend Höhe öffnen; aktive Zeile zum Fokus scrollen. |
| Remote-Kontext | C/remote_context_menu.rs:46–184: Vordergrund am Zeiger, min. 220, „Neu“ als Untermenü | Haupt- und Untermenü getrennt messen, Kante wechseln, Resthöhe scrollen; unveränderte Ziel- und Fähigkeitsprüfung. |
| Verbindung / Sync / Neu / Ansicht / » | C/shell_commands.rs:29–110,112–271; C/menus_sync.rs:6–95: Verbindung 300 und Sync 320 mit vertikalem Scrollen, übrige egui-Menüs | Inhalt und Werkzeuge gemeinsam vermessen. Bearbeiten/Entfernen an langen Verbindungsnamen separat platzieren. |
| Hinweis-Sperre | C/dialogs.rs:148–162; C/frame_layout.rs:6–13 | Hintergrund abdunkeln und den bisherigen frühen Rücksprung erhalten. |
| Viewer | C/screen_viewer_choice.rs:13–53: normale obere Leiste, im Vollbild Overlay am Ursprung; C/screen_viewer_app.rs:433–450: Ausstieg rechts oben −8/+8 | Mehrpass-Korrektur behalten; Bild nicht wegen Overlay neu verhandeln; Ausstieg immer außerhalb der Fernbedienung. |
| Fernfenster | C/family_viewer_ui.rs:67–89: Menü oben links +8/+8; C/family_viewer.rs:341–346: Hinweis unten mittig −12 | Hinweis umbrechen; lokaler Eingabeschutz und Strg+Alt+M bleiben. |
| se Desktop | C/desktop_surface_grid_ui.rs:344–395,467–496: Raum rechts neben Kachel +6, Breite 4×104; Status rechts unten −12/−12 | Am Arbeitsbereich spiegeln und Höhe begrenzen, eigene Bildläufe für Mitglieder und Meldungen. |
| Win32-Bestätigung | W/platform.rs:6–22: MessageBoxW, aktives Eigentümerfenster, Ja/Nein mit zweiter Vorgabe | OS-Größe beibehalten, keine zusätzliche Rückfrage. |
| Native Datei-/Ordnerwahl | C/connect_dialog_ui.rs:194; C/settings_languages.rs:121,130; C/share_rights_rows_ui.rs:96; C/share_exports_ui.rs:220; C/desktop_surface_settings_ui.rs:231; C/quickshare_send_dialog.rs:92,102; C/quickshare_ui.rs:133 | rfd/Windows bestimmt Größe; Besitzer und Fokusrückgabe am auslösenden Fenster prüfen. Den gemeinsamen Remote-Picker nicht durch rfd ersetzen. |

## 3 · Windows-Gegenprüfung: Was bereits funktioniert

**Versionen und DPI.** `native/Cargo.toml:437–440,470–476` und `native/Cargo.lock:2016–2018,2053–2055,2086–2088,9771–9773`: eframe, egui und egui-winit 0.29.1; winit 0.30.13. `native/app.manifest:27–30` enthält `longPathAware`, kein `dpiAwareness` und kein `dpiAware`. [winit aktiviert die DPI-Behandlung standardmäßig](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/event_loop.rs#L156-L187) und [fordert zunächst PerMonitorV2 an](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/dpi.rs#L17-L38). Das fehlende XML ist **kein Beweis für bitmap-skalierte Fenster**. Der effektive Kontext des ausgelieferten HWND und des D3D-Kindes wurde nicht gemessen. Der belegte Fehler betrifft die gespeicherte Einheit der Mindestgröße (002).

**Geometrie.** `C/ui_preferences.rs:31–82` schreibt Filter, Zusammenfassung, Modus, Dichte und Detailspalten. `S/dialog_geometry_store.rs:5–55,65–119` schreibt Größen, keine Positionen. Die Workspace-Deklaration aktiviert eframe-`persistence` nicht; [persist_window setzt dieses Feature voraus](https://github.com/emilk/egui/blob/0.29.1/crates/eframe/src/epi.rs#L319-L325). [eframe begrenzt Startmaße anhand des größten Monitorbudgets und prüft ggf. restaurierte Positionen](https://github.com/emilk/egui/blob/0.29.1/crates/eframe/src/native/epi_integration.rs#L22-L59). Das ersetzt keine Berechnung für `rcWork` des Zielmonitors. Kein belegter Fall eines aus `ui_state` restaurierten, verschwundenen Hauptfensters. Keine zusätzliche Speicherung erforderlich.

**Bildkette.** `C/screen_view_widget.rs:282–319`, `C/screen_viewport.rs:21–89`: Einpassen mit gemeinsamem Seitenverhältnis; 1:1 teilt die Quellmaße durch die aktuelle Punktdichte und rundet den Ursprung auf physische Kanten. Eingabe und Bild verwenden dieselbe Geometrie. `C/screen_direct.rs:326–359` und `C/screen_direct_layout.rs:35–44,90–137` rechnen Kind, Ziel und ausgesparte Overlays in Clientpixel um. `W/screen_d3d11_window.rs:36–46,67–84,89–117,169–225`: Kind startet 1×1, Hit-Test transparent, leere Fläche versteckt, Region und Position werden aktualisiert. `W/screen_d3d11_present.rs:167–240` ändert Puffergröße mit ResizeBuffers und zeichnet das gehaltene Bild bei Bedarf erneut. `C/screen_viewer_view.rs:248–301` trennt lokale Messung und verzögerte Größenanfrage. **Kein zweiter DPI-Multiplikator.** Rechenbeispiel: Quelle 1920×1080 bei 200 % im 1:1-Modus = 960×540 pt, bei 100 % = 1920×1080 pt vor Beschnitt, jeweils 1920×1080 Bildpixel. `C/screen_tile_grid.rs:31–32,337–368,392–428` hat 160–480 pt Kachelwunsch, Umbruch und vertikalen Bildlauf. `C/screen_toolbar_wrap.rs:113–179,244–261` misst Optionen und begrenzt Popups bereits.

**Shell und Monitorgrenzen.** `DWin/monitors.rs:31–49,104–149` ermittelt Monitoridentität, Fläche und Arbeitsbereich; der Geräteschnittstellenpfad hat Vorrang vor dem GDI-Ersatz. `DWin/surface_window.rs:130–166,221–226` schützt den unteren Z-Index und die Taskleiste. `C/desktop_surface_grid_ui.rs:147–165,311–341` vermeidet doppelten Arbeitsflächenabzug und übergibt das monitorübergreifende Ablegen an die Monitorzuordnung. `W/shell_menus.rs:85,148` → `G/shell_menu/os/windows.rs:75–81,162–202,209–223,292–295`: native Menüs verwenden GetCursorPos und TrackPopupMenu in Bildschirmkoordinaten, keine egui-Skalierung hinzufügen. `native/explorer-command/src/lib.rs:71–112` bietet „In Smart Explorer öffnen“ ohne eigenes Icon oder Tooltip an; kein selbst gezeichneter Menürahmen. `S/drag_drop.rs:56–90,130–151,194–229` trennt interne Punktrechtecke von der Systemübergabe. Der Windows-OLE-Adapter hinter `crate::dragout` liegt außerhalb des Lesebereichs; keine Aussage über seine Drag-Bitmap. Keine belegte Fehlskalierung im untersuchten Menü- oder D3D-Code.

## 4 · Umsetzbare Spezifikation unter P1

### M1 · Gemeinsame Layoutregeln vor Absenkung der Minima

**N – normale Fenster.** Win32-Adapter in `app/os/windows/`, reine Maße und Profilwahl in `app/core/`. `Arbeitsfläche`, `ClientPx`, `Punkte`, `NativeScale`, `Zoom` getrennt übergeben. Erster Schritt: tatsächliche Client- und Rahmenmaße ermitteln. `verfügbarPt = max(1, (rcWork.sizePx − RahmenPx) / pixels_per_point)` je Achse. Startwert = bevorzugte Größe begrenzt auf verfügbarPt, Mindestwert = kleinerer Wert aus Profilminimum und verfügbarPt. Mindestbreite einschließlich Rahmen unter 500 DIP anstreben, für sehr enge Zonen 320-pt-Notprofil statt unbedienbarer Oberfläche. Kein dauerhaftes Maximum am Startmonitor. Windows-Standardtitelleiste mit Maximieren und Win+Z erhalten. [Microsoft: Snap-Zonen und Mindestbreiten](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu).

**Eingebettete Fenster.** G um eine explizite Aufteilung ergänzen, nicht zusätzlich einen zweiten Vollfenster-Scrollbereich einziehen. Nach Messung der tatsächlichen Titel-, Navigations-, Validierungs- und umbrochenen Aktionszeilen: `Körperhöhe = max(1, Innenhöhe − Kopf − Fuß − Abstände)`. F: Fuß vorab reservieren, nur Körper scrollbar. LST: Such- und Sortierkopf bleibt sichtbar, lange Listen virtualisieren, Zeilenaktionen mit der jeweiligen Zeile bewegen. V: Dokument, Bild oder Vergleich bekommt den Rest, eigene Scrollpositionen erhalten. B: passive Meldungen ohne neuen Fokus; bei mehreren Entscheidungen pro Karte die zugehörige Identität direkt an der Aktion belassen. Keine Schaltfläche vom Auslöser trennen. Wenn Kopf plus Fuß nicht passen, zuerst den Kopf kompakt darstellen, Hinweise scrollbar machen und Aktionen in zwei Zeilen anordnen. Notfall unterhalb des Zielbereichs: auch die Aktionsgruppe per Tastatur vollständig erreichbar halten.

**Erwartung:** Die Startmaße aus Abschnitt 2 passen in die tatsächlich verfügbare Fläche. Bei 640×480 sowie 460×320 bleiben die aktiven Entscheidungen und Schließen oder Abbrechen erreichbar. Beim Fernfenster zusätzlich 320×200. Ein erzwungener Reflow überschreibt keine vom Nutzer gewählte Größe.

### M2 · Hauptfenster und Navigation, abhängig von M1

| Breite der Clientfläche | Anordnung ohne Verlust von Funktionen |
|---|---|
| ab 1150 pt | Bestehende Reihenfolge: Tabs, Toolbar mit Breadcrumbs, Filter, Dateiinhalt, Status. Volle Befehle nur bei gemessener Passung. Sidebar und Zusammenfassung bleiben bei ausreichender Mitte nebeneinander. |
| 800–1149 pt | Adressfeld zuerst mindestens 160 pt; sekundäre Befehle in » oder zweite Zeile. Bei Split zuerst Zusammenfassung als einblendbare Fläche, dann Seitenleiste kompakt. |
| 600–799 pt | Navigation und Pfad in einer Zeile, Befehle in einer zweiten. Seitenleiste und Zusammenfassung über unmittelbar sichtbare Umschalter. F6 bei zu schmalen Spalten übereinander. |
| unter 600 pt | Pfadzeile mit Navigation und Bearbeitung, eigene kurze Befehlszeile; Menüs mit Bildschirmgrenzen. Orte, Zusammenfassung und Ergebnisse bedarfsweise als überlagerte, wieder schließbare Bereiche. Split vertikal, beide Zielbereiche und ihre Überschriften bleiben erreichbar. |

Die Tabelle definiert **Zielprofile**; gemessene Schrift-, Symbol- und Scrollleistenbreiten entscheiden vor dem Umschalten. Bestehende Ein-Klick-Aktionen nach Möglichkeit in die zweite Befehlszeile übernehmen, nicht hinter einer neuen Menüebene verstecken. Keine Umschaltung darf eine gespeicherte Präferenz verändern.

- **Tabs / Fokus:** `C/central_tabs.rs:281–345` behält Mittelklick und horizontales Scrollen. Plus sichtbar am Rand, aktiven Tab bei Tastaturwechsel in Sicht bringen. Alt-Tipp B/N/U/O/T/S, Ziffernfolge und direkte Alt-Kombinationen erhalten. Sichtbare Badges nur an sichtbaren Rechtecken, verdeckte Ziele in der Tabübersicht. F1, F2, F3, F4, F5, F6, Strg+L, Strg+F, Strg+Umschalt+F/H/O, Strg+T/W, Strg+Tab, Strg+Umschalt+Tab und Alt+Pfeile nicht umbelegen. Regeln für Eingabefelder und die Textansicht erhalten.
- **Adressleiste und Filter:** `C/shell_toolbar.rs:32–133`, `C/filterbar.rs:6–163`. Langen Pfad von den Enden her darstellen, vollständigen Pfad per Bearbeitung und Kopieren behalten; Backend und Verbindungsidentität nie aus dem Anzeigetext rekonstruieren. Bestehende klappbare Suche mit Aktivindikator, Serverfunktion nur bei unterstützter Quelle, Modus, Erweiterung, Größe und Datumsfelder umbrechen. Bei niedriger Höhe den Filterkörper begrenzen; Fokus öffnet die Leiste wie bisher.
- **Mitte:** `C/central_tabs.rs:46–119,197–238`; `C/table.rs:5–74`; `C/table_scroll.rs:5–13`. Zielbudget je Split-Hälfte mindestens 300 pt, sonst vertikaler Split mit getrennten Filterfeldern und neu berechneten Drop-Rechtecken. Keine Spalte zwangsweise abschalten. Spaltenminima ohne Abstände: Name 140, Pfad 140 falls rekursiv oder detailliert, Größe 60, geändert 100, erstellt 100 falls detailliert, Typ 60, Tiefe 45 falls detailliert; zusammen 360/500/645. Horizontalen Bildlauf, Sortierung, Auswahl, rechteckige Markierung, Tastaturziel und `C/table_accessibility.rs:20–35` erhalten. Für breite Listen freie Fläche dem Namen und Pfad geben.
- **Randbereiche:** `C/sidebar.rs:5–17`, `C/sidebar_locations.rs:5–80`, `C/analytics_core.rs:391–457`: Orte, Verbindungen und Tresore in bestehender Reihenfolge; gekürzte Bezeichnungen vollständig per Fokus und Hover. Nur Darstellung einklappen: Tresorfenster werden über die Seitenleiste angesteuert (`C/settings_ui.rs:172–179`). Diese Aufrufe vorab von deren Sichtbarkeit entkoppeln. Gleiches gilt für Hostschlüssel- und Rechtefenster aus `C/status_errors.rs:55–58`.
- **Ergebnisse / Status:** Nach tatsächlichem Abzug der oberen und unteren Bereiche mindestens Kopf plus vier Dateizeilen je sichtbarer Liste reservieren; Dock maximal Resthöhe nach dieser Reserve. Bei Platzmangel in derselben Ansicht als überlagerte Liste, nicht als neues OS-Fenster. Treffer, Rückgängig, Abbrechen und F4 bleiben. `C/status_errors.rs:146–211` zeigt Einzel- und Gesamtabbruch; bei Platzknappheit kurze Fortschrittszeile plus erreichbare Liste statt unbegrenzter Zeilen. Kritische Fehler nicht nur per Hover zeigen. Keine Transfer-, Sync-, Lösch- oder Hilfeaktion entfernen.

**Erwartung:** In der Größenmatrix bleiben Dateiliste, Suchergebnissteuerung, Abbruch, Tabziel und beide Split-Ziele bedienbar, auch mit aktivem Filter, Zusammenfassung, langen Namen und laufender Übertragung.

### M3 · Menüs, Einstellungen und Dialoginhalt, abhängig von M1

Die Menüs **Neu**, **Verbindung**, **Sync**, **Einstellungen**, **Ansicht** und **»** behalten. Unter » die vorhandenen Gruppen Suchen/Ersetzen/Ansehen, Zwischenablage/Quick Share und Löschen deutlich trennen. Lokale Shell-Aktionen und Windows-Verben nicht duplizieren; Remote-Menü aus demselben Aktionsplan wie heute. Keine neue Bestätigung, kein Wechsel von Verschieben zu Kopieren. Lange Menütexte am tatsächlichen Restplatz messen; bei zu wenig Höhe scrollen, Untermenüs seitlich spiegeln. Aktuelles Element beim Navigieren mit der Tastatur in Sicht bringen.

**Einstellungen:** `C/settings_navigation.rs:5–49`, `C/settings_ui.rs:48–149`, `C/share_pages_ui.rs:13–55`, `C/share_window_ui.rs:17–91`. Exakte Reihenfolge der 14 Ziele: Dieses Gerät, Geräte, Räume, Verbindungen, Sync, Tresore, Laufwerke, Integration, Maskenlisten, Darstellung, Sprachpakete, Updates, Hintergrund, Diagnose und Protokolle. Breit: eine links scrollbare Bereichsliste und rechts ein Inhaltsbereich, sofern mindestens 520 pt für den Inhalt bleiben; sonst kompakte Bereichsauswahl mit sichtbarem Seitennamen. `Storage` als Alt-Einstieg mit seiner bisherigen Darstellung erhalten. Share ist keine zusätzliche Fensterfamilie. Unterbereiche unverändert:

| Bereich | Share-Tabs nach Nummer und Label |
|---|---|
| Dieses Gerät | 8 Dieses Gerät, 2 Freigaben |
| Geräte | 0 Geräte, 6 Anfragen, 7 Befehle, 9 Bildschirm |
| Räume | 1 Räume |
| Verbindungen | 4 Netzwerk einschließlich Quick Share |
| Diagnose und Protokolle | 3 Diagnose, 5 Papierkorb nur bei Verfügbarkeit |

Anfragenzähler und Direkteinstiege auf Kontakt und Raum bewahren. Die ältere Übersicht in `docs/oberflaechen/einstellungen.md:12` ist keine Vorgabe, die 14 Ziele auf fünf zurückzubauen. Sync-Editor und Gegenstück: `C/job_editor_pages.rs:10–36` behält Allgemein, Zeitplan, Vergleich & Versionen, Filter, Übertragung & Befehle in dieser Reihenfolge. Schmale Formulare mit Beschriftung über dem Feld, breite mit gemeinsamer Beschriftungsspalte. Kein Wechsel der Validierung oder Ausführungsrechte. Tab-Reihenfolge pro Dialog: Navigation → Felder → bereits vorhandene Hilfen/Validierungslinks → Haupt- und Nebenaktionen; Fokus zurück zum Auslöser. Bestehende sichere Standardentscheidung bei Ersetzen und Zugriff beibehalten.

**Gestalt:** `C/theme.rs:23–60,81–149` bleibt maßgeblich: Hell/Dunkel/System, 13 pt Text und Tasten, 11,5 pt klein, 18 pt Titel, 12 pt Monospace, 22 pt Bedienelement, 24 pt Tabellenkopf, 20/22 pt Dateizeilen, Abstände 6×3 und Rand 8, dezente Radien. Keine neue Farbwelt. Scharfe Icons durch Rasterung am Zielmaß und Ausrichtung an Pixelkanten; Textbreite messen statt Zeichen abzuzählen. Ziel: lesbarer Fokusrahmen, normaler Text ≥4,5:1, relevante grafische Zustände ≥3:1 nach [WCAG 2.2, 1.4.11](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html). Bezeichnungen ausgeschrieben auf Deutsch, technische Eigennamen erhalten.

**Erwartung:** Alle elf Einstiegsarten – Menü, Sidebar, direkte Seitennavigation, Tab, Kontextmenü, Alt-Tipp, direkte Tastenkombination, Ergebnisliste, Drag-and-drop, Desktopkachel, Fensteraktion – erreichen ihre bisherigen Ziele ohne zusätzliche Freigabe. Entwürfe, Verlauf, Auswahl, Suchergebnisse und laufende Vorgänge bleiben beim Umbau erhalten.

### M4 · Windows-Adapter und Monitorwechsel, abhängig von M1–M3

1. **Startkontext:** Im GUI-Manifest unter `windowsSettings` zusätzlich `dpiAwareness` im Namespace `http://schemas.microsoft.com/SMI/2016/WindowsSettings` mit `PerMonitorV2, PerMonitor` erwägen. `asInvoker`, `uiAccess=false`, Common Controls und Long Paths beibehalten. Vor einer prozessweiten Umstellung alle Startarten derselben EXE abgleichen: Der Desktop-Wächter geht in `DWin/monitors.rs:4–13` von abweichenden Koordinatenräumen aus. Erst dessen Koordinatenvertrag und Vorabmessung anpassen. Nicht nach dem ersten HWND noch einmal den Prozesskontext setzen. [Microsoft: DPI-Vorgabe](https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process).
2. **Position:** Für normales Start- oder Restore-Rechteck Monitor per größter Schnittfläche bzw. nächstem Monitor wählen. Negative Ursprünge zulassen. Fehlendes Ziel → Monitor des Eigentümers, andernfalls nächster verfügbarer Arbeitsbereich. Außenmaße auf diesem Bereich begrenzen, Position je Achse zwischen Arbeitsanfang und Arbeitsende minus Außenmaß halten. Nur korrigieren, wenn das Wiederherstellungsrechteck nicht erreichbar ist; bewusst über mehrere Monitore gezogene laufende Fenster nicht bei jedem Frame zurücksetzen. Maximiert, angedockt und Vollbild von der Normalposition trennen. Keine Position in `dialog_geometry.json` ergänzen. [Microsoft: Monitorwahl und Arbeitsflächen](https://learn.microsoft.com/en-us/windows/win32/gdi/positioning-objects-on-multiple-display-monitors).
3. **Wechsel:** winit verarbeitet [WM_DPICHANGED](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged). Danach aktuellen Faktor, Arbeitsfläche, Zoom und Mindestmaße vergleichen. Genau einmal pro Änderung korrigierte Clientgrenze an das native Fenster senden; keine Rückkopplung durch permanent gesetzte Innenmaße. Win32-Positionen in signierten Pixeln, egui-Geometrie in Punkten. Bei Displaywechsel und Abklemmen nur verlorene Fenster retten. Desktopflächen weiterhin am zugehörigen `rcWork` halten.
4. **Bild und Eingabe:** Bei 200→100→200 % und 125→175→225→250 % Kindrechteck, Swapchain, Aussparungen, Zeiger, Fit, 1:1, Pan, Vollbildausstieg und Raster auf denselben Frame beziehen. Keine Texturen oder Fenster allein wegen identischer Folgemessungen neu erzeugen. Windows-Kontextmenü am Cursor, interne Dateiziele an den neu gemessenen Rechtecken; keine zweite Multiplikation globaler Koordinaten.

**Erwartung:** Start auf negativem X, Abklemmen des zweiten Monitors, Wechsel der Taskleistenfläche sowie Win+Z links und rechts am gemischten Paar führen zu erreichbarer Titelleiste, sichtbaren Aktionen, passender Arbeitsfläche und deckungsgleicher Eingabe. Rahmen- und Bildschirmwerte der tatsächlich ausgelieferten Windows-EXE sind noch nicht gemessen.

### M5 · Gemeinsame spätere Abnahme

Nur bei einer später beauftragten Implementierung: vorhandene Fälle aus `C/gui_design_task_ui.rs:185–224,347–395,406–466` (bisheriger Workspace 900×600 und 1400×900), `C/batches_dialog_task_tests.rs:11–53` (Verkleinerung und Picker), `C/table_scroll.rs:46–85`, `C/quickshare_ui_tests.rs:28,158–210`, `C/share_access_ui_tests.rs:97–159`, `C/screen_direct_layout_tests.rs:12–53` und `C/screen_viewer_view.rs:473` in **einer** gezielten Remote-Suite erweitern. M1: äußerer Rand und klickbare Rechtecke getrennt prüfen. M2: Split, Status, Dock, Tabwechsel und Drop-Ziele. M3: alle Tabnummern, Escape, sichere Standardaktionen, Kontrast, sechs bisher nicht gespeicherte Dialoggrößen und Fehlertexte. M4: physische Minima, Monitortrennung sowie Bild- und Eingabegeometrie. Manuelle Hardwarefälle getrennt als ungeprüft kennzeichnen; keine zusätzliche Freigabe- oder Releasebedingung.


## 5 · Einzelbefunde nach P8

### R1-4-001 · Snap-Zonen und kurze Arbeitsflächen scheitern am Explorer-Minimum

- **Parameter:** P7.1, P7.2
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/lib.rs:148–165` `run_gui` setzt 1400×900 und mindestens 900×600; `native/crates/gui/src/app/core/frame_update.rs:66–79` `update_background` fordert einmal Maximierung an. `native/crates/gui/src/app/core/screen_launch.rs:29–35` `viewport` setzt 640×400 als Mindestmaß für Viewer und Raster.
- **Realer Auslösepfad und Auswirkung:** 1920×1080 bei 150 %, Win+Z, 960×1040 px Zone: verlangt werden für den Explorer mindestens 1350×900 Clientpixel. Die Zone ist 390 px zu schmal. Schon bei 1366×768 und 150 % sind 900 px Mindesthöhe zu viel. Der Viewer belegt mit 960 px Mindestbreite bereits die gesamte Halbzone vor Rahmen.
- **Prüfung auf bestehende Absicherung:** D. Maximierung gilt nur beim Start; der eframe-Startclamp aus Abschnitt 3 reduziert kein späteres Mindestmaß. Die Snap-Auswahl selbst kann erscheinen; das Problem ist das Einpassen, nicht der Aufruf.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** M1 und M2 zusammen einführen, dann N über M4 mit 460×320 bzw. 460×300 aktivieren. Vorhandenes Maximieren und alle Split-, Viewer- und Rasteraktionen erhalten. Die Halbzone muss ohne Übergriff auf das Nachbarfenster passen.

### R1-4-002 · Beim DPI-Wechsel bleibt das physische Mindestmaß des Startmonitors anwendbar

- **Parameter:** P7.1, P7.2
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/lib.rs:148–165` `run_gui`; `native/crates/gui/src/app/core/screen_render_app.rs:10–19,39–60` `update/run_native`; `native/crates/gui/src/app/core/screen_launch.rs:29–35`; `native/crates/gui/src/app/core/family_viewer.rs:16–35`; `native/crates/gui/src/app/core/access_consent_ui.rs:50–63`. [egui-winit 0.29.1](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1656-L1688) setzt `PhysicalSize(ppp × Min)`; [winit speichert diesen Wert](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/window.rs#L237-L245). [WM_GETMINMAXINFO und WM_DPICHANGED](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/windows/event_loop.rs#L2019-L2060) aktualisieren den Faktor, [physische Größen bleiben bei to_physical unverändert](https://github.com/rust-windowing/winit/blob/v0.30.13/dpi/src/lib.rs#L638-L643).
- **Realer Auslösepfad und Auswirkung:** Viewer bei 200 % starten, im Fenstermodus auf 100 % ziehen, auf 960 px verkleinern. Die ursprüngliche Grenze 1280×800 px bleibt statt 640×400 px wirksam. Beim Explorer entsprechen 1800×1200 px auf dem 100-%-Monitor mehr als der Höhe eines 1080p-Displays. Der umgekehrte Weg halbiert die effektive Mindestbreite in Punkten.
- **Prüfung auf bestehende Absicherung:** D. [ScaleFactorChanged](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L250-L265) aktualisiert die Punktdichte, nicht die gesetzte physische Untergrenze. Im geprüften GUI-Pfad wird kein `MinInnerSize` nachgereicht. PMv2 oder korrekt skalierte Bildpixel lösen das nicht.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** M4: bei Änderung von nativer Skala, Zoom oder Arbeitsfläche die logische Grenze für das betroffene HWND erneut anwenden; [ViewportCommand::MinInnerSize](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1298-L1302) rechnet selbst um. Kein Eingriff in Benutzerzoom, Streamparameter oder Vollbildwahl.

### R1-4-003 · Lange Namen erzwingen eine ungekürzte Titelzeile trotz Größenlimit

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/dialogs.rs:6–18` `ui_rename_dialog` übernimmt den Namen; `native/crates/gui/src/app/core/text_view_window.rs:124–141` `assemble` → `native/crates/gui/src/app/core/text_view_ui.rs:34–50` `show`; `native/crates/gui/src/app/core/merge_ui.rs:6–16` `ui_merge` setzt sogar den relativen Pfad ein. [egui TitleBar::new](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/containers/window.rs#L981-L995) misst mit `Extend` und unendlicher Breite, baut daraus `min_rect` und reserviert es mit `advance_cursor_after_rect` vor [der Inhaltsfläche](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/containers/window.rs#L485-L512).
- **Realer Auslösepfad und Auswirkung:** Lokale Textdatei mit 150 „W“ vor der Erweiterung im 900-pt-Client über F3 oder F2 öffnen. Bereits 6 pt pro Buchstabe verbrauchen 900 pt ohne Erweiterung, Aktionstitel und Rahmen. Der Titel passt nicht in den Client; beim zentrierten Umbenennen liegen die äußeren Titelteile jenseits der sichtbaren Breite.
- **Prüfung auf bestehende Absicherung:** D. G und L begrenzen den gewünschten Inhalt. Ein mit eigenem Mindestmaß aufgebauter Titel wird durch vertikalen Bildlauf weder gekürzt noch horizontal erreichbar. Der Befund behauptet keinen Absturz.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Titeltext auf gemessene Breite abzüglich Rahmen und Titelschaltflächen mittig kürzen, Erweiterung bewahren. Volltext im Inhalt auswählbar und zugänglich lassen. Stabile IDs, echte Namen, Pfade, Auswahl und Dateifunktionen bleiben unverändert.

### R1-4-004 · Quick Share: Langer Text verdrängt Senden, PIN und Abbruch

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/quickshare_ui.rs:73` `ui_quickshare_devices` → `native/crates/gui/src/app/core/quickshare_send_dialog.rs:33–60,62–85,115–151,168–226,245–260` `open_quickshare_send_to_peer`, `ui_quickshare_send_dialog`, `render_send_dialog_body`. Nur die Dateiliste hat eine ScrollArea, der mehrzeilige Text hat `desired_rows(4)`, sämtliche Empfänger und der Status folgen vor der Aktionszeile.
- **Realer Auslösepfad und Auswirkung:** Im Modus Text 80 kurze Zeilen einfügen, Clienthöhe 600 pt. Die Textfläche wächst mit den Zeilen. Zielauswahl und Senden liegen hinter dem verfügbaren Bereich. Auch bei einem bereits laufenden Transfer mit ausgegebener PIN drängt ein langer Text die PIN und den Abbruch nach unten.
- **Prüfung auf bestehende Absicherung:** D. [Die vier Zeilen](https://github.com/emilk/egui/blob/0.29.1/crates/egui/src/widgets/text_edit/builder.rs#L482-L488) sind eine Wunschhöhe, kein Maximum. `constrain_to` begrenzt das Fensterrechteck, erzeugt aber keinen Bildlauf. Eine Größenänderung stellt bei 80 Zeilen auf dieser Höhe nicht alle Aktionen her.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** F: Texteditor und Liste in begrenztem Körper, aktiver Empfänger und PIN am Statusfuß, Senden/Abbrechen/Schließen fest. Text, URL, Dateien, Ordner, Gerätewahl und bestehendes Bestätigungsverfahren unangetastet lassen.

### R1-4-005 · Entf erreicht hinter dem Quick-Share-Sendedialog die Explorer-Auswahl

- **Parameter:** P7.3, P1.2
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/shell_commands.rs:170–179` `ui_file_menu` → `native/crates/gui/src/app/core/quickshare_send_dialog.rs:13–30,43–59` `open_quickshare_send_selected` zeigt eine Kopie der Pfade bei fortbestehender Auswahl. `native/crates/gui/src/app/core/frame_update.rs:20–27` `update` → `native/crates/gui/src/app/core/frame_keyboard.rs:31–55,184–220,318–324,458–479` `update_keyboard`, `blocks_explorer_shortcuts` → `native/crates/gui/src/app/core/delete_actions.rs:24–37,113–123,140–169` `trash_selected`, `start_local_recycle`.
- **Realer Auslösepfad und Auswirkung:** Lokale Datei markieren, » → Über Quick Share senden, Menü geschlossen, kein Textfeld fokussiert, keine weiteren Dialoge offen. Im Dateibereich des Dialogs Entf drücken. Bei freiem Löschslot erreicht der Tastendruck die lokale Papierkorbroutine, nicht die Sendeauswahl. Auch Strg+W wird vor dem Dialog an die Tabsteuerung gegeben.
- **Prüfung auf bestehende Absicherung:** D. Der Dialog ist ein gewöhnliches Fenster, kein Vordergrund-Menü. Der Schutz prüft Einstellungen, Popup, Eingabefokus und die explizite Fensterliste, nicht `quickshare.send_dialog.open`. Die endgültige Löschroute hat weiterhin ihre Rückfrage; keine Behauptung unwiederbringlichen Datenverlusts.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Dem aktiven Sendedialog die Tastatur zuordnen und Explorer-Dateibefehle bis zur Fokusrückgabe abfangen; den Windows-Poller weiter vor frühen Rücksprüngen leeren. Kein neuer Prompt, keine Änderung der Lösch- oder Übertragungsregeln.

### R1-4-006 · Zielordnerentscheidung hat bei großen Vorschauen keinen erreichbaren Abschluss

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/transfer_jobs.rs:21–52,63–79` `quick_admission`, `submit_job_for` → `native/crates/gui/src/app/core/folder_conflict_ui.rs:193–225` `requires_preview`, `enqueue`, `ui_folder_conflicts` → ebenda:44–124 `Admission::show`. Nach Quelle, Ziel und Auswahl folgen Beispiele, ausgelassene Pfade und Hinweise vor Übernehmen/Abbrechen.
- **Realer Auslösepfad und Auswirkung:** Ordnerbaum in ein Ziel mit gleichnamigem Ordner kopieren, mit tiefen Quell- und Zielpfaden sowie langen Beispiel- und Auslassungspfaden. Konkrete Platzgrenze: Bei 600 pt Höhe verbrauchen schon 46 umbrochene Textzeilen à mindestens 13 pt nahezu die volle Höhe vor den Bedienelementen. Überschreiten die Texte zusammen mit den Entscheidungszeilen die Clienthöhe, liegen die beiden Abschlussaktionen im zentrierten Fenster außerhalb des verfügbaren Bereichs. Der wartende Auftrag bleibt vorne in der Queue.
- **Prüfung auf bestehende Absicherung:** D. Die Schnellzulassung greift nicht bei einem belegten Ordnernamen. Das direkte Fenster hat weder Inhaltsbildlauf noch Titel-X, nur die zwei unteren Aktionen. Eine Breitenänderung hilft nicht bei ausreichend vielen umbrochenen Pfadzeilen.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** F: Ordnernummer und Quelle/Ziel zuordnen, Beispiele und Auslassungen in den scrollbaren Mittelteil, bestehende Wahl und beide Aktionen an den Fuß. Kein automatisches Zusammenführen, keine Änderung an KeepBoth, Gültigkeitsprüfung, Abbruch oder Queue.

### R1-4-007 · Der Programmkatalog von se Desktop zeigt zwölf Karten ohne Bildlauf

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/desktop_surface_menu_ui.rs:146–148` → `native/crates/gui/src/app/core/share_apps_ui.rs:98–123` `open_surface/surface_windows`; `native/crates/gui/src/app/core/desktop_surface_grid_ui.rs:105–108` und `native/crates/gui/src/app/core/desktop_surface_windows.rs:4–7` treiben das Fenster. `native/crates/gui/src/app/core/share_apps_ui.rs:192–200,300–302` `panel` → `native/crates/gui/src/app/core/share_apps_catalog.rs:41–68,78–115` `show`.
- **Realer Auslösepfad und Auswirkung:** Gerätekachel → Programme auf diesem Gerät, zwölf Katalogeinträge mit geladenen 32-pt-Symbolen. Auf 1366×768 bei 125 % sind vor der Taskleiste 614 pt verfügbar. Zwölf Symbolzeilen plus zwölf eigene App-ID-Aufklappzeilen von schon 20 pt ergeben 624 pt, ohne Gruppenränder, Suchfeld, Navigation und Titel. Die letzten Karten sind unten abgeschnitten.
- **Prüfung auf bestehende Absicherung:** D. Paginierung begrenzt die Zahl auf zwölf, nicht die Höhe. Die Suche kann Einträge isolieren, ersetzt keinen Bildlauf zum Durchsehen. Der scrollende Einstellungsbereich umschließt den separaten Desktop-Aufruf nicht.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** LST: Suchfeld und Seitenwahl fest, Kartenbereich vertikal scrollbar, Starten vor langem Namen schützen. Zwölferseiten, Icon-Budget, Startbelege, Schutz vor Doppelstart und Zielidentität beibehalten.

### R1-4-008 · Lokales Fernfenstermenü passt nicht zur unterstützten Mindesthöhe

- **Parameter:** P7.1, P7.2
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/family_viewer.rs:16–35` `run` erlaubt 320×200. `native/crates/gui/src/app/core/family_viewer_ui.rs:67–106,119–188` `menu` baut ein nicht veränderbares Fenster mit Titel, Verbindungsdaten, Steuerung, Fokus, Größenübernahme, Programmschluss, Aktualisierung, Diagnose und Trennen auf.
- **Realer Auslösepfad und Auswirkung:** Fernfenster ohne Steuerrecht auf 320×200 verkleinern, Menü öffnen. Sieben interaktive Zeilen, Titel, Verbindung und die beiden Hinweise zur fehlenden Berechtigung überschreiten mit Abständen und Rahmen die 200 pt. „Verbindung trennen“ steht an letzter Stelle.
- **Prüfung auf bestehende Absicherung:** D. Der stets erreichbare Menüknopf und Strg+Alt+M öffnen das Menü, scrollen dessen Inhalt aber nicht. Lokale Eingabesperre und Freigabe gedrückter Tasten lösen kein Platzproblem.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** F: im kleinen Client das Menü als begrenzte lokale Fläche aufbauen, Status und Werkzeuge scrollen, Trennen fest. „Programm schließen“ getrennt halten. Weder Steuerungsrecht noch lokale Eingabesperre, Vollbild- oder Fokusregeln ändern.

### R1-4-009 · Ersetzen-Vorschau begrenzt Teillisten, nicht die Entscheidung

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K1 (Hoch)
- **Code-Beleg:** `native/crates/gui/src/app/core/content_search_dialog.rs:351–365,437–447` `ui` nimmt Ersatztext an. `native/crates/gui/src/app/core/content_replace_confirm.rs:86–153` `confirm_lines` übernimmt ihn vollständig; ebenda:189–198 `show`, 281–365 `ui_ready` platzieren Zusammenfassung, Listen und Fuß in einem zentrierten nicht veränderbaren Fenster.
- **Realer Auslösepfad und Auswirkung:** Bei Ersetzung in Inhalten und Namen die Vorschau mit vielen Umbenennungen und übersprungenen Einträgen öffnen, beide Abschnitte ausklappen. Zwei gefüllte 160-pt-Listen, Abschnittsköpfe, mehrzeiliger Pfad, Ersatztext, Reihenfolge, Sicherungstext, Journal und Aktionen beanspruchen zusammen mehr als einen kurzen 600-pt-Client. Ein langer Ersatztext verschärft den Überlauf bereits ohne Listen.
- **Prüfung auf bestehende Absicherung:** D. Beide inneren Bildläufe betreffen nur die jeweiligen Listen. Dem gesamten Fenster fehlt ein Bildlauf. Der Fokus auf Abbrechen ist ein wichtiger Schutz, macht den restlichen Inhalt aber nicht sichtbar.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** F: Vorschautext, Pfade und beide Listen innerhalb eines gemessenen Restbereichs; Ersetzen, Abbrechen und Verlauf außerhalb. Abbrechen behält den Anfangsfokus; Vorschau, Sicherung, Journal und vorhandene Bestätigung unverändert.

### R1-4-010 · Split, Seitenbereiche und Suchdock teilen kein Mindestbudget für die Mitte

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/frame_layout.rs:43–67` `update_layout` vergibt beide Seitenbreiten vor der Mitte. `native/crates/gui/src/app/core/central_tabs.rs:46–77,197–238` `ui_central/ui_pane_search` teilt starr horizontal und clippt; `native/crates/gui/src/app/core/content_search_results_ui.rs:252–288` `show` berechnet die Dockgrenze aus der gesamten Clienthöhe.
- **Realer Auslösepfad und Auswirkung:** Bei 900 pt Breite, 300 pt Seitenleiste und 360 pt Zusammenfassung bleiben vor Rändern (900−300−360−9)/2 = 115,5 pt je Bereich. Darin stehen „Suche“, Feld mit Wunschminimum 60, Modus und bei aktivem Filter × in einer Zeile. Zugleich darf das Suchdock bei 600 pt Höhe 480 beanspruchen, obwohl Tabs, Toolbar, Filter und Status bereits Platz verbrauchen.
- **Prüfung auf bestehende Absicherung:** D. Die Tabelle hat eigenen horizontalen Bildlauf (`native/crates/gui/src/app/core/table_scroll.rs:5–13`), ihre Filterzeile liegt davor. Das Clipping schützt die Nachbarspalte, stellt aber weder die Bedienbreite noch eine garantierte Zahl sichtbarer Dateizeilen her. `native/crates/gui/src/app/core/shell_toolbar.rs:32–65` `ui_toolbar` misst den Pfad mit Untergrenze 60; `native/crates/gui/src/app/core/shell_commands.rs:5–26,63–85` verlegt unter 1150 pt nur „Share-Server“ nach ». Allein das Explorer-Minimum abzusenken würde den Platz für die verbleibenden sieben Befehle nicht sichern.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** M2: Restfläche gemeinsam vergeben, Zusammenfassung temporär als Fläche, Split bei Bedarf übereinander. Spalten, beide Filter, aktive Seite, Sync-Kontextmenü und Drop-Ziele beibehalten; keine Präferenz zurückschreiben.

### R1-4-011 · Sechs Aufrufschlüssel werden von der Größenablage verworfen

- **Parameter:** P7.1, P1.1
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/dialog_geometry.rs:38–44,98–110` `DialogWindow::show` → `native/crates/gui/src/app/os/shared/dialog_geometry_store.rs:44–55,65–68,93–119,121–174` `load/save/merge_save/KEYS`. Nicht gelistet: `content_search.dialog` (`native/crates/gui/src/app/core/content_search_dialog.rs:221,312`), `mount_recovery` und `mount_discard` (`native/crates/gui/src/app/core/mount_recovery_ui.rs:30,130`), `sync_partner_editor` (`native/crates/gui/src/app/core/sync_partner_editor.rs:155`), `sync_partner_review` (`native/crates/gui/src/app/core/sync_partners_ui.rs:248`), `sync_exit_gate.rdp` (`native/crates/gui/src/app/os/shared/sync_exit_gate.rs:168`).
- **Realer Auslösepfad und Auswirkung:** „In Dateien suchen“ per Maus vergrößern, loslassen, Programm schließen und neu starten. Die neue Größe wird nicht gespeichert, das Fenster startet wieder bei 560×500 vor Begrenzung. Dieselbe Schlüsselprüfung betrifft die fünf genannten Fenster.
- **Prüfung auf bestehende Absicherung:** D. egui-Sitzungsspeicher kann den Fehler im laufenden Prozess verdecken. `save` kehrt vor dem Schreiben zurück, beim Laden werden fremde Schlüssel herausgefiltert. Alle neun Picker-Schlüssel sind dagegen registriert.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Die sechs konstanten Schlüssel ergänzen und mit den Aufrufern über einen statischen Katalog verbinden. Version 1, Größenvalidierung, privater Dateizugriff, Sperre und atomare Zusammenführung beibehalten; keine Pfade oder Gerätetitel speichern.

### R1-4-012 · Editoren bestimmen Körperhöhe aus dem Client, nicht aus dem Dialog

- **Parameter:** P7.1, P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/job_editor_ui.rs:39–92` `ui_job_editor` verwendet max(180, Clienthöhe−200), `native/crates/gui/src/app/core/sync_partner_editor.rs:155–185` `show` max(160, Clienthöhe−230). `native/crates/gui/src/app/core/dialog_geometry.rs:19–25` schaltet Außenbildlauf ein. `native/crates/gui/src/app/core/share_access_dialog_ui.rs:395–435` und `native/crates/gui/src/app/core/share_access_room_ui.rs:121–160` `show` hängen Aktionen ebenfalls hinter den Inhalt.
- **Realer Auslösepfad und Auswirkung:** Bei 900 pt Clienthöhe und auf 300 pt verkleinertem Editor betragen die inneren Obergrenzen weiterhin 700 und 670 pt. Auf einer langen Optionsseite folgen Validierungsfehler, Beschäftigt-Hinweis und Speichern/Abbrechen erst nach dem inneren Bereich. Im Raumdialog schiebt eine lange Mitgliederliste die Entscheidung nach unten.
- **Prüfung auf bestehende Absicherung:** D. Gesamtbildlauf macht den Fuß grundsätzlich erreichbar, aber nicht ortsfest. Die Zugriffsprüfhilfe `native/crates/gui/src/app/core/share_access_ui_tests.rs:97–159` scrollt gezielt. Der Picker berechnet eine bessere Reserve; diese wird hier nicht verwendet.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** M1-F auf beide Editoren und die Rechteformulare anwenden, Hinweise separat scrollbar. Fünf Seiten, Sprung zum Fehler, Regeln zu laufenden Jobs, Revisionskontrolle und genaue Berechtigungswirkung erhalten.

### R1-4-013 · Escape schließt die Einstellungen hinter dem geöffneten Verbindungsdialog

- **Parameter:** P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/settings_ui.rs:96–107` `ui_settings` setzt `show_connect`. `native/crates/gui/src/app/core/frame_update.rs:25–26` `update` ruft vor dem Layout `native/crates/gui/src/app/core/frame_keyboard.rs:31–55` `update_keyboard` auf. Die Abfrage auf `settings.open` konsumiert Escape vor Dialog- und Popup-Prüfung. `native/crates/gui/src/app/core/frame_layout.rs:69–71,94–96` rendert die beiden Zustände getrennt.
- **Realer Auslösepfad und Auswirkung:** Einstellungen → Verbindungen → Gespeicherte Verbindung hinzufügen → Escape. Die Einstellungsseite verschwindet, während „Neue Verbindung“ weiterhin offen ist. Der Rückweg entspricht nicht der sichtbaren Dialogreihenfolge.
- **Prüfung auf bestehende Absicherung:** D. `blocks_explorer_shortcuts` kennt `show_connect`, wird aber erst nach dem Rücksprung für Einstellungen erreicht. `native/crates/gui/src/app/core/connect_dialog_ui.rs:40–64,239–277` `ui_connect_dialog` setzt seinen eigenen Schließzustand.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Zuerst das oberste aktive Popup oder Kind bedienen, danach den sichtbaren Elternbereich. Nur vorhandene Abbruchpfade verwenden, Fokus an Auslöser zurückgeben. Kein Verbindungsversuch, kein Speichern und kein neuer Dialog durch Escape.

### R1-4-014 · Quick Share setzt „Schließen“ im selben Frame zurück

- **Parameter:** P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/quickshare_send_dialog.rs:43–59` `ui_quickshare_send_dialog` kopiert `send_dialog.open` nach `open`, führt `render_send_dialog_body` aus und schreibt `open` zurück. Die Fußaktion in Zeilen 249–260 setzt nur das Feld am Objekt auf false.
- **Realer Auslösepfad und Auswirkung:** Bei geöffnetem Sendedialog „Schließen“ im Fuß anklicken. Die lokale Kopie bleibt true und ersetzt das soeben gesetzte false. Das Fenster erscheint im nächsten Frame wieder.
- **Prüfung auf bestehende Absicherung:** D. Das Titel-X mutiert die lokale Variable direkt und funktioniert; der Dialog ist nicht vollständig blockiert. `native/crates/gui/src/app/core/content_search_dialog.rs:310–317` `show` verbindet bereits beide Quellen korrekt.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Schließabsichten wie beim Suchdialog zusammenführen oder einen gemeinsamen Rückgabewert verwenden. Titel-X und Fuß schließen genau einmal; das Schließen beendet keine laufende Übertragung.

### R1-4-015 · Windows-Drop-Hinweis verspricht nicht unterstütztes Verschieben auf Remote-Ziele

- **Parameter:** P7.3, P1.1
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/frame_layout.rs:134–141` → `native/crates/gui/src/app/core/shell_toolbar.rs:6–29` `ui_drop_overlay`: jede vorhandene Zielangabe trägt „Umschalt = verschieben“. `native/crates/gui/src/app/os/shared/drag_drop.rs:9–16,22–51` `drop_target/handle_os_drop` akzeptiert auch Remote-Ordner. `native/crates/gui/src/app/core/transfer_jobs.rs:119–132` `submit_paste` → `native/crates/gui/src/app/core/transfer_route.rs:127–142,254–267` `paste_job/build_job` verweigert Remote-Move.
- **Realer Auslösepfad und Auswirkung:** Windows-Explorer-Datei über einen geöffneten SFTP-Ordner ziehen. Der Hinweis bietet Verschieben an. Ablegen mit Umschalt führt zur Fehlermeldung. Bei identischen Pfaden auf zwei Verbindungen zeigt die Einblendung nur den Pfad ohne Remote-Bezeichnung.
- **Prüfung auf bestehende Absicherung:** D. Die Transfergrenze schützt korrekt vor dem unzulässigen Move. Die Anzeige liest nur den Wurzelpfad, nicht die Zielart aus `current_place` und `tab_place`. Keine Behauptung einer fehlerhaften Ausführung.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Den Hinweis aus Zieltyp, Verbindungslabel und Pfad ableiten. Nur lokal Umschalt zum Verschieben anbieten; bei Remote die Beschränkung klar benennen. Keine Rechteerweiterung, kein stilles Kopieren anstelle eines verweigerten Moves.

### R1-4-016 · Roter Fehlertext unterschreitet im hellen Modus den AA-Kontrast

- **Parameter:** P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/share_tcp_ui.rs:27–36,156–206,231–242,333–365` `device/panel/run`: Fehler einer Weiterleitung werden als `Color32::RED` ausgegeben. Dieselbe feste Farbe in `native/crates/gui/src/app/core/share_apps_ui.rs:251–254` `panel` sowie `native/crates/gui/src/app/core/share_rdp_ui.rs:148,175`. `native/crates/gui/src/app/core/theme.rs:42–56,81–90,102–109` `Palette::new/style` setzt Weiß als helle Fensterfläche und 13 pt als normalen Text.
- **Realer Auslösepfad und Auswirkung:** Im hellen Modus bei nicht zustande gekommener TCP-Weiterleitung erscheint #FF0000. Rechnerisch beträgt der Kontrast auf #FFFFFF 1,05/(0,2126+0,05) ≈ 4,00:1. Auf dem hellgrauen Panel ist er niedriger. Für normalen Text verlangt der Projektmaßstab [WCAG 2.2, 1.4.3](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) mindestens 4,5:1.
- **Prüfung auf bestehende Absicherung:** D. Die Palette enthält `danger` für beide Modi; explizites Rot umgeht es. Kein pauschales Kontrasturteil über alle Elemente oder inaktive Schaltflächen.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** `theme::danger(ui)` statt festem Rot an den Fehlerausgaben einsetzen; Fehlertext und Statussymbol beibehalten. Zustand und Ursache bleiben auch ohne Farbe lesbar. Keine Änderung der Fehlerbehandlung.

### R1-4-017 · Alt+9 und die Beschriftung des neunten Tabs bezeichnen verschiedene Ziele

- **Parameter:** P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/central_tabs.rs:293–306` `ui_tabbar` bewirbt Alt+9 für Tab neun; `native/crates/gui/src/app/core/frame_keyboard.rs:163–182,419–429` `update_keyboard` berechnet bei 9 den letzten Tab. `native/crates/gui/src/app/core/omni_accel.rs:78–99` `accel_all/exec_accel` verwendet beim Alt-Tipp den tatsächlichen Index 8. `native/crates/gui/src/app/core/dialogs.rs:248–257` `ui_help_dialog` beschreibt das direkte Kürzel.
- **Realer Auslösepfad und Auswirkung:** Zehn Tabs öffnen. Tooltip an Tab neun lesen, dann Alt+9 gleichzeitig drücken: aktiv wird Tab zehn. Alt tippen, loslassen und 9 wählen benennt im Overlay Tab neun. Die identische Ziffer hat zwei Bedienwege.
- **Prüfung auf bestehende Absicherung:** D. Die Hilfe benennt das letzte Ziel korrekt, gleicht den widersprüchlichen Tooltip jedoch nicht aus. `switch_tab` in `native/crates/gui/src/app/core/prefs_tabs.rs:215–241` wechselt das Ziel ohne Sichtscrollen der horizontalen Kopfzeile.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Beide bestehenden Tastensequenzen behalten. Direktkürzel Alt+9 nur am letzten Tab anzeigen; Tippfolge „Alt, dann 9“ separat benennen. Beim Wechsel den aktiven Tab sichtbar scrollen, ohne Reihenfolge oder Nummerierung zu ändern.

### R1-4-018 · „Share-Server verbinden“ signalisiert eine Verbindung, öffnet aber die zuletzt adressierte Share-Seite

- **Parameter:** P7.3
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/app/core/menus_sync.rs:23–40` `ui_menu_connect` setzt nur `show_share`. `native/crates/gui/src/app/core/shell_commands.rs:63–80` `ui_commandbar` verwendet dieses Flag als Auswahlzustand. `native/crates/gui/src/app/core/frame_layout.rs:119–121` → `native/crates/gui/src/app/core/share_window_ui.rs:4–11,94–115` `ui_share/ui_share_top` ordnet die aktuelle Nummer einer Einstellungsseite zu, löscht das Flag und verbindet erst über die gesonderte Aktion.
- **Realer Auslösepfad und Auswirkung:** Nach Ansicht der Raumseite Einstellungen schließen und Verbindung → Share-Server verbinden wählen. Es öffnet sich die Bereichsseite Räume. Der Menüeintrag startet keine Verbindung. Die sichtbare Auswahl des Toolbar-Ziels erlischt trotz geöffneter Seite.
- **Prüfung auf bestehende Absicherung:** D. Der tatsächliche Befehl „Verbinden“ existiert. Die Weiterleitung ist für Alt-Einstiege erforderlich; beanstandet werden Beschriftung und Zustandsanzeige, nicht die fehlende automatische Verbindung.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Einstieg als „Geräte & Freigaben öffnen …“ benennen, echte Verbindungsaktion weiterhin getrennt. Auswahl aus offenem Ziel und Seite ableiten oder einen reinen Aktionsbutton verwenden. Niemals aus einem Navigationsklick einen Netzwerkstart machen.

### R1-4-019 · Mitgliederfläche auf se Desktop wächst über den Arbeitsbereich hinaus

- **Parameter:** P7.1, P7.2
- **Schweregrad:** K2 (Mittel)
- **Code-Beleg:** `native/crates/gui/src/desktop/core/tiles.rs:313,333–345` `project` bildet die Mitgliederliste ab. `native/crates/gui/src/app/core/desktop_surface_menu_ui.rs:210–214` `room_menu` → `native/crates/gui/src/app/core/desktop_surface_grid_ui.rs:33,344–395` `room_flyout`; `native/crates/gui/src/app/core/desktop_surface_tile_ui.rs:14` `CELL` = 104×108. Es werden höchstens vier Spalten geplant und alle Mitglieder ohne Höhenlimit ausgegeben.
- **Realer Auslösepfad und Auswirkung:** Für eine Liste mit 21 Mitgliedern ergeben selbst vier vollständige Spalten sechs Zeilen, also mindestens 648 pt vor Überschrift, Rand und Abständen. Das übersteigt bei 1366×768 mit 125 % schon die gesamte logische Monitorhöhe. Die letzten Gerätekacheln sind im Flyout nicht erreichbar.
- **Prüfung auf bestehende Absicherung:** D. Die Monitor-Arbeitsfläche begrenzt das Desktopfenster, nicht die Höhe dieser eigenen Area. Eine Raumseite bleibt erreichbar, ersetzt aber die fehlende Navigation in der Kachelansicht. Die konkrete Mitgliederzahl eines installierten Profils ist unbekannt; der geprüfte Projektionspfad kürzt die Liste nicht.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Freien Platz rechts/links und oben/unten vom Anker wählen, Spalten mit Abständen messen, Mitgliederliste in der Resthöhe scrollen. Kachelidentität, Auswahl, Doppelklick, Gerätemenü und gespeichertes Raster nicht ändern.

### R1-4-020 · Uneinheitliche Bezeichnungen in Windows-Menüs und Hilfe

- **Parameter:** P7.3
- **Schweregrad:** K3 (Niedrig)
- **Code-Beleg:** `native/crates/gui/src/app/os/windows/shell_menus.rs:120–153` `show_background_menu` zeigt „Einfuegen“ und „Alles auswaehlen (Ctrl+A)“. `native/crates/gui/src/app/core/shell_commands.rs:112–136,151–164` `ui_file_menu` zeigt „Einfügen“ mit Ctrl; `native/crates/gui/src/app/core/family_viewer_ui.rs:67–95` `menu` verwendet „Strg+Alt+M“. `native/crates/gui/src/app/core/frame_keyboard.rs:141–154` kennt die Ersetzungssuche, `native/crates/gui/src/app/core/dialogs.rs:236–245` `ui_help_dialog` führt Strg+Umschalt+H in dieser Gruppe nicht auf.
- **Realer Auslösepfad und Auswirkung:** Im lokalen Ordner das Hintergrundmenü mit dem Menü » vergleichen, danach F1 aufrufen. Dieselbe Aktion hat zwei Schreibweisen und das Kürzel für „In Dateien ersetzen“ ist über das Hilfekapitel nicht auffindbar.
- **Prüfung auf bestehende Absicherung:** D. `native/crates/gui/src/shell_menu/os/windows.rs:69–72,134–153` `to_wide/insert_own_items` verwendet UTF-16. Die Ersatzschreibweise ist für diesen Codepfad nicht nötig. Das Ersetzen-Kürzel funktioniert unabhängig vom Hilfetext.
- **Rückwärtskompatibler Lösungsvorschlag und Null-Regressions-Nachweis:** Deutsche Anzeigeformen Einfügen, Alles auswählen, Strg, Umschalt, Entf sowie „…“ aus einer gemeinsamen Beschriftung ableiten. Strg+Umschalt+H in F1 ergänzen. Menü-IDs, technische Befehlsnamen, Tastenzuordnungen und Zielaktionen bleiben identisch.
