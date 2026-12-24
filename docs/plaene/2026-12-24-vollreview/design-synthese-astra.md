# D-SYN · Smart Explorer: eine Bedienlogik für Windows, Linux und Android

**Verbindlicher Entwurf für den Vollreview · 24.12.2026 · Quellbasis `45209f42` (Review-Stand `v0.5.231`).** Kein Umsetzungs-, Laufzeit- oder Veröffentlichungsnachweis. Ziel ist eine erreichbare Oberfläche auf kleiner Fläche, ohne Wechsel von Ort, Berechtigung, Auswahl, Auftrag oder Sicherheitszustand durch die Darstellung.

**Umfang:** 20 Windows- + 29 Linux- + 29 Android-Meldungen. V1-456 bündelt 33 Desktop-Meldungen in 15 Cluster; 16 bleiben einzeln. Ergebnis: **31 Desktop- und 29 Android-Arbeitspunkte**. Die fünf Ergänzungen aus d.4 sind Teil bestehender Punkte. K0: `R1-6-001`. Einzige Abstufung: `R1-4-017` auf K3, nicht gestrichen. Die beiden Desktop-Berichte beschreiben dieselbe Anwendung: auch `R1-4-003/015` und `R1-5-001/013/019/023/029` auf **beiden** Systemen umsetzen; `R1-4-020` kombiniert gemeinsame Texte mit Windows-Menüeinträgen.

**Leseschlüssel für alle Pfade:** Präfix inklusive Schrägstrich durch die folgende Wurzel ersetzen; ohne Präfix gilt die Repository-Wurzel. `+` vor einem Pfad bezeichnet ein geplantes Neumodul, nicht eine bereits angelegte Datei.

| Präfix | Wurzel |
|---|---|
| `G/` | `native/crates/gui/src/` |
| `C/` | `native/crates/gui/src/app/core/` |
| `A/` | `native/crates/gui/src/app/os/` |
| `D/` | `native/crates/gui/src/desktop/` |
| `K/` | `android/app/src/main/java/app/smartexplorer/android/` |
| `U/` | `android/app/src/main/java/app/smartexplorer/android/ui/` |
| `L/` | `android/app/src/main/java/app/smartexplorer/android/launcher/` |
| `R/` | `android/app/src/main/res/` |

## 1. Visueller Erhaltungsvertrag und semantische Tokens

### Desktop

`C/theme.rs` **unverändert**: System/Hell/Dunkel, Fläche, Panel, subtile Hinterlegung, Auswahl und Akzent bleiben erhalten. Fließtext/Taste 13 pt, Kleintext 11,5 pt, Titel 18 pt, Monospace 12 pt; Zielhöhe 22 pt, Tabellenkopf 24 pt, Dateizeilen 20/22 pt, Abstand 6×3 pt, Fensterrand 8 pt, Radius 2 pt. Bestehende proportionale Schrift mit Hack-Fallback; keine verkleinerte Schrift als Ausweg. Pixelkanten am endgültigen Faktor ausrichten; Fokus über Akzentkontur, nicht allein über Füllfarbe. Fehler immer mit Ursache im Text, vorhandene Symbole und Handlungen behalten.

**DUP-12:** Die Angabe „7 Stellen“ beschreibt **sieben Dateien mit zehn Aufrufen**. Alle nutzen künftig `theme::danger(ui)` aus der tatsächlich aktiven Palette, keine neue RGB-Konstante und kein pauschal roter Status. Fundstellen in `C/`: `share_apps_ui.rs:253`, `share_rdp_ui.rs:148,175`, `share_tcp_ui.rs:206,276` sowie `family_picker.rs:112`, `login_viewer.rs:231`, `share_rdp_this_device.rs:134`, `share_rdp_sessions.rs:34,73`. Kein Abschwächen durch Alpha oder Vererbung aus einer deaktivierten Aktionszeile; bei Bildhintergrund eine deckende Fläche der Palette unterlegen.

| Modus · Fehlertext | surface | panel | subtle | selection |
|---|---|---|---|---|
| Hell · `#AD2632` | `#FFFFFF` 6,77:1 | `#F5F5F5` 6,21:1 | `#EDEDED` 5,79:1 | `#D3E4F5` 5,22:1 |
| Dunkel · `#FF9A9E` | `#1B1B1B` 8,50:1 | `#202020` 8,04:1 | `#282828` 7,28:1 | `#28415A` 5,20:1 |

### Android und Launcher

`U/theme/Theme.kt` unverändert: `AppPrefs.theme` wählt System/Hell/Dunkel, ab API 31 Dynamic Color, API 30 bisheriges Blau (Primärfarbe hell `#1F5FAD`, dunkel `#A7C8FF`). Der Prozess `:launcher` behält sein eigenes `L/theme/LauncherTheme.kt` mit Systemmodus, dynamischem bzw. festem Material-Schema. Kein Laden von AppPrefs im Launcher, keine Änderung des Wallpapers. Typografie in sp, Mindestmaße in dp, echte Schriftmessung einschließlich nichtlinearer Skalierung.

**Tokenpaar `indicatorSurface/indicatorInk` nur für die Seitenanzeige:** deckendes `surface/onSurface` des Launcher-Schemas verwenden, sofern nach Umrechnung auf sRGB beide deckend sind und ≥4,5:1 erreichen. Sonst lokal exakt die folgenden deckenden Paare aus den bestehenden blauen Containerfarben einsetzen. Keine zusätzliche Tonwertanhebung, Alpha-Absenkung inaktiver Punkte oder Weiß-auf-Wallpaper-Schrift. Kontrast auch unter einer Interaktionsschicht einhalten; andernfalls Fokus und Druck durch Innenkontur anzeigen.

| Ersatzpaar | Fläche | Schrift „Alle Apps“, aktiver Punkt und Ring inaktiver Punkte | Kontrast |
|---|---|---|---|
| Hell | `#D5E3FF` | `#001B3C` | 13,31:1 |
| Dunkel | `#004788` | `#D5E3FF` | 7,20:1 |

Rechnung für beide Tabellen: Kanal `c = Byte/255`, linear `c/12,92` bis 0,04045, sonst `((c+0,055)/1,055)^2,4`. Luminanz `L = 0,2126 R + 0,7152 G + 0,0722 B` nach Linearisierung; `(Lhell+0,05)/(Ldunkel+0,05)`. Nur die Anzeige ist gerundet. Maßstab: [WCAG 2.2, Kontrast](https://www.w3.org/TR/WCAG22/#contrast-minimum) und [Nicht-Text-Kontrast](https://www.w3.org/TR/WCAG22/#non-text-contrast), normaler Text ≥4,5:1, notwendige grafische Zustände ≥3:1. Die Seitenanzeige erfüllt für beide Arten ≥4,5:1. Dynamische Laufzeitfarben sind unbekannt; die Tabellen sind Berechnungen, keine Messungen.

## 2. Verbindliche Entscheidungen

### 2.1 Navigation und Wortlaut

| Bezug | Festlegung |
|---|---|
| DUP-14 · R1-4-018 / R1-5-027 | Überall derselbe **Aktionsbutton „Share öffnen …“**: Toolbar, Überlauf, Verbindung-Menü, Startkachel. Kein Auswahlzustand. Zielzeile bzw. Tooltip und zugängliche Beschreibung: „Einstellungen → {Bereich} → {Unterseite}“. Der vorhandene Wert `share_tab` bestimmt das Ziel, nicht pauschal Tab 8. Nur Öffnungsabsicht setzen, nie toggeln. Ist das Ziel offen, dorthin fokussieren; kein erneuter Unterseiten-Klick, kein Zurück, kein Verbindungsversuch. „Share-Server“ bleibt Name des tatsächlichen Serverfelds und Suchalias der Navigation. Aktive Markierung nur im geöffneten Ziel. Anfragenzahl am Bereich Geräte und am Tab Anfragen; der direkte Sprung auf 6 bleibt separat. |
| R1-4-020 | Windows-Hintergrundmenü in vorhandener ID-Reihenfolge: „Einfügen“, „Neuer Ordner (Strg+Umschalt+N)“, „Alles auswählen (Strg+A)“, „Aktualisieren (F5)“, „In Dateien suchen… (Strg+Umschalt+F)“. In eigenen Menüs, Tooltips und F1: „Strg“, „Umschalt“, „Eingabe“, „Entf“, „Bild ↑/↓“, „Pos1/Ende“, „Esc“, „Alt“, „Tab“, dreifache Punkte als „…“. F1 unter „Suche in Dateien und Ansicht“ direkt nach der Suche: **„Strg+Umschalt+H — In Dateien ersetzen“**. „Fenstermenü · Strg+Alt+M“ bleibt. Keine Übersetzung fremder Shell-Verben oder technischer IDs. |
| R1-5-029 | Menüzeile **„Zwei Bereiche   F6“** bleibt Umschalter. Alt-Tipp zeigt **„S · Zwei Bereiche“** mit zugänglicher Aktion „Zwei Bereiche einschalten“ bzw. „Zwei Bereiche ausschalten“. Am sichtbaren Split-Eintrag, sonst in einem eigenen Hinweisfeld unmittelbar unter „Ansicht“ bzw. „»“, nicht als einzelnes S auf der Menüfläche. `Alt, dann S` toggelt Split genau einmal, öffnet kein Menü. Klick auf „Ansicht“ öffnet weiterhin das Menü. |
| DUP-13 | Direkte Kombination `Alt+1` bis `Alt+8` für vorhandene Positionen, **„Alt+9 — letzter Tab“** ausschließlich am letzten. Tippfolge am neunten: **„Alt, dann 9 — Tab 9“**. Bei genau neun Tabs beide Hinweise an Tab 9; bei weniger als neun keine Tippfolge 9. Bei mehr als neun kein Alt+9-Hinweis an Tab 9. F1 unterscheidet „Alt+1 bis Alt+8 — Tab 1 bis 8“, „Alt+9 — letzter Tab“, „Alt, dann 1 bis 9 — Tab 1 bis 9“. |
| R1-6-016 | „Alle Apps“, Klickbeschreibung „Alle Apps öffnen“, Ansage „Seite {i} von {n}“, `i` ab 1. Aktiver Punkt 8 dp voll, inaktive 6 dp als Ring mit 2 dp Strich, Abstand 8 dp. `n=1` ohne Punkte, Ansage bleibt. Details zu Platz und Wechsel in G-AND-6. |
| R1-6-026 | Widget **immer in zwei Textblöcken untereinander**, unabhängig von einem Host-Breakpoint: zuerst vollständiger Gerätename, darunter unveränderter Statustext. Punkt dekorativ. Zugänglicher Zeilenname „{Name}, {Status}“. Kein Ersatz des Namens durch „Online“, keine Ausgabe von Routingtoken. |
| R1-6-029 | Ohne Server exakt **„Kein Share-Server – nur LAN (Einstellungen → Dieses Gerät → Share-Server)“**, sonst „Share-Server: {Server}“. „Gespeicherte Verbindungen“ mit Unterzeile **„SFTP, FTP/FTPS, SMB, WebDAV und Google Drive verwalten“**. Deutscher UI-Begriff stets **„Direkt-Code“**, Genitiv „Direkt-Codes“; „Direkt-Code kopieren“, „Direkt-Code hinzufügen“, „Direkt-Code erneuern?“, „Direkt-Code des Zielgeräts“. Technische Werte, Eingabesyntax und Kopierinhalt unverändert. |
| DUP-12 | Farbe und zehn Zielaufrufe gemäß Abschnitt 1. Keine Änderung der Fehlerbehandlung. |

**Desktop-Ziele in unveränderter Reihenfolge:** Dieses Gerät (8 Dieses Gerät, 2 Freigaben), Geräte (0 Geräte, 6 Anfragen, 7 Befehle, 9 Bildschirm), Räume (1 Räume), Verbindungen (4 Netzwerk einschließlich Quick Share), Sync, Tresore, Laufwerke, Integration, Maskenlisten, Darstellung, Sprachpakete, Updates, Hintergrund, Diagnose und Protokolle (3 Diagnose, 5 Papierkorb nur bei Verfügbarkeit). `Storage` bleibt Alias für Diagnose. `for_share_tab`, `canonical` und `default_share_tab` bleiben maßgeblich; ist 5 nicht darstellbar, im aktuellen Aufruf Diagnose zeigen, keinen neuen Wert speichern. Kontakt-, Raum-, CLI- und Ereigniseinstiege behalten Vorrang vor der generischen Öffnungsabsicht. Android behält seine eigenen zwölf `SettingsArea`-Werte; die 14 Desktop-Bereiche nicht auf Android kopieren.

### 2.2 Neun P1-Schranken (V1-456 d.5)

Diese Schranken gelten für **jedes** Paket. Ein Verstoß verwirft den Entwurf der betreffenden Änderung. Weder neuer Nutzerdialog noch neue Bestätigung, Berechtigungsabfrage, Ersteinrichtung oder Verbindungsaufnahme durch bloße Navigation. Bestehende Sicherheitsentscheidungen nicht entfernen. Keine neuen Abhängigkeiten, Dateiformate, Protokolle, Netzwerkziele, Dienste oder Updatebedingungen. P1.1–P1.4 der Charta einschließlich Altbeständen, Automatik, Handoff und Rollback gelten unverändert.

| Nr. | Grenze | Nachweis in der späteren gemeinsamen Abnahme |
|---|---|---|
| S1 | Windows-Wächter und DPI als Einheit. Hier **keine Manifeständerung**; Begründung G-DESK-6. | DPI-Wechsel bei gleicher Auflösung erreicht das Fenster; unveränderte Wächterlogik für C1.2. |
| S2 | `dialog_geometry.json` v1 ausschließlich mit registrierten konstanten Schlüsseln und Größenpaaren. | Altdaten einschließlich `share_window_ui.0` erhalten; Clamp, Inhalt und Fokus schreiben nichts. |
| S3 | Benutzerwunsch ≠ temporäre Projektion. Tresor-Feed, Sperrereignisse, Hostschlüssel- und Rechtefenster laufen unabhängig vom Panel. | Vor/nach Größenwechsel `ui_state`, `show_summary`, Split, Breiten, Filter und Entwürfe identisch; je Fenster genau eine Auswertung pro Pass. |
| S4 | `DesktopLayout` bleibt die fachliche Zellbelegung. | Keine Layoutoperation für Größenänderung oder Blättern; explizites Verschieben, Anordnen und reguläre Übernahme bei Monitorverlust bleiben. |
| S5 | Backend, Verbindung und Literalpfad sind unteilbar. | Kein Remote-Pfad in lokaler Shell, kein stilles Move→Copy, Windows-Lokalausgabe bleibt nativ. |
| S6 | Tabnummern, Bereiche, beide Alt-Sequenzen und alle Direktziele erhalten. | Gleiche Ziel-IDs; null Dial-, Trust-, Grant- oder Speichervorgänge beim Öffnen einer Navigationsseite. |
| S7 | X11-`WM_CLASS` inklusive Instanz erhalten, Wayland-`app_id` nur fürs Hauptfenster anpassen. | Vorher/nachher dieselben X11-Werte; kein erfundener `StartupWMClass`-Wert. |
| S8 | Android-Fensterschutz aus sichtbarem Inhalt, nicht Fokus, pro Fenster gezählt. | Zwei Panes und unabhängige Overlays: kein sichtbarer Tresorinhalt ohne Schutz, keine bleibende Sperre lokaler Ansichten. |
| S9 | Android-Identitäten, Navigation und sichere Vorbelegungen erhalten. | Alt-Intents, Preferences und Layout lesbar; Auswahlabbrüche ohne Mutation oder Folgeaktion. |

**S9 im Einzelnen:** `AppPrefs`-Schlüssel, `MoreRequests` und `MainTab.Share` (sichtbar „Einstellungen“) bleiben. Hauptziele Dateien → Sync → Einstellungen → Mehr. `AppNav` behält `openLocation`, `selectTab`, `showTransfers`, `openJobConflicts` einschließlich `vault:`, `showShareRequests`, `showUpdate`, `showBackgroundSettings`, `openScreen`, `openApps`, `showScreenGrid`, `openVaultCompare`, `showLauncherSettings`; keine Änderung von Tokenprüfung, Wertkodierung oder `tabFor`. `withFolders=false`, bei neuer Wiederherstellung `legacySide="a"`, neuer Ordnerentwurf `with=null`. `GridGeometry.placeLayout` bleibt verlustfreie Anzeigeprojektion.

### 2.3 Umsetzung und Prüfung

1. **Strukturplan:** erst Zustandsbesitz und Sicherheitsgrenzen, dann verfügbare Fläche, dann Darstellung. Aus den OS-Vorschlägen gelten die hier festgelegten Werte; insbesondere 300 pt je Split-Hälfte und vier Dateizeilen statt voneinander abweichender Reservewerte.
2. **Detailplan:** K0 zuerst; Android und Desktop unabhängig. Desktop zuerst technische Übergaben aus 3.7, Dialog- und Befehlsverträge, Anzeigeprojektionen, zuletzt niedrigere Startminima. Android zuerst Schutz und gemeinsame Messhelfer, danach Tresor, Navigation, Viewer, Formulare und Launcher. Die Zielpfade je Paket sind exklusiv; bei paketübergreifenden Kriterien liefert der jeweilige Dateieigentümer den bezeichneten Teil. Kein paralleles Editieren derselben Datei. Die Reihenfolge bezieht sich auf freigegebene Schnittstellen, nicht auf zwölf getrennte Lieferungen.
3. **Prüfplan für den Implementierungsbatch, nicht für diesen Entwurf:** genau eine gezielte Remote-Aufgabensuite mit den Fällen aus Abschnitt 5. Vorhandene egui-Harness-, Geometrie-, Dialog-, Quick-Share-, Rechte-, Viewer- und Compose-Fälle erweitern statt gleichwertige Tests zu duplizieren. Testregister und zentraler Suite-Einstieg gehören ausschließlich der Integration nach den Produktänderungen. `C/gui_design_task_ui.rs:284–290` enthält Altbeschriftungen; dort Anzeigen auf die Solltexte umstellen, weiterhin echte Menüreichweite und Schließwirkung prüfen. Keine Produkt-Sonderzweige für Tests, keine Einzelstarts je Paket. Hardwarebeobachtung separat kennzeichnen; kein Freigabe- oder Release-Gate.

**Einheitliche Orakel:** Vorher-/Nachher-Snapshot von Identitäten und persistenten Werten, Aufrufprotokoll der vorhandenen Ports mit Ziel-ID und Anzahl, tatsächliche sichtbare und interaktive Rechtecke nach Layout. „Erreichbar“ heißt: Aktion vollständig im sicheren Clip oder im ausdrücklich genannten Scrollbereich nach Tastatur-/Touch-Navigation vollständig sichtbar, fokussierbar, genau ein beabsichtigter Callback. Kein Treffer hinter einer überdeckenden Fläche; bloße Existenz im Widgetbaum genügt nicht. Invariantentests mit festen Texten/Messwerten, UI-Fälle mit realem Messpfad; keine Screenshot-Pixelgleichheit als alleiniger Nachweis.

## 3. Desktop-Spezifikation · Windows und Linux

`pt` sind egui-Punkte; Client, Arbeitsfläche und physische Pixel nie gleichsetzen. Bezugsgröße ist der aktuelle nutzbare Client **nach** Rahmen, nicht die Bildschirmauflösung. Fälle: 320×200 (Fernmenü), 460×320, 480×320, 640×480, 640×700, 800×550, 900×600, 1400×900, 3840×2160, 5120×1440; Halb-Snap 1920×1080 bei 150 %, 1366×768 bei 125/150 %. DPI-Stufen 100/125/150/175/200/225/250 % unabhängig vom Nutzerzoom. Windows, X11 und Wayland getrennt prüfen.

Alle neuen und wesentlich bearbeiteten Rust-Dateien **<500 Zeilen und <50 KiB** (höchstens 499 Zeilen und 51.199 Bytes). Arbeitsziel 400 Zeilen/40 KiB. Erst Verhalten auslagern, dann erweitern. Neue Blätter über `#[path]` am angegebenen Fachmodul, nicht über konkurrierende Einträge in `G/app/mod.rs`. Nur benötigte Typen `pub(in crate::app)` bzw. intern freigeben. In `core/` ausschließlich typisierte Daten, deterministische Regeln und Darstellung; keine OS-Verzweigung, Systemaufrufe oder FFI. Adapterauswahl über bestehenden Modulrand, `os/shared/` ohne zielabhängige APIs. Alle genannten Testcodes bezeichnen **Sollfälle**, keine ausgeführten Tests.

**Übergabereihenfolge.** G-DESK-6 liefert zuerst Typen und Adapter, G-DESK-1 den Dialograhmen. Danach G-DESK-3 (Ortsaktionen) und G-DESK-4 (Katalog und Fokus), anschließend G-DESK-2 (Explorer) und G-DESK-5 (Desktopfläche). Erst zuletzt die niedrigeren Minima von G-DESK-6 einschalten. Gemeinsame Schnittstellen bestehen aus neutralen Messdaten, Ziel-IDs und vorhandenen Aktionen; kein Hilfsmodul darf den Besitz der fachlichen Operation übernehmen. Die technischen Vorarbeiten aus 3.7 gehen auf den dort bezeichneten Dateien vor.

### 3.1 G-DESK-1 · Dialograhmen, Größenablage, Entscheidungen und Quick Share

**Arbeitspunkte:** `DUP-02`, `DUP-04`, `DUP-08`, `DUP-09`, `DUP-11`.

**Zieldateien:** `C/dialog_geometry.rs`, `A/shared/dialog_geometry_store.rs`, `C/content_replace_confirm.rs`, `C/folder_conflict_ui.rs`, `C/job_editor_ui.rs`, `C/sync_partner_editor.rs`, `C/share_access_dialog_ui.rs`, `C/share_access_room_ui.rs`, `C/quickshare_send_dialog.rs`, `C/quickshare_ui.rs`.

**Neue Module:** `+C/dialog_regions.rs`, `+C/dialog_resize.rs`, `+C/decision_body.rs`, `+C/access_dialog_body.rs`, `+C/quickshare_send_body.rs`, `+C/dialog_titles.rs`.

**Abhängigkeit / Schutz:** S2, S3, S5, S6. Der neue Rahmen einschließlich des Titelmessers `dialog_titles` nach W03 ist vor G-DESK-2/4 verfügbar. R2-5-004 verantwortet Ersetz-Worker und Beendigung, -009/-013 Kanäle und Hintergrundabfragen, -003 das Exit-Gate. Keine Änderung dieser Zustände oder des Commit-Pfads einer Entscheidung.

- **DUP-08 · D08.** Gemeinsame statische Schlüsselquelle im Geometrievertrag; Store und Aufrufer gegen denselben Katalog prüfen. Hinzufügen: `content_search.dialog`, **`picker.mask_scope`** (zehnter Picker-Zweck), `mount_recovery`, `mount_discard`, `sync_partner_editor`, `sync_partner_review`, `sync_exit_gate.rdp`. Alte Einträge einschließlich `share_window_ui.0` weder umbenennen noch löschen. Private Ablage, validierte endliche Maße, Sperre, atomare Zusammenführung und Schreibschutz unbekannter Versionen behalten. `dialog_resize` trennt Wunsch-, Anzeige- und beobachtete Größe: nur eine am eigenen aktiven Resize-Rand begonnene und abgeschlossene Nutzergeste bei stabilen Grenzen darf speichern. `pointer.any_down()` plus Größenänderung genügt nicht. Bei DPI-/Viewportwechsel während der Geste verwerfen; programmatische Erstkorrektur des Pickers, Titeländerung, Scrollen und Einklappen nie speichern. Wunschgröße beim Wiedervergrößern auch ohne Schließen erneut anwenden.
- **Rahmen für alle 49 Helfer-Aufrufe und zwölf direkten Fenster des Inventars R1-4 Abschnitt 2.2.** Bestehende Standardgrößen und IDs beibehalten, Helfer ohne Vorgabe 340×420, Minimum je Achse `min(220×96, Limit)`, Limit aus `theme::window_content_limit`; äußeren Rahmen und real gemessenen Titel berücksichtigen, Rand je Achse `min(16, Client/4)`. Kein zweiter Vollfenster-Scroller. `dialog_regions` misst Kopf, Validierung und umgebrochene Fußzeile ohne Nebenwirkungen; Körperhöhe `max(0, Innenhöhe − Kopf − Fuß − Zwischenräume)`. Formular: nur Felder/Hinweise scrollen. Liste: Suchkopf und Seitenwahl fest. Dokument: bestehender eigener Scrollzustand. Meldung: kein Fokusdiebstahl. Bei knappem Platz Kopf in den Körper verlegen, dann Aktionszeilen umbrechen; nur wenn die Aktionen selbst höher sind als die Fläche, einen gemeinsamen Not-Scrollweg mit Fokusnachführung nutzen. Bei regulären Prüfmaßen bleibt der Abschluss ohne Scrollen sichtbar. Direkte Builder behalten bewusst fehlende Persistenz. Unveränderte Aufrufer bleiben Kontrollfälle, nicht pauschale Umbauziele.
- **DUP-04 · D04a/b.** `decision_body` enthält die Vorschau, nicht die Entscheidung. Zielordner: Nummer, Quelle, Ziel und aktiver Modus zuordnen; vollständige Beispiele, Auslassungen, Zählstatus und Begründungen scrollbar. „Beide behalten“, „Zusammenführen“, „Überspringen“ und Anwendung auf verbleibende Ordner mit bisheriger Verfügbarkeit. „Übernehmen“ nur bei erlaubter Kombination, „Abbrechen“ auch während der Zählung. Ersetzen: Wurzel, Ersatztext und beide aufklappbaren Listen in einem begrenzten Körper, nicht zwei unbedingte 160-pt-Reserven. Zustandsabhängig Weiter, Ersetzen, Abbrechen, Schließen und Ersetzen-Verlauf im Fuß. In der bereiten Vorschau Anfangsfokus auf Abbrechen, im Eingabeschritt im Feld. Keine geänderte Auswahl, Sicherung, Vorschau, Journal- oder Wiederholungslogik.
- **DUP-09 · D09.** Job und Gegenstück: Pauschalabzüge von 200/230 pt von der Bildschirmhöhe entfallen. Fünf Jobseiten Allgemein → Zeitplan → Vergleich & Versionen → Filter → Übertragung & Befehle. Bei unzureichender gemessener Feldbreite Beschriftung über dem Feld. Fehlerziel öffnet Seite, scrollt und fokussiert; Busy- und Speicherbedingungen erhalten. `access_dialog_body` trennt Mitgliedernamen, Hinweise und Kontrollen vom Aktionsfuß. Geräte- und Raumrechte: vollständige Auswirkung und Mitgliederzahl, Revisionswechsel nur „Neu laden“, Blocker sperrt dieselbe Aktion. Bestätigung bindet den angezeigten Schlüssel, die Revision und den Berechtigungsumfang. Keine Verkürzung von Erlauben/Entziehen zu „OK“.
- **DUP-02 · D02a/b.** Sender 480×400 bevorzugt; Dateien/Ordner, Text und URL bleiben. `quickshare_send_body` begrenzt den Texteditor zunächst auf vier sichtbare Zeilen, nicht auf vier Zeilen Inhalt; Cursor nachführen, Empfänger im begrenzten Listenbereich. Fester Statusfuß mit gewähltem Gerät, aktiver Übertragung, zugehöriger PIN, Fortschritt, „Senden“, laufendem „Abbrechen“ und „Schließen“. Validierung und Sichtbarkeit unverändert. Eingangsfenster 380 pt Wunschbreite, am rechten oberen Rand im Client begrenzt; Angebotskarten vertikal scrollen. Absender, PIN, Vorschau, Annehmen/Ablehnen innerhalb derselben Karte; zwischen Drücken und Loslassen muss `offer_id` gleich bleiben. Nie automatisch annehmen.
- **DUP-11 · D11.** Schließabsicht als Rückgabewert; genau ein Schreibpunkt `offen = TitelOffen && !FußSchließen`. Titel-X und Fuß wirken identisch. Nur „Abbrechen“ ruft den Abbruch mit `transfer_id` auf. Schließen verwirft weder laufenden Versand noch PIN, Empfangsliste oder Zielbezug. `quickshare_ui.rs:338` muss in der lokalen Route von G-DESK-3 bleiben.

**Deterministische Abnahme · G-DESK-1**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `D02` | Bei 460×320: a) 100 Textzeilen und 40 Peers, letzte Zeile editierbar, PIN und Abbruch sichtbar; b) 20 Angebote, letztes erreichbar, Umsortieren löst keine fremde Annahme aus. |
| `D04` | 460×320: a) je 50 Beispiele und Auslassungen, Übernehmen bei ungültigem KeepBoth gesperrt; b) 400 Zeichen Ersatz, beide Listen offen, initiale Eingabe bricht ab, kein Schreibauftrag. |
| `D08` | Alt-v1 plus sieben neue Schlüssel laden; 760×520 → 460×320 → zurück, kein Write trotz Maustaste während DPI-Wechsel. Echter Randzug speichert einmal. Unbekannte Version unverändert. |
| `D09` | Bei großem Client und kleinem Dialog bleibt der Fuß fest; Fehler auf Seite fünf fokussiert, geänderte Revision sperrt Übernehmen, alle 40 Raummitglieder lesbar. |
| `D11` | Fuß und Titel-X getrennt prüfen: nach einem Frame geschlossen, nach weiterem Frame nicht erneut offen; laufende Transfer-ID unverändert, null Cancel. |

### 3.2 G-DESK-2 · Explorer-Flächen, Befehle, Fokus und Titel

**Arbeitspunkte:** `DUP-03`, `DUP-07`, `DUP-10`, `DUP-13`, `DUP-14`, `R1-4-003`, `R1-4-015`, `R1-4-020`, `R1-5-019`, `R1-5-029`.

**Zieldateien:** `C/frame_layout.rs`, `C/frame_keyboard.rs`, `C/central_tabs.rs`, `C/filterbar.rs`, `C/omni_accel.rs`, `C/support_paths.rs`, `C/share_window_ui.rs`, `C/shell_toolbar.rs`, `C/shell_commands.rs`, `C/menus_sync.rs`, `C/landing.rs`, `C/settings_ui.rs`, `C/status_errors.rs`, `C/vault_glue.rs`, `C/content_search_results_ui.rs`, `C/dialogs.rs`, `C/text_view_ui.rs`, `C/merge_ui.rs`, `A/windows/shell_menus.rs`.

**Neue Module:** `+C/workspace_budget.rs`, `+C/command_labels.rs`, `+C/input_owner.rs`, `+C/tab_strip.rs`, `+C/omni_selection.rs`, `+C/results_dock.rs`.

**Abhängigkeit / Schutz:** S2, S3, S5, S6. G-DESK-1 liefert die Dialogmessung, G-DESK-3 die Ortsaktionen. Nach R2-5-001/-008 und -019 integrieren. Keine Änderung an Verlauf, Sitzungsaufnahme, Jobzustand, OLE oder Shell-Menü-FFI.

**DUP-07 · D07a–c – erst entkoppeln, dann aufteilen.** `frame_layout` lässt den bestehenden Erststart-Gate vor jeder interaktiven Fläche. Danach je Pass genau einmal Tresor-Feed starten/abfragen, Sperrmeldungen verarbeiten und `vault_windows` antreiben; `ui_sidebar_vaults` zeichnet nur aus dem Snapshot und reicht Aktionen durch. `host_key_ui::window` und `share_rights_ui::window` aus `ui_status` in den gemeinsamen Fensterdurchlauf heben. Seite „Tresore“ bleibt Auslöser, nicht zweiter Fensterbesitzer. Priorität und Zustellung auch bei ausgeblendeter Leiste prüfen.

| Clientbreite | Profil vor Messkorrektur |
|---|---|
| ≥1150 pt | Tabs, Werkzeugleiste mit Pfad und Befehlen, Filter, Dateiinhalt, Status. Alle Gruppen direkt, sofern sie passen. |
| 800–1149 pt | Pfad mindestens 160 pt; Gruppen bei Bedarf in zweite Zeile, verbleibende in „»“. |
| 600–799 pt | Navigation und Pfad zuerst, eigene Befehlszeile; Orte und Zusammenfassung bei Platzmangel im Arbeitsbereich einblendbar. |
| <600 pt | Kurze Navigation, editierbarer Pfad, zweite Befehlszeile, direkt schaltbare Orte, Zusammenfassung und Ergebnisse; Split übereinander. |

- `workspace_budget` verwendet den nach Rändern, Trennlinien und Scrollleisten **gemessenen** Rest. Einzelliste Ziel ≥320 pt, Split nebeneinander erst ab 609 pt netto (300 + 9 + 300) und Profil ≥600. Seitenbreiten wie bisher 150–300 bzw. 220–360. Erst Zusammenfassung, dann Orte temporär aus dem Fluss nehmen; bei 640 pt und beispielhaft 16 pt Gesamtinnenrand sind zwei Hälften à 307,5 pt möglich. Bleibt zu wenig Breite, beide Köpfe übereinander; reicht auch die Höhe nicht, aktiven Bereich plus direkt anwählbaren zweiten Zielkopf mit Drag-Hover-Wechsel. Keine Überlagerung mit dem Drop-Ziel des verdeckten Inhalts. `pane_rects` und Tab-Ziele nur aus sichtbar geschnittenen Rechtecken neu aufbauen, bei Verdeckung Treffer sperren. `clip = Elternclip ∩ Pane ∩ Client` für Zeichnung, Hit-Test und interne Drops. Keine künstliche Mindestbreite über das Elternrechteck hinaus. Beide Filter, F6, Kontext-Sync, Auswahl, Sortierung und horizontale Tabelle erhalten (Spaltenminima 360/500/645 pt für Standard/rekursiv/detailliert vor Abständen). Freiraum an Name und Pfad.
- Höhenbudget: Ist-Höhen von Tabbar, Pfad, Befehlen, Filter und Status abziehen; je gleichzeitig sichtbarer Liste Suchkopf, 24 pt Tabellenkopf und vier Zeilen à 20/22 pt sichern. Bei Stapelung summieren, nebeneinander Maximum. Filter- und Transferdetails vor der Liste kompakt schaltbar, aktive Filter, Fortschritt, Fehler, Einzel- und Gesamtabbruch erreichbar. `results_dock` aus `content_search_results_ui.rs` (485 Zeilen) auslagern: `DockMax = max(0, Rest − Listenreserve)`. Wenn Kopf plus eine Trefferzeile nicht passt, auf derselben Fläche zwischen Liste und Ergebnissen umschalten; sichtbarer Rückweg „Dateien“ bzw. „Ergebnisse“. „Abbrechen“ und „×“ zuerst reservieren, Leeren, Rückgängig und Hinweise umbrechen. `×` blendet aus, F4, Umschalt+F4, Suche in Ergebnissen, laufende Abfrage und Wunschhöhe bleiben. `TextTools::ui_panel` zum Entleeren und Fortschreiben auch verborgen aufrufen; Budget per flüchtigem Viewport-Wert vor `ResultsPanel::show`, kein Schreibzugriff auf `text_tools.rs`.
- `command_labels` als gemeinsame Quelle von Text, Tastenkürzel, zugänglichem Namen und Messung. Pfad mittig kürzen, vollständigen Wert zur Bearbeitung und zum Kopieren erhalten. Aktualisieren/Abbruch, Navigation, Favorit und » zuerst sichern. Reihenfolge Rekursiv, Neu, Verbindung, Sync, Einstellungen, Share öffnen …, Ansicht; nicht passende Gruppen von hinten nach » verschieben, dort Originalreihenfolge und denselben Handler behalten. Menügruppen „Öffnen und anzeigen“, „Kopieren und verschieben“, „Freigeben“, „Verwalten“, Löschen abgesetzt. Keine zweite permanente Menüleiste. Untermenüs innerhalb des Clients spiegeln, bei Bedarf scrollen. Fokus an Befehls-ID binden. Einstellungen links als scrollbare Liste nur bei ≥520 pt tatsächlichem Rest für Inhalt und ≥572 pt Dialoginnenbreite, sonst bestehende kompakte Auswahl mit aktivem Bereich. Kein Verlust von Alt-Zielen B/N/U/O/T/S.
- **DUP-03 und DUP-10 · D03/D10.** `frame_keyboard.rs` (480 Zeilen) an `input_owner` delegieren. Zuerst nativen Clipboard-Poller immer leeren, Verbindungsfehler wie bisher melden. Dann Eingabe nur an obersten berechtigten Besitzer: Sicherheitsentscheidung vor dazu fremden Flächen, innerhalb des aktiven Zweigs Popup → Eingabefeld mit eigener Escape-Funktion → Kind → Elternfenster → Werkzeug → Explorer. `settings.open` nicht als eigenen Kindblocker werten. Popup-Escape nicht vor egui konsumieren, kein Durchfallen im selben Frame. Kein künstlicher Abbruch eines Kindes ohne eigenen Escape-Pfad. Quick-Share-Sender blockiert auch im Dateimodus Entf, Strg+W, Alt-Tipps sowie semantische und gepollte Datei-Zwischenablage. Textbearbeitung, Hilfefokus und die vorhandenen Schutzgates bleiben. Fokus nach Schließen zum Auslöser, keine Wiedergabe alter Tasten.
- **DUP-13/14, R1-4-020 und R1-5-029 · D13/D14/W20/L29.** Abschnitt 2.1 ist die Textquelle. `tab_strip` hält Plus außerhalb der Scrollfläche, Mittelklick und Scrollen bleiben. Nur bei Tabwechsel/Wechsel des Fokusziels einmal in Sicht scrollen. Tippzuordnung nach Modellindex, nicht nach Reihenfolge der sichtbaren Rechtecke; verdeckte Tipps im vorhandenen Alt-Overlay mit Zielname auflisten, kein neuer Dialog. `show_share=true` als Einmalimpuls für `ui_share`, `false` nach Verbrauch. Reale Verbindungsaktion und Serverformular nicht ersetzen. `OmniCmd::OpenShareSettings` in `support_paths` nur für den expliziten `>`-Befehlsmodus ergänzen (Suchalias „Share-Server“), nie über `Connect` oder einen impliziten Pfadtreffer. `share_window_ui` bestimmt für Markierung, Inhalt und Zieltext denselben flüchtigen `effective_tab`; ein fehlender Papierkorb lässt den gespeicherten Wert 5 unberührt.
- **R1-5-019 · L19.** `omni_selection` hält flüchtig die Identität (Befehl, gebundener Ort oder gespeicherte Verbindung) und Trefferrevision, nie nur den Index. Nach Pfeiltaste aktive Zeile per `scroll_to_me` in Sicht; manuelles Scrollen nicht jedes Bild zurücksetzen. Bei neuer Liste Identität erneut finden. Verschwindet sie, Auswahl verwerfen, keinen Ersatz per implizitem Ersttreffer ausführen. Ist ein markiertes Ziel nach manuellem Scrollen verborgen, Eingabe erst ins Sichtfeld nachführen, nicht blind ausführen. Unmarkierter normaler Besttreffer-, Pfad- und Filterpfad bleibt. Fokus im Suchfeld.
- **R1-4-003 · W03.** `dialog_titles` misst Titel mit 18-pt-Schrift abzüglich Rahmen, Titelknöpfen und Abständen. Variable Teile von „Umbenennen: {Name}“, „{Name} – Ansicht“ und „Zeilenvergleich: {Pfad}“ mittig mit „…“ kürzen, Dateiendung soweit möglich erhalten. UTF-8-sichere Grenzen, kein Zerschneiden einer Glyphenfolge; wenn nicht messbar, nur „Umbenennen“, „Ansicht“ bzw. „Zeilenvergleich“. Ungekürzter, auswählbarer Wert im Körper und zugänglicher Name. Stabile `dialogs.0`-, `window_id()`- und `merge_ui.0`-Identität, keine aus dem Titel abgeleitete Ablage. Dieselbe Regel für „Zugriff für …“ und „Programme · …“ über den Rahmen von G-DESK-1 bzw. G-DESK-4.
- **R1-4-015 · W15.** Overlay in `shell_toolbar` nutzt das tatsächliche Ziel von G-DESK-3: lokal „Hier ablegen → {Pfad}“ und „Umschalt = verschieben“, entfernt „Hierher kopieren → {Verbindung} · {Pfad}“ und „Verschieben ist für dieses Ziel nicht verfügbar.“ Bei gedrückter Umschalttaste dort ausschließlich „Verschieben nicht möglich – es wird nichts übertragen.“ Ohne Ziel „Ablegen nur in einem geöffneten Ordner möglich.“ Bei bekannten fehlenden Schreibrechten stattdessen „Ziel ist schreibgeschützt.“ Text umbrechen; niemals das Ziel aus dem Text rekonstruieren.

**Deterministische Abnahme · G-DESK-2**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `D03` | Sender im Dateimodus bei Auswahl: Entf, Strg+W und Paste bewirken null Dateiaktionen; nach Schließen kein Poller-Replay, neuer bewusster Befehl wirkt einmal. |
| `D07` | a) 800×550, 300+360 pt Seitenwunsch: disjunkte Pane-Clips; b) 440 pt Dockwunsch lässt Kopf und vier Zeilen oder umschaltbare Ergebnisse; c) 480 pt, jede Befehls-ID einmal erreichbar. Verdeckte Leisten: Tresorsperre, Hostschlüssel- und Rechtefenster je einmal; gespeicherte Präferenzen unverändert. |
| `D10` | Escape bei geöffnetem Verbindungsdialog bzw. ComboBox bei 560 pt lässt Einstellungen offen; nach Kindabschluss genau ein Escape für den Elternbereich, kein Verbindungsversuch. |
| `D13` | 8, 9 und 12 Tabs: Alt+9 → 8/9/12, Alt-Tipp 9 → kein Ziel/9/9; aktiver Tab und Plus sichtbar, keine falsche Zuordnung beim Scrollen. |
| `D14` | Vier Einstiegsflächen × Tab 0–9: Ziel laut Abschnitt 2.1, kein Schalter, null Dial. Papierkorb verfügbar/nicht verfügbar und Direktsprung Anfragen sowie expliziten Suchalias zusätzlich prüfen. |
| `W03` | 240 Zeichen mit Umlaut und Dateiendung bei 460×320: Titelleiste und X im Clip, Original vollständig erreichbar, unveränderte ID und Zieldaten. |
| `W15` | Lokal mit Umschalt Move; bei SFTP/Share mit Umschalt keine Übertragung und keine Änderung der Quelle; ohne Umschalt reguläre Kopierprüfung. Kein falscher Hinweis bei fehlendem Ziel. |
| `W20` | Fünf eigene Menüpunkte und F1 exakt wie 2.1; Strg+Umschalt+H öffnet Ersetzen, native IDs und Strg+Alt+M unverändert. |
| `L19` | 20 Treffer in vier sichtbaren Zeilen, Pfeil bis Nr. 17: sichtbar. Nach Umsortieren unveränderte Identität; nach Entfernen kein Ersatzbefehl per Eingabe. |
| `L29` | Ansicht direkt und in »: S-Hinweis nennt Zwei Bereiche und korrekte Zustandsänderung, Alt-Tipp S und F6 toggeln je einmal. Ansicht-Klick öffnet nur Menü. |

### 3.3 G-DESK-3 · Ortsgebundene Dateiaktionen

**Arbeitspunkte:** `R1-5-013`, `R1-5-020`, `R1-5-021`.

**Zieldateien:** `C/view_selection.rs`, `A/shared/file_actions.rs`.

**Neue Module:** `+C/selection_target.rs`, `+C/selection_properties.rs`.

**Abhängigkeit / Schutz:** S3, S5, S6. Nach typisierten Zielen und lokalen Shell-Korrekturen von R2-5-001/-008/-011. Die Format- und Fähigkeitsadapter liefert der Vorlauf von G-DESK-6. G-DESK-2 verdrahtet Tastatur, Omni und Drop-Anzeige. `selection_target` und `selection_properties` als Kinder von `view_selection`. Keine eigene Endpoint-Auflösung und kein Zugriff auf OLE.

- **R1-5-013 · L13.** Zwei explizite Einstiege: `reveal_selection` für Tastatur/Omni bindet Tab, Backend, Verbindung, Objekt und Scan-Generation zum Auslösezeitpunkt; `open_in_explorer` bleibt ausschließlich lokaler Adapter für nachweislich lokale Pfade, insbesondere `quickshare_ui.rs:334–339` auch bei aktivem Remote-Tab. Bei `self.remote.is_some()` nie Shell oder `PathBuf`, sondern im laufenden Backend Elternort öffnen und denselben Eintrag nach gültigem Scan markieren. Aktueller Elternort: nur scrollen und markieren. Omni ohne Auswahl behält Ordnerbezug, Wurzel bleibt Wurzel. Bei verschwundener Verbindung oder fehlendem Leserecht bestehende Fehlerfläche nutzen, weder lokale Ausweichsuche noch Reconnect oder temporäre Kopie. Verspätete Ergebnisse bei Tabwechsel nicht auf den neuen Tab anwenden.
- **R1-5-020 · L20.** Alt+Eingabe mit Fokus bzw. erster Auswahl: lokales Windows behält Shell-Eigenschaften. Linux und entfernte Orte nutzen **im vorhandenen Inhaltsbereich** einen ausklappbaren Abschnitt „Eigenschaften“ mit Name, Ort, Typ, Größe, Änderungszeit, verfügbarer Rechteinformation und „Schließen“. Aus vorhandenen Eintragsdaten; fehlendes Feld „nicht gemeldet“, keine neuen Abfragen. Kein neues Fenster, kein dauerndes `show_summary=true`. Derselbe Fokus-/Escape-Rückweg wie beim temporären Seitenbereich. Leere Auswahl ohne Wirkung. Linux-Verzeichnis-Direktweg im Kontextmenü unverändert. Leeren Linux-Adapter durch typisierte Fähigkeit ersetzen, nicht durch eine Erfolgsmeldung.
- **R1-5-021 · L21.** Mehrfachauswahl „Pfade als Text kopieren“: lokales Windows mit Rückstrichen und CRLF, lokales Linux mit unveränderten POSIX-Namen und LF. Remote-Pfad exakt als vom Backend gelieferter Text, vorhandene Präfixe erhalten, keine Zugangsdaten ergänzen; Zeilenabschluss nach Host. Ein Datensatz je Auswahl, keine Slash-Ersetzung bei Remote. Bereits ausdrücklich als einzelner aktueller Pfad kopierter Omni-Text bleibt unverändert. Dies ist Darstellung, kein lokaler Parser und kein Ersatz für die typisierte Datei-Zwischenablage.
- **Zulieferung W15:** `tab_place(active_tab)` und bestehendes `drop_target` für externe Drops, tatsächlich getroffener Tab für interne Drops. Nur lokal→lokal darf Move anbieten. Für Remote-Quelle oder -Ziel weiterhin `REMOTE_MOVE_REFUSED`, unveränderte Quelle und null Kopieraufträge bei angefordertem Move. Keine Änderungen an `transfer_route.rs` oder `drag_drop.rs`.

**Deterministische Abnahme · G-DESK-3**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `L13` | Identisches /tmp/x lokal und auf zwei Remote-Verbindungen: beide Befehle markieren nur das richtige Ziel, null lokale Shell-Aufrufe remote. Lokaler Quick-Share-Empfang trotz Remote-Tab bleibt lokal. |
| `L20` | Alt+Eingabe lokal unter Linux zeigt vorhandene Metadaten ohne neues Fenster; remote kein Shell-Aufruf. Windows lokal behält native Eigenschaften. |
| `L21` | Windows-Laufwerk und UNC mit Rückstrichen, Linux `/tmp/a\b` und Remote `/a\b` unverändert; zwei ausgewählte Pfade ergeben zwei Datensätze, keine Mutation der Lokatoren. |

### 3.4 G-DESK-4 · Programmkatalog, Fernfenstermenü, Gerätekacheln und Fehlertexte

**Arbeitspunkte:** `DUP-05`, `DUP-06`, `DUP-12`, `R1-5-023`.

**Zieldateien:** `C/share_apps_ui.rs`, `C/share_apps_catalog.rs`, `C/family_viewer_ui.rs`, `C/screen_tile_face.rs`, `C/share_rdp_ui.rs`, `C/share_tcp_ui.rs`, `C/family_picker.rs`, `C/login_viewer.rs`, `C/share_rdp_this_device.rs`, `C/share_rdp_sessions.rs`.

**Neue Module:** `+C/surface_catalog_frame.rs`, `+C/family_menu_body.rs`.

**Abhängigkeit / Schutz:** S1, S3, S6. Rahmen aus G-DESK-1, Fokusinformation an G-DESK-5. Keine Änderung an R2-5-010/-015/-017 (Consent, Sitzungskanal, Renderer-/OS-Grenze). Bestehende externe Startbelege, Vorschaugrenzen, Abbruch und Steuerrechte sind fachliche Eingaben.

- **DUP-05 · D05.** Separates Fenster „Programme · {Gerät}“ mit gemessenem Titel, eindeutiger Ziel-ID und 520 pt Wunschbreite, auf Client begrenzt. `surface_catalog_frame` trennt Pflichtkopf (Suche, Zurück, Seite, Weiter) von scrollbaren Sitzungsdetails und zwölf Karten je Seite. „Starten“ vor dem Namen budgetieren, bei Engstelle unter den Titel setzen, App-ID aufklappbar lassen. Suchänderung setzt Seite zurück. Fokuswechsel zwischen Fenstern desselben Gerätenamens nach Endpoint, nicht Label. Eingebetteten Katalog nicht in eine zweite unbeschränkte Scrollfläche setzen. Offenen Katalog und Eingabebesitz vor der Rasterauswertung bekannt machen.
- **DUP-06 · D06.** Bei 320×200 pt lokales Fenstermenü mit festem Fuß „Verbindung trennen“, Titel-X schließt nur das Menü. `family_menu_body` scrollt Sitzung, Fokus, Steuerrecht, Größe, Programm schließen, Fensterzustand und Diagnose; Programm schließen bleibt getrennt und nur bei bestehendem Recht aktiv. Strg+Alt+M, Vollbild, lokaler Eingabeschutz und CloseRequested-Verhalten bleiben. Keine Weiterleitung lokaler Menüeingaben an den Host.
- **DUP-12 · D12.** Alle zehn Aufrufe gemäß Abschnitt 1, Fehlerzustand und Klartext auch auf der Desktopfläche und in Login-/Familienansichten. Kein globaler Austausch von Signalfarben.
- **R1-5-023 · L23.** Name ab linkem Rand +6 pt, Punktmitte bei rechts −10 pt, Radius 5 pt, mindestens 6 pt Abstand zum Punkt: Textbreite `max(0, Breite − 27)`. Gemessene Mittenellipse und zusätzlicher Clip. Vollname und Zustand bei Hover und Fokus einschließlich vorhandener Warnung; `Face::Picture` bekommt für die Ansage „Vorschau aktiv“ statt Leertext. An derselben interaktiven Response zugängliche Rolle, voller Name, Zustand, Auswahl und zulässige Aktion registrieren. Keine Schaltfläche für gesperrte Aktionen vortäuschen. Vorschau, Retry, Drag, Pause und Sichtbarkeitsmeldung unverändert.

**Deterministische Abnahme · G-DESK-4**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `D05` | 640×480: zwölfte Karte mit App-ID erreichbar und genau der gewählte Startbeleg; dreizehnte erst auf Seite zwei, keine doppelte Auslösung. |
| `D06` | 320×200 und langer Sperrgrund: Trennen im Clip, null Programm-Schließen-Ereignisse; Menü-X trennt nicht. |
| `D12` | An zehn Ausgaben Text und Grund erhalten, Token aus aktueller Palette, acht Flächenpaare aus Abschnitt 1 ungerundet ≥4,5:1. |
| `L23` | 160 pt Kachel mit 100-Zeichen-Name: Textbreite ≤133 pt, 6 pt Abstand zum Punkt, Name und Status vollständig bei Fokus, keine unzulässige Aktion. |

### 3.5 G-DESK-5 · se Desktop: Eingabebesitz, Zellprojektion und Linux-Koordinaten

**Arbeitspunkte:** `DUP-15`, `R1-5-001`, `R1-5-003`, `R1-5-004`, `R1-5-024`.

**Zieldateien:** `C/desktop_surface_grid_ui.rs`, `C/desktop_surface_input_ui.rs`, `C/desktop_surface_windows.rs`, `C/desktop_surface_app.rs`, `C/desktop_surface_host.rs`, `C/desktop_surface_wallpaper_ui.rs`, `D/os/linux_os/x11_surface.rs`, `D/os/linux_os/layer_shell/host.rs`.

**Neue Module:** `+C/desktop_grid_projection.rs`, `+C/desktop_room_flyout.rs`, `+C/desktop_surface_metrics.rs`, `+D/os/linux_os/x11_placement.rs`.

**Abhängigkeit / Schutz:** S1, S3, S4, S7. Nach R2-5-015/-017, mit G-DESK-4-Katalogstatus und G-DESK-6-Fensterprofil für den Hilfsmodus. `desktop_surface_grid_ui.rs` (497 Zeilen) zuerst um Projektion und Flyout verkleinern. `D/core/layout.rs` bleibt **Leseschnittstelle**, insbesondere kein zusätzliches Feld in `LayoutOp::Grid`.

- **R1-5-001 · L01.** Der jetzige Aufruf von `input::keyboard` liegt im Raster vor `windows::show`. Eingabebesitz vor der ersten Aktion bestimmen und Rastertasten erst nach Auswertung der oberen Ebenen verteilen. Nur aktives Raster ohne Umbenennung, fokussiertes Textfeld, Menü, Popup, aktiven Katalog oder blockierendes Fenster darf Dateiaktionen erhalten. Fokuswechsel im selben Frame und semantische Copy/Cut/Paste-Ereignisse einbeziehen. Ein expliziter Klick zurück ins Raster reaktiviert es; vorherige Tasten nicht nachholen. Raumliste verarbeitet ihre eigene Auswahl. Externe Datei-Drops bleiben ein separater Pfad.
- **DUP-15 · D15a.** `desktop_grid_projection` bildet `monitor, ItemId, Cell` auf sichtbare Seite und Zelle ab. Rand 12 pt; Spalten `max(1,floor((W−24)/104))`, Zeilen `max(1,floor((H−24)/108))`. Ohne Überlauf kein Zusatzstreifen; bei Überlauf 26 pt für „Zurück“, „Seite i von n“, „Weiter“ reservieren und neu messen. Sichtbare feste Zellen auf Seite 1 unverändert; außerhalb liegende belegte Zellen in stabiler Spalten-, Zeilen- und ID-Reihenfolge auf Folgeseiten, ohne leere Seiten für große Koordinaten. Alle IDs genau einmal. Fokus bewegt Seite mit; Maus, Tastatur, Kontextmenü, Markierungsrahmen und Drop verwenden dieselbe Vorwärts-/Rückabbildung. Rand-Hover beim Ziehen nach 450 ms um eine Seite, erneute Verzögerung bis zum nächsten Wechsel. Expliziter Drop auf belegte Projektion adressiert die echte Zielzelle, auf freien Platz nur eine freie gültige logische Zelle; keine Täuschung durch doppelt belegte Plätze. Strg+A behält den bisherigen Monitorumfang, nicht nur den Seitenausschnitt.
- Die heutige automatische `LayoutOp::Grid`-Nachricht aus `grid` kann Zeilen **dauerhaft** umsortieren. Bei temporärer Enge, Zoom, Seitenwechsel oder DPI **nicht** senden; Bestandszeilen nur projizieren. Erstanlage ohne Belegung darf die gültige Arbeitsfläche initialisieren. Explizites Anordnen und Verschieben sowie das bestehende Einsammeln tatsächlich entfallener Monitore durch `DesktopLayout` bleiben. Keine automatische Rückverschiebung bei Wiederanschließen.
- **DUP-15 · D15b.** `desktop_room_flyout` bevorzugt vier Spalten: nutzbare Breite nach Rand und Scrollleiste bis **434 pt**, `n = clamp(floor((Winnen+6)/110),1,4)`. **416 pt ergeben drei**, nicht vier. Bei 21/29 Mitgliedern 7/10 Reihen, reine Zellhöhen 756/1080 pt, zuzüglich 3 pt je Zeilenfuge. Platz rechts/links sowie oben/unten vom Anker vergleichen, im größeren freien Bereich spiegeln und vollständig in die Arbeitsfläche schieben. Kopf begrenzen, Mitgliederbereich scrollen. Wenn selbst eine Zelle nicht passt, Listenzeile mit gleicher Geräte-ID und denselben Aktionen. Auswahl, Doppelklick, Gerätemenü und Außentipp erhalten.
- **R1-5-003/004/024 · L03/L04/L24.** `desktop_surface_metrics` unterscheidet `PhysicalPx` (RandR, Windows-Fläche) von `LogicalOutput` (GNOME, LayerHost). Tags vom jeweiligen Host/Adapter, nicht aus Größenähnlichkeit oder OS-Cfg im Core. Gemeinsamer Snapshot für Monitor, Arbeitsbereich, virtuellen Ursprung, Zoom, Viewport und Eingabe. `ppp = nativeScale × Zoom`; physische Differenzen durch ppp, logische durch Zoom. Vor Subtraktion signiert verbreitern. Bei ungültigem Faktor oder fehlendem Output das lokale Bildschirmrechteck nutzen, kein Layout schreiben.
- **X11:** Keine RandR-Pixel als Punkte an `viewport_for`. `x11_placement` am bestehenden Attach-/Display-Pfad mit Monitor-Key: physisches Zielrechteck per geprüftem `configure_window` genau einmal je geänderter Geometrie, Ist-Zuweisung danach respektieren, kein Repaint-Kreis. Xlib/Xcb, negativer Ursprung, Desktop-Typ, EWMH, Clipboard, Fehlerweg und Abbruch des Watchers bleiben. Panelabzug aus `_NET_WORKAREA` nur einmal. Im normalen Hilfsfenster kein Platzierungszwang.
- **GNOME und Layer:** Vollmonitor ohne separate Insets = lokaler Viewport; `None` nicht in ein vermeintlich physisches Maß umdeuten. Logische Teilbereiche am zugehörigen Ursprung relativieren. `span_area` **auch für LayerHost**: Ursprung `screen.min + (virtuell.min − monitor.min)/Faktor`, gemeinsame Größe `virtuell.size/Faktor` mit derselben Einheit. Globaler Zeiger und Monitorzuordnung im entsprechenden Raum. Spannen korrigieren, Füllen, Einpassen, Strecken, Zentrieren, Kacheln, Farbrückfall und Decoder erhalten. Weder DING-Übernahme noch neue Desktop-Rolle oder eigener Compositor.

**Deterministische Abnahme · G-DESK-5**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `D15` | a) 1280×720 und belegte Spalte 13: jede ID erreichbar, Layoutbytes identisch; b) 416/434 pt → 3/4 Spalten, 21/29 Mitglieder bei 416 pt → 7/10 Zeilen, letzter Eintrag aktivierbar. |
| `L01` | Suchfeld im Katalog: Strg+A, Entf, Cut/Paste lösen keine Rasterauswahl, Recycle- oder Clipboard-Aktion aus. Nach Klick im Raster wirken neue Tasten dort. |
| `L03` | RandR x=1920, Breite=1920 px bei 1,5: genau 1920/1920 statt 2880/2880. Wiederholung bei x=−1920, keine Dauerkorrektur. |
| `L04` | GNOME 2560×1440 bei 2×, Zoom 1: 1280×720 pt und sechs Rasterzeilen vor Seitenstreifen, nicht 640×360. Keine doppelte Panelkürzung. |
| `L24` | Zwei logische 1280×720 bei Zoom 1: Span 2560×720, rechter Ursprung −1280. GNOME 2× sowie LayerHost 150/120 und 210/120; Vergleich mit physischem X11. |

### 3.6 G-DESK-6 · Native Fenster, Monitorwechsel, Plattformadapter und Linux-Starter

**Arbeitspunkte:** `DUP-01`, `R1-4-002`, `R1-5-025`, `R1-5-026`.

**Zieldateien:** `G/lib.rs`, `G/app/mod.rs`, `C/frame_update.rs`, `C/screen_launch.rs`, `C/screen_viewer_app.rs`, `C/family_viewer.rs`, `C/access_consent_ui.rs`, `A/windows.rs`, `A/linux_os.rs`, `install-linux.sh`.

**Neue Module:** `+C/viewport_policy.rs`, `+A/windows/viewport_metrics.rs`, `+A/linux_os/viewport_metrics.rs`, `+C/consent_layout.rs`, `+C/screen_launch_errors.rs`.

**Abhängigkeit / Schutz:** S1, S3, S5, S6, S7. Zweistufig, ein Eigentümer: zuerst die typisierten Adapter und `viewport_policy` für G-DESK-3/5 bereitstellen; erst nach G-DESK-1 bis -5 die Mindestwerte aktivieren. Vorher R2-5-004/-005/-006/-010/-017/-018 einarbeiten. Nur der Modulanschluss über `G/app/mod.rs` (484 Zeilen am Prüfstand); OS-Blätter über die bestehenden `A/windows.rs` und `A/linux_os.rs`. Der Adapter liefert lokale Pfadausgabe, Zeilentrenner und `NativeProperties` bzw. `InlineProperties`. Windows-Shell ausschließlich für lokale Pfade. Kein neuer cfg-Block in `core/`.

**DUP-01 · D01.** Sieben normale Profile plus eine Sonderfläche. Wunschwerte in pt, kein permanentes Maximum aus dem Startmonitor:

| Fenster | Wunsch | Mindesthinweis | Bedingung |
|---|---:|---:|---|
| Explorer | 1400×900 | 460×320 | Einmalige Maximierung im bisherigen freien Startpfad, nicht über bestätigtem Snap, Tiling, Restore oder Benutzereingriff. |
| Zugriff bestätigen | 520×400 | 420×320 | `consent_layout`: scrollbare Karten, drei umbruchfähige Aktionen bei der betreffenden ID; vorhandene Vordergrundrolle. |
| Bildschirm und Raster | 1280×800 | 460×300 | Wgpu- und Glow-Pfad identisch; Rasterbreite auf nutzbare Breite begrenzen. |
| Startfehler | 480×160 | 300×140 | `screen_launch_errors`: Meldung scrollbar, Schließen fest. |
| Rendererwahl | 560×200 | 320×160 | Gleicher Helfer, Rendererwahl und Schließen umbrechen, kein automatischer Wechsel. |
| Fernfenster | 960×640 | 320×200 | Lokaler Menüabschluss D06. |
| se Desktop im Fenstermodus | 1024×768 | 320×240 | Nur G-DESK-5 ruft das Profil in `desktop_surface_app.rs` auf. |
| se Desktop pro Monitor | Monitorauftrag | kein normales Fensterlimit | Windows `rcWork`, X11/GNOME/Layer gemäß G-DESK-5; keine normale Wiederherstellung. |

**R1-4-002 · W02.** Bei stabiler Skala und gültigem Ziel je Achse `BudgetPt = max(1, floor((ArbeitsflächePx − RahmenPx)/ppp))`. Wunsch und Minimum unabhängig auf Budget begrenzen. Bei explizit engerer WM-Zuweisung Minimum bis zur zugewiesenen Fläche reduzieren, nicht jede freie Nutzerverkleinerung als neues dauerhaftes Limit speichern. Keine globale feste Startposition unter Wayland. Ohne sichere Arbeitsbereichsinformation OS-Platzierung akzeptieren und anhand des tatsächlichen Clients reflowen. Beim normalen Restore größte Überschneidung, bei Verlust Eigentümermonitor, sonst nächster erreichbarer Monitor. Negative Ursprünge zulassen. Gesamtes verlorenes Normalrechteck mit Rahmen auf Arbeitsfläche begrenzen; nicht jedes Frame absichtlich monitorübergreifende Fenster zurückholen.

Windows: Änderungsschlüssel je Viewport aus Monitor-ID, nativer Skalierung, Zoom, Arbeitsfläche, Rahmen, Profil und WM-Modus. Nach winit-Verarbeitung von [WM_DPICHANGED](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged) bei geändertem wirksamen Schlüssel genau einmal `ViewportCommand::MinInnerSize` **in Punkten**, auch bei unverändertem Punktwert und geändertem ppp. [egui-winit 0.29.1](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1298-L1302) multipliziert selbst. Keine Schleife über `InnerSize`. `screen_viewer_app.rs` (489 Zeilen) erhält nur den Aufruf; Bild, Kindfenster, Aussparungen, D3D11-Swapchain, Cursor und Eingabe teilen denselben Geometriestand; kein zweiter Multiplikator. Normale Titelleiste, Win+Z, 1:1, Fit, Pan, Vollbildausstieg und Renderer-Fallback bleiben.

**C1.2-Entscheidung:** `native/app.manifest` und `D/os/windows/monitors.rs` bleiben in diesem Entwurf unverändert. Winit fordert laut R1-4 Abschnitt 3 bereits PerMonitorV2 an. Effektiver HWND-Kontext unbekannt; fehlendes XML beweist keine Bitmap-Skalierung. Der fensterlose Wächter nutzt die Änderung virtualisierter Rechtecke. Keine prozessweite Nachsetzung nach Fenstererzeugung. Eine künftige [Manifestumstellung](https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process) ist ausschließlich atomar mit expliziter Erkennung von Monitor-ID, physischem Rechteck, Arbeitsfläche **und effektiver DPI je Monitor** in diesem Wächter zulässig. Akzeptanz dann zwingend: 100→150 % bei gleicher Pixelauflösung löst genau einen Wechsel aus, identische Folgeprobe keinen. `asInvoker`, `uiAccess=false`, Common Controls, Long Paths und Monitor-Keys unverändert.

**R1-5-025/026 · L25/L26.** `install-linux.sh`: `APP_BIN` als genau ein absolutes [Desktop-Entry-Exec-Argument](https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html) schreiben. Literales Prozent verdoppeln; Argument in doppelte Anführungszeichen, darin Anführungszeichen, Backtick, Dollar und Rückstrich auf Argumentebene maskieren, dann Rückstriche auf der allgemeinen Desktop-Stringebene maskieren (vier Rückstriche für einen literalen). Steuerzeichen nicht als neue Desktop-Zeile ausgeben. Kein `eval`, kein `sh -c`, keine eingefügten Feldcodes. Dateistamm, Icon, StartupNotify, KDE-Schnittstelle, CLI-only und Dry-Run bleiben.

Nur der Wayland-Hauptfensterpfad setzt `smart-explorer`. **Nicht** pauschal `with_app_id` setzen: [egui-winit](https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs#L1581-L1585) reicht den Namen an [winit](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform/wayland.rs#L102-L107), dessen [X11-Code](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/linux/x11/window.rs#L355-L375) dieselbe Struktur liest. Im Linux-Adapter [Backendwahl](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/linux/mod.rs#L680-L700) berücksichtigen: explizite Wahl vor nicht leerem WAYLAND_DISPLAY/WAYLAND_SOCKET vor DISPLAY; bei unklarer Zuordnung oder X11 kein Namensoverride. `WM_CLASS` inklusive `RESOURCE_NAME` unverändert. Effektiver installierter X11-Klassenwert nicht gemessen: `StartupWMClass` bis zu einem bestätigten Bestandswert **weglassen**, dann nur die verifizierte Klasse eintragen, nicht Titel oder vermuteten Binärnamen. Spezial-IDs `app.smartexplorer.screen`, `app.smartexplorer.family`, `app.smartexplorer.desktop` bleiben.

**Deterministische Abnahme · G-DESK-6**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `D01` | Halb-Snap bei 150 %: 460 pt = 690 px Clientminimum, Außenmaß ≤960 px. 640×700 und 800×550 bleiben zugewiesen; keine zweite Maximierung. Consent bei 420×320: Entscheidungs-ID stabil. Beide Fehlerfenster haben erreichbaren Abschluss. |
| `W02` | 200→100→200 %: Minimum Explorer 920×640 → 460×320 → 920×640 px, ohne Budgetkürzung; identischer Folgeframe sendet nichts. 1:1 bleibt 1920×1080 Bildpixel. |
| `L25` | Pfad mit Leerzeichen, Prozent, Dollar, Anführungszeichen und Rückstrich dekodiert als genau ein identisches Argument. Kein Feldcode, keine Shell; CLI-only erzeugt keinen GUI-Starter. |
| `L26` | Wayland plus DISPLAY → smart-explorer; erzwungenes X11 mit RESOURCE_NAME → unveränderte Instanz und Klasse. Spezial-IDs unverändert, ohne verifizierte Klasse kein StartupWMClass. |

### 3.7 Schnittstellenmatrix R2-5 ↔ Desktop

**Schreibregel:** `R2-5-` ist im Folgenden für jede dreistellige Nummer mitgemeint. Auf jeder genannten gemeinsamen Bestandsdatei zuerst der technische Commit, danach Übergabe desselben Pfads an genau das angegebene G-Paket. In einer parallelen Welle schreibt ausschließlich ein Eigentümer. Ohne Übergabe dürfen die G-Pakete nur ihre eigenen freien Blätter bearbeiten. Der Integrator hält die Modulverdrahtung in R2-5 zusammen und gibt `G/app/mod.rs` anschließend ausschließlich an G-DESK-6. Die Matrix unterscheidet tatsächliche gemeinsame Schreibpfade von reinen Lese- und Verhaltensgrenzen.

| R2-5 | Gemeinsamer Pfad oder Anschluss | Technischer Anteil zuerst | GUI-Anteil danach |
|---|---|---|---|
| 001, 008 | `C/central_tabs.rs`, `C/landing.rs` | Lokale Navigation, eindeutige neue Tabs, Ort und Verbindungs-ID, Tabbindung asynchroner Resultate | G-DESK-2: nur sichtbare Geometrie, Tabhinweis, Startkachel. Kein Klonen von Remote-Pfaden in lokale Tabs. |
| 001, 008 | `C/omni_accel.rs`, `C/shell_toolbar.rs` (Integrationsaufrufer) | Ortstypen, lokales `~/`, unverfälschte Remote-Ziele, History-Vertrag bereitstellen | G-DESK-2: Identität und Sichtbarkeit, Zielhinweis, kein Pfad-Roundtrip. R2-5-Aufruferumstellung zuerst. |
| 004, 005, 009 | `C/frame_update.rs` | Ersetzen und Exit abstimmen, Startup-Fehler, Kanäle abarbeiten, Repaint beenden | G-DESK-6: nur Änderungsschlüssel, Mindestmaß und Startmaximierung; keine frühe Rückkehr vor notwendigem Drain. |
| 005, 006 | `G/lib.rs` | Startbestätigung, COM-Initialisierung und Lebensdauer | G-DESK-6: Hauptfenster-Builder und App-ID, kein Eingriff in Startpfade oder Exit-Codes. |
| 010 | `C/access_consent_ui.rs` | Auftrags-ID, Fehler-/Retry- und Busy-Freigabe | G-DESK-6: Kartenmaße, Fuß und DPI. Identität zwischen Pointer-down und -up erneut prüfen. |
| 011 | `A/shared/file_actions.rs` | `commit_rename` und `confirm_copy`, Literalnamen und Lokatorauflösung | G-DESK-3: ausschließlich `show_properties` und typisierte Auswahl. |
| 015 | `D/os/linux_os/x11_surface.rs` | Lebensdauer der Watch-Verbindung, Ende auf DestroyNotify | G-DESK-5: Ausgabe-Key in Platzierung übergeben, keine zweite Watch-Verbindung. |
| 017 | `C/desktop_surface_app.rs`, `C/desktop_surface_host.rs` | Plattformauswahl, Handle- und Hostzugriffe in Adapter verschieben | G-DESK-5: typisierte Geometrie, Aufruf der Fensterprofile; logische und physische Räume nicht mischen. |
| 017, 018 | `G/app/mod.rs`, `A/windows.rs`, `A/linux_os.rs` | Plattformfähigkeiten, Auswahl der Adapter für Screen, Watcher und Archiv | G-DESK-6: Anschluss von Viewport-, Pfad- und Eigenschaftenadapter. Kein zweiter Modulkatalog. |
| 019 | `C/screen_viewer_app.rs` nur als Größenhinweis referenziert | Kein geplanter R2-5-Schreibanteil | G-DESK-6: ein Aufruf, Logik in `viewport_policy`. |

**Reine Grenzen – nicht parallel in technische Dateien hineineditieren:**

| R2-5 | Technische Eigentümerschaft und GUI-Vertrag |
|---|---|
| 001, 008 | `C/scanning.rs`, `C/sidebar_locations.rs`, `C/prefs_tabs.rs`, `C/drains_connect.rs`, `C/state.rs`, `C/share.rs`, `C/cloud_ui_core.rs`, `A/shared/remote_helpers.rs`, `A/shared/vault_open.rs`: Navigation, Tabwechsel, Generation, Scanfehler und History bei R2-5. D13 beobachtet den Tabwechsel am Renderpfad, verändert nicht `switch_tab`. |
| 002, 006, 007, 011 | Drag-out, virtuelle Zwischenablage, Shell-Clipboard, `A/shared/drag_drop.rs`, `A/windows/platform.rs`, `C/copy_dialog.rs`, `G/shell_menu/os/windows.rs` und `D/os/windows/shell_actions.rs` bleiben technische Grenzen. `A/windows/shell_menus.rs` ist **nicht** das Shell-FFI-Modul; G-DESK-2 ändert dort nur eigene Beschriftungen. Lokales Reveal mit Komma und Unicode bleibt R2-5-011. |
| 003, 004 | `A/shared/rdp_exit_gate.rs`, `A/shared/sync_exit_gate.rs`, `C/shutdown.rs`, `C/content_replace_run.rs`, `C/content_replace_history.rs`, `C/sync_run_state.rs`: Laufzeit und Abschluss bei R2-5. D08 registriert lediglich den RDP-Schlüssel; D04b ändert Vorschau und Fuß, nicht Ausführung. |
| 009, 013, 016 | `C/quickshare_state.rs`, `C/temp_recovery_ui.rs`, `A/shared/remote_helpers/recovery.rs`, `A/shared/remote_helpers/temp.rs` und `A/shared/vault_open.rs`: Kanalende, Wiederherstellung, atomare Marker, Hintergrund-I/O bei R2-5. D02/D11 nur Renderzustand und bestehende Befehle. |
| 010, 015, 017 | `C/share_screen_tab_ui.rs`, `C/screen_decode_run.rs`, `C/screen_session.rs`, `C/screen_direct.rs`, `C/screen_present.rs`, `C/screen_render_glow.rs`, `A/shared/clipboard_lifecycle.rs` und `A/shared/clipboard_materialize.rs`: Zeilenstabilität, Stop, Release-Ereignisse, GL-FFI, Decoder und Clipboard-Abbruch bei R2-5. Keine Änderung durch Kachel- oder Menüzeichnung. |
| 012, 014, 018, 020 | GNOME-Kanal und Steward, Windows-Shell-Ledger, Registrierung und Handles, Desktop-Speicher, `D/os/shared/supervisor_gnome.rs` sowie `D/os/linux_os/mod.rs` und `D/os/windows/mod.rs` bei R2-5. G-DESK-5 benutzt die vorhandenen Attach-, Arbeitsflächen- und Monitorgrenzen; kein neuer Daemon- oder IPC-Pfad. |
| 019 | `C/text_tools.rs` hat 503 Zeilen, aber **nicht** die in R2-5-019 genannten drei Panelmethoden. Tatsächlich: `App::ui_text_tools_panel` (440), `TextTools::ui_panel` (327–341), `ResultsPanel::show` in `C/content_search_results_ui.rs` (252). R2-5 trennt z. B. `TextPlace` (33–99) in `+C/text_place.rs` mit unverändertem Re-Export. G-DESK-2 besitzt allein `content_search_results_ui.rs` und `results_dock.rs`. Der verborgene Zustand darf `drain` und `pump_replace` nie stoppen. |

Kein Android-Paket schreibt in `G/`. R2-5 besitzt keine der Android-Zieldateien. Die Aufteilung ersetzt weder technische Freigaben noch Oracle-Prüfungen des Zuverlässigkeitspakets.

## 4. Android-Spezifikation · Material 3 Adaptive

**Gemeinsame Mechanik.** [Fensterklassen](https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes) beziehen sich auf das aktuelle Fenster: C <600 dp, M 600–839 dp, E ≥840 dp; 1200 und 1600 sind hier E-Unterfälle. Fensterklasse steuert die Präferenz, lokale sichere Restfläche entscheidet. Niedrig <480 dp Höhe; ≤412 dp oder sichtbare IME aktiviert kompakte Köpfe. Kein Erkennen von Falzen über Seitenverhältnisse: gemeldete trennende Falz in lokale Koordinaten übersetzen, keine Bedienelemente darüber. Vertikal linkes und rechtes Teilrechteck getrennt budgetieren; horizontal Bild/Liste oberhalb und Werkzeuge unterhalb, bei ungeeigneter Teilfläche schaltbare Inhalte im nutzbaren Rechteck. Keine erzwungene Rotation.

**Messvertrag M:** Ein Host je Fenster rechnet [Insets](https://developer.android.com/develop/ui/compose/system/insets-ui) ab. Belegte Bar/Rail, `padding(innerPadding)` und `consumeWindowInsets(innerPadding)` zusammen berücksichtigen, danach nur unbeanspruchte sichere Ränder, Cutouts und IME. Unterkante nicht als Summe aus IME und Navigationsleiste doppelt abziehen. Eigene Dialoge und Sheets lokal messen. IME beeinflusst das aktive Formular, nicht die persistierte Rastergeometrie. Formulare zentriert bis 560 dp; Berichte, Viewer und Katalog dürfen die Fläche nutzen. Fuß einschließlich Umbruch vor dem Körper messen, begrenzter Körper mit `weight(1f, fill=false)` und genau einem vertikalen Scrollbesitzer: kurze Inhalte `verticalScroll`, große Listen `LazyColumn`, niemals unbeschränkt verschachteln. Bei Platznot Überschrift und Details in den Körper verlegen, dann denselben Ablauf vollflächig anzeigen. Falls selbst der Fuß nicht passt, eine einzige fokussierbare Scrollfolge statt verdeckter Aktionen. Keine zusätzliche Dialoginstanz. Fokus folgt Fehlerfeld und kehrt zum Auslöser zurück.

**Akzeptanzprofil A:** 320, 360, 412, 599, 600, 839, 840, 915, 1200 und 1600 dp Breite; 320/412/479/480 dp Höhe und Hochformate 360×640, 412×915. Unterbrechungsfreier Wechsel bei offener Auswahl, IME ein/aus, Gesten- und Dreitastennavigation, Cutouts beidseitig, vertikale und horizontale Trennung. Schrift 85/100/125/150/175/200 %, Anzeigegröße klein/Standard/groß, Hell/Dunkel und beide Farbschemata. Relevante Grenzpaare je Fall, kein kartesisches Testprodukt. Jedes eigenständige [Bedienziel](https://developer.android.com/develop/ui/compose/accessibility/api-defaults) mindestens 48×48 dp ohne überlappende Hitboxen. Volle Namen, Rollen, Zustände, Überschriften, Auswahl und Live-Regionen; Tastatur, D-Pad, TalkBack, Eingabe, Zurück und sichtbarer Fokus. Kein Eingriff in Bridge, IPC, Protokoll, Media-Player, Systemrotation oder App-Update. **R2-5-Abgrenzung für alle sechs Pakete:** ausschließlich Kotlin und Android-Ressourcen, keine gemeinsam beschriebenen Dateien oder neuen Anforderungen an den nativen Port.

**Übergabereihenfolge.** G-AND-1 und der Schutzparameter von G-AND-5 bilden gemeinsam den ersten K0-Schritt, bevor eine Pane-Grenze verschoben wird. Danach G-AND-1 und G-AND-3 auf denselben sicheren Inhaltsbereich abstimmen. G-AND-2 nutzt die Messhelfer aus G-AND-1. G-AND-5 stellt die Auswahlmessung für G-AND-4 bereit, G-AND-4 bleibt Eigentümer der Bildschirmaufrufer. G-AND-6 kann unabhängig arbeiten; es importiert keine UI-Zustände des Hauptprozesses.

### 4.1 G-AND-1 · K0-Fensterschutz und adaptive Dateiansicht

**Arbeitspunkte:** `R1-6-001`, `R1-6-004`, `R1-6-005`, `R1-6-006`, `R1-6-007`, `R1-6-012`, `R1-6-013`.

**Zieldateien:** `U/files/FilesScreen.kt`, `U/files/FilesViewModel.kt`, `U/files/FilesOverlays.kt`, `U/files/FilesModels.kt`, `U/files/FileActions.kt`, `U/files/FilesSheets.kt`, `U/files/FileDialogs.kt`, `U/files/FilesTopBar.kt`, `U/files/FileRow.kt`, `U/files/FilesBars.kt`, `U/files/FolderSearch.kt`, `U/files/ContentSearchPage.kt`, `U/trash/TrashScreen.kt`, `U/picker/LocationPickerDialog.kt`, `U/transfers/TransfersSheet.kt`, `U/viewer/MediaViewer.kt`.

**Neue Module:** `+U/files/VisibleFilePanes.kt`, `+U/files/FilesSensitiveContent.kt`, `+U/files/BrowserFooter.kt`, `+U/common/AdaptiveRegions.kt`.

**Abhängigkeit / Schutz:** S5, S8, S9. Erster Schritt K0 vor jeder Breitenänderung. `VisibleFilePanes` und `FilesSensitiveContent` bilden die gemeinsame Quelle; `AdaptiveRegions` stellt M für die App bereit. G-AND-3 liefert den äußeren Rahmen, G-AND-5 schützt die dort verantworteten Dialoge. Keine neue globale Screenshot-Sperre.

- **R1-6-001 · A01 · K0.** Pro Komposition **ein** synchroner Snapshot aus Layoutplan, `paneTabs`, `activePane` und tatsächlich auflösbaren Tabs. Bei zwei sichtbaren Bereichen die beiden Zuordnungen mit ihren echten Indizes, sonst den wirksam angezeigten Tab. Verfügbare Platzhalter oder noch nicht aufgelöste IDs nicht umnummerieren. Exakt diesen Snapshot zeichnen und auf Klartext prüfen; bis zum Wechsel auch sichtbaren Altinhalt abdecken. `listing.location` und für noch sichtbare Titel/Übergangsdaten `tab.location` samt Tresorherkunft berücksichtigen, nicht nur `activeTab` oder den nachgelagerten `setPanes`-Effekt. Solange mindestens ein dargestellter Tab oder sichtbares Datei-Element (z. B. Editkarte) Tresorinhalt hat, an stabiler Stelle **einen** `SecureWindow()`-Halter komponieren. Kein manuelles `clearFlags`, keine Reaktion erst nach dem Zeichnen. Bestehende Referenzzählung in `U/vaults/SecureWindow.kt` pro Window unverändert, auch bei Rotation und verschachtelten Haltern.
- **Eigene Fenster:** `TabsSheet` wertet alle angebotenen Tabs einschließlich verdeckter Tresortabs aus. `ModalBottomSheetProperties` bzw. `DialogProperties` mit [`SecureFlagPolicy.SecureOn`](https://developer.android.com/reference/kotlin/androidx/compose/ui/window/SecureFlagPolicy) sobald eigener sensibler Inhalt möglich ist, sonst bestehende Vererbung. Gilt für Eigenschaften, Dateiname, Löschen, Konflikt, Entpacken, Bearbeitungskonflikt, Ladefortschritt, Bericht, Ortspicker samt Namensdialog, Übertragungen und Details, Medienansicht sowie für Textansicht, Bestätigung und Spiegeln in G-AND-5. Herkunft bei Erzeugung mitgeben, falls nur ein Name/Text im Modell steht; nicht aus angezeigtem Namen ableiten. Unklarer Herkunftsstatus eines potenziell sensiblen Inhalts bleibt geschützt. Eigener Schutz vom ersten bis zum letzten sichtbaren Frame einschließlich Ausblendung, auch ohne aktiven Tresor-Pane. Lokale reine Ansichten danach wieder ohne zusätzlichen Halter.
- **R1-6-004 · A04.** Nach Rail und sicheren Rändern lokal messen. E: zwei Panes bevorzugt, Zielminimum je 320 dp, Trennlinie 1 dp. Dauerhafte Orte (280 dp) nur bei `W ≥ 921 dp` netto, darunter bisheriger Drawer mit sichtbarer „Orte“-Taste **auch im Split**. Beispiel ohne Insets, Rail 80 dp: 840 → 760 lokal → 379,5 je Pane; 915 → 835 → 417; 1200 → 1120 mit Orten → 419,5. Bei <641 dp netto bzw. vertikaler Trennung mit einer Seite <320 dp zunächst auf die Rail verzichten, dann zwei logische Bereiche direkt umschaltbar, nur den gewählten zeichnen. C/M ein sichtbarer Browser wie bisher. Keine Tabs schließen, keine Pane-ID umhängen, `otherPaneLocation` im logischen Split behalten. Auswahl: Zähler bei Bedarf über Aktionen; Auswahl aufheben, Kopieren, Ausschneiden, Löschen, Teilen, ⋮ jeweils 48 dp, bei <288 dp freiem Platz erste und letzte Aktion fest, Mittelgruppe horizontal scrollbar. Pfad horizontal erreichbar, Filteroptionen unter dem Feld, kein Verstecken von Schreibsperren.
- **R1-6-005 · A05.** `Einzug = min(16 × Tiefe, max(0, W − festeBreite − 96))` dp, festeBreite schließt Ränder, Klappziel, Symbol, Warnung und Menü ein. Bei Platzmangel Metadaten unter den Namen, danach dekoratives Symbol zurücknehmen. Vollname und Tiefe ansagen, Ein-/Ausklappen eigenes 48-dp-Ziel. Zeile und `PlaceholderRow` gleiche Mindesthöhen 48 kompakt/60 normal, darüber mit Schrift wachsen. Sortierung, Baumzustand und `AppPrefs.compact` unverändert.
- **R1-6-006 · A06.** `BrowserFooter` reserviert Kopf, eine vollständige Dateizeile, Transferzugang und „Hier einfügen“ samt Löschen der Zwischenablage. Nur im Rest scrollen Zugriffshinweis und bis zu 100 Änderungen mit stabiler Bearbeitungs-ID; bei <48 dp Rest über „Geänderte Dateien ({n})“ zwischen Liste und Änderungen im selben Bereich wechseln. „Verwerfen“ und „Hochladen“ bleiben an der richtigen Datei; Rückkehr ohne automatische Aktion. Keine neue Berechtigungsabfrage.
- **R1-6-007 · A07.** Ansichtsoptionen und Eigenschaften nach M, Schlüssel/Wert bei Engstelle untereinander, Orte einzeln in ursprünglicher Reihenfolge und ungekürzt. „Pfad kopieren“ im Fuß kopiert die vollständige Auswahl. Sortierung und direkte AppPrefs-Wirkung, Fortschritt, Fehler und Abbruch beim Schließen erhalten.
- **R1-6-012 · A12.** Bestehenden DeleteDialog mit scrollbarer Warnung, separaten 48-dp-Zeilen für Ordner und endgültiges Löschen sowie festem Zähler/Fuß. `withFolders=false`, `permanent=!canTrash`, `total = withFolders ? countWithFolders : count`; Löschen nur bei `total>0`. Keine Änderung der äußersten Auswahl, Papierkorb- oder vorhandenen Bestätigungspfade.
- **R1-6-013 · A13.** Ordnersuche, Inhaltssuche und Papierkorb rechnen M genau einmal als Endpolster des Listencontainers ab; Ordnersuche zusätzlich oberhalb der IME. Scrollreserve für die unterste Aktion, keine doppelte Unterkante in C. Zurück lässt laufende Suche bestehen, Abbrechen beendet sie.

**Deterministische Abnahme · G-AND-1**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A01` | Tresor links, lokal rechts: Fokuswechsel und Resize vor setPanes ohne Flag-Lücke. Verdeckter Tresortab im Sheet → SecureOn. Zweiter Halter: 2→1 bleibt geschützt, erst 1→0 frei. Rein lokales Fenster ohne zusätzlichen Schutz. |
| `A04` | 839→840→915→1200→839 dp, Rail 80 dp ohne Insets: zwei Bereiche ab 840, Orte erst bei Passung, alle sechs Ziele erreichbar. Drawer, aktive ID und Vorschlagsort stimmen nach Falzwechsel. |
| `A05` | 360 dp, Tiefe 13 und 100: mindestens 96 dp Namensplatz bei ausreichender Restbreite, Klappziel 48 dp, Platzhalter und Zeile ≥48/60 dp. Tiefe und Auswahl unverändert. |
| `A06` | 100 Bearbeitungen, laufender Transfer und Clip bei 915×412: Dateizeile und Einfügen erreichbar; letzte Änderung gezielt hochladen, kein Verwerfen durch Reflow. |
| `A07` | 200 Orte bei 200 %: letzter Ort und alle Sortieroptionen erreichbar, Kopie vollständig, bestehender Task-Abbruch beim Schließen genau einmal. |
| `A12` | Nur Ordner: Löschen zunächst gesperrt. Checkbox im scrollbaren Bereich → korrekter Zähler und nur äußerste Auswahl. Neuöffnung wieder false, Bestätigungszahl unverändert. |
| `A13` | Bar/Rail und Gesten-/Dreitastennavigation: letzte Zeile vollständig oberhalb des belegten Randes, auch bei IME. Kein doppelter Abstand, Back ≠ Suchabbruch. |

### 4.2 G-AND-2 · Tresorziel, sichere Eingabe und Versionswiederherstellung

**Arbeitspunkte:** `R1-6-002`, `R1-6-003`, `R1-6-008`.

**Zieldateien:** `U/vaults/VaultSyncSheet.kt`, `U/vaults/VaultSettingsScreen.kt`, `U/vaults/VaultUnlockSheet.kt`, `U/sync/VersionsScreen.kt`.

**Neue Module:** `+U/vaults/VaultSyncTarget.kt`.

**Abhängigkeit / Schutz:** S5, S8, S9; M aus G-AND-1. Keine Änderung an `VaultApi`, `SyncApi` oder Entsperrverfahren.

- **R1-6-002 · A02.** Ein bestätigter Zustand `Replica | Site(id) | Location(locator)` je Quellstandort. Beim Ordnerklick einen neuen Entwurf `LocationPending(with=null)` öffnen, „Einrichten“ währenddessen deaktiviert. Bisherige bestätigte Variante getrennt halten. Nur `onPick` übernimmt Typ **und** vollständigen Lokator atomar; Abbruch verwirft den Entwurf und zeigt die vorherige gültige Wahl, Name und Richtung. Auswahl einer neuen Variante löscht den alten Nutzwert, Replica sendet null. Verspätete Ergebnisse bei gewechseltem Standort oder geschlossenem Picker verwerfen. Vor dem Aufruf Variante, Argumente und Richtung einfrieren; nur `replica`, `site`, `location` und unveränderte Richtungen `both`, `a2b`, `b2a` übergeben. Kein lokaler Pfadparser.
- **R1-6-003 · A03.** Pro Öffnung eigene Auswahl an Job, Versionstoken und Öffnungsinstanz binden, auch bei derselben Version nach Abbruch. Fehlende Seite beginnt immer mit `a`. Ziel oberhalb des vollständigen Pfads: „Wiederherstellung: Quelle“ bzw. „Wiederherstellung: Ziel“. Nur ohne explizite Seite die beiden vorhandenen Optionen anbieten. `version.side` hat Vorrang. Beim Bestätigen angezeigte effektive Seite **vor** Schließen und Coroutine erfassen; Archiv, Vorsicherung, Task-Abbruch und Einzelbestätigung erhalten.
- **R1-6-008 · A08.** Passwortänderung, Entsperren und Sync-Einrichtung verwenden M. Eingabe und Fehler im Scrollkörper, Aktion und Abbruch im Fuß. Fokus auf erstes fehlerhaftes Feld, alle Chipoptionen umbrechen. `SecureOn` für sensible Sheets, `NoAutofill`, `ClearOnStop`, bestehende Gerätebestätigung, Busy-Sperre und Löschen der Eingaben unverändert. Kein Geheimnis in `rememberSaveable`, Logs oder neuer Persistenz.

**Deterministische Abnahme · G-AND-2**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A02` | Site S → Ordner → Abbruch: nie location(S), Zustand wieder Site S. Im Picker null Submit. Gültige Wahl liefert vollständigen Locator samt Verbindung, Replica liefert null. |
| `A03` | Legacy b → Abbruch → dieselbe Version neu: a angezeigt und übergeben. Explizites b unverändert, langer Pfad scrollbar, genau eine Vorsicherung über bisherigen Auftrag. |
| `A08` | 915×412, 210 dp IME und 200 %: letztes Passwortfeld, Fehler, letzte Zielwahl, Aktion und Abbruch erreichbar. Hintergrundwechsel löscht Geheimnisse gemäß Bestand. |

### 4.3 G-AND-3 · App-Rahmen, Rückwege, Ziele und Geräte

**Arbeitspunkte:** `R1-6-017`, `R1-6-018`, `R1-6-019`, `R1-6-027`, `R1-6-028`, `R1-6-029`.

**Zieldateien:** `U/AppRoot.kt`, `U/more/MoreScreen.kt`, `U/settings/SettingsScreen.kt`, `U/settings/LanguagePacksScreen.kt`, `U/vaults/VaultsScreen.kt`, `U/vaults/VaultCompareScreen.kt`, `U/vaults/VaultCompareDetail.kt`, `U/share/ShareScreen.kt`, `U/share/SharePeers.kt`, `U/share/ShareDeviceCard.kt`, `U/share/RightsEntryPoints.kt`, `U/share/RightsModel.kt`, `U/share/ShareViewModel.kt`, `U/share/ShareConfirmationDialogs.kt`, `U/share/ShareDialogHost.kt`.

**Neue Module:** `+U/settings/SettingsDestination.kt`, `+U/settings/LanguagePackImport.kt`, `+U/share/RequestVisibility.kt`, `+U/share/ScreenDeviceLoad.kt`, `+U/share/AccessState.kt`.

**Abhängigkeit / Schutz:** S6, S8, S9. G-AND-1 liefert M und lokalen Pane-Plan. Kein Umbenennen von `MainTab.Share`, AppNav- oder MoreRequests-Zielen, kein zusätzlicher Intent oder automatische Aktion an einer Gegenstelle.

- **Zulieferung A04/A13:** C und M mit vier beschrifteten Zielen unten; M bei Höhe <480 dp und E mit Rail, wenn mindestens 320 dp Inhalt (E mit Split 641 dp) und vollständige Beschriftungen passen. Andernfalls Bar, bei zu schmalen Labels eine horizontal scrollbare Zielzeile mit aktivem Ziel in Sicht. Rail bei geringer Höhe vertikal scrollbar. Bar/Rail nur einmal insetten, verbleibende Fläche an Inhalt geben. Badge an derselben Stelle des Zielicons. Keine doppelte Fensterklassenabfrage in Files.
- **R1-6-017 · A17.** Tiefster aktiver Zustand gewinnt. [BackHandler](https://developer.android.com/reference/kotlin/androidx/activity/compose/BackHandler.composable) an den konkreten Besitzern, aktiviert über `enabled`, nicht pauschal in jedem `SubPageScaffold`. Dismiss von Sheet/Dialog und lokaler IME zuerst. Derselbe Callback wie der jeweilige Pfeil: Sprachpakete → Darstellung; Lizenzen → Info → Diagnose, Fehlerprotokoll → Diagnose; Zeilenmerge → Detail → Vergleich → Tresorliste. `VaultsHost` auf `VaultPage.List` ruft **den übergebenen** `onBack` auf: im Einstellungszweig „Dieses Gerät“, unter Mehr den vorhandenen Rückweg. Unterseiten des Hosts zunächst zur Liste. Erst danach Hauptziel bzw. aufrufende Mehr-Seite. Kein implizites Anwenden oder doppelter Pop.
- **R1-6-018 · A18.** `RequestVisibility` trennt offene Anzahl von ungesehener Anzeige. `CoreEvent.ShareRequest.count` ist ein gemeldeter Stand, nicht aufaddieren; unabhängig vom Tab übernehmen. Mit neuem, gültigem Status nach `canAccept || canReject` und Identität abgleichen; alte Antworten dürfen kein neueres Ereignis quittieren. „1 neue Anfrage“ bzw. „{n} neue Anfragen“ auf Bar und Rail. Erst nach echter Sichtbarkeit der aktuellen Anfragen im aktiven, nicht verdeckten `ShareBlock.Requests` (Listenschlüssel, sichtbarer Ausschnitt und aktuelle Revision) als gesehen werten, nicht bei Tabwahl, Vorabkomposition oder bloßem Scrollstart. Ein bestätigter leerer Stand löscht erledigte Einträge. Offene Anfragen bleiben erreichbar, `ShowShareRequests` springt in Geräte. Keine automatische Annahme oder Ablehnung.
- **R1-6-019 · A19.** `AccessState` trennt Erstladen, Stand, Lesefehler und Aktionsfehler. Vor `facts ?: return` „Zugriffsstand nicht lesbar: {Grund}“ und „Erneut laden“. Nach Erfolg nur Lesefehler löschen. Leerfilter berücksichtigt Hinweise, sichtbare Lücken, fehlenden Speicherzugriff, `reconfirm`, `workerError` und Aktionsfehler. Letzten gültigen Stand bei Ausfall kennzeichnen. Bestehender 15-s-Takt nur bei STARTED, `reloads` für Wiederholung, Abbruch weiterreichen. Rechte und Bestätigungsregeln unverändert.
- **R1-6-027 · A27.** `SettingsDestination` setzt bei explizitem neuem Ziel in einem Übergang Detailzustand und `languagesOpen` zurück und wählt Updates → Updates, Hintergrund → Hintergrund, Launcher → Integration/Launcher. Mehr übernimmt die Zustellung einmal und hält das Ziel bis zum sichtbar positionierten Abschnitt; `onFocusHandled` nur für die aktuelle Anforderung. Wiederholte gleichlautende Intents als neue Zustellung erkennen, alte Abbrüche nicht nachquittieren. Keine doppelte Konsumierung in Eltern- und Kindansicht. `LanguagePackImport` bindet bereits gestarteten Import an den überlebenden Settings-Host, nicht an den verschwindenden Sprachdetail-Scope. Bestehende Updateprüfung nur bei bisheriger Bedingung, kein neuer Abruf durch Reflow.
- **R1-6-028 · A28.** `ScreenDeviceLoad` separat für `ScreenApi.devices()`: Laden, Erfolg leer/befüllt, Fehler mit/ohne letzten Erfolg. Meldung „Bildschirmgeräte konnten nicht geladen werden: {Grund}“, ggf. „Letzter Stand – nicht aktuell“, „Erneut laden“. Aktualisierung bei Statuswechsel beibehalten, nur aktuelle Generation übernehmen. Treffer nach Relation, Beziehungs-ID und Geräte-ID gemäß vorhandener Zuordnung; `control=off` unterdrückt Steuerung, unbekannt ist nicht gleich „off“. Kein Erfinden einer Fähigkeit, keine neue Freigabe, keine Lockerung der Hostprüfung. Funktionierende Altaktionen nicht aufgrund eines Lesefehlers entfernen.
- **R1-6-029 · A29.** Abschnitt 2.1 auf Karte, Verbindungseinstieg, Rechtehinweise, Kopierlabel, Menü, Fehler, Erneuerung und vorhandene Bestätigungen anwenden. Nur deutsche Anzeige ändern; `Direct` als technischer Wert bleibt. Der Serverbereich folgt unter „Dieses Gerät“ auf die Gerätekarte.

**Deterministische Abnahme · G-AND-3**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A17` | Back und Pfeil je Ebene gleich: Merge → Detail → Vergleich → Liste → Dieses Gerät. Aus Mehr: Liste → bisheriger Aufrufer. Sprache, Lizenzen und Fehlerprotokoll verlassen nur die oberste Ebene. |
| `A18` | Zwei Anfragen bei Darstellung, dann Dateien und Einstellungen: Badge 2 auf Rail und Bar bis zur Sichtbarkeit, auch nach unterbrochenem Scroll. Gesehene offene Anfragen bleiben bearbeitbar. |
| `A19` | Erstfehler sichtbar, Erfolg nach simulierten 15 s löscht nur Lesefehler; alleinstehendes reconfirm bzw. workerError bleibt sichtbar. Wiederholen startet genau einen Lesezyklus. |
| `A27` | Sprachpakete offen: ShowUpdate, ShowBackgroundSettings und ShowLauncherSettings einzeln und wiederholt zustellen. Korrektes Ziel sichtbar, einmal quittiert, laufender Import nicht abgebrochen. |
| `A28` | Erstfehler ≠ leerer Erfolg; Fehler nach Erfolg kennzeichnet Altstand. Wiederholen ersetzt nur aktuelle Generation, control=off bietet keine Steuerung, unbekannter Status unverändert. |
| `A29` | Texte exakt nach 2.1, angezeigter Pfad führt zum Serverfeld, SMB sichtbar. Direkt-Code in Anzeige konsistent, kopierter Code und Intent-Token bytegleich. |

### 4.4 G-AND-4 · Maschinenanmeldung und Fernbild

**Arbeitspunkte:** `R1-6-009`, `R1-6-010`, `R1-6-014`, `R1-6-025`.

**Zieldateien:** `U/login/LoginViewScreen.kt`, `U/screen/ScreenViewScreen.kt`, `U/screen/ScreenTouch.kt`, `U/screen/ScreenViewBars.kt`, `U/screen/FamilyScreen.kt`, `U/screen/ScreenTilesScreen.kt`, `U/screen/ScreenViewDelivery.kt`, `U/screen/ScreenChainInfoText.kt`.

**Neue Module:** `+U/login/LoginViewport.kt`, `+U/screen/ScreenViewport.kt`, `+U/screen/ScreenActionFooter.kt`, `+U/screen/ScreenChainDetails.kt`.

**Abhängigkeit / Schutz:** M, S5, S8, S9. `ScreenViewScreen.kt` (908 Zeilen) vor Erweiterung um Geometrie, Aktionsfuß und Diagnosedetails entlasten. Keine neue Sitzung, Berechtigung, Decoderwahl oder neue Anforderung an eine Gegenstelle. G-AND-5 spezifiziert die Intervall- und Dialogregeln A20/A22; hier allein die Integration in FamilyScreen und ScreenTilesScreen.

- **R1-6-009 · A09.** `LoginViewport` reserviert zuerst „Beenden“ und „Schließen“, dann das Bild. Bei sicherer Breite ≥640 dp und Höhe <480 dp links die Zeichenfläche, rechts 280 dp für scrollbare Identität, Benutzer, PIN, Status, Sitzungsdaten, Rechte, Generationen und Werkzeuge mit eigenem Fuß. Sonst kompakter Kopf, Detailkörper oberhalb des Bilds auf maximal 40 % des Restes begrenzen. Bildziel mindestens 96 dp Höhe, bei weniger nutzbarer Höhe Rest vollständig für Bild und direkt umschaltbare Details statt Bildhöhe null. „Tastatur“, SAS und „Neuen Kontext starten“ unter bisherigen Bedingungen. Token, Gerätebindung, Steuerrecht, transparente Eingabebrücke, ON_PAUSE und Freigabe gedrückter Tasten erhalten. Beenden trennt, Schließen verlässt wie bisher die Ansicht.
- **R1-6-010 · A10.** Eine unveränderliche `ScreenViewport`-Momentaufnahme in **View-Pixeln** für Surface, Bitmap, Cursor, Sichtbarkeit und Rücktransformation. Je Achse normierter Mittelpunkt `u = (V_alt/2 − Ursprung_alt)/B_alt`, beim ersten gültigen Bild 0,5. Neue Bildgröße B aus `contentSize` mit unverändertem Zoom/1:1, `p = clamp((0,5−u)×B, −max(0,(B−V)/2), +max(0,(B−V)/2))`. Ursprung `round((V−B)/2+p)` vor Zeichnung und Sichtbarkeitsprüfung. Bei Nullmaßen keine Division, letzten gültigen Fokus behalten. Bestehende Resetfälle bei explizitem Modus-/Quellenwechsel erhalten. [Gestenschlüssel oder rememberUpdatedState](https://developer.android.com/reference/kotlin/androidx/compose/ui/input/pointer/pointerInput.modifier) binden Maße, Modus und Seitenverhältnis; bei abgebrochener Steuerung Releases, kein hängenbleibender Tastendruck. Echte Unsichtbarkeit weiterhin melden, keine künstliche `hiddenSinceFrame`-Phase wegen alter Offsets.
- **R1-6-014 · A14.** Ein sicherer unterer Container, nicht zwei übereinander gezeichnete Boxen. Bei beendeter Sitzung zuerst Neuverbinden (nur ohne Familie) und Schließen, danach bei `family == null && immersive && barVisible` „Vollbild verlassen · Zurück / Randgeste“ in eigener Zeile. Im laufenden Vollbild nur die bisherige Vollbildaktion unter derselben Bedingung. Bei extremer Höhe M, kein Verbergen eines aktiven Abschlusses. Familienmenü 8 dp vom sicheren oberen Startpunkt; Größenformular, Fensterdiagnose und Mitgliederliste nach M. Rastertitel und Schließen vor Intervallen, Rasterende oberhalb der Systemleiste. Bild selbst darf randfüllend bleiben. Randgeste, F11, Back-Stufen und Host-Eingabe unverändert.
- **R1-6-025 · A25.** Vorhandene Infozeile für Codec, Decoder, Rate, Pfad, Übertragung und Fallback behalten. Im vorhandenen Diagnosebereich aufklappbar „Bildkette“ mit „Zeitwerte“ und „Stationen“, begrenzte scrollbare Liste in Lieferreihenfolge. `ScreenSessionState.stats` ist bereits ein optionaler Roh-Snapshot; `DeliveryReport.of` verarbeitet Teile von `chain`. Nur typgeprüfte optionale Werte aus `frameTiming` und `stations` ergänzen. Feldschema, Einheiten und Verfügbarkeit je Gegenstelle sind in der freigegebenen Lesefläche **nicht vollständig belegt**. Vor Implementierung Portvertrag durch die Integration an den Datenproduzenten prüfen lassen; keine Schlüssel, Stationen oder Zeiteinheiten erfinden. Bei fehlenden, ungültigen oder unbekannten Werten „nicht gemeldet“, bestätigte Null ist null im vertraglichen Maß. Keine freie Roh-JSON-Ausgabe, Logs, Telemetrie, Persistenz oder Annahme über Fortsetzung ohne Schlüsselbild.

**Deterministische Abnahme · G-AND-4**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A09` | 915×412 mit IME und Challenge: Bildhöhe ≥96 dp bei ausreichendem Rest, vollständige PIN und Beenden erreichbar. Fehlendes Recht sperrt SAS; Pause löst gedrückte Tasten. |
| `A10` | 16:9 Fit, Zoom 3, 1200×800 mit panX=+1200 → 360×640: Breite 1080, panX=+360, links 0. Vorwärts-/Rückabbildung ≤1 px Abweichung, kein Reconnect. |
| `A14` | Beendet + immersiv + Leiste sichtbar: drei disjunkte Aktionsrechtecke ohne Familie, kein Reconnect bei Familie. Menü und letzte Rasterzeile außerhalb Cutout und Systemleisten. |
| `A25` | Vertragsfixture mit zwei Stationen, echter Null und fehlendem Zeitwert: Reihenfolge, Einheiten und „nicht gemeldet“ getrennt. Altpeer ohne Felder: bestehende Infozeile, kein Fehler. |

### 4.5 G-AND-5 · Entscheidungsgrundlagen, Formulare, Analyse und Textsuche

**Arbeitspunkte:** `R1-6-020`, `R1-6-021`, `R1-6-022`, `R1-6-023`, `R1-6-024`.

**Zieldateien:** `U/common/ConfirmDialog.kt`, `U/vaults/VaultOpenPolicy.kt`, `U/connections/ConnectionsScreen.kt`, `U/sync/MirrorDialog.kt`, `U/sync/BlockDialog.kt`, `U/analytics/AppDetailDialog.kt`, `U/share/FamilyTargetsDialog.kt`, `U/onboarding/StartupScreens.kt`, `U/analytics/ScanPages.kt`, `U/connections/ConnectionForm.kt`, `U/settings/BackgroundSettings.kt`, `U/analytics/AnalysisOverview.kt`, `U/analytics/AnalysisScreen.kt`, `U/analytics/TreemapView.kt`, `U/analytics/AnalysisParts.kt`, `U/viewer/TextViewer.kt`.

**Neue Module:** `+U/common/MeasuredChoice.kt`, `+U/viewer/TextFindBar.kt`.

**Abhängigkeit / Schutz:** M und Sensitivitätsvertrag aus G-AND-1, S5, S8, S9. G-AND-4 besitzt ausschließlich die zugehörigen Bildschirmdateien. Keine Änderung der fachlichen Handlung, Prüfung, Auftrags- oder Suchlogik.

- **R1-6-020 · A20.** Bestehenden Textslot von `ConfirmDialog` scrollbar, Bindung und Vertrauensgrenze aus `VaultOpenPolicy` vollständig lesbar; Widerruf und Dokumentanbieterwirkung nicht zusammenfassen. „Entfernt“ zeigt alle betroffenen Sync-Jobs einzeln. Spiegeln: beide Orte, laufender Fortschritt, Ergebnis und geschützte Auslassungen vollständig, Auftrag nur nach bestehender Auswahl speichern. BlockDialog: einmalige Freigabe ausschließlich für bisher zulässigen Stopptyp und genau diesen Stand. AppDetail: alle Größen und Paketname; App-Info nur lokal. FamilyTargets: alle Beziehungen mit eigener Ziel-ID, Fensterdiagnose mit Revision, Mitgliedern und Grenzen über G-AND-4. Große Listen lazy, Überschrift bei Platzmangel in den Körper. Bestehende Aktionsslots und Abbruchpfade bleiben. Schutzparameter von A01 für sensible Bestätigung, Spiegelziel und Fortschritt nutzen.
- **R1-6-021 · A21.** Startfehlertext in begrenztem Körper, „Protokoll teilen“ und „Erneut“ im umbruchfähigen Fuß. Nur explizites Teilen übergibt das Protokoll; Erneut startet wie bisher den Kern. Analyse-/Duplikatscan mit sichtbarem Fortschritt, scrollbaren vollständigen Meldungen und „Abbrechen“ mit bisheriger Freigabe. Statusänderung zugänglich ansagen. Zurück lässt den Scan laufen.
- **R1-6-022 · A22.** `MeasuredChoice` prüft jedes Label mit realer Schrift, Innenabstand und möglichem Auswahlzeichen gegen die einzelne Segmentbreite. Passt ein Label nicht, gesamte Gruppe in gestapelte Einzelauswahl mit denselben Werten, Gruppenrolle und 48-dp-Zeilen wechseln. Fünf Protokolle, zwei SFTP-Authentisierungen und drei Hintergrundmodi vollständig. Moduswechsel genau einmal an AppPrefs und `BackgroundController.apply`. Analysechips „Kacheln“, „Größte Dateien“, „Nach Dateityp“ umbrechen. Im Raster „Aktualisierung“ über den vier Intervallen 500/1000/2000/5000 ms, alle Werte erreichbar. Keine abgeschnittenen Optionen oder neue Untermenüs.
- **R1-6-023 · A23.** `tilesOf` und `squarify` bleiben Quelle von Flächen, Zeichnung und direktem Treffer. Dieselbe Zuordnung kennzeichnet zugängliche Aktionen mit vollem Namen, Größe und Anteil. Für jede öffnungsfähige Kachel eigene disjunkte ≥48-dp-`ChildRow` mit demselben `vm.open(child)`, sichtbarem Fokus und Zuordnung zur Grafik. Keine Hitbox über die Grenze einer benachbarten Kachel ausdehnen; direkter Grafik-Tap bleibt als zusätzlicher präziser Weg erhalten. Schätzungen und Aggregat sind nicht öffnungsfähig. Beschriftung gegen tatsächlich verfügbare Fläche messen. Keine Änderung der Bezugsgröße, Schätzwerte, Sortierung oder Navigation.
- **R1-6-024 · A24.** `TextFindBar`: erste Zeile Suchfeld mit IME-Suche, unmittelbar anschließend „Zurück“ und „Weiter“ (eigene Zeile, falls die Messung es verlangt). „Regex“ und „Groß/Klein“ als jeweils **eine** mit Label schaltbare 48-dp-Einheit, umbrechen. Trefferhinweis in eigenem mehrzeiligen Bereich mit höflicher Live-Ansage: „Nicht gefunden“, „Zeile {n}“, „Zeile {n} (Suche am Dateianfang fortgesetzt)“ bzw. „Zeile {n} (Suche am Dateiende fortgesetzt)“ nach Richtung. Musterwechsel entwertet alten Trefferhinweis. Suche, Regex, Groß-/Kleinschreibung, Markdown, Zurück-Priorität unverändert. Textfenster und zugehörige Unterfenster gemäß A01 schützen.

**Deterministische Abnahme · G-AND-5**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A20` | 200 %: letzte Bindungszeile, 50. Job, Spiegel-Auslassung, Blockgrund, App-Gesamtwert, letzte Beziehung und letztes Mitglied lesbar. Keine zusätzliche Freigabe, lokales App-Info-Ziel nicht remote. |
| `A21` | 80 Meldungszeilen bei 412 dp Höhe: Erneut, Protokoll teilen und Scanabbruch erreichbar. Back triggert keinen Abbruch, Retry teilt kein Protokoll. |
| `A22` | 360 dp bei 200 %: 5 Protokolle, 2 Auth-Optionen, 3 Modi, 3 Analyseziele und 4 Intervalle vollständig; Messgrenze ±1 dp wechselt Darstellung ohne Callback. |
| `A23` | 99:1 auf 328×240: kleine Kachel etwa 787 dp²; Touch auf echter Kachel und 48-dp-Listenaktion öffnen denselben Ordner. Aggregat nicht aktiv, Summe und Nachbarfläche unverändert. |
| `A24` | 336 dp Nutzbreite: Regex, Groß/Klein, Zurück und Weiter disjunkt; Trefferwechsel über Dateiende und -anfang vollständig angesagt. IME-Suche bleibt vorwärts. |

### 4.6 G-AND-6 · Launcher, Seitenanzeige und Geräte-Widget

**Arbeitspunkte:** `R1-6-011`, `R1-6-015`, `R1-6-016`, `R1-6-026`.

**Zieldateien:** `L/ui/HomeScreen.kt`, `L/ui/HomePager.kt`, `L/ui/ItemMenu.kt`, `L/model/GridGeometry.kt`, `L/se/SeLayers.kt`, `L/widgets/WidgetPicker.kt`, `R/layout/devices_widget_row.xml`, `K/widget/DevicesWidgetViews.kt`.

**Neue Module:** `+L/ui/IndicatorStyle.kt`, `+L/ui/LauncherPanelBounds.kt`.

**Abhängigkeit / Schutz:** S4 sinngemäß für Projektionen, S8, S9. Gleiches Messprinzip M, eigene Fenster- und Prozessgrenze, keine AppPrefs im Launcher. Keine Änderung der Anbieteraktivierung, Bindung, Berechtigungsfolge, Widget-IDs, Bridge oder des Updateintervalls.

- **R1-6-011 · A11.** `LauncherPanelBounds` leitet Höhe aus dem lokalen sicheren Rechteck ab, regulär höchstens 80 %, bei IME oder knappem Rest bis zur vollständigen sicheren Höhe. Kopf und umbruchfähiger Fuß vor der gewichteten Liste messen. se-Auswahl: „Schließen“ und bei vorhandenen Daten „Hinzufügen“, letzteres nur bei Auswahl. Widget-Picker: Suche erreichbar über IME, „Schließen“ fest, Wahl direkt in der Widget-Zeile. Schlüssel, Gruppen, vorhandene Elemente, Seeding und Systemkonfiguration behalten.
- **R1-6-015 · A15.** Kontextmenü bleibt Teil desselben Pointer-Baums. 8 dp Sicherheitsabstand, Wunschbreite 240 dp, Maximum `max(1,Wsafe−16)`. Anker in lokale sichere Koordinaten übersetzen, unterhalb bevorzugen, sonst oberhalb, bei beidseitiger Enge den größeren Raum nehmen und innerhalb des sicheren Rechtecks clampen. Gemessene Zeilenhöhe ≥48 dp, Inhalt vertikal scrollbar. Touch-Slop unterscheidet Scrollen, Tippen und langes Ziehen; Drag nach Übernahme nicht als Tap oder Außenschließen behandeln. Abbruch und Außentipp wie bisher. Keine Kürzung der Shortcuts.
- **R1-6-016 · A16.** `GridGeometry.INDICATOR_DP=48f` als gemeinsames Minimum für HomeScreen, Erstlayout und Ersatzberechnung. Gemessene Höhe `max(48 dp, Labelhöhe + 8 dp)`; reserviertes Band und tatsächlich gezeichnete Taste identisch, kein `requiredHeight` über der Zelle. `areaH = max(1,Hsafe−dockHeight−Band)`, `dockTop = safeTop + areaH + Band`. Derselbe Snapshot für Layout, `setGeometry`, Treffer, Drag-Vorschau, Drop-Zonen, Größenänderung und Dock. `placeLayout` ausschließlich als Anzeigeableitung, keine Rückschreibung durch Resize. Bei vertikaler Enge zunächst bis zu 8 dp Dock-Zusatzabstand abgeben, nicht die Touch-Fläche. „Alle Apps“ rechts mit 16 dp horizontalem Innenabstand, mindestens 48 dp; Punktgruppe im übrigen Raum zentriert. Passt die Gruppe nicht, gleitendes Fenster mit aktiver Seite und nächstliegenden Seiten, bei weniger als drei darstellbaren Punkten „{i}/{n}“ statt Punktreihe. Semantische Gesamtzahl bleibt. Kontrast und Punktformen aus 1 und 2.1, kein Wallpaper-Sampling.
- **R1-6-026 · A26.** `row_root` mit Mindesthöhe 48 dp und wachsender Höhe. Links `row_dot` 10 dp und 8 dp Abstand, rechts vertikale Textspalte mit Gewicht 1. Bei 110 dp und 2×8 dp Außenrand verbleiben **76 dp je Textzeile**, nicht 68 dp für beide zusammen. `row_name` zuerst, 14 sp, ohne Ellipse vollständig umbrechen, nicht auf eine feste Höhe oder Zeilenzahl zwingen. `row_state` darunter, 12 sp, ohne Vorrang vor dem Namen. Zugängliche Vollbezeichnung direkt in `rowViews` aus `row.name` und `row.state` setzen, kein doppeltes Vorlesen. API 30 Service und API 31+ RemoteCollectionItems verwenden denselben Zeilenaufbau. Bestehende Root-Fill-in-Absicht, Template-Token, `row.target.wire()`, Leerzustand, Klickziel und minResizeWidth/-Height 110 dp bleiben. Tatsächlicher Platz und Klickzustellung eines externen Hosts sind nicht gemessen.

**Deterministische Abnahme · G-AND-6**

| Fall | Eingabe → erwartetes Ergebnis |
|---|---|
| `A11` | 100 Auswahlzeilen bei 320 dp Höhe: letzte Zeile erreichbar, Schließen sichtbar; se-Hinzufügen nur bei Auswahl aktiv, Widget-Suche über IME. |
| `A15` | Sieben Aktionen und 320 dp Höhe, Anker an jeder Ecke: letzte Aktion per Scroll, Drag startet keinen Klick, Außentipp schließt ohne Aktion. |
| `A16` | Weißes und schwarzes Wallpaper, unzureichendes dynamisches Paar → Ersatzkontrast 13,31/7,20. Band 48 statt 32 dp reduziert areaH regulär um 16 dp. Keine Überlappung am Dock, gespeicherte IDs/Zellen identisch. |
| `A26` | 110 dp, zwei lange Namen mit gleichem Anfang und 200 % Schrift: Name vor Status erkennbar, Ansage vollständig, Mindestzeile 48 dp, Fill-in-Ziel und Token unverändert. |

## 5. Vollständige Rückverfolgbarkeit der 78 Rohmeldungen

**Leseregel:** Der Grad gilt je Rohmeldung gemäß V1-456. Für einen Cluster zählt die höchste Dringlichkeit seiner Zeilen. Der erste Paketname bezeichnet die Federführung; nachfolgende Pakete liefern ausschließlich ihre in Abschnitt 3 bzw. 4 genannten Dateien. Die Dateispalte zeigt die gemeinsame Zielmenge des jeweiligen Arbeitspunkts, nicht zusätzliche Schreibfreigaben. `D` bezeichnet den gemeinsamen Abnahmefall pro Cluster, `W` und `L` die Desktop-Einzelfälle, `A` die Android-Fälle. Suffixe bezeichnen Teilfälle desselben Gesamtfalls. Alle Sollwerte stehen direkt beim federführenden Paket.

**Ergänzungen aus V1-456 d.4:** `picker.mask_scope` → D08; vier zusätzliche Fehlerfarbdateien → D12; Dreispaltenrechnung im `room_flyout` → D15b; `LayerHost` in `span_area` → L24; innerer `BackHandler` des `VaultsHost` → A17. Keine zusätzliche Roh-ID.

### 5.1 Windows · 20 Rohmeldungen

| Roh-ID | Grad | Punkt | Paket | Zieldateien | Abnahme |
|---|---|---|---|---|---|
| `R1-4-001` | K1 | `DUP-01` | `G-DESK-6`, `G-DESK-5` | `G/lib.rs`, `C/frame_update.rs`, `C/screen_launch.rs`, `C/screen_viewer_app.rs`, `C/family_viewer.rs`, `C/access_consent_ui.rs`, `G/app/mod.rs`, `+C/viewport_policy.rs`, `+C/consent_layout.rs`, `+C/screen_launch_errors.rs`, `C/desktop_surface_app.rs` | `D01` |
| `R1-4-002` | K1 | Einzel | `G-DESK-6` | `+C/viewport_policy.rs`, `+A/windows/viewport_metrics.rs`, `C/frame_update.rs`, `C/screen_viewer_app.rs`, `C/family_viewer.rs`, `C/access_consent_ui.rs` | `W02` |
| `R1-4-003` | K1 | Einzel | `G-DESK-2`, `G-DESK-1` | `C/dialogs.rs`, `C/text_view_ui.rs`, `C/merge_ui.rs`, `+C/dialog_titles.rs` | `W03` |
| `R1-4-004` | K1 | `DUP-02` | `G-DESK-1` | `C/quickshare_send_dialog.rs`, `C/quickshare_ui.rs`, `+C/quickshare_send_body.rs` | `D02a` |
| `R1-4-005` | K1 | `DUP-03` | `G-DESK-2` | `C/frame_keyboard.rs`, `+C/input_owner.rs` | `D03` |
| `R1-4-006` | K1 | `DUP-04` | `G-DESK-1` | `C/folder_conflict_ui.rs`, `C/content_replace_confirm.rs`, `+C/decision_body.rs`, `+C/dialog_regions.rs` | `D04a` |
| `R1-4-007` | K1 | `DUP-05` | `G-DESK-4` | `C/share_apps_ui.rs`, `C/share_apps_catalog.rs`, `+C/surface_catalog_frame.rs` | `D05` |
| `R1-4-008` | K1 | `DUP-06` | `G-DESK-4` | `C/family_viewer_ui.rs`, `+C/family_menu_body.rs` | `D06` |
| `R1-4-009` | K1 | `DUP-04` | `G-DESK-1` | `C/folder_conflict_ui.rs`, `C/content_replace_confirm.rs`, `+C/decision_body.rs`, `+C/dialog_regions.rs` | `D04b` |
| `R1-4-010` | K2 | `DUP-07` | `G-DESK-2` | `C/frame_layout.rs`, `C/central_tabs.rs`, `C/content_search_results_ui.rs`, `C/shell_toolbar.rs`, `C/shell_commands.rs`, `C/vault_glue.rs`, `C/status_errors.rs`, `C/settings_ui.rs`, `+C/workspace_budget.rs`, `+C/results_dock.rs` | `D07a–c` |
| `R1-4-011` | K2 | `DUP-08` | `G-DESK-1` | `C/dialog_geometry.rs`, `A/shared/dialog_geometry_store.rs`, `+C/dialog_resize.rs` | `D08` |
| `R1-4-012` | K2 | `DUP-09` | `G-DESK-1` | `C/job_editor_ui.rs`, `C/sync_partner_editor.rs`, `C/share_access_dialog_ui.rs`, `C/share_access_room_ui.rs`, `+C/access_dialog_body.rs` | `D09` |
| `R1-4-013` | K2 | `DUP-10` | `G-DESK-2` | `C/frame_keyboard.rs`, `C/settings_ui.rs`, `+C/input_owner.rs` | `D10` |
| `R1-4-014` | K2 | `DUP-11` | `G-DESK-1` | `C/quickshare_send_dialog.rs` | `D11` |
| `R1-4-015` | K2 | Einzel | `G-DESK-2`, `G-DESK-3` | `C/shell_toolbar.rs`, `C/view_selection.rs` | `W15` |
| `R1-4-016` | K2 | `DUP-12` | `G-DESK-4` | `C/share_apps_ui.rs`, `C/share_rdp_ui.rs`, `C/share_tcp_ui.rs`, `C/family_picker.rs`, `C/login_viewer.rs`, `C/share_rdp_this_device.rs`, `C/share_rdp_sessions.rs` | `D12` |
| `R1-4-017` | K3 | `DUP-13` | `G-DESK-2` | `C/central_tabs.rs`, `C/omni_accel.rs`, `C/dialogs.rs`, `+C/tab_strip.rs` | `D13` |
| `R1-4-018` | K2 | `DUP-14` | `G-DESK-2` | `C/shell_commands.rs`, `C/menus_sync.rs`, `C/landing.rs`, `C/omni_accel.rs`, `C/support_paths.rs`, `C/share_window_ui.rs`, `+C/command_labels.rs` | `D14` |
| `R1-4-019` | K2 | `DUP-15` | `G-DESK-5` | `C/desktop_surface_grid_ui.rs`, `+C/desktop_grid_projection.rs`, `+C/desktop_room_flyout.rs` | `D15b` |
| `R1-4-020` | K3 | Einzel | `G-DESK-2` | `A/windows/shell_menus.rs`, `C/shell_commands.rs`, `C/dialogs.rs`, `+C/command_labels.rs` | `W20` |

### 5.2 Linux · 29 Rohmeldungen

| Roh-ID | Grad | Punkt | Paket | Zieldateien | Abnahme |
|---|---|---|---|---|---|
| `R1-5-001` | K1 | Einzel | `G-DESK-5`, `G-DESK-4` | `C/desktop_surface_grid_ui.rs`, `C/desktop_surface_input_ui.rs`, `C/desktop_surface_windows.rs`, `C/share_apps_ui.rs` | `L01` |
| `R1-5-002` | K1 | `DUP-03` | `G-DESK-2` | `C/frame_keyboard.rs`, `+C/input_owner.rs` | `D03` |
| `R1-5-003` | K1 | Einzel | `G-DESK-5` | `C/desktop_surface_app.rs`, `D/os/linux_os/x11_surface.rs`, `+D/os/linux_os/x11_placement.rs` | `L03` |
| `R1-5-004` | K1 | Einzel | `G-DESK-5` | `C/desktop_surface_host.rs`, `C/desktop_surface_grid_ui.rs`, `+C/desktop_surface_metrics.rs` | `L04` |
| `R1-5-005` | K1 | `DUP-15` | `G-DESK-5` | `C/desktop_surface_grid_ui.rs`, `+C/desktop_grid_projection.rs`, `+C/desktop_room_flyout.rs` | `D15a+b` |
| `R1-5-006` | K1 | `DUP-01` | `G-DESK-6`, `G-DESK-5` | `G/lib.rs`, `C/frame_update.rs`, `C/screen_launch.rs`, `C/screen_viewer_app.rs`, `C/family_viewer.rs`, `C/access_consent_ui.rs`, `G/app/mod.rs`, `+C/viewport_policy.rs`, `+C/consent_layout.rs`, `+C/screen_launch_errors.rs`, `C/desktop_surface_app.rs` | `D01` |
| `R1-5-007` | K1 | `DUP-07` | `G-DESK-2` | `C/frame_layout.rs`, `C/central_tabs.rs`, `C/content_search_results_ui.rs`, `C/shell_toolbar.rs`, `C/shell_commands.rs`, `C/vault_glue.rs`, `C/status_errors.rs`, `C/settings_ui.rs`, `+C/workspace_budget.rs`, `+C/results_dock.rs` | `D07a` |
| `R1-5-008` | K1 | `DUP-07` | `G-DESK-2` | `C/frame_layout.rs`, `C/central_tabs.rs`, `C/content_search_results_ui.rs`, `C/shell_toolbar.rs`, `C/shell_commands.rs`, `C/vault_glue.rs`, `C/status_errors.rs`, `C/settings_ui.rs`, `+C/workspace_budget.rs`, `+C/results_dock.rs` | `D07b` |
| `R1-5-009` | K1 | `DUP-04` | `G-DESK-1` | `C/folder_conflict_ui.rs`, `C/content_replace_confirm.rs`, `+C/decision_body.rs`, `+C/dialog_regions.rs` | `D04a+b` |
| `R1-5-010` | K1 | `DUP-05` | `G-DESK-4` | `C/share_apps_ui.rs`, `C/share_apps_catalog.rs`, `+C/surface_catalog_frame.rs` | `D05` |
| `R1-5-011` | K1 | `DUP-06` | `G-DESK-4` | `C/family_viewer_ui.rs`, `+C/family_menu_body.rs` | `D06` |
| `R1-5-012` | K1 | `DUP-02` | `G-DESK-1` | `C/quickshare_send_dialog.rs`, `C/quickshare_ui.rs`, `+C/quickshare_send_body.rs` | `D02a+b` |
| `R1-5-013` | K1 | Einzel | `G-DESK-3`, `G-DESK-2` | `C/view_selection.rs`, `+C/selection_target.rs`, `C/frame_keyboard.rs`, `C/omni_accel.rs` | `L13` |
| `R1-5-014` | K2 | `DUP-07` | `G-DESK-2` | `C/frame_layout.rs`, `C/central_tabs.rs`, `C/content_search_results_ui.rs`, `C/shell_toolbar.rs`, `C/shell_commands.rs`, `C/vault_glue.rs`, `C/status_errors.rs`, `C/settings_ui.rs`, `+C/workspace_budget.rs`, `+C/results_dock.rs` | `D07c` |
| `R1-5-015` | K2 | `DUP-08` | `G-DESK-1` | `C/dialog_geometry.rs`, `A/shared/dialog_geometry_store.rs`, `+C/dialog_resize.rs` | `D08` |
| `R1-5-016` | K2 | `DUP-09` | `G-DESK-1` | `C/job_editor_ui.rs`, `C/sync_partner_editor.rs`, `C/share_access_dialog_ui.rs`, `C/share_access_room_ui.rs`, `+C/access_dialog_body.rs` | `D09` |
| `R1-5-017` | K2 | `DUP-11` | `G-DESK-1` | `C/quickshare_send_dialog.rs` | `D11` |
| `R1-5-018` | K2 | `DUP-10` | `G-DESK-2` | `C/frame_keyboard.rs`, `C/settings_ui.rs`, `+C/input_owner.rs` | `D10` |
| `R1-5-019` | K2 | Einzel | `G-DESK-2` | `C/filterbar.rs`, `C/omni_accel.rs`, `+C/omni_selection.rs` | `L19` |
| `R1-5-020` | K2 | Einzel | `G-DESK-3`, `G-DESK-6` | `A/shared/file_actions.rs`, `+C/selection_properties.rs`, `A/linux_os.rs` | `L20` |
| `R1-5-021` | K2 | Einzel | `G-DESK-3`, `G-DESK-6` | `C/view_selection.rs`, `+C/selection_target.rs`, `A/windows.rs`, `A/linux_os.rs` | `L21` |
| `R1-5-022` | K2 | `DUP-12` | `G-DESK-4` | `C/share_apps_ui.rs`, `C/share_rdp_ui.rs`, `C/share_tcp_ui.rs`, `C/family_picker.rs`, `C/login_viewer.rs`, `C/share_rdp_this_device.rs`, `C/share_rdp_sessions.rs` | `D12` |
| `R1-5-023` | K2 | Einzel | `G-DESK-4` | `C/screen_tile_face.rs` | `L23` |
| `R1-5-024` | K2 | Einzel | `G-DESK-5` | `C/desktop_surface_wallpaper_ui.rs`, `C/desktop_surface_host.rs`, `D/os/linux_os/layer_shell/host.rs`, `+C/desktop_surface_metrics.rs` | `L24` |
| `R1-5-025` | K2 | Einzel | `G-DESK-6` | `install-linux.sh` | `L25` |
| `R1-5-026` | K2 | Einzel | `G-DESK-6` | `G/lib.rs`, `A/linux_os.rs`, `+A/linux_os/viewport_metrics.rs`, `install-linux.sh` | `L26` |
| `R1-5-027` | K2 | `DUP-14` | `G-DESK-2` | `C/shell_commands.rs`, `C/menus_sync.rs`, `C/landing.rs`, `C/omni_accel.rs`, `C/support_paths.rs`, `C/share_window_ui.rs`, `+C/command_labels.rs` | `D14` |
| `R1-5-028` | K3 | `DUP-13` | `G-DESK-2` | `C/central_tabs.rs`, `C/omni_accel.rs`, `C/dialogs.rs`, `+C/tab_strip.rs` | `D13` |
| `R1-5-029` | K3 | Einzel | `G-DESK-2` | `C/shell_commands.rs`, `C/omni_accel.rs`, `+C/command_labels.rs` | `L29` |

### 5.3 Android · 29 Rohmeldungen

| Roh-ID | Grad | Punkt | Paket | Zieldateien | Abnahme |
|---|---|---|---|---|---|
| `R1-6-001` | K0 | Einzel | `G-AND-1`, `G-AND-5` | `U/files/FilesScreen.kt`, `U/files/FilesSheets.kt`, `U/files/FilesOverlays.kt`, `+U/files/VisibleFilePanes.kt`, `+U/files/FilesSensitiveContent.kt`, `U/viewer/MediaViewer.kt`, `U/viewer/TextViewer.kt`, `U/files/FilesModels.kt`, `U/files/FileActions.kt`, `U/files/FileDialogs.kt`, `U/picker/LocationPickerDialog.kt`, `U/transfers/TransfersSheet.kt`, `U/common/ConfirmDialog.kt`, `U/sync/MirrorDialog.kt` | `A01` |
| `R1-6-002` | K1 | Einzel | `G-AND-2` | `U/vaults/VaultSyncSheet.kt`, `+U/vaults/VaultSyncTarget.kt` | `A02` |
| `R1-6-003` | K1 | Einzel | `G-AND-2` | `U/sync/VersionsScreen.kt` | `A03` |
| `R1-6-004` | K1 | Einzel | `G-AND-1`, `G-AND-3` | `U/files/FilesScreen.kt`, `U/files/FilesViewModel.kt`, `U/files/FilesTopBar.kt`, `U/AppRoot.kt`, `+U/files/VisibleFilePanes.kt`, `+U/common/AdaptiveRegions.kt` | `A04` |
| `R1-6-005` | K1 | Einzel | `G-AND-1` | `U/files/FileRow.kt` | `A05` |
| `R1-6-006` | K1 | Einzel | `G-AND-1` | `U/files/FilesScreen.kt`, `U/files/FilesBars.kt`, `+U/files/BrowserFooter.kt` | `A06` |
| `R1-6-007` | K1 | Einzel | `G-AND-1` | `U/files/FilesSheets.kt` | `A07` |
| `R1-6-008` | K1 | Einzel | `G-AND-2` | `U/vaults/VaultSettingsScreen.kt`, `U/vaults/VaultUnlockSheet.kt`, `U/vaults/VaultSyncSheet.kt` | `A08` |
| `R1-6-009` | K1 | Einzel | `G-AND-4` | `U/login/LoginViewScreen.kt`, `+U/login/LoginViewport.kt` | `A09` |
| `R1-6-010` | K1 | Einzel | `G-AND-4` | `U/screen/ScreenViewScreen.kt`, `U/screen/ScreenTouch.kt`, `+U/screen/ScreenViewport.kt` | `A10` |
| `R1-6-011` | K1 | Einzel | `G-AND-6` | `L/se/SeLayers.kt`, `L/widgets/WidgetPicker.kt`, `+L/ui/LauncherPanelBounds.kt` | `A11` |
| `R1-6-012` | K1 | Einzel | `G-AND-1` | `U/files/FileDialogs.kt` | `A12` |
| `R1-6-013` | K2 | Einzel | `G-AND-1`, `G-AND-3` | `U/files/FolderSearch.kt`, `U/files/ContentSearchPage.kt`, `U/trash/TrashScreen.kt`, `U/AppRoot.kt` | `A13` |
| `R1-6-014` | K2 | Einzel | `G-AND-4` | `U/screen/ScreenViewScreen.kt`, `U/screen/ScreenViewBars.kt`, `U/screen/FamilyScreen.kt`, `U/screen/ScreenTilesScreen.kt`, `+U/screen/ScreenActionFooter.kt` | `A14` |
| `R1-6-015` | K2 | Einzel | `G-AND-6` | `L/ui/HomeScreen.kt`, `L/ui/ItemMenu.kt`, `+L/ui/LauncherPanelBounds.kt` | `A15` |
| `R1-6-016` | K2 | Einzel | `G-AND-6` | `L/ui/HomePager.kt`, `L/ui/HomeScreen.kt`, `L/model/GridGeometry.kt`, `+L/ui/IndicatorStyle.kt` | `A16` |
| `R1-6-017` | K2 | Einzel | `G-AND-3` | `U/AppRoot.kt`, `U/settings/SettingsScreen.kt`, `U/vaults/VaultsScreen.kt`, `U/vaults/VaultCompareScreen.kt`, `U/vaults/VaultCompareDetail.kt` | `A17` |
| `R1-6-018` | K2 | Einzel | `G-AND-3` | `U/AppRoot.kt`, `U/share/ShareScreen.kt`, `+U/share/RequestVisibility.kt` | `A18` |
| `R1-6-019` | K2 | Einzel | `G-AND-3` | `U/share/SharePeers.kt`, `+U/share/AccessState.kt` | `A19` |
| `R1-6-020` | K2 | Einzel | `G-AND-5`, `G-AND-4` | `U/common/ConfirmDialog.kt`, `U/vaults/VaultOpenPolicy.kt`, `U/connections/ConnectionsScreen.kt`, `U/sync/MirrorDialog.kt`, `U/sync/BlockDialog.kt`, `U/analytics/AppDetailDialog.kt`, `U/share/FamilyTargetsDialog.kt`, `U/screen/FamilyScreen.kt` | `A20` |
| `R1-6-021` | K2 | Einzel | `G-AND-5` | `U/onboarding/StartupScreens.kt`, `U/analytics/ScanPages.kt` | `A21` |
| `R1-6-022` | K2 | Einzel | `G-AND-5`, `G-AND-4` | `U/connections/ConnectionForm.kt`, `U/settings/BackgroundSettings.kt`, `U/analytics/AnalysisOverview.kt`, `U/screen/ScreenTilesScreen.kt`, `+U/common/MeasuredChoice.kt` | `A22` |
| `R1-6-023` | K2 | Einzel | `G-AND-5` | `U/analytics/TreemapView.kt`, `U/analytics/AnalysisParts.kt`, `U/analytics/AnalysisScreen.kt` | `A23` |
| `R1-6-024` | K2 | Einzel | `G-AND-5` | `U/viewer/TextViewer.kt`, `+U/viewer/TextFindBar.kt` | `A24` |
| `R1-6-025` | K2 | Einzel | `G-AND-4` | `U/screen/ScreenViewDelivery.kt`, `U/screen/ScreenChainInfoText.kt`, `U/screen/ScreenViewBars.kt`, `+U/screen/ScreenChainDetails.kt` | `A25` |
| `R1-6-026` | K2 | Einzel | `G-AND-6` | `R/layout/devices_widget_row.xml`, `K/widget/DevicesWidgetViews.kt` | `A26` |
| `R1-6-027` | K2 | Einzel | `G-AND-3` | `U/more/MoreScreen.kt`, `U/settings/SettingsScreen.kt`, `U/settings/LanguagePacksScreen.kt`, `+U/settings/SettingsDestination.kt`, `+U/settings/LanguagePackImport.kt` | `A27` |
| `R1-6-028` | K2 | Einzel | `G-AND-3` | `U/share/ShareScreen.kt`, `U/share/SharePeers.kt`, `+U/share/ScreenDeviceLoad.kt` | `A28` |
| `R1-6-029` | K3 | Einzel | `G-AND-3` | `U/share/ShareDeviceCard.kt`, `U/settings/SettingsScreen.kt`, `U/share/ShareScreen.kt`, `U/share/SharePeers.kt`, `U/share/RightsEntryPoints.kt`, `U/share/RightsModel.kt`, `U/share/ShareViewModel.kt`, `U/share/ShareConfirmationDialogs.kt`, `U/share/ShareDialogHost.kt` | `A29` |

## 6. Lese- und Schreibprotokoll

### 6.1 Lokale Grundlagen · 8 Dokumente

- `docs/ARCHITEKTUR.md`
- `docs/TODO.md`
- `docs/plaene/2026-12-24-vollreview/review-parameter.md`
- `docs/plaene/2026-12-24-vollreview/befunde/R1-4-gui-design-windows-astra.md`
- `docs/plaene/2026-12-24-vollreview/befunde/R1-5-gui-design-linux-astra.md`
- `docs/plaene/2026-12-24-vollreview/befunde/R1-6-gui-design-android-astra.md`
- `docs/plaene/2026-12-24-vollreview/verifikation/V1-456-gui-tech-check-neon.md`
- `docs/plaene/2026-12-24-vollreview/befunde/R2-5-gui-code-reliability-carbon.md`

### 6.2 Quell- und Ressourcenabgleich · 181 eindeutige Pfade

Gezielte Symbol-, Zeilen-, Maß- und Textprüfung. Die Liste enthält auch reine Suchtreffer; sie behauptet keine Vollprüfung jeder Datei. Pro Zeile das ausgeschriebene Verzeichnis mit jedem der aufgeführten Dateinamen verbinden. Der Punkt bezeichnet die Repository-Wurzel. Die generierten Graphdateien lagen außerhalb der zugewiesenen Lesefläche. Keine Abfrage oder Neuerzeugung eines Graphen.

- `./`: `install-linux.sh`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/`: `LauncherViewModel.kt`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/model/`: `FirstRun.kt`, `GridGeometry.kt`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/se/`: `SeLayers.kt`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/theme/`: `LauncherTheme.kt`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/ui/`: `HomePager.kt`, `HomeScreen.kt`, `ItemMenu.kt`.
- `android/app/src/main/java/app/smartexplorer/android/launcher/widgets/`: `WidgetPicker.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/`: `AppNav.kt`, `AppRoot.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/analytics/`: `AnalysisOverview.kt`, `AnalysisParts.kt`, `AnalysisScreen.kt`, `AppDetailDialog.kt`, `ScanPages.kt`, `TreemapView.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/common/`: `ConfirmDialog.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/connections/`: `ConnectionDraft.kt`, `ConnectionForm.kt`, `ConnectionsScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/files/`: `BrowserTab.kt`, `ContentSearchPage.kt`, `FileActions.kt`, `FileDialogs.kt`, `FileList.kt`, `FileRow.kt`, `FilesBars.kt`, `FilesModels.kt`, `FilesOverlays.kt`, `FilesScreen.kt`, `FilesSheets.kt`, `FilesTopBar.kt`, `FilesViewModel.kt`, `FilterSheet.kt`, `FolderSearch.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/login/`: `LoginViewScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/more/`: `MoreParts.kt`, `MoreScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/onboarding/`: `StartupScreens.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/picker/`: `LocationPickerDialog.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/screen/`: `FamilyScreen.kt`, `ScreenChainInfoText.kt`, `ScreenSession.kt`, `ScreenTilesScreen.kt`, `ScreenTouch.kt`, `ScreenViewBars.kt`, `ScreenViewDelivery.kt`, `ScreenViewScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/settings/`: `AboutScreen.kt`, `BackgroundSettings.kt`, `ErrorLogScreen.kt`, `LanguagePacksScreen.kt`, `SettingsNavigation.kt`, `SettingsScreen.kt`, `ShareServerSettings.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/share/`: `FamilyTargetsDialog.kt`, `RightsEntryPoints.kt`, `RightsModel.kt`, `ShareConfirmationDialogs.kt`, `ShareDeviceCard.kt`, `ShareDialogHost.kt`, `ShareDialogs.kt`, `SharePeers.kt`, `ShareScreen.kt`, `ShareViewModel.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/sync/`: `BlockDialog.kt`, `JobCards.kt`, `MirrorDialog.kt`, `VersionsScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/theme/`: `Theme.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/transfers/`: `TransfersSheet.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/trash/`: `TrashScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/vaults/`: `SecureWindow.kt`, `VaultCheckScreen.kt`, `VaultCompareDetail.kt`, `VaultCompareScreen.kt`, `VaultCreateScreen.kt`, `VaultMerge.kt`, `VaultOpenPolicy.kt`, `VaultSettingsScreen.kt`, `VaultSyncSheet.kt`, `VaultUnlockSheet.kt`, `VaultsScreen.kt`.
- `android/app/src/main/java/app/smartexplorer/android/ui/viewer/`: `MediaSet.kt`, `MediaViewer.kt`, `TextViewer.kt`, `TextViewerState.kt`.
- `android/app/src/main/java/app/smartexplorer/android/widget/`: `DevicesWidgetViews.kt`.
- `android/app/src/main/res/layout/`: `devices_widget.xml`, `devices_widget_row.xml`.
- `android/app/src/main/res/xml-v31/`: `devices_widget_info.xml`.
- `android/app/src/main/res/xml/`: `devices_widget_info.xml`.
- `native/`: `app.manifest`.
- `native/crates/gui/src/`: `lib.rs`.
- `native/crates/gui/src/app/`: `mod.rs`.
- `native/crates/gui/src/app/core/`: `access_consent_ui.rs`, `analytics_core.rs`, `central_tabs.rs`, `connection_edit_ui.rs`, `content_replace_confirm.rs`, `content_search_results_ui.rs`, `desktop_surface_app.rs`, `desktop_surface_grid_ui.rs`, `desktop_surface_host.rs`, `desktop_surface_input_ui.rs`, `desktop_surface_tile_ui.rs`, `desktop_surface_wallpaper_ui.rs`, `desktop_surface_windows.rs`, `dialog_geometry.rs`, `dialogs.rs`, `family_picker.rs`, `family_viewer.rs`, `family_viewer_ui.rs`, `filterbar.rs`, `folder_conflict_ui.rs`, `frame_keyboard.rs`, `frame_layout.rs`, `frame_update.rs`, `gui_design_task_ui.rs`, `job_editor_ui.rs`, `landing.rs`, `login_viewer.rs`, `menus_settings.rs`, `menus_sync.rs`, `merge_ui.rs`, `omni_accel.rs`, `picker_types.rs`, `prefs_tabs.rs`, `quickshare_send_dialog.rs`, `quickshare_state.rs`, `quickshare_ui.rs`, `screen_launch.rs`, `screen_tile_face.rs`, `screen_viewer_app.rs`, `settings_ai_plugin.rs`, `settings_background.rs`, `settings_devices_ui.rs`, `settings_languages.rs`, `settings_masks.rs`, `settings_navigation.rs`, `settings_ui.rs`, `settings_updates.rs`, `share_access_dialog_ui.rs`, `share_access_room_ui.rs`, `share_apps_catalog.rs`, `share_apps_ui.rs`, `share_pages_ui.rs`, `share_rdp_sessions.rs`, `share_rdp_this_device.rs`, `share_rdp_ui.rs`, `share_tcp_ui.rs`, `share_this_device_ui.rs`, `share_window_ui.rs`, `shell_commands.rs`, `shell_toolbar.rs`, `sidebar.rs`, `status_errors.rs`, `support_paths.rs`, `sync_partner_editor.rs`, `text_tools.rs`, `text_view_ui.rs`, `theme.rs`, `transfer_route.rs`, `transfer_window.rs`, `vault_glue.rs`, `view_selection.rs`.
- `native/crates/gui/src/app/os/`: `linux_os.rs`, `windows.rs`.
- `native/crates/gui/src/app/os/shared/`: `copy_paste_task_tests.rs`, `dialog_geometry_store.rs`, `drag_drop.rs`, `file_actions.rs`.
- `native/crates/gui/src/app/os/windows/`: `platform.rs`, `shell_menus.rs`.
- `native/crates/gui/src/desktop/core/`: `layout.rs`.
- `native/crates/gui/src/desktop/os/linux_os/`: `mod.rs`, `x11_surface.rs`.
- `native/crates/gui/src/desktop/os/linux_os/layer_shell/`: `host.rs`.
- `native/crates/gui/src/desktop/os/windows/`: `monitors.rs`.

### 6.3 Prüfgrenzen und Schreibumfang

- **Recherche, 24.12.2026:** zuerst Plattformvorgaben zu Kontrast, DPI, Desktop-Integration, adaptivem Layout und Bedienbarkeit, dann die Detailfragen zu winit/egui-winit, X11/Wayland, Fensterschutz, Zurück-Verarbeitung und Gesteneingabe. Die Primärquellen sind an der jeweiligen Regel verlinkt. Die Messbeispiele sind definierte Eingaben, keine Gerätemessungen.
- **Nicht erhoben:** effektiver DPI-Kontext realer HWNDs, Rahmen- und Arbeitsflächen an konkreten Monitoren, tatsächlich installierte X11-Klasse und Instanz, Zuweisung eines konkreten Compositors, geräteabhängige dynamische Farben, Falz- und IME-Maße, tatsächliche Widget-Host-Geometrie und Zustellung, vollständiger Produzentenvertrag für `frameTiming` und `stations`. Fehlende Laufzeitbelege sind weder Erfolge noch ein zusätzlicher Auslieferungsvorbehalt.
- **Einzige neue und beschriebene Datei:** `docs/plaene/2026-12-24-vollreview/design-synthese-astra.md`. Keine Produktiv-, Test-, Manifest-, Skript-, Board-, Review- oder Verifikationsänderung. Keine Builds, Compiler, Testläufe, Server, Installationen, Git-Schreibaktionen, Graph-Neuerzeugung oder Unteragenten. Der Abgleich von Abdeckung, Dateibesitz und Dokumenttext ist statisch; die Abnahmespalte formuliert Anforderungen an eine spätere Umsetzung.
