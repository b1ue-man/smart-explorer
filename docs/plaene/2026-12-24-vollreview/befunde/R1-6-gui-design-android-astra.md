# R1-6 · Android – GUI-Design und Bedienbarkeit

**24.12.2026 · Dept 4C · statische Quellprüfung · Stand 45209f42**  
**29 Befunde: 1 K0 · 11 K1 · 16 K2 · 1 K3.** Einstufung für den unabhängigen P8-Gegencheck, kein Vorgriff auf dessen Urteil. Keine Produktänderung.

**Zuerst schützen, dann umordnen:** Ein sichtbarer Tresor verliert beim Fokuswechsel den Fensterschutz (001). Der Zielwähler kann eine Standort-ID als Ordner übergeben (002). Die Grenze von 840 dp löst gleichzeitig drei Breitenentscheidungen aus; bei 840 dp stehen pro Dateibereich schon vor Abzug der Rail höchstens 280 dp zur Verfügung (004). Navigation, Ortsleiste und Arbeitsflächen deshalb getrennt messen.

## A · Reichweite und Leseschlüssel

- Auftrag: P1.1–P1.4, P6.1–P6.2, P7.1–P7.3 nach `docs/plaene/2026-12-24-vollreview/review-parameter.md`. Quellen für die fachlichen Verträge: `docs/oberflaechen/INDEX.md`, `docs/oberflaechen/medien.md`, `docs/oberflaechen/einstellungen.md`. Architektur und bekannte Android-UI-Punkte sind in Abschnitt C abgegrenzt.
- `A/` = `android/app/src/main/java/app/smartexplorer/android/`, `U/` = `A/ui/`, `L/` = `A/launcher/`, `R/` = `android/app/src/main/res/`. In der Matrix gilt **U/**, sofern kein Präfix steht. Dateiverzeichnisse gelten bis zum nächsten Verzeichniswechsel innerhalb derselben Zelle. Zahlen hinter einem Doppelpunkt sind Quellzeilen. Die Matrix gruppiert Komponenten nach derselben Größen- und Fensterlogik. 15 Fachpakete plus `common` = 16 UI-Bereiche; `theme`, App-Rahmen und Launcher kommen hinzu.
- C = Compact, 360×640 und 412×915 dp. Q = 915×412 dp, breite, niedrige Fläche. M = 600–839 dp, E = ab 840 dp einschließlich Desktop-Fenster. Bei Split-Screen zählt die aktuelle Fensterfläche, nicht das Gerät. **M/E** beschreibt das Verhalten beider Klassen, sofern keine Trennung angegeben ist. Die Angabe „gleich“ bezieht sich auf die in der C-Spalte genannte Struktur, nicht auf gleiche Pixelmaße.
- „200 %“ nennt die Engstelle oder den vorhandenen Schutz bei großer Schrift. V = vertikal scrollbar, H = horizontal scrollbar, Liste/Raster = Lazy-Container, F = FlowRow. D = Dialog mit Plattform-Dekor, kein Nachweis einer Überdeckung allein wegen fehlendem Padding. S = Material-Sheet mit eigenem Fenster. Host = Insets vom umgebenden Screen; Sub = `SubPageScaffold` mit App-Bar und Inhaltsabstand. IME = Bildschirmtastatur. „starr“ = kein eigener Scrollweg im genannten Inhalt. Die letzte Spalte ist **Ziel**, keine Behauptung über heutige Auslieferung.
- Methode: statisches Inventar der Kotlin-Dateien und konkrete Aufruf-, Zustands-, Mess- und Abbruchpfade. Keine Screenshots, Gerätemessung, Laufzeit-, Build- oder Testausführung. Rechenbeispiele nennen ihre Voraussetzungen. Tatsächliche Schriftmetriken, OEM-Insetwerte, Activity-Neuerzeugung und Bridge-Antworten sind nicht gemessen. Keine Behauptung einer geprüften Gesamtparität mit nicht freigegebenem Desktop-, CLI-, MCP- oder Bridge-Code.

## B · Screen-, Dialog- und Menüinventar

### B1 · Rahmen, Einstieg, Explorer und Infrastruktur

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|App, Hauptziele, Badge, Detailcontainer · `A/MainActivity.kt:39–58,109–113`; `U/AppRoot.kt:67,105,182,195`; `U/AppNav.kt:55,129–171`|4 Tabs unten|Rail|M Bar, E Rail|„Einstellungen“ in ¼ Breite|Edge-to-Edge; Rahmen null, Bar konsumiert, E Start konsumiert|Beschriftung messen, Badge an Anfragen koppeln, Zielzustand halten|
|Eingehende Host-Anfragen · `A/MainActivity.kt:53–57` (PendingRequests)|unten mittig über AppRoot|gleicher Anker|gleicher Anker|Komponente nicht im Lesebereich|außerhalb MainShell|Kanten und Snackbar-Abstand im zuständigen Host prüfen; kein Defekt unterstellt|
|Farben · `theme/Theme.kt:15–70`; `R/values/themes.xml:5–19`; `R/values-night/themes.xml:3–5`|System/Hell/Dunkel|gleich|gleich|Systemschrift|Fenstergrund vor Compose|Palette und Kontrastpaare beibehalten|
|Start, Fehler, Ersteinrichtung · `onboarding/StartupScreens.kt:37,55`; `OnboardingScreen.kt:48,110`|Start zentriert, Karten V|Fehler starr|Inhalt bis 560 dp|Fehler vor zwei Knöpfen|safeDrawing|Fehler V, Aktionen umbrechen|
|Gemeinsame Hinweise, Bestätigung, Snackbar, Symbol · `common/AccessBanner.kt:38`; `Feedback.kt:32,64,106`; `ConfirmDialog.kt:15`; `Snackbars.kt:39`; `Icons.kt:15`|Karte/Leertext/Progress|Hosthöhe entscheidend|Host/D|Text vor Aktion|Host/D|Kontext + direkte Abhilfe; Dialogtext V, Fortschritt ansagen|
|Browser, Orte, Favoriten · `files/FilesScreen.kt:80,166,217,270,303`; `PlacesPanel.kt:55,117,128`|Modaler Drawer, 1 Pane|280 dp + 2 Panes|M wie C, E wie Q|schmale Panes|Browser IME + Navigation, Scaffold null|Orte adaptiv, 2 Panes erhalten, S6 nach Sichtbarkeit|
|Ordner-/Auswahlmenü, Tabs-Taste, Pfad, Filter · `files/FilesTopBar.kt:56,100,126,156,181,203`; `FilterBar.kt:34,85`|Top-Bar, Pfad H|doppelt|je Pane|Zähler und Filterfeld unter Druck|App-Bar + Host|Kopf zweizeilig, aktive Auswahl und ⋮ nie verdrängen|
|Listen, Baum, Kontextmenü, Footer · `files/FileList.kt:52,90,141,200,219`; `FileRow.kt:54,146,177`|Liste, 44/60 dp|Baumeinzug je Pane|gleiche Zeilen|starr, Metadaten rechts|Host|Einzug deckeln, Mindesthöhen, reale Tiefe ansagen|
|Einfügen, bearbeitete Dateien, Neu-Menü · `files/FilesScreen.kt:228,282`; `FilesBars.kt:34,57,80`|gestapelt|keine Höhenreserve|über beide Panes|Karten wachsen|Host IME + Navigation|begrenzte Liste, Einfügen und Transfer erreichbar|
|Name, Löschen, endgültig, Konflikt, Entpacken, Bearbeitungskonflikt, Öffnen, Text · `files/FilesOverlays.kt:39,66`; `FileDialogs.kt:56,149,214,353,369,398,436`|D; Konflikt/Text V|Löschoptionen starr|D|Warntext vor Haken|D|Inhalt V, Pflichtoptionen im Fokuspfad|
|Tabs, Ansicht, Eigenschaften, Filter, Datum · `files/FilesOverlays.kt:126`; `FilesSheets.kt:48,103,145`; `FilterSheet.kt:83,111,249`|Tabs Liste; Filter V|Ansicht/Eigenschaften starr|S|Ort/Schalter wachsen|S; Datum separater Picker|S6 für Tabnamen, Properties V, Kopieren fest|
|Ordnersuche · `files/FolderSearch.kt:141,150,160,221`|Fokus + Liste|geringe Resthöhe|eine Liste|Hinweise vor Treffern|null, kein IME-Padding|letzten Treffer über Tastatur bringen|
|Inhaltssuche, Ersetzen, Verlauf, Ergebnis · `files/ContentSearchPage.kt:74,104,137,269,395`; `ContentSearchReplaceUi.kt:35,105,141,160`|Liste; beide D V|Formular mit Ergebnissen|gleich|Auswahlzeile messen|null + IME|Rest-Inset, Back erhält Suche; Abbruch bleibt explizit|
|Ordnerwahl, Empfang, Neuer Ordner · `picker/LocationPickerDialog.kt:72,142,164,187,231,276`; `files/FilesOverlays.kt:150`|gewichtete Liste, F-Fuß|Fuß beansprucht Höhe|D mit breitem Inhalt|160-dp-Untergrenzen|D + IME, Fuß Navigation|F beibehalten; Herkunft, Verbindungs-ID, Verlauf und Rückgabe unverändert|
|Übertragungen, Abbrechen, Details · `transfers/TransfersBar.kt:76`; `TransfersSheet.kt:53,107,136,166`|S mit Liste|Details V|gleich|gewichteter Titel|Host/S/D|Einzel-/Sammelabbruch sichtbar, Ergebnis V belassen|
|Papierkorb, Menü, Auswahl, drei Bestätigungen · `trash/TrashScreen.kt:71,144–169,183–224,238,253,268,284`|Liste + Auswahlfuß|Rail, ohne Auswahl kein Fuß|M Bar, E wie Q|Fußaktionen messen|null, Fuß Navigation|Listenschluss auch ohne Auswahl schützen; Back zuerst Auswahl|
|Mehr, Bericht, Umschalter · `more/MoreScreen.kt:90,145,186,201`; `MoreParts.kt:94,141,185`|9 Einträge, Updatekarte bei Bedarf|Liste|gleiche Ziele|Bericht V|Sub/D|Quereinstiege erhalten, Rücksprung zum Ursprung|

### B2 · Einstellungen, Verbindungen und Analyse

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|Bereichswahl, Darstellung, Dateiliste, Speicherzugriff, Links · `settings/SettingsNavigation.kt:22–43`; `SettingsScreen.kt:71,137,191,207,229,266`; `SettingsForm.kt:24,48`|12 Bereiche, Menü|Liste|einspaltig|Formular kann stapeln|Sub + IME|M/E begrenzte Lesebreite, E optionale Bereichsliste; identische Schlüssel|
|Hintergrund, Takt, Bedingungen, Pause, Benachrichtigung, Akku · `settings/BackgroundSettings.kt:81,139,219,256,280,311,338,368,402`|3 Segmente, Chips H|Liste|gleich|Modus einzeilig|Host|gemessene Segmente, bei Bedarf gestapelte Auswahl|
|Dokumente, Hash-Cache, Share-Server, Update · `settings/DocumentsProviderSection.kt:42`; `HashCacheSettings.kt:23`; `ShareServerSettings.kt:34`; `SettingsScreen.kt:255`; `UpdateCard.kt:41,131`|eingebettete Karten|Host V|gleich|Status mehrzeilig|Host|Status pro Aktion, automatische Abläufe unverändert|
|Launcher-Optionen, Bestätigung, Profile, Gesten, Punkte · `settings/LauncherSettings.kt:120,208,227,246,268,278,305`|Liste + D|Host V|gleich|Erklärung vor Schalter|Host/D|Profilstatus bei Steuerung, keine zusätzlichen Systemanfragen|
|Sprachpakete, Entfernen; Protokoll, Leeren; Über, Lizenzen · `settings/LanguagePacksScreen.kt:56,108,128`; `ErrorLogScreen.kt:50,107,133`; `AboutScreen.kt:68,145,230`|Liste/V/D|gleich|Detailseite|Lizenzen Liste|Sub/D|System-Zurück wie Pfeil; Sprachseite nicht über Fokusziel halten|
|Verbindungen, Menü, drei Bestätigungen, Entfernungsbericht, Google Drive · `connections/ConnectionsScreen.kt:56,96,108,124,135,176,191,227`; `GoogleDriveSection.kt:49`|Liste, D|Jobbericht starr|gleich|lange Jobnamen|Sub/D|alle betroffenen Jobs V, SMB im Einstieg nennen|
|Neu/Bearbeiten, Protokoll, Zugang, Geheimnis, Schlüsselwahl · `connections/ConnectionForm.kt:51,106,176,191,222`; `LocalFilePickerDialog.kt:65,110,133,160,193`|V, Picker-Liste|Pfad H|D|Segmente einzeilig|Sub + IME, Picker-Fuß Navigation|gemessene Optionen; lokale Schlüsselwahl bleibt lokal|
|Scanaufbau, Fortschritt, Abbruch · `analytics/ScanPages.kt:40,103`; `AnalysisScreen.kt:54,70`; `DuplicatesScreen.kt:63,91`|Setup V, Mindestgröße H|Fortschritt starr|gleich|Meldungen vor Abbruch|Sub|Abbruch fest, Meldungen V, Verlassen beendet Scan nicht|
|Analyse, Menü, Übersicht, Treemap, App-Info · `analytics/AnalysisScreen.kt:84,94,148,172,199`; `AnalysisOverview.kt:35,59,70`; `AnalysisParts.kt:83,150,216`; `TreemapView.kt:92,144,170`; `AppDetailDialog.kt:32`|Liste, 3 Chips|240-dp-Canvas in Liste|mehr Fläche je Zelle|kleine Treemap-Ziele, D starr|Sub/D|Tabs F, Legende H, Liste + Textzugang, App-Werte V|
|Duplikate, Hinweise, Gruppen, Kopien, Bestätigung · `analytics/DuplicatesScreen.kt:103,134,160,189,209,268,280`|Gruppenliste|gleich|gleich|Pfad priorisieren|Sub/D|Erhaltener Eintrag und Auswahl unterscheidbar, Hinweise V|

### B3 · Sync, Projekte und Tresore

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|Jobs, Seiten-/Jobmenü, Löschen, Details · `sync/SyncScreen.kt:64,81,104,116,201,216,272`; `JobCards.kt:47,66,105,153,242`|Liste + FAB|Liste|gleiche Seite|Karten wachsen, Details V|Scaffold/D|Status, „Jetzt“ und Menü trennen, letzte Karte über FAB|
|Editor, Verwerfen, Ort, Kalender, Zusätze, Transfer · `sync/JobEditorScreen.kt:55,70,92,108,124,155,182,229,270,373`; `SyncFields.kt:102,128,153,199`|V, Kalender H|V|Felder paarweise|halbe Feldbreite|Scaffold + IME/D|Feldpaare bei Platzmangel stapeln; Quell- und Zielpräfix behalten|
|Partner, Entfernen, Optionen · `sync/PartnerCards.kt:27,124`; `PartnerEditor.kt:28,76,90,111,135`|Karte/Menü|Host V|gleich|Nur-Lese-Hinweise|Host/D|Rechte und Vorgaben neben Wert belassen|
|Hintergrund, Laufprotokoll, Worker-Log, Sicherheitsstopp · `sync/SyncScreen.kt:247`; `BackgroundParts.kt:74,99,113,163`; `SyncLogScreen.kt:48,121`; `BlockDialog.kt:12`|V/Liste, Log V|Stopptext starr|gleich|Begründung wächst|Scaffold/D|Ursache V, Stoppentscheid unverändert|
|Spiegeln, Fortschritt, Ergebnis, Versionen, Wiederherstellung · `sync/MirrorDialog.kt:47,77,127`; `VersionsScreen.kt:36,73,89`|Picker, Liste, D|Dialogkörper starr|D|Pfade vor Zielwahl|Scaffold/D|Festes Ziel sichtbar, Auslassungen V, Seitenwahl pro Version|
|Konflikte, Variante, Prüfen, Merge · `sync/ConflictsScreen.kt:49,120,154,201`; `ConflictVariantChoice.kt:19,29`; `MergeScreen.kt:164,201,232,243,262`|Liste, Aktionen H/Menü|Fuß nimmt Höhe|gleich|Zeilentext wächst|Scaffold, Merge-Fuß Navigation|Aktionsbereich F, A/B und Konfliktkopie erhalten|
|Projekte, Detail, Aufträge, Konflikte, Geräte, Bestätigungen, Felder, Kontakte, Bericht · `sync/ProjectsScreen.kt:74,82,171,238,249,265,321,335,367,383,457,496,523,568`|Listen + Menü|Dialogtexte V|gleich|Feldnamen umbrechen|Scaffold/D|Detailzustand an Projekt binden, Berichte V beibehalten|
|Tresore, Standortmenü, Eintragen/Entfernen/Ungesichertes · `vaults/VaultsScreen.kt:65,94,119,148,161,208,221,250,278,320,358`|Liste, D V|gleich|gleich|lange Namen in D|Sub/D|Rückweg zum tatsächlichen Einstieg, S6 beim Öffnen|
|Anlegen, Entsperren, Passwortwechsel · `vaults/VaultCreateScreen.kt:43,60`; `VaultUnlockSheet.kt:79,101,120,158`; `VaultSettingsScreen.kt:178`; `SecureWindow.kt:57,71`|Anlegen V, S starr|IME eng|S|Hinweise + Fehler|gesicherte Fenster, S Navigation|S mit Fokus-Scroll, kein Speichern von Geheimnissen im UI-Zustand|
|Einstellungen, Öffnungsregeln, Vertrauen, Widerruf, Freigabe, Prüfung · `vaults/VaultSettingsScreen.kt:69,135,160`; `VaultOpenPolicy.kt:31,98,104,110`; `VaultCheckScreen.kt:61,91,111`|V/Liste + D|Bindungstext starr|gleich|Speicheridentität lang|Sub/D|vollständige Bindung V, Warnungen und Schutzregeln erhalten|
|Tresor-Sync · `vaults/VaultSyncSheet.kt:43,53,57,69,94`|S, Zielchips F|Höhe starr|mehr Chips je Reihe|viele Reihen|S Navigation + Picker|Typ/Wert gemeinsam übernehmen, Körper V|
|Vergleich, Detail, Entscheidung, Zeilenmerge · `vaults/VaultCompareScreen.kt:53,97,131,154`; `VaultCompareDetail.kt:81,115,133,159`; `VaultMerge.kt:57,62`|Liste, Detail V|Merge-Liste gewichtet|gleich|Text wächst|Sub + SecureWindow|Back eine Stufe; kein Klartext in Zwischenablage oder gespeichertem Zustand|

### B4 · Geräte, Freigabe, Programme und Anmeldung

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|Dieses Gerät, Geräte, Räume, Zugriffsstand, Menüs · `share/ShareScreen.kt:79,166,208,277,347`; `ShareDeviceCard.kt:54,176,187,199`; `SharePeers.kt:161,235,246,294,304,362,395`|Liste, Aktionen F|Bereichswahl vor Liste|gleich|Karten mehrzeilig|Sub|Fehler vor Leerzustand, betroffene Beziehung + Handlungsweg|
|Anfragen, Exporte, entfernte Geräte, Kontaktrechte, unbestätigte Kopplungen · `share/ShareLists.kt:45,52,82,118,152`; `SharePolicySections.kt:22,45`|Aktionen H/F|Host-Liste|gleich|keine fixe Zeilenhöhe erzwingen|Host|Anfragezahl am tatsächlichen Ziel, Status mit Text|
|Aktionsrahmen, Umbenennen, Code, Suchbarkeit, Raumcode, Verbinden, Fundliste · `share/ShareDialogHost.kt:93,132,161`; `ShareActionDialog.kt:62`; `ShareDialogs.kt:48,88,156,269`; `ShareConnectDialog.kt:55,169,283`|D V, Fundliste|Optionen H|D|Fehler V|D|Aktionen außerhalb des Scrollkörpers, Fokus nach Fehler halten|
|Gerät entfernen, Raum verlassen/entfernen/umbenennen, Vertrauen zurücksetzen, Code erneuern, erneut zulassen · `share/ShareDialogHost.kt:186–225,281–332`|Text- oder Aktionsdialog|V|D|Namen und Folgen|D|Wirkung pro Gerät oder Raum, keine neue Zustimmung|
|Dateiversand, Zielwahl, Export und Bestätigung · `share/ShareDialogHost.kt:227–271`; `ShareScreen.kt:230–253`|lokaler und Ziel-Picker|Liste + Fuß|D|Orte umbrechen|D/S|Quelle, Ziel und Zugriffsmodus sichtbar; Raumcode vor Rechten belassen|
|Gerätedetail, Verbindungsoptionen, Routen/Messwerte · `share/DeviceSettingsPage.kt:49,91,196`; `ShareDeviceSettingsDialogs.kt:19`; `RouteDetails.kt:34,64,73,87,111`|großer D, Liste F|gleich|breiter D|Identität und Status|D/Host|Abschnitte begrenzen, Fingerabdruck vollständig erreichbar|
|Annehmen, Raum erstellen, Rechtesatz, Ordner, Ablauf · `share/RightsEntryPoints.kt:31,87,138`; `RightsSheetHost.kt:20`; `RightsSheet.kt:54,75,94,118,163,197,218`|S V + F|V|gleich|Chips umbrechen|S|bestehenden Rechtepfad erhalten, Kopplung nicht verdoppeln|
|Anfragefreigabe, Quelle, Konto, Export, Schreiben, Rückfreigabe, Raumregel · `share/AccessDialog.kt:215,285`; `ShareConnectionDialog.kt:35,59,106`; `ShareRightsDialogs.kt:31,40,77,118,138,163`|D V/F/Liste|gleich|D|Text fließt|D|Quelle und Wirkung zusammen, geltende Sperren unverändert|
|Erlauben/Entziehen, Mitglied, Anfrageregel, Kopplungsentscheid · `share/ShareConfirmationDialogs.kt:20,37,50,64,88,139`|Aktionsdialog|V|D|Warnung wächst|D|ein Entscheid, kein zusätzlicher Prompt|
|Exec-Host, Job, Zustimmung, Start, Ausgaben, Protokoll, Programme · `share/ExecHostSection.kt:79,169,207,251`; `ExecDialog.kt:105,167,240,269`; `ExecAuditDialog.kt:64,101`; `ExecProgramsDialog.kt:85`|V, Ausgabe H, Audit Liste|IME knapp|D|Ausgabetext H|Exec Navigation + IME|Abbruch sichtbar, Ausgaben unverändert kopierbar, Konto und Programmliste erhalten|
|Programme, Beleg, Entsperren, App-Rechte, TCP, RDP · `share/AppsDialog.kt:60,183,233,258,275`; `AppGrantDialog.kt:40,102`; `TcpDialog.kt:50,94`; `RdpDialog.kt:37,79`|D V|V|D|Lange Belege V|D|Verbindungsziel und Freigabegrund lesbar, keine Rechteausweitung|
|Fensterzugang, bestätigtes App-Fenster, Auswahl · `share/FamilyTargetsDialog.kt:24,44,57,75`; `screen/FamilyPicker.kt:34,74,82`|Beziehungen starr, Fenster Liste|Liste bis 360 dp|D|Schlüssel/Namen|D|gesamte Beziehungsauswahl V, Grenzen lesbar|
|Anmeldeziel, Maschinenanmeldung, Tastatur · `login/LoginTargetDialog.kt:75,101`; `LoginViewScreen.kt:47,58,95`; `screen/ScreenViewScreen.kt:297–306,762–763`|Ziel V, Bild Resthöhe|IME konkurriert|mehr Breite|Rechteblock drückt Bild weg|D + Navigation + IME|Identität und Zustand sichtbar, Details V, Bildfläche reservieren|

### B5 · Bildschirm und Dateibetrachter

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|Bildschirmhost, Raster, Vorschau · `screen/ScreenHostSection.kt:53`; `ScreenTilesScreen.kt:52,73,93`; `ScreenPreviewTile.kt:93`|Raster ≥160 dp, vier Intervalle|mehr Spalten|adaptiv|Intervallreihe starr|Host bzw. Vollbild nur Status|Raster-Ende schützen, Intervalle F über Raster|
|Livebild, Maus, Gesten, IME, Immersive · `screen/ScreenViewScreen.kt:125,577,639,685,739,794`; `ScreenTouch.kt:30,121`; `ScreenCursorOverlay.kt:35`; `ScreenScaling.kt:62`; `ScreenVisibility.kt:132`|randfüllend|neue Maße, alter Pan|Resize gleicher Pfad|Texte auf Bild|Dekor aus, einzelne Paddings|Bild und Eingabe gleiche Geometrie, sichere Steuerungsebene|
|Fenster-/Aktions-/Einstellmenü, Codec, Datenrate, Anzeigegröße, Übertragung · `screen/ScreenViewBars.kt:80,143,199,233`; `ScreenViewCodecMenu.kt:66,117`; `ScreenViewDisplayMenu.kt:144,188`; `ScreenViewDelivery.kt:184`; `ScreenChainInfoText.kt:17`|Werkzeuge H + D|Status unter Werkzeugen|gleich|Status wächst|oben Status, D|Schließen fix, Details V, optionale Statistiken getrennt|
|Fensterfamilie, Menü, Größe, Diagnose · `screen/FamilyScreen.kt:15,26,50,74,79`; `ScreenIcons.kt:91`|Menü oben, D|Diagnose starr|gleich|Mitgliederliste wächst|Menü am Bildrand|sicherer Anker, Diagnose V, Steuerrecht erhalten|
|Galerie, Menü, Laden/Fehler, Bild · `viewer/MediaViewer.kt:62,104,178,206,222,241`; `ImagePage.kt:51,81`|Pager + Zoom|neuer Fit|gleicher Pager|Titel Ellipse|D + safeDrawing|Fokus normiert, Tasten, externes Öffnen, Wiederholen erhalten|
|Video, Audio, Zeitleiste · `viewer/PlayerPage.kt:57,168,225,256`|Zeit separat erst unter 360 dp|Fit, Bedienelemente darüber|gleicher Player|Slider konkurriert mit Zeit|Galerie|Zeitbreite messen, ausreichenden Suchbereich sichern|
|Text, Suche, Sprung, Sprache, Markdown, Code/Tabelle · `viewer/TextViewer.kt:69,83,123,198,242,273`; `TextLinesView.kt:43,78`; `MarkdownView.kt:71,140,155,184`|Liste/H, Suche starr|IME eng|gleich|Treffermeldung Restbreite|D + safeDrawing + IME|Suchoptionen umbrechen, Meldung eigene Zeile, Code H belassen|

### B6 · Launcher und Geräte-Widget

|Screen/Dialog · Datei:Zeile|C|Q|M/E|200 %|Insets heute|Ziel|
|---|---|---|---|---|---|---|
|Start, Seiten, Zellraster, Dock, Punkte, Icons · `L/LauncherActivity.kt:47,58,79`; `L/theme/LauncherTheme.kt:19`; `L/ui/HomeScreen.kt:69,85,322`; `HomePager.kt:35,65`; `CellGrid.kt:125,180,194,243,262,279,332`; `Dock.kt:17`|adaptive Zellen|weniger Höhe|Raster neu berechnet|„Alle Apps“ im 32-dp-Band|Systemleisten ∪ Cutout|kontrastreiche Steuerung, Messung und Drop-Koordinaten vereinen|
|App-Liste, Arbeit, privat, Suche, Treffer · `L/ui/AppDrawer.kt:72,131,148,172`; `PrivateSpaceSection.kt:91,107`; `SearchField.kt:42,71,131,145`|Raster/Liste|IME knapp|mehr Spalten|Kopf wächst|Raster-Inset ohne IME|nur Suche und Treffer für IME anpassen, Profile getrennt|
|Ordner, Raum, se-Kacheln und Status · `L/ui/FolderPopup.kt:49,104`; `L/se/SeLayers.kt:51,72,172`; `SeTiles.kt:69,103,116,126,139,147,158`|Popup-Raster|Raum bis 70 % Höhe|Raum bis 420 dp breit|Namen im Kopf|eigene Schicht|Kopf messen, Umbenennen vor IME, Drag erhalten|
|Kontextmenü, Drag-Vorschau, Ablagezonen · `L/ui/ItemMenu.kt:101,138,169`; `DragLayer.kt:323,353`|240-dp-Menü|starr|Fensterkoordinaten|Einzeiler|8 dp Roh-Rand|ankern und scrollen im sicheren Rechteck|
|Bearbeiten, Verschieben, se-Elemente, Widgets · `L/ui/EditMode.kt:50,99,106,113`; `L/se/SeLayers.kt:98`; `L/widgets/WidgetPicker.kt:130,181,199`|Panel, D, Listen|80 % Höhenlimit für Auswahlen|gleich|Listen vor Fuß|unterer Abstand, D|Fuß zuerst messen, Auswahl V, Widget-Suche IME|
|Anheften, Vorschau, Größenänderung, Live-Widget, Ersatzkarte · `L/pin/PinRequestActivity.kt:75`; `L/widgets/WidgetPreview.kt:82`; `WidgetResize.kt:66`; `WidgetView.kt:169,189,201,268`|D, Zellfläche|Widget-Größe melden|Zellspannen|Ersatzkarte eng|D/Raster|Hostmaße bewahren, Griffziele und Ersatzaktion zugänglich|
|Geräte-Widget für externe Launcher · `R/layout/devices_widget.xml:3–35`; `devices_widget_row.xml:3–39`; `R/xml/devices_widget_info.xml:5–8`; `R/xml-v31/devices_widget_info.xml:4–13`|ab 110 dp Resize|Hostmaß|Hostmaß|Status vor Name gemessen|Widget-Host|48 dp Mindestzeile, Name und Status stapeln|

## C · P1/P6: Grenzen und Gegenabgleich

Abkürzungen **Arch** = `docs/ARCHITEKTUR.md`, **Board** = `docs/TODO.md`. Die folgenden Gegenprüfungen sind Teil des Absicherungsnachweises jeder referenzierten ID:

|Kürzel|Vertrag und Abgrenzung|
|---|---|
|G|Arch:129,245–272,287 ordnet Oberfläche, Kernaufruf, Lebenszyklus und Zustand zu. Board:54 (`ANDROID-TASK-GERAET`) beschreibt die frühere Erwartung „Tab Teilen“. `U/AppRoot.kt:95–99` verwendet heute sichtbar „Einstellungen“ bei unverändertem `MainTab.Share`. Kein Beleg für einen aktuell fehlenden Fachbereich und kein Grund zur Wiederherstellung des alten Tabs. Weder Architektur noch Android-Board verlangen verdeckte Ziele, unbeschränkte Dialogkörper oder eine Mindestschrift.|
|V|Arch:53–54,142: E11 schützt Freigabe und Tresor-Klartext. Die Kernregeln zu Speicherort, Sperre und Sync ersetzen weder Fensterschutz noch die Zuordnung von Auswahl und Zieltyp. Kein gewollter Fokusvorbehalt für S6 und kein gewollter Zielwechsel beim Abbrechen im Board.|
|E|Board:141–144,217–219: zentralisierte Rechte pro Gerät, technische Identifikatoren bei praktischem Nutzen, ausgerichtete Einstellungen. Keine Absicht, Fehler, Programmgrenzen, ausstehende Anfragen oder Bereichswechsel zu verschweigen. Arch:129,245–272 lässt Darstellung und Navigation bei Compose.|
|B|Arch:141,220–222 trennt Fensterfamilien, Präsentation/Decoder und Medienrotation. Board:91,103,207: Statistiklücke differenzieren, virtuelles Display-Menü ist in `screen/ScreenViewDisplayMenu.kt:144,188` vorhanden, Ausrichtung ausschließlich per System. Kein Verbot der Neuberechnung bei Fensterwechsel.|
|L|Arch:129,245–272 und Board:195,227–230,239: Widget-Vorschau beim Ziehen, ungeklärte Emulatorbefunde zu Anheften, Punkten, Geräteklick und Brücke sowie Anbieter-Sichtbarkeit unter API 30. Keine dieser Grenzen verlangt abgeschnittene Launcher-Menüs, kontrastarme Schrift oder 40-dp-Listenplätze. Kein Schluss von Layout auf Dienst- oder Bindungsfehler.|

**Parität, soweit im Auftrag belegbar:** Die ältere Lückentabelle in `einstellungen.md:64–91` nicht isoliert verwenden. Endstand ab :121, insbesondere :151, Board:141–143 und `sync/JobEditorScreen.kt:270–406`, `settings/BackgroundSettings.kt:219–255`, `share/ExecHostSection.kt:169–221`, `share/ExecProgramsDialog.kt:85`, `share/ExecAuditDialog.kt:64` belegen Bedienelemente für Zeit-Toleranz, Größen-/Altersfilter, Bandbreite, Parallelität, sichere Kopien, Prüfung, Wiederholungen, Pausen, Prüftakt, Konto, Programme und Protokoll. Kein pauschales Fehlen dieser Optionen. Android zeigt Konflikte und Versionen; den Terminalstatus aus Board:144 kann diese Prüfung nicht aktualisieren. Die sichtbare Restlücke zu Board:91 ist 025. Dokumentanbieter statt Laufwerksbuchstabe, kein USB-Laufwerktrigger, kein SSH-Agent, Android-spezifische Hintergrund-/Berechtigungsdialoge, fester APK-Feed und fehlende Desktop-Pluginverwaltung (`einstellungen.md:23–35,101–111`) sind keine Android-Designfehler. Arch:223 nennt den Android-Stub für den nativen Quick-Share-Pfad. Keine neue Integration unterstellen.

**Routenvertrag:** `U/AppNav.kt:129–171` kodiert und verteilt OpenLocation/ShowTransfers an Files, OpenJobConflicts an Sync, ShowShareRequests/OpenScreen/OpenApps/ShowScreenGrid an Share, ShowUpdate/ShowBackgroundSettings/OpenVaultCompare/ShowLauncherSettings an More sowie SelectTab an sein angegebenes Ziel. Diese Verteilung und die Unterscheidung des Tresor-Jobpräfixes beibehalten. Die sichtbaren Hauptziele bleiben „Dateien“, „Sync“, „Einstellungen“, „Mehr“ in dieser Reihenfolge.

**Medienvertrag:** `medien.md:7–27` und Arch:222 schützen Systemrotation samt Sperre, pfadgebundenen Zustand, normalisierten Bildfokus, genau einen aktiven Player, Position/Pausenabsicht, Pause im Hintergrund und Wachhalten ausschließlich bei laufendem Video mit gebundener Surface. Das Menü „In App öffnen“/„Öffnen mit…“, Wischen, Zoom, Pfeil-/Bildtasten, Laden und Wiederholen bleiben. Der Fernbildschirm ist ein getrennter Transformationspfad (010), kein Anlass für einen Ausrichtungsschalter.

## D · Umsetzungsspezifikation – ohne neue Bibliothek

`android/app/build.gradle.kts:93–99,151,179–197`: minSdk 30, compile/target 36, Compose-BOM, Activity Compose, Lifecycle, Material 3 und Material 3 Adaptive sind eingebunden. Die aufgelöste Versionsnummer des Katalogs ist hier nicht geprüft. Nur bestehende Bausteine nutzen: `currentWindowAdaptiveInfo()`, `BoxWithConstraints`, `Row`/`Column`, `FlowRow`, Listen, `rememberTextMeasurer`, bestehende App-Navigation. Kein Versionswechsel, kein neues Navigation-, Player- oder Foldable-Paket. `Theme.kt` unverändert: Dynamic Color ab API 31, blaue Palette auf API 30, System/Hell/Dunkel aus `AppPrefs.theme`. `L/theme/LauncherTheme.kt:13–28` bleibt selbstständig. Keine neue Konfigurationsdatei.

**Maßstab, geprüft 24.12.2026:** [Android-Fensterklassen](https://developer.android.com/develop/ui/compose/layouts/adaptive/use-window-size-classes) und [Falzgeometrie](https://developer.android.com/develop/adaptive-apps/guides/foldables/make-your-app-fold-aware) für verfügbare Fläche statt Gerätetyp; [Insets und Konsum](https://developer.android.com/develop/ui/compose/system/insets-ui) für die Aufteilung zwischen Rahmen und Kind; [Spaltenmessung](https://developer.android.com/reference/kotlin/androidx/compose/foundation/layout/Column.composable) für die Reihenfolge ungewichteter und gewichteter Elemente. [Schriftskalierung](https://developer.android.com/about/versions/14/features) ist bei großer Schrift nicht durchgehend linear; [Touch-Ziele](https://developer.android.com/develop/ui/compose/accessibility/api-defaults) können implizit wachsen, gewinnen dadurch aber keinen eigenen Layoutabstand. [Gestenschlüssel](https://developer.android.com/reference/kotlin/androidx/compose/ui/input/pointer/pointerInput.modifier), [BackHandler-Priorität](https://developer.android.com/reference/kotlin/androidx/activity/compose/BackHandler.composable) und [Fensterschutz](https://developer.android.com/security/fraud-prevention/activities) begründen die Abgrenzungen in 001, 010 und 017.

### D1 · Reihenfolge und Abnahmeziele

1. **Schutz und Auswahl zuerst** (001–003; FilesBrowser, TabsSheet, VaultSyncSheet, VersionsScreen). Gemeinsame sichtbare Tab-IDs für Rendering und Schutz, atomare Zielwahl, verfahrenslokale Seitenwahl. Ergebnis: Kein ungeschützter sichtbarer Tresorname; Abbruch verändert weder Standort noch folgende Wiederherstellung.
2. **Rahmen und Geometrie** (004–006, 013–014). Ein abgeleitetes Fensterprofil pro Host, keine persistierte Größenklasse. C: Bar mit vier unveränderten Zielen, ein Dateibereich, Orte modal. M: Bar bleibt bei tragfähiger Höhe; bei niedriger Höhe unter 480 dp Rail nur, wenn Beschriftungen und Inhaltsbreite passen. E: Rail, zwei unabhängige Bereiche. Bei 915×412 zuerst permanente Ortsleiste durch den vorhandenen Orte-Zugang ersetzen; bei ausreichend Platz wieder einblenden. Bei niedriger Höhe Rail-Ziele scrollbar statt abschneiden. Bei großen Beschriftungen Höhe nach Text messen, „Einstellungen“ nicht auf ein namenloses Symbol reduzieren. Ziel: Auswahl, ⋮, Pfad, Filter, sichtbare Dateizeile und aktive Operation bleiben erreichbar, ohne Tab oder Auswahl zu verlieren.
3. **Lokale Breite statt zweiter Fensterabfrage.** Nutzbreite = lokal gemessene Breite nach tatsächlich belegter Rail und nicht konsumierten sicheren Rändern. Zwei Pane-Budgets einschließlich ihrer Trennfläche zuerst reservieren, 280 dp Orte nur aus freiem Rest. Mindestbudget aus breiterer Kopfvariante, Zielgrößen und Platz für einen sinnvollen Dateinamen ermitteln. Unterhalb dieses Budgets Zähler in eigene Zeile und Aktionen umbrechen; wenn nötig Werkzeuge H mit festem Abbruch und ⋮. Pfad H, Filterfeld über Optionen. Eine trennende Falz aus verfügbarer Adaptive-Posture in lokale Koordinaten übersetzen: vertikal je Seite ein nutzbares Rechteck; horizontal Bild/Liste oberhalb, Werkzeuge unterhalb, bei unzureichender Fläche scrollbarer Inhalt innerhalb der nutzbaren Teilfläche. Keine Falz aus dem Seitenverhältnis erraten. Keine persistierte Änderung von Pane-ID, Fokus, Tabs, Zielvorschlag oder Layoutdaten durch reine Größenmessung.
4. **Fenster und Dialoge** (007–009, 011–016, 020–024). App-Rahmen verbraucht die belegte Navigationsfläche genau einmal. Bar, Rail und Zielinhalt besitzen getrennte Kanten. Bei Scaffold-Inhalt tatsächliches `padding(innerPadding)` plus `consumeWindowInsets(innerPadding)`, danach nur unbeanspruchte sichere Seiten/Unterkante; IME am verbleibenden scrollbaren Formular. Nicht auf allen Ebenen pauschal `safeDrawingPadding()` addieren. Dialoge und Sheets messen ihr eigenes Fenster; vom Plattform-Dekor und Material bereits belegte Ränder nicht duplizieren. Bild darf randfüllend sein, Steuerung nicht. Bei H≤412 dp oder IME: Überschrift kompakt, Aktionsfuß zuerst messen, Körper `weight(1f, fill=false)` mit genau einem vertikalen Scrollbesitzer. Bei zu wenig Resthöhe flächiger Dialog im selben Ablauf mit scrollender Überschrift; kein zweiter Bestätigungsschritt. Formulare auf breiten Fenstern zentriert, Richtwert 560 dp wie Onboarding, Berichte dürfen breiter sein. `LazyColumn` nicht in einen unbegrenzt vertikal scrollenden Elterncontainer setzen. Ergebnis: fokussiertes Feld, Fehlermeldung, Primäraktion und Abbruch erreichbar.
5. **Rückwege und Rückmeldung** (017–019, 025, 027–029). `AppNav`-Namen, kodierte Werte, `MainTab.Share`, `MoreRequests`, bestehende Mehr-Quereinstiege sowie Benachrichtigungsziele unverändert lassen. Reihenfolge Back: offenes Fenster → lokaler Unterzustand → aufrufende Seite → Hauptziel. Einmalige Ereignisse nicht doppelt konsumieren. Deutsche Aktionsverben, sichtbare Zielnamen, Text zusätzlich zu Statusfarben. Fehler der jeweiligen Datenquelle mit erneutem Laden; leere Liste erst nach erfolgreicher Antwort. Fokus nach Schließen zurück zum Auslöser. Ergebnis: identisches Ziel bei Pfeil und System-Zurück auf derselben Ebene, ausstehende Anfrage bleibt auffindbar.
6. **Betrachter und Launcher** (009–011, 014–016, 024, 026). Identische transformierte Bildgrenzen für Zeichnen, Cursor, Sichtbarkeit und Eingabe. Startbildschirm-Raster, Vorschau, Drop-Zonen, Größenänderung und Dock aus einer Messung; IME nur in der offenen Ebene. Kein Umschreiben gespeicherter Zellen allein wegen Schrift, Menü oder Tastatur. Ergebnis: nach Resize kein veralteter Versatz; alle Launcher-Aktionen weiter per Touch, Tastatur und Bedienungshilfe erreichbar.

### D2 · Gemeinsame Prüfsignale für die spätere Umsetzung, nicht ausgeführt

- Geometrien 360×640, 412×915, 915×412, Breiten 599/600/839/840/1200/1600 dp sowie schrittweiser Split-Resize bis 320 dp; Höhen 320/412/479/480 dp; vertikale und horizontale Trennung, beidseitige Cutouts, Gesten- und Dreitastennavigation, IME ein/aus. Die beiden großen Breiten sind E-Unterfälle. Umschalten bei offenen Dialogen und laufender Auswahl, Wiedergabe und Fernsteuerung.
- Schrift 85/100/125/150/175/200 %, Anzeigegröße klein/Standard/groß, Hell/Dunkel, Dynamic Color und blaue Palette. Sp für Schrift, dp für Abstände. Messen mit aktueller Dichte, Schrift und tatsächlichem Label. Keine künstlich begrenzte Schrift. Volltext bei Pfaden, Warnungen und Entscheidungsgrundlagen; Ellipse nur in Übersichten mit erreichbarem vollständigem Wert.
- Je 48×48 dp disjunkte Bedienziele für eigenständige Aktionen, auch bei kompakter Liste. TalkBack-Namen und Zustände, Überschriften, Auswahl, Fehlerhinweis als Live-Region, Tab/Shift+Tab, D-Pad, Enter, Escape/Back und sichtbarer Fokus. Kontrastziel nach [WCAG 2.2, 1.4.3](https://www.w3.org/TR/WCAG22/#contrast-minimum) und [1.4.11](https://www.w3.org/TR/WCAG22/#non-text-contrast) (Abgleich 24.12.2026), Stufe AA: 4,5:1 normaler Text, 3:1 große Schrift und erforderliche Bedienelemente. Keine Behauptung vermessener Dynamic-Color-Paare.
- Bestandspfad: vorhandene Präferenzen, Orte einschließlich gleichlautender Pfade auf getrennten Verbindungen, Lesen/Schreiben, Abbruch, Konfliktkopien, Wiederholungen, Papierkorb, Sperren, Rechte, gespeicherte Anmeldungen, automatische Updates und bestehende Gegenstellen bleiben unverändert. Kein Eingriff in Bridge, IPC, Protokoll, Berechtigungsdialoge, Standardwerte oder Updateablauf. Diese **P1-Basis** gilt für jeden folgenden Fix. Die Nachweise begründen das Design, nicht eine bereits erfolgte Laufzeitabnahme.

## E · Einzelbefunde nach P8

### K0 (Blocker)

#### R1-6-001 · Sichtbare Tresornamen verlieren den Fensterschutz beim Pane-Wechsel

1. **ID:** R1-6-001
2. **Parameter:** P3.2, P7.2
3. **Schweregrad:** K0 (Blocker)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultsScreen.kt:165–173` (entsperrter Standort) → `android/app/src/main/java/app/smartexplorer/android/ui/AppNav.kt:150–152` (tabFor) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesScreen.kt:84–96,190–196,238–258,337–345` (FilesScreen → FilesBrowser → PaneView). `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesViewModel.kt:79–81,146–156,197–205` (setPanes/openLocation), `android/app/src/main/java/app/smartexplorer/android/ui/vaults/SecureWindow.kt:15–37,55–62` (SecureFlags.release).
5. **Realer Auslösepfad & Auswirkung:** Bei zwei Bereichen links einen entsperrten Tresor, rechts einen lokalen Ordner anzeigen. Rechts berühren: Schon im Initial-Pass wechselt activePane. Links bleiben Klartextnamen im Bild; die einzige S6-Bedingung prüft jetzt rechts. Der letzte Halter entfernt FLAG_SECURE. Bei einer sonst erlaubten Systemaufnahme schützt die App die linke Fläche nicht mehr. K0 wegen Ausfall der expliziten Schutzgrenze, nicht wegen eines behaupteten beobachteten Abflusses.
6. **Prüfung auf bestehende Absicherung:** V/G. Der Referenzzähler hilft nur bei einem vorhandenen Halter. `A/MainActivity.kt:39–58` setzt keinen dauernden Schutz. `FilesSheets.kt:48–63` zeigt zudem Titel und Pfade sämtlicher Tabs im eigenen Sheet; bei lokalem Fokus ist Vererbung keine ausreichende Garantie. E11 begrenzt Freigaben, nicht Bildschirmaufnahmen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Dieselbe synchron berechnete Menge sichtbarer Tab-IDs für Schutz und Zeichnung nutzen, nicht erst den nachgelagerten setPanes-Effekt. Bei einem sichtbaren Tresor SecureWindow halten, bis der letzte sensible Inhalt verschwindet. Tab-Sheet bei sensiblen Titeln selbst mit SecureOn schützen wie `VaultUnlockSheet.kt:158–163`. Kein pauschales Aufnahmeverbot für lokale Ansichten, kein neues Entsperren, keine Änderung an Tresoren oder Fokus.

### K1 (Hoch)

#### R1-6-002 · Abgebrochene Ordnerwahl vermischt Standort-ID und Ordner-Lokator

1. **ID:** R1-6-002
2. **Parameter:** P6.2, P1.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultsScreen.kt:100–114` (VaultsHost) → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultSyncSheet.kt:45–68,76–81,94–104` (VaultSyncSheet) → `android/app/src/main/java/app/smartexplorer/android/ui/picker/LocationPickerDialog.kt:134–152,199` (back/onPick).
5. **Realer Auslösepfad & Auswirkung:** Bei zwei Standorten derselben Gruppe zuerst den zweiten Standort wählen, dann Ordner, dann im Picker „Abbrechen“. target wurde bereits zu „location“, with enthält noch die Standort-ID. „Erstellen“ ist aktiviert und übergibt genau dieses falsch typisierte Paar an VaultApi.syncCreate. Nicht belegt ist, ob der Kern es akzeptiert.
6. **Prüfung auf bestehende Absicherung:** V. Die Freigabebedingung prüft nur replica oder with != null. onDismiss ändert allein picking. Der Picker selbst liefert einen vollständigen Lokator nur bei onPick. Eine mögliche Ablehnung im Kern korrigiert die angezeigte Auswahl nicht.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Entwurf vom übernommenen Ziel trennen: replica, site(id), location(locator). Nur onPick ersetzt beide Werte zusammen; Abbruch behält Standort, Name und Richtung. Bestehende Argumentnamen und vollständigen Lokator erst am Aufruf aus der Variante erzeugen. Keine Migration und kein erneuter Dialog.

#### R1-6-003 · Zielseite einer abgebrochenen Altversions-Wiederherstellung wirkt nach

1. **ID:** R1-6-003
2. **Parameter:** P7.1, P7.3, P1.1
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/sync/VersionsScreen.kt:36–44,73–81,88–116` (VersionsScreen: selected, legacySide, restoreVersion) → `android/app/src/main/java/app/smartexplorer/android/ui/sync/SyncFields.kt:128–151` (RadioGroup).
5. **Realer Auslösepfad & Auswirkung:** Ältere Sicherung ohne side auswählen, „In Ziel wiederherstellen“ markieren, abbrechen und eine weitere Altversion öffnen. Die Wahl b bleibt erhalten. Bei langem Pfad und 412 dp Fensterhöhe steht die Wahl nach Pfad, Datum und Hinweis im nicht scrollbaren Textbereich. Bestätigen verwendet b, selbst wenn die Vorbelegung nicht sichtbar ist. Nachgewiesen ist der Aufrufparameter, kein Verlust einer Datei.
6. **Prüfung auf bestehende Absicherung:** G/E. Der Listen-Scroll liegt außerhalb des Dialogs. Abbrechen löscht nur selected. Versionen mit eigener side sind davon ausgenommen. Die angekündigte Sicherung vor dem Restore ersetzt die Zielwahl nicht.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Wahl an den geöffneten Dialog und Job/Token binden, bei neuem Öffnen den bisherigen Anfangswert a setzen. Aktuelles Ziel vor dem Pfad anzeigen, Körper V; beim Klick die angezeigte Seite vor dem Coroutine-Start erfassen. Explizite side, Archiv, Vorsicherung und ein bestehender Bestätigungsschritt bleiben.

#### R1-6-004 · Rail, fester Ortsbereich und zwei Dateibereiche konkurrieren ab 840 dp

1. **ID:** R1-6-004
2. **Parameter:** P7.1, P7.2, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/AppRoot.kt:105–109,130–175` (MainShell) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesScreen.kt:84–91,193–211,238–258,348–379` (FilesBrowser/PaneView) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesTopBar.kt:126–169` (SelectionTopBar).
5. **Realer Auslösepfad & Auswirkung:** 840 dp Breite, Datei lange drücken. Je Pane verbleiben (840 − 280 − Railbreite)/2 < 280 dp. Auswahl aufheben, kopieren, ausschneiden, löschen, teilen und ⋮ benötigen bereits 6 × 48 = 288 dp, ohne Zähler. Bei 915 dp und angenommener Rail von 80 dp sind es 277,5 dp. Zähler und sechs unabhängige Mindestziele passen nicht in diese Zeile.
6. **Prüfung auf bestehende Absicherung:** G. Disabled entfernt den Ausschneiden-Platz nicht. Kein Umbruch der actions; ⋮ enthält die nur dort in der Auswahlleiste verfügbaren Befehle „Alle auswählen“ und „Auswahl umkehren“. Die Entscheidung wide verwendet die Fensterbreite statt der Pane-Breite.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Nach D1 Ortsleiste bei Platzmangel zum vorhandenen Drawer machen, Orte-Taste auch im Split anbieten. Titel/Zähler und Aktionen trennen, letzte Aktionen nicht abschneiden. Zwei Panes, aktiver Rahmen, direkte Dateibefehle und `FilesViewModel.kt:159–164` (otherPaneLocation) bleiben erhalten.

#### R1-6-005 · Rekursiver Einzug verbraucht die gesamte Namensspalte

1. **ID:** R1-6-005
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/files/FileList.kt:141–189` (ScanList mit tree=true) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FileRow.kt:67–99,109–147,177–181` (FileRow, PlaceholderRow, RowMenu).
5. **Realer Auslösepfad & Auswirkung:** 360 dp breit, rekursiver Treffer Tiefe 13, Standardzeile ohne Auswahl. Platzbedarf neben dem Namen: 8 + 16×13 Einzug, 32 Baum, 40 + 16 Symbol, 8 Textabstand, 48 Menü = 360 dp. Ab Tiefe 22 erreicht der Einzug allein 360 dp. Kompakte Zeilen belegen 44 dp, der Klappschalter 32 dp; Standardzeilen halten zwei Textzeilen in 60 dp.
6. **Prüfung auf bestehende Absicherung:** G. Eine Ellipse liefert bei null Breite keinen Namen. LazyColumn scrollt vertikal. Die implizite Touch-Erweiterung sichert bei 44 dp Zeilenabstand keine getrennten 48-dp-Ziele. Keine Tiefenbegrenzung im gezeigten Renderer.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Visuellen Einzug nach Mindestbreite für Name, Menü und Klappziel deckeln; Tiefe und vollständigen Namen semantisch erhalten. Mindesthöhe 48 dp kompakt bzw. 60 dp normal mit Wachstum, Meta bei Bedarf darunter. Platzhalter auf dasselbe Höhenmodell abstimmen. AppPrefs.compact, Baumtiefe, Trefferreihenfolge und Auswahl unberührt.

#### R1-6-006 · Offene Remote-Bearbeitungen verdrängen Browser und Einfügeleiste

1. **ID:** R1-6-006
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesViewModel.kt:230–243` (onResume → reloadEdits) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesScreen.kt:121,228–242,282–298` (Scaffold.bottomBar → BottomBars) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesBars.kt:57–75` (EditCard).
5. **Realer Auslösepfad & Auswirkung:** Mehrere remote geöffnete Kopien extern ändern und mit sechs ausstehenden Änderungen in ein 412 dp hohes Fenster zurückkehren. Jede Karte enthält Außenabstand, oberen Abstand, zwei Texte und zwei Schaltflächen in einer Reihe. Schon 6 × (8 + 12 + 48) = 408 dp ohne Texte. Kein eigener Scrollweg zur letzten Karte, keine nutzbare Reserve für die Dateiliste.
6. **Prüfung auf bestehende Absicherung:** G. filter { it.modified } filtert Zustand, nicht Menge. Die Liste im Inhalt kann den getrennten Scaffold-Fuß nicht scrollen. Zugriffs-, Transfer- und Einfügeleiste teilen denselben Fuß.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Dem Fuß nach Messung von Browserkopf und Mindestlistenbereich ein Höhenbudget zuweisen, Änderungen darin als scrollbare Liste mit stabiler Datei-ID zeigen. Laufende Transfers und Einfügen im erreichbaren Aktionsbereich. Keine Kopie automatisch hochladen/verwerfen; Upload-, Konflikt- und Abbruchpfad unverändert.

#### R1-6-007 · Eigenschaften und Ansichtsoptionen haben keinen inneren Scrollweg

1. **ID:** R1-6-007
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/files/FileActions.kt:341–358,379–384` (showProperties/closeProperties) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesOverlays.kt:126–143` (Sheets) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesSheets.kt:103–135,145–189` (ViewOptionsSheet, PropertiesSheet, Property).
5. **Realer Auslösepfad & Auswirkung:** 30 Dateien auswählen und „Eigenschaften“ öffnen. Bis zum Ergebnis oder beim Fehler listet „Ort“ die Pfade mit Zeilenwechseln auf. Typ, Größen, Datum, Fehler und „Pfad kopieren“ folgen außerhalb der verfügbaren Höhe. Bei 915×412 konkurrieren auch Sortieroptionen und vier Schalter in „Ansicht“ um einen starren Körper.
6. **Prüfung auf bestehende Absicherung:** G. skipPartiallyExpanded verändert Sheet-Anker, nicht die Scrollbarkeit der Column. Der Titel ist begrenzt, der Ortswert nicht; die Liste des Tab-Sheets ist hier nicht eingebunden.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Ein V-Körper je Sheet, bei großen Auswahlen Pfade als Listeneinträge statt eines riesigen Textes. Schlüssel/Wert bei Platzmangel stapeln; Kopieren als fester Fuß. Bestehende vollständige locations, Task-Abbruch beim Schließen, Sortierung und direkte AppPrefs-Umschaltung behalten.

#### R1-6-008 · Passwort- und Sync-Sheets lassen Pflichtfelder und Aktionen unter den Rand geraten

1. **ID:** R1-6-008
2. **Parameter:** P7.1, P7.2, P1.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultsScreen.kt:93–114` (VaultsHost) → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultSettingsScreen.kt:133,178–223` (PasswordSheet), `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultUnlockSheet.kt:158–207` (VaultUnlockSheet), `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultSyncSheet.kt:53–92` (VaultSyncSheet).
5. **Realer Auslösepfad & Auswirkung:** Bei 915×412 mit geöffneter Tastatur Passwort ändern: drei Felder, Titel, Mindestlänge, Schlüsselhinweis und Fehler vor „Ändern“. Bei angenommenen 210 dp IME bleiben höchstens 202 dp; drei Felder mit 48 dp und sechs Abstände à 12 dp benötigen schon 216 dp. Beim Entsperren kommen je nach Standort Geräteoptionen hinzu, beim Sync wächst die Anzahl der Chipzeilen mit den Standorten.
6. **Prüfung auf bestehende Absicherung:** V. Alle drei Inhalte sind nicht scrollende Columns. navigationBarsPadding und volle Expansion erzeugen keine zusätzliche Höhe. FlowRow löst nur die Breite. Die Passwortfelder sind bereits mit sicheren Fenstern geschützt.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Körper V, Fokus zum Feld mit Fehler nachführen, Abschluss und Abbruch im eigenen Fuß. SecureOn, NoAutofill, ClearOnStop, vorhandene Gerätebestätigung, Arbeitszustand und Löschen der Eingaben unverändert lassen. Keine Geheimnisse in rememberSaveable; kein zusätzlicher Nutzerentscheid.

#### R1-6-009 · Maschinenanmeldung reserviert keine Bildfläche

1. **ID:** R1-6-009
2. **Parameter:** P7.1, P7.2, P7.3
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareScreen.kt:347–355` → `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareDialogHost.kt:118–119` → `android/app/src/main/java/app/smartexplorer/android/ui/login/LoginTargetDialog.kt:75,101–102` → `android/app/src/main/java/app/smartexplorer/android/ui/login/LoginViewScreen.kt:47–88,95–123` (LoginViewScreen/LoginKeyboard).
5. **Realer Auslösepfad & Auswirkung:** „Maschinenanmeldung“ öffnen, Sitzung mit Challenge anzeigen, Steuerung und Tastatur einblenden. Bei 412 dp Höhe und großer Schrift stehen Maschinen-ID, Pin, Benutzer, Status, Sitzungsdaten, drei Generationen, sechs Rechtewerte und zwei Knopfreihen vor dem einzigen gewichteten Kind LoginCanvas. Übersteigt der Block die Resthöhe, erhält die steuerbare Fläche 0 dp.
6. **Prüfung auf bestehende Absicherung:** G/B. Der Zieldialog scrollt; das anschließende Vollformatfenster nicht. IME- und Navigationsabstand schützen Ränder, nicht den Restplatz. Das transparente 1-dp-Feld dient der Eingabeübertragung und ist kein Touch-Button.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Identität, Benutzer und Zugriffsstatus als kompakten, lesbaren Kopf mit scrollbaren technischen Details zeigen; Pin vollständig zugänglich lassen. Bei Q Details seitlich, sonst höhenbegrenzt; Bild und feste Beenden-Aktion zuerst budgetieren, Werkzeuge umbrechen. Tokenbindung, Rechteprüfung, Eingabefreigabe, SAS, ON_PAUSE und Freigabe gedrückter Tasten nicht verändern.

#### R1-6-010 · Gezoomtes Fernbild kann beim Resize vollständig aus dem Fenster wandern

1. **ID:** R1-6-010
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewScreen.kt:166–167,250–264,354–356,639–655,682–703` (ScreenViewScreen: transform, geometry, gestures) → `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenTouch.kt:30–85,93–106` (ViewTransform.contentSize, clamp, toSource).
5. **Realer Auslösepfad & Auswirkung:** Annahme für das Rechenbeispiel: laufende Komposition, unveränderte 16:9-Quelle, Einpassen, konstante Dichte, Resize 1200×800 → 360×640 dp. Bei Zoom 3 ist die Bildbreite zuvor 3600, maximaler panX +1200. Danach Breite 1080, zulässiger Versatz +360. Mit altem panX beginnt das Bild bei (360−1080)/2+1200 = 840 dp, rechts außerhalb des Fensters. Der Sichtbarkeitspfad bekommt ein leeres Schnittrechteck.
6. **Prüfung auf bestehende Absicherung:** B. clamp läuft bei Zoom und Pan; der Reset-Effekt beobachtet nativePixels und Streamgröße, nicht die Fenstermaße. Die aktuelle geometry für den Eingabemapper hilft nicht gegen veraltetes panX. Der lokale Gestenblock bindet viewW/viewH/aspect mit pointerInput(Unit). Doppeltippen kann zurücksetzen, ist aber keine automatische Anpassung. Keine Behauptung für vollständige Activity-Neuerzeugung.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bei jeder neuen Geometrie normierten Fokus übernehmen und Versatz vor dem Zeichnen begrenzen; ein gemeinsames Rechteck für Surface, Bitmap, Cursor, Sichtbarkeit und Rücktransformation. Gestenwerte über aktuelle Referenz oder passende Keys aktualisieren. 1:1, Zoomgrenzen, Release bei Sichtverlust, Stream und Steuerrechte erhalten; kein Reconnect als Layoutworkaround.

#### R1-6-011 · Die se-Auswahlliste nimmt „Hinzufügen“ den Platz

1. **ID:** R1-6-011
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/launcher/ui/EditMode.kt:78–80` → `android/app/src/main/java/app/smartexplorer/android/launcher/ui/HomeScreen.kt:363–372` → `android/app/src/main/java/app/smartexplorer/android/launcher/se/SeLayers.kt:98–156` (SeSheet) und `android/app/src/main/java/app/smartexplorer/android/launcher/widgets/WidgetPicker.kt:130–175` (WidgetPicker).
5. **Realer Auslösepfad & Auswirkung:** „se-Elemente“ mit acht verfügbaren Einträgen in 412 dp Höhe öffnen. Panel maximal 329,6 dp bei angenommener screenHeightDp=412. Allein 8 × 48 = 384 dp Listeneinträge füllen den Rest nach Titel und Padding. Die ungewichtete Liste vor dem Fuß lässt „Hinzufügen“ ohne Höhe. Derselbe Aufbau verdrängt bei vielen Widget-Gruppen „Schließen“; Widget-Hinzufügen selbst erfolgt dort in der Zeile.
6. **Prüfung auf bestehende Absicherung:** L. Die Liste scrollt nur ihre Einträge, der Fuß ist ein Geschwisterelement. `LauncherActivity.kt:47–50,64–70` schließt per Back, übernimmt die Auswahl aber nicht. Kein Schluss auf den Emulatorbefund zum Widget-Anheften.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Panel aus lokalen sicheren Constraints berechnen. Fuß mit umbruchfähigen Aktionen vorab messen, Auswahl per weight(1f, fill=false) begrenzen. Widget-Suchfeld über der IME halten. Seeding, bereits vorhandene Elemente, Auswahl, Bindung und bestehende Systemkonfiguration bleiben intakt.

#### R1-6-012 · Ordneroption beim Löschen ist bei großer Schrift nicht durchscrollbar

1. **ID:** R1-6-012
2. **Parameter:** P7.1, P7.2, P1.2
3. **Schweregrad:** K1 (Hoch)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/files/FileActions.kt:258–274` (requestDelete) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesOverlays.kt:54–65` (Dialogs) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FileDialogs.kt:149–196` (DeleteDialog).
5. **Realer Auslösepfad & Auswirkung:** Gefilterte rekursive Ansicht, nur Verzeichnisse markieren, löschen. count ist 0; erst „Auch … samt Inhalt löschen“ macht total positiv. Im niedrigen Fenster bei 200 % beanspruchen mehrzeilige Warnung und Ordneroption den Textbereich vor der Papierkorbwahl. Ist die Pflichtoption unterhalb des sichtbaren Ausschnitts, bleibt „Löschen“ ohne erreichbare Freigabe deaktiviert.
6. **Prüfung auf bestehende Absicherung:** G. Das ist kein unbeabsichtigtes Löschen: enabled = total > 0 schützt korrekt. Der Material-Dialog hat Aktionsslots, aber der eigene Column-Textteil keinen Scrollweg; der Konfliktdialog in derselben Datei ab :275–280 besitzt ihn.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Warnung, Ordneroption und Papierkorbwahl als zusammenhängenden V-Körper mit fokussierbaren 48-dp-Zeilen setzen. Zähler und Aktionen sichtbar. Vorbelegung ohne Ordner, outermost-Auswahl, permanentes Löschen und bereits vorhandene Bestätigungen exakt beibehalten.

### K2 (Mittel)

#### R1-6-013 · Null-Inset-Seiten lassen den letzten Treffer im Bereich der Systemleisten

1. **ID:** R1-6-013
2. **Parameter:** P7.2
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/MainActivity.kt:39–42,109–113` (enableEdgeToEdge) → `android/app/src/main/java/app/smartexplorer/android/ui/AppRoot.kt:130–169` (MainShell) → `android/app/src/main/java/app/smartexplorer/android/ui/files/FilesScreen.kt:123–145` → `android/app/src/main/java/app/smartexplorer/android/ui/files/FolderSearch.kt:150–191,221–229` (FolderSearchPage), `android/app/src/main/java/app/smartexplorer/android/ui/files/ContentSearchPage.kt:135–137`, `android/app/src/main/java/app/smartexplorer/android/ui/trash/TrashScreen.kt:183–206,224`.
5. **Realer Auslösepfad & Auswirkung:** Im breiten Fenster mit Rail und unterer Dreitastennavigation bis ans Ende der Ordnersuche oder des Papierkorbs ohne Auswahl scrollen. Ohne untere App-Bar reichen die Listen bis an die Unterkante; die letzte Zeile hat keinen zusätzlichen Scrollraum für die überlagernde Systemleiste. Die fokussierte Ordnersuche berücksichtigt auch die IME nicht explizit.
6. **Prüfung auf bestehende Absicherung:** G. Der Root delegiert absichtlich; er konsumiert in E die Startkante, nicht unten. BrowserBody mit navigationBarsPadding ist hier kein Vorfahr. Inhaltssuche berücksichtigt IME, der Papierkorb nur den Auswahlfuß. Angegebene IME-Wirkung abhängig von der Fensterkonfiguration; keine Aussage über ein nicht geprüftes Manifest.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Gemeinsame Rest-Inset-Regel für diese Scaffold-Inhalte; horizontale sichere Ränder und unteres Listenende nach tatsächlich konsumierter Bar, bei Eingabe zusätzlich IME. Kein doppelter Abstand auf C. Suchzustand, „Zurück“ versus „Abbrechen“ und Papierkorbaktionen bleiben.

#### R1-6-014 · Fernbildschirm legt Abschlussaktionen über die Vollbildsteuerung

1. **ID:** R1-6-014
2. **Parameter:** P7.1, P7.2
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewScreen.kt:147–148,353,577–587,705–756` (ScreenViewScreen) → `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewBars.kt:111–138` (ScreenTopBar), `android/app/src/main/java/app/smartexplorer/android/ui/screen/FamilyScreen.kt:40–50` (FamilyWindowMenu), `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenTilesScreen.kt:73–99` (ScreenTilesScreen).
5. **Realer Auslösepfad & Auswirkung:** Verbindung endet bei eingeblendeter Leiste im Vollbild, oder Leiste nach Ende erneut einblenden. „Vollbild verlassen“ und „Erneut verbinden“/Schließen werden getrennt BottomCenter mit nur 8 bzw. 16 dp Abstand zum Rand gezeichnet. Die Flächen überlagern sich. Im randfüllenden Familienfenster liegt der Menüanker ungeachtet eines seitlichen Cutouts 8 dp vom Fensteranfang; das Raster hat unten nur 12 dp Inhaltspolster.
6. **Prüfung auf bestehende Absicherung:** B. Das Ausblenden nach drei Sekunden behebt die gleichzeitige Sichtbarkeit nicht. Oben hilft statusBarsPadding bei der regulären Leiste und im Raster; es ist keine horizontale Cutout-Behandlung. Beide Dialoge setzen decorFitsSystemWindows=false.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Gemeinsamer sicherer Fuß für Sitzungsende und Vollbildaktion mit eindeutiger Reihenfolge und IME-Abstand. Menü, Leiste und Rasterende am sicheren Rechteck ausrichten, Bild randfüllend lassen. Bestehende Randgeste, F11, Back-Stufen, Schließen, Neuverbinden, Familienmenü und Host-Eingabe behalten.

#### R1-6-015 · Launcher-Kontextmenü begrenzt nur die Startposition

1. **ID:** R1-6-015
2. **Parameter:** P7.1, P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/launcher/ui/HomeScreen.kt:85–120,373–375` (HomeScreen) → `android/app/src/main/java/app/smartexplorer/android/launcher/ui/ItemMenu.kt:101–117,133–193` (appRows, ItemMenu, MenuRowView) ← `android/app/src/main/java/app/smartexplorer/android/launcher/shortcuts/Shortcuts.kt:35–40` (forActivity).
5. **Realer Auslösepfad & Auswirkung:** Deinstallierbare App auf dem Startbildschirm mit vier Shortcuts lange drücken. Mit App-Info, Deinstallieren und Entfernen entstehen sieben Zeilen: 7 × 48 + 16 = 352 dp. Bei 320 dp Fensterhöhe passt der Inhalt selbst ohne Leisten nicht hinein. Die letzte Aktion ist nicht durchscrollbar.
6. **Prüfung auf bestehende Absicherung:** L. Das Raster kennt Leisten und Ausschnitt. Dem Menü werden die Rohmaße übergeben; y wird beim Platzieren oberhalb nur auf mindestens 8 dp begrenzt. Die Column scrollt nicht. Das Menü ist bewusst kein separates Popup: Shortcut-Drag benötigt denselben Pointer-Baum.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Anker, 240-dp-Wunschbreite und gemessene Höhe im sicheren lokalen Rechteck begrenzen, Innenliste V. Tippen, langes Ziehen, Abbrechen und Schließen auf der Hintergrundfläche im bestehenden Pointer-Baum trennen. Keine Kürzung der Shortcuts, keine neue Launcher-Freigabe.

#### R1-6-016 · Weiße Launcher-Navigation verschwindet auf weißem Hintergrund

1. **ID:** R1-6-016
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/res/values/themes.xml:9–19` (Theme.SmartExplorer.Launcher) → `android/app/src/main/java/app/smartexplorer/android/launcher/LauncherActivity.kt:58–80` → `android/app/src/main/java/app/smartexplorer/android/launcher/ui/HomeScreen.kt:85–115,322–336` → `android/app/src/main/java/app/smartexplorer/android/launcher/ui/HomePager.kt:65–89` (PageIndicator); `android/app/src/main/java/app/smartexplorer/android/launcher/model/GridGeometry.kt:21–39` (INDICATOR_DP).
5. **Realer Auslösepfad & Auswirkung:** Bei weißem Hintergrund hinter der Seitenanzeige bleiben weiße Punkte und „Alle Apps“ weiß auf weiß, Kontrast 1:1. Zudem erzwingt die Taste 48 dp Höhe im 32-dp-Band zwischen letzter Zellreihe und Dock. Der reservierte Platz ist 16 dp kleiner als die Taste.
6. **Prüfung auf bestehende Absicherung:** L. Die Clip-Form malt keine kontrastierende Fläche. ContentDescription und alternative Öffnung über Geste helfen nicht beim visuellen Erkennen. Der Systemleistenstil färbt keine Compose-Inhalte.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den Punkten und der Taste eine kontrastierende Material-Fläche mit passender onSurface-Farbe geben. Mindestens 48 dp im gemeinsamen Geometriemodell reservieren, bei Platzknappheit Fläche aus Dock-Innenabstand und Anzeige gemeinsam zuweisen statt gespeicherte Elemente zu entfernen. Seiten, Positionen, Drag-Vorschau und Dock-Hitboxen konsistent fortführen.

#### R1-6-017 · System-Zurück überspringt lokale Einstellungen und Vergleichsebenen

1. **ID:** R1-6-017
2. **Parameter:** P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/AppRoot.kt:128,195–212` (MainShell/DeviceSettingsRoot) und `android/app/src/main/java/app/smartexplorer/android/ui/more/MoreScreen.kt:141–181` (MoreScreen) → `android/app/src/main/java/app/smartexplorer/android/ui/settings/SettingsScreen.kt:98–109,157–161` → `android/app/src/main/java/app/smartexplorer/android/ui/settings/LanguagePacksScreen.kt:92–108`. Zweiter Pfad: `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultsScreen.kt:93–109` → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultCompareScreen.kt:97–104` → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultCompareDetail.kt:115–133` → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultMerge.kt:57–62`.
5. **Realer Auslösepfad & Auswirkung:** Unter „Darstellung → Sprachpakete“ schließt der Pfeil languagesOpen. System-Zurück führt dagegen aus dem Haupttab zu Dateien oder über Mehr zum Menü. Im Tresor-Zeilenmerge schließt der Pfeil nur merging, der übergeordnete BackHandler wechselt direkt zur Tresorliste. Damit geht der lokale Vergleichskontext verloren.
6. **Prüfung auf bestehende Absicherung:** G/E/V. `MoreParts.kt:94–115` bindet nur den Pfeil. Die Eltern-Handler sind aktiv, die genannten Teilansichten registrieren keinen eigenen Handler. Dialog-Dismiss und der gesonderte Lizenz-Handler in `AboutScreen.kt:146` beheben dies nicht.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den jeweils tiefsten lokalen Zustand über denselben Callback für Back und Pfeil verlassen. Nachfolgende Handler mit enabled steuern; auch Diagnose-Details und Tresorliste im Einstellungszweig beachten. Keine neuen Navigationstokens, kein zusätzlicher Prompt. Abbruch verwirft wie bisher nur den zugehörigen ungespeicherten Entwurf; nichts automatisch anwenden.

#### R1-6-018 · Der Einstellungs-Tab verwirft Hinweise auf ungesehene Anfragen

1. **ID:** R1-6-018
2. **Parameter:** P7.3, P6.2
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/AppRoot.kt:95–99,119–128,182–191` (CoreEvent.ShareRequest → TabIcon) → `android/app/src/main/java/app/smartexplorer/android/ui/settings/SettingsScreen.kt:80–119` (SettingsScreen) → `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareScreen.kt:166–190,199–209` (Requests/ShowShareRequests).
5. **Realer Auslösepfad & Auswirkung:** „Einstellungen → Darstellung“ geöffnet lassen, eine neue Anfrage erhalten und zu Dateien wechseln. Im Tab MainTab.Share wird das Ereignis nicht in den Zähler übernommen. Zudem setzt schon jeder Eintritt in den Tab den Zähler auf null. Der Badge kann fehlen, ohne dass der Nutzer Anfragen gesehen hat.
6. **Prüfung auf bestehende Absicherung:** E. Der Link mit incomingCount ist nur in ShareScreen komponiert, nicht bei Darstellung, Sprachpaketen oder Diagnose. Das ist eine Lücke der In-App-Anzeige, kein Nachweis verlorener Anfragen oder fehlender Systembenachrichtigungen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Ereigniszähler unabhängig vom aktiven Tab aktualisieren und mit tatsächlich offenen Anfragen abgleichen. „Neu“ erst nach Sichtbarkeit der Anfragen zurücksetzen, nicht beim Eintritt in Einstellungen. Gleicher Badge auf Bar und Rail, vorhandenes ShowShareRequests für Direktzugriff. Keine automatische Annahme oder erneute Freigabe.

#### R1-6-019 · Zugriffsfehler verschwinden beim Erstabruf und bleiben nach Erfolg stehen

1. **ID:** R1-6-019
2. **Parameter:** P5.2, P6.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareScreen.kt:167–173,341–344` (ShareBlock.Devices) → `android/app/src/main/java/app/smartexplorer/android/ui/share/SharePeers.kt:140–178,182–208,230–237` (DevicesSection → AccessSection).
5. **Realer Auslösepfad & Auswirkung:** „Geräte“ öffnen, erster share.access-Aufruf liefert CoreException. failure wird gesetzt, facts bleibt null; vor der Fehlermeldung endet die Funktion. Beim erfolgreichen nächsten Lesezyklus ist facts gesetzt, der alte Fehler aber nicht zurückgesetzt. So fehlt der Hinweis gerade beim Ausfall und erscheint nach Erholung.
6. **Prüfung auf bestehende Absicherung:** E. Die Wiederholung nach 15 s aktualisiert nur facts. act behandelt Schreibaktionen, nicht erfolgreiche Lesevorgänge. Der Leerfilter berücksichtigt auch reconfirm und workerError nicht; ob diese allein auftreten, ist ohne Bridge unbekannt und nicht Grundlage der Einstufung.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Lesestatus vor dem Null-Rücksprung anzeigen, nach erfolgreichem Lesen gezielt zurücksetzen, Schreibfehler separat halten. Alle handlungsrelevanten Felder in den Leerzustand einbeziehen; vorhandenes reloads für erneutes Laden nutzen. Rechte, Code-Erneuerung, 15-s-Takt und bisherige Bestätigung bleiben.

#### R1-6-020 · Lange Entscheidungsgrundlagen und betroffene Jobs sind im Dialog nicht vollständig lesbar

1. **ID:** R1-6-020
2. **Parameter:** P7.1, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultSettingsScreen.kt:95` → `android/app/src/main/java/app/smartexplorer/android/ui/vaults/VaultOpenPolicy.kt:73,98–119` (bindingText) → `android/app/src/main/java/app/smartexplorer/android/ui/common/ConfirmDialog.kt:24–38`. `android/app/src/main/java/app/smartexplorer/android/ui/connections/ConnectionsScreen.kt:227–242` (RemovalReportDialog), `android/app/src/main/java/app/smartexplorer/android/ui/sync/MirrorDialog.kt:77–104,127–154` (MirrorProgress), `android/app/src/main/java/app/smartexplorer/android/ui/screen/FamilyScreen.kt:69,79–85` (Diagnose).
5. **Realer Auslösepfad & Auswirkung:** Bei 915×412 und 200 % „Diesem Speicherort vertrauen“ öffnen. Mindestens sieben explizite Identitätszeilen plus Vertrauenshinweis stehen in einem starren Textslot. Ein langer Root verschiebt die Objektkennung aus dem Ausschnitt. Bei Entfernung einer Verbindung mit 20 abhängigen Jobs zeigt sich dasselbe mit der Jobliste; ebenso bei langen Spiegel-Auslassungen und vielen Fenstermitgliedern.
6. **Prüfung auf bestehende Absicherung:** G/V/E/B. Ein sichtbarer Material-Bestätigungsknopf scrollt nicht den eigenen Textslot. Die V-Flächen der aufrufenden Screens liegen hinter dem Dialog. Die Vertrauensprüfung im Kern ersetzt keine lesbare Identität. Keine Aussage über eine Umgehung dieser Prüfung.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den vorhandenen Textslot V machen, große Job- und Mitgliederlisten separat als begrenzte LazyColumn. Titel und Aktionsslots beibehalten, Bindungswerte vollständig umbrechen. Auch auf `sync/BlockDialog.kt:12–25`, `analytics/AppDetailDialog.kt:35–62` und `share/FamilyTargetsDialog.kt:44–51` anwenden. Keine Änderung an Vertrauen, Widerruf, Auftrag, Auslassungen oder Dialogzahl.

#### R1-6-021 · Fehler- und Fortschrittsseiten messen den Text vor der einzigen Abhilfe

1. **ID:** R1-6-021
2. **Parameter:** P7.1, P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/AppRoot.kt:73–81` (CoreState.Failed) → `android/app/src/main/java/app/smartexplorer/android/ui/onboarding/StartupScreens.kt:55–68` (StartupErrorScreen) → `android/app/src/main/java/app/smartexplorer/android/ui/common/Feedback.kt:32–60` (ErrorCard). `android/app/src/main/java/app/smartexplorer/android/ui/analytics/AnalysisScreen.kt:70` und `android/app/src/main/java/app/smartexplorer/android/ui/analytics/DuplicatesScreen.kt:79` → `android/app/src/main/java/app/smartexplorer/android/ui/analytics/ScanPages.kt:113–135` (ScanProgressPage).
5. **Realer Auslösepfad & Auswirkung:** Kernstartfehler bei großer Schrift in niedriger Fläche: Fehlermeldung und Anleitung werden vor „Protokoll teilen“ und „Erneut“ in einer nicht scrollenden Spalte gemessen. Beim Scan wird jede nicht leere Meldungszeile vor „Abbrechen“ gerendert. Bei erschöpfter Höhe fehlt der Scrollweg zur Abhilfe; Verlassen der Scanseite hält den Scan nicht an.
6. **Prüfung auf bestehende Absicherung:** G. safeDrawing beim Start begrenzt nur die Fläche. widthIn(max=560.dp) begrenzt nur die Breite. Beim Scan begrenzt maxLines=1 jede Einzelzeile, nicht die Anzahl der Zeilen. Keine Behauptung über konkrete maximale Kern-Fehlerlänge.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Abhilfe in separater, umbruchfähiger Fußzeile; Meldungsliste V. Fortschritt und Abbruchzustand ansagen. Retry ruft wie bisher Core.start auf, Logteilen bleibt explizit; Back beim Scan bleibt vom tatsächlichen Abbruch getrennt.

#### R1-6-022 · Wahlgruppen verbrauchen mehr Platz als ihr Container

1. **ID:** R1-6-022
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/connections/ConnectionForm.kt:60–74,105–110,176–188` (ConnectionFormPage/ChoiceRow); `android/app/src/main/java/app/smartexplorer/android/ui/settings/BackgroundSettings.kt:139–155` (BackgroundSettingsSection); `android/app/src/main/java/app/smartexplorer/android/ui/analytics/AnalysisScreen.kt:214–216,267` → `android/app/src/main/java/app/smartexplorer/android/ui/analytics/AnalysisOverview.kt:20–40` (AnalysisTabs); `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenTilesScreen.kt:40,78–88` und `android/app/src/main/res/values/strings.xml:175–181`.
5. **Realer Auslösepfad & Auswirkung:** Bei 360 dp und großer Schrift sind im SFTP-Formular nach Rand höchstens 164 dp je Authentifizierungssegment vor inneren Abständen frei, auch für „Schlüsseldatei“. Die drei Hintergrundmodi sind auf je eine Zeile begrenzt. Analyse setzt „Kacheln“, „Größte Dateien“, „Nach Dateityp“ in 328 dp nebeneinander; das Bildschirmraster platziert „Aktualisierung“ vor vier Intervallen. Der letzte Chip bekommt nur Restbreite, Segmenttexte werden nicht umgebrochen.
6. **Prüfung auf bestehende Absicherung:** G/E/B. Die Formularseiten scrollen vertikal, nicht innerhalb dieser Reihen. Das Entfernen des Häkchens in den Segmenten schafft kein dynamisches Breitenbudget. Die exakten Umschaltpunkte sind schriftabhängig; kein behaupteter einheitlicher Fehler ab einer festen Prozentzahl.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Vorhandenes Messmuster `settings/SettingsForm.kt:24–43` nutzen. Wenn ein Segment nicht passt, dieselben Werte als gestapelte Einzelauswahl; Chips F, Intervalltitel oberhalb. Gruppenrolle, aktive Auswahl und jeweilige Callbacks einschließlich BackgroundController.apply bleiben. Keine Option kürzen oder in ein neues Untermenü verlagern.

#### R1-6-023 · Treemap besitzt kleine direkte Treffer ohne einzeln adressierbare Kacheln

1. **ID:** R1-6-023
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/analytics/AnalysisScreen.kt:267–280` (NodeList) → `android/app/src/main/java/app/smartexplorer/android/ui/analytics/TreemapView.kt:98–138,156–162` (TreemapView/tilesOf) und `android/app/src/main/java/app/smartexplorer/android/ui/analytics/AnalysisParts.kt:150–168` (ChildRow).
5. **Realer Auslösepfad & Auswirkung:** Ordner mit zwei antippbaren Teilordnern im Größenverhältnis 99:1 analysieren. Bei 328×240 dp Kartenfläche bleiben für 1 % nur rund 787 dp², weniger als 48×48 = 2304 dp². Der Hit-Test folgt exakt der kleinen Fläche. Die Canvas-Semantik beschreibt ausschließlich die gesamte Treemap.
6. **Prüfung auf bestehende Absicherung:** G. Die 56×30-dp-Schwelle steuert nur die Beschriftung. Die vollständige Liste unter der Grafik ist ein funktionaler Alternativweg, daher K2 und kein Ausfall der Analyse. Keine pauschale Vergrößerung in die Nachbarfläche.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Flächentreue Grafik und direkten Tap erhalten. Aus derselben Kachelliste zugängliche benannte Aktionen und mit den Listenzeilen verknüpfte 48-dp-Ziele anbieten, Fokus visuell markieren. Label vor dem Zeichnen messen. Keine Änderung an Bytezahlen, Sortierung, Schätzungen oder Drill-down.

#### R1-6-024 · Die Textsuche drängt die Trefferrückmeldung aus der Zeile

1. **ID:** R1-6-024
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/viewer/TextViewer.kt:96–102,116–120,149–150,198–237` (TextViewerScreen → FindBar).
5. **Realer Auslösepfad & Auswirkung:** Bei 360 dp eine Datei im Quelltext öffnen, suchen und zum Dateiende springen. Die Meldung zu einem umgebrochenen Treffer erhält in der 336-dp-Reihe nur den Rest nach zwei Checkboxen, „Regex“, „Groß/Klein“, „Zurück“ und „Weiter“. Schon vier 48-dp-Ziele lassen höchstens 144 dp vor den Optionsbeschriftungen. Die einzeilige Meldung kann den Richtungswechsel nicht vollständig anzeigen.
6. **Prüfung auf bestehende Absicherung:** G. safeDrawing und IME schützen das Fenster, der H-Scroll der Textzeilen gilt nicht für FindBar. maxLines=1 und weight schützen die übrigen Elemente durch Verdrängen der Rückmeldung, nicht deren Lesbarkeit.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Optionen jeweils mit gemeinsamem Label und 48-dp-Ziel umbrechen, Vor/Zurück am Eingabefeld erreichbar halten, Meldung als eigene mehrzeilige Live-Region. Suchlogik, Regex, Groß-/Kleinschreibung, IME-Suche, Markdown-Umschaltung und Back-Priorität unverändert.

#### R1-6-025 · Bildkettenstatistik ist teilweise, nicht vollständig sichtbar

1. **ID:** R1-6-025
2. **Parameter:** P6.1, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenSession.kt:104–108,131,170–175` (ScreenSessionState.apply) → `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewDelivery.kt:34–54` (DeliveryReport.of) → `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewScreen.kt:558–559,729–730` → `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenChainInfoText.kt:17–39` (chainInfoLine) und `android/app/src/main/java/app/smartexplorer/android/ui/screen/ScreenViewBars.kt:111–138` (ScreenTopBar).
5. **Realer Auslösepfad & Auswirkung:** In einer Sitzung mit Stats-Ereignissen zeigt die Infozeile Codec, Decoderstufe, Rate und Übertragung. Die Oberfläche wertet frameTiming und stations nicht für eine Zeit- oder Stationsansicht aus. Auch bei vorhandenen Feldern kann man die Verzögerung daher nicht pro Station zuordnen.
6. **Prüfung auf bestehende Absicherung:** B. Board:91 (`VERB-ANDROID-STATISTIK`) ist nur teilweise aktuell: stats = event.body bleibt erhalten, chain.virtualDisplay und chain.rateCeilingKbps sowie Übertragungswerte werden ausgewertet. Ob und in welcher Form jede Gegenstelle beide Zusatzfelder bis zur Android-UI transportiert, ist unbekannt. Kein separater Befund zur Schlüsselbild-Fortsetzung ohne Beleg im freigegebenen Pfad.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Unter bestehender Bildschirmdiagnose eine scrollbare, optionale Detailansicht für gelieferte Stationsnamen und Zeitwerte mit den vertraglichen Einheiten einfügen. Fehlende Werte als „nicht gemeldet“ statt null Millisekunden. Vor Umsetzung Schema am zuständigen Port abgleichen; kein neuer Pflichtwert, keine Rohdatenprotokollierung, keine Änderung an Decoder oder alten Gegenstellen.

#### R1-6-026 · Geräte-Widget priorisiert den Status vor der Geräteidentität

1. **ID:** R1-6-026
2. **Parameter:** P7.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/res/xml/devices_widget_info.xml:5–12` und `android/app/src/main/res/xml-v31/devices_widget_info.xml:4–13` (minResizeWidth) → `android/app/src/main/res/layout/devices_widget.xml:3–25` (devices_list) → `android/app/src/main/res/layout/devices_widget_row.xml:3–39` (row_root, row_name, row_state), Zweck `android/app/src/main/res/values/strings.xml:13–16`.
5. **Realer Auslösepfad & Auswirkung:** Annahme: Der externe Host erlaubt die deklarierte Breite 110 dp. Nach 16 dp Rand, 10 dp Punkt und zwei Abständen à 8 dp bleiben 68 dp für Name und Status zusammen. row_state beansprucht zuerst seine Textbreite, row_name nur den Rest. Bei großer Schrift werden mehrere lange Gerätenamen ununterscheidbar. Bei kleiner Schrift beträgt die Mindestzeile nur 40 dp.
6. **Prüfung auf bestehende Absicherung:** L. Ellipse erhält keinen eindeutigen Namen bei fehlender Restbreite. Ein größerer Host kann den Engpass vermeiden, die Ressource erlaubt aber diese Mindestgröße. Der Aufrufer des RemoteViews-Adapters liegt außerhalb des Lesebereichs. Keine Bewertung der tatsächlichen Klickzustellung oder der Anbieteraktivierung unter API 30.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Name und Status bei schmaler Breite übereinander anordnen, Name bei Bedarf zweizeilig, gesamter Zeilenplatz mindestens 48 dp; eindeutiger zugänglicher Gerätename. Bestehende View-IDs, Auswahlabsicht, Resize-Grenzen, Provider-Schalter und Aktualisierung beibehalten.

#### R1-6-027 · Sprachpakete verdecken ein neu angefordertes Einstellungsziel

1. **ID:** R1-6-027
2. **Parameter:** P6.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/MainActivity.kt:61–65,94–100` (handleIntent) → `android/app/src/main/java/app/smartexplorer/android/ui/AppNav.kt:139–156` (tabFor) → `android/app/src/main/java/app/smartexplorer/android/ui/more/MoreScreen.kt:90–119,165–168` (settingsFocus) → `android/app/src/main/java/app/smartexplorer/android/ui/settings/SettingsScreen.kt:79–108,121–135,157–161` (languagesOpen).
5. **Realer Auslösepfad & Auswirkung:** „Mehr → Einstellungen → Darstellung → Sprachpakete“ geöffnet lassen. Wird derselben Activity nun ShowUpdate zugestellt, setzt MoreScreen das Ziel Updates und konsumiert die Anfrage. Der Bereich wechselt intern, aber languagesOpen bleibt true und rendert weiter Sprachpakete. Erst nach manuellem Zurück erreicht die Komposition den Ziel-Scroll und onFocusHandled. Gleiches gilt für ShowBackgroundSettings und ShowLauncherSettings.
6. **Prüfung auf bestehende Absicherung:** G/E. Der Pfad setzt Zustellung in der bestehenden Instanz voraus, nicht beim Kaltstart. Die drei Ziele sind keine Share-Bereiche; deren früherer Rücksprung hilft hier nicht. Der Back-Fehler 017 betrifft die Gegenrichtung. Die automatische Installation ist davon nicht nachweislich betroffen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bei explizitem neuem focus im selben Schritt das lokale Sprachdetail schließen und den Bereich setzen. Anfragezustand bis zum tatsächlich angezeigten Ziel halten, danach genau einmal quittieren. Keine Änderung an Intent-Schlüsseln, Updateprüfung, automatischem Ablauf oder Paketimport; laufenden Import unabhängig vom Sichtzustand weiterführen.

#### R1-6-028 · Fehlgeschlagene Bildschirm-Geräteliste sieht wie fehlende Fähigkeit aus

1. **ID:** R1-6-028
2. **Parameter:** P5.2, P6.2, P7.3
3. **Schweregrad:** K2 (Mittel)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareScreen.kt:88,130–137,160–164,277–301,341–345` (ShareScreen → ScreenLinks) → `android/app/src/main/java/app/smartexplorer/android/ui/share/SharePeers.kt:67,97–102,273,367` (find → screenEntries in DeviceRow/MemberRow).
5. **Realer Auslösepfad & Auswirkung:** Gerätebereich mit geladenem Share-Status öffnen, separater ScreenApi.devices-Abruf scheitert mit CoreException. Initial bleibt die Bildschirm-Geräteliste leer, find liefert null und das Menü enthält keine Bildschirmaktion. Nach vorherigem Erfolg bleiben veraltete Einträge ohne Kennzeichnung stehen. Die App erklärt den Abruffehler in diesem Bereich nicht.
6. **Prüfung auf bestehende Absicherung:** E/B. Der catch wartet kommentarlos auf eine Statusänderung. vm.loadError und vm.securityError betreffen getrennte Abrufe. Die absichtliche Unterdrückung von Steuerung bei control=off ist korrekt; ein Fehlabruf ist nicht dasselbe wie fehlendes Steuerrecht.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Eigenen Lade-/Fehlerzustand und Wiederholen für ScreenApi.devices ergänzen, alte Daten als veraltet kennzeichnen. Neue Statusantworten weiter übernehmen. Keine erfundene Fähigkeit bei fehlendem Treffer, keine Umgehung der vorhandenen Hostprüfung oder Änderung von Direkt- und Raumbeziehungen.

### K3 (Niedrig)

#### R1-6-029 · Einstiegstexte nennen einen unvollständigen Pfad und lassen SMB aus

1. **ID:** R1-6-029
2. **Parameter:** P7.3, P6.2
3. **Schweregrad:** K3 (Niedrig)
4. **Code-Beleg:** `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareDeviceCard.kt:77–82,140–146` (ThisDeviceCard) → `android/app/src/main/java/app/smartexplorer/android/ui/settings/SettingsNavigation.kt:22–26` → `android/app/src/main/java/app/smartexplorer/android/ui/share/ShareScreen.kt:208–213` (ShareServerSettings); `android/app/src/main/java/app/smartexplorer/android/ui/settings/SettingsScreen.kt:140–143` (LinkRow) → `android/app/src/main/java/app/smartexplorer/android/ui/connections/ConnectionDraft.kt:38–39,50–61,166–171` und `android/app/src/main/java/app/smartexplorer/android/ui/connections/ConnectionForm.kt:94–103`.
5. **Realer Auslösepfad & Auswirkung:** Ohne Server nennt die Karte „Einstellungen → Share-Server“, obwohl kein Bereich dieses Namens existiert. Die Serveroptionen stehen unter „Dieses Gerät“. Der Verbindungseinstieg listet SFTP, FTP, WebDAV und Google Drive, aber nicht SMB. „Direct-Code“ auf der Karte wechselt zu „Direkt-Code“ in `SharePeers.kt:205`.
6. **Prüfung auf bestehende Absicherung:** E. Dies sind Auffindbarkeitsfehler, keine fehlende Serverfunktion und kein fehlender SMB-Support. Der Parser und die Freigabe-/Domänenfelder sind vorhanden. Keine dokumentierte Vorgabe für wechselnde Schreibweisen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Pfad „Einstellungen → Dieses Gerät → Share-Server“, Linktext „SFTP, FTP/FTPS, SMB, WebDAV und Google Drive verwalten“ und einheitlich „Direkt-Code“ in deutschen Bedientexten. Keine Änderungen an technischen Schlüsseln, Protokollnamen, Eingabesyntax oder Routen.

## F · Lese- und Übergabeprotokoll

Gelesene lokale Quellen: die vier in A genannten Prüfdokumente, Arch und die Android-relevanten Board-Einträge aus C, `android/app/build.gradle.kts`, `A/MainActivity.kt`, `R/values/strings.xml`, `R/values/themes.xml`, `R/values-night/themes.xml`, `R/layout/devices_widget.xml`, `R/layout/devices_widget_row.xml`, `R/xml/devices_widget_info.xml`, `R/xml-v31/devices_widget_info.xml`. Zusätzlich 245 Kotlin-Dateien über statische Symbol- und Layoutinventur; die konkreten Quellpfade der Detailprüfung sind in B und E verankert. Verzeichnis relativ zu A, je Dateiname ist `.kt` anzufügen:

- `launcher/`: LauncherActivity, LauncherHome, LauncherState, LauncherSwitch, LauncherViewModel.
- `launcher/apps/`: AppCatalog, IconLoader, PrivateSpace, ProfileReceivers, Profiles.
- `launcher/badges/`: BadgeListenerService, Badges.
- `launcher/bridge/`: BridgeProtocol, DevicesJson, DevicesModel, StateTexts.
- `launcher/gestures/`: GestureAvailability, HomeGestures, SeGestures.
- `launcher/model/`: DropPlanner, FirstRun, GridGeometry, LayoutJson, LayoutModel, LayoutOps, LayoutRepository, LayoutStore.
- `launcher/pin/`: PinRequestActivity.
- `launcher/se/`: DeviceKey, OpenInFiles, SeActions, SeBridgeClient, SeCache, SeController, SeLayers, SeMenu, SeSearchSource, SeSeeder, SeTiles, SeViews.
- `launcher/search/`: LauncherSearch.
- `launcher/shortcuts/`: Shortcuts.
- `launcher/theme/`: LauncherTheme.
- `launcher/ui/`: AppDrawer, CellGrid, Dock, DragLayer, EditMode, FolderPopup, HomePager, HomeScreen, ItemMenu, PrivateSpaceSection, SearchField.
- `launcher/wallpaper/`: Wallpaper.
- `launcher/widgets/`: LauncherWidgetHost, WidgetFlow, WidgetPicker, WidgetPreview, WidgetResize, WidgetSizing, WidgetView.
- `ui/`: AppNav, AppRoot.
- `ui/analytics/`: AnalysisOverview, AnalysisParts, AnalysisScreen, AnalysisViewModel, AppDetailDialog, DuplicatesScreen, DuplicatesViewModel, ScanPages, SizeMeasure, Treemap, TreemapView.
- `ui/common/`: AccessBanner, ConfirmDialog, Feedback, Format, Icons, Snackbars.
- `ui/connections/`: ConnectionDraft, ConnectionForm, ConnectionsScreen, ConnectionsViewModel, GoogleDriveSection, LocalFilePickerDialog.
- `ui/files/`: BrowserTab, ContentResults, ContentSearchPage, ContentSearchReplace, ContentSearchReplaceHistory, ContentSearchReplaceUi, ContentSearchState, FileActions, FileDialogs, FileList, FileRow, FilesBars, FilesModels, FilesOverlays, FilesScreen, FilesSheets, FilesTopBar, FilesViewModel, FilterBar, FilterSheet, FilterState, FolderSearch, PlacesPanel, ScanWindow.
- `ui/login/`: LoginBitmapOwner, LoginBitmapRenderer, LoginBitmapSurface, LoginInput, LoginSession, LoginTargetDialog, LoginViewScreen.
- `ui/more/`: MoreParts, MoreScreen.
- `ui/onboarding/`: OnboardingScreen, StartupScreens.
- `ui/picker/`: LocationPickerDialog.
- `ui/screen/`: FamilyPicker, FamilyScreen, FamilySession, ScreenChainInfoText, ScreenChoiceNotices, ScreenCursorOverlay, ScreenDecoder, ScreenHostSection, ScreenHybridDecoder, ScreenIcons, ScreenInputMapper, ScreenPreviewTile, ScreenPullBuffers, ScreenResample, ScreenScaleWorker, ScreenScaling, ScreenSession, ScreenTarget, ScreenTexts, ScreenTilesScreen, ScreenTouch, ScreenViewBars, ScreenViewCodecMenu, ScreenViewDelivery, ScreenViewDisplayMenu, ScreenViewScreen, ScreenViewerCodecs, ScreenVisibility.
- `ui/settings/`: AboutScreen, BackgroundSettings, DocumentsProviderSection, ErrorLogScreen, HashCacheSettings, LanguagePacksScreen, LauncherSettings, SettingsForm, SettingsNavigation, SettingsScreen, ShareServerSettings, UpdateCard.
- `ui/share/`: AccessDialog, AppGrantDialog, AppsDialog, DeviceSettingsPage, ExecAuditDialog, ExecDialog, ExecHostSection, ExecProgramsDialog, FamilyTargetsDialog, RdpDialog, RightsDraftSaver, RightsEntryPoints, RightsModel, RightsSheet, RightsSheetHost, RouteDetails, ShareActionDialog, ShareConfirmationDialogs, ShareConnectDialog, ShareConnectionDialog, ShareDeviceCard, ShareDeviceSettingsDialogs, ShareDialogHost, ShareDialogs, ShareLists, SharePeers, SharePolicySections, ShareRightsDialogs, ShareScreen, ShareViewModel, TcpDialog.
- `ui/sync/`: BackgroundParts, BlockDialog, ConflictSession, ConflictVariantChoice, ConflictsScreen, JobCards, JobDraft, JobEditorScreen, MergeScreen, MirrorDialog, PartnerCards, PartnerEditor, ProjectsScreen, ProjectsViewModel, SyncFields, SyncLaunch, SyncLocations, SyncLogScreen, SyncScreen, SyncViewModel, VersionsScreen.
- `ui/theme/`: Theme.
- `ui/transfers/`: TransfersBar, TransfersSheet.
- `ui/trash/`: TrashScreen.
- `ui/vaults/`: SecureWindow, VaultCheckScreen, VaultCompareDetail, VaultCompareScreen, VaultCreateScreen, VaultMerge, VaultOpenPolicy, VaultSavedPassword, VaultSettingsScreen, VaultSyncSheet, VaultTexts, VaultUnlockSheet, VaultViewModel, VaultsScreen.
- `ui/viewer/`: ImagePage, MarkdownView, MediaGeometry, MediaLoader, MediaPlaybackState, MediaSet, MediaViewer, PlayerPage, TextLinesView, TextViewLogic, TextViewer, TextViewerState.

Einziges Schreibziel: `docs/plaene/2026-12-24-vollreview/befunde/R1-6-gui-design-android-astra.md`. Keine Änderungen an App, Ressourcen, Gradle oder Board. Offene Nachweise: unabhängige P8-Prüfung, tatsächliche Maße auf Geräten und in Fenstern, Zustellung vollständiger Statistikfelder sowie Aktualität der CLI-/MCP-Parität außerhalb dieses Prüfausschnitts. Keine neue Release- oder Freigabebedingung.
