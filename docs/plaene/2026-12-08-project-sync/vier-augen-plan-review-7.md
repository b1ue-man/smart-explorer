# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 7

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 7, 1256 Zeilen laut `wc -l`), `auftrag.md`, das Protokoll
`vier-augen-plan-review-6.md` (Runde 6, vollständig gelesen) in diesem Ordner und `AGENTS.md` (Fassung aus dem
Sitzungskontext dieses Prüfers; die Datei wurde nicht zusätzlich mit einem Werkzeug geöffnet).
`vier-augen-plan-review-5.md` wurde nicht gelesen, weil kein Rückbezug nötig war. Quellstand: `main` bei `9856e813`
plus die ungespeicherten Änderungen laut `git status` zu Sitzungsbeginn (`docs/refs/INDEX.md` und
`native/crates/engine/src/lib.rs` geändert; `docs/plaene/2026-12-08-project-sync/`,
`docs/refs/project-sync-vorbilder-2026-12-08.md` und `native/crates/engine/src/project/` neu). `plan.md:N` = Zeile N der
Datei `plan.md`; Pfade im Code relativ zu `native/crates/`. Der Prüfer hat nur diese Datei geschrieben. Er hat keinen
Produktcode und keinen Plan geändert, nichts gebaut, nichts kompiliert, nichts getestet, keinen Commit und keinen Push
angelegt, graphify nicht aufgerufen und keinen Unteragenten gestartet.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht. Laut Auftrag wurde kein Lader der
„Arbeitsweise“ ausgeführt. Angewendete Standards: Konkretheit, Belegpflicht mit Datei:Zeile, Kennzeichnung von
Annahmen. Externe Dienste wurden nicht aufgerufen. Die über Context7 belegten Aussagen sind **nicht** nachgeprüft:
Codex-Quelltext `plan.md:607-611`, `:842-848`, U21 `:959`, U24 `:962`; Claude-Code-Doku zu `tool_use_id`
`plan.md:794-798`. Bewertet ist nur, ob der Plan sie folgerichtig nutzt; an diesen Stellen hat Fassung 7 nichts
geändert.

Gelesen im Modul `engine/src/project/`: `mod.rs` (ganz), `core/types.rs:125-175`, `os/shared/store.rs:1-90`,
`:120-140`, `:235-283`. Nur gezählt (`wc -l`), nicht gelesen, weil Fassung 7 diese Teile nicht berührt: `core/mod.rs`,
`core/locator.rs`, `core/merge.rs`, `core/policy.rs`, `core/policy_tests.rs`, `core/rules.rs`, `os/mod.rs`,
`os/shared/cache.rs`, `os/shared/shared_files.rs`, `os/shared/shared_files_tests.rs`, `os/shared/store_tests.rs`.

Gelesen im Share-Host-Bereich: `engine/src/share/core/fs_guard_backend.rs` (ganz), `fs_guard_extensions.rs` (ganz),
`fs_guard_bulk.rs` (ganz), `fs_guard_io.rs` (ganz), `fs_guard_names.rs` (ganz), `fs_guard_content.rs` (ganz),
`fs_guard_stream.rs` und `fs_guard_reports.rs` (nur `grep` nach Funktionen und Schreibaufrufen, kein Treffer für einen
Schreibweg), `engine/src/share/os/shared/fs_host_policy.rs` (ganz), Erzeugungsstelle des `GuardedBackend`
`engine/src/share/core/fs.rs:283` mit Umfeld `:170-330`.

Gelesene Bestandsstellen, die `plan.md` zitiert (mit Umfeld): `engine/src/daemon/os/shared/state.rs:195-260`;
`run_loop.rs:70-125`, `:225-240`, `:278-290`; `run_loop_stop.rs:5-30`;
`mobile/src/mobile/os/shared/domains/sync_attempt.rs:1-80`; `gui/src/app/os/shared/sync_manual_run.rs:160-240`,
`:405-465`; `transfer/src/syncjobs/os/shared/job_state_classify.rs:22-70`;
`transfer/src/bisync/os/shared/backend_identity_migration.rs:8-20`, `:80-96`; `pair_lock.rs:38-50`;
`preview.rs:66-75`, `:98-108`.

Gezielte Suchen (alle mit dem Grund, aus dem sie nötig waren):
1. `rg -n "GuardedBackend::new"`, `rg -n "TargetPolicy::new"`, `rg -n "destructive_observed"` über `native/crates/` –
   Erzeugungsstelle des Hosts und alle Wege zu `TargetPolicy::write` (Schwerpunkt 2 (a)). Treffer außerhalb von Tests:
   `engine/src/share/core/fs.rs:283` (einzige Erzeugung für Anfragen), `fs_guard_bulk.rs:59` (Quellseite von
   `put_tree`, nur lesbar), `fs.rs:276`, `:292`, `:311`, `engine/src/share/os/shared/host_remove_tree.rs:170`.
2. `rg -n "require_target_write|require_target_destructive|guard_target\("` – Aufrufer der Vorprüfungen und der
   Umhüllung. Treffer: `fs.rs:204`, `:234`, `:249`, `fs_access.rs:154`, `:164`, `mount_lease.rs:158`,
   `server_fs.rs:380`, `host_remove_tree.rs:170`.
3. `rg -l` nach `fn check(` in `engine/src/share/os/shared/` mit `destructive` im Dateinamen – Fundort der
   Schutzprüfung von `destructive_observed` (`fs_host_destructive.rs`).
4. `rg -n "enum FsRequest"`, `grep` der Varianten in `engine/src/share/core/fs_request.rs` und
   `rg -n "FsRequest::(StageWriteAt|SegmentedStageOpen|SegmentedStageFinish|CreateDirs|PutBatch|Write |Write\{|WriteNew|CopyFile)"`
   – alle Schreibanfragen und ihre Behandlung im Host (2 (a)).
5. `grep` in `engine/src/share/core/server_stage_ranges.rs` nach `resolve_write`, `create_stage_file`, `claim.write`,
   `check_write`, `stages.discard`; `rg -n "fn finish"` (Dateinamen mit `range`) – ob Bereichsstufen über
   `GuardedBackend` schreiben und ob der Abschluss veröffentlicht.
6. `rg -l "async fn put_batch\("`, `grep` in `server_fs_batches.rs`, `server_batch_stage.rs` und `fs_access.rs`
   (`promote_no_replace`) – ob Paket-Uploads über `GuardedBackend` schreiben.
7. `rg -n "ShareHost::new|live::serve\("` (ohne `_tests.rs`) – welche Prozesse einen Share-Host betreiben (2 (c)).
   Treffer nur `engine/src/daemon/os/shared/run_loop.rs:88`, `:115`. Dazu `rg -n "fn run_daemon|pub fn run\(|run_loop::run|daemon::run\b|daemon::run_"`
   und `rg -n "daemon::(run|start)" mobile/src` – Treffer `engine/src/daemon/os/shared/embedded.rs:13`
   (`run_daemon_with`), `gui/src/lib.rs:58` (`run_daemon`).
8. `rg -n` nach `pub enum` in `engine/src/share/core/*.rs` mit `request|exec|shell|command` und
   `rg -l "TargetPolicy|fs_host_policy|GuardedBackend" engine/src/share/` – ob Share-Exec die Schreibprüfung nutzt
   (2 (c)). Keine der 57 Dateien `engine/src/share/core/exec_*.rs` steht in der Trefferliste.
9. `rg -ln "Inbox|inbox|incoming_file|receive_file|DropFile|SendFile" engine/src/share` – weitere Empfangswege.
   Treffer nur `legacy_direct_request_mutations.rs`, `legacy_direct_request_decision.rs` und Testdateien (nicht
   gelesen).
10. `rg -n "write_heartbeat\(\)"` – Schreiber des Herzschlags (2 (d)). Treffer `run_loop.rs:87`, `:233`, `:284`.
11. `rg -n "struct CopyPastePeerFixture"` – vorhandene Testumgebung mit echtem Share-Host für die Host-Fälle von M4.
12. `grep -n` in `store.rs` (`max_by_key`, `eq_ignore_ascii_case`, `relative_below`, `containing`,
    `write_private_atomic`), in `backend_identity_migration.rs` (`fn migrate`, `PairLock::acquire`) und in
    `preview.rs` (`acquire_wait`, `migrate(`, `protect_pending_spelled`) – genaue Zeilen.
13. `grep -n` in `plan.md` nach `running`, `unconfirmed`, `hub_unreachable`, `Wer bestätigt`, `Regel auf Mitglied`,
    `5 s`, `verschachtel`, `anderen Projekt` – Reste von Fassung 6 und Regeln zu verschachtelten Projektordnern.
14. `wc -l` der Share-Host-Dateien und der Dateien des Moduls `engine/src/project/`.

Abweichungen vom Lesebereich, offen benannt (jeweils für Schwerpunkt 2 (a), (c), (d) oder die Prüfbarkeit von M4):
`engine/src/share/core/fs.rs:170-330` (Umfeld größer als 40 Zeilen, um alle `guard_target`-Aufrufe und Vorprüfungen zu
sehen); `fs_access.rs:140-175`, `:274-292` (Suchen 2 und 6); `server_fs.rs:360-445` (Suchen 2 und 4);
`engine/src/share/os/shared/host_remove_tree.rs:150-185` (Suche 1); `fs_host_destructive.rs` (ganz, 71 Zeilen;
Suche 3); `server_stage_ranges.rs:1-30`, `:155-212`, `:283-300`, `:355-410` (Suchen 4 und 5);
`storage/src/agent_proto/os/shared/range_stage.rs:215-250` (Suche 5); `server_fs_batches.rs:15-60` (Suche 6);
`engine/src/share/core/exec_types.rs:50-70` (Suche 8); `engine/src/share/os/shared/profile_export_edits.rs:1-12`
(Treffer Suche 8, kein Schreibweg); `engine/src/daemon/os/shared/embedded.rs:1-30` (Suche 7);
`engine/src/share/core/copy_paste_task_fixture.rs:1-40` (Suche 11).

Nicht geprüft, weil außerhalb des Lesebereichs: der Ausführungsweg von Share-Exec (`exec_*.rs`); die
Bildschirmfernsteuerung (`engine/src/screen/`); die Veröffentlichung der Bereichsstufen im Client
(`peer_stage_ranges.rs`); ob der Share-Client Fähigkeiten je Backend zwischenspeichert; ob der Abgleich Stufennamen im
Walk überspringt; `legacy_direct_request_*` (Treffer Suche 9); die Rückstellung nach `Failed`
(`job_state_policy.rs`, Beleg nur aus Runde 6); ob Anfragen von Raumgeräten dieselbe Auflösung über `guard_target`
nutzen (Annahme: ja, derselbe `FsRequest`-Weg); das Groß/Klein-Verhalten des Android-Speichers; die Kotlin-Dateien aus
M10.

**Urteil: approved**

Zählung: P0 = 0, P1 = 0, P2 = 8 (B7-01, B7-02, B7-03, B7-04, B7-05, N7-01, N7-02, N7-03).

## 1. Stand der Befunde aus Runde 6

| Befund | Stand | Grund und Beleg |
|---|---|---|
| B6-01 `hub_unreachable` öffnet B5-02 wieder | behoben | Regel (a) gewählt: „Zwei Seiten des Einfrierens“ `plan.md:376-389`, „Schutz im Share-Host“ `:390-404`, „Nebenläufigkeit im Share-Host“ `:405-417`; Schreibregel auf X rein lokal ohne Warten auf das Hauptgerät `:482-486`; `hub_unreachable` und `unconfirmed` stehen nur noch in der Tabelle Runde 6 (`:1097`, Suche 13); C9 `:930-933`; Matrix `:1115`, `:1142`, `:1143`; M4-Fälle `:1248`. Faktum aus Änderung 1 belegt: nur der Dienst betreibt einen Share-Host (`engine/src/daemon/os/shared/run_loop.rs:88`, `:115`, Suche 7; Desktop als Prozess `--sync-daemon` `gui/src/lib.rs:58`; Android als Faden mit derselben Schleife `engine/src/daemon/os/shared/embedded.rs:1-2`, `:13`). Damit stimmt `plan.md:424` („Läuft kein Dienst, gibt es keinen Share-Host“). Die Frage aus Änderung 1, ob Prozesse ohne Dienst `share://` öffnen, ist mit Regel (a) ohne Bedeutung, weil X selbst prüft. Änderung 2 („erreichbar“) entfällt, weil keine Regel mehr an der Erreichbarkeit hängt. Jede Dateianfrage eines anderen Geräts erreicht `TargetPolicy::write` (`engine/src/share/os/shared/fs_host_policy.rs:141-160`; Abschnitt 5.2). Folgebefunde: B7-01, B7-02, B7-03, B7-04, N7-01, N7-02. |
| B6-02 `confirmed` ohne Bindung an die Marke | behoben | Nr. 1 „n gleich → Marke angleichen“ `plan.md:438-443`; Nr. 2 `AlreadyExists` = gesetzt `:444`; Nr. 4 kein erneutes Prüfen bestätigter Paare, lesende Halter ohne Wirkung `:466-468`; Nr. 3 für Mitgliedspaare gegenstandslos, weil der Host von X dessen Dateien schützt (`:387-389`, `:469-472`), für Paare des Hauptgeräts Rückfall auf `pending` bei Kennungswechsel `:467-469`; M4-Fälle `:1248`. Code: `PairLock::acquire` nimmt `try_lock` (`transfer/src/bisync/os/shared/pair_lock.rs:44`). Rest: wer ohne Dienst einen Kennungswechsel erkennt (N7-03 Nr. 8). |
| B6-03 Leseweg der Schreibprüfung | behoben | Schreibprüfung überall rein lokal: Hauptgerät `plan.md:479-481`, Mitglied `:482-486`, D `write_check` `:1183-1185`; Hook und `project_guard` warten höchstens 5 s auf die Store-Sperre `:455-457`. Damit entfallen Nr. 1 bis Nr. 3 (kein Share-Lesen in Hook und `project_guard`, kein Zwischenspeicher zwischen Hook-Prozessen nötig) und Nr. 4 (`write_check` des Hauptgeräts liest keine Mitglieder). Store-Sperre: Prozess-Mutex plus Dateisperre `engine/src/project/os/shared/store.rs:209-223`. Die 30-s-Grenze des Hooks (`cli/src/cli/hook_install.rs:36-37`, laut Runde 6; hier nicht erneut geöffnet) wird mit lokalen Schritten und 5 s Wartegrenze nicht erreicht. |
| B6-04 Zustandsdatei von X | behoben | Nr. 1 Liste `requests` mit `id` bis zur Quittung `plan.md:697-701`, `start` in `Submitted` abgelehnt `:366-367`; Nr. 2 `join` schreibt eine frische Zustandsdatei mit größerer Folgenummer `:143-146`, eine Regel für `add_member` in C1 `:133-134` und C5 `:695-696`; Nr. 3 X schreibt eine fehlende oder ungültige Zustandsdatei neu `:522-523`, C9 `:921-922`; Nr. 4 `Submitted` wie „kein Auftrag“ `:366`, `:579`, `start` in `Conflicts` erlaubt `:369`, `resolve` während `Active` abgelehnt `:369-371`. M2-, M4-Fälle `:1246`, `:1248`. Code: `WorkState` kennt heute nur `Idle`, `Active`, `Conflicts` (`engine/src/project/core/types.rs:137-152`); M1 ergänzt die Zustände. Rest: liegende Lösungsanfrage bei `start` (N7-03 Nr. 9). |
| B6-05 Vertrag `run_project_job` | teilweise | Nr. 2 behoben: `host_cursor`, `last_verify`, `verify_cursor` in `run_from_daemon` `plan.md:663-665`. Nr. 3 behoben: Status einmal beim Übergang, keine Protokollzeile je Versuch, 30 s ohne erneutes Lesen im Dienst `:508`, `:510-512`. Nr. 1: `Heartbeat::Own` und Verzweigung vor Kennzeichen und Erneuerung eingearbeitet (`:645-654`), aber der Ort ist widersprüchlich (Android: C5 „vor dem `acquire` `:19`“, M4 „vor dem Kennzeichen `:31`“ `:1248`; Desktop: „in `execute` vor `:180`“, wobei `gui/src/app/os/shared/sync_manual_run.rs:180` die Zeile `fn execute` ist), und an beiden Orten gehen bestehende Schritte verloren (`mobile/src/mobile/os/shared/domains/sync_attempt.rs:21-27`, `:74`; `sync_manual_run.rs:231-239`) → B7-05. |
| N6-01 lesende Sperre als Schreibnachweis | behoben | Eigene Typen `PairReadLock`, `PairProbe`, Trait `PairHeld`; schreibende Funktionen nehmen nur `&PairLock` (`plan.md:536-549`); D `:1207-1210`; Abnahme per `rg` in Tor 2 (`:1248`) statt eines Kompiliertests – vertretbar, weil sonst eine neue Testabhängigkeit nötig wäre. Rest: `migrate` gibt Schreibsperren zurück (N7-03 Nr. 10; `transfer/src/bisync/os/shared/backend_identity_migration.rs:12-16`, `:91`). |
| N6-02 Widersprüche und Reste | teilweise | Nr. 1 **offen**: M2 `plan.md:1246` nennt weiter `answer`/`running`/`result`/`conflicts`; die Tabelle `:1103` meldet es als erledigt. Nr. 2 behoben `:690-691`. Nr. 3 behoben `:445-453`. Nr. 4 behoben `:133-134`, `:695-696`. Nr. 5 behoben `:1123`. Nr. 6 in C5 behoben `:762-775`; M4 `:1248` nennt noch „unterbrochenes ‚beide behalten‘“ (N7-03 Nr. 5). Nr. 7 eingearbeitet `:559-561`, aber zu weit gefasst (B7-01). Nr. 8 behoben `:497-499`, `:516-517`; M4 `:1248` nennt noch die Ursache „Lauf läuft“ (N7-03 Nr. 1). Nr. 9 entfallen (X wartet nicht mehr auf das Hauptgerät, `:482-486`). Nr. 10 behoben `:361-364`, `:578`. |
| N6-03 Prozesse älterer Fassung | behoben | Mitglieder: der Host von X lehnt unabhängig von der Fassung des schreibenden Prozesses ab (`plan.md:382-384`); eigener Dienst älterer Fassung: `start` lehnt ab (`:418-423`); Desktop- und Android-Prozesse älterer Fassung auf dem Hauptgerät als Grenze mit Hinweis in `status` (`:1143`). Code: Herzschlag `engine/src/daemon/os/shared/state.rs:221-223`, `is_running` `:238-243`. Rest: N7-01. |
| N6-04 ersetzte Dateien vor der Bestätigung | behoben | `StartReport` mit `awaited_holders` und Hinweis „vor dem Ändern neu lesen“: `plan.md:494-495`, `:500`, D `:1186-1187`; M4-Fall „`StartReport` mit Antwort „ausstehend“ und Neu-Lesen-Hinweis“ `:1248`. Rest: `start` steht in D doppelt (N7-03 Nr. 4). |

## 2. Neue Befunde

### P0

Keine.

### P1

Keine. Geprüfte Kandidaten und Grund für die Einordnung als P2: B7-01 (Share-Exec ist kein Abgleich; derselbe Fall
wie die dokumentierte Grenze „Shell- und Build-Befehle“ `plan.md:615-616`; Fassung 6 schützte diesen Weg ebenfalls
nicht); B7-02 (keine Nutzerdatei wird überschrieben); B7-03 (nur bei von Hand anders geschriebenem oder verschachteltem
Pfad; Fassung 6 schützte se-Schreiben über `share://` gar nicht, N6-02 Nr. 7); B7-04 (kein Datenverlust, `submit`
unberührt); B7-05 (nur verwaltete Setups, behebbar durch Festlegung); N7-01 (Fehlrichtung meist „ablehnen“); N7-02
(Testaufbau); N7-03 (Widersprüche zwischen Abschnitten, nicht in der Entscheidung C4 selbst).

### P2

**B7-01 (P2) – Share-Exec und andere Schreibwege außerhalb der Dateianfragen werden nicht eingefroren; der Plan
behauptet „jedes Schreiben“.**
Planabschnitt: C4 „Zwei Seiten des Einfrierens“ (`plan.md:376-384`: „gegen jedes Schreiben, das nicht vom Gerät selbst
ausgeht“, „unabhängig davon, … über welchen Weg es schreibt“), „Grenzen des Einfrierens“ (`plan.md:559-561`: „lehnt der
Host während `Active`/`Submitting` immer ab“), „Grenzen (dokumentiert, B-14)“ (`plan.md:615-616`), U28
(`plan.md:966`).
Beleg:
1. Share-Exec startet auf dem Host Befehle: `engine/src/share/core/exec_types.rs:56-61`
   (`ExecCommand::{Argv, Shell, Login}`), `:63-67` (`ExecStart` mit `cwd`). Keine der 57 Dateien
   `engine/src/share/core/exec_*.rs` nennt `TargetPolicy`, `fs_host_policy` oder `GuardedBackend` (Suche 8). Annahme
   (Ausführungsweg nicht gelesen): ein per Share-Exec gestarteter Prozess schreibt mit den Rechten des Hostkontos ohne
   die Schreibprüfung des Share-Hosts.
2. Bildschirmfernsteuerung (`engine/src/screen/`): nicht geprüft. Annahme: Eingaben eines anderen Geräts wirken wie
   Eingaben vor Ort.
3. Zugänge außerhalb von se laufen nicht über den Share-Host: SMB-Freigabe des Ordners, SSH/SFTP-Server auf X,
   WebDAV-Server auf X, Cloud-Sync-Programme, ein Netzlaufwerk als Projektordner.
Folge: Ein Agent auf dem Hauptgerät, der per Share-Exec (Annahme, nicht geprüft: auch über das MCP-Werkzeug `exec`
bzw. `shell` mit einem entfernten Ziel) einen Formatierer, einen Codegenerator oder `git pull` im Arbeitsordner von X
ausführt, ändert dort Dateien, während der Agent auf X arbeitet. Der Ablauf B3-02 („gelesen, ersetzt, aus dem alten
Stand zurückgeschrieben“) ist damit möglich. Das ist kein Abgleich; T4 („lokaler Stand … eingefroren“) betrifft den
Abgleich. Falsch ist die Aussage des Plans.
Verlangte Änderung: C4 Nr. 1, „Grenzen des Einfrierens“ und U28 auf „jede Dateianfrage eines anderen Geräts über
Share“ einschränken. Als Grenze in Doku und Skill aufnehmen: Share-Exec (auch über MCP), Bildschirmfernsteuerung und
Zugänge außerhalb von se werden nicht eingefroren. Wahlweise erhält Share-Exec mit `cwd` in einem eingefrorenen
Arbeitsordner einen Hinweis. Matrixzeile.

**B7-02 (P2) – Ausnahmen im Sperrprotokoll des Share-Hosts.**
Planabschnitt: „Schutz im Share-Host“ (`plan.md:391-398`), „Nebenläufigkeit im Share-Host“ (`plan.md:405-417`), U28
(`plan.md:966`), D (`plan.md:1188-1190`), M4-Dateien (`plan.md:1248`).
Beleg und Lücken:
1. **Bereichsstufen (`ranges_v1`):** Der Host legt die Stufe selbst an
   (`engine/src/share/core/server_stage_ranges.rs:182` `fs_path_adapter::create_stage_file`) und schreibt jeden Bereich
   über den gehaltenen Dateigriff (`:11-12`, `:370` `claim.write`), nicht über `GuardedBackend`. Die Richtlinie läuft nur
   bei der Anlage (`:166`), bei der Annahme eines Bereichs (`:290`) und beim Abschluss (`:399`), jeweils über
   `resolve_write` → `engine/src/share/core/fs_access.rs:151-156` → `fs.rs:291-299` (`require_target_write` mit eigener
   `TargetPolicy`, Rückgabe `io::Result<()>`). Je Block prüft der Host nur das Sitzungsrecht (`:368`, `:375`). Ein vor
   `start` angenommener Bereich schreibt nach `host_quiet` weiter in `<pfad>.se-upload-<16 hex>` (`:5-6`) im
   Arbeitsordner. Der Abschluss wird danach abgelehnt und die Stufe entfernt (`:399-400`). Die Zieldatei bleibt
   unberührt, weil der Abschluss nicht veröffentlicht (`storage/src/agent_proto/os/shared/range_stage.rs:219-220`).
   Annahme (Client nicht gelesen): veröffentlicht wird über `PromoteStaged` bzw. `ReplaceStagedReversible`, beide in
   `GuardedBackend` (`fs_guard_backend.rs:239-242`, `fs_guard_extensions.rs:88-100`).
2. **Schutzgang beim Umbenennen und Löschen von Ordnern:** `destructive_observed` (`fs_host_policy.rs:116-139`) prüft bei
   einem Ordner jedes Kind mit `policy.write(child)` (`engine/src/share/os/shared/fs_host_destructive.rs:38`). Die Halter
   dieser Kindprüfungen enden nach dem Plan mit dem jeweiligen Aufruf; der Ordner selbst liegt nicht „im Arbeitsordner“
   (`plan.md:399`), wenn er einen Arbeitsordner enthält. Ablauf: Umbenennen (`fs_guard_backend.rs:237`) oder Papierkorb
   (`fs_guard_extensions.rs:256-263`) eines Ordners, der einen Arbeitsordner enthält, besteht den Schutzgang vor
   `Active`; zwischen dem Ende des Gangs und `self.inner.rename` (Makro `fs_guard_backend.rs:103-109`) kann `start`
   `Active` speichern und `host_quiet` erreichen. Folge: der Arbeitsordner wird verschoben, während X schreibt (kein
   Inhaltsverlust; sehr kurzes Fenster).
3. **Vorprüfungen** `require_target_write` und `require_target_destructive(_observed)` (`fs.rs:291-318`; Aufrufer
   `fs_access.rs:154`, `server_fs.rs:380`, `host_remove_tree.rs:170`) erzeugen eine eigene `TargetPolicy`. Die
   eigentlichen Schreibvorgänge laufen danach über `GuardedBackend` (`server_fs.rs:381-385`,
   `host_remove_tree.rs:176-185`) und werden dort erneut geprüft. Ohne Schutzfolge, aber der geänderte Rückgabetyp von
   `write` betrifft auch diese Stellen.
4. **Fähigkeitsabfragen:** `staged_write_capabilities`, `probe_staged_write_capabilities` und
   `mount_path_capabilities` (`fs_guard_backend.rs:274-299`) werten `self.write(root).is_err()` als „keine gestuften
   Schreibvorgänge“. Mit dem Tor in `TargetPolicy::write` meldet der Host für die Wurzel eines Projekt-Setups (Seite B
   = Share-Ort des Mitglieds plus Arbeitsordner, `plan.md:225-226`) während `Active` eine Fähigkeitsminderung statt
   eines Einfrierens. Annahme (Client nicht gelesen): der Client merkt sich die Fähigkeiten je Backend; dann schreibt der
   Lauf nach `submit` bis zum Neuaufbau über einen schwächeren Weg. `AGENTS.md` „preserve existing behavior“
   („without misreporting them“).
5. **Aufräumen fremder Stufen:** `discard_copy_stage` (`fs_guard_backend.rs:249`) und `remove_file` (`:243`) sind
   Schreibwege. Während `Active` lehnt der Host das Aufräumen der Stufen eines abgebrochenen Laufs des Hauptgeräts ab;
   die Stufendateien bleiben im Arbeitsordner von X. Annahme (nicht geprüft): der Abgleich überspringt Stufennamen im
   Walk.
6. **Meldung „Übertragung von <Gerät> in <Arbeitsordner> läuft noch“** (`plan.md:415-416`): Eine Dateisperre trägt
   keinen Halter. `start` läuft in einem anderen Prozess als der Host (Desktop: eigener Prozess `--sync-daemon`,
   `embedded.rs:1-2`), und eine neue IPC-Anfrage ist ausgeschlossen (`plan.md:1137`). Gerät und Ordner sind so nicht
   ermittelbar.
7. **Reihenfolge der Sperren:** Der Plan schließt unter der Store-Sperre nur Share-Lesen und das Warten auf eine
   Paarsperre aus (`plan.md:454-455`), nicht das Warten auf die Host-Sperre; „Mitglied X startet“ Schritt 3
   (`plan.md:491`) nennt keine Sperrfreiheit. Liest der Host den Zustand unter der Store-Sperre und wartet `start` unter
   ihr auf die Host-Sperre, blockieren sich beide bis zur 60-s-Grenze.
8. **Frist:** „höchstens 60 s“ (`plan.md:412`) setzt Abfragen mit `try_lock` voraus (Annahme: die Standardbibliothek
   bietet kein Sperren mit Frist). Auch abgelehnte Anfragen nehmen die Sperre kurz geteilt (`plan.md:408`); bei
   dauerndem Anfragestrom kann jede Abfrage eine geteilte Sperre treffen. Folge nur `host_quiet` = falsch (sicher), aber
   nicht festgelegt.
Folge: Die Zusicherung „Ist sie frei, ist jede vorher zugelassene Operation beendet“ (`plan.md:412-413`) gilt für Nr. 1
und Nr. 2 nicht; eine Nutzerdatei wird dabei nicht überschrieben (Nr. 1 nur die Stufe, Nr. 2 ein Verschieben). Nr. 4
und Nr. 5 ändern bestehendes Verhalten. Nr. 6 ist wie beschrieben nicht umsetzbar. Nr. 7 und Nr. 8 fehlen als
Festlegung.
Verlangte Änderung:
- (a) U28 und „Schutz im Share-Host“ nennen alle Wege zu `TargetPolicy::write`: `GuardedBackend`, `fs.rs:291-318`,
  `fs_host_destructive.rs:38`, `server_stage_ranges.rs`. Die M4-Dateien werden ergänzt.
- (b) Bereichsstufen: Der Halter bleibt von der Annahme bis zum Ende des Bereichs im Eintrag von `RangeStages`, oder
  jeder Block wird über die Richtlinie mit Tor geprüft.
- (c) Ein Ordner, der einen Arbeitsordner enthält, gilt für `destructive` wie „im Arbeitsordner“ (Sperre und Zustand).
  Gleichwertig: die Halter des Schutzgangs bleiben bis zum Ende der Operation.
- (d) Fähigkeitsabfragen prüfen ohne Tor.
- (e) Das Entfernen von Stufennamen des Gegenübers wird zugelassen oder als Grenze dokumentiert.
- (f) Die Meldung nennt weder Gerät noch Ordner, oder der Host führt eine Halterdatei je Projekt.
- (g) Regel festschreiben: `start` wartet ohne Store-Sperre auf die Host-Sperre. Der Host liest den Zustand ohne
  Store-Sperre; die Datei wird atomar ersetzt (`store.rs:204` `write_private_atomic`).
- (h) Abfrageabstand und Verhalten bei dauerndem Anfragestrom festlegen.
Suite-Fälle:
- Bereichsupload über `start` hinweg → Zieldatei unverändert, Stufe entfernt.
- Ein anderes Gerät benennt während `Active` den Projektordner um → abgelehnt.
- Fähigkeitsabfrage während `Active` → unveränderte Fähigkeiten.

**B7-03 (P2) – Pfadvergleich des Host-Tors (Schwerpunkt 2 (e)).**
Planabschnitt: „Ablehnung“ (`plan.md:399`), „Kosten ohne Projekt“ (`plan.md:402-403`), „Pfadvergleich“
(`plan.md:612-614`), D (`plan.md:1188`), M2-Fälle (`plan.md:1246`).
Beleg: `effective` (`fs_host_policy.rs:163-177`) löst den nächsten vorhandenen Vorfahren mit `std::fs::canonicalize`
auf und hängt die fehlenden Teile an. Gelingt das für keinen Vorfahren, ist das Ergebnis `None` (`:174-175`). Der
vorhandene Vergleich `relative_below` (`engine/src/project/os/shared/store.rs:252-279`) vergleicht Bestandteile, ohne
Rücksicht auf Groß/Klein nur unter `cfg!(windows)` und nur für ASCII (`:264-270`, `eq_ignore_ascii_case` `:266`).
`ProjectStore::containing` (`store.rs:126-135`) liefert nur das Projekt mit der längsten Wurzel (`:134`).
Umsetzbar: ja. Voraussetzung: Projektordner und Arbeitsordner werden mit derselben Funktion aufgelöst wie
`effective`. Unter Windows liefert `canonicalize` die Form mit `\\?\`; ein Vergleich mit `ProjectRecord.root` in der
gespeicherten Schreibweise schlüge fehl.
Lücken:
1. Dateisysteme ohne Unterscheidung von Groß/Klein unter Linux und Android. Annahme (Plattformwissen, im Bestand nicht
   geprüft): der gemeinsame Speicher von Android (`/storage/emulated/0`) unterscheidet nicht nach Groß/Klein, ebenso
   exFAT- und NTFS-Datenträger unter Linux und Ordner mit `casefold`. Nach der Linux-Regel liegt `…/SRC/a.rs` nicht in
   `src`; das Dateisystem schreibt trotzdem in `src`. Android ist als Mitglied vorgesehen (`plan.md:1149`).
2. Groß/Klein außerhalb von ASCII unter Windows (`store.rs:266`).
3. `effective == None`: das Verhalten ist nicht festgelegt.
4. Verschachtelte Projektordner verschiedener Projekte: Der Plan verbietet nur verschachtelte Arbeitsordner eines
   Projekts (`plan.md:255-257`). Liegt Projekt B im Arbeitsordner `.` von Projekt A, prüft ein Tor nach dem Muster von
   `containing` nur B.
5. Unlesbarer Arbeitszustand (`<id>.work.json`) eines registrierten Projekts bei einem Pfad im Arbeitsordner: Ablehnen
   oder Zulassen ist nicht festgelegt.
6. Zwischenspeicher „solange sich die Änderungszeit nicht ändert“ (`plan.md:402-403`): Bei grober Zeitauflösung des
   Verzeichnisses bleibt ein im selben Zeitschritt angelegtes Projekt bis zur nächsten Änderung unerkannt. Mit
   registriertem Projekt legt der Plan nicht fest, ob die Projektliste je Anfrage gelesen wird; `ProjectStore::load`
   liest jede `.conf` (`store.rs:60-87`).
Folge: Eine Schreibanfrage mit anders geschriebenem oder verschachteltem Pfad besteht das Tor. Die Pfade der Läufe des
Hauptgeräts stammen aus dem Walk von X und aus `project.json` und haben dieselbe Schreibweise. Auslöser ist deshalb ein
von Hand geschriebener Pfad (se-`write` über `share://`).
Verlangte Änderung:
- Vergleich über die Identität des Arbeitsordners: Datenträger und Datei-ID gegen die Vorfahren des wirksamen Pfads.
  Der Bestand bietet `fs_path_adapter::directory_identity` (genutzt in `fs_host_policy.rs:317`). Gleichwertig ist eine
  Faltung nach Dateisystem.
- `None` → Vergleich mit dem angegebenen Pfad; bei Mehrdeutigkeit Ablehnung.
- Jedes Projekt prüfen, dessen Ordner den Pfad enthält.
- Unlesbarer Zustand bei einem Pfad im Arbeitsordner → Ablehnung mit Meldung.
- Zwischenspeicher an Namen und Änderungszeit der `.conf`-Dateien binden.
M2-Fälle:
- `SRC/a.rs` bei Arbeitsordner `src` auf einem Ordner ohne Groß/Klein unter der Linux-Regel → abgelehnt.
- Verschachteltes Projekt → beide Projekte geprüft.
- Unlesbarer Zustand → abgelehnt.

**B7-04 (P2) – Ein laufender Lauf des Hauptgeräts, dessen Schreibvorgänge der Host von X ablehnt, endet als
`Failed`.**
Planabschnitt: C4 „Zuordnung der Ablehnung“ (`plan.md:345-350`), „Ablehnung“ (`plan.md:399-401`), Matrix
„Laufklassifikation“ (`plan.md:1116`) und „Lesende Nehmer der Paarsperre“ (`plan.md:1114`).
Beleg: `Outcome.frozen` entsteht nur in der Paarsperre (`plan.md:335-339`, `:345-346`). Ein Lauf, der die Paarsperre
vor dem Einfrieren nahm, erhält vom Host von X Fehler der Art `PermissionDenied` (`plan.md:400`). Das ist dieselbe Art
wie bei echten Ablehnungen (`fs_host_policy.rs:369-374` `denied()`). `classify_run`: Fehler der Art Zugriff oder
Anmeldung → `Failed` (`transfer/src/syncjobs/os/shared/job_state_classify.rs:44-53`); sonst Fehlerzahl größer 0 →
`Failed(FailureKind::Run)` (`:59-63`). Rückstellung nach `Failed`: laut Runde 6 (`job_state_policy.rs:53-57`, hier
nicht gelesen).
Folge: Friert ein Mitglied mitten in einem Lauf ein, entstehen Status „Fehler“, eine Rückstellung und gegebenenfalls
eine Zugriffsmeldung. Genau das schließt `plan.md:349-350` für das Einfrieren aus. Die Abgabe selbst ist nicht
betroffen, weil der Lauf-Faden `run_project_job` direkt ruft (`plan.md:901-903`). Kein Datenverlust (Annahme nach der
Regel in `AGENTS.md` „Failed apply steps must not be written into a new baseline as successful“, nicht am Code
geprüft).
Verlangte Änderung: eine eigene Kennung der Ablehnung im Share-Protokoll (Fehlercode „eingefroren“) und deren
Zuordnung zu `Outcome.frozen` in `transfer/src/bisync/os/shared/orchestration.rs`; Matrixzeile. M4-Fall: ein Lauf hält
die Paarsperre, X ruft `start` → der Lauf endet `Cancelled` mit Status „eingefroren“, ohne Rückstellung und ohne
Zugriffsmeldung.

**B7-05 (P2) – Die Verzweigungsorte für Desktop und Android widersprechen sich und lassen bestehende Schritte fallen
(Folge von B6-05 Nr. 1).**
Planabschnitt: C5 „Lauf mit Konfliktliste und Läuferkennung“ (`plan.md:645-654`), M4-Dateien (`plan.md:1248`:
„`sync_attempt.rs` (Verzweigung für Projekt-Setups vor dem Kennzeichen `:31`, ≤ 6 Zeilen)“), D (`plan.md:1199-1201`),
Sicherheitsstopps in C3 (`plan.md:247-249`) und C5 (`plan.md:716-724`).
Beleg:
1. Android: C5 verzweigt „vor dem `acquire` `:19`“, M4 „vor dem Kennzeichen `:31`“. In
   `mobile/src/mobile/os/shared/domains/sync_attempt.rs` liegen vor `:31` die Anmeldung des Speicherlaufs mit der Prüfung
   „Dateizugriff fehlt“ (`:21-27`). Danach folgen das Kennzeichen (`:33-45`), die Erneuerung (`:52-67`) und das
   Wachhalten (`:74` `keep_awake::hold(Reason::SyncRun)`). Eine Verzweigung vor `:19` verliert Speicheranmeldung,
   Rechteprüfung und Wachhalten. Eine Verzweigung bei `:31` liegt innerhalb von `acquire`, das `Result<Self>` liefert,
   und verliert das Wachhalten.
2. Desktop: `:180` ist die Zeile `fn execute`. Das Kennzeichen steht in `:194-215`, die Bestätigung eines
   Sicherheitsstopps mit Prüfung von Quelle und Ziel in `:231-239`, die Erneuerung in `:252` (Körper `:432-465`). Wer vor
   dem Kennzeichen verzweigt, übergeht `:231-239`. `ProjectRunContext` (`plan.md:643-644`) hat kein Feld für die
   Bestätigung. C5 sagt nur „Nach der Bestätigung läuft das Paar beim nächsten Auslöser oder `submit`“
   (`plan.md:723-724`).
Folge: Auf Android kann ein Projektlauf (Android als Hauptgerät, `plan.md:1149`) ohne Wachhalten in den Ruhezustand
fallen und ohne Rechteprüfung starten. Auf dem Desktop verliert „bestätigen und ausführen“ eines verwalteten Setups den
sofortigen Lauf oder die Prüfung von Quelle und Ziel. Das verletzt `AGENTS.md` „preserve existing behavior“.
Verlangte Änderung:
- Je Oberfläche genau einen Verzweigungsort mit Zeile festlegen; C5 und M4 angleichen.
- Android verzweigt nach `:21-30`, sodass Speicheranmeldung und Rechteprüfung bleiben; der Projektzweig hält das
  Wachhalten.
- Desktop gibt `confirmed` weiter: Prüfung wie `:232-237`, dann `confirm_block`. Gleichwertig: `run_project_job` erhält
  die Bestätigung.
M4-Fälle:
- Android-Projektlauf hält `KeepAwake`.
- Desktop bestätigt einen Sicherheitsstopp eines verwalteten Setups → der Lauf startet und verbraucht die Bestätigung.

**N7-01 (P2) – Fassungsprüfung über `host-gate.json`: Schreiber, Frische und Zeitpunkt (Schwerpunkt 2 (d)).**
Planabschnitt: C4 „Fassung des eigenen Dienstes“ (`plan.md:418-426`), C9 Takt (`plan.md:913`, `:923`), M4-Dateien
(`plan.md:1248`: `run_loop.rs`), U29 (`plan.md:967`), Matrix (`plan.md:1143`).
Beleg: Der Herzschlag wird geschrieben in `run_loop.rs:87` (vor `ShareHost::new` `:88`), `:233` (je Durchgang) und
`:284` (2-s-Takt nur außerhalb des eingebetteten Dienstes, `:117-118`, `:283`). `write_heartbeat` schreibt nur Sekunden
(`state.rs:221-223`). `is_running` gilt, solange das Alter kleiner als 2 × Takt + 30 s ist (`state.rs:238-243`;
Vorgabe 15 s, `state.rs:7`, also 60 s).
Lücken:
1. Drei Schreiborte. C4: „beim Start des Share-Hosts … und mit jedem Herzschlag (`state.rs:221`)“. C9: „mit dem
   Herzschlag auffrischen“ als Aufgabe von `background_tick()` (5 s bzw. 60 s). M4: `run_loop.rs`. Schreibt der
   Takt-Faden die Datei nur alle 60 s, ist sie bei einem Herzschlag alle 2 s nie „ebenso frisch“, und jedes `start` wird
   abgelehnt.
2. „ebenso frisch“ hat keine Toleranz.
3. Geprüft wird nur bei `start`. Ein Dienst älterer Fassung, der nach `start` startet (zweite Installation,
   Rückstufung), bleibt unerkannt. Nach dem Ende eines neuen Dienstes gilt die Datei bis zu 60 s als frisch.
Was trägt: Im gewöhnlichen Update-Ablauf (alter Dienst läuft, neue CLI bzw. neuer MCP-Server) fehlt die Datei, und
`start` lehnt ab; ein neuer Dienst schreibt sie. Ohne Dienst gibt es keinen Share-Host (Suche 7). Der eingebettete
Android-Dienst nutzt dieselbe Schleife (`embedded.rs:1-2`, `:13`); die Annahme in `plan.md:425-426` ist damit belegt.
Verlangte Änderung: ein Schreibort, entweder in `write_heartbeat` oder an `:87`, `:233`, `:284`, frühestens nach `:88`.
Toleranz festlegen: die Merkdatei ist nicht älter als der Herzschlag minus ein Takt. Zusätzlich in `status` und
`write_check` prüfen und melden. Das verbleibende Fenster dokumentieren. U29 um `run_loop.rs:87`, `:233`, `:284`
ergänzen.

**N7-02 (P2) – Die Host-Fälle von M4 sind mit der genannten Testumgebung nicht prüfbar.**
Planabschnitt: M4-Abnahmesignal (`plan.md:1248`). Dort laufen die Tests „mit lokalen Ordnern als Hauptgerät/Mitglieder
(Ort `file` …)“. Betroffen sind die Fälle „… vom Hauptgerät in den Arbeitsordner von X → Ablehnung durch den Host von X
…“ und „Schreiber vor `start` geöffnet → `host_quiet` erst nach seinem Schließen …“ sowie die Matrixzeilen
`plan.md:1115` und `:1142`.
Beleg: Das Tor sitzt in `TargetPolicy::write` des Share-Hosts (`plan.md:396-398`); Orte `file` schreiben über
`LocalBackend` ohne Host. Eine Testumgebung mit echtem, authentifiziertem Share-Host im Prozess existiert:
`engine/src/share/core/copy_paste_task_fixture.rs:1`, `:20` (`CopyPastePeerFixture`). Tests erzeugen `GuardedBackend`
außerdem direkt (`fs_guard_backend_task_tests.rs:88`, `:126`). `host_gate` liest nach D (`plan.md:1188-1190`)
`<AD>/projects/`; in einem Testprozess teilen „Hauptgerät“ und „Mitglied“ denselben App-Datenordner.
Folge: Die zentrale Schutzaussage von Fassung 7 wäre in der Suite nicht nachgewiesen oder grün ohne Host. Das ist
dieselbe Lage wie B6-01 Nr. 4 in Runde 6. `AGENTS.md` verlangt ein Abnahmesignal je Meilenstein in der einen Suite.
Verlangte Änderung: Host-Fälle über `CopyPastePeerFixture` oder über `GuardedBackend` direkt, mit einem einstellbaren
Projektordner für `host_gate` (Parameter oder Test-Port). Die Datei der Testumgebung in M4 nennen.

**N7-03 (P2) – Widersprüche und Reste in Fassung 7.**
1. M4 (`plan.md:1248`): „`start` auf X während eines laufenden Paarlaufs → `pending` mit Ursache „Lauf läuft“,
   Schreiben in den Arbeitsordner abgelehnt, nach Ende des Laufs `confirmed` und Schreiben erlaubt“. Das widerspricht
   der „Schreibregel auf einem Mitglied X“ (`plan.md:482-486`: X schreibt ab `host_quiet` ohne Warten auf das
   Hauptgerät) und der Ursache „Paarsperre belegt“ (`plan.md:516-517`, N6-02 Nr. 8). Änderung: „→ Antwort `pending` mit
   „Paarsperre belegt“; `host_quiet`, sobald der offene Schreiber schließt; danach ist Schreiben auf X erlaubt, und
   Schreibanfragen des Laufs werden abgelehnt“.
2. M4: „nach `project status` auf dem Hauptgerät Marke `member-<X>` gesetzt“ steht gegen `plan.md:479-481` („`status`
   und `write_check` … kein Lesen über Share“). Eine Marke `member-<X>` setzt nur, wer den Zustand von X gelesen hat
   (`plan.md:435-437`). D `status` nennt Erreichbarkeit und `answer` je Mitglied (`plan.md:1169-1171`). Festlegen, ob
   `status` die Zustände der Mitglieder liest.
3. M2 (`plan.md:1246`) nennt weiter `answer`/`running`/`result`/`conflicts`; die Tabelle `plan.md:1103` meldet N6-02
   Nr. 1 als erledigt. `running` streichen.
4. D definiert `start` zweimal mit verschiedenem `StartReport` (`plan.md:1180`, `:1186-1187`). Eine Fassung behalten.
5. M4 nennt „unterbrochenes ‚beide behalten‘“. C5 spricht von „unterbrochene Zusammenführung (<gespeicherte Wahl>)“
   (`plan.md:765-768`).
6. Die Tabelle Runde 5, Zeile B5-08 (`plan.md:1087`), verweist auf einen Zwischenspeicher in C4 Schritt 1
   „(Fassung 7)“, den `plan.md:506-508` nicht mehr enthält.
7. Hauptgerät und `host_quiet`: „Nebenläufigkeit im Share-Host“ (`plan.md:412-414`) und `StartReport.host_quiet`
   (`plan.md:1186`) gelten für jedes Gerät. „Hauptgerät startet“ (`plan.md:496-501`) und die Schreibregel des
   Hauptgeräts (`plan.md:575`) nennen keine Host-Sperre. Festlegen: entweder schreibt auch das Hauptgerät erst ab
   `host_quiet`, oder der Plan begründet den Verzicht. Als Grund kommt die nur lesbare Projektfreigabe des Hauptgeräts
   in Frage (`plan.md:882`); weitere Schreiber werden dort aber nur gewarnt (`plan.md:887-889`).
8. Rest von B6-02 Nr. 3: Einen Kennungswechsel erkennt nach `plan.md:326-327` nur der Takt. Ob `status` und
   `write_check` des Hauptgeräts ohne Dienst die Kennung neu bilden, steht nicht im Plan. Festlegen oder als Grenze
   dokumentieren.
9. Eine liegende Lösungsanfrage von X und `start` im Zustand `Conflicts` (`plan.md:369`, `:697-701`): Führt das
   Hauptgerät die Anfrage danach aus, lehnt der Host von X ab, und das Ergebnis ist nicht festgelegt. Festlegen, ob
   `start` die Anfrage zurückzieht oder bis `submit` hält.
10. `backend_identity_migration::migrate` nimmt nach `plan.md:544-545` beide Sperrarten an. Es gibt aber
    Schreibsperren `Vec<PairLock>` zurück, die es mit Markenprüfung nimmt
    (`transfer/src/bisync/os/shared/backend_identity_migration.rs:12-16`, `:91`). Die Vorschau-Planung
    (`preview.rs:70-72`) scheitert damit an einer Marke unter einer alten Kennung mit „Eingefroren“. Eine solche Marke
    liegt während eines Umzugs (`plan.md:327-328`). Das widerspricht der Matrix `plan.md:1114` („Vorschau-Planung …
    auf eingefrorenem Paar gelingen“). Festlegen: in der Lesevariante nimmt `migrate` die alten Kennungen lesend.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt | Hauptgerät, Direktkontakte, Zustimmung, signierte Projektdateien; Folgenummer nach `add_member` jetzt einheitlich (`plan.md:133-134`, `:695-696`), Wiederbeitritt über frische Zustandsdatei (`:143-146`). |
| T2 | C2 | erfüllt | Unverändert (`plan.md:175-220`); das Host-Tor lässt Lesen frei (`:404`). |
| T3 | C3 | erfüllt | Unverändert (`plan.md:222-311`). |
| T4 | C4 | erfüllt mit Befund | Ziel und Grund Pflicht (`plan.md:314`). Mitglied: der eigene Host lehnt Schreibanfragen anderer Geräte ab (`:376-417`), X schreibt ab `host_quiet` (`:482-486`). Hauptgerät: Marken `hub` und `confirmed` (`:458-481`). Läufe halten bei gelesenem Zustand an (`:502-525`). Befunde: Share-Exec und fremde Zugänge (B7-01), Ausnahmen im Sperrprotokoll (B7-02), Pfadvergleich (B7-03), Einordnung abgelehnter Läufe (B7-04), Fassungsprüfung (N7-01). |
| T5 | C2, C9 | erfüllt | Unverändert (`plan.md:209-220`, `:913-924`). |
| T6 | C4 | erfüllt | Schreibregeln (`plan.md:568-581`), Prüfung überall lokal (B6-03 behoben), Hook-Fehlerverhalten (`:596-601`). |
| T7 | C5, C4 | erfüllt mit Befund | Anfrageliste (`plan.md:697-701`), `Submitted` (`:365-367`), gespeicherte Wahl einer unterbrochenen Zusammenführung (`:762-775`), Sicherheitsstopps (`:716-724`). Desktop-Bestätigung bei verwalteten Setups (B7-05); liegende Lösungsanfrage bei `start` (N7-03 Nr. 9). |
| T8 | C6 | erfüllt | Unverändert (`plan.md:816-831`). Ein Agent auf X wird nicht mehr durch das Hauptgerät gesperrt; Auswege `submit` und `wait` (`:824-826`). |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, kein Checkout, kein Ghost-Dateisystem (`plan.md:314-317`). |
| T10 | C7 | erfüllt | Unverändert (`plan.md:851-868`). |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync Walk, Host-Walk, Paarsperre, Auto-Update und Beenden, Pause und Laufzustand,
Laufkennzeichen (`RunMark`), Einzeldatei-Wege neben Projektläufen, Konfliktfenster/Zusammenführung/
Versionswiederherstellung (`plan.md:1123`, N6-02 Nr. 5), Sync-Setups (Datei), Bearbeiten und Entfernen verwalteter
Setups, Sicherheitsstopps, Sync-Läufe, überschneidende Nutzer-Setups, Echtzeit-Auslöser, Arbeitsordner-Liste,
Maskensperre und Host-Einstellungen, Ortsauflösung, CLI/MCP-Auflösung, MCP-Maskenschutz, VFS-Scheme,
Mount/Ordnerwähler, Daemon, MCP-Schreibwerkzeuge, verwaltete Hook-Installation, MCP-Serveranweisungen, Hooks,
Share-Freigaben, Projektdateien, Dateien der Nutzer, ausgeschlossene Inhalte, Lesecache, Android als Mitglied, ältere
se-Fassung (Mitglied), Plattformen.

Falsch oder unvollständig:
- „Lesende Nehmer der Paarsperre“ (`plan.md:1114`): Der Fall „Desktop-Lauf eines Projekt-Setups, nach dem X einfriert
  → nicht `Failed`“ deckt nur Läufe, die nach dem Einfrieren starten. Ein laufender Lauf, den der Host von X ablehnt,
  endet `Failed` (B7-04). Die Vorschau-Planung scheitert an einer Marke unter einer alten Kennung (N7-03 Nr. 10).
- „Einfrieren eines Mitglieds und Antworten“ (`plan.md:1115`): Es fehlen Fälle für Bereichsupload, Umbenennen eines
  Vorfahren und anders geschriebene Pfade (B7-02, B7-03). Der Testaufbau ist nicht genannt (N7-02).
- „Laufklassifikation“ (`plan.md:1116`): Ablehnung durch den Host eines Mitglieds fehlt (B7-04).
- „Laufkennzeichen-Erneuerung“ (`plan.md:1119`): Speicheranmeldung, Wachhalten und Desktop-Bestätigung im Projektzweig
  fehlen (B7-05).
- „Share-Host“ (`plan.md:1142`): „Ergebnis wie bisher“ gilt nicht für Fähigkeitsabfragen auf Arbeitsordnern während
  `Active` (B7-02 Nr. 4) und nicht für das Aufräumen fremder Stufen (B7-02 Nr. 5).
- „Prozesse älterer Fassung“ (`plan.md:1143`): Schreibort, Toleranz und Zeitpunkt der Prüfung (N7-01).

Fehlende Zeilen:
- Share-Exec, Bildschirmfernsteuerung und Zugänge außerhalb von se: nicht eingefroren (B7-01).
- Bereichsstufen (`ranges_v1`) über `start` hinweg (B7-02 Nr. 1).
- Verschachtelte Projektordner verschiedener Projekte (B7-03 Nr. 4).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

### 5.1 Sperrprotokoll im Share-Host (Schwerpunkt 2 (b))
Behauptung des Plans (`plan.md:408-414`): Nach der exklusiven Sperre in `start` ist jede vor `Active` zugelassene
Operation beendet, und jede spätere sieht `Active`. Beweisgang: Eine Schreiboperation W nimmt die Sperre geteilt vor dem
Lesen des Zustands. Liest W vor dem Speichern von `Active`, hielt W die Sperre schon, bevor `start` sie exklusiv
versucht; `start` wartet dann bis zum Ende von W. Liest W danach, sieht W `Active` und wird abgelehnt. Das trägt unter
vier Voraussetzungen:
1. Der Zustand wird frisch gelesen. Der Zwischenspeicher gilt nur ohne registriertes Projekt (`plan.md:402-403`); der
   Zustand wird atomar ersetzt (`store.rs:204` `write_private_atomic`). Erfüllt; zum Erkennen neuer Projekte B7-03 Nr. 6.
2. Jede Wirkung von W liegt in der Lebenszeit des Halters. Erfüllt für Einzeloperationen von `GuardedBackend` und für
   Schreiber (`fs_guard_io.rs:25-41`, Halter in `GuardedWriter` nach `plan.md:409-411`). Nicht erfüllt für
   Bereichsstufen und den Schutzgang (B7-02 Nr. 1, Nr. 2).
3. Die Sperre gilt je Projekt, und die Zuordnung Pfad → Projekt geschieht vor dem Sperren. Erfüllt bis auf
   verschachtelte Projekte (B7-03 Nr. 4).
4. Prozessgrenzen: Der Host läuft im Dienstprozess; `start` läuft im MCP-, CLI- oder Desktop-Prozess, auf Android im
   selben Prozess wie der eingebettete Dienst (`embedded.rs:1-2`). Annahme (Plattformwissen): `File::lock` und
   `File::lock_shared` wirken je geöffnetem Dateigriff, auch innerhalb eines Prozesses. Frist und Sperrreihenfolge sind
   nicht festgelegt (B7-02 Nr. 7, Nr. 8).
Ergebnis: Das Protokoll trägt für alle Wege über `GuardedBackend`.

### 5.2 Schreibwege des Hosts (Schwerpunkt 2 (a))
- Umhüllung: Jedes Ziel einer Dateianfrage wird über `guard_target` (`fs.rs:272-289`, Erzeugung `:283`) in
  `GuardedBackend` gehüllt. Das gilt für lokale Freigaben (`fs.rs:204`), freigegebene Verbindungen (`fs.rs:234`,
  `:249`), eingehängte Freigaben (`mount_lease.rs:158`) und Sitzungen mit Freigabe-Recht (`fs_access.rs:164`).
- Wege über `GuardedBackend` zu `TargetPolicy::write` (`fs_host_policy.rs:141-160`):
  - `write` (`fs_guard_backend.rs:50-56`) und `destructive` (`:57-60`); `destructive_observed` ruft `write` erneut
    (`fs_host_policy.rs:121`).
  - Öffnen zum Schreiben: `open_write`, `open_write_new`, `open_write_copy_stage`, `open_write_copy_stage_sized`,
    `open_write_copy_stage_unsynced`, `open_write_fresh` (`:177-211`).
  - `copy_file` (`:212-216`) und `server_copy_to_stage` (`:217-232`).
  - Makros (`:237-249`): `rename`, `rename_no_replace`, `promote_staged`, `promote_staged_to_id`,
    `promote_staged_no_replace`, `promote_copy_stage`, `remove_file`, `remove_file_id`, `remove_dir`, `mkdir_all`,
    `create_dir`, `create_dir_new`, `discard_copy_stage`.
  - `put_tree` (`:370-373`): das Ziel in `fs_guard_bulk.rs:56-70` ist `GuardedBackend`, mit `mkdir_all` `:99` und
    `copy_between` `:93`.
  - `put_batch` (`:381-398`).
  - Erweiterungen in `fs_guard_extensions.rs`: `open_write_fresh_timed` `:12-23`, `create_dir_exclusive` `:33-37`,
    `rename_reserved_directory` `:44-49`, `replace_staged_reversible` `:88-100`, `open_write_copy_stage_timed`
    `:114-127`, `finish_stage` `:128-131`, `sync_filesystem` `:132-135`, `confirm_namespace` `:136-141`, `recycle`
    `:256-263`. Die Spanne in U28 (`:18-120`) erfasst die letzten vier nicht.
  - Fähigkeitsabfragen (`fs_guard_backend.rs:274-299`) rufen `write` ebenfalls (B7-02 Nr. 4).
- Wege außerhalb von `GuardedBackend`, die ebenfalls in `TargetPolicy::write` enden:
  - die Vorprüfungen `fs.rs:291-299` und `:301-318` mit den Aufrufern `fs_access.rs:151-156` (`resolve_write`),
    `server_fs.rs:380` und `host_remove_tree.rs:170`;
  - der Schutzgang `fs_host_destructive.rs:38`.
- Paket-Upload: Die Stufe wird über `target.backend.open_write_copy_stage_unsynced` angelegt
  (`server_batch_stage.rs:79-80`, Suche 6). Veröffentlicht wird mit `promote_copy_stage` (`:131-132`) bzw.
  `FsAccess::promote_no_replace` (`server_fs_batches.rs:116` → `fs_access.rs:274-292`). Alle diese Schritte laufen über
  `GuardedBackend`.
- Ordner löschen (`server_fs.rs:370-389`, `host_remove_tree.rs:161-185`): Einzellöschungen über `GuardedBackend`.
- Ausnahmen: die Daten der Bereichsstufen nach der Annahme (B7-02 Nr. 1) und Share-Exec (B7-01).
Ergebnis: Jede Dateianfrage eines anderen Geräts erreicht mindestens einmal `TargetPolicy::write`. Der Plan nennt in
`plan.md:391-395` und U28 nicht alle Wege dorthin (B7-02 (a)).

### 5.3 Annahme „ein Mitglied wird nur über seinen Share-Host beschrieben“ (Schwerpunkt 2 (c))
Für die Dateizugriffe von se ist die Annahme belegt. Nur der Dienst betreibt einen Share-Host (Suche 7:
`run_loop.rs:88`, `:115`); auf dem Desktop läuft er als `--sync-daemon` (`gui/src/lib.rs:58`), auf Android als Faden
mit derselben Schleife (`embedded.rs:13`). Damit gilt „ohne Dienst kein Share-Host“ (`plan.md:424`). Die Begründung
„alle Setups laufen auf dem Hauptgerät“ (`plan.md:380-381`) trägt nur für Läufe. Als allgemeine Aussage ist die Annahme
nicht haltbar: Share-Exec, Bildschirmfernsteuerung und Zugänge außerhalb von se schreiben ohne das Tor (B7-01).

### 5.4 Fassungsprüfung über `host-gate.json` (Schwerpunkt 2 (d))
Im gewöhnlichen Update-Ablauf trägt die Prüfung: Läuft ein alter Dienst, fehlt die Merkdatei, und `start` lehnt ab.
Offen sind der Schreibort (drei verschiedene Angaben), die Frische-Toleranz und eine Prüfung nach `start` (N7-01).

### 5.5 Pfadvergleich (Schwerpunkt 2 (e))
Der Pfadvergleich ist umsetzbar, wenn beide Seiten mit derselben Funktion kanonisch aufgelöst werden. Offen sind:
Dateisysteme ohne Groß/Klein unter Linux und Android, Groß/Klein außerhalb von ASCII unter Windows, `effective == None`,
verschachtelte Projekte, ein unlesbarer Zustand und der Zwischenspeicher (B7-03).

### 5.6 Zusammenfassung
Datenverlust: kein Pfad ohne Abhilfe im Plan. Restwege, je P2:
- Share-Exec und fremde Zugänge (B7-01);
- Verschieben eines Arbeitsordners im Fenster des Schutzgangs (B7-02 Nr. 2);
- anders geschriebene oder verschachtelte Pfade (B7-03).
Sicherheit: Das Host-Tor ist eine Schutzmaßnahme gegen Abgleichsüberschneidung, keine Sicherheitsgrenze gegen andere
Geräte mit Schreibrecht. Die Signaturen der Projektdateien (C1) bleiben unverändert. Keine neue Lücke. Nebenläufigkeit:
Sperrreihenfolge, Frist, Halter-Ausnahmen (B7-02), Einordnung abgelehnter Läufe (B7-04).

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- **Genaue Dateien:** M1, M2, M3, M5, M6, M7, M8, M9, M10, M11 und M12 sind benannt. In M4 fehlen:
  - `engine/src/share/core/fs.rs`: `:291-318` ruft `TargetPolicy::write` und `destructive_observed`, deren
    Rückgabetyp sich ändert. Die Datei hat 474 Zeilen laut `wc -l` und fehlt in D „Dateigrößen“; nach der Änderung muss
    sie unter 500 Zeilen bleiben.
  - `engine/src/share/os/shared/fs_host_destructive.rs` (`:38`).
  - Tests, die `TargetPolicy` erzeugen (Suche 1): `engine/src/share/os/shared/fs_host_policy_task_tests.rs:16`, `:33`,
    `:81`, `:170`, `:187`; `engine/src/share/core/fs_guard_backend_task_tests.rs:90`, `:128`;
    `fs_guard_reports_task_tests.rs:16`, `:42`; `fs_guard_extensions.rs:352-366`. Ob diese Tests `write` aufrufen,
    wurde nicht gelesen.
  - Je nach Entscheidung: `engine/src/share/core/server_stage_ranges.rs` (B7-02 Nr. 1),
    `engine/src/daemon/os/shared/state.rs` (N7-01), die Testumgebung `engine/src/share/core/copy_paste_task_fixture.rs`
    (N7-02), für B7-04 die Fehlerabbildung im Share-Protokoll (Datei nicht ermittelt) und
    `transfer/src/bisync/os/shared/orchestration.rs`.
  - Die Zeilenzahl von `fs_guard_backend.rs` (471) in D stimmt.
- **Prüfbare Abnahmesignale:** Für jeden Meilenstein vorhanden.
  - Widersprüchlich: N7-03 Nr. 1, Nr. 2, Nr. 5.
  - Mit der genannten Umgebung nicht prüfbar: die Host-Fälle (N7-02).
  - Fehlende Fälle:
    - B7-02: Bereichsupload über `start`, Umbenennen des Projektordners, Fähigkeitsabfrage während `Active`.
    - B7-03: Ordner ohne Groß/Klein, verschachteltes Projekt, unlesbarer Zustand.
    - B7-04: abgelehnter laufender Lauf → `Cancelled`.
    - B7-05: Android-Wachhalten, Desktop-Bestätigung eines verwalteten Setups.
    - N7-01: Schreibort und Toleranz der Merkdatei.
- **Vertrag D:**
  - `check_remote_write(path, effective)` (`plan.md:1188`) hat keinen einstellbaren Projektordner (N7-02).
  - `HostWriteHold` hat keine Regel für Schutzgang und Bereichsstufen (B7-02).
  - `start` steht doppelt (`plan.md:1180`, `:1186-1187`, N7-03 Nr. 4).
  - Es fehlt eine Kennung „eingefroren“ in der Fehlerabbildung des Share-Protokolls (B7-04).
  - M2 nennt noch `running` (N7-03 Nr. 3).

## 7. Bedingung für „approved“

Kein P0- und kein P1-Befund ist offen; das Urteil lautet deshalb **approved**. Auflagen, die vor Tor 2 umzusetzen oder
als Grenze mit Begründung zu dokumentieren sind:
- B7-01: Aussage zu Share-Exec und fremden Zugängen berichtigen, Grenze dokumentieren.
- B7-02: alle Wege zu `TargetPolicy::write` nennen; Halter für Bereichsstufen und Schutzgang; Fähigkeitsabfragen ohne
  Tor; Aufräumen fremder Stufen; Meldung; Sperrreihenfolge; Frist.
- B7-03: Pfadvergleich für Groß/Klein, `None`, verschachtelte Projekte, unlesbaren Zustand und Zwischenspeicher.
- B7-04: eigene Kennung der Ablehnung und Einordnung als `frozen`.
- B7-05: je Oberfläche ein Verzweigungsort ohne Verlust von Speicheranmeldung, Wachhalten und Bestätigung.
- N7-01: ein Schreibort und eine Toleranz für `host-gate.json`.
- N7-02: Testumgebung der Host-Fälle mit Share-Host.
- N7-03: Widersprüche Nr. 1 bis Nr. 10 bereinigen.

Tor 2 prüft die Einarbeitung dieser Auflagen am Code.
