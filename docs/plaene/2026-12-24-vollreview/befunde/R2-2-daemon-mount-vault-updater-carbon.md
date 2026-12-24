# Vollreview Welle R2 (Dept 2B) — Engine-Kernbereich Daemon, Mounts, Tresore, Cloud-Backends, Verbindungen und Updater

- **Auditor**: `R2-2 Daemon, Mount, Vault & Updater Auditor (Carbon)`
- **Stand**: 2026-12-24 · **Basis**: `v0.5.231` (Commit `45209f42`)
- **Prüfrubrik**: `docs/plaene/2026-12-24-vollreview/review-parameter.md` (Parameter `P1` bis `P5` sowie Berichtsstandard `P8`)

---

## 1. Geprüfter Gesamtumfang und Befundübersicht

### 1.1 Vollständiger Umfang der gelesenen Referenz- und Wurzeldateien (9 Dateien)
1. `docs/plaene/2026-12-24-vollreview/review-parameter.md` (Zeilen 1–156)
2. `docs/ARCHITEKTUR.md` (Zeilen 1–382)
3. `docs/TODO.md` (Zeilen 1–503)
4. `AGENTS.md` (Zeilen 1–232)
5. `docs/oberflaechen/laufwerke.md` (Zeilen 1–182)
6. `docs/oberflaechen/tresore.md` (Zeilen 1–147)
7. `docs/oberflaechen/einstellungen.md` (Zeilen 1–276)
8. `native/crates/engine/Cargo.toml` (Zeilen 1–129)
9. `native/crates/engine/src/lib.rs` (Zeilen 1–94)

### 1.2 Vollständiger Umfang der 12 geprüften Engine-Module (`native/crates/engine/src/`, zusammen 866 Dateien mit 180.870 Zeilen)
1. `daemon/` (326 Dateien, 69.881 Zeilen)
2. `mount/` (220 Dateien, 44.242 Zeilen)
3. `vault/` (106 Dateien, 24.674 Zeilen)
4. `gdrive/` (90 Dateien, 19.262 Zeilen)
5. `webdav/` (33 Dateien, 6.993 Zeilen)
6. `connect/` (23 Dateien, 3.683 Zeilen)
7. `updater/` (37 Dateien, 7.788 Zeilen)
8. `autostart/` (4 Dateien, 954 Zeilen)
9. `keep_awake/` (6 Dateien, 665 Zeilen)
10. `notify_desktop/` (4 Dateien, 179 Zeilen)
11. `folder_index/` (13 Dateien, 1.735 Zeilen)
12. `http_resume/` (4 Dateien, 814 Zeilen)

### 1.3 Befundzahlen nach Schweregrad

| Schweregrad | Anzahl | Befund-IDs |
| --- | ---: | --- |
| `K0 (Blocker)` | 2 | `R2-2-001`, `R2-2-002` |
| `K1 (Hoch)` | 10 | `R2-2-003`, `R2-2-004`, `R2-2-005`, `R2-2-006`, `R2-2-007`, `R2-2-008`, `R2-2-009`, `R2-2-010`, `R2-2-011`, `R2-2-012` |
| `K2 (Mittel)` | 5 | `R2-2-013`, `R2-2-014`, `R2-2-015`, `R2-2-016`, `R2-2-017` |
| `K3 (Niedrig)` | 1 | `R2-2-018` |
| **Gesamt** | **18** | **`R2-2-001` bis `R2-2-018`** |

### 1.4 Bekannte Grenzen außerhalb des zugewiesenen Lesebereichs und explizite Annahmen
- **Unbekannte Angabe außerhalb des zugewiesenen Lesebereichs (Aufrufer in höheren Crates)**: Die Aufrufer der öffentlichen `smart_explorer_engine`-Schnittstellen in den 3 höheren Crates `native/crates/gui`, `native/crates/cli` und `native/crates/mobile` sowie die Implementierungen in den 3 tieferen Crates `native/crates/transfer`, `native/crates/storage` und `native/crates/core` liegen außerhalb des zugewiesenen Lesebereichs dieses Berichts. Wo ein Befund von den übergebenen Argumenten eines Aufrufers aus `gui`, `cli` oder `transfer` abhängt (`R2-2-002`, `R2-2-006`, `R2-2-017`), ist diese Schnittstellengrenze im jeweiligen Befund ausdrücklich benannt.
- **Annahme zur Dokany-Bibliothek (`dokan2.dll`)**: In `R2-2-003` gilt die aus der Dokany-2.x-C-API abgeleitete Annahme, dass `DokanInit()` und `DokanShutdown()` in `dokan2.dll` (Mindestversion `2.3.1`, geprüft in `mount/os/windows/runtime.rs:14`) prozessglobale Synchronisationsstrukturen ohne internen Referenzzähler initialisieren und freigeben. Selbst unabhängig von dieser Annahme ist das Aufrufen von `DokanInit()` und `DokanShutdown()` in `DokanyRuntime::preflight()` funktional überflüssig, weil `DokanVersion` und `DokanDriverVersion` bereits vor `DokanInit()` gelesen werden.

---

## 2. Verifizierte Befunde (sortiert `K0` → `K1` → `K2` → `K3`)

### `R2-2-001` — Desktop-Rollback (`updater::revert_to`) installiert unter Linux eine nicht-ausführbare Programmdatei (`EACCES`) und löscht sofort das funktionierende Original; zusätzlich leaken Rollback-Downloads und `.update-old`-Dateien

1. **ID**: `R2-2-001`
2. **Parameter**: `P1.4`, `P4.1`, `P4.2`, `P5.3`
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - `native/crates/engine/src/updater/os/shared/archive.rs:159-174` (`archive_binary`): Erzeugt die Archivdatei per `tempfile::NamedTempFile::new_in(&vd)` (Dateimodus `0600` unter Unix) und kopiert ausschließlich Bytes mittels `std::io::copy(&mut source, temp.as_file_mut())` ohne Ausführbarkeits-Bits (`0755`).
   - `native/crates/engine/src/updater/os/shared/feed_release.rs:115-124, 147-173` (`download_version` → `download_with_required_sha256`): Lädt eine frühere Release-Version per `http_download(url, &dest, size)` (`std::fs::File::create`, Modus `0644` unter Standard-Umask) herunter, prüft `verify_sha256(&dest, &hash)` und gibt `dest` zurück, ohne `os::mark_staged_executable(&dest)` aufzurufen (im Gegensatz zum Vorwärts-Update in `native/crates/engine/src/updater/os/shared/feed.rs:149`).
   - `native/crates/engine/src/updater/os/linux_os.rs:87-91, 269-289` (`revert_to` → `swap_in`): Prüft `rollback_sha256(archived)` und übergibt `archived` unverändert an `replace_file_with_staged(new_exe, &cur_exe, "Programmdatei", Some(expected_sha256))`.
   - `native/crates/engine/src/updater/core/core.rs:95-133, 135-191` (`copy_file_checked`, `replace_file_with_staged`, `unique_sibling`): `std::fs::copy(staged, &pending)` übernimmt die Dateirechte von `staged` (`0600` aus `archive_binary` oder `0644` aus `download_version`) statt der Rechte von `target` (im Gegensatz zu `native/crates/engine/src/updater/os/shared/cli_swap.rs:279-299`, das vor dem Rename `target`-Permissions auf die Staging-Datei kopiert). Danach benennt Zeile 146 `target` nach `old` (`<name>.update-old.<pid>.<nanos>`) um, Zeile 166 benennt `pending` nach `target` um, und Zeile 177 löscht `old` sofort per `let _ = std::fs::remove_file(&old);`.
   - Zusatzbeleg Dateilecks:
     - Unter Windows nutzt `updater/os/windows.rs` für `revert_to` ebenfalls `swap_in` → `replace_file_with_staged` (`core.rs:142, 177, 190`). Weil das laufende Binary unter Windows gesperrt ist, bleibt `<Name>.exe.update-old.<pid>.<nanos>` im Installationsordner zurück. `cleanup_old_binaries` (`native/crates/engine/src/updater/os/shared/archive.rs:11-17, 34-46`) sucht jedoch ausschließlich nach Dateinamen mit Präfix `<stem>_old` und Endung `.exe`, sodass `<Name>.exe.update-old.<pid>.<nanos>` niemals bereinigt wird.
     - `download_version` (`feed_release.rs:119`) legt Downloads mit Präfix `"rollback_download"` im AppData-Ordner ab; `STAGED_PREFIXES` (`native/crates/engine/src/updater/os/shared/staging.rs:10-15`) umfasst jedoch nur die 4 Präfixe `"update_download_"`, `"updater_download_"`, `"cli_download_"` und `"launcher_download_"`, sodass verwaiste `rollback_download_*`-Dateien von `cleanup_abandoned_staging` niemals entfernt werden.
5. **Realer Auslösepfad & Auswirkung**:
   - Führt ein Linux-Nutzer ein Rollback auf eine lokal archivierte Version (`archive_binary`, Modus `0600`) oder auf eine von GitHub geladene frühere Version (`download_version`, Modus `0644`) über `updater::revert_to` aus, besitzt die neu eingesetzte Programmdatei unter `cur_exe` kein Execute-Bit (`x`).
   - Unmittelbar nach dem `rename(&pending, target)` löscht `replace_file_with_staged` (`core.rs:177`) das zuvor funktionierende Binary `old`. Jeder anschließende Neustart (`--updated`), Desktop-Launcher-Aufruf und Autostart-Versuch scheitert mit `Permission denied` (`EACCES`, OS-Fehler 13); die Desktop-Installation ist bis zu einem manuellen `chmod +x` oder Neuinstallationslauf unstartbar.
6. **Prüfung auf bestehende Absicherung**:
   - Weder `archive_binary` (`archive.rs:159-175`), noch `download_with_required_sha256` (`feed_release.rs:147-173`), noch `revert_to` (`linux_os.rs:269-289`), noch `swap_in` (`linux_os.rs:87-91`), noch `replace_file_with_staged` (`core.rs:135-179`) setzen `0o755` oder kopieren die `Permissions` der bestehenden Zieldatei `cur_exe`. In `docs/TODO.md` und `docs/ARCHITEKTUR.md` ist dies keine gewollte Grenze; `P1.4` fordert ausdrücklich einen vollautomatisch funktionierenden Rollback-Pfad.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `replace_file_with_staged` (beziehungsweise über einen OS-Adapter analog zu `cli_swap.rs:279-299`) vor dem `rename(&pending, target)` die Dateirechte von `target` übernehmen und unter Unix zusätzlich mindestens `0o755` über `os::mark_staged_executable(&pending)` sicherstellen; außerdem `os::mark_staged_executable(&dest)` in `archive_binary` (vor `persist`) und in `download_with_required_sha256` aufrufen.
   - `"rollback_download_"` in `STAGED_PREFIXES` (`staging.rs:10-15`) aufnehmen und die Umbenennung alter Binaries in `replace_file_with_staged` auf das von `cleanup_old_binaries` erkannte Schema `<stem>_old_<pid>_<nanos><suffix>` vereinheitlichen (oder `cleanup_old_binaries` um `.update-old.` ergänzen).
   - Null-Regressions-Nachweis: Keine Änderung an Update-Manifesten, CLI-Flags, Persistenzformaten oder Nutzerabläufen; bestehende Archive ohne `+x` funktionieren beim Rollback sofort ohne Nutzereingriff.

---

### `R2-2-002` — Prozesslokale Tresor-Mount-Tabelle (`vault::local_store::mounts`) bricht in Client-Prozessen die Tresor-Klartextgrenze (unverschlüsselte Tresorpfade in `folder_index.txt` unter Windows, fehlende Tresor-/Site-Zuordnung in `TransferVault::mount_of` und ungefilterter In-Memory-`FolderIndex`)

1. **ID**: `R2-2-002`
2. **Parameter**: `P3.1`, `P3.2`, `P4.2`
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - `native/crates/engine/src/daemon/os/shared/mount_termination.rs:130`: Einziger Produktionsaufrufer von `crate::vault::publish_vault_mount(site, &root)` im gesamten Engine-Crate; läuft ausschließlich im Hintergrund-Worker-Prozess (`--sync-daemon`).
   - `native/crates/engine/src/vault/os/shared/local_store.rs:374-455` (`mounts`, `publish_vault_mount`, `vault_mount_roots`, `vault_mount_of`, `shows_vault`, `VaultPlaces::now`): Speichert aktive Tresor-Einhängepunkte ausschließlich in einem prozesslokalen `static MOUNTS: OnceLock<Mutex<Vec<(String, PathBuf)>>>`. In getrennten Desktop-Prozessen (GUI, CLI `se`, MCP-Server `se mcp`) ist `MOUNTS` dauerhaft leer.
   - `native/crates/engine/src/vault/os/shared/transfer_blob_context.rs:167-208` (`local_site`): Belegt die Prozessgrenze selbst im Kommentar („Desktop clients need the worker's active mappings too“) und fragt `crate::daemon::list_mounts()` per IPC ab, wenn `!hosts_register()`. Genau dieser IPC-Abgleich fehlt jedoch in `vault_mount_roots()` (`local_store.rs:400-416`), `vault_mount_of()` (`local_store.rs:420-426`), `VaultPlaces::now()` (`local_store.rs:441-448`) und `VaultTransfers::mount_of()` (`native/crates/engine/src/vault/os/shared/transfer_port.rs:60-62`).
   - `native/crates/engine/src/mount/os/windows/host.rs:341-349`: Dokany-Laufwerke werden ohne `DOKAN_OPTION_NETWORK` als lokaler Laufwerksbuchstabe (Windows-Laufwerkstyp `DRIVE_FIXED`, beispielsweise `Z:\`) eingehängt; unter Windows existiert zudem kein `XDG_RUNTIME_DIR`-Fallback (`local_store.rs:407`).
   - `native/crates/engine/src/folder_index/os/walk.rs:19-173` (`build_index_excluding`) und `native/crates/engine/src/folder_index/os/shared.rs:86-110` (`build_message`): `build_index_excluding` prüft `VaultPlaces` während des Verzeichnis-Walks nicht und liefert das ungefilterte `index`-Objekt über `IndexMsg::Complete(index)` (`shared.rs:106`) an den Aufrufer aus.
   - `native/crates/engine/src/folder_index/os/persistence.rs:120-129` (`write_and_replace`): Ruft `let vault = crate::vault::VaultPlaces::now();` auf, um Tresorpfade gemäß Kommentar „K11/K12 of the vault plan: vault locations and vault drives are never written to the index file“ aus `folder_index.txt` herauszuhalten.
5. **Realer Auslösepfad & Auswirkung**:
   - **Szenario 1 (Windows `folder_index.txt`-Klartextleck, Verstoß gegen K11)**: Ein Nutzer entsperrt unter Windows einen Tresor und hängt ihn als Laufwerk `Z:\` ein (`--sync-daemon` ruft `publish_vault_mount` in seinem eigenen Prozess auf). Startet oder aktualisiert die Desktop-GUI den Ordnerindex über `FolderIndex::build_async` mit den lokalen Laufwerkswurzeln (Unbekannte Angabe außerhalb des zugewiesenen Lesebereichs: die konkrete Wurzelliste wird vom Aufrufer in `crates/gui` übergeben; `Z:\` erscheint unter Windows mangels `DOKAN_OPTION_NETWORK` als reguläres `DRIVE_FIXED`-Laufwerk), ist `VaultPlaces::now()` im GUI-Prozess leer. `FolderIndex` durchläuft sämtliche entsperrten Unterordner auf `Z:\` und schreibt alle Klartext-Ordnerpfade des Tresors unverschlüsselt in `%APPDATA%\smart-explorer\folder_index.txt` auf die Festplatte. Dort bleiben sie auch nach dem Sperren des Tresors im Klartext erhalten.
   - **Szenario 2 (In-Memory-Leak in `FolderIndex` auf Windows und Linux)**: Selbst wenn `VaultPlaces::now()` greift (beispielsweise unter Linux über `XDG_RUNTIME_DIR/smart-explorer/Tresore`), durchläuft `walk::build_index_excluding` bei einer umschließenden Scan-Wurzel das gemountete Tresorverzeichnis, erzeugt unnötige FUSE-/Dokany-Metadaten-Zugriffe und behält die Klartext-Pfade im zurückgegebenen In-Memory-`FolderIndex` (`IndexMsg::Complete(index)`), weil nur `persistence.rs` beim Schreiben und Laden filtert, nicht aber `walk.rs`.
   - **Szenario 3 (`TransferVault::mount_of` / K20 Log-Versiegelung in Client-Prozessen)**: Führt die Desktop-GUI, die CLI oder `se mcp` einen lokalen Transfer aus einem oder in ein eingehängtes Tresorlaufwerk aus, liefert `TransferVault::mount_of` (`transfer_port.rs:60-62`) unter Windows `None` (Pfad wird gar nicht als Tresor erkannt; Transfer-Logs werden unversiegelt im Klartext geschrieben) und unter Linux `Some(None)` (keine `site`-ID für `seal_log_fields` verfügbar, obwohl der laufende `--sync-daemon` die exakte `site`-ID kennt).
6. **Prüfung auf bestehende Absicherung**:
   - `vault/core/klartext_policy.rs` definiert die Richtlinien rein deklarativ; die Durchsetzung für Dateisystempfade hängt an `vault_mount_roots()` / `vault_mount_of()` / `VaultPlaces::now()`. Dass Client-Prozesse die Mount-Zuordnung des Daemons nicht über `MOUNTS` sehen, wurde in `transfer_blob_context.rs:172-207` bereits für einen Einzelpfad behoben, aber nicht in `local_store.rs` zentralisiert.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Die Abfrage aktiver Tresor-Mounts des laufenden Workers (`!hosts_register() && crate::daemon::is_running()` → `crate::daemon::list_mounts()`, gefiltert auf `MountSource::Vault { site, .. }` mit ihrem aktiven `mount_point`) direkt in `vault_mount_roots()` (`vault/os/shared/local_store.rs:400`) aufnehmen (analog zu `transfer_blob_context.rs:177-205`, ohne einen gestoppten Worker zu starten). Damit erhalten `vault_mount_of`, `shows_vault`, `VaultPlaces::now` und `TransferVault::mount_of` in GUI, CLI und MCP automatisch auf Windows und Linux die vollständigen `(Some(site), root)`-Paare.
   - Zusätzlich in `folder_index/os/walk.rs` (`build_index_excluding`) zu Beginn `VaultPlaces::now()` abfragen und Verzeichnisse, für die `vault.shows_vault(...)` zutrifft, gar nicht erst betreten oder in `FolderIndex` einfügen.
   - Null-Regressions-Nachweis: Keine Protokolländerung (`list_mounts` existiert bereits unverändert im Daemon-IPC), keine neuen Nutzerabfragen, und bestehende `folder_index.txt`-Dateien werden beim nächsten Laden/Speichern automatisch von Tresorpfaden bereinigt (`persistence.rs:98`).

---

### `R2-2-003` — Ungeschützte prozessglobale `DokanInit()`- und `DokanShutdown()`-Aufrufe in `DokanyRuntime::preflight`

1. **ID**: `R2-2-003`
2. **Parameter**: `P3.4`, `P4.2`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/mount/os/windows/runtime.rs:153-209` (`DokanyRuntime::preflight` → `preflight_with`): Lädt `dokan2.dll`, prüft `api.version` und `api.driver_protocol_version` (Zeilen 170–194) und ruft anschließend in Zeile 195 `unsafe { (api.init)() }` (`DokanInit`) auf.
   - `native/crates/engine/src/mount/os/windows/runtime.rs:378-382` (`impl Drop for RuntimeInner`): Ruft beim Drop von `DokanyRuntime` in Zeile 380 `unsafe { (self.api.shutdown)() }` (`DokanShutdown`) auf, bevor `FreeLibrary` das DLL-Handle freigibt.
   - `native/crates/engine/src/mount/os/windows/host.rs:69-71` (`preflight_runtime`): Ruft `DokanyRuntime::preflight().map(|_| ())` auf und verwirft die zurückgegebene `DokanyRuntime` sofort am Funktionsende.
   - `native/crates/engine/src/mount/os/shared/runtime_info.rs:25-27, 59-74` (`drive_runtime_ready`, `drive_runtime_info`): Beide Statusabfragen rufen unter Windows `super::windows::preflight_runtime()` ohne prozessweiten Mutex auf und werden im `--sync-daemon` von nebenläufigen IPC-Client-Threads bedient (`daemon/os/shared/ipc_host_ext.rs` / `mount_manager_host.rs`).
5. **Realer Auslösepfad & Auswirkung**:
   - Fragen zwei IPC-Clients (beispielsweise Desktop-GUI „Laufwerke“-Ansicht und CLI `se mount status` oder `se status`) gleichzeitig den Laufwerk-Runtime-Status im Daemon ab — oder wird `preflight_runtime()` in einem Prozess aufgerufen, der bereits eine aktive `DokanyRuntime` hält —, hält Windows `dokan2.dll` über denselben Modul-Referenzzähler einmal im Adressraum geladen.
   - Sobald der erste `preflight_runtime()`-Aufruf endet, ruft sein `RuntimeInner::drop` `DokanShutdown()` auf die gemeinsam geladene `dokan2.dll` auf, während der zweite Thread gleichzeitig `DokanInit()` oder Dokany-API-Funktionen ausführt (Data Race / Use-after-Free in den globalen `dokan2.dll`-Strukturen; siehe Abschnitt 1.4 zur Dokany-Bibliotheksannahme).
6. **Prüfung auf bestehende Absicherung**:
   - Weder `runtime.rs` noch `host.rs` noch `runtime_info.rs` synchronisieren `DokanInit`/`DokanShutdown` über einen prozessweiten Mutex oder `OnceLock`/Referenzzähler.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Reine Vorabprüfungen (`preflight_runtime` für `drive_runtime_ready` und `drive_runtime_info`) von der aktiven Mount-Host-Initialisierung trennen: Für den Preflight genügen `load_selected_library`, Symbolauflösung sowie die Prüfungen von `(api.version)()` und `(api.driver_protocol_version)()` ohne `DokanInit()`/`DokanShutdown()`.
   - Für echte Mount-Sitzungen `DokanInit()`/`DokanShutdown()` hinter einem prozessweiten, Mutex-geschützten Referenzzähler kapseln, sodass `DokanInit()` nur beim Übergang `0 -> 1` und `DokanShutdown()` erst beim Übergang `1 -> 0` aufgerufen wird.
   - Null-Regressions-Nachweis: Keine Änderung am externen Verhalten oder an der Dokany-Treibererkennung; ausschließlich Eliminierung der FFI-Race-Condition.

---

### `R2-2-004` — `UploadQueue::promote_due` verletzt die Single-Flight-Invariante pro Datei (`self.queued`), startet parallele Doppel-Uploads derselben Datei und beendet den Unmount-Drain vorzeitig

1. **ID**: `R2-2-004`
2. **Parameter**: `P4.1`, `P4.2`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/mount/core/upload_queue.rs:127-135` (`QueueState::push`): Prüft `if self.active.contains(&id)` und sonst `else if self.queued.insert(id)`, bevor `self.pending.push_back(entry)` ausgeführt wird.
   - `native/crates/engine/src/mount/core/upload_queue.rs:250-265` (`UploadQueue::done` bei `Uploaded::Failed`): Legt den fehlgeschlagenen Eintrag für den Backoff in `state.delayed.push((Instant::now() + pause, Arc::clone(entry)))` ab; `id` ist zu diesem Zeitpunkt weder in `state.active` noch in `state.queued`.
   - `native/crates/engine/src/mount/core/upload_queue.rs:137-147` (`QueueState::promote_due`):
     ```rust
     if self.delayed[index].0 <= now {
         let (_, entry) = self.delayed.swap_remove(index);
         self.pending.push_back(entry);
     }
     ```
     `promote_due` verschiebt den fälligen Eintrag nach `self.pending`, fügt `entry_key(&entry)` jedoch **nicht** in `self.queued` ein.
   - `native/crates/engine/src/mount/core/upload_queue.rs:149-154, 237-240, 297-311` (`take`, `done`, `take_for_drain`): `state.active` ist ein `HashSet<usize>` (`id`), kein Zähler.
5. **Realer Auslösepfad & Auswirkung**:
   1. Ein Hintergrund-Upload für Datei `A` schlägt fehl (kurzer Netzwerkfehler) und landet in `state.delayed`.
   2. Nach Ablauf von `pause` ruft ein Worker `promote_due` auf: `A` wird in `state.pending` eingereiht (hinter laufenden oder wartenden Einträgen), ohne dass `id(A)` in `state.queued` steht.
   3. Während `A` noch in `state.pending` wartet, schließt eine Anwendung auf dem gemounteten Laufwerk ein weiteres Handle auf `A` (`enqueue` → `push`): Da `active` `id(A)` nicht enthält und `queued.insert(id(A))` wegen des fehlenden Eintrags `true` liefert, wird `A` ein **zweites Mal** in `state.pending` eingereiht.
   4. Zwei `mount-upload`-Worker entnehmen nun beide Kopien von `A` und führen parallel `flush_entry_with(&entry, true)` gegen dasselbe Remote-Ziel aus.
   5. Beendet Worker 1 seinen Lauf, entfernt `done` `id(A)` aus `state.active` (`HashSet::remove`) und löscht wegen `!queued && !active && !delayed` auch `state.bytes.remove(&id)`. Läuft in diesem Moment ein Unmount (`finish_write_back` → `take_for_drain`, Zeilen 297–311), sieht `take_for_drain` `pending.is_empty()`, `delayed.is_empty()` und `active.is_empty() == true` und kehrt mit `None` zurück, obwohl Worker 2 noch aktiv in das Remote-Backend hochlädt (vorzeitiges Schließen/Entsperren des Mounts bzw. Tresors während eines laufenden Uploads).
6. **Prüfung auf bestehende Absicherung**:
   - `flush_entry_with` serialisiert zwar Zugriffe auf lokale Engine-Metadaten abschnittsweise, verhindert aber weder das vorzeitige Ende von `take_for_drain` nach dem ersten `active.remove(&id)` noch konkurrierende Remote-Schreibversuche zweier Worker auf denselben `Entry`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `QueueState::promote_due` (`upload_queue.rs:141-142`) anstelle eines direkten `self.pending.push_back(entry)` die bestehende Invarianten-Logik nutzen: nur einreihen, wenn `!self.active.contains(&id)` und `self.queued.insert(id)` wahr ist (oder direkt `self.push(entry)` aufrufen, nachdem `entry` aus `self.delayed` entnommen wurde).
   - Null-Regressions-Nachweis: Rein interne Korrektur der Queue-Zustandsmaschine ohne Änderung an öffentlichen Schnittstellen, Journalformaten oder Timings.

---

### `R2-2-005` — `VaultBackend::write_new_file` missbraucht `open_write_copy_stage_sized` / `open_write` statt exklusiver Dateierzeugung: überschreibt bestehende Tresor-Metadaten (`name.c9s`, `dir.c9r`, `dirid.c9r`) oder hinterlässt verwaiste Duplikate auf Google Drive

1. **ID**: `R2-2-005`
2. **Parameter**: `P4.1`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/vault/os/shared/backend_write.rs:314-346` (`ensure_long_name` und `write_new_file`):
     - `ensure_long_name` (Zeilen 314–329) schreibt `<hash>.c9s/name.c9s` über `self.write_new_file(&name_path, encrypted_name.as_bytes())` und fängt ausschließlich `Err(error) if error.kind() == io::ErrorKind::AlreadyExists` ab, um bei einem bestehenden `.c9s`-Eintrag den gespeicherten Langnamen gegen `LONG_NAME_MISMATCH` (SHA-1-Kollision oder beschädigte Metadaten) zu prüfen. Auch `dir.c9r` und `dirid.c9r` laufen über `write_new_file`.
     - `write_new_file` (Zeilen 333–346) dokumentiert im Kommentar `/// Small metadata files of a vault (`name.c9s`, `dir.c9r`, `dirid.c9r`), created exclusively.`, implementiert jedoch:
       ```rust
       let writer = match self.inner.open_write_copy_stage_sized(&at, data.len() as u64) {
           Ok(writer) => writer,
           Err(error) if error.kind() == io::ErrorKind::Unsupported => self.inner.open_write(&at)?,
           Err(error) => return Err(error),
       };
       ```
   - `native/crates/engine/src/gdrive/core/sized_writer.rs:68-80, 165-177, 291-303` (`open_stage` mit `Purpose::Stage`): Auf `GDriveBackend` reserviert `open_write_copy_stage_sized` eine neue Drive-Objekt-ID (`take_generated_id()`), registriert sie in `owned_stages` und legt ein **neues** gleichnamiges Drive-Objekt neben einer bereits existierenden `name.c9s` / `dir.c9r` an. Erst nach dem Erzeugen prüft `finish_commit` (Zeilen 294–303) `named_objects`: existieren nun 2 Objekte gleichen Namens, gibt `flush()` `Err(AlreadyExists)` zurück, verwirft das neu angelegte Objekt aber **nicht** in den Papierkorb (anders als `Purpose::Absent` in `absent_write.rs:79-107`), weil der Copy-Stage-Vertrag erwartet, dass der Aufrufer `discard_copy_stage` ruft — was `VaultBackend::write_new_file` niemals tut.
5. **Realer Auslösepfad & Auswirkung**:
   - **Auf Backends ohne `open_write_copy_stage_sized` (Fallback auf `self.inner.open_write(&at)`)**: `open_write` überschreibt eine bereits vorhandene `name.c9s`-, `dir.c9r`- oder `dirid.c9r`-Datei stillschweigend, statt `Err(AlreadyExists)` zu liefern. Dadurch wird die gesamte Kollisions- und Konsistenzprüfung `LONG_NAME_MISMATCH` in `ensure_long_name` (`backend_write.rs:320-328`) wirkungslos, und bei konkurrierendem Anlegen zweier Verzeichnisse gleichen verschlüsselten Pfads wird `dir.c9r` mit einer neuen Dir-ID überschrieben, wodurch bereits im alten Verzeichnis abgelegte Dateien verwaist werden.
   - **Auf Google Drive (`GDriveBackend`)**: Existiert `name.c9s` bereits (der Normalfall bei jedem erneuten Schreiben/Aktualisieren einer Datei mit langem Dateinamen > 220 Zeichen Chiffrat!), erzeugt `ensure_long_name` → `write_new_file` → `open_write_copy_stage_sized` bei **jedem** Schreibvorgang ein weiteres gleichnamiges `name.c9s`-Duplikat im `.c9s`-Ordner auf Google Drive und lässt dessen ID dauerhaft in `owned_stages` und auf Google Drive zurück. Beim nächsten Lesevorgang findet `inner.open_read(&name_path)` mehrdeutige Geschwisterdateien vor.
6. **Prüfung auf bestehende Absicherung**:
   - `ensure_long_name` prüft vor `write_new_file` nicht per `stat`/`try_exists`, sondern verlässt sich vollständig auf das `AlreadyExists`-Ergebnis von `write_new_file`. Am `vfs::Backend`-Trait existiert `open_write_new` (implementiert in `webdav/core/webdav.rs:336-343`) sowie `BackendExtensions::open_write_absent` (implementiert in `gdrive/core/extensions.rs:112-114` mit automatischem Trash-Rollback bei Namenskollision!), doch `VaultBackend::write_new_file` nutzt beide nicht.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - `VaultBackend::write_new_file` auf die echten Exklusiv-Erzeugungs-APIs des VFS umstellen: zuerst `extensions().and_then(|ext| ext.open_write_absent(&at, size))` (liefert auf Google Drive exklusive Erzeugung mit sauberem Papierkorb-Rollback ohne Duplikat), danach `self.inner.open_write_new(&at)` (exklusives `create_new` lokal / `If-None-Match: *` auf WebDAV), und falls ein Backend `Unsupported` meldet, einen Staged-Write auf einen eindeutigen Temp-Namen gefolgt von `promote_staged_no_replace(&stage, &at)` (mit Cleanup der Stage bei `AlreadyExists`) verwenden — niemals ein überschreibendes `open_write(&at)`.
   - Null-Regressions-Nachweis: Das Cryptomator-Format-8-Layout bleibt identisch; bestehende Tresore auf allen Backends profitieren ohne Konfigurationseingriff von echter exklusiver Metadatenerzeugung ohne verwaiste Drive-Duplikate.

---

### `R2-2-006` — Fehlende Validierung von `version`-Strings im Updater erlaubt URL-Pfad-Traversal in die Vertrauensklasse `OfficialRelease`, fehlerhaftes `vv`-Tag-Pinning und unbegrenzte Lesevorgänge auf `version.txt`

1. **ID**: `R2-2-006`
2. **Parameter**: `P3.2`, `P3.5`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/updater/os/shared/feed.rs:50-57` (`Feed::read_version`): Liest für lokale Feeds `std::fs::read_to_string(dir.join("version.txt"))` ohne Größenlimit in den Arbeitsspeicher und gibt die erste Zeile ungeprüft (nur `.trim()`) zurück; ebenso für HTTP-Feeds.
   - `native/crates/engine/src/updater/core/core.rs:193-201` (`parse_ver`): Streift führende `'v'`-Zeichen ab, spaltet an `'.'`, parst nur die ersten 3 Segmente mit `.unwrap_or(0)` und ignoriert alle nachfolgenden Zeichen oder Schrägstriche (sodass beispielsweise `"0.999.0/../../beliebiger-pfad"` zu `(0, 999, 0)` ausgewertet wird).
   - `native/crates/engine/src/updater/os/shared/feed.rs:255-260` (`pin_release_feed`) und `native/crates/engine/src/updater/os/shared/flow.rs:98-123` (`check_and_stage`):
     `pin_release_feed` ersetzt `/releases/latest/download` ungeprüft durch `format!("{repo}/releases/download/v{version}")`.
     1. Enthält `version.txt` ein führendes `v` (wie `"v0.5.232"`), akzeptiert `parse_ver` es, `pin_release_feed` konstruiert jedoch `.../releases/download/vv0.5.232` (404 Not Found).
     2. Enthält `version` (aus einem benutzerdefinierten Feed, Redirect oder als Argument an `updater::download_version(version, ...)` / `updater::download_update(version, ...)` in `native/crates/engine/src/updater/os/shared/feed_release.rs:98-108, 130-137`) Pfad-Traversal-Segmente wie `"0.5.232/../../..."` oder Query-/Fragment-Zeichen, bleibt das String-Präfix `https://github.com/b1ue-man/smart-explorer/releases/` erhalten.
   - `native/crates/engine/src/updater/os/shared/feed_trust.rs:173-180` (`is_official_release_feed`): Prüft ausschließlich `base.to_ascii_lowercase().starts_with("https://github.com/b1ue-man/smart-explorer/releases/")` auf dem unnormierten URL-String, bevor `ureq` relative `..`-Segmente auf HTTP-Ebene auflöst.
5. **Realer Auslösepfad & Auswirkung**:
   - Übergibt ein Aufrufer von `download_version` oder `download_update` (beispielsweise über CLI/MCP/IPC) eine Version mit führendem `'v'` (`v0.5.231`), schlägt der Download mit HTTP 404 auf `.../download/vv0.5.231/...` fehl, obwohl `parse_ver` und Release-Tags das `'v'`-Präfix sonst akzeptieren.
   - Übergibt ein Aufrufer (oder eine manipulierte `version.txt`) Segmente mit `/..`, `?` oder `#`, stuft `is_official_release_feed` die konstruierte URL weiterhin als `UnsignedFeed::OfficialRelease` statt `CustomFeed` ein, obwohl die normalisierte HTTP-Anfrage aus `/b1ue-man/smart-explorer/releases/download/v<X.Y.Z>/` herausnavigiert.
   - Liegt in einem lokalen Feed-Ordner eine sehr große Datei namens `version.txt` oder `<name>.sha256` (`feed.rs:52, 167`), liest `std::fs::read_to_string` sie unbegrenzt in den RAM.
6. **Prüfung auf bestehende Absicherung**:
   - `staged_payload_path` (`core.rs:9-18`) maskiert Sonderzeichen nur für den lokalen Dateinamen (`safe_version`), nicht aber für `pin_release_feed`, `download_version`, `download_update` oder `read_trust`. Unbekannte Angabe außerhalb des zugewiesenen Lesebereichs: Ob `crates/cli` oder `crates/gui` `version` vor dem Aufruf von `download_version`/`download_update` einschränken, ist außerhalb der 12 Engine-Module nicht sichtbar; die öffentlichen Engine-Funktionen `updater::download_version`, `updater::download_update` und `Feed::read_version` erzwingen selbst keine Validierung.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Eine zentrale kanonische Validierungsfunktion `normalize_version(raw: &str) -> Result<String, String>` im `updater`-Modul einführen, die genau ein optionales führendes `'v'` entfernt und danach strikt `MAJOR.MINOR.PATCH` (ausschließlich ASCII-Ziffern, genau zwei Punkte, Gesamtlänge ≤ 32 Bytes, keine `/`, `\`, `..`, `?`, `#`, Leer- oder Steuerzeichen) verlangt. Diese Funktion in `Feed::read_version`, `download_version`, `download_update` und `set_pin` anwenden.
   - Lokale Metadaten-Lesevorgänge (`version.txt`, `.sha256`, `release-manifest`, `release-manifest.sig`) auf maximal 64 KiB mittels `Read::take(65_536)` begrenzen.
   - Null-Regressions-Nachweis: Alle veröffentlichten Smart-Explorer-Releases nutzen das Schema `X.Y.Z` (bzw. Tag `vX.Y.Z`); die Normalisierung macht `v0.5.231` und `0.5.231` nahtlos kompatibel und schließt Pfad-Traversal vollständig aus.

---

### `R2-2-007` — Fehlende HTTP-`200`-Status- und TLS-Downgrade-Prüfung bei Datei-Downloads in `WebdavBackend::open_read` sowie fehlende `200`-Statusprüfung in `GDriveBackend::open_read` / `open_read_id`

1. **ID**: `R2-2-007`
2. **Parameter**: `P3.2`, `P4.1`, `P5.2`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/webdav/core/connection.rs:23-28` (`WebdavBackend::connect`): Baut `self.agent` über `transport_builder()...build()` mit `ureq`-Standardeinstellung (`redirects = 5`), ohne Redirect-Zielprüfung (im Gegensatz zu `metadata_agent` mit `.redirects(0)` und `native/crates/engine/src/webdav/core/metadata_request.rs:36-47`, das für `PROPFIND` Schema-Downgrades, fremde Origins, Credentials, Queries und Fragmente strikt ablehnt).
   - `native/crates/engine/src/webdav/core/webdav.rs:187-220, 277-284` (`get`, `get_range`, `open_read`) sowie `native/crates/engine/src/webdav/core/transfer_ops.rs:88-95` (`read_from` bei `offset == 0`):
     `get_range` gibt jede `Ok(response)` von `ureq` ungeprüft zurück, und `open_read` gibt `Ok(Box::new(resp.into_reader()))` zurück, **ohne `resp.status() == 200` zu prüfen**. (Nur `read_from` für `offset > 0` und `read_range` in `transfer_ops.rs:97-145` prüfen den Statuscode!)
   - `native/crates/engine/src/gdrive/core/http.rs:91-95` (`Kind::Stream`) und `native/crates/engine/src/gdrive/core/backend.rs:157-158, 176-177` (`open_read_id`, `open_read`): Auch hier wird `resp.into_reader()` ohne Prüfung auf `resp.status() == 200` zurückgegeben.
5. **Realer Auslösepfad & Auswirkung**:
   - **Stille Datenkorruption bei Nicht-`200`-Antworten (`3xx` nach Redirect-Limit, `202`, `204`, `207`, `304`)**: In `ureq 2.12.1` liefert `.call()` nur für Statuscodes `>= 400` ein `Err(ureq::Error::Status(...))`; für alle `2xx`-Statuscodes (darunter `202 Accepted`, `204 No Content`, `207 Multi-Status`) sowie für `3xx`-Antworten nach Ausschöpfung der 5 Redirects liefert `ureq` `Ok(response)` zurück! Antwortet ein fehlkonfigurierter WebDAV-Server oder Reverse-Proxy auf `GET` mit einer Redirect-Schleife (6. `302 Found` mit HTML-Body `"<html>Found</html>"`), `207 Multi-Status` oder `202 Accepted`, übernimmt `WebdavBackend::open_read` (und analog `GDriveBackend::open_read`) diesen Antwortkörper fehlerfrei als vermeintlichen Dateiinhalt und überschreibt beim Sync oder Mount-Hydration die lokale Zieldatei.
   - **HTTPS→HTTP-Downgrade und Loopback-SSRF auf WebDAV-GET**: Ist eine WebDAV-Verbindung explizit mit `https: true` konfiguriert (`connect/os/shared/connector.rs:290`), folgt `self.agent` bei `GET` einem `301`/`302`/`307`/`308`-Redirect des Servers stillschweigend auch auf unverschlüsselte `http://`-Ziele (TLS-Downgrade; ein aktiver Netzwerkangreifer kann den Dateiinhalt manipulieren) sowie von einem externen WebDAV-Host auf lokale Loopback-/Link-Local-Adressen (`127.0.0.1`, `::1`, `169.254.169.254`) des Sync-Daemons.
6. **Prüfung auf bestehende Absicherung**:
   - `webdav/core/sync_reliability_task_provider_redirect_tests.rs:149-150, 179-185` testet ausdrücklich, dass ein einfacher Same-Origin-`302`-Redirect von `/file` nach `/read` auf `GET` funktioniert (dieses bestehende Verhalten muss gemäß P1 erhalten bleiben!), prüft aber weder `3xx`-Erschöpfung noch `207`/`202`-Antworten noch `https://`→`http://`-Downgrades auf `GET`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `WebdavBackend::open_read` (bzw. `get`) und in `GDriveBackend::open_read` / `open_read_id` zwingend `resp.status() == 200` verlangen (andernfalls `Err(io::Error::new(io::ErrorKind::InvalidData, ...))`).
   - In `WebdavBackend` `self.agent` auf `.redirects(0)` setzen und in `get_range` eine kontrollierte Redirect-Schleife (bis zu 5 Hops, sodass legitime Same-Origin-Redirects wie in `sync_reliability_task_provider_redirect_tests.rs:149` sowie HTTPS-Object-Storage-/CDN-Redirects für Nextcloud/ownCloud ohne jede Nutzerabfrage weiterlaufen!) implementieren, die:
     1. bei `https://`-Verbindungen jeden Downgrade auf `http://` ablehnt,
     2. eingebettete URL-Credentials (`user:pass@`) ablehnt,
     3. Redirects von einem Nicht-Loopback-Host auf Loopback-/Link-Local-IP-Adressen ablehnt, und
     4. den `Authorization`-Header ausschließlich bei exakt gleichem `Origin` (`scheme + host + port`) mitsendet und bei Origin-Wechsel (beispielsweise auf vorsignierte HTTPS-S3-URLs) weglässt.
   - Null-Regressions-Nachweis: Alle bestehenden Same-Origin-WebDAV-Redirects und HTTPS-Storage-Redirects funktionieren ohne neue Prompts weiter; Datenkorruption durch `3xx`/`207`-Bodies und TLS-Downgrades werden deterministisch verhindert.

---

### `R2-2-008` — Verbindungs-Bereinigung (`RemovedEndpointScope` / `cleanup_removed_endpoint_state`) zerstört Favoriten und Ordner-Einstellungen paralleler Verbindungen auf demselben Host und übersieht kanonische URL-Varianten

1. **ID**: `R2-2-008`
2. **Parameter**: `P1.1`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/connect/core/removal_scope.rs:47-82` (`RemovedEndpointScope::for_saved_connection`, `matches_key`):
     - `for_saved_connection` (Zeilen 48–55) erzeugt als einziges Präfix `format!("{}://{}@{}:{}", connection.protocol.as_str(), connection.user, connection.host, connection.port)` — **ohne `connection.root`**.
     - `matches_key` (Zeilen 76–82) prüft lediglich case-sensitiv per Roh-String `key == prefix || key.starts_with(&format!("{prefix}/"))`.
   - `native/crates/engine/src/connect/os/shared/cleanup.rs:15-76, 104-125` (`cleanup_removed_endpoint_state`, `remove_favorites`, `remove_dir_sort`, `orphaned_sync_jobs`, `vault_sites_on`): Löscht alle Favoriten und `dir_sort.tsv`-Zeilen, auf die `scope.matches_key(...)` zutrifft, **ohne** die verbleibenden gespeicherten Verbindungen (`crate::creds::load_connections()`) per `saved_location` gegenuzprüfen.
   - Direkter Kontrast im selben Modul:
     - `native/crates/engine/src/connect/os/shared/connection_edit_refs.rs:81-91, 161-164` (`left_behind` + Test): Prüft ausdrücklich `!(crate::connect::is_remote_url(endpoint) && saved_location(connections, endpoint).is_some())`, weil Smart Explorer mehrere `SavedConnection`-Einträge für dieselbe `(protocol, user, host, port)`-Authority mit unterschiedlichen `root`-Startpfaden unterstützt (beispielsweise `/srv/team-a` und `/srv/team-b`, die `saved_location` in `location.rs:163-172` über den längsten `root`-Overlap auflöst).
     - `native/crates/engine/src/connect/core/location.rs:128-178, 261-286, 325-333, 401-415`: `EndpointSpec::parse` und `saved_location` akzeptieren gespeicherte URLs ohne expliziten Standardport (`sftp://anna@nas/srv`), mit Großschreibung in Schema oder Host (`SFTP://anna@NAS:22/srv`) sowie IPv6-Hosts mit und ohne eckige Klammern (`sftp://u@[::1]:2222/Docs` gegenüber `connection.host == "::1"`).
5. **Realer Auslösepfad & Auswirkung**:
   - **Datenverlust in `favorites.txt` und `dir_sort.tsv` (Verstoß gegen P1.1)**: Hat ein Nutzer zwei gespeicherte Verbindungen auf demselben SFTP-/WebDAV-/SMB-Server mit gleichem Benutzer und verschiedenen Startordnern (Verbindung 1: `sftp://alice@nas:22` mit `root = "/srv/alt"`, Verbindung 2: `sftp://alice@nas:22` mit `root = "/srv/produktiv"`) und löscht Verbindung 1, löscht `cleanup_removed_endpoint_state` sämtliche Favoriten und Ordner-Sortiereinstellungen von Verbindung 2 (`sftp://alice@nas:22/srv/produktiv/...`) unwiderruflich mit und meldet alle Sync-Jobs und Tresororte auf `/srv/produktiv` fälschlich als verwaist.
   - **Übersehene verwaiste Einträge bei kanonischen URL-Schreibweisen**: Wurde ein Sync-Job, Tresorort oder Favorit ohne `:22` (`sftp://alice@nas/srv/backup`), mit abweichender Host-Groß-/Kleinschreibung oder mit `[::1]` angelegt und wird die einzige zugehörige Verbindung gelöscht, liefert `RemovedEndpointScope::matches_key` `false`: verwaiste Sync-Jobs und nicht mehr erreichbare Tresororte werden im `CleanupReport` unterschlagen, und verwaiste Favoriten bleiben stehen.
6. **Prüfung auf bestehende Absicherung**:
   - `cleanup_removed_endpoint_state` wird nach dem Entfernen der Verbindung aus dem Verbindungs-Store aufgerufen; in `cleanup.rs` findet keinerlei Aufruf von `load_connections()` oder `parse_remote_url()` statt.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `RemovedEndpointScope::matches_key` für URL-basierte Schemata zusätzlich zum Roh-Präfix einen strukturierten Vergleich über `parse_remote_url(key)` (gleiches `Protocol`, gleicher `user`, `hosts_equal(host, &connection.host)` und gleicher effektiver `port` inklusive Standardport) durchführen.
   - In `cleanup_removed_endpoint_state` (`cleanup.rs`) — exakt analog zu `connection_edit_refs::left_behind` (`connection_edit_refs.rs:81-91`) — `let remaining = crate::creds::load_connections();` laden und einen Pfad bei `SavedRemote` nur dann bereinigen bzw. als verwaist melden, wenn keine verbleibende Verbindung in `remaining` diesen Pfad über `saved_location(&remaining, key)` (mit `paths_overlap_one_way(conn.root, &path)` für mehrere Wurzeln auf derselben Authority) mehr abdeckt.
   - Null-Regressions-Nachweis: Bewahrt bestehende Favoriten und Ordner-Einstellungen aktiver Parallel-Verbindungen (P1.1) ohne jegliche Format- oder UI-Änderung.

---

### `R2-2-009` — `FolderIndex`-Aufbau bricht auf Windows und Linux beim ersten unlesbaren Ordner (`PermissionDenied`), verschwundenen Ordner (`NotFound`) oder Nicht-UTF-8-Namen komplett ab; `fuzzy_score` matcht Nicht-ASCII fehlerhaft und `SKIP_NAMES` schließt `"Downloads"` pauschal aus

1. **ID**: `R2-2-009`
2. **Parameter**: `P5.2`, `P5.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/folder_index/os/windows.rs:44-47` (`skip_unreadable_directory` gibt auf Windows immer `false` zurück) und `native/crates/engine/src/folder_index/os/linux_os.rs:21-27` (`skip_unreadable_directory` gibt nur für `cfg!(target_os = "android")` `true` zurück, auf Linux immer `false`).
   - `native/crates/engine/src/folder_index/os/walk.rs:61-69, 99-106, 118-127, 132-137` (`build_index_excluding`):
     - Scheitert `WalkDevice::child`, `std::fs::read_dir(&dir)` oder `std::fs::symlink_metadata(&path)` bei irgendeinem Unterordner (`depth > 0`) mit `PermissionDenied` oder `NotFound` (weil ein temporärer Ordner während des Scans gelöscht wurde), bricht `build_index_excluding` wegen `skip_unreadable_directory == false` sofort mit `Err(WalkStop::Failed(...))` ab und verwirft den gesamten Index aller Laufwerke.
     - Trifft der Scan unter Linux auf einen einzigen Unterordner mit Nicht-UTF-8-Dateinamen (Zeilen 132–137: `entry.file_name().into_string().map_err(|_| WalkStop::Failed(...))?`), bricht ebenfalls der gesamte Index-Aufbau ab, statt diesen einen nicht darstellbaren Teilbaum zu überspringen.
   - `native/crates/engine/src/folder_index/core/search.rs:16, 61-115` (`FolderIndex::search` und `fuzzy_score`):
     - Zeile 16 wandelt `query` per `query.trim().to_lowercase()` in UTF-8-Kleinbuchstaben um, übergibt `q_low.as_bytes()` an `fuzzy_score(path, &q_low)`, und `fuzzy_score` (Zeilen 64–65, 76, 95) iteriert byteweise über `p = path.as_bytes()` und ruft nur `b.to_ascii_lowercase()` auf!
     - Für jeden Nicht-ASCII-Großbuchstaben im Pfad (beispielsweise `/home/anna/Übungen` oder `C:\Users\Anna\Öffentlich`) hat `'Ü'` die UTF-8-Bytes `[0xC3, 0x9C]`; `b.to_ascii_lowercase()` lässt `[0xC3, 0x9C]` unverändert, während `q_low` für `"übungen"` oder `"Übungen"` die Bytes `[0xC3, 0xBC]` enthält (`0x9C != 0xBC`). Eine Suche nach `"Übungen"` oder `"übungen"` findet den Ordner `/home/anna/Übungen` **niemals**! Zusätzlich zählt die Byte-Schleife jedes 2- oder 3-Byte-UTF-8-Zeichen als 2 bis 3 Zeichen für `CONSEC_BONUS` und `GAP_PENALTY`.
   - `native/crates/engine/src/folder_index/core/filters.rs:22, 106-117` gegenüber `native/crates/engine/src/folder_index/mod.rs:2`:
     - `folder_index/mod.rs:2` dokumentiert als Primärzweck: `// fuzzy folder search ("type 'dwnlds' to jump to Downloads").`
     - `filters.rs:22` listet in `SKIP_NAMES` jedoch exakt `"Downloads"`, wodurch `should_skip("Downloads")` `true` liefert (`walk.rs:139` und `persistence.rs:98`) und der gesamte Benutzerordner `Downloads` samt allen seinen Unterordnern auf Windows, Linux und Android vollständig aus dem Ordnerindex ausgeschlossen wird.
5. **Realer Auslösepfad & Auswirkung**:
   1. Auf fast jedem realen Windows-Laufwerk (`C:\`, z. B. `C:\ProgramData\Microsoft\Diagnosis`, fremde `C:\Users\<Konto>`-Profile, `System Volume Information` falls nicht System-geflaggt) und auf jedem Linux-System mit einem `chmod 0700`-Unterordner (z. B. `~/.gnupg`, Container-/Root-Ordner, während des Laufs verschwindende Build-/Temp-Ordner) oder einer einzelnen ISO-8859-1-Altdatei schlägt der Ordnerindex-Aufbau komplett mit `IndexMsg::Failed` fehl; der Nutzer erhält gar keinen Index.
   2. Selbst bei erfolgreichem Aufbau findet die Ordnersuche keinen einzigen Ordner mit einem Nicht-ASCII-Großbuchstaben außerhalb von `A`–`Z` (beispielsweise `Ä`, `Ö` oder `Ü`) im Namen und kann niemals zu `Downloads` oder einem Unterordner von `Downloads` springen.
6. **Prüfung auf bestehende Absicherung**:
   - `windows.rs:1-9` überspringt auf Windows nur `FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM`; normale fremde Benutzer- oder Dienstordner ohne Hidden/System-Attribut lösen `PermissionDenied` aus. In `docs/TODO.md` ist keiner dieser drei Defekte als gewollte Einschränkung vermerkt (im Gegenteil: `folder_index/mod.rs:2` nennt `Downloads` ausdrücklich als Beispielziel).
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `folder_index/os/windows.rs:45` und `folder_index/os/linux_os.rs:21` bei `depth > 0` `PermissionDenied` und `NotFound` überspringen (für `depth == 0`, also eine explizit angegebene unlesbare Wurzel, bleibt der Fehler bestehen!), und in `walk.rs:132` nicht-UTF-8-kodierbare Unterordnernamen bei `depth > 0` lokal überspringen statt den Gesamtlauf abzubrechen.
   - In `folder_index/core/search.rs` `fuzzy_score` auf `char`-Basis mit `char::to_lowercase()` (Unicode-korrektes Case-Folding und echte Zeichenpositionen für Wortgrenzen/Abstände) umstellen.
   - `"Downloads"` aus `SKIP_NAMES` in `folder_index/core/filters.rs:22` entfernen (und zugehörige Unit-Tests in `filters.rs` anpassen).
   - Null-Regressions-Nachweis: Das Dateiformat `folder_index.txt` (ein UTF-8-Pfad pro Zeile) bleibt unverändert; bestehende Indizes funktionieren sofort weiter und gewinnen Unicode-Treffer sowie den `Downloads`-Baum hinzu.

---

### `R2-2-010` — Ungesicherte prozessglobale Mutation von `HANDLE_FLAG_INHERIT` und Handle-Vererbung in `autostart/os/windows.rs` sowie nicht geerntete Kindprozesse in `autostart/os/linux_os.rs`

1. **ID**: `R2-2-010`
2. **Parameter**: `P3.4`, `P4.2`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/autostart/os/windows.rs:103-147` (`spawn_daemon`, `clear_standard_handle_inheritance`, `clear_handle_inheritance`):
     - Ruft `SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0)` direkt auf `stdin().as_raw_handle()`, `stdout().as_raw_handle()` und `stderr().as_raw_handle()` des aktuellen Elternprozesses auf (ohne Wiederherstellung und ohne Synchronisation mit parallelen Threads) und startet den Daemon anschließend per `std::process::Command::spawn()`, was unter Windows `CreateProcessW` mit `bInheritHandles = TRUE` ohne `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` ausführt.
     - Kontrast im selben Crate: `native/crates/engine/src/daemon/os/windows/mount_launch.rs:53-58` startet Hintergrundprozesse sauber über `CreateProcessW` mit `bInheritHandles = FALSE` (`0`), sodass überhaupt kein Handle des Elternprozesses vererbt oder mutiert werden muss.
   - `native/crates/engine/src/autostart/os/linux_os.rs:166-174, 237-241` (`spawn_daemon`, `spawn_daemon_now`):
     - Startet `--sync-daemon` über `daemon_command(...).spawn().map(|_| ())` und verwirft das `std::process::Child`-Objekt ohne `.wait()`.
     - Kontrast im selben Crate: `native/crates/engine/src/updater/os/linux_os.rs:210-224` (`spawn_background`) startet ausdrücklich einen leichtgewichtigen Reaper-Thread (`child.wait()`), mit der Begründung: „Reaps the child on a lightweight thread so long-lived daemons never leave `<defunct>` zombies behind (which would otherwise block the updater helper)“, weil `process_alive` und Prozess-Scanner Zombie-Einträge sonst beobachten müssen.
5. **Realer Auslösepfad & Auswirkung**:
   - **Windows**: Startet ein langlebiger Prozess (Desktop-GUI oder MCP-Server `se mcp`) den Hintergrund-Daemon über `autostart::spawn_daemon_now` oder während eines Handoffs nach, ändert `clear_standard_handle_inheritance` dauerhaft die Standard-Handles des Elternprozesses (sodass ein zeitgleich in einem zweiten Thread gestarteter `se exec`- oder Subprozess unerwartet kein vererbbares Pipe-Handle mehr vorfindet), während wegen `bInheritHandles = TRUE` **alle übrigen als vererbbar markierten Handles** des Elternprozesses in den langlebigen `--sync-daemon` vererbt werden und dort Dateisperren/Pipes offenhalten.
   - **Linux**: Startet die langlebige Desktop-GUI `spawn_daemon_now()` (beispielsweise während ein zweiter Prozess zeitgleich ebenfalls den Daemon startet, sodass das eigene Kind beim Lock-Check in `daemon::run_loop` sofort wieder beendet), bleibt der beendete Kindprozess für die gesamte Laufzeit der GUI als `<defunct>`-Zombie in der Prozesstabelle stehen.
6. **Prüfung auf bestehende Absicherung**:
   - `daemon_command` setzt auf Windows zwar `.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())`, doch Rusts Standardbibliothek setzt `bInheritHandles = TRUE` trotzdem, um die drei `NUL`-Handles an das Kind zu übergeben (`windows.rs:115-117`). Unter Linux setzt `daemon_command` `setsid()`, was die Session trennt, den Elternprozess (`ppid`) aber **nicht** auf PID 1 umhängt — der Elternprozess bleibt für `waitpid` verantwortlich.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `autostart/os/windows.rs` `spawn_daemon` genau wie `daemon/os/windows/mount_launch.rs:53-58` über `CreateProcessW` mit `bInheritHandles = FALSE` und `CREATE_NO_WINDOW | DETACHED_PROCESS` starten und `clear_standard_handle_inheritance` entfernen.
   - In `autostart/os/linux_os.rs` in `spawn_daemon` das `Child`-Handle auf einem kurzen Reaper-Thread per `let _ = child.wait();` ernten (exakt wie in `updater/os/linux_os.rs:219-223`).
   - Null-Regressions-Nachweis: Die Kommandozeilenargumente und Umgebungsvariablen (`DAEMON_HANDOFF_ENV`, `DAEMON_RETIRING_GENERATION_ENV`) des gestarteten Daemons bleiben bitgleich.

---

### `R2-2-011` — Fehlende Abbruchprüfung (`cancel: &AtomicBool`) in langen Remote-Schleifen (`vault::compare_items::file_items` und `daemon::backend_transfer::publish_backend_tree`)

1. **ID**: `R2-2-011`
2. **Parameter**: `P4.3`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - **Pfad 1 (`vault` Compare & Merge-Vorschau)**:
     - `native/crates/engine/src/vault/os/shared/compare.rs:226-237` (`compare_with`): Übergibt `cancel: &AtomicBool` an `scan_side` (Zeilen 226–227), übergibt `cancel` jedoch **nicht** an `super::compare_items::file_items(&sides, &left_scan, &right_scan, &baseline, &mut warnings)` in Zeile 233.
     - `native/crates/engine/src/vault/os/shared/compare_items.rs:190-299` (`file_items`) und `native/crates/engine/src/vault/os/shared/compare_merge.rs:55-74` (`mergeable` → `read_side`): Iteriert über die Vereinigungsmenge aller Dateien beider Seiten und führt bei Konflikten/Änderungen synchrone Netzwerkaufrufe aus — insbesondere in `mergeable` für jede beidseitig geänderte Textdatei bis zu `MAX_MERGE_BYTES` (`1 MiB`) vollständigen Download und Entschlüsselung von beiden Seiten (`left` und `right`) — ohne ein einziges Mal `cancel.load(...)` zu prüfen.
     - Dabei richtet `native/crates/engine/src/daemon/os/shared/ipc_vault_compare.rs:75` eigens einen IPC-Verbindungswächter ein, der `cancel` setzt, sobald der Client den Vergleich abbricht oder das Fenster schließt.
   - **Pfad 2 (`daemon` Backend-Tree-Upload)**:
     - `native/crates/engine/src/daemon/os/shared/backend_transfer.rs:42-63, 73-134` (`handle_put_tree_backend` → `publish_backend_tree`): `handle_put_tree_backend` empfängt `cancel: &AtomicBool` und prüft es beim Einlesen des Tar-/Tree-Streams in den lokalen Spool, ruft in Zeile 61 jedoch `publish_backend_tree(target, &root, staged)` **ohne** `cancel` auf. `publish_backend_tree` legt danach für potenziell zehntausende gespoolte Verzeichnisse und Dateien per Netzwerk-VFS Ordner an und lädt alle Dateien ins Ziel-Backend hoch, ohne auf `cancel` zu reagieren.
5. **Realer Auslösepfad & Auswirkung**:
   - Bricht ein Nutzer in der GUI oder CLI einen laufenden Tresor-Vergleich auf einem Remote-Speicher (SFTP, WebDAV, Google Drive, SMB) mit vielen beidseitig geänderten Dateien ab, läuft der Worker-Thread im `--sync-daemon` minutenlang ununterbrechbar weiter, belegt Bandbreite sowie Tresor-Session-Keys (verhindert währenddessen das automatische Idle-Locking, `session_timer.rs:59`) und hält Remote-Sockets besetzt.
   - Bricht ein Client einen `PutTree`-Transfer über den Daemon-Backend-Server nach der Spool-Phase ab, schreibt der Daemon trotz Abbruch sämtliche noch ausstehenden Dateien ungewollt in das Ziel-Backend weiter, anstatt sofort abzubrechen.
6. **Prüfung auf bestehende Absicherung**:
   - Weder `VaultBackend` noch die darunterliegenden `Backend::open_read`-Implementierungen lesen das lokale `cancel: &AtomicBool` aus `ipc_vault_compare.rs` oder `backend_transfer.rs`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - `cancel: &AtomicBool` an `compare_items::file_items` und `compare_merge::mergeable` durchreichen, in jeder Schleifeniteration sowie beim Chunk-Lesen in `read_side` prüfen und bei gesetztem Flag `Err(CompareError::Cancelled)` zurückgeben.
   - `cancel: &AtomicBool` an `publish_backend_tree` übergeben und vor jedem Verzeichnis- und Datei-Schreibschritt prüfen (bei Abbruch mit `io::ErrorKind::Interrupted` beenden).
   - Null-Regressions-Nachweis: Unabgebrochene Läufe verhalten sich identisch; Abbrüche greifen deterministisch innerhalb einer einzelnen Dateioperation.

---

### `R2-2-012` — `gdrive/core/folder_create_journal.rs` führt im `core/`-Layer direkte Host-Dateisystem-Operationen ohne private Zugriffsrechte (`0755`/`0644`) aus

1. **ID**: `R2-2-012`
2. **Parameter**: `P2.2`, `P3.2`, `P4.1`
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/engine/src/gdrive/core/folder_create_journal.rs:28-32, 149-160, 186, 213-265, 271, 281, 303-323`:
     - Die Datei liegt unter `gdrive/core/` statt `gdrive/os/shared/`, greift aber direkt über `crate::support_dirs::app_data_dir()`, `std::fs::create_dir_all`, `std::fs::create_dir`, `OpenOptions`, `std::fs::read_dir`, `std::fs::read_to_string`, `std::fs::rename`, `std::fs::remove_file` und `std::fs::remove_dir` auf das lokale Host-Dateisystem zu.
     - Zeile 214 (`std::fs::create_dir_all(root)?`), Zeile 220 (`std::fs::create_dir(&active)?`) und Zeilen 250–253 (`OpenOptions::new().write(true).create_new(true).open(&staged)?`) verwenden die ungehärteten Standard-Umask-Rechte des Prozesses (unter Linux typischerweise `0755` für Verzeichnisse und `0644` für `record.json`).
     - In `record.json` stehen im Klartext `account_key`, der vollständige Google-Drive-Pfad (`key`), der literale Ordnername (`name`), die reservierte Objekt-ID (`id`) und `parent_id`.
   - Kontrast im selben Modul: `native/crates/engine/src/gdrive/os/shared/binding_store.rs:47-63` liegt korrekt unter `gdrive/os/shared/` und erzwingt für `<AD>/gdrive/sync-bindings/` durchgängig `crate::support_dirs::ensure_private_dir` (`0700` / restriktive ACL) sowie `crate::support_dirs::write_private_atomic` (`0600`).
5. **Realer Auslösepfad & Auswirkung**:
   - Auf Mehrbenutzer-Linux-Systemen oder geteilten Server-Umgebungen wird `<AD>/gdrive/pending-folder-creates/` beim ersten Drive-Ordner-Anlegen mit Welt-/Gruppen-Leserechten (`0755` / `0644`) angelegt, falls das übergeordnete Verzeichnis noch nicht restriktiv geschlossen ist oder direkt unter einem abweichenden Pfad liegt; während laufender oder nach abgebrochenen Ordnererzeugungen sind die Klartext-Drive-Pfade und Konto-Hashes in `record.json` für lokale Mitbenutzer lesbar. Zudem verletzt die Platzierung in `gdrive/core/` die `core/`-/`os/`-Schichtgrenze (`P2.2`).
6. **Prüfung auf bestehende Absicherung**:
   - `support_dirs::app_data_dir()` härtet zwar bei regulärer Erzeugung das oberste App-Datenverzeichnis, doch `binding_store.rs`, `vault/os/shared/registry_store.rs` und `creds` härten jedes eigene Unterverzeichnis und jede eigene Datei explizit mit `ensure_private_dir` und `write_private_atomic` (Defense-in-Depth gemäß `P3.2`), was in `folder_create_journal.rs` fehlt.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Den Dateisystem-Persistenzteil von `folder_create_journal.rs` nach `gdrive/os/shared/folder_create_journal_store.rs` verlagern (analog zu `binding_store.rs`), für `root` und `active` `crate::support_dirs::ensure_private_dir` verwenden und `record.json` über `crate::support_dirs::create_private_file` (`0600`) anlegen.
   - Null-Regressions-Nachweis: Pfadlayout (`pending-folder-creates/<hash>.pending/record.json`), JSON-Schema (`RECORD_VERSION = 1`) und Crash-Recovery-Tombstones (`.resolved-*`) bleiben vollständig kompatibel zu bestehenden Installationen (`P1.1`).

---

### `R2-2-013` — Nicht-atomare `std::fs::write`-Persistenz und Temp-Dateinamen-Kollisionen bei Konfigurations-, Zustands- und Lesezeichen-Dateien sowie unbegrenztes UTF-8-striktes Lesen von `daemon.log`

1. **ID**: `R2-2-013`
2. **Parameter**: `P1.1`, `P3.2`, `P4.1`, `P4.2`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg** (vollständiger Umfang der 7 betroffenen Stellen in den 12 Modulen):
   1. `native/crates/engine/src/updater/os/shared/config.rs:75, 88-90, 102`: `set_update_source` und `set_startup_check` schreiben per `std::fs::write` direkt in `update_source.txt` und `update_startup_check.txt` (in-place Truncate ohne Temp-Datei + Sync + Rename). Da `startup_check_enabled()` in Zeile 89 `value.trim() != "0"` prüft, führt eine durch Absturz/Stromausfall auf 0 Bytes gekürzte `update_startup_check.txt` dazu, dass `"".trim() != "0"` zu `true` ausgewertet wird — deaktivierte automatische Hintergrund-Updates aktivieren sich stillschweigend wieder (`P1.1`).
   2. `native/crates/engine/src/autostart/os/linux_os.rs:113, 234`: `write_entry` und die Legacy-Bereinigung überschreiben `~/.config/autostart/smart-explorer-daemon.desktop` nicht-atomar per `std::fs::write`.
   3. `native/crates/engine/src/connect/os/shared/location_prefs.rs:45, 83` und `native/crates/engine/src/connect/os/shared/cleanup.rs:64`: `save_favorites`, `save_dir_sort` und `remove_favorites` schreiben `favorites.txt` und `dir_sort.tsv` nicht-atomar und ohne private Dateirechte per `std::fs::write`, obwohl beide Dateien Remote-Benutzernamen, Hosts, Ports, Share-IDs und `vault://<site-id>/`-Wurzeln enthalten.
   4. `native/crates/engine/src/vault/os/shared/remember.rs:51-61` (`set_flag`): Liest `store.get(site)` außerhalb des Sperrschutzes `RegistryStore::write_guard`, ändert `current.remember_password` und ruft `store.save(&current)` auf, anstatt die speziell für atomare Read-Modify-Write-Änderungen geschaffene Methode `RegistryStore::update(site, ...)` (`native/crates/engine/src/vault/os/shared/registry_store.rs:160-176`) zu verwenden. Dadurch überschreibt ein gleichzeitiges Passwort-Merken eine parallele Änderung von Sperr-Einstellungen oder Label desselben Tresors.
   5. `native/crates/engine/src/daemon/os/shared/state.rs:222` (`write_heartbeat`): Schreibt `daemon.heartbeat` alle paar Sekunden nicht-atomar per `std::fs::write(heartbeat_path(), ...)`. Liest ein Client-Prozess (`is_running()`) `daemon.heartbeat` exakt im Truncate-Fenster zwischen `O_TRUNC` und `write`, liest er einen leeren Inhalt (`0`) und stuft den laufenden Daemon fälschlich als inaktiv ein.
   6. `native/crates/engine/src/daemon/os/shared/state.rs:249-258` (`read_log_tail`): Liest die komplette `daemon.log` per `std::fs::read_to_string(log_path())` ein. Enthält `daemon.log` ein einziges ungültiges UTF-8-Byte (beispielsweise aus einer OS- oder Drittprogramm-Fehlermeldung oder nach einem harten Crash), schlägt `read_to_string` fehl und `.unwrap_or_default()` liefert ein komplett leeres Log an GUI/CLI/MCP zurück.
   7. `native/crates/engine/src/mount/os/linux_os/bookmarks.rs:161-178` (`write_atomic`): Bildet den temporären Dateinamen für `~/.config/gtk-3.0/bookmarks` als `.{name}.se-{}", std::process::id()` **ohne** atomaren Zähler/Zufallswert und führt vor `OpenOptions::new()...create_new(true)` ein `let _ = fs::remove_file(&temporary);` aus. Werden im selben `--sync-daemon`-Prozess zwei FUSE-Laufwerke gleichzeitig gestartet oder gestoppt (beispielsweise beim Sperren mehrerer Tresore über `lock_where`), löscht Thread 2 die gerade von Thread 1 geschriebene Temp-Datei unmittelbar vor `fs::rename(&temporary, &file)`.
5. **Realer Auslösepfad & Auswirkung**:
   - Konfigurationsverlust bei Absturz während des Schreibens (`update_startup_check.txt`, `favorites.txt`, `dir_sort.tsv`, `.desktop`-Autostart), flackernde `daemon::is_running()`-Erkennung während Heartbeat-Updates, leere Daemon-Log-Anzeige bei einzelnen Nicht-UTF-8-Bytes und fehlgeschlagene GTK-Bookmark-Bereinigung beim parallelen Unmount zweier Linux-Laufwerke.
6. **Prüfung auf bestehende Absicherung**:
   - `crate::support_dirs::write_private_atomic` existiert bereits im Workspace und löst Temp-Eindeutigkeit, Berechtigungen, `sync_all` und atomares Ersetzen zentral, wird an den genannten 6 Dateischreibstellen aber nicht verwendet; `RegistryStore::update` existiert in `registry_store.rs:160`, wird in `remember.rs:51` aber umgangen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - An den Positionen (1), (3) und (5) `crate::support_dirs::write_private_atomic` einsetzen; an Position (2) und (7) einen eindeutigen Temp-Namen mit `pid` + `AtomicU64`-Zähler ohne vorheriges `remove_file` + `sync_all` + `rename` nutzen; an Position (4) `store.update(site, |record| { record.remember_password = remember; Ok(()) })` verwenden; an Position (6) nur das Dateiende von `daemon.log` (z. B. letzte 64 KiB per `SeekFrom::End`) als Bytes lesen und per `String::from_utf8_lossy` dekodieren.
   - Null-Regressions-Nachweis: Alle Dateipfade und Dateiinhalte bleiben bitgleich zu bestehenden Installationen (`P1.1`).

---

### `R2-2-014` — Plattform-Branches (`cfg!(windows)` / `#[cfg(target_os = ...)]`) und Host-I/O in `core/` und `os/shared/` sowie veraltete Windows-only-Fehlermeldung

1. **ID**: `R2-2-014`
2. **Parameter**: `P2.2`, `P5.2`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg** (abgegrenzt vom bereits in `docs/TODO.md:233` dokumentierten Punkt `DAEMON-OS-SHARED-IMPORTS` für `daemon/os/shared/mount_manager_state.rs`; vollständiger Umfang der 12 weiteren betroffenen Dateien):
   1. `native/crates/engine/src/updater/core/core.rs:4, 23, 63-191`: Nutzt im `core/`-Verzeichnis `super::config::appdata_dir`, `std::env::consts::EXE_SUFFIX` sowie direkte lokale Dateisystem-Mutationen (`std::fs::copy`, `std::fs::rename`, `std::fs::remove_file`).
   2. `native/crates/engine/src/mount/os/shared/runtime_info.rs:2-86`: Durchzieht die gesamte `os/shared/`-Datei mit `#[cfg(windows)]` und `#[cfg(target_os = "linux")]`; zusätzlich gibt der Fallback-Zweig in Zeile 73 den veralteten englischen Fehlertext `"virtual drive hosts are supported only on Windows"` zurück, obwohl Linux über FUSE3 voll unterstützt wird.
   3. `native/crates/engine/src/daemon/os/shared/exec_connect.rs:11-16`: Inline-`#[cfg(windows)]` / `#[cfg(not(windows))]` in `os/shared/`.
   4. `native/crates/engine/src/daemon/os/shared/mount_host_process.rs:7-14, 25-34, 42-100, 119-122`: Inline-Plattform-Branches für Windows-Job-Handles und Linux-Prozesssteuerung in `os/shared/`.
   5. `native/crates/engine/src/daemon/os/shared/mount_manager_host.rs:68-71`: Inline-Plattformverzweigung in `os/shared/`.
   6. `native/crates/engine/src/daemon/os/shared/mount_manager_start.rs:20, 45, 177-202, 301-421`: Mehrfache Windows-/Linux-Spezialzweige direkt in `os/shared/`.
   7. `native/crates/engine/src/daemon/os/shared/mount_manager_start_cache.rs:1-5, 27-60, 149-214`: Plattformabhängige Cache-/Lease-Verzweigungen in `os/shared/`.
   8. `native/crates/engine/src/daemon/os/shared/mount_recovery_transaction.rs:263-269`: Inline-Plattformzweig in `os/shared/`.
   9. `native/crates/engine/src/daemon/os/shared/mount_lock_participant.rs:248-253`: Inline-Plattformzweig in `os/shared/`.
   10. `native/crates/engine/src/daemon/os/shared/mount_termination.rs:288-295`: Inline-Plattformzweig in `os/shared/`.
   11. `native/crates/engine/src/daemon/os/shared/devices_mount.rs:192, 207`: Inline-Plattformzweige für Gerätebaum-Pfade in `os/shared/`.
   12. `native/crates/engine/src/daemon/os/shared/devices_ipc.rs:89, 126`: Inline-Plattformzweige in `os/shared/`.
   *(Hinweis: `gdrive/core/folder_create_journal.rs` verletzt zusätzlich die Dateirechte und ist deshalb bereits separat in `R2-2-012` erfasst.)*
5. **Realer Auslösepfad & Auswirkung**:
   - Verletzt die verbindliche Architekturregel aus `AGENTS.md` und `P2.2`, wonach `core/` frei von Host-/OS-Abhängigkeiten und `os/shared/` frei von plattformspezifischen Branches/Adaptern bleiben muss (Auswahl ausschließlich in `mod.rs` über `os/windows.rs`, `os/linux_os.rs`, `os/android.rs`). Auf Nicht-Desktop-Zielen (Android) liefert `drive_runtime_info` zudem die sachlich falsche Meldung `"virtual drive hosts are supported only on Windows"` statt Windows (Dokany) und Linux (FUSE) korrekt zu benennen.
6. **Prüfung auf bestehende Absicherung**:
   - `docs/TODO.md:233` (`DAEMON-OS-SHARED-IMPORTS`) benennt bisher nur `mount_manager_state.rs`, nicht die 12 oben aufgeführten Dateien.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `updater` die Host-Dateioperationen aus `updater/core/core.rs` nach `updater/os/shared/` verschieben und in `core/` nur reine Versions-, Manifest- und Hash-Parser belassen.
   - In `mount` und `daemon` die plattformspezifischen Zweige der genannten `os/shared/`-Dateien hinter kleine typisierte Funktionen der bestehenden `os/windows/`-, `os/linux_os/`- und `os/android/`-Module legen und den Fehlertext in `runtime_info.rs:73` auf Windows und Linux aktualisieren.
   - Null-Regressions-Nachweis: Reine interne Modulschnitt-Bereinigung ohne Verhaltens- oder Protokolländerung.

---

### `R2-2-015` — `notify_desktop/os/windows.rs` blockiert den einzigen Benachrichtigungs-Worker-Thread pro Hinweis starr für 30 Sekunden

1. **ID**: `R2-2-015`
2. **Parameter**: `P4.2`, `P4.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/engine/src/notify_desktop/mod.rs:38-58` (`deliver`): Erzeugt genau einen Hintergrund-Thread `"sync-notifications"` mit einem begrenzten Kanal `crossbeam_channel::bounded::<ProblemNotice>(32)`, der jede `ProblemNotice` seriell nacheinander über `platform::notify(&notice)` abarbeitet.
   - `native/crates/engine/src/notify_desktop/os/windows.rs:43-62` (`notify`): Fügt ein Tray-Icon per `Shell_NotifyIconW(NIM_ADD, &data)` hinzu und verweilt anschließend für **volle 30 Sekunden** synchron in einer `while started.elapsed() < std::time::Duration::from_secs(30)`-Schleife (`PeekMessageW` + `std::thread::sleep(100 ms)`), bevor `Shell_NotifyIconW(NIM_DELETE, &data)` und `DestroyWindow(window)` aufgerufen werden.
5. **Realer Auslösepfad & Auswirkung**:
   - Treten unter Windows mehrere Sync-, Mount- oder Tresor-Warnungen kurz hintereinander auf (beispielsweise Verbindungsabbruch bei 6 aktiven Jobs/Laufwerken), erscheint die 6. Systemmeldung erst mit **2,5 Minuten Verspätung** (nachdem das Problem möglicherweise längst behoben ist); bei einer Welle von mehr als 32 Hinweisen innerhalb von 16 Minuten ist der `bounded(32)`-Kanal voll und neue kritische Warnungen werden verworfen.
6. **Prüfung auf bestehende Absicherung**:
   - Es gibt keine Koaleszierung oder Aktualisierung des bestehenden Tray-Icons (`NIM_MODIFY`) bei wartenden Nachrichten im Kanal.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Den `receiver` an den Windows-Benachrichtigungs-Loop übergeben (oder ein wiederverwendetes Notify-Icon auf dem `"sync-notifications"`-Thread halten): Trifft während der 30-Sekunden-Haltezeit eine neue `ProblemNotice` im Kanal ein, wird das bestehende Icon sofort per `Shell_NotifyIconW(NIM_MODIFY, &data)` aktualisiert und der 30-Sekunden-Timer für das Aufräumen (`NIM_DELETE` bei Leerlauf) zurückgesetzt, statt jede Nachricht 30 Sekunden seriell aufzustauen.
   - Null-Regressions-Nachweis: Keine neuen Abhängigkeiten, keine Änderung der Aufruferschnittstelle `notify_desktop::notify_problem`.

---

### `R2-2-016` — Unbegrenztes Anwachsen von `WebdavBackend::stage_times` bei fehlgeschlagenen/verworfenen Stages sowie vollständiges Festplatten-Re-Read von `path_cache.json` bei jedem Google-Drive-Change-Poll

1. **ID**: `R2-2-016`
2. **Parameter**: `P4.2`, `P4.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - **Teil A (`webdav`)**:
     - `native/crates/engine/src/webdav/core/webdav.rs:115, 413-415`, `native/crates/engine/src/webdav/core/stage_move.rs:40-44, 47-81` und `native/crates/engine/src/webdav/core/transfer_ops.rs:162-173`:
     - `remember_stage_time` fügt für jede abgeschlossene Stage einen Eintrag in `self.stage_times: Arc<Mutex<HashMap<String, (i64, Option<String>)>>>` ein — ohne Größenbegrenzung (im Gegensatz zu `put_stages.rs:12` mit `const MAX_KEPT: usize = 4096`).
     - Schlägt in `move_stage_time` (`stage_move.rs:65-79`) entweder `self.mutation(request, "MOVE")?` fehl oder kehrt Zeile 70 mit `Err(Unsupported)` zurück (nachdem `MOVE` die Stage bereits nach `dst` verschoben hat!), wird `times.remove(src)` in Zeile 78 nicht erreicht. Ruft der Aufrufer danach `discard_stage(stage)` (`transfer_ops.rs:162-173`) auf und liefert `self.stat(stage)` `NotFound` (Zeile 170), kehrt `discard_stage` mit `Ok(())` zurück, ohne `self.stage_times` zu bereinigen. Über langlebige Verbindungen im Daemon bleiben diese Map-Einträge dauerhaft im RAM.
   - **Teil B (`gdrive`)**:
     - `native/crates/engine/src/gdrive/core/change_scope.rs:51-75, 78-87` (`ChangeScope::known_below_root`, `relevant`):
     - Bei einem verbundenen Google-Drive-Sync-Job mit Unterordner-Wurzel (`!self.root_key.is_empty()`) ruft `change_signal` (`extensions.rs:187-210`) bei jedem Poll-Zyklus, in dem irgendeine Änderung im gesamten Google-Drive-Konto auftrat, `scope.relevant(&backend, &batch.changes)` → `self.known_below_root(backend)` auf.
     - `known_below_root` liest und deserialisiert bei **jedem einzelnen solchen Poll** sowohl `account_cache_path` als auch `legacy_cache_path` vollständig synchron per `super::cache::load_account(...)` von der Festplatte, obwohl `backend.ids` die aktuellen Zuordnungen bereits im RAM hält und `cache_store.rs:19` ausdrücklich mit Caches von Hunderttausenden Pfaden kalkuliert.
5. **Realer Auslösepfad & Auswirkung**:
   - Langlebige WebDAV-Sync-/Mount-Instanzen akkumulieren verwaiste `stage_times`-Einträge im Speicher; aktive Google-Drive-Konten mit großem `path_cache.json` (z. B. 200.000 Pfade, mehrstellige MiB JSON) erzeugen bei Hintergrundaktivität auf demselben Konto alle paar Sekunden unnötige vollständige JSON-Disk-Reads und Heap-Allokationen im Daemon.
6. **Prüfung auf bestehende Absicherung**:
   - Weder `discard_stage` (`transfer_ops.rs:162`) noch ein `MAX_KEPT`-Cap begrenzen `stage_times`; `ChangeScope` speichert weder `mtime`/Größe der zuletzt gelesenen `path_cache.json` noch nutzt es primär den In-Memory-Map-Stand nach einmaligem Initial-Load.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `WebdavBackend::discard_stage` `stage` immer zu Beginn aus `self.stage_times` entfernen, in `move_stage_time` nach erfolgreichem `MOVE` `src` vor der `mtime`-Nachprüfung aus `self.stage_times` entfernen und `stage_times` analog zu `put_stages.rs` mit einer vernünftigen Obergrenze versehen.
   - In `ChangeScope` die externen Disk-Caches (`load_account`) beim Anlegen (`ChangeScope::new`) einmal laden und danach nur dann von Platte nachladen, wenn sich die Dateimetadaten (`modified`, `len`) von `account_cache_path` tatsächlich geändert haben; für Änderungen desselben Prozesses genügt `backend.ids_guard()`.
   - Null-Regressions-Nachweis: Unveränderte Fachsemantik bei deutlich geringerem RAM- und Disk-I/O-Verbrauch im Dauerbetrieb.

---

### `R2-2-017` — `connect::is_remote_url` stuft `vault://`, `vault-store://` und `project://` als nicht-remote (`false`) ein, und `cleanup::stop_mounts` startet unnötig einen gestoppten Hintergrund-Daemon

1. **ID**: `R2-2-017`
2. **Parameter**: `P2.4`, `P4.2`, `P5.3`
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/engine/src/connect/core/endpoint.rs:53-69` (`pub fn is_remote_url`):
     Prüft ausschließlich die 7 Präfixe `"sftp://"`, `"ftp://"`, `"ftps://"`, `"webdav://"`, `"smb://"`, `"gdrive://"` und `"share://"`. Für `"vault://"`, `"vault-store://"` und `"project://"` liefert `is_remote_url` **`false`**, obwohl der eigene Doc-Kommentar die Funktion als Abgrenzung zu lokalen/UNC-Pfaden beschreibt (`"rather than a local/UNC path"`) und obwohl sowohl `connect::local_endpoint_path` (`native/crates/engine/src/connect/core/local_endpoint.rs:4-13`) `Ok(None)` als auch `vfs::is_remote_root` (`connect/core/location.rs:475`) `true` für diese Schemata liefern.
   - `native/crates/engine/src/connect/os/shared/cleanup.rs:78-83` (`stop_mounts`):
     Ruft `crate::daemon::list_mounts()?` bedingungslos auf, ohne vorher `if !crate::daemon::is_running() { return Ok(0); }` zu prüfen — im direkten Widerspruch zu `native/crates/engine/src/connect/os/shared/connection_edit_refs.rs:57-58` (`// Mounts live only in a running worker; asking a stopped one would start it. if crate::daemon::is_running() { ... }`).
5. **Realer Auslösepfad & Auswirkung**:
   - Jeder Aufrufer der öffentlichen Funktion `smart_explorer_engine::connect::is_remote_url` (Unbekannte Angabe außerhalb des zugewiesenen Lesebereichs: externe Aufrufer in `crates/gui`, `crates/cli` oder `crates/mobile` liegen außerhalb des Leseumfangs), der damit Nicht-Lokal-Lokatoren von lokalen Dateisystempfaden unterscheidet, behandelt `vault://`, `vault-store://` und `project://` fälschlich als lokale Pfade.
   - Löscht ein Nutzer eine gespeicherte Verbindung oder einen Kontakt in einer Sitzung, in der kein `--sync-daemon` läuft (und daher auch kein aktives Laufwerk existieren kann), startet `cleanup_removed_endpoint_state` → `stop_mounts` → `daemon::list_mounts()` unnötig einen neuen Hintergrund-Daemon-Prozess.
6. **Prüfung auf bestehende Absicherung**:
   - Innerhalb von `connect/os/shared/connection_edit_refs.rs:89` folgt auf `is_remote_url(endpoint)` sofort `saved_location(connections, endpoint)`, was dort zufällig keinen Schaden anrichtet; als `pub fn` in `connect/mod.rs:52` widerspricht die Funktion jedoch dem gemeinsamen `EndpointSpec`-Vertrag.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - `connect::is_remote_url` direkt auf `!matches!(EndpointSpec::parse(s), Ok(EndpointSpec::Local(_)) | Err(_))` zurückführen (Single Source of Truth mit `EndpointSpec::parse` und `local_endpoint_path`; in `connection_edit_refs.rs:89` genügt `saved_location(connections, endpoint).is_some()` direkt).
   - In `cleanup::stop_mounts` (`cleanup.rs:79`) analog zu `connection_edit_refs.rs:58` `if scope.mounts == MountScope::None || !crate::daemon::is_running() { return Ok(0); }` prüfen.
   - Null-Regressions-Nachweis: Alle 7 bisherigen URL-Schemata liefern weiterhin `true`; `vault://`, `vault-store://` und `project://` werden konsistent zu `EndpointSpec` und `vfs::is_remote_root` klassifiziert.

---

### `R2-2-018` — Ungegateter Test-Hilfstyp `EngineRef` mit `.expect(...)` im Produktionskompilat von `mount/os/windows/callback_context.rs`

1. **ID**: `R2-2-018`
2. **Parameter**: `P2.5`, `P5.1`
3. **Schweregrad**: `K3 (Niedrig)`
4. **Code-Beleg**:
   - `native/crates/engine/src/mount/os/windows/callback_context.rs:21-35, 39`:
     Definiert `pub(super) struct EngineRef(pub(super) Arc<MountEngine>);` und die Methode `CallbackContext::engine(&self) -> EngineRef` mit `.expect("mount host context missing")`, obwohl der eigene Doc-Kommentar in Zeile 24 feststellt: `/// Used by the test harness to drive callbacks without a live Dokan instance.` Weder `EngineRef` noch `CallbackContext::engine` tragen `#[cfg(any(test, feature = "test-support"))]`.
5. **Realer Auslösepfad & Auswirkung**:
   - Totcode und unnötiges `.expect(...)` im regulären Windows-Produktionskompilat entgegen `P2.5` und `P5.1`.
6. **Prüfung auf bestehende Absicherung**:
   - Im Produktionspfad nutzen alle Dokany-Callbacks `with_context` / `CallbackContext::from_dokan_info` mit Fehlerstatus-Rückgabe statt `CallbackContext::engine`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - `EngineRef` und `CallbackContext::engine` mit `#[cfg(any(test, feature = "test-support"))]` versehen.
   - Null-Regressions-Nachweis: Produktionscode bleibt unverändert; alle Tests mit `cfg(test)` oder `feature = "test-support"` kompilieren unverändert.

---

## 3. Ausdrücklich geprüfte und als intakt / bewusste Grenze bestätigte Bereiche (Anti-Overreporting-Nachweis)

1. **Dateigrößengrenze (`P2.3`)**: Keine einzige der 866 Dateien in den 12 zugewiesenen Modulen überschreitet 500 Zeilen oder 50 KiB (Maximum im Prüfbereich: `connect/core/location.rs` mit 491 Zeilen).
2. **Daemon-IPC-Authentifizierung und Mount-Host-Isolation (`P3.2`, `P3.3`)**:
   - Reguläre Client-Verbindungen erzwingen den kryptografischen Token-Besitznachweis (`daemon/core/ipc_proof.rs`, Constant-Time-Prüfung, Rate- und Admission-Limits in `ipc_admission.rs`).
   - Mount-Host-Subprozesse (`mount_client_host.rs:297`, `mount_lock_participant.rs:357`) erhalten bewusst **niemals** das globale `daemon.token`, sondern ausschließlich mount-gebundene Einmal-/Sitzungstokens, und werden beim Tod des Daemons deterministisch über ein Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` in `daemon/os/windows/mount_job.rs`) bzw. unter Linux über `PR_SET_PDEATHSIG(SIGTERM)` + Pipe-Keeper beendet.
3. **Updater-Signatur- und SHA-256-Kette beim Vorwärts-Update (`P1.4`, `P3.2`)**:
   - Ed25519-Manifestprüfung (`updater/core/manifest.rs`, `feed_trust.rs` gemäß E12/E20), Größenbindung vor und während des Downloads sowie unmittelbare SHA-256-Revalidierung direkt vor dem Binary-Tausch und Helper-Start (`updater/os/linux_os.rs:233`, `updater/os/windows.rs`, `cli_swap.rs`) sind im Vorwärts-Update-Pfad durchgängig intakt.
4. **Dokany-Verzeichnisauflistung und unrepräsentierbare Dateinamen (`P5.3`)**:
   - `mount/os/windows/callbacks_metadata.rs:255` (`encode_find_name(...)?`) kann nicht durch einen einzelnen fremden Dateinamen das gesamte Listing abbrechen, weil `MountEngine::filter_listing` (`mount/core/metadata_loading.rs:424-451`) und `DeviceTree` unrepräsentierbare Namen für den aktiven `PathDialect` bereits vorab herausfiltern.
5. **Offener Prüfpunkt `L-E` aus `docs/TODO.md:285` (`vault/os/shared/compare_merge.rs`)**:
   - In `vault/os/shared/compare_merge.rs:129-162` wird der zusammengeführte Text zunächst vollständig im Arbeitsspeicher mit `encrypt_bytes` verschlüsselt und erst als komplettes Chiffrat an `bisync::merge_recorded_for_key` übergeben; auf Seiten des `vault`-Moduls entsteht bei Fehlern kein halb geschriebenes Chiffrat.
6. **Module `http_resume` und `keep_awake`**:
   - Alle 4 Dateien in `http_resume/` (Range-Validierung, ETag-/If-Range-Prüfung, Part-Größenbegrenzung) und alle 6 Dateien in `keep_awake/` (RAII-Guards für Windows `SetThreadExecutionState` auf dediziertem Worker-Thread, Linux Portal/DBus-Inhibit ohne `core/`-Leak, Android No-Op-Adapter) sind fehlerfrei und halten `P1` bis `P5` vollständig ein.
