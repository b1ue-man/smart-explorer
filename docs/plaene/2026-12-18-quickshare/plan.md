# Quick Share (Android / Windows Nearby Share) — Vollständiger Umsetzungsplan (Revision 2)

Stand: 2026-12-18 · Basis-Commit: `96736d61` (`v0.5.230`) · Einarbeitung Prüfbericht Phase 1 (`B1`–`B12`)

## 1. Ziel, Lieferumfang und Bestandsaufnahme

### 1.1 Ziel
Vollständige, interoperable, regressionsfreie Fertigstellung von **Quick Share** (Google Nearby Share / Nearby Connections v1 über Wi-Fi LAN + BLE Fast Initiation) in Smart Explorer für Desktop (Windows und Linux) über Engine, Hintergrund-Daemon (IPC), Desktop-GUI, CLI (`se quickshare`), Shell-Vervollständigung, MCP (`se`), Dokumentation, Testregister, Graphify-Graph, Remote-CI-Task-Suite und reguläres Remote-Release.

### 1.2 Bestandsaufnahme (Stand `96736d61`, `v0.5.230`)
1. **Unvollständiger Prototyp in `native/crates/gui/src/quickshare/os/shared/quickshare.rs`**:
   - Startet nur `mdns-sd` für `_FC9F5ED42C8A._tcp.local.`.
   - **Protokoll-Defekte in der mDNS-Ankündigung**: kündigt Port `0`, einen einfachen sanitized Namen statt des base64url-codierten `WifiLanServiceInfo`-Instanznamens (`[0x23, endpoint_id(4), 0xFC, 0x9F, 0x5E, 0x00, 0x00]`), **ohne** `.enable_addr_auto()` und **ohne** TXT-Record `n` (`EndpointInfo`) an — echtes Android-/Windows-Quick-Share kann diesen Dienst weder zuordnen noch erreichen.
   - **Protokoll-Defekte in der Entdeckung**: liest keinen `n`-TXT-Record (`pretty_name` zeigt den rohen base64url-Instanznamen), filtert die eigene Ankündigung nicht aus und verwirft über `ScopedIp::to_ip_addr()` die IPv6-Link-Local-`scope_id`.
   - **Kaputte GUI-Verkabelung (`native/crates/gui/src/app/core/quickshare_ui.rs:10`)**: `drain_quickshare()` prüft `if !self.show_share { ... return; }`. Seit die Share-Oberfläche in das Einstellungsfenster verschoben wurde (`share_window_ui.rs:7-9` setzt sofort `self.settings.open = true; self.show_share = false;`), startet die Quick-Share-Erkennung im normalen Betrieb überhaupt nicht mehr (Dauer-Spinner).
   - **Fehlender Transfer-Stack**: kein TCP-Listener, kein TCP-Client, kein UKEY2-Handshake, keine `SecureMessage`/`D2DConnectionContextV1`-Verschlüsselung, kein `OfflineFrame`-Protokoll, kein Quick-Share-`Frame`-Protokoll, keine Empfangs-Quarantäne, keine Einwilligungs-/PIN-UX, kein BLE-Fast-Initiation-Beacon, keine Daemon-Anbindung, keine CLI-Befehle.
   - **Falsche Crate-Schicht**: liegt isoliert in `smart_explorer_gui` statt in `smart_explorer_engine`, sodass weder Daemon noch CLI (`se`) darauf zugreifen können.
2. **Dokumentation und Testregister**:
   - `docs/QUICKSHARE.md` beschreibt den offenen Zustand (noch mit veralteter Skizze „X25519 ECDH“ statt realem NIST P-256 `P256_SHA512`).
   - `docs/TODO.md` führt `Q1` (LAN-Validierung) und `Q2` (UKEY2 + OfflineFrames Transfer).
   - `docs/oberflaechen/share-exec.md:94,154` führt Quick Share als Desktop-Sonderfunktion ohne CLI; `docs/oberflaechen/einstellungen.md` verweist noch nicht auf `quickshare.json`.
   - `docs/tests/register.tsv:4125` enthält nur den einen Test `sanitize_and_pretty`.
3. **Vorhandene Abhängigkeiten (`native/Cargo.toml` / `native/Cargo.lock`)**:
   - Alle Krypto-, Netz- und Plattform-Bausteine sind **bereits in `native/Cargo.lock` vorhanden** — es kommen **null neue Drittanbieter-Crates** und **null neue Lizenzen** (`third-party/rust-crates/THIRD-PARTY-LICENSES.txt`) hinzu, und auf den Build-Runnern wird kein `protoc` benötigt:
     - `ring 0.17.14` (NIST P-256 ECDH via `ring::agreement::ECDH_P256`, Kurvenpunktvalidierung, `ring::constant_time::verify_slices_are_equal`)
     - `aes-09` (`aes 0.9.1`, bereits im Workspace unter `smart_explorer_core` / `russh`) für AES-256-CBC + PKCS#7
     - `sha2 0.10.9` (SHA-256 & SHA-512), `hmac 0.12.1`, `hkdf 0.12.4`, `zeroize 1.9.0`, `getrandom 0.2.17`, `base64 0.22.1`
     - `mdns-sd` (`native/Cargo.toml:256` nennt `0.21.5`, aufgelöst in `native/Cargo.lock:4292–4293` als `0.21.6`), `if-addrs 0.13`, `socket2 0.6`, `tokio 1`, `serde` / `serde_json`
     - Windows: `windows 0.58.0` (Feature-Ergänzung `Devices_Bluetooth_Advertisement`, `Storage_Streams` in `native/Cargo.toml` — keine neuen Crates in `Cargo.lock`)
     - Linux: `zbus 5.16.0` (bereits in `smart_explorer_engine` auf Linux) für BlueZ `org.bluez.LEAdvertisingManager1` / `LEAdvertisement1`
   - **Lockfile-Pflege für `--locked`-CI**: `native/Cargo.lock` wird in `M1` (Aufnahme von `"aes 0.9.1"` in die Workspace-Abhängigkeitsliste von `smart_explorer_engine`) und in `M7` (Entfernen des dann ungenutzten `"mdns-sd"` aus `native/crates/gui/Cargo.toml` und `smart_explorer_gui`) aktualisiert — ausschließlich an den Workspace-Member-Einträgen ohne neue externe Pakete.
   - **Lizenzabgrenzung (geprüft 2026-12-18)**: `Martichou/rquickshare` und `grishka/NearDrop` stehen unter GPL-3.0 (inkompatibel mit Smart Explorers MIT-Lizenz und `third-party/rust-crates/about.toml`). Die Umsetzung erfolgt vollständig als **Clean-Room-MIT-Implementierung** anhand der Apache-2.0-Protokollspezifikationen von `google/nearby` und `google/ukey2` sowie der BSD-lizenzierten Chromium-Fast-Initiation-Spezifikation.
4. **Abgrenzung der Betriebsmodi (explizite Annahmen)**:
   - **Android**: Auf Android bleibt ausschließlich das native Betriebssystem-Quick-Share zuständig; `crates/mobile` und die Kotlin-UI erhalten keine eigenen Quick-Share-JNI-Methoden (Ausnahme gemäß `docs/oberflaechen/INDEX.md:5` mit Begründung in `docs/oberflaechen/quickshare.md`). `smart_explorer_engine` bleibt über `os/android.rs` (No-Op-Stub) auf `aarch64-linux-android` und `x86_64-linux-android` vollständig baufähig.
   - **Sichtbarkeits-/Vertrauensmodell**: QR-Code-Initiierung und Google-Konto-/Kontakt-Zertifikatsabgleich (`visibility_bit = 1`) sind nicht Teil dieses Lieferumfangs. Fremde mDNS-Ankündigungen mit `visibility_bit = 1` werden beim Parsen tolerant verarbeitet/übersprungen, `PairedKeyResultFrame` antwortet stets mit `status = UNABLE`, und jeder eingehende wie ausgehende Transfer wird über die sichtbare 4-stellige UKEY2-PIN bestätigt.

---

## 2. Protokoll- und Architekturdesign (Stufe 1 + vertiefte Recherche + Revision 2)

### 2.1 Exakter Protokollvertrag (verifiziert gegen `google/nearby` & `google/ukey2`, Stand 2026-12-18)

1. **mDNS-Diensttyp, Instanzname & Adressauflösung (`connections/implementation/wifi_lan_service_info.cc`)**:
   - Diensttyp: `_FC9F5ED42C8A._tcp.local.` (erste 6 Bytes von `SHA-256("NearbySharing")` in Hex-Großbuchstaben).
   - Instanzname: Base64url ohne Padding (`URL_SAFE_NO_PAD`) über 10 Bytes (14 ASCII-Zeichen):
     - Byte `0`: `(1 << 5) | 3 = 0x23` (`Version::V1 = 1`, `Pcp::P2pPointToPoint = 3`).
     - Bytes `1..5`: 4-Byte-ASCII-alphanumerische `endpoint_id` (`[0-9A-Za-z]`, per `getrandom`).
     - Bytes `5..8`: `service_id_hash = [0xFC, 0x9F, 0x5E]` (erste 3 Bytes von `SHA-256("NearbySharing")`).
     - Bytes `8..10`: `[0x00, 0x00]` (UWB-Länge 0, Extra-Flags 0).
   - Eigene mDNS-Ankündigung (`os/shared/mdns.rs`): `mdns_sd::ServiceInfo::new(...)` wird zwingend mit `.enable_addr_auto()` konfiguriert, damit A- und AAAA-Records veröffentlicht werden, und erst **nach** erfolgreichem Binden des TCP-Listeners mit dem realen gebundenen Port registriert.
   - Parsing eingehender Dienste:
     - Zerlegung von `fullname` am **ersten** `.` in `(instance, service_suffix)`.
     - Vergleich von `service_suffix` **case-insensitiv** gegen `_fc9f5ed42c8a._tcp.local.` (mit oder ohne abschließenden Punkt).
     - `instance` wird **case-sensitiv** als Base64url (mit oder ohne `=`-Padding) dekodiert; geprüft werden Länge `>= 8`, `version == 1`, `pcp ∈ {1, 2, 3}`, `service_id_hash == [0xFC, 0x9F, 0x5E]` sowie 4 ASCII-Zeichen für `endpoint_id`.
     - Interne Geräteverwaltung erfolgt über die dekodierte 4-Byte-`endpoint_id`; die eigene aktive `endpoint_id` wird herausgefiltert (Self-Filtering).
     - Zieladressen werden als `Vec<SocketAddr>` gespeichert, wobei für `mdns_sd::ScopedIp::V6` die Link-Local-`scope_id` (`SocketAddrV6::new(ip, port, 0, scope_id)`) erhalten bleibt. Loopback-, Unspecified-, Multicast- und unscoped Link-Local-Adressen (`fe80::/10` mit `scope_id == 0`) werden verworfen. Verbindungsaufbau priorisiert IPv4 vor IPv6 mit `3 s` Connect-Timeout je Kandidat.
   - Dual-Stack-TCP-Listener (`os/shared/service.rs`): Bind über `socket2::Socket` (`Domain::IPV6`, `set_only_v6(false)`, `[::]:port`) mit automatischem IPv4-Fallback (`0.0.0.0:port`), falls IPv6 auf dem Host nicht verfügbar ist. `port` ist standardmäßig `0` (ephemerer OS-Port) oder ein konfigurierbarer fester Port `listen_port: Option<u16>` (`1024..=65535`).

2. **mDNS TXT-Record `n` (`sharing/advertisement.cc`)**:
   - Base64url ohne Padding von `EndpointInfo` (max. 131 Bytes):
     - Byte `0`: `(version(3 Bit) << 5) | (visibility_bit(1 Bit) << 4) | (device_type(3 Bit) << 1) | reserved(1 Bit)`.
       - Senden: `version = 0`, `visibility_bit = 0` (sichtbar mit Gerätename), `device_type = 3` (Laptop/Computer), `reserved = 0`.
       - Empfangen: akzeptiert `version ∈ {0, 1}` (`kMaxSupportedAdvertisementParsedVersionNumber = 1`). `visibility_bit == 0` bedeutet Klartext-Gerätename vorhanden; `visibility_bit == 1` bedeutet Kontakte-/versteckter Name (wird ohne Klartextnamen nicht als „Alle“-Ziel gelistet).
       - `device_type`: `0=Unknown, 1=Phone, 2=Tablet, 3=Laptop, 4=Car, 5=Foldable, 6=XR`.
     - Bytes `1..3`: 2 Bytes zufälliger `salt`.
     - Bytes `3..17`: 14 Bytes zufälliger `encrypted_metadata_key`.
     - Falls `visibility_bit == 0`: Byte `17` = `name_len` (`1..=113`, an UTF-8-Zeichengrenze sicher gekürzt, sodass Gesamtlänge `<= 131`), gefolgt von `name_len` UTF-8-Bytes.
     - Nachfolgende optionale TLV-Felder `[type: u8, len: u8, value: [u8; len]]`: Type `1` (QR), `2` (Vendor ID), `3` (Capabilities) und unbekannte TLVs sauber überspringen/parsen, solange `remaining >= 2 + len` (keine Ablehnung gültiger Android-Erweiterungen).

3. **BLE Fast Initiation Beacon (`0xFE2C`, `chromium/.../fast_initiation_advertiser.cc`)**:
   - Service UUID: `0xFE2C` (`0000fe2c-0000-1000-8000-00805f9b34fb`).
   - Service Data (5 Bytes): `[0xFC, 0x12, 0x8E, meta, 0x42]`, wobei:
     - `meta = (0 << 5) | ((fast_init_type & 0x07) << 2)`: `Notify = 0` → `0x00` (aktives Senden / Suche), `Silent = 1` → `0x04` (passives Sichtbarsein).
     - `0x42` = `-(-66)` (Adjusted TX Power).
   - **Windows (`os/windows/ble.rs`)**: WinRT `BluetoothLEAdvertisementPublisher` mit AD Type `0x16` (`[0x2C, 0xFE, 0xFC, 0x12, 0x8E, meta, 0x42]`). `SetUseExtendedAdvertisement(false)` wird best-effort aufgerufen: Fehler (insbesondere `E_NOINTERFACE` vor Windows 10 Build 19041 / `IBluetoothLEAdvertisementPublisher2`) werden ignoriert, ohne BLE abzuschalten.
   - **Linux (`os/linux_os/ble.rs`)**: Asynchrones `zbus::Connection::system().await` (strikt **kein** `zbus::blocking` im Tokio-Kontext, verhindert Tokio-Runtime-in-Runtime-Panic gemäß `docs/TODO.md:119`). Dynamische Adapter-Suche über `org.freedesktop.DBus.ObjectManager::GetManagedObjects()` nach dem ersten eingeschalteten (`Powered == true`) Adapter mit `org.bluez.LEAdvertisingManager1`, Registrierung von `org.bluez.LEAdvertisement1` mit `ServiceUUIDs = ["0000fe2c-0000-1000-8000-00805f9b34fb"]` und `ServiceData` (`a{sv}` mit `Vec<u8>`). Versucht zuerst `Type = "broadcast"` und fällt bei BlueZ-Ablehnung (`org.bluez.Error.Failed`, `NotPermitted`, `InvalidArguments`) automatisch auf `Type = "peripheral"` zurück. Explizites asynchrones `stop().await` ruft `UnregisterAdvertisement` vor dem Schließen der D-Bus-Verbindung auf (kein blockierendes `Drop`).
   - **Moduswechsel & Degradation**: Jeder Wechsel zwischen `Silent (0x04)` und `Notify (0x00)` stoppt und deregistriert stets zuerst die aktive BLE-Instanz, bevor die neue gestartet wird (schützt gegen Erschöpfung von BlueZ `max_ads`). Fehlende/deaktivierte Bluetooth-Hardware oder fehlende D-Bus-Rechte setzen `BleStatus::Unavailable(Grund)` und blockieren niemals mDNS/TCP.

4. **TCP-Framing & Clean-Room-Protobuf-Codec (`core/proto_*.rs`)**:
   - Jede Nachricht auf TCP beginnt mit 4-Byte-Big-Endian-Länge (`u32`), strikt begrenzt auf `1..=5_242_880` Bytes (5 MiB).
   - Eigener, begrenzt-rekursiver (`MAX_DEPTH = 16`) Protobuf-v2-Wire-Codec (`proto_wire.rs`) ohne neue Crates oder `protoc`: unterstützt Wire-Types `0` (Varint), `1` (64-Bit), `2` (Length-Delimited), `5` (32-Bit), lehnt Gruppen (`3`/`4`) und ungültige Wire-Types ab, überspringt unbekannte Felder sauber für Vorwärtskompatibilität.
   - Typsichere Codecs gemäß offizieller `.proto`-Feldnummern:
     - `proto_ukey.rs`: `Ukey2Message`, `Ukey2Alert`, `Ukey2ClientInit`, `CipherCommitment`, `Ukey2ServerInit`, `Ukey2ClientFinished`, `GenericPublicKey`, `EcP256PublicKey`, `SecureMessage`, `Header`, `HeaderAndBody`, `DeviceToDeviceMessage`, `GcmMetadata` (`Type::DEVICE_TO_DEVICE_MESSAGE = 13`, `version = 1`).
     - `proto_offline.rs`: `OfflineFrame` (`Version::V1 = 1`), `V1Frame`, `ConnectionRequestFrame`, `ConnectionResponseFrame`, `PayloadTransferFrame` (`PayloadHeader`, `PayloadChunk`, `ControlMessage`), `KeepAliveFrame`, `DisconnectionFrame`, `BandwidthUpgradeNegotiationFrame`, `OsInfo` (`WINDOWS = 3`, `LINUX = 100`).
     - `proto_sharing.rs`: Quick Share `Frame` (`Version::V1 = 1`), `V1Frame`, `IntroductionFrame`, `FileMetadata`, `TextMetadata`, `WifiCredentialsMetadata`, `ConnectionResponseFrame`, `PairedKeyEncryptionFrame`, `PairedKeyResultFrame` (`OSType::WINDOWS = 4`, `UNKNOWN_OS_TYPE = 0`), `WifiCredentials`.

5. **UKEY2-Handshake & `D2DConnectionContextV1` (`core/ukey2.rs`)**:
   - Ephemeres NIST-P-256-Schlüsselpaar via `ring::agreement::EphemeralPrivateKey::generate(&ECDH_P256, &rng)`.
   - `EcP256PublicKey`-Koordinaten (`x`, `y`):
     - **Senden**: strikt vorzeichenbehaftete Big-Endian-Zweierkomplement-Darstellung (führende `0x00` bis auf mind. 1 Byte entfernen; falls oberstes Bit `>= 0x80` gesetzt, führendes `0x00` voranstellen → max. 33 Bytes; exakt konform zu Java `BigInteger.toByteArray()` in `PublicKeyProtoUtil.java`).
     - **Empfangen**: akzeptiert `1..=32` Bytes (links mit `0x00` auf 32 Bytes aufgefüllt) sowie 33 Bytes mit `bytes[0] == 0x00`; lehnt 0 Bytes, `> 33` Bytes, 33 Bytes mit `bytes[0] != 0x00` sowie ungültige/Off-Curve-Punkte über `ring::agreement::UnparsedPublicKey` ab (sendet `Ukey2Alert::BAD_PUBLIC_KEY` und bricht ab).
   - Handshake-Sequenz & exakte Rohbytes:
     - Initiator erstellt zuerst `raw_msg3 = encode(Ukey2Message(CLIENT_FINISH, pub_key))`, bildet `commitment = SHA-512(raw_msg3)` und sendet `raw_msg1 = encode(Ukey2Message(CLIENT_INIT, version=1, random=32B, [(P256_SHA512, commitment)], next_protocol="AES_256_CBC-HMAC_SHA256"))`.
     - Responder prüft `raw_msg1` (erlaubt mehrere Einträge in `CLIENT_INIT.cipher_commitments` und wählt den `P256_SHA512`-Eintrag aus; sendet passende `Ukey2Alert` bei Fehler) und sendet `raw_msg2 = encode(Ukey2Message(SERVER_INIT, version=1, random=32B, P256_SHA512, pub_key))`.
     - Initiator prüft `raw_msg2` (sendet passende `Ukey2Alert` bei Fehler) und sendet `raw_msg3`.
     - Responder prüft `SHA-512(raw_msg3) == commitment` in **konstanter Zeit** via `ring::constant_time::verify_slices_are_equal`.
     - **Drahtbyte-Invariante**: Sowohl `info = raw_msg1 || raw_msg2` als auch `SHA-512(raw_msg3)` verwenden **ausschließlich** die exakt über TCP gesendeten beziehungsweise empfangenen äußeren `Ukey2Message`-Draht-Rohbytes (keine Re-Serialisierung).
   - Schlüsselableitung (byte-exakt gemäß `Ukey2Handshake.java`, `EnrollmentCryptoOps.java`, `D2DCryptoOps.java`, `CryptoOps.java`):
     1. `ecdh_x = agree_ephemeral(priv, peer_pub)` (32 Bytes Big-Endian X).
     2. `derived_secret = SHA-256(ecdh_x)`.
     3. `info = raw_msg1 || raw_msg2`.
     4. `auth_string = HKDF-SHA256(ikm=derived_secret, salt="UKEY2 v1 auth", info=info, len=32)`.
     5. `pin_code = to_four_digit_string(&auth_string)` (`byte_utils.cc`): Startwerte **`hash: i32 = 0`**, **`mult: i32 = 1`**; über alle 32 Bytes: `hash = (hash + (b as i8 as i32) * mult) % 9973; mult = (mult * 31) % 9973;` Ergebnis `format!("{:04}", hash.unsigned_abs())`.
     6. `next_secret = HKDF-SHA256(ikm=derived_secret, salt="UKEY2 v1 next", info=info, len=32)`.
     7. `d2d_salt = SHA-256("D2D")`.
     8. `d2d_client = HKDF-SHA256(ikm=next_secret, salt=d2d_salt, info="client", len=32)`, `d2d_server = HKDF-SHA256(ikm=next_secret, salt=d2d_salt, info="server", len=32)`.
     9. `smsg_salt = SHA-256("SecureMessage")`.
     10. `client_enc = HKDF-SHA256(d2d_client, smsg_salt, "ENC:2", 32)`, `client_mac = HKDF-SHA256(d2d_client, smsg_salt, "SIG:1", 32)`; `server_enc = HKDF-SHA256(d2d_server, smsg_salt, "ENC:2", 32)`, `server_mac = HKDF-SHA256(d2d_server, smsg_salt, "SIG:1", 32)`.
     11. **Richtungszuordnung**: Initiator (Sender/Client) verschlüsselt & signiert ausgehend mit `(client_enc, client_mac)` und prüft & entschlüsselt eingehend mit `(server_enc, server_mac)`; Responder (Empfänger/Server) arbeitet exakt gespiegelt (`(server_enc, server_mac)` ausgehend, `(client_enc, client_mac)` eingehend).
   - `SecureMessage`-Ver- und Entschlüsselung:
     - **Encrypt-then-MAC**: beim Entschlüsseln zuerst konstante Zeitprüfung der HMAC-SHA256-Signatur über `header_and_body`.
     - **Pflichtprüfungen nach gültigem HMAC**: `Header.encryption_scheme == AES_256_CBC (2)`, `Header.signature_scheme == HMAC_SHA256 (1)`, `associated_data_length == 0`, `iv.len() == 16`, erst dann AES-256-CBC-Entschlüsselung (`aes-09`) und PKCS#7-Unpadding. Danach Prüfung von `GcmMetadata.type == DEVICE_TO_DEVICE_MESSAGE (13)` und `GcmMetadata.version <= 1`.
     - **Sequenznummern (`i32`)**: starten bei `1`, werden vor dem Senden beziehungsweise beim Empfangen strikt per `i32::checked_add(1)` (`1..=i32::MAX`) geprüft; jede Abweichung oder Überlauf beendet die Verbindung sofort.
     - Alle Schlüssel werden in `zeroize::Zeroizing<[u8; 32]>` gehalten.

6. **Quick-Share-Sitzungsautomat (Inbound & Outbound) & `LAST_CHUNK`-Vertrag**:
   - Vor Verschlüsselung (Klartext-`OfflineFrame`):
     - `CONNECTION_REQUEST` (Sender → Empfänger: `endpoint_id`, `endpoint_name`, `endpoint_info`, `mediums=[WIFI_LAN]`, `keep_alive_interval_millis=5000`, `keep_alive_timeout_millis=30000`).
     - UKEY2 (`CLIENT_INIT`, `SERVER_INIT`, `CLIENT_FINISH`).
     - `CONNECTION_RESPONSE` (beide Richtungen im Klartext: `status=0, response=ACCEPT, os_info`; Empfänger akzeptiert `response==ACCEPT` oder Legacy `response==UNKNOWN && status==0`).
   - Nach Verschlüsselung (`SecureMessage` → `DeviceToDeviceMessage` → `OfflineFrame`):
     - **Gleichzeitiger `PairedKey`-Austausch (deadlock-frei)**: Unmittelbar nach `CONNECTION_RESPONSE` senden **beide Seiten sofort** `PairedKeyEncryptionFrame` (`secret_id_hash`: 6 zufällige Bytes, `signed_data`: 72 zufällige Bytes), ohne auf den Eingang der Gegenseite zu warten. Nach Erhalt des fremden `PairedKeyEncryptionFrame` sendet jede Seite `PairedKeyResultFrame` (`status=UNABLE`, `os_type`; bei empfangenem `status=FAIL` Abbruch). Zwischengeschobene `KEEP_ALIVE`-, `BANDWIDTH_UPGRADE_NEGOTIATION`-, `PairedKeyResultFrame`- und `IntroductionFrame`-Rahmen werden zustandsfest verarbeitet.
     - **Nearby-Connections-`LAST_CHUNK`-Zwei-Rahmen-Vertrag (verbindlich)**:
       - **Senden**: Für **jeden** nicht-leeren `PayloadType::BYTES`-Payload (einschließlich aller Quick-Share-Steuerrahmen `PairedKeyEncryptionFrame`, `PairedKeyResultFrame`, `IntroductionFrame`, `ConnectionResponseFrame`, `CancelFrame` sowie Text-/URL-/WLAN-Anhänge) und **jeden** nicht-leeren `PayloadType::FILE`-Payload werden alle datentragenden Chunks (Dateien in `512 KiB`-Blöcken) mit `PacketType::DATA` und **`flags = 0`** gesendet; unmittelbar danach folgt stets ein **separates leeres Abschluss-`PayloadTransferFrame`** mit `offset = total_size`, `body = []`, **`flags = LAST_CHUNK (0x1)`**. Ein 0-Byte-Payload besteht aus genau einem leeren `DATA`-Rahmen mit `offset = 0`, `body = []`, `flags = LAST_CHUNK (0x1)`.
       - **Empfangen (`inbound.rs` & `outbound.rs`)**: `PayloadType::BYTES`-Chunks werden nach `PayloadHeader.id` lückenlos bis `LAST_CHUNK` zusammengesetzt (erlaubt sowohl Googles Zwei-Rahmen-Form `[body, flags=0] + [leer, flags=LAST_CHUNK]` als auch die Ein-Rahmen-Form `[body, flags=LAST_CHUNK]` von Drittimplementierungen, sofern `offset` exakt an `received_len` anschließt und die Gesamtlänge `PayloadHeader.total_size <= 1_048_576` entspricht).
       - **`BYTES`-Routing nach `payload_id`**: Ein vollständig empfangener `BYTES`-Payload wird genau dann als Nutzanhang verarbeitet (`TextMetadata` als UTF-8, `WifiCredentialsMetadata` als `WifiCredentials`-Protobuf), wenn seine `PayloadHeader.id` in der angenommenen `IntroductionFrame` als `TextMetadata.payload_id` oder `WifiCredentialsMetadata.payload_id` registriert wurde; alle übrigen `BYTES`-Payloads werden als Quick-Share-Steuerrahmen (`sharing::nearby::Frame`) dekodiert.
     - `IntroductionFrame` (Sender → Empfänger): Dateien (`FileMetadata` inkl. `parent_folder`, MIME-Typ, `FileMetadata::Type`), Text/URL (`TextMetadata`), WLAN-Zugangsdaten (`WifiCredentialsMetadata`).
     - Empfänger prüft Anhänge (lehnt leere oder ausschließlich nicht unterstützte Typen wie `AppMetadata`/`StreamMetadata` mit `UNSUPPORTED_ATTACHMENT_TYPE` ab; summiert `declared_size` mit `u64::checked_add`), prüft freien Speicherplatz wenn ermittelbar (`NOT_ENOUGH_SPACE`), meldet Angebot (`IncomingOffer`) inkl. **4-stelliger PIN** an UI/CLI + Desktop-Benachrichtigung (`notify_desktop::notify_access`) und wartet bis zu 60 s unter laufender `KEEP_ALIVE`-Behandlung auf ausdrückliche Nutzerentscheidung (`Accept` / `Reject` / `Cancel` / Timeout → `TIMED_OUT`).
     - Nach dem letzten Chunk wartet der Sender bis zu 10 s auf `DISCONNECTION` oder EOF des Empfängers, bevor er selbst trennt.
     - Kontrollrahmen in jedem Zustand nach UKEY2:
       - `KEEP_ALIVE`: eingehende Pings (`ack == false`) sofort mit `KEEP_ALIVE { ack: true, seq_num }` beantworten; aktive Wartephasen senden alle 10 s einen KeepAlive.
       - `BANDWIDTH_UPGRADE_NEGOTIATION`: eingehende `UPGRADE_PATH_AVAILABLE` sauber mit `UPGRADE_FAILURE` ablehnen (Transfer bleibt auf Wi-Fi LAN TCP).
       - `PAYLOAD_TRANSFER` (`CONTROL`: `PAYLOAD_CANCELED` / `PAYLOAD_ERROR`) und Quick-Share-`CANCEL`: Transfer sofort abbrechen, `.part`-Dateien löschen, Status klar melden.
       - `DISCONNECTION`: falls `request_safe_to_disconnect == true`, mit `DISCONNECTION { ack_safe_to_disconnect: true }` antworten und schließen.

### 2.2 Sicherheit, Quarantäne, Firewall & Edge Cases
- **Keine automatische Annahme fremder Transfers**: jeder eingehende Transfer verlangt explizite Nutzerbestätigung (`Accept`/`Reject`) samt 4-stelliger PIN.
- **Keine automatische Ausführung oder unsichere URL-Öffnung**:
  - Empfangene URLs, Texte und WLAN-Zugangsdaten werden nie automatisch geöffnet oder aktiviert.
  - Die Aktion „Öffnen“ für empfangene URLs wird ausschließlich nach strenger Schema-Prüfung für `http://` und `https://` (case-insensitiv, nicht-leerer Host, frei von Steuerzeichen/Zeilenumbrüchen/Whitespace) angeboten — niemals für `file://`, `ms-*:` oder UNC-Pfade (`\\server\...`).
  - `WifiCredentials`-Passwörter werden niemals in Logs oder Desktop-Benachrichtigungen ausgegeben; in der GUI erscheinen sie verdeckt mit expliziter Kopier-/Anzeige-Aktion.
- **Strikte `IntroductionFrame`-Bindung & `int64`-Prüfung (`core/inbound.rs`)**:
  - Nach Nutzer-`Accept` stammen Ziel-Dateiname (`FileMetadata.name` als einzelnes Blattsegment **ohne** Pfadsplitting), Unterordner (`parent_folder`, zerlegt an `/` und `\`), Typ und `declared_size` ausschließlich aus der bestätigten `IntroductionFrame` je `payload_id`.
  - `PayloadHeader.file_name` und `PayloadHeader.parent_folder` werden ignoriert; unbekannte `payload_id`-Werte, negative `i64`-Größen/Offsets sowie Summenüberläufe (`u64::checked_add`) führen zum sofortigen Transferabbruch.
- **Pfad- & Dateinamen-Quarantäne (`core/quarantine.rs`, `os/shared/staging.rs`, `os/{windows,linux_os}/platform.rs`)**:
  - Sanitisierung jedes Blatt-Dateinamens und jedes `parent_folder`-Segments:
    - Entfernt Unicode-BiDi-Overrides (`U+200E`, `U+200F`, `U+202A..=U+202E`, `U+2066..=U+2069`) sowie C0-/C1-Steuerzeichen (`U+0000..=U+001F`, `U+007F`, `U+0080..=U+009F`).
    - Ersetzt `/`, `\`, `<>:"|?*`; trimmt führende und nachgestellte Punkte und Leerzeichen; lehnt `.`, `..`, Laufwerkspräfixe und Verschachtelungstiefen `> 16` Ebenen ab.
    - Prüft reservierte Windows-Gerätenamen auf den Stamm vor dem **ersten** Punkt (z. B. `NUL.tar.gz` → `_NUL.tar.gz`): `CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `COM¹`, `COM²`, `COM³`, `LPT1..9`, `LPT¹`, `LPT²`, `LPT³`.
    - UTF-8-sichere, endungserhaltende Kürzung auf maximal `200` Bytes, gefolgt von erneutem Trimmen nachgestellter Punkte/Leerzeichen und erneuter Gerätenamen-Prüfung; leeres Ergebnis fällt auf `"attachment"` zurück.
  - Exklusive Staging-Dateien (`.se-qs-<transfer_id>-<payload_id>.part` mit `create_new(true)`), strikte Byte-Längenprüfung je Datei (`offset == written`, `written + len <= declared_size`, bei `LAST_CHUNK` muss `written == declared_size`).
  - **Reparse-Point-/Symlink-Prüfung (`AGENTS.md:174`)**: Nutzt `crate::local_access::metadata_is_link_like(path, &meta)` auf Windows und Linux — weist weiterleitende Links (Unix-Symlinks, Windows-Symlinks `IO_REPARSE_TAG_SYMLINK` und Junctions `IO_REPARSE_TAG_MOUNT_POINT` via `NAME_SURROGATE`) ab, lässt jedoch Windows-11-OneDrive-/Cloud-Daten-Reparse-Points (`IO_REPARSE_TAG_CLOUD_*`, `WOF`, `DEDUP`) für Zielordner wie `Downloads` regulär zu.
  - **Atomare, nicht-überschreibende Promotion (`AGENTS.md:215`, kein überschreibendes `std::fs::rename`)**:
    - `os/windows/platform.rs`: schreibt Mark-of-the-Web (`:Zone.Identifier` mit `[ZoneTransfer]\r\nZoneId=3\r\n`) best-effort **vor** der Umbenennung direkt auf die `.part`-Datei und promoviert mit `MoveFileExW` (`flags = MOVEFILE_WRITE_THROUGH`, **ohne** `MOVEFILE_REPLACE_EXISTING`).
    - `os/linux_os/platform.rs`: promoviert über den rohen Kernel-Syscall `libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, src, libc::AT_FDCWD, dst, libc::RENAME_NOREPLACE)` (kompatibel mit glibc **und** `x86_64-unknown-linux-musl`, analog `daemon/os/linux_os/platform.rs:106` und `copy/os/linux_publish.rs:59`) mit `std::fs::hard_link` + `remove_file`-Fallback bei `ENOSYS`/`EINVAL`/`EOPNOTSUPP`.
    - Bei `AlreadyExists` kollisionsfreie Suffix-Schleife (`datei.txt` → `datei (1).txt` → …, begrenzt mit Zufalls-Fallback).
  - Vollständiges Aufräumen aller `.part`-Dateien bei Abbruch, Fehler, Timeout oder Drop.
- **Senden-Schutzregeln (`core/outbound.rs`, `shell_commands.rs`)**:
  - Rekursiver Ordner-Walk überspringt weiterleitende Links (`crate::local_access::metadata_is_link_like`) und meldet ausgelassene Links im Transferhinweis.
  - Leere Quellordner (`0` reguläre, nicht-verlinkte Dateien) werden **vor** Verbindungsaufbau deterministisch mit klarer Meldung abgewiesen.
  - Schrumpft oder verändert sich eine Quelldatei während des Streamings gegenüber `declared_size`, bricht der Sender sofort sauber mit `PAYLOAD_CANCELED` ab.
  - Explorer-Aktion „Über Quick Share senden…“ (`shell_commands.rs`) ist strikt an `selected && self.remote.is_none()` gebunden, sodass Remote-Tab-Pfade niemals als lokale Host-Dateien gelesen werden.
- **Firewall-Abdeckung & konfigurierbarer TCP-Port (`listen_port`)**:
  - **Windows** (`share/os/shared/firewall_windows_plan.rs:16,27,68`): Bestehende Smart-Explorer-Regeln erlauben eingehendes **TCP und UDP** programmbasiert für **`se.exe` und `Smart Explorer.exe`** in allen Profilen (`Any`) — dynamischer Port `0` und mDNS `5353/udp` sind damit vollständig abgedeckt.
  - **Linux** (`share/os/shared/firewall_linux_plan.rs:46–50`): Bestehende Regeln öffnen portbasiert ausschließlich `5353/udp` (mDNS). Ein ephemerer TCP-Port `0` wird durch aktive Host-Firewalls (`ufw`, `firewalld`, `nftables`, `iptables`) blockiert.
  - **Lösung**: `quickshare.json` erhält `listen_port: Option<u16>` (`None` = OS-Port `0`, `Some(port)` = fester Port `1024..=65535`, einstellbar über GUI und `se quickshare config --port <PORT|auto>`). `status` und GUI zeigen stets den real gebundenen `bound_port: Option<u16>` sowie einen betriebssystemgenauen Firewall-Hinweis (Windows: Hinweis auf Smart-Explorer-Peer-Firewall; Linux: Hinweis auf festen `--port` bei aktiver Host-Firewall).
- **DoS-, `MAX_IPC_LINE`- & Zero-Idle-Schranken**:
  - Max. 8 gleichzeitige eingehende Verbindungen, max. 8 offene unbestätigte Angebote, max. 1000 Dateien je Transfer, max. 5 MiB je TCP-Frame, max. 1 MiB je `BYTES`-Payload, Handshake-Timeout 15 s, Einwilligungs-Timeout 60 s, Transfer-Leerlauf-Timeout 30 s, Verlaufs-Ringpuffer max. 50 Einträge.
  - **`MAX_IPC_LINE`-Schutz (`daemon/os/shared/line.rs:7` = `2 MiB`)**: Inline-Textvorschauen im IPC-Snapshot sind strikt auf `<= 4 KiB` (UTF-8-Zeichengrenze) je Eintrag begrenzt. Empfangene `TextMetadata`-Payloads `> 4 KiB` werden automatisch kollisionsfrei als `.txt`-Datei im Quick-Share-Download-Ordner gespeichert (Snapshot trägt Speicherpfad + 4-KiB-Vorschau).
  - **Zero-Idle & Lease-basierte Gerätesuche**: Bei `visibility = Off` und ohne aktive Client-Leases laufen weder TCP-Listener noch mDNS noch BLE. Gerätesuche wird über Client-Leases (`client_id`, TTL `25 s`, Erneuerung durch GUI/CLI, explizites `ReleaseDiscovery(client_id)` beim Schließen/Beenden) verwaltet — abgestürzte Clients halten Zero-Idle niemals dauerhaft offen.
  - **Ablauf von `Visibility::Temporary`**: Wird als absolute Unix-Ablaufzeit (`temporary_until_unix: Option<u64>`) in `quickshare.json` persistiert. Bei Ablauf, `SetVisibility(Off)` oder Lease-Ende werden neue Werbung/Suche gestoppt, **laufende Transfers und offene `IncomingOffer`s werden jedoch ungestört fertiggestellt**.
  - **GUI-Test- & Copy-Task-Schutz**: `QuickShareUiState::new(background)` richtet sich analog `DriveState::new(background)` (`init.rs:283`) nach `background`, sodass weder `App::new_for_gui_task()` (`SMART_EXPLORER_GUI_TASK=1`) noch `App::new_for_copy_task()` (`background = false`) Daemon-IPC, mDNS oder BLE starten.

### 2.3 Crate-Schichten, Datei-Aufteilung (`< 500` Zeilen) & CLI-Spezifikation

1. **Engine (`native/crates/engine/src/quickshare/`)**:
   - Gesamte Protokoll-, Krypto-, Quarantäne-, mDNS-, BLE-, TCP- und Service-Schicht. Ersetzt `native/crates/gui/src/quickshare/` (in `crates/gui/src/lib.rs` über `pub use smart_explorer_engine::*;` als `crate::quickshare` sichtbar). Alle neuen/geänderten Dateien `< 500` Zeilen und `< 50 KiB`, strikte Trennung `core/` (plattformunabhängig, keine OS-Imports/`#[cfg(windows|unix|target_os)]`) vs. `os/{shared,windows,linux_os,android}`.
2. **Daemon & IPC (`native/crates/engine/src/daemon/os/shared/`)**:
   - Neue Module: `quickshare_modules.rs`, `ipc_protocol_quickshare.rs`, `quickshare_ipc.rs`, `quickshare_ipc_client.rs`, `ipc_host_quickshare.rs`, `ipc_host_defaults.rs`, `ipc_host_service_tests.rs`.
   - **Geplante Auslagerungen für das `< 500 Zeilen`-Gate**:
     - `ipc_host.rs` (499 Zeilen) → `load_share_server`, `default_device_name`, `default_home` (Zeilen 443–499) nach `ipc_host_defaults.rs`; Quick-Share-Host-Methoden nach `ipc_host_quickshare.rs`.
     - `ipc_host_service.rs` (498 Zeilen) → `#[cfg(test)]` (Zeilen 332–498) nach `ipc_host_service_tests.rs`; `NOT_INPUTS` um `"quickshare.json"` erweitern.
     - `daemon/mod.rs` (483 Zeilen) → Bündelung über `os/shared/quickshare_modules.rs`.
   - **Unabhängigkeit von Iroh-Share & `--drive-restore`**:
     - Quick-Share-Tick in `ShareHost` läuft unabhängig von `ShareIdentity` und `share_server.txt` (auch wenn Iroh-Share unkonfiguriert ist).
     - `run_start_reason.rs` wertet sowohl `req.promotes_daemon()` (`Status` = `false`, zustandsändernde Quick-Share-Befehle = `true`) als auch eine aktive Sichtbarkeit in `quickshare.json` (`Everyone` oder unverfallenes `Temporary`) aus, sodass auch ein `--drive-restore`-Daemon Quick Share startet, wenn es sichtbar konfiguriert ist.
     - Auf Android (`live::is_embedded()`) bleibt der Quick-Share-Host ein strikter No-Op.
3. **Desktop-GUI (`native/crates/gui/src/app/core/`)**:
   - Neue/aktualisierte Module: `quickshare_modules.rs`, `quickshare_state.rs`, `quickshare_ui.rs`, `quickshare_send_dialog.rs`, `share_window_ui.rs`, `frame_layout.rs`, `frame_update.rs`, `shell_commands.rs`, `state.rs`, `init.rs`, `gui/src/app/mod.rs`, `gui/src/lib.rs`.
   - **Geplante `< 500 Zeilen`-Einhaltung**:
     - `state.rs` (500 → 498 Zeilen) und `init.rs` (499 → 497 Zeilen): Ersetzen der 3 Alt-Felder (`quickshare`, `qs_devices`, `quickshare_error`) durch genau 1 Feld `quickshare: super::quickshare_state::QuickShareUiState`.
     - `gui/src/app/mod.rs` (484 Zeilen): Bündelung der drei Quick-Share-Dateien über `core/quickshare_modules.rs`.
   - **Layout, Off-Thread-Polling & Repaint**:
     - `frame_layout.rs` (`update_layout`) zeichnet das globale Einwilligungs-Banner/Modal (auch bei geschlossenen Einstellungen) und `quickshare_send_dialog.rs` — damit rendert beides sowohl im Produkt als auch im GUI-Harness (`gui_design_task_ui.rs` `Harness::frame`).
     - `quickshare_state.rs` pollt Daemon-Snapshots off-thread über einen Kanal (nie blockierend im egui-Frame-Loop).
     - `frame_update.rs` plant einen ruhigen Repaint (`750 ms`) ein, solange Quick Share sichtbar, in der Gerätesuche, mit offenen Angeboten oder aktiven Transfers ist.
     - `quickshare_send_dialog.rs` bietet Versand von Dateien/Ordnern **und** Text/URL sowie eine prominente Live-Anzeige der 4-stelligen Sender-PIN während `WaitingForAccept`.
4. **CLI (`se quickshare`, Alias `qs`) & MCP (`native/crates/cli/src/cli/`)**:
   - **Geplante `< 500 Zeilen`-Auslagerung**: `cli/src/cli/mod.rs` (541 Zeilen) lagert `PathArg`, `LsArgs`, `CopyArgs`, `MoveArgs`, `RemoveArgs`, `SearchArgs`, `LicensesArgs` (Zeilen 262–404) nach `cli/src/cli/ops_args.rs` aus; `CLI_HELP` wird um `quickshare` ergänzt.
   - **Exakte Unterbefehle, Flags & Exit-Codes (`quickshare.rs`, `quickshare_output.rs`)**:
     - Exit-Codes: `0` Erfolg, `1` Laufzeit-/Protokoll-/Transferfehler, `2` Aufruf-/Validierungsfehler, `3` vom Gegenüber abgelehnt (`Rejected`), abgebrochen (`Cancelled`) oder Zeitüberschreitung (`TimedOut`).
     - `se quickshare status [--json]`: zeigt Zustand, Sichtbarkeit, Ablaufzeit, Gerätename, Download-Ordner, gebundenen TCP-Port, BLE-Status, Firewall-Hinweis, Anzahl gefundener Geräte/Angebote/Transfers (nutzt `quickshare_status_peek()`, startet keinen Daemon).
     - `se quickshare visibility <off|everyone|temporary> [--minutes <1..=1440>, Standard 10] [--json]`: ändert Sichtbarkeit (und startet bei Bedarf den Daemon).
     - `se quickshare devices [--timeout <SECS>, Standard 5] [--json]`: erwirbt Discovery-Lease, wartet bis Ablauf/Fund, gibt Lease sauber frei und listet erkannte Geräte (`endpoint_id`, Name, Gerätetyp, Adressen).
     - `se quickshare send <TARGET> (<PATH>... | --text <TEXT> | --url <URL>) [--title <TITEL>] [--timeout <SECS>, Standard 60] [--no-wait] [--json]`: `<TARGET>` ist `endpoint_id` oder eindeutiger Gerätename; Dateipfade, `--text` und `--url` sind wechselseitig exklusiv. Im blockierenden Standardmodus wird die 4-stellige Sender-PIN sofort nach UKEY2 auf `stderr` ausgegeben (auch bei `--json`, damit `stdout` reines JSON bleibt); `Strg+C` (`ctrlc`) sendet `Cancel` an den Daemon; `--no-wait` gibt `transfer_id` sofort zurück.
     - `se quickshare offers [--json]`: listet offene eingehende Angebote inkl. `offer_id`, Absender, 4-stelliger PIN, Dateiliste/Gesamtgröße/Typen (nutzt `quickshare_status_peek()`).
     - `se quickshare accept <OFFER_ID> [--dir <ORDNER>] [--wait] [--json]`: nimmt Angebot an (optional zielordnerspezifisch innerhalb berechtigter lokaler Ordner, optional bis Transferende warten).
     - `se quickshare reject <OFFER_ID> [--json]`: lehnt eingehendes Angebot ab.
     - `se quickshare cancel <TRANSFER_ID> [--json]`: bricht laufenden ein- oder ausgehenden Transfer ab.
     - `se quickshare transfers [--all] [--json]`: zeigt aktive Transfers (mit `--all` inkl. Ringpuffer-Verlauf, nutzt `quickshare_status_peek()`).
     - `se quickshare config [--device-name <NAME>] [--download-dir <ORDNER>] [--port <PORT|auto>] [--ble <on|off>] [--json]`: liest oder aktualisiert `quickshare.json` (ohne Flags: Anzeige; `--port auto` setzt `listen_port = None`, `--port 1024..=65535` setzt festen Port).
   - **Shell-Vervollständigung & MCP (`mcp/catalog.rs`)**:
     - Etwaige dynamische Vervollständigungskandidaten (Offer-IDs / bekannte Geräte-IDs) rufen ausschließlich `quickshare_status_peek()` auf, damit `<Tab>` niemals den Daemon startet.
     - `ALL_TOOL_NAMES` bleibt unverändert; `mcp/catalog.rs` ergänzt `INSTRUCTIONS` um die Zustimmungsregel für `se quickshare visibility` und `se quickshare accept` sowie knappe `se quickshare`-Beispiele im `se`-Tool.

---

## 3. Detaillierter Meilensteinplan (Stufe 2)

| Nr. | Meilenstein | Betroffene Dateien / Module | Abhängigkeiten | Akzeptanzsignal (geprüft in der einen Remote-Task-Suite) |
|---|---|---|---|---|
| M1 | **Domänentypen, Einstellungen, Protobuf-Wire-Codec & Cargo-Lock-Pflege** | `native/Cargo.toml` (`windows` Features `Devices_Bluetooth_Advertisement`, `Storage_Streams`), `native/crates/engine/Cargo.toml` (`aes-09.workspace = true`), `native/Cargo.lock` (`"aes 0.9.1"` unter `smart_explorer_engine`), `engine/src/lib.rs`, `engine/src/quickshare/{mod.rs,core/{types.rs,settings.rs,proto_wire.rs,proto_ukey.rs,proto_offline.rs,proto_sharing.rs}}` | — | Roundtrip- und Golden-Wire-Tests aller 5 Protobuf-Familien (`Ukey2`, `SecureMessage`, `DeviceToDeviceMessage`/`GcmMetadata`, `OfflineFrame`, Quick Share `Frame`), DoS-Grenzen (Tiefe, Länge, ungültige Wire-Types), atomares Laden/Speichern von `quickshare.json` inkl. `listen_port` und `temporary_until_unix` (strikt in `TempDir`) |
| M2 | **mDNS-Codierung (`EndpointInfo` + Service-Name) & BLE-Fast-Initiation-Payload** | `engine/src/quickshare/core/endpoint_info.rs` | M1 | Exakte Base64url-Encodierung/Decodierung von `WifiLanServiceInfo` (`0x23`, 4-Byte-ID, `FC9F5E`), case-insensitives Service-Suffix + case-sensitiver Instanzname, `EndpointInfo` v0/v1, Gerätetypen `0..=6`, TLV-Überspringen/QR-TLV, UTF-8-Kürzung `<= 131 B`, BLE-`0xFE2C`-Payloads (`Notify`/`Silent`) |
| M3 | **UKEY2-Handshake & `D2DConnectionContextV1`-Krypto** | `engine/src/quickshare/core/ukey2.rs` | M1 | Vollständiger Initiator↔Responder-Handshake mit unveränderten äußeren Drahtbytes (`raw_msg1 \|\| raw_msg2`, `SHA-512(raw_msg3)`), Multi-Commitment-Auswahl (`P256_SHA512`), 4-stellige PIN-Prüfvektoren gegen Google `byte_utils::ToFourDigitString` (`hash=0, mult=1`, negative `i8`-Bytes & führende Nullen), 2er-Komplement-P-256-Koordinaten (31/32/33 B), NIST AES-256-CBC+PKCS#7-Vektor, 4-Schlüssel-Richtungsprüfung, Ablehnung manipulierter Commitments/HMACs/Header-Schemes/`associated_data_length != 0`/`GcmMetadata.type != 13`/`i32`-Sequenznummern/Off-Curve-Punkte |
| M4 | **Quarantäne-Pfadschutz, atomare Promotion & Inbound-/Outbound-Protokollmaschinen** | `engine/src/quickshare/core/{quarantine.rs,inbound.rs,outbound.rs}`, `engine/src/quickshare/os/shared/{framing.rs,staging.rs}`, `engine/src/quickshare/os/{windows/platform.rs,linux_os/platform.rs}` | M1, M2, M3 | Sanitisierung aller Traversal-/BiDi-/C1-/Erster-Punkt-Gerätenamen (`NUL.tar.gz`, `COM¹`–`LPT³`)/Nach-Kürzungs-Fälle & URL-Whitelist (`http`/`https`); atomare nicht-überschreibende Promotion (`MoveFileExW` ohne Replace + MotW auf `.part` vor Rename / Linux `SYS_renameat2` + `hard_link`-Fallback); `local_access::metadata_is_link_like` (Cloud-Reparse erlaubt, Links blockiert); Loopback-TCP-E2E-Tests für 1 Datei, mehrere Dateien, 0-Byte-Datei, Unterordner (`parent_folder`), Text (<= 4 KiB & > 4 KiB Auto-Save), URL, WLAN-Zugangsdaten, Zwei-Rahmen-`LAST_CHUNK` & Ein-Rahmen-`LAST_CHUNK`, `BYTES`-`payload_id`-Routing, Ignorieren gefälschter `PayloadHeader`-Dateinamen & negativer `i64`-Größen, simultaner `PairedKey`-Austausch mit Interleaving, `REJECT`, `NOT_ENOUGH_SPACE`, `UNSUPPORTED_ATTACHMENT_TYPE`, `CANCEL` + `.part`-Löschung, leere Quellordner & geschrumpfte Quelldateien, `KEEP_ALIVE`, `BANDWIDTH_UPGRADE_NEGOTIATION` (`UPGRADE_FAILURE`), Verbindungslimit |
| M5 | **Plattform-Adapter (Dual-Stack-TCP, mDNS, BLE Windows/Linux, Android-Stub) & Async-QuickShareService** | `engine/src/quickshare/os/{shared/{mdns.rs,ble.rs,service.rs},windows/{mod.rs,ble.rs},linux_os/{mod.rs,ble.rs},android.rs}` | M2, M4 | Dual-Stack-`socket2`-Listener (ephemerer Port `0` und fester `listen_port`) vor mDNS-Registrierung, `.enable_addr_auto()`, Self-Filtering, `Vec<SocketAddr>` mit IPv6-`scope_id` & IPv4-Priorität, async `zbus` BlueZ mit `broadcast`→`peripheral`-Fallback & async `stop().await`, Windows-WinRT-Versionsschutz, Moduswechsel mit vorherigem Stopp, Client-Lease-Ablauf (TTL 25 s), `Temporary`-Ablauf ohne Abbruch laufender Transfers/Angebote, `notify_desktop::notify_access` ohne WLAN-Passwort |
| M6 | **Daemon-Integration, `<500`-Auslagerungen & Authentifizierte IPC** | Neu: `daemon/os/shared/{quickshare_modules.rs,ipc_protocol_quickshare.rs,quickshare_ipc.rs,quickshare_ipc_client.rs,ipc_host_quickshare.rs,ipc_host_defaults.rs,ipc_host_service_tests.rs}`; angepasst: `daemon/{mod.rs,os/shared/{ipc.rs,ipc_protocol.rs,ipc_host.rs,ipc_host_service.rs,run_start_reason.rs,run_loop_stop.rs}}` | M5 | IPC-Roundtrip-Tests (alle Kommandos + `<= 4 KiB` Vorschau-Cap unter `MAX_IPC_LINE`), `promotes_daemon()`-Vertrag (`Status` = `false`), `quickshare_status_peek()` startet keinen Worker, Quick-Share-Tick läuft ohne Iroh-`ShareIdentity`, `--drive-restore` startet Quick Share bei aktiver `quickshare.json`-Sichtbarkeit, Android `live::is_embedded()` bleibt No-Op, `shutdown_quickshare()` räumt sauber auf, alle bearbeiteten Dateien `< 500` Zeilen |
| M7 | **Desktop-GUI, Layout/Banner, Senden-Dialog, Explorer-Anbindung & Alt-Stub entfernen** | Entfernen `gui/src/quickshare/` & ungenutztes `mdns-sd` in `gui/Cargo.toml` + `native/Cargo.lock`; neu: `gui/src/app/core/{quickshare_modules.rs,quickshare_state.rs,quickshare_send_dialog.rs}`; angepasst: `gui/src/lib.rs`, `gui/src/app/{mod.rs,core/{state.rs,init.rs,frame_layout.rs,frame_update.rs,shell_commands.rs,share_window_ui.rs,quickshare_ui.rs}}`, `docs/tests/register.tsv` (Zeile `sanitize_and_pretty` entfernen) | M6 | Behebung des `!self.show_share`-Defekts; `QuickShareUiState::new(background)` schützt `new_for_gui_task()` und `new_for_copy_task()`; Off-Thread-Polling & 750-ms-Repaint bei Aktivität; „Über Quick Share senden…“ nur bei `selected && self.remote.is_none()`; Senden-Dialog unterstützt Dateien/Ordner + Text/URL + Sender-PIN; `Harness::frame` (`SMART_EXPLORER_GUI_TASK=1`) rendert Einstellungen, globales Einwilligungs-Banner/Modal, Senden-Dialog, WLAN-Passwort-Maskierung & Firewall-Hinweis ohne Daemon-Start; bestehende `gui_design_task_*` und `batches_settings_task_*` bleiben grün |
| M8 | **CLI (`se quickshare`), `<500`-Auslagerung, Completions & MCP-Katalog** | Neu: `cli/src/cli/{ops_args.rs,quickshare.rs,quickshare_output.rs}`; angepasst: `cli/src/cli/{mod.rs,completions.rs,mcp/catalog.rs}` | M6 | CLI-Parsing-, Text-, `--json`- und Exit-Code-Tests (`0`/`1`/`2`/`3`) für alle 10 Unterbefehle inkl. `--text`/`--url`/`--no-wait`/`--port`, Sender-PIN auf `stderr`, peek-only Shell-Completions, aktualisierte `CLI_HELP` & `mcp/catalog.rs` (`INSTRUCTIONS` + Beispiele, `ALL_TOOL_NAMES` unverändert), `cli/src/cli/mod.rs` `< 500` Zeilen |
| M9 | **Dokumentation, Testregister, Graphify & Remote-CI-Task-Suite** | `docs/QUICKSHARE.md`, `docs/TODO.md`, `docs/ARCHITEKTUR.md`, `docs/oberflaechen/{INDEX.md,share-exec.md,einstellungen.md,quickshare.md}` (inkl. Kostenklassen `C0`–`C4` & Android-Ausnahme), `README.md`, `docs/tests/register.tsv`, `native/test-quickshare-task.py`, `.github/workflows/quickshare-task.yml`, `native/tests/quickshare_task.rs`, root `graphify-out/` | M1–M8 | `native/test-register.py` grün; Dateigrößen-Guard (`< 500` Zeilen, `< 50 KiB`) und `core/`-Plattformunabhängigkeits-Guard grün; Umgebungstests mit `#[ignore = "<Bedarf>; Suite quickshare-task"]`, alle übrigen Tests strikt in `TempDir`; `.github/workflows/quickshare-task.yml` auf `ubuntu-24.04` und `windows-2025` grün (inkrementell nur betroffene Crates & Regressionstests, kein Voll-Release-/Cross-Matrix-Build) |
| M10 | **Carbon-Gegenprüfung der Umsetzung & Reguläres Remote-Release** | Derselbe Carbon-Gegenagent (`6c7da391-bf82-4e47-864f-ba75a375584e`, High); `.github/workflows/release.yml` | M9 | Explizite Abnahme durch denselben Carbon-Agenten (Regressionsfreiheit, Plantreue, begründete Abweichungen ohne Funktionsverlust); erfolgreicher Lauf von `.github/workflows/release.yml` (`dry_run=false`) mit allen 28 verifizierten Assets und `releases/latest/download/version.txt` |

---

## 4. Verträglichkeits- und Regressionszusagen

1. **Bestehender Smart-Explorer-Share (Iroh/QUIC Direct & Rooms)** bleibt vollständig unverändert (eigener Daemon-Zustand, `quickshare.json` in `NOT_INPUTS`, keine Änderung an Share-Profilen, Identitäten, Grants, Relays oder bestehenden Share-Firewall-Regeln).
2. **Bestehende GUI-Tests (`gui_design_task_*`, `batches_settings_task_*`, Copy-Task-Tests)**: Tab-Nummern (`TAB_NETWORK = 4`), `SettingsPage::Connections`, `App::new_for_gui_task()` und `App::new_for_copy_task()` behalten ihre Verträge ohne unerwartete Hintergrundprozesse.
3. **Bestehende CLI-/MCP-Verträge**: kein bestehender `se`-Befehl, kein MCP-Toolname (`ALL_TOOL_NAMES`) und keine bestehende IPC-Antwort wird inkompatibel geändert (`ShareWorkerSnapshot` bleibt unberührt; Quick Share erhält eigene `IpcRequest::QuickShare` / `IpcResponse::QuickShare`-Arme).
4. **Ausgelieferte Release-Targets (alle 6 Builds im Release-Workflow, 5 Workspace-Lizenz-Targets)**:
   - Die 5 Workspace-/Lizenz-Targets gemäß `third-party/rust-crates/about.toml`: `x86_64-pc-windows-gnu`, `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-linux-android`, `x86_64-linux-android`.
   - Zusätzlich das statische Linux-CLI-/Updater-Target `x86_64-unknown-linux-musl` aus `native/publish-linux-feed-wsl.sh:498–503` und `.github/workflows/release.yml:235–269` (`--bin se`, `--bin smart_explorer_updater`, `--bin se-mcp-launcher`, weshalb `os/linux_os/platform.rs` `libc::syscall(libc::SYS_renameat2, ...)` nutzt).
   - Alle Targets bauen mit null neuen Drittanbieter-Crates in `native/Cargo.lock` und ohne neue C-Toolchains oder `protoc`.
5. **Ehrliche Abgrenzung physischer Gerätetests**: Ein physischer LAN-/BLE-Test mit einem realen Android-Telefon läuft nicht auf GitHub-Runnern und wird in `docs/QUICKSHARE.md` und `docs/TODO.md` transparent als offen auf Hardware dokumentiert, blockiert aber gemäß `AGENTS.md` nicht das Release.
