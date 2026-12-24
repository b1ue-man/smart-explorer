# V2-1 · Unabhängige Quelltext-Verifikation von R2-1 (Share, Quick Share, Net und Share-Server)

Prüfer: V2-1 Share, QuickShare & Server Verifier (Neon) · Stand: 2026-12-24 · Git-Stand: `45209f42` (Basis `v0.5.231`)
Geprüfter Erstbericht: `docs/plaene/2026-12-24-vollreview/befunde/R2-1-share-net-server-astra.md` (24 Befunde: `R2-1-001` bis `R2-1-024`)
Prüfmaßstab: `docs/plaene/2026-12-24-vollreview/review-parameter.md` (Parameter `P1`–`P5` und `P8`) sowie `docs/ARCHITEKTUR.md`, `docs/TODO.md`, `docs/SHARE_SERVER.md`, `vendor/SMART_EXPLORER_ROUTE_POLICY.md` und `vendor/SMART_EXPLORER_QUIC_PROFILES.md`.

**Prüfmethode und Abgrenzung.** Statische, reine Lese-Verifikation am realen Quelltext im zugewiesenen Lesebereich (`native/crates/engine/src/share/`, `native/crates/engine/src/quickshare/`, `native/crates/engine/src/net/`, `share-server/src/`) einschließlich gezielter Aufrufer-Gegenproben in `native/crates/engine/src/daemon/` und `native/crates/cli/src/`. Es wurden keine Builds, keine Tests, keine Code-Änderungen und keine Git-Schreiboperationen ausgeführt. Unbekannt aus dieser statischen Prüfung bleiben das reale Laufzeitverhalten auf Zielhardware (einschließlich der offenen Hardwareprüfungen `21f` für LAN-Uplink und `Q1` für Quick Share LAN+BLE) sowie mögliche zusätzliche Aufrufer in `native/crates/gui/` und `native/crates/mobile/`, die außerhalb des zugewiesenen Lesebereichs liegen. Jede Laufzeit- oder Betriebssystemannahme in den Einzelprüfungen ist ausdrücklich als `Annahme:` gekennzeichnet.

---

## (a) Zusammenfassungstabelle (Urteile und finale Schweregrad-Verteilung)

### Urteilsverteilung nach P8 (24 Befunde insgesamt)

| Neon-Urteil | Anzahl | Betroffene IDs (vollständige Liste) |
| --- | ---: | --- |
| `BESTÄTIGT` | 19 | `R2-1-003`, `R2-1-004`, `R2-1-005`, `R2-1-008`, `R2-1-009`, `R2-1-010`, `R2-1-011`, `R2-1-012`, `R2-1-013`, `R2-1-014`, `R2-1-015`, `R2-1-016`, `R2-1-017`, `R2-1-018`, `R2-1-019`, `R2-1-020`, `R2-1-022`, `R2-1-023`, `R2-1-024` |
| `ABGESTUFT` | 5 | `R2-1-001` (K0→K1), `R2-1-002` (K1→K2), `R2-1-006` (K1→K2), `R2-1-007` (K1→K3), `R2-1-021` (K2→K3) |
| `WIDERLEGT` | 0 | Keine |
| `BEWUSSTE_GRENZE` | 0 | Keine |
| **Gesamt** | **24** | **`R2-1-001` bis `R2-1-024`** |

### Finale Schweregrad-Verteilung (`K0`–`K3`) im Vergleich zum Erstbericht

| Schweregrad | Astra (R2-1) | Neon (V2-1 final) | Finale IDs (vollständige Liste) |
| --- | ---: | ---: | --- |
| `K0 (Blocker)` | 1 | **0** | Keine (`R2-1-001` auf `K1` abgestuft) |
| `K1 (Hoch)` | 15 | **13** | `R2-1-001`, `R2-1-003`, `R2-1-004`, `R2-1-005`, `R2-1-008`, `R2-1-009`, `R2-1-010`, `R2-1-011`, `R2-1-012`, `R2-1-013`, `R2-1-014`, `R2-1-015`, `R2-1-016` |
| `K2 (Mittel)` | 6 | **7** | `R2-1-002`, `R2-1-006`, `R2-1-017`, `R2-1-018`, `R2-1-019`, `R2-1-020`, `R2-1-022` |
| `K3 (Niedrig)` | 2 | **4** | `R2-1-007`, `R2-1-021`, `R2-1-023`, `R2-1-024` |
| **Gesamt** | **24** | **24** | **`R2-1-001` bis `R2-1-024`** |

---

## (b) Kompakte Übersichtstabelle aller 24 IDs

| ID | Astra-Grad | Neon-Urteil | Finaler Grad | Kernbegründung |
| --- | --- | --- | --- | --- |
| `R2-1-001` | K0 | `ABGESTUFT` | K1 | `find_profiles`/`disable_shared` löschen real rein über `connection.id` ohne UUID- oder `ipv4.method=shared`-Prüfung; jedoch kein K0-Blocker im regulären Pfad wegen opt-in-Funktion und anwendungsspezifischem Profilnamen `Smart Explorer LAN-Uplink (<iface>)`. |
| `R2-1-002` | K1 | `ABGESTUFT` | K2 | Fehlender ICS-Rollback in `ics.rs:82-86` ist real, doch `lan_uplink_operations.rs:194-198` (`stop_due = true`) räumt das halb aktivierte Zielpaar im laufenden Daemon nach 5 s auf; offen bleiben Fremd-ICS-Rollback und Neustart-Lücke in `reconcile_at_start:21`. |
| `R2-1-003` | K1 | `BESTÄTIGT` | K1 | Parallele Registrierungen desselben Schlüssels passieren bei `Registration::Save` das Schlüssellimit, bevor `state.clients` befüllt wird; abgewiesene `device_id` bleibt entgegen E36 (`ARCHITEKTUR.md:36`, `SHARE_SERVER.md:548`) persistiert. |
| `R2-1-004` | K1 | `BESTÄTIGT` | K1 | `IdleOutbox::may_defer` begrenzt keine Stückzahl, `serve_websocket` ruft `session.poll` vor `flush_websocket_out` auf demselben Thread auf; ≥32 zurückgestellte Updates füllen die 32er-Queue und verdrängen `Keepalive` (keine Antwortfrist) sowie bei `set_idle(false)` auch `IdleAck`. |
| `R2-1-005` | K1 | `BESTÄTIGT` | K1 | `CodeRenewalState::need` vergleicht ausschließlich das Maximum von Wandzeit-Sekunden `removed_at <= covered_removals_at`; sowohl Uhr-Rücksprung als auch zwei Entfernungen innerhalb derselben Unix-Sekunde überspringen die nach E17 fällige Code-Erneuerung dauerhaft. |
| `R2-1-006` | K1 | `ABGESTUFT` | K2 | Blockierendes `events.send(...)` auf bounded(512)-Kanal in `signal_commands.rs:344` ist real, aber der Produktiv-Aufrufer `ShareHost` (`daemon/`) leert `service.events` bei jedem `tick()` und vor jedem `reload_now`/`Refresh`; wirksam nur bei Direktaufruf ohne Drain oder >512-Event-Burst/Lock-Konkurrenz. |
| `R2-1-007` | K1 | `ABGESTUFT` | K3 | `CopyBudget::hold` (`tcp_copy_budget.rs:25-30`) weist Basispuffer bewusst nicht ab, widerspricht aber dem Wortlaut „höchstens 16 MiB je Prozess“ in `ARCHITEKTUR.md:91,99`; hart begrenzte Überschreitung (bis ~30 MiB je Rolle bzw. ~46 MiB gesamt erst ab 129 parallelen Streams), kein DoS- oder Absturzrisiko. |
| `R2-1-008` | K1 | `BESTÄTIGT` | K1 | `StagedFile::promote_collision_free` (`staging.rs:152`) verwirft `f.sync_data()` per `let _ =`; `File::flush` ist ein No-Op, sodass späte Schreib-/Speicherfehler vor Promotion unbemerkt bleiben und als `Completed` gemeldet werden. |
| `R2-1-009` | K1 | `BESTÄTIGT` | K1 | `StagedFile` speichert nur `PathBuf` statt gepinntem Verzeichnis-Handle; `promote_no_replace` (`AT_FDCWD`) und `Drop` (`remove_file` mit verworfenem Fehler) scheitern bei Verzeichnisumbenennung unter Linux mit verbleibender `.part`-Datei und verfehlen die P3.1-Handle-Bindung. |
| `R2-1-010` | K1 | `BESTÄTIGT` | K1 | Bereits promotete Dateien werden bei späterem Abbruch oder Fehler in `run_inbound_session` nicht zurückgegeben und in `service_actor.rs:252-271` / `service_state.rs:252-258` mit `Vec::new()` überschrieben (gilt ebenso für `received_texts` und `received_wifi`). |
| `R2-1-011` | K1 | `BESTÄTIGT` | K1 | `inbound.rs:336` sendet `SharingFrame::Cancel` als `PACKET_TYPE_DATA` (`PAYLOAD_TYPE_BYTES`); das Abschlussfenster in `outbound.rs:262-297` wertet nur `PACKET_TYPE_CONTROL` aus, ignoriert `PACKET_TYPE_DATA` in `Ok(Some(_)) => {}` und meldet `Completed`. |
| `R2-1-012` | K1 | `BESTÄTIGT` | K1 | `tokio::select!` in `inbound.rs:228-303` bricht das nicht-cancel-safe `read_raw_frame_poll` (`frame_io.rs:63-92`) bei `InboundDecision::Accept` ab; bereits gelesene Bytes eines fragmentierten Rahmens gehen verloren und desynchronisieren den verschlüsselten TCP-Strom. |
| `R2-1-013` | K1 | `BESTÄTIGT` | K1 | Vorab-Speicherprüfung in `inbound.rs:194-207` sendet `RESP_NOT_ENOUGH_SPACE` vor `callbacks.on_offer`; die Annahme auf ein abweichendes Ziellaufwerk per `--dir` (`inbound.rs:231-235, 306-319`) ist bei vollem Standardlaufwerk unerreichbar (Bestandstest `protocol_security_tests.rs:178-238` prüft bisher die Vorab-Ablehnung). |
| `R2-1-014` | K1 | `BESTÄTIGT` | K1 | `stream_file_payload` (`outbound_stream.rs:228-274`) öffnet `OutboundSource::Path` erst nach Annahme (inkl. Symlink-TOCTOU), liest exakt `item.size` Bytes ohne Größen-/Identitäts-/EOF-Prüfung und sendet `CHUNK_FLAG_LAST_CHUNK`, sodass gewachsene/ersetzte Dateien abgeschnitten als `Completed` ankommen. |
| `R2-1-015` | K1 | `BESTÄTIGT` | K1 | `QuickShareService::set_visibility` (`service.rs:74-83`) mutiert `st.settings.visibility` vor `save_to(...)?`; nach Speicherfehler verbleibt der ungesicherte Wert im RAM, erscheint im Snapshot und wird beim nächsten `Reconcile` real aktiviert. |
| `R2-1-016` | K1 | `BESTÄTIGT` | K1 | Ein einzelner Fehler aus `tcp.accept().await` (`service_actor.rs:140-142`) beendet `accept_task` per `break` ohne Rückmeldung an `run_actor`; `bound_port`, mDNS, BLE und `running: true` bleiben dauerhaft für einen geschlossenen Listener aktiv. |
| `R2-1-017` | K2 | `BESTÄTIGT` | K2 | `admit_and_serve_start` (`exec_admission.rs:332-354`) ruft `note_start` vor `registry.prepare` und `forget_start` bei Nicht-`Prepared` auf; ein Replay oder `DuplicateMismatch` für eine laufende `exec_id` löscht `capability`, `account_profile` und `approval` des laufenden Jobs aus `NOTED_STARTS`. |
| `R2-1-018` | K2 | `BESTÄTIGT` | K2 | `exec_audit::record` (`exec_audit.rs:140`) verwirft `io::Result` aus `files::append` per `let _ =` ohne Diagnosekanal (gleiches Muster in `access_audit.rs:108`); Best-Effort ohne Job-Abbruch verlangt keine stumme Fehlerunterdrückung (P5.2). |
| `R2-1-019` | K2 | `BESTÄTIGT` | K2 | `start_with_settings_path` (`service.rs:42`) wandelt jeden Fehler aus `QuickShareSettings::load_from` per `unwrap_or_default` still in Defaults um; anschließendes `set_visibility` (auch kalt via `ipc_host_quickshare.rs:204-206`) oder `update_settings` überschreibt die Bestandskonfiguration. |
| `R2-1-020` | K2 | `BESTÄTIGT` | K2 | BlueZ-Callback `FastInitAdvertisement::release` (`linux_os/ble.rs:44`) ist leer, sodass `BleAdvertiser` dauerhaft `Active` bleibt und nicht neu registriert; `stop` verwirft Fehler sowohl unter Linux (`linux_os/ble.rs:90-98`) als auch unter Windows (`windows/ble.rs:27-33`). |
| `R2-1-021` | K2 | `ABGESTUFT` | K3 | `Registry::entries` (`net/core/net.rs:74-84, 160-166`) entfernt `Lifecycle::Disconnected`-Einträge nie; realer fehlender Cleanup in globaler `OnceLock`-Map, aber ohne OS-Handle-Leak und mit sehr kleinem realen Speicherbedarf im typischen Betrieb. |
| `R2-1-022` | K2 | `BESTÄTIGT` | K2 | `share/core/exec_host_options.rs:69-79, 146-153, 182-248` und `exec_platform.rs:122-127` treffen OS-, Hilfsprogramm- und Shell-Entscheidungen (`std::env::consts::OS`, `current_exe`, `.exe`, `--cmd-line` vs. `/bin/sh`) im `core/`-Modul statt hinter `platform_exec` (`P2.2`). |
| `R2-1-023` | K3 | `BESTÄTIGT` | K3 | `native/crates/engine/src/share/core/exec_types.rs` umfasst 521 Zeilen (18.325 Bytes) und überschreitet damit das 500-Zeilen-Limit (`P2.3`), wobei Zeilen 281–521 reiner Testcode (`mod tests`) sind. |
| `R2-1-024` | K3 | `BESTÄTIGT` | K3 | `share-server/src/discovery.rs` umfasst 576 Zeilen (18.691 Bytes) und überschreitet damit das 500-Zeilen-Limit (`P2.3`), wobei Zeilen 473–576 ein sauber abtrennbarer Ablehnungs- und Klassifikationsblock sind. |

---

## (c) Detaillierte Einzelprüfungen (`R2-1-001` bis `R2-1-024`)

### R2-1-001 · Linux-Uplink löscht ein gespeichertes Netzwerkprofil allein anhand des Namens
- **Astra-Einstufung:** K0 (`P1.1`, `P4.1`, `P5.3`)
- **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/net/mod.rs:83-102`: `run_uplink_helper_if_requested` ruft unter Linux für `--lan-uplink-cleanup` `uplink_adapter().cleanup_installation()` auf (Astras Zeilenangabe `81-101` umfasst den Dokukommentar ab Zeile 81).
  - `native/crates/engine/src/net/os/linux_os/uplink_adapter.rs:95-116, 128-132`: `cleanup_installation` lädt `UplinkState` und ruft `self.disable(&private, &public)` → `nm_shared::disable_shared(&connection, &private.adapter_id)` auf. Derselbe Pfad `adapter.disable(...)` läuft zusätzlich beim regulären Beenden und beim Daemon-Shutdown über `native/crates/engine/src/daemon/os/shared/lan_uplink_operations.rs:74, 133, 263`.
  - `native/crates/engine/src/net/os/linux_os/nm_shared.rs:18, 110-112, 131-154, 157-195, 199-217`: `profile_name(iface)` bildet `Smart Explorer LAN-Uplink ({iface})`. `find_profiles` vergleicht ausschließlich `connection.id == wanted`. `enable_shared` erzeugt bei Neuanlage eine `random_uuid()` (Zeile 169), gibt diese aber weder zurück noch speichert sie, und reaktiviert bei vorhandenem Namen den ersten Treffer ohne Prüfung von `uuid`, `connection.type`, `connection.interface-name`, `connection.autoconnect`, `ipv4.method` oder `ipv6.method`. `disable_shared` ruft für jeden Namenstreffer `Delete` per D-Bus auf (Zeilen 207-212).
  - `native/crates/engine/src/net/core/uplink.rs:107-116`: `SharingRecord` speichert `private_index`, `private_name`, `private_id`, `public_index`, `public_name`, `public_id`, `since`, aber keine Profil-UUID.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Der technische Defekt ist real: Wenn unter Linux ein NetworkManager-Profil mit `connection.id = "Smart Explorer LAN-Uplink (<iface>)"` manuell umkonfiguriert wurde (etwa statische IP statt `ipv4.method = "shared"`) oder eine zweite namensgleiche Konfiguration existiert, löscht `disable_shared` dieses Profil unwiderruflich ohne Besitz- oder Inhaltsprüfung. `valid_adapter_id` prüft nur das Schnittstellenformat. `docs/SHARE_SERVER.md:970-972` beschreibt das Löschen des dedizierten Shared-Profils, nicht beliebiger namensgleicher Profile; TODO `21f` (`docs/TODO.md:253`) betrifft ausschließlich Live-Hardwarevalidierung.
  - **Begründung der Abstufung von `K0` auf `K1`:** Das Löschen betrifft nicht einen generischen Profilnamen wie `eth0` oder `Wired connection 1`, sondern ausschließlich den anwendungsspezifischen Namen `Smart Explorer LAN-Uplink (<iface>)` innerhalb des opt-in-Features `uplink_sharing_enabled`. Ein Verlust einer regulären Benutzer-LAN-Konfiguration setzt voraus, dass eine Person gezielt das temporäre Smart-Explorer-Profil ohne Umbenennung zu einer dauerhaften LAN-Konfiguration umwidmet oder selbst ein Profil exakt unter diesem Smart-Explorer-Namen anlegt. Das ist ein realer, destruktiver **Edge-Case-Fehler (`K1`)**, kein Blocker im regulären Pfad (`K0`).
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Astras Vorschlag ist P1-konform, sofern das neue UUID-Feld in `SharingRecord` per `#[serde(default, skip_serializing_if = "Option::is_none")]` optional bleibt, sodass bestehende `lan_uplink_state.json`-Dateien kompatibel bleiben. Wichtiges Detail aus `lan_uplink_operations.rs:78-115`: `SharingRecord` wird als dauerhafte Startabsicht *vor* `adapter.enable()` gespeichert; daher sollte die Profil-UUID bereits vor `enable` erzeugt und in `SharingRecord` persistiert (und an `enable` übergeben) werden, damit auch ein Absturz mitten im `enable` sauber zugeordnet bleibt. Für Alt-Records ohne UUID nur solche Profile löschen/reaktivieren, die neben `connection.id == profile_name(iface)` alle eigenen Merkmale (`type == "802-3-ethernet"`, `interface-name == iface`, `autoconnect == false`, `ipv4.method == "shared"`, `ipv6.method == "ignore"`) erfüllen. Keine Änderung der Polkit-Regel (`uplink_polkit.rs`), keine neue Nutzerfreigabe.

---

### R2-1-002 · Windows-Uplink lässt nach einem ICS-Fehler die vorherige Freigabe abgeschaltet
- **Astra-Einstufung:** K1 (`P4.1`, `P4.4`, `P5.3`)
- **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/net/os/windows/uplink_adapter.rs:116-124`: `enable` ruft `uplink_helper::run_via_task(HelperOp::Enable, public, private)` auf.
  - `native/crates/engine/src/net/os/windows/uplink_helper.rs:163-224`: `validate_and_apply` validiert Nonce, Alter, GUIDs, `uplink_sharing_enabled`, `LinkClass::RouterLess`, `lan_uplink_evidence::authorize`, `public_ok` und ruft `super::ics::enable_sharing` auf.
  - `native/crates/engine/src/net/os/windows/ics.rs:75-98, 100-115, 119-126`: `enable_sharing` deaktiviert in Zeile 82 jede aktive ICS-Verbindung außerhalb `(public_guid, private_guid)`, in Zeilen 83–84 abweichende Rollen auf `pubcfg`/`privcfg`, und aktiviert in Zeilen 85–86 nacheinander `pubcfg.EnableSharing(0)` und `privcfg.EnableSharing(1)` mit `$ErrorActionPreference = 'Stop'` ohne Rollback. `disable_sharing` schaltet nur `(public_guid, private_guid)` ab.
  - **Ergänzende Aufrufer-Gegenprobe (`daemon`):**
    - `native/crates/engine/src/daemon/os/shared/lan_uplink_operations.rs:194-198`: Bei `(PendingKind::Start { .. }, Err(error))` setzt `UplinkRuntime` explizit `self.stop_due = true; self.retry_after = now.saturating_add(5);` und ruft 5 s später `spawn_stop` → `adapter.disable(&private, &public)` auf.
    - `native/crates/engine/src/daemon/os/shared/lan_uplink_operations.rs:20-31`: **Zusätzliche Lücke bei Neustart:** `reconcile_at_start` prüft `self.adapter.sharing_active(&private)` (`ics::private_sharing_active`, `ics.rs:119-126`), was nur `ICS_PRIVATE` auf dem privaten Adapter abfragt. Scheiterte `EnableSharing(1)` nach erfolgreichem `EnableSharing(0)` und startet der Daemon vor dem 5-Sekunden-Retry neu, meldet `sharing_active(&private)` `Ok(Some(false))`, und `reconcile_at_start` löscht `state.sharing = None`, ohne `pubcfg` zu deaktivieren.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Der fehlende Rollback innerhalb von `ics.rs:82-86` ist real.
  - **Begründung der Abstufung von `K1` auf `K2`:** Astras Aussage „bereits gesetzte Rollen werden nicht zurückgesetzt“ berücksichtigt `lan_uplink_operations.rs:194-198` nicht: Im regulär weiterlaufenden Daemon bereinigt `stop_due = true` das halb aktivierte Zielpaar (`pubcfg`) nach 5 s automatisch über `disable_sharing`. Der verbleibende Defekt ist enger abgegrenzt: (1) ein nicht zurückgerolltes vorheriges Fremd-ICS-Paar bei genau im COM-Zeitfenster zwischen Zeile 82 und Zeile 86 scheiterndem `EnableSharing` (Annahme: ein vorheriges Fremd-ICS-Paar war parallel zum opt-in LAN-Uplink aktiv), (2) das 5-Sekunden-Fenster bis `stop_due` sowie (3) die von uns zusätzlich gefundene Neustart-Lücke in `reconcile_at_start:21` bei alleinigem Fehlschlag von `EnableSharing(1)`. Kein dauerhafter Datenverlust; daher `K2`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - P1-konform ohne Änderung von Scheduled Task, UAC-Einrichtung oder JSON-Protokoll: Im PowerShell-Skript von `ics::enable_sharing` vor Zeile 82 alle ursprünglich aktiven `(Guid, SharingConnectionType)`-Paare einsammeln, die Mutationen in `try { ... } catch { ...; throw }` kapseln und im `catch`-Block erst halb gesetzte Zielrollen deaktivieren und dann die gesicherten Vorzustände in umgekehrter Reihenfolge bestmöglich wiederherstellen. Ergänzend in `ics::private_sharing_active` / `reconcile_at_start` auch prüfen, ob `public` noch `ICS_PUBLIC` trägt, bevor `state.sharing` als gestoppt verworfen wird.

---

### R2-1-003 · Share-Server bindet bei paralleler Anmeldung eine wegen des Schlüssellimits abgewiesene ID
- **Astra-Einstufung:** K1 (`P3.5`, `P4.1`, `P4.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `share-server/src/transport.rs:302`: Jeder Verbindungs-Thread ruft `register_client_with_identity` ohne übergeordnete Serialisierung auf.
  - `share-server/src/state.rs:151-168, 170-220, 222-300, 340-364`: `try_register_locked` zählt in Zeilen 247-254 für `max_clients_per_key` ausschließlich `state.clients`. Bei aktiviertem `--state-file` (`state.binding_path.is_some()`) mutiert Zeile 269-272 `state.bindings.bind_device(device_id, &key_text, ...)` **vor** `Registration::Save` (Zeilen 295-300). `register_rounds` gibt in Zeile 195 den State-Mutex frei und schreibt die Bindung über `persist_outside_lock` (`share-server/src/bindings_save.rs:169-183`) auf Platte. Erst im zweiten Durchlauf von `try_register_locked` wird der Gewinner in `state.clients` (Zeile 347) eingetragen.
  - `share-server/src/bindings.rs:118-120, 164-209`: `bind_device` trägt die `device_id` sofort dauerhaft in `self.devices` und `self.per_key` ein.
  - `share-server/src/bindings_limit_task_tests.rs:68-135`: Bestätigt, dass der vorhandene Test `server_rand_task_key_limit_is_checked_before_a_device_id_is_bound` die Schlüsselgrenze nur sequenziell und `server_rand_task_concurrent_registrations_leave_every_binding_on_disk` nur unterschiedliche Schlüssel (`proven(120 + index)`) prüft.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Der Race-Pfad ist vollständig erreichbar: Bei `--state-file` und einem letzten freien Platz für Schlüssel `K` passieren zwei parallele Anmeldungen (`device-A`, `device-B` mit Schlüssel `K`) beide Zeilen 247-254, weil keiner bereits in `state.clients` steht. Beide rufen `bind_device` auf und schreiben beide Bindungen via `persist_outside_lock` in die Zustandsdatei. Im zweiten Durchlauf gewinnt `device-A`, während `device-B` mit `RegistrationError::KeyFull` abgewiesen wird — doch `device-B` bleibt dauerhaft im Speicher und nach Neustart in `--state-file` gebunden. Derselbe Lückenmechanismus gilt analog für globale, Quellen- und Netz-Kapazitäten (`Capacity::of` in Zeilen 258-261) sowie über `Registration::Retry` bei Impostor-Verdrängung.
  - Widerspricht ausdrücklich E36 / O-S3 (`docs/ARCHITEKTUR.md:36`, `docs/SHARE_SERVER.md:548`, `docs/TODO.md:59`: „a registration refused for the key binds and stores nothing“). E19 (keine Geräteliste) steht dem nicht entgegen.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1- und E19-konform (serverintern, keine neue Geräteliste, keine Wire- oder Zustandsdatei-Änderung): Flüchtige In-Flight-Registrierungsreservierungen (je `PublicKey`, `SourceKey`, `NetworkKey` und global) unter dem bestehenden `State`-Lock mit RAII-Drop-Guard vor `bind_device` anlegen, in `same_key` und `Capacity::of` mitzählen, in Folgerunden der eigenen Anmeldung anrechnen und bei `Done` nahtlos in den `state.clients`-Eintrag überführen bzw. bei Fehler/Abbruch freigeben. Datei-I/O bleibt außerhalb des `State`-Locks.

---

### R2-1-004 · Der WebSocket-Idle-Tick verdrängt sein eigenes Keepalive
- **Astra-Einstufung:** K1 (`P3.5`, `P4.3`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `share-server/src/limits.rs:18-23`: `WRITER_QUEUE_CAPACITY = 32`, `MAX_WRITER_QUEUED_BYTES = 2 * 1024 * 1024`, `MAX_WATCHES_PER_CLIENT = 256`, `MAX_ROOMS_PER_CLIENT = 64`, `MAX_ROOM_MEMBERS = 64`.
  - `share-server/src/writer.rs:95-98, 142-166, 182-209`: `Writer::websocket` legt einen `mpsc::sync_channel(32)` an; `enqueue_json` liefert bei `TrySendError::Full(_)` `false`.
  - `share-server/src/idle_outbox.rs:101-132, 135-163, 248-305`: `may_defer` prüft nur `deferred_bytes <= MAX_DEFERRED_BYTES` (2 MiB), aber keine Eintragsanzahl. `flush` entnimmt `std::mem::take(&mut self.deferred)` vollständig und verwirft jeden Eintrag, für den `enqueue(...)` `false` zurückgibt. Direkt nach `self.flush(enqueue)` ruft `tick` (Zeile 158) `enqueue_message(&Out::Keepalive, enqueue)` und `set_idle(false, ...)` (Zeilen 122-131) `enqueue_message(&Out::IdleAck { .. }, enqueue)` auf.
  - `share-server/src/transport_serve.rs:60-76` und `share-server/src/transport.rs:371-383`: `serve_websocket` ruft auf demselben einzigen Verbindungs-Thread zuerst `session.poll(writer, now)` (Zeile 72) und erst danach `flush_websocket_out(websocket, outbound)` (Zeile 75) auf.
  - `share-server/src/signal_session.rs:49-79`: `self.reply_deadline` wird in Zeilen 70-72 nur gesetzt, wenn `keepalive_sent == true`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig erreichbar bei völlig normalem, schnell lesendem WebSocket-Client (etwa Android im Idle mit ≥32 beobachteten Direktkontakten oder Raummitgliedern, was weit unter dem Limit von 256 Watches liegt): Während `session.poll` läuft, leert kein zweiter Thread die `outbound`-Queue. `flush` belegt mit den ersten 32 zurückgestellten Presence-Updates alle 32 Plätze des `sync_channel`, verliert Update 33 und alle weiteren still, und verdrängt anschließend das eigene `Out::Keepalive` (`keepalive_sent = false`), sodass für die gesamte Keepalive-Periode (Standard 180 s) weder ein Keepalive gesendet noch die 60-Sekunden-Antwortfrist scharf geschaltet wird. **Zusätzlicher Befund bei Verifikation:** Beim Aufwachen über `set_idle(false, ...)` (`idle_outbox.rs:121-131`) mit ≥32 zurückgestellten Updates wird auf genau demselben Weg `Out::IdleAck` verdrängt und geht dauerhaft verloren.
  - Widerspricht ausdrücklich `docs/SHARE_SERVER.md:625-634`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (kein neues Wire-Format, keine Änderung für Clients ohne `idle_keepalive_v1`): Zurückgestellte Updates nur bis zur verfügbaren Queue-Kapazität (bzw. unter Freihaltung eines Platzes für den Steuerrahmen `Keepalive`/`IdleAck`) in den Channel überführen und Reste in `IdleOutbox::deferred` behalten, bis `flush_websocket_out` Platz geschaffen hat; erst nach vollständigem Abbau den Steuerrahmen `Keepalive` bzw. `IdleAck` einstellen (oder `serve_websocket` in einer Drainage-Schleife zwischen `IdleOutbox` und `flush_websocket_out` pumpen lassen, bis der Tick bzw. `IdleAck` zugestellt ist).

---

### R2-1-005 · Ein Uhr-Rücksprung kann die nächste automatische Code-Erneuerung ausfallen lassen
- **Astra-Einstufung:** K1 (`P1.1`, `P3.3`, `P5.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/os/shared/profile_operations.rs:179-199, 223-240`: `forget_direct_peer_persisted` (Zeile 183) und `delete_direct_grant_persisted` (Zeile 227) holen `now` aus `super::core::now_secs()` (`native/crates/engine/src/share/core/crypto.rs:13-18`, Wandzeit `SystemTime::now()` in ganzen Sekunden).
  - `native/crates/engine/src/share/core/removed_direct_peers.rs:108-123, 221, 251`: `record_removed_direct_peer` speichert `removed_at: now`.
  - `native/crates/engine/src/share/core/code_renewal_profiles.rs:93-98`: `latest_direct_removal` liefert `self.removed_direct_peers.iter().map(|record| record.removed_at).max()`.
  - `native/crates/engine/src/share/os/shared/code_renewal_store.rs:28-66` (aufgerufen aus `native/crates/engine/src/share/os/shared/identity_store.rs:115`): `settle_on_load` ist der einzige automatische Auslöser und ruft `state.need(profiles.latest_direct_removal())` auf.
  - `native/crates/engine/src/share/core/code_renewal_state.rs:126-135`: `Some(covered) if latest <= covered => RenewalNeed::Nothing`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Der Auslösepfad ist vollständig real und noch breiter als von Astra beschrieben: Nach einer abgeschlossenen Erneuerung mit `covered_removals_at = Some(T)` führt sowohl (a) ein NTP-/Uhr-Rücksprung vor einer weiteren Kontakt-/Grant-Entfernung als auch (b) eine zweite sequenzielle Entfernung innerhalb **derselben Unix-Sekunde `T`** (ohne jeden Uhrsprung, etwa in einem Skript mit zwei `se`-Aufrufen) zu `latest <= T`, sodass `CodeRenewalState::need` dauerhaft `RenewalNeed::Nothing` liefert und die nach E17 (`docs/ARCHITEKTUR.md:47-52`) fällige Code-Erneuerung niemals startet — auch nicht nach späterer Uhrkorrektur.
  - Kein dokumentierter Vorbehalt in `docs/TODO.md:71` (`SEC-ENTDECK-CODE-GRENZEN` betrifft O5/O6/Altgeräte, nicht das vollständige Ausfallen der Erneuerung).
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Optionales `#[serde(default)] pub removal_revision: u64` auf `ShareProfiles` (bei jeder neuen Entfernung monoton per `saturating_add(1)` erhöht) sowie `#[serde(default)] pub covered_removal_revision: Option<u64>` auf `CodeRenewalState` und `PreparedRenewal`. Beim ersten Laden von Bestandsdaten (Altdateien mit `removal_revision == 0` bzw. `covered_removal_revision == None`) weiterhin einmalig den vorhandenen Zeitstempelvergleich `latest_direct_removal() > covered_removals_at` auswerten, um ausstehende Altvorgänge nahtlos abzudecken; danach maßgeblich über die monotone Revisionsnummer entscheiden. Keine Protokoll- oder Nutzerflussänderung.

---

### R2-1-006 · Volle Status-Queue blockiert die Verarbeitung lokaler Share-Befehle
- **Astra-Einstufung:** K1 (`P4.2`, `P4.3`)
- **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/service.rs:23-25, 49-72, 361-364`: `ShareService` exponiert `pub events: Receiver<ShareEvent>` und wartet in `cmd` maximal `ACK_TIMEOUT = 5 s` auf die Bestätigung.
  - `native/crates/engine/src/share/core/connection_events.rs:8, 106-120`: Der Ereigniskanal hat feste Kapazität `SHARE_EVENT_CAPACITY = 512`; während `ConnectionEventReporter` (Zeile 109) bewusst nicht-blockierendes `try_send` verwendet, nutzen `signal_commands.rs:344` (`run_offline_command(ShareCmd::Refresh)`) sowie die Ereignissendungen in `signal_worker.rs:85, 115, 144, 169`, `signal_connected.rs:61-359`, `signal_auth.rs:46-142` und `signal_session.rs:153-294` blockierendes `events.send(...)`.
  - `native/crates/engine/src/share/core/discovery_signal_offline.rs:62-88, 143-168`: `acknowledge_offline` führt `run_offline_command` vollständig aus, bevor `pending.acknowledgement.send(...)` erfolgt.
  - **Entscheidende Aufrufer-Gegenprobe (`daemon`):**
    - Der einzige produktive Starter von `ShareService` im geprüften Bereich ist `native/crates/engine/src/daemon/os/shared/ipc_host_service.rs:216` (`ShareHost`).
    - `ShareHost` leert `service.events` per `try_iter()` (`native/crates/engine/src/daemon/os/shared/ipc_host_events.rs:10-18`) bei jedem `ShareHost::tick()` (`ipc_host.rs:169`) sowie **vor** jedem `reload_now_locked` (`ipc_host.rs:282`), `send_command` (ruft `reload_now` in `ipc_host_commands.rs:58`), `open_share` (`ipc_host.rs:389`), `exec_share` (`ipc_host.rs:419`), `exec_connect.rs:173`, `ipc_host_mount_probe.rs:18` und `screen_ipc.rs:177`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - **Begründung der Abstufung von `K1` auf `K2`:** Astras einfaches Auslöseszenario („leert ihn während einer Folge von Aktualisierungen jedoch nicht“) tritt im Produktiv-Daemon (`ShareHost`) bei regulären sequenziellen `Refresh`-Aufrufen nicht auf, weil jeder Daemon-Einstieg zuvor `drain_events()` ausführt. Der zugrundeliegende Defekt im `ShareService`-Worker bleibt dennoch real: (1) Ein direkter Bibliotheksaufrufer ohne laufendes Drain kann den Worker im Offline-Modus exakt wie beschrieben blockieren, und (2) im Produktiv-Daemon bleibt ein engerer Burst-/Lock-Pfad bestehen, wenn zwischen `drain_events()` und einem unter gehaltenem `ShareHost.state`-Lock ausgeführten `service.cmd(...)` (etwa `configure_service` in `ipc_host_events.rs:211` oder `ipc_host_service.rs:233`) mehr als 512 Ereignisse eingehen und `tick()` währenddessen am selben `state`-Mutex wartet (Annahme: ein schneller Ereignisburst >512 Nachrichten zwischen zwei Drains). Durch die aktive Daemon-Drainage reduziert sich der Wirkungsbereich auf `K2`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Rein informative Status-/Fehlerereignisse (`ShareEvent::Status`, `ShareEvent::Error` in `signal_commands.rs:344` und den Signal-Worker-Modulen) nicht-blockierend per `try_send` bzw. mit Zusammenfassung zustellen (analog zu `ConnectionEventReporter` in `connection_events.rs:106-112`), während zustandsrelevante Ereignisse (`DirectSignal`, `Discovery`, `RuntimeProfilesCommitted`) über einen begrenzten Rückstau ohne Blockieren der `ShareCmd`-Abarbeitung zugestellt werden.

---

### R2-1-007 · Das prozessweite TCP-Kopierbudget begrenzt nur das Wachstum, nicht neue Basispuffer
- **Astra-Einstufung:** K1 (`P3.5`, `P4.3`)
- **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Schweregrad:** **`K3 (Niedrig)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/tcp_forward.rs:28-37`: `MAX_TCP_TUNNELS = 64`, `MAX_TCP_STREAMS = 16`, `TCP_COPY_BYTES = 8 KiB`, `TCP_COPY_BYTES_GROWN = 64 KiB`, `TCP_COPY_BUDGET_BYTES = 16 MiB`.
  - `native/crates/engine/src/share/core/node_tcp.rs:25-42, 274-318, 369-375`: `NodeTcp` hält **zwei** getrennte Semaphoren à `MAX_TCP_TUNNELS = 64` (`slots` für Listener/Channel und `target_slots` für Target — also bis zu 128 Tunnel gesamt), jeweils mit `MAX_TCP_STREAMS = 16`.
  - `native/crates/engine/src/share/os/shared/tcp_pump.rs:149-154, 188-205`: `both` legt zwei `CopyBuffer::new` (je Richtung 8 KiB) an; ein voll gelesener Puffer ruft `buffer.grow_if_allowed()` auf.
  - `native/crates/engine/src/share/os/shared/tcp_copy_budget.rs:25-40, 99-107, 126-142`: `CopyBudget::hold` addiert `TCP_COPY_BYTES` ausdrücklich ohne Ablehnung (Kommentar Zeilen 25-27: *„Holds base bytes. Not refused: base buffers keep the existing bounded contract of `tcp_forward` (tunnel and stream caps); only growth is limited by the capacity.“*); nur `try_grow` prüft `<= self.capacity`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Faktisch korrekt: Wenn 128 aktive Streams (ab 9 Tunneln) in beiden Richtungen auf 64 KiB anwachsen (= 16 MiB), addiert jeder weitere Stream 16 KiB über 16 MiB hinaus (Obergrenze bei 64 Target-Tunneln: 16 MiB + 896 × 16 KiB = 30 MiB; bei 64 Listener- + 64 Target-Tunneln zusammen: bis 46 MiB, wobei allein 128 × 16 × 16 KiB = 32 MiB Basispuffer sind). Das widerspricht dem wörtlichen Satz „begrenzt durch ein prozessweites Budget von 16 MiB (Basis und Wachstum zusammen)“ / „höchstens 16 MiB je Prozess“ in `docs/ARCHITEKTUR.md:91, 99` und `tcp_forward.rs:36-37`.
  - **Begründung der Abstufung von `K1` auf `K3`:** (1) `tcp_copy_budget.rs:25-27` dokumentiert das Nicht-Abweisen von Basispuffern als bewusste Schutzentscheidung, damit bereits zugelassene Streams nicht blockieren; (2) die Obergrenze ist eng und hart nach oben beschränkt (~30 MiB je Rolle bzw. ~46 MiB bei gleichzeitiger Vollauslastung beider Rollen), setzt authentifizierte TCP-Grants und ≥129 gleichzeitige aktive Datenströme über ≥9 Tunnel voraus und begründet weder ein reales DoS- noch ein Absturzrisiko; (3) Astras Vorschlag, Wachstumspuffer vor neuer Basiszuteilung zurückzufordern, hält die 16 MiB bei 128 Tunneln (`slots + target_slots`) rechnerisch ohnehin nicht ein, weil allein die Basispuffer 32 MiB erreichen können. Damit handelt es sich um eine geringfügige Konsistenzabweichung zwischen Implementierungsgrenze und Architekturdoku (`K3`).
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - **P1-Warnung zu Astras Lösungsvorschlag:** Basispuffer dürfen bestehende Tunnel-/Stream-Zulassungen (`MAX_TCP_TUNNELS`/`MAX_TCP_STREAMS`) nicht verknappen oder blockieren (sonst P1-Regression bei parallelen Weiterleitungen). P1-sicher sind zwei saubere Wege: (a) den tatsächlichen Höchstwert (16 MiB Wachstumsbudget + Basispuffer der zugelassenen `slots`/`target_slots`, oder gemeinsame 16-MiB-Obergrenze über dynamisches Herunterskalieren ruhender 64-KiB-Puffer auf 8 KiB nach kurzer Inaktivität) klar festlegen und `tcp_forward.rs:28-37` sowie `docs/ARCHITEKTUR.md:91,99` exakt darauf abgleichen.

---

### R2-1-008 · Quick Share veröffentlicht Dateien trotz fehlgeschlagener Datensynchronisation
- **Astra-Einstufung:** K1 (`P4.1`, `P5.2`, `P5.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/shared/staging.rs:142-165, 211-214, 264-292`: `StagedFile::promote_collision_free` ruft `f.flush()?` (bei ungepuffertem `std::fs::File` in Rust ein No-Op) und danach in Zeile 152 `let _ = f.sync_data();` auf, verwirft also jeden Synchronisationsfehler vor `platform::promote_no_replace(&self.part_path, &dest)`. Auch `save_text_file` (Zeile 291) läuft über `promote_collision_free`.
  - `native/crates/engine/src/quickshare/core/inbound_plan.rs:355-363`: `process_file_chunk` ruft `finished.finish()?` auf und verbucht `final_path` in `saved_paths`.
  - `native/crates/engine/src/quickshare/core/inbound.rs:400-410, 463-470`: Übernimmt `saved_paths` in `InboundOutcome::Completed`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Bei verzögerter Allokation, vollem Dateisystem (`ENOSPC`), Quota-Überschreitung oder E/A-Fehler auf Wechselmedien/Netzlaufwerken meldet der Kernel Schreibfehler häufig erst bei `fdatasync`/`sync_data` (Annahme: typisches Betriebssystemverhalten bei Delayed Allocation / Writeback-Fehlern). Da `sync_data()` per `let _ =` verworfen wird, veröffentlicht `promote_no_replace` die unvollständig/defekt gesicherte Datei und meldet Erfolg. Verstößt unmittelbar gegen `P4.1` (Stage → Flush/Sync → atomares Rename/No-Replace) und `P5.2` (kein `let _ =` bei Persistenzfehlern).
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: In `staging.rs:152` `f.sync_data().map_err(|e| format!("Staging-Datei `{}` synchronisieren: {e}", self.sanitized_name))?;` propagieren (bei Fehler bleibt `self.promoted == false`, sodass `Drop` die `.part`-Datei aufräumt und kein finaler Dateiname entsteht). Zusätzlich empfiehlt sich analog zu `share-server/src/bindings.rs:272-279` und `docs/ARCHITEKTUR.md:135` eine Namespace-Bestätigung des Zielordners nach Promotion (bei Fehler nach bereits erfolgter Promotion getrennt als unklaren Zustand melden, ohne die Datei wieder zu löschen).

---

### R2-1-009 · Quick-Share-Quarantäne verliert bei Verzeichnisumbenennung die eigene Teildatei
- **Astra-Einstufung:** K1 (`P3.1`, `P4.2`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/shared/staging.rs:20-40, 102-140, 149-178, 216-223, 245-262`: `ensure_safe_target_dir` prüft Ziel- und Unterordner nur pfadbasiert und gibt einen `PathBuf` zurück. `StagedFile` speichert `target_dir: PathBuf` und `part_path: PathBuf` ohne gepinnten Verzeichnis-Handle. `promote_collision_free` schließt `self.file` (`self.file.take()`) und ruft `platform::promote_no_replace(&self.part_path, &dest)` pfadbasiert auf. `Drop` ruft `let _ = std::fs::remove_file(&self.part_path);` pfadbasiert auf und verwirft Fehler.
  - `native/crates/engine/src/quickshare/os/linux_os/platform.rs:28-54`: `promote_no_replace` nutzt `libc::SYS_renameat2` mit `libc::AT_FDCWD` und pfadbasierte Fallback-Aufrufe `hard_link`/`remove_file`.
  - `native/crates/engine/src/quickshare/os/windows/platform.rs:38-49`: Auch unter Windows erfolgt `MoveFileExW` rein pfadbasiert (dort blockiert ein offenes File-Handle zwar typischerweise das Umbenennen des Elternordners auf demselben Volume, schließt aber das Zeitfenster nach `self.file.take()` in `staging.rs:149` bis `MoveFileExW` in Zeile 43 nicht).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Real erreichbar unter Linux: Wird der Zielordner während eines laufenden Empfangs auf demselben Dateisystem umbenannt, laufen die Schreibvorgänge auf dem offenen Dateideskriptor weiter. Beim Abschluss schlägt `promote_no_replace` mit `ENOENT` fehl, und `Drop` ruft `remove_file` auf dem alten Pfad auf (`ENOENT`, still verworfen), sodass die komplette `.part`-Datei dauerhaft im umbenannten Ordner verbleibt. Darüber hinaus verfehlt die rein pfadbasierte Auflösung zwischen `ensure_safe_target_dir`, `StagedFile::create`, `promote_no_replace` und `Drop` die `P3.1`-Vorgabe für die Quick-Share-Quarantäne (handle-basierte Zugriffe über `local_access/`, Schutz gegen Symlink-/TOCTOU-Umbiegung des Zielordners). Keine Überschneidung mit Hardwaregrenze `Q1`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (keine Änderung an Zielpfaden, Kollisionsnamen, Windows-MotW oder Nutzerdialogen): Den validierten Zielordner als gepinnten Verzeichnis-Handle (über `local_access/` bzw. OS-Adapter mit `openat(dirfd, ..., O_CREAT|O_EXCL|O_NOFOLLOW)` / `renameat2(dirfd, part_name, dirfd, dest_name, RENAME_NOREPLACE)` / `unlinkat(dirfd, part_name, 0)` unter Linux sowie Handle-/Identitätsprüfung unter Windows) über die gesamte Lebensdauer von `StagedFile` halten; vor Promotion verifizieren, dass der Zielpfad noch derselben Verzeichnisidentität entspricht, und bei Abweichung/Abbruch die eigene Teildatei relativ zum gehaltenen Handle entfernen und Aufräumfehler sichtbar melden.

---

### R2-1-010 · Ein späterer Empfangsfehler entfernt bereits gespeicherte Pfade aus dem Transferbericht
- **Astra-Einstufung:** K1 (`P4.1`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/core/inbound_plan.rs:355-363`: Jede einzelne Datei wird unmittelbar beim Eintreffen ihres `LAST_CHUNK` final promotet und in `saved_paths` eingetragen.
  - `native/crates/engine/src/quickshare/core/inbound.rs:327-352, 372, 381-386, 400-410, 445-450, 463-470`: `saved_paths`, `received_texts` und `received_wifi` sind lokale Vektoren, die ausschließlich im `InboundOutcome::Completed`-Zweig zurückgegeben werden. Jeder `Cancelled`- oder `Err`-Abbruch in der Schleife verwirft alle bereits abgeschlossenen Teilergebnisse.
  - `native/crates/engine/src/quickshare/os/shared/service_actor.rs:216-273`: Bei `InboundOutcome::Cancelled` (Zeilen 252-261) und `Err(e)` (Zeilen 262-271) werden drei leere `Vec::new()` an `finish_inbound` übergeben.
  - `native/crates/engine/src/quickshare/os/shared/service_state.rs:236-260`: `finish_inbound` überschreibt `rec.saved_paths`, `rec.received_texts` und `rec.received_wifi` vollständig mit den übergebenen leeren Vektoren.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Real erreichbar bei jeder Mehrdatei- oder Mischübertragung (etwa 2 Dateien; Datei 1 abgeschlossen und promotet, Datei 2 abgebrochen oder Verbindungsverlust): Datei 1 liegt bereits auf der Platte (gegebenenfalls mit Kollisionssuffix), aber der abgeschlossene Transfer-Datensatz in GUI, CLI und MCP meldet `saved_paths: []` (und entsprechend leere `received_texts`/`received_wifi`). Kein Guard und keine dokumentierte Entscheidung verlangen das Verbergen gespeicherter Teilergebnisse.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (die Felder `saved_paths`, `received_texts`, `received_wifi` existieren bereits in `QsTransferRecord`; keine Schema- oder Protokolländerung): Entweder einen Callback `on_item_saved` / inkrementelles Anhängen in `ServiceSharedState` nach jeder finalen Promotion nutzen oder ein typisiertes Teilergebnis (`PartialInboundResults`) in `InboundOutcome::Cancelled` und in einen strukturierten Fehlerwert von `run_inbound_session` aufnehmen, damit `finish_inbound` die tatsächlich gespeicherten Pfade, Texte und WLAN-Einträge auch bei `Cancelled` und `Failed` vollständig erhält.

---

### R2-1-011 · Der Quick-Share-Sender meldet Erfolg trotz empfangenem Abbruch
- **Astra-Einstufung:** K1 (`P4.3`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/core/inbound.rs:332-343`: Bei lokalem Abbruch während der Übertragung sendet der Empfänger `chan.send_sharing(&SharingFrame::Cancel).await` und anschließend `chan.send_disconnect(false, false).await`.
  - `native/crates/engine/src/quickshare/core/frame_io.rs:162-173` und `native/crates/engine/src/quickshare/core/bytes_reassembly.rs:19-70`: `send_sharing` kodiert `SharingFrame::Cancel` als `PayloadTransferFrame` mit `packet_type: PACKET_TYPE_DATA` und `payload_type: PAYLOAD_TYPE_BYTES` (Zwei-Rahmen-Vertrag).
  - `native/crates/engine/src/quickshare/core/outbound.rs:105, 261-297`: In Phase 9 (`POST_TRANSFER_WAIT`) prüft der Sender ausschließlich `OfflineFrame::PayloadTransfer(pt) if pt.packet_type == PACKET_TYPE_CONTROL` (Zeilen 276-288). Jeder `PACKET_TYPE_DATA`-Rahmen (darunter beide Rahmen von `SharingFrame::Cancel`) fällt in Zeile 289 `Ok(Some(_)) => {}` und wird ignoriert. Das nachfolgende `OfflineFrame::Disconnection` (Zeile 267) beendet die Schleife per `break`, worauf Zeile 294 `Ok(OutboundOutcome::Completed { .. })` meldet — obwohl `bytes_reasm` bereits ab Zeile 105 existiert.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Leicht und zuverlässig auslösbar im regulären LAN-Betrieb: Da `stream_file_payload` (`outbound_stream.rs:208-274`) während des Schreibens nicht vom Kanal liest und der Kernel-TCP-Sendepuffer kleine bis mittelgroße Dateien (oder die letzten Chunks jeder Datei) sofort aufnimmt, erreicht das vom Empfänger gesendete `SharingFrame::Cancel` den Sender erst im Abschlussfenster (Phase 9). Dort wird es verworfen, und der Sender meldet dem Nutzer fälschlich `Completed`, obwohl der Empfänger abgebrochen und die Datei verworfen hat. `handle_control_or_sharing` (`session_common.rs:34-80`) beherrscht dieses Format bereits, wird in Phase 9 aber nicht genutzt. (Zusatzbeobachtung: Zeile 290 `Err(_) => break` führt auch bei einem Rahmen-/Kryptofehler in Phase 9 zu `Completed`; dies sollte bei der Behebung ebenfalls sauber von sauberem EOF unterschieden werden.)
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (kein neues Wire-Format, volle Interoperabilität mit Android Quick Share und Altclients bis `v0.5.231`): In `outbound.rs:263-292` für `OfflineFrame::PayloadTransfer(pt) if pt.packet_type == PACKET_TYPE_DATA` (mit `payload_type == PAYLOAD_TYPE_BYTES`) den bereits vorhandenen `bytes_reasm` nutzen, den dekodierten `SharingFrame` prüfen und bei `SharingFrame::Cancel` `OutboundOutcome::Cancelled` zurückgeben. Ein regulärer `Disconnection`/Clean-EOF ohne `Cancel` bleibt weiterhin `OutboundOutcome::Completed`.

---

### R2-1-012 · Während der Angebotsannahme kann ein angebrochener TCP-Rahmen verloren gehen
- **Astra-Einstufung:** K1 (`P4.2`, `P5.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/core/inbound.rs:213-304, 332-352`: In Phase 7 wartet `tokio::select!` gleichzeitig auf `res = &mut decision_rx` (Zeile 229) und `incoming = chan.recv_offline_poll(step_wait)` (Zeile 266). Trifft `InboundDecision::Accept` ein, wird die laufende `recv_offline_poll`-Future verworfen und die Schleife per `break` (Zeile 235) verlassen. Anschließend sendet Zeile 322 `RESP_ACCEPT` und startet Zeile 346 `chan.recv_offline(cfg.idle_timeout)` neu auf demselben `EncryptedChannel`.
  - `native/crates/engine/src/quickshare/core/frame_io.rs:63-92, 106-111, 138-159`: `EncryptedChannel` hält keinen eigenen Lese-Zwischenpuffer; `read_raw_frame_poll` legt `let mut len_buf = [0u8; 4]` (Zeile 68) und `let mut buf = vec![0u8; len]` (Zeile 84) ausschließlich als lokale Variablen der Future an und führt nacheinander `stream.read(&mut len_buf[..1])`, `stream.read_exact(&mut len_buf[1..4])` und `stream.read_exact(&mut buf)` aus.
  - `native/crates/engine/src/quickshare/core/outbound.rs:166-167, 208-211`: Der eigene Sender sendet während der Wartezeit alle 10 s `KeepAlive`-Rahmen (und auch `KeepAlive`-ACKs auf Empfänger-Keepalives).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Klassischer Tokio-Cancel-Safety-Defekt direkt im regulären Annahmepfad: Kommt ein `KeepAlive` (oder `KeepAlive`-ACK) in mehr als einem TCP-Segment an oder erfolgt ein `Poll::Pending` nach dem ersten Längenbyte (`len_buf[..1]`) bzw. während `read_exact`, und gewinnt in diesem Moment `decision_rx` (`Accept`), werden die bereits vom Socket gelesenen Bytes zusammen mit der Future verworfen. Der nächste Aufruf `chan.recv_offline` interpretiert die verbleibenden Restbytes als neuen 4-Byte-Längenpräfix, was sofort zu einem Rahmenlängen- oder D2D-Entschlüsselungsfehler und zum Transferabbruch führt. Keine bestehende Absicherung schützt den Strom über die `select!`-Grenze.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (rein intern in `frame_io.rs`, unverändertes Wire-Format und unveränderte D2D-Sequenznummern): Einen persistenten Lesezustand (`len_buf`, `len_filled`, `body_buf`, `body_filled`, laufende `body_deadline`) direkt in `EncryptedChannel` halten, sodass `read_raw_frame_poll` und `read_raw_frame` echt cancel-safe sind und ein nach `Accept` bereits begonnener Rahmen im nächsten `recv_offline`-Aufruf vollständig weiterverarbeitet wird, ohne ein einziges Byte zu verlieren.

---

### R2-1-013 · Quick Share lehnt das Angebot wegen Platzmangels am noch nicht gewählten Ziel ab
- **Astra-Einstufung:** K1 (`P5.3`, `P4.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/core/inbound.rs:194-207, 210, 231-235, 306-319`: Vor `callbacks.on_offer(...)` (Zeile 210) prüft `run_inbound_session` in Zeilen 194-207 `storage.available_space()` gegen den Standard-Downloadordner und bricht bei `avail < plan.total_bytes` sofort mit `RESP_NOT_ENOUGH_SPACE` und `send_disconnect` ab. Erst nach `InboundDecision::Accept { download_dir_override }` (Zeilen 231-235) setzt `storage.set_download_dir(dir)` den gewählten Zielordner, worauf in Zeilen 306-319 die zweite, korrekte Prüfung auf dem Zielordner folgt.
  - `native/crates/engine/src/quickshare/os/shared/service.rs:134-160` und `native/crates/cli/src/cli/quickshare.rs:144-157`: Sowohl der Dienst (`accept_offer`) als auch die CLI (`se quickshare accept <id> --dir <pfad>`) bieten explizit eine Angebots-spezifische Zielordner-Überschreibung.
  - **Ergänzende Test-Gegenprobe:** `native/crates/engine/src/quickshare/os/shared/protocol_security_tests.rs:178-238` prüft derzeit genau die Vorab-Ablehnung vor `on_offer` (der Test übergibt `AutoDecisionCb { decision: Some(InboundDecision::Reject), .. }` an `TinyStorage` und erwartet `RESP_NOT_ENOUGH_SPACE` statt `RESP_REJECT`).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Hat das Standardlaufwerk (etwa eine kleine System-SSD) weniger freien Platz als die angebotene Übertragung, während ein zweites Laufwerk ausreichend Platz hat, erreicht das Angebot weder CLI noch GUI; die Gegenstelle erhält sofort `RESP_NOT_ENOUGH_SPACE`, und die Zielwahl per `--dir` (inklusive der bereits vorhandenen Prüfung in `inbound.rs:306-319`) ist unerreichbar. Weder `docs/ARCHITEKTUR.md` noch `docs/TODO.md` dokumentieren eine Einschränkung auf das Standardlaufwerk; die bereits vorhandene zweite Prüfung in Zeilen 306-319 belegt, dass Zielwahl-Prüfung gewollt war. Offene Angebote bleiben auch ohne Vorab-Abbruch durch `MAX_PENDING_OFFERS` und `MAX_CONCURRENT_INCOMING` begrenzt.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (kein neuer Bestätigungsdialog, da Angebote ohnehin bestätigt werden; unverändertes Protokoll `RESP_NOT_ENOUGH_SPACE`): Die harte Ablehnung ausschließlich an der vorhandenen Prüfung nach `Accept` (`inbound.rs:306-319`) belassen und den Vorabwert aus `inbound.rs:194-207` höchstens als unverbindlichen Hinweis im Angebot anzeigen. **Wichtiger Hinweis für die Umsetzung:** Der Bestandstest `protocol_security_tests.rs:178-238` muss im selben Commit angepasst werden (für `TinyStorage` mit `Accept { download_dir_override: None }` weiterhin `RESP_NOT_ENOUGH_SPACE` prüfen und einen zweiten Fall mit `Accept { download_dir_override: Some(ausreichender_ordner) }` ergänzen).

---

### R2-1-014 · Eine nach dem Angebot ersetzte Quelldatei wird als abgeschnittener neuer Inhalt versendet
- **Astra-Einstufung:** K1 (`P3.1`, `P5.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/shared/staging.rs:303-361, 386-448`: `collect_send_files` und `walk_dir_no_links` prüfen die Quelle per `symlink_metadata`, lehnen Links ab und speichern in `push_file_item` nur `OutboundSource::Path(path.to_path_buf())` und `size: meta.len()` ohne stabile Dateiidentität (Device/Inode bzw. File-Index/Volume-Serial oder `mtime`).
  - `native/crates/engine/src/quickshare/core/outbound.rs:153-216, 219-252`: Nach Versand des `IntroductionFrame` (mit `size`) wartet der Sender bis zu 60–300 s auf die Annahme durch den Empfänger.
  - `native/crates/engine/src/quickshare/core/outbound_stream.rs:193-206, 228-274`: Bei `item.size == 0` wird die Datei gar nicht erst geöffnet und ein 0-Byte-`LAST_CHUNK` gesendet. Bei `item.size > 0` öffnet `stream_file_payload` in Zeile 229 `tokio::fs::File::open(path)` erst nach Annahme (folgt dabei Symlinks — zusätzliches P3.1-Link-TOCTOU!), liest in der Schleife Zeilen 233-258 exakt `item.size` Bytes (erkennt in Zeile 244 nur Verkürzung bei `n == 0`, nicht aber Wachstum oder Dateiaustausch) und sendet in Zeilen 263-273 `CHUNK_FLAG_LAST_CHUNK`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Real erreichbar: Speichert ein Editor oder Prozess während der PIN-Bestätigung eine größere Fassung unter demselben Pfad (oder wächst die Datei), überträgt der Sender still die ersten `item.size` Bytes der neuen Fassung und markiert sie als vollständig (`Completed`). Bei einem Symlink-Austausch zwischen `collect_send_files` und `File::open` folgt Zeile 229 zudem dem Symlink entgegen `P3.1`. Keine bestehende Absicherung prüft Dateigröße, Restbytes nach `item.size` oder Dateiidentität am geöffneten Handle.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (unverändertes Protokoll, bestehende Abbruchrahmen `send_payload_canceled` + `SharingFrame::Cancel`): Bei `collect_send_files` pro Quelle stabile OS-Identitätsmerkmale (und Änderungszeit/Größe) erfassen; in `stream_file_payload` (auch für `item.size == 0`) link-sicher ohne Symlink-Verfolgung öffnen (`O_NOFOLLOW` bzw. `local_access`), am geöffneten Handle Identität und exakte Länge (`metadata().len() == item.size`) prüfen und nach dem Lesen von `item.size` Bytes mit einer 1-Byte-Probe auf echtes EOF prüfen (plus Abschluss-Metadatenabgleich vor `CHUNK_FLAG_LAST_CHUNK`). Bei Abweichung über den vorhandenen Abbruchpfad sauber abbrechen.

---

### R2-1-015 · Fehlgeschlagene Sichtbarkeitsänderung kann später im Quick-Share-Dienst wirksam werden
- **Astra-Einstufung:** K1 (`P4.1`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/shared/service.rs:74-83, 92-114, 116-132`: `set_visibility` mutiert in Zeile 76 `st.settings.visibility = visibility` **vor** `st.settings.save_to(&st.settings_path)?` (Zeile 77). Scheitert `save_to`, bricht die Funktion per `?` ab, lässt `st.settings.visibility` im Speicher aber verändert zurück. Im direkten Vergleich klont `update_settings` (Zeilen 93-108) zuerst in `next`, validiert und speichert `next` und weist `st.settings = next` erst nach erfolgreichem `save_to` zu.
  - `native/crates/engine/src/quickshare/os/shared/service_actor.rs:102-131, 181-191`: Jedes spätere `ActorMsg::Reconcile` (etwa durch `renew_discovery_lease` in `service.rs:121`, `release_discovery_lease` in Zeile 130 oder den 500-ms-Tick nach Lease-/Timer-Ablauf) liest `st.settings.effective_visibility(now)` und startet auf Basis des veränderten RAM-Werts den TCP-Listener, mDNS und BLE.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Scheitert `set_visibility(AlwaysOn)` beim Speichern (etwa volle Platte oder Schreibfehler), erhält der Nutzer eine Fehlermeldung; dennoch zeigt jeder nächste Snapshot die Sichtbarkeit als aktiv, und eine bloße Gerätesuche (`renew_discovery_lease`) aktiviert Listener, mDNS und BLE. Umgekehrt führt ein fehlgeschlagenes `set_visibility(Off)` dazu, dass `Reconcile` übersprungen wird und der Listener zunächst aktiv bleibt, während der Snapshot bereits `Off` zeigt. (Zusatzbeobachtung: `service_state.rs:118` verwirft in `sweep_temporary_visibility` das `save_to`-Ergebnis per `let _ =`.)
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Für aktivierende Sichtbarkeitswechsel analog zu `update_settings` zuerst einen Klon validieren und außerhalb bzw. geordnet speichern und `st.settings` erst nach erfolgreichem `save_to` aktualisieren (optional Schreibvorgänge per separatem Persistenz-Lock serialisieren, damit der State-Mutex während Datei-I/O nicht blockiert). Für explizites Ausschalten (`QsVisibility::Off`) die Laufzeit-Sichtbarkeit sofort per `Reconcile` beenden und einen eventuellen Persistenzfehler sichtbar als `last_error` / ausstehende Speicherung melden.

---

### R2-1-016 · Ein einzelner Accept-Fehler beendet den Empfang, während mDNS und Status ihn weiter anbieten
- **Astra-Einstufung:** K1 (`P4.2`, `P4.4`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K1 (Hoch)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/shared/service_actor.rs:31-35, 37-92, 117-168`: `reconcile` startet `accept_task` (Zeilen 138-154). In Zeilen 140-142 steht:
    `let Ok((stream, _peer)) = tcp.accept().await else { break; };`
    Bei jedem Fehler aus `tcp.accept().await` endet die Task sofort, schließt den `TcpListener` und informiert `run_actor` nicht. `listener` bleibt `Some(ActiveListener { .. })`, `reconcile` prüft in Zeile 118 nur `l.configured_port != cfg_port || l.device_name != device_name` (nie `l.accept_task.is_finished()`), mDNS-Werbung und BLE bleiben aktiv und `st.bound_port` bleibt `Some(bound_port)`.
  - `native/crates/engine/src/quickshare/os/shared/service_state.rs:297-325`: `snapshot()` berechnet `running = self.bound_port.is_some() || discovering` und meldet daher weiter `running: true` ohne Fehler.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Sehr real und praxisrelevant: Nicht nur vorübergehender Deskriptormangel (`EMFILE`/`ENFILE`), sondern bereits eine einzelne vor `accept()` abgebrochene TCP-Verbindung (`ECONNABORTED`, `ECONNRESET`, `WSAECONNRESET` — Annahme: standardmäßige POSIX-/Winsock-`accept`-Fehlercodes bei Reset im 3-Wege-Handshake) beendet den Empfangs-Task dauerhaft und still, bis der Nutzer Sichtbarkeit manuell aus- und wieder einschaltet oder den Daemon neu startet. Weder die Semaphore noch der 500-ms-Tick bemerken den beendeten Task. Kein Zusammenhang mit Hardwaretest `Q1`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Transiente `accept()`-Fehler (`ConnectionAborted`, `ConnectionReset`, `Interrupted`, `WouldBlock` sowie Deskriptor-/Pufferengpässe `EMFILE`/`ENFILE`/`ENOBUFS`/`ENOMEM`) mit begrenztem Backoff (etwa 50–500 ms) behandeln, ohne die Schleife zu verlassen. Bei endgültigem Listener-Fehler eine neue interne `ActorMsg::ListenerEnded { error }` an `run_actor` senden (und im 500-ms-Tick zusätzlich `l.accept_task.is_finished()` prüfen), `bound_port` und mDNS sauber zurücksetzen und bei weiterhin aktiver Sichtbarkeit kontrolliert neu binden.

---

### R2-1-017 · Ein wiederholter Exec-Start entfernt die Audit-Zuordnung des bereits laufenden Jobs
- **Astra-Einstufung:** K2 (`P4.2`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/exec_admission.rs:331-357`: `admit_and_serve_start` ruft in Zeile 332 `exec_audit::note_start(&start.exec_id, StartAccess { .. })` **vor** `registry.prepare(...)` (Zeile 346) auf und ruft in Zeilen 352-354 bei jedem Ergebnis ungleich `Ok(ExecAdmission::Prepared(_))` sofort `exec_audit::forget_start(&start.exec_id)` auf.
  - `native/crates/engine/src/share/core/exec_registry.rs:159-199`: `prepare` liefert bei bereits laufender `exec_id` `Ok(ExecAdmission::AlreadyRunning(_))` (bei gleicher Identität und gleichem Digest) oder `Err(ExecRegistryError::DuplicateMismatch)` (bei abweichender Identität oder abweichendem Digest).
  - `native/crates/engine/src/share/os/shared/exec_audit.rs:54, 106-138, 259, 269-278`: `NOTED_STARTS` ist allein nach `ExecId` geschlüsselt. `note_start` ersetzt den vorhandenen Eintrag; `forget_start` entfernt ihn. Beim Abschluss (`exec_job.rs:361, 370-375`) liest `record(AuditEvent::Finished { .. })` über `noted_start(&view.exec_id, true)` und setzt `capability`, `account_profile` und `approval` (Zeilen 259, 269-277).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Trifft während eines laufenden Jobs eine Wiederholung derselben `exec_id` (oder eine Kollision eines weiteren berechtigten Peers) ein, verhindert `ExecRegistry` zwar den Doppelstart, doch Zeile 332 überschreibt und Zeile 353 löscht den Eintrag des laufenden Originals aus `NOTED_STARTS`. Die spätere `finished`-Auditzeile verliert dadurch neben `account_profile` und `approval` auch `capability` (Zeile 259). Keine bestehende Absicherung oder dokumentierte Ausnahme.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (unveränderte `ExecId`, unveränderte Audit-Felder und Replay-Semantik): `exec_audit::note_start` erst innerhalb des `Ok(ExecAdmission::Prepared(reservation))`-Zweigs (`exec_admission.rs:356`) aufrufen — oder noch sauberer `StartAccess` direkt im `JobLaunch`/`ExecReservation`-Objekt mitführen, sodass weder globale Tabellen-Kollisionen noch `MAX_NOTED_STARTS`-Verdrängungen (64 Einträge in `exec_audit.rs:42`) die Zuordnung eines laufenden Jobs löschen können.

---

### R2-1-018 · Exec-Audit verliert Schreib- und Rotationsfehler ohne Diagnose
- **Astra-Einstufung:** K2 (`P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/exec_job.rs:112-117, 361, 370-375`: `run_contained_job` und `audit_finished` rufen `exec_audit::record` auf.
  - `native/crates/engine/src/share/os/shared/exec_audit.rs:11, 133-145`: `record` verwirft den Rückgabewert von `files::append(...)` per `let _ =` (Zeile 140). (Dasselbe Muster besteht in `native/crates/engine/src/share/os/shared/access_audit.rs:106-109` mit `let _ = exec_audit::append_access(...)`.)
  - `native/crates/engine/src/share/os/shared/exec_audit_files.rs:41-70`: `append_rotating` meldet Verzeichnis-, Öffnungs-, Rotations- (`std::fs::rename` in Zeile 64), Schreib- und Flush-Fehler sauber als `io::Result<()>`, die jedoch beim Aufrufer vollständig verworfen werden.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Der Kommentar in `exec_audit.rs:11` (*„Writing is best effort: a full disk never blocks or fails an execution.“*) begründet richtigerweise, dass ein laufender Exec-Auftrag nicht an einer vollen Platte scheitert, erfordert aber kein spurloses Verschlucken des Fehlers. Bei dauerhaft nicht beschreibbarem Audit-Verzeichnis, fehlenden Rechten oder blockierter Rotation fehlen Audit-Einträge ohne jeden Hinweis in Status, Diagnose oder Log — ein klarer `P5.2`-Mangel.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (Best-Effort-Verhalten für Exec bleibt unverändert, kein Job wird blockiert oder abgebrochen, Audit-JSON-Format unverändert): In `exec_audit.rs` (und analog `access_audit.rs`) bei Fehler von `files::append` / `append_access` einen begrenzten, geheimnisfreien letzten Fehlerzustand (Vorgang, Dateiklasse, `io::ErrorKind`/Ursache, Fehlerzähler, Zeitstempel) atomar/unter Mutex merken, auf `stderr`/Daemon-Log gedrosselt melden und über bestehende Diagnosepfade auslesbar machen; beim nächsten erfolgreichen Schreiben zurücksetzen.

---

### R2-1-019 · Quick-Share-Start verwechselt unlesbare Bestandskonfiguration mit Erststart
- **Astra-Einstufung:** K2 (`P1.1`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/core/settings.rs:86-91, 99-121`: `QuickShareSettings::load_from` liefert nur bei `ErrorKind::NotFound` `Ok(Self::default())` und gibt Lese-, Typ-, Größen-, JSON- und Validierungsfehler als `Err(...)` zurück.
  - `native/crates/engine/src/quickshare/os/shared/service.rs:38-47, 74-83, 85-114`: `start_with_settings_path` ersetzt jeden Fehler aus `load_from(&settings_path)` in Zeile 42 per `.unwrap_or_default()`, ohne den Fehler zu vermerken. Spätere Aufrufe von `set_visibility` oder `update_settings` schreiben den gesamten default-initialisierten Datensatz über `save_to(&st.settings_path)?`.
  - **Ergänzende Aufrufer-Gegenprobe (`daemon`):** `native/crates/engine/src/daemon/os/shared/ipc_host_quickshare.rs:197-208` startet bei einem kalten `SetVisibility` (außer `Off`) per `ensure_started()` → `start_with_settings_path` und ruft direkt im Anschluss `svc.set_visibility(visibility)?` auf — eine unlesbare oder beschädigte `quickshare.json` wird damit bereits im selben IPC-Aufruf mit Standardwerten für `device_name`, `download_dir`, `listen_port` und `ble_enabled` überschrieben. Im Kontrast dazu propagiert der Offline-Pfad in `ipc_host_quickshare.rs:81-84` (`offline_snapshot`) und `273` (`UpdateSettings` bei gestopptem Dienst) den Fehler von `load_from`.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Sowohl bei vorübergehender Unlesbarkeit (etwa Datei-Lock/Virenscanner unter Windows — Annahme: temporärer Zugriffsfehler beim Start) als auch bei beschädigter Datei werden unbeteiligte Benutzereinstellungen (`device_name`, `download_dir`, `listen_port`, `ble_enabled`) still vernichtet. Widerspricht `P1.1` und `P5.2`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (echter Erststart ohne `quickshare.json` liefert weiterhin `Ok(Default)` ohne Dialog): In `ServiceSharedState` ein Flag/Feld `settings_load_error: Option<String>` speichern (und in `last_error` sichtbar machen). Vor jeder Mutation in `set_visibility` oder `update_settings` bei gesetztem `settings_load_error` zuerst `QuickShareSettings::load_from(&st.settings_path)` erneut versuchen: Gelingt das Nachladen (vorübergehender Fehler), die gewünschte Feldänderung auf die realen Bestandsdaten anwenden; bleibt die Datei unlesbar oder beschädigt, das Überschreiben verweigern und den konkreten Ladefehler zurückgeben.

---

### R2-1-020 · Der BLE-Status folgt dem angeforderten Modus statt dem Lebenszyklus der Ankündigung
- **Astra-Einstufung:** K2 (`P4.4`, `P5.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/quickshare/os/linux_os/ble.rs:18-51, 81-99`: Die BlueZ-D-Bus-Methode `FastInitAdvertisement::release(&self)` (Zeile 44) ist leer. Zudem verwirft `PlatformBleHandle::stop` (Zeilen 90-98) sowohl Fehler von `UnregisterAdvertisement` als auch von `object_server().remove(...)`.
  - `native/crates/engine/src/quickshare/os/shared/ble.rs:27-56`: `BleAdvertiser::set_mode` setzt `self.status = QsBleStatus::Active { mode }` nach `start`, kehrt bei `desired == Some(*current)` sofort zurück (Zeilen 34-38) und setzt bei `desired == None` bedingungslos `QsBleStatus::Inactive` (Zeile 44).
  - `native/crates/engine/src/quickshare/os/shared/service_actor.rs:181-192`: Übernimmt `ble.status()` direkt in `ServiceSharedState.ble_status`.
  - `native/crates/engine/src/quickshare/os/windows/ble.rs:20-34, 52-59`: `PlatformBleHandle::stop` (Zeilen 27-33) verwirft sowohl `publisher.Stop()`-Fehler als auch den `spawn_blocking`-JoinError per `let _ =`. (Kleine Zeilenpräzisierung zu Astra: `stop` liegt auf Zeilen 27-33, `start_sync` auf 36-60.)
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Vollständig real: Ruft BlueZ bei Adapter-Ausschalten, Suspend/Resume, `bluetoothd`-Neustart oder Slot-Verdrängung `LEAdvertisement1.Release()` auf (Annahme: dokumentiertes BlueZ-D-Bus-Lebenszyklusverhalten), bleibt `BleAdvertiser` dauerhaft auf `Active` stehen und registriert bei späterem `reconcile` nicht neu. Unter Windows bleiben `Stop`-Fehler ungemeldet. Dies sind Code-Lücken im vorhandenen Callback und in der Fehlerbehandlung, nicht die fehlende Funk-Hardwareprüfung aus TODO `Q1`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (unveränderte BLE-Nutzdaten `0xFE2C`, keine neuen OS-Rechte, LAN-Quick-Share bleibt bei fehlendem BLE unberührt): Bei `PlatformBleHandle::start` unter Linux eine Generations-ID + Benachrichtigungskanal (`mpsc`/`ActorMsg::BleReleased(gen)`) an `FastInitAdvertisement::release` binden (und unter Windows optional `StatusChanged` abfragen/beobachten), bei passender Generation `active` räumen, Status aktualisieren und bei weiterhin gewünschtem Modus kontrolliert (mit Backoff) neu anmelden; `PlatformBleHandle::stop` gibt `Result<(), String>` zurück, sodass Stop-Fehler in Diagnose/`ble_status` sichtbar werden.

---

### R2-1-021 · Die UNC-Registry behält auch endgültig getrennte und fehlgeschlagene Ziele
- **Astra-Einstufung:** K2 (`P4.2`, `P4.3`)
- **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Schweregrad:** **`K3 (Niedrig)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/net/core/net.rs:74-84, 107-114, 146-169, 192-207, 254-300`: `registry()` hält ein prozessweites `OnceLock<Registry>` mit `entries: Mutex<HashMap<String, Arc<Entry>>>`. `Registry::connect` trägt jede normalisierte UNC-Wurzel via `entries.entry(key).or_insert_with(...)` ein (Zeilen 162-165). Weder bei fehlgeschlagener Verbindung (`Entry::acquire`, Zeilen 200-204 → `Lifecycle::Disconnected`) noch nach erfolgreicher Trennung (`Entry::release`, Zeilen 287-289 → `Lifecycle::Disconnected`) existiert irgendein `entries.remove(...)`.
  - **Ergänzende Aufrufer-Gegenprobe:** `native/crates/cli/src/cli/target.rs:332` ruft `NetConnection::connect` auch aus langlebigen Prozessen wie `se mcp` auf (unter Linux/Android fügt `Registry::connect` den Eintrag ebenfalls vor dem `Unsupported`-Fehler ein).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Der fehlende Cleanup ist real.
  - **Begründung der Abstufung von `K2` auf `K3`:** Es werden keine Betriebssystem-Handles, keine offenen WNet-Sitzungen (diese werden beim `Drop` korrekt getrennt) und keine Threads geleakt — lediglich kleine `Entry`-Strukturen (~200 Bytes pro eindeutiger `\\server\share`-Wurzel). Da UNC-Ziele nur durch lokale Benutzeraktionen oder lokale MCP-Aufrufe (nicht durch unauthentifizierte Netzwerk-Peers) entstehen, wächst die Map in der Praxis nur auf wenige Kilobyte. Eine fehlende Aufräumhygiene mit so geringer praktischer Auswirkung gehört in `K3 (Niedrig)` statt `K2`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (erhält zwingend die getesteten Garantien in `net_lifecycle_tests.rs:99-255`, insbesondere fail-closed bei fehlgeschlagenem Disconnect und Serialisierung von `Disconnecting` → `Connecting`): Beim Übergang nach `Lifecycle::Disconnected` (oder beim periodischen Ausdünnen unter `self.entries`-Lock ohne Plattform-I/O) nur solche Einträge entfernen, deren `Arc::strong_count(&entry) == 1` ist (nur noch von der Map gehalten, also weder aktive Leases noch wartende `acquire`-Aufrufer) und deren Zustand nach Lock-Reihenfolge `entries` → `entry.state` `Lifecycle::Disconnected` ist.

---

### R2-1-022 · Der Exec-Kern bestimmt Betriebssystem, Hilfsprogramm und Shell-Variante selbst
- **Astra-Einstufung:** K2 (`P2.2`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K2 (Mittel)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/exec_host_options.rs:69-79, 146-153, 182-248`: Im `core/`-Modul liest `elevation_host()` direkt `std::env::consts::OS` (Zeile 78). `wrap_elevated` bestimmt über `std::env::current_exe()` und `exe_suffix(os)` (`.exe` vs. `""`, Zeilen 197, 242-248) den Pfad des Nachbarprogramms `se`, prüft `["HOME", "USERPROFILE"]` (Zeile 199) und verzweigt anhand `if os == "windows"` auf `--cmd-line` vs. Unix-`SHELL`/`/bin/sh -c` (Zeilen 220-230). Zusätzlich ruft `share_folder_on_disk` (Zeile 147) direkt `disk.is_dir()` auf.
  - `native/crates/engine/src/share/core/exec_platform.rs:119-127`: Übergibt `std::env::consts::OS` aus dem Kern in `wrap_elevated`, obwohl alle übrigen OS-Fähigkeiten in derselben Datei (Zeilen 197-228: `provider_status`, `program_search`, `terminal_supported`, `run_as_supported`, `resolve_shell`, `resolve_account`) bereits sauber hinter `super::platform_exec` (`share/os/{windows,linux_os,android}/`) liegen.
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Eindeutige Verletzung von `P2.2` (`review-parameter.md:44-46`) und `AGENTS.md` (*„Pass OS facts into `core` as typed values or traits instead of letting `core` discover the OS itself.“*). Kein funktionaler Defekt im Ist-Verhalten, aber ein klar belegter Architektur-/Schichtgrenzen-Befund, der exakt der Definition von `K2 (Mittel)` in `review-parameter.md:138` entspricht.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform (identische Feature-Liste, Argumentvektoren und Nutzerfreigaben auf Linux, Windows und Android): `elevation_supported() -> bool`, `elevated_helper_path() -> io::Result<PathBuf>` und das typisierte Shell-Wrapping (`elevated_shell_args(...)`) als Funktionen in `super::platform_exec` (`share/os/{linux_os,windows,android}/`) bereitstellen und als typisierte Fakten an die reine Logik in `exec_host_options.rs` übergeben.

---

### R2-1-023 · Exec-Domänentypen und umfangreicher Testblock überschreiten zusammen das Dateilimit
- **Astra-Einstufung:** K3 (`P2.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K3 (Niedrig)`**
- **Verifizierte Quelltext-Belege:**
  - `native/crates/engine/src/share/core/exec_types.rs`: exakt **521 Zeilen** und **18.325 Bytes** (unter 50 KiB, aber über 500 Zeilen).
  - Zeilen 1–279: Produktivcode (`ExecId`, `ExecCommand`, `ExecStart`, `ExecPrincipal`, `ExecAuthorization`, `ExecTerminal`, `ExecLifecycleState`, `ExecJobView`, `ExecProviderStatus`, Validierung).
  - Zeilen 281–521: Eingebetteter `#[cfg(test)] mod tests` (241 Zeilen reiner Testcode).
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - Überschreitet die 500-Zeilen-Grenze aus `P2.3` (`review-parameter.md:48, 139`). Korrekt als bestehende Wartungsschuld (`K3`) beim nächsten fachlichen Eingriff eingestuft.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Beim nächsten Eingriff `mod tests` unverändert per `#[cfg(test)] #[path = "exec_types_tests.rs"] mod tests;` auslagern (beide Dateien dann deutlich unter 500 Zeilen) und die zugehörigen Zeilen in `docs/tests/register.tsv` im selben Commit aktualisieren (`native/test-register.py`).

---

### R2-1-024 · Discovery, Pairing und Ablehnungsübersetzung teilen eine 576-zeilige Serverdatei
- **Astra-Einstufung:** K3 (`P2.3`)
- **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Schweregrad:** **`K3 (Niedrig)`**
- **Verifizierte Quelltext-Belege:**
  - `share-server/src/discovery.rs`: exakt **576 Zeilen** und **18.691 Bytes** (unter 50 KiB, aber über 500 Zeilen).
  - Zeilen 40–168: `publish`, `unpublish`, `list`; Zeilen 170–351: `start_pairing`, `pairing_packet`, `cancel_pairing`; Zeilen 353–449: `prune_expired`, `cleanup_client_locked`, `upsert_offer_locked`, `finish_exchange`; Zeilen 451–471: `require_capability`; Zeilen 473–576: `send_rejection`, `safe_correlation_id`, `bounded_safe_message`, `classify_publish_rejection`, `classify_start_rejection`, `classify_packet_rejection`, `send_all`. (Kleine Zeilenpräzisierung zu Astra: `list` endet auf 168, `cancel_pairing` auf 351, `finish_exchange` auf 449.)
- **Prüfung auf Auslösepfad, Guards und Entscheidungen:**
  - `review-parameter.md:4` schließt `share-server/` ausdrücklich in den Geltungsbereich ein; die 576 Zeilen überschreiten die 500-Zeilen-Grenze aus `P2.3` (`K3`). Korrekt als Wartungsschuld beim nächsten Eingriff eingeordnet; kein Verstoß gegen `E19`.
- **P1-Prüfung & P1-sicherer Fix-Hinweis:**
  - Vollständig P1-konform: Beim nächsten Eingriff den Ablehnungs- und Klassifikationsblock (Zeilen 473–576, plus `RejectionContext` aus Zeilen 21–38 und `MAX_REJECTION_MESSAGE_BYTES` aus Zeile 19) in ein privates Teilmodul (etwa `share-server/src/discovery_rejections.rs`) auslagern; Meldungen, Längenlimits, Korrelations-IDs und Lock-Grenzen bleiben byte- und verhaltensgleich.

---

## Offene Punkte & Übergabehinweise für die Umsetzungsplanung

1. **Keine K0-Blocker im Bereich R2-1:** Der einzige Erstprüfer-`K0` (`R2-1-001`) wurde nach Quelltext- und Auslösepfadprüfung auf `K1` abgestuft.
2. **13 bestätigte/finale K1-Befunde mit hoher Praxisrelevanz:** Schwerpunkt liegt klar in `quickshare/` (9 × K1: `R2-1-008` bis `R2-1-016`), ergänzt durch 2 × `share-server/` (`R2-1-003`, `R2-1-004`), 1 × `share/` (`R2-1-005`) und 1 × `net/` (`R2-1-001`).
3. **Zwei wichtige Test-/Aufrufer-Wechselwirkungen aus der Verifikation:**
   - Bei `R2-1-013` muss `native/crates/engine/src/quickshare/os/shared/protocol_security_tests.rs:178-238` gemeinsam mit der Verlagerung der harten Speicherplatzprüfung nach `Accept` angepasst werden.
   - Bei `R2-1-002` sollte neben dem PowerShell-Rollback in `ics.rs` auch `native/crates/engine/src/daemon/os/shared/lan_uplink_operations.rs:21` geprüft werden, da `reconcile_at_start` aktuell nur `private_sharing_active` abfragt und einen nach Neustart halb aktivierten `public`-Adapter (`ICS_PUBLIC`) sonst nicht bereinigt.
   - Bei `R2-1-004` sollte neben `IdleOutbox::tick` (`Keepalive`) im selben Zug `IdleOutbox::set_idle(false, ...)` (`IdleAck`, `share-server/src/idle_outbox.rs:121-131`) mit behoben werden.
   - Bei `R2-1-007` darf eine Korrektur auf keinen Fall `CopyBudget::hold` blockierend machen oder Tunnel-/Stream-Limits (`MAX_TCP_TUNNELS`/`MAX_TCP_STREAMS`) absenken (`P1`-Schutz).
4. **Unverändert außerhalb statischer Verifikation:** Reale Hardwareprüfungen `21f` (Windows ICS / Linux NetworkManager+dnsmasq auf echtem Router-less-Link) und `Q1` (Quick Share LAN+BLE gegen ein physisches Android-Smartphone) sowie eventuelle direkte Aufrufer aus `native/crates/gui/` und `native/crates/mobile/` (außerhalb des Lesebereichs von V2-1).
