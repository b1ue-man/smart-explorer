# Vollreview Welle R1 (Dept 1B) — Transfer & Sync Audit (`native/crates/transfer`)

- **Rolle**: `R1-2 Transfer & Sync Auditor (Carbon)`
- **Basis-Stand**: `v0.5.231` (Review-Charta `docs/plaene/2026-12-24-vollreview/review-parameter.md`, Stand 2026-12-24)
- **Geprüftes Crate**: `native/crates/transfer` (`Cargo.toml` sowie sämtliche 10 Top-Level-Module in `native/crates/transfer/src/`: `agent`, `bisync`, `copy`, `sftp`, `smb`, `sync`, `syncjobs`, `transfer`, `watch`, `worker_log`, `zipfs` einschließlich `lib.rs`)
- **Prüfmaßstab**: Parameter `P1.1`–`P1.4`, `P2.1`–`P2.5`, `P3.1`–`P3.5`, `P4.1`–`P4.4`, `P5.1`–`P5.3` und `P8` aus `docs/plaene/2026-12-24-vollreview/review-parameter.md`
- **Gelesene Referenzdokumente**:
  1. `docs/plaene/2026-12-24-vollreview/review-parameter.md`
  2. `docs/ARCHITEKTUR.md`
  3. `docs/TRANSFER_ENGINE.md`
  4. `AGENTS.md`
  5. `docs/TODO.md` (Abgleich bekannter Grenzen)
  6. `native/crates/transfer/Cargo.toml`
  7. `native/crates/transfer/src/` (vollständig)

---

## 1. Systematische Gesamtinventur & Ergebnisübersicht

### 1.1 Dateiumfang, Dateigrößen und systematische Code-Inventuren

- **Dateiumfang in `native/crates/transfer/src/`**: Insgesamt 670 `.rs`-Dateien, davon 457 im Produktionsbuild ab `src/lib.rs` erreichbare Moduldateien und 213 reine Test-, Test-Support- und Fixture-Dateien (`#[cfg(test)]` und `#[cfg(any(test, feature = "test-support"))]`).
- **Dateigrößen-Disziplin (`P2.3`)**: **0 von 457 Produktionsdateien** überschreiten die Obergrenze von 500 Zeilen oder 50 KiB (einzige Datei über 500 Zeilen im gesamten Crate ist die reine Testdatei `native/crates/transfer/src/agent/core/tests.rs` mit 506 Zeilen).
- **Systematische Prüfung von `unwrap()`, `expect()`, `panic!()` und `unreachable!()` (`P5.1`)**:
  Die in ungefilterten Zeilensuchen sichtbaren Roh-Treffer im Crate stammen überwiegend aus Inline-`#[cfg(test)]`-Blöcken sowie `#[cfg(any(test, feature = "test-support"))]`. Im real erreichbaren Produktionscode verbleiben exakt **5 Stellen**, die sämtlich auf beweisbar unverletzbaren Invarianten beruhen:
  1. `bisync/os/shared/snapshot.rs:102`: `globset::GlobSetBuilder::new().build().unwrap()` auf einem leeren `GlobSetBuilder` (kompiliert deterministisch fehlerfrei).
  2. `agent/core/deploy.rs:47`: `.expect("native/build.rs proved the embedded agent bundle inflates")` auf dem zur Build-Zeit geprüften eingebetteten `include_bytes!`-Bundle.
  3. `syncjobs/core/types.rs:404`: `Glob::new("**").expect(...)` auf dem konstanten Literal `"**"`.
  4. `syncjobs/core/types.rs:408`: `builder.build().expect(...)` auf demselben konstanten `"**"`-Set.
  5. `sftp/core/connection.rs:131`: `unreachable!("bounded SFTP metadata attempts")` hinter `for attempt in 0..=1`, wobei `attempt == 1` in jedem Pfad der Schleife per `return` endet.
  *(Es gibt 0 `panic!()`, 0 `todo!()` und 0 `unimplemented!()` im Produktionscode.)*
- **Systematische Prüfung aller `unsafe`-Blöcke und FFI-Grenzen (`P3.4`)**:
  Exakt **100 `unsafe`-Blöcke bzw. `unsafe extern`-Funktionen in 28 OS-spezifischen Dateien** (`copy/os/linux_*.rs`, `copy/os/windows*.rs`, `syncjobs/os/linux_os*.rs`, `syncjobs/os/windows*.rs`, `watch/os/linux_os/*.rs`, `watch/os/windows/*.rs`, `watch/os/windows_handle_watch.rs`); **0 `unsafe`** in `*/core/` und **0 `unsafe`** in `*/os/shared/`.
  Sämtliche 100 Stellen wurden einzeln auf Puffergrößen, Alignment, Pointer-Gültigkeit, IOCP-/`OVERLAPPED`-Lebensdauer bei `CancelIoEx`/`CloseHandle`, PnP-Callback-Synchronisation (`CM_Register_Notification` / `CM_Unregister_Notification` in `watch/os/windows/device.rs`) und Fehlerpfad-Freigabe geprüft:
  - In `watch/os/windows/backend.rs:108-116, 368-381`, `watch/os/windows/rdcw_io.rs:39-47` und `watch/os/windows_handle_watch.rs:123-130, 243-264` bleiben `Box<[u32]>` (DWORD-aligned) und `Box<OVERLAPPED>` im `Slot` bis zum Eintreffen des abgebrochenen IOCP-Pakets erhalten (kein Use-After-Free).
  - In `watch/os/windows/device.rs:69-117` wird `CM_Unregister_Notification` ausschließlich außerhalb des Callbacks und ohne gehaltenen `HandleCell`-Mutex aufgerufen, bevor `Box::from_raw(context)` freigegeben wird.
  - In `copy/os/windows_fast.rs:154` und `copy/os/windows_held_rename.rs:82` sind Alignment, `std::mem::forget` bei `STATUS_PENDING` und Handle-Lebensdauern speichersicher.
- **Plattformgrenzen `*/core/` vs. `*/os/shared/` (`P2.1`, `P2.2`)**:
  - `*/core/`: **0 Verstöße** (keine OS-spezifischen Importe, FFI-Aufrufe oder `#[cfg(windows)]`/`#[cfg(unix)]`/`#[cfg(target_os = ...)]` im Produktionscode).
  - `*/os/shared/` und Crate-Grenzen: **6 `os/shared/`-Dateien** mit direkten `#[cfg]`/`cfg!`-Plattformverzweigungen sowie **2 `copy/os/`-Dateien** mit crate-übergreifendem `#[path = "../../../../core/src/host/os/..."]` (dokumentiert in `R1-2-019`).

### 1.2 Befundstatistik nach Schweregrad

| Schweregrad | Anzahl | Befund-IDs |
| :--- | ---: | :--- |
| **`K0 (Blocker)`** | **4** | `R1-2-001`, `R1-2-002`, `R1-2-003`, `R1-2-004` |
| **`K1 (Hoch)`** | **11** | `R1-2-005`, `R1-2-006`, `R1-2-007`, `R1-2-008`, `R1-2-009`, `R1-2-010`, `R1-2-011`, `R1-2-012`, `R1-2-013`, `R1-2-014`, `R1-2-015` |
| **`K2 (Mittel)`** | **4** | `R1-2-016`, `R1-2-017`, `R1-2-018`, `R1-2-019` |
| **`K3 (Niedrig)`** | **0** | — |
| **Gesamt** | **19** | `R1-2-001` bis `R1-2-019` |

### 1.3 Befundverzeichnis (`K0` → `K1` → `K2`)

| ID | Grad | Parameter | Modul | Kurzbeschreibung |
| :--- | :--- | :--- | :--- | :--- |
| `R1-2-001` | `K0` | `P4.1`, `P5.3` | `sync` | `sync::run` und `delete_extras` löschen im `dry_run = true` reale Versionssicherungen über `MirrorRun::finish` → `prune_after_run` und belegen eine schreibende `PairLock`. |
| `R1-2-002` | `K0` | `P4.1`, `P4.3`, `P3.5`, `P5.3` | `agent` | `Frame::DataLz4` fehlt in `lanes::is_data_frame`: Chunk-Überholung auf dem Wire bei gemischten Dateien, Umgehung von `SendCredit` (`credit-v1`) und unbegrenztes RAM-Wachstum auf `out.control`. |
| `R1-2-003` | `K0` | `P3.1`, `P4.1`, `P5.3` | `transfer`, `copy` | `temp::safe_temp_name` lässt `".."` und `"."` durch (`open_temp_path("..")` zeigt auf das Sitzungsverzeichnis, `download_remote_dir_for_clipboard` ruft darauf `remove_dir_all` auf); `copy::prune_empty_dirs` prüft `Path::starts_with` ohne `..`-Auflösung und ohne Link-Guard. |
| `R1-2-004` | `K0` | `P3.1`, `P4.1`, `P3.5` | `zipfs` | `extract_all_controlled` fehlt `linked_component` (Schreiben durch bestehende Verzeichnis-Links außerhalb von `dest`); `extract_replacing` zerstört Bestandsdateien per direktem `File::create` vor CRC-/Deflate-Prüfung; unbegrenzte Dekompression über `entry.size()` hinaus (ZIP-Bomb). |
| `R1-2-005` | `K1` | `P3.2`, `P3.5`, `P5.1` | `sftp` | Stille 1-MiB-Kürzung in `known_hosts::read_limited` umgeht OpenSSH-`@revoked`-Einträge; exponentielles Backtracking und Rekursions-Stack-Overflow in `host_key::wildcard`; fehlende `0600`-Rechte auf `known_hosts_sftp.txt`. |
| `R1-2-006` | `K1` | `P3.1`, `P3.5` | `smb` | `server_copy::source_request` öffnet Quelldatei ohne `FILE_OPEN_REPARSE_POINT` (folgt Datei-Symlinks bei Server-Side-Copy); `wire::query_all` sammelt Verzeichnisseiten ohne Eintrags- und Speicherbudget. |
| `R1-2-007` | `K1` | `P4.1`, `P3.1`, `P5.3` | `bisync` | `EarlyLane` läuft vor `protect_pending_spelled` ohne Sperre offener `PendingMerge`/`ReplacementIntent`-Pfade und ignoriert `VfsListing.omitted` sowie herausgefilterte Einträge bei der Ziel-Schreibweisen-Auflösung. |
| `R1-2-008` | `K1` | `P4.1`, `P5.3` | `bisync` | `version_restore::restore` erzwingt hartkodiert `cross_mounts = false` und verweigert die Wiederherstellung sämtlicher unter `cross_mounts = true` gesicherter Dateien in Submounts. |
| `R1-2-009` | `K1` | `P5.3`, `P3.5` | `bisync` | Vertauschte `(root, rel)`-Argumente in `apply_stage.rs:256` (`destination_path` als `root`, `"data"` als `rel`) hebeln Dateisystem-Größenlimits (wie 4-GiB-FAT32) und Namensprüfungen im Spool-Pfad aus. |
| `R1-2-010` | `K1` | `P4.3`, `P4.2` | `bisync` | `orchestration::run_at_inner` führt `prune_after_run` auch nach gesetztem `cancel` mit `&AtomicBool::new(false)` unter gehaltener `PairLock` aus und blockiert Abbruch sowie Shutdown. |
| `R1-2-011` | `K1` | `P4.4`, `P3.2`, `P5.2` | `transfer` | `unconfirmed_jobs` bricht beim ersten nicht entsiegelbaren Tresor-Job im 14-Tage-Katalog für alle Jobs ab; `reopen_job` prüft weder `record.id == id` noch die Tresor-Versiegelungspflicht. |
| `R1-2-012` | `K1` | `P4.2`, `P5.2` | `bisync` | `SyncStateStore::open_at` setzt kein `busy_timeout` auf der geteilten `sync_state.sqlite`; `snapshot_mounts` bricht parallele Läufe unabhängiger Paare am globalen `nested-mount-memory/v1`-Lock sofort mit `WouldBlock` ab. |
| `R1-2-013` | `K1` | `P5.3` | `watch` | Ein einzelnes unlesbares Unterverzeichnis unterhalb der Wurzel (etwa `lost+found` mit `0700 root:root` auf jeder ext4-Partition) legt in `inotify_tree::walk` die gesamte Wurzelüberwachung mit `Unavailable(AccessDenied)` lahm. |
| `R1-2-014` | `K1` | `P5.3` | `sftp`, `smb` | `SftpUrl::parse` scheitert an IPv6-Literalen (`rfind(':')` ohne `[...]`-Entklammerung, bricht zusätzlich `UnknownHostKey::parse`); `SmbBackend::connect` baut `namespace` ohne IPv6-Klammern und vergleicht SMB-Freigabenamen in `session`/`copy_on_server` Case-sensitiv. |
| `R1-2-015` | `K1` | `P5.3`, `P3.1` | `zipfs` | `ZipBackend` scheitert in `open_read` an normalisierten Archivpfaden (`\`, `./`, `//`) trotz erfolgreichem `list_dir`/`stat`, bricht `open` schon bei einem einzigen verschlüsselten Eintrag komplett ab und exponiert Archiv-Symlinks als reguläre Dateien (`is_symlink: false`). |
| `R1-2-016` | `K2` | `P3.5`, `P4.1`, `P5.3`, `P3.2` | `bisync` | `folder_key_file`: `put_str` schneidet Strings mitten im UTF-8-Codepoint ab (führt beim nächsten Lauf zum stillen Komplettverlust des `FolderCache`), `load` liest ohne Größen-/Symlink-Schutz, `save` schreibt ohne `create_new` und ohne `0600`-Rechte. |
| `R1-2-017` | `K2` | `P4.3`, `P5.2`, `P3.2` | `transfer`, `sftp`, `smb` | `remote_copy::bridge` prüft keinen lokalen Temp-Speicherplatz und klassifiziert lokale Spool-`ENOSPC`-Fehler als permanenten Remote-Zielfehler; `SftpConfig` und `SmbConfig` halten Klartext-Passwörter ohne `Zeroizing` im Heap. |
| `R1-2-018` | `K2` | `P4.2`, `P5.2` | `syncjobs`, `transfer`, `agent` | Unix-`flock`-Lockfile-Unlink-Rennen in `remove_job_state` und `job_store_catalog::remove_lock_file`, TOCTOU-Vorprüfung vor `setup_guard` in `syncjobs::remove` sowie ungehärtetes Pfad-/Fehlerhandling in `agent::remove_from_sftp`. |
| `R1-2-019` | `K2` | `P2.1`, `P2.2`, `P2.4`, `P5.3` | `copy`, `bisync`, `sftp`, `transfer`, `watch` | Crate-übergreifendes Doppel-Kompilieren von `crates/core`-Quelldateien via `#[path = "../../../../core/..."]` sowie Plattformverzweigungen in 6 `*/os/shared/`-Dateien (inklusive pauschalem `.to_lowercase()` auf Windows-Pfaden in `path_guard.rs`). |

### 1.4 Geprüfte Nicht-Befunde & dokumentierte bewusste Grenzen (Anti-Overreporting-Gate nach P8)

Folgende Punkte wurden am Quelltext verifiziert und gemäß P8 **bewusst nicht als Befund gewertet**:
1. **`JobRun::finish` Flush-Garantie** (`transfer/os/shared/engine/job_store.rs:346`): Ruft `self.journal.flush()?` vor dem Setzen von `complete = true` explizit auf; das Verwurf-Verhalten in `Log::drop` greift ausschließlich bei vorzeitigem Abbruch.
2. **Linux `FICLONERANGE`-Fallback** (`copy/os/linux_direct.rs:260`): `ioctl(FICLONERANGE)` verändert weder Quell- noch Ziel-Dateioffset (`f_pos == 0` bleibt erhalten) und läuft ausschließlich für `size >= 16 MiB`, sodass der anschließende `copy_file_range`-Pfad `[0..size)` exakt überschreibt.
3. **SFTP Server-Digest-Ausführung** (`sftp/core/digest_command.rs`, `sftp/core/digest_batch.rs`): Die ausgeführte Shell-Kommandozeile ist ein statisches Literal ohne Pfadbytes; Dateipfade fließen ausschließlich über `stdin` mit kollisionsfreiem Control-Byte-`IFS`, `--`, Laufzeit-Nonce-Markern und Größenabgleich gegen SFTP-`stat`.
4. **In `docs/TODO.md`, `docs/ARCHITEKTUR.md` und `docs/TRANSFER_ENGINE.md` bereits dokumentierte Grenzen**:
   - `LUECKEN-SSH-SNTRUP`, `LUECKEN-SSH-HOSTCA`, `LUECKEN-SSH-KEYORDER` (`TODO.md`: Post-Quantum-KEX, `@cert-authority` und Hostkey-Reihenfolge in `russh`).
   - `VAULT-SFTP-READBACK` (`TODO.md:226`), `ZIP-EXTRACT-NOFOLLOW` (`TODO.md:235`, betrifft spezifisch das lokale TOCTOU-Fenster zwischen `linked_component` und `File::create` in `extract_replace.rs`), `TE-LZ4-PAKET` (`TODO.md:241`), `TE-SHARE-STUFEN-NICHTLOKAL` (`TODO.md:242`), `ENGPASS-TRESOR` (`TODO.md:244`), `WIN-PDH` (`TODO.md:245`), `LINKS-REMOTE`, `RV1-LATER`, `SY3`.
   - Bewusste Designentscheidungen `FS3` (`EarlyLane` kopiert neue Dateien während des Scans; nur Löschungen warten auf das Delete-Limit) und `hour_apart` für `Conflict::Update` bei DST-/FAT-Versatz (`TRANSFER_ENGINE.md:944`).

---

## 2. Detaillierte Befunde (P8)

### `R1-2-001` — Reale Löschung von Versionssicherungen während eines `sync::run` mit `dry_run = true`

1. **ID**: `R1-2-001`
2. **Parameter**: `P4.1` (Atomarität, Reversibilität und Crash-Konsistenz), `P5.3` (Vollständige Operations-Grenzfälle)
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/sync/os/shared/sync.rs:9-11` (Modulvertrag: `dry_run: true` verändert keine Zieldateien), `sync.rs:236` (`MirrorRun::begin(&*src, &src_root, &*dst, &dst_root)`), `sync.rs:335-342` (`run.finish(&*dst, &dst_root, &cancel)`)
   - `native/crates/transfer/src/sync/os/shared/sync_delete.rs:22` (`MirrorRun::begin`) und `sync_delete.rs:44-46` (`run.finish(destination, destination_root, cancel)`)
   - `native/crates/transfer/src/sync/os/shared/sync_run.rs:14-34` (`MirrorRun::begin` erwirbt `PairLock::acquire`) und `sync_run.rs:35-56` (`MirrorRun::finish` ruft bedingungslos `crate::bisync::versions::prune_after_run(...)` auf Seite `PairSide::B` = `dst`/`dst_root` auf)
   - Kontrastbeleg in `bisync`: `native/crates/transfer/src/bisync/os/shared/orchestration.rs:364` schützt denselben Aufruf ausdrücklich mit `if !opts.dry_run && out.blocked.is_none()`.
5. **Realer Auslösepfad & Auswirkung**:
   Ein Nutzer führt über GUI, CLI oder MCP einen einseitigen Spiegelungs-Vorschaulauf (`sync::run` oder `sync::delete_extras` mit `SyncOptions { dry_run: true, .. }`) auf ein Zielverzeichnis aus, für das aus früheren Sync- oder Bisync-Läufen bereits Versionssicherungen in `<dst_root>/.se-versions` oder im lokalen Paar-Archiv `<sync_data_dir>/versions_<pair>` existieren, deren Alter `Versioning::default().max_age_days` (30 Tage) oder `max_total_bytes` überschreitet. Obwohl `copy_pass_scoped` und `delete_extras_scoped` `opts.dry_run` beachten und nichts schreiben, ruft `sync::run` am Ende Zeile 335 ungeprüft `run.finish(&*dst, &dst_root, &cancel)` auf. `MirrorRun::finish` startet `bisync::versions::prune_after_run` und **löscht real und unwiderruflich bestehende Versionssicherungen** auf dem Ziel bzw. im Paar-Archiv. Zusätzlich erwirbt `MirrorRun::begin` (`sync.rs:236`) selbst im reinen Vorschaulauf eine exklusive `PairLock`, sodass eine gleichzeitige Vorschau einen regulären Hintergrund-Sync-Job mit `WouldBlock` abbricht (oder umgekehrt).
6. **Prüfung auf bestehende Absicherung**:
   Weder `sync::run` noch `sync_delete::delete_extras` noch `MirrorRun::finish` übergeben oder prüfen `dry_run`. `RunVersions::begin` erzeugt einen frischen `VersionsContext` mit `Versioning::default()` (`enabled: true`, `max_copies: 10`, `max_age_days: 30`), und `prune_after_run` enumeriert alle bestehenden Archiv-Einträge dieses Paares unabhängig davon, ob der aktuelle Lauf neue Sicherungen angelegt hat. In `docs/TODO.md` und `docs/ARCHITEKTUR.md` ist dieses Verhalten nicht als gewollt vermerkt; `bisync` (`orchestration.rs:364`) beweist die gegenteilige Soll-Invariante.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `sync::run` (`sync.rs:236, 335`) und `sync_delete::delete_extras` (`sync_delete.rs:22, 44`) wird `MirrorRun` bei `dry_run == true` weder mit `PairLock::acquire` gesperrt noch am Ende über `prune_after_run` bereinigt (alternativ nimmt `MirrorRun::begin(..., dry_run: bool)` ein `Option<PairLock>` auf, überspringt im `dry_run` Sperre sowie `versions.bind_lock` und kehrt in `MirrorRun::finish` bei `self.dry_run` sofort mit `Ok(())` zurück).
   - **Null-Regressions-Nachweis (P1)**: Alle realen Spiegelungsläufe (`dry_run == false`) behalten exakt ihre bisherige `PairLock`-, Backup- und `prune_after_run`-Semantik. Bestehende Versionsarchive, `sync/jobs/*.conf` und Baselines bleiben unverändert kompatibel; es entstehen keine neuen Abfragen oder Bestätigungen.

---

### `R1-2-002` — `Frame::DataLz4` fehlt in `agent::lanes::is_data_frame`: Chunk-Überholung auf dem Wire, Umgehung der `credit-v1`-Flusskontrolle und unbegrenztes RAM-Wachstum

1. **ID**: `R1-2-002`
2. **Parameter**: `P4.1` (Datenintegrität im Schreibstrom), `P4.3` (Flusskontrolle und Speicherbudgets), `P3.5` (DoS- und Ressourcen-Härtung), `P5.3` (Netzwerk- und Dateiinhalts-Grenzfälle)
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/agent/core/lanes.rs:22-27` (`is_data_frame` matcht `Frame::Data(_) | Frame::TreeEntry { .. } | Frame::End | Frame::ItemEnd { .. }`, lässt `Frame::DataLz4(_)` jedoch aus)
   - `native/crates/transfer/src/agent/core/write_stream.rs:132-155` (`AgentWriteStream::write` erzeugt bei aktivem `lz4-v1` für komprimierbare Blöcke `Frame::DataLz4(block)` und für nicht schrumpfende Blöcke `Frame::Data(chunk.to_vec())`, ruft `self.mux.send(self.id, frame)` auf und misst danach `sender.record_send(written, started.elapsed(), Instant::now())`)
   - `native/crates/transfer/src/agent/core/mux.rs:160-173` (`Mux::send`: `if !is_data_frame(&frame) { return self.send_control((id, frame)); }` kehrt vor `credit_cost(&frame)` / `credit.take(cost, ...)` und vor `self.out.data.send_timeout(...)` zurück)
   - `native/crates/transfer/src/agent/core/lanes.rs:41-43` (`control` ist `crossbeam_channel::unbounded()`, `data` ist `bounded(OUT_BACKLOG)` mit `OUT_BACKLOG = 32`), `lanes.rs:60-77` (`next_frame` zieht `lanes.control` immer vor `lanes.data`) und `lanes.rs:106-119` (`run_writer` leert vor jedem Datenframe sämtliche wartenden `control`-Frames)
5. **Realer Auslösepfad & Auswirkung**:
   Jeder Datei-Upload über `AgentBackend` (`open_write`, `open_write_new`, `open_write_copy_stage_timed` sowie Bereichs-Uploads über `AgentSegmentedStage::segment` / `WriteAt`) an einen `se-agent` oder Hintergrund-Service mit ausgehandeltem `lz4-v1` (`self.features().lz4 == true`) durchläuft `AgentWriteStream::write`. Sobald `BlockSender::try_pack` einen komprimierbaren 256-KiB-Block als `Frame::DataLz4` verpackt, gibt `is_data_frame` fälschlich `false` zurück. Das löst drei unmittelbare Fehler aus:
   1. **Reihenfolgeverletzung (Chunk-Überholung innerhalb derselben Datei)**: Enthält eine Datei erst mindestens einen unkomprimierbaren Block (`Frame::Data`, der in `lanes.data` eingereiht wird, während der Writer-Thread auf dem Socket schreibt) und danach einen komprimierbaren Block (`Frame::DataLz4`, der in `lanes.control` landet), zieht `run_writer` (`lanes.rs:61, 109`) den späteren `Frame::DataLz4`-Block **vor** dem früheren `Frame::Data`-Block derselben `req_id` auf die Leitung. Das bricht die fundamentale Kanal-Invariante aus `mux.rs:12-13` (`"every operation's frames keep their order"`). *Annahme zur Empfängerseite (da `crates/core/src/agent_proto` und `se-agent` außerhalb des erlaubten Lesebereichs liegen)*: Prüft der Empfänger den in `try_pack(chunk, self.sent)` kodierten Dateioffset sequenziell, bricht der Upload deterministisch mit Protokollfehler ab; hängt er ohne Offsetprüfung an, entsteht stille Datenkorruption durch vertauschte 256-KiB-Blöcke.
   2. **Umgehung der `credit-v1`-Flusskontrolle**: Weil `Mux::send` bei `!is_data_frame` in Zeile 163 sofort über `send_control` zurückkehrt, wird `credit.take(cost, Some(self.stall_timeout))` (`mux.rs:170`) für keinen einzigen `DataLz4`-Frame aufgerufen. Der Client sendet beliebig viele `DataLz4`-Frames ohne Gegenstellen-Kredit; überschreitet die unkomprimierte bzw. angerechnete Menge das `RecvWindow` des Empfängers, bricht die Gegenstelle die Anfrage wegen Kreditfenster-Überschreitung ab (analog `route.rs:214-233`).
   3. **Unbegrenztes RAM-Wachstum, Steuerkanal-Blockade und defekte Durchsatzschätzung**: Sämtliche `DataLz4`-Frames laufen ohne Backpressure in den unbeschränkten `out.control`-Kanal (`OUT_BACKLOG = 32` wird umgangen). Beim Upload einer gut komprimierbaren Multi-GiB-Datei (etwa VM-Abbild, SQL-Dump, Logdatei oder Nullblöcke) puffert der Client mit CPU-Geschwindigkeit Gigabytes im RAM, verstopft `out.control` vor `Ping`-Heartbeats, `Credit`-Grants und `Cancel`-Frames und meldet in `write_stream.rs:154` Nanosekunden-Kanalzeiten an `sender.record_send(...)`, wodurch die adaptive LZ4-Drosselung dauerhaft von unendlicher Leitungsbandbreite ausgeht.
6. **Prüfung auf bestehende Absicherung**:
   Es existiert kein nachgelagerter Guard: `Mux::send` verlässt sich ausschließlich auf `lanes::is_data_frame(&frame)`. Auf der Leseseite (`stream.rs:45, 111`) wurde `Frame::DataLz4` ergänzt, in `lanes::is_data_frame` (`lanes.rs:25`) jedoch vergessen. `docs/TODO.md:241` (`TE-LZ4-PAKET`) dokumentiert lediglich, dass Paketströme kleiner Dateien kein LZ4 nutzen, nicht jedoch das Fehlrouting von `Frame::DataLz4` in Einzeldatei- und Segment-Streams.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `native/crates/transfer/src/agent/core/lanes.rs:25` wird `Frame::DataLz4(_)` in `is_data_frame` aufgenommen:
     `Frame::Data(_) | Frame::DataLz4(_) | Frame::TreeEntry { .. } | Frame::End | Frame::ItemEnd { .. }`.
   - Zusätzlich ist bei der Umsetzung in `crates/core/src/agent_proto` gegenzuprüfen, dass `credit_cost(&Frame::DataLz4(block))` exakt denselben Kreditmaßstab berechnet wie die Server-Empfängerseite. *(Hinweis: `crates/core` liegt außerhalb des Lesebereichs dieses Reviews und ist als Schnittstellenpunkt in Abschnitt 3 vermerkt.)*
   - **Null-Regressions-Nachweis (P1)**: Das Wire-Format von `Frame::DataLz4` und die Feature-Aushandlung `lz4-v1` / `credit-v1` bleiben bitgenau unverändert; ältere Gegenstellen ohne `lz4-v1` erhalten weiterhin ausschließlich `Frame::Data`. Bestehende Verbindungen, Agent-Binaries und Workflows laufen ohne neue Nutzerinteraktion weiter.

---

### `R1-2-003` — Pfad-Confinement-Ausbruch und Löschung des Sitzungs-Temp-Verzeichnisses über `temp::safe_temp_name` sowie ungeprüfte `..`-Pfade in `copy::prune_empty_dirs`

1. **ID**: `R1-2-003`
2. **Parameter**: `P3.1` (Dateisystem-Confinement & Link-Schutz), `P4.1` (Reversibilität & Schutz bestehender Sitzungsdaten), `P5.3` (Sonderzeichen, `..`, Windows-Gerätenamen und Trailing-Dots-und-Spaces)
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/transfer/os/shared/temp.rs:52-59` (`pub fn safe_temp_name(name: &str) -> String`: ersetzt ausschließlich `'/'`, `'\\'`, `':'` durch `'_'` und prüft nur `safe.trim().is_empty()`)
   - `native/crates/transfer/src/transfer/os/shared/temp.rs:63-96` (`pub fn open_temp_path(name: &str)` → `allocate_open_temp_path` legt `dir = <session_temp_dir>/e<16-hex>` an und gibt `Ok(dir.join(&safe))` zurück)
   - `native/crates/transfer/src/transfer/os/shared/downloads.rs:165-169` (`download_remote_clipboard_items`: `let local_name = if root.is_dir { supplied_name.clone() } else { be.download_name(path, supplied_name) };`), `downloads.rs:179-183` (`open_download_temp_path(&local_name, &local)` → `download_remote_dir_for_clipboard`) und `downloads.rs:95-106` (`download_remote_dir_for_clipboard`: ruft direkt `std::fs::remove_dir_all(local_dir)` ohne Confinement-Prüfung auf)
   - `native/crates/transfer/src/copy/os/shared/prune.rs:13-53` (`pub fn prune_empty_dirs(roots: &[PathBuf], directories: &[PathBuf])`: `lexical_absolute` + `directory.starts_with(root)` ohne Komponenten-Normalisierung und `std::fs::remove_dir(&directory)` ohne Link-/Reparse-Prüfung auf Zwischenkomponenten)
5. **Realer Auslösepfad & Auswirkung**:
   - **Pfad 1 (`safe_temp_name` + `remove_dir_all` auf Sitzungsverzeichnis)**: Wird `download_remote_clipboard_items` mit einem Verzeichnis-Item und `supplied_name == ".."` aufgerufen (oder `open_temp_path("..")` bzw. ein Remote-Backend-Eintrag mit Namen `".."` / `"."` über `download_remote_paths_for_clipboard` / `download_remote_to_temp_named`), gibt `safe_temp_name("..")` unverändert `".."` zurück. `allocate_open_temp_path` erzeugt `<app_data>/open-temp/<session>/e<hex>` und gibt `<app_data>/open-temp/<session>/e<hex>/..` zurück — auf Dateisystemebene ist dies **das gesamte aktive Sitzungsverzeichnis `<app_data>/open-temp/<session>`**. Direkt anschließend führt `download_remote_dir_for_clipboard` (`downloads.rs:101`) `std::fs::remove_dir_all(local_dir)` aus und **löscht sämtliche in der laufenden Sitzung geöffneten und ungespeichert bearbeiteten Remote-Arbeitskopien** samt `.session`-Marker. Bei `name == "."` scheitert `remove_dir_all("<dir>/.")` unter Unix mit `EINVAL`; bei NUL-Bytes scheitert der Dateisystemaufruf unkontrolliert; unter Windows führen reservierte Gerätenamen (`CON`, `NUL`, `COM1`, `LPT1`) oder nachgestellte Punkte/Leerzeichen (`"bericht. "`) zu Pfad-Fehlauflösungen beim späteren Rückspeichern (`edit_download`).
   - **Pfad 2 (`copy::prune_empty_dirs`)**: `lexical_absolute` (`prune.rs:47-53`) hängt relative Pfade lediglich per `current_dir()?.join(path)` an, ohne `Component::ParentDir` (`..`) aufzulösen. In Rusts `std::path::Path::starts_with` gilt `Path::new("/a/selected/../outside").starts_with("/a/selected") == true`! Enthält `directories` nicht-normalisierte `..`-Segmente oder wurde ein Zwischenordner unterhalb von `root` inzwischen durch einen Symlink/Junction ersetzt, löscht `std::fs::remove_dir(&directory)` leere Verzeichnisse außerhalb der autorisierten Auswahl `roots`.
6. **Prüfung auf bestehende Absicherung**:
   - In `downloads.rs:166` wird `supplied_name` bei `root.is_dir == true` ohne `be.download_name(...)` direkt übernommen und in `open_download_temp_path` nur an `open_temp_path` → `safe_temp_name` übergeben. `download_remote_dir_for_clipboard` nutzt `std::fs::remove_dir_all` statt des eigens für Temp-Bäume geschriebenen `temp_delete::remove_owned_tree` (`temp.rs:101`), welcher das Wurzelverzeichnis und Symlinks schützt.
   - `prune_empty_dirs` ist als `pub fn` in `copy` exportiert (`copy/mod.rs`) und verlässt sich allein auf `lexical_absolute` + `Path::starts_with`. Weder `docs/TODO.md` noch `docs/ARCHITEKTUR.md` dokumentieren dies als akzeptierte Grenze.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - **`safe_temp_name` (`temp.rs:52-59`)**: Neben `'/'`, `'\\'`, `':'` auch `'\0'` und Steuerzeichen (`c.is_control()`) ersetzen; nachgestellte Punkte und Leerzeichen am Namensende trimmen; `""`, `"."` und `".."` sowie Windows-Gerätenamen (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, mit und ohne Erweiterung) deterministisch auf einen sicheren Ersatz wie `"_datei"` bzw. `"_<name>"` abbilden; abschließend per `debug_assert!` / Guard sicherstellen, dass `Path::new(&safe).components()` aus genau einer `Component::Normal` besteht.
   - **`download_remote_dir_for_clipboard` (`downloads.rs:101`)**: Anstelle von `std::fs::remove_dir_all(local_dir)` niemals ein vorab existierendes Verzeichnis rekursiv löschen, sondern die von `open_temp_path` frisch erzeugte `e<hex>`-Hülle voraussetzen (und bei Cleanup ausschließlich `temp_delete::remove_owned_tree` mit strikter Elternprüfung unter `session_temp_dir()` verwenden).
   - **`prune_empty_dirs` (`prune.rs:13-45`)**: Jeden Pfad in `directories` strikt komponentenweise ohne `Component::ParentDir` relativ zum jeweiligen `root` auflösen (jeder Eintrag mit `Component::ParentDir` außerhalb der Normalform vorab ablehnen) und das Löschen über `local_access::ConfinedDirectory` (bzw. `symlink_metadata`-Prüfung aller relativen Zwischensegmente vom `root` abwärts) ohne Verfolgen von Links ausführen.
   - **Null-Regressions-Nachweis (P1)**: Alle regulären Dateinamen beim Öffnen, Bearbeiten, Zwischenablage-Kopieren und Verschieben funktionieren unverändert; es werden keine neuen Dialoge oder Bestätigungen eingeführt.

---

### `R1-2-004` — `zipfs`: Schreiben durch bestehende Verzeichnis-Links in `extract_all_controlled`, destruktives Überschreiben vor CRC-Prüfung in `extract_replacing` und fehlende Dekompressions-Obergrenze (ZIP-Bomb)

1. **ID**: `R1-2-004`
2. **Parameter**: `P3.1` (Dateisystem-Confinement & Link-Schutz beim Entpacken), `P4.1` (Atomarität & Schutz bestehender Dateien vor Überschreiben bei Lesefehler), `P3.5` (DoS- und Ressourcen-Härtung für ZipFS)
3. **Schweregrad**: `K0 (Blocker)`
4. **Code-Beleg**:
   - **Link-Traversal in `extract_all_controlled`**: `native/crates/transfer/src/zipfs/os/shared/extract.rs:101-120` (`target = dest.join(relative)`, `std::fs::create_dir_all(&target)` ohne Aufruf von `linked_component`) und `extract.rs:226-244` (`write_new`: `std::fs::create_dir_all(parent)?; OpenOptions::new().write(true).create_new(true).open(target)?`) — im direkten Kontrast zu `native/crates/transfer/src/zipfs/os/shared/extract_replace.rs:24-36, 64-71` (`linked_component(dest, &relative)`).
   - **Destruktives In-Place-Truncate vor Stream-/CRC-Verifikation**: `native/crates/transfer/src/zipfs/os/shared/extract_replace.rs:101-112` (`std::fs::File::create(&job.target)?` gefolgt von `extract_lanes::copy(&mut entry, &mut writer, never, |_| {})`; kein Stage-Write/Rename und kein Aufräumen bei Fehler).
   - **Unbegrenzte Dekompression bei gelogener Central-Directory-Größe**: `native/crates/transfer/src/zipfs/os/shared/entry.rs:167-217` (`stream` liest `fill(&mut entry, &mut chunk)` ohne Byte-Limit, im Widerspruch zu `entry.rs:228-234`, wo nur für `size <= STREAM_CHUNK` `entry.by_ref().take(size + 1)` geprüft wird) sowie `native/crates/transfer/src/zipfs/os/shared/extract_lanes.rs:67-89` (`copy` schreibt `output.write_all` ohne Abgleich gegen die angekündigte `entry.size()` und ohne Gesamt-Entpackbudget).
5. **Realer Auslösepfad & Auswirkung**:
   1. **Statischer Confinement-Ausbruch in `extract_all_controlled` (Android-Entpackpfad)**: Existiert im Zielordner `dest` bereits vor dem Entpacken ein Symlink oder eine Windows-Junction `dest/fotos -> /fremder/ordner` (kein gleichzeitiger Angreiferprozess nötig) und enthält das ZIP einen regulären Eintrag `fotos/neu.jpg`, prüft `extract_all_controlled` nur `entry.is_symlink()` im Archiv, **nicht aber den Zielpfad unter `dest`**. `write_new` folgt dem bestehenden Verzeichnis-Link `dest/fotos` und schreibt `/fremder/ordner/neu.jpg` außerhalb von `dest`.
   2. **Datenverlust bestehender Zieldateien bei beschädigtem ZIP in `extract_all` (`extract_replacing`)**: Existiert `dest/vertrag.pdf` bereits als intakte 5-MiB-Datei und entpackt der Nutzer ein beschädigtes ZIP mit Eintrag `vertrag.pdf` (defekter Deflate-Block oder CRC32-Fehler am Ende des Eintrags), leert `File::create(&job.target)` (`extract_replace.rs:103`) `dest/vertrag.pdf` sofort auf 0 Bytes, bevor `copy` den Deflate-Stream und die CRC32 am Stream-Ende prüft. Bricht `copy` danach mit `InvalidData` ab, ist die ursprüngliche Datei `dest/vertrag.pdf` unwiederbringlich zerstört bzw. halb überschrieben.
   3. **Platten- und Streaming-Erschöpfung durch ZIP-Bombe mit gefälschter Header-Größe**: Gibt ein präpariertes ZIP im Central Directory `uncompressed_size = 512 KiB` (oder `128 B` beim Entpacken) an, während der Deflate-Strom real 50 GiB Nullbytes expandiert (`42.zip`-Muster), umgeht `ZipBackend::open_read` ab `size > 256 KiB` (oder sobald `try_reserve_memory` `None` liefert) die `take(size + 1)`-Prüfung aus `entry.rs:228` komplett, und `extract_all` sowie `extract_all_controlled` schreiben die vollen 50 GiB ungebremst auf das Zieldateisystem bis `ENOSPC`.
6. **Prüfung auf bestehende Absicherung**:
   - `docs/TODO.md:235` (`ZIP-EXTRACT-NOFOLLOW`) dokumentiert **ausschließlich** die lokale TOCTOU-Lücke *zwischen* `linked_component` und `File::create` in `extract_replace.rs`. Dass `extract.rs` (`extract_all_controlled`) überhaupt keinen `linked_component`-Check besitzt, dass `extract_replace.rs` nicht über eine Stage-Datei ersetzt und dass `entry::stream` sowie `extract_lanes::copy` die in `entry::open` (Zeile 228) begonnene Größenprüfung nicht fortführen, ist weder in `TODO.md` noch in `ARCHITEKTUR.md` abgedeckt.
   - `zip::read::ZipFile::read` prüft CRC32 erst bei `EOF` des komprimierten Streams und bricht während des De-Flate-Lesens nicht bei Überschreiten der im Header deklarierten `uncompressed_size` ab (`entry.rs:226-234` beweist genau deshalb die Notwendigkeit von `take(size + 1)`).
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - **`extract_all_controlled` (`extract.rs`)**: Dieselbe Vorprüfung `linked_component(dest, &relative)` vor `create_dir_all` und vor dem Einreihen in `jobs` sowie vor dem Öffnen in `write_new` (bevorzugt direkt über `local_access::ConfinedDirectory` ab `dest`, womit zugleich auch Zwischenebenen handle-basiert ohne Link-Verfolgung geöffnet werden) anwenden; betroffene Einträge wie in `extract_replace.rs` in `report.skipped` protokollieren.
   - **Atomares Ersetzen in `extract_replacing` (`extract_replace.rs:101-112`)**: In eine geschwisterliche Stage-Datei im selben Zielordner schreiben, erst nach vollständigem `copy` (inklusive erfolgreicher CRC32-Prüfung am Stream-Ende von `ZipFile`) atomar auf `&job.target` umbenennen und die Stage-Datei im Fehlerfall löschen, sodass vorab existierende Dateien bei Archivdefekten unversehrt bleiben.
   - **Strikte Eintrags-Größenschranke (`entry.rs` & `extract_lanes.rs`)**: Sowohl in `entry::stream` als auch in `extract_lanes::copy` maximal `announced_size.saturating_add(1)` Bytes lesen und beim Erreichen des `+ 1`-Bytes sofort mit `io::Error::new(InvalidData, "ZIP-Eintrag ist größer als im Verzeichnis angegeben")` abbrechen (und die unfertige Stage-/Zieldatei entfernen).
   - **Null-Regressions-Nachweis (P1)**: Jedes wohlgeformte ZIP-Archiv (bei dem dekomprimierte Länge == Header-`size` gilt) entpackt und browst identisch wie zuvor, mit derselben parallelen Lane-Architektur und ohne neue Nutzerabfragen.

---

### `R1-2-005` — SFTP-Host-Key-Prüfung: Stille 1-MiB-Kürzung umgeht OpenSSH-`@revoked`-Einträge, exponentielles Backtracking/Stack-Overflow in `host_key::wildcard` und fehlende `0600`-Rechte auf `known_hosts_sftp.txt`

1. **ID**: `R1-2-005`
2. **Parameter**: `P3.2` (SSH-Hostschlüssel-Prüfung `@revoked` vor Pin & Schutz vertraulicher Verbindungsmetadaten), `P3.5` (Parser- und CPU-/Stack-DoS-Härtung), `P5.1` (Absturzfreiheit im Produktionspfad)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/sftp/os/shared/known_hosts.rs:47-63` (`verify_in`: verlässt sich darauf, dass `openssh_verdict_all` jedes `@revoked` findet, bevor ein eigener Pin in `known_hosts_sftp.txt` `HostKeyVerdict::Trusted` liefert)
   - `native/crates/transfer/src/sftp/os/shared/known_hosts.rs:202-215, 243-264` (`openssh_verdict` → `read_limited`: `file.take(MAX_KNOWN_HOSTS_BYTES).read_to_end(&mut bytes)` schneidet `~/.ssh/known_hosts` und `/etc/ssh/ssh_known_hosts` stillschweigend nach exakt 1 MiB — sogar mitten in einer Zeile — ab!)
   - `native/crates/transfer/src/sftp/core/host_key.rs:177-187` (`fn wildcard(pattern: &[u8], name: &[u8]) -> bool`: naive doppelt-rekursive Implementierung `wildcard(&pattern[1..], name) || (!name.is_empty() && wildcard(pattern, &name[1..]))` ohne `*`-Kollaps und ohne Iterations-/Tiefengrenze)
   - `native/crates/transfer/src/sftp/os/shared/known_hosts.rs:266-308` (`lock_store`, `append`, `rewrite`: `std::fs::create_dir_all(directory)` statt `ensure_private_dir`, `OpenOptions::new()` ohne `.mode(0o600)` unter Unix und `std::fs::rename(&staged, path)` ohne Parent-Directory-Sync)
5. **Realer Auslösepfad & Auswirkung**:
   1. **`@revoked`-Bypass**: In Unternehmens- oder Admin-Umgebungen mit großen `/etc/ssh/ssh_known_hosts` oder gewachsenen `~/.ssh/known_hosts` (> 1 MiB, etwa ~2.500 RSA-4096-/Kommentar-Zeilen oder angehängte Widerrufslisten am Dateiende, wo `ssh-keygen` neue Einträge standardmäßig anhängt) liest `read_limited` kommentarlos nur die ersten 1.048.576 Bytes. Jeder `@revoked`-Eintrag ab Byte 1.048.577 wird ignoriert (und die auf der 1-MiB-Kante zerschnittene Zeile möglicherweise fehlinterpretiert). War der später kompromittierte und in OpenSSH widerrufene Hostschlüssel zuvor in Smart Explorers `known_hosts_sftp.txt` gepinnt, gibt `verify_in` (`known_hosts.rs:54-56`) **`HostKeyVerdict::Trusted`** zurück — ein direkter Verstoß gegen `P3.2` (`"SSH-Hostschlüssel-Prüfung (@revoked vor Pin)"`) und den eigenen Kommentar Zeile 47 (`"never accepted, sshd(8)"`).
   2. **CPU-Freeze & Stack-Overflow in `wildcard`**: Enthält eine `known_hosts`-Zeile wiederholte `*`-Wildcards (z. B. `*a*a*a*a*a*a*a*b`) gegen einen nicht passenden Hostnamen, benötigt `wildcard` exponentielle Laufzeit $O(2^N)$ und friert den SFTP-Verbindungsaufbau ein; enthält eine bis 1 MiB lange Zeile ein langes Muster/Host-Token, führt die nicht-endrekursive Byte-für-Byte-Rekursion zum Prozessabsturz durch Stack-Overflow.
   3. **Rechte-Leak auf `known_hosts_sftp.txt`**: Im Gegensatz zu OpenSSH (speichert ungehashte Hostnamen in `known_hosts` mit `0600` in `~/.ssh` mit `0700`) und im Gegensatz zu `worker_log/os/linux_os.rs:7` (`mode(0o600)`) legt `known_hosts.rs` die Klartext-Host:Port-Liste `known_hosts_sftp.txt` sowie `.new` mit Standard-`umask` (typisch `0644`, weltweit lokal lesbar) an.
6. **Prüfung auf bestehende Absicherung**:
   Weder `openssh_verdict` noch `host_key.rs` begrenzen die Musterlänge oder ersetzen die Rekursion; `read_limited` gibt bei Erreichen von `MAX_KNOWN_HOSTS_BYTES` `Ok(Some(truncated))` ohne Warnung oder Zeilen-Streaming zurück. `docs/TODO.md` listet für SSH lediglich `LUECKEN-SSH-SNTRUP`, `LUECKEN-SSH-HOSTCA` und `LUECKEN-SSH-KEYORDER`, nicht aber `@revoked`-Truncation, `wildcard`-DoS oder Dateirechte von `known_hosts_sftp.txt`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - **Zeilenweises Streaming mit Zeilen- statt Datei-Abbruch**: OpenSSH-`known_hosts`-Dateien über `BufReader` zeilenweise mit gebundener Einzelzeilenlänge (z. B. max. 32 KiB pro Zeile; überlange Einzelzeilen verwerfen und bis `\n` überspringen) und großzügigem Gesamt-Sicherheitslimit (z. B. 64 MiB) lesen; wird selbst dieses Gesamtlimit überschritten, darf ein eigener Pin nicht blind ein mögliches späteres `@revoked` überstimmen, sondern ein klarer Fehlerhinweis auf die überdimensionierte `known_hosts`-Datei ausgegeben werden.
   - **Iterativer Linearzeit-`wildcard`-Matcher**: Die rekursive Funktion `wildcard` (`host_key.rs:177-187`) durch den klassischen iterativen Zwei-Zeiger-Backtracking-Algorithmus (merkt sich nur die letzte `*`-Position: garantierte Laufzeit $O(|P| \cdot |N|)$, $O(1)$ Stack-Bedarf, null Rekursion) mit Kollaps aufeinanderfolgender `*` ersetzen.
   - **Private Dateirechte**: `support_dirs::ensure_private_dir` bzw. `write_private_atomic` (oder einen dünnen OS-Adapter analog `worker_log/os/{linux_os,windows}.rs` mit `0600` + `O_NOFOLLOW`) für `known_hosts_sftp.txt` und `.new` verwenden.
   - **Null-Regressions-Nachweis (P1)**: Format und Pfad von `known_hosts_sftp.txt` (`P1.1`) sowie alle bestehenden OpenSSH-`known_hosts`-Dateien bleiben 100 % kompatibel; kein Nutzer muss bestehende Hostschlüssel neu bestätigen (`P1.2`).

---

### `R1-2-006` — SMB Server-Side-Copy öffnet Quelldatei ohne `FILE_OPEN_REPARSE_POINT` und `wire::query_all` akkumuliert Verzeichnislisten ohne Speicherbudget

1. **ID**: `R1-2-006`
2. **Parameter**: `P3.1` (Link-/Reparse-Schutz über alle Backends), `P3.5` (DoS- und Speicherbudgets bei SMB-Antworten)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/smb/core/server_copy.rs:102-105` (`fn source_request(tree: &Tree, rel: &str) -> CreateRequest`: übergibt lediglich `FILE_NON_DIRECTORY_FILE` **ohne** `CreateOptions::FILE_OPEN_REPARSE_POINT`)
   - Kontrastbelege im selben SMB-Modul: `smb/core/wire.rs:169` (`stat`), `smb/core/wire.rs:373` (`delete`), `smb/core/replace.rs:48` (`rename`) und `smb/core/batch_wire.rs:41` (`packet_create`) setzen sämtlich explizit `CreateOptions::FILE_OPEN_REPARSE_POINT`!
   - `native/crates/transfer/src/smb/core/wire.rs:233-285` (`async fn query_all`: `loop { ... entries.entries.extend(page.entries); entries.omitted.extend(page.omitted); }` samt `names: HashSet<String>` ohne Eintrags- oder Byte-Obergrenze)
5. **Realer Auslösepfad & Auswirkung**:
   1. **Verfolgen von SMB-Datei-Symlinks/Reparse-Points bei `server_copy_to_stage`**: Wird eine Datei auf demselben SMB-Share kopiert (`SmbBackend::server_copy_to_stage` → `copy_on_server`) und ist die Quelle (durch direkten Backend-Aufruf oder durch Ersetzung zwischen Listing und Kopierstart, TOCTOU) ein SMB/NTFS-Datei-Symlink oder umleitender Reparse-Point, folgt der SMB-Server beim Öffnen ohne `FILE_OPEN_REPARSE_POINT` dem Symlink-Ziel (auch außerhalb des autorisierten Share-Unterbaums, sofern serverseitig erlaubt) und kopiert dessen Inhalt per `FSCTL_SRV_COPYCHUNK` in die Stage-Datei, anstatt mit `STATUS_IO_REPARSE_TAG_NOT_HANDLED` bzw. einer Reparse-Attributprüfung abzulehnen.
   2. **Unbegrenztes Speicherwachstum in `wire::query_all`**: Ein fehlerhafter oder böswilliger SMB-Server (oder ein Verzeichnis mit Millionen Einträgen) kann unendlich viele eindeutige Dateinamen in `QUERY_DIRECTORY`-Seiten liefern; `query_all` akkumuliert sowohl `VfsListing` als auch ein zweites `HashSet<String>` (`names`) unbegrenzt im RAM bis zum Prozess-OOM.
6. **Prüfung auf bestehende Absicherung**:
   In `server_copy.rs:23-62` prüft der Code nach dem `Create` der Quelle lediglich `!source.file_attributes.is_directory()`, nicht aber `FILE_ATTRIBUTE_REPARSE_POINT`, und ohne `FILE_OPEN_REPARSE_POINT` löst der Server den Link bereits während des `SMB2 CREATE` vor Rückgabe der Attribute auf. In `wire::query_all` prüft `names.insert(...)` zwar auf Duplikate, begrenzt aber weder Seitenanzahl noch Gesamteinträge oder Textbytes. In `docs/TODO.md` ist keiner der beiden Punkte als offene Ausnahme vermerkt.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `smb/core/server_copy.rs:104` `FILE_NON_DIRECTORY_FILE | CreateOptions::FILE_OPEN_REPARSE_POINT` übergeben (oder auf Windows-Daten-Reparse-Points wie OneDrive/Cloud-Files analog der lokalen Reparse-Tag-Regel reagieren: sofern `SMB2 CREATE` mit `FILE_OPEN_REPARSE_POINT` ein umleitendes Link-Attribut zeigt, ablehnen; falls ein reiner Daten-Reparse-Point serverseitig kein `COPYCHUNK` auf dem Reparse-Handle unterstützt, gibt `copy_on_server` `Ok(None)` zurück bzw. fällt geordnet auf den bestehenden Stream-Pfad zurück).
   - In `smb/core/wire.rs:233-285` eine feste Obergrenze für gelistete Einträge und akkumulierte Namensbytes pro Verzeichnis (konsistent mit den bestehenden Listing-/Transfer-Budgets des Crates, z. B. mehrere Millionen Einträge / Speicherbudget aus `transfer::memory_budget()`) einziehen und bei Überschreitung einen klaren `io::ErrorKind::OutOfMemory`-/Budgetfehler statt eines Prozessabsturzes liefern.
   - **Null-Regressions-Nachweis (P1)**: Reguläre SMB-Dateien und Verzeichnisse verhalten sich identisch; `SMB2`-Wire-Kompatibilität und gespeicherte SMB-Verbindungen bleiben unberührt.

---

### `R1-2-007` — Bisync `EarlyLane` startet vor `protect_pending_spelled` und ignoriert `VfsListing.omitted` sowie herausgefilterte Einträge bei der Ziel-Schreibweisen-Auflösung

1. **ID**: `R1-2-007`
2. **Parameter**: `P4.1` (Crash-Konsistenz & Schutz offener Recovery-/Merge-Zustände), `P3.1` (Geschützte Auslassungen / Link-Schutz), `P5.3` (Case-Kollisionen zwischen Case-insensitiven und Case-sensitiven Seiten)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/orchestration_full.rs:49-66` (`EarlyLane::new(...)` und `read_pair_copying(...)` starten und schreiben sofort während des Scans auf die Zielseiten) **vor** Zeile `79-91` (`orchestration_plan::protect_pending_spelled(...)`)!
   - Kontrastbeleg im Inkrementallauf: `native/crates/transfer/src/bisync/os/shared/incremental.rs:86-90` deaktiviert den Schnellpfad ausdrücklich, sobald offene `PendingMerge`- oder `ReplacementIntent`-Einträge vorliegen (`!pending_paths(...).is_empty()`).
   - `native/crates/transfer/src/bisync/os/shared/early_copy.rs:254-278` (`EarlyLane::folder`: befüllt `Folder.names` und `Folder.colliding` ausschließlich aus `listed.files` und `listed.dirs`) und `early_copy.rs:318-349` (`target_of`: stuft einen Namen als `Lookup::Absent(target)` ein, sobald `!folder.names.contains(name.as_ref())`).
5. **Realer Auslösepfad & Auswirkung**:
   1. **Überschreiben/Kollision offener Recovery- und Merge-Pfade**: Liegt nach einem unterbrochenen Lauf oder ungelösten Merge ein `PendingMerge`- oder `ReplacementIntent`-Eintrag für einen Pfad vor, dessen Zieldatei gerade nicht unter ihrem Normalnamen sichtbar ist (z. B. während eines unterbrochenen reversiblen Austauschs oder bei abweichender Case-Schreibweise), startet `orchestration_full::scan_and_plan` die `EarlyLane`, **bevor** `protect_pending_spelled` (Zeile 79) diese Pfade sperrt. `EarlyLane` kopiert die Gegenseite bereits während des Scans in den gesperrten Pfad hinein.
   2. **Ignorieren geschützter Auslassungen (`omitted`) und herausgefilterter Ziel-Einträge bei `fold_case == true`**: Synchronisiert ein Paar eine Windows-/SMB-Seite mit einer Case-sensitiven Linux-/SFTP-/Agent-Seite (`fold_case == true`) und existiert auf der Linux-Zielseite bereits ein Symlink, Submount oder unlesbarer Eintrag `Bericht.txt` (`VfsListing.omitted`) — oder ein durch Filterregeln vom Sync ausgeschlossener Geschwistereintrag mit abweichender Groß-/Kleinschreibung — taucht `Bericht.txt` weder in `listed.files` noch in `listed.dirs` auf. `EarlyLane::folder` trägt `bericht.txt` daher nicht in `Folder.names` ein, `target_of` meldet für `bericht.txt` von der Gegenseite `Lookup::Absent("bericht.txt")`, und `EarlyLane` legt auf dem Case-sensitiven Linux-Ziel eine kollidierende Zieldatei `bericht.txt` neben dem geschützten Symlink `Bericht.txt` an (bzw. scheitert auf Case-insensitiven Zielen am vorhandenen Link, obwohl `AGENTS.md` vorschreibt, geschützte Auslassungen und ihre Gegenstücke unangetastet zu lassen).
6. **Prüfung auf bestehende Absicherung**:
   `EarlyLane::new` prüft zwar `!names.aliases.is_empty()` (`orchestration_full.rs:55`) und `held` (`entries_a > 0`, `entries_b > 0`), erhält aber weder die vorab ladbaren `pending_paths(state.lock, state.key)` noch die `omitted`- und ungefilterten Roh-Kindnamen jedes Verzeichnisses in `Listed`. `FS3` erlaubt frühes Kopieren nur für *echt abwesende, konfliktfreie* Pfade, nicht für offene Recovery-/Merge-Zustände oder geschützte Auslassungen.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Vor `EarlyLane::new` in `orchestration_full.rs:49` die Menge offener `pending_paths` aus Merge-Recovery und `replacement_journal` laden und `EarlyLane` deaktivieren (oder diese gefalteten Schlüssel in `EarlyLane` als gesperrt markieren), analog `incremental.rs:86-90`.
   - In der Snapshot-Listing-Übergabe an `EarlyLane::folder` (`early_copy.rs:254-267`) zusätzlich sämtliche Roh-Eintragsnamen aus `VfsListing.omitted` (Links, Mounts, Special-Files, Unreadable) sowie herausgefilterte Geschwisternamen in `Folder.names` (und `colliding`) aufnehmen, damit `target_of` für deren gefaltete Schlüssel niemals `Lookup::Absent` meldet.
   - **Null-Regressions-Nachweis (P1)**: Die `FS3`-Parallelkopie während des Scans bleibt für alle regulären neuen Dateien voll aktiv; Baselines, Journale und Job-Konfigurationen bleiben unverändert.

---

### `R1-2-008` — Bisync `version_restore::restore` verweigert die Wiederherstellung aller unter `cross_mounts = true` gesicherten Dateien in Submounts

1. **ID**: `R1-2-008`
2. **Parameter**: `P4.1` (Reversibilität & Wiederherstellbarkeit gesicherter Versionen), `P5.3` (Dateisystem- und Submount-Grenzfälle)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/version_save.rs:29` (`super::apply_boundary::guard(side.backend, side.root, rel, true)?;` — erlaubt beim Anlegen einer Versionssicherung ausdrücklich `cross_mounts = true`)
   - `native/crates/transfer/src/bisync/os/shared/version_restore.rs:49` (`super::apply_boundary::guard(side.backend, side.root, &entry.rel, false)?;` — erzwingt hartkodiert `cross_mounts = false`!)
   - `native/crates/transfer/src/bisync/os/shared/version_restore.rs:169-173` (`super::apply_transaction::copy(..., BisyncOptions { reversible: false, verify: true, ..Default::default() }, ...)` — `BisyncOptions::default()` setzt ebenfalls `cross_mounts: false`, sodass der zweite `apply_boundary::guard`-Aufruf innerhalb von `apply_transaction::copy` erneut mit `cross_mounts == false` läuft)
5. **Realer Auslösepfad & Auswirkung**:
   Ein Nutzer aktiviert für einen Sync-Job `cross_mounts = true` (`SyncJob::cross_mounts`, `syncjobs/core/types.rs:117`), synchronisiert ein Wurzelverzeichnis mit eingehängtem Unterlaufwerk/Submount (z. B. `/srv/projekt/daten_hdd/bericht.xlsx` oder ein Windows-Volume-Mountpoint), und Bisync legt beim Überschreiben oder Löschen erfolgreich eine Versionssicherung über `version_save::save` (`cross_mounts = true`) an. Will der Nutzer genau diese gesicherte Version später über `restore_version` wiederherstellen, bricht `version_restore::restore` in Zeile 49 (und nochmals in `apply_transaction::copy` über Zeile 172) deterministisch mit `protected synchronization entry: Mount` ab. Die angelegte Versionssicherung lässt sich an ihren Ursprungsort nicht zurückspielen.
6. **Prüfung auf bestehende Absicherung**:
   Weder `restore_version` (`bisync/mod.rs` / `versions.rs`) noch `version_restore::restore` lesen `cross_mounts` des zugehörigen `entry.job_id` aus `syncjobs` oder akzeptieren die Option; `false` ist an beiden Stellen fest einprogrammiert. Symlinks und Special-Files werden von `apply_boundary::guard` auch bei `cross_mounts = true` weiterhin strikt blockiert (`version_save.rs:29` nutzt genau deshalb `true`). In `docs/TODO.md` ist dieser Fehler nicht vermerkt.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `version_restore::restore` für Job-gebundene Versionen (`entry.job_id`) die `cross_mounts`-Einstellung des Jobs (bzw. analog zu `version_save::save:29`, das ein bereits im gültigen Paar-Manifest verankertes `entry.rel` zurückschreibt, `cross_mounts = true` unter Beibehaltung des vollen Symlink-/Junction-/Special-File-Schutzes von `apply_boundary::guard` oder einen optionalen Parameter in einer neuen Funktion `restore_version_with_options`, auf die `restore_version` delegiert) sowohl in Zeile 49 als auch in `BisyncOptions` Zeile 169–173 durchreichen.
   - **Null-Regressions-Nachweis (P1)**: Die bestehende Signatur von `restore_version`, alle bestehenden Versionsmanifeste (`VersionEntry`) und der Link-/Confinement-Schutz bleiben vollständig erhalten; Wiederherstellungen in Submounts funktionieren ohne neue Rückfragen sofort.

---

### `R1-2-009` — Vertauschte `(root, rel)`-Argumente in `bisync::apply_stage` hebeln Dateisystem-Größenlimits und Zielnamensprüfung im Spool-Pfad aus

1. **ID**: `R1-2-009`
2. **Parameter**: `P5.3` (`>4-GiB`-Dateien auf FAT32, Dateinamenslimits, Windows-Gerätenamen), `P3.5` (Ressourcen-Härtung: kein unnötiger GB-Upload vor Größenablehnung und kein pro Datei wachsender Limit-Cache)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/apply_stage.rs:256`:
     `super::apply_boundary::target(destination, destination_path, "data", Some(result.bytes))?;`
   - Signatur und Implementierung des aufgerufenen Guards in `native/crates/transfer/src/bisync/os/shared/apply_boundary.rs:58-77`:
     `pub(super) fn target(backend: &dyn Backend, root: &str, rel: &str, size: Option<u64>) -> io::Result<()>` — fragt `vfs::target_limits(backend, root)` ab (mit Cache nach `root` in `PathContext.limits`) und prüft die Pfadsegmente von `rel` auf `max_name`, `windows_names` und `size > max_file_size`!
   - Korrekter Vergleichsaufruf in derselben Datei `apply_stage.rs:49`:
     `super::apply_boundary::target(destination, destination_root, rel, Some(metadata.size))?;`
5. **Realer Auslösepfad & Auswirkung**:
   Im gespoolten Kopierpfad von `bisync::apply_stage::stage_body` (`apply_stage.rs:174-176, 239-256`, aktiv genau in den beiden Fällen `!authoritative` — also Cloud-/Google-Drive-Exportdateien mit vorab unbekannter Exportgröße `metadata.size == 0` — sowie `source.namespace_identity() == destination.namespace_identity()` bei fehlendem `concurrent_read_write()`) übergibt Zeile 256 den **noch gar nicht existierenden Zieldateipfad `destination_path`** als `root` und das **feste Literal `"data"`** als `rel`! Das hat drei konkrete Folgen:
   1. `vfs::target_limits(destination, destination_path)` fragt Dateisystem-Limits auf einem nicht existierenden Dateipfad statt auf `destination_root` ab und fällt bei `statfs`/`GetVolumeInformation`-Fehler auf `TargetLimits::default()` (`max_file_size: None`, `windows_names: false`, `max_name: None`) zurück. Eine während des Spoolens auf > 4 GiB gewachsene Quelldatei wird dadurch nicht vorab gegen das 4-GiB-FAT32-Limit abgewiesen, sondern komplett hochgeladen, bis der Upload erst nach 4 GiB mit I/O-Fehler abbricht.
   2. Die Namensprüfung (`max_name`, `windows_names`) prüft das harmlose Literal `"data"` (4 ASCII-Bytes) statt des echten relativen Pfads `rel`.
   3. Wird der Pfad über `PathContext` gecacht, erzeugt jeder einzelne Dateipfad `destination_path` einen eigenen Cache-Schlüssel statt eines einzigen Eintrags pro `destination_root`.
6. **Prüfung auf bestehende Absicherung**:
   Zeile 49 prüft zwar vor dem Spool-Start mit `(destination, destination_root, rel, Some(metadata.size))`; wächst die Quelldatei jedoch auf die reale gelesene Länge `result.bytes` (genau der Grund, warum Zeile 256 nach dem Spoolen mit `Some(result.bytes)` existiert!), läuft Zeile 256 wegen der falschen Parameter `(destination_path, "data")` ins Leere. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `native/crates/transfer/src/bisync/os/shared/apply_stage.rs:256` `destination_root` und `rel` durchreichen und `super::apply_boundary::target(destination, destination_root, rel, Some(result.bytes))?;` aufrufen.
   - **Null-Regressions-Nachweis (P1)**: Reine Korrektur falsch übergebener Argumente an eine interne Prüffunktion; gültige Dateien und sämtliche Bestandsdaten bleiben vollständig unberührt.

---

### `R1-2-010` — Bisync-Versionsbereinigung (`prune_after_run`) läuft trotz gesetztem `cancel` mit hartkodiertem `AtomicBool::new(false)` unter gehaltener `PairLock`

1. **ID**: `R1-2-010`
2. **Parameter**: `P4.3` (Zeitnahe Abbrechbarkeit langlaufender Operationen), `P4.2` (Lock- und Shutdown-Lebenszyklus)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/orchestration.rs:364-391` (`run_at_inner`: prüft `if !opts.dry_run && out.blocked.is_none()` **ohne** `!cancel.load(...)` und übergibt in Zeile 383 `&AtomicBool::new(false)` statt `cancel` an `super::versions::prune_after_run(...)`)
   - `native/crates/transfer/src/bisync/os/shared/version_ops.rs:89-113` (`erase`: muss auf Remote-Backends ohne `content_md5`, wie reinem SFTP ohne Exec, FTP oder WebDAV, die gesamte zu löschende Versionsdatei über das Netzwerk streamen und hashen, bevor sie gelöscht wird, und prüft dabei nur das übergebene `cancel`-Flag!)
   - Kontrastbeleg in `sync`: `native/crates/transfer/src/sync/os/shared/sync_run.rs:42-55` prüft `if cancel.load(Ordering::Acquire) { return Ok(()); }` und übergibt das echte `cancel` an `prune_after_run`.
5. **Realer Auslösepfad & Auswirkung**:
   Ein Nutzer (oder der Daemon-Shutdown während eines Hintergrund-Updates gemäß `P1.4` / App-Beendens) setzt `cancel = true`, um einen laufenden Bisync-Job auf einem langsamen Remote-Backend abzubrechen. Die Apply-Phase bricht zwar ab und kehrt zu `run_at_inner` zurück (`out.blocked` ist `None`), doch Zeile 367 startet daraufhin trotzdem `prune_after_run` auf beiden Seiten `A` und `B` mit einem frisch erzeugten `&AtomicBool::new(false)`. Müssen mehrere große alte Versionsdateien auf SFTP/FTP/WebDAV vor dem Löschen zur Signaturprüfung gelesen werden, hängt der Thread minutenlang unabbrechbar im Netzwerk-Download, hält währenddessen die exklusive `PairLock` fest und verzögert Nutzerabbruch, Folge-Läufe sowie den sauberen Hintergrund-Daemon-Handoff (`P1.4`).
6. **Prüfung auf bestehende Absicherung**:
   Es gibt keinen äußeren Thread-Kill; `prune_after_run` ist kooperativ über seinen `cancel: &AtomicBool`-Parameter abbrechbar, der in `orchestration.rs:383` jedoch durch `&AtomicBool::new(false)` totgelegt wurde. `versions.finish()` (Zeile 366) schließt lediglich das Manifest des aktuellen Laufs ab und sollte auch bei Abbruch laufen; `prune_after_run` hingegen ist reine Retention-Nacharbeit, die beim nächsten regulären Lauf automatisch nachgeholt wird. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `native/crates/transfer/src/bisync/os/shared/orchestration.rs:364-391` `versions.finish()` weiterhin ausführen, `prune_after_run` jedoch analog zu `sync_run.rs:42-55` nur starten, wenn `!cancel.load(Ordering::Acquire)` gilt, und das echte `cancel` statt `&AtomicBool::new(false)` übergeben.
   - **Null-Regressions-Nachweis (P1)**: Nicht abgebrochene Läufe bereinigen Versionen exakt wie bisher; bei Abbruch oder Update-Handoff (`P1.4`) gibt Bisync die `PairLock` sofort konsistent frei, und fällige alte Versionen werden beim nächsten regulären Lauf bereinigt.

---

### `R1-2-011` — Transfer-Job-Recovery (`unconfirmed_jobs`) bricht für sämtliche Jobs ab, sobald ein einziger gesperrter Tresor-Job im 14-Tage-Katalog liegt, und `reopen_job` prüft weder `record.id` noch die Tresor-Versiegelungsinvariante

1. **ID**: `R1-2-011`
2. **Parameter**: `P4.4` (Selbstheilung und Zustands-Wiederanlauf), `P3.2` (Geheimnisschutz versiegelter Tresor-Metadaten), `P5.2` (Isolierte Fehlerbehandlung statt Komplettausfall)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/transfer/os/shared/engine/job_store_catalog.rs:82-106` (`pub fn unconfirmed_jobs() -> io::Result<Vec<JobRecord>>`: iteriert über alle `<id>.json` im Job-Verzeichnis und bricht in Zeile 99 mit `?` sofort für den gesamten Aufruf ab: `let record: JobRecord = read_record(&path(id)?, RecordKind::Job, id, u64::MAX, false)?;`)
   - Kontrastbeleg in derselben Datei `job_store_catalog.rs:157-188` (`pub fn load_catalog() -> CatalogState`): fängt nicht entsiegelbare Tresor-Einträge (`sealed && context.is_none()`) und beschädigte Einzeldateien gezielt ab, trägt sie in `unavailable` ein und lädt alle übrigen Jobs normal weiter!
   - `native/crates/transfer/src/transfer/os/shared/engine/job_store_catalog.rs:108-118` (`pub fn reopen_job`: ruft `read_record(..., false)` auf und führt anschließend `record.bind(source, target)` aus, **ohne** `record.version == 1 && record.id == id` zu prüfen und **ohne** abzugleichen, dass ein Tresor-involvierender Job versiegelt gespeichert war).
5. **Realer Auslösepfad & Auswirkung**:
   Abgeschlossene Transfer-Jobs bleiben zur Historienanzeige bis zu 14 Tage (`COMPLETED_RETENTION`) im Katalogverzeichnis liegen; Jobs mit Tresor-Beteiligung werden versiegelt (`SE_SEALED_RECORD_V1`) abgelegt und können nur entsiegelt werden, solange der Tresor-Kontext entsperrt ist. Startet Smart Explorer nach einem Absturz oder Neustart (bei naturgemäß noch gesperrtem Tresor!) und prüft über `unconfirmed_jobs()` offene lokale/SFTP/SMB-Transfer-Jobs zur Recovery, trifft die Schleife in `job_store_catalog.rs:99` auf **irgendeinen** (selbst einen längst abgeschlossenen!) versiegelten Tresor-Job aus den letzten 14 Tagen, `read_record` liefert `Err`, und das `?` bricht `unconfirmed_jobs()` komplett mit `Err` ab — **sämtliche unbestätigten Nicht-Tresor-Jobs werden dadurch von der Selbstheilung/Recovery ausgeschlossen**. Zudem akzeptiert `reopen_job` eine vertauschte oder im Klartext untergeschobene `<id>.json`-Datei ohne Abgleich von `record.id == id` und `record.version == 1`.
6. **Prüfung auf bestehende Absicherung**:
   Der Dateiname `<id>.json` trägt kein Flag für `complete` oder `sealed`; `unconfirmed_jobs()` muss jede Datei über `read_record` öffnen. Dass `load_catalog()` genau diesen Fall in den Zeilen 157–188 explizit abfängt, während `unconfirmed_jobs()` in derselben Datei Zeile 99 mit `?` abbricht, belegt das Versäumnis unmittelbar. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `unconfirmed_jobs()` (`job_store_catalog.rs:99`) nicht entsiegelbare versiegelte Einträge (bei aktuell fehlendem/gesperrtem Tresor-Seal-Kontext) überspringen, statt die gesamte Katalogschleife abzubrechen, sodass alle zugänglichen offenen Jobs sofort wiederanlaufen und versiegelte offene Tresor-Jobs nach dem nächsten Entsperren des Tresors erfasst werden; außerdem eine vernünftige Größenobergrenze (wie `MAX_JOB_RECORD_BYTES` statt `u64::MAX`) übergeben.
   - In `reopen_job` (`job_store_catalog.rs:108-118`) `record.version == 1 && record.id == id` validieren (analog Zeile 100) und bei Tresor-Endpunkten prüfen, dass der geladene Datensatz versiegelt war, sofern ein Seal-Kontext aktiv ist.
   - **Null-Regressions-Nachweis (P1)**: Das JSON- und `SE_SEALED_RECORD_V1`-Bestandsformat aller bestehenden `transfer-jobs` bleibt bitgenau kompatibel; keine neuen Nutzerabfragen.

---

### `R1-2-012` — Fehlender `busy_timeout` auf der geteilten `sync_state.sqlite` sowie sofortiger `WouldBlock`-Abbruch unabhängiger Sync-Paare am globalen `nested-mount-memory`-Lock

1. **ID**: `R1-2-012`
2. **Parameter**: `P4.2` (Concurrency-, Lock- und Datenbank-Nebenläufigkeit), `P5.2` (Vermeidung vermeidbarer Transaktionsfehler im regulären Parallelbetrieb)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/state_store.rs:22-42` (`SyncStateStore::open_at` + `init`: öffnet die von allen Sync-Paaren geteilte `<sync_data_dir>/sync_state.sqlite` über `rusqlite::Connection::open(path)` und setzt `PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;`, setzt jedoch **weder `conn.busy_timeout(...)` noch `PRAGMA busy_timeout`**; `rusqlite`/`libsqlite3` nutzt damit `busy_timeout = 0 ms`!)
   - `native/crates/transfer/src/bisync/os/shared/snapshot_mounts.rs:75` (`let _lock = super::pair_lock::PairLock::acquire(&token("nested-mount-memory/v1"))?;`: `PairLock::acquire` ist ein **nicht-blockierendes** `try_lock`, das bei belegtem Lock sofort mit `WouldBlock` fehlschlägt!)
5. **Realer Auslösepfad & Auswirkung**:
   Der Hintergrund-Daemon oder mehrere `se sync`-Prozesse führen zwei völlig unabhängige Sync-Jobs `Job 1` (`Paar A`) und `Job 2` (`Paar B`) parallel aus (zulässig und vorgesehen, da `PairLock` paarweise pro `pair_lock_id` sperrt):
   1. **`SQLITE_BUSY` auf `sync_state.sqlite`**: Selbst im WAL-Modus erlaubt SQLite zu jedem Zeitpunkt **nur einen einzigen aktiven Writer** auf der Datenbankdatei. Commitieren `Job 1` und `Job 2` gleichzeitig ihren inkrementellen Index oder `save_pair`/`save_items` in derselben `sync_state.sqlite`, scheitert der zweite Prozess/Thread nach **0 Millisekunden** sofort mit `DatabaseBusy` (`SQLITE_BUSY`), statt wenige Millisekunden auf das Ende der kurzen Nachbar-Transaktion zu warten.
   2. **`WouldBlock` am globalen `nested-mount-memory/v1`-Lock**: Entdecken zwei unabhängige Jobs gleichzeitig einen Submount unter ihren jeweiligen Wurzeln, greifen beide nach demselben prozessweiten Lock-Token `"nested-mount-memory/v1"` (`snapshot_mounts.rs:75`). Weil `PairLock::acquire` nicht wartet (es ist für langlaufende Paar-Exklusivität gebaut, nicht für 1-Millisekunden-Dateischreibzugriffe!), bricht einer der beiden unabhängigen Sync-Läufe mit einem `Sync-Sperre`-/`WouldBlock`-Fehler ab.
6. **Prüfung auf bestehende Absicherung**:
   `PairLock` schützt jeweils nur *dasselbe* Paar (`pair_lock_id`); verschiedene Paare laufen ungesperrt gegeneinander auf derselben `sync_state.sqlite` und derselben `nested-mount-memory`-Datei. Zum Vergleich nutzt `worker_log/mod.rs:20-23` genau für kurze globale Dateizugriffe `syncjobs::RuntimeFileLock::acquire(..., Duration::from_millis(500))` mit Wartezeit, während `snapshot_mounts.rs:75` das sofort scheiternde `PairLock::acquire` missbraucht. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `SyncStateStore::open_at` (`state_store.rs:26-29`) direkt nach `Connection::open` `conn.busy_timeout(std::time::Duration::from_secs(5))?` konfigurieren.
   - In `snapshot_mounts.rs:75` anstelle des nicht-blockierenden `PairLock::acquire` einen kurz wartenden `syncjobs::RuntimeFileLock::acquire(&lock_path, Duration::from_secs(2))` verwenden.
   - **Null-Regressions-Nachweis (P1)**: Datenbankschema (`sync_state.sqlite`) und JSON-Format des `nested-mount-memory` bleiben zu 100 % unverändert; parallele Sync-Jobs laufen stabil ohne spuriöse Lock-Abbrüche durch.

---

### `R1-2-013` — Linux/Android `watch`: Ein einzelnes unlesbares Unterverzeichnis (z. B. `lost+found` auf ext4) legt die gesamte `inotify`-Wurzelüberwachung mit `Unavailable(AccessDenied)` lahm

1. **ID**: `R1-2-013`
2. **Parameter**: `P5.3` (Rechte-Grenzfälle, geschützte Auslassungen / unlesbare Unterordner unter einer überwachten Wurzel)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/watch/os/linux_os/inotify_tree.rs:254-269` (`Tree::walk`):
     ```rust
     while let Some((dir, rel)) = stack.pop() {
         let is_root = rel.is_empty();
         match self.add_dir(id, &dir, &rel) {
             Ok(()) => {}
             Err(AddError::Limit) => return Err(WalkError::Limit),
             Err(AddError::Other(reason)) if is_root => return Err(WalkError::Root(reason)),
             // A directory that vanished or cannot be read is skipped; the
             // sync walk reports it as an omission.
             Err(AddError::Other(UnavailableReason::RootMissing)) => continue,
             Err(AddError::Other(reason)) => return Err(WalkError::Root(reason)),
         }
         let entries = match std::fs::read_dir(&dir) {
             Ok(entries) => entries,
             Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
             Err(error) => return Err(WalkError::Root(reason_of(&error))),
         };
     ```
   - `inotify_tree.rs:192-194, 197-218` (`arm` → `fail(id, reason)` → `self.disarm(id)` entfernt sämtliche bereits registrierten `wd`-Watches der Wurzel und versetzt die gesamte Wurzel in `Unavailable(AccessDenied)` mit 60 s → 3600 s Backoff).
5. **Realer Auslösepfad & Auswirkung**:
   Jedes frisch formatierte ext4-Dateisystem unter Linux (externe USB-Festplatte `/media/<user>/<platte>`, eingehängte Datenpartition `/mnt/data` oder eigene `/home`-Partition) besitzt im Wurzelverzeichnis den Systemordner `lost+found` mit Eigentümer `root:root` und Modus `0700` (gleiches gilt für jeden geteilten Projektordner mit einem fremden `0700`-Unterordner). Richtet ein regulärer Linux-Nutzer auf einer solchen Wurzel einen Echtzeit-Sync-Job oder einen Share-Export mit Dateiüberwachung ein, betritt `Tree::walk` nach der Wurzel (`is_root == true`) das Kindverzeichnis `lost+found` (`is_root == false`). Im Linux-Kernel prüft `inotify_add_watch` (`inotify_find_inode`) `inode_permission(inode, MAY_READ)` und liefert `EACCES` (`UnavailableReason::AccessDenied`). Obwohl der Kommentar in Zeile 260–261 wörtlich festhält `"A directory that vanished or cannot be read is skipped; the sync walk reports it as an omission"`, fängt Zeile 262 nur `RootMissing` (und Zeile 267 nur `NotFound`) mit `continue` ab! Zeile 263 bzw. 268 gibt `Err(WalkError::Root(UnavailableReason::AccessDenied))` zurück, `self.fail` räumt alle Watches ab, und **die gesamte Echtzeit-`inotify`-Überwachung fällt auf jedem ext4-Mountpoint dauerhaft aus**.
6. **Prüfung auf bestehende Absicherung**:
   Der Sync-Walker selbst behandelt unlesbare Unterordner korrekt als `OmissionReason::Unreadable`; nur `inotify_tree::walk` vergisst `UnavailableReason::AccessDenied` / `ErrorKind::PermissionDenied` bei `!is_root`. In `inotify_tree.rs:270-289` prüft die Elternschleife lediglich `entry.metadata()` (`lstat` auf dem Elternordner, was für `lost+found` trotz `0700` erfolgreich `is_dir() == true` liefert!), sodass `lost+found` garantiert auf `stack` gepusht wird. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `native/crates/transfer/src/watch/os/linux_os/inotify_tree.rs:262-269` für Nicht-Wurzelverzeichnisse (`!is_root`, da `is_root` bereits in Zeile 259 vorab behandelt ist) neben `UnavailableReason::RootMissing` auch `UnavailableReason::AccessDenied` in `add_dir` sowie `io::ErrorKind::PermissionDenied` (und `ENOTDIR`, falls ein Unterordner während des Walks durch eine Datei ersetzt wurde) in `std::fs::read_dir` mit `continue` überspringen — exakt wie es der Kommentar in Zeile 260–261 vorsieht. Ist die Wurzel *selbst* (`is_root == true`) unlesbar, greifen weiterhin Zeile 164 und Zeile 259 mit `Unavailable(AccessDenied)`.
   - **Null-Regressions-Nachweis (P1)**: Öffentliche `watch`-API, Event-Typen und bestehende Sync-/Share-Konfigurationen bleiben unverändert; Echtzeit-Überwachung funktioniert auf ext4-Laufwerkswurzeln und Verzeichnisbäumen mit einzelnen gesperrten Unterordnern sofort out-of-the-box.

---

### `R1-2-014` — Defektes IPv6-URL-Parsing in `sftp://`, fehlende IPv6-Klammerung in `SmbBackend::namespace_identity` und Case-sensitiver SMB-Share-Vergleich

1. **ID**: `R1-2-014`
2. **Parameter**: `P5.3` (Netzwerk- und Pfad-Grenzfälle: IPv6-Adressen und SMB-Share-Namensauflösung)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - **SFTP IPv6-Parser**: `native/crates/transfer/src/sftp/core/url.rs:44-55` (`SftpUrl::parse`: zerlegt `hostport` naiv mit `hostport.rfind(':')` ohne Behandlung von `[ipv6]` und `[ipv6]:port`, im direkten Kontrast zu `native/crates/transfer/src/smb/core/url.rs:55-86`, das `[ipv6]` korrekt parst!)
   - **SFTP Host-Key-Prompt-Parser bei IPv6 mit Standardport 22**: `native/crates/transfer/src/sftp/core/host_key_handler.rs:58-77` (`UnknownHostKey::parse`: sucht in `[SE_HOSTKEY host=... port=...]` das Ende per `rest.find(']')`; enthält `host` eine IPv6-Adresse in eckigen Klammern oder ungekapselt, zerbricht das Tag-Parsing, sobald `]` im Host steht)
   - **SMB IPv6-Namespace**: `native/crates/transfer/src/smb/core/backend.rs:62-63` (`let namespace = format!("smb://{}@{}:{}", config.user, config.host, config.port);` — `config.host` ist nach `SmbUrl::parse` eine nackte IPv6-Adresse ohne Klammern wie `fe80::1`, während `smb/core/session.rs:180` eigens `server_addr(&self.config.host, self.config.port)` mit `[host]:port` nutzt!)
   - **SMB Share-Name Case-Sensitivity**: `native/crates/transfer/src/smb/core/backend.rs:131` (`copy_on_server`: `if source.share != target.share`) und `native/crates/transfer/src/smb/core/session.rs:167, 183` (`trees: HashMap<String, Arc<Tree>>` mit Case-sensitivem Schlüssel `share`) — im direkten Widerspruch zu `native/crates/transfer/src/smb/core/url.rs:143` (`rename_paths`: `!source.share.eq_ignore_ascii_case(&destination.share)`).
5. **Realer Auslösepfad & Auswirkung**:
   1. **SFTP über IPv6 unbenutzbar**:
      - `sftp://user@[2001:db8::1]/ordner` (Standardport 22): `hostport` ist `"[2001:db8::1]"`, `rfind(':')` trifft den letzten Doppelpunkt **innerhalb der IPv6-Adresse**, versucht `"1]"` als `u16`-Port zu parsen und bricht mit `"ungültiger SFTP-Port"` ab!
      - `sftp://user@[2001:db8::1]:2222/ordner`: `rfind(':')` setzt `host = "[2001:db8::1]"` **inklusive Klammern**. Daraufhin übergibt `SftpSession` `("[2001:db8::1]", 2222)` an `russh`/`TcpStream::connect` (was einen nackten Hostnamen ohne Klammern erwartet), `openssh_host_name` (`known_hosts.rs`) erzeugt doppelt geklammertes `"[[2001:db8::1]]:2222"` (kein Treffer in `~/.ssh/known_hosts`), und `UnknownHostKey` formatiert `[SE_HOSTKEY host=[2001:db8::1]:2222 ...]`, woran `UnknownHostKey::parse` (`rest.find(']')`) am ersten `]` der IPv6-Adresse scheitert!
   2. **SMB IPv6-URL & Share-Case**: `SmbBackend::connect` erzeugt für IPv6-Hosts `self.url = "smb://user@2001:db8::1:445/Share"`, eine syntaktisch ungültige URL, die `SmbUrl::parse` selbst ablehnt (`"IPv6-Host in smb:// steht in eckigen Klammern"`). Weicht bei SMB-Pfaden die Groß-/Kleinschreibung des Freigabenamens ab (`/Docs/a` vs. `/docs/b`), öffnet `SmbSession::tree` unnötig eine zweite `SMB2 TREE_CONNECT`-Verbindung zur selben Freigabe, und `copy_on_server` verweigert Server-Side-Copy (`FSCTL_SRV_COPYCHUNK`), obwohl `rename_paths` dieselben Pfade als gleiche Freigabe behandelt.
6. **Prüfung auf bestehende Absicherung**:
   `SftpUrl::parse` ist der zentrale Parser für alle `sftp://`-Endpunkte (CLI, MCP, Sync-Jobs, Explorer-Adressleiste). Weder vor- noch nachgelagerte Schichten entfernen Klammern oder reparieren das Port-Splitting. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `sftp/core/url.rs:44-55` dieselbe RFC-3986-konforme `[ipv6]`/`[ipv6]:port`-Entklammerung wie in `smb/core/url.rs:55-86` verwenden (sodass `SftpUrl.host` den nackten IPv6-String ohne `[` und `]` hält, während `openssh_host_name` für Port != 22 wie vorgesehen `[{host}]:{port}` bildet, für Port == 22 bei IPv6 `host` unverändert ohne äußere Klammern in `known_hosts` nachschlägt und `UnknownHostKey` nicht durch innere `]` gesprengt wird).
   - In `smb/core/backend.rs:62` `server_addr(&config.host, config.port)` für `namespace` nutzen (`smb://user@[2001:db8::1]:445`).
   - In `smb/core/backend.rs:131` `source.share.eq_ignore_ascii_case(&target.share)` verwenden und den Schlüssel von `Generation.trees` in `smb/core/session.rs:167, 183` per `share.to_ascii_lowercase()` normalisieren.
   - **Null-Regressions-Nachweis (P1)**: Alle bestehenden IPv4- und Hostnamen-URLs (`sftp://` und `smb://`) erzeugen bitgenau dieselben `host`-, `port`- und `namespace`-Werte wie bisher (sodass bestehende Sync-`state_identity`-Schlüssel für IPv4/DNS unverändert bleiben!).

---

### `R1-2-015` — `ZipBackend`: Normalisierte Archivpfade scheitern in `open_read` mit `FileNotFound`, ein einzelner verschlüsselter Eintrag blockiert `ZipBackend::open`, und Archiv-Symlinks erscheinen als reguläre Dateien

1. **ID**: `R1-2-015`
2. **Parameter**: `P5.3` (Archivpfad-Varianten `\`, `./`, `//`, verschlüsselte Einzeleinträge, Symlinks), `P3.1` (Konsistente Link-Behandlung zwischen Archiv-Browsing und Entpacken)
3. **Schweregrad**: `K1 (Hoch)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/zipfs/os/shared/zipfs.rs:132-145` (`ZipBackend::open`: ruft für jeden Eintrag `ar.by_index(i).map_err(zip_err)?` statt `by_index_raw(i)` auf, normalisiert den Pfad über `enclosed_name(&e)` + `archive_key(...)` zu `raw` und registriert ihn in `dirs`, speichert jedoch **keine Zuordnung `raw -> i`**!)
   - `native/crates/transfer/src/zipfs/os/shared/zipfs.rs:222-226` (`ZipBackend::open_read`: schlägt den normalisierten Schlüssel `name` über `self.archive.index_for_name(&name)` nach, welches in der `zip`-Crate ausschließlich exakt den **unveränderten Roh-Eintragsnamen** des ZIP-Headers vergleicht!)
   - `native/crates/transfer/src/zipfs/os/shared/zipfs.rs:85-98, 144` (`add_child`: setzt `is_symlink: false` hartkodiert und prüft `e.is_symlink()` in `ZipBackend::open` überhaupt nicht).
5. **Realer Auslösepfad & Auswirkung**:
   1. **`list_dir`/`stat` zeigt Dateien an, `open_read` meldet `FileNotFound`**: Viele reale ZIP-Archive (ältere Windows-Packer mit Backslash-Trennern `"ordner\\datei.txt"`, CLI-Archive mit führendem `"./datei.txt"` oder doppelten Schrägstrichen `"ordner//datei.txt"`, oder Archive mit duplizierten Einträgen, bei denen das letzte Update im Archiv gewinnen soll) werden in `ZipBackend::open` durch `enclosed_name` + `archive_key` zu `"ordner/datei.txt"` bzw. `"datei.txt"` normalisiert und im Explorer normal aufgelistet. Klickt der Nutzer die Datei zum Öffnen, Kopieren oder Prüfen an, ruft `open_read` `self.archive.index_for_name("ordner/datei.txt")` auf — kein Rohname im ZIP-Header heißt exakt so, und das Öffnen scheitert mit `FileNotFound`!
   2. **Komplettblockade & $O(N)$ Random-Seeks beim Öffnen großer/teilverschlüsselter Archive**: Weil `ZipBackend::open` in Zeile 133 `ar.by_index(i)?` statt `ar.by_index_raw(i)` aufruft, sucht es bereits beim bloßen Öffnen des Ordners jeden einzelnen Local-File-Header auf der Platte auf und bricht das Öffnen des **gesamten** Archivs mit Fehler ab, sobald auch nur ein einziger Eintrag im Archiv passwortgeschützt ist (während `extract_all_controlled` in `extract.rs:75, 89` `by_index_raw` nutzt und alle unverschlüsselten Dateien problemlos verarbeitet).
   3. **Archiv-Symlinks werden beim Kopieren aus geöffneten ZIPs als reguläre Dateien mit Zielpfad-Text ausgegeben**: Während `extract_all` und `extract_all_controlled` Symlink-Einträge im ZIP explizit überspringen (`"Links werden nicht entpackt"`), markiert `ZipBackend` sie mit `is_symlink: false` als normale Dateien. Kopiert der Nutzer einen Ordner aus einem im Explorer geöffneten `.zip` per Transfer-Engine (`walk.rs` prüft `meta.is_symlink`), wird die geschützte Link-Auslassung umgangen und stattdessen eine reguläre Datei mit dem Pfadtext des Linkziels angelegt.
6. **Prüfung auf bestehende Absicherung**:
   Kein Caller übersetzt VFS-Pfade zurück in rohe ZIP-Header-Schreibweisen (die ohnehin nicht eindeutig rekonstruierbar sind). Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `ZipBackend` eine `files: HashMap<String, usize>` führen, die während `ZipBackend::open` (über `ar.by_index_raw(i)` ohne Local-Header-Seek und ohne Abbruch an einzelnen verschlüsselten Einträgen!) den kanonischen `raw`-Schlüssel auf den jeweiligen Archiv-Index `i` abbildet (bei Duplikaten im Archiv aktualisiert der spätere Eintrag sowohl `files` als auch `VfsMeta` in `dirs`, konsistent zur Entpack-Reihenfolge).
   - In `ZipBackend::open` für `e.is_symlink()` `VfsMeta.is_symlink = true` setzen, sodass Explorer, Sync und Transfer-Engine Symlink-Einträge im geöffneten ZIP genauso als geschützte Link-Auslassung erkennen wie auf jedem VFS-Backend, und `open_read` auf einem Symlink-Eintrag ablehnen.
   - In `ZipBackend::open_read` den Index direkt aus `self.files.get(&name)` statt `self.archive.index_for_name(&name)` beziehen.
   - **Null-Regressions-Nachweis (P1)**: Alle Standard-ZIPs funktionieren identisch (und öffnen bei großen Archiven um Größenordnungen schneller); Archive mit `\`, `./` oder einzelnen verschlüsselten Einträgen werden erstmals zuverlässig lesbar.

---

### `R1-2-016` — `bisync::folder_key_file`: UTF-8-Zerschneidung in `put_str` verwirft beim Folgelauf den gesamten `FolderCache`, `load` liest ohne Größen-/Symlink-Limit und `save` schreibt ohne `0600`/`create_new`

1. **ID**: `R1-2-016`
2. **Parameter**: `P3.5` (Größenlimits beim Dateilesen), `P4.1` (Atomares & verlustfreies Persistieren), `P5.3` (Unicode-/Multibyte-UTF-8-Grenzfälle), `P3.2` (Vertraulichkeit lokaler Dateibaum-Inventare)
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/bisync/os/shared/folder_key_file.rs:153-157` (`put_str`: `let text = &text.as_bytes()[..text.len().min(MAX_TEXT as usize)];` schneidet auf roher Byte-Position `MAX_TEXT` ohne `is_char_boundary`-Prüfung ab) in Kombination mit `folder_key_file.rs:145-151` (`read_str`: `String::from_utf8(...)` schlägt bei angeschnittenem UTF-8-Codepoint fehl) und `folder_key_file.rs:32-37` (`load`: `parse(&bytes).unwrap_or_default()` verwirft bei *einem* ungültigen String die gesamte `.sefk`-Datei!)
   - `native/crates/transfer/src/bisync/os/shared/folder_key_file.rs:32-35` (`std::fs::read(path)` ohne Dateigrößenlimit und ohne Regular-File-/No-Follow-Prüfung)
   - `native/crates/transfer/src/bisync/os/shared/folder_key_file.rs:220-237` (`save`: `std::fs::create_dir_all(parent)` ohne `0700` und `std::fs::File::create(&staged)` ohne `create_new(true)`, ohne `O_NOFOLLOW` und ohne `0600`-Dateirechte, obwohl die `.sefk`-Datei Dateinamen, Größen, Zeitstempel, Digests und Fehlertexte des gesamten synchronisierten Baums enthält).
5. **Realer Auslösepfad & Auswirkung**:
   Tritt in einem synchronisierten Baum ein langer `Omitted`- oder `Failed`-Detailtext (`Part::Omitted { detail, .. }` / `Part::Failed { detail, .. }`, z. B. ein langer Pfad-Fehlertext mit deutschen Umlauten `'ä'`/`'ö'`/`'ü'` oder typografischen Zeichen `'„'`/`'“'`/`'—'`) auf, der exakt an der Bytegrenze `MAX_TEXT` ein Multibyte-UTF-8-Zeichen schneidet, schreibt `save` ohne Fehlermeldung ungültiges UTF-8 in `<side>.sefk`. Beim nächsten Sync-Lauf schlägt `String::from_utf8` in `read_str` fehl, `load` liefert stillschweigend `FolderCache::default()`, und die gesamte inkrementelle Folder-Key-Beschleunigung dieser Seite geht bei jedem Lauf erneut verloren. Zudem kann eine beschädigte oder per lokalem Symlink unterschobene `.sefk`-Datei über `std::fs::read` beliebig viel Speicher allozieren, und unter Standard-`umask` (`022`) sind alle gecachten Dateinamen und Hashes in `folder-keys/*.sefk` für lokale Mitbenutzer lesbar.
6. **Prüfung auf bestehende Absicherung**:
   Weder die Aufrufer von `put_str` (Zeilen 181, 187, 199, 201, 206, 212) noch `save`/`load` nutzen `is_char_boundary` oder `support_dirs::{write_private_atomic, ensure_private_dir}` (anders als `worker_log/mod.rs:50-52` und `snapshot_mounts.rs:83`). Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `put_str` (`folder_key_file.rs:153-157`) vor dem Slicing `let mut end = text.len().min(MAX_TEXT as usize); while !text.is_char_boundary(end) { end -= 1; }` ausführen.
   - In `load` die Datei handle-basiert als reguläre Datei ohne Link-Verfolgung öffnen und per `.take(MAX_SEFK_BYTES)` begrenzen; in `save` `support_dirs::write_private_atomic(path, &encode(cache))` verwenden.
   - **Null-Regressions-Nachweis (P1)**: Das Binärformat (`MAGIC`, Feldtypen und Längenpräfixe) gültiger `.sefk`-Dateien bleibt 100 % identisch; bestehende gültige `.sefk`-Dateien werden nahtlos weitergelesen.

---

### `R1-2-017` — Ungeprüfter lokaler Temp-Speicherplatz und Fehlklassifikation lokaler Spool-Fehler als Remote-Zielfehler in `remote_copy::bridge` sowie ungezeroizte Passwörter in `SftpConfig`/`SmbConfig`

1. **ID**: `R1-2-017`
2. **Parameter**: `P4.3` (Ressourcen-Budgets), `P5.2` (Präzise Fehlerklassifikation ohne irreführende Ursache), `P3.2` (Geheimnisschutz im Prozessspeicher)
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/transfer/os/shared/engine/remote_copy.rs:251-252` (`tempfile::tempfile_in(crate::support_dirs::temp_dir()).map_err(OpError::target)?`) und `remote_copy.rs:274` (`spool.write_all(&buffer[..read]).map_err(OpError::target)?`) sowie `remote_copy.rs:280` (`spool.seek(...).map_err(OpError::target)?`), jeweils ohne vorheriges `local_stage::ensure_local_space`!
   - Auswirkung der Fehlklassifikation in `native/crates/transfer/src/transfer/os/shared/engine/worker.rs:289-297`: Ein `OpError` mit `Site::Target` und `io::ErrorKind::StorageFull` bricht den gesamten Transfer-Job sofort als permanenten Zielfehler (`"Das Ziel nimmt keine Dateien mehr an"`) ab.
   - `native/crates/transfer/src/sftp/core/config.rs:5-18` (`pub enum SftpAuth { Password(String), KeyFile { passphrase: Option<String>, .. }, .. }`, `#[derive(Clone, Debug)]` ohne `Zeroizing<String>` und mit Klartext-Ausgabe in `Debug`!)
   - `native/crates/transfer/src/smb/core/session.rs:38-45` (`pub struct SmbConfig { pub password: String, .. }` ohne `Zeroizing<String>` und ohne eigenes `Debug`, bzw. lebenslang in `SmbSession.config` im Heap gehalten).
5. **Realer Auslösepfad & Auswirkung**:
   1. **Lokale Temp-Partition läuft voll + irreführender Job-Abbruch**: Kopiert ein Nutzer eine 20-GiB-Datei zwischen zwei Remote-Pfaden einer nicht gleichzeitig les-/schreibfähigen Verbindung (`remote_copy::bridge`, z. B. FTP/einzelner Stream), während `/tmp` (unter Linux oft eine kleine `tmpfs`-RAM-Disk von 2–8 GiB!) weniger Platz hat als das 2-TiB-freie Remote-Ziel, prüft `bridge` (anders als `local_stage` bei Downloads/Edits) vorab keinen freien Temp-Speicherplatz, füllt `/tmp` bis `ENOSPC` (`ErrorKind::StorageFull`) und verpackt diesen **lokalen** Spool-Fehler in `OpError::target(error)`! Der Worker interpretiert `Site::Target + StorageFull` als **volles Remote-Ziel** und bricht den gesamten Transfer-Job mit einer sachlich falschen Fehlermeldung über das Zielsystem ab.
   2. **Klartext-Passwörter im Heap und in `Debug` von `SftpAuth`**: `SftpAuth` leitet `#[derive(Debug)]` direkt auf `Password(String)` und `passphrase: Option<String>` ab (jedes `{:?}` auf `SftpConfig`/`SftpAuth` gibt das Passwort im Klartext aus!), und sowohl `SftpConfig` als auch `SmbConfig` lassen Passwörter nach Verbindungsende ungezeroizt im Heap zurück (`zeroize` ist in `native/crates/transfer/Cargo.toml` als Workspace-Abhängigkeit ohnehin verfügbar bzw. im Workspace vorhanden).
6. **Prüfung auf bestehende Absicherung**:
   `remote_copy.rs` ruft `local_stage::ensure_local_space` an keiner Stelle auf; `OpError` unterscheidet nicht zwischen lokalem Zwischenspeicher und tatsächlichem `pair.target`. `SftpConfig` hat in `config.rs:4, 11` wörtlich `#[derive(Clone, Debug)]` ohne manuelle Redaktion. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In `remote_copy::bridge` vor dem Anlegen/Beschreiben der Spool-Datei `local_stage::ensure_local_space(&crate::support_dirs::temp_dir(), expected.or(Some(file.size)))` prüfen und lokale Spool-Fehler (`tempfile_in`, `spool.write_all`, `spool.seek`) mit einer klaren Kontextmeldung `"Lokaler Zwischenspeicher (Temp): ..."` versehen (und nicht als `StorageFull` des Remote-Ziels fehlmelden).
   - Für `SftpAuth` (`sftp/core/config.rs`) und `SmbConfig` (`smb/core/session.rs`) eine manuelle `fmt::Debug`-Implementierung mit `"[REDACTED]"` für `Password`, `passphrase` und `password` hinterlegen sowie die Geheimnisfelder beim `Drop` über `zeroize::Zeroize` nullen.
   - **Null-Regressions-Nachweis (P1)**: Öffentliche Konstruktoren/Felder können kompatibel bleiben (`Zeroize` in `Drop` von `SftpAuth` und `SmbConfig` erfordert nicht einmal eine Typänderung der `pub`-Felder in höheren Crates!); keine Konfigurations- oder Protokolländerung.

---

### `R1-2-018` — Unix-`flock`-Lockfile-Unlink-Rennen in `remove_job_state` und `job_store_catalog::remove_lock_file`, TOCTOU vor `setup_guard` in `syncjobs::remove` sowie ungehärtetes `agent::remove_from_sftp`

1. **ID**: `R1-2-018`
2. **Parameter**: `P4.2` (Lock- und Prozess-Synchronisation ohne Race Conditions), `P5.2` (Saubere Unterscheidung zwischen `NotFound` und echten Verbindungs-/Rechtefehlern)
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - `native/crates/transfer/src/syncjobs/os/shared/persistence.rs:306-341` (`pub fn remove(id: &str)`: liest und prüft den Job-Zustand in den Zeilen 308–317 **vor** dem Erwerb von `let _guard = setup_guard()?;` in Zeile 318!)
   - `native/crates/transfer/src/syncjobs/os/shared/job_state_store.rs:293-301` (`remove_job_state`: hält `RuntimeFileLock` per `flock` auf `<id>.state.lock` und löscht die Lock-Datei selbst via `remove_if_exists(&lock_path)` während/vor dem Freigeben)
   - `native/crates/transfer/src/transfer/os/shared/engine/job_store_catalog.rs:74-80` (`remove_lock_file`: `std::fs::remove_file(path)` auf einer `File::lock()`/`flock`-gesperrten Lockdatei vor `drop(lock)`)
   - `native/crates/transfer/src/agent/core/deploy.rs:212-222` (`pub fn remove_from_sftp`: `let _ = sftp.remove_file(&remote);` verwirft jeden Netzwerk-/Rechtefehler stumm und bildet `format!("{dir}/se-agent")` ohne Validierung von `remote_agent_dir`).
5. **Realer Auslösepfad & Auswirkung**:
   1. **Klassisches Unix-`flock`-Unlink-Rennen**: Öffnet Prozess B die Lockdatei `<id>.lock` (`open(O_CREAT)` → Inode 1) und wartet in `flock(fd1)` auf Prozess A, während Prozess A `std::fs::remove_file(path)` aufruft und `drop(lock)` ausführt, erwirbt Prozess B die Sperre auf dem **bereits verwaisten (unlinked) Inode 1**. Öffnet unmittelbar danach Prozess C denselben Pfad (`open(O_CREAT)` → neuer Inode 2), halten Prozess B und Prozess C **gleichzeitig** je einen vermeintlich exklusiven Lock für dieselbe ID! (Der Kommentar in `job_store_catalog.rs:71-73` nimmt irrtümlich an, `"no later opener finds the old file"` schütze vor bereits geöffneten Wartenden auf Inode 1.)
   2. **TOCTOU vor `setup_guard` in `syncjobs::remove`**: Weil `persistence::remove` erst außerhalb von `setup_guard()` liest und erst danach in Zeile 318 `setup_guard()` erwirbt, konkurriert die Vorprüfung ungeschützt mit einem gleichzeitigen `save`/`update` desselben Jobs.
   3. **Stummes Fehlerverwerfen in `remove_from_sftp`**: Scheitert das Entfernen des Remote-Agenten auf SFTP wegen Verbindungsabbruch oder fehlender Schreibrechte (`PermissionDenied`), verwirft `let _ = sftp.remove_file(&remote)` den Fehler kommentarlos als `Ok(())`, anstatt ausschließlich `io::ErrorKind::NotFound` als Erfolg zu werten.
6. **Prüfung auf bestehende Absicherung**:
   Weder `RuntimeFileLock` (`syncjobs/os/linux_os/job_state_lock.rs`) noch `job_store.rs` prüfen nach dem Erwerb von `flock`, ob `fstat(fd).st_ino == stat(path).st_ino` und `st_nlink > 0` gilt! Damit ist das Unix-Unlink-Rennen real wirksam. Kein Eintrag in `docs/TODO.md`.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - In den Unix-Lock-Erwerbsfunktionen (`RuntimeFileLock::acquire` und `job_store::lock_job`) nach erfolgreichem `flock`/`File::lock` per `fstat` vs. `symlink_metadata(path)` prüfen, dass `dev`/`ino` übereinstimmen und `nlink > 0` ist (andernfalls in einer kurzen Schleife neu öffnen und sperren) — das eliminiert das Unix-Unlink-Rennen systemweit ohne Zurücklassen verwaister Lockdateien.
   - In `syncjobs/os/shared/persistence.rs:306-325` `let _guard = setup_guard()?;` an den Anfang von `remove(id)` vor das Laden/Prüfen ziehen.
   - In `agent/core/deploy.rs:212-222` bei `sftp.remove_file(&remote)` nur `Err(e) if e.kind() == io::ErrorKind::NotFound` ignorieren und echte Transport-/Rechtefehler zurückgeben.
   - **Null-Regressions-Nachweis (P1)**: Keine Änderung an Dateiformaten, Pfaden oder Aufruferschnittstellen (`remove_from_sftp` gibt bereits `io::Result<()>` zurück!).

---

### `R1-2-019` — Crate-übergreifende Quelldatei-Doppeleinbindung via `#[path = "../../../../core/..."]` sowie direkte Plattformverzweigungen in 6 `*/os/shared/`-Dateien (inkl. pauschalem `.to_lowercase()` auf Windows-Pfaden in `path_guard.rs`)

1. **ID**: `R1-2-019`
2. **Parameter**: `P2.1` (Crate-Schichten & Modulgrenzen), `P2.2` (Strikte `os/shared/`- vs. `os/{windows,linux_os}/`-Trennung), `P2.4` (Single Source of Truth ohne doppelte Kompilierung), `P5.3` (NTFS Per-Directory Case-Sensitivity unter Windows)
3. **Schweregrad**: `K2 (Mittel)`
4. **Code-Beleg**:
   - **Crate-übergreifende `#[path]`-Einbindung fremder `crates/core`-Quelldateien in `crates/transfer`**:
     1. `native/crates/transfer/src/copy/os/linux_os.rs:10`: `#[path = "../../../../core/src/host/os/linux_file_proof.rs"] mod file_proof;`
     2. `native/crates/transfer/src/copy/os/windows_identity.rs:3`: `#[path = "../../../../core/src/host/os/windows_file_proof.rs"] mod file_proof;`
   - **Plattformverzweigungen (`#[cfg(windows)]` / `#[cfg(target_os = ...)]` / `cfg!(windows)`) direkt in `*/os/shared/`-Produktionscode** (entgegen `P2.2` und `AGENTS.md`: `"`os/shared` must stay free of direct Windows/Unix imports... Use `os/windows.rs`, `os/linux_os.rs`, and `os/shared/*` adapters selected from `mod.rs`"`):
     1. `native/crates/transfer/src/copy/os/shared/path_guard.rs:199-203` (`normalized_key`: `Ok(if cfg!(windows) { clean.to_string_lossy().to_lowercase().into() } else { clean.into_os_string() })`)
     2. `native/crates/transfer/src/bisync/os/shared/apply_delete.rs:124, 131` (`#[cfg(not(target_os = "android"))]` / `#[cfg(target_os = "android")]`)
     3. `native/crates/transfer/src/sftp/os/shared/known_hosts.rs:185, 195` (`#[cfg(windows)]` / `#[cfg(not(windows))]` für `PROGRAMDATA\ssh\ssh_known_hosts` vs. `/etc/ssh/ssh_known_hosts`)
     4. `native/crates/transfer/src/transfer/os/shared/engine/local.rs:179, 183, 199, 203` (`#[cfg(not(windows))]` / `#[cfg(windows)]`)
     5. `native/crates/transfer/src/transfer/os/shared/engine/selection_count_target.rs:64` (`cfg!(windows)`)
     6. `native/crates/transfer/src/watch/os/shared/service.rs:30, 114, 162, 208, 335` (`#[cfg(windows)]` / `#[cfg(not(windows))]` inklusive `#[path = "../windows_handle_watch.rs"] mod handle_watch;` mitten aus `os/shared/service.rs`)
5. **Realer Auslösepfad & Auswirkung**:
   - **Architektur- & Graph-Drift durch `#[path = "../../../../core/..."]`**: `crates/transfer` greift über vier `..`-Ebenen in den `src/`-Baum von `crates/core` hinein und kompiliert `linux_file_proof.rs` bzw. `windows_file_proof.rs` ein zweites Mal als privates Untermodul von `transfer`. Das umgeht die öffentliche Crate-API-Grenze von `smart_explorer_core`, verdoppelt Objektcode und führt bei Werkzeugen zur Modulgraph-Analyse (wie `graphify extract native/crates`) zu Pfaden außerhalb der Crate-Wurzel.
   - **Funktionaler Grenzfall in `copy/os/shared/path_guard.rs:199-203`**: `path_guard::ensure_distinct_or_safe` nutzt unter Windows pauschal `.to_string_lossy().to_lowercase()`, um Selbstkopien und Überlappungen (`source == destination` oder `destination` innerhalb `source`) zu erkennen. Auf Windows-10/11-Verzeichnissen mit aktiviertem Per-Directory Case-Sensitivity-Flag (`fsutil.exe file setCaseSensitiveInfo <dir> enable`, z. B. WSL-/Git-/Linux-Build-Bäume auf NTFS) oder gemounteten Case-sensitiven Netzlaufwerken sind `C:\proj\Makefile` und `C:\proj\makefile` jedoch **zwei verschiedene existierende Dateien**; ein pauschaler String-Lowercase-Vergleich ohne Handle-/File-ID-Abgleich (`windows_entry_identity` / `same_file`) verwechselt beide als identischen Pfad, während umgekehrt ungültige UTF-16-Surrogate durch `to_string_lossy()` auf `U+FFFD` kollabieren.
   - Die verstreuten `#[cfg]`-Blöcke in den 6 `os/shared/`-Dateien verletzen direkt die in `P2.2` und `AGENTS.md` festgeschriebene Schichttrennung (`TODO.md:233` `DAEMON-OS-SHARED-IMPORTS` dokumentiert dieses Muster explizit nur für `daemon/os/shared/mount_manager_state.rs`, nicht für die 6 Stellen in `crates/transfer`).
6. **Prüfung auf bestehende Absicherung**:
   Kein Compiler-Check verhindert derzeit `#[cfg(windows)]` in `os/shared/` oder `#[path = "../../../../core/..."]`; alle 8 Stellen sind im aktuellen Stand `v0.5.231` aktiv.
7. **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis**:
   - Die benötigten File-Proof-Funktionen in `smart_explorer_core::host` regulär als `pub` exportieren und in `copy/os/linux_os.rs` sowie `copy/os/windows_identity.rs` über `crate::host::...` statt über `#[path = "../../../../core/..."]` importieren.
   - Die kleinen plattformspezifischen Helfer der 6 `os/shared/`-Dateien in die jeweils bereits vorhandenen `os/windows.rs`- und `os/linux_os.rs`-Adapter des jeweiligen Moduls auslagern; in `path_guard.rs` bei existierenden Pfaden die echte Objektidentität (`FileId` / `dev+ino` über den OS-Adapter) heranziehen, damit auf Case-sensitiven NTFS-Ordnern `Makefile` → `makefile` nicht fälschlich als Selbstkopie blockiert wird.
   - **Null-Regressions-Nachweis (P1)**: Rein interne Struktur- und Identitätsbereinigung ohne Änderung an persistierten Dateien, Protokollen oder öffentlichen Oberflächen-Verträgen.

---

## 3. Offene Schnittstellenpunkte außerhalb des Scopes von `R1-2`

Folgende angrenzende Prüfpunkte liegen außerhalb des erlaubten Lesebereichs von `R1-2` (`native/crates/transfer`) und werden zur gezielten Gegenprüfung an die zuständigen Audit-Einheiten bzw. den Gesamtmanager übergeben:

1. **`crates/core/src/agent_proto` & `se-agent/` (Anschlusspunkt zu `R1-2-002`)**:
   Prüfen, wie `agent_proto::credit_cost(&Frame::DataLz4(block))` berechnet wird (komprimierte Wire-Größe vs. entpackte Chunk-Größe) und dass Empfänger (`se-agent` sowie der Daemon-Backend-Server in `crates/engine`) und Sender (`Mux::send` in `crates/transfer`) exakt denselben Kreditwert abrechnen, sobald `Frame::DataLz4(_)` in `lanes::is_data_frame` aufgenommen ist.
2. **`crates/core/src/local_access` & `crates/core/src/support_dirs` (Anschlusspunkt zu `R1-2-005`, `R1-2-016` und `R1-2-019`)**:
   - Prüfen, dass `crates/core/src/host` die in `copy/os/{linux_os,windows_identity}.rs` per `#[path]` eingebundenen `file_proof`-Funktionen sauber als reguläre öffentliche Rust-API exportiert (`R1-2-019`).
   - Prüfen, ob `local_access::ConfinedDirectory` bereits einen schreibenden Stage-/Replace-Helfer bereitstellt, den `zipfs` (`R1-2-004` und `TODO.md:235` `ZIP-EXTRACT-NOFOLLOW`) direkt ohne Pfad-Reopen nutzen kann.
3. **`crates/storage/src/vfs` (Anschlusspunkt zu `R1-2-006` und `R1-2-009`)**:
   Prüfen, ob weitere Nicht-`transfer`-Backends in `crates/storage` (`ftp`, `webdav`, `cloud`/Drive, `local`) analog zu `smb::wire::query_all` (`R1-2-006`) ein festes Eintrags-/Speicherbudget beim Verzeichnis-Listing erzwingen und wie `vfs::target_limits` bei noch nicht angelegten Unterpfaden relativ zur Backend-Wurzel reagiert.
4. **Aufrufer von `transfer::open_temp_path`, `download_remote_clipboard_items` und `copy::prune_empty_dirs` in `crates/engine`, `crates/gui`, `crates/cli` und `crates/mobile` (Anschlusspunkt zu `R1-2-003`)**:
   Prüfen, ob dort weitere eigene Temp-Pfad-Bildungen ohne `safe_temp_name` oder Aufrufe von `prune_empty_dirs` mit nicht-kanonisierten relativen Pfaden existieren.
