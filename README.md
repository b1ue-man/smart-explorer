# Smart Explorer

Schneller nativer Datei-Explorer für Windows und Linux (Rust + egui). Filtert Dateien/Ordner
über die gesamte Ordnertiefe (Name/Regex/Glob, Größe, Datum via Kalender, Typ),
kopiert gefiltert mit Strukturerhalt (auch über die Windows-Zwischenablage in den
Explorer), Fuzzy-Ordnersuche mit Live-Index, Tabs + Split-Screen, Shell-Kontextmenü.
Breite Datei-/Detailspalten bleiben per horizontalem Scroll erreichbar, auch
wenn ein Detailbereich die verfügbare Tabellenbreite verkleinert.

**Oberfläche:** Pfad und Befehle liegen in einer kompakten Werkzeugleiste.
**Filter & Suche** klappt die Suchkriterien auf; **Ctrl+F** öffnet die Suche
und setzt den Fokus ins Suchfeld. Aktive Filter bleiben am eingeklappten
Bereich erkennbar. **Ansicht** enthält Split-Ansicht, Detailspalten und kompakte
Zeilen. Unter **Einstellungen → Darstellung** stehen **Hell**, **Dunkel** und
**Wie im System** zur Wahl. Die Oberfläche verwendet schlichte Desktop-Listen,
Menüs und Dialoge; Orte in der Seitenleiste sind direkt erreichbar.
Bei schmalen Fenstern enthält **»** die zusätzlichen Befehle und **Share-Server**.

**Rekursiv mit Filter (ab 0.5.159):** Läuft ein rekursiver Scan mit aktivem
Filter (Name, Typ, Größe, Datum, versteckt/System, problematische Namen), werden
nicht passende Einträge schon beim Scannen verworfen: Sie belegen weder Speicher
noch das Scan-Limit von einer Million Einträgen, nur Treffer und die Ordner, die
sie im Baum einordnen, bleiben erhalten. Ein Ordner, der selbst passt (z. B. ein
Ordner namens `nul`), erscheint auch ohne passende Dateien. Der Zähler zeigt dann
„Treffer · durchsucht“. Wird der Filter enger, filtert die Ansicht sofort; lässt
er mehr zu oder hatte der Scan das Limit erreicht, startet der Scan automatisch
neu. **F5** und der **Rekursiv**-Umschalter behalten den eingegebenen Namensfilter;
nur das Öffnen eines anderen Ordners löscht ihn.

**Suche und Baumansicht (ab 0.5.160):** Endungsfilter verstehen etwa
`blend; *.heic; tar.gz` unabhängig von Groß-/Kleinschreibung oder installierten
Dateitypen. Dabei erscheinen Ordner nur als Struktur für passende Dateien.
Auch mit ausgeblendeten Ordnerzeilen werden Unterordner durchsucht. Ungültige
Glob-/RegExp-Eingaben werden angezeigt. Erreichte Scan-Grenzen und Lesefehler
lassen bereits gefundene Ergebnisse sichtbar.

Die Pfeile vor rekursiven Ordnern sowie **Links/Rechts** klappen deren Inhalt
ein und aus. Auswahl, **Strg+A**, Umkehren und Kopieren beziehen sich weiterhin
auf die vollständige gefilterte Ergebnismenge; Rekursivmodus und Klappzustand
gehören zum jeweiligen Tab. **Strg+C** und **Kopieren nach** übernehmen in der
gefilterten rekursiven Ansicht nur passende ausgewählte Dateien samt Pfaden relativ zum
geöffneten Ordner. Ein ausgewählter Ordner umfasst dabei seine passenden
Nachkommen. Ohne Filter bleiben ganze Ordner einschließlich leerer Unterordner
kopierbar. Sehr lange relative Zwischenablagepfade werden vor dem Einfügen
als exakte temporäre Dateiauswahl vorbereitet. Ausschneiden und externe
Drag-and-drop-Ordner übertragen weiterhin ganze Ordner.

**Problematische Windows-Namen:** Dateien und Ordner, die der Explorer nicht
anfassen kann — reservierte Gerätenamen wie `NUL`, `CON`, `AUX`, `PRN`, `COM1`
oder `LPT1` (auch mit Endung wie `nul.txt`), Namen mit Punkt oder Leerzeichen am
Ende, unter Windows ungültige Zeichen — werden mit echten Metadaten gelistet und
in der Warnfarbe hervorgehoben. Der Filter **⚠ Nur problematische Namen** zeigt
ausschließlich solche Einträge, auch rekursiv über ganze Laufwerke. **Entf**
benennt sie zuerst in einen sicheren Nachbarnamen um (z. B. `_nul.txt`) und
verschiebt sie dann in den Papierkorb; **Shift+Entf** löscht sie direkt über
einen `\\?\`-Pfad, ebenso funktioniert **F2** zum Umbenennen. Neue Namen dieser
Art lehnt der Umbenennen-Dialog ab.

**Remote/Cloud (ab 0.4.x):** durchsucht **SFTP**, **FTP/FTPS**, **WebDAV**
(Nextcloud/ownCloud) und authentifizierte **Netzlaufwerke (UNC)** über eine
einheitliche `Backend`-Schnittstelle (**Verbindung** in der Werkzeugleiste); Zugangsdaten im
Windows Credential Manager. **Einseitige Spiegelung** ("⇅ Spiegeln nach…") sichert
den aktuellen Ordner in einen lokalen oder entfernten Zielordner. Spiegelung,
2-Wege-Sync und gespeicherte Setups verwenden dieselben Backends: lokal,
UNC/Netzlaufwerk, SFTP/SSH-Agent, FTP/FTPS, WebDAV, Google Drive und Direct-/Room-Share,
auch zwischen unterschiedlichen Remotes. Der Picker bietet dafür gespeicherte
Verbindungen, Share-Geräte und offene Ordner-Tabs an. Gleiche Ordnernamen auf
verschiedenen Geräten bleiben getrennt; Setups aus Tabs behalten ihre Remote-Adresse.
Bestehende Schreibrechte und schreibgeschützte Quellen gelten weiterhin.

**Syncs auf beiden Geräten:** Ein gespeichertes Setup mit einer Direct- oder
Raumfreigabe erscheint beim verbundenen Gerät unter „Von anderen Geräten
geführt“ und in `se sync partners`. Der eigene Ordner steht dort zuerst. Der
Ersteller koordiniert die Läufe; das Gegengerät meldet Änderungen vor Ort.
Bei identischen Ordnerpaaren auf verschiedenen Geräten kann nach dem Austausch
der Ortskennungen eines der Setups ruhen. Es wird nicht automatisch gelöscht.
[Bedienung, Projekt-Setups und Grenzen](docs/oberflaechen/sync-gegenstuecke.md).

**Versteckte Dateien auf SSH-Agent-Seiten:** Auf einer direkten SSH-Agent-Verbindung ohne
Hintergrunddienst gelten Namen mit führendem Punkt als versteckt, wie bei SFTP. Ein Sync-Setup
mit `include_hidden = false` lässt solche Dateien und Ordner auf der Agent-Seite aus; bisher
blieben sie dort erhalten. Seiten über den Hintergrunddienst tragen im Sync-Ordnerweg das
Versteckt-Merkmal des bedienten Backends (`list-meta-v1`); ein Setup mit `include_hidden = false`
lässt versteckte Einträge dort jetzt ebenfalls aus. Explorer-Listen über den Dienst zeigen das
Merkmal weiterhin nicht.

Verknüpfungen und Junctions **innerhalb** eines Sync-Ordners werden mit einem
sichtbaren Hinweis ausgelassen; die übrigen Dateien werden weiter synchronisiert.
Der entsprechende Pfad auf der Gegenseite und sein bisheriger Sync-Stand bleiben
erhalten. Ein normaler Ordner namens `node_modules` wird synchronisiert.
Windows-Cloud-Platzhalter gelten nicht allein wegen ihres Reparse-Attributs als
Verknüpfung; lesbare Daten-Reparse-Punkte werden regulär verarbeitet.

Das Remote-Rechtsklickmenü unterscheidet Zeile, Mehrfachauswahl und freien
Ordnerhintergrund. Es bietet je nach Ziel unter anderem Öffnen, Herunterladen,
Kopieren/Einfügen, Umbenennen, Löschen, Favoriten, Remote-Pfad kopieren,
Ordneranalyse, Aktualisieren sowie **Neu** mit Ordner und editierbaren
Dateitypen. Unter Windows kann **Öffnen mit…** auch für Remote-Dateien den
nativen App-Auswahldialog verwenden; Smart Explorer materialisiert dafür eine
überwachte lokale Kopie und lädt gespeicherte Änderungen über den bestehenden
Save-back-Pfad zurück.

**Bilder, Videos und Musik weiterschalten:** Öffnet Smart Explorer unter Windows
eine lokale Mediendatei, bekommt die Standard-App den Ordner mit – die
Microsoft-Fotos-App blättert dann mit ←/→ wie beim Öffnen aus dem Explorer
(aktuelle Fotos-App über `ms-photos:viewer`, ältere Fotos-Versionen und andere
Store-Apps über die Nachbardatei-Abfrage von Windows). Klassische Betrachter wie
IrfanView oder VLC lesen den Ordner selbst und starten unverändert. Unter Linux
übergibt Smart Explorer den echten Pfad; Loupe, Eye of GNOME und Gwenview
blättern damit durch den Ordner. Grenze: Remote-Dateien öffnen am Desktop als
einzelne Kopie, dort gibt es noch keine Nachbarn (TODO `MEDIANAV-REMOTE`).

**Google Drive (ab 0.5.16):** durchsuchen und **synchronisieren** über denselben
`Backend`-Mechanismus. Smart Explorer ist **kein Cloud-Dienst** — du hinterlegst
einmalig eine eigene **Google OAuth Client-ID** (Anleitung:
[`docs/CLOUD_SETUP.md`](docs/CLOUD_SETUP.md)); **Einstellungen → Verbindungen → Google Drive**.
Einseitige Drive-Mirror-Jobs nutzen nach dem ersten Vollabgleich einen lokalen
Sync-Index plus Google-Drive-Changes, damit normale Läufe nur geänderte Pfade
prüfen; unsichere Zustände fallen automatisch auf den bisherigen Vollabgleich
zurück. Ab 0.5.166 läuft auch der erste Abgleich deutlich schneller: Drive-Aufrufe
teilen gepoolte Verbindungen (kein TLS-Aufbau je Aufruf), der Pfad-Cache wird im
Hintergrund geschrieben, Sperren gelten nur je Ordner/Name, Spiegeln kopiert
parallel zum Scannen und Zwei-Wege-Sync liest beide Seiten gleichzeitig. Google
begrenzt neue Dateien dauerhaft auf etwa drei pro Sekunde je Konto; die
Übertragungsliste zeigt das als Hinweis. Drive erlaubt mehrere gleichnamige Einträge in einem Ordner: die
neueste Kopie behält ihren Namen, jede weitere erscheint als
`Name [drive-id abcd1234]` und bleibt so eindeutig öffnenbar, synchronisierbar
und umbenennbar, statt den ganzen Ordner mit „duplicate child name" zu
blockieren.

Drive-Titel mit Pfadzeichen werden als reversible Namen angezeigt: `I/O`
erscheint als `I%2FO`, ein wörtliches `I%2FO` als `I%252FO`.
Die Titel in Google Drive bleiben erhalten; Öffnen und Änderungen adressieren
die Datei-ID. Auch Punktnamen, Backslashes und für Windows reservierte Zeichen
werden abgebildet. Alte Pfad-Cacheeinträge werden neu aufgebaut; die neue
Namensdarstellung verwendet eine eigene Sync-State-Identität. Details und
Entwicklerquellen stehen in [Google Drive einrichten](docs/CLOUD_SETUP.md).

**Idle-Verbindungen (ab 0.5.131):** SFTP und der SSH-Agent halten ihre
authentifizierten Sitzungen aktiv; FTP/FTPS prueft unbenutzte Kontrollkanaele
mit `NOOP`; Share ueberwacht Signaling und Iroh/QUIC. WebDAV und Drive ersetzen
stale gepoolte HTTPS-Verbindungen vor sicheren Leseoperationen, waehrend
UNC/SMB-Leases bis zum letzten Benutzer erhalten bleiben. Verbindungsaufbau und
echte Inaktivitaet sind begrenzt, aber eine laufende Datenuebertragung wird
nicht wegen ihrer Gesamtdauer geschlossen. Fehlgeschlagene Schreib-, Loesch-
oder Umbenennungsoperationen werden dabei niemals blind wiederholt.

**Remote als echtes Windows-Laufwerk (optional):** Eine gespeicherte Verbindung,
Google Drive oder ein konkretes Share-Ziel kann mit einem Laufwerksbuchstaben in
Explorer und normalen Programmen erscheinen – in derselben Art, wie Cryptomator
einen Tresor als virtuelles Laufwerk bereitstellt. Das ist ein
**Dokany-Dateisystem, ausdrücklich kein CfAPI-Sync-Root und kein
Placeholder-Modell**. Smart Explorer bleibt der einzige Remote-Client: Das
Laufwerk benutzt das bereits gewählte `Backend` einschließlich seiner
Direkt-/Relay-/SSH-Verbindungswege und Fallbacks; Anmeldedaten und das eigentliche
Remote-Ziel bleiben im Daemon und werden nicht an den isolierten
Dateisystem-Host weitergereicht.

Enthält eine Gerätefreigabe Namen, die Windows als gleich behandelt (etwa
`Docs` und `docs`), zeigt das Laufwerk beide mit einem eindeutigen
`[se-…]`-Zusatz an. Dateiendungen bleiben erhalten. Diese Anzeigenamen gelten
nur im Laufwerk; die Remote-Dateien und gespeicherten Share-Pfade werden nicht
umbenannt. Zugriffe ohne den Zusatz bleiben bei einer Kollision gesperrt.

Eine laufende Einbindung besitzt deshalb erwartungsgemäß drei Prozesse: GUI,
den langlebigen Smart-Explorer-Daemon und genau einen isolierten Mount-Host.
Der Daemon besitzt das gemeinsame `Backend` und dessen aktive Sitzung; der
Mount-Host spricht ausschließlich über private lokale IPC mit ihm. Das
Schließen eines Remote-Tabs beendet die Laufwerksverbindung nicht und die
beiden Hintergrundprozesse sind keine separat neu verbundenen Remotes.

Voraussetzung unter Windows ist die offizielle
[Dokany-2.3.1.1000-Laufzeit](https://github.com/dokan-dev/dokany/releases/tag/v2.3.1.1000)
mit DLL-API **231** und Kernel-Treiberprotokoll **0x190** (dezimal **400**).
Der empfohlene Smart-Explorer-Installer enthält die exakt gepinnte offizielle
`Dokan_x64.msi` offline als standardmäßig ausgewählte optionale Komponente.
Fehlt sie, installiert se sie beim ersten Einbinden eines Laufwerks, des
Gerätebaums oder eines Tresor-Laufwerks selbst (dieselbe gepinnte MSI hinter der
Windows-UAC-Abfrage) und bindet danach ein; die GUI-Schaltfläche und
`se drive install-runtime` tun dasselbe auf Wunsch vorab.
Die Smart-Explorer-Basis bleibt eine per-user-Installation; nur der Windows
Installer (`msiexec`) fordert für den systemweiten Treiber UAC an. Die offizielle
signierte Runtime braucht weder Developer Mode noch `TESTSIGNING`. Als
historische Basis verwendete 0.5.150 ausschließlich
`%WINDIR%\System32\dokan2.dll`; der unten beschriebene Runtime-Pfad ergänzt eine
geprüfte private DLL, ohne die System32-DLL oder den Treiber zu verändern.
`DokanVersion()` muss die DLL-API 231 melden; `DokanDriverVersion()` fragt das
getrennte Kernel-Protokoll ab und muss 0x190/400 melden. Eine fehlende Runtime
beziehungsweise ein nicht verfügbarer Treiber kann automatisch installiert
werden. Eine bereits vorhandene, tatsächlich inkompatible gemeinsam genutzte
Runtime wird dagegen nicht automatisch ersetzt oder herabgestuft, sondern mit
dem konkret abweichenden Wert gemeldet. Stand der Primärquellenprüfung:
2026-07-22
([Dokany-Projekt](https://github.com/dokan-dev/dokany),
[API-Header mit `DOKAN_VERSION 231`](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.h),
[Treiber-Header mit `DOKAN_DRIVER_VERSION 0x0000190`](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/sys/public.h),
[`DokanVersion`/`DokanDriverVersion`-Implementierung](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/version.c)).

In der Seitenleiste öffnet **⋯ → Als Laufwerk einbinden…** neben einer
gespeicherten Verbindung, Google Drive oder einem Share-Gerät den Dialog
**Remote als Laufwerk**; das
Toolbar-Laufwerkssymbol öffnet den Manager zum Auswerfen oder erneuten
Verbinden. Der Terminal-Companion bietet dieselbe Steuerung:

```powershell
se drive runtime
se drive install-runtime
se drive mount @prod:/srv --letter M --metadata-depth 2
se drive mount @prod:/notizen --letter N --read-write
se drive mount sftp://host/srv --letter S --trust-remote-root
se drive list
se drive unmount M:
se drive retry <mount-id>
```

Beim offiziellen System-Runtime-Pfad bleibt Dokany-IPC-Batching wegen eines in
der offiziellen 2.3.1.1000-DLL nachgewiesenen Request-Verlusts deaktiviert;
normale parallele Verarbeitung bleibt aktiv. Ein DLL-/Treiberwechsel
ist für diese Korrektur nicht erforderlich. Nach dem
App-Update bestehende Laufwerke neu mounten. Der eigenständige, rein lesende
Windows-Check `native/verify-mount-windows.ps1` prüft echte Laufwerkszugriffe
mit Zeitlimit. Mit `&` in einer bereits geöffneten, nicht erhöhten PowerShell
aufrufen; Details und Grenzen stehen in [MOUNT_BATCHING.md](docs/MOUNT_BATCHING.md).

**Laufwerke unter Linux (ab 0.5.183):** `se drive mount` hängt auf Linux über FUSE ein.
Gespeicherte Verbindungen, Share-Geräte, Google Drive und entsperrte Tresore
(`vault://SITE`) erscheinen unter `~/SmartExplorer/<Name>`; `--mount-point PFAD` wählt
einen leeren Ordner. Unter Linux gibt es keinen Laufwerksbuchstaben: `--letter` ist dort
ein Fehler. Ohne `--read-write` ist das Laufwerk nur lesbar. Voraussetzung ist das
Paket `fuse3` (`fusermount3` mit setuid root). Fehlt es, installiert se es beim ersten
Einbinden selbst (apt-get, dnf, pacman oder zypper hinter der polkit-Abfrage, bei
fehlendem `/dev/fuse` auch das Kernelmodul) und bindet danach ein; `se drive install-runtime`
tut dasselbe vorab, `se drive runtime` prüft Bereitschaft und Kernel-Zeitlimit. Das Laufwerk hat kein `auto_unmount`: Ein Auswerfen im Dateimanager beendet
die Sitzung, `se drive unmount --force` löst auch ein belegtes Laufwerk, dessen offene
Dateien dann die Verbindung verlieren. Hängt eine Anfrage länger als das Kernel-Zeitlimit
`fs.fuse.default_request_timeout`, bricht der Kernel das Laufwerk ab; `se drive runtime`
nennt den Wert. Der Dateimanager bekommt einen Ort: ein GTK-Lesezeichen außerhalb von
Home, einen KDE-Ort in `user-places.xbel`. Mit `install-linux.sh --with-fuse` installiert das Skript `fuse3` (siehe
„Installieren“); ohne den Schalter installiert se das Paket beim ersten Einbinden.

**Verbundene Geräte als Ordner (ab 0.5.183):** `se drive devices on` zeigt jedes gekoppelte
Gerät als Ordner: Unter Windows liegt der Baum als Laufwerk „Smart Explorer Geräte“, unter
Linux als `~/SmartExplorer/Geräte`. Je Direktkontakt gibt es einen Ordner, Räume erscheinen
unter `Räume` mit ihren Geräten; im Geräteordner liegen je Freigabe ein Ordner und
`Verbindungen`. Diese Ebenen sind nur lesbar. Ein Gerät bleibt sichtbar, wenn es offline
ist; sein Inhalt meldet „Gerät nicht erreichbar“. Der Baum ist beim ersten Start eines nicht
eingeschränkten Dienstes eingeschaltet, sobald Laufwerke unterstützt werden, die Laufzeit
bereit ist und mindestens ein Gerät gekoppelt ist; `se drive devices off` schaltet ihn ab.
`se drive devices status` und `se drive devices watch` zeigen den Zustand.

**Android-Dokumentanbieter (ab 0.5.183):** Android hat keine Laufwerke. Die App stellt Ordner
über den Systemdienst „Dateien“ bereit. Unter Einstellungen → „Ordner für Apps bereitstellen“
gibt man den Hauptschalter frei, dann je Verbindung, Google Drive oder entsperrtem Tresor.
Ab Werk ist nichts freigegeben; andere Apps sehen nur, was die Person auswählt. Ein Tresor
erscheint nur, solange er in der App entsperrt ist. Apps, die nur Dateipfade kennen, sehen
den Anbieter nicht; Änderungen werden nach dem Schließen der Datei hochgeladen.

**Windows-Einhängeweg (ab 0.5.183): Dokany bleibt.** Für Windows bleibt Dokany 2.3.1.1000
der einzige Einhängeweg. WinFsp, Cloud Files API, ProjFS und ein WebDAV-Miniredirector
wurden geprüft und nicht übernommen. Die Gründe stammen aus der Recherche vom 2026-10-17
(`docs/refs/windows-dateisystem-frontends-2026-10-17.md`; am 2026-10-21 nicht erneut
geprüft): Es gibt keine Messung von WinFsp 2.x gegen Dokany 2.x; die einzige stabile
WinFsp-Version hat zwei offene Rechteausweitungs-Schwachstellen, deren Korrekturen nur in
Betas stehen; WinFsp ändert Fehlerklassen, zum Beispiel scheitert `GetFinalPathNameByHandleW`
ohne Administratorrechte; die offenen Probleme liegen in Engine und Backends. Die
Wiedervorlage ist `WINFSP-AB` in `docs/TODO.md`. Seit 0.5.183 bildet das Laufwerk Fehler
gezielter ab: Ein Fehler ohne eigene Zuordnung erscheint als „E/A-Gerätefehler“ statt als
„Zugriff verweigert“, ein nicht erreichbarer Netzort als „Netzwerkort nicht erreichbar“
(Windows-Fehler 1232).

**Bildschirmverbindung (ab 0.5.183):** Ein gekoppeltes Gerät sieht den Bildschirm eines anderen
nur, wenn der Nutzer am Gerät das Recht „Bildschirm ansehen“ erlaubt; „Bildschirm steuern“ ist
ein eigenes Recht (Abschnitt **Zugriffsrechte**). `se screen view GERÄT` öffnet den Betrachter
der Desktop-App, `se screen grid` die Gruppenansicht, `se screen snapshot` speichert ein
verlustfreies Standbild als PNG. Die übrigen Befehle sind `devices`, `probe`, `windows`,
`input`, `bench`, `codec`, `portal forget`, `sessions` und `stop`. Eingaben (`se screen input`)
gehen an den Windows-Host, unter X11, unter Wayland mit RemoteDesktop-Portal und an
Android-Hosts mit eingeschalteter Bedienungshilfe (sie läuft im eigenen Prozess `:access` und hält
den Rest der App im Hintergrund nicht wach). Ein Android-Host nimmt keine Tastenereignisse
an; die Systemtasten Zurück, Home, Übersicht, Benachrichtigungen, Schnelleinstellungen, Sperren
und Ausschaltmenü gehen. Ohne grafische Sitzung auf dem Gerät gibt es kein Bild
(`no_display`). Im Quellstand vom 2026-11-14 (noch nicht veröffentlicht) zeichnet der Betrachter den
Zeiger des Gastgebers selbst über das Bild, wenn der Gastgeber das kann (Linux unter X11, Linux unter Wayland, wenn das
Portal Zeiger-Metadaten anbietet, Windows mit Graphics Capture ab Windows 10 Version 2004 oder mit der
DXGI-Duplikation); beim Steuern liegt er an der eigenen Mausposition, sodass nur ein Zeiger zu sehen ist.
Bei einem Portal ohne Zeiger-Metadaten und bei jedem Gastgeber älterer Fassung steht der Zeiger
weiter im Bild (Einzelheiten: [`docs/oberflaechen/bildschirm.md`](docs/oberflaechen/bildschirm.md)).
`se screen bench` gibt in diesem Stand zusätzlich Stationszeiten (`stages_ms`) aus; `--source monitor:<id>` oder `window:<id>` misst mit der echten Aufnahme des Gastgebers statt des Testbildes, `--codec auto|h264|hevc|av1|tiles` wählt den Codec der Messung. Im Quellstand vom 2026-11-15 (umgesetzt, nicht übersetzt, nicht auf Hardware gelaufen, wartet auf Suite und Release) kennt die Bildschirmverbindung zusätzlich HEVC und AV1 sowie Hardware-Kodierer und -Dekodierer (NVENC und AMF unter Windows, NVENC und VA-API unter Linux, Media Foundation, MediaCodec); die Bildrate folgt der Bildwiederholrate des Betrachter-Monitors statt fest 60, und bei Verlust setzt der Gastgeber, wo Kodierer und Dekodierer es können, ohne Schlüsselbild fort. Die Einstellungen „Codec“ (Automatisch, H.264, HEVC, AV1, Verlustfrei; sie ersetzt den Schalter „Verlustfrei“), „Dekodierer“ (Automatisch, Hardware, Software), „Übertragung“ (Echtzeit (wie UDP), Zuverlässig (wie TCP)), „Datenrate“ (bis 2026-11-25 „Höchste Datenrate“; „Automatisch“ sendet mit der gemessenen Rate, „Neu messen“ misst die Leitung neu) und „Niedrigste Latenz“ stehen in der Betrachterleiste der Desktop-App; alle außer „Niedrigste Latenz“ stehen auch im Menü „⋮“ der Android-Ansicht. `se screen view GERÄT` nimmt dafür `--codec auto|h264|hevc|av1|lossless`, `--decoder auto|hardware|software`, `--transport realtime|reliable` und `--max-rate auto|<bit/s>[k|M|G]` und speichert sie vor dem Öffnen des Fensters (Bedienwege und Grenzen: [`docs/oberflaechen/bildschirm.md`](docs/oberflaechen/bildschirm.md), Abschnitt 5). Der Relay-Server verwirft Pakete, wenn die Warteschlange eines Ziels voll ist
(512 Pakete oder 1 MiB); Smart Explorer begrenzt Bildpakete über den Relay-Pfad auf 768 KiB
(Einzelheiten in [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md)).

**OpenH264 (ab 0.5.183):** H.264 über OpenH264 gehört nicht zum Programm. Im Quellstand vom 2026-11-15 braucht ein Linux-Gerät mit NVENC- oder VA-API-Kodierer (aus den Systembibliotheken zur Laufzeit geladen) die Zustimmung zu OpenH264 für H.264 nicht mehr; AV1 kodiert und dekodiert Linux ohne Hardware mit SVT-AV1 und dav1d, wenn SVT-AV1 ab 2.3.0 (`libSvtAv1Enc.so.2`, `.so.3` oder `.so.4`) und dav1d (`libdav1d.so.7`, unter Ubuntu 24.04 das Paket `libdav1d7`) installiert sind. Ältere SVT-AV1-Versionen (Ubuntu 24.04 liefert 1.7.0) gibt ein Bild erst mit dem nächsten heraus; das Programm nutzt sie nicht und kodiert dann H.264.
Seit dem Quellstand vom 2026-11-24 installiert se OpenH264 2.6.0 selbst: beim Start des Hintergrunddienstes und sofort, wenn eine Sitzung H.264 braucht und kein anderer H.264-Kodierer oder -Dekodierer da ist; geladen wird von `ciscobinary.openh264.org`, Größe und SHA-256 sind festgelegt. Der Hinweis „OpenH264 Video Codec provided by Cisco Systems, Inc.“ und die Cisco-Lizenz (Binary License v1.0) stehen in `se screen codec` und auf der Codec-Seite; `se screen codec openh264 disable` schaltet es ab, `enable` wieder an.
`disable` schaltet es aus, `remove` löscht die Bibliothek dieses Nutzers. Den vollständigen
Lizenztext zeigt `se screen codec licenses`; die Quelle ist `third-party/openh264/BINARY_LICENSE.txt`,
der Installer legt sie unter `licenses\OpenH264\` ab.

**FFmpeg im Windows-Betrachter (Quellstand 2026-11-17, nicht übersetzt, nicht auf Hardware gelaufen):** Der Windows-Bildschirmbetrachter dekodiert H.264, HEVC und AV1 mit FFmpeg (D3D11VA, sonst DXVA2, sonst Software) und zeigt D3D11VA-Bilder mit Direct3D 11 ohne CPU-Umweg; Media Foundation und die wgpu-Anzeige bleiben wählbar („Dekodierer-Bibliothek“, „Anzeige“). Der Installer legt die unveränderten LGPL-DLLs eines festgelegten FFmpeg-8.1-Builds (`avutil-60.dll`, `swresample-6.dll`, `avcodec-62.dll`, Größe und SHA-256 in `native/ffmpeg-runtime.nsh`) unter `ffmpeg\` und die Lizenztexte unter `licenses\FFmpeg\` ab; eine über den Auto-Updater aktualisierte oder portable Installation lädt dasselbe Archiv beim Start des Hintergrunddienstes oder des ersten Betrachters einmal im Hintergrund (80 MB, geprüft) nach, versucht es nach einem Fehler erneut (der Stand steht in `se screen codec`) und dekodiert bis dahin mit Media Foundation. Einzelheiten: [`docs/RELEASING.md`](docs/RELEASING.md), [`docs/oberflaechen/bildschirm.md`](docs/oberflaechen/bildschirm.md).

**Cryptomator-Tresore (ab 0.5.183):** Smart Explorer öffnet Cryptomator-Tresore im Format 8
und legt neue an. `se vault add` trägt einen vorhandenen Tresor ein, `se vault create` legt
einen an (Passwort mit mindestens 8 Zeichen), `se vault unlock` und `se vault lock` entsperren
und sperren; `lock --all` sperrt alle. Der Zugriff auf Dateien läuft über `vault://<SITE>/<pfad>`
in `ls`, `cat`, `cp`, `mv` und den übrigen Befehlen; in der Desktop-App öffnet sich eine Tresordatei
in ihrem Laufwerk; ist es nicht eingehängt, bindet die App es ein, wenn „Beim Öffnen einhängen“
an ist (Standard). Ein Tresor sperrt sich ausdrücklich, bei Leerlauf (einschaltbar; eingeschaltet
sind 30 Minuten Vorgabe), bei Ruhezustand und
Bildschirmsperre (Windows und Linux, unter Linux nur wenn die Desktopumgebung die Sperre meldet)
sowie auf dem Telefon bei ausgeschaltetem Bildschirm und nach einer einstellbaren Zeit im
Hintergrund; eine offene Datei hält die Hintergrundsperre auf. Wiederherstellungsschlüssel
zeigt und akzeptiert Smart Explorer nicht (die Wortliste ist nicht frei lizenziert); dafür
bleibt der Tresor mit Cryptomator Desktop vollständig kompatibel. Tresor-Sync richten
`se vault sync add` und `se vault sync run` ein; `se vault compare` und `se vault resolve` zeigen
und lösen Unterschiede, `se vault check` prüft die Struktur. Klartextnamen erscheinen nicht in
Fehlerprotokollen und Benachrichtigungen. Auf dem Telefon sind die Tresorbildschirme gegen
Bildschirmfotos geschützt, und ein gespeichertes Passwort gibt es nur mit Displaysperre. Die
Oberflächen und Belege stehen in [`docs/oberflaechen/tresore.md`](docs/oberflaechen/tresore.md).


**Verifikation des Quellstands (2026-09-08):** Der Kandidat
`0bfdc0665ba746493304030dc18e89bde11e36d6` (seit der Historienumschreibung vom 2026-11-01
`b0e82b474d8e5457700292478f96e9d1258af754`, `docs/plaene/2026-11-01-idealzustand/commit-map.txt`) wurde in der
[Remote-Task-Suite](https://github.com/b1ue-man/smart-explorer/actions/runs/34218461978)
erfolgreich geprüft: ungecachte große Node-Verzeichnisabfragen, Speichern/Replace,
Skriptzugriffe und Änderungsbeobachter auf einem echten Windows-Mount, private
Batch-Fortsetzung (`continuation > 0`), offizieller Fallback sowie Schutz
ungespeicherter Inhalte und Cache-Frische. Die exakt geprüfte private DLL und
ihr Quellarchiv sind übernommen; die System-DLL und der Treiber bleiben unverändert.
Das ist ein Verhaltensnachweis, kein Nachweis einer Release-Veröffentlichung.
Einzelheiten und Grenzen stehen in [MOUNT_BULK_ACCESS.md](docs/MOUNT_BULK_ACCESS.md).

Der Mount behält unbenutzte, saubere Dateiinhalte innerhalb derselben
Einbindung in einem separaten LRU-Cache: standardmäßig **500 MiB pro Laufwerk**,
einstellbar in GUI oder mit `--cache-mib <Wert>` (0 bis 65.536); `0` deaktiviert die
Aufbewahrung nach dem letzten aktiven Zugriff. Offene, ungespeicherte und für
Recovery benötigte Dateien zählen nicht zu diesem Aufbewahrungslimit und werden
dafür nicht verworfen. Wiederverwendung verlangt eine frische Remote-Stat-Abfrage
und passende Baseline/lokale Dateilänge; eine Inhaltsgeneration wird höchstens
fünf Minuten wiederverwendet. Metadatengleichheit ist kein kryptografischer
Inhaltsnachweis. Vor zusätzlichem Arbeitsbedarf und bei der Wartung wird nur
entbehrlicher sauberer Cache freigegeben, um **512 MiB freien Platz** zu erhalten;
fremde Programme können diese Momentaufnahme anschließend verändern.

Auf **rein lesenden Mounts** werden Dateien oberhalb dieses Cache-Budgets
(mindestens 1 MiB) bei unterstütztem Zugriff ab Dateiposition bedarfsgesteuert
gelesen. Ein kleiner Lesezugriff lädt dann keine vollständige Großdatei auf die
lokale Platte. Schreibbare Mounts behalten ihre vollständigen Arbeitskopien für
sicheres Speichern und Recovery; ihr Platzbedarf kann das Aufbewahrungslimit
weiterhin überschreiten. Eine gesperrte saubere Cache-Datei verhindert nicht die
Bereinigung anderer Dateien.

Die Metadaten-Tiefe bleibt 0 bis 4, standardmäßig 2; `0` schaltet nur das
proaktive Vorladen ab. Bei aktivem Vorladen wird zunächst nur das Root-Snapshot
geladen. Unabhängige Verzeichnisse folgen begrenzt parallel, Vorfahren vor
Nachfahren. Verzeichnisbeobachtungen gelten 20 Sekunden, positive Punktabfragen
fünf und exakte Nichtgefunden-Ergebnisse eine Sekunde. Abgelaufene Snapshots sind
nur Vergleichsdaten, keine gültigen Treffer. Die aktuelle Quellfassung begrenzt
die Verzeichnis-Snapshots nach Speicherverbrauch auf 128 MiB, den Punktcache auf
16 MiB; die bisherigen Mengenlimits für gültige Verzeichnislisten entfallen.
Gleichzeitige Abfragen teilen ihre Beobachtung auch ohne dauerhafte Aufnahme.
Erfolgreiche Auffrischungen liefern begrenzte, geordnete
Änderungen für Windows-Benachrichtigungen; der 20-Sekunden-Zyklus ist keine feste
Zustellfrist bei langsamen oder ausgefallenen Remotes. Mutierende Opens,
Konfliktprüfungen und Schreiboperationen behalten ihre Live-Prüfungen.

Automatisch wird eine eingebettete, vor dem Laden anhand ihrer exakten Bytes
geprüfte private Dokany-DLL gewählt; nur sie darf korrigiertes IPC-Batching
verwenden. Fehlende oder abgelehnte private Daten führen zum offiziellen
System32-Pfad ohne Batching. Ein nicht erfolgreich abgeschlossener privater
Mount-Versuch hinterlässt einen Marker pro Laufwerk und DLL-Payload; der nächste
`Retry` verwendet damit die System-Runtime. `--system-runtime` beziehungsweise
die GUI-Kompatibilitätsoption erzwingt diesen Pfad direkt. Es gibt weder einen
DLL-Wechsel in einer laufenden Einbindung noch eine Garantie automatischer
Erholung von einem Live-Hänger. Eine Zertifizierung der tatsächlichen
Obsidian-Anwendung oder sämtlicher Remote-Transporte sowie ein gemessener
Geschwindigkeitsgewinn werden damit nicht behauptet.

Seit [0.5.165](https://github.com/b1ue-man/smart-explorer/releases/tag/v0.5.165)
erhalten Share-Namen, die unter Windows kollidieren (etwa `Docs` und `docs`),
im eingebundenen Laufwerk einen eindeutigen, stabilen Zusatz. Beide Einträge
bleiben erreichbar; die Originalnamen auf der Gegenstelle ändern sich nicht.

Beim Beenden der privaten Runtime werden Benachrichtigungen vollständig in die
Aufräumgrenze einbezogen, bevor die DLL entladen wird. Bei der unveränderten
System-Runtime bleibt deren bereits geladener Code nach einer Einbindung bis
zum Ende des separaten Mount-Prozesses im Speicher; Laufwerk, Cache und
Dateisystem-Callbacks werden regulär beendet. Der Wiederholungsmarker wird erst
nach dem Abschluss der Runtime entfernt. Die Abnahme ist in der
[Windows-Regressionsdokumentation](docs/WINDOWS_REMOTE_REGRESSION.md) festgehalten.

Die Wurzelisolation ist unabhängig vom Schreibmodus standardmäßig strikt. Bei
einem SFTP-Ziel verlangt ein solcher Mount eine gespeicherte Verbindung mit
aktiviertem, erfolgreich gestartetem Linux-SSH-Agent; ein Agent-Fehler wird
angezeigt und darf für den Laufwerksstart nicht still zu plain SFTP werden.
Normales Browsing darf bei einem Agent-Deployment-Fehler weiterhin die bereits
aufgebaute plain-SFTP-Verbindung verwenden. Nach erfolgreichem Agent-Handshake
werden einzelne fehlgeschlagene Agent-Operationen dagegen nicht blind über
SFTP wiederholt.
Der Agent bindet die exakte Wurzel vor seinen
Worker-Threads mit Landlock ABI 3+; Google Drive bleibt durch seine
Parent-ID-Navigation in der ausgewählten Provider-Hierarchie. Plain SFTP,
Local/UNC, WebDAV und FTP können einen Pfad dagegen nicht atomar gegen einen
gleichzeitig ausgetauschten Symlink/Junction absichern. Sie benötigen deshalb
die ausdrücklich zu bestätigende GUI-Option **Remote-Wurzel ohne technische
Sandbox vertrauen** beziehungsweise `--trust-remote-root` – auch read-only.
Smart Explorer validiert und serialisiert Pfade dort weiterhin, vertraut aber
dem Server und anderen Schreibern während eines Zugriffs. Bei einem Share-/Peer-
Ziel wird nicht pauschal diese schwächere Einstufung angenommen: Smart Explorer
prüft den konkret exportierten Unterbaum daemonseitig. Ein Peer-Export eines
Agent-confined Backends kann so `Enforced` und – bei allen drei
Schreibgarantien – RW bleiben; ein exportiertes Local-/UNC-/plain-SFTP-Ziel
bleibt wegen seines Check-to-operation-TOCTOU `Unverified` und braucht die
explizite Vertrauensfreigabe.

Speichert eine Anwendung über das Laufwerk (zum Beispiel „Drucken als PDF“),
landet die Datei unter genau dem gewählten Namen. Smart Explorer lädt intern
zuerst in einen Zwischennamen `<name>.se-mount-<zufall>` hoch und benennt dann
um; ein Speichervorgang ohne Wirkung räumt diesen Zwischennamen wieder weg (die
Änderung bleibt im lokalen Spool und wird wiederholt). Bricht die Verbindung oder
das Programm mitten im Speichern ab, entfernt das nächste Speichern bzw. Einbinden
den liegengebliebenen Zwischennamen. Hat sich die Datei auf
der Gegenseite währenddessen geändert oder geht die Antwort auf das Umbenennen
verloren, wird nichts überschrieben: die eigene Fassung erscheint als
`Name (Konflikt JJJJMMTT-hhmmss).ext` mit erhaltener Endung.

Ohne `--read-write` ist das eingebundene Laufwerk absichtlich
schreibgeschützt. Zusätzlich zur Root-Zulassung wird der Schreibmodus schon
beim Einbinden abgelehnt, wenn das aktive Backend nicht alle drei Garantien
`create`, `replace` und `namespace_replace` meldet. Dabei bedeutet `create`
eine atomare exklusive Übernahme des zufälligen Staging-Namens, nicht einen
Stat-dann-Create-Test. Der SSH-Agent sowie Local/UNC besitzen diese
Schreibprimitive. Plain SFTP meldet sie bewusst nicht: Smart Explorer hält nur
ein SFTP-v3-Subsystem offen und nutzt dessen Standard-Rename ohne Replace; eine
zweite Extension-Verbindung oder ein Stat-dann-Rename-Rennen wird nicht als
atomare Garantie ausgegeben. Für Share-Geräte sind `/Label` und
`/Verbindungen/<Verbindung>` konkrete mountbare Wurzeln; das aggregierte `/` ist
synthetisch und bleibt read-only. Vor der Auswahl fragt die GUI über den Daemon
das echte entfernte Peer-Backend ab. Der gestartete Mount erhält anschließend
eine an den authentifizierten Geräte-Prinzipal, die exakte Wurzel sowie Export-
und Autorisierungs-Epoche gebundene Lease. Direkt-/Relay-Wechsel und ein
physischer QUIC-Reconnect sind nur Transportwechsel: Smart Explorer löst dafür
aktuelle Presence-Routen auf und verwendet dieselbe Lease weiter, solange
Identität, Wurzel und Policy unverändert sind. Eine andere Identität, Wurzel
oder Autorisierungs-Epoche scheitert dagegen geschlossen und verlangt `Retry`
beziehungsweise erneutes Einbinden. Ein Fallback wird vor dem Mount mit seinen
tatsächlichen Root- und Schreibgarantien zugelassen und schwächt RW nie still zu
unsicherem Schreiben. Für einen strikten SFTP-Mount ist Agent→SFTP ausdrücklich
kein zulässiger Fallback.

Auch das Stoppen einer Freigabe oder das Entziehen beziehungsweise Ändern ihrer
Autorisierung sperrt neue Operationen synchron und macht aktive Peer-Mount-
Leases ungültig. Nach einer erneuten Freigabe ist deshalb ebenfalls `Retry` oder
ein Remount nötig. Eine bereits zugelassene Einzeloperation darf noch
abschließen; mehrphasige Schreibvorgänge prüfen die Autorisierung vor Flush und
Promotion erneut.

Der SSH-Aufbau staffelt aufgelöste IPv6-/IPv4-Adressen abwechselnd mit 250 ms
Versatz, behält den ursprünglichen Hostnamen für Known-Hosts-Prüfung bei und
liefert typisierte Connect-/Handshake-/Exec-Zeitüberschreitungen. Diagnoseausgabe
von Remote-Kommandos ist begrenzt. Der Agent liegt unter einem Namen mit seinem
vollständigen SHA-256, wird vor jedem Start und nach einem Reconnect erneut über
SFTP gegen die eingebetteten Bytes geprüft und erst dann ausgeführt.

Schreibzugriffe landen zuerst in einem lokalen **Whole-file-Spool**. Dadurch
funktionieren auch wiederholte Editor-Zyklen wie bei Obsidian
`truncate → write → flush → close` sowie `Temp-Datei → atomarer Replace`:
Windows sieht nie eine halb hochgeladene Zieldatei. Vor dem Upload und nochmals
direkt vor der Promotion vergleicht Smart Explorer die beim Öffnen erfasste
Remote-Baseline (ID, Größe, Zeit und – sofern vorhanden – Inhalts-MD5). Nicht
aufgelöste Änderungen und mehrdeutige Commit-Antworten bleiben im dauerhaften
Recovery-Journal und werden als Konflikt angezeigt. Das ist kein serverseitiges
CAS: Zwischen letzter Prüfung und Commit bleibt ohne bedingte Backend-Operation
ein kleines TOCTOU-Fenster. Außerdem kostet jeder Flush einer geänderten Datei
einen vollständigen Upload; Metadaten wie ACLs, Alternate Data Streams,
benutzerdefinierte Zeiten/Attribute und Reparse Points werden nicht emuliert.

Der separate portable Doppelklick-Pfad legt seinen `open-temp`-Recovery-Marker
erst nach einem vollständig erfolgreichen Download atomar an. Eine echte
wiederherstellbare Sitzung erscheint beim Start als Hinweis statt als
App-Fehler. Leere alte Marker werden bereinigt, ungültige Marker bleiben
fail-closed erhalten. Ein kurzlebiger Electron-/Obsidian-Launcher gilt nicht als
Editor-Ende: die Temp-Datei und ihr Marker bleiben für spätere Save-back-Zyklen
erhalten, auch wenn die Datei während eines atomaren Editor-Saves vorübergehend
verschwindet.

Fehlschläge des Laufwerk-Hosts bleiben handlungsorientiert: Smart Explorer
nennt getrennt eine inkompatible DLL-API beziehungsweise ein inkompatibles
Treiberprotokoll, eine abgelehnte Root-/RW-Garantie, erforderliches Remount nach
einer geänderten Peer-Identität/Policy oder erhaltenes Recovery-Material. Zusätzlich
wird die begrenzte Ursache des Host-Prozesses angehängt, statt nur einen
generischen Exit-Code zu zeigen. Ein nachweislich sauberer Eintrag kann im
Laufwerksmanager entfernt werden; für erhaltenes Recovery-Material bleibt
`Retry` der Wiederaufnahmeweg.

Fehlt eine vom gültigen Journal referenzierte Cache-Datei, bleibt ihr Eintrag als
Konflikt mit dem konkreten lokalen Pfad erhalten. Andere Dateien können weiter
wiederhergestellt werden. Die fehlende Datei wird nicht durch Remote-Inhalt
ersetzt; nach Wiederherstellung aus einer Sicherung kann ein erneutes Verbinden
den ursprünglichen Eintrag wieder aufnehmen. Vorhandene Nutzdaten ohne lesbares
Journal werden nicht automatisch gelöscht. Bereits bestehende Fehler erscheinen
beim GUI-Start im Laufwerksmanager; neue Fehler und Retry-Ergebnisse bleiben
sichtbar. Umfang und Nachweis: [Mount-Recovery-Reparatur](docs/MOUNT_RECOVERY_CACHE_REPAIR.md).

**Teilen / P2P (ab 0.5.23):** Dateien an gekoppelte Geräte oder in **Räume**
senden. Der aktuelle Iroh/QUIC-Transport ist **Ende-zu-Ende-verschlüsselt** und
versucht zuerst einen direkten Gerätepfad. Falls der nicht erreichbar ist, kann
der mitgelieferte **`se-share-server`** (Linux + Windows, in
[`release-native/share-server/`](release-native/share-server)) verschlüsselte
Transportpakete weiterleiten; er erhält keine Relation-Secrets oder
Dateisystemdaten im Klartext. Er vermittelt Anwesenheit und Adressen (QUIC-Adressermittlung
auf UDP 7842, siehe [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md)). Der Server braucht in jeder
Firewall vor ihm, für IPv4 und IPv6, TCP 51820 (Signalisierung), TCP 51821 (Relay) und
UDP 7842 (Adressermittlung); die Befehle für iptables/ip6tables, nftables, ufw, firewalld und
Windows stehen in [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md), Abschnitt „Ports and
firewall“. Ohne UDP 7842 erfahren Geräte hinter NAT ihre öffentliche Adresse nicht und
verbinden sich über das Internet nur über das Relay; der Server prüft das selbst und
`se share status` zeigt es in der Zeile `server_qad` („Server: QAD von außen erreichbar“ oder
„… nicht erreichbar“). Eine gespeicherte unverschlüsselte Server-Adresse (`tcp://…`) stellt
die App selbst auf `wss://` desselben Servers um, sobald TLS mit gültigem Zertifikat dort
gelingt. Er verwaltet keine Zugänge
und führt keine Geräteliste. **Share-Server** in der Werkzeugleiste (bei schmalen Fenstern unter **»**) öffnet das Fenster **Geräte & Freigaben** (Seiten siehe „Share-Einstellungen auf jeder Oberfläche“); Server unter **Einstellungen → Verbindungen**. Der frühere Noise/TCP-Entwurf steht historisch in
[`docs/SHARE_PLAN.md`](docs/SHARE_PLAN.md).

In der Teilen-Ansicht lassen sich das eigene Direct-Gerät und vorhandene Räume
zeitlich begrenzt **suchbar machen**. Fünf Minuten sind voreingestellt, höchstens
30 Minuten sind möglich. Vorgeschlagen wird eine zufällige sechsstellige PIN.
Eigene PINs werden als exakte UTF-8-Bytefolge verwendet, nicht getrimmt und nicht
dauerhaft gespeichert. Kurze oder leicht zu erratende PINs benötigen eine
bewusste Zustimmung; im Terminal gilt das auch für eine leere PIN und exakt
`0`. Android verlangt eine nichtleere PIN. Ein Angebot endet nach der ersten
Kopplung oder nach fünf fehlgeschlagenen Versuchen. Die getrennten Listen für
auffindbare Direct-Geräte und Räume zeigen Anzeigenamen, Ablauf und
Kompatibilität. **Connect** plus PIN startet den authentifizierten,
verschlüsselten Schlüsselaustausch im Hintergrund. Die Freigabe der eigenen
Ordner an das andere Gerät ist eine gesonderte Entscheidung (**Share-back**).

Im Terminal geht dasselbe mit **`se share discoverable`**: `se share
discoverable --minutes 5` erzeugt und zeigt eine zufällige sechsstellige PIN;
`--room NAME` veröffentlicht stattdessen einen Raum, `--name` ändert den
angezeigten Namen. `--pin 481902` setzt eine eigene PIN, die dabei in der
Prozessliste sichtbar sein kann. `--pin-stdin` liest genau die erste Zeile der
Standardeingabe, `--pin-prompt` fragt im Terminal verdeckt danach. Nur der
abschließende Zeilenumbruch wird entfernt. Kurze oder leicht zu erratende PINs
benötigen `--allow-weak-pin`. Nur die erzeugte Zufalls-PIN wird ausgegeben;
eigene PINs werden nicht ausgegeben oder gespeichert. Die Ausgabe nennt
Angebots-ID, Ziel,
Namen, Endzeit, Restzeit und ob der Share-Server das Angebot schon bestätigt hat
(`published`) oder noch nicht (`prepared`). Scheitert das Veröffentlichen, beendet
`se` ein Angebot, das der Worker dabei trotzdem behalten hat, damit das Gerät
nicht später unbemerkt suchbar wird.
`se share discoverable list` zeigt die laufenden eigenen Angebote,
`se share discoverable stop [ID|Präfix] [--all]` beendet eines oder alle; alle
drei kennen `--json`, und `se share status` listet die Angebote ebenfalls. Der
Hintergrund-Worker führt die eigenen Angebote dauerhaft, deshalb sieht das
Terminal sie auch dann, wenn die Desktop-App gleichzeitig läuft; Terminal-Befehle
nehmen der App auch keine Ereignisse mehr weg (`se share status` zeigt die
jüngsten 20 als Kopie). Ein Ziel kann nur einmal gleichzeitig suchbar sein. Wird
der Share-Worker gestoppt, neu gestartet oder nach einem Update an eine neue
Version übergeben, enden seine Angebote, und App, Android und Terminal zeigen
sie nicht mehr an.

Eine erfolgreiche Direct-Kopplung installiert die Beziehung auf beiden
Geräten. Der Dateizugriff richtet sich nach den gewählten Freigaben und Rechten.
Bestehende einseitige Direct-Beziehungen werden bei kompatiblen aktuellen
Clients im Hintergrund nachgezogen, sobald beide Geräte online sind. Exakte
Identitäts- oder Relation-Konflikte sowie zuvor ignorierte, abgelehnte,
widerrufene oder gelöschte Beziehungen bleiben dabei fail-closed und werden
nicht automatisch überschrieben.

**Rechte beim Verbinden (Quellstand 2026-10-31, noch nicht veröffentlicht):**
Eine neue Verbindung – Annahme einer Anfrage, automatische Annahme, PIN-Kopplung
auf beiden Seiten, Rückfreigabe, erstellter oder beigetretener Raum – hat zuerst
**keine Rechte** (keine Ordner, kein Schreiben, keine Befehle, kein Terminal, kein
Bildschirm) und steht als „Rechte offen“ in `se share status` und `se share grants
pending`. `se share grants confirm GERÄT --preset NAME` setzt genau die gewählten
Rechte, `se share grants cancel GERÄT` behält die Verbindung ohne Rechte. Die
Voreinstellungen (`se share grants presets`) sind `none` (Keine Rechte),
`read-only` (Nur lesen), `read-write` (Dateien lesen und schreiben), `files-exec`
(Dateien und Codeausführung) und `all` (Alles, dazu Desktop sehen und steuern);
die Schalter `--folder`, `--all-folders`, `--no-folders`, `--with-connections`,
`--write`, `--read-only`, `--commands`, `--terminal`, `--screen-view`,
`--screen-control` (je `off|ask|allow`), `--for`, `--no-expiry` und `--as` ändern
einzelne Teile. Dieselben Optionen wählen die Rechte schon beim Freigeben: `se
share request accept --preset NAME`, `se share identity --preset NAME` (Geräte mit
dem eigenen Direkt-Code, auch bei `se share request policy auto-accept --preset
NAME`), `se share discoverable --preset NAME` (das Gerät, das sich mit dem Angebot
koppelt) und `se share room create --preset NAME`. Mit `--folder` sieht ein Gerät
nur diese Direkt-Ordner, auch in der Dateizugriffsprüfung. Bestehende Geräte und
Räume behalten ihre bisherigen Rechte; ein Gerät ohne Ordnerauswahl sieht weiter
alle Direkt-Ordner.

Neue **Direkt-Freigaben** (Ordner) sind lesbar **und beschreibbar**; ein Gerät
schreibt dort, sobald seine Rechte das Schreiben enthalten (vor dem 2026-10-31
bekamen neu angenommene Geräte das Schreibrecht sofort). Neue **Raum-Freigaben** sind zunächst nur lesbar,
und Raum-Mitglieder schreiben erst nach ausdrücklicher Erlaubnis. Schreibzugriff
braucht immer sowohl die Freigabe am Ordner als auch das Schreibrecht des Geräts
oder Raums. `se share exports set ORDNER --write` und `se share grants set GERÄT
--write` setzen diese Rechte getrennt; `--read-only` nimmt sie zurück, und ein
so gesetztes „Nur lesen“ bleibt erhalten. Gespeicherte
Verbindungen werden einzeln ausgewählt (`se share exports connections list` /
`set KONTO`) und nutzen dabei die auf dem Host gespeicherten Zugangsdaten.
Bisher ausdrücklich eingerichtete Rechte bleiben erhalten; eine frühere
automatische Home-Freigabe wird mit einem sichtbaren Migrationshinweis begrenzt.
Autostart-, Anmelde- und Schlüsseldateien bleiben auch in schreibbaren Freigaben
geschützt; `--allow-system-writes` ist ein gesondertes Opt-in am Ordner.

Neue Share-Server-Adressen verwenden TLS: `host[:port]` beziehungsweise
`wss://host[:port]/pfad`. Für ein selbst signiertes Zertifikat lässt sich
`#sha256=FINGERABDRUCK` anhängen. `tcp://` und `ws://` benötigen in
`se share configure` beziehungsweise `se share server set` ausdrücklich
`--allow-plaintext`; die Oberfläche zeigt die entsprechende Zustimmung.

**Quick Share (LAN + BLE, Desktop):** Dateien, Ordner, Text, `http(s)`-Links und
WLAN-Zugangsdaten lassen sich im lokalen Netzwerk direkt mit Android- und
Desktop-Quick-Share-Geräten austauschen (UKEY2 P-256 + `D2DConnectionContextV1`,
4-stellige Bestätigungs-PIN, Quarantäne-Speicherung ohne Überschreiben,
BLE Fast Initiation unter Windows/Linux). Steuerung über **Einstellungen →
Verbindungen → Netzwerk → Quick Share (LAN)**, das globale Einwilligungsbanner,
„Über Quick Share senden…“ im Explorer-Menü oder im Terminal mit
`se quickshare` (Alias `se qs`): `se quickshare status --json`,
`se quickshare visibility everyone|temporary|off`, `se quickshare devices`,
`se quickshare send <ZIEL> <PFAD…>|--text|--url`, `se quickshare offers`,
`se quickshare accept|reject <ID>`, `se quickshare transfers --all` und
`se quickshare config --port <PORT|auto>`. Einzelheiten und Grenzen (Android nutzt
das native Betriebssystem-Quick-Share): [`docs/QUICKSHARE.md`](docs/QUICKSHARE.md)
und [`docs/oberflaechen/quickshare.md`](docs/oberflaechen/quickshare.md).

**Übertragungen (ab 0.5.166):** Kopieren merkt sich nur die Auswahl; Einfügen,
Ablegen, „Kopieren/Herunterladen nach…“ und Downloads starten sofort – auch bei
großen Ordnern, weil Unterordner parallel zum Kopieren gesucht werden statt vorher
alles zu scannen. Das gilt für jede Kombination aus lokalen Ordnern, SFTP, FTP/FTPS,
WebDAV, SMB, Google Drive, ZIP, Direct-/Raum-Shares und dem SSH-Agent, auch
zwischen zwei verschiedenen Remotes (direkt gestreamt, innerhalb eines Servers
serverseitig kopiert, wo der Server das kann). Jede Verbindung regelt ihre
Parallelität selbst nach der gemessenen Nutzleistung; es gibt keine feste Grenze
gleichzeitiger Übertragungen, Übertragungen auf derselben Verbindung wechseln sich
ab. Viele kleine Dateien gehen über Shares und den SSH-Agent als Pakete. Belegte
Namen werden „Name (2)“, nichts wird ersetzt; ein Ordner lässt sich nicht in sich
selbst kopieren. **⇅ Übertragungen** in der Statuszeile zeigt jede Übertragung mit
Rate, Restzeit (sobald alles gefunden ist), laufenden Dateien, Hinweisen der
Verbindung und der vollständigen Fehlerliste zum Kopieren samt Protokolldatei;
nach Abbruch oder Fehlern überträgt **Fehlende übertragen** den Rest in dieselben
Zielordner. Unter Windows lassen sich Remote-Dateien im Explorer einfügen und in
den Explorer ziehen, ohne sie vorher herunterzuladen (virtuelle Dateien, die der
Explorer bei Bedarf holt); **Für andere Programme bereitstellen** im
Remote-Kontextmenü lädt eine Auswahl mit Fortschritt herunter und legt danach
normale Dateien auf die Zwischenablage. Unter Linux funktioniert Kopieren/Einfügen
innerhalb der App. Details, Grenzen je Protokoll und Nachweise:
[`docs/TRANSFER_ENGINE.md`](docs/TRANSFER_ENGINE.md). Räume prüft der eigenständige
automatische Test `native/test-share-room-e2e.sh` gegen einen lokalen Share-Server:
Raum erstellen, per Code beitreten, gegenseitige Mitgliedschaft, Raum-Exporte,
`ls`/`cat`/`stat`/`cp`/`cp -r`/`mkdir`/`mv`/`search`/`rm` über
`share://room/<raum>/<gerät>/…`, drei gleichzeitige Downloads in beide Richtungen
sowie der Verlust des Zugriffs nach `remove-room`. Sync-Jobs auf Raum-Ziele nutzen
denselben Backend-Pfad.

Die Speicheranalyse eines Direct- oder Raum-Ziels nutzt seit 0.5.165
für lokale und UNC-Freigaben denselben Analyse-Worker auf der Gegenstelle wie
beim eigenen Laufwerk. Auch der lokale GUI-/Daemon-Pfad leitet diese Operation
weiter. Fortschritt umfasst tatsächlich erfasste Dateien, Ordner und Bytes,
Arbeitsphase und Pfad; ausbleibende Änderungen und das Alter der letzten Meldung
bleiben sichtbar. Der fertige Baum wird anschließend in begrenzten Blöcken mit
Längen- und SHA-256-Prüfung übertragen. Teilresultate, Lesefehler, Abbruch und
zusammengefasste Verzeichnisse behalten den Status des lokalen Workers.
Die Belegungswerte eines eigenen Laufwerks werden nur bei einer lokalen
Scan-Quelle angezeigt; ein gleichlautender Remote-Pfad übernimmt diese Werte
nicht. Für den neuen Analysepfad müssen beide Geräte aktualisiert sein.
Bei älteren Gegenstellen bleibt der bisherige Analysepfad verfügbar; fehlende
Ordnerzähler werden als „nicht gemeldet“ ausgewiesen. Scan und Ergebnisübertragung
sind getrennte Phasen; eine gleiche Gesamtdauer über beliebige Netzverbindungen
wird nicht behauptet. Abnahme und Veröffentlichung dieses Reparaturstands:
[Windows-/Direct-Regressionsplan](docs/WINDOWS_REMOTE_REGRESSION.md).
Zwischen 0.5.170 und 0.5.177 scheiterten Speicheranalyse und Duplikatsuche auf
einer Share-Gegenstelle mit „Ungültige Analyse-Auftrags-ID“. Der Client sendete
die Auftrags-ID als Base64url, der Host nahm nur Kleinbuchstaben-Hex an. Seit
0.5.178 senden Clients Hex, und Hosts nehmen beide Formen an. Es genügt also,
eines der beiden Geräte zu aktualisieren.

Beim Öffnen einer Remote-Datei wird die lokale Editor-Kopie erst nach einem
vollständigen Download und einem geschriebenen Wiederherstellungsmanifest
übergeben. Laufende Downloads lösen keine Meldung über eine fehlende Editor-Kopie
aus; kurzzeitiges Ersetzen einer bereits geöffneten Datei beim Speichern behält
deren Wiederherstellungseintrag. Bei Direct-/Raum-Lesefehlern versucht der aktuelle
Quellstand den Download begrenzt erneut, über die bestehende authentifizierte
Wiederverbindung und mit einer frischen temporären Datei. Ein dauerhaft offline
oder von Android angehaltenes Gerät bleibt ein sichtbarer Fehler. Abnahme und
Veröffentlichungsstand: [Direct-Dateiöffnen](docs/DIRECT_REMOTE_OPEN_REPAIR.md).

Beim Sync behandelt der aktuelle Quellstand gleichnamige Drive-Dateien als
Varianten einer Datei. Gibt es genau einen gemeinsamen Inhalt auf beiden Seiten,
bleibt dieser jeweils einmal erhalten; zusätzliche Kopien werden nach Sicherung
in den Drive-Papierkorb verschoben. Andernfalls zeigt die Konfliktlösung die
Versionen zur Auswahl. „A verwenden“ übernimmt den gewählten Inhalt auf beide
Seiten und entfernt die übrigen Varianten nach Sicherung. Enthält A selbst
unterschiedliche Versionen, ist eine konkrete Auswahl nötig. „Nie löschen“
verhindert automatische Bereinigung; die Löschlimits gelten auch für Duplikate.
Drive-Paare benötigen dafür derzeit einen vollständigen Vergleich, was zusätzliche
Ordnerabfragen verursacht. Abnahme und Veröffentlichungsstand:
[Sync-Duplikate](docs/DRIVE_SYNC_DUPLICATES_REPAIR.md).

**Übertragungstempo (ab 0.5.183):** Die Übertragungs-Engine misst jede Verbindung und regelt
die Zahl gleichzeitiger Operationen selbst; eine Einstellung dafür gibt es nicht. Die Grenze wird
schrittweise erhöht, solange sie sich lohnt, und halbiert, sobald der Server oder die Leitung
Überlast meldet. Die Startgrenze ist die halbe zuletzt gelernte Grenze, mindestens 2; sie steht
in `transfer-hints.json` und enthält keine Namen. Dateien ab 16 MiB laufen in Teilen ab 8 MiB;
Share und SSH-Agent komprimieren Dateiinhalte mit LZ4, wenn die Leitung der Engpass ist. Lokale
Kopien unter Windows nutzen für große Dateien `NO_BUFFERING`, sobald die Datei mindestens ein
Viertel des verfügbaren Speichers groß ist. `se cp --stats` schreibt nach dem Lauf Rate und
Engpass auf die Fehlerausgabe; der Engpass heißt zum Beispiel „Begrenzt durch das Laufwerk
<Name>“, „Begrenzt durch Leitung oder Server <Name>“ oder „Begrenzt durch Smart Explorer
(Rechenzeit)“. Die Regeln und Zahlen stehen in [`docs/TRANSFER_ENGINE.md`](docs/TRANSFER_ENGINE.md).

**Lokale Windows-Speicheranalyse (ab 0.5.153):**
Geschützte Ordner werden bei vorhandenen Sicherungsleserechten über einen
begrenzten Windows-Backup-Lesezugriff ausgewertet — Administratorzugehörigkeit
allein aktiviert dieses Recht nicht. Fehlt es, bietet die Analyse eine
Windows-Rechteanfrage für denselben lokalen Pfad an. Seit 0.5.160
bleibt die Analyse nach Zustimmung im selben Fenster. Ein unsichtbarer,
auf diesen Pfad begrenzter Lesehelfer stellt ausschließlich Lesehandles bereit.
Die Dateiliste und Kopierquellen können diese Freigabe ebenfalls nutzen.
Bei Zugriffsfehlern bietet die Dateiliste **Leserechte anfordern …** an;
abgebrochene Anfragen lassen das bisherige Ergebnis bestehen.
Besitzrechte und ACLs werden nicht verändert. Teilergebnisse zeigen die
gespeicherten betroffenen Pfade mit kopierbarem Bericht und weisen zusätzliche,
nicht einzeln gespeicherte Fehler aus. Anbieter-/Dateisystemsperren können auch
mit Administratorrechten verbleiben; lokale UAC ersetzt keine Remote-Zugangsdaten.
Die Lesefreigabe verleiht keine Schreib- oder Löschrechte für geschützte Ziele;
solche Fehler werden weiterhin bei der betroffenen Datei gemeldet.
Technik und Veröffentlichungsnachweis stehen in
[docs/ANALYTICS_ACCESS.md](docs/ANALYTICS_ACCESS.md).

**Speicheranalyse bricht nicht mehr vorzeitig ab:** Ein Lesefehler, ein
verweigerter Ordner, ein Verzeichniseintrag mit nicht darstellbarem Namen
(NUL/Trennzeichen, reservierte Gerätenamen wie `nul`/`con`), ein Anbieter, der
mitten in der Auflistung aussteigt, ein interner Fehler in einem Ordner oder
das frühere feste Knoten-Limit beenden den Scan nicht mehr; sie werden als
Leseproblem gemeldet, und alles Lesbare wird weiter erfasst. Windows-Pfade
werden dafür intern in der `\\?\`-Form geöffnet (lange Pfade, reservierte
Namen), Einträge werden bei Bedarf über die normale Auflistung ohne Dopplung
nachgeholt, und die Scan-Threads laufen mit großem Stack. Größen und Zähler
bleiben immer vollständig: sehr große Ordner behalten ihre 4096 größten Dateien
einzeln und fassen den Rest in einem Eintrag `… N weitere Eintraege` zusammen;
oberhalb von 6 Mio. Knoten wird nur noch zusammengefasst, nie abgebrochen.

**Terminal (ab 0.5.118):** der mitinstallierte Companion **`se`** arbeitet auch
ohne GUI-Sitzung und nutzt dieselben gespeicherten Verbindungen, App-Daten,
Zugangsdaten, Share-Profile und den Daemon wie die GUI. Unter Windows liegen
Secrets im Credential Manager. Unter Linux und Android nutzt Smart Explorer bewusst
einen DBus-freien, benutzereigenen Dateispeicher
(`$XDG_DATA_HOME/smart_explorer/secrets-v1`, Verzeichnis `0700`, Dateien `0600`),
damit SSH, CI und Dienste funktionieren.
**Versiegelte Datensätze (ab 0.5.181):**
Jeder Datensatz ist mit ChaCha20-Poly1305 unter einem 32-Byte-Datenschlüssel
versiegelt (Format `SESEC02`). Den Schlüssel hält nicht der Speicher selbst,
sondern ein Schlüsselhüter, den der Speicher beim ersten Bedarf wählt und in
`secrets-v1/keyring-v2` vermerkt: der Android-Keystore (Android), sonst
`systemd-creds --with-key=host` im Systembereich für root bzw. im Benutzerbereich
ab systemd 256 (`systemd-creds-system`, `systemd-creds-user`), sonst die
Schlüsseldatei `secrets-v1.kek` neben dem Speicher (`app-key-file`).
Datensätze früherer Versionen (`SESEC01`: Klartext plus Prüfsumme) werden beim Start des
Hintergrunddienstes, beim Start der Android-App, durch `se doctor` und beim ersten
Geheimniszugriff eines Prozesses versiegelt; der Klartext wird erst überschrieben,
nachdem der versiegelte Datensatz zurückgelesen und geöffnet wurde (auf SSDs und
Copy-on-Write-Dateisystemen ist das Überschreiben nicht garantiert). Eine ältere
Version, die danach noch läuft, schreibt neue Datensätze wieder im Klartext; sie
werden beim nächsten Lesen oder Prozessstart versiegelt. `se doctor` zeigt
`protector=… plaintext_records=N stage_files=N unreadable_records=N`. Antwortet der
Hüter nicht, bleibt der Klartext unverändert, `se doctor` meldet den Speicher als
gesperrt (Fehler, Exit-Code 1), und es entsteht weder ein neuer Schlüssel noch eine
neue Geräteidentität. Der Speicher schützt durch Unix-Rechte vor anderen normalen
Benutzern und, solange der Hüter nicht zugänglich ist, vor einer Kopie des Ordners
`secrets-v1` allein; gegen `root` und denselben Benutzer schützt er nicht. Beim Hüter
`app-key-file` liegt der Schlüssel im selben Datenordner: Gegen Offline-Zugriff auf den
ganzen Datenordner (zum Beispiel eine Datensicherung davon) hilft dort nur
Plattenverschlüsselung. Beispiele: `se doctor --json`, `se connections list`,
`se ls @label:/pfad`, `se ls -R @label:/pfad --json` (ganzer Baum wie die rekursive Ansicht),
`se get @sftp:/bericht.pdf .`, `se put ./lokal.txt @webdav:/ziel/`,
`se cp @drive:/a.txt @share:/b.txt`, `se search @label:/ "*.rs"`,
`se share discoverable --minutes 5 --pin-stdin`, `se update --check`,
`se sync list`, `se sync compare NAME` (wie „Vergleichen“), `se background status`, `se connections edit LABEL --host NEU`.
**Dateiregel „Neuere ersetzen ältere“ (Quellstand 2026-10-31, noch nicht veröffentlicht):**
`se cp|get|put|mv ... --conflict update` (und im MCP `copy`/`move` mit `file_conflict: "update"`)
fügt fehlende Dateien ein, ersetzt ältere durch neuere nach der Änderungszeit, überspringt gleiche
(gleiche Größe, Zeit innerhalb der gröberen Zeitauflösung beider Seiten, unbekannt: 2 s), behält ein
neueres Ziel und behält bei gleicher Zeit und anderer Größe beide; kennt eine Seite die Zeit nicht,
gilt auch gleiche Größe als Konflikt (beide behalten). Wurde das Ziel zwischen Entscheidung und
Ersetzen neu gespeichert, wird es nicht ersetzt, sondern beides behalten. Ein vorhandener Zielordner wird
zusammengeführt; die Option schließt `--force`, `--resume-job` und eine andere `--folder-conflict`
als `merge` aus; `mv` arbeitet nur lokal. Die Zeile `se: update: …` auf stderr nennt die
Entscheidungen. In der App gilt dieselbe Regel für die Dateien eines Ordners, für den beim Einfügen
„Zusammenführen“ gewählt wird (Desktop und Android), und als Wahl im Kopierdialog und im
Android-Namenskonflikt (dort für jede Seitenkombination); die Vorschau „Zielordner entscheiden“
zählt neu, neuer, gleich, Ziel neuer und Konflikt, sobald der Auftrag die Regel anwendet, sonst neue und
gleichnamige Dateien. Beschreibung und Grenzen: `docs/TRANSFER_ENGINE.md`, Abschnitt „Dateiregel“.
**Speicheranalyse: „Größe“ und „Belegt“ (Quellstand 2026-11-18, noch nicht veröffentlicht):**
Jeder Eintrag der Speicheranalyse trägt zwei Werte: „Größe“ (Summe der Dateilängen) und „Belegt“
(Platz, den die Dateien auf dem Datenträger tatsächlich einnehmen). Sie weichen ab bei Platzhaltern
„nur online“, Kompression, Sparse-Dateien und Hardlinks (eine mehrfach verlinkte Datei belegt ihren
Platz einmal); was beim Löschen frei wird, ist der belegte Platz. Desktop und Android zeigen beide
Spalten, sortieren und bemessen die Kacheln nach der Wahl „Sortieren/Kacheln nach: Belegt | Größe“
(Standard „Belegt“, gespeichert) und bieten zusätzlich die Ansichten „Größte Dateien“ und „Nach
Dateityp“ des angezeigten Ordners mit Unterordnern. Meldet die Quelle keinen belegten Platz (ältere
Gegenstelle, Backend ohne den Wert), gilt „Größe“ und die Anzeige sagt „Belegt: unbekannt“. Im
Terminal: `se analyze ZIEL [--sort allocated|size] [--top N] [--depth N] [--files N] [--types]
[--json]` (JSON mit `size`, `allocated`, `allocated_known`, `entries`, `largest_files`, `types`,
`aggregated`); der MCP-Server erreicht es über sein Werkzeug `se`. Dateien, die die Analyse in
großen Ordnern zu einem Eintrag „… N weitere Eintraege“ zusammenfasst, zählen in keinen Dateityp und
keine Liste; die Ansicht nennt ihre Zahl. Beschreibung: `docs/ANALYTICS_ACCESS.md`, Abschnitt
„Größe und Belegt“.
**Suche in Dateien und Textansicht (ab 0.5.208):**
`se grep ZIEL MUSTER` sucht im Inhalt aller Textdateien unter einem Ordner wie „Suchen in
Dateien“ von Notepad++: Normal, `--extended` (`\n`, `\t`, `\xHH` …) oder `--regex`, `--case`,
`--word`, `--filter "*.cs *.html !*.min.js !\bin !+\obj"` (Notepad++-Filterfeld), zusätzlich
`--folders REGEX`/`--exclude-folders REGEX` auf den relativen Ordnerpfad, `--hidden`,
`--no-subfolders`, `-C N`, `--files-only`, `--count`, `--json`; Ausgabe `pfad:zeile:text`, Summe auf
stderr, Exit 0 mit Treffern, 1 ohne. Gesucht wird dort, wo die Dateien liegen: lokal parallel auf
allen Kernen, auf SSH-Servern im se-Agent, bei Share-Geräten (Direct und Räume) auf dem Gerät
innerhalb seiner Freigaben; FTP, WebDAV, SMB, Google Drive und ältere Gegenstellen werden über die
Verbindung gelesen. Binär- und Office-Dateien werden nicht durchsucht. Desktop und Android haben
denselben Dialog mit Ergebnisbereich und eine Textansicht mit Hervorhebung (Sprachpakete im
Sublime-Syntax-Format, `se languages list|add|remove|folder`) und Markdown-Darstellung. Agenten
setzen im MCP mit `root` einmal ein Arbeitsziel (lokal, gespeicherte Server, Share-Geräte, Räume,
Google Drive) und arbeiten danach mit relativen Pfaden direkt dort (`list`, `read` auch nach
Zeilen, `edit`, `write`, `grep` …), ohne `exec`. Beschreibung: `docs/oberflaechen/dateisuche.md`,
`docs/oberflaechen/textansicht.md`.
**Ersetzen in Dateien, Maskenlisten, Shell für Agenten (Quellstand 2026-11-28, noch nicht
veröffentlicht):** `se replace ZIEL MUSTER ERSATZ` ersetzt wie „Replace in Files“ von Notepad++
(dieselben Optionen wie `se grep`, Regex-Ersetzung mit `$1`, `${name}`, `\U…\E`, Bedingungen),
fragt vorher mit Zahl der Stellen und Dateien, schreibt jede Datei nur ganz und nur, wenn sie
seit dem Lesen unverändert ist, und behält das Original verschlüsselt für `--undo`; Desktop und App
ersetzen aus dem Dialog oder aus ausgewählten Treffern. `--gitignore` beachtet Ignorierdateien wie
ripgrep (auch `se search --gitignore`, `--sort mtime`, Pfad-Globs mit `**`). **Maskenlisten**
(`se masks`, Einstellungen → „Maskenlisten“) ersetzen Werte – wörtlich, per Regex oder unscharf mit
einstellbarer Toleranz für Tipp-, OCR- und Leerzeichenfehler – in jeder Ausgabe an KI-Agenten durch
Platzhalter `⟦Bezeichnung-N⟧` und führen Platzhalter in deren Eingaben zurück; die Werte sind für
Agenten nie lesbar. Schützt eine aktive Liste einen Ordner, sperren die Hooks des Plugins in Claude
Code und Codex die eigenen Datei- und Shell-Werkzeuge der Agenten; sie arbeiten dann nur über die
Smart-Explorer-Werkzeuge, darunter das neue MCP-Werkzeug `shell` (lokal oder im Arbeitsziel, auf
Wunsch erhöht über UAC bzw. polkit), `replace` und `apply_patch`. Beschreibung:
`docs/oberflaechen/masken.md`, `docs/AI_AGENT_PLUGIN.md`.
**Links (ab 0.5.177):** `se search` meldet Links (`l`) und FIFOs/Sockets/Geräte
(`s`) über ihren Namen und betritt Links nie; `--dirs` nimmt Ordner zusätzlich
auf. `se cp -r`/`se mv -r` überspringen Links und Sonderdateien innerhalb eines
Ordners, übertragen den Rest und listen jede Auslassung auf stderr; `se mv`
lässt sie samt ihren Ordnern in der Quelle. Ein ausdrücklich genannter Link als
Quelle oder Ziel wird verfolgt wie bei `cp` (Ordner-Links nur bei lokalen
Pfaden), `se mv` benennt einen Link selbst um. Innerhalb einer Verbindung
benennt `se mv` auch Ordner direkt um; FTP, Google Drive und ZIP ohne atomares
Umbenennen verschieben per Kopieren und Löschen. `se stat` zeigt `symlink`
bzw. `special`. Remote
Execution ist ab 0.5.134 als separate, standardmaessig deaktivierte
Geraeteberechtigung verfuegbar. `se share grants exec` zeigt die exakten
Identitaeten, `enable --yes` erlaubt einem Geraet die vollstaendige Shell-Autoritaet
des Smart-Explorer-Benutzers und `disable` entzieht sie wieder und beendet dessen
aktive Prozessbaeume. `se exec -- PROGRAM ARGS...` waehlt den einzigen bereiten
Peer automatisch; alternativ funktionieren sichtbarer Name/Endpunkt und
`--shell COMMAND`. stdin/stdout/stderr werden binaer gestreamt, Exitcodes bleiben
erhalten, `se share exec` zeigt aktive/letzte Jobs und kann sie abbrechen. Windows
kapselt jeden Job in einem Kill-on-close Job Object, Linux in einer transienten
systemd-cgroup; ohne diesen Plattformprovider startet kein Payload. Ohne weitere
Optionen gibt es bewusst keine Command-, Pfad- oder Shell-Filter: die Freigabe ist volle
Remote-Codeausfuehrung als der laufende Benutzer (der „Standardnutzer“, das Konto
des Smart-Explorer-Workers). Jede bisher erteilte Freigabe bleibt genau so bestehen,
mit unveränderter `enabled`-Angabe und unveränderter Revision. Seit 0.5.183 gilt der Absatz
**Zugriffsrechte (ab 0.5.183)**; die Aussage „volle Remote-Codeausfuehrung“ beschreibt nur den Stand bis 0.5.182.
**Konto und Programmliste (ab 0.5.181):**
`enable --run-as USER` führt die Befehle des Geräts auf einem Linux-Host, dessen
Worker als root läuft, als dieses lokale Konto aus (`--run-as standard` kehrt zum
Worker-Konto zurück; Android lehnt ein anderes Konto ab; Linux ohne root-Worker und Windows ohne Kontodienst
lehnen es mit Begründung ab). `enable --allow-program PATH` (wiederholbar) erlaubt dem Gerät
nur den Start genau dieser Programme im Argv-Modus, ohne Shell-Befehl und ohne
Terminal; ein Programm wird nur über seinen absoluten Pfad oder den festen
Systemsuchpfad des Hosts gefunden, nie über ein vom Gerät gesendetes `PATH`, und als
Umgebungsvariablen nimmt der Job vom Gerät nur `LANG`, `LC_*` und `TERM` an
(jede andere, etwa `PATH`, `LD_PRELOAD` oder `GIT_PAGER`, lehnt den Start ab);
`--full` entfernt die Liste wieder. Die Programmliste ist keine Sandbox: Die Argumente
bleiben frei, daher entsprechen Shells, `env`, Interpreter (`python`, `perl`, `node`) und
Programme, die Befehle ausführen (`find`, `git`, `ssh`, `xargs`, `awk`, `sudo`), einer
vollen Shell und gehören nicht in die Liste. Eine Änderung von Konto oder Liste beendet
die laufenden Befehle dieses Geräts. Versionen bis 0.5.180 lesen ein so eingeschränktes
Gerät als ausgeschaltet. `se share exec log [--lines N] [--json]` zeigt das dauerhafte
Protokoll des Hosts: Starts, Enden und abgelehnte Starts autorisierter Geräte stehen in
`exec-audit.log`, abgelehnte Anmeldungen und gesperrte Gegenstellen getrennt in
`exec-audit-rejected.log` (je Datei 4 MiB, dazu eine Vorgängerdatei), nie der Text eines
Shell-Befehls.
**Exec-Einstellungen in den Apps (ab 0.5.182):**
In der Desktop-App zeigt **Geräte & Freigaben → Befehle** je Gerät, ob es Befehle
starten darf, als welches Konto und mit welcher Programmliste; **Einstellungen**
öffnet die Karte des Geräts mit Aktivieren/Deaktivieren, Kontofeld (nur Linux mit
root-Worker), **Programmliste bearbeiten** (Programmname oder absoluter Pfad, „Volle
Shell (Liste leeren)“, dieselben Regeln und Warnungen wie `--allow-program`; jede
Änderung an einem erlaubten Gerät braucht eine Bestätigung und beendet dessen laufende
Befehle) und darunter die Jobs sowie **Exec-Protokoll dieses Hosts** (neueste 50, 200
oder 1000 Einträge, nach Gerät filterbar, jedes Feld gekürzt und von Steuerzeichen
bereinigt). Die Android-App zeigt unter **Teilen → Befehle auf diesem Telefon** je
Gerät „Ausführen als: App-Konto“ (Android kann kein anderes Konto; bis 0.5.182 hieß die Zeile „Standardnutzer“) und die
Programme, ⋮ **Programme…** bearbeitet die Liste, **Befehlsprotokoll anzeigen** zeigt
das Protokoll des Telefons.
**Share-Einstellungen auf jeder Oberfläche (ab 0.5.182):** Das Desktop-Fenster **Geräte & Freigaben** zeigt je Bereich eine knappe
Übersicht (**Geräte**, **Anfragen**, **Räume**, **Freigaben**, **Befehle**, **Dieses
Gerät**, **Netzwerk**, **Diagnose**, unter Windows **Papierkorb**); **Details** öffnet
die Seite eines Geräts (Verbindung mit automatisch verbinden/öffnen und Vertrauen
zurücksetzen, Rückfreigabe, Autorisierung, Schreibrecht, Befehle) oder eines Raums
(Name, Beitreten/Verlassen, Code, Freigaben, Rechte, Mitglieder zulassen/sperren). Die
Anfrageregel (immer fragen oder Anfragen mit dem eigenen Direkt-Code automatisch
annehmen) steht unter **Anfragen**. Dieselben Einstellungen erreicht das Terminal:
`se share device list|set|reset-trust` (`--auto-connect`, `--auto-open`,
`--share-back`), `se share room list|create|join|leave|rejoin|rename|code|remove` und
`se share room member RAUM GERÄT admit|block|allow|reset-trust`, `se share request
policy [ask|auto-accept]`, `se share identity --set-name NAME`, `--direct-online
true|false` und `--rotate-code`, `se share export move FREIGABE --up|--down` und
`se share trash list|restore` (Windows); `se share grants` und `se share status` nennen
zusätzlich `exec_run_as`/`exec_programs`. Die Android-App ergänzt im Gerätemenü
**Verbindung…**, im Raummenü **Umbenennen…** und **Wieder beitreten**, je Mitglied
**Vertrauen zurücksetzen**, je Freigabe **Nach oben/unten** und in der Gerätekarte die
LAN-Erkennung, die Erreichbarkeit des Direct-Codes und **Code erneuern…**. Welche
Einstellung wo erreichbar ist, führt `docs/oberflaechen/share-exec.md`.

**Zugriffsrechte (ab 0.5.183):** Ein Gerät bekommt je Befehlsart und Terminal eine
Entscheidung: **aus**, **mit Rückfrage** (jeder Start wartet auf eine Bestätigung am
Gerät) oder **erlaubt**. Dazu kommen das Konto, unter dem die Befehle laufen (`own`:
das eigene Konto; `remote`: das Konto `se-remote`; `account:NAME`: ein lokales Konto,
das dieser Host für Fernzugriff freigegeben hat), das Ende des Rechts (`--for 8h`,
`--until ZEIT`, `--no-expiry`) und die Programmliste. `se share grants access GERÄT
--yes` gibt dem Gerät Befehle und Terminal unter dem eigenen Konto, `--off` entzieht
sie. Eine Änderung, die ein Recht einschränkt, beendet die laufenden Befehle, die es
nicht mehr erlaubt. `se share grants access --room RAUM --all-members --ask --for 8h
--yes` schreibt das Recht jedem zugelassenen Mitglied eines Raums; später zugelassene
Mitglieder bekommen keines. Rückfragen entscheidet eine Person am Gerät: in der
Desktop-App im Tab **Befehle** unter „OFFENE RÜCKFRAGEN“ (Diesmal erlauben, Immer erlauben,
Ablehnen), auf Android als Dialog oder Benachrichtigung, im Terminal mit `se share exec
approvals`, `se share exec approve ID [--always]` und `se share exec deny ID`.
Konten richtet ein Administrator mit `se share exec accounts setup` ein; `allow`,
`disallow`, `update` und `remove` folgen. Unter Linux ist das der Kontodienst
`smart-explorer-exec` mit einem eigenen PAM-Dienst, unter Windows ein Dienst, der
Konten ohne Passwort anmeldet (Programmkopie unter `%ProgramFiles%\Smart Explorer\exec-accounts`).
Die Seite **Konten dieses Geräts** bietet die Schritte an (Kontodienst einrichten, aktualisieren oder entfernen; Konto freigeben oder entziehen). Grenzen: Auf Android
laufen Befehle nur unter dem App-Konto. Das Werkzeug `se` im MCP-Server lehnt
`share exec approve`, `share exec deny` und `share exec accounts setup|allow|disallow|update|remove`
ab, weil diese Entscheidungen eine Person am Gerät trifft. Der Windows-Kontodienst hat
keine Netzanmeldedaten: Netzlaufwerke und EFS-Dateien sind im Konto nicht verfügbar,
Befehle laufen in Sitzung 0 ohne Fenster. Der Linux-Worker als root lehnt abgelaufene
Konten und Konten mit erzwungenem Passwortwechsel ab. Befehle haben keine
Gleichzeitigkeitsgrenze mehr, weder je Gerät noch je Host. `se share exec log` nennt zu
jedem Eintrag die Art (Befehl oder Bildschirm), das Recht, das Konto, die Rückfrage und
das Ergebnis. Details und Belege: `docs/oberflaechen/share-exec.md`.

**SFTP-Hostschlüssel (ab 0.5.181):** Ein
unbekannter Hostschlüssel wird nie still gespeichert. Der Zugriff scheitert mit
Schlüsseltyp und SHA-256-Fingerabdruck; im Terminal fragt `se` wie `ssh`, sonst
bestätigt `se connections trust-host-key LABEL|HOST[:PORT] --fingerprint SHA256:…`
den nach Vergleich mit dem Server geprüften Fingerabdruck (`--replace` ersetzt einen
anderen gespeicherten Schlüssel, `se connections forget-host-key` entfernt den
Eintrag); die Desktop-App bietet in der Statusleiste „Hostschlüssel prüfen …“, die
Android-App einen Dialog. Die Hostschlüssel liegen in `known_hosts_sftp.txt`;
OpenSSH-Dateien (`~/.ssh/known_hosts`, `ssh_known_hosts`) werden mitgelesen und nie
geschrieben, und ein dortiger `@revoked`-Eintrag sperrt den Schlüssel auch dann, wenn
Smart Explorer ihn gespeichert hat. Bereits gespeicherte Einträge gelten unverändert.
Setup geht ebenfalls einseitig aus dem Terminal: `se connections add sftp --host
example.com --user alice --root /srv --label prod --password-stdin`,
`se connections add share --root \\server\share --label NAS --password-stdin`
speichert eine UNC-Verbindung, `se connections add-peer --code SE-D3-... --name
Laptop` speichert eine getrackte Freigabeanfrage mit stabiler Request-ID und
reiht sie ueber den Share-Worker ein; ein kompatibles Ziel entscheidet sie nach
der kryptografischen Prüfung automatisch gemäß seiner lokalen Policy. `se
connections add-room --code
SE-R3-... --name Team` tritt einem Raum bei. `queued` bedeutet dabei nur lokal
dauerhaft vorgemerkt; auch eine Relay-Meldung `forwarded` bestaetigt noch keinen
Peer-Empfang. Erst der signierte Request-Receipt des Zielgeraets meldet
`received`. Entscheidung (`pending`/`accepted`/`rejected`/`revoked`), aktive
Autorisierung und aktuelle Verbindung werden getrennt angezeigt.

**Alle übrigen Einstellungen auf jeder Oberfläche (ab 0.5.182):** Jede Einstellung der App ist in der GUI und im Terminal erreichbar; KI-Agenten
erreichen sie über das MCP-Werkzeug `se`. **Sync-Setups:** `se sync list|show|add|edit|remove|
enable|disable|log` mit einer Option je Feld des Desktop-Editors (Optionsnamen = Schlüssel von
`se sync show --json`, gleiche Prüfungen und Meldungen wie die GUI; `@label:/pfad` wird zum
gespeicherten Endpunkt). Der Desktop-Editor zeigt die Felder auf fünf Seiten (**Allgemein**,
**Zeitplan**, **Vergleich & Versionen**, **Filter**, **Übertragung & Befehle**) und hat jetzt auch
Höchstwartezeit, Abfrageintervall, Kontroll-Lauf, Vollprüfung des Ziels, Versionsort,
Mindestzahl des Löschschutzes, eingehängte Dateisysteme und „Befehl bei Abbruch“; die
Android-App hat Zeit-Toleranz, Größen- und Altersfilter, Bandbreite, parallele Übertragungen,
sichere Kopien, Überprüfen und Wiederholungen. **Hintergrund:** `se background status|enable|
disable|cadence|pause|resume|autopause|log` wie **Einstellungen → Integration → Hintergrund**;
das Prüfintervall ist auch auf Android einstellbar. **Verbindungen:** `se connections add smb`
(Startpfad `/<freigabe>/<ordner>`), `se connections edit` (Geheimnis wandert mit, ein Passwort
wird nie zur Schlüssel-Passphrase; Sync-Setups und Laufwerke auf der alten Adresse werden wie beim
Entfernen nur genannt, nicht geändert), `se connections remove` räumt wie die GUI Favoriten,
Ordnereinstellungen und Laufwerke mit auf; die Desktop-App bietet SMB auf Windows und Linux an
(UNC nur noch unter Windows), **Verbindung bearbeiten…** und **SSH-Hostschlüssel vergessen**.
**Google Drive:** `se connections gdrive status|configure|sign-in|sign-out`. **Integration:**
`se integration context-menu on|off` (Windows) und in der App **Einstellungen → Integration →
KI-Agenten** (Status, Installieren, Entfernen, Konfiguration für andere MCP-Clients, wie
`se plugin`). **Updates:** „Automatisch aktualisieren“ bzw. `se update --startup-check
true|false`; `se update --check` nennt eine Auto-Update-Pause nach einem Rollback. Übersicht mit
Belegen: [docs/oberflaechen/einstellungen.md](docs/oberflaechen/einstellungen.md).

`se share request` zeigt ohne weitere Argumente die offene Inbox samt
Request-ID, Geraet, Fingerprint, Empfangs-, Entscheidungs- und
Autorisierungsstatus. Eine kryptografisch gültige neue Direct-Anfrage wird vom
Ziel automatisch gemäß seiner dauerhaften lokalen Policy angenommen oder
abgelehnt; im normalen Kopplungsfluss ist daher keine zweite Bestätigung nötig.
Bleibt ein älterer oder importierter Zustand dennoch offen, akzeptiert oder
verwirft `se share request accept` beziehungsweise `reject` bei genau einem
Treffer ohne versteckte IDs oder erneute Fingerprint-Eingabe; bei mehreren
Anfragen nennt die Inbox direkt die gültigen Befehle. `list`, `show`, `retry`
und `delete` verwalten den
vollstaendigen Verlauf. `delete` entfernt auch eine offene eingehende oder
ausgehende Anfrage lokal, stoppt ihre Retries und behaelt einen kleinen
dauerhaften Replay-Tombstone; ein spaetes Accept einer geloeschten ausgehenden
Anfrage erzeugt dadurch keine Autoritaet. Das Loeschen abgeschlossener Historie
widerruft keinen unabhaengigen Grant. Eine angenommene eingehende Anfrage bleibt
solange sichtbar, wie sie den aktiven Grant oder dessen noch unbestaetigten
signierten Widerruf traegt; danach kann auch sie geloescht werden. `show`,
`retry` und `delete` waehlen wie die Entscheidungsbefehle den einzigen passenden
Eintrag automatisch. `se share grants` zeigt ohne Unterbefehl
aktive und inaktive Autorisierungen; `se share grants revoke` waehlt die einzige
aktive Freigabe automatisch. In der GUI trennt **Geräte & Freigaben → Anfragen** offene
Anfragen vom eingeklappten Verlauf. Offene Anfragen und sicher abgeschlossene Historie koennen
dort ebenfalls lokal geloescht werden; **Ablehnen** und **Widerrufen** bleiben
die expliziten signierten Peer-Entscheidungen.

**Entfernen** eines Direktgeraets loescht alles, was die Beziehung angelegt
hat: Kontakt, Relation-Secret, die Autorisierung des Geraets samt Exec-Freigabe,
alle seine Anfragen sowie ★-Favoriten, Ordner-Einstellungen, Laufwerks-Mounts
und offene Tabs auf diesem Ziel; Sync-Setups bleiben erhalten und werden als
„verwaist" markiert. Das Geraet landet unter **Entfernte Geraete** und kann sich
nicht mehr automatisch wieder eintragen (weder ueber die Hintergrund-Reparatur
noch ueber eine neue Anfrage mit dem bekannten Direkt-Code); eine bewusste neue
Kopplung per PIN, Direkt-Code oder Annehmen hebt die Sperre auf, ebenso
**Erneut zulassen** (Seite **Geräte → Entfernte Geräte**). Auf der Seite eines Geräts
loescht **Geraet entfernen** beziehungsweise **Eintrag loeschen** auch alte oder widerrufene Freigaben
vollstaendig (`se share grants delete`, `se share grants removed [--readmit]`).
Favoriten auf Remotes heissen `<Remote> › <Ordner>` und oeffnen Share-Ziele
direkt am gespeicherten Ordner.

Meldet sich dieselbe Geraete-ID mit einem anderen Schluessel, Node-ID oder
Fingerprint, bleibt die Anfrage sichtbar, wird aber als Identitaetskonflikt
automatisch fail-closed abgelehnt. Text- und JSON-Ausgabe nennen den
Konflikt sowie direkt nutzbare `revoke`-, `reject`- und `delete`-Befehle;
Ablehnen und lokales Loeschen bleiben auch im Konfliktfall moeglich.

`se connections` listet ohne Unterbefehl alle Ziele. Jede Share-Zeile nennt
explizit `selector=<id>`; `remove-peer` akzeptiert genau diese ID, den ebenfalls
ausgegebenen `share://direct/...`-Endpunkt, Name, Geraete-ID oder Fingerprint
und waehlt bei nur einem Peer auch ohne Argument eindeutig aus. Dynamische
Vervollstaendigung fuer Befehle und aktuelle Request-/Grant-/Peer-Selektoren
liefert `se completions bash|zsh|fish|elvish|powershell`, zum Beispiel
`source <(se completions bash)` oder in PowerShell
`se completions powershell | Out-String | Invoke-Expression`.

Andere Verbindungen und Raeume entfernt `se connections remove` beziehungsweise
`remove-room`; auch dabei werden Favoriten, Ordner-Einstellungen und Mounts
des Ziels mit entfernt.

**KI-Agenten (Claude Code, Codex, MCP):** `se plugin install` installiert Smart
Explorer als Plugin in Claude Code (lokaler Plugin-Marketplace mit Server und
Skill) und in Codex (verwalteter TOML-Eintrag mit Skill); `se plugin config generic`
gibt die Konfiguration für weitere MCP-Clients aus. Der Agent startet den
geprüften `se-mcp-launcher`, der die bestätigte Laufzeitgeneration auswählt,
und bekommt Tools für Dateien auf allen gespeicherten Remotes,
Share-Peers, Google Drive und lokalen Laufwerken (lesen, schreiben, bearbeiten,
kopieren, verschieben, löschen, suchen), Remote-Befehle auf gespeicherten
SSH-Remotes und freigegebenen Share-Peers sowie jeden weiteren `se`-Befehl.
Lange Vorgänge laufen als Jobs mit vollständiger Ausgabe; Passwörter gehen nie
über den Agenten. Ab 0.5.178 empfiehlt sich das Plugin dem Agenten selbst als
erste Wahl für Dateiaufgaben vor dessen eingebauten Datei-Werkzeugen und
Shell-Dateibefehlen. Claude Code lädt die Datei-Tools dafür vorab, ohne
Tool-Suche. `se exec @label[:/ordner] -- befehl` führt Befehle auch im
Terminal über die SSH-Anmeldung einer gespeicherten SFTP-Verbindung aus.
Seit 0.5.197 überdauert die Verbindung eines Agenten ein Update: Der vom Agenten
gestartete `se-mcp-launcher` hält die Verbindung, startet die aktualisierte
Laufzeit und meldet eine geänderte Werkzeugliste; ein Aufruf, der genau während
des Wechsels lief, endet mit einem Fehler und wird nicht wiederholt. Eine Sitzung
über einen Starter bis 0.5.196 endet beim nächsten Update noch einmal. Die
Server-Anweisungen bleiben bis zu einer neuen Sitzung die der ersten Laufzeit.
`se plugin status --json` zeigt Generation, Profilkonflikte und erforderliches
Neuverbinden. Details: [`docs/AI_AGENT_PLUGIN.md`](docs/AI_AGENT_PLUGIN.md).

Nach einem historischen reinen Terminalupdate ohne Installationsmanifest bleiben
Plugininstallation und Konfigurationsausgabe über den lokal geprüften `se`-Pfad
verfügbar; dafür ist kein zusätzlicher Download oder Schreibzugriff auf den
Installationsordner nötig. Unveränderte bisherige
Claude-/Codex-Einträge lassen sich auch vor einer Migration entfernen.
Die Windows-Deinstallation verlangt, dass die Prozesse dieser Installation
regulär geschlossen sind. Sie entfernt die nachgewiesen eigenen MCP-Programme
und erhält fremde Dateien im MCP-Verzeichnis. Bei belegter Nutzung, offener
Updatewiederherstellung oder einem Löschfehler bleiben Deinstallationseintrag
und Wiederholungsweg erhalten.

**Dauerhafte Shells, Terminalsitzungen und Anhängen (Befehlssitzungen ab 0.5.178):**
`se shell @label[:/ordner]` oder `se shell PEER` öffnet eine Shell auf einer
gespeicherten SSH-Verbindung oder einem Share-Peer mit Exec-Freigabe. Status der
Terminalsitzung (ab 0.5.180) und offene Punkte:
`docs/TODO.md`, Eintrag `ETERM`.

*Im Terminal* (Standardeingabe und Standardausgabe sind Terminals, kein `-T`) ist
`se shell` eine echte Terminalsitzung wie `ssh HOST`: Die Gegenstelle bekommt ein
Pseudo-Terminal (PTY) und führt darin ihre interaktive Login-Shell aus, das lokale
Terminal läuft im Rohmodus und reicht jede Taste und die Ausgabe unverändert durch.
Einzige Ausnahme: `se` entfernt die Anforderung des win32-input-mode (Parameter 9001
einer Folge `ESC[?…h` bzw. `ESC[?…l`), die das ConPTY eines Windows-Hosts beim Start
schreibt; eine Windows-Konsole meldete sonst jede Taste als Steuerfolge, und `~.` wirkte
nicht. Es funktionieren Formatierung (Farben, Cursorsteuerung), Vollbildprogramme wie
nvim, claude und codex, die Tab-Vervollständigung der Shell auf der Gegenstelle,
Passwortabfragen (zum Beispiel von `sudo`), Strg+C und Strg+D an das laufende Programm
der Gegenstelle sowie die Fenstergröße (eine Größenänderung des lokalen Fensters wird
an die Gegenstelle weitergegeben). Die Sitzung endet, wenn die Shell der Gegenstelle
endet; das lokale Terminal wird auf jedem Weg hinaus wiederhergestellt. Gegenstellen:
SSH-Server (pty-req und shell wie bei `ssh`) und Share-Peers mit Linux-, Android- oder
Windows-Host (Windows-Hosts über ConPTY ab Windows 10 1809 bzw. Server 2019; der
Android-Host ist nur übersetzt, nicht auf einem Gerät geprüft). Login-Shell: beim
SSH-Server die des Benutzers wie bei `ssh`; beim Linux-Host das `SHELL` der
Dienstumgebung (mit `--env` überschreibbar), sonst `/bin/sh`; beim Android-Host
`/system/bin/sh`; beim Windows-Host
Windows PowerShell (`powershell.exe -NoLogo`).
Exitcode: der Exitstatus der Shell der Gegenstelle (`exit N` ergibt N, Beendigung durch
das Signal n ergibt 128+n); 130 nach `~.` des Besitzers, 0 nach `~.` eines angehängten
Terminals; 125 bei einem Fehler der Sitzung oder der Verbindung, bei Verbindungsverlust,
bei Entzug der Exec-Freigabe und wenn ein Update diese Shell beendet; 128+n nach einem
lokalen SIGTERM, SIGHUP, SIGQUIT oder SIGINT (Windows: 130 nach Strg+Untbr, Schließen des
Fensters, Abmelden und Herunterfahren).
Escape-Folgen wie in `ssh(1)`, nur am Zeilenanfang: `~.` verlässt die Sitzung, `~~` sendet
ein `~`, `~?` listet die Folgen; ein `~` mit einem anderen Byte wird zusammen mit diesem
Byte gesendet. `--escape-char ZEICHEN` (`-e`) setzt ein anderes ASCII-Zeichen (nicht `.`,
`?`, Wagenrücklauf und Zeilenvorschub), `--escape-char none` schaltet die Folgen ab. Die
weiteren Folgen von `ssh(1)` (`~^Z`, `~#`, `~&`, `~B`, `~C`, `~R`, `~V`, `~v`, `~I`) gibt
es nicht.

*Zeilenmodus:* Mit `-T`/`--no-tty` (wie `ssh -T`), wenn Standardeingabe oder
Standardausgabe kein Terminal ist (Pipe, Skript) und wenn die Gegenstelle kein PTY
geben kann, läuft der Zeilenmodus. Jede Zeile ist ein Befehl; `cd`, `export`, Variablen
und Funktionen bleiben wie in einer SSH-Sitzung erhalten (Linux, Android und
SSH-Server über `bash -l` bzw. `sh -l`, Windows-Gegenstellen über Windows PowerShell).
Dieser Modus hat kein PTY: Vollbildprogramme und Passwortabfragen funktionieren dort
nicht, Strg+C beendet die Sitzung für alle, Strg+D schließt die eigene bzw. löst eine
angehängte; Exitcode ist der des letzten Befehls oder von `exit N`, 130 nach Strg+C,
125 bei einem Fehler der Sitzung. Lehnt ein SSH-Server das PTY ab (zum Beispiel mit
`PermitTTY no`) oder meldet ein Share-Peer die Fähigkeit `exec_terminal_v1` nicht (ältere
Version von Smart Explorer, Windows-Host vor Windows 10 1809), schreibt `se` den Grund in einer Zeile
auf die Standardfehlerausgabe und öffnet den Zeilenmodus. Dasselbe gilt für ein lokales
Terminal, das `se` nicht in den Rohmodus setzen kann, etwa mintty und Git Bash unter
Windows, wo die Standardeingabe eine Pipe ist; vorgesehen sind unter Windows Konsolen mit
VT-Unterstützung (Windows Terminal, Eingabeaufforderung ab Windows 10). KI-Agenten nutzen
dieselbe Befehlssitzung über `exec` mit `session`; sie hat ebenfalls kein PTY, und ein
Agent bekommt nie ein Terminal.

*Anhängen:* `se shell --list` zeigt die anhängbaren Sitzungen des eigenen Benutzers
(Name, ID, Dialekt oder `-`, Ziel, Besitzer, Art `terminal` oder `commands`). Eine mit
`se shell … --attachable` geöffnete Terminalsitzung tritt ein zweites Terminal mit
`se shell --attach NAME` bei: Beide sehen denselben Bildschirm und tippen in dieselbe
Shell der Gegenstelle, deren Fenstergröße die des zuletzt aktiven Terminals ist
(höchstens 8 angehängte Terminals); `~.` löst ein angehängtes Terminal, `~.` des
Besitzers beendet die Sitzung für alle. Eine Terminalsitzung lässt sich nur aus einem
Terminal und nicht mit `-T` anhängen. Eine Befehlssitzung (die eines KI-Agenten oder
eine mit `se shell ZIEL -T --attachable` geöffnete) hängt `--attach` im Zeilenmodus an;
die Befehle und Ausgaben des Agenten erscheinen mit `[se mcp (pid …)]`. KI-Agenten treten
nur Befehlssitzungen bei, über ihr Tool `sessions`, und tippen nie in eine
Terminalsitzung: Sie wird dort mit der Art `terminal` gelistet, ein Beitritt wird
abgelehnt. Soll ein Agent in der eigenen Shell arbeiten, öffne sie mit
`se shell ZIEL -T --attachable`. Ohne `--attachable` kann niemand einer `se shell`
beitreten; nur Prozesse desselben Betriebssystembenutzers sehen Sitzungen. In
Befehlssitzungen laufen die Befehle nacheinander im gemeinsamen Zustand.

**Lokales Netz ohne Server (Teilen → Netzwerk):** gekoppelte Geraete kuendigen ihre
Iroh-Adresse per mDNS (`_se-share._udp`) an und finden sich damit auch ohne
erreichbaren Share-Server — etwa ueber ein direktes Kabel oder ein isoliertes
LAN. Verbreitet wird eine rotierende Kennung, abgeleitet aus dem Direkt-Geheimnis; seit
2026-11-07 stehen die Adressen versiegelt in der Ankündigung, und nur Kontakte mit dem
Geheimnis können sie öffnen. Solange ein Kontakt die versiegelte Form noch nicht liest,
läuft zusätzlich die alte Klartext-Ankündigung (`docs/SHARE_SERVER.md`, Abschnitt
„Local-Network Presence and Uplink Sharing“). Fremde Geraete werden gezaehlt, aber nie verbunden, da
Node-Pin, Relation-Secret und Grant weiterhin gelten. Ist kein Share-Server konfiguriert, laeuft der Worker rein lokal. Der
Netzwerk-Tab zeigt jede Netzwerkverbindung als „ohne Router (direkt)",
„Internetzugang" oder „Netzwerk mit Router"; fehlt mDNS oder die
Schnittstellenabfrage, steht dort „nicht verfuegbar: <Grund>". Optional teilt
ein Geraet seinen **Internetzugang automatisch** mit gekoppelten Geraeten, die
ohne Router direkt angeschlossen sind und selbst keinen Internetzugang melden:
einmalige Freigabe (Windows-UAC fuer eine Aufgabenplanungs-Hilfe und den
ICS-Dienst, Linux polkit-Regel fuer NetworkManager), danach startet und beendet
sich die Freigabe von selbst (Start nach 5 s Stabilitaet, Ende 90 s nach dem
Verschwinden des Geraets oder beim Verlust des eigenen Uplinks). Haben beide
Seiten Internet, teilt niemand. Fehlt unter Linux dnsmasq, installiert die
einmalige Einrichtung es mit (Paket `dnsmasq-base` bzw. `dnsmasq`, eigene
polkit-Abfrage); nach einer Ablehnung zeigt die App den Grund und „Einrichtung
reparieren“ fragt erneut. Ohne ICS beziehungsweise NetworkManager meldet die App
„Internet-Teilen nicht verfuegbar: <Grund>", die LAN-Erkennung arbeitet trotzdem. CLI: `se share lan [status|presence on|off|
uplink enable|disable|stop|status]`.
Vor einer manuellen Deinstallation unter Linux im Benutzerkonto der Installation
`se share lan uplink disable` und anschließend `se --lan-uplink-cleanup` ausführen,
solange `se` noch vorhanden ist. Die Bereinigung beendet eine gespeicherte
Internetfreigabe und entfernt die von Smart Explorer installierte polkit-Regel;
eine nötige Freigabe fragt polkit selbst ab. Die Befehle ohne `sudo` ausführen,
damit die gespeicherte Sitzung des richtigen Benutzerkontos verwendet wird.
Headless Share laesst sich ueber `se share configure`, `identity`, `status`,
`request`, `grants`, `export`, `room`, `discoverable`, `lan` und `worker`
vollstaendig verwalten;
`status` unterscheidet dabei einen laufenden Worker von einer tatsaechlich
verbundenen Signaling-Sitzung. Das vollstaendige Protokoll und die
Statusbedeutungen stehen in [`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md).
Hat eine alte Linux-Version Identitätsmetadaten ohne dauerhaft gespeicherte
Secrets hinterlassen, nennt der CLI den gezielten Reparaturbefehl
`se share identity --repair`. Er läuft nur bei tatsächlich fehlendem
Secret-Material; eine ersetzte Identität macht alte Einladungen und
Vertrauensbindungen ungültig, sodass die Peers neu gekoppelt werden müssen.

---

## ⚠️ Lizenz & Hinweis

**Dieses Programm wurde vollständig mit [Claude](https://www.anthropic.com)
(einer KI von Anthropic) entwickelt.** Mit der Installation/Nutzung bestätigen
Sie, dass Ihnen dies bewusst ist.

Lizenz: **[MIT](LICENSE)** — frei nutzbar, und wie für freie Software üblich
**„WIE BESEHEN" ("AS IS"), ohne Gewährleistung; eine Haftung ist im gesetzlich
zulässigen Umfang ausgeschlossen.**

**Nutzung auf eigene Gefahr — erstellen Sie Sicherungskopien.** Kurzhinweis:
[`DISCLAIMER.txt`](DISCLAIMER.txt) (wird im Installer und beim ersten Start
angezeigt). Keine Rechtsberatung.

---

## ⬇️ Installieren

**Linux desktop (one line):**

```bash
curl -fsSL https://raw.githubusercontent.com/b1ue-man/smart-explorer/main/install-linux.sh | sh
```

Die Desktop-App ist für GNU/Linux mit glibc 2.17+ gebaut und nutzt die üblichen
X11-/Wayland-Clientbibliotheken der Desktop-Distribution. Der Release-Build
startet genau diese Payload vor der Veröffentlichung unter Xvfb.

**Optionen von `install-linux.sh` (ab 0.5.183):** `--with-fuse` installiert `fuse3` aus den
Paketquellen der Distribution (apt, dnf, pacman oder zypper; die Rechte holt das Skript mit
`sudo` oder `doas`). Ohne diesen Schalter installiert das Skript nichts und nennt nur den
Paketbefehl. Danach prüft es `fusermount3` (setuid root) und `/dev/fuse` (lesbar und
schreibbar) und meldet Abweichungen als Warnung. `--with-desktop` schaltet se Desktop ein
(`se desktop enable`). Jede Installation der Desktop-App startet se Desktop neu, außer mit
`--cli-only`; `--cli-only` und `--with-desktop` schließen sich aus.
`--no-gui-start` installiert das vollständige Bundle ohne GUI-Start und lässt
sich nicht mit `--with-desktop` kombinieren. Neben einer bereits vorhandenen
App akzeptiert `--cli-only` nur deren zur Feedversion passenden SHA-256; bei
abweichender Appversion ist eine vollständige Installation erforderlich. Läuft
das Skript als `root` mit nicht-weltdurchquerbarem `$HOME` (z. B. `0700 /root`)
und ohne gesetztes `SMART_EXPLORER_INSTALL_DIR`, installiert es statt unter
`/root` in ein root-eigenes `0755`-Systemverzeichnis (standardmäßig
`/usr/libexec/smart-explorer`, Links in `/usr/local/bin`), damit sowohl der
MCP-Starter als auch der `seat0`-Bildschirmhost nach dem Rechteabwurf auf das
angemeldete Desktop-Konto darauf zugreifen können. `--dry-run` zeigt die
Schritte, ohne sie auszuführen; `--help` zeigt die Optionen.

**Linux nur Terminal (ohne Desktop-/X11-Abhängigkeiten):**

```bash
curl -fsSL https://raw.githubusercontent.com/b1ue-man/smart-explorer/main/install-linux.sh | sh -s -- --cli-only
```

Danach aktualisiert sich `se` selbst mit `se update` (siehe
[Updates bekommen](#-updates-bekommen--das-hier-eintragen)). Die Installation
legt dafür `update_source.txt` neben `se` an, falls dort noch keine liegt; eine
vorhandene Update-Quelle einer Desktop-Installation bleibt unverändert.

**Zugriff auf den Anmeldebildschirm:** Wer für ein Gerät „Bildschirm steuern: Erlauben“ gibt, erhält den Zugriff auf den Anmeldebildschirm dieses Geräts ohne zusätzlichen Befehl. Der Hintergrunddienst richtet den Login-Dienst dafür selbst ein und aktualisiert ihn je Version (E21). Die Auslösung durch das Bildschirmrecht ist im Arbeitsbaum verdrahtet (E42; Suite und Release stehen aus, TODO SELF-SETUP). Das Ziel der Maschinenanmeldung kommt über die gekoppelte Verbindung (E43); eine Betriebssystem-Freigabe für RDP und Login fragt einmal (E44). Der Skriptweg bleibt als Alternative: Der Release enthält `install-login-service.ps1` (Windows) und `install-login-service.sh` (Linux). Wähle Skript, App-Payload und SHA-256 aus derselben Releaseversion. Installationsvertrag: [`docs/RELEASING.md`](docs/RELEASING.md#optional-login-services).

**Windows-Grundinstallation:** Die Smart-Explorer-Basis bleibt ohne Admin und
ohne Setup-Zwang nutzbar. Die optionale systemweite Dokany-Laufzeit für echte
Remote-Laufwerke kann eine Administratorbestätigung anfordern. Zwei Wege:

1. **Installer (empfohlen):** Die aktuelle
   **[`Smart Explorer Setup X.Y.Z.exe`](https://github.com/b1ue-man/smart-explorer/releases/latest)**
   unter **Releases** herunterladen und ausführen.
   Installiert nach `%LOCALAPPDATA%\Programs\Smart Explorer`, legt Startmenü-/
   Desktop-Verknüpfung an, registriert das Rechtsklick-Menü „In Smart Explorer
   öffnen", installiert `se.exe` fuer Terminal-Operationen und trägt dessen
   Ordner in den Benutzer-`PATH` ein (sichtbar in neu geöffneten Terminals) — **und stellt die
   Update-Prüfung auf den Git-Feed ein. Neue Versionen werden automatisch geprüft
   und sicher bereitgestellt; installiert werden sie erst nach deiner Bestätigung.**
   Die offline eingebettete Dokany-2.3.1.1000-Komponente ist im normalen Setup
   standardmäßig ausgewählt; nur dieser MSI-Schritt löst UAC aus. Ein stilles
   Setup installiert Dokany dagegen nur mit `/S /INSTALLDOKANY=1`. Smart Explorer
   entfernt eine installierte Dokany-Runtime beim Uninstall nicht. Die Komponente
   **se Desktop (optional)** ist standardmäßig nicht ausgewählt; ein stilles Setup wählt sie mit
   `/S /DESKTOP=1` aus. Ausgewählt führt der Installer `se desktop enable --json` aus; schlägt
   das fehl, bleibt die Installation bestehen und der Installer nennt `se desktop enable`.
   Nach dem Hauptprogramm startet der Installer se Desktop neu (`se desktop restart`).
   Die Komponente **Virtueller Bildschirm für Fernzugriff** (im normalen Setup ausgewählt, still
   nur mit `/S /INSTALLVDD=1`; Quellstand 2026-11-18, nicht übersetzt, nicht auf Hardware
   gelaufen) lädt den MIT-lizenzierten Treiber von VirtualDrivers (Release 25.7.23, Größe und
   SHA-256 in `native/vdd-driver.nsh`), signiert seinen Katalog mit einem auf dem Gerät erzeugten
   Zertifikat, dessen privater Schlüssel sofort gelöscht wird, und installiert ihn nach einer
   UAC-Bestätigung. Ein Update fragt nur, wenn sich der Treiber oder sein Gerät geändert hat; ein
   unveränderter Treiber wird nicht neu signiert. Beim Fernzugriff legt se damit ohne weitere
   Einrichtung einen eigenen Monitor in der Auflösung des Betrachters an (Menü „Monitor“ und
   „Auflösung“ im Betrachter) und gibt dem Desktop am Sitzungsende seine Anordnung zurück.
   Einzelheiten: [`docs/RELEASING.md`](docs/RELEASING.md).
2. **Portable:** [`Smart Explorer.exe`](release-native/Smart%20Explorer.exe)
   herunterladen und direkt starten (keine Installation). Für Auto-Update einmalig
   die Update-Quelle setzen (siehe unten). Das portable Terminal-Binary liegt als
   [`se.exe`](release-native/se.exe) daneben. Das Laufwerksfeature installiert
   Dokany beim ersten Einbinden selbst; vorab geht es über **Dokany installieren**
   in der GUI oder `se drive install-runtime`. Der Download ist auf die veröffentlichte
   URL, Dateigröße und SHA-256 festgelegt, wird per Authenticode geprüft und
   fordert erst für `msiexec` UAC an. Eine erkannte inkompatible gemeinsam
   genutzte Dokany-Version wird nicht automatisch ersetzt.

**Firewall (Quellstand 2026-11-25, nicht übersetzt, nicht auf Hardware gelaufen):** se
richtet die Firewall des Geräts selbst ein, damit Direktverbindungen (Share, Laufwerke,
Befehle, Bildschirm über UDP und TCP) ohne Relay ankommen; niemand trägt Regeln von Hand
ein. **Windows:** je eine eingehende Regel für TCP und für UDP, gebunden an `se.exe` und an
`Smart Explorer.exe` dieser Installation, in allen Netzprofilen (Domäne, Privat,
Öffentlich). Sie ersetzt die frühere Regel „Smart Explorer Share Peer Listener“ (nur UDP,
nur Privat und Domäne). Das interaktive Setup fragt dafür die UAC-Bestätigung an; ein
stilles Setup und ein Update fragen nicht selbst, sondern der nächste Start von se: Vor
Verbindungen prüft se die Regeln und richtet eine fehlende oder veraltete mit
UAC-Bestätigung ein (ein Update mit Administratorrechten repariert sie ohne Abfrage).
Eine abgelehnte Abfrage nennt die fehlenden Regeln und kommt beim nächsten Start wieder.
Blockiert ein Profil per Einstellung „Alle eingehenden Verbindungen blockieren“ oder per
Gruppenrichtlinie jede lokale Regel, nennt die Statuszeile das; diese Einstellung ändert se
nicht. Der Deinstaller entfernt die Regeln dieser Installation (UAC). **Linux:** Läuft ufw,
firewalld oder ein nftables- oder iptables-Dienst, gibt se dort seine festen Ports frei
(heute mDNS 5353/udp); `install-linux.sh` tut das mit `sudo`/`doas`/`su` im Terminal, sonst
fragt se beim Start über den Polkit-Dialog (`pkexec`). Die Direktwege auf Ports, die das
System wählt, lässt die Zustandsverfolgung der Firewall zu, weil beide Geräte zuerst senden.
Der Share-Server gibt seine Ports beim Start ebenfalls selbst frei
([`docs/SHARE_SERVER.md`](docs/SHARE_SERVER.md#ports-and-firewall)).

**Android (ab Android 11):** `smart-explorer-android.apk` aus den
[Releases](https://github.com/b1ue-man/smart-explorer/releases/latest) auf dem
Telefon installieren (Sideload). Details, Updates und Grenzen stehen unten unter
[Android: Installieren und Updates](#-android-installieren-und-updates).

## 🔄 Updates bekommen — *das hier eintragen*

Smart Explorer **aktualisiert sich selbst** (seit dem Plan 2026-12-03; abschaltbar unter
**Einstellungen → Updates → Automatisch aktualisieren** oder mit
`se update --startup-check false`). Jeder laufende se-Prozess (Hintergrunddienst, Desktop-Leiste,
`se mcp` eines KI-Agenten, Worker einer Terminal-Installation, Hauptfenster) fragt beim Start und
danach stündlich den Update-Feed ab; es reicht also, dass einer davon läuft, auch ohne geöffnetes
Fenster. Ein neueres Update wird geladen und wie bisher über Signatur und SHA-256 geprüft
(`se update --background`, Protokoll in `updater.log` im App-Datenordner) und dann **ohne Klick**
installiert, sobald kein Smart-Explorer-Fenster offen ist und nichts läuft: kein Sync-, Exec- oder
Übertragungsauftrag und keine Bildschirmsitzung beim Hintergrunddienst, kein MCP-Aufruf oder MCP-Job und keine offene `se shell`-Sitzung. Danach laufen
Hintergrunddienst und Desktop-Leiste in der neuen Version weiter, ein Fenster öffnet sich nicht;
KI-Agenten bleiben verbunden. Ist ein Fenster offen, zeigt es „Update bereit“: **Jetzt neu starten**
installiert sofort, sonst installiert sich das Update beim **Schließen des Fensters**. Ein
unsigniertes Update (eigener Feed ohne Manifest, alte Releases) installiert sich nie automatisch; es
braucht weiter die Bestätigung im Fenster. Dafür muss **eine Update-Quelle**
gesetzt sein. Der **Installer macht das schon** — bei der portablen EXE trägst
du sie einmal selbst ein:

> **App → linke Sidebar → Abschnitt `UPDATE` → in das Textfeld genau das eintragen:**
>
> ```
> https://github.com/b1ue-man/smart-explorer
> ```
>
> **→ „Speichern" klicken. Fertig.** Ab dann holt Smart Explorer die neueste Version
> aus den GitHub Releases geprüft und installiert sie wie oben beschrieben.

Technisch lädt die App `version.txt` des neuesten Releases über
`https://github.com/b1ue-man/smart-explorer/releases/latest/download/` und danach
die vier OS-passenden Programme App, Update-Helfer, `se` und `se-mcp-launcher`
samt SHA-256-Dateien aus genau diesem Release (`releases/download/v<Version>/`),
damit ein zwischendurch veröffentlichter Release keine Versionen mischt. Ein
eingetragener Repo-Link und die frühere Raw-Adresse
(`raw.githubusercontent.com/…/main/release-native/update-feed`, Installationen bis
0.5.190) bedeuten denselben Release-Feed. Statt des Repo-Links kannst du auch direkt einen
Ordner-Pfad/UNC oder eine `https://…`-URL eintragen. Die Quelle steht auch in
`%APPDATA%\smart_explorer\update_source.txt` bzw.
`$XDG_DATA_HOME/smart_explorer/update_source.txt`.
Die Android-App nutzt denselben Feed für ihre eigene APK (siehe unten).

**Im Terminal: `se update`.** `se update --check` zeigt installierte und
verfügbare Version (mit `--json` maschinenlesbar) und ändert nichts;
`se update` installiert eine neuere Version. Fehlt eine Update-Quelle, sagt `se`
das und nennt `se update --source <Feed-URL oder Ordner>` — das ist dieselbe
Einstellung wie das UPDATE-Feld der App; gespeichert wird sie nur, wenn der Feed
antwortet. Lief vor dem Update ein Hintergrund-Worker, startet `se update` einer Terminalinstallation danach einen Worker der neuen Version (Ausgabe `replaced`); lief keiner, startet keiner (`not_running`) (E24). Der Altpfad (`legacy_launcher`) verweigert unsignierte `http://`-Feeds mit `legacy_http_unsigned_refused`; signierte `http://`-Feeds und unsignierte `https://`-Feeds bleiben erlaubt (E25).

- **Nur-Terminal-Installation** (`--cli-only`): `se` lädt `se` und den
  MCP-Starter des Feeds, prüft ihre SHA-256 und bereitet eine unveränderliche
  Laufzeitgeneration vor. Der gemeinsame Updatebesitzer sperrt neue Aufträge
  und wartet auf bereits zugelassene Arbeit; nach bestätigtem CLI-Austausch
  wird die neue Generation aktiviert. Der Installer ersetzt die installierte CLI
  (`~/.local/opt/smart-explorer/se`; der Link `~/.local/bin/se` bleibt und zeigt
  weiter darauf). Die Kopie wird direkt vor dem atomaren Austausch und noch
  einmal direkt vor ihrem ersten Start geprüft, die Dateirechte bleiben. Bis
  dahin liegt eine per SHA-256 geprüfte Sicherung der alten Datei daneben.
  Startet das neue `se` nicht, meldet es eine andere Version als der Feed oder
  bricht Strg+C das Update ab, kommt die vorherige Datei zurück. Ein laufender
  Hintergrund-Worker einer anderen Version wird an die neue Version übergeben
  (nur wenn sie die versprochene Version ist); läuft keiner, startet auch keiner.
  Es läuft höchstens ein `se update` je installierter Datei; Reste eines
  abgebrochenen Updates räumt der nächste Lauf weg. `se update --reinstall`
  installiert die Feed-Version erneut, auch wenn sie nicht neuer ist (nie eine
  ältere).
- **Neben der Desktop-App** (Linux-Desktop-Installation, Windows): `se update`
  lädt und prüft App, Update-Helfer, `se` und MCP-Starter wie die Update-Prüfung der
  App und startet den hash-gebundenen Update-Helfer losgelöst vom Terminal (ohne
  dessen Ein- und Ausgabe). Er ersetzt alle drei nach dem Ende von `se update`,
  stoppt vorher den Hintergrund-Worker, wartet auf offene App-Fenster und startet
  danach Smart Explorer (wie **Jetzt neu starten**). Smart Explorer vorher
  schließen. Die automatische Variante (`se update --background`) startet danach nur
  Hintergrunddienst und Desktop-Leiste, kein Fenster, und braucht keine grafische Sitzung. Unter Linux ohne grafische Sitzung (`DISPLAY`/`WAYLAND_DISPLAY` leer)
  übergibt auch `se update` an diesen Hintergrundmodus (`--install-mode background`), ersetzt App,
  Updater, `se` und MCP-Starter vollständig und startet danach nur den Hintergrunddienst neu, ohne
  ein Fenster zu öffnen.

**Fehlgeschlagenes oder unterbrochenes Update (seit 2026-11-17).** Der Grund auf Deutsch und der
nächste automatische Schritt stehen beim Start der App, auf ihrer Update-Seite (bis zu einem
erfolgreichen Update oder **Hinweis ausblenden**) und in `se update` / `se update --check`
(`previous_update_reason`, `previous_update_next`, `pending_update`; JSON `update_failure`).
Ein unterbrochenes Update (Updater beendet vor Abschluss oder Rücknahme) setzt der nächste Update-Lauf
fort: Sind alle Programmdateien noch die vorherige Version, nimmt er es zurück und installiert neu;
sind alle schon die neue, schließt er es ab; ein gemischter Stand wird mit jeder Datei abgelehnt.
`se update` bricht mit Fehlercode ab, bevor es etwas lädt, wenn das unterbrochene Update keinen
automatischen Weg hat oder sein Updater noch läuft. Scheitert der Update-Helfer an diesem Schritt,
startet er die unveränderte App wieder, damit sie den Grund zeigt.

**Signierte Updates (seit 2026-11-07).** Jedes Release des GitHub-Feeds enthält `release-manifest`
(Version und SHA-256 sowie Größe jedes Programms) und `release-manifest.sig` (Ed25519-Signatur). Die
App und `se update` prüfen die Signatur gegen den im Programm eingebauten öffentlichen Schlüssel,
bevor sie etwas bereitstellen; danach prüfen sie Größe und SHA-256 jedes Programms gegen das Manifest.
Ohne gültige Signatur wird nichts installiert, auch nicht nach Bestätigung. Ältere Releases ohne
Manifest sowie `http://`-Feeds ohne Manifest installieren nur nach ausdrücklicher Bestätigung für genau
dieses Update (Dialog „Unsigniertes Update“ in der App, Schalter `--allow-unsigned` bei `se update`).
Eigene Ordner- oder `https://`-Feeds ohne Manifest bleiben nutzbar und zeigen „unsigniert“. Die
Android-App prüft ihr APK-Update über das Signaturzertifikat des Pakets und die `.sha256`-Datei, nicht
über das Manifest.

## 🤖 Android: Installieren und Updates

Die Android-App ist eine eigenständige Smart-Explorer-Installation für
Telefone und Tablets: derselbe Rust-Kern wie am Desktop, bedient über eine
eigene Touch-Oberfläche (Kotlin, Jetpack Compose, Material 3). Sie läuft ab
**Android 11** (API 30) auf `arm64-v8a`- und `x86_64`-Geräten und wird nur
per Sideload verteilt, nicht über Google Play. Die APK erscheint in den
GitHub-Releases ab v0.5.163.

1. `smart-explorer-android.apk` aus dem
   [neuesten Release](https://github.com/b1ue-man/smart-explorer/releases/latest)
   auf das Telefon laden und öffnen. Android fragt einmalig nach der Erlaubnis
   „Unbekannte Apps installieren“ für Browser bzw. Dateimanager.
2. Beim ersten Start fragt die Einrichtung nach **Zugriff auf alle Dateien**
   (interner Speicher, SD-Karte, USB) und nach **Benachrichtigungen**
   (Übertragungen, Hintergrund, Updates).
3. Optional prüfen: Die SHA-256 der APK steht in
   `smart-explorer-android.apk.sha256`; der Fingerabdruck des
   Signaturzertifikats steht in [`android/release-cert.sha256`](android/release-cert.sha256)
   (vergleichbar mit `apksigner verify --print-certs`).

**Updates:** Die App prüft im Hintergrund stündlich (WorkManager, bei Netz; abschaltbar unter
**Einstellungen → Updates → Automatisch aktualisieren**) und unter **Jetzt prüfen** denselben
Update-Feed wie der Desktop. Eine neue Version wird geladen, per SHA-256 geprüft und über eine
Installationssitzung des Systems installiert. Ab Android 12 geschieht das ohne Rückfrage, wenn
Smart Explorer die Erlaubnis „Unbekannte Apps installieren“ hat; ab Android 14 wartet Android damit,
bis die App gerade nicht benutzt wird. Unter Android 11 oder ohne die Erlaubnis führt eine
Benachrichtigung zur Bestätigung. Nach dem Austausch starten Hintergrunddienst und Update-Prüfung
wie nach einem Neustart des Geräts. Alle Versionen sind mit demselben Schlüssel
signiert, sonst lehnt Android das Update ab. Eine ältere Version lässt sich
nicht über eine neuere installieren (kein Rollback).

**Daten:** Die App ist ein eigenes Gerät mit eigenen Verbindungen, Sync-Jobs,
Favoriten und Share-Identität im App-Speicher, in denselben Formaten wie am
Desktop. Desktop-Profile werden nicht automatisch übernommen. Diese Daten sind
von Android-Sicherung und Geräteumzug ausgeschlossen, damit Zugangsdaten und
die private Share-Identität das Gerät nicht verlassen.

## 🤖 Android: Umfang und Grenzen

**Funktionen (F1–F23):**

- **Grundlage:** Einrichtung beim ersten Start, Hell/Dunkel/System,
  randlose Darstellung, Zurück-Geste (F1); Rust-Kern mit Android-Adaptern und
  JNI-Brücke, Absturzschutz inklusive (F2).
- **Dateien:** Orte (interner Speicher, SD-Karte/USB, Favoriten, Zuletzt,
  Verbindungen, Google Drive, Share-Geräte und -Räume, Papierkorb) mit
  Pfadleiste, Verlauf, Tabs und zwei Bereichen auf breiten Bildschirmen (F3);
  Dateiliste mit Bildvorschau, Sortierung und markierten problematischen Namen
  (F4); Filter und Suche wie am Desktop inklusive rekursivem Scan mit Grenze
  und Abbruch (F5); Fuzzy-Ordnersuche (F6); Mehrfachauswahl, Kopieren,
  Ausschneiden, Einfügen, Kopieren/Verschieben nach…, Umbenennen, Neu, Löschen,
  Eigenschaften, Favoriten (F7); parallele Übertragungen ohne feste Obergrenze
  (die Verbindungen regeln sich selbst), sofort startend ohne Vorab-Scan, mit
  Benachrichtigung, auch nach Verlassen der App (F8);
  Öffnen in passenden Apps, Teilen und Empfangen, auch für Remote-Orte, und
  „In Smart Explorer öffnen“ für Ordner, die eine andere App übergibt (F9);
  eigener Medienbetrachter: Bilder und Videos (bzw. Audiodateien) der Liste mit
  Wischen oder ←/→ weiterschalten, Bilder zoomen, Videos/Audio abspielen, auch
  remote (jede Seite wird beim Anzeigen geladen); „In App öffnen“/„Öffnen mit…“
  im Menü, abschaltbar unter Einstellungen → Dateiliste;
  ZIP lesen und entpacken (F10); Papierkorb je Speichervolume mit
  Wiederherstellen und Löschung nach 30 Tagen (F11).
- **Verbindungen:** SFTP, FTP/FTPS, WebDAV und SMB (SMB2/3, Freigabe als erste
  Stufe des Startordners) anlegen, testen, bearbeiten und löschen,
  Hostschlüssel erst nach Bestätigung des Fingerabdrucks im Dialog (F12); Google Drive mit eigener
  OAuth-Client-ID (F13).
- **Sync und Hintergrund:** Ordner einmalig spiegeln (F14); Sync-Jobs im
  Desktop-Format mit allen Richtungen, Regeln und Auslösern (F15); Konflikte
  prüfen, lösen und Textdateien zusammenführen (F16); Jobkarten zeigen letzten
  Versuch, letzten Erfolg, aktive Läufe und Sperren getrennt. **Prüfen** öffnet
  die passende einmalige Bestätigung; **Versionen** listet Sicherungen und
  bietet Wiederherstellung. Unterbrochene Zusammenführungen bleiben über
  **Wiederholen** fortsetzbar. Hintergrund-Worker mit
  den Modi Aus, Periodisch (WorkManager, mindestens alle 15 Minuten) und
  Dauerbetrieb (Vordergrunddienst), Pause und automatischer Pause bei
  Energiesparmodus oder getaktetem Netz (F17).
- **Share:** eigenes Gerät, Suchbar machen mit PIN, Direkt-Geräte und Räume,
  Anfragen, Freigaben, Dateien senden und Befehle auf freigegebenen Geräten
  ausführen, LAN-Präsenz im WLAN (F18); anderen Geräten erlauben, Befehle auf
  dem Telefon auszuführen (je Gerät scharfschalten und bestätigen, laufende
  Befehle sehen und abbrechen).
- **Analyse und mehr:** Speicheranalyse mit Treemap (F19), Duplikate (F20),
  Einstellungen (F21), Updates über den Feed (F22), Fehlerprotokoll mit
  Absturzprotokoll des Kerns (F23).

**Nicht-Ziele:** Remote- oder Share-Orte als Laufwerk einbinden (Android kennt
ohne Root keine Drittanbieter-Dateisysteme); Windows-Zwischenablage mit
virtuellen Dateien und Drag-and-drop nach außen (ersetzt durch Öffnen, Teilen
und Empfangen); Internet-Teilen per LAN-Uplink (Android bietet den
System-Hotspot); Quick-Share-Interop; Share-Anfragen im Altformat;
Versions-Rollback; Google-Play-Veröffentlichung; Storage-Access-Framework-Bäume
(`content://`) als Browse-Ort.

**Grenzen:**

- Der Medienbetrachter zeigt die Bildformate, die Android selbst dekodiert
  (z. B. JPEG, PNG, WebP, GIF als Standbild, HEIF); SVG und TIFF öffnen über
  „Mit App öffnen“. Bilder werden in Bildschirmgröße dekodiert, starkes
  Hineinzoomen wird dadurch unscharf.
- Echtzeit-Jobs laufen nur im Dauerbetrieb oder bei geöffneter App; im Modus
  „Periodisch“ holt der Worker sie einmal je Lauf nach, dazu nach einer
  Medienänderung unter der lokalen Wurzel eines Echtzeit-Jobs (Medienänderungen
  anderer Ordner lösen nichts aus).
- Ein überfälliger Job, der gerade nicht laufen darf (zum Beispiel „Nur WLAN“
  im Mobilnetz, schwacher Akku, außerhalb des Aktivzeitfensters), weckt das
  Telefon nicht wiederholt: er läuft, sobald die Bedingungen des Workers erfüllt
  sind; künftige Fälligkeiten bekommen genau einen Weckalarm.
- Kalender-Jobs sind nur im Dauerbetrieb minutengenau; „Periodisch“ holt
  Termine im Abstand von mindestens 15 Minuten nach, Android kann Läufe
  verschieben.
- Share im Hintergrund (ab 0.5.169, Einstellung „Share im Hintergrund
  erreichbar“, Standard an): Ist Share eingerichtet, hält ein Vordergrunddienst
  („Share erreichbar“) das Telefon für gekoppelte Geräte erreichbar, auch nach
  einem Neustart oder Update ohne die App zu öffnen; ein Wach-Alarm alle
  10 Minuten startet ihn neu, falls Android ihn beendet hat (dafür die
  Akku-Optimierung für Smart Explorer ausschalten); einen Nachhol-Lauf der
  Sync-Jobs startet dieser Alarm nur, wenn der Dienst nicht lief oder ein Job
  fällig ist. Die Speicherzahlen der Apps für die Analyse durch andere Geräte
  misst das Telefon im Hintergrund höchstens alle 6 Stunden (bei geöffneter App
  alle 5 Minuten). Bei verdeckter App ruht die
  Verbindung akkuschonend: der Share-Server (ab 0.5.169, Fähigkeit
  `idle_keepalive_v1`) hält sie mit einem Keepalive alle 3 Minuten wach und
  bündelt Statusmeldungen, leere Peer-Verbindungen werden geschlossen (auch
  ruhige Gerätefeeds anderer Geräte, die diese dann erst nach einer Pause neu
  aufbauen), die LAN-Link-Statusverbindung für das Internet-Teilen ruht in
  beide Richtungen, der WLAN-Multicast bleibt aus (außer ohne Share-Server,
  dann ist mDNS der einzige Weg). Ein älterer Share-Server funktioniert weiter, kostet aber mehr Akku und
  verliert die Verbindung im Tiefschlaf häufiger; die Einstellungen zeigen das.
  Nach der Erstinstallation oder „Beenden erzwingen“ muss die App einmal
  geöffnet werden (Android-Regel). Ein am Desktop als Laufwerk eingebundenes
  Telefon hält seine Verbindung wach.
- Der Auslöser „Bei Geräte-/USB-Anschluss“ und die Live-Beobachtung für den
  Ordnerindex fehlen wie unter Linux; der Index wird bei Bedarf neu gebaut.
- Android liefert keine System-Dateisymbole; die App zeigt Typsymbole und
  Bildvorschauen.
- Ab Android 15 beendet das System lange Hintergrund-Übertragungen nach sechs
  Stunden; betroffene Vorgänge werden als „vom System beendet“ gemeldet.
- Vorhandene Dateien ersetzen (Sync-Aktualisierungen, bearbeitete Remote-Dateien)
  geht auf reinem SFTP atomar über `posix-rename@openssh.com` (OpenSSH und
  kompatible Server; ohne diese Erweiterung nur mit Remote-Agent), auf WebDAV
  mit einem einzigen `MOVE` und auf FTP mit `RNFR`/`RNTO`. FTP kennt kein
  exklusives Anlegen: vor dem Schreiben prüft die App, dass der Name frei ist.
- Die privaten Bereiche anderer Apps (alles in `Android/data` und `Android/obb`)
  lassen sich seit Android 11 nicht öffnen (auch nicht mit „Alle Dateien“ oder
  über die Ordnerauswahl des Systems); Ordnerindex, Sync-Jobs und Spiegeln
  lassen sie als geschützte Auslassung weg und melden das. Speicheranalyse und
  Duplikatsuche zählen sie als „von Android geschützt“ statt als Lesefehler
  (das Ergebnis bleibt vollständig); mit „Zugriff auf Nutzungsdaten“ zeigt die
  Analyse ihre Gesamtgröße laut Android (≈), an einer Volume-Wurzel den Platz
  jeder App („≈ Apps (laut Android)“: App, Daten, Cache, Link zur App-Info) und
  den Rest für System und Sonstiges. Der einzige Weg ohne
  Root wäre Shizuku (Zusatz-App, Kopplung per Wireless-Debugging nach jedem
  Neustart) und ist nicht eingebaut.
- Befehle anderer Geräte laufen in der App-Sandbox mit den Rechten der App
  (`/system/bin/sh`, kein Root, kein Zugriff auf andere Apps) und nur, solange
  der Share-Dienst läuft (App offen, Dauerbetrieb oder „Share im Hintergrund
  erreichbar“). Sie können alles lesen,
  was die App lesen darf, auch ihre gespeicherten Zugangsdaten, die
  Share-Identität und Drive-Anmeldungen – deshalb nur Geräten erlauben, denen
  man wie sich selbst vertraut. Jeder Befehl läuft unter einem eigenen Zwischenprozess, der
  verwaiste Kinder festhält, so dass Abbruch, Zeitlimit und Entzug den ganzen
  Prozessbaum beenden. Android beendet solche Kindprozesse mit der App und kann
  sie im Hintergrund begrenzen (ab Android 12 höchstens 32 Kindprozesse aller
  Apps zusammen) oder mit der App einfrieren.
- „In Smart Explorer öffnen“ nimmt nur Ordner auf dem internen Speicher und
  auf SD-Karten/USB an, die eine andere App zum Öffnen übergibt (Ordner-Typ
  `vnd.android.document/directory`); die App bietet sich nicht als Betrachter
  für Dateien an.

**Offene Punkte:**

- **Google-Drive-Anmeldung ungeprüft:** Die App nutzt wie der Desktop die
  eigene Desktop-Client-ID mit Loopback-Anmeldung im Systembrowser
  ([`docs/CLOUD_SETUP.md`](docs/CLOUD_SETUP.md)). Ob Google diesen Ablauf aus
  dem Android-Browser für jedes Konto annimmt, ist ohne echtes Konto nicht
  geprüft. Scheitert die Anmeldung, bleibt nur Drive am Telefon unbenutzbar.

## 📋 Für neue Entwickler — zuerst lesen

| Doc | Inhalt |
|---|---|
| [`docs/TODO.md`](docs/TODO.md) | Einzige aktuelle Liste für offene bzw. noch real zu validierende Arbeit |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Historische Roadmap-/Status-Erzählung; nicht die aktuelle Release- oder TODO-Quelle |
| [`docs/REMOTE_LAYER_PLAN.md`](docs/REMOTE_LAYER_PLAN.md) | Verifizierter Implementierungsplan für den Netzwerk-Layer (umgesetzt: `vfs.rs` + `sftp.rs`/`ftp.rs`/`webdav.rs`/`net.rs`/`rscan.rs`/`connect.rs`/`creds.rs`/`sync.rs`) |
| [`docs/RELEASING.md`](docs/RELEASING.md) | **Release- & Update-Flow von A bis Z** (bauen → Feed → GitHub-Release → Selbst-Update); inkl. „Repo muss public sein" |
| [`docs/CLOUD_SETUP.md`](docs/CLOUD_SETUP.md) | **Google Drive einrichten** mit deinem eigenen Google-Projekt (OAuth Client-ID) — die App ist kein Dienst |
| [`docs/WIN11_CONTEXT_MENU.md`](docs/WIN11_CONTEXT_MENU.md) | Win11-Modern-Kontextmenü: COM-DLL (`explorer-command/`) gebaut; offen ist nur die Signierung |
| [`docs/GOTCHAS.md`](docs/GOTCHAS.md) | Verifizierte Sackgassen & Fallen — **vor dem „Verbessern" lesen** |

## Struktur

| Pfad | Inhalt |
|---|---|
| `native/` | Rust-Quellcode (das aktuelle Programm) |
| `native/explorer-command/` | Separate COM-DLL (`IExplorerCommand`) für das Win11-Modern-Kontextmenü |
| `native/installer.nsi` | NSIS-Installer-Skript |
| `native/publish-release-local.ps1` | Einziger vollständiger Windows-/Linux-Release-Einstieg: Preflight, Patch-Bump, Build, Prüfung, Commit/Push, Tag, GitHub Release und lokale `se`-Aktualisierung |
| `native/publish-feed.sh` | Interner Linux-Cross-Build des Top-Level-Wrappers; ein direkter vollständiger Aufruf ohne geerbtes Release-Lock wird verweigert |
| `native/publish-update.ps1` | Windows-only-Bundle; verlangt `-AllowPartialFeed` sowie getrennte, explizite `-Feed`- und `-ReleaseOutput`-Pfade |
| `native/publish-linux-feed-wsl.sh` | Linux-App/Updater in WSL bauen; Versions-Commit nur mit passendem Windows-Build-Manifest |
| `native/release-version.ps1` | Gemeinsame Versionsplanung (Tagged/Bump/Resume, Patch-Bump) für den Release-Wrapper und den Android-APK-Job |
| `android/` | Android-App (Kotlin, Jetpack Compose) als Gradle-Projekt mit Modul `:app` |
| `native/android-bridge/` | Rust-JNI-Brücke (`libsmart_explorer_android.so`) als Workspace-Mitglied |
| `android/build-release-apk.sh` | Signierte Release-APK bauen und prüfen (NDK aus `android/ndk-version`); nur über den Release-Wrapper bzw. den `build.yml`-Job |
| `release-native/Smart Explorer Setup X.Y.Z.exe` | Installer (per-User, kein Admin) |
| `release-native/Smart Explorer.exe` | Portable EXE |
| `release-native/se.exe` | Portable Terminal-Companion |
| `release-native/update-feed/` | Update-Feed: `version.txt` + `smart_explorer.exe` / `smart_explorer` + `se.exe` / `se` + `smart-explorer-android.apk` |
| `LICENSE` | MIT-Lizenz (frei, AS-IS, ohne Gewähr/Haftung) |
| `DISCLAIMER.txt` | Kurzhinweis (KI-Bau + Lizenzverweis), im Installer/ersten Start |
| `archive/electron-v1-quellcode.zip` | Quellcode der alten Electron-Version (v1) |

## Bauen

```bash
# Git-Bash / PATH: cargo + Strawberry-GCC
export PATH="$USERPROFILE/.cargo/bin:/c/Strawberry/c/bin:$PATH"
cd native && cargo build --release
```

## Release veröffentlichen

Der vollständige Flow (bauen → Feed → GitHub-Release → Selbst-Update) steht in
**[`docs/RELEASING.md`](docs/RELEASING.md)**. Kurz:

1. Den gesamten vorgesehenen Aufgabenblock fertigstellen und über seine eine
   automatisierte Task-Suite validieren. Die Nachricht des gepushten Head-Commits
   enthält dafür `[task candidate]`; ein Marker im Betreff gilt auch mit
   zusätzlichem Committext. Damit wird die allgemeine Push-Matrix übersprungen und
   nur die exakt an den SHA gebundene Task-Suite Build-/Test-Arbeit ausführt.
   Zwischencommits sind keine Releases.
   Der Sync-Verlässlichkeitsblock nutzt ausschließlich `sync-reliability-task.yml`
   mit `native/test-sync-reliability-task.py`: echte Providerpaare, Wiederanlauf,
   alte Desktop-Jobs und ein Android-Update unter Erhalt der Appdaten. Ein fehlender
   autorisierter Google-Testzugang blockiert dessen Live-Drive-Abnahme.
   Der Geräteablauf beginnt erst nach der vollständig verifizierten APK-Übergabe.
   Native Testprofile und private Altworker-Arbeitsverzeichnisse sind vom
   Logartefakt ausgeschlossen; die Abnahmeberichte enthalten deren Ergebnis.
   Der Mount-Massenzugriffs-Block nutzt ausschließlich
   `mount-optimization-task.yml` auf Windows 2025 mit
   `native/test-mount-optimization-task.ps1`: gepinntes Node/libuv,
   tatsächlicher Daemon-/Mount-Pfad, beide Laufzeitmodi. Der Einstiegspunkt
   bereitet die geänderte private DLL im selben Job vor bzw. verwendet sie
   rezeptgebunden wieder. Nur die dort akzeptierten
   exakten Bytes werden anschließend für den Release übernommen.
   Fehlen dem Runner VS-2022-C++-Tools, richtet der Einstiegspunkt sie dort
   gezielt über einen hash- und signaturgeprüften Microsoft-Bootstrapper ein.
   Der separate Speicheranalyse-Zugriffsfix nutzt ausschließlich
   `analytics-access-task.yml` mit `native/test-analytics-access-task.ps1`
   (Windows 2025, echte Zugriffs-/Token-Prüfung); er wiederholt nicht die
   Mount-Suite. Release-Abfragen durch Agenten erfolgen höchstens alle 30 Minuten.
   Der gemeinsame Windows-/Direct-Regressionsblock einschließlich Speicheranalyse
   nutzt ausschließlich `windows-remote-task.yml` mit
   `native/test-windows-remote-task.ps1`: echtes Windows-Laufwerk, Direct-Reparatur
   sowie lokaler/entfernter Analysevergleich über den tatsächlichen Worker-Pfad.
2. Für den automatisierten Remote-Pfad `build.yml` genau einmal auf `main` mit
   `complete_release_source_sha=<vollständiger aktueller origin/main-SHA>`
   dispatchen; `verify_release_candidate` und `publish_release` bleiben dabei
   aus. Der fest auf `windows-2025` laufende Job bindet Ref, Checkout und
   Remote-`main` an exakt diesen SHA, richtet das gepinnte Windows-/Ubuntu-WSL1-
   Release-Environment ein und ruft ausschließlich den Top-Level-Wrapper auf.
   Das ist der maßgebliche unbeaufsichtigte Pfad: lokal werden nur Commit, Push,
   Dispatch und Monitoring ausgeführt; Build, Tests, Paketierung und
   Veröffentlichung laufen auf GitHub-Runnern. Vorher baut der Job
   `android-release-apk` auf Ubuntu die signierte APK mit derselben
   Versionsplanung und übergibt sie dem Wrapper per `-AndroidApkDirectory`.
   Vor neuen Android- und Desktopbauten erzeugt und prüft der jeweilige
   Releaseeinstieg die vollständigen Rust-Lizenztexte mit dem vorhandenen
   gepinnten Generator. Der Wrapper nimmt genau den kanonischen Text
   `third-party/rust-crates/THIRD-PARTY-LICENSES.txt` in seinen begrenzten
   Releasecommit auf. Vollständige vorhandene und getaggte Kandidaten bleiben
   bei der Prüfung ihrer bestehenden Eingaben; sie werden nicht neu gebaut.
   Alternativ führt ein menschlicher Release-Operator lokal den nicht bauenden
   Preflight aus:
   `pwsh ./native/publish-release-local.ps1 -CheckEnvOnly`.
3. Beim lokalen Operator-Pfad danach genau einmal
   `pwsh ./native/publish-release-local.ps1` starten. Im Remote-Pfad übernimmt
   das bereits der eine Dispatch. Dieser
   eine Wrapper erhöht die Patch-Version, hält das gemeinsame Cross-Host-Lock,
   baut unter Windows/WSL oder Linux alle Plattformartefakte, prüft die acht
   Desktop-Feed-Hashes, die eingebetteten App-/Updater-/`se`-/MCP-Starter-Bytes, den
   gebundenen Quell-Commit, APK-Version, -Hash und -Signaturzertifikat sowie
   26 Build-Assets (dieser Wrapper ist nicht mehr der Release-Weg, siehe `docs/RELEASING.md`), committet und pusht den
   exakten Kandidaten nach `main` und
   startet genau eine statische Exact-Byte-Publikation. Normalerweise geschieht
   das über einen unveränderlichen Tag; nur wenn dessen Push technisch abgelehnt
   wird und der Remote-Tag noch fehlt, verwendet derselbe Wrapper einmalig den
   gegenseitig ausschließenden Pfad `release/vX.Y.Z`. CI baut und testet diesen
   Kandidaten nicht erneut, sondern veröffentlicht ausschließlich die bereits
   geprüften Commit-Bytes. Auf Linux aktualisiert der Wrapper danach das lokale
   `se` aus genau diesem Tag und übergibt den Daemon an die neue Version. Unter
   GitHub Actions löst der Wrapper wegen GitHubs Rekursionsschutz mit dem
   Job-Token genau einen internen `publish_release=true`-Dispatch gegen den
   exakten Kandidaten-Ref aus und überwacht dessen zurückgegebene Run-ID; der
   Wrapper wartet dabei ausschließlich für eine frisch zurückgegebene Run-ID
   bis zu zwei Minuten auf GitHubs anfänglich noch unvollständige Ref-/SHA-
   Metadaten. Abgeschlossene Abweichungen sowie spätere Drift brechen sofort ab.
   Der lokale Tag-/Fallback-Pfad bleibt unverändert. Ein
   Fehler vor dem Tag bleibt bei derselben vorgesehenen Version; Tags werden
   niemals verschoben oder überschrieben. Ist nur der erste bereits getaggte
   Workflow fehlgeschlagen, kann derselbe Wrapper diesen exakten Run einmal mit
   unverändertem SHA/Ref fortsetzen, ohne eine zweite Pipeline zu erzeugen.

`verify_release_candidate`/`verify/v*` dienen nur einer ausdrücklich
angeforderten Verifikation **ohne** Release und werden dem normalen Taglauf
nicht vorgeschaltet. `-SkipLinuxFeed` bleibt ein nicht publizierbares
Windows-Diagnosebundle. Der Preflight benötigt neben den Build-Werkzeugen und
7-Zip auch nichtinteraktive Git-Schreibrechte sowie `GH_TOKEN`/`GITHUB_TOKEN`
oder eine gültige `gh auth login`-Sitzung für die authentifizierte Überwachung.
Ohne `-AndroidApkDirectory` baut der lokale Wrapper die APK selbst über
`android/build-release-apk.sh` (in WSL bzw. unter Linux) und braucht dort JDK 17,
Android-SDK, `cargo-ndk` sowie die Signaturvariablen `ANDROID_KEYSTORE_FILE`,
`ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` und `ANDROID_KEY_PASSWORD`
(Details in `docs/RELEASING.md`).
Die APK-Prüfung liest außerdem mit dem gepinnten NDK-`llvm-nm` die tatsächlichen
JNI-Exporte und die DEX-Klassen: Die Releaseprüfung verweigert eine APK mit
einem Zugang zu den Android-Bildfixtures. Debug-Instrumentierung und Release verwenden getrennte
JNI-Verzeichnisse; diese Prüfung baut die APK nicht erneut.

> **Wichtig:** Damit anonyme Clients aus den Releases updaten können, muss das
> Repo **public** sein (Release-Assets eines privaten Repos brauchen sonst Auth).
> Siehe RELEASING.md.

**Update-Quelle (Feed)** — einstellbar in der App (Sidebar → UPDATE), im
Terminal mit `se update --source …` oder in
`%APPDATA%\smart_explorer\update_source.txt`. Erlaubt: ein **Ordner**
(lokal/`\\server\share`), eine **https-URL** oder ein **GitHub-Repo-Link**
(`https://github.com/b1ue-man/smart-explorer` → wird auf den Release-Feed
`…/releases/latest/download` übersetzt; ein `…/tree/<Branch>`-Link außer `main`
liest den Raw-Ordner dieses Branches). Installierte Instanzen prüfen den Feed bei jedem Start und stagen
ein neues, hash-verifiziertes App/Updater/`se`-Bundle. Die transaktionale
Installation und der Neustart erfolgen erst nach ausdrücklicher Bestätigung
(in der App oder durch `se update`).

## Daten der App

- Windows-Daten: `%APPDATA%\smart_explorer\` (folder_index.txt, recent.txt, update_source.txt, update_startup_check.txt = `0` schaltet die Update-Prüfung beim Start ab, sync/sync_state.sqlite)
- Linux-Daten: `$XDG_DATA_HOME/smart_explorer/` bzw. `~/.local/share/smart_explorer/`
- Windows-Installation: `%LOCALAPPDATA%\Programs\Smart Explorer\`
- Linux-Installation: `~/.local/opt/smart-explorer/`
