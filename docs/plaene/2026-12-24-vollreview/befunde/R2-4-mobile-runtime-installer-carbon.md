# Vollreview R2-4 (Dept 3B): Android-Rust-Bridge, nicht-visuelle Android-Runtime & Installer-/Release-Kette (Carbon)

- **Auditor:** R2-4 Mobile Bridge & Installer Auditor (Carbon)
- **Prüfdatum:** 2026-12-24
- **Geprüfter Basis-Stand:** `v0.5.231` (Commit `45209f42`)
- **Verbindliche Prüfrubrik:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` (`P1`–`P6`, `P8`)

---

## 1. Geprüfter Scope & Vollständigkeitsnachweis

Sämtliche Produktionsdateien innerhalb des zugewiesenen Prüfbereichs wurden vollständig gelesen und statisch ausgewertet:

1. **Android-Rust-Bridge (`native/crates/mobile`, `native/android-bridge`):**
   - `native/android-bridge/Cargo.toml` sowie alle 9 Rust-Quelldateien unter `native/android-bridge/src/` (`lib.rs`, `io.rs`, `screen_jni.rs`, `screen_capture_jni.rs`, `login_jni.rs`, `login_bitmap_jni.rs`, `login_bitmap_owner.rs`, `login_bitmap_pixels.rs`, `android_image_fixture_jni.rs`).
   - `native/crates/mobile/Cargo.toml`, `native/crates/mobile/src/lib.rs`, `native/crates/mobile/src/mobile/mod.rs`, alle Produktionsdateien unter `mobile/core/` (4 Dateien), `mobile/os/unix_fd.rs` (1 Datei), `mobile/os/shared/` (24 Dateien) sowie `mobile/os/shared/domains/` (80 Produktionsdateien).
   - Statisches Prüfergebnis für Rust (`mobile` und `android-bridge`): 0 Produktionsdateien überschreiten 500 Zeilen oder 50 KiB (`P2.3`); 0 Vorkommen von `.unwrap(`, `.expect(`, `panic!`, `todo!` oder `unimplemented!` in Produktionspfaden (`P5.1`); `mobile/core/` ist frei von plattformspezifischen Importen und `#[cfg]`-Weichen (`P2.2`).
2. **Nicht-visuelle Android-Runtime (`android/app/src/main/`):**
   - `AndroidManifest.xml`, `SmartExplorerApp.kt` sowie alle 115 Kotlin-Dateien der neun zugewiesenen Pakete `core/` (10 Dateien), `api/` (27 Dateien), `prefs/` (1 Datei), `service/` (12 Dateien), `system/` inklusive `system/documents/` (24 Dateien), `work/` (1 Datei), `screen/` (27 Dateien), `update/` (8 Dateien) und `widget/` (5 Dateien) — zusammen 116 Kotlin-Quelldateien.
   - Nicht gelesen (gemäß Scope-Vorgabe ausgeschlossen, Zuständigkeit Welle R1-6): `android/app/src/main/java/app/smartexplorer/android/ui/`. Ebenfalls gemäß Scope-Vorgabe nicht gelesen (Zuständigkeit Dept 1/Dept 2): `native/crates/core`, `native/crates/storage`, `native/crates/transfer`, `native/crates/engine`, `native/crates/cli`, `native/crates/gui`, `native/release-publication.ps1`, `native/release-version.ps1`. Wo ein Verhalten an eine Schnittstelle dieser nicht im Lese-Scope liegenden Dateien angrenzt, ist die Schnittstellenannahme ausdrücklich als `Annahme:` gekennzeichnet.
3. **Installations-, Login-Service-, Update- und Release-Kette (9 Skript- und Workflow-Dateien):**
   - `native/installer.nsi` (504 Zeilen)
   - `install-linux.sh` (745 Zeilen)
   - `native/install-login-service.ps1` (436 Zeilen)
   - `native/install-login-service.sh` (405 Zeilen)
   - `native/publish-update.ps1` (442 Zeilen)
   - `native/publish-linux-feed-wsl.sh` (823 Zeilen)
   - `native/publish-release-assets.ps1` (332 Zeilen)
   - `android/build-release-apk.sh` (497 Zeilen)
   - `.github/workflows/release.yml` (456 Zeilen)

---

## 2. Abgrenzung dokumentierter bekannter Grenzen & positiv verifizierte Sicherheitsinvarianten

Gemäß `review-parameter.md` (`P8`) werden bereits in `docs/TODO.md`, `docs/ARCHITEKTUR.md` oder `docs/RELEASING.md` dokumentierte offene Punkte nicht erneut als Fehlerbefund gezählt:

| Dokumentierte Quelle | Punkt | Abgrenzung in diesem Bericht |
|---|---|---|
| `docs/TODO.md:91` | `VERB-ANDROID-STATISTIK` (Verbindungs-Statistiken auf Android) | Dokumentierter Rückstand; kein neuer Befund. |
| `docs/TODO.md:160` | `AIPLUG-ANDROID` (KI-Plugins auf Android) | Dokumentierte Plattformgrenze; kein neuer Befund. |
| `docs/TODO.md:229–230, 239` | `LAUNCHER-DEVICES-WIDGET`, `LAUNCHER-BRIDGE-RECONNECT`, `DEVICES-WIDGET-API30` | Dokumentierte offene Punkte für Launcher-Integration und Geräte-Widget; kein neuer Befund. |
| `docs/TODO.md:234` | `ANDROID-EXEC-GROUP-REUSE` | Dokumentierter offener Punkt im Android-Exec-Pfad; kein neuer Befund. |
| `docs/TODO.md:279` | `LINUX-UNINSTALL` (dediziertes Deinstallationsskript unter Linux) | Dokumentierter offener Punkt; kein neuer Befund. |
| `docs/ARCHITEKTUR.md:223` | Quick Share auf Android als dokumentierter No-Op-Stub (`domains/quickshare.rs`) | Dokumentierter Architekturstand; kein neuer Befund. |
| `docs/RELEASING.md:392–393` | Android-APK-Update prüft `smart-explorer-android.apk.sha256` beim Download und verlässt sich für die Urheberschaft auf die APK-Zertifikatsprüfung des Android-`PackageInstaller` statt auf `release-manifest.sig` | Dokumentierte Designentscheidung; Befund `R2-4-008` betrifft ausschließlich die nicht dokumentierte fehlende SHA-256-Revalidierung der zwischengespeicherten Cache-APK unmittelbar vor `PackageInstaller.Session.commit`, den fehlenden Semver-Downgrade-Vergleich in `restoreReady` und die fehlende Cache-Bereinigung nach `onInstallFailed`. |

**Positiv verifizierte Invarianten (ohne Befund):**
- `AndroidManifest.xml:287–295` (`BootReceiver` mit `android:exported="false"`): Gegen die AOSP-`BroadcastQueue`-Zustellregeln verifiziert — `system_server` (UID 1000) stellt die geschützten System-Broadcasts `BOOT_COMPLETED`, `MY_PACKAGE_REPLACED` und `SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED` zuverlässig an Manifest-Receiver mit `android:exported="false"` zu, während `exported="false"` gleichzeitig Spoofing durch unprivilegierte Dritt-Apps verhindert.
- `AccessLinkService` (`screen/AccessLinkService.kt`, `AndroidManifest.xml:228–232`): `android:exported="false"` plus explizite `Binder.getCallingUid() == Process.myUid()`-Prüfung in `onTransact` schützt die IPC-Grenze zwischen Hauptprozess und `:access`-Prozess.
- `LauncherBridgeService` (`service/LauncherBridgeService.kt`, `AndroidManifest.xml:195–204`): Eigene `signature`-Permission `app.smartexplorer.android.permission.LAUNCHER_BRIDGE` plus zusätzliche Laufzeitprüfung `checkCallingSignature` mit SHA-256-Zertifikatsvergleich in `onBind` und `onTransact`.
- `SecretsKey.kt` Migration `v1` → `v2`: Bestehende `secrets-key-v1`-Schlüssel werden nicht überschrieben; erst bei echter Neuinstallation ohne `v1`-Eintrag wird `secrets-key-v2.bin` mit hardwaregestütztem AES-GCM-Wrapping angelegt (Ausnahme beim fehlgeschlagenen Erst-Readback siehe `R2-4-019`).
- `android/build-release-apk.sh` & `.github/workflows/release.yml`: 16-KB-ELF-Segmentausrichtung (`assert_16k_aligned`), Ausschluss von Test-Fixtures (`check-image-fixture-package.py`), `apksigner`-Zertifikatsabgleich gegen `android/release-cert.sha256` und sofortiges Entfernen von `SE_UPDATE_SIGNING_KEY` aus der Prozessumgebung in `publish-release-assets.ps1:32–33` sind sauber umgesetzt.

---

## 3. Befundübersicht nach Schweregrad

| Schweregrad | Anzahl | Befund-IDs |
|---|---:|---|
| `K0` (Kritisch — Datenverlust) | 1 | `R2-4-001` |
| `K1` (Hoch — Security, Memory/JNI-Safety, Ressourcenlecks, Release-/Update-Integrität) | 11 | `R2-4-002` bis `R2-4-012` |
| `K2` (Mittel — Installer-Robustheit, Vertrags-/Paritätslücken, Architektur-Grenzen) | 10 | `R2-4-013` bis `R2-4-022` |
| `K3` (Niedrig — Wakeup-Overhead, Rekursionstiefe, Dateigrößen & `!!`-Hygiene) | 2 | `R2-4-023`, `R2-4-024` |
| **Gesamt** | **24** | **`R2-4-001` bis `R2-4-024`** |

---

## 4. Detaillierte Befunde (`K0` → `K1` → `K2` → `K3`)

---

### R2-4-001 — Datenverlust ungespeicherter Nutzerbearbeitungen durch still verworfenen Schreibfehler in `edits_store::save` und anschließende Waisenlöschung beim App-Start

- **ID:** `R2-4-001`
- **Parameter:** `P4.1`, `P5.2`, `P1.1`
- **Schweregrad:** `K0`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/edits_store.rs:83–103` (`edits_store::save`, `edits_store::update`)
  - `native/crates/mobile/src/mobile/os/shared/edits.rs:170–186` (`run_fetch`)
  - `native/crates/mobile/src/mobile/os/shared/edits.rs:221–248` (`edits`)
  - `native/crates/mobile/src/mobile/os/shared/edits.rs:252–288` (`check_on_start`)
- **Realer Auslösepfad & Auswirkung:**
  1. `edits_store::save(rt, records)` (`edits_store.rs:83–87`) ruft `write_json(&register_path(rt), &records)` zum Schreiben von `<dataDir>/mobile/edits.json` auf, fängt jeden Schreibfehler lediglich mit `rt.log_error("Geöffnete Dateien speichern", ...)` ab und besitzt keinen `Result`-Rückgabetyp. `edits_store::update` (`edits_store.rs:91–103`) gibt deshalb selbst bei vollständig fehlgeschlagenem Speichern `Ok(result)` zurück.
  2. Öffnet der Nutzer eine Remote-Datei zur Bearbeitung in einer Dritt-App (`fs.fetch` → `run_fetch`, `edits.rs:150–186`), lädt Smart Explorer die Datei nach `<cacheDir>/open/<editId>/<name>` herunter und ruft `store::update(rt, |records| records.push(record))` auf (`edits.rs:177`). Der Fehlerzweig in den Zeilen 177–181 (`remove_owned_tree` + `return Err(error)`) greift ausschließlich bei einem *Lesefehler* von `edits.json`, niemals bei einem *Schreibfehler* (wie knappem Gerätespeicher `ENOSPC` oder transientem I/O-Fehler auf `<dataDir>`).
  3. `run_fetch` meldet `Ok({"localPath": ..., "editId": ...})` an Kotlin; die Dritt-App öffnet `<cacheDir>/open/<editId>/<name>`, und der Nutzer speichert seine Änderungen lokal in dieser Datei.
  4. Beim nächsten Prozessstart von Smart Explorer (sobald das Verzeichnis älter als `ORPHAN_MIN_AGE` = 600 Sekunden ist) liest `check_on_start` (`edits.rs:252–288`) `edits.json`, findet `editId` dort nicht vor, stuft `<cacheDir>/open/<editId>` als verwaist ein und löscht den gesamten Ordner einschließlich der ungespeicherten Nutzerdatei unwiderruflich mittels `remove_owned_tree`.
  5. Zweiter Auslösepfad: Scheitert `save` während `fs.edits` (`edits.rs:221–248`), während `record.notified = true` persistiert werden soll, emittiert Zeile 245 `{"type": "edits"}`. Der Kotlin-Event-Listener ruft daraufhin erneut `fs.edits` auf, liest aus der unveränderten `edits.json` wiederum `notified == false` und erzeugt eine unbegrenzte `"edits"`-Eventschleife.
- **Prüfung auf bestehende Absicherung:**
  - `run_fetch` (`edits.rs:177–181`) enthält zwar ausdrücklich eine Aufräum- und Fehlerbehandlung für `store::update`, diese wird jedoch durch die `()`-Signatur von `edits_store::save` vollständig ausgehebelt.
  - `ORPHAN_MIN_AGE` (10 Minuten) in `check_on_start` schützt nur während eines laufenden Downloads in derselben Sitzung, nicht nach einer mehrminütigen Bearbeitung in einer externen Editor-App und anschließendem App-Neustart.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - `edits_store::save` auf `Result<(), ApiError>` umstellen (`write_json(&register_path(rt), &records).map_err(|error| ApiError::from(error).context("Geöffnete Dateien speichern"))`) und den Fehler aus `edits_store::update` mit `save(rt, &records)?;` propagieren.
  - In `edits.rs:221–248` (`fs.edits`) und `edits.rs:252–288` (`check_on_start`) bei einem Speicherfehler von `notified = true` die gelesene Liste weiterhin zurückgeben beziehungsweise einen im Speicher gehaltenen `HashSet<String>` bereits angekündigter `(edit_id, local_mtime_ms)`-Paare prüfen, damit weder die Anzeige geänderter Dateien ausfällt noch eine Eventschleife entsteht.
  - **Null-Regressions-Nachweis (P1):** Das Dateiformat von `edits.json`, sämtliche JSON-Methodensignaturen (`fs.fetch`, `fs.edits`, `fs.uploadEdit`, `fs.discardEdit`), bestehende lokale Arbeitskopien und Berechtigungen bleiben unverändert; bei intaktem Speicher ändert sich kein Verhalten, bei Schreibfehlern wird `fs.fetch` vor Herausgabe eines nicht registrierten Pfades sauber abgebrochen.

---

### R2-4-002 — Unbereinigte Pending-Java-Exceptions in `native/android-bridge` verletzen den No-Throw-JNI-Vertrag und beenden Bridge-Threads

- **ID:** `R2-4-002`
- **Parameter:** `P3.4`, `P5.1`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/android-bridge/src/lib.rs:56–87` (`respond`, aufgerufen von `Java_app_smartexplorer_android_core_NativeBridge_init`, `call`, `pollEvents`)
  - `native/android-bridge/src/login_bitmap_jni.rs:47–124` (`loginBitmapTake`, `loginBitmapDiscard`, `loginBitmapBorrow`)
  - `native/android-bridge/src/login_bitmap_owner.rs:40–60` (`jni_guarded`)
  - `native/android-bridge/src/screen_jni.rs:80–91, 114–125, 155–166` (`screenSessionPushAccessUnit`, `screenSessionTakeFrame`, `screenSessionBorrowFrame`)
  - `native/android-bridge/src/screen_capture_jni.rs:73–86, 119–138` (`screenCapturePushRgba`, `screenCaptureAcquireBuffer`)
  - `android/app/src/main/java/app/smartexplorer/android/core/Core.kt:86–90, 127–130` (`Core.eventLoop`, `Core.call`)
- **Realer Auslösepfad & Auswirkung:**
  1. In `native/android-bridge/src/lib.rs:56–87` ruft `respond` `let _ = env.exception_clear();` ausschließlich im `Err`-Zweig von `work` auf (Zeile 66), führt danach jedoch `JString::from_str(env, text)` (Zeile 73) und im Fallback `JString::from_str(env, FALLBACK)` (Zeile 75) aus. Scheitert `NewStringUTF` in der JVM (etwa mit `OutOfMemoryError` bei großen `fs.list`-, `scan.view`- oder `share.exec`-JSON-Antworten), gibt `respond` `JObject::null().into_raw()` zurück, **während die Java-Exception in `JNIEnv` pending bleibt**. Beim Rücksprung aus JNI wirft die ART-Runtime diese Exception unmittelbar im Kotlin-Aufrufer. Da `Core.eventLoop` (`Core.kt:86–90`) und `Core.call` (`Core.kt:127–130`) nur `LinkageError` fangen, stirbt der Aufrufer-Thread — im Fall von `pollEvents` stirbt der einzige Hintergrund-Event-Thread `"smart-explorer-events"` dauerhaft, sodass die gesamte App bis zum Prozessneustart keines der `pollEvents`-Ereignisse (`task`, `share`, `shareRequest`, `jobs`, `projects`, `syncProblem`, `edits`, `openUrl`, `error`, `volumes`, `wake`, `screenHostStart`, `screenSession`, `screenView`, `vault`, `docs.changed` sowie lokale `apps.*`-Host-Ereignisse) mehr empfängt.
  2. In `login_bitmap_jni.rs:47–124` nutzt `jni_guarded` (`login_bitmap_owner.rs:40–60`) im Gegensatz zu `io.rs:23–29` überhaupt kein `env.exception_clear()`. Wirft `env.get_string`, `Bitmap.createBitmap` (Zeilen 216–224 in `login_bitmap_jni.rs`), `JString::from_str` oder `env.new_local_ref` eine Java-Exception, kehrt die JNI-Funktion trotz dokumentiertem `null`-/Fehlercode-Vertrag mit aktiver Pending-Exception nach Kotlin zurück.
  3. Derselbe Defekt besteht in `screen_jni.rs:80–91, 114–125, 155–166` und `screen_capture_jni.rs:73–86, 119–138`: Schlägt `get_direct_buffer_address`, `get_direct_buffer_capacity`, `new_direct_byte_buffer` oder `JString::from_str` mit einer JNI-Exception fehl, kehrt die Funktion mit Fehlercode (`-2` oder `null`) **und** gesetzter Pending-Exception zurück.
- **Prüfung auf bestehende Absicherung:**
  - `native/android-bridge/src/io.rs:23–29` (`run`) implementiert das Muster korrekt (`Err(_) => { let _ = env.exception_clear(); error }`). In `lib.rs`, `login_bitmap_jni.rs`, `screen_jni.rs` und `screen_capture_jni.rs` fehlt diese Nachbedingung vor dem JNI-Return.
  - `catch_unwind` in `respond` und `jni_guarded` fängt nur Rust-Panics, löscht aber keine bereits in `JNIEnv` gesetzte JVM-Exception.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `lib.rs:73–86` nach jedem fehlgeschlagenen `JString::from_str` explizit `let _ = env.exception_clear();` aufrufen, bevor der Fallback-Versuch oder `JObject::null().into_raw()` ausgeführt wird.
  - In `login_bitmap_jni.rs`, `screen_jni.rs` und `screen_capture_jni.rs` (wie bereits in `io.rs:23–29`) im Fehler- und Panic-Pfad vor der Rückgabe an die JVM `if env.exception_check().unwrap_or(false) { let _ = env.exception_clear(); }` ausführen, und in `Core.eventLoop` (`Core.kt:86–96`) zusätzlich `Throwable` außer `CancellationException`/`InterruptedException` mit Backoff protokollieren, damit der Event-Thread niemals stumm endet.
  - **Null-Regressions-Nachweis (P1):** Alle JNI-Signaturen, Rückgabewerte und Erfolgswege bleiben identisch; im Fehlerfall erhalten Kotlin-Aufrufer deterministisch den vorgesehenen JSON-Fallback, Fehlercode oder `null`-Wert ohne Thread-Tod.

---

### R2-4-003 — Klartext-Dateibäume, Suchtreffer, Textdokumente und Tresor-Handles überleben `vault.lock` und `vault.lockAll` in sieben In-Memory-Registern

- **ID:** `R2-4-003`
- **Parameter:** `P3.2`, `P3.3`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/pool.rs:4–6` (dokumentierte Invariante: kein Klartext-Listing darf ein Sperren überleben)
  - `native/crates/mobile/src/mobile/os/shared/domains/vaults.rs:40–48` (`install_events`)
  - `native/crates/mobile/src/mobile/os/shared/scan.rs:28–59, 304–324` (`ScanRegistry`, `ScanSession` in `rt.inner.scans`)
  - `native/crates/mobile/src/mobile/os/shared/content_search.rs:49–74, 175–186` (`ContentSearches` in `rt.inner.content`)
  - `native/crates/mobile/src/mobile/os/shared/content_search_replace.rs:43–66, 161–172` (`ReplaceSessions` in `rt.inner.content`)
  - `native/crates/mobile/src/mobile/os/shared/text_view.rs:37–107, 292–352` (`TextDocs`, `TextDocument` in `rt.inner.texts`)
  - `native/crates/mobile/src/mobile/os/shared/domains/analyze_results.rs:14–60` (`static RESULTS`) sowie `domains/analyze.rs:58–118` (`start_analyze`, `start_reclaim`)
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_conflicts.rs:52, 67–114` (`static CONFLICTS`)
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_versions.rs:18, 56–61` (`static LISTED`)
- **Realer Auslösepfad & Auswirkung:**
  1. Während ein Cryptomator-Tresor (`vault://<SITE>/...`) entsperrt ist, nutzt der Anwender die Verzeichnis-Indexierung (`scan.*`), die Volltextsuche (`search.*`), Suchen/Ersetzen (`replace.*`), den Textbetrachter (`text.open`), die Speicher-/Duplikatanalyse (`analyze.start` / `reclaim.start`) oder einen Tresor-Sync-Lauf (`sync.run` / `sync.versions`).
  2. Anschließend sperrt der Anwender den Tresor über `vault.lock` oder `vault.lockAll` (oder die automatische Inaktivitätssperre greift). `vaults::install_events` (`vaults.rs:40–48`) sendet beim Übergang auf `SiteState::Locking` / `SiteState::Locked` lediglich `{"type": "vault", ...}` an die UI, bereinigt aber keines der sieben In-Memory-Register:
     - `rt.inner.scans` behält bis zu 6 `ScanSession`-Einträge mit vollständigen entschlüsselten `Vec<FileEntry>`-Listen; `scan.view` und `scan.issues` liefern diese Klartext-Dateinamen weiterhin aus.
     - `rt.inner.content` behält je bis zu 4 Such- und Ersetzungs-Sitzungen inklusive entschlüsselter Dateipfade und Klartext-Trefferzeilen (`LineHit.text`).
     - `rt.inner.texts` behält bis zu 8 geöffnete `TextDocument`-Instanzen (ohne gespeicherte Ursprungs-`Loc`) inklusive Klartext-Zeilenindex und laufendem `text-index`-/`text-prepare`-Thread; `text.lines`, `text.find` und `text.markdown` geben den Klartext nach dem Sperren weiter heraus.
     - `analyze_results::RESULTS` behält bis zu 4 vollständige Klartext-Verzeichnis- und Duplikatbäume; zusätzlich setzen `analyze::start_analyze` und `analyze::start_reclaim` (`analyze.rs:58–118`) für `vault://`-Orte nicht `ctx.keep_names_private()`, sodass entschlüsselte Dateinamen auch in Task-Fortschrittsmeldungen und Fehlerprotokollen landen.
     - `sync_conflicts::CONFLICTS` und `sync_versions::LISTED` behalten Klartext-Konfliktpfade, Versionspfade und im Fall von `CONFLICTS` das geöffnete `PairContext`-Backend-Paar im statischen Speicher.
- **Prüfung auf bestehende Absicherung:**
  - `BackendPool` (`pool.rs:4–6`) klammert Tresore bewusst vom Backend-Pooling aus, und `docs_vault.rs:146–164` räumt `docs_io`, `docs_engines` und `docs::LISTINGS` beim Übergang aus `SiteState::Unlocked` ab. Für die sieben oben genannten Bridge-Register fehlt ein entsprechender Hook in `vaults::install_events` vollständig.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `TextDocument`, `analyze_results::Entry`, `sync_conflicts::ConflictContext` und `sync_versions::Listed` die zugehörige Tresor-Site (`Option<String>`, abgeleitet aus `Loc` beziehungsweise `Job`) mitführen (`ScanSession`, `ContentSearches` und `ReplaceSessions` kennen den Wurzelpfad bereits).
  - Eine zentrale Methode `Runtime::purge_vault_site(&self, site: &str)` einführen und aus `vaults::install_events` (`vaults.rs:40–48`) bei jedem Übergang `state != SiteState::Unlocked` aufrufen, die laufende Sitzungen dieser `site` abbricht (`cancel`) und alle zugehörigen Einträge aus `scans`, `content` (Suche und Ersetzen), `texts`, `analyze_results::RESULTS`, `sync_conflicts::CONFLICTS` und `sync_versions::LISTED` entfernt.
  - In `analyze.rs` vor dem Start des Scan-Tasks prüfen, ob `loc.is_vault()`, und in diesem Fall `ctx.keep_names_private()` setzen.
  - **Null-Regressions-Nachweis (P1):** Solange ein Tresor entsperrt ist sowie für alle Nicht-Tresor-Speicherorte ändert sich kein Verhalten. Nach dem Sperren eines Tresors sind dessen Klartextdaten konsistent wie in `SeDocumentsProvider` aus dem Arbeitsspeicher entfernt.

---

### R2-4-004 — Dauerhaft offene `BackendHandle`-Netzwerkverbindungen in `sync_conflicts::CONFLICTS` nach jedem `sync.run` im 24/7-Hintergrundprozess

- **ID:** `R2-4-004`
- **Parameter:** `P4.3`, `P5.1`, `P3.3`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_attempt.rs:313` (`run_attempt` → `store_recorded_run`)
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_run_project.rs:50–60` (`run_project_attempt` → `open_pair_for` + `store_recorded_run`)
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_conflicts.rs:22–28, 52, 67–114` (`ConflictContext`, `static CONFLICTS`, `store_recorded_run`)
  - `native/crates/mobile/src/mobile/os/shared/domains/sync_run.rs:200–231` (`open_pair_for`)
- **Realer Auslösepfad & Auswirkung:**
  1. Jeder periodische oder manuelle Sync-Lauf im langlebigen Android-Hintergrundprozess (`BackgroundService` / `SyncWorker`) öffnet in `open_pair_for` zwei dedizierte, nicht aus `BackendPool` stammende `BackendHandle`-Instanzen (`pair.a`, `pair.b` für SFTP, FTP/FTPS, SMB, WebDAV, Google Drive oder Share).
  2. Am Ende jedes Laufs ruft `sync_attempt.rs:313` bedingungslos `sync_conflicts::store_recorded_run(&job.id, pair, out.conflicts, out.state)` auf — **selbst wenn `out.conflicts.is_empty()` gilt** (und `sync_run_project.rs:50–60` öffnet dafür sogar eigens ein weiteres `PairContext`!).
  3. `store_recorded_run` legt `Arc<PairContext>` (mit beiden offenen `BackendHandle`-Sockets) ohne Zeitlimit und ohne Obergrenze unter `job_id` in `static CONFLICTS: OnceLock<Mutex<HashMap<String, ConflictContext>>>` ab.
  4. Auswirkung im Dauerbetrieb: (a) Jeder ausgeführte Sync-Job hält dauerhaft offene SSH-/FTP-/SMB-/HTTP-Verbindungen und zugehörige Puffer im Speicher, obwohl der Sync längst beendet ist und 0 Konflikte vorliegen. (b) Liegen tatsächlich Konflikte vor und öffnet der Nutzer Minuten oder Stunden später die Konfliktlösung (`sync.resolve` oder `sync.mergeRows`), nutzt `ConflictContext` die inzwischen vom Remote-Server wegen Idle-Timeout geschlossene Verbindung und scheitert mit Netzwerkfehler. (c) Beim Löschen oder Bearbeiten einer Verbindung (`conn.delete`, `conn.save`), Abmelden von Google Drive (`gdrive.signOut`) oder Entfernen eines Share-Geräts wird `CONFLICTS` nie geleert, sodass Sitzungen mit widerrufenen Zugangsdaten offen bleiben.
- **Prüfung auf bestehende Absicherung:**
  - `BackendPool` (`pool.rs`) besitzt ein Idle-Eviction-Fenster für Dateibrowser-Sitzungen; `sync_conflicts::CONFLICTS` liegt jedoch außerhalb von `BackendPool` in einem eigenen `OnceLock<Mutex<HashMap<...>>>` ohne Reaper-Timer und ohne Invalidation-Hook. Lediglich `sync.delete` eines Sync-Jobs entfernt dessen eigenen `job_id`-Schlüssel.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Wenn `conflicts.is_empty()`, in `store_recorded_run` keinen Eintrag in `CONFLICTS` anlegen, sondern einen bestehenden Eintrag für `job_id` entfernen (`state.remove(job_id)`), und in `sync_run_project.rs:50` `open_pair_for` überhaupt nur aufrufen, wenn `!out.conflicts.is_empty()`.
  - In `ConflictContext` anstelle offener `Arc<PairContext>`-Sockets lediglich die serialisierbaren Konflikt- und Baseline-Metadaten (`conflicts`, `state`, `pending`, Job-Snapshot) speichern und das Backend-Paar erst bei tatsächlichem Aufruf von `sync.resolve` oder `sync.mergeRows` frisch über `open_pair_for` öffnen (und direkt danach schließen). Zusätzlich `CONFLICTS` bei `forget_endpoint`, `gdrive.signOut` und `sync.save` für betroffene Jobs invalidieren.
  - **Null-Regressions-Nachweis (P1):** Die JSON-API von `sync.conflicts`, `sync.checkConflicts`, `sync.resolve` und `sync.mergeRows` bleibt bitgleich erhalten; Konfliktlösungen nach längerer Wartezeit gewinnen durch frische Verbindungen an Zuverlässigkeit statt an toten Sockets zu scheitern.

---

### R2-4-005 — Fehlender Widerruf von `SeDocumentsProvider`-Engines, offenen Proxy-Dateideskriptoren und gepoolten Sitzungen bei Verbindungs-, Konto- und Vertrauens-Entzug

- **ID:** `R2-4-005`
- **Parameter:** `P3.3`, `P6.1`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/domains/locations.rs:56–59` (`forget_endpoint`)
  - `native/crates/mobile/src/mobile/os/shared/domains/connections.rs:213–217, 234–240` (`save`, `delete`)
  - `native/crates/mobile/src/mobile/os/shared/domains/gdrive.rs:109–114` (`sign_out`)
  - `native/crates/mobile/src/mobile/os/shared/domains/share_peers.rs:27–33, 155–176` (`finish_removal`, `leave_room`)
  - `native/crates/mobile/src/mobile/os/shared/domains/share_device_settings.rs:77–81` (`reset_contact_trust`)
  - Gegenstück für Tresore: `native/crates/mobile/src/mobile/os/shared/domains/docs_vault.rs:146–164, 283–290` (`close_vault`, `docs_io::close_root`, `docs_engines::close_root`, `docs::forget_root`)
- **Realer Auslösepfad & Auswirkung:**
  1. Über Androids System-Dateiauswahl (`SeDocumentsProvider`) sind gespeicherte Verbindungen (`RootId::Connections`), Google Drive (`RootId::GDrive`) und Share-Geräte/Räume (`RootId::Devices`, `RootId::Rooms`) als Dokumentwurzeln für Dritt-Apps eingebunden. Geöffnete Dateien halten Proxy-Handles in `docs_io::HANDLES` und aktive `MountEngine`-Instanzen in `docs_engines::TABLE` (Idle-Timeout `IDLE` = 300 Sekunden).
  2. Löscht oder ändert der Nutzer eine Verbindung (`conn.delete`, `conn.save`), meldet Google Drive ab (`gdrive.signOut`) oder entfernt ein Share-Gerät beziehungsweise einen Raum (`share.removeDevice`, `share.removeRoom`), leeren `forget_endpoint` und `gdrive::sign_out` ausschließlich `rt.inner.pool` (`BackendPool`). Weder `docs_io::close_root` noch `docs_engines::close_root` noch `docs::forget_root` werden aufgerufen, und es wird kein `docs.changed`-Event mit `roots: true` an `SeDocumentsProvider` gesendet. Dritt-Apps lesen und schreiben über bereits geöffnete `ParcelFileDescriptor`-Handles und zwischengespeicherte `MountEngine`-Sitzungen weiter auf das gelöschte oder abgemeldete Ziel, und die System-Dateiauswahl zeigt veraltete Wurzeln/Listings an.
  3. Noch weitergehend rufen `share.leaveRoom` (`share_peers.rs:155–176`) und `share.resetContactTrust` (`share_device_settings.rs:77–81`, das die gepinnte kryptographische Geräteidentität zurücksetzt!) nicht einmal `rt.drop_backends` auf, sodass selbst `BackendPool` die alte Sitzung weiterverwendet.
- **Prüfung auf bestehende Absicherung:**
  - Für Tresore (`RootId::Vault`) existiert mit `docs_vault::close_vault` (`docs_vault.rs:146–164`) bereits die vollständige Abräumkette (`docs_io::close_root` → `docs_engines::close_root` → `docs::forget_root` → `notify_roots`). Für `Connections`, `GDrive`, `Devices` und `Rooms` ist diese Abräumkette nicht verdrahtet.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - `docs_io` und `docs_engines` um einen gezielten Widerruf `close_matching(predicate)` (oder `close_root` für die betroffene `RootId` beziehungsweise das konkrete Konto-/Peer-Präfix) ergänzen und diesen zusammen mit `docs::forget_root` und `docs_vault::notify_roots(rt)` in `forget_endpoint` (`locations.rs:56`), `connections::save` (`connections.rs:213`), `gdrive::sign_out` (`gdrive.rs:109`), `share_peers::leave_room` (`share_peers.rs:155`) und `share_device_settings::reset_contact_trust` (`share_device_settings.rs:77`) aufrufen.
  - In `leave_room` und `reset_contact_trust` außerdem `rt.drop_backends` für das jeweilige Raum- beziehungsweise Geräte-Präfix (`share://room/<id>`, `share://<peer>`) ausführen.
  - **Null-Regressions-Nachweis (P1):** Aktive, unveränderte Verbindungen und Freigaben bleiben unberührt; nur explizit vom Nutzer gelöschte, umkonfigurierte, verlassene oder im Vertrauen zurückgesetzte Endpunkte werden sofort sauber geschlossen und in Androids Dokumentauswahl aktualisiert.

---

### R2-4-006 — `conn.forgetHostKey` schließt gepoolte SSH/SFTP-Sitzungen nicht und verfehlt `[host]:port`-, IPv6- und Komma-Einträge in `known_hosts`

- **ID:** `R2-4-006`
- **Parameter:** `P2.4`, `P3.2`, `P3.3`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/domains/host_keys.rs:1–110` (`forget`, `host_key_id`, `remove_line`, `write_known_hosts`)
  - `native/crates/mobile/src/mobile/os/shared/domains/mod.rs:259` (`"conn.forgetHostKey" => host_keys::forget(args)`)
- **Realer Auslösepfad & Auswirkung:**
  1. Laut Modulkommentar (`host_keys.rs:1–3`) soll `conn.forgetHostKey` bewirken, dass das nächste Öffnen der SFTP-Verbindung den Server-Schlüssel erneut abfragt. Tatsächlich nimmt `host_keys::forget(args)` nicht einmal `&Runtime` entgegen (`domains/mod.rs:259`) und ruft weder `rt.drop_backends` noch `docs_engines::close_root` auf. Ist die SFTP-Verbindung bereits im `BackendPool` oder in `SeDocumentsProvider` geöffnet, arbeitet Smart Explorer über die bestehende SSH-Sitzung weiter, ohne den widerrufenen Host-Key neu zu prüfen.
  2. Zum Entfernen des Schlüssels aus `<dataDir>/ssh/known_hosts` implementiert `host_keys.rs:78–92` einen eigenen String-Parser:
     `host_key_id` bildet für Port `!= 22` den String `format!("{}:{}", connection.host, connection.port)` (ohne eckige Klammern!), und `remove_line` prüft `line.split_whitespace().next() == Some(host_id)`.
     Im OpenSSH-`known_hosts`-Standardformat werden Nicht-Standard-Ports und IPv6-Adressen jedoch als `[host]:port` (beziehungsweise kommagetrennte Hostlisten `host1,[host2]:2222`) gespeichert. Dadurch findet `conn.forgetHostKey` Standard-OpenSSH-Einträge für Nicht-Standard-Ports, IPv6-Hosts und Komma-Listen nicht, lässt den Eintrag in `known_hosts` stehen und meldet dennoch Erfolg (`{"removed": false}`).
- **Prüfung auf bestehende Absicherung:**
  - Es gibt keinen nachgelagerten Fallback auf die zentrale SFTP-`known_hosts`-Verwaltung der Storage-Schicht und keinen Pool-Flush auf der Kotlin-Seite (`ConnectionsApi.kt`).
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - `host_keys::forget(rt: &Runtime, args: &Value)` an die gemeinsame `known_hosts`-Entfernungslogik des SFTP-Moduls anbinden (beziehungsweise alle kanonischen Formen `host`, `host:port`, `[host]:port` sowie kommagetrennte Host-Felder unterstützen) und anschließend für alle gespeicherten SFTP-Verbindungen mit identischem `(host, port)` sowohl `rt.drop_backends` als auch die `SeDocumentsProvider`-Engine-Invalidierung aus `R2-4-005` ausführen.
  - **Null-Regressions-Nachweis (P1):** Das JSON-Antwortformat `{"removed": bool}` sowie bestehende `known_hosts`-Dateien bleiben voll kompatibel; sämtliche vom Löschauftrag abweichenden Host-Einträge in `known_hosts` bleiben unangetastet.

---

### R2-4-007 — Fehlender CPU-WakeLock (`TaskKeeper.keepCpuAwake`) für Dateiübertragungen (`fs.*`) und Remote-Befehle (`share.exec`) bei ausgeschaltetem Display

- **ID:** `R2-4-007`
- **Parameter:** `P5.2`, `P4.3`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `android/app/src/main/java/app/smartexplorer/android/service/TaskForegroundService.kt:29–30, 145–161` (`updateCpuWake`)
  - `android/app/src/main/java/app/smartexplorer/android/service/TaskKeeper.kt:75, 82–85` (`keepCpuAwake`, `needsCpu`)
  - `android/app/src/main/java/app/smartexplorer/android/api/FilesApi.kt:315–396, 503` (`transfer`, `delete`, `fetch`, `materialize`, `uploadEdit`, `importUris`)
  - `android/app/src/main/java/app/smartexplorer/android/api/ShareApi.kt:469–477` (`exec`)
  - Gegenstücke mit WakeLock: `api/SyncApi.kt:513–517`, `api/AnalyzeApi.kt:344–347`, `api/ProjectApi.kt:335–340`, `system/WakeKeeper.kt:16–89`
- **Realer Auslösepfad & Auswirkung:**
  1. `TaskForegroundService` hält zwar für jeden aktiven Hintergrundtask eine Foreground-Service-Notification (`dataSync`), akquiriert seinen `PowerManager.PARTIAL_WAKE_LOCK` (`holdCpu`) laut `TaskForegroundService.kt:29–30, 145–161` aber **ausschließlich** dann, wenn `TaskKeeper.needsCpu(tasks)` `true` liefert — also nur für Task-IDs, die explizit über `TaskKeeper.keepCpuAwake(taskId)` angemeldet wurden.
  2. `TaskKeeper.keepCpuAwake` wird im gesamten Kotlin-Code ausschließlich in `SyncApi.kt`, `AnalyzeApi.kt` (für Remote-Ziele) und `ProjectApi.kt` aufgerufen. Weder `FilesApi` (`fs.transfer`, `fs.delete`, `fs.fetch`, `fs.materialize`, `fs.uploadEdit`, `fs.import`) noch `ShareApi.exec` (`share.exec`) rufen `TaskKeeper.keepCpuAwake(taskId)` auf; auf der Rust-Seite emittieren diese Operationen auch kein `wake`-Event an `WakeKeeper`.
  3. Kopiert, verschiebt oder lädt der Nutzer größere Datenmengen über SFTP, SMB, FTP/FTPS, WebDAV, Google Drive, Share oder in einen Tresor und schaltet sich währenddessen das Smartphone-Display aus (Akkubetrieb), geht der Anwendungsprozessor trotz sichtbarer Foreground-Notification in den Doze-/Suspend-Zustand; TCP-/QUIC-/SSH-Keepalives laufen in Timeouts und der Transfer beziehungsweise `share.exec`-Lauf bricht ab.
- **Prüfung auf bestehende Absicherung:**
  - `WakeKeeper.kt` hält einen zweiten `PARTIAL_WAKE_LOCK` nur, solange der Rust-Share-Peer eingehende Server-Ströme bedient (`{"type":"wake"}`), nicht für vom Android-Gerät selbst initiierte SFTP-/SMB-/WebDAV-/GDrive-/Lokale/Tresor-Transfers oder ausgehende `share.exec`-Aufrufe.
  - Ein Android-Foreground-Service allein verhindert ohne `PARTIAL_WAKE_LOCK` ausdrücklich keinen CPU-Suspend nach Display-Off.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `FilesApi.kt` für die Task-startenden Methoden `transfer`, `delete`, `fetch`, `materialize`, `uploadEdit` und `importUris` sowie in `ShareApi.exec` unmittelbar nach Erhalt der `taskId` `TaskKeeper.keepCpuAwake(taskId)` aufrufen (identisch zum Muster in `SyncApi.kt:513–517`, inklusive Freigabe in `TaskKeeper` sobald der Task in den Endzustand wechselt).
  - **Null-Regressions-Nachweis (P1):** Die Berechtigung `android.permission.WAKE_LOCK` ist in `AndroidManifest.xml:27` bereits deklariert; es kommt keine neue Berechtigungsabfrage hinzu, und sobald kein aktiver Task mehr läuft, gibt `TaskForegroundService` den WakeLock wie bisher sofort frei (`TIMEOUT_MS` bleibt als Sicherheitsnetz erhalten).

---

### R2-4-008 — Fehlende SHA-256-Revalidierung vor `PackageInstaller`-Commit, fehlender Semver-Downgrade-Schutz und fehlende Fehler-Eviction im Android-Self-Updater

- **ID:** `R2-4-008`
- **Parameter:** `P3.2`, `P1.1`, `P5.2`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `AGENTS.md` („For staged updates or elevated helper flows, bind every staged executable to an expected SHA-256 and revalidate it immediately before replacement or relaunch. Length checks alone are not sufficient.“)
  - `native/crates/mobile/src/mobile/os/shared/domains/update.rs:1–66` (`update.check`, `update.download`)
  - `android/app/src/main/java/app/smartexplorer/android/update/UpdateStore.kt:12–59` (`ReadyApk`, `readyApk`, `saveReady`)
  - `android/app/src/main/java/app/smartexplorer/android/update/UpdateChecker.kt:156–162, 206–215, 257–267, 291–308` (`onInstallFailed`, `restoreReady`, `installDownloaded`)
  - `android/app/src/main/java/app/smartexplorer/android/update/UpdateInstaller.kt:31–62` (`commit`)
  - `android/app/src/main/AndroidManifest.xml:319–328` (`file_paths` / `LocalFileProvider`)
- **Realer Auslösepfad & Auswirkung:**
  1. `update.download` (`domains/update.rs`) prüft den SHA-256-Hash einmalig beim Herunterladen nach `<cacheDir>/update/smart-explorer-android.apk`, gibt den erwarteten SHA-256-Wert aber nicht in der JSON-Antwort zurück. `UpdateStore` speichert in `SharedPreferences` lediglich `ready_version` und `ready_path` (keinen SHA-256-Digest).
  2. Wird die Installation erst nach Prozessneustart, über den stündlichen `UpdateWorker` (`UpdateChecker.backgroundTick` → `restoreReady`) oder über den Einstellungs-Button ausgelöst, prüft `UpdateInstaller.commit` (`UpdateInstaller.kt:36–41`) vor dem Streamen in `PackageInstaller.Session` (mit `setRequireUserAction(USER_ACTION_NOT_REQUIRED)` ab API 31!) ausschließlich Pfadpräfix und `length > 0L` — **ohne SHA-256-Revalidierung**. Das verletzt die verbindliche Staging-Regel aus `AGENTS.md`.
  3. In `UpdateChecker.restoreReady` (`UpdateChecker.kt:209`) lautet die Versionsprüfung `if (stored.version == BuildConfig.VERSION_NAME)` statt eines Semver-Vergleichs `stored.version <= BuildConfig.VERSION_NAME`. Wurde die App zwischenzeitlich über ADB oder ein neueres Paket auf eine höhere Version aktualisiert als die noch in `UpdateStore` liegende `ready_version`, versucht `backgroundTick` ein Downgrade auf die ältere gecachte APK, scheitert im `PackageInstaller` mit `INSTALL_FAILED_VERSION_DOWNGRADE`, und weil `onInstallFailed` (`UpdateChecker.kt:156–162`) `store.clearReady()` **nicht** aufruft und die Datei nicht löscht, wiederholt der `UpdateWorker` diesen fehlgeschlagenen Installationsversuch jede Stunde endlos (dasselbe passiert bei einer einmalig beschädigten APK im Cache).
- **Prüfung auf bestehende Absicherung:**
  - Androids `PackageManager` erzwingt bei jedem Update Zertifikatsgleichheit mit der installierten App (`android/release-cert.sha256`), sodass keine fremdsignierte APK installiert werden kann, und verhindert auf OS-Ebene ein Versions-Downgrade. Diese OS-Prüfung verhindert jedoch weder die stündliche Endlosschleife bei veralteter/korrupter Cache-APK noch erfüllt sie die `AGENTS.md`-Pflicht zur unmittelbaren SHA-256-Revalidierung vor Übergabe an den Installer.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `domains/update.rs` (`update.download`) den verifizierten `"sha256"`-Hexwert im Ergebnisobjekt zurückgeben, in `UpdateStore` als `ready_sha256` persistieren und in `UpdateInstaller.commit` die Datei in einem Durchlauf beim Kopieren in `session.openWrite(...)` gegen `expectedSha256` hashen — vor `session.fsync(out)` und vor `session.commit(...)` (stimmt der Digest nicht oder fehlt `ready_sha256` aus einem Altbestand vor dem Update, Cache-Eintrag verwerfen und sauber über `update.download` neu laden).
  - In `restoreReady` auf Semver-Ordnung (`compareSemver(stored.version, BuildConfig.VERSION_NAME) <= 0`) prüfen und bei nicht mehr neuerer Version `clearReady()` + `file.delete()` ausführen; in `onInstallFailed` bei nicht-nutzerabgebrochenem Fehler (`status != STATUS_FAILURE_ABORTED`) ebenfalls die gecachte APK invalidieren.
  - **Null-Regressions-Nachweis (P1):** Ein bestehender `UpdateStore`-Eintrag ohne `ready_sha256` wird beim Übergang einmalig still neu geladen, ohne Fehlermeldung und ohne neue Nutzerinteraktion; die stille Selbstaktualisierung ab API 31 (`USER_ACTION_NOT_REQUIRED`) bleibt unverändert erhalten.

---

### R2-4-009 — Permanenter Rust-Arena-Lease-Leak und eingefrorenes `ScreenStillSource` bei `:access`-Prozesstod sowie Handle-/Thread-Leak in `SeDocumentsProvider.openDocument`

- **ID:** `R2-4-009`
- **Parameter:** `P4.3`, `P5.1`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `android/app/src/main/java/app/smartexplorer/android/screen/AccessLink.kt:187–223` (`AccessLink.still`)
  - `android/app/src/main/java/app/smartexplorer/android/screen/ScreenStillSource.kt:47–59` (`ScreenStillSource.poll`)
  - `android/app/src/main/java/app/smartexplorer/android/system/documents/SeDocumentsProvider.kt:150–168` (`SeDocumentsProvider.openDocument`)
- **Realer Auslösepfad & Auswirkung:**
  1. **`AccessLink.still` / `ScreenStillSource`:** Vor jedem Accessibility-Screenshot reserviert `AccessLink.still` (`AccessLink.kt:195–196`) zwei native Speicher-Leases in der Rust-Capture-Arena (`budget.claim(NATIVE_SURFACE)` und `budget.claim(READBACK)`), setzt in `ScreenStillSource.kt:47` `inFlight = true` und sendet einen asynchronen Binder-Aufruf (`AccessProtocol.STILL`) mit einem Callback-Binder an den separaten Prozess `:access`. Stirbt der `:access`-Prozess nach erfolgreichem `transact` (z. B. durch Androids Low-Memory-Killer oder eine Ausnahme während `AccessibilityService.takeScreenshot`), wird `callback` niemals aufgerufen, weil weder `binder.linkToDeath(...)` noch ein Timeout registriert ist. Folge: `hardware.close()` und `software.close()` laufen nie (permanenter Slot-/Byte-Budget-Leak in der Rust-Capture-Arena), und `ScreenStillSource.inFlight` bleibt dauerhaft `true`, sodass für die gesamte laufende Fernsteuerungssitzung kein einziges Standbild mehr aufgenommen wird.
  2. **`SeDocumentsProvider.openDocument`:** In `SeDocumentsProvider.kt:153–167` wird zuerst das native Dokument-Handle `val handle = backend.open(...)` geöffnet und `val thread = HandlerThread("se-doc-$handle").apply { start() }` gestartet. Anschließend ruft Zeile 161 `app.getSystemService(StorageManager::class.java).openProxyFileDescriptor(...)` in einem `try`-Block auf, der **nur `IOException`** fängt (`catch (e: IOException)`). Ist `getSystemService(StorageManager::class.java)` `null` oder wirft `openProxyFileDescriptor` eine `RuntimeException` (`SecurityException`, `IllegalStateException` bei AppFuse-Mountfehlern), werden weder `backend.release(handle)` noch `thread.quitSafely()` ausgeführt. Ein geleaktes Schreib-/Lese-Handle in `docs_io::HANDLES` hält die zugehörige `MountEngine` dauerhaft offen und leakt pro Fehlschlag einen lebenden `HandlerThread`.
- **Prüfung auf bestehende Absicherung:**
  - `AccessLink.still` fängt synchrone `Throwable` beim Senden (`lines 217–219`) und `sent != true` (`lines 220–222`) ab, besitzt aber keinen Schutz für den Zeitraum *nach* Annahme des One-Way-/Async-Binder-Aufrufs durch `:access`.
  - `SeDocumentsProvider.core(...)` wird in `openDocument` nicht verwendet; `ProxyFileCallback.onRelease()` wird vom System nur aufgerufen, wenn `openProxyFileDescriptor` erfolgreich einen `ParcelFileDescriptor` erzeugt hat.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `AccessLink.still` vor dem `transact` einen `IBinder.DeathRecipient` auf dem Ziel-Binder (sowie ein begrenztes Watchdog-Timeout, z. B. 10 Sekunden) registrieren, der über `answered.compareAndSet(false, true)` garantiert einmalig `software.close()`, `hardware.close()` und `done(null)` ausführt und sich bei regulärer Antwort per `unlinkToDeath` abmeldet.
  - In `SeDocumentsProvider.openDocument` `val storage = app.getSystemService(StorageManager::class.java) ?: throw IOException("Kein StorageManager")` prüfen und im `catch (t: Throwable)`-Block ausnahmslos `backend.release(handle)` sowie `thread.quitSafely()` ausführen (`RuntimeException` nach dem Cleanup weiterwerfen oder als `FileNotFoundException`/`IllegalStateException` gemäß `DocumentsProvider`-Vertrag abbilden).
  - **Null-Regressions-Nachweis (P1):** Erfolgreiche Screenshot- und Dokumentzugriffe bleiben unverändert; Fehler- und Prozessabsturzpfade geben alle nativen Leases, Handles und Threads zuverlässig frei.

---

### R2-4-010 — `install-linux.sh` prüft `release-manifest.sig` nicht und fällt bei transienten Downloadfehlern still auf ein unsigniertes Quellarchiv samt Root-Paketinstallation zurück

- **ID:** `R2-4-010`
- **Parameter:** `P3.1`, `P3.2`, `P1.1`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `install-linux.sh:9–10` (`RELEASE_TAG`, `REQUIRE_RELEASE_ASSETS` Default `0`)
  - `install-linux.sh:128–129` (`RAW_BASE_URL`, `SRC_ARCHIVE_URL`)
  - `install-linux.sh:266–311` (`install_system_packages` mit `as_root apt-get`/`dnf`/`pacman`/`zypper`)
  - `install-linux.sh:364–420` (`release_assets_available`, `use_release_assets`, `verify_payload_sha256`)
  - `install-linux.sh:434–461, 696–712` (`prepare_source_build`, stiller Fallback von Release-Assets auf Source-Build)
  - Gegenstück: `native/publish-release-assets.ps1:39, 109–172` & `docs/RELEASING.md:363–391` (`release-manifest` + `release-manifest.sig`, Ed25519-Public-Key `1a3cc5ff345526a71e5624165b47cfc27f766af707093bfb6aed28cefba0cd6b`)
- **Realer Auslösepfad & Auswirkung:**
  1. Im Gegensatz zu Android-APKs (Zertifikatsprüfung durch den OS-`PackageInstaller`) besitzen Linux-ELF-Binärdateien keine Betriebssystem-Codesignatur. `docs/RELEASING.md:363–391` führt deshalb das Ed25519-signierte Paar `release-manifest` + `release-manifest.sig` ein.
  2. `install-linux.sh` (`lines 364–420`) lädt jedoch ausschließlich die einzelnen Binärdateien und deren unsignierte `.sha256`-Begleitdateien vom identischen Basis-URL `$BASE_URL` herunter und ignoriert `release-manifest` sowie `release-manifest.sig` vollständig. Ein kompromittierter Mirror, ein umgeleiteter `SMART_EXPLORER_REPO`-Parameter oder ein kompromittiertes Release-Asset ohne gültigen Ed25519-Signaturschlüssel wird ohne Warnung installiert und ausgeführt (`"$bundle_source/smart_explorer_updater" --install-bundle ...`, Zeile 693, sowie anschließend als `root` über `as_root "$CLI_BIN" rdp host-setup --system firewall-peer`, Zeile 619!).
  3. Scheitert einer der bis zu acht `fetch_optional`-Abrufe in `release_assets_available` (z. B. durch einen einzelnen HTTP-502/503-Fehler des GitHub-CDN), wechselt `install-linux.sh:696–712` wegen `SMART_EXPLORER_REQUIRE_RELEASE_ASSETS=0` automatisch in den Quellcode-Fallback: Es fordert plötzlich `sudo`/`doas`/`su`-Root-Rechte zur systemweiten Installation von Compiler- und X11/Wayland-Entwicklerpaketen an (`install_system_packages`) und lädt ein völlig ungeprüftes, unsigniertes Branch-Archiv (`refs/heads/main.tar.gz`) ohne jeglichen Hash- oder Signaturabgleich herunter (`prepare_source_build`, Zeile 441).
- **Prüfung auf bestehende Absicherung:**
  - `verify_payload_sha256` (`lines 397–420`) prüft nur die Transport-Konsistenz zwischen Datei und gleichnamiger `.sha256`-Datei vom selben Server, nicht die kryptographische Signatur des Release-Schlüssels.
  - `smart_explorer_updater --install-bundle` (`line 693`) erhält die lokalen Staging-Hashes als Kommandozeilenargument von `install-linux.sh` selbst berechnet (`sha256sum "$bundle_source/..."`, Zeilen 659–661), prüft dort also ebenfalls nicht gegen `release-manifest.sig`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `release_assets_available` zusätzlich `release-manifest` und `release-manifest.sig` herunterladen und in `use_release_assets` vor dem ersten `chmod +x` / Programmstart die Ed25519-Signatur gegen den fest im Skript hinterlegten Public Key `1a3cc5ff345526a71e5624165b47cfc27f766af707093bfb6aed28cefba0cd6b` prüfen (über `openssl pkeyutl -verify -pubin -rawin`, das auf nahezu allen Linux-Distributionen mit OpenSSL ≥ 3.0 vorinstalliert ist; fehlt `openssl`, klar dokumentierter Fallback oder Abbruch bei vorhandenem `release-manifest` mit ungültiger Signatur analog zu `docs/RELEASING.md:389–390`) sowie Größe und SHA-256 jedes heruntergeladenen Linux-Assets exakt gegen die Zeile in `release-manifest` abgleichen.
  - Einen lokalen/netzwerkseitigen Source-Build aus `refs/heads/$REF.tar.gz` nur noch bei ausdrücklichem Opt-in-Flag `--from-source` (oder lokalem Git-Checkout mit explizitem Flag) ausführen statt still bei einem fehlgeschlagenen HTTP-Download von Release-Assets in eine Root-Paketinstallation und ein unsigniertes `tar.gz` zu wechseln.
  - **Null-Regressions-Nachweis (P1):** Der Standard-Aufruf `install-linux.sh` (inklusive `--cli-only`, `--no-gui-start`, `--with-fuse`, `--with-desktop`, `--dry-run`) funktioniert für alle aktuellen GitHub-Releases ab `v0.5.193` ohne zusätzliche Parameter oder Nutzerabfragen weiter und vermeidet unerwartete `sudo`-Prompts bei kurzzeitigen Netzwerkfehlern.

---

### R2-4-011 — Ungeprüfter Compiler-/Linker-Download ohne Hash- oder Signaturprüfung in `native/publish-linux-feed-wsl.sh`

- **ID:** `R2-4-011`
- **Parameter:** `P3.1`, `P3.2`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/publish-linux-feed-wsl.sh:61–64, 69–78` (`zig_version="0.16.0"`, `use_system_linkers`)
  - `native/publish-linux-feed-wsl.sh:279–308` (`download_zig`)
  - Gegenstück mit Hash-Pinning: `native/publish-update.ps1:194–216` (`fetch-dokany-runtime.ps1`, `fetch-ffmpeg-runtime.ps1`)
- **Realer Auslösepfad & Auswirkung:**
  1. Wird `native/publish-linux-feed-wsl.sh` ohne `SMART_EXPLORER_SYSTEM_LINKERS=1` auf einem Linux- oder WSL2-System ohne vorinstalliertes `zig` ausgeführt (`use_system_linkers=0`, `bootstrap_zig=1`), lädt `download_zig()` (`lines 290–294`) `https://ziglang.org/download/$zig_version/zig-x86_64-linux-$zig_version.tar.xz` herunter, entpackt das Archiv nach `~/.local/zig` und führt `$dir/zig` unmittelbar als C-Compiler und Linker (`zigcc-gnu`, `zigcc-musl`, `zigar`) für die Release-Binärdateien aus.
  2. Es erfolgt **weder eine SHA-256-Prüfung gegen einen gepinnten Digest noch eine Minisign-Signaturprüfung** des heruntergeladenen Zig-Archivs. Zudem verbleibt ein halb heruntergeladenes oder manipuliertes Archiv dauerhaft unter `$zig_root`. Bei Kompromittierung des Download-Endpunkts oder Override von `SMART_EXPLORER_ZIG_VERSION` fließt ungeprüfter Fremdcode direkt in den Build-Host und die erzeugten Linux-Binärdateien ein.
- **Prüfung auf bestehende Absicherung:**
  - Im aktuellen GitHub-Actions-Release-Workflow (`.github/workflows/release.yml:267, 311`) wird `SMART_EXPLORER_SYSTEM_LINKERS=1` gesetzt, sodass CI die signierten Ubuntu-APT-Pakete (`gcc`, `musl-gcc`) statt `download_zig()` verwendet. Das Skript selbst hält den Zig-Bootstrap jedoch als aktiven Standardpfad (`use_system_linkers=0`) für WSL2 und direkte Aufrufe vor.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Für die gepinnte Standardversion `zig_version="0.16.0"` den offiziellen SHA-256-Digest von `zig-x86_64-linux-0.16.0.tar.xz` fest im Skript hinterlegen (und für eine abweichende `SMART_EXPLORER_ZIG_VERSION` ein explizites `SMART_EXPLORER_ZIG_SHA256` verlangen), in eine temporäre Datei herunterladen, `sha256sum` vor `tar -xf` verifizieren und erst nach erfolgreicher Prüfung atomar nach `$dir` verschieben.
  - **Null-Regressions-Nachweis (P1):** Weder der CI-Pfad (`SMART_EXPLORER_SYSTEM_LINKERS=1`) noch reguläre WSL2-Läufe mit der gepinnten Zig-Version benötigen neue Tools oder manuelle Schritte.

---

### R2-4-012 — Nicht-atomare Veröffentlichungsreihenfolge (`git push` von `main` und Tag vor Asset-Upload) sowie fehlende `$LASTEXITCODE`-Prüfung in `publish-release-assets.ps1`

- **ID:** `R2-4-012`
- **Parameter:** `P5.2`, `P4.1`
- **Schweregrad:** `K1`
- **Code-Beleg:**
  - `native/publish-release-assets.ps1:51, 179–188` (`SOURCE_SHA`, `git rev-parse`, `git ls-remote --tags`)
  - `native/publish-release-assets.ps1:235–236` (`se.exe --version` ohne `$LASTEXITCODE`-Prüfung)
  - `native/publish-release-assets.ps1:260–331` (Schritt 4 `git commit`/`tag`/`push` vor Schritt 5 `gh release create --draft` und Asset-Upload)
  - `.github/workflows/release.yml:70–85` (`plan`-Job: Source-Drift-Check und `Action -ne "Bump"`-Sperre)
- **Realer Auslösepfad & Auswirkung:**
  1. In `publish-release-assets.ps1:264–281` (Schritt 4) werden der Release-Commit auf `origin/main` und das unveränderliche Git-Tag `refs/tags/vX.Y.Z` **vor** dem Anlegen des GitHub-Release-Drafts und **vor** dem Hochladen der 28 Release-Assets (Schritt 5, Zeilen 287–312) auf `origin` gepusht.
  2. Scheitert anschließend `gh release create --draft` beim Upload einer der 28 großen Binärdateien (transientes GitHub-HTTP-502/504/Netzwerk-Reset), die Digest-Prüfung (Zeilen 294–309), `gh release edit --draft=false` (Zeile 312) oder der 5-Minuten-CDN-Check auf `version.txt` (Zeile 322), steht das Repository in einem blockierten Zwischenzustand:
     - `origin/main` trägt bereits den Versions-Commit `vX.Y.Z`, und `refs/tags/vX.Y.Z` existiert bereits unveränderlich auf GitHub, während das GitHub Release fehlt oder als unvollständiger Draft zurückbleibt (der `finally`-Block in Zeile 325 räumt Drafts nur bei `$dryRun` auf).
     - Ein erneuter Dispatch von `.github/workflows/release.yml` zur Wiederholung der Publikation desselben getaggten Kandidaten (wie in `AGENTS.md` für transiente Infrastrukturfehler vorgeschrieben) scheitert bereits im `plan`-Job: Mit der ursprünglichen `source_sha` wirft `release.yml:74` `Release source drift`, und selbst mit der neuen `main`-SHA wirft `release.yml:82` `Expected a new patch version` (`Annahme:` `Resolve-ReleasePlan` in der außerhalb unseres Lese-Scopes liegenden `native/release-version.ps1` meldet für einen bereits getaggten Commit `Tagged` statt `Bump`) sowie `publish-release-assets.ps1:185` `$tag already exists; tags are immutable`.
  3. Zusätzlich prüft `publish-release-assets.ps1:185` (`if (-not $dryRun -and (git ls-remote --tags origin "refs/tags/$tag"))`) `$LASTEXITCODE` nicht: Schlägt `git ls-remote` wegen eines kurzzeitigen Netzwerkfehlers mit leerer Standardausgabe fehl, wertet PowerShell die leere Ausgabe als `$false` und überspringt die Tag-Existenzprüfung stillschweigend. Ebenso fehlt die `$LASTEXITCODE`-Prüfung nach `& (Join-Path $feed "se.exe") --version` in Zeile 235 sowie die Formatprüfung von `$source` in Zeile 51.
- **Prüfung auf bestehende Absicherung:**
  - `dry_run=true` prüft den Upload vorab auf einem Test-Draft, schützt aber nicht vor transienten GitHub-Upload-/API-Fehlern während des anschließenden echten Laufs (`dry_run=false`).
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Entweder die 28 verifizierten und signierten Assets zuerst in einen Draft mit `--target $source` hochladen und alle 28 Remote-Digests über `gh api` bestätigen, bevor `git push origin HEAD:refs/heads/main`, `git push origin refs/tags/$tag` und `gh release edit $tag --target <releaseCommitSha> --draft=false --latest` ausgeführt werden (inklusive Löschen eines nicht veröffentlichten fehlerhaften Drafts im Fehlerfall), **und/oder** in `release.yml` + `publish-release-assets.ps1` einen idempotenten Publikations-Wiederaufnahmepfad unterstützen, wenn `origin/main` und `refs/tags/vX.Y.Z` bereits auf dem exakten Release-Commit stehen, aber noch kein veröffentlichtes (`draft == false`) GitHub Release mit allen 28 verifizierten Assets existiert.
  - Nach `git rev-parse`, `git ls-remote --tags` und `se.exe --version` jeweils explizit `if ($LASTEXITCODE -ne 0) { throw ... }` prüfen und `$source -match '^[0-9a-f]{40}$'` direkt am Skriptanfang validieren.
  - **Null-Regressions-Nachweis (P1):** Der reguläre `workflow_dispatch`-Ablauf (`source_sha`, `dry_run`) und das Layout aller 28 veröffentlichten Assets bleiben unverändert; transiente GitHub-Uploadfehler zwingen nicht mehr zu einer unnötigen neuen Patch-Version.

---

### R2-4-013 — Unescaped `$INSTDIR` im PowerShell-Firewall-Filter und unerlaubter UAC-Prompt bei stiller Deinstallation in `native/installer.nsi`

- **ID:** `R2-4-013`
- **Parameter:** `P1.1`, `P3.1`, `P5.2`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `native/installer.nsi:102` (`Page directory` — frei wählbares Installationsverzeichnis `$INSTDIR`, Standard `%LOCALAPPDATA%\Programs\Smart Explorer`)
  - `native/installer.nsi:213` (`QuietUninstallString` = `'"$INSTDIR\Uninstall.exe" /S'`)
  - `native/installer.nsi:418–424, 435–437` (`IfSilent`-Schutz beim Entfernen von `SmartExplorerExecAccounts`)
  - `native/installer.nsi:450–460` (Firewall-Regelprüfung via `powershell.exe` und Entfernung via `ExecShell "runas"`)
- **Realer Auslösepfad & Auswirkung:**
  1. In `installer.nsi:455` übergibt die Deinstallation `$INSTDIR` unescaped in ein einfach quotiertes PowerShell-Literal und den Wildcard-Operator `-like`:
     `Where-Object { $$_.Program -like '$INSTDIR\*' }`
     Enthält der Windows-Benutzername (und damit `%LOCALAPPDATA%`) oder der auf `Page directory` gewählte Pfad ein Apostroph `'` (z. B. `C:\Users\O'Connor\AppData\Local\Programs\Smart Explorer`) oder eckige Klammern `[` / `]` (PowerShell-Wildcard-Zeichenklasse), bricht der PowerShell-Befehl mit Syntaxfehler (beziehungsweise bei gezielt gewähltem Verzeichnisnamen mit PowerShell-Befehlsinjektion im Benutzerkontext) oder falschem Wildcard-Match auf Exitcode 1 ab — die Firewall-Regeln der Installation bleiben bei der Deinstallation ungelöscht zurück.
  2. Direkt darunter (`installer.nsi:458–459`) ruft die Deinstallation ohne `IfSilent`-Prüfung `ExecShell "runas" "$SYSDIR\cmd.exe" ...` auf. Wird Smart Explorer über `QuietUninstallString` (`"Uninstall.exe" /S`, z. B. durch Softwareverteilung/Winget/Skripte) still deinstalliert, öffnet Zeile 459 einen interaktiven Windows-UAC-Bestätigungsdialog und bricht damit das in `installer.nsi:121–122, 333, 344, 418–419` dokumentierte Versprechen, bei `/S` niemals versteckte UAC-Abfragen auszulösen.
- **Prüfung auf bestehende Absicherung:**
  - Bei der Installation (`installer.nsi:124`) und beim Kontodienst-Uninstall (`installer.nsi:424`) ist `IfSilent` vorhanden; einzig beim Firewall-Uninstall (`lines 458–459`) wurde `IfSilent` vergessen.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - `$INSTDIR` nicht per String-Interpolation in den PowerShell-Quelltext einbetten, sondern als Umgebungsvariable oder separates Argument übergeben und mit `.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)` statt `-like` vergleichen (z. B. `-Command "$p = [IO.Path]::TrimEndingDirectorySeparator($args[0]) + '\'; if (Get-NetFirewallRule -DisplayName 'Smart Explorer*' -ErrorAction SilentlyContinue | Get-NetFirewallApplicationFilter | Where-Object { $_.Program -and $_.Program.StartsWith($p, [StringComparison]::OrdinalIgnoreCase) }) { exit 0 } else { exit 1 }" -args "$INSTDIR"`).
  - Vor `ExecShell "runas"` in Zeile 459 `IfSilent firewall_rules_silent 0` prüfen und im Silent-Fall analog zu Zeile 436 nur eine `DetailPrint`-Notiz schreiben.
  - **Null-Regressions-Nachweis (P1):** Interaktive Deinstallationen auf Standardpfaden verhalten sich identisch; Benutzerprofile mit Apostroph/Klammern und stille Deinstallationen (`/S`) funktionieren fehler- und promptfrei.

---

### R2-4-014 — Überschreiben benutzerdefinierter `update_source.txt`, fehlendes Shell-Quoting in `su -c` und unquotiertes `.desktop`-`Exec=` in `install-linux.sh`

- **ID:** `R2-4-014`
- **Parameter:** `P1.1`, `P3.1`, `P6.1`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `install-linux.sh:218–219, 619` (`as_root` mit `su -c "$(printf '%s ' "$@")"` und Aufruf `as_root "$CLI_BIN" rdp host-setup --system firewall-peer`)
  - `install-linux.sh:471–486` (`update_source.txt` wird bei `CLI_ONLY != 1` bedingungslos überschrieben; Vergleich mit `native/installer.nsi:178–183`)
  - `install-linux.sh:500–511` (`Exec=$APP_BIN` in `smart-explorer.desktop`)
- **Realer Auslösepfad & Auswirkung:**
  1. **Verlust angepasster Update-Quellen (`P1.1`, `P6.1`):** Während der Windows-Installer (`installer.nsi:182–183`: `IfFileExists "$INSTDIR\update_source.txt" +2 0`) und der `--cli-only`-Zweig (`install-linux.sh:478–480`) eine bestehende `update_source.txt` ausdrücklich bewahren, überschreibt der Standard-Desktop-Lauf von `install-linux.sh` (`lines 471–476`) `$INSTALL_DIR/update_source.txt` bei jeder Neuinstallation oder Reparatur bedingungslos mit `$UPDATE_SOURCE`. Individuell konfigurierte Feed-URLs gehen verloren.
  2. **Unquotiertes `su -c` als `root` (`P3.1`, `P5.2`):** Auf Linux-Systemen ohne `sudo` und `doas` baut `as_root` (`lines 218–219`) die Befehlszeile mit `su -c "$(printf '%s ' "$@")"` ohne jegliches Shell-Quoting zusammen. In Zeile 619 wird `as_root "$CLI_BIN" rdp host-setup --system firewall-peer` aufgerufen, wobei `$CLI_BIN` aus `$SMART_EXPLORER_INSTALL_DIR` oder `$HOME` abgeleitet ist. Enthält der Pfad Leerzeichen oder Shell-Metazeichen, scheitert der Aufruf oder führt beliebige Shell-Befehle mit `root`-Rechten aus.
  3. **Unquotiertes `Exec=` in `.desktop` (`P5.2`):** `Exec=$APP_BIN` (`line 505`) setzt den Pfad ohne Anführungszeichen in `smart-explorer.desktop`. Enthält `$HOME` oder `$SMART_EXPLORER_INSTALL_DIR` ein Leerzeichen, trennt der Desktop-Launcher gemäß freedesktop.org Desktop Entry Specification den Programmnamen am Leerzeichen ab und der App-Start aus dem Anwendungsmenü schlägt fehl.
- **Prüfung auf bestehende Absicherung:**
  - Für `sudo` und `doas` (`lines 214–217`) übergibt `as_root` `"$@"` korrekt als Array; nur der `su`-Zweig verliert die Argumentgrenzen.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `install-linux.sh:471–486` auch im Desktop-Modus (`CLI_ONLY != 1`) eine bereits vorhandene, nicht-leere `$INSTALL_DIR/update_source.txt` unangetastet lassen (paritätisch zu `installer.nsi:182`).
  - Im `su`-Zweig von `as_root` die Argumente nicht in den Befehlscode interpolieren, sondern über positionale Parameter übergeben: `su root -c 'exec "$@"' sh "$@"`.
  - In `smart-explorer.desktop` den Pfad gemäß Desktop-Entry-Spezifikation quotieren (`\` → `\\`, `"` → `\"`, `` ` `` → `` \` ``, `$` → `\$`, umschlossen von `"..."`) und Zeilenumbrüche in `$APP_BIN` abweisen.
  - **Null-Regressions-Nachweis (P1):** Standardinstallationen unter `~/.local/opt/smart-explorer` und `/usr/libexec/smart-explorer` bleiben unverändert; bestehende `update_source.txt`-Anpassungen und Pfade mit Leerzeichen bleiben erhalten.

---

### R2-4-015 — Asymmetrischer Symlink-/Reparse-Point-Schutz für `$Image` und `$PolicyFile` in `install-login-service.ps1` und `install-login-service.sh`

- **ID:** `R2-4-015`
- **Parameter:** `P3.1`, `P6.1`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `native/install-login-service.ps1:262–278` (`$Image` und `$PolicyFile` ohne `Assert-NoRedirect`) gegenüber `install-login-service.ps1:288, 300` (`Assert-NoRedirect $keySource`, `Assert-NoRedirect $networkSource`)
  - `native/install-login-service.sh:188, 204` (`install ... "$image"` und `open(source, 'rb')` ohne Symlink-/Ancestry-Schutz) gegenüber `install-login-service.sh:213, 226` (`os.open(..., os.O_RDONLY | os.O_NOFOLLOW)`)
- **Realer Auslösepfad & Auswirkung:**
  1. Beide Login-Service-Installer laufen mit höchsten Systemrechten (`Administrator`/`SYSTEM` unter Windows, `root` unter Linux) und schützen `$MachineIdentityFile` sowie `$NetworkFile` gezielt gegen Reparse-Point- und Symlink-Umleitung (`Assert-NoRedirect` beziehungsweise `O_NOFOLLOW`).
  2. Für die beiden übrigen Eingabepfade `$Image` / `$image` und `$PolicyFile` / `$policy` fehlt genau dieser Schutz in beiden Skripten:
     - Unter Windows öffnet `install-login-service.ps1:262, 273` `$Image` und `$PolicyFile` direkt als Administrator ohne vorheriges `Assert-NoRedirect`, sodass NTFS-Junctions/Symlinks in übergeordneten Verzeichnissen auf fremde lokale Dateien, Named Pipes oder UNC-Ziele umleiten können (bei `$PolicyFile` existiert anders als bei `$Image` auch kein erwarteter SHA-256-Parameter).
     - Unter Linux folgen `install -m 0555 ... "$image"` (`install-login-service.sh:188`) und `open(source, 'rb')` (`line 204`) symbolischen Links als `root`.
- **Prüfung auf bestehende Absicherung:**
  - Beim automatischen `SelfInstall`/`self-install`-Pfad aus Smart Explorer heraus legt der privilegierte Aufrufer laut Dateikopf (`install-login-service.ps1:4–5`, `install-login-service.sh:5–6`) ein eigenes Administrator-/Root-Verzeichnis an; beim ebenfalls unterstützten administrativen CLI-Aufruf (`Install` / `install`) liegen die übergebenen Pfade jedoch typischerweise in Arbeitsverzeichnissen außerhalb von `/usr/libexec` beziehungsweise `%ProgramFiles%`. Zudem validiert `--login-install-validate` das JSON-Schema von `policy.json`, verhindert aber kein Symlink-Folgen beim Lesen durch `root`/Administrator.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `install-login-service.ps1` vor Zeile 262 `Assert-NoRedirect $Image` und vor Zeile 273 `Assert-NoRedirect $PolicyFile` aufrufen (sowie `$PolicyFile` mit `[IO.FileShare]::Read` wie `$Image` und `$networkSource` öffnen).
  - In `install-login-service.sh` `$policy` in Zeile 204 ebenfalls mit `os.open(source, os.O_RDONLY | os.O_NOFOLLOW)` (und Prüfung `stat.S_ISREG`) öffnen sowie vor Zeile 188 prüfen, dass `[[ ! -L $image && -f $image ]]` gilt.
  - **Null-Regressions-Nachweis (P1):** Reguläre Dateiargumente für `SelfInstall`/`self-install` und administrative `Install`/`install`-Aufrufe funktionieren unverändert weiter; lediglich Symlink- und Reparse-Point-Umleitungen auf Eingabepfaden werden konsistent wie bei `machine-key.json` und `gateway-network.json` abgewiesen.

---

### R2-4-016 — Unvollständige `se-mcp-launcher`-Verifikation in `publish-linux-feed-wsl.sh` und ungeprüfte `jniLibs`-Altbestände in `android/build-release-apk.sh`

- **ID:** `R2-4-016`
- **Parameter:** `P5.2`, `P6.1`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `native/publish-linux-feed-wsl.sh:698–718` (`--write-version`-Pflichtdateiliste und `sha256sum -c`)
  - `native/publish-linux-feed-wsl.sh:753–762, 777–787` (Pre-Swap- und Post-Swap-`sha256sum -c` auf `$feed_install` und `$feed`)
  - `android/build-release-apk.sh:347–360, 405–415` (`build_apk` Kopieren nach `$jni_libs` ohne Bereinigung fremder Unterordner/Dateien; `verify_apk` prüft nur Mindestmenge statt exakter Menge der nativen Bibliotheken)
- **Realer Auslösepfad & Auswirkung:**
  1. In `publish-linux-feed-wsl.sh` wurden beim Hinzufügen des vierten Feed-Programms `se-mcp-launcher` / `se-mcp-launcher.exe` die Erstellung (Zeilen 542, 584, 588) und `verify_windows_manifest` (Zeile 668) aktualisiert, drei nachgelagerte Transaktionsprüfungen jedoch vergessen: Weder die `--write-version`-Pflichtprüfung (Zeilen 698–718) noch die Kopie-Verifikation auf `$feed_install` unmittelbar vor dem atomaren Verzeichnistausch (Zeilen 753–762) noch die Abschlussverifikation auf `$feed` (Zeilen 777–787) prüfen `se-mcp-launcher`, `se-mcp-launcher.sha256`, `se-mcp-launcher.exe` und `se-mcp-launcher.exe.sha256`.
  2. In `android/build-release-apk.sh:347–360` schreibt `build_apk` nach `android/app/src/main/jniLibs/<abi>/libsmart_explorer_android.so`, ohne zuvor `jniLibs` von etwaigen Altdateien oder fremden ABI-Ordnern zu bereinigen (`rm -rf -- "$jni_libs"` fehlt). Anschließend prüft `verify_apk` (`lines 405–415`) nur, ob `lib/arm64-v8a/libsmart_explorer_android.so` und `lib/x86_64/libsmart_explorer_android.so` im ZIP enthalten sind, nicht aber, ob zusätzliche veraltete oder nicht 16-KB-ausgerichtete `.so`-Dateien unter `lib/` mitverpackt wurden.
- **Prüfung auf bestehende Absicherung:**
  - Im GitHub-Actions-Workflow (`.github/workflows/release.yml`) laufen `linux` und `android` auf frischen Runner-Checkouts, und `publish-release-assets.ps1:228–232` prüft `se-mcp-launcher` sowie `se-mcp-launcher.exe` vor der Veröffentlichung. Bei direkten oder lokalen Aufrufen der beiden Leaf-Skripte greifen diese nachgelagerten CI-Schritte jedoch nicht.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `publish-linux-feed-wsl.sh:698–718, 753–762, 777–787` `se-mcp-launcher`, `se-mcp-launcher.sha256`, `se-mcp-launcher.exe` und `se-mcp-launcher.exe.sha256` in alle drei Prüfschleifen aufnehmen.
  - In `android/build-release-apk.sh` zu Beginn von `build_apk` `rm -rf -- "$jni_libs"` ausführen und in `verify_apk` (`lines 405–415`) sicherstellen, dass alle `lib/*/*.so`-Einträge im APK ausschließlich zu den erwarteten ABIs (`arm64-v8a`, `x86_64`) gehören und keine unerwarteten `.so`-Dateien im Release-APK liegen.
  - **Null-Regressions-Nachweis (P1):** Für reguläre Builds ändert sich kein Ausgabeartefakt; fehlerhafte oder verschmutzte Staging-Zustände werden deterministisch erkannt.

---

### R2-4-017 — Bedingungsloses `ctx.keep_names_private()` in `fs.folderPreview` unterdrückt Fortschrittsanzeigen und verfälscht Fehlermeldungen außerhalb von Tresoren

- **ID:** `R2-4-017`
- **Parameter:** `P5.2`, `P6.1`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/fs_edit.rs:167–208` (`folder_preview` setzt in Zeile 171 bedingungslos `ctx.keep_names_private()` und ruft in Zeile 188 `ctx.message(...)` auf)
  - `native/crates/mobile/src/mobile/core/tasks.rs:84–89, 150–156, 182–187` (`TaskCtx::message` verwirft Meldungen bei `names_private`; `finish_error` ersetzt Nicht-Cancel-Fehler durch `"Die Aktion im Tresor ist fehlgeschlagen."`)
  - `native/crates/mobile/src/mobile/os/shared/runtime.rs:357–363` (`spawn_task` protokolliert bei `names_private` ebenfalls `"Die Aktion im Tresor ist fehlgeschlagen."`)
- **Realer Auslösepfad & Auswirkung:**
  1. Vor dem Kopieren oder Verschieben von Ordnern mit Namenskonflikten startet die Android-App `fs.folderPreview`. In `fs_edit.rs:171` ruft der Task-Worker **unabhängig vom Speicherort** als erste Anweisung `ctx.keep_names_private()` auf.
  2. Weil `TaskCtx::message` (`tasks.rs:84–89`) jede Statusmeldung verwirft, sobald `names_private == true` gesetzt ist, wird der extra in `fs_edit.rs:188–203` formatierte Zählfortschritt (`"Bisher X neu, Y gleichnamig"` — der ohnehin nur Zahlen und keinerlei Dateinamen enthält!) niemals an die UI ausgeliefert.
  3. Tritt beim Vorab-Zählen auf lokalem Speicher, SFTP, SMB, WebDAV, FTP, Google Drive oder Share ein Verbindungs- oder Berechtigungsfehler auf, ersetzt `tasks.rs:182–187` die echte Ursache (etwa `"Verbindung abgelehnt"` oder `"Zugriff verweigert"`) durch die irreführende Meldung `"Die Aktion im Tresor ist fehlgeschlagen."`, obwohl überhaupt kein Tresor beteiligt ist.
- **Prüfung auf bestehende Absicherung:**
  - In `transfer_run.rs` wird `keep_names_private()` nur gesetzt, wenn Quelle oder Ziel tatsächlich ein Tresor (`LocKind::Vault`) ist; in `fs_edit.rs:171` fehlt genau diese Bedingung.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `fs_edit.rs:165–172` vor `spawn_task` prüfen, ob `destination` oder eines der `sources` ein Tresor-Pfad (`loc.is_vault()`) ist, und `ctx.keep_names_private()` ausschließlich dann aktivieren, wenn mindestens ein Tresor beteiligt ist.
  - **Null-Regressions-Nachweis (P1):** Für Tresor-Operationen bleibt der Dateinamenschutz unverändert aktiv; für alle Nicht-Tresor-Speicherorte erscheinen wieder korrekte Fortschrittszähler und präzise Fehlermeldungen.

---

### R2-4-018 — Sechs Vertrags- und Funktionsparitätslücken zwischen Rust `mobile/` und Kotlin `api/` / `screen/`

- **ID:** `R2-4-018`
- **Parameter:** `P6.1`, `P6.3`, `P2.4`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  1. `native/crates/mobile/src/mobile/os/shared/fs_list.rs:60` (`let read_only = loc.kind == LocKind::Zip;`)
  2. `android/app/src/main/java/app/smartexplorer/android/api/SyncApi.kt:61–119` (`SyncJob`) gegenüber `native/crates/mobile/src/mobile/os/shared/domains/job_json.rs:93–95` (`kind`, `vaultSiteA`, `vaultSiteB`)
  3. `android/app/src/main/java/app/smartexplorer/android/api/ShareApi.kt:264–270` (`ExecResult`) gegenüber `native/crates/mobile/src/mobile/os/shared/domains/share_exec_stream.rs:219–229` (`signal`, `header`)
  4. `android/app/src/main/java/app/smartexplorer/android/screen/RunningApps.kt:20–24` (`usageAccess`) gegenüber `android/app/src/main/java/app/smartexplorer/android/system/StorageStatsAccess.kt:110–118` (`hasUsageAccess`)
  5. `native/crates/mobile/src/mobile/os/shared/edits.rs:333–349` (`fs.uploadEdit` Modus `"overwrite"`)
  6. `native/crates/mobile/src/mobile/os/shared/domains/mod.rs:133–371` (fehlende `masks.*`-Domäne)
- **Realer Auslösepfad & Auswirkung:**
  1. **Falsches `readOnly: false` (`fs_list.rs:60`):** `fs.list` setzt `readOnly` ausschließlich für `LocKind::Zip` auf `true`. Reine Lese-Speicherorte wie Projektansichten (`LocKind::Project`, `project://`), Papierkorb-Ansichten (`LocKind::Trash`), Share-Raumwurzeln (`share://room/<id>`) und als `ReadOnly` freigegebene Share-Exporte melden `readOnly: false`, sodass Schreibaktionen erst nach Auswahl beim Ausführen mit Fehler scheitern statt vorab über das Vertragsfeld `Listing.readOnly` (`api.md`) erkennbar zu sein.
  2. **Verlorene Tresor-Sync-Felder in `SyncJob` (`SyncApi.kt:61–119`):** Rust liefert seit C5.8 für Tresor-Synchronisationsjobs `kind`, `vaultSiteA` und `vaultSiteB` aus (`job_json.rs:93–95`). Da `CoreJson` `ignoreUnknownKeys = true` setzt und `SyncJob` diese drei Felder nicht deklariert, verwirft Kotlin sie beim Deserialisieren von `sync.list`/`sync.get` und sendet sie bei `sync.save` nicht mit. (Zwar schützt `job_json.rs` bestehende gespeicherte Tresor-Jobs serverseitig gegen Überschreiben fester Felder, Kotlin kann Tresor-Sync-Jobs anhand des DTOs aber weder erkennen noch neu anlegen.)
  3. **Verlorene `ExecResult`-Felder (`ShareApi.kt:264–270`):** Rust liefert in `share.exec` die Felder `signal: Option<i32>` und `header: Option<String>` (Konto-/Ausführungszeile des Zielhosts) mit (`share_exec_stream.rs:219–229`); `ShareApi.ExecResult` deklariert keines von beiden, sodass Prozessabbruch-Signale und Host-Kontohinweise auf Android verloren gehen.
  4. **Doppelte, abweichende `PACKAGE_USAGE_STATS`-Prüfung (`RunningApps.kt:20–24`):** `RunningApps.usageAccess` verwendet das in API 36 veraltete `unsafeCheckOpNoThrow` und prüft nur `mode == MODE_ALLOWED`, während `StorageStatsAccess.hasUsageAccess` (`StorageStatsAccess.kt:110–118`) die kanonische Prüfung mit `checkOpNoThrow` und `MODE_DEFAULT` → `checkSelfPermission(PACKAGE_USAGE_STATS)` implementiert. Bei `MODE_DEFAULT` (z. B. per `pm grant` / Systemprofil erteilter Berechtigung) verweigert `RunningApps` fälschlich die Liste laufender Apps für App-Streaming.
  5. **`fs.uploadEdit` (`edits.rs:333–349`):** Wurde die Zieldatei auf dem Remote-Speicher während der lokalen Bearbeitung gelöscht, bricht `upload_edit` im Modus `"overwrite"` wegen `backend.info(&loc.path)` in Zeile 334 selbst bei `force: true` unabwendbar mit `not_found` ab, anstatt das Zurückschreiben der geretteten lokalen Datei mit `force: true` zu erlauben; außerdem nutzt Zeile 349 `transfer::upload_file` ohne `ctx.progress`- und `ctx.cancelled`-Anbindung.
  6. **Fehlende `masks.*`-Bridge-Domäne (`domains/mod.rs`):** Benannte Dateimasken-Listen (auf Desktop, CLI und MCP verfügbar; in `docs/oberflaechen/INDEX.md` als Oberfläche geführt) besitzen keinen `masks.*`-Endpunkt in `mobile/os/shared/domains/mod.rs` und kein `MasksApi` auf Android.
- **Prüfung auf bestehende Absicherung:**
  - `CoreJson` (`ignoreUnknownKeys = true`) verhindert Deserialisierungs-Abstürze bei zusätzlichen Rust-Feldern, maskiert dadurch aber stillschweigend fehlende DTO-Felder auf Kotlin-Seite.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `fs_list.rs:60` `read_only` zusätzlich für `LocKind::Project`, `LocKind::Trash` sowie über eine Schreibbarkeitsabfrage des geöffneten `BackendHandle` (analog zu `docs_engines` für ReadOnly-Share-Wurzeln) bestimmen.
  - `SyncJob` um `val kind: String = "files"`, `val vaultSiteA: String? = null`, `val vaultSiteB: String? = null` (inklusive Serialisierung in `SyncApi.jobJson`) und `ShareApi.ExecResult` um `val signal: Int? = null`, `val header: String? = null` erweitern (jeweils mit Default-Werten).
  - `RunningApps.usageAccess` direkt an `StorageStatsAccess.hasUsageAccess(context)` delegieren.
  - In `edits.rs:334` `NotFound` bei `force == true` als geänderten Remote-Zustand zulassen und den Upload über einen abbrechbaren, Fortschritt meldenden Stream ausführen.
  - Die benannten Maskenlisten über eine schlanke `domains/masks.rs`-Domäne (`masks.list`, `masks.save`, `masks.delete`) und `MasksApi.kt` exponieren.
  - **Null-Regressions-Nachweis (P1):** Alle neuen DTO-Felder tragen rückwärtskompatible Standardwerte; bestehende Aufrufer, gespeicherte Sync-Jobs und Berechtigungen laufen unverändert weiter.

---

### R2-4-019 — Dauerhafte Start-Blockade nach fehlgeschlagenem Erst-Readback von `secrets-key-v2.bin` in `SecretsKey.load`

- **ID:** `R2-4-019`
- **Parameter:** `P1.1`, `P5.2`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `android/app/src/main/java/app/smartexplorer/android/core/SecretsKey.kt:42–65, 77–103` (`getOrCreate`, `load`)
- **Realer Auslösepfad & Auswirkung:**
  1. Beim allerersten Start einer Neuinstallation existiert `no_backup/secrets-key-v2.bin` noch nicht (`!file.exists()`). `SecretsKey.load` (`SecretsKey.kt:82–93`) erzeugt einen neuen zufälligen 32-Byte-Datenschlüssel, verschlüsselt ihn über den Android Keystore nach `secrets-key-v2.bin.tmp` und benennt die Staging-Datei in Zeile 89 **vor** dem Readback-Test in die endgültige Datei `secrets-key-v2.bin` (`stage.renameTo(file)`) um.
  2. Erst danach (Zeilen 95–101) prüft `load` per `unwrap(wrapping, file.readBytes())`, ob sich der neu geschriebene Schlüssel über den Hardware-Keystore wieder fehlerfrei entschlüsseln lässt. Wirft `unwrap` eine `GeneralSecurityException`/`KeyStoreException` (transientes KeyMint-/StrongBox-/Binder-Problem beim Erststart) oder schlägt `!same` fehl, wirft `load` eine Ausnahme, **ohne `file` wieder zu löschen**.
  3. Bereits beim zweiten der 3 Sofort-Retries in `getOrCreate` (`SecretsKey.kt:50–64`) sowie bei jedem künftigen App-Start ist `file.exists()` nun `true` (`line 79`): `SecretsKey` versucht für immer, diese nie benutzte, fehlerhafte `secrets-key-v2.bin` zu entschlüsseln, anstatt frisch zu generieren. `Core` wechselt dauerhaft in `CoreState.Failed`, bis der Nutzer die App-Daten manuell löscht.
- **Prüfung auf bestehende Absicherung:**
  - Die 3 Retries in `getOrCreate` helfen nur bei transienten Fehlern während des Öffnens einer *intakten* Datei; ist `wrapped` beim ersten Schreiben korrumpiert oder unpassend zum Keystore-Zustand abgelegt worden, zementiert `stage.renameTo(file)` vor dem Readback-Test den defekten Zustand. (Für eine *bereits in früheren Läufen genutzte* `secrets-key-v2.bin` ist das Nicht-Löschen dagegen zwingend richtig, um bestehende Geheimnisse nicht zu entwerten!)
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Den Readback-Unwrap-Test (`unwrap(wrapping, stage.readBytes())` + `contentEquals(key)`) auf `stage` **vor** `stage.renameTo(file)` ausführen; schlägt der Test auf `stage` (oder ein anschließendes Verifizieren direkt nach `renameTo` im selben Erstgenerierungs-Zweig, solange noch kein Geheimnis mit dem Schlüssel geschrieben wurde) fehl, `stage.delete()` (beziehungsweise die soeben im selben Aufruf neu angelegte `file.delete()`) ausführen. Eine bereits beim Eintritt in `load` vorhandene `file` (`existedBefore == true`) darf weiterhin niemals gelöscht werden.
  - **Null-Regressions-Nachweis (P1):** Bestehende `secrets-key-v1`- und `secrets-key-v2.bin`-Installationen bleiben zu 100 % geschützt (`existedBefore == true` tastet die Datei nie an); nur ein fehlgeschlagener allererster Key-Erzeugungsversuch hinterlässt keine kaputte Datei mehr.

---

### R2-4-020 — Cold-Start-Race der Tresor-Sperrüberwachung für `SeDocumentsProvider` (`docs_vault::install`)

- **ID:** `R2-4-020`
- **Parameter:** `P3.3`, `P5.2`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/domains/docs.rs:33–38` (`dispatch` ruft `docs_vault::install(rt)` erst beim ersten `docs.*`-JSON-Aufruf auf)
  - `native/crates/mobile/src/mobile/os/shared/domains/mod.rs:108–127` (`on_init` registriert `vaults::install_events(rt)`, aber **nicht** `docs_vault::install(rt)`)
  - `native/crates/mobile/src/mobile/os/shared/domains/docs_io.rs:91–137` (`doc_open` läuft direkt über JNI ohne `docs::dispatch` und ohne `docs_vault::install`)
  - `android/app/src/main/java/app/smartexplorer/android/api/DocsApi.kt:169–174` (`DocsApi.open` ruft `NativeBridge.docOpen` direkt ohne `Core.call` auf)
  - `android/app/src/main/java/app/smartexplorer/android/system/documents/SeDocumentsProvider.kt:85–88` (`watch` startet `DocsApi.pending()` asynchron in einer Coroutine)
- **Realer Auslösepfad & Auswirkung:**
  1. Hat eine Dritt-App eine persistierte Dokument-URI aus `SeDocumentsProvider` und weckt den noch kalten Smart-Explorer-Prozess direkt per `ContentResolver.openFileDescriptor(...)` auf, läuft `SeDocumentsProvider.onCreate` → `Core.ensureStarted(app)` → `SeDocumentsProvider.openDocument` → `DocsApi.open` → `NativeBridge.docOpen` synchron auf dem Binder-Thread, ohne über `docs::dispatch` zu gehen.
  2. Zwar startet `SeDocumentsProvider.watch` (`lines 85–88`) parallel eine IO-Coroutine, die nach `Core.ready` `DocsApi.pending()` (und damit `docs::dispatch` → `docs_vault::install(rt)`) aufruft; wird der Prozess jedoch über einen Pfad ohne `SeDocumentsProvider` gestartet oder trifft ein Tresor-Zustandswechsel vor Abschluss dieser asynchronen Coroutine ein, ist der `vault::subscribe_state`-Listener aus `docs_vault::install` noch nicht installiert.
- **Prüfung auf bestehende Absicherung:**
  - `docs_vault::INSTALLED` (`AtomicBool`) ist bereits idempotent für den einmaligen Prozessstart gebaut, wird aber erst lazy in `docs::dispatch` statt deterministisch in `domains::on_init` aufgerufen.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - `docs_vault::install(rt);` direkt in `native/crates/mobile/src/mobile/os/shared/domains/mod.rs:108–127` (`on_init`) unmittelbar neben `vaults::install_events(rt);` aufrufen (der bestehende idempotente Guard in `docs::dispatch` kann als zusätzliche Absicherung bestehen bleiben).
  - **Null-Regressions-Nachweis (P1):** Keinerlei API-, Daten- oder Verhaltensänderung im Normalbetrieb; die Tresor-Sperrüberwachung für `SeDocumentsProvider` ist ab Abschluss von `Core.init` ohne Coroutine-Wettlauf aktiv.

---

### R2-4-021 — Fehlender Activity-Lifecycle-Guard und verlorene Zustimmungsanfrage in `AppLaunch`, 5-Sekunden-Notify-Churn in `AccessApprovalNotifier` sowie ungesperrte Serverdatei-Migration in `share_settings`

- **ID:** `R2-4-021`
- **Parameter:** `P5.1`, `P5.2`, `P4.3`
- **Schweregrad:** `K2`
- **Code-Beleg:**
  - `android/app/src/main/java/app/smartexplorer/android/screen/AppLaunch.kt:310–342` (`showConsentForIntent`)
  - `android/app/src/main/java/app/smartexplorer/android/service/AccessApprovalNotifier.kt:264–269, 405–418` (`recheckLoop`, `show`)
  - `native/crates/mobile/src/mobile/os/shared/domains/share_settings.rs:106–120` (`server_info`) gegenüber `domains/share_server_upgrade.rs:24–31, 58–63` (`server_file_lock`)
- **Realer Auslösepfad & Auswirkung:**
  1. **`AppLaunch.showConsentForIntent` (`AppLaunch.kt:310–342`):** Nach dem asynchronen Dateilesen auf `Dispatchers.IO` (`line 316`) wechselt die Coroutine auf `Dispatchers.Main.immediate` und ruft `AlertDialog.Builder(activity)...show()` auf, ohne zu prüfen, ob `!activity.isFinishing && !activity.isDestroyed` gilt — wurde die Activity während des IO-Wechsels gedreht oder geschlossen, wirft `show()` `WindowManager.BadTokenException`. Zudem entfernt Zeile 314 `CONSENT_EXTRA` bereits vor Anzeige des Dialogs, und die Notification besitzt `setAutoCancel(true)`: Bricht der Nutzer den Dialog versehentlich per Zurück-Taste oder Tippen neben das Dialogfenster ab (`OnCancelListener` fehlt), sind sowohl Notification als auch Intent-Extra verschwunden, während der anfragende Host ohne Ablehnung bis zum Timeout hängt.
  2. **`AccessApprovalNotifier` (`AccessApprovalNotifier.kt:264–269, 405–418`):** Solange mindestens eine Zugriffs-Freigabeanfrage offen ist, läuft alle 5 Sekunden (`RECHECK_MS = 5_000L`) `refresh()`. In `show()` lautet der Deduplizierungs-Guard in Zeile 406 `if (device.count > 1 && shown != null && shown.count == device.count) return true`. Für den Regelfall genau **einer** offenen Anfrage (`device.count == 1`) greift dieser Guard nie (`1 > 1` ist `false`), sodass Smart Explorer alle 5 Sekunden `Notifications.notify(...)` erneut an den Android-`NotificationManager` sendet. Umgekehrt prüft der Fall `device.count > 1` nur die Anzahl `shown.count == device.count` statt der Anfrage-IDs: Läuft eine alte Anfrage ab und trifft im selben Intervall eine neue ein, während die Benachrichtigungsberechtigung inzwischen entzogen wurde, kehrt `show()` fälschlich mit `true` zurück, ohne die neue Anfrage anzuzeigen oder `reportUndeliverable` auszulösen.
  3. **`share_settings::server_info` (`share_settings.rs:106–120`):** `share_server_upgrade.rs:24–31` definiert `server_file_lock()`, damit Schreibzugriffe auf die Share-Server- Konfigurationsdatei (`share.setServer` und der Hintergrund-Upgrade-Thread `"share-server-tls"`) sich nicht gegenseitig überschreiben. `server_info()` ruft in Zeile 108 jedoch `crate::share::migrate_server_file(&path)` **ohne** `server_file_lock()` auf und kann damit parallel zum TLS-Upgrade-Thread konkurrierend schreiben.
- **Prüfung auf bestehende Absicherung:**
  - Für `AccessApprovalNotifier` ist `setOnlyAlertOnce(true)` gesetzt, sodass kein wiederholter Ton erklingt; die 5-sekündigen Binder-/SystemUI-Updates finden bei `count == 1` dennoch ungedrosselt statt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `AppLaunch.showConsentForIntent` vor `AlertDialog.Builder(activity)...show()` `if (activity.isFinishing || activity.isDestroyed) return@withContext` prüfen und einen `setOnCancelListener` setzen, der die Notification für die weiterhin auf `"consent_required"` stehende Anfrage erneut anzeigt (oder sie wie „Ablehnen“ explizit über `deny(id)` beantwortet).
  - In `AccessApprovalNotifier.Shown` die Menge der aktiven Anfrage-IDs (`val approvalIds: Set<String>`) speichern und in `show()` nach der Berechtigungsprüfung (`Notifications.canPost(context)`) genau dann `return true` liefern, wenn `shown != null && shown.approvalIds == currentIds` gilt (für `count == 1` ebenso wie für `count > 1`).
  - In `share_settings::server_info` den Aufruf `migrate_server_file(&path)` und das anschließende Lesen unter `let _file = super::share_server_upgrade::server_file_lock();` stellen.
  - **Null-Regressions-Nachweis (P1):** Keine neuen Berechtigungen oder Bestätigungsschritte; die bestehende lokale Freigabe-UX wird absturzsicher und spart unnötige Hintergrund-Wakeups.

---

### R2-4-022 — Direkte `#[cfg(target_os = "android")]`-Weichen und `libc::E*`-Importe in `mobile/os/shared/domains/` verletzen die `os/shared`-Portabilitätsgrenze

- **ID:** `R2-4-022`
- **Parameter:** `P2.2`
- **Schweregrad:** `K2`
- **Code-Beleg (vollständiger Umfang aller Fundstellen in `native/crates/mobile/src/mobile/os/shared/`):**
  - `native/crates/mobile/src/mobile/os/shared/domains/app_launch.rs:7, 60` (`#[cfg(target_os = "android")]`, `#[cfg(not(target_os = "android"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/docs.rs:389` (`libc::EHOSTUNREACH`)
  - `native/crates/mobile/src/mobile/os/shared/domains/docs_io.rs:57–311` (direkte `libc::E*`-Konstanten in Produktionsfunktionen `parse_mode`, `doc_open`, `doc_read`, `doc_write`, `doc_size`, `doc_fsync`, `doc_release`, `errno_for`)
  - `native/crates/mobile/src/mobile/os/shared/domains/login_images.rs:333, 337, 341` (`#[cfg(all(target_os = "android", feature = "android-instrumentation-fixtures"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/login_view.rs:24, 271, 279` (`#[cfg(all(target_os = "android", feature = "android-instrumentation-fixtures"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/mod.rs:30, 32, 366` (`#[cfg(all(target_os = "android", feature = "android-instrumentation-fixtures"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_host.rs:76` (`#[cfg(all(target_os = "android", feature = "android-instrumentation-fixtures"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/share_access.rs:485` (`#[cfg(target_os = "android")]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/share_exec.rs:287, 293, 301, 307` (`#[cfg(target_os = "android")]`, `#[cfg(not(target_os = "android"))]`)
  - `native/crates/mobile/src/mobile/os/shared/domains/tcp.rs:179` (`if cfg!(target_os = "android")`)
- **Realer Auslösepfad & Auswirkung:**
  - Gemäß `AGENTS.md` und `review-parameter.md` (`P2.2`) ist `os/shared/` ausschließlich für Host-Code bestimmt, der ohne direkte OS-Crates, `libc`-FFI-Symbole und inline verstreute `#[cfg(target_os = ...)]`-Zweige über alle unterstützten Host-Plattformen hinweg kompiliert (damit `cargo test` und `cargo check` auf Linux- und Windows-Entwicklungs-/CI-Zielen denselben `os/shared`-Code prüfen).
  - Durch direkte `libc::EHOSTUNREACH`-/POSIX-Errno-Zuordnungen in `docs.rs`/`docs_io.rs` (obwohl auf Windows `libc` mehrere POSIX-Netzwerk-Errnos gar nicht oder abweichend definiert) sowie verstreute `target_os = "android"`-Zweige in acht Domain-Dateien wird die `os/`-Adaptergrenze (`mobile/os/android.rs` vs. Host-Fallback, ausgewählt aus `mobile/mod.rs`) umgangen.
- **Prüfung auf bestehende Absicherung:**
  - Für Dateideskriptor-Übernahmen existiert bereits das saubere Vorbild `mobile/os/unix_fd.rs` (per `#[cfg(unix)]` in `mobile/mod.rs` eingebunden). Für die zehn oben genannten Dateien in `os/shared/domains/` fehlt diese Kapselung.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Ein kleines, getyptes Plattform-Adaptermodul unter `mobile/os/` (ausgewählt in `mobile/mod.rs` per `#[cfg(target_os = "android")]` / `#[cfg(not(target_os = "android"))]`) bereitstellen, das die Plattformfakten (`is_android_target()`, kanonische Dokument-Fehlercodes für `SeDocumentsProvider`, Android-Plattformpfade für `app_launch`/`share_access`/`share_exec` sowie den Instrumentation-Fixture-Hook) kapselt, sodass `os/shared/` frei von `libc::` und `target_os`-Attributen bleibt.
  - **Null-Regressions-Nachweis (P1):** Reine interne Code-Strukturierung ohne jede Änderung des Laufzeitverhaltens, der Errno-Werte auf Android oder der JSON-/JNI-Schnittstellen.

---

### R2-4-023 — Unnötige `Condvar::notify_all()`-Wakeups bei lesenden/gedrosselten `Hub::with`-Zugriffen und unbegrenzte Aufrufstack-Rekursion in `docs_engines::delete`

- **ID:** `R2-4-023`
- **Parameter:** `P4.3`, `P5.1`
- **Schweregrad:** `K3`
- **Code-Beleg:**
  - `native/crates/mobile/src/mobile/os/shared/runtime.rs:53–57` (`Hub::with` ruft nach jedem Closure-Aufruf bedingungslos `self.wake.notify_all()` auf)
  - `native/crates/mobile/src/mobile/core/tasks.rs:91–125` (`TaskCtx::progress` drosselt Events auf `EMIT_INTERVAL = 250 ms`, läuft aber bei jedem Chunk durch `Hub::with`)
  - `native/crates/mobile/src/mobile/os/shared/domains/docs_engines.rs:415–432` (`docs_engines::delete` rekursiert direkt auf dem Thread-Stack) gegenüber `native/crates/mobile/src/mobile/os/shared/delete.rs:253` (iterativer Heap-Stack)
- **Realer Auslösepfad & Auswirkung:**
  1. **`Hub::with`-Wakeup-Churn:** `Hub::with` weckt bei **jedem** Aufruf `self.wake.notify_all()` auf — auch bei rein lesenden Abfragen (`task.list`, `task.get`, `names_private`, `cancelled`) sowie bei jedem einzelnen Kopier-Chunk in `TaskCtx::progress`, selbst wenn die 250-ms-Drosselung (`EMIT_INTERVAL`) gar kein Event in `state.events` eingereiht hat. Dadurch wird der in `poll_events` wartende JNI-Thread `"smart-explorer-events"` während laufender Dateiübertragungen tausendfach aufgeweckt, prüft `state.events.is_empty() == true` und legt sich sofort wieder schlafen (unnötige Kontextwechsel und Akkuverbrauch auf Mobilgeräten).
  2. **Rekursives `docs_engines::delete`:** Wird über eine Dritt-App in `SeDocumentsProvider` ein tief verschachtelter Verzeichnisbaum gelöscht (`DocumentsContract.deleteDocument`), ruft `docs_engines::delete` (`docs_engines.rs:425`) sich selbst pro Verzeichnisebene auf dem begrenzten Binder-Thread-Stack auf, anstatt wie `mobile/os/shared/delete.rs:253` einen expliziten `Vec`-Arbeitsstapel auf dem Heap zu nutzen.
- **Prüfung auf bestehende Absicherung:**
  - `docs_engines::delete` überspringt Symlinks und Spezialdateien (`child.is_symlink || child.special`, Zeile 422), sodass keine Endlosrekursion durch Symlink-Zyklen entsteht; tiefe reale Verzeichnisbäume belasten dennoch direkt den Call-Stack.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - In `Hub::with` die Länge `let before = state.events.len();` vor Ausführung von `f(&mut state)` merken und `self.wake.notify_all()` nur dann aufrufen, wenn `!state.events.is_empty()` und `state.events.len() > before` gilt (oder eine separate Methode `Hub::read` für Lesezugriffe bereitstellen).
  - `docs_engines::delete` analog zu `mobile/os/shared/delete.rs` auf eine iterative Post-Order-Traversierung mittels `Vec<(String, bool)>` auf dem Heap umstellen.
  - **Null-Regressions-Nachweis (P1):** Jedes tatsächlich erzeugte Event weckt `pollEvents` weiterhin verzögerungsfrei auf; das Löschverhalten für Verzeichnisse und Symlinks in `SeDocumentsProvider` bleibt semantisch identisch.

---

### R2-4-024 — Fünf Kotlin-Runtime-Dateien über der 500-Zeilen-Grenze und vermeidbare `!!`-Operatoren in `ScreenFrameLimits.kt` und `SeDocumentsProvider.kt`

- **ID:** `R2-4-024`
- **Parameter:** `P2.3`, `P5.1`
- **Schweregrad:** `K3`
- **Code-Beleg (vollständiger Umfang aller Fundstellen in den 116 nicht-visuellen Kotlin-Dateien):**
  - Dateien mit mehr als 500 Zeilen (`P2.3`, alle unter 50 KiB):
    1. `android/app/src/main/java/app/smartexplorer/android/screen/ScreenHostControl.kt` (832 Zeilen, 41.842 Bytes)
    2. `android/app/src/main/java/app/smartexplorer/android/screen/ScreenEncoder.kt` (578 Zeilen, 34.327 Bytes)
    3. `android/app/src/main/java/app/smartexplorer/android/api/SyncApi.kt` (563 Zeilen, 20.820 Bytes)
    4. `android/app/src/main/java/app/smartexplorer/android/api/ScreenApi.kt` (519 Zeilen, 21.764 Bytes)
    5. `android/app/src/main/java/app/smartexplorer/android/api/FilesApi.kt` (516 Zeilen, 18.842 Bytes)
  - Non-Null-Assertions `!!` (`P5.1`):
    1. `android/app/src/main/java/app/smartexplorer/android/screen/ScreenFrameLimits.kt:72` (`compareBy({ avc(it.level)!!.blocks }, { avc(it.level)!!.blocksPerSecond })`)
    2. `android/app/src/main/java/app/smartexplorer/android/system/documents/SeDocumentsProvider.kt:124, 137, 155` (`context!!`)
- **Realer Auslösepfad & Auswirkung:**
  - `ScreenHostControl.kt` (832 Zeilen) bündelt Sitzungslebenszyklus, Projektions-/Accessibility-Quellenwahl, Audio-Forwarding und den Eingabe-Reader-Loop in einer Datei und erschwert isolierte Änderungen unter dem 500-Zeilen-Limit (`P2.3`). Ebenso vereinen `SyncApi.kt`, `ScreenApi.kt` und `FilesApi.kt` umfangreiche `@Serializable`-DTOs und RPC-Aufrufmethoden in jeweils einer Datei.
  - Die vier `!!`-Stellen werfen bei Verletzung der Vorbedingung (Aufruf einer `SeDocumentsProvider`-Methode vor `attachInfo` in Tests oder Erweiterung der `avc`-Level-Filterung in `ScreenFrameLimits.kt`) eine ungeprüfte `NullPointerException` statt einer sprechenden `IllegalStateException` (`requireContext()` / `checkNotNull(...)`).
- **Prüfung auf bestehende Absicherung:**
  - In `ScreenFrameLimits.kt:71` filtert `.filter { avc(it.level) != null }` unmittelbar vor Zeile 72, und Android ruft reguläre `DocumentsProvider`-Abfragen erst nach `attachInfo` auf; ein aktueller Produktionsabsturz entsteht daraus nicht, die Stellen verletzen jedoch die Null-Panic-/Non-Null-Assertion-Vorgabe aus `P5.1`.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:**
  - Bei der nächsten fachlichen Änderung an den fünf Dateien die DTO-Definitionen aus `SyncApi.kt`, `ScreenApi.kt` und `FilesApi.kt` in eigene `*Models.kt`-Dateien desselben Pakets (`internal`/gleiche Paket-Sichtbarkeit oder Re-Typealias) extrahieren, aus `ScreenHostControl.kt` den Eingabe-Reader-Loop (`ScreenHostInputReader.kt`) und aus `ScreenEncoder.kt` die Format-/Puffer-Helfer auslagern, sodass jede Datei deutlich unter 500 Zeilen bleibt.
  - In `ScreenFrameLimits.kt:71–72` `.mapNotNull { pl -> avc(pl.level)?.let { pl to it } }.maxWithOrNull(...)` ohne `!!` nutzen und in `SeDocumentsProvider.kt` eine Hilfsmethode `private fun requireAppContext(): Context = checkNotNull(context) { "SeDocumentsProvider ist noch nicht initialisiert" }` verwenden.
  - **Null-Regressions-Nachweis (P1):** Ausschließlich interne Struktur- und Null-Safety-Bereinigung ohne Änderung öffentlicher Paket-APIs, Persistenzformate oder Berechtigungen.
