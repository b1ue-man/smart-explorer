# R1-1-SEC · Defensiver Krypto-, Confinement-, DACL- und FFI-Hardening-Audit für `native/crates/core` (Carbon)

**Welle / Einheit:** `R1-1-SEC` (`agy` / `gemini-4-carbon`, Effort `high`)  
**Rolle:** Defensiver Krypto-, Confinement-, DACL- und FFI-Auditor (Ergänzungs-Audit zu `R1-1` / `V1-1`)  
**Quellstand:** 24.12.2026 · Basis-Release `v0.5.231` (HEAD `45209f42`)  
**Maßstab:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` (`P1`, `P2`, `P3`, `P4`, `P5`, `P8`), `docs/ARCHITEKTUR.md`, `docs/TODO.md`  
**Geprüfter Quelltextumfang (vollständig gelesene 121 Dateien im erlaubten Lesebereich: 119 `.rs`-Dateien, `Cargo.toml` und 1 Testvektor-Datei):**
- `native/crates/core/Cargo.toml` (1 Datei)
- `native/crates/core/src/support_dirs.rs` (1 `.rs`-Datei)
- `native/crates/core/src/cryptomator/` (19 `.rs`-Dateien + `core/testdata/siv_mode_512.txt`: 20 Dateien)
- `native/crates/core/src/creds/` (19 `.rs`-Dateien)
- `native/crates/core/src/local_access/` (65 `.rs`-Dateien)
- `native/crates/core/src/host/` (15 `.rs`-Dateien)

**Prüfmethode und Prüfgrenze:** Statische, zeilengenaue Quelltext-, Spezifikations-, Invarianten- und FFI-Prüfung sämtlicher 121 Dateien im freigegebenen Bereich von `native/crates/core/`. Gemäß Zero-Compute-Vorgabe wurden keine Compiler-, Build-, Cargo-, Test- oder Laufzeitbefehle ausgeführt und keine Dateien außerhalb des erlaubten Lesebereichs geöffnet. Wo Aufrufer außerhalb von `native/crates/core/src/{local_access,creds,cryptomator,host}` und `support_dirs.rs` liegen, ist diese Sichtgrenze ausdrücklich benannt. Jede Annahme ist mit `Annahme:` gekennzeichnet.

**Abgrenzung zu `V1-1` (`R1-1-001` bis `R1-1-020`):** Alle 20 Befunde aus `docs/plaene/2026-12-24-vollreview/verifikation/V1-1-core-storage-neon.md` wurden vorab abgeglichen. Insbesondere die bereits in `V1-1` bestätigten Punkte `R1-1-007` (nachträglicher `sync_directory`-Fehler nach abgeschlossenem `rename`/`unlink` in `support_dirs.rs:107`, `creds/os/linux_file_store_fs.rs:246` und `creds/os/linux_file_store.rs:149`) sowie `R1-1-018` (fehlende Kindprozess- und Reader-Thread-Bereinigung bei frühen Fehlern und Timeouts in `creds/os/linux_systemd_creds.rs:114–148`) werden hier nicht erneut als Befund geführt.

---

## 1. Ergebnisübersicht

### Verteilung nach Schweregrad

| Schweregrad | Anzahl | Befund-IDs (vollständige Liste) |
|---|---:|---|
| `K0 (Blocker)` | 0 | keine |
| `K1 (Hoch)` | 5 | `R1-1-SEC-001`, `R1-1-SEC-002`, `R1-1-SEC-003`, `R1-1-SEC-004`, `R1-1-SEC-005` |
| `K2 (Mittel)` | 7 | `R1-1-SEC-006`, `R1-1-SEC-007`, `R1-1-SEC-008`, `R1-1-SEC-009`, `R1-1-SEC-010`, `R1-1-SEC-011`, `R1-1-SEC-012` |
| `K3 (Niedrig)` | 0 | keine (alle 119 Rust-Quelldateien und `Cargo.toml` liegen unter 500 Zeilen und unter 50 KiB; Maximum: `cryptomator/core/vectors_tests.rs` mit 495 Zeilen und 18.232 Bytes) |
| **Gesamt** | **12** | `R1-1-SEC-001` bis `R1-1-SEC-012` |

### Kompakttabelle aller 12 Befunde (sortiert `K0` → `K1` → `K2` → `K3`)

| ID | Grad | Parameter | Modul / Datei | Kurzbeschreibung |
|---|---|---|---|---|
| `R1-1-SEC-001` | `K1` | `P4.1`, `P4.2`, `P5.2` | `local_access/os/linux/quarantine.rs` | `QuarantinedChild::move_to` und `QuarantinedChild::restore` lassen leere `0700`-Verzeichnisse `.held.se-recycle-<16hex>` dauerhaft im Elternverzeichnis zurück und blockieren `rmdir` mit `ENOTEMPTY`. |
| `R1-1-SEC-002` | `K1` | `P1.1`, `P3.2`, `P4.1`, `P4.4` | `creds/os/linux_file_store_keys.rs`, `linux_file_store_migrate.rs` | Unvalidierter Prozess-Cache `KEYS` liefert nach Store-Reset oder Backup-Restore einen veralteten `DataKey`, versiegelt neue `.secret`-Dateien ohne `keyring-v2` und macht sie nach Prozessende dauerhaft unentschlüsselbar. |
| `R1-1-SEC-003` | `K1` | `P1.1`, `P3.1`, `P5.3` | `local_access/os/windows/image_lock.rs`, `private_security.rs`, `creds/os/private_storage_windows.rs` | Pauschale `FILE_ATTRIBUTE_REPARSE_POINT`-Bitprüfung weist reguläre Daten-Reparse-Points (CompactOS/WOF, NTFS-Deduplizierung, Cloud-Dateien) bei UAC-Image-Lock und privaten App-Dateien fälschlich als Verknüpfung ab. |
| `R1-1-SEC-004` | `K1` | `P4.1`, `P4.2`, `P5.3` | `local_access/os/windows/private_access.rs`, `private_security.rs`, `support_dirs.rs` | Inkompatible `FILE_SHARE_*`-Flags bei `open_private_child(..., false)` und Drop-Reopen-Rennen in `open_private_lock` erzeugen unter Windows vermeidbare `ERROR_SHARING_VIOLATION`-Abbrüche bei parallelem Lesen/Schreiben/Locken. |
| `R1-1-SEC-005` | `K1` | `P3.1`, `P5.3` | `local_access/os/windows/directory_handle.rs` | Windows-Read-Broker (`from_root_pins` und `from_pins`) scheitert bei Ordner-gemounteten Volumes ohne Laufwerksbuchstaben (`U16`) an der Handle-Anzahl (`expected + 1`) und an fehlender Mount-Ordner-Ausnahme in `validate_directory`. |
| `R1-1-SEC-006` | `K2` | `P4.2`, `P5.3` | `creds/os/linux_file_store_fs.rs` | Blockierendes `libc::flock(LOCK_EX)` ohne `EINTR`-Wiederholschleife bricht Geheimniszugriffe bei Signalzustellung (`SIGCHLD`, Android-ART-Threadsignale) vorzeitig ab. |
| `R1-1-SEC-007` | `K2` | `P2.4`, `P4.1`, `P5.3` | `local_access/os/linux/{confined.rs,directory_handle.rs}`, `creds/os/{private_storage_unix.rs,linux_file_store_fs.rs}` | Handle-gebundene und private Datei-Öffner unter Linux/Android lassen `O_NONBLOCK` auf synchron genutzten `std::fs::File`-Deskriptoren aktiv (anders als `open_regular` in `linux_os.rs:157–167`). |
| `R1-1-SEC-008` | `K2` | `P3.1`, `P4.1` | `local_access/os/windows/confined.rs` | `ConfinedDirectory::open_file` entfernt im Schreib-Fallback temporär `FILE_ATTRIBUTE_READONLY`, bevor `nNumberOfLinks == 1` geprüft wird, und verändert dadurch kurzzeitig extern geteilte Hardlink-Inodes. |
| `R1-1-SEC-009` | `K2` | `P3.1`, `P4.1` | `creds/os/{linux_file_store_migrate.rs,linux_systemd_creds.rs,private_storage_unix.rs}` | Pfadbasierte Operationen (`std::fs::read_dir(path)`, `std::fs::metadata(directory)`, `std::fs::canonicalize(parent)` über App-Unterordner) umgehen punktuell die bereits geöffneten Verzeichnis-Deskriptoren. |
| `R1-1-SEC-010` | `K2` | `P3.2` | `cryptomator/core/content_stream.rs`, `creds/os/{linux_file_store.rs,linux_file_store_fs.rs}` | Klartext-Reste verbleiben nach `Vec::drain(..length)` in der freien Kapazität von `EncryptingWriter::pending` sowie in unzeroisierten `Vec<u8>`-Kopien beim Lesen von `creds`-Einträgen. |
| `R1-1-SEC-011` | `K2` | `P2.4`, `P3.3`, `P4.1`, `P5.3` | `local_access/os/windows/{elevation.rs,pipe.rs}` | `elevation::request_access` behandelt `RPC_E_CHANGED_MODE` auf MTA-Threads als Fehler und legt die Single-Instance-Pipe vor dem UAC-Dialog mit Standard-DACL (`null()`) an (lokales Pipe-Squatting-DoS). |
| `R1-1-SEC-012` | `K2` | `P3.1`, `P3.4`, `P5.3` | `host/os/windows_process.rs` | `run_elevated_hidden` und `windows_quote_arg` weisen innere NUL-Zeichen (`\0`) nicht ab (stille `PCWSTR`-Trunkierung bei `ShellExecuteExW`), quoten `\r` nicht und konvertieren `program` verlustbehaftet über `to_string_lossy()`. |

---

## 2. Detaillierte Befunde (P8-Format)

### R1-1-SEC-001 · Linux/Android `QuarantinedChild::move_to` und `restore` hinterlassen dauerhaft leere `.held.se-recycle-<16hex>`-Ordner

1. **ID**: `R1-1-SEC-001`
2. **Parameter**: `P4.1`, `P4.2`, `P5.2`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/linux/quarantine.rs:44–48` (`DirectoryHandle::quarantine_regular_child` legt via `self.private_quarantine_directory()?` einen Unterordner `.held.se-recycle-<16hex>` mit Modus `0700` im Elternverzeichnis `self` an und verschiebt die Zieldatei als `content` hinein)
   - `native/crates/core/src/local_access/os/linux/quarantine.rs:99–115` (`DirectoryHandle::private_quarantine_directory`)
   - `native/crates/core/src/local_access/os/linux/quarantine.rs:128–141` (`QuarantinedChild::restore` verschiebt `content` per `rename_no_replace` zurück nach `&self.original`, setzt `self.active = false` und gibt `Ok(())` zurück, ohne `self.directory` zu löschen)
   - `native/crates/core/src/local_access/os/linux/quarantine.rs:145–154` (`QuarantinedChild::dispose` löscht `content` und entfernt anschließend den leeren Ordner mit `self.parent.remove_empty_child(name, self.directory.clone())`)
   - `native/crates/core/src/local_access/os/linux/quarantine.rs:158–170` (`QuarantinedChild::move_to` verschiebt `content` per `rename_no_replace` in `target`, setzt `self.active = false` und gibt `Ok(())` zurück, ohne `self.directory` zu löschen)
   - Gegenprobe Windows: `native/crates/core/src/local_access/os/windows/quarantine.rs:121–122` benennt die Datei selbst direkt in `.held.se-recycle-<hex>` um und legt keinen Unterordner an.
5. **Realer Auslösepfad & Auswirkung**:
   - Auf Linux und Android führt jeder Papierkorb-Verschiebevorgang (`QuarantinedChild::move_to`, genutzt für Host-Papierkorb und App-Papierkorb) sowie jeder abgebrochene oder zurückgerollte Lösch-/Ersetzungsvorgang (`QuarantinedChild::restore`) dazu, dass zwar die Datei `content` aus `.held.se-recycle-<16hex>` herausbewegt wird, das leere `0700`-Verzeichnis `.held.se-recycle-<16hex>` jedoch dauerhaft im ursprünglichen Elternverzeichnis verbleibt.
   - Sichtbare Auswirkungen im regulären Betrieb:
     1. In Nutzer-, Projekt- und Sync-Arbeitsbäumen sammeln sich versteckte `.held.se-recycle-<16hex>`-Verzeichnisse an, die bei aktivierter Anzeige versteckter Dateien, in Git-Arbeitsbäumen und in nachfolgenden Verzeichnis-Scans auftauchen.
     2. Soll im selben Löschlauf oder durch den Nutzer anschließend das eigentlich geleerte Elternverzeichnis entfernt werden (`DirectoryHandle::remove_empty_child` bzw. `unlinkat(..., AT_REMOVEDIR)`), schlägt das Löschen deterministisch mit `ENOTEMPTY` fehl, weil `.held.se-recycle-<16hex>` noch als Kindverzeichnis existiert.
6. **Prüfung auf bestehende Absicherung**:
   - `QuarantinedChild` implementiert kein `Drop`, das `self.directory` entfernt (ein blindes Löschen im `Drop` wäre bei aktivem Inhalt unsicher; für `self.active == false` nach erfolgreichem `restore()` oder `move_to()` ist der Ordner jedoch garantiert leer).
   - Die bestehenden Tests in `native/crates/core/src/local_access/directory_handle_tests.rs:148–201` (`quarantine_restores_without_replacing_new_occupant` und `quarantine_moves_into_checked_directory_on_same_device`) prüfen nach `restore()` und `move_to()` ausschließlich Dateiinhalt und Existenz von Original- bzw. Zieldatei, listen aber das Elternverzeichnis `fixture.path()` nicht auf.
   - Weder `docs/ARCHITEKTUR.md` noch `docs/TODO.md` dokumentieren zurückbleibende `.held.se-recycle-*`-Ordner als gewolltes Verhalten; `discard_empty_capture` (`quarantine.rs:79–97`) und `dispose` (`quarantine.rs:152–153`) belegen im Gegenteil die Absicht, leere Capture-Ordner unmittelbar wieder über `remove_empty_child` zu entfernen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `QuarantinedChild::restore` (`quarantine.rs:139–140`) und `QuarantinedChild::move_to` (`quarantine.rs:168–169`) direkt nach erfolgreichem `rename_no_replace` und `self.active = false` den nun leeren Capture-Ordner über den bereits geöffneten Eltern- und Kind-Deskriptor aufräumen:
     ```rust
     if let Some(folder_name) = self.directory.path.file_name() {
         let _ = self.parent.remove_empty_child(folder_name, self.directory.clone());
     }
     ```
   - Wichtig für `P4.1` (Reversibilität): Da die Nutzdatei zu diesem Zeitpunkt bereits am Zielort (`self.original` bzw. `target/name`) veröffentlicht ist, darf ein etwaiger Aufräumfehler des leeren Hilfsordners nicht als Fehler von `restore()` oder `move_to()` zurückgegeben werden, damit Aufrufer die bereits verschobene Datei nicht fälschlich als nicht verschoben werten; `remove_empty_child` prüft zudem über Device/Inode (`remove.rs:84–96`) und `AT_REMOVEDIR`, dass niemals ein nicht-leerer oder fremder Ordner gelöscht wird.
   - **P1-Nachweis**: Keine Änderung an Persistenzformaten (`P1.1`), keine Nutzerabfragen (`P1.2`), keine Protokolländerung (`P1.3`), kein Einfluss auf den Updatepfad (`P1.4`).

---

### R1-1-SEC-002 · Unvalidierter Prozess-Cache `KEYS` in `creds` versiegelt Geheimnisse nach Store-Reset oder Backup-Restore ohne `keyring-v2` unter einem verlorenen RAM-Schlüssel

1. **ID**: `R1-1-SEC-002`
2. **Parameter**: `P1.1`, `P3.2`, `P4.1`, `P4.4`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/core/src/creds/os/linux_file_store_keys.rs:15` (`static KEYS: Mutex<Option<HashMap<PathBuf, DataKey>>> = Mutex::new(None);`)
   - `native/crates/core/src/creds/os/linux_file_store_keys.rs:25–41` (`load()` prüft in Zeile 30–32 `if let Some(key) = cached(path) { return Ok(StoreKey::Ready(key)); }` **bevor** `open_entry(directory, DESCRIPTOR_NAME, false)` auf `keyring-v2` zugreift)
   - `native/crates/core/src/creds/os/linux_file_store_keys.rs:44–70` (`load_or_create()` übernimmt `StoreKey::Ready(key)` aus `load()` ungeprüft und erzeugt deshalb keine `keyring-v2`, solange `KEYS` einen Eintrag für `path` hält)
   - `native/crates/core/src/creds/os/linux_file_store.rs:85–93` (`FileStore::set()` ruft `open_or_create_directory(&self.directory)`, `acquire_lock(&directory)`, `keys::load_or_create(...)`, `seal(&digest, secret.as_bytes(), &key)` und `write_entry(&directory, &name, &sealed)` auf)
   - `native/crates/core/src/creds/os/linux_file_store_migrate.rs:21–37` (`static PORTED: Mutex<Option<HashSet<PathBuf>>>` überspringt aus demselben Grund die Format-1-Migration nach einem Backup-Restore im selben langlebigen Prozess)
5. **Realer Auslösepfad & Auswirkung**:
   - Ein langlebiger Smart-Explorer-Prozess (Desktop-GUI, Hintergrund-Daemon, `se mcp`-Server oder Android-App-Prozess) liest oder speichert mindestens ein Geheimnis unter `<app_data_dir>/secrets-v1`. Dadurch liegt `(path, key_A)` dauerhaft in `KEYS` (und `path` in `PORTED`).
   - Während dieser Prozess weiterläuft, tritt einer von zwei realen Betriebsfällen ein:
     1. **Store-Reset / Neuinitialisierung**: Der Nutzer oder ein Wartungsskript entfernt `secrets-v1/` (oder `keyring-v2`), um den Geheimnisspeicher frisch anzulegen, und speichert danach in der laufenden GUI, über den Daemon oder in derselben `se mcp`-Sitzung ein neues Verbindungs-Passwort (`FileStore::set`). `open_or_create_directory` legt ein neues leeres `secrets-v1/` an; `load_or_create` erhält aus `cached(path)` den alten `key_A` aus dem RAM, schreibt **keine** `keyring-v2` auf die Platte und versiegelt die neue `.secret`-Datei mit `key_A`.
     2. **Backup-Wiederherstellung**: Der Nutzer spielt ein Backup von `secrets-v1/` mit `keyring-v2` (`key_B`) oder mit Format-1-Bestandsdateien ein. `FileStore::set` versiegelt neue Einträge weiter mit dem im RAM gecachten `key_A` statt `key_B`; `FileStore::get` scheitert für wiederhergestellte `key_B`-Einträge mit `"credential record belongs to another data key"` (`sealed_record.rs:210–212`), und wiederhergestellte Format-1-Dateien werden wegen `PORTED.contains(path)` nicht mehr automatisch migriert.
   - **Schwerwiegende Folge**: Im Fall 1 schlagen alle separaten Prozesse (`se`-CLI-Aufrufe) sofort mit `"Geheimnisspeicher gesperrt: verschlüsselter Eintrag ohne Schlüsselbeschreibung"` (`linux_file_store.rs:115`) fehl. Sobald der langlebige Prozess beendet oder durch ein Auto-Update (`P1.4`) neu gestartet wird, geht `key_A` unwiederbringlich verloren — alle in der Zwischenzeit gespeicherten Passwörter und Token sind auf keinem Weg mehr entschlüsselbar.
6. **Prüfung auf bestehende Absicherung**:
   - `forget(path)` (`linux_file_store_keys.rs:90–99`) und `forget_ported(path)` (`linux_file_store_migrate.rs:40–49`) sind mit `#[cfg(any(test, feature = "test-support"))]` ausschließlich für Tests kompiliert; im Produktionscode existiert kein einziger Cache-Invalidierungspfad.
   - `open_entry(directory, DESCRIPTOR_NAME, false)` liest eine maximal `MAX_DESCRIPTOR_BYTES` (16 KiB, real ca. 120–400 Bytes) kleine lokale Datei unter dem ohnehin gehaltenen `store.lock`; das Einsparen des teuren `systemd-creds`-Subprozesses erfordert nur das Überspringen von `protector.recover(...)`, nicht das Überspringen des Lesens von `keyring-v2`.
   - Keine dokumentierte Grenze in `docs/ARCHITEKTUR.md` oder `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `linux_file_store_keys::load` (`linux_file_store_keys.rs:25–41`) unter gehaltenem `store.lock` zuerst `open_entry(directory, DESCRIPTOR_NAME, false)?` lesen und `KeyringDescriptor::parse(&bytes)?` ausführen:
     - Fehlt `keyring-v2` (`None`), etwaigen Cache-Eintrag für `path` aus `KEYS` entfernen und `Ok(StoreKey::Missing)` liefern (sodass `load_or_create` zuverlässig einen neuen Schlüssel samt `keyring-v2` erzeugt und verifiziert).
     - Existiert `keyring-v2`, prüfen, ob `cached(path)` einen `DataKey` mit `cached_key.id_hex() == descriptor.key_id` enthält. Bei Übereinstimmung sofort `Ok(StoreKey::Ready(cached_key))` ohne Aufruf von `protector.recover(...)` (`systemd-creds` / Android-JNI / KEK-Read) zurückgeben; bei Abweichung `protector.recover(path, &descriptor)?` ausführen und `KEYS` aktualisieren.
   - In `linux_file_store_migrate.rs:21–37` `PORTED` statt über `PathBuf` über `(PathBuf, u64, u64)` (`(path, metadata.dev(), metadata.ino())` des geöffneten `directory: &File`) indizieren, sodass ein neu angelegtes oder per Verzeichnis-Austausch wiederhergestelltes `secrets-v1/` automatisch erneut gescannt wird.
   - **P1-Nachweis**: Bestehende `secrets-v1/`-Verzeichnisse, `keyring-v2`, `secrets-v1.kek` und Android-Keystore-Schlüssel bleiben bitidentisch kompatibel (`P1.1`), `systemd-creds` wird im Normalbetrieb weiterhin höchstens einmal pro Prozess und `key_id` gestartet (`P1.2`, keine Prompts/Verzögerung), und nach Neustart/Backup-Restore heilt sich der Cache vollautomatisch (`P1.4`, `P4.4`).

---

### R1-1-SEC-003 · Pauschale `FILE_ATTRIBUTE_REPARSE_POINT`-Prüfungen unter Windows blockieren UAC-Image-Lock und private App-Dateien bei regulären Daten-Reparse-Points (CompactOS/WOF, NTFS-Dedup, Cloud)

1. **ID**: `R1-1-SEC-003`
2. **Parameter**: `P1.1`, `P3.1`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/windows/image_lock.rs:62–72` (`LockedImage::current()` öffnet `current_exe()` mit `FILE_FLAG_OPEN_REPARSE_POINT` und bricht in Zeile 68 mit `"Programm ist keine direkte reguläre Datei"` ab, sobald `metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0` gesetzt ist)
   - `native/crates/core/src/local_access/os/windows/private_security.rs:168–170` und `222–232` (`create_file` ruft erst `regular::validate_file(&file, true)?` — das Daten-Reparse-Points korrekt zulässt — und direkt danach `validate_object(&file, false)?` auf; `validate_object` weist in Zeile 224 jedes Objekt mit `FILE_ATTRIBUTE_REPARSE_POINT` pauschal mit `"private object is redirected or special"` ab; `secure_private_handle` ruft `validate_object` ebenfalls bei jedem `open_private_file`, `open_private_file_rw` und `ensure_private_dir` auf)
   - `native/crates/core/src/creds/os/private_storage_windows.rs:8–15` (`ensure_directory` weist Verzeichnisse mit `metadata.file_attributes() & 0x400 != 0` [`FILE_ATTRIBUTE_REPARSE_POINT`] vorab ab)
   - Vorhandene korrekte Referenz im selben Modul: `native/crates/core/src/local_access/os/windows/directory_class.rs:69–84` (`classify_open_file` liest den Reparse-Tag über `FileAttributeTagInfo` / `FSCTL_GET_REPARSE_POINT` und unterscheidet umleitende Name-Surrogate-Links `is_reparse_tag_name_surrogate(tag)` und unlesbare Tags `tag == 0` sowie Spezialtypen `AF_UNIX`/`LX_*` sauber von regulären Daten-Reparse-Points).
5. **Realer Auslösepfad & Auswirkung**:
   - **Szenario A (CompactOS / WOF-Komprimierung und NTFS Data Deduplication auf Programmdateien)**: Auf Windows-10/11-Geräten mit aktiviertem CompactOS (`compact.exe /CompactOS:always` oder WOF-komprimierten Installationsdateien, `IO_REPARSE_TAG_WOF = 0x8000_0017`) oder auf Windows-Server-Systemen mit NTFS Data Deduplication (`IO_REPARSE_TAG_DEDUP = 0x8000_0013`) trägt `smart_explorer.exe` das Attribut `FILE_ATTRIBUTE_REPARSE_POINT`, ohne eine Verknüpfung oder Umleitung zu sein. Fordert der Nutzer dort den erhöhten Lesezugriff an (`elevation::request_access` → `LockedImage::current()`), schlägt die UAC-Anforderung dauerhaft mit `"Programm absichern: Programm ist keine direkte reguläre Datei"` fehl.
   - **Szenario B (Private App-Daten unter `%LOCALAPPDATA%\smart_explorer` mit WOF, Dedup oder Cloud-Filter)**: Sobald eine private Konfigurations-, Journal-, Lock- oder Statusdatei unter `%LOCALAPPDATA%\smart_explorer` (gelesen/geschrieben über `support_dirs::{open_private_file, read_private_text, write_private_atomic, open_private_lock}`) vom Betriebssystem WOF-komprimiert, dedupliziert oder mit einem nicht-umleitenden Cloud-/Filter-Daten-Reparse-Tag versehen wird, verweigert `private_security::validate_object` jeden Lese- und Schreibzugriff mit `PermissionDenied ("private object is redirected or special")`, was bestehenden Konfigurations- und Journalzugriff bricht (`P1.1`, `P5.3`).
6. **Prüfung auf bestehende Absicherung**:
   - `AGENTS.md` (Abschnitt *preserve existing behavior*) und `review-parameter.md` (`P5.3`) fordern ausdrücklich: *„Distinguish Windows data reparse points from redirecting links“*.
   - Während `local_access/os/windows/regular.rs:14–32` genau diese Unterscheidung über `classify_open_file` bereits implementiert, überschreibt `private_security::validate_object` (`private_security.rs:169, 177, 224`) dieses Urteil durch einen rohen Bitmasken-Test auf `FILE_ATTRIBUTE_REPARSE_POINT`.
   - Bei `image_lock.rs:65` ist zudem zu beachten: Wird `smart_explorer.exe` mit `FILE_FLAG_OPEN_REPARSE_POINT` geöffnet, liest `file.read(&mut buffer)` bei bestimmten Filter-Reparse-Points nicht zwingend durch den Filter bzw. sollte zuerst am `FILE_FLAG_OPEN_REPARSE_POINT`-Handle via `classify_open_file` geprüft werden, dass weder Name-Surrogate noch Spezialobjekt noch `nNumberOfLinks != 1` vorliegt, und falls `FILE_ATTRIBUTE_REPARSE_POINT` gesetzt (aber regulärer Daten-Reparse-Point wie WOF/Dedup) ist, über ein normales Handle mit Identitätsabgleich (`directory_identity::same_object`) gehasht und gepinnt werden.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `private_security::validate_object` (`private_security.rs:222–232`) und `private_storage_windows::ensure_directory` (`private_storage_windows.rs:10`) den pauschalen Bitmasken-Test `FILE_ATTRIBUTE_REPARSE_POINT` durch `super::directory::classify_open_file(file)` ersetzen: Abgewiesen werden ausschließlich `class.link_like` (alle Name-Surrogate-Reparse-Points wie Symlinks, Junctions und Volume-Mount-Points sowie `tag == 0` bei unlesbarem Reparse-Tag), `class.special` (`FILE_ATTRIBUTE_DEVICE`, `IO_REPARSE_TAG_AF_UNIX`, `LX_*`) und falsche Objektart (`is_directory != class.is_dir`).
   - In `LockedImage::current` (`image_lock.rs:48–73`):
     - Für Elternverzeichnisse (`image_lock.rs:54`) bleibt das Abweisen umleitender Verzeichnisverknüpfungen (`classify_open_file(&directory)` mit `class.link_like || class.special || !class.is_dir`) aktiv (mit Ausnahme etwaiger nicht-umleitender Verzeichnis-Daten-Tags).
     - Für die Programmdatei selbst (`image_lock.rs:62–72`) erst mit `FILE_FLAG_OPEN_REPARSE_POINT` öffnen und `classify_open_file(&probe)` prüfen (`if class.link_like || class.special || class.is_dir { return Err(...); }`). Ist `FILE_ATTRIBUTE_REPARSE_POINT` gesetzt (regulärer Daten-Reparse-Point wie WOF/Dedup), ein zweites Lese-Handle ohne `FILE_FLAG_OPEN_REPARSE_POINT` öffnen, `directory_identity::same_object(&probe, &file)` verifizieren und daraus den SHA-256-Hash berechnen sowie das Handle bis nach dem Helper-Handshake gepinnt halten (`FILE_SHARE_READ`, kein `FILE_SHARE_WRITE`/`FILE_SHARE_DELETE`).
   - **P1-Nachweis**: Echte Symlinks, Junctions und Mount-Points werden weiterhin lückenlos abgewiesen (`P3.1`), während bestehende Installationen und App-Daten auf CompactOS-, Dedup- und Cloud-Filter-Systemen ohne Nutzereingriff funktionieren (`P1.1`, `P1.2`).

---

### R1-1-SEC-004 · Inkompatible `FILE_SHARE_*`-Modi und Drop-Reopen-Rennen in Windows `open_private_child` und `support_dirs::open_private_lock`

1. **ID**: `R1-1-SEC-004`
2. **Parameter**: `P4.1`, `P4.2`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/windows/private_access.rs:18–33` (`DirectoryHandle::open_private_child(name, writable)` setzt in Zeile 28 `share_mode(FILE_SHARE_READ | if writable { FILE_SHARE_WRITE } else { 0 })` — bei `writable == false` fehlt `FILE_SHARE_WRITE`, in beiden Zweigen fehlt `FILE_SHARE_DELETE`)
   - `native/crates/core/src/local_access/os/windows/private_security.rs:152–162` (`create_file` ruft `CreateFileW` mit `GENERIC_READ | GENERIC_WRITE | READ_CONTROL | FILE_READ_ATTRIBUTES` und `dwShareMode = FILE_SHARE_READ` ohne `FILE_SHARE_WRITE` auf)
   - `native/crates/core/src/support_dirs.rs:15–29` (`open_private_file` öffnet mit `writable = false`; `open_private_file_rw` öffnet mit `writable = true`)
   - `native/crates/core/src/support_dirs.rs:38–49` (`open_private_lock` ruft `create_private_file(path)` auf, verwirft bei Erfolg das frisch erzeugte Handle sofort per `drop(file)` in Zeile 41 und öffnet den Pfad erneut mit `private_storage::open_file(path, true)` in Zeile 42; bei `AlreadyExists` ruft es in Zeile 45 ebenfalls `open_file(path, true)` auf)
   - `native/crates/core/src/support_dirs.rs:83–113` (`write_private_atomic` öffnet das bestehende Ziel vorab über `open_private_file(path)` und ersetzt es anschließend über `replace_local_file(&stage, path)` → `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING)`)
5. **Realer Auslösepfad & Auswirkung**:
   - Unter Windows prüft der Kernel (`IoCheckShareAccess`) beim Öffnen jedes Handles wechselseitig die `DesiredAccess`-Maske gegen den `ShareAccess` aller bereits offenen Handles derselben Datei:
     1. **Rennen bei `open_private_lock` zwischen zwei Prozessen (Daemon, GUI, CLI `se`, MCP `se mcp`)**: Prozess A ruft `open_private_lock(lock_path)` auf und befindet sich in `create_private_file` (`private_security::create_file`, Zeilen 153–171: `CreateFileW` mit `GENERIC_WRITE` und nur `FILE_SHARE_READ`, gefolgt von `validate_file`, `validate_object` und `verify_private`). Trifft Prozess B in diesem Zeitfenster auf `AlreadyExists` und ruft Zeile 45 `open_file(lock_path, true)` (`GENERIC_WRITE`) auf, verweigert Windows das Öffnen der Lock-Datei sofort mit `ERROR_SHARING_VIOLATION` (OS-Fehler 32), statt Prozess B ein Handle für ein anschließendes blockierendes `file.lock()` zu geben. Zusätzlich erzeugt `drop(file); open_file(path, true)` in Zeile 41–42 ein TOCTOU-Fenster, in dem das exklusiv erzeugte Handle aufgegeben wird.
     2. **Lese-/Schreib-Konflikt zwischen `open_private_file` und `open_private_file_rw` / `write_private_atomic`**: Hält der Prozess ein Handle aus `open_private_file_rw` offen (laut Doc-Kommentar in `support_dirs.rs:22–23` explizit für ein laufend beschriebenes Crash-Log vorgesehen; `DesiredAccess` enthält `GENERIC_WRITE`), schlägt jeder gleichzeitige Leseversuch über `open_private_file` / `read_private_text` (Diagnose/Export) mit `ERROR_SHARING_VIOLATION` fehl, weil der Leser kein `FILE_SHARE_WRITE` anbietet. Umgekehrt blockiert ein aktiver Leser in `read_private_text` mangels `FILE_SHARE_DELETE` ein paralleles `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING)` in `write_private_atomic`.
6. **Prüfung auf bestehende Absicherung**:
   - Weder `support_dirs.rs` noch `private_storage_windows.rs` enthalten eine Retry-Schleife auf `ERROR_SHARING_VIOLATION`.
   - Die Vertraulichkeit und Manipulationssicherheit privater Dateien beruht auf der geschützten Owner+System-DACL (`PROTECTED_DACL_SECURITY_INFORMATION` in `private_security.rs:208`) und der Hardlink-Prüfung (`nNumberOfLinks == 1`), nicht auf dem Blockieren eigener gleichberechtigter Smart-Explorer-Prozesse desselben Kontos über `FILE_SHARE_*`.
   - Keine dokumentierte Einschränkung in `docs/ARCHITEKTUR.md` oder `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `DirectoryHandle::open_private_child` (`private_access.rs:28`):
     - Für reine Lesezugriffe (`writable == false`) `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE` setzen, damit Leser weder aktive Writer (`open_private_file_rw`) ablehnen noch atomare Ersetzungen (`write_private_atomic` via `MoveFileExW`) desselben Nutzers mit `ERROR_SHARING_VIOLATION` stören.
     - Für `writable == true` `FILE_SHARE_READ | FILE_SHARE_WRITE` beibehalten (wie vom Kommentar in Zeile 17 verlangt).
   - Für `support_dirs::open_private_lock` (`support_dirs.rs:38–49`) eine dedizierte Plattformfunktion `creds::private_storage::open_or_create_lock_file(path)` bereitstellen:
     - Unter Windows: `CreateFileW` in einem einzigen atomaren Schritt mit `OPEN_ALWAYS`, `GENERIC_READ | GENERIC_WRITE | READ_CONTROL | FILE_READ_ATTRIBUTES | WRITE_DAC`, `FILE_SHARE_READ | FILE_SHARE_WRITE`, `&security.attributes()` und `FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OPEN_REPARSE_POINT`, gefolgt von `secure_private_handle(&file, false)` — komplett ohne `drop(file)` und ohne zweites Öffnen.
     - Unter Unix: `openat` mit `O_RDWR | O_CREAT | O_NOFOLLOW | O_CLOEXEC` (Modus `0600`) im gepinnten privaten Elternverzeichnis, gefolgt von `secure(&file, false)` und Entfernen von `O_NONBLOCK` (siehe `R1-1-SEC-007`).
   - **P1-Nachweis**: Bestehende Lock-, Log- und Konfigurationsdateien behalten Pfad, Format und Owner-only-DACL unverändert (`P1.1`), keine neuen Prompts (`P1.2`), höhere Stabilität bei parallelem Betrieb von Daemon, GUI, CLI und MCP (`P1.3`, `P1.4`).

---

### R1-1-SEC-005 · Windows-Read-Broker (`from_root_pins` und `from_pins`) weist Ordner-gemountete Volumes ohne Laufwerksbuchstaben (`U16`) ab

1. **ID**: `R1-1-SEC-005`
2. **Parameter**: `P3.1`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - Helper-Seite (erhöhter Lesehelfer):
     - `native/crates/core/src/local_access/os/windows/directory_handle.rs:100–107` (`open_root` erlaubt in der Ancestor-Schleife explizit Ordner-gemountete Volumes `U16`: `if super::volume_mount::mounted_volume(&file).is_none() { validate_directory(&file)?; }`)
     - `native/crates/core/src/local_access/os/windows/directory_handle.rs:114–122` (ist die gewählte Wurzel selbst ein Volume-Mount-Ordner, ruft `open_root` `enter_mounted(...)` auf und hängt den Mount-Ordner zusätzlich an `ancestors` an; damit enthält `pin_files()` in Zeile 322–336 `expected + 1` Handles)
     - `native/crates/core/src/local_access/os/windows/broker_pins.rs:92` und `156–175` (`serve_pin_root` ruft `DirectoryHandle::open_root(Path::new(&path))` auf und dupliziert exakt `root.pin_files()` an den Client)
   - Client-Seite (nicht-erhöhter GUI-/Analyse-Prozess):
     - `native/crates/core/src/local_access/os/windows/directory_handle.rs:154–156` (`open_root_consented` empfängt `pins` von `broker::pin_granted(&logical, true)` und ruft `Self::from_root_pins(pins, logical.clone())?` auf)
     - `native/crates/core/src/local_access/os/windows/directory_handle.rs:297–312` (`from_root_pins` verlangt starr `if pins.files.len() != expected { return Err(io::Error::other("Lesehelfer lieferte unvollständige Root-Pins")); }`)
     - `native/crates/core/src/local_access/os/windows/directory_handle.rs:273–280` (`from_pins` führt `for file in &pins.files { validate_directory(file)?; }` auf **allen** empfangenen Handles ohne die `mounted_volume(file).is_none()`-Ausnahme aus; `validate_directory` in Zeile 377–387 weist jeden Volume-Mount-Ordner als `NotRegular::Link` ab, weil `IO_REPARSE_TAG_MOUNT_POINT` ein Name-Surrogate-Reparse-Tag ist)
5. **Realer Auslösepfad & Auswirkung**:
   - Unter Windows ist eine zweite SSD/Partition ohne eigenen Laufwerksbuchstaben in einen NTFS-Ordner eingehängt (dokumentierter Fall `U16`, konkret `C:\Mounts\DataVolume` → `\\?\Volume{GUID}\`), und ein dortiger Pfad erfordert erhöhte Leserechte über den UAC-Read-Broker (`open_root_consented`):
     1. **Wurzel ist der Mount-Ordner selbst (`C:\Mounts\DataVolume`)**: Der erhöhte Lesehelfer öffnet und pinnt die Wurzel fehlerfrei und liefert 3 Handles (`C:\Mounts`, den Mount-Ordner `C:\Mounts\DataVolume` und die Volume-Wurzel `\\?\Volume{GUID}\`) für `expected == 2` Pfadkomponenten (`Mounts`, `DataVolume`). Der Client bricht in `from_root_pins` (`Zeile 306`) sofort mit `"Lesehelfer lieferte unvollständige Root-Pins"` ab.
     2. **Wurzel liegt unterhalb des Mount-Ordners (`C:\Mounts\DataVolume\Geschuetzt`)**: `pins.files.len()` ist `3 == expected`, aber `from_pins` (`Zeile 278–280`) ruft `validate_directory` auf dem zweiten Ancestor-Handle (`C:\Mounts\DataVolume`) auf und bricht mit `NotRegular::Link ("path is a link or reparse point")` ab — obwohl der Nutzer den UAC-Dialog bereits bestätigt hat und `open_root` denselben Pfad bei direktem Aufruf explizit unterstützt.
6. **Prüfung auf bestehende Absicherung**:
   - `volume_mount.rs` (`mounted_volume`, `enter_mounted`) und `volume_mount_tests.rs` beweisen, dass `U16` (Ordner-gemountete lokale Volumes ohne Laufwerksbuchstaben) ein explizit unterstützter Vertragsbestandteil von `DirectoryHandle` ist; die Lücke entsteht ausschließlich durch die asymmetrische Validierung zwischen `open_root` (`Zeilen 104–122`) und `from_root_pins`/`from_pins` (`Zeilen 278–311`).
   - `mounted_volume(file)` in `volume_mount.rs` akzeptiert ausschließlich echte lokale `\\?\Volume{GUID}\`-Mount-Ziele (keine Verzeichnis-Junctions auf Unterordner wie `\??\C:\Ziel`), sodass eine Übernahme derselben Prüfung in `from_pins` keinerlei Junction-Bypass eröffnet.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `DirectoryHandle::from_pins` (`directory_handle.rs:273–295`):
     - Zuerst `let file = pins.files.pop().ok_or_else(|| io::Error::other("Fehlender Ordner-Pin"))?;` entnehmen und für dieses finale Zielverzeichnis strikt `validate_directory(&file)?;` erzwingen (das Ziel selbst ist nach `enter_mounted` immer die echte Volume-Wurzel oder ein reguläres Verzeichnis, niemals der Reparse-Mount-Ordner).
     - Für alle verbleibenden Ancestor-Handles in `&pins.files` exakt dieselbe Regel wie in `open_root` (`Zeile 104–106`) anwenden: `if super::volume_mount::mounted_volume(ancestor).is_none() { validate_directory(ancestor)?; }`.
   - In `DirectoryHandle::from_root_pins` (`directory_handle.rs:301–311`):
     - Neben `pins.files.len() == expected` auch `pins.files.len() == expected + 1` genau dann akzeptieren, wenn `expected >= 1` gilt und das vorletzte Handle `pins.files[expected - 1]` laut `super::volume_mount::mounted_volume(&pins.files[expected - 1]).is_some()` der gepinnte Volume-Mount-Ordner ist.
   - **P1-Nachweis**: Keine Änderung am Pipe-Wire-Protokoll zwischen Client und Lesehelfer (`P1.3`), keine zusätzliche UAC-Abfrage (`P1.2`), vollständige Parität zwischen direktem `open_root` und Broker-gestütztem `open_root_consented`.

---

### R1-1-SEC-006 · Blockierendes `libc::flock(LOCK_EX)` in `creds/os/linux_file_store_fs.rs` behandelt `EINTR` nicht

1. **ID**: `R1-1-SEC-006`
2. **Parameter**: `P4.2`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/creds/os/linux_file_store_fs.rs:149–154` (`acquire_lock` ruft einmalig `if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 { return Err(io_error("lock credential store", io::Error::last_os_error())); }` ohne Schleife über `ErrorKind::Interrupted` / `libc::EINTR` auf)
   - Gegenprobe im selben Modul: `native/crates/core/src/creds/os/shared.rs:235` verwendet `std::fs::File::lock()`, dessen Rust-Standardbibliotheks-Implementierung unter Unix `flock(LOCK_EX)` explizit in einer `EINTR`-Schleife wiederholt.
5. **Realer Auslösepfad & Auswirkung**:
   - Unter Linux und Android kehrt ein wartender `flock(fd, LOCK_EX)`-Syscall laut Linux-Kernel-Vertrag mit `-1` und `errno = EINTR` zurück, sobald dem wartenden Thread während einer Lock-Kollision (`store.lock` wird gerade von einem parallelen `systemd-creds`-Aufruf, einer Migration oder einem zweiten Thread/Prozess gehalten) ein Signal mit installiertem Handler zugestellt wird — konkret `SIGCHLD` beim Beenden eines Kindprozesses (`ssh`, `systemd-creds`, Hook-Subprozess) oder die von der Android-ART/JVM-Laufzeit regelmäßig für GC-/Safepoint-Koordination gesendeten Thread-Signale.
   - Statt auf die Freigabe von `store.lock` zu warten, bricht `FileStore::{get, set, delete, doctor}` sporadisch mit `"Linux credential store: lock credential store: Interrupted system call (os error 4)"` ab.
6. **Prüfung auf bestehende Absicherung**:
   - Keiner der Aufrufer in `linux_file_store.rs` (`Zeilen 86, 99, 141, 157, 179`) wiederholt `acquire_lock` bei `EINTR`.
   - Keine dokumentierte Absicht in `docs/ARCHITEKTUR.md` oder `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `linux_file_store_fs::acquire_lock` (`linux_file_store_fs.rs:149–154`) `libc::flock` in einer `EINTR`-Schleife ausführen (oder direkt `file.lock()` aus `std::fs::File` nutzen, das im selben Crate in `creds/os/shared.rs:235` bereits verwendet wird):
     ```rust
     loop {
         if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
             break;
         }
         let error = io::Error::last_os_error();
         if error.kind() != io::ErrorKind::Interrupted {
             return Err(io_error("lock credential store", error));
         }
     }
     ```
   - **P1-Nachweis**: Reiner Zuverlässigkeitsfix ohne Änderung an Lock-Pfad (`store.lock`), Lock-Typ (`flock`) oder Dateiformaten (`P1.1`–`P1.4`).

---

### R1-1-SEC-007 · Handle-gebundene und private Datei-Öffner unter Linux/Android lassen `O_NONBLOCK` auf synchronen `std::fs::File`-Handles gesetzt

1. **ID**: `R1-1-SEC-007`
2. **Parameter**: `P2.4`, `P4.1`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/linux/confined.rs:120–124, 142–146, 164–168, 259–277` (`ConfinedDirectory::open_file` und `ConfinedDirectory::open_at` öffnen mit `libc::O_NONBLOCK` und geben `std::fs::File` mit aktivem `O_NONBLOCK`-Statusflag an synchrone Leser/Schreiber zurück)
   - `native/crates/core/src/local_access/os/linux/directory_handle.rs:138–146, 175–193` (`DirectoryHandle::open_regular_child` öffnet über `self.open_at(...)` mit `flags | libc::O_CLOEXEC | libc::O_NONBLOCK` und lässt `O_NONBLOCK` nach der `is_file()`-Prüfung aktiv)
   - `native/crates/core/src/creds/os/private_storage_unix.rs:125–143` (`open` setzt `libc::O_NONBLOCK` und gibt das `File` für `support_dirs::{create_private_file, open_private_file, open_private_file_rw, open_private_lock}` mit aktivem `O_NONBLOCK` zurück)
   - `native/crates/core/src/creds/os/linux_file_store_fs.rs:124, 174, 275` (`acquire_lock`, `open_entry` und `create_stage` öffnen mit `libc::O_NONBLOCK` ohne Rücksetzung)
   - Vorhandene korrekte Referenz im selben Modul: `native/crates/core/src/local_access/os/linux_os.rs:157–167` (`open_regular` setzt `O_NONBLOCK` für das sichere `open` gegen FIFOs/Gerätedateien ein und entfernt `O_NONBLOCK` unmittelbar nach der `regular_or_refusal`-Prüfung per `fcntl(F_GETFL)` / `fcntl(F_SETFL, flags & !libc::O_NONBLOCK)`).
5. **Realer Auslösepfad & Auswirkung**:
   - `O_NONBLOCK` wird beim `open`/`openat`-Syscall benötigt, damit ein zwischenzeitlich unterschobenes FIFO oder Character-Device den Öffnungsaufruf nicht blockiert. Sobald `metadata.is_file()` bestätigt hat, dass der geöffnete Inode eine reguläre Datei ist, wird das zurückgegebene `std::fs::File` ausschließlich mit synchronen Standard-I/O-Methoden (`Read::read_to_end`, `Write::write_all`) verwendet, die `ErrorKind::WouldBlock` (`EAGAIN`) **nicht** wiederholen, sondern als harten Fehler abbrechen.
   - Während lokale Kernel-Dateisysteme (`ext4`, `xfs`, `btrfs`) `O_NONBLOCK` bei regulären Datei-Reads/Writes im Regelfall ignorieren, reichen FUSE-Dateisysteme (`/dev/fuse` reicht `fi->flags` inkl. `O_NONBLOCK` 1:1 an den Userspace-Treiber durch: Cryptomator-FUSE-Tresore, Android-Storage-FUSE, `sshfs`, Ghost-Mounts) sowie Netzwerk-Dateisysteme (`NFSv4` bei Delegation-Recall, `CIFS/SMB` bei Oplock-Break, Kernel-Mandatory-Locks) `O_NONBLOCK` aus und dürfen `EAGAIN` (`WouldBlock`) liefern. Dann brechen Lese-, Sync-, Agent- oder Konfigurationsschreibvorgänge mit unerwartetem `WouldBlock` ab.
6. **Prüfung auf bestehende Absicherung**:
   - `linux_os.rs:157–167` beweist, dass dem Projekt diese Anforderung bekannt ist; dort wurde das Zurücksetzen von `O_NONBLOCK` implementiert, jedoch nicht in die vier jüngeren Handle-Öffner (`linux/confined.rs`, `linux/directory_handle.rs`, `private_storage_unix.rs`, `linux_file_store_fs.rs`) übernommen (`P2.4` Single Source of Truth).
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Eine gemeinsame interne Hilfsfunktion `clear_nonblock(file: &File) -> io::Result<()>` (analog `linux_os.rs:157–167`) bereitstellen und in `linux/confined.rs::open_file` (nach Zeile 175), `linux/directory_handle.rs::open_regular_child` (nach Zeile 145), `private_storage_unix.rs::open` (nach Zeile 142) sowie `linux_file_store_fs.rs` (`acquire_lock`, `open_entry`, `create_stage` nach `validate_secure_file`) aufrufen. (`O_PATH`-Deskriptoren in `confined.rs::entry` und `directory_handle.rs::metadata_at` führen keine Daten-I/O aus und bleiben unverändert.)
   - **P1-Nachweis**: Der Schutz gegen blockierende FIFOs/Device-Nodes beim `openat` bleibt zu 100 % erhalten (`P3.1`); für alle regulären Dateien wird synchrones Blockierverhalten wie bei `std::fs::File::open` wiederhergestellt (`P1.1`–`P1.4`).

---

### R1-1-SEC-008 · Windows `ConfinedDirectory::open_file` entfernt im Schreib-Fallback temporär `FILE_ATTRIBUTE_READONLY`, bevor `nNumberOfLinks == 1` geprüft wird

1. **ID**: `R1-1-SEC-008`
2. **Parameter**: `P3.1`, `P4.1`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/windows/confined.rs:149–191` (`ConfinedDirectory::open_file` fängt `PermissionDenied` bei `writable && !create && !truncate` ab, öffnet `guard` in Zeile 155–162 mit `FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES`, prüft `regular::validate_file(&guard, true)?`, entfernt in Zeile 168–170 via `guard.set_permissions(writable)?` das `FILE_ATTRIBUTE_READONLY`-Attribut auf dem Inode, öffnet `opened` mit Schreibrechten, stellt `original` in Zeile 179 wieder her und prüft **erst in Zeile 189** `if writable && information(&file)?.nNumberOfLinks != 1 { return Err(boundary()); }`)
5. **Realer Auslösepfad & Auswirkung**:
   - Existiert innerhalb einer `ConfinedDirectory`-Sandbox (genutzt für begrenzte Schreibpfade wie Sync-/Share-/Agent-Ziele) eine schreibgeschützte (`FILE_ATTRIBUTE_READONLY`) Datei, die gleichzeitig per NTFS-Hardlink auf eine Datei außerhalb der Sandbox zeigt (`nNumberOfLinks > 1`), ist das `READONLY`-Attribut auf NTFS eine Eigenschaft des gemeinsamen MFT-Inodes — nicht des Verzeichniseintrags.
   - `ConfinedDirectory::open_file` entfernt in Zeile 170 zunächst das `READONLY`-Attribut vom geteilten Inode, öffnet das Schreibhandle, setzt `READONLY` in Zeile 179 zurück und weist den Zugriff erst in Zeile 189 wegen `nNumberOfLinks != 1` ab.
   - Während dieses Zeitfensters (sowie dauerhaft bei Prozessabsturz zwischen Zeile 170 und Zeile 179 oder bei Fehlschlag von Zeile 179) verliert die außerhalb der Confinement-Wurzel verlinkte Datei ihren Schreibschutz gegenüber parallelen Schreibern; eine Sicherheitsgrenzen-Prüfung (`nNumberOfLinks == 1`) darf ein abgelehntes Objekt niemals zuvor mutieren.
6. **Prüfung auf bestehende Absicherung**:
   - `regular::validate_file(&guard, true)` (`local_access/os/windows/regular.rs:14–32`) prüft nur Dateityp und Reparse-Klassifikation, nicht `nNumberOfLinks`.
   - `information(&guard)` benötigt lediglich das auf `guard` bereits angeforderte Recht `FILE_READ_ATTRIBUTES` (`confined.rs:158`).
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `ConfinedDirectory::open_file` (`local_access/os/windows/confined.rs:163–164`) unmittelbar nach `regular::validate_file(&guard, true)?;` und **vor** `guard.set_permissions(writable)?;` die Hardlink-Prüfung ausführen:
     ```rust
     if information(&guard)?.nNumberOfLinks != 1 {
         return Err(boundary());
     }
     ```
     Die abschließende Nachprüfung auf `file` in Zeile 189 bleibt zusätzlich bestehen, um auch ein zwischen Zeile 171 und Zeile 180 neu angelegtes zweites Hardlink abzufangen.
   - **P1-Nachweis**: Reguläre Einzeldateien (`nNumberOfLinks == 1`) verhalten sich identisch; geteilte Hardlinks werden abgewiesen, ohne ihren Inode-Zustand anzutasten (`P1.1`–`P1.4`).

---

### R1-1-SEC-009 · Pfadbasierte Verzeichnis-/Metadaten-Zugriffe in `creds` umgehen punktuell das Handle-Confinement

1. **ID**: `R1-1-SEC-009`
2. **Parameter**: `P3.1`, `P4.1`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/creds/os/linux_file_store_migrate.rs:66–74` (`scan(directory: &File, path: &Path)` erhält bereits den validierten und per `store.lock` gesperrten Verzeichnis-Deskriptor `directory: &File`, ruft in Zeile 72 aber `std::fs::read_dir(path)` über den ungeschützten Pfadnamen auf)
   - `native/crates/core/src/creds/os/linux_systemd_creds.rs:43, 80–86` (`protect(directory: &Path, key: &DataKey)` → `usable_scope(directory)` ruft als `root` in Zeile 83 `std::fs::metadata(directory)` über den Pfad statt `fstat` auf dem bereits in `FileStore` geöffneten `directory: &File` auf)
   - `native/crates/core/src/creds/os/private_storage_unix.rs:46–64` (`directory(path: &Path, create: bool)` prüft mit `std::fs::symlink_metadata(&logical)` in Zeile 46 nur die allerletzte Pfadkomponente auf Symlinks, ruft in Zeile 60 aber `std::fs::canonicalize(parent)?` auf und folgt damit Symlinks auf App-eigenen Zwischenverzeichnissen unterhalb von `app_data_dir()`, konkret wenn `<app_data_dir>/replace` beim Öffnen des Unterpfads `<app_data_dir>/replace/journal` ein Symlink ist)
5. **Realer Auslösepfad & Auswirkung**:
   - **Zu 1 & 2 (`migrate::scan` und `usable_scope`)**: Wird ein Elternverzeichnis während des Zugriffs verschoben oder ausgetauscht, liest `std::fs::read_dir(path)` bzw. `std::fs::metadata(directory)` ein abweichendes Verzeichnis als jenes, auf dem `directory: &File` und `store.lock` gehalten werden. Dadurch kann `scan` Einträge übersehen (und `mark_ported` trotzdem setzen) oder als `root` eine falsche `st_dev`-Gleichheit zu `/var/lib/systemd` bestimmen.
   - **Zu 3 (`private_storage_unix::directory`)**: Der Kommentar in `private_storage_unix.rs:58–59` begründet `canonicalize(parent)` mit Betriebssystem-Datenwurzel-Aliasen (konkret auf Android `/data/data/<pkg>/files` → `/data/user/0/<pkg>/files` oder auf Linux einem vom Administrator per Symlink eingebundenen `$HOME` / `$XDG_DATA_HOME`). Weil `canonicalize` aber auf dem gesamten `parent` bis unmittelbar vor das Blatt ausgeführt wird, folgt `private_storage_unix` im Gegensatz zu Windows (`private_storage_windows.rs:37` → `DirectoryHandle::open_root`, das ab `app_data_dir` Links verweigert) auch Symlinks innerhalb von `<app_data_dir>` selbst, sobald eine tiefere Unterebene (`<app_data_dir>/a/b`) geöffnet wird.
6. **Prüfung auf bestehende Absicherung**:
   - In `migrate::scan` werden einzelne gefundene Dateinamen zwar anschließend über `open_entry(directory, &name, false)` relativ zum FD `directory` geöffnet (`Zeile 90`), die Namensliste selbst stammt aber aus dem pfadbasierten `std::fs::read_dir(path)`.
   - Keine dokumentierte Ausnahme in `docs/ARCHITEKTUR.md` oder `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `linux_file_store_migrate::scan` (`linux_file_store_migrate.rs:66–74`) das Verzeichnis direkt vom gehaltenen FD `directory` duplizieren und auflisten (`openat(directory.as_raw_fd(), c".".as_ptr(), O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)` + `libc::fdopendir` / `readdir`, analog `local_access/os/linux/directory_handle.rs:102–130`); der Parameter `path: &Path` entfällt in `scan`.
   - In `KeyProtector::protect` / `linux_systemd_creds::usable_scope` (`linux_systemd_creds.rs:80–86`) die Geräte-ID (`directory.metadata()?.dev()`) des bereits geöffneten Store-FDs übergeben oder `open_directory` nutzen, statt `std::fs::metadata(directory)` auf dem Pfad aufzurufen.
   - In `private_storage_unix::directory` (`private_storage_unix.rs:58–81`) `std::fs::canonicalize` ausschließlich auf das Host-/OS-Basisverzeichnis (`support_dirs::app_data_dir()`-Elternpfad `data_home` bzw. `cache_dir`, sofern `path` darunter liegt) beschränken und sämtliche Smart-Explorer-eigenen Unterverzeichnisse ab `smart_explorer/` abwärts strikt komponentenweise mit `openat(..., O_NOFOLLOW)` und `mkdirat(..., 0o700)` ohne `canonicalize` traversieren.
   - **P1-Nachweis**: Android-`filesDir`-Symlinks (`/data/data` → `/data/user/0`) und vom Nutzer per Symlink eingerichtete `$HOME`- oder `$XDG_DATA_HOME`-Wurzeln funktionieren unverändert weiter (`P1.1`, `P1.2`), während innerhalb des privaten App-Verzeichnisses lückenloses FD-Confinement gilt (`P3.1`).

---

### R1-1-SEC-010 · Nicht zeroisierte Klartext-Reste in der freien `Vec`-Kapazität von `EncryptingWriter::pending` und in `creds`-Lesepuffern

1. **ID**: `R1-1-SEC-010`
2. **Parameter**: `P3.2`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/cryptomator/core/content_stream.rs:206, 284–285` (`pending: Zeroizing<Vec<u8>>`; in `emit_prefix(length)` steht: `self.pending[..length].zeroize(); self.pending.drain(..length);`)
   - `native/crates/core/src/creds/os/linux_file_store_fs.rs:210–225` (`read_entry` liest Dateiinhalt — darunter unverschlüsselte Format-1-`SESEC01`-Einträge — in einen gewöhnlichen `Vec<u8>` statt `Zeroizing<Vec<u8>>`)
   - `native/crates/core/src/creds/os/linux_file_store.rs:108, 133, 221` (Zeile 108/221: `bytes` aus `read_entry`; Zeile 133: `String::from_utf8(secret.to_vec())` legt eine unzeroisierte Heap-Kopie `Vec<u8>` des entschlüsselten Geheimnisses an — schlägt `from_utf8` fehl, wird das im `FromUtf8Error` enthaltene `Vec<u8>` per `.map_err(|_| ...)` ohne Zeroizing freigegeben)
   - `native/crates/core/src/creds/os/linux_file_store_migrate.rs:94, 148` (`read_entry` liest Format-1-Klartext-Geheimnisse während `scan` und `port_record` in gewöhnliche `Vec<u8>`-Puffer)
5. **Realer Auslösepfad & Auswirkung**:
   - **Zu 1 (`EncryptingWriter::emit_prefix`)**: Ruft ein Aufrufer `EncryptingWriter::flush()` auf (`content_stream.rs:344–353`), während `self.pending` mindestens einen vollen 32-KiB-Chunk plus `rem` Restbytes (`1 <= rem < 32768`) enthält, ruft `flush()` `self.emit_prefix(full)` auf (`full = k * 32768`). Zeile 284 überschreibt `[0..full]` mit Nullen; Zeile 285 `self.pending.drain(..full)` kopiert die noch unverschlüsselten Klartext-Restbytes aus `[full..full + rem]` nach `[0..rem]` und setzt `Vec::len` auf `rem`. Die ursprüngliche Kopie der `rem` Klartext-Bytes (bis zu 32.767 Bytes Tresor-Klartext) bleibt im Heap-Puffer hinter `len` auf den Offsets `[full..full + rem]` stehen. Da `Zeroize` für `Vec<u8>` beim späteren `Drop` von `Zeroizing<Vec<u8>>` nur den Bereich `0..len` (bzw. bei Kapazitätswachstum vor Reallokation gar nicht die alte freie Kapazität) nullt, bleiben diese Tresor-Klartextblöcke im Prozess-Heap zurück.
   - **Zu 2 (`creds`)**: Bei jedem `FileStore::get` erzeugt `secret.to_vec()` (`linux_file_store.rs:133`) eine zweite Heap-Allokation außerhalb von `Zeroizing`; bei jedem Lesen oder Migrieren eines Format-1-Bestandseintrags (`SESEC01`) verbleibt das Klartext-Geheimnis aus `read_entry` unzeroisiert im freigegebenen `Vec<u8>`-Heap-Block.
6. **Prüfung auf bestehende Absicherung**:
   - Die Standard-Implementierung von `zeroize::Zeroize` für `Vec<Z>` in der eingesetzten `zeroize`-Crate (`Cargo.toml`: `zeroize.workspace = true`) überschreibt die Elemente `0..self.len()`, nicht uninitialisierte/gedrainte Elemente in `self.len()..self.capacity()` (und selbst falls spare capacity bei `Drop` überschrieben würde, kopiert ein späteres `extend_from_slice` mit Reallokation nur `0..len` und gibt den alten Heap-Block mit den Offsets `[full..full + rem]` ungewaschen an den Allocator zurück).
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `EncryptingWriter::emit_prefix` (`content_stream.rs:284–285`) das Verschieben und Nullen explizit vor `truncate` ausführen:
     ```rust
     let old_len = self.pending.len();
     let rem = old_len - length;
     self.pending.copy_within(length..old_len, 0);
     self.pending[rem..old_len].zeroize();
     self.pending.truncate(rem);
     ```
   - In `linux_file_store_fs::read_entry` (`linux_file_store_fs.rs:210`) `Result<Zeroizing<Vec<u8>>, String>` zurückgeben.
   - In `FileStore::get` (`linux_file_store.rs:133`) erst `let text = std::str::from_utf8(&secret).map_err(|_| "Linux credential store: secret is not valid UTF-8".to_string())?;` prüfen (keine Heap-Kopie im Fehlerfall) und erst bei gültigem UTF-8 `Ok(Some(text.to_owned()))` erzeugen (sodass nur der vom Aufrufer benötigte Rückgabe-`String` existiert und `secret` beim Verlassen der Funktion vollständig zeroisiert wird).
   - **P1-Nachweis**: Reines In-Memory-Hardening ohne jede Auswirkung auf Dateiformate, Signaturen, Laufzeitverhalten oder API-Verträge (`P1.1`–`P1.4`).

---

### R1-1-SEC-011 · Windows UAC-Lesehelfer (`elevation.rs` / `pipe.rs`) scheitert auf MTA-COM-Threads und legt die Single-Instance-Pipe vor dem UAC-Dialog ohne explizite DACL an

1. **ID**: `R1-1-SEC-011`
2. **Parameter**: `P2.4`, `P3.3`, `P4.1`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/local_access/os/windows/elevation.rs:60–69` (`request_access` ruft `CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32)` auf und bricht bei jedem `initialized < 0` — einschließlich `RPC_E_CHANGED_MODE = 0x80010106` — mit `Err("UAC-Initialisierung: ...")` ab)
   - Gegenprobe in derselben Crate: `native/crates/core/src/host/os/windows_process.rs:105–137` (`ComApartment::initialize` behandelt `hr == RPC_E_CHANGED_MODE` explizit als Erfolg mit `uninitialize: false`, damit `CoUninitialize` die bestehende MTA-Initialisierung des Aufrufer-Threads nicht beschädigt)
   - `native/crates/core/src/local_access/os/windows/pipe.rs:30–47` (`Pipe::server` ruft `CreateNamedPipeW` mit `nMaxInstances = 1`, `FILE_FLAG_FIRST_PIPE_INSTANCE` und `lpSecurityAttributes = null()` auf)
   - `native/crates/core/src/local_access/os/windows/elevation.rs:75, 86, 111–118` (`Pipe::server(&pipe_name)` wird vor `ShellExecuteExW("runas")` erzeugt; während der Nutzer den UAC-Dialog beantwortet, existiert `\\.\pipe\smart-explorer-read-<32hex>` bereits im globalen Win32-NamedPipe- Verzeichnis)
5. **Realer Auslösepfad & Auswirkung**:
   - **Zu 1 (`RPC_E_CHANGED_MODE`)**: Wird `elevation::request_access` auf einem Worker-Thread aufgerufen, auf dem Windows, winit, MediaFoundation, Audio/Clipboard oder ein Tokio-/Threadpool-Worker bereits `CoInitializeEx(..., COINIT_MULTITHREADED)` ausgeführt hat, liefert `CoInitializeEx(..., COINIT_APARTMENTTHREADED)` `RPC_E_CHANGED_MODE` (`-2147417850` / `0x80010106`). `request_access` bricht dann ohne UAC-Dialog mit `"UAC-Initialisierung: 0x80010106"` ab, obwohl `ShellExecuteExW` in `windows_process.rs:118` genau diesen Fall unterstützt.
   - **Zu 2 (Pipe-Squatting-DoS bei `lpSecurityAttributes = null()`)**: Bei `lpSecurityAttributes = null()` vergibt Windows für Named Pipes eine Standard-DACL, die `Everyone` und `Anonymous` Lesezugriff (`GENERIC_READ` / `FILE_READ_DATA`) gewährt. Da das Win32-Objektverzeichnis `\\.\pipe\` für jeden lokalen Prozess auflistbar ist (`FindFirstFileW(r"\\.\pipe\*")`) und der UAC-Dialog mehrere Sekunden auf menschliche Eingabe wartet, kann ein unprivilegierter lokaler Störprozess auf Multi-User-/Terminal-Server- oder eingeschränkten Konten die einzige Instanz (`nMaxInstances = 1`) mit `CreateFileW(..., GENERIC_READ, ...)` belegen. Der anschließend startende erhöhte Helper scheitert dann in `Pipe::client` (`pipe.rs:50`) mit `ERROR_PIPE_BUSY`, und der UAC-Start schlägt fehl. (Eine Privilegienausweitung entsteht daraus **nicht**, weil `elevation.rs:116` die Client-PID via `GetNamedPipeClientProcessId` strikt gegen die aus `ShellExecuteExW` erhaltene `helper_id` prüft.)
6. **Prüfung auf bestehende Absicherung**:
   - `elevation.rs` nutzt `windows_process::ComApartment` nicht (`P2.4` Duplikat mit fehlender `RPC_E_CHANGED_MODE`-Behandlung).
   - Der 128-Bit-Zufallswert im Pipe-Namen (`elevation.rs:71–74`) schützt nur gegen blindes Erraten, nicht gegen lokales Auflisten von `\\.\pipe\*` während der UAC-Anzeige.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - `ComApartment` in `host/os/windows_process.rs` als `pub(crate)` bereitstellen (oder in ein gemeinsames Windows-Hilfsmodul legen) und in `elevation::request_access` statt des manuellen `CoInitializeEx`/`struct Com` verwenden.
   - In `Pipe::server` (`pipe.rs:30–47`) eine explizite `SECURITY_ATTRIBUTES`-DACL (`PROTECTED_DACL_SECURITY_INFORMATION`) übergeben, die `GENERIC_ALL` für genau drei SIDs gewährt:
     1. `TokenUser` des aufrufenden Prozesses (Standardfall: UAC-Elevation desselben Administrator-Kontos),
     2. `BUILTIN\Administrators` (`WinBuiltinAdministratorsSid`, `S-1-5-32-544`) — **zwingend für P1.2 (Over-the-Shoulder-UAC)**: ist der angemeldete Nutzer ein Windows-Standardbenutzer und gibt im UAC-Dialog die Zugangsdaten eines separaten lokalen Administrator-Kontos ein, läuft der erhöhte Helper unter der SID dieses Administrators und **nicht** unter der `TokenUser`-SID des Standardbenutzers!
     3. `NT AUTHORITY\SYSTEM` (`WinLocalSystemSid`, `S-1-5-18`).
     `Everyone`, `Anonymous` und fremde Nicht-Admin-Benutzerkonten erhalten damit keinerlei Öffnungsrecht mehr auf die Pipe, während sowohl Same-User-UAC als auch Over-the-Shoulder-UAC eines Standardbenutzers ohne Zusatzschritt weiterfunktionieren (`P1.2`).

---

### R1-1-SEC-012 · `host/os/windows_process.rs` prüft bei `run_elevated_hidden` keine inneren NUL-Zeichen, quotet `\r` nicht und konvertiert `program` über `to_string_lossy()`

1. **ID**: `R1-1-SEC-012`
2. **Parameter**: `P3.1`, `P3.4`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/core/src/host/os/windows_process.rs:71–95` (`windows_quote_arg(arg: &str)` prüft in Zeile 72 `!arg.contains([' ', '\t', '\n', '\u{b}', '"'])`, lässt `'\r'` [`U+000D`] und `'\0'` [`U+0000`] ungeprüft/ungequotet durch)
   - `native/crates/core/src/host/os/windows_process.rs:139–141` (`fn wide_nul(text: &str) -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() }` hängt lediglich ein abschließendes `0u16` an, ohne innere `0u16`-Code-Units abzuweisen)
   - `native/crates/core/src/host/os/windows_process.rs:146–166` (`run_elevated_hidden(program: &Path, args: &[String])` konvertiert `program` in Zeile 155 über `wide_nul(&program.to_string_lossy())` statt verlustfrei über `OsStrExt::encode_wide` und übergibt `file.as_ptr()` sowie `parameters.as_ptr()` als NUL-terminierte `PCWSTR` an `ShellExecuteExW` mit Verb `"runas"`)
5. **Realer Auslösepfad & Auswirkung**:
   - `run_elevated_hidden` ist eine öffentliche Core-API (`pub fn run_elevated_hidden` / `pub fn windows_quote_arg` / `pub fn windows_command_line`, re-exportiert aus `host::os::windows` und `host/mod.rs:34–38`) für erhöhte UAC-Prozessstarts:
     1. **Stille `PCWSTR`-Trunkierung bei innerem NUL (`\0`)**: Enthält `program` oder ein Element von `args` ein inneres `'\0'`-Zeichen, schneidet `ShellExecuteExW` den C-String `lpFile` bzw. `lpParameters` am ersten `0u16` stillschweigend ab — nachfolgende Sicherheits-Flags, Zielpfade oder Hash-Parameter im selben `args`-Slice fallen weg, ohne dass `run_elevated_hidden` einen Fehler meldet (im Kontrast zu `std::process::Command` und `local_access/os/windows/confined_names.rs`, die innere NULs hart mit `InvalidInput` abweisen).
     2. **Verlustbehaftete Pfadkonvertierung (`to_string_lossy`)**: Liegt `program` unter einem Windows-Pfad mit ungepaarten UTF-16-Surrogaten, ersetzt `to_string_lossy()` diese still durch `U+FFFD`, sodass `ShellExecuteExW` einen falschen Pfad sucht oder fehlschlägt (`P5.3`).
     3. **Steuerzeichen `\r` in `windows_quote_arg`**: Enthält ein Argument ohne Leerzeichen ein Wagenrücklaufzeichen `'\r'`, umschließt `windows_quote_arg` es nicht mit Anführungszeichen, obwohl benutzerdefinierte Cmdline-Parser und Batch-/ConHost-Weiterleitungen `\r` als Token-Trenner oder Zeilenumbruch behandeln.
6. **Prüfung auf bestehende Absicherung**:
   - Innerhalb von `windows_process.rs` existiert nur die Längenprüfung `MAX_SHELL_EXECUTE_PARAMETERS` (`Zeile 149`), keine NUL-Validierung. (Hinweis zur Prüfgrenze: Welche Aufrufer in höheren Crates `run_elevated_hidden` mit welchen Eingaben aufrufen, liegt außerhalb des erlaubten Lesebereichs von `R1-1-SEC`; als `pub fn`-Kernvertrag von `smart_explorer_core` muss die FFI-Grenze in `windows_process.rs` selbst dicht sein.)
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `windows_quote_arg` (`windows_process.rs:72`) `'\r'` in die Quote-Trigger-Liste aufnehmen: `!arg.contains([' ', '\t', '\n', '\r', '\u{b}', '"'])`.
   - In `run_elevated_hidden` (`windows_process.rs:146–157`):
     - `program` direkt über `std::os::windows::ffi::OsStrExt::encode_wide(program.as_os_str())` kodieren und bei leerem Pfad oder enthaltenem `0u16` mit `io::Error::new(io::ErrorKind::InvalidInput, "elevated program path contains NUL or is empty")` abbrechen.
     - Jedes Element in `args` vor dem Bau der Befehlszeile auf `arg.contains('\0')` prüfen und bei Treffer mit `io::Error::new(io::ErrorKind::InvalidInput, "elevated argument contains NUL")` abweisen.
   - **P1-Nachweis**: Alle gültigen Win32-Pfade (einschließlich Nicht-UTF-8-UTF-16-Pfaden) und alle gültigen Argumente ohne innere NUL-Bytes funktionieren ohne Verhaltensänderung (`P1.1`–`P1.4`).

---

## 3. Bestätigt saubere Teilmodule und geprüfte Sicherheitsinvarianten

Gemäß Auftrag und `P8` (Anti-Overreporting-Gate) werden nachfolgend die Teilmodule und Prüfpunkte dokumentiert, die nach vollständiger statischer Prüfung aller zugehörigen Dateien keine weiteren Mängel aufweisen:

### 3.1 `cryptomator/` — Cryptomator Vault Format 8 (`19` Rust-Dateien + offizielle SIV-Testvektoren)

Geprüfte Dateien (vollständig):
- `native/crates/core/src/cryptomator/mod.rs`
- `native/crates/core/src/cryptomator/core/{mod.rs, cipher_combo.rs, kdf.rs, keys.rs, masterkey_file.rs, vault_config.rs, vault_files.rs, dir_ids.rs, names.rs, content_header.rs, content_chunks.rs, content_batch.rs, content_stream.rs, config_tests.rs, content_tests.rs, content_batch_tests.rs, names_tests.rs, vectors_tests.rs}` sowie `testdata/siv_mode_512.txt`

Bestätigte Sicherheits- und Spezifikationsinvarianten:
1. **Architektur-Reinheit (`P2.2`, `P2.3`)**: `cryptomator/core/` ist zu 100 % plattformunabhängig (null OS-spezifische Importe, null `#[cfg(windows)]`/`#[cfg(unix)]`, alle 19 Dateien unter 500 Zeilen und unter 50 KiB).
2. **Scrypt-KDF & DoS-Schutz (`kdf.rs:21–86`, `masterkey_file.rs:101–125`)**: Passwort wird vor der KDF-Ableitung spezifikationskonform nach Unicode NFC normalisiert (`passphrase.nfc().collect()`, in `Zeroizing<String>` gehalten) und mit dem pepper-verknüpften Salt verarbeitet. Alle Scrypt-Parameter werden strikt gegen Integer-Overflows und Speichererschöpfung validiert (`cost_n` Zweierpotenz in `2..=1_048_576`, `block_size_r` in `1..=64`, `parallelism == 1`, `128 * r * (N + 3) <= 1 GiB + 3072` sowie Abgleich gegen das dynamisch gemeldete freie RAM-Budget `available`).
3. **RFC 3394 Key-Wrap & Masterkey-Zeroizing (`keys.rs`, `masterkey_file.rs`)**: `Kek` (`Zeroizing<[u8; 32]>`) entpackt `primaryMasterKey` und `hmacMasterKey` über `aes_kw::KekAes256::unwrap` mit dem RFC-3394-Default-IV (`A6A6A6A6A6A6A6A6`). `versionMac` wird in konstanter Zeit über `Hmac::<Sha256>::verify_slice` gegen die Big-Endian-`u32`-Version geprüft. `Masterkey` und `Subkeys` löschen ihr Schlüsselmaterial deterministisch im `Drop` via `zeroize()`; `MasterkeyCell::wipe()` (`keys.rs:109–128`) überschreibt den Schlüssel im gesperrten Zustand sofort.
4. **JWT/JWS-Prüfung von `vault.cryptomator` (`vault_config.rs:76–175`)**: Strikte Header-Prüfung vor Claims-Auswertung (`kid == "masterkeyfile:masterkey.cryptomator"`, `typ` optional `"JWT"`, `alg`-Whitelist ausschließlich `HS256` / `HS384` / `HS512`, `raw_token.len() <= 64 KiB`), Signaturprüfung über den kombinierten 64-Byte-Schlüssel `enc_key || mac_key` in konstanter Zeit (`Mac::verify_slice`) **vor** dem JSON-Parsing der Claims (`format == 8`, `shorteningThreshold` in `16..=220`, `cipherCombo` in `{SIV_GCM, SIV_CTRMAC}`).
5. **AES-256-SIV, Verzeichnis-IDs und `.c9r`/`.c9s`-Namensverschlüsselung (`dir_ids.rs`, `names.rs`)**: Exakte Einhaltung der Cryptomator-/RFC-5297-Schlüsselreihenfolge (`Aes256SivAead` erhält `mac_key || enc_key`, verifiziert durch die offiziellen RFC-5297-/Cryptomator-Testvektoren in `vectors_tests.rs`). Verzeichnis-Pfadableitung `AES-SIV(dir_id, AAD=[]) → SHA-1 → RFC-4648-Base32 → d/<2>/<30>` (`dir_ids.rs:31–44`) und Dateinamen-Verschlüsselung `NFC(cleartext_name) → AES-SIV(parent_dir_id als AAD) → URL-safe Base64 mit '='-Padding + ".c9r"` (`names.rs:35–75`) sowie `.c9s`-Kürzung ab `shorteningThreshold` über `SHA-1(long_c9r_name) → Base64url + ".c9s/name.c9s"` + `"contents.c9r"` (`names.rs:88–145`) und Symlink-Layout `"symlink.c9r"` sind spezifikationsgetreu und frei von Pfad-Traversal (`validate_cleartext_name` verbietet leer, `.`, `..`, `/`, `\` und `\0`).
6. **Datei-Header & Chunk-Authentifizierung (`content_header.rs`, `content_chunks.rs`, `content_batch.rs`, `content_stream.rs`, `cipher_combo.rs`)**:
   - Sowohl `SIV_GCM` (68-Byte-Header: 12-Byte-Nonce + 40-Byte-AES-GCM-Payload `[0xFF×8 || file_key]` mit `nonce` als AAD + 16-Byte-GCM-Tag; Chunks: 12-Byte-Chunk-Nonce + bis zu 32.768 Bytes Ciphertext + 16-Byte-GCM-Tag mit `BE64(chunk_index) || header_nonce` als 20-Byte-AAD) als auch `SIV_CTRMAC` (88-Byte-Header: 16-Byte-Nonce + 40-Byte-AES-CTR-Payload + 32-Byte-HMAC-SHA256; Chunks: 16-Byte-Chunk-Nonce + Ciphertext + 32-Byte-HMAC-SHA256 über `header_nonce || BE64(chunk_index) || chunk_nonce || ciphertext`) authentifizieren Header, Dateischlüssel, Chunk-Reihenfolge und Dateibindung vollständig vor jeder Klartext-Freigabe.
   - Zufalls-Nonces stammen ausschließlich aus dem Betriebssystem-CSPRNG (`getrandom::getrandom`). Zusätzlich lehnen `decrypt_SIV_GCM` und `decrypt_SIV_CTRMAC` manipulierte Chunks ab, deren Chunk-Nonce identisch zur Header-Nonce ist (`content_chunks.rs`).
   - Alle Offset- und Größenberechnungen (`cleartext_size`, `file_size`, `SeekFrom`-Arithmetik in `DecryptingReader::seek` mit `checked_add`/`checked_add_signed`) sind überlaufsicher für alle `u64`-Dateigrößen.
   - *Hinweis zu Format-8-EOF-Trunkierung an exakter 32-KiB-Chunk-Grenze*: Dass das Abschneiden ganzer Chunks exakt am Dateiende ohne separates Dateilängen-Metadatum im Format-8-Stream kryptografisch ein gültiges Präfix bildet, ist eine inhärente Eigenschaft der offiziellen Cryptomator-Vault-Format-8-Spezifikation; eine proprietäre Formatänderung würde bestehende Cryptomator-Tresore brechen (`P1.1`-Veto) und ist daher ausdrücklich **kein** Befund.

### 3.2 `creds/` — Versiegelter Geheimnisspeicher, Key-Protector und Plattformadapter (`19` Rust-Dateien)

Geprüfte Dateien (vollständig):
- `native/crates/core/src/creds/mod.rs`
- `native/crates/core/src/creds/core/{sealed_record.rs, sealed_record_tests.rs, transaction.rs, types.rs}`
- `native/crates/core/src/creds/os/{key_protector.rs, linux_file_store.rs, linux_file_store_fs.rs, linux_file_store_keys.rs, linux_file_store_migrate.rs, linux_file_store_port_tests.rs, linux_file_store_tests.rs, linux_os.rs, linux_systemd_creds.rs, private_storage_tests.rs, private_storage_unix.rs, private_storage_windows.rs, shared.rs, windows.rs}`

Bestätigte Sicherheitsinvarianten (abseits `R1-1-SEC-002`, `R1-1-SEC-003`, `R1-1-SEC-006`, `R1-1-SEC-007`, `R1-1-SEC-009`, `R1-1-SEC-010` sowie der bereits in `V1-1` erfassten `R1-1-007` und `R1-1-018`):
1. **AEAD-Format `SESEC02\0` (`sealed_record.rs`)**: `ChaCha20Poly1305` mit frischer 96-Bit-CSPRNG-Nonce pro Schreibvorgang (`getrandom`), 57-Byte-AAD (`MAGIC_V2 || format_version || account_digest || key_id`) verhindert zuverlässig Cross-Account-Verwechslung, Downgrade und Key-Substitution. Exakte Längenprüfung des Ciphertexts (`MAX_SECRET_BYTES = 16 KiB`), Key-Wrapping über `wrap_data_key` / `unwrap_data_key` mit eigenem Domain-Separator `WRAP_AAD = b"smart_explorer:data-key-wrap:v2"`.
2. **Sichere In-Place-Migration Format 1 → Format 2 (`linux_file_store_migrate.rs:139–167`, `linux_file_store_fs.rs:297–325`)**: Jeder migrierte Eintrag wird erst als `0600`-Stage-Datei versiegelt, per `sync_all()` persistiert, zurückgelesen und testweise entsiegelt, danach atomar per `renameat` veröffentlicht, nochmals vom Zielnamen gelesen und verifiziert; erst danach wird der noch offene alte Klartext-Inode mit Nullen überschrieben (`scrub(&plain_file)` + `sync_data()`).
3. **Windows Credential Manager (`creds/os/windows.rs`)**: Korrekte UTF-16-Pufferlebensdauer bei `CredWriteW`, `CredReadW` (`CredFree` in RAII/Cleanup) und `CredDeleteW`, `CRED_PERSIST_LOCAL_MACHINE` / User-Session-DPAPI-Bindung ohne Klartext-Dateien, sofortiges Zeroizing temporärer UTF-16-Geheimnispuffer.

### 3.3 `local_access/` — Handle-Confinement, NTFS-MFT-Parser und Windows/Linux-OS-Adapter (`65` Rust-Dateien)

Geprüfte Dateien (vollständig):
- `native/crates/core/src/local_access/{mod.rs, directory_handle_tests.rs}`
- `native/crates/core/src/local_access/core/{entry_error.rs, protocol.rs, protocol_tests.rs, regular.rs}`
- `native/crates/core/src/local_access/core/mft/{mod.rs, attributes.rs, bytes.rs, index.rs, layout.rs, mft_task_fixtures.rs, mft_task_tests.rs, record.rs, stream.rs, tree.rs, walk.rs}`
- `native/crates/core/src/local_access/os/linux_os.rs`
- `native/crates/core/src/local_access/os/linux/{confined.rs, create.rs, directory_handle.rs, private_ancestors.rs, quarantine.rs, removable_task_tests.rs, remove.rs}`
- `native/crates/core/src/local_access/os/windows/{mod.rs, access_fixtures.rs, broker.rs, broker_pins.rs, confined.rs, confined_names.rs, confined_native.rs, create.rs, directory.rs, directory_buffers.rs, directory_class.rs, directory_handle.rs, directory_identity.rs, directory_records.rs, directory_rename.rs, directory_tests.rs, directory_watch.rs, elevation.rs, held_delete.rs, held_delete_tests.rs, helper_task.rs, image_lock.rs, paths.rs, pipe.rs, private_access.rs, private_ancestors.rs, private_security.rs, privilege.rs, publication.rs, publication_task_tests.rs, quarantine.rs, read.rs, regular.rs, remove.rs, startup_regression_task_tests.rs, sync_link_task_tests.rs, volume_mount.rs, volume_mount_tests.rs}`
- `native/crates/core/src/local_access/os/windows/mft/{mod.rs, volume.rs}`

Bestätigte Sicherheits- und FFI-Invarianten (abseits `R1-1-SEC-001`, `R1-1-SEC-003`, `R1-1-SEC-004`, `R1-1-SEC-005`, `R1-1-SEC-007`, `R1-1-SEC-008`, `R1-1-SEC-011`):
1. **NTFS-MFT-Parser (`core/mft/*`, `os/windows/mft/*`)**: Vollständig bounds-geprüftes Byte-Parsing ohne `unsafe` in `core/mft/*`, Multi-Sector-USA-Fixup-Validierung (`record.rs`), Schutz vor Eltern-Kind-Zyklen über `Bits`-Besuchsmenge (`tree.rs`), Hardlink-Deduplizierung, exakte Trennung von umleitenden Name-Surrogate-Reparse-Tags und regulären Daten-Reparse-Tags, `Vec::try_reserve_exact` gegen OOM-Panics und Volume-Handle-Validierung über `FSCTL_GET_NTFS_VOLUME_DATA` (`volume.rs`).
2. **Windows NT-Handle-Confinement & FFI (`confined_native.rs`, `directory_rename.rs`, `directory_buffers.rs`, `held_delete.rs`)**:
   - `NtCreateFile` und `NtSetInformationFile` arbeiten strikt relativ zu `ObjectAttributes.RootDirectory` mit `FILE_OPEN_REPARSE_POINT` und einzelner validierter Komponente (`confined_names.rs` lehnt leer, `.`, `..`, `/`, `\`, `:` und innere NUL-Zeichen ab).
   - Das `#[repr(C)]`-Layout von `Rename` in `confined_native.rs` und `directory_rename.rs` entspricht auf 64-Bit-Windows (`x86_64` und `aarch64`) bytegenau der WDK-Struktur `FILE_RENAME_INFORMATION` / `FILE_RENAME_INFORMATION_EX` (Offset 0: `Flags`/`ReplaceIfExists` + Padding, Offset 8: `RootDirectory: HANDLE`, Offset 16: `FileNameLength: u32`, Offset 20: `FileName: [u16; 1]`, Headergröße 20 Bytes vor dem flexiblen UTF-16-Namen). *Annahme: Smart Explorer unterstützt für Windows gemäß `native/Cargo.toml` und `.github/workflows/release.yml` ausschließlich 64-Bit-Ziele; für ein hypothetisches 32-Bit-Windows-Target würde sich der Offset von `RootDirectory` auf 4 verschieben.*
   - Bei unbestätigtem `STATUS_PENDING` aus `NtSetInformationFile` oder `NtFlushBuffersFileEx` (`confined_native.rs`, `directory_rename.rs`, `publication.rs`) wird der Heap-allozierte `IO_STATUS_BLOCK` samt Handle bewusst per `std::mem::forget` gepinnt, sodass ein verspäteter Kernel-I/O-Abschluss niemals freigegebenen Stack- oder Heap-Speicher korrumpieren kann (`P3.4`).
   - `privilege.rs` (`BackupRead`) bindet `SeBackupPrivilege` strikt an einen Thread-Impersonation-Token (`PhantomData<*mut ()>` erzwingt `!Send` und `!Sync`) und ruft im Fehlerfall von `SetThreadToken(null)` `std::process::abort()` auf, damit kein Thread mit verirrtem Privileg weiterläuft.
3. **Windows Broker-Authentifizierung (`elevation.rs`, `helper_task.rs`, `broker_pins.rs`)**: Wechselseitige PID-Prüfung über `GetNamedPipeClientProcessId` / `GetNamedPipeServerProcessId`, Vergleich des geöffneten Prozess-Images (`QueryFullProcessImageNameW`) plus SHA-256-Inhaltsprüfung des gepinnten Binaries vor jeder Freigabe sowie strikte Pfadpräfix-Bindung an die vom Nutzer bestätigte Wurzel.
4. **Linux Handle-Confinement (`os/linux/confined.rs`, `private_ancestors.rs`, `remove.rs`)**: Schrittweise Traversierung über `O_PATH | O_NOFOLLOW | O_CLOEXEC`, Mount-Grenzen-Prüfung über `statx(..., STATX_MNT_ID)` (`stx_mnt_id`), TOCTOU-freies Wiederöffnen gehaltener Inodes über `/proc/self/fd/<fd>` mit anschließendem `(dev, ino)`- und `mount_id`-Abgleich, atomares No-Replace-Umbenennen über `SYS_renameat2(..., RENAME_NOREPLACE)` und Bind-Mount-Erkennung über `/proc/self/mountinfo` (`private_ancestors.rs`).

### 3.4 `host/` und `support_dirs.rs` — Atomare Dateiersetzung, File-Proof, Prozess- & Speicherbudget (`16` Rust-Dateien)

Geprüfte Dateien (vollständig):
- `native/crates/core/src/support_dirs.rs`
- `native/crates/core/src/host/mod.rs`
- `native/crates/core/src/host/core/{compress_policy.rs, compress_policy_tests.rs, sensor_parse.rs, sensor_parse_tests.rs}`
- `native/crates/core/src/host/os/{linux_file_proof.rs, unix.rs, unix_process.rs, unix_replace.rs, windows.rs, windows_file_proof.rs, windows_process.rs, windows_replace.rs}`
- `native/crates/core/src/host/os/shared/{memory.rs, sensors.rs}`

Bestätigte Sicherheitsinvarianten (abseits `R1-1-SEC-004`, `R1-1-SEC-012` sowie des bereits in `V1-1` erfassten `R1-1-007`):
1. **Inkarnationssicherer `FileProof` (`linux_file_proof.rs`, `windows_file_proof.rs`)**:
   - Unter Linux: Strikte Beschränkung auf verifizierte lokale Dateisysteme (`EXT4_SUPER_MAGIC`, `XFS_SUPER_MAGIC`, `BTRFS_SUPER_MAGIC` via `fstatfs`), Bindung der Dateisystem-UUID (`FS_IOC_GETFSUUID`) plus Export-Handle (`SYS_name_to_handle_at` mit `AT_EMPTY_PATH`) und Zurückweisung von Wildcard-Generationsnummern (`0` und `u32::MAX`), sodass wiederverwendete Inode-Nummern nicht fälschlich als dieselbe Datei-Inkarnation akzeptiert werden.
   - Unter Windows: Zurückweisung von Remote-Geräten (`FILE_REMOTE_DEVICE` via `NtQueryVolumeInformationFile` / `FileFsDeviceInformation`), Beschränkung auf `"NTFS"` (`GetVolumeInformationByHandleW`), Prüfung der 64-Bit-`FileId` auf von Null verschiedenes 48-Bit-MFT-Segment **und** von Null verschiedene 16-Bit-Sequenznummer (`FileIdInfo`).
2. **Prozess-Startzeit-Bindung gegen PID-Reuse (`unix_process.rs`, `windows_process.rs`)**:
   - Unter Linux liest `process_alive_and_matches` `/proc/<pid>/stat`, parst das Feld `starttime` sicher rechts der letzten schließenden Klammer `')'` von `comm` (immun gegen Leerzeichen und Klammern im Prozessnamen) und gleicht es exakt gegen die erwartete Startzeit ab.
   - Unter Windows prüft `process_alive_and_matches` `GetExitCodeProcess` (`STILL_ACTIVE` plus `WaitForSingleObject(..., 0) == WAIT_TIMEOUT`, immun gegen einen regulären Prozess-Exitcode `259`) zusammen mit `GetProcessTimes` (`lpCreationTime`).
3. **Atomare Dateiersetzung (`unix_replace.rs`, `windows_replace.rs`)**: `unix_replace` nutzt atomares `std::fs::rename`; `windows_replace` nutzt `MoveFileExW(MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)` mit begrenztem Backoff ausschließlich auf transiente Sharing-/Lock-Fehler (`ERROR_ACCESS_DENIED = 5`, `ERROR_SHARING_VIOLATION = 32`, `ERROR_LOCK_VIOLATION = 33`) und bricht bei harten Fehlern sofort ab.
4. **Speicherbudget (`host/os/shared/memory.rs`)**: Plattformneutrales `os/shared`-Modul ohne OS-FFI (`P2.2`-konform), geklammertes Budget (`64 MiB..=2 GiB`), überlaufsichere Reservierung mit `Condvar`-Warteschleife, periodischer Cancellation-Prüfung (`P4.3`) und deterministischer RAII-Freigabe im `Drop` von `Reservation`.
