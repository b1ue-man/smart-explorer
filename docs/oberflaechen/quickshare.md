# Oberflächen von Quick Share (LAN + BLE)

Stand: 2026-12-18 (Plan [`docs/plaene/2026-12-18-quickshare/plan.md`](../plaene/2026-12-18-quickshare/plan.md), Meilensteine M1–M9).

Abkürzungen: `N/` = `native/crates/`, Kostenklassen `C0`–`C4` gemäß [`INDEX.md`](INDEX.md).

## Oberflächen dieses Bereichs

| Kürzel | Oberfläche | Einstieg |
|---|---|---|
| Engine | Protokoll, Krypto (UKEY2 P-256 + D2DConnectionContextV1), Quarantäne, mDNS, BLE, `QuickShareService` | `N/engine/src/quickshare/{mod.rs,core/*.rs,os/{shared,windows,linux_os,android}}` |
| Daemon-IPC | Authentifizierte Loopback-IPC (`IpcRequest::QuickShare`, `IpcResponse::QuickShare`) | `N/engine/src/daemon/os/shared/{quickshare_modules.rs,ipc_protocol_quickshare.rs,ipc_host_quickshare.rs,quickshare_ipc.rs,quickshare_ipc_client.rs}` |
| Desktop | Einstellungen → Verbindungen → Netzwerk → Quick Share (LAN), globales Einwilligungsbanner, Senden-Dialog, Explorer-Menü | `N/gui/src/app/core/{quickshare_modules.rs,quickshare_state.rs,quickshare_ui.rs,quickshare_send_dialog.rs,frame_layout.rs,shell_commands.rs}` |
| CLI | `se quickshare` (Alias `se qs`), dynamische peek-only Vervollständigung | `N/cli/src/cli/{quickshare.rs,quickshare_args.rs,quickshare_output.rs,completions.rs}` |
| MCP | Werkzeug `se` führt alle `se quickshare`-Befehle aus; `INSTRUCTIONS` verpflichtet auf Nutzerzustimmung für `visibility` und `accept` | `N/cli/src/cli/mcp/catalog.rs` (`ALL_TOOL_NAMES` unverändert) |
| Android | **Plattformausnahme** (siehe unten) | `N/engine/src/quickshare/os/android.rs` (No-Op-Stub) |

## Fähigkeitsmatrix und Kostenklassen

| Fähigkeit | CLI (MCP über `se`) | Desktop-GUI | Daemon-IPC | Kostenklasse |
|---|---|---|---|---|
| Status, Sichtbarkeit, gebundener TCP-Port, BLE-Zustand & Firewall-Hinweis prüfen | `se quickshare status [--json]` (`quickshare.rs:76`, peek-only ohne Daemon-Start) | Einstellungen → Verbindungen → Netzwerk → Quick Share (`quickshare_ui.rs:41-95`) | `QuickShareIpcRequest::Status` (`promotes_daemon = false`) | CLI `C1` · Desktop `C2` |
| Sichtbarkeit umschalten (`Aus`, `Für alle`, `Zeitlich`) | `se quickshare visibility off\|everyone\|temporary [--minutes N]` (`quickshare.rs:81`) | Direktknöpfe `Aus` / `Für alle` / `10 Min.` (`quickshare_ui.rs:46-71`) | `QuickShareIpcRequest::SetVisibility` | CLI `C1` · Desktop `C2` |
| Sichtbare LAN-Geräte suchen (Lease-gesteuert, Zero-Idle) | `se quickshare devices [--timeout S]` (`quickshare.rs:94`, `DiscoveryLeaseGuard`) | Automatisches Lease beim Aufklappen der Sektion oder im Senden-Dialog (`quickshare_state.rs:202-222`) | `RenewDiscoveryLease` / `ReleaseDiscoveryLease` | CLI `C1` · Desktop `C0`–`C1` |
| Dateien/Ordner, Text oder `http(s)`-URL senden inkl. 4-stelliger Sender-PIN | `se quickshare send <TARGET> (<PATH>… \| --text \| --url) [--title] [--timeout] [--no-wait]` (`quickshare.rs:120`, PIN auf `stderr`) | Explorer-Menü „Über Quick Share senden…“ (nur lokal, `shell_commands.rs:171`) oder „Senden…“-Knopf → Senden-Dialog (`quickshare_send_dialog.rs:41`) | `QuickShareIpcRequest::Send` → `SendStarted` | CLI `C1` · Desktop `C2` |
| Eingehende Angebote prüfen, 4-stellige PIN abgleichen & annehmen/ablehnen | `se quickshare offers`, `accept <ID> [--dir] [--wait]`, `reject <ID>` (`quickshare.rs:141-165`) | Globales Einwilligungsbanner (`quickshare_ui.rs:23`, in `frame_layout.rs:122` auch bei geschlossenen Einstellungen) sowie Abschnitt „Eingehende Angebote“ | `AcceptOffer`, `RejectOffer` | CLI `C1`–`C2` · Desktop `C1` |
| Laufende Übertragung abbrechen & Verlauf / empfangene Inhalte ansehen | `se quickshare cancel <ID>`, `se quickshare transfers [--all] [--json]` (WLAN-Passwort im Text maskiert, `quickshare_output.rs:180`) | Übertragungsliste mit Fortschritt, „Im Ordner zeigen“, Text-Vorschau (`<= 4 KiB`), `http(s)`-„Link öffnen“, verdecktes WLAN-Passwort mit „Anzeigen“/„Kopieren“ (`quickshare_ui.rs:289-388`) | `CancelTransfer`, `Status` | CLI `C1` · Desktop `C1`–`C2` |
| Gerätename, Download-Ordner, fester TCP-Port (`1024..=65535`\|`auto`) & BLE konfigurieren | `se quickshare config [--device-name] [--download-dir] [--port] [--ble]` (`quickshare.rs:174`, `QsSettingPatch`) | Aufklappbares Einstellungsformular in Netzwerk → Quick Share (`quickshare_ui.rs:110-185`) | `UpdateSettings` (auch offline ohne Daemon-Start) | CLI `C1` · Desktop `C2`–`C3` |
| Firewall für Quick Share freigeben (Administratorbestätigung) | Windows: `se rdp host-setup --system firewall-peer`; Linux: festen `--port` konfigurieren und freigeben | Knopf „Firewall freigeben / reparieren“ (wo verfügbar) + OS-genauer Hinweis (`quickshare_ui.rs:169-184`) | — | `C4` |

## Ausnahmen mit Grund

- **Android-App & Android-Bridge**: Auf Android bietet das Betriebssystem selbst die native Systemfunktion Quick Share an (inklusive geschlossener Kontaktzertifikate, Wi-Fi-Direct-Upgrades und System-Share-Sheet). Ein paralleler Quick-Share-Dienst innerhalb der Smart-Explorer-Android-App würde den Systemdienst duplizieren und die mDNS-/BLE-Ressourcen konkurrierend belegen. `N/engine/src/quickshare/os/android.rs` stellt daher einen expliziten No-Op-Stub bereit (`unsupported_snapshot()`), `QuickShareHost` bleibt im eingebetteten Android-Worker (`live::is_embedded()`) ein No-Op, und die Android-Targets (`aarch64-linux-android`, `x86_64-linux-android`) bauen ohne Einschränkung.
- **MCP-Zustimmungsgrenze**: `se mcp` exponiert keine neuen Top-Level-Toolnamen (`ALL_TOOL_NAMES` bleibt unverändert); KI-Agenten nutzen `se` und dürfen `se quickshare visibility` und `se quickshare accept` gemäß `N/cli/src/cli/mcp/catalog.rs` nur auf ausdrückliche Anweisung der Person ausführen.
- **Hardware-Prüfstand**: Automatisierte Tests decken das vollständige Drahtprotokoll, Krypto-Vektoren, Quarantäne, Loopback-TCP-E2E, Daemon-IPC, GUI-Harness und CLI ab; physischer WLAN-/BLE-Funktest gegen ein reales Android-Gerät bleibt als externer Hardwarepunkt dokumentiert ([`docs/QUICKSHARE.md`](../QUICKSHARE.md), [`docs/TODO.md`](../TODO.md) `Q1`).

## Abbruch beim Warten auf einen Versand

Bei Strg+C oder abgelaufener Wartefrist meldet `se quickshare send` den vom Dienst bestätigten Endzustand. Mit `--json` enthält die Antwort `transfer_id`, `state`, `cancelled` und `wait_timed_out`. Fehlt die Bestätigung, enthält sie `error` statt `state` und `cancelled: null`. Der Befehl meldet einen Fehler; `se quickshare transfers` zeigt den aktuellen Stand. Ein bereits abgeschlossener Versand gilt weiterhin als abgeschlossen.
