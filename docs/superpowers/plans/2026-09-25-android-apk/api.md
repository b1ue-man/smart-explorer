# Kern-API (Kotlin ↔ Rust) – verbindlicher Vertrag

Gilt für `native/src/mobile/` (Rust-Fassade), `native/android-bridge/` (JNI, Workspace-Mitglied) und
`android/app/src/main/java/app/smartexplorer/android/core/` (Kotlin-Aufrufer). Abweichungen nicht still
einbauen, sondern melden (umsetzung.md, Schnittstellenregel).

## 1 Transport

JNI-Klasse `app.smartexplorer.android.core.NativeBridge` (Kotlin `object`), Bibliothek
`libsmart_explorer_android.so` (`System.loadLibrary("smart_explorer_android")`):

| Kotlin | Rust (Brücke) | Rust (Fassade) |
|---|---|---|
| `external fun init(context: Context, configJson: String): String` | `Java_app_smartexplorer_android_core_NativeBridge_init` | `mobile::init(config: &str) -> String` |
| `external fun call(method: String, argsJson: String): String` | `Java_app_smartexplorer_android_core_NativeBridge_call` | `mobile::call(method: &str, args: &str) -> String` |
| `external fun pollEvents(timeoutMs: Int): String` | `Java_app_smartexplorer_android_core_NativeBridge_pollEvents` | `mobile::poll_events(timeout: Duration) -> String` |

- Alle Strings UTF-8-JSON. `call` ist synchron und darf Sekunden dauern (Kotlin ruft auf
  `Dispatchers.IO`). Alles, was länger als ~2 s dauern kann oder Fortschritt hat, ist ein Task (§3).
- Antwort von `init` und `call`: `{"ok": <Wert>}` oder `{"err": {"kind": "<Art>", "message": "<Text>"}}`.
  `kind` ∈ `invalid, not_found, permission, exists, unsupported, network, auth, conflict, busy,
  canceled, not_initialized, internal, weak_pin, host_key_unknown, sync_failed, hook` sowie die
  Tresor-Codes (unten). Stand 2026-10-21 aus dem Quelltext belegt (`native/src/mobile/core/error.rs`,
  `ApiError::new`/`invalid`/`not_found`/…-Aufrufe in `native/src/mobile/`); `invalid_argument` kommt
  im Code nicht vor. `message` ist deutscher Anzeigetext (wie Desktop).
  - Tresor-Codes (`native/src/vault/core/error_texts.rs`, `vault_use_provider` in
    `native/src/vault/core/klartext_policy.rs`): `vault_locked, vault_wrong_password,
    vault_unsupported_format, vault_hub, vault_memory, vault_no_saved_password, vault_unsaved_changes,
    vault_not_atomic, vault_use_provider, compare_stale, compare_too_large`.
  - `approval_unavailable` ist ein Ergebnis der Rückfrage (Protokoll und Startverweigerung des Hosts),
    kein Fehler der Brücke.
- Brücke: jede Funktion fängt Paniken und Fehler und liefert dann
  `{"err":{"kind":"internal","message":"…"}}`; sie wirft nie eine Java-Exception.
- `pollEvents` liefert `{"ok": [Event, …]}` (leeres Array bei Timeout, höchstens 256 Ereignisse).
- `init` darf mehrfach aufgerufen werden (zweiter Aufruf aktualisiert nur Volumes/Host-Zustand).
- `init` blockiert nie auf Netz oder Daemon: Konfiguration, Logger, Laufzeit; der eingebettete Daemon
  wird angestoßen, aber nicht abgewartet (Warten nur in `bg.ensureDaemon`, `share.*`, `bg.catchUp`).
  Kotlin ruft `init` auf einem eigenen Thread (`Core.ready`).
- Keine Umgebungsvariablen als Konfigurationskanal (kein `set_var`): alle Host-Werte gehen über
  typisierte Setter (`support_dirs::set_host`, `tempfile::env::override_temp_dir`).

`init`-Konfiguration:
```json
{"filesDir":"/data/user/0/<pkg>/files","cacheDir":"/data/user/0/<pkg>/cache",
 "noBackupDir":"/data/user/0/<pkg>/no_backup","appVersion":"0.5.163","versionCode":5163,
 "deviceName":"Pixel 8","homeDir":"/storage/emulated/0","bootMarker":"17",
 "updateFeedUrl":null,"startDaemon":true,
 "volumes":[{"path":"/storage/emulated/0","label":"Interner Speicher","primary":true,"removable":false}]}
```
`appVersion` = `PackageInfo.versionName`; `bootMarker` = `Settings.Global.BOOT_COUNT` als Text (für
„Beim Start“-Jobs); `updateFeedUrl` und `startDaemon=false` nur für Tests (Debug-Build liest
`filesDir/test-overrides.json`; sonst eingebauter Feed aus `native/update_source.txt`).
`secretsKey` (seit 2026-10-16) ist der 32-Byte-Datenschlüssel des Geheimnisspeichers als Hex-Text,
von `SecretsKey.kt` mit einem nicht exportierbaren AES-Schlüssel des Android-Keystores aus
`noBackupDir/secrets-key-v2.bin` entpackt; `null`, wenn der Keystore versagt (dann bleiben versiegelte
Einträge zu, nichts wird neu erzeugt). Der Kern hält ihn nur im Speicher und nicht in den Einstellungen.
`homeDir` muss, wenn gesetzt, ein absoluter Pfad ohne NUL sein (sonst `invalid`); ohne `homeDir`
und ohne Volumes ist Home der leere Ordner `<filesDir>/home`, nie das private `filesDir` selbst.
Neue Share-Profile und Räume haben keine Standardfreigabe. Home dient weiterhin als Arbeitsordner
und als genaue Ortsidentität für die einmalige Migration alter automatischer Home-Freigaben (§5).
Cache-Unterordner (auch in `file_paths.xml` deklariert): `open/` (Remote-Kopien zum Öffnen),
`share/` (Kopien zum Teilen), `update/` (APK-Download), `tmp/` (Temp-Wurzel).
Antwort: `{"ok":{"coreVersion":"0.5.163","dataDir":"…/files/smart_explorer"}}`.
Rust-Initialisierung (Reihenfolge verbindlich, erster `init`): `support_dirs::set_host` (Daten-,
Cache-, Home-Verzeichnis, Gerätename, Boot-Marke) + `tempfile::env::override_temp_dir(cache)` →
`ndk_context` → `rustls-platform-verifier` (beides in der Brücke, vor `mobile::init`) → Panik-Hook
(Crash-Log) → Laufzeit → Anstoß des eingebetteten Daemons (ohne Warten, wenn `startDaemon`) →
Share-Poller.

## 2 Gemeinsame Typen (JSON, camelCase)

`location`: undurchsichtige Zeichenkette = Desktop-Endpunkt (`EndpointSpec`): lokaler Pfad
(`/storage/emulated/0/DCIM`), `sftp://user@host:22/pfad`, `ftp://…`, `ftps://…`, `webdav://…`,
`gdrive:///pfad`, `share://…`; zusätzlich App-intern `zip://<lokaler zip-pfad>!/<innen>`,
`trash://` (Papierkorb) und `project://<Projekt>/[@<Gerät>/]<pfad>` (zusammengeführte Sicht
eines Project-Sync-Projekts über alle Geräte; `fs.list` meldet `"backend": "project"`; die
Seite „Projekte“ öffnet `project://<ID>/` aus der Projektkennung ihrer Antwort). Kotlin baut nie
selbst Orte zusammen, außer über Felder aus Antworten.
Backend, Verbindung und Präfix sind Teil der Identität: gleiche relative Pfade auf verschiedenen
Konten sind unterschiedliche Orte. Remote-Scanner, Picker und Duplikat-Papierkorb erhalten den
vollständigen Locator einschließlich Share-Direct-/Raumidentität; kein lokaler Ersatzpfad.
Namen bleiben wörtlich: nur führende Leerzeichen eines Orts werden ignoriert, `…/Bericht ` und
`…/Bericht` sind verschiedene Orte. In `zip://<archiv>!/<innen>` endet das Archiv am ersten `!/`
(oder abschließenden `!`) nach einem Namen auf `.zip`, sodass Ordner mit `!` am Namensende gehen.
App-interne Orte (`zip://`, `trash://`) werden von `loc.toggleFavorite`, „Zuletzt“, `sync.validate`,
`sync.save`, `sync.mirror`, `share.addExport` und dem Zielauswahl-Dialog mit `invalid` abgelehnt;
sie gelangen nie in Desktop-Formate. Favoriten liegen im Desktop-Format `favorites.txt`
(Schlüssel wie `location_key`), damit das Aufräumen beim Entfernen von Verbindungen greift.

```text
Entry     {name, location, isDir, isLink, size:Long, mtimeMs:Long, hidden:Boolean,
           problem:String?  (Warntext für problematische Namen), kind:String
           (dir|image|video|audio|text|archive|document|apk|other), ext:String,
           depth:Int (0 = direkt im Ordner; >0 nur in Scan-Ansichten), hasChildren:Boolean,
           expanded:Boolean}
Crumb     {label, location}
Root      {id, label, subtitle:String?, location, kind:String
           (storage|favorite|recent|connection|gdrive|device|room|trash), removable:Boolean}
Filter    {text, mode:"substring|glob|regex", extensions:String, sizeMin:Long?, sizeMax:Long?,
           mtimeMinMs:Long?, mtimeMaxMs:Long?, files:Boolean, dirs:Boolean, hidden:Boolean,
           problemOnly:Boolean}
Sort      {key:"name|size|mtime|type", desc:Boolean, dirsFirst:Boolean}
Task      {id, kind, title, state:"queued|running|done|failed|canceled", doneBytes:Long,
           totalBytes:Long, doneItems:Long, totalItems:Long, rateBps:Long, message:String?,
           errors:[{path, message}], result:Json?, startedMs:Long, finishedMs:Long?,
           limiter:String, limiterText:String?}
```
`Task.kind` ∈ `transfer, delete, scan, properties, open, upload, materialize, extract, index,
sync, mirror, analyze, reclaim, trash, oauth, share, exec, update, contentSearch`.

`limiter` nennt den Engpass einer Übertragung (Quelle `native/src/transfer/core/limiter.rs`, Feld in
`native/src/mobile/core/tasks.rs`, geschrieben aus `native/src/mobile/os/shared/drive.rs`): `none` (noch kein
Urteil oder nichts gemessen), `ramp` (die Parallelität wächst noch), `idle` (der Bedarf füllt die Grenze nicht: die
Quelle liefert zu langsam), `source` und `target` (lokales Laufwerk), `remote` (Verbindung oder Server der
Gegenseite), `link` (die Leitung ist voll), `se_cpu` (alle Kerne belegt durch Smart Explorer), `se_thread` (ein
Faden rechnet, freie Kerne vorhanden), `memory` (wartet auf das Speicherbudget). Aufgaben ohne Übertragung
bleiben bei `none`. `limiterText` ist der Text dazu; `null`, wenn kein Text vorliegt. Bei einer privaten Aufgabe auf `vault://` (§4.13) ersetzt der Kern den Text: `source` und `target` heißen
„Begrenzt durch das Laufwerk“, `remote` heißt „Begrenzt durch Leitung oder Server“; ohne Namen des Laufwerks oder der
Gegenstelle. Andere Engpässe behalten den Text des Motors (`drive.rs`, `limiter_text_with`). Die Android-App liest
beide Felder in `core/Dtos.kt` (Klasse `TaskInfo`) und zeigt den Text in der Übertragungsleiste (`ui/transfers/TransfersBar.kt`).

Gesetzt wird der Wert bei jedem Fortschrittsbericht einer Übertragung (`drive.rs`, `report_transfer`); der Kern setzt ihn
beim Ende nicht zurück (im Quelltext nicht gefunden: nur `report_transfer` ruft `ctx.limiter` auf).

## 3 Tasks und Ereignisse

- `task.list {}` → `[Task]` (laufende + fertige bis `task.clear`)
- `task.cancel {id}` → `{}` · `task.cancelAll {kind?}` → `{}` · `task.clear {ids:[String]?}` → `{}`
  (entfernt Fertige; mit `ids` nur diese – „Leeren“ der Übertragungen lässt Scans und Analysen stehen)
- `task.get {id}` → `Task`
- `analyze.start`, `reclaim.start` und `reclaim.recycle` melden additiv `remote:Boolean` neben
  `taskId`. Für `remote:true` hält Kotlin die CPU während dieses Tasks wach
  (`TaskForegroundService`, `TaskKeeper.keepCpuAwake`, Partial-Wakelock `SmartExplorer:remote-task`;
  zehn Minuten mit Erneuerung alle 60 Sekunden und Freigabe, sobald kein solcher Task mehr läuft).
  Task-Ende und Ergebnisaufbewahrung sind getrennt: `analyze.release`/`reclaim.release` (§4.9)
  geben aufbewahrte Daten frei, ohne laufende Tasks als erfolgreich auszugeben.

Ereignisse (`pollEvents`):
```text
{"type":"task","task":Task}          Fortschritt (gebündelt, höchstens 4/s je Task) und Ende
{"type":"share"}                     Share-Zustand geändert → share.status neu laden
{"type":"shareRequest","count":N}    neue eingehende Anfrage(n) → Badge/Benachrichtigung
{"type":"edits"}                     geöffnete Remote-Kopie wurde lokal geändert → fs.edits
{"type":"jobs"}                      Sync-Jobs/Ergebnisse geändert → sync.jobs neu laden
{"type":"projects"}                  Project Sync: eine Brückenaktion `project.*` hat ein Projekt geändert → Liste und
                                     offenen Status neu laden (§4.17; danach folgt `jobs`)
{"type":"syncProblem","jobId":"…","title":"…","text":"…"}   gedrosseltes Jobproblem → eigener Notificationkanal
{"type":"openUrl","url":"https://…"} Kern möchte eine URL im Browser öffnen (OAuth)
{"type":"error","action":"…","message":"…"}   Eintrag für das Fehlerprotokoll
{"type":"volumes"}                   Speicherorte geändert
{"type":"wake","ms":N}               Kern braucht die CPU N ms wach (Server-Keepalive, eingehende Anfrage
                                     oder Streams im Ruhemodus) → Partial-Wakelock, längere Anforderung gewinnt
{"type":"docs.changed","roots":Boolean,"documents":[id…],"commitFailed":Boolean}
                                     Dokumentanbieter: Wurzeln oder Ordner geändert, `commitFailed` bei
                                     fehlgeschlagenem Festschreiben (§4.11)
{"type":"vault","site":"…","state":"unlocked|locked|locking",
 "reason":"screen_off|background|idle|manual|process_end"|null}
                                     Tresor entsperrt oder gesperrt; `reason` nur für die fünf Gründe der
                                     Oberflächen, sonst `null` (§4.13)
{"type":"screenHostStart","session":N,"source":"…","still":Boolean,"maxWidth":N,"maxHeight":N,
 "viewerName":"…","viewerDeviceId":"…"}
                                     Bildschirm-Host: eine Sitzung beginnt (§4.12)
{"type":"screenSession","session":N,"state":"…","reason":String?}
                                     Bildschirm-Host: Zustand einer Sitzung (§4.12)
{"type":"screenView","session":N,"kind":"pending|accepted|state|stream|stats|controlState|windows|error|ended",…}
                                     Bildschirm-Betrachter: Fortschritt einer Ansichtssitzung (§4.12)
```
`syncProblem` mit `jobId` `vault:<job>` (Konflikte eines Tresor-Syncs, Titel „Tresor-Sync: Konflikte“) öffnet
den Vergleich des Tresors statt der Jobkonflikte (`AppNav`, `NavRequest.OpenVaultCompare`).

Navigationsarten (Android-Intent `ACTION_NAVIGATE` mit Extras `kind`, `value`, `token`; kein Aufruf der
Brücke; Kotlin `ui/AppNav.kt`, Funktion `decode`): `openLocation`, `selectTab`, `showTransfers`,
`openJobConflicts` (Wert `vault:<job>` → Tresor-Vergleich), `showShareRequests`, `showUpdate`,
`showBackgroundSettings`, `openScreen`, `showScreenGrid`, `openVaultCompare`, `showLauncherSettings`.
Unbekannte Art oder fehlender Wert, wo einer nötig ist: keine Navigation. Der Intent trägt nur dann eine Anfrage,
wenn sein Token dem der Installation entspricht (`fromIntent`).
- `openLocation` (Wert: ein Ort in der Form von §2 `location`) öffnet den Reiter „Dateien“ an diesem Ort.
- `openScreen` (Wert: Ziel-JSON `{"relation":"direct|room","relation_id","device_id","source","control"}`; bei
  `room` ist `device_id` Pflicht) öffnet den Reiter „Teilen“ mit dem Bildschirm. Das Ziel prüft
  `ScreenTargetJson.parse` (`ui/screen/ScreenTarget.kt`); ein ungültiger Wert wird nicht geöffnet. Der Schlüssel
  heißt `relation_id` und `device_id` (snake_case), nicht camelCase.
- `showScreenGrid` (Wert: Raum-ID oder leer) öffnet den Reiter „Teilen“ mit der Bildschirmübersicht, für einen Raum
  nur mit dessen Kennung.
- `showLauncherSettings` (ohne Wert) öffnet den Reiter „Mehr“ mit dem Abschnitt Launcher (`MoreScreen.kt`,
  `SettingsFocus.Launcher`).

## 4 Methoden

### 4.1 System (`sys.*`)
- `sys.hostState {powerSave:Boolean, metered:Boolean, wifi:Boolean, charging:Boolean, foreground:Boolean,
  deferScheduling:Boolean, screenOn:Boolean, storageAccess:Boolean?}` → `{}` (fehlende Felder = false,
  außer `screenOn`: fehlt es, gilt der Bildschirm als an). `screenOn` reicht an die Tresor-Sitzungen
  weiter (`vault`-Sperre bei aus und im Hintergrund, §4.13); `storageAccess` fehlt → unverändert, sonst
  Alle-Dateien-Zugriff (`Permissions.hasAllFilesAccess()` in `HostMonitor.kt`) erlaubt oder nicht (`native/src/mobile/os/shared/sys.rs`). `foreground:false` schaltet Share in den
  Ruhemodus (`share::power::set_low_power`); `deferScheduling:true` hält geplante Jobs (Start, Zeitplan,
  Echtzeit, Anschluss) zurück, laufende Jobs und `bg.catchUp` bleiben unberührt (Modus „Periodisch“ bei
  verdeckter App). Der eingebettete Daemon startet zurückgestellt, bis der erste `sys.hostState` kommt.
- `sys.volumes {volumes:[{path,label,primary,removable}]}` → `{}`
- `sys.errors {}` → `[{timeMs, action, message}]` · `sys.clearErrors {}` → `{}`
- `sys.crashLog {}` → `{text}` (leer, wenn keins)
- `sys.info {}` → `{coreVersion, dataDir, cacheDir}`
- `sys.platformTotals {volume,platform}` → `{remembered:true}`; ausschließlich das tatsächlich primäre,
  gemeldete lokale Volume. `platform` benutzt dasselbe Schema wie `analyze.start`; fehlende Zahlen
  bleiben unbekannt, erfolgreiche eigene Hostzahlen werden unabhängig von einer Analyse gespeichert.
- `sys.watchHints {volumes:[{path,cursor,changed}]}` → `{accepted,complete:false}`; höchstens 128 bekannte
  absolute Volume-Orte und Cursor bis 2048 Bytes. MediaStore bleibt ein unvollständiger Hinweis;
  Poll und Vollkontrolle bleiben notwendig.

### 4.2 Orte (`loc.*`)
- `loc.roots {}` → `{storage:[Root], favorites:[Root], recent:[Root], connections:[Root],
  gdrive:Root?, devices:[Root], rooms:[Root], trash:Root}`
- `loc.toggleFavorite {location}` → `{favorite:Boolean}`
- `loc.isFavorite {location}` → `{favorite:Boolean}`

### 4.3 Dateien (`fs.*`)
- `fs.list {location, showHidden:Boolean, filter:Filter?, sort:Sort}` →
  `{location, title, crumbs:[Crumb], parent:String?, backend:"local|sftp|ftp|ftps|webdav|smb|gdrive|share|zip|trash",
    readOnly:Boolean, canTrash:Boolean, entries:[Entry], totalBytes:Long}`
  (nicht rekursiv; Filter mit Desktop-`CompiledFilter`; trägt `location` in „Zuletzt“ ein)
- `fs.stat {location}` → `Entry`
- `fs.checkName {parent, name}` → `{problem:String?, exists:Boolean}`
- `fs.mkdir {parent, name}` → `Entry` · `fs.newFile {parent, name}` → `Entry`
- `fs.rename {location, newName}` → `Entry`
- `fs.folderPreview` zählt je Ordner `newFiles`, `collidingFiles` (Summe der folgenden vier),
  `newerFiles`, `equalFiles`, `targetNewerFiles`, `conflictFiles`
- `fs.conflicts {sources:[location], targetDir}` → `{names:[String], choosable:Boolean}` (Namen, die im
  Ziel existieren; `choosable` nur bei lokal→lokal – Remote-Übertragungen nummerieren belegte Namen
  immer wie am Desktop, „Name (2).ext“)
- `fs.transfer {sources:[location], targetDir, mode:"copy|move", conflict:"skip|replace|keepBoth|update",
  filter:Filter?, baseDir:String?, folderConflict?, folderConflicts?, mergeFiles?:"update|keepBoth"}`
  → `{taskId}`; `result = {files, bytes, errors, omitted, replaced, skippedEqual, keptNewer, keptBoth}`
  (die letzten vier zählen die Entscheidungen der Dateiregel „neuere ersetzen ältere“)
  (`update` gilt für jede Seitenkombination, auch Remote; `mergeFiles:"update"`: die Dateien eines
  Ordners mit Entscheidung `merge` folgen der Regel, ohne die Angabe (ältere Apps) der Regel `conflict`)
  (mit `filter` + `baseDir`: nur passende Dateien mit Pfaden relativ zu `baseDir`, wie Desktop;
  `move` nur lokal→lokal, sonst Fehler `unsupported` „Verschieben von/zu Remote wird nicht
  unterstützt“ wie am Desktop; `conflict` wirkt außer `update` nur lokal→lokal)
- `fs.delete {locations:[location], permanent:Boolean}` → `{taskId}` (nicht permanent = Papierkorb;
  Orte ohne Papierkorb → `unsupported`, Kotlin fragt dann „Endgültig löschen?“)
- `fs.properties {locations:[location]}` → `{taskId}`; `result = {items, files, dirs, bytes,
  mtimeMs?, btimeMs?, location?}`
- `fs.open {location}` → `{localPath, mime}` (nur lokale Orte; sonst `unsupported`; Kotlin öffnet über
  den eigenen `LocalFileProvider`, Schreiben der Fremd-App trifft das Original)
- `fs.fetch {location}` → `{taskId}`; `result = {localPath, mime, editId}` (Remote in
  `<cache>/open/<editId>/` laden; Register dauerhaft in `<data>/mobile/edits.json`, beim `init` geladen;
  ist es voll, fallen die ältesten unveränderten Kopien heraus, `busy` nur bei 100 geänderten Kopien;
  ein unlesbares Register liefert bei `fs.fetch`/`fs.edits`/`fs.discardEdit` einen Fehler und wird nie
  überschrieben)
- `fs.materialize {locations:[location]}` → `{taskId}`; `result = {paths:[String]}` (Remote-Kopien in
  `<cache>/share/`; lokale Orte liefern ihre Pfade unverändert)
- `fs.edits {}` → `[{editId, name, location, localPath, modified:Boolean}]`
- `fs.uploadEdit {editId, mode:"overwrite|copy", force:Boolean?}` → `{taskId}` (bei `overwrite` und
  seit dem Laden oder letzten Hochladen geänderter Remote-Zeit – auch einer älteren – endet der Task mit
  `failed`, `message`, `result={conflict:true}`; ein erneuter Aufruf mit `force:true` überschreibt nach
  ausdrücklicher Bestätigung – wie erneutes Speichern nach der Konfliktmeldung am Desktop; SFTP ersetzt
  atomar per `posix-rename@openssh.com`, WebDAV per einem `MOVE` mit `Overwrite: T`, FTP per
  `RNFR`/`RNTO`; ein Server ohne sicheres Ersetzen lässt den Task mit dessen Fehler enden; eine Kopie
  aus einer ZIP liefert sofort `permission`)
- `fs.discardEdit {editId}` → `{}`
- `fs.import {files:[{fd:Int, name, size:Long?}], targetDir}` → `{taskId}` (Kotlin übergibt je geteiltem
  Inhalt einen per `ParcelFileDescriptor.detachFd()` gelösten Deskriptor; Rust übernimmt und schließt
  ihn, liest ihn als Task mit Fortschritt direkt ins Ziel – lokal oder remote; belegte Namen →
  „Name (2)“)
- `fs.extract {location, targetDir:String?}` → `{taskId}` (ZIP; `null` = Ordner neben dem Archiv;
  verschlüsselte, nicht unterstützte oder unlesbare Einträge werden mit Grund ausgelassen, der Rest
  wird entpackt)

### 4.4 Rekursiver Scan und Ordnersuche (`scan.*`, `index.*`)
- `scan.validate {filter}` → `{error:String?}`
- `scan.start {location, filter:Filter?, showHidden}` → `{taskId}` (rekursiv, Filter beim Scannen,
  Fortschritt: `doneItems` = durchsucht, `totalItems` = Treffer; `message` bei Grenze/Lesefehlern)
- `scan.view {taskId, sort:Sort, collapsed:[location], offset:Int, limit:Int?, sinceRevision:Long?}` (`limit` ohne Angabe: alle Zeilen ab `offset`; mit Angabe mindestens 1, Kotlin `FilesApi.scanView` sendet mindestens 1)
  → `{revision:Long, unchanged:Boolean, entries:[Entry], visibleTotal, matches, scanned,
  truncated:Boolean, issues:Int}` (Baumreihenfolge, `depth`, `hasChildren`, `expanded`; Fenster ab
  `offset`; `unchanged=true` und leere `entries`, wenn `sinceRevision` aktuell ist und dasselbe Fenster
  – Sortierung, `offset`, `limit`, `collapsed` – wie beim vorigen Aufruf angefragt wird; während des Scans
  fragt Kotlin höchstens 1/s)
- `scan.issues {taskId}` → `{text}`
- `index.status {}` → `{state:"none|building|ready", count:Int}` · `index.build {}` → `{taskId}`
- `index.search {query, limit:Int}` → `[{name, path, location, score:Int}]`

### 4.5 Papierkorb (`trash.*`)
- `trash.list {}` → `[{id, name, originalLocation, deletedMs, size, isDir}]`
- `trash.restore {ids:[String]}` → `{restored:Int, renamed:Int}` (belegter Zielname → „Name (2)“)
- `trash.delete {ids:[String]}` → `{taskId}` · `trash.empty {}` → `{taskId}`
- `trash.purge {olderThanDays:Int}` → `{removed:Int}`

### 4.6 Verbindungen (`conn.*`) und Google Drive (`gdrive.*`)
```text
Connection {id, label, protocol:"sftp|ftp|ftps|webdav|smb", host, port:Int, user, root,
            auth:"password|key", keyPath:String?, useAgent:Boolean, https:Boolean, location}
ConnectionInput = Connection ohne id/location, plus password:String?, passphrase:String?, id:String?
```
- SMB (SMB2/3, Standardport 445): `root` beginnt mit der Freigabe (`/<freigabe>/<pfad>`), eine
  Domäne steht als `DOMÄNE\benutzer` im Feld `user`; nur `auth:"password"`; `location` =
  `smb://user@host:port/<freigabe>/<pfad>`; Listing-`backend` = `"smb"`. Ersetzen ist ein Umbenennen
  mit `ReplaceIfExists` auf dem Server, neue Dateien werden exklusiv angelegt.
- `conn.list {}` → `[Connection]`
- `conn.test {input:ConnectionInput}` → `{message}` (Fehler mit `kind` auth/network/…)
- `conn.save {input:ConnectionInput}` → `Connection` mit `warnings:[String]` (leeres `password` bei
  Bearbeitung = unverändert; ändert die Bearbeitung Host, Port, Benutzer oder Startpfad, nennt
  `warnings` die Sync-Setups und Laufwerke, die weiter die alte Adresse nutzen – sie werden wie bei
  `conn.delete` nicht geändert)
- `conn.delete {id}` → `{removedFavorites:Int, orphanedJobs:[String]}` (Jobs werden wie am Desktop nur
  gemeldet, nicht gelöscht)
- `conn.forgetHostKey {id}` → `{}` (der nächste Verbindungsversuch meldet den neuen Schlüssel zur
  Bestätigung)
- `conn.trustHostKey {message}` → `{host, port, algorithm, fingerprint}`: `message` ist der Text eines
  Fehlers mit `kind:"host_key_unknown"` (unbekannter SFTP-Hostschlüssel mit Typ und SHA-256-
  Fingerabdruck); der Kern verbindet neu und speichert den Schlüssel nur, wenn der Server genau diesen
  Fingerabdruck zeigt. `conn.test`, `conn.save` und das Öffnen gespeicherter SFTP-Verbindungen melden
  einen unbekannten Schlüssel mit diesem `kind`.
- `gdrive.status {}` → `{clientConfigured:Boolean, signedIn:Boolean, clientId:String?}`
- `gdrive.configure {clientId, clientSecret:String?}` → `{}`
- `gdrive.signIn {}` → `{taskId}` (sendet `openUrl`; Task endet nach Rückmeldung oder 180 s)
- `gdrive.signOut {}` → `{}`

### 4.7 Sync (`sync.*`) und Hintergrund (`bg.*`)
```text
Job {id, name, source, target, direction, conflict, deletePolicy, compare, versioning,
     retainDays:Int, trigger, intervalMin:Int, calendar:{kind, minuteOfDay:Int, weekday:Int,
     monthday:Int}?, rtDebounceSecs:Int, includeHidden:Boolean, ignore:[String], enabled:Boolean,
     runBefore:String, runAfter:String, lastRun:Long, activeFromMin:Int, activeToMin:Int,
     catchUp:Boolean, moveFiles:Boolean, maxDelete:Int, maxDeletePct:Int, useRecycleBin:Boolean,
     lastResult:{timeMs, aToB:Int, bToA:Int, deleted:Int, conflicts:Int, errors:Int, note}?,
     schedule:String (deutsche Beschreibung des Auslösers, nur Ausgabe),
     runningTask:String?}
```
Aufzählungswerte (`direction`, `conflict`, `deletePolicy`, `compare`, `versioning`, `trigger`,
`calendar.kind`) sind die `as_str()`-Werte der Rust-Enums; `sync.options` liefert sie mit Anzeigetext.
- `sync.options {}` → `{directions:[{value,label}], conflicts:[…], deletePolicies:[…], compares:[…],
  versionings:[…], triggers:[…], calendarKinds:[…], defaults:Job}`
- `sync.jobs {}` → `[Job]`
- `sync.validate {job}` → `{errors:{<feld>:<text>}}` (Desktop-Validierung)
- `sync.save {job}` → `Job` (leere `id` = neu) · `sync.delete {id}` → `{}`
- `sync.setEnabled {id, enabled}` → `Job`
- `sync.run {id}` → `{taskId}`; aktueller gespeicherter Job, jobeigener StateKey,
  `RunSettings::for_job`, gemeinsame Paarsperre und Hook-/Cancellation-Verträge.
  JobState unterscheidet echten Versuch, Erfolg, Sperre, Abbruch und Fehler; Prüfungen erzeugen
  keinen erfundenen Lauf-Erfolg. Ergebnis enthält `summary`, Zähler und reale Auslassungen.
- `sync.confirmBlock {id,kind}` → `{}`; bestätigt genau den angezeigten aktuellen Block einmal
  für den nächsten echten Lauf. Eine geänderte Sperre fordert erneute Prüfung.
- `sync.versions {id}` → `{taskId}`; Ergebnis `{items:[{token,path,side,runId,preservedMs,size,reason,store}]}`.
- `sync.log {id, from?}` → `{text, next, size, restarted, verbose}`: vollständige Zeilen des Live-Protokolls ab Offset `from` (ohne `from`: letzte Seite, höchstens 1 MiB); `restarted` = Datei rotiert/gekürzt.
- `sync.setLogVerbose {id, verbose}` → `{verbose}`: unveränderte Einträge ab dem nächsten Lauf einzeln protokollieren.
  Token ist opaque und an Job sowie unveränderte Endpunkte gebunden.
- `sync.clearHashCache {}` → `{cleared, summary, steps:{app:{state,detail}, worker:{state,detail}}}`: vergisst die Dateiprüfsummen dieses Geräts in der App und im Hintergrunddienst (auf Android läuft der Dienst im selben Prozess). `cleared` ist wahr, wenn kein Schritt scheiterte und kein laufender Prozess unerreichbar blieb. `state` ist `cleared`, `same_process`, `not_running`, `not_reached` oder `failed`; `summary` nennt den Stand auf Deutsch.
- `sync.restoreVersion {id,token,side?}` → `{taskId}`; `side` ist bei Legacy-Versionen ohne Seite
  erforderlich. Frische Verbindung, Paarsperre und erneuter Manifestabgleich vor sicherem Restore.
- `sync.mirror {source,target}` → `{taskId}`; einseitiges Kopieren ohne Löschen im Ziel,
  gemeinsame sichere Copy-/Versionsgrenze und Fortschritt; kein gespeicherter Job.

Der Konfliktkontext lebt je Job im Speicher. Nach einem Neustart ermittelt `sync.checkConflicts`
den Kontext per vollständigem Probelauf und ergänzt offene durable Merge-Aufträge aus dem
validierten StateKey. Originale stammen aus persistierten Seitenschreibweisen auf den ursprünglichen
Backends; Originaltexte sind je Seite auf 16 MiB begrenzt.

- `sync.conflicts {id}` → `{available:Boolean,items:[{cid,path,a:{exists,size,mtimeMs}?,
  b:{exists,size,mtimeMs}?,text:Boolean}]}`; ohne Kontext zuerst `sync.checkConflicts`.
- `sync.checkConflicts {id}` → `{taskId}`; reiner Check mit tatsächlichem Block und Recovery-Aufträgen.
- `sync.resolve {id,cid,choice:"a|b"}` → `{taskId}`; aufgezeichnete Auflösung unter PairLock,
  tatsächlicher Ergebnis-Checkpoint im jobeigenen Zustand. Offene Merge-Aufträge sperren A/B.
- `sync.skip {id,cid}` → `{}`; überspringt nur diesen Sitzungseintrag.
- `sync.finishConflicts {id}` → `{}`; erhält den bereits aufgezeichneten Zustand, Speicherfehler bleiben retrybar.
- `sync.mergeRows {id,cid}` → `{rows:[{a:String?,b:String?,equal:Boolean,takeA:Boolean,takeB:Boolean}],
  pending:null|{kind:"write|keep_both",keepA:Boolean?,confirmedA:Boolean,confirmedB:Boolean,
  preview:String?,previewTruncated:Boolean}}`. Bei Pending sind keine Teil-Mergebytes neue Originale;
  die Vorschau ist auf 8192 Unicodezeichen begrenzt und dient ausschließlich der Anzeige.
- `sync.mergeApply {id,cid,rows:[{takeA,takeB}…]}` → `{taskId}`; bytegebundener Recorded-Merge,
  Originale und Wahl werden vor der ersten Mutation privat gespeichert. TextShape erhält Zeilenenden.
- `sync.mergeKeepBoth {id,cid}` → `{taskId}`; aufgezeichnete KeepBoth-Wahl mit demselben exklusiven
  Konflikt-Sibling auf beiden Seiten und erhaltener Wiederaufnahme.
- `sync.mergeRetry {id,cid}` → `{taskId}`; ausdrücklich unveränderten gespeicherten Auftrag mit
  Originalbytes/-Signaturen und ursprünglicher Write-/KeepBoth-Wahl wiederholen.

Merge-Ergebnis und Teilfehler enthalten `confirmedA`, `confirmedB`, `partial`, `baselineRecorded`,
`reload`, `retry`, `preserved:[{path,confirmedA,confirmedB}]`, bei vollständiger Auflösung `remaining`.
Beide Bestätigungen und passender Basis-Eintrag sind nötig; Fehler erhalten Auftrag/Draft.

RV1 ergänzt Job-JSON um `state` (`lastAttemptMs`, `lastSuccessMs`, `lastRunner`, `lastCause`,
`consecutiveFailures`, `lastError`, `retryAtMs`, `blocked`, `problem`, `running`, `loadError`, `watch`,
`pendingTrigger`, `lastVerifyMs`, `verifyCursor`), `brokenConfig` für defekte Jobdateien sowie die
Editoroptionen `rtMaxLatencySecs`, `rtPollSecs`, `verifyIntervalSecs`, `verifyTargetSecs`, `maxDeleteMin`,
`retainCount`, `versionsLocation`, `crossMounts`, `runCleanup`. `sync.options` ergänzt `versionsLocations`.
Seit dem Paritätsstapel vom 2026-10-16 trägt Job jedes Feld des Desktop-Editors (`JobEditor`), Ein- und
Ausgabe: `modifyWindowSec:Long`, `filterMinSizeKb:Long`, `filterMaxSizeKb:Long`, `filterMaxAgeDays:Long`,
`filterMinAgeDays:Long`, `bwlimitKbps:Long`, `maxTransfers:Long`, `atomicCopy:Boolean`,
`verifyCopies:Boolean` (Rust `SyncJob::verify`, Größe nach jeder Kopie prüfen), `retries:Long`,
`retryDelaySecs:Long`, `connectMatch:String` (Muster des Auslösers „Bei Anschluss“; Android bietet den
Auslöser nicht an und erhält den gespeicherten Wert). `sync.validate` nennt deren Fehler unter diesen
Schlüsseln. Übersicht aller Oberflächen: `docs/oberflaechen/einstellungen.md`.
`lastResult` kommt aus JobState; `running` bezeichnet ausschließlich einen lebenden Runmark.

Hintergrund: genau ein eingebetteter Desktop-Daemon je App-Prozess (Thread), beim ersten Bedarf
gestartet, nie wegen Sichtbarkeit gestoppt. „Aus“ wirkt über das Sync-Flag (Android-Adapter von
`autostart::is_enabled`) und `share.setOnline`.
- `bg.ensureDaemon {}` → `{running:Boolean}` (idempotent; wartet bis zu 10 s auf Bereitschaft)
- `bg.status {}` → `{syncEnabled, daemonRunning, heartbeatAgeSecs:Long?, paused, pausedUntilMs:Long?,
  autopauseBattery, autopauseMetered, cadenceSecs:Int, catchUpRunning:Boolean, lastCatchUpMs:Long?,
  activeJob:String?, nextScheduledRunMs:Long?, storageAccess:Boolean?,
  lastCatchUpResult:{finishedMs,ran,succeeded,failed,message}?}`
- `bg.setSyncEnabled {enabled}` → `{}`
- `bg.pause {seconds:Long}` (−1 = unbegrenzt) → `{}` · `bg.resume {}` → `{}`
- `bg.setAutopause {battery, metered}` → `{}`
- `bg.setCadence {seconds:Int}` → `{cadenceSecs}`: Prüfintervall des Workers wie Desktop „Prüfintervall“
  und `se background cadence` (2–3600 s, sonst `invalid`)
- `bg.log {maxBytes:Int}` → `{text}`
- `bg.catchUp {}` → `{taskId}` (Task-`kind` = `catchup`; Nachhol-Lauf des Daemons: fällige Intervall-Jobs,
  Kalender-Termine seit dem letzten Lauf – im Hintergrund immer nachgeholt –, aktivierte Echtzeit-Jobs
  einmal; der Task endet, wenn alle für **diesen** Lauf zugelassenen Jobs fertig sind – ein Job, den der
  reguläre Plan schon hält, wird abgewartet und mitgezählt, bleibt aber dessen Job; kürzlich versuchte
  und nicht startbare stehen mit Grund in `result.skipped`; `task.cancel` bricht nur die eigenen Jobs
  dieses Laufs ab; pausiert/Sync aus → Task endet sofort mit `message`)
  Additives Taskresultat: `failed`, `retrySuggested`, `message`; WorkManager übernimmt die echte
  Retry-Auskunft und cancelt den eigenen nativen Auftrag bei Stop/Timeout. Ein leeres oder
  unterbrochenes Fenster erfindet keinen erfolgreichen Hintergrundlauf.

### 4.8 Share (`share.*`)
Siehe §5.

### 4.9 Analyse (`analyze.*`, `reclaim.*`)
- `analyze.start {location, platform:{volumeUsedBytes:Long?, otherAppsBytes:Long?, apps:[{package, label,
  appBytes:Long, dataBytes:Long, cacheBytes:Long}]?}?}` → `{taskId, remote:Boolean}`
  (Fortschritt: `doneItems` Dateien, `doneBytes`, `message` = „N Ordner · aktueller Ordner“; `platform` nur
  für lokale Pfade: belegter Platz des Volumes der Wurzel per `StatFs`, `otherAppsBytes` =
  `ExternalStorageStats.getAppBytes()` des primären Volumes mit Nutzungszugriff; fehlend/negativ = unbekannt;
  `apps` nur für die ganze Wurzel des primären Volumes mit Nutzungszugriff: je Paket
  `StorageStatsManager.queryStatsForPackage` – `appBytes` = APK/Code inkl. eigenem `Android/obb`, `dataBytes`
  = Daten inkl. eigenem `Android/data`, `cacheBytes` = Cache-Anteil der Daten; Einträge ohne `package` werden
  übergangen, fehlende/negative Zahlen = 0, `cacheBytes` höchstens `dataBytes`, leeres `label` = Paketname,
  doppelte Pakete zählen einmal, Apps ohne Bytes erscheinen nicht; der Kern prüft „ganzes primäres
  Volume“ selbst und ignoriert `apps` sonst); `result = {files, dirs, bytes, allocated:Long?, allocatedKnown,
  issues, protected, notes}` (`allocated` = belegter Platz der Wurzel, null ohne Baum; 2026-11-18).
  `<Volume>/Android/data|obb` und alles darunter sind geschützt: keine Issues, Status vollständig, eine
  geschützte Wurzel ergibt ein leeres, vollständiges Ergebnis
- `analyze.node {taskId, path:[String]}` → `{name, size, measured, isDir, kind, children:[{name, size, isDir,
  childCount:Int, kind}], location:String?, remote:Boolean, volumeTotal:Long?, volumeFree:Long?}`
  (`remote` Default false; Volumezahlen nur an der Wurzel und nur wenn bekannt;
  Kinder nach Größe absteigend, höchstens 500; `kind` =
  `dir|file|aggregate|protected|rest|apps|app`; Schätzzeilen nur in dieser Sicht: „Weitere App-Daten (laut
  Android, ≈)“ `protected` unter `Android/data` (nur ohne App-Liste), „≈ Nicht einzeln erfasst“ `rest` an einer
  ganzen Volume-Wurzel ohne andere Fehler; `size` der Vorfahren enthält sie, `measured` ist der gemessene Wert).
  Mit App-Liste an der Wurzel: „≈ Apps (laut Android)“ `kind:"apps"`, `isDir:true`, `childCount` = Zahl der
  Apps, `size` = Σ(`appBytes` + `dataBytes`); der Rest heißt dann „≈ System und Sonstiges“ =
  max(0, belegt − (gemessen − doppelt) − Σ Apps), wobei „doppelt“ = gemessene Bytes unter `Android/data` und
  `Android/obb` der Wurzel (höchstens Σ Apps), die auch in den App-Zahlen stecken; die Wurzel-`size` zählt sie
  einmal (= belegt, solange ein Rest bleibt), die Zeilen „Android“ und „≈ Apps“ enthalten sie beide.
  `path:["≈ Apps (laut Android)"]` (der Name dieser Zeile) → die App-Liste `{name, size, measured:0,
  isDir:true, kind:"apps", children, location:null}`; Kinder `kind:"app"`, `name` = App-Name, `isDir:false`,
  `size` = `appBytes` + `dataBytes`, dazu `package`, `appBytes`, `dataBytes`, `cacheBytes` (über 500 Apps:
  die kleinsten in einer `aggregate`-Zeile); tiefere Pfade → `not_found`. Ein echter Ordner gleichen Namens an
  der Wurzel wird dann von der App-Liste verdeckt.
  **Größe und Belegt (2026-11-18):** Anfrage optional `sort:"allocated"|"size"`; Antwort zusätzlich
  `allocated:Long` (belegter Platz inkl. Schätzzeilen darunter), `allocatedKnown:Boolean` und `sort`
  (geltende Sortierung; ohne `sort` „allocated“, wenn bekannt, sonst immer „size“); jedes Kind trägt
  `allocated`. Die höchstens 500 Kinder werden nach `sort` ausgewählt und geordnet, Schätzzeilen bleiben
  immer und belegen ihre `size`. `allocatedKnown:false` (ältere Gegenstelle, Backend ohne den Wert):
  `allocated` = `size`, die App zeigt „Belegt: unbekannt“. Ältere Kerne senden die Felder nicht
  (Kotlin: `allocated` = `size`, `allocatedKnown` false, `sort` „size“).
- `analyze.overview {taskId, path:[String], sort?, top:Int?}` → `{sort, allocatedKnown, largest:[{path, size,
  allocated, location}], types:[{extension, files, size, allocated}], aggregatedFiles, aggregatedSize,
  aggregatedAllocated, aggregatedNote:String?}` (2026-11-18): „Größte Dateien“ (Default 100, `top` 0–10000)
  und „Nach Dateityp“ (Endung klein ohne Punkt, „(ohne Endung)“, ab 200 Endungen „(weitere Endungen)“) des
  Ordners `path` mit Unterordnern; `path` der Dateien relativ zu diesem Ordner, `location` = Ordner der
  Datei. In „… N weitere Eintraege“ zusammengefasste Dateien zählen nur in `aggregated*`. Der Knoten
  „NTFS-Systemdateien“ (schneller NTFS-Weg) trägt in `analyze.node` `systemFiles:true` und in
  `analyze.overview` `location:null`: vom Dateisystem belegt, nicht zu öffnen oder zu löschen
- `analyze.issues {taskId}` → `{count:Int, text, notes:[String], protectedCount:Long, protectedText}`
  (`notes` Default leer; `text` enthält nur Leseprobleme, Hinweise stehen getrennt in `notes` und
  erscheinen an der Wurzel auch ohne Leseprobleme; `count` ohne geschützte;
  `protectedText` kann auch bei 0 gefüllt sein, wenn Android fremde App-Ordner nur ausblendet)
- `analyze.release {taskId}` / `reclaim.release {taskId}` → `{released:Boolean}`: gespeichertes Ergebnis
  sofort freigeben, auch ein erst später fertig werdendes. `false` = keines aufbewahrt. Danach sind
  Analyse-Knoten/-Hinweise und Duplikatgruppen/-Summary `not_found`. Kotlin gibt das frühere Ergebnis
  bei neuer Suche/Analyse, „Anderer Ort“ und `onCleared` frei. Der Kern entfernt bei Speicherdruck
  die ältesten fertigen Ergebnisse zuerst; keine feste Vier-Plätze-Kappung.
- `reclaim.start {location, minSize:Long}` → `{taskId, remote:Boolean}` (lokal: jede Datei ≥ `minSize` ist Kandidat, Vergleich
  parallel mit SHA-256; Fortschritt `message` = Phase); `result = {groups, reclaimable, errors, candidates, protected}`
- `reclaim.groups {taskId}` → `[{size, reclaimable:Long, items:[{location, mtimeMs}], contentVerified:Boolean}]`
  (`reclaimable` = belegter Platz, der beim Entfernen aller Kopien bis auf eine frei wird, 2026-11-18; ohne
  das Feld: `size` je weiterer Kopie); `reclaim.summary` und das Task-Ergebnis tragen
  `allocatedKnown` (`DuplicateReport.allocated_known`), ohne es zeigt die App „Belegt unbekannt“
  (ältere Kerne: nur lokale Suche gilt als bekannt)
  (`contentVerified` Default false, vollständiger SHA-256 als Inhaltsevidenz; MD5-/Providergruppen
  bleiben sichtbar, berechtigen jedoch nicht zum inhaltsgebundenen Fern-Papierkorb)
- `reclaim.summary {taskId}` → `{files, bytes, candidates, compared, groups, protectedCount, protectedText,
  errorCount, errorText, limit:String?, remote:Boolean, canRecycle:Boolean, recycleNote:String}`
  (`remote`/`canRecycle` Default false, `recycleNote` Default leer; `limit` = erreichte Walk-/Kandidaten-
  Grenze als unverändert sichtbarer Kerntext; `compared` wird angezeigt). Ohne bestätigtes
  `canRecycle` gibt es keine Papierkorbaktion. Lokale aktuelle Antworten liefern weiterhin true;
  bei verlorener Gegenstelle bleibt der Bericht abrufbar, Fähigkeit false samt Hinweis.
- `reclaim.recycle {taskId, locations:[String]}` → `{taskId, remote:true}`: Eingabe-ID = gespeichertes
  Duplikatergebnis, Ausgabe-ID = neue Aktion. Orte bleiben vollständig mit Backend-/Kontoidentität.
  Der Kern reserviert das Ergebnis, verlangt eindeutige bestätigte Pfade und eine verbleibende Kopie
  je Gruppe; jeder Host-Aufruf trägt erwartete Größe und SHA-256. Geänderter Inhalt wird nicht bewegt.
  Task-`result = {moved:Int}`; `reclaim.recycleResult {taskId}` → `{moved:[String]}` (Default leer)
  liefert auch bei Teilfehler/Abbruch exakt die erfolgreich verschobenen vollständigen Orte. Kotlin
  entfernt ausschließlich diese, danach `reclaim.release` für die Aktion. Der Kern aktualisiert
  auch die gespeicherten Gruppen, sodass eine wiederholte Auswahl die letzte Kopie nicht entfernt.
  Lokales Löschen verwendet weiterhin den bestehenden `fs.delete`-Papierkorbpfad.

Entfernte Analyse nutzt `analytics::scan_remote`: Share analysiert auf dem Host, SFTP/SSH-Agent
serverseitig, sonst begrenzte Backendlisten. Der gepoolte Ort wird vor Analyse/Duplikatsuche auf eine
lebende Verbindung aufgelöst. `message` zeigt Phase, Host-Ordner, Worker-Warten, Zusammenstellen,
Ergebnisübertragung/Prüfung und gegebenenfalls „Letzte Meldung … vor N s“ (ab fünf Sekunden).
`doneItems` zählt Dateien; `doneBytes` zählt erfasste Bytes, `totalBytes=0`. Nur während der
Ergebnisübertragung zählen diese Felder übertragene/gesamte Ergebnisbytes; danach wieder erfasste Bytes.
Der begrenzte alte Hostpfad ist ausdrücklich benannt. Ergebnisdetails bleiben durch das gemeinsam
angebotene Knoten-/Speicherbudget begrenzt, Größen und Dateizähler behalten die Gesamtwerte.

Hostzahlen (`ScanOutcome.volume/platform`) werden bei `remote:true` ausschließlich von der Gegenstelle
übernommen. Fehlende `volumeTotal`/`volumeFree`, App- oder Plattformzahlen bleiben unbekannt; kein Ersatz
aus der Platte oder Android-App-Statistik des Empfängers. Entfernte App-Zeilen öffnen keine lokalen
Android-App-Einstellungen. App-/Rest-/geschützte Ansichtszeilen ändern weder Baum noch Dateizähler.
Entfernte Duplikatsuche hat keine feste 200-Dateien-Kappung: Dateien ab `minSize` werden unter dem
Walk-/Kandidatenbudget verglichen; ohne Host-/Provider-Hash werden nur gleich große Kandidaten gelesen
(Anfang/Ende, erst bei Gleichstand vollständiger SHA-256). Teilberichte und Budgetgründe bleiben sichtbar.
Der Windows-Host bezeichnet seinen bestätigten remote-fähigen Speicher als Smart-Explorer-Papierkorb;
die Fähigkeit behauptet keinen nativen Windows-Systempapierkorb. Kein permanenter Löschfallback.

### 4.10 Update (`update.*`)
- `update.check {}` → `{current, latest, available:Boolean, notes:String?}` (`current` =
  `appVersion` aus der Init-Konfiguration, also `PackageInfo.versionName`)
- `update.download {}` → `{taskId}`; `result = {path, version}` (nach `<cache>/update/`, SHA-256 geprüft;
  `busy`, solange ein früherer Download-Task noch lebt)

### 4.11 Dokumentanbieter (`docs.*`, Android-Dokumente)
Der Anbieter der Android-Dokumentenoberfläche (Kotlin `SeDocumentsProvider`) fragt über diese Methoden. Nichts ist
standardmäßig freigegeben: Wurzeln existieren nur für die Bereiche, die der Nutzer unter „Ordner für Apps
bereitstellen“ freigegeben hat (`docs.settings.set`); eine nicht freigegebene oder unbekannte ID ist `not_found`.
Eine Tresor-Wurzel existiert nur, solange der Tresor entsperrt ist. `docs.roots` berührt kein Netz.
- `docs.roots {}` → `[{rootId, documentId, title, kind:"devices|conn|gdrive|vault", create:Boolean, localOnly:Boolean}]`
- `docs.document {documentId}` → `Eintrag`; `docs.children {documentId}` → `{loading:Boolean, error:String?, children:[Eintrag]}`:
  ein kalter Ordner antwortet `loading:true` sofort, `docs.changed` folgt, sobald er da ist; ein nicht erreichbares
  Gerät liefert `error` (Gerätetext) und keine Kinder.
- `Eintrag {documentId, name, dir:Boolean, size:Long, mtime:Long (Millisekunden), writable:Boolean}`
- `docs.create {documentId (Elternordner), name, dir:Boolean=false}` → `Eintrag`; ist der Name belegt, zählt der Name
  hoch (`name (2).ext`); in der Geräteliste (ohne Ordner als Elternteil) liefert es `permission`.
- `docs.rename {documentId, name}` → `{documentId}` (neue ID); `docs.delete {documentId}` → `{}`. Wurzeln sind nicht
  umbenenn- oder löschbar (`permission`).
- `docs.settings.get {}` → `{provider, devices, connections:[ID], vaults:[ID], choices:{connections:[{id,label}],
  vaults:[{id,label,unlocked,local}]}}`; `docs.settings.set {provider?, devices?, connections?, vaults?}` → gleiche Form.
- `docs.pending {}` → `{pending:Int}` (Anzahl unveröffentlichter Änderungen aller Engines, geöffnet oder nicht); `docs.retryPending {}` → `{pending:Int, failed:[String]}`.
- Ereignis `docs.changed {roots:Boolean, documents:[documentId], commitFailed:Boolean}` (§3): Wurzeln oder Ordner
  haben sich geändert; `commitFailed:true` heißt, ein Festschreiben ist fehlgeschlagen.

### 4.12 Bildschirm (`screen.*`, Android als Host und als Betrachter)
Quelle: `native/src/mobile/os/shared/domains/screen_host.rs` (Host), `screen_view.rs` (Betrachter); die zwei Binärwege
sind `screenPush`/`screenControl` (Host) und `screenPull` (Betrachter) in `native/android-bridge/src/screen_jni.rs`.

**Host** (dieses Telefon wird gesteuert):
- `screen.hostPrereqs {accessibility?, usageAccess?, appWindowCapture?, display?, encoders?, apps?}` → `{accessibility:"on|off|restricted", usageAccess:Boolean, appWindowCapture:Boolean}`; meldet die App als Host an.
- `screen.hostSessions {}` → `{sessions:[…]}`
- `screen.hostStop {session:Long}` oder `{session:"all"}` bzw. `{all:true}` → `{stopped:Int}`; beendet Sitzungen wie der Host-Nutzer.
- `screen.hostReady {session, width, height, encoder, hardware?, projection?}` → `{}` (nach dem Systemdialog oder für Standbilder)
- `screen.hostNotice {session, epoch, rateFloor}`, `{session, parameter, detail?}` oder `{session, inputRefused}` → `{}` (seit 2026-11-19): die niedrigste Rate des Encoders dieser Epoche, ein abgelehnter `setParameters`-Schlüssel (`video-bitrate` lässt den Kern das nächste andere Ziel erneut senden) bzw. eine Eingabe, die Android nicht ausgeführt hat (`inputRefused`: `gesture`, `text`, `action`, `timeout`, `button` — eine Maustaste ohne Gegenstück, nur links und „Zurück“ wirken — `secret` — ein Passwort- oder Webfeld mit Inhalt, den das Gerät nicht sieht; Tippen würde ihn ersetzen und unterbleibt; ein leeres solches Feld nimmt den Text — oder `field` — das Feld nahm den Text nicht an); der Kern meldet sie dem Betrachter als Hinweis (`encoder_notice:`), Encoder und Sitzung laufen weiter.
- `screen.hostEnded {session, reason}` → `{}`
- Eingaben des steuernden Betrachters liest die App über `screenControl(0, …)` als `{"op":"input","session":Long,"perform":Boolean,"events":[InputEvent]}` (Felder `session` und `perform` seit 2026-11-19): `session` ist die Host-Sitzung, zu der der Stapel gehört (0: ohne Sitzung). Die App führt jeden Stapel durch den Gestenzustand dieser Sitzung (je Sitzung eigener), ausgeführt wird er nur, solange die Sitzung besteht und `perform` gilt. Beim Ende einer Sitzung und wenn eine andere Sitzung die Steuerung übernimmt, verwirft der Kern deren wartende Stapel; Stapel mit einem Loslassen (Taste/Knopf hoch, Berührung endet) bleiben mit `perform:false` nur zum Abschließen des Gestenzustands. Gibt eine Sitzung die Steuerung ab oder endet sie, setzt ihr letztes Loslassen auch ihre eigenen noch wartenden Stapel auf `perform:false`; das Loslassen einer weiter steuernden Sitzung wird wie ihre Eingabe ausgeführt. Die Warteschlange wartet nie; bei Rückstau fasst sie reine Zeigerbewegungen und reine Raddrehungen zusammen.

**Betrachter** (dieses Telefon sieht einen anderen Bildschirm):
- `screen.devices {roomId?}` → `{devices:[{relation:"direct|room", relationId, deviceId, name, roomId, roomName, online,
  supported:Boolean|null, view:"off|ask|allow|null", control:"off|ask|allow|null"}]}` (aus Profilen und dem letzten
  `probe`; `null` = unbekannt)
- `screen.probe {relation, relationId, deviceId}` → `{supported, platform, view, control, monitors, input, codecs, limits}`
  (camelCase); fehlende Freigabe ist kein Fehler (`supported:true`, `view:"off"`).
- `screen.windows {relation, relationId, deviceId}` → `{windows, apps, listSource, limits}`
- `screen.viewOpen {relation, relationId, deviceId, mode:"view|control|preview", source?:"monitor:<id>|window:<id>",
  decoders:[{codec:"h264|tiles", profile:"cb|high"|null, hardware:Boolean, maxWidth?, maxHeight?}], displayWidth, displayHeight, maxFps}` → `{session:Long}`;
  der Fortschritt kommt als Ereignis `screenView`.
- `screen.viewSetMode {session, mode:"preview|full", source?, width?, height?, fps?, sharpness?, lossless?}` → `{}`
- `screen.viewInput {session, events:[Eingabe]}` → `{sent:Int}`; höchstens 256 Ereignisse je Aufruf (`invalid`).
  Eine Taste darf statt `hid_usage` mit `key` (Name aus der Tastentabelle) angegeben werden; `hid_usage` bleibt gültig.
- `screen.viewControl {session, action:"take|release"}` → `{}` · `screen.viewListWindows {session}` → `{}` (die Liste kommt als Ereignis `windows`)
- `screen.viewKeyframe {session}` → `{}`: fordert ein Schlüsselbild an (Grund `DecodeError`), wenn die Anforderung fällig ist.
- `screen.viewClose {session}` → `{}` (beendet die Sitzung; wiederholbar)
- Ereignis `{"type":"screenView","session":N,"kind":"pending|accepted|state|stream|stats|controlState|windows|error|ended",…}`:
  `pending {capability:"screenView|screenControl"}`; `accepted` die camelCase-Felder der Antwort des Hosts plus
  `path:"direct|relay"`; `state {state, reason}`; `stream {codec, profile, width, height, gop, encoder, hardware}`
  (bei **jeder** neuen Bildgruppe); `stats` die camelCase-Felder von `HostStats`, `rttMs` ist immer `null` (das Relais
  meldet keine Rundreisezeit); `controlState {holder:"viewer|other|null", blocked, held}` (`held`: `viewer_hidden|waiting_for_picture|release_pending|other` oder `null`, seit 2026-11-19: der Host hat Eingaben zurückgehalten); `windows` (wie `screen.windows`);
  `error {code, detail}`; `ended {code, detail}`.
- Fehlerarten: `invalid` (ungültige Eingabe, unbekannte Taste), `permission` (Steuern nicht erlaubt), `not_found`, `internal`.
  Der Code kennt `invalid_argument` nicht; `unavailable` ist dort nur ein Zustandswert eines Tresors (§4.13), keine Fehlerart.

**Binärer Weg `screenPull(session: Long, dst: ByteBuffer, timeoutMs: Int): Int`** (Betrachter; `dst` ist direkt):
- Kopf (16 Byte, little-endian) und danach `len` Nutzlastbytes: Bytes 0–7 `pts_us` (Aufnahmezeit des Hosts), 8–11 `flags`,
  12–15 `len`.
- Flags: Bit 0 Schlüsselbild, Bit 1 fertiges Bild `tiles` mit Bytes R,G,B,A (`width × height × 4`), Bit 2 erstes Bild einer
  neuen Bildgruppe (die App konfiguriert den Dekoder neu, nachdem sie das zugehörige `stream`-Ereignis gelesen hat),
  Bit 3 vollständige Zugriffseinheit (immer gesetzt), Bits 16–31 die niedrigen 16 Bit der Bildgruppennummer aus dem
  `stream`-Ereignis.
- Rückgabe: Anzahl geschriebener Bytes (`16 + len`, größer als 0) bei Erfolg; `-1` Zeitüberschreitung (nichts geschrieben);
  `-2` Sitzung beendet; `-3` Puffer zu klein (nur die Bytes 12–15 werden mit der nötigen Länge `len` geschrieben, wenn
  der Puffer mindestens 16 Byte fasst; das Bild bleibt in der Warteschlange); `-4` Brückenfehler (Puffer nicht direkt).
  `timeoutMs` wird auf 1000 begrenzt. Die Funktion wirft nie eine Java-Ausnahme und schreibt nie Bildbytes in ein Protokoll.

**Ereignisse des Hosts** (über `pollEvents`): `screenHostStart {session, source, still, maxWidth, maxHeight, viewerName,
viewerDeviceId}` und `screenSession {session, state, reason}` (§3).

### 4.13 Tresore (`vault.*`, Cryptomator-Tresore)
Quelle: `native/src/mobile/os/shared/domains/vaults.rs`, `vault_keys.rs`, `vault_compare.rs`. Die 22 Methoden stehen in
Rust und in `android/app/src/main/java/app/smartexplorer/android/api/VaultApi.kt`. Fehlerarten: §1, dort die Tresor-Codes.

Methoden mit `{taskId}` laufen als Aufgabe; das Ergebnis steht im Aufgabenergebnis, der Fortschritt im Ereignis `task`.

- `Site {site, label, location, kind, connection, state, replica:Boolean, format, cipher, rememberPassword:Boolean,
  autoLockIdleMin, lockOnScreenLock:Boolean, lockOnBackgroundMin, syncJobs:[String]}`; `state` ist `locked|unlocked|locking|unavailable`
  (`unavailable`: der Eintrag der Tresorliste ist nicht lesbar; das Ereignis `vault` meldet ihn als `locked`).
- `vault.list {}` → `{vaults:[{vaultId, sites:[Site]}]}` · `vault.show {site}` → `Site`
- `vault.lock {site?, keepUnsaved:Boolean=false}` → `{locked}` · `vault.lockAll {keepUnsaved:Boolean=false}` → `{locked}`
- `vault.setSettings {site, label?, autoLockIdleMin?, lockOnScreenLock?, lockOnBackgroundMin?}` → `Site`
- `vault.forgetPassword {site}` → `{}`
- `vault.detect {location}` → `{isVault, format, keySource, vaultId, problem, name}`
- `vault.add {location, label?}` → `{site, label}` · `vault.remove {site}` → `{site}`
- `vault.unlock {site, password}` → `{taskId}`; Ergebnis `{site, already}`. Mit `saved:true` oder `remember:true` →
  `invalid` mit dem Text „Gespeicherte Passwörter brauchen auf Android die Bestätigung der Displaysperre.“
- `vault.create {location, label?, password}` → `{taskId}`
- `vault.changePassword {site, oldPassword, newPassword}` → `{taskId}`; Ergebnis `{backup, rememberCleared}`
- `vault.rememberSaved {sealed}` → `{}` · `vault.savedSecret {site}` → `{sealed}` (versiegelt; `vault_no_saved_password`, wenn nichts gemerkt ist)
- `vault.syncCreate {site, target:"replica|site|location", with?, name?, direction?, deletePolicy?}` → `{job, name, siteB, createdSite}`;
  `with` ist für `site` und `location` Pflicht; ein Ereignis `jobs` folgt.
- `vault.check {site}` → `{taskId}` · `vault.compare {job}` → `{taskId}` (Vergleich eines Tresor-Jobs)
- `vault.compareItems {list, revision:Long, group?, offset?, limit?}` → `{items, nextOffset, total}`; ein veralteter Vergleich → `compare_stale`.
  Ohne `limit` alle Einträge ab `offset`.
- `vault.compareText {job, item}` → `{a, b, rows:[{left, right, equal}], crlf:Boolean, finalNewline:Boolean}`
- `vault.resolve {job, item, action, confirmed?}` → `{taskId}`; `vault.resolveAll {job, action, confirmed?}` → `{taskId}`;
  Ergebnis `{item, resolved, failed:[{item, error}]}`
- `vault.mergeApply {job, item, content}` → `{taskId}`; Ergebnis `{item, resolved:1, failed:[]}`; zu großer Text: `invalid`.

Ereignis `{"type":"vault","site":"…","state":"unlocked|locked|locking","reason":…|null}` (§3). Aufgaben eines Tresor-Ortes
(`vault://<SITE>/…`) bei Übertragung, Scan und Löschen sind privat: Meldungen werden unterdrückt, Fehlerpfade und
Fehlertexte ersetzt; der Titel nennt nur die Bezeichnung („Tresor <Bezeichnung>“). `syncProblem` mit `jobId` `vault:<job>`
meldet Konflikte eines Tresor-Syncs (§3).

### 4.14 Suche in Dateien (`search.content.*`)
Quelle: `native/crates/mobile/src/mobile/os/shared/content_search.rs`; Kotlin `api/TextApi.kt`. Plan
`docs/plaene/2026-11-27-dateien-suche-ansicht/plan.md` (B, E). Die Suche läuft dort, wo die Dateien liegen
(`vfs::content_search`: lokal auf allen Kernen, SSH-Agent, Share-Host, sonst Lesen über das Backend des Pools).

- `search.content.start {location, pattern, mode:"normal|extended|regex"="normal", matchCase=false,
  wholeWord=false, dotMatchesNewline=false, filters:String="", folderInclude:String?, folderExclude:String?,
  subfolders=true, hidden=false, contextLines:Int=0, maxHits:Long=0, filesOnly=false}` → `{taskId}`.
  Die Felder entsprechen `ContentQuery` (`native/crates/storage/src/agent_proto/core/content_query.rs`); dieselben
  Felder in snake_case werden ebenfalls gelesen. `filters` ist das Notepad++-Feld „Filter“; `folderInclude` und
  `folderExclude` sind reguläre Ausdrücke auf den relativen Ordnerpfad mit `/`; ein leeres Feld zählt als nicht
  gesetzt. Ein ungültiges Muster, ein ungültiger Ordnerausdruck, ein leeres Muster oder ein unbekannter Modus →
  sofort `invalid`, ohne Task. `trash://` → `invalid`. Task-Art `contentSearch`, Titel „Suche in Dateien: …“;
  Fortschritt `doneBytes` = gelesene Bytes, `doneItems` = durchsuchte Dateien, `totalItems` = Trefferzeilen.
  Ein Tresorort macht die Aufgabe privat (§4.13).
- `search.content.poll {taskId, since:Long=0}` → `{events:[Event], next:Long, files, bytes, hits, done:Boolean,
  canceled:Boolean, error:String?, summary:Summary?}`. Ereignisse vor `since` gibt der Kern frei; Kotlin übergibt
  beim nächsten Aufruf `next`. Höchstens 2000 Ereignisse je Antwort. `done=true` heißt: die Suche ist beendet und
  diese Antwort enthält ihre letzten Ereignisse. Sind 4096 Ereignisse nicht abgeholt, wartet die Suche.
  - `Event` `{type:"hits", rel, location, size, mtimeMs, last:Boolean, lines:[{line:Long (1-basiert), text,
    ranges:[[start,end]], truncated:Boolean, context:Boolean}]}` – `ranges` in UTF-16-Einheiten von `text`;
    eine Datei mit vielen Treffern kommt in mehreren Ereignissen, `last` markiert das letzte.
  - `Event` `{type:"skipped", rel, location, reason:"binary|unreadable|unlistable", detail:String?}`.
  - `Summary` `{filesSearched, filesMatched, hits, bytes, skipped, limited:Boolean}`.
- `search.content.cancel {taskId}` → `{}` (wie `task.cancel`; die Suche endet als `canceled`).
- Die letzten vier beendeten Suchen bleiben abfragbar; laufende bleiben immer. Unbekannte `taskId` → `not_found`.
- `respectIgnoreFiles=false` (auch `respect_ignore_files`) in `search.content.start` und `search.content.replace.start`:
  überspringt, was `.gitignore` (in einem Git-Arbeitsbaum), `.ignore` und `.git/info/exclude` ausschließen, wie ripgrep
  (`ContentQuery::respect_ignore_files`); aus = wie Notepad++.

**Ersetzen in Dateien** (`search.content.replace.*`; Quelle `native/crates/mobile/src/mobile/os/shared/content_search_replace.rs`,
`content_search_undo.rs`; Kotlin `api/ReplaceApi.kt`; Kern `vfs::content_replace`, `vfs::ReplaceJournal`; Plan
`docs/plaene/2026-11-28-ersetzen-masken-shell/plan.md`, Teil C). Gesucht wird wie bei `search.content.start` dort, wo die
Dateien liegen; geschrieben wird jede Datei über das Backend des Ortes (Stufe neben dem Ziel, vorher geprüft, dass die
Datei unverändert ist). Vor dem Überschreiben legt der Kern eine verschlüsselte Kopie des Originals im Ersetzungsjournal
an; scheitert sie, bleibt die Datei unverändert und kommt als `skipped`. Namen von Dateien und Ordnern (Plan
`docs/plaene/2026-11-29-namen-sperre-mcp/plan.md`, D2): ein Lauf ersetzt zuerst die Inhalte (jede geschriebene Datei wird
neu gelesen und verglichen), dann die Namen; der Baum wird mit denselben Filtern wie die Suche gelesen, Dateien ohne
Inhaltsprüfung (auch binäre), umbenannt wird tiefste zuerst, danach wird der Elternordner neu gelistet; der Wurzelordner
behält seinen Namen. Jede Umbenennung wird vorher im Journal vermerkt.

- `search.content.replace.start {location, <Felder von search.content.start>, replacement:String,
  selection:"all|hits|files"="all", hits:[Hit], files:[String], dryRun=false, content=true, fileNames=false,
  folderNames=false}` → `{taskId}` (auch `file_names`, `folder_names`, `dry_run`). `content` ersetzt die Inhalte,
  `fileNames` die Namen der Dateien, `folderNames` die Namen der Ordner; Namen nur mit `selection="all"`. `replacement` ist Pflicht
  (leer löscht die Treffer) und wird im Modus der Suche gelesen wie in Notepad++: Normal wörtlich, Erweitert mit den
  Escapes des Suchtexts, Regex mit der Boost-Formatsyntax (`$0`/`$&`, `$1`/`${1}`, `$+{name}`, `\U…\E`, `\L`, `\u`, `\l`,
  Bedingungen `?1ja:nein`). `all`: jeder Treffer unter dem Ordner (neuer Durchlauf); `hits`: nur diese Trefferzeilen einer
  früheren Suche; `files`: jeder Treffer in diesen relativen Pfaden. `dryRun` zählt nur und schreibt nichts.
  - `Hit` `{rel, line:Long (1-basiert), text, ranges:[[start,end]], truncated=false, size:Long, mtimeMs:Long}` – die
    Trefferzeile genau so, wie `search.content.poll` sie lieferte; `ranges` in UTF-16-Einheiten von `text` (der Kern
    rechnet sie in Bytes um); `truncated=true` ersetzt jeden Treffer dieser Zeile. Hat die Datei nicht mehr `size` und
    `mtimeMs`, wird sie mit Grund „seit der Suche geändert“ übersprungen.
  - Sofort `invalid`, ohne Task: fehlendes `replacement`, Ersatztext, den der Modus nicht lesen kann, leeres oder
    ungültiges Muster, unbekannte Auswahl, `hits`/`files` leer, `rel` absolut, mit `\`, `.` oder `..`, Zeile 0,
    `trash://`, `content`, `fileNames` und `folderNames` alle `false`, `fileNames`/`folderNames` mit `selection`
    `hits` oder `files`. Task-Art `contentReplace`, Titel „Ersetzen in Dateien: …“ (`dryRun`: „Vorschau Ersetzen: …“);
    Fortschritt `doneItems` = durchsuchte Dateien, `totalItems` = Ersetzungen. Ein Tresorort macht die Aufgabe privat.
- `search.content.replace.poll {taskId, since:Long=0}` → `{events:[Event], next:Long, files, replacements, namesChanged,
  done:Boolean,
  canceled:Boolean, error:String?, summary:Summary?}`; Freigabe, Höchstzahl (2000) und Warten (4096) wie bei
  `search.content.poll`.
  - `Event` `{type:"file", rel, location, replacements:Long}` – eine geänderte (bei `dryRun`: zu ändernde) Datei.
  - `Event` `{type:"skipped", rel, location, reason:String, reasonKey}` – unverändert gelassen; `reason` ist der deutsche
    Grund des Kerns, `reasonKey` einer von `binary|read_only|too_large|unreadable|unlistable_folder|changed|not_ansi|
    not_regular|backup_failed|journal_full|write_failed|name_invalid|name_exists|name_collision|rename_unsupported|
    rename_failed|verify_failed`; die Namensgründe betreffen Dateien und Ordner, `verify_failed` auch eine Datei, deren
    neu gelesener Inhalt vom geschriebenen abweicht; `journal_full`: der freie Platz des Journal-Datenträgers reicht
    für die Sicherung samt Reserve (5 %, höchstens 500 MiB) nicht, die Datei bleibt unverändert.
  - `Event` `{type:"renamed", location, relBefore, relAfter, folder:Boolean, replacements:Long}` – eine umbenannte (bei
    `dryRun`: umzubenennende) Datei oder ein Ordner; die Pfade relativ zum Ordner, wie sie bei der Umbenennung waren
    (tiefere Einträge kommen zuerst, ihre Ordner tragen dann noch die alten Namen); `location` ist der Ort von
    `relAfter` zu diesem Zeitpunkt. `namesChanged` zählt die bisher gemeldeten Umbenennungen.
  - `Summary` `{filesSearched, filesChanged, replacements, skipped, namesChanged, undoId:String?, canceled:Boolean}`; `undoId` fehlt bei
    `dryRun` und wenn nichts geändert wurde.
- `search.content.replace.cancel {taskId}` → `{}`: der Lauf endet nach der aktuellen Datei; die Antwort von `poll` trägt
  `canceled=true` und die Summen samt `undoId` der bis dahin geschriebenen Dateien; die Aufgabe endet als `canceled`.
- `search.content.replace.undo {undoId}` → `{restored:[rel], renamesUndone:[{relAfter, relBefore}], skipped:[{rel,
  reason}]}` (synchron): nimmt zuerst die Umbenennungen in umgekehrter Reihenfolge zurück (nur wenn der neue Pfad noch da
  und der alte frei ist; `renamesUndone` in der Reihenfolge des Zurücknehmens), stellt dann die Originale
  des Laufs über das Backend des aufgezeichneten Ortes wieder her; eine seitdem geänderte Datei bleibt, wie sie ist, und
  steht mit Grund in `skipped`. Fehlende `undoId` → `invalid`.
- `search.content.replace.history {}` → `{entries:[{undoId, createdMs, location, root, pattern, replacement,
  mode:"normal|extended|regex", filesChanged, replacements, namesChanged, state:"running|applied|partly_undone|undone|unreadable",
  bytes:Long}], totalBytes:Long}`, neueste zuerst; `bytes` ist der Platz des Laufs im Journal, `totalBytes` der des ganzen
  Journals; `unreadable`: das Protokoll des Laufs ist nicht lesbar, er lässt sich nur verwerfen.
- `search.content.replace.discard {undoId}` → `{undoId, bytes}` (synchron): löscht den Lauf mit seinen Sicherungen;
  `bytes` ist der freigegebene Platz, danach gibt es für ihn kein Rückgängig. Unbekannte `undoId` → `not_found`.
- Die letzten vier beendeten Läufe bleiben über `poll` abfragbar; laufende bleiben immer. Unbekannte `taskId` →
  `not_found`.

### 4.15 Textansicht (`text.*`)
Quelle: `native/crates/mobile/src/mobile/os/shared/text_view.rs`, `core/text_find.rs`, `core/text_json.rs`; Kern
`native/crates/engine/src/textview/`. Alle Spalten und Bereiche sind UTF-16-Einheiten (Kotlin-`String`-Indizes),
alle Farben 32-Bit-ARGB (`Color(Int)`). Zeilennummern sind 0-basiert.

```text
StyledLine {number:Long?, text, spans:[{start, end, fg:Long, bg:Long?, bold, italic, underline}]}
           (die Spans decken den Text lückenlos und geordnet ab; leere Zeile: keine Spans)
Colors     {theme, background, foreground, selection, lineHighlight, gutter}
```
- `text.open {location}` → `{docId, name, location, prefix, path, size, encoding (Anzeigename), encodingKey
  (utf8|utf8_bom|utf16_le|utf16_be|windows1252), language, markdown:Boolean, lines, complete}`. `prefix` + `path`
  = `location` (§2; `prefix` leer für lokale Pfade). Binärdaten (NUL in den ersten 8 KiB) → `unsupported` mit
  „keine Textdatei: …“; Ordner → `invalid`; Papierkorb → `invalid`. Zeilenindex und Hervorhebungsstützpunkte
  entstehen im Hintergrund; höchstens acht Dokumente bleiben offen, das am längsten unbenutzte wird geschlossen
  (danach `not_found` „Dieses Dokument ist nicht mehr geöffnet“).
- `text.status {docId}` → `{lines, complete, bytesDone, totalBytes, encoding, encodingKey, endings:{crlf, lf, cr},
  lineEnding:"CRLF|LF|CR"|null, mixedEndings:Boolean, error:String?}`.
- `text.lines {docId, first:Long=0, count:Int=100 (1–1000), theme:"light|dark"="light", language:String?}` →
  `{first, language, lines:[StyledLine], known:Long, complete:Boolean, colors:Colors}`. `language` leer oder
  fehlend = erkannte Sprache; ein unbekannter Name = `Plain Text`. Ein hinzugefügtes oder entferntes Sprachpaket
  gilt ab dem nächsten Aufruf.
- `text.find {docId, pattern, mode="normal", matchCase=false, wholeWord=false, fromLine=0, fromColumn=0,
  backward=false, wrap=true}` → `{found:false}` oder `{found:true, line, start, end, wrapped}`. Vorwärts: der erste
  Treffer ab der Position; rückwärts: der letzte Treffer vor ihr. Derselbe Abgleich wie §4.14; ungültiges Muster →
  `invalid`.
- `text.markdown {docId | text, theme}` → `{blocks:[MdBlock]}` – das Darstellungsmodell des Kerns
  (`markdown_model.rs`, Tag `type` in snake_case: `heading, paragraph, list, quote, code, table, rule, image, html,
  footnote_definition`; Läufe `{text, kind:{type:"text|code|line_break|image|footnote_ref|html", url?, title?},
  strong, emphasis, strikethrough, link}`); ein Codeblock trägt `{language, highlightedAs, lines:[StyledLine]}`.
  Über 16 MiB → `unsupported` (die Quelltextansicht bleibt).
- `text.close {docId}` → `{closed:Boolean}` · `text.languages {}` → `[{name, extensions:[String]}]`.

### 4.16 Sprachpakete (`languages.*`)
Quelle: `native/crates/mobile/src/mobile/os/shared/languages.rs`; Kern `LanguageStore` im App-Datenordner
(`<App-Datenordner>/languages`).
- `languages.list {}` → `[{name, origin:"builtin|added", languages:[{name, extensions}], license, path:String?,
  shadowedBy:String?, problems:[String]}]` (hinzugefügte zuerst).
- `languages.add {fileName, bytesBase64, name:String?}` → Paket wie oben (eine `.sublime-syntax`-Datei aus der
  Android-Dateiauswahl, höchstens 16 MiB). Schon vorhanden → `exists`; ungültig → `invalid`.
- `languages.remove {name}` → `{}`; eingebaute Sprache → `invalid`; unbekannt → `not_found`.

### 4.17 Project Sync (`project.*`)
Quelle: `native/crates/mobile/src/mobile/os/shared/domains/project.rs`, Engine `crate::project`; Plan
`docs/plaene/2026-12-08-project-sync/plan.md` C7 „Android“, Oberflächendoku `docs/oberflaechen/project-sync.md`.
Ausnahme von §2: Die Antworten behalten die Feldnamen der Engine in snake_case (Kotlin liest sie mit `@SerialName`
in `ProjectApi.kt`); die Argumente sind camelCase. Jede Ablehnung oder jeder Fehler der Engine kommt als Fehlerart
`project_failed` mit dem deutschen Text der Engine; fehlende oder ungültige Argumente als `invalid`. `project` ist
Name, ID oder eindeutiger ID-Anfang eines Projekts.
- `project.list {}` → `[{id, name, role:"hub|member", folder, state, goal:String?, work_folders:[String],
  devices:Int}]`; kein Ereignis.
- `project.status {project}` → auf dem Hauptgerät sofort `{"status": ProjectStatus}` (nur lokale Dateien); auf einem
  Mitglied `{"taskId": …}`, ein Task der Art `project`, der die Antwort des Hauptgeräts über Share liest; sein
  Ergebnis ist `ProjectStatus`. Kein Ereignis. `ProjectStatus` = `{id, name, role, folder, hub, work_folders,
  rules, cache_minutes, state, pairs, host_quiet, devices, hub_answer, results, conflicts, blocked, shares,
  ambiguous, overlapping, refused, submit_interrupted, warnings}` (Engine `service.rs`). Die Brücke liest mit
  `status_view_in`: eine unterbrochene Abgabe des Hauptgeräts setzt sie nicht fort, sondern meldet
  `submit_interrupted:true` und die Warnung „Abgabe unterbrochen – „Abgabe fortsetzen“ setzt sie fort.“; erst
  `project.submit` setzt sie fort (Abweichung A-49).
- Kurze Änderungen antworten sofort mit dem Bericht der Engine und senden danach `projects` und `jobs`, auch nach
  einem Fehler (ein Schritt davor kann das Projekt geändert haben):
  - `project.create {name, folder, workFolders:[String]}` → `ProjectRecord {id, name, root, role, hub_device_id,
    members, shared}`.
  - `project.join {contact, hubFolder, folder}` → `{record, shares, hints}`.
  - `project.add_member {project, contact, memberFolder:String?}` → `{record, shares, hints}`.
  - `project.remove_member {project, device}` → `ProjectRecord`.
  - `project.leave {project}` → `{dissolved, removed_setups, hints}`.
  - `project.folders {project, folders:[String]}`, `project.rules {project, rules:[String]}`,
    `project.cache {project, minutes}` → `ProjectRecord`.
  - `project.cleanup {}` → `{removed_setups, removed_marks, notes}`.
  `project.join` und `project.add_member` lesen dabei Dateien des anderen Geräts über Share synchron im
  Brückenaufruf (`members_join.rs` `read_hub_project`, `find_member_folder`, `read_member_file`); ein unerreichbares
  Gerät hält den Aufruf bis zur Zeitgrenze der Share-Verbindung, ohne Abbruch. Kotlin ruft sie auf `Dispatchers.IO`
  (`Core.call`), die Oberfläche hängt nicht.
- Lange Aktionen antworten `{"taskId": …}`, einen Task der Art `project` (abbrechbar über `task.cancel`); sein
  Ergebnis ist der Bericht der Engine, danach folgen `projects` und `jobs`, auch nach einem Fehler oder Abbruch:
  - `project.start {project, goal, reason}` → `{project, joined, state, pairs, host_quiet, hub_answer,
    awaited_holders, notes, reread_hint}`; leeres Ziel oder leerer Grund → `invalid` vor jeder Aufgabe.
  - `project.submit {project}` → `{project, runs, skipped, blocked, conflicts, state, result, notes}`.
  - `project.resolve {project, path, keep:"this|other|both", device:String?}` → `{project, path, keep, device, ok,
    text, state, conflicts}`.
  `submit` und `resolve` melden jedes verwaltete Setup des Projekts für die Dauer des Tasks beim geteilten Speicher
  an (`project::hold_storage`): fehlt „Zugriff auf alle Dateien“, endet der Task mit `project_failed` „Dateizugriff
  fehlt: Zugriff auf alle Dateien erlauben.“; wird der Zugriff während des Tasks entzogen, bricht er ab. Ihre Läufe
  tragen die Läuferkennung `Android`.
- `project.wait` ist keine Brückenmethode (ein Schritt des MCP-Werkzeugs für Agenten, Plan C7 „Ausnahmen“).
- Ereignis `projects` kommt nur aus Brückenaufrufen. Zustandswechsel aus dem Takt des eingebetteten Dienstes (Antwort
  des Hauptgeräts, Konflikte aus Hintergrundläufen) senden kein Ereignis; die Seite „Projekte“ lädt Liste und Status
  des Hauptgeräts alle 15 s neu.

## 5 Share (`share.*`)
Grundlage: `docs/lesungen/2026-09-25-android-share-facade-map.md` (Rezepte 1–9). Der Share-Dienst läuft
im eingebetteten Daemon; die Fassade nutzt dieselben IPC-Client-Funktionen wie die Desktop-GUI
(`daemon::drain_share_worker_events`, `send_share_command`, `refresh_share_worker_checked`,
`open_share_backend`, `exec_share`) und dieselben `ShareProfiles::*_persisted`-Funktionen; freie
Profiländerungen laufen über `mutate_persisted` + `merge_user_edits` (egui-freie Logik aus
`app/core/share_profile_edits.rs`, nach `share/os/shared/` verschoben). `default_home` = `homeDir`
aus der Init-Konfiguration (primärer Speicher und genauer Legacy-Home-Migrationsfakt), Gerätename
ebenso. Neue Profile/Räume exportieren nichts automatisch. Die Laufzeit holt Worker-Ereignisse selbst **im Prozess** am
eingebetteten `ShareHost` ab (kein TCP): alle 300 ms, solange die Teilen-Seite sichtbar ist oder ein
Pairing läuft (`share.watch`), sonst alle 5 s bei sichtbarer App und alle 60 s im Hintergrund
(`sys.hostState.foreground`); sie hält den letzten Snapshot und sendet `share`/`shareRequest`.
```text
ShareStatus {running, connected, relayUrl:String?, lastError:String?, server:String?,
  lanPresence:String, lanPresenceEnabled:Boolean, identity:{deviceId, deviceName, fingerprint, directCode},
  devices:[{contactId, name, status, statusText, online:Boolean, location, lan:Boolean,
            shareBack:Boolean, write:Boolean?, autoConnect:Boolean, autoOpen:Boolean}],
  execProvider:{available:Boolean, provider, detail, userLabel, runAsSupported:Boolean},
  execTargets:[{targetKey, relation:"direct|room", roomId:String?, roomName:String?, deviceId, name,
                fingerprint, enabled:Boolean, baseAuthorized:Boolean, policyRevision:Long,
                runAs:"standard"|Konto, programs:[String]}],
  rooms:[{profileId, roomId, name, status, autoJoin, location:String?,
          policy:{membersMayWrite:Boolean,confirmNewMembers:Boolean},
          members:[{deviceId, name, publicKey, nodeId, fingerprint, status, location, blocked:Boolean,
                    admission:"Admitted|Pending"}]}],
  incoming:[Request], outgoing:[Request],
  exports:{direct:[{label, path, access:"read_only|read_write", allowSystemWrites:Boolean}],
           rooms:{<profileId>:[{label,path,access,allowSystemWrites}]}},
  connectionExports:{direct:[{account,access}],rooms:{<profileId>:[{account,access}]}},
  writeGrants:[{deviceId,name,publicKey,nodeId,fingerprint,state:"Accepted|Ignored|Reconfirm",
                write:Boolean,active:Boolean,canSetWrite:Boolean}],
  autoHomeMigrations:[{scope,path}],
  discovery:{offer:{offerId, target, alias, untilMs, rights:Rights?}?, advertisements:[{discoveryId, kind:"direct|room",
             alias, expiresMs, compatible:Boolean}], exchange:{exchangeId, state:"running|done|failed|canceled",
             message:String?}?},
  removedDevices:[{deviceId, name}], notices:[String]}
Request {requestId, contactId:String?, name, stateText, canAccept, canReject, canRetry, canDelete,
  message:String?, timeMs:Long}
```
- `share.status {}` → `ShareStatus` (letzter Snapshot des Pollers; billig); dazu
  `power:{idleSupported:Boolean?, idleActive:Boolean, keepaliveSecs:Int?, lastServerContactMs:Long?}`
  (Ruhemodus des Share-Servers, Fähigkeit `idle_keepalive_v1`; `idleSupported:null` = noch nicht verbunden)
- `share.wake {networkChanged:Boolean}` → `{ok:Boolean, reconnected:Boolean}`: Verbindungsprobe (Wach-Alarm,
  Netzwechsel); wartet bis zum Ende der Probe (≤ 12 s); bei `networkChanged` zusätzlich `network_change` am
  Iroh-Endpunkt
- `share.watch {active:Boolean}` → `{}` (Teilen-Seite sichtbar → schneller Takt)
- `share.serverInfo {}` → `{server,security:"encrypted|plaintext|none",summary,plaintext:Boolean,
  ignoredPlaintext:Int,migrated:Boolean}`: kanonische gespeicherte Adresse mit Schema/optionalem
  Zertifikatspin. Nackte alte Adressen werden atomar zu `tcp://` umgeschrieben, ihre Bedeutung bleibt.
  `migrated` beschreibt nur den Aufruf, der tatsächlich umgeschrieben hat; Klartext bleibt sichtbar.
- `share.setServer {server, allowPlaintext:Boolean=false}` → gleiche Form wie `serverInfo`. Leere Eingabe
  entfernt den Server (nur LAN). Neue Adresse ohne Schema = TLS/WSS auf Port 51820. TCP/WS/HTTP braucht
  ausdrückliches „Unverschlüsselt erlauben“. Neue Eingaben mischen TLS und Klartext nicht, HTTPS/HTTP
  wird als WSS/WS gespeichert. Alte Klartexteinträge einer TLS-Liste werden ignoriert und gezählt;
  kein TLS-Klartext-Fallback. Selbst signierte Zertifikate nur per `#sha256=`-Pin. Status und Einstellungen
  zeigen verschlüsselt beziehungsweise „⚠ unverschlüsselt“; gespeicherte Bedeutung wird nicht repariert
  oder verschlüsselt behauptet, bevor der Nutzer eine TLS-Adresse speichert.
- `share.setOnline {online}` → `{}` (`auto_connect`)
- `share.setName {name}` → `{}`
- `share.suggestPin {}` → `{pin}` (sechs zufällige, nicht triviale ASCII-Ziffern)
- `share.discoverable {target:"direct"|<roomProfileId>, alias, pin, minutes, allowWeakPin:Boolean=false,
  preset:String?, rights:Rights?}` → `{}` (`preset`/`rights` nur für `target:"direct"`: die Rechte des
  Geräts, das sich mit diesem Angebot koppelt, §5.1; bei einem Raum `invalid`) ·
  `share.stopDiscoverable {offerId}` → `{}`
  (1–30 Minuten; PIN kürzer als sechs Unicode-Zeichen, periodische Wiederholung, einfache Ziffernfolge
  oder häufige PIN liefert ohne Opt-in `weak_pin`. Leere PIN bleibt auch mit Opt-in `invalid`.
  Angebot endet nach erster erfolgreicher Kopplung oder fünf Fehlversuchen; native Regeln sind maßgeblich.)
- `share.discover {}` → `{}` (Ergebnisse erscheinen in `discovery.advertisements`)
- `share.connect {discoveryId, pin, shareBack:Boolean=false}` → `{}` · `share.cancelConnect {exchangeId}` → `{}`
  (Nichtleere fremde PINbytes unverändert, auch alte kurze PIN; nur eine ausdrückliche Rückfreigabeauswahl
  öffnet zusätzlich eigene Freigaben. Ein Raumbeitritt erzeugt keine eigenen Exports.)
- `share.unconfirmedPairings {}` → `{pairings:[{exchangeId,kind:"direct|roomInstalled|roomShared",
  contactId:String?,roomProfileId:String?,label,revocable:Boolean}]}`
- `share.resolvePairing {exchangeId,revoke:Boolean}` → `{}` oder bei Entzug der vorhandene
  Endpoint-Cleanupbericht. `revoke:false` schließt nur den Hinweis; true entfernt den installierten
  Kontakt/Raum. Fehlgeschlagener Entzug erhält den Hinweis; `roomShared` ist nicht zurückholbar,
  deshalb Hinweis und gegebenenfalls neuen Raum anlegen. Unbekannte ID = `not_found`.
- `share.addDirect {code, name, shareBack:Boolean=false}` → `{contactId,shareBack:Boolean}`
  (kanonischer gespeicherter Wert; Wiederholung erhält ältere ausdrückliche Rechte). Bei erfolgreicher
  Kontaktanlage und fehlgeschlagener zusätzlicher Rückfreigabe nennt der Fehler den gespeicherten Kontakt
  und den retrybaren Weg (Hinzufügen wiederholen oder `setShareBack`), statt Erfolg zu behaupten.
- `share.removeDevice {contactId}` → `{removedFavorites:Int, orphanedJobs:[String]}`
- `share.readmit {deviceId}` → `{}`
- `share.createRoom {name, preset:String?, rights:Rights?}` → `{profileId, code}` (ohne Rechte wartet der
  Raum mit `pendingRights` „Rechte offen“, §5.1) · `share.joinRoom {code, name}` → `{profileId}` (der
  beigetretene Raum gibt nichts frei und wartet ebenso) ·
  `share.roomCode {profileId}` → `{code:String?}` · `share.leaveRoom {profileId}` → `{}` ·
  `share.removeRoom {profileId}` → `{removedFavorites:Int, orphanedJobs:[String]}`
- `share.requestAccess {contactId, message:String?}` → `{}` · `share.decide {requestId, accept:Boolean,
  preset:String?, rights:Rights?}` → `{}` (Annahme mit Rechten setzt Ordner und Schreiben in derselben Transaktion, Befehle, Terminal und
  Bildschirm über das Exec-Grant-Journal des Hintergrunddiensts; ohne Rechte gelten die Code-Rechte oder „Rechte offen“, §5.1) · `share.retry {requestId}` → `{}` · `share.deleteRequest {requestId}` → `{}`
- `share.addExport {scope:"direct"|<profileId>, path, label:String?}` → `{}` ·
  `share.removeExport {scope, path}` → `{}` (neue Rootanlage muss ein vorhandenes lokales Verzeichnis sein
  und ist RO; Entfernen nutzt den exakten gespeicherten Pfad)
- `share.setExportAccess {scope,path,access:"read_only|read_write",allowSystemWrites:Boolean?,
  expectedAccess:"read_only|read_write"?}` →
  `{persisted:true,changed:Boolean}`: bestehendes Root ändern; ausgelassenes Systemwrite-Feld erhält
  die bewusste Einstellung. Systemorte werden nur nach zusätzlicher ausdrücklicher Auswahl beschreibbar;
  eigene App-Daten bleiben unzugänglich. `expectedAccess` prüft das aktuelle Root-Recht innerhalb
  derselben Profil-CAS. Android gibt es bei einer reinen Systemwrite-Änderung mit, damit ein
  zwischenzeitlicher Entzug von RW nicht durch das unveränderte alte Recht überschrieben wird.
- `share.connections {scope}` → `{connections:[{account,label,shared:Boolean,access:String?}],
  sharedConnections:[{account,access}],warning}` aus dem strikten Saved-Store. Fehler wird sichtbar,
  keine still leere Liste als neue Freigabegrundlage. Konten sind literal gespeicherte IDs/Präfixe.
- `share.setConnectionExport {scope,account,shared:Boolean,access:"read_only|read_write"?,
  expectedShared:Boolean?}` →
  `{persisted:true,changed:Boolean}`: neue Auswahl RO, fehlendes `access` erhält bestehende Rechte
  auch bei CAS-Retry. `shared:false` entfernt nur dieses Konto, auch wenn nicht mehr gespeichert,
  und darf kein access enthalten. `expectedShared` prüft die aktuelle Auswahl innerhalb derselben
  Profil-CAS. Android sendet bei einer Rechteänderung an einem bereits freigegebenen Konto
  `expectedShared:true`; ein zwischenzeitlicher Entzug führt zum Fehler mit Neuladehinweis statt
  zur erneuten Freigabe. Gespeicherte Zugangsdaten werden nur für die bewusste Auswahl benutzt.
- `share.setContactWrite {deviceId,publicKey,nodeId,fingerprint,write:Boolean,name?}` →
  `{persisted:true,changed:Boolean}`: volle Pins aus `writeGrants`, `nodeId` auch bei Legacy leer mitgeben.
  Schreiben nur bei aktueller aktiver Identität; kein neuer Grant, keine Aufhebung eines Entzugs als Reparatur.
- `share.allowGrantAgain {deviceId,publicKey,nodeId,fingerprint,name?}` → `{persisted:true,changed:Boolean}`:
  bestehende inaktive lokale Grantidentität bewusst wieder zulassen; volle Pins und eindeutige Geräte-ID
  werden erneut geprüft. Kein Exec-Opt-in. `share.readmit` bleibt für gespeicherte entfernte Geräte erhalten.
- `share.withdrawGrant {deviceId,publicKey,nodeId,fingerprint,name?}` → `{persisted:true,changed:true}`:
  expliziter Entzug auch eines rein eingehenden Grants ohne `contactId`. Innerhalb derselben CAS werden
  die eindeutigen vollständigen Pins erneut geprüft und der zentrale Schlüssel-/Knotenentzug samt
  Alias-/Legacy-Historie und Exec-Entzug verwendet. Das Grant bleibt Ignored für bewusste Wiederzulassung;
  kein freies Secretcleanup und kein stilles Löschen der Widerrufshistorie.
- `share.setShareBack {contactId,shareBack:Boolean}` → `{persisted:true,changed:Boolean}`:
  bewusst an kann erneut freigeben, aus entfernt keine frühere ausdrückliche Freigabe. Entzug ist separat.
- `share.access {}` → `{deviceFolders:[{deviceId,publicKey,choice:"all"|"none"|"selected",count}], notices:[{direction:"outgoing"|"incoming",deviceId,deviceName?,contactId?,reason,message,remedy,count,lastAt,retryInSecs?}], gaps:[{kind:"not_shared"|"reconfirm"|"rights_pending",deviceId,deviceName,contactId?,message,action}], reconfirm:Int, storageAccess:Boolean?, sharesFolders:Boolean, workerError:String?}` (Plan 2026-11-06, R1/R3/R5/R9/R10): abgelehnte Sitzungen in beiden Richtungen aus dem Worker, Geräte ohne Zugriff auf die eigenen Freigaben aus den Profilen. Ein nicht lesbarer Worker ergibt leere `notices` und `workerError`, nie einen Fehler.
- `share.reconfirmAll {}` → `{persisted:true,changed:Boolean}`: jede Freigabe im Zustand „neu bestätigen“ wird wieder aktiv (Exec aus, ohne Rechte wartet sie auf „Rechte festlegen“); gesperrte bleiben gesperrt.
- `share.setRoomPolicy {profileId,roomId,membersMayWrite:Boolean?,confirmNewMembers:Boolean?}` →
  `{persisted:true,changed:Boolean}`; mindestens ein Feld. Exakte Profil-/Raumidentität erforderlich;
  Android sendet nur die geänderten Felder, damit die Bestätigungswahl kein unverändertes altes
  Schreibrecht erneut setzt. Pending/Blocked werden dadurch nicht zugelassen und Exec wird nicht aktiviert.
- `share.setRoomMember {profileId,roomId,deviceId,publicKey,nodeId,fingerprint,name?,
  action:"admit|block|allow"}` → `{persisted:true,changed:Boolean}`: eindeutige volle Mitgliedspins
  erneut im neuesten Profil prüfen; Pending bewusst zulassen, Identität sperren oder wieder zulassen.
  Namensähnlichkeit genügt nicht. Wiederzulassen aktiviert keine Befehle.
- `share.policy {}` → `{requests:"Ask|AutoAccept",warning:String?,codeRights:Rights?}` aus dem vorhandenen
  privaten Gerätepräferenzstore; fehlende/kaputte Datei wirkt als Ask mit Hinweis.
- `share.setPolicy {requests:"Ask|AutoAccept", preset:String?, rights:Rights?}` → `{requests,persisted:true}`:
  ausdrücklicher Opt-in für AutoAccept, keine neue Policydatei und keine Löschung der Withdraw-/Legacy-
  Historie. `preset`/`rights` setzen die Code-Rechte (§5.1), die die automatische Annahme vergibt; ohne
  Code-Rechte nimmt sie ohne Rechte an und das Gerät wartet („Rechte offen“).
- `share.exec {location, command, shell:Boolean, timeoutSecs:Int}` → `{taskId}`;
  `result = {stdout, stderr, exitCode:Int?, timedOut, truncated}` (`daemon::exec_share`, Ausgabe ≤ 1 MiB;
  `shell:false` trennt an Leerraum, Anführungszeichen gruppieren, ein Backslash ist wörtlich außer vor
  Leerraum oder Anführungszeichen; eine verweigerte Freigabe kommt als `permission`)
- Exec-Host (dieses Gerät führt Befehle anderer Geräte aus; Anbieter `android-subreaper`: jeder Befehl
  läuft unter einem eigenen Subreaper-Zwischenprozess mit `/system/bin/sh -c`, Abbruch, Zeitlimit und
  Entzug beenden den ganzen Prozessbaum; Arbeitsordner ohne `cwd` = `homeDir`, `HOME` = `homeDir` und
  `TMPDIR` = `<cache>/tmp`, sofern der Aufrufer sie nicht setzt; Start und Ende eines Befehls lösen
  sofort ein `share`-Ereignis aus). Freigaben gelten wie am
  Desktop je exakter Identität; `execTargets` entsteht wie `exec_device_views` (Direkt-Freigaben und
  Raummitglieder), Schlüssel `direct/<deviceId>/<fingerprint>` bzw. `room/<roomId>/<deviceId>/<fingerprint>`:
  - `share.setExec {targetKey, enabled:Boolean, programs:[String]?}` → `{revision:Long}` (`daemon::mutate_exec_grant`;
    `programs` ersetzt die Programmliste im selben Schritt (leer = volle Shell), Android sendet immer den
    Standardnutzer; fehlt `programs` oder ist es `null`, bleibt die Liste unverändert; jeder Eintrag wird vor
    der Prüfung um Leerraum gekürzt; ein Eintrag ist ein Programmname oder ein absoluter Pfad, sonst `invalid` vor jeder Änderung;
    Journal wie am Desktop; Schlüssel gegen den aktuellen Profilstand aufgelöst, sonst `not_found`;
    nur vollständig gespeichert **und** angewendet gilt als Erfolg, sonst Fehler mit Detail;
    `enabled:true` bei nicht verfügbarem Anbieter → `unsupported` mit Grund, bei nicht aktiver
    Grundbeziehung (`baseAuthorized:false`) → `conflict` wie am Desktop)
  - `share.execJobs {}` → `{active:[ExecJob], history:[ExecJob]}` mit `ExecJob {direction:"incoming|outgoing",
    execId, peerDeviceId, peerName, program, state, startedAt:Long?, finishedAt:Long?, exitCode:Int?,
    message:String?}`; `state` = Lebenszyklus in snake_case (`running`, `exited`, `cancelled`,
    `timed_out`, `revoked`, …), Zeiten in Sekunden seit 1970; eingehende vor ausgehenden, `history`
    unsortiert (die App sortiert)
  - `share.cancelExecJob {direction, execId, peerDeviceId}` → `{}` (nicht mehr aktiv → `not_found`)
  - `share.execLog {lines:Int?}` → `{entries:[{at, event, title, device, deviceId, detail, kind, account, approval}], max:1000}`
    (neueste zuerst; `lines` wird auf 1 bis 1000 begrenzt, Standard 200; `event`
    `auth_rejected|penalty_refused|start_refused|started|finished|approval_requested|approval_granted|approval_denied|approval_cancelled|approval_unavailable|grant_expired|helper_refused`, sonst ein anderer gespeicherter Name oder `unreadable`;
    `kind` `exec` oder `screen` (Zeilen ohne Art sind Exec-Zeilen); `account` ist das Konto eines Starts, leer wenn
    die Zeile keines nennt; `approval` `not_required|once|always|denied|cancelled|unavailable`, leer wenn keine Angabe)
- Zugriffsrechte je Gerät (Befehle, Terminal, Bildschirm ansehen, Bildschirm steuern). Jede Fähigkeit hat den
  Schlüssel `execCommands`, `execTerminal`, `screenView` oder `screenControl` mit der Entscheidung
  `off|ask|allow`; `targetKey` wie bei `share.setExec`. Nur die Fähigkeiten, die dieses Telefon anbietet (`share.status` → `execProvider.capabilities`):
  - `share.setAccess {targetKey, account?:{kind:"own"}, capabilities?:{<Fähigkeit>:"off|ask|allow"}, programs?:[String], validUntil?:Int|null}`
    → `{revision:Long, access:{account, accountLabel, capabilities, validUntil, expired}}`. Fehlende oder `null`-Felder
    bleiben unverändert; `validUntil:null` entfernt das Ende, eine Zahl (Sekunden seit 1970) muss in der Zukunft liegen;
    ohne jede Änderung `invalid`. `account` ist nur `{"kind":"own"}` (sonst `unsupported`). Eine Fähigkeit, die dieses
    Telefon nicht anbietet, ist `unsupported`; eine Fähigkeit auf `ask` oder `allow` bei fehlendem Anbieter ist
    `unsupported`, bei nicht aktiver Grundfreigabe `conflict`. Unbekanntes Gerät `not_found`. Nur gespeichert und
    angewendet gilt als Erfolg, sonst `internal` mit Angabe, was fehlt.
  - `share.accessApprovals {}` → `{pending:[{id, deviceName, deviceId, fingerprint, relation, room, capability,
    capabilityLabel, text, accountLabel, command, requestedAt, surface, olderClientTerminal}]}`, älteste zuerst; leer,
    solange kein Worker läuft. `capability` ist der Schlüssel der Fähigkeit; `command` ist `{mode:"argv",program,args}`,
    `{mode:"shell",text}`, `{mode:"login"}` oder `null` (Bildschirm).
  - `share.decideAccessApproval {approvalId, decision:"once|always|deny"}` → `{}`. Eine ungültige ID (32 Hexadezimalzeichen)
    ist `invalid`; eine Rückfrage, die nicht mehr offen ist, `not_found`.
  - `share.reportApprovalUndeliverable {approvalId}` → `{}`: Die App kann die Rückfrage weder als Dialog noch als
    Benachrichtigung zeigen. Der Host verweigert den Start dann mit dem Ergebnis `approval_unavailable`; er erlaubt nie.
- Share-Einstellungen je Gerät, Raum und Freigabe (alle → `{persisted:true, changed:Boolean}` außer wo genannt):
  - `share.setContactOptions {contactId, autoConnect:Boolean?, autoOpen:Boolean?}` (mindestens eines)
  - `share.resetContactTrust {contactId}` (vergisst die gepinnte Identität, entzieht die Autorisierung, Exec aus)
  - `share.renameRoom {profileId, name}` (leer = „Raum“, ≤ 256 Byte, keine Steuerzeichen)
  - `share.rejoinRoom {profileId}` (`autoJoin` wieder an)
  - `share.resetMemberTrust {profileId, deviceId}` (Präsenz vergessen)
  - `share.moveExport {scope, path, offset:-1|1}`
  - `share.setDirectOnline {online:Boolean}` → `{online}` (bis zum Neustart des Workers; ohne Worker `network`)
  - `share.setLanPresence {enabled:Boolean}` → `{enabled}`
  - `share.renewCode {}` → `{directCode, warning:String?}` (Worker kurz gestoppt, Direkt-Freigaben pausieren, Exec aus)
Nicht auf Android: LAN-Uplink, Anfragen im Altformat, Exec als anderes Konto.

### 5.1 Rechte beim Verbinden (Plan 2026-10-31 §F, F1–F7, Paket G1)
Grundsatz: Jede neue Verbindung (Annahme einer Direkt-Anfrage, auch der neuen Anfrage eines widerrufenen
oder ignorierten Geräts mit Herkunft `readmitted`, automatische Annahme, PIN-Kopplung auf
beiden Seiten, „Auch meine Freigaben öffnen“, Hintergrund-Reparatur, Gerät mit neuem Schlüssel, wieder
erlaubte Freigabe ohne Rechte, erstellter und beigetretener Raum) entsteht **ohne jedes Recht** und steht
in `pendingRights` („Rechte offen“). `share.confirmRights` setzt die gewählten Rechte als Ganzes (alles
oder nichts; ändert es Befehle, Terminal oder Bildschirm, über das Exec-Grant-Journal des
Hintergrunddiensts, der dafür bei Bedarf startet); `share.cancelRights` behält die Verbindung ohne jedes Recht (W2: auch ohne Ordner und Schreiben, die eine zurückgestellte Annahme schon gespeichert hatte; Befehle, Terminal und Bildschirm nimmt der Hintergrunddienst über das Journal zurück). Vorher gewählte Rechte am
Direkt-Code (`codeRights`), am PIN-Angebot (`share.discoverable`) oder am Raum (`share.createRoom`) sind die
Bestätigung im Voraus. Bestehende Freigaben und Räume behalten ihre Rechte; alte Datensätze werden
unverändert gelesen (Freigabe ohne Ordnerauswahl sieht alle Direkt-Ordner).
```text
Rights {folders:{kind:"none"|"all"|"selected", paths:[String]?, connections:Boolean?}, write:Boolean,
  commands:"off|ask|allow", terminal:"off|ask|allow", screenView:"off|ask|allow",
  screenControl:"off|ask|allow", validUntil:Long?, account:"own"|"remote"|"account:NAME",
  preset:String?, summary:String}        // preset/summary nur in Antworten
RightsTarget {kind:"direct", deviceId, publicKey} | {kind:"room", profileId}
PendingRights {target:RightsTarget, origin:"request|pairing|share_back|repair|identity_replaced|
  readmitted|room_created|room_joined", since:Long (Unix-Sekunden), name, rights:Rights}
```
Voreinstellungen (Schlüssel, Name, Inhalt; auf allen Oberflächen gleich):
`none` „Keine Rechte“ (nichts) · `read-only` „Nur lesen“ (alle Direkt-Ordner, kein Schreiben) ·
`read-write` „Dateien lesen und schreiben“ (alle Direkt-Ordner, Schreiben inkl. Löschen/Papierkorb) ·
`files-exec` „Dateien und Codeausführung“ (wie `read-write`, dazu Befehle und Terminal `allow` als eigenes
Konto) · `all` „Alles“ (wie `files-exec`, dazu Desktop sehen und steuern `allow`; Steuern schließt
Programme, Anmeldung, lokale Dienste und den eigenen RDP-Dienst des Hosts ein).
Eingabe: `preset` füllt die Schalter, jedes Feld in `rights` ändert sie; ohne `preset` ist die Grundlage
bei `confirmRights` die aktuelle Rechte der Verbindung, bei `setCodeRights` die aktuellen Code-Rechte,
sonst „Keine Rechte“. `folders.paths` sind exakte `path`-Werte aus `exports.direct` (für Räume auch aus
`exports.rooms`); ein anderer Pfad ist `conflict`. Ein Ordner hinzuzufügen geht zuerst über
`share.addExport`. Für Räume: `folders` sind die Raumfreigaben (`all` = Kopie der Direkt-Ordner zum
Zeitpunkt des Bestätigens; später hinzugefügte Direkt-Ordner kommen nicht von selbst in den Raum),
`write` ist `membersMayWrite`, Befehle/Terminal/Bildschirm gelten für alle zugelassenen Mitglieder und für
später zugelassene.
Typprüfung (Review 2026-10-31 G4): `preset` ist ein Text oder fehlt/`null`; `rights` ist ein Objekt oder
fehlt/`null` und nennt nur die Felder `folders, write, commands, terminal, screenView, screenControl,
validUntil, account`; `folders` ist ein Objekt mit `kind` und nur bei `kind:"selected"` mit `paths`
(Liste von Texten) und `connections` (Boolean); `write` ist ein Boolean, die vier Entscheidungen und
`account` sind Texte, `validUntil` ist eine Zahl oder `null` (kein Ende), `clear` ist ein Boolean. Jede
andere Form ist `invalid` vor jeder Änderung.
- `share.rightsPresets {}` → `{presets:[{key, label, description, rights:Rights}]}`
- `share.pendingRights {}` → `{pendingRights:[PendingRights], codeRights:Rights?}` (ebenso in
  `share.status` als `pendingRights` und `codeRights`)
- `share.confirmRights {target:RightsTarget, preset:String?, rights:Rights?}` →
  `{changed:Boolean, persisted:true, pendingRights, codeRights}`; ohne `preset` und `rights` `invalid`;
  andere Identität oder nicht aktive Freigabe `conflict`; ein anderes Konto als das App-Konto ist auf
  Android `conflict` (Hostprüfung wie `setAccess`)
- `share.cancelRights {target:RightsTarget}` → `{changed:Boolean, persisted:true, pendingRights, codeRights}`
- `share.status` → `discovery.offer.rights`: die Rechte, die ein Gerät erhält, das sich mit dem laufenden
  PIN-Angebot koppelt, so wie der Share-Worker sie hält (also auch nach einem Neustart der App richtig);
  `null`: das Gerät verbindet ohne Rechte und wartet auf „Bestätigen“; bei einem Raum immer `null`, es gelten
  die Rechte des Raums. Ein Stand ohne das Feld liest Kotlin als `null` (`DiscoveryOffer.rights`).
- `share.setCodeRights {preset:String?, rights:Rights?, clear:Boolean=false}` → gleiche Form; `clear:true`
  entfernt die Code-Rechte (Geräte warten dann ohne Rechte)

Daemon-IPC (`IpcRequest::Access`, `daemon/os/shared/ipc_protocol_access.rs`): `rights_presets`,
`pending_rights`, `confirm_rights {target, rights, added?}` (`added`: neue Direkt-Ordner als
`[Bezeichnung, Pfad]`, im selben Schritt; mit Exec-Änderung über das Exec-Grant-Journal Version 3,
`daemon/os/shared/exec_grant_journal_rights.rs`), `cancel_rights {target}`, `set_code_rights {rights?}`;
Antworten `rights_presets {presets}` und `rights {pending, code_rights, changed}` (Rust-Formen
`ConnectionRights`, `RightsTarget`, `PendingRightsView`, snake_case). CLI: `se share grants presets|pending|
confirm|cancel`, `--preset` und Einzelschalter an `se share request accept`, `se share request policy
auto-accept`, `se share discoverable`, `se share identity`, `se share room create`, `se share grants set`.
Exec-Rechte nur über das Journal (Review 2 2026-10-31, Folge von W8): Befehle, Terminal und Bildschirm einer
Verbindung entstehen oder ändern sich auf jedem Weg nur durch einen Eintrag des Exec-Grant-Journals des
Hintergrunddiensts. Das gilt auch für `share.decide` mit `preset`/`rights` (Annahme), die Code-Rechte
(`share.setCodeRights`, wirksam beim ersten Verbinden, bei `readmitted` und bei der automatischen Annahme),
die Rechte eines PIN-Angebots (`share.discoverable`) und die Rechte eines Raums (`share.createRoom`, Zugang
für später zugelassene Mitglieder). Ordner und Schreiben werden sofort gespeichert; Befehle, Terminal und
Bildschirm hält das Profil als wartende Änderung (`exec_follow_ups`, `RoomPolicy.member_follow_ups`), die
Verbindung steht bis dahin in `pendingRights`; der Dienst führt die Änderung als Journaleintrag aus (Entzug vor
dem Speichern am Worker, Erweiterung danach, ein Abbruch wird beim Neuladen maskiert und wiederholt) und
beendet Datensatz und „Rechte offen“ im selben Speicherschritt. `share.cancelRights` verwirft die wartende Änderung und nimmt Ordner und Schreiben zurück (W2, Review 3 2026-10-31); hält die Verbindung Befehle, Terminal oder Bildschirm oder wartet eine Änderung dafür, bestätigt die Bridge „keine Rechte“ (Konto und Ende bleiben) über das Journal des Hintergrunddiensts, der dafür bei Bedarf startet (Entzug am Worker vor dem Speichern, `exec_grant_lock`); ist das Journal nicht nutzbar, antwortet sie `conflict` mit „Ordner und Schreiben sind entzogen; Befehle, Terminal oder Bildschirm noch nicht entzogen (Rechte offen; …): …“, hält den Entzug als wartende Änderung und lässt die Verbindung in `pendingRights`. Eine wartende Änderung, die Rechte wegnimmt (eine Annahme mit engeren Rechten, ein Abbrechen), gilt am Worker sofort: der Dienst reicht ihm bei jedem Neuladen die Freigabe maskiert (nichts erlaubt, Richtlinie und Revision unverändert), bis der Journalschritt die engere Freigabe speichert (G3); ein Schritt der Bestätigung, der nur wegnimmt, geht vor dem Speichern an den laufenden Worker. Fail
closed: `share.decide` mit Befehlen, Terminal oder Bildschirm (oder Code-Rechten mit ihnen) antwortet
`conflict` vor jeder Speicherung, wenn die Anfrage keine vollständig gepinnte Identität (`public_key` gleich
`node_id`, passender Fingerabdruck) hat oder der Hintergrunddienst dieser Version nicht erreichbar ist; die
Anfrage bleibt unverändert. Scheitert erst der Journalschritt, ist die Verbindung gespeichert: Antwort
`conflict` mit einer Meldung, die mit „Verbindung gespeichert, Befehle, Terminal oder Bildschirm noch nicht
freigegeben (Rechte offen): …“ beginnt (nimmt die wartende Änderung Rechte weg: „… noch nicht entzogen (Rechte offen; …): …“; gemischt: „zum Teil noch nicht entzogen, zum Teil noch nicht freigegeben“), der Worker wird neu geladen, die Verbindung steht in
`pendingRights`. Ein Weg ohne Exec-Anteil (Voreinstellungen „Keine Rechte“, „Nur lesen“, „Dateien lesen und
schreiben“ ohne Code-Rechte mit Exec) braucht den Dienst nicht.
Gespeicherte Form (Review 2026-10-31 W9): Ein Profil mit Ordnern je Gerät, `pendingRights`, Code-Rechten,
wartenden Exec-Änderungen oder Mitgliederrechten eines Raums wird mit `schema_version` 9 geschrieben; Versionen bis 0.5.189 lehnen
es ab (sie lesen 3 bis 8), statt mehr Rechte zu lesen oder die Felder beim Speichern zu verlieren. Ohne
diese Datensätze bleibt es Version 8. Das Ereignis der Rechte eines PIN-Angebots erreicht die
Ereignisliste der GUI-Clients nicht (G7); `share.status` `discovery.offer.rights` liest sie aus dem Snapshot.

FC1-Kompatibilität: Persistente Legacy-Roots ohne `access` behalten RW, alte Grants ohne `write` true,
alte Raumpolicy ihr bisheriges Schreibrecht. Neue Roots/Konten sind RO, neue Grants/Räume ohne Schreiben,
neue Kontakte ohne Share-back. Kotlin zeigt fehlende neue Rechtefelder als unbekannt statt ein Opt-in zu
erfinden. Nur exakt identifizierte alte automatische Home-Roots werden einmalig RO; der dauerhafte
`autoHomeMigrations`-Hinweis bietet „Schreiben wieder erlauben“. Dies ändert nur das Root-Recht und
öffnet weder Kontakt-, Raum- noch Exec-Rechte. Alle bestehenden IDs/Locators bleiben erhalten.
`devices.write:null` bedeutet keine eindeutig verknüpfte lokale Freigabe; `writeGrants.write` ist die
gespeicherte Einstellung, `active` die aktuelle Grant-/Removed-Prüfung, `canSetWrite` erlaubt auch den
Entzug eines alten inaktiven Schreibflags. Der Core speichert Migration vor Rückgabe, begrenzt reale
Profilbytes/Encoding auf 1 MiB und behält beide Widerrufs-Ledger ohne 64er-Eviction.

Die Policy-Schreibantwort bestätigt die persistierte Datei, nicht den synchronen Abschluss aller
Transportsitzungen; Workerfehler bleiben im Log/Status. Android zeigt neue Rechte erst nach Erfolg und
Status-Neuladung. Unveränderte Rechte werden nicht erneut gespeichert. Dialogeingaben bleiben bei Fehlern erhalten, Aktionsfehler besitzen einen expliziten
Retry und werden durch erfolgreiche Statuspolls nicht gelöscht. Ein fehlgeschlagener Entzug oder eine
fehlende Gegenbestätigung wird nicht als abgeschlossener Erfolg dargestellt. Registrierung/Transport-
Status oder Offline-Flags löschen keine Withdraw-/Legacy-Historie. Neue Share-Server-Schlüsselanmeldung
(`key_login_v1`) und gebundene Direct-/Raumnachweise sind interne Protokolldeltas, keine Kotlin-Methoden;
Legacy-Server-Kompatibilität hat keinen automatischen Grant-/Exec-Opt-in zur Folge.
Die private Dateifassade aus S-LOCAL stellt für vorhandene Gerätepräferenzen/Profile ownergebundene
No-follow-/Hardlinkprüfungen, exklusive private Stufen, Datei-Sync und atomare Ersatzspeicherung bereit;
I/O-Fehler werden weitergereicht. Dies ergänzt keine Kotlin-Route, keine pauschale Freigabe und keine
neue LAN-Autorität. LAN-Uplink/S09-Linkauthentisierung bleiben andere Owner-Grenzen.

Interne Fernanalyse-Deltas: IPC `AnalyzeShare.node_budget` ist optional mit Default `None`; Clients
binden Empfang und ältere Listing-/Baumpfade vor Allokation an dasselbe Progress-Budget. Agentprotokoll
11 ergänzt `WireMeta.special` (Flagbit 1 neben Linkbit 0) und Watch-Kind 4 (`ReadyPartial`); Kind 0 bleibt
vollständige Bereitschaft. Share-Watch `complete:false` und Duplicate-Teil `more:false` sind additive
Legacy-Defaults; unvollständige Watchabdeckung behält periodische Abfragen. Diese Drahtfelder ändern keine
Kotlin-Ortsidentität und gemischte Agent-Binärversionen werden nicht stillschweigend dekodiert.

RV1-Sync-Verträge am 2026-10-03 mit aktuellen mobilen Dispatch-/Consumerquellen abgeglichen.
[Detailvertrag und Entscheidungen](../2026-10-02-review-analyse-sync-sicherheit/api-delta/AND-SYNC.md);
Ausführungsabnahme erfolgt durch die eine finale Remote-Task-Suite dieses Batches.
