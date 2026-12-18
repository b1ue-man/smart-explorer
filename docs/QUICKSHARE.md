# Quick Share (Nearby Share / Nearby Connections v1 über LAN + BLE)

Stand: 2026-12-18 (vollständige Implementierung in `smart_explorer_engine`, Desktop-GUI, Daemon-IPC und `se quickshare`; Abnahme über Remote-Task-Suite `.github/workflows/quickshare-task.yml`).

## Funktionsumfang

Smart Explorer unterstützt direktes Senden und Empfangen über das offene Google-Quick-Share-/Nearby-Connections-v1-Protokoll im lokalen Netzwerk (Wi-Fi LAN) samt optionaler BLE-Fast-Initiation (`0xFE2C`) auf Windows- und Linux-Desktops:

- **Übertragungsarten**: Einzeldateien, Mehrfachdateien, 0-Byte-Dateien, verschachtelte Ordner (`parent_folder`), Text (Klartext, Adresse, Telefonnummer; `> 4 KiB` automatisch als `.txt` gespeichert), Links (`http://`/`https://`) und WLAN-Zugangsdaten (`WifiCredentials` mit verdecktem Passwort).
- **Kryptografie & Authentifizierung**: Vollständiger Clean-Room-UKEY2-Handshake über NIST P-256 ECDH (`P256_SHA512`) mit anschließender `D2DConnectionContextV1`-Sitzung (AES-256-CBC + HMAC-SHA256, richtungsgetrennte Schlüssel, strikte `i32`-Sequenznummernprüfung) und sichtbarer 4-stelliger UKEY2-Bestätigungs-PIN auf Sender- und Empfängerseite.
- **Erkennung & Aufwecken**:
  - mDNS (`_FC9F5ED42C8A._tcp.local.`) mit Dual-Stack-TCP-Listener (ephemerer Port `0` oder fester konfigurierbarer `listen_port`), `.enable_addr_auto()`, Self-Filtering nach `endpoint_id`, `EndpointInfo` v0/v1 inklusive TLV-Überspringen und IPv6-`scope_id`-Erhalt.
  - BLE Fast Initiation (`0xFE2C`, `Notify`/`Silent`) auf Windows über WinRT (`Windows.Devices.Bluetooth.Advertisement`) und auf Linux über asynchrones `zbus` / BlueZ `org.bluez.LEAdvertisingManager1` (mit automatischem Fallback von `broadcast` auf `peripheral`). Ein fehlender oder deaktivierter Bluetooth-Adapter schaltet BLE nur in den Zustand `Unavailable` ohne den LAN-Betrieb zu beeinträchtigen.
- **Sicherheit & Quarantäne**:
  - Keine automatische Annahme: jede eingehende Übertragung verlangt eine explizite Nutzerentscheidung (globales Desktop-Einwilligungsbanner auch bei geschlossenen Einstellungen oder `se quickshare accept` / `reject`).
  - Strenge `IntroductionFrame`-Bindung (`PayloadHeader`-Dateinamen werden ignoriert), BiDi-/C0-/C1-Filter, reservierte Windows-Gerätenamen vor dem ersten Punkt (`CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `COM¹..³`, `LPT1..9`, `LPT¹..³`), Tiefen- und Längenlimits, exklusive `.part`-Staging-Dateien mit vollständiger Aufräumgarantie.
  - Atomare, nicht-überschreibende Promotion (`MoveFileExW` ohne `MOVEFILE_REPLACE_EXISTING` + Mark-of-the-Web `:Zone.Identifier` vor dem Umbenennen unter Windows; `SYS_renameat2(RENAME_NOREPLACE)` mit `hard_link`-Fallback unter Linux) sowie Link-Schutz über `crate::local_access::metadata_is_link_like` (Windows-11-OneDrive-Cloud-Reparse-Points bleiben zulässig, Symlinks/Junctions werden abgewiesen).
  - URL-Öffnen ausschließlich nach strenger `http://`/`https://`-Prüfung; WLAN-Passwörter werden niemals in Logs oder Desktop-Benachrichtigungen ausgegeben.
- **Zero-Idle & Unabhängigkeit von Iroh-Share**:
  - Bei Sichtbarkeit `Off` und ohne aktive Gerätesuch-Leases (`TTL = 25 s`) laufen weder Tokio-Laufzeit noch TCP-Listener, mDNS oder BLE.
  - `QuickShareHost` läuft im Hintergrund-Daemon vollständig unabhängig von Iroh `ShareIdentity` und `share_server.txt` und startet bei aktiv persistierter Sichtbarkeit in `quickshare.json` auch in einem `--drive-restore`-Daemon.

## Bedienung

- **Desktop-GUI**:
  - **Einstellungen → Verbindungen → Netzwerk → Quick Share (LAN)**: Sichtbarkeit (`Aus`, `Für alle`, `10 Min.`), Gerätename, Download-Ordner, optionaler fester TCP-Port (`auto` oder `1024..=65535`), BLE-Schalter, betriebssystemgenauer Firewall-Hinweis, gefundene Geräte, eingehende Angebote und Übertragungsverlauf.
  - **Explorer-Menü**: „Über Quick Share senden…“ (nur bei lokaler Auswahl aktiv, `self.remote.is_none()`).
  - **Globales Einwilligungsbanner**: erscheint bei jedem eingehenden Angebot unabhängig davon, ob das Einstellungsfenster geöffnet ist, und zeigt Absender, 4-stellige PIN und Anhänge.
- **CLI (`se quickshare`, Alias `se qs`) & MCP (über Werkzeug `se`)**:
  - `se quickshare status [--json]` (startet keinen Daemon)
  - `se quickshare visibility <off|everyone|temporary> [--minutes 1..=1440] [--json]`
  - `se quickshare devices [--timeout 1..=120] [--json]`
  - `se quickshare send <TARGET> (<PATH>... | --text <TEXT> | --url <URL>) [--title <TITEL>] [--timeout 5..=300] [--no-wait] [--json]` (4-stellige Sender-PIN sofort auf `stderr`)
  - `se quickshare offers [--json]`
  - `se quickshare accept <OFFER_ID> [--dir <ORDNER>] [--wait] [--json]`
  - `se quickshare reject <OFFER_ID> [--json]`
  - `se quickshare cancel <TRANSFER_ID> [--json]`
  - `se quickshare transfers [--all] [--json]`
  - `se quickshare config [--device-name <NAME>] [--download-dir <ORDNER>] [--port <PORT|auto>] [--ble <on|off>] [--json]`
  - Exit-Codes: `0` Erfolg, `1` Laufzeit-/Übertragungsfehler, `2` Aufruf-/Validierungsfehler, `3` abgelehnt, abgebrochen oder Zeitüberschreitung.

## Firewall-Hinweise

- **Windows**: Die programmbasierten Smart-Explorer-Firewallregeln erlauben eingehendes TCP und UDP für `se.exe` und `Smart Explorer.exe` in allen Profilen; dynamische Ports und mDNS (`5353/udp`) funktionieren damit direkt.
- **Linux**: Die bestehende Firewall-Einrichtung öffnet `5353/udp` für mDNS. Bei aktiver filternder Host-Firewall (`ufw`, `firewalld`, `nftables`, `iptables`) sollte ein fester Port über `se quickshare config --port <PORT>` (oder in der GUI) gesetzt und für eingehendes TCP freigegeben werden.

## Bewusste Grenzen & Hardware-Prüfstand

- **Android-Plattformausnahme**: Auf Android bleibt das native Betriebssystem-Quick-Share zuständig. `smart_explorer_engine` hält über `quickshare/os/android.rs` beide Android-Targets (`aarch64-linux-android`, `x86_64-linux-android`) vollständig baufähig ohne konkurrierenden Daemon-Dienst.
- **Sichtbarkeits- und Vertrauensmodell**: Google-Konto-Zertifikatsabgleich (`visibility_bit = 1`, „Nur Kontakte“) und QR-Code-Kopplung sind nicht Bestandteil dieses Protokollpfads; jede Übertragung wird über die sichtbare 4-stellige UKEY2-PIN bestätigt (`PairedKeyResultFrame = UNABLE`).
- **Physischer Hardwaretest offen**: Alle Protokoll-, Krypto-, Quarantäne-, Loopback-TCP-, Daemon-IPC-, GUI-Harness- und CLI-Tests laufen automatisiert auf Linux- und Windows-Runnern (`.github/workflows/quickshare-task.yml`). Ein physischer Interop-Test über echtes WLAN/BLE gegen ein reales Android-Smartphone ist auf GitHub-CI-Runnern nicht möglich und bleibt ehrlich als Hardware-Prüfpunkt in [`TODO.md`](TODO.md) (`Q1`) vermerkt.
- **AirDrop**: Natives Apple-AirDrop über AWDL bleibt auf Windows/Linux weiterhin nicht verfügbar; Smart Explorer übernimmt nicht Googles geschlossene Android-seitige AirDrop-Brücke.
