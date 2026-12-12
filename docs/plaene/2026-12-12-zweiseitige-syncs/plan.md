# Plan: zweiseitige Syncs (Gegenstücke)

Stand: 2026-12-12, Fassung 1 (vor Tor 1). Auftrag wörtlich: [`auftrag.md`](auftrag.md). Fortschritt: [`fortschritt.md`](fortschritt.md).
Zeilennummern gelten für Commit `930634ca`. Pfade relativ zu `native/crates/`, sofern nicht anders genannt.
Arbeitsweise: `programmierung`, Planungstiefe p4, Vier-Augen-Verfahren (Rating A=1, B=2, C=2, D=1, E=2, Summe 8/10).

## A Erstplan aus der Nachricht

### A1 Wörtliche Nutzervorgaben (2026-12-12, Texteingabe)

- V1 „ein projekt sync ist zweiseitig, heißt wenn auf einer seite ein project sync angelegt wird muss auf der anderen seite das auch einsehbar sein.“
- V2 „bisher werden syncs immer nur con einer seite verwaltet obwohl zwei seiten teil des syncs sind.“
- V3 „echtzeit sync zum beispiel ist n remote check statt dass die lokale installation wenn es denn eine gibt lokal checkt. währe viel näher an echtzeit.“
- V4 „wenn ein sync mit einem direct share oder eben via gruppe einem gerät besteht, müssen die syncs auch auf dem gegengeräd automatisch angelegt werden und verwaltbar sein.“
- V5 „du musst dabei eben sicherstellen dass 1. dinge die lokal ausgeführt werden können lokal laufen, wie erstellen von hashs zum vergleich oder so,“
- V6 „2. nicht beide seiten gegeneinander kämpfen. also wenn meine seite die quelle ist und die gegenseite das ziel, dann abhängig von der richtung muss es natürlich auf der anderen seite invertiert sein und einer muss das management von triggern usw übernehmen, außer es sind halt lokale trigger, dann aber auch muss einer den job anstoßen und dann führen beide gemeinsam defakto den job durch, jeder mit seiner aktiven rolle.“
- V7 „da das jetzt doch mehr wurde lass ich zweitens erstmal weg. setze das um.“

Eigene Lesart (Annahme, ausdrücklich gekennzeichnet): „zweitens“ in V7 meint den zweiten der angekündigten „änderungswünsche und volgeaufträge“ (die Nachricht nennt nur „1.“), nicht Punkt „2.“ in V6; V6 beschreibt der Nutzer als Teil der „grundidee“. Wäre V6 gemeint, entfiele die Regel gegen gegeneinander arbeitende Seiten; der Plan setzt sie um.

### A2 Aufgaben-Register

| ID | Art | Nutzerauftrag | Abgrenzung |
|---|---|---|---|
| T1 | feature | V1–V7: Syncs mit einem Gerät über Direct Share oder Raum („gruppe“) erscheinen automatisch auf dem Gegengerät, sind dort verwaltbar, Richtung invertiert, eine Seite koordiniert, lokale Arbeit bleibt lokal | Punkt 2 der Nachricht (unbenannt) zurückgestellt |

Grundfunktion (aus dem Zweck abgeleitet): Ein Setup gehört beiden beteiligten Geräten. Jedes Gerät zeigt es aus seiner eigenen Sicht (eigene Seite links), jedes kann es bedienen, genau ein Gerät führt Auslöser und Lauf. Die Umwandlung „Setup eines Geräts → Sicht des anderen Geräts“ (Seiten tauschen, Richtung und seitengebundene Konfliktwahl invertieren, eigenen Ordner auflösen) ist Kernfunktion.

### A3 Grenzen, geschützte Eigenschaften, Autorisierung

- Autorisiert: Umsetzung, eine Task-Suite, ein Release (AGENTS.md „mandatory release“).
- Erhalten (AGENTS.md „preserve existing behavior“): gespeicherte Setups und ihre Bedeutung, Locator `share://direct/…` und `share://room/…`, Rechteprüfung des Share-Hosts, Backups/Versionen/Konfliktkopien, Pairlock, Abbruch, bestehende Bedienwege der Sync-Setups auf Desktop, Android, CLI, MCP.
- Sicherheit: kein Gerät erhält durch ein Gegenstück mehr Schreibwirkung auf ein anderes Gerät, als ihm die Freigaben dort schon geben; keine Befehle (`run_before`, `run_after`, `run_cleanup`) und keine Zugangsdaten verlassen das Gerät.

### A4 Promptwissen und fehlende Angaben

- Fehlend und durch Bestand klärbar: wo Setups liegen, wie Share-Seiten adressiert werden, wo Hashes und Änderungserkennung heute laufen, ob das Gegengerät das anlegende Gerät erreichen kann. → B.
- Nur vom Nutzer klärbar: keine Angabe verhindert eine Entscheidung („Entscheiden statt fragen“).

## B Zweitplan aus dem Bestand

### B1 Belegter Bestand

| Nr | Befund | Beleg |
|---|---|---|
| B1-1 | Ein Setup ist eine Datei `sync/jobs/<id>.conf` des Geräts, das es anlegt; Seiten `source` (A) und `target` (B) als Locator-Text | `transfer/src/syncjobs/core/types.rs:68-184` (`SyncJob`), `transfer/src/syncjobs/os/shared/persistence.rs:23` (`jobs_dir`), `:275` (`upsert`), `:304` (`remove`) |
| B1-2 | Share-Seiten: `share://direct/<kontakt>/<freigabe>/<pfad>` und `share://room/<raum>/<gerät>/<freigabe>/<pfad>` | `engine/src/share/core/types.rs:181-237` (`PeerOpenTarget`, `endpoint_prefix`, `from_endpoint`) |
| B1-3 | Echtzeit: lokale Seiten beobachtet der eigene Wächter, entfernte Seiten `remote_watch` | `engine/src/daemon/os/shared/realtime.rs:162-177`; `remote_watch.rs:24-80` |
| B1-4 | Eine Share-Seite liefert Push-Ereignisse: `change_signal_mode` = `Push`, wenn der Host `watch_v1` bietet; der Host beobachtet mit dem nativen Wächter des Geräts (`watch::watch_confined`) und schickt Änderungen | `engine/src/share/core/peer_extensions.rs:224-236`; `peer_watch.rs:25-31`; `engine/src/share/os/shared/host_watch.rs:44` (`serve`), `:187-237` (`setup`); `engine/src/share/core/wire_capabilities.rs:70-72`, `:133` |
| B1-5 | Abfrage nur, wenn kein Änderungssignal möglich ist („Keine Änderungsereignisse; Abfrage aktiv“) | `remote_watch.rs:8-17`, `:49-60` |
| B1-6 | Listen und Hashes einer Share-Seite rechnet der Host: `hash_walk_v1`, `hash_walk_meta_v1`, `hash_walk_keys_v1`, `hash_walk_filter_v1`, `hash_file_v1`, `hash_file_md5_v1`; Sync nutzt den Host-Walk | `wire_capabilities.rs:28`, `:48`, `:121-126`; `transfer/src/bisync/os/shared/snapshot_host_walk.rs:1-10`; `engine/src/share/os/shared/host_hash_walk*.rs` |
| B1-7 | Folgerung aus B1-4 bis B1-6: V3 und V5 sind für Share-Seiten im Bestand erfüllt, solange der Host `watch_v1` bietet und den Ort beobachten kann; der Plan ändert diesen Weg nicht und belegt ihn mit einem Test (P-08) | – |
| B1-8 | Die Gegenseite kennt das Setup nicht: es gibt keinen Weg, auf dem ein Setup an ein anderes Gerät geht | Suche `rg -n "partner\|Gegenstück\|counterpart" native/crates --type rust` ohne Treffer zu Setups (2026-12-12) |
| B1-9 | Direct-Beziehungen sind gerichtet: `DirectContact` = Zugang dieses Geräts zu einem anderen, `DirectGrant` = Zugang eines anderen Geräts hierher; „Auch meine Freigaben öffnen“ (`share_back`) ist für neue Kontakte aus | `engine/src/share/core/direct_relation.rs:1-6`, `:65-80` (`DirectGrant`), `:106` (`DirectContact`), `:144-154` (`share_back`) |
| B1-10 | Eine Sitzung zu einem Host braucht einen angenommenen Grant (Direct) oder Mitgliedschaft im automatisch beitretenden Raum | `engine/src/share/core/session_authorize.rs:133-143`, `:158-230` |
| B1-11 | Folgerung aus B1-9/B1-10: Das Gegengerät B kann das anlegende Gerät A nicht immer erreichen; A erreicht B immer, weil das Setup B über Share liest | – |
| B1-12 | Lange Host-Ströme laufen über `serve_stream`; Muster `WatchExport` (Anfrage, Host schickt Ereignisse, Lebenszeichen) | `engine/src/share/core/host_requests.rs:20-40`; `server_fs.rs:437-443`; `fs_request.rs:241-242`, `:262-268`; `peer_request_policy.rs:100`; `server_admission.rs:186-204` |
| B1-13 | Fähigkeitsflags je Host in `FsHostFeatures` (additiv, `serde(default)`) | `wire_capabilities.rs:13-136` |
| B1-14 | Der Hintergrunddienst lädt die Setups in jedem Takt neu und plant Läufe | `engine/src/daemon/os/shared/run_loop.rs:129-232` (Takt), `:163` (`load_configured_jobs`), `:175` (`realtime.refresh`), `:227` (`enqueue_job`) |
| B1-15 | Jobs öffnen Share-Geräte über den Worker (`open_share_backend`), der Worker über `ShareService::probe_backend_for_target`; Muster für eine Anfrage an ein Gerät: `exec_for_target` | `engine/src/daemon/os/shared/ipc_open_client.rs:43-60`; `engine/src/share/core/service.rs:130-153`, `:169-177` |
| B1-16 | Schreibwege der Setups (vollständig, Suchbefehl `rg -n "syncjobs::upsert\|syncjobs::remove\(\|syncjobs::save_managed\|syncjobs::remove_managed" native/crates native/src --type rust`, ohne Testdateien): Desktop `gui/src/app/core/menus_sync_jobs.rs:229`, `:239`, `job_editor_ui.rs:97`, `vault_sync_editor_ui.rs:83`; CLI `cli/src/cli/sync_jobs.rs:162`, `:241`, `cli/src/cli/vault/sync.rs:228`; Android `mobile/src/mobile/os/shared/domains/sync_jobs.rs:170`, `:189`, `:217`, `vault_keys.rs:362`; Project Sync `engine/src/project/os/shared/jobs.rs:141`, `:146`, `:158`, `cleanup_setups.rs:78` | – |
| B1-17 | Project Sync: verwaltete Setups `prj-…` nur auf dem Hauptgerät, Seite B = Share-Ort des Mitglieds; das Projekt schreibt sie bei jeder Änderung neu und behält `enabled` und `last_run` | `engine/src/project/os/shared/jobs.rs:20-25`, `:77`, `:130-158` |
| B1-18 | Seitengebundene Einstellungen: `Direction::{AtoB,BtoA,Both}`, `ConflictMode::{SourceWins,DestWins}`; übrige Felder seitenneutral | `transfer/src/bisync/core/types.rs:51-55`, `:83-97`, `:156-160`, `:273-280` |
| B1-19 | Setup-Text: `persistence_codec::serialize_kv`, `parse_kv_checked` | `transfer/src/syncjobs/os/shared/persistence_codec.rs:14`, `:147` |
| B1-20 | Eigene Geräte-ID und Kontakte: `ShareIdentity::load_or_create`, `ShareProfiles::load_checked` | `engine/src/project/os/shared/share_keys.rs:33-50` |
| B1-21 | Oberflächen der Sync-Setups: CLI `se sync list/show/add/edit/remove/enable/disable/log/compare` (kein `run`), Desktop Fenster „Sync-Setups“ und Editor, Android Seite „Sync“ (`JobCards.kt`, `JobEditorScreen.kt`), Bridge `sync.*`, MCP über das Werkzeug `se` | `cli/src/cli/sync_jobs.rs:49-72`, `:130-170`; `docs/oberflaechen/einstellungen.md:62-90`, `:140-150` |
| B1-22 | Dateigrößen über der 500-Zeilen-Grenze bzw. knapp darunter: `storage/src/vfs/core/extensions.rs` 503, `engine/src/daemon/os/shared/ipc_host.rs` 499, `engine/src/share/core/service.rs` 496, `server_fs.rs` 492 | `wc -l` am 2026-12-12 |

### B2 Wiederverwendung

- Share-Sitzung, Rechteprüfung, Ströme und Lebenszeichen (B1-10, B1-12) tragen die neuen Anfragen.
- `ShareService`-Muster `exec_for_target` (B1-15) für Anfragen des Hintergrunddienstes an ein Gerät.
- `persistence_codec` (B1-19) für die Einstellungen im Gegenstück.
- `job_triggers`/`enqueue_job` (B1-14) für angeforderte Läufe.

### B3 Lücken (neue Arbeit)

- L1 Kein Datensatz des Setups auf dem Gegengerät (V1, V2, V4).
- L2 Kein Weg vom Gegengerät zum führenden Gerät für Bedienung (V4 „verwaltbar“).
- L3 Keine Regel, die zwei Setups desselben Ordnerpaars auf beiden Geräten auseinanderhält (V6).
- L4 Oberflächen zeigen nur eigene Setups.
- L5 CLI kann einen Lauf nicht anfordern (für die Bedienung eines Gegenstücks nötig).

## C Entscheidungen

### C1 Wer führt (V6 „einer muss das management von triggern usw übernehmen“)

Entscheidung: Das Gerät, auf dem das Setup gespeichert ist (`sync/jobs/<id>.conf`), ist **Koordinator**. Es allein wertet Intervall, Kalender, „Bei Start“, „Bei Anschluss“ und Echtzeit aus und führt den Lauf aus. Jedes andere Gerät, das eine Seite des Setups über `share://direct/…` oder `share://room/…` bezeichnet, hält ein **Gegenstück**.
Gründe: Der Bestand führt jeden Lauf aus einer Engine heraus, die beide Seiten vergleicht (Pairlock, Baseline, Versionen liegen beim Koordinator); ein Wechsel des Ausführenden würde Baseline und Versionen trennen. Der Koordinator erreicht das Gegengerät immer (B1-11).
Verworfen: (a) Beide Geräte führen eigene Setups wie Syncthing (jedes Gerät mit eigener Ordnerkonfiguration, `autoAcceptFolders`, Quelle: docs.syncthing.net/users/config.html, abgerufen 2026-12-12) – verlangt einen zweiten Abgleichsmechanismus ohne gemeinsame Baseline und widerspricht V6 „einer muss … übernehmen“. (b) Koordinator per Wahl (kleinste Geräte-ID) – trennt Lauf von gespeicherten Versionen und Baseline des anlegenden Geräts.

### C2 Gemeinsame Ausführung und lokale Arbeit (V3, V5, V6 „jeder mit seiner aktiven rolle“)

Rollen im Lauf (Bestand, unverändert): Der Koordinator plant und kopiert; der Host des Gegengeräts listet, rechnet Hashes (B1-6), beobachtet seinen Ordner mit dem eigenen Wächter und meldet Änderungen per Push (B1-4), prüft jede Schreibanfrage gegen seine Freigaben und führt sie auf seinem Datenträger aus.
Lokale Auslöser: Echtzeit-Änderungen auf dem Gegengerät erkennt dessen eigener Wächter; der Koordinator stößt den Lauf an (B1-3, B1-4). Neu: Ein Gegenstück kann zusätzlich einen Lauf anfordern (Befehl `run`, C4).
Verworfen: ein zweiter Wächter im Hintergrunddienst des Gegengeräts, der dem Koordinator Änderungen meldet – doppelt zu B1-4, gleiche Latenz, zusätzlicher dauerhafter Strom ohne neue Erkennung. Begründung für den Nutzer im Bericht: V3 trifft für Share-Seiten im Bestand nicht zu, solange der Host `watch_v1` bietet (ab der Version, die `watch_v1` einführte); nur ohne Änderungssignal fragt der Koordinator ab (B1-5).

Echtzeit-Abfrage bei fehlendem Änderungssignal: unverändert (Grenze im Bericht; ein Host, der den Ort nicht beobachten kann, etwa ein über Android-Dokumentanbieter freigegebener Ort, bleibt Abfrage).

### C3 Gegenstück: Inhalt und Ablage

- Ablage auf dem Gegengerät: `<sync-daten>/partner-setups/<k>/<job-id>.json` mit `<k>` = 16 Hex-Zeichen von SHA-256(Geräte-ID des Koordinators). Ein eigenes Verzeichnis außerhalb von `sync/jobs/`: `syncjobs::load_report` liest es nie, der Hintergrunddienst des Gegengeräts führt ein Gegenstück daher nie aus (strukturelle Sicherung gegen V6 „gegeneinander kämpfen“).
- Inhalt `PartnerRecord`: Koordinator (Geräte-ID, Bezeichnung aus der eigenen Beziehung des Gegengeräts), Beziehung (`direct` mit Grant-Geräte-ID oder `room` mit Raum-ID), `job_id`, `seq`, `received_ms`, eigene Seite (`a` oder `b` in Koordinatorsicht), eigener Freigabeort (`/<freigabe>/<pfad>`), eigener aufgelöster Ort (Anzeige, aus `storage_roots::resolve`), Anzeige der anderen Seite, Gerät der anderen Seite (Koordinator oder drittes Share-Gerät), aufgelöster Ort der anderen Seite (falls bekannt), Einstellungen als `serialize_kv`-Text mit ersetzten Seiten und leeren Befehlen, `has_commands`, Status (`enabled`, `last_run`, letzter Lauf: Zeit, Fehlerzahl, Konflikte, Notiz; `running`; `blocked`), `project` (Projektname bei `prj-`-Setups), `may_widen` (darf das Gegengerät Schreibwirkung auf den Koordinator erweitern, C5).
- Anzeige der anderen Seite: lokaler Pfad des Koordinators; ein entfernter Ort ohne Benutzername, Passwort und Port (`scheme://host/pfad`); ein Share-Ort eines dritten Geräts als „<Gerätename>: /<freigabe>/<pfad>“.
- Grenzen: Datensatz höchstens 2 MiB, je Koordinator höchstens 512 Gegenstücke und zusammen höchstens 64 MiB. Herleitung: `ignore`, `keep` und `fixed` gehen vollständig mit; ein Project-Sync-Setup trägt bis zu 1000 Regeln je 1024 Byte (`project/core/rules.rs:89-91`) in `keep` und die Ausschlüsse zusätzlich in `ignore`, zusammen höchstens etwa 2 × 1000 × 1024 Byte ≈ 2 MiB. Prüfung P-03.
- Invertierung (V6 „auf der anderen seite invertiert“): Sicht des Gegengeräts = eigene Seite als A. Liegt die eigene Seite in Koordinatorsicht auf B: Seiten tauschen, `AtoB`↔`BtoA`, `SourceWins`↔`DestWins`; alle übrigen Felder unverändert (B1-18). Die Funktion ist eine Involution (P-01).

### C4 Kanal Koordinator ↔ Gegengerät

Entscheidung: Der Koordinator spricht das Gegengerät über dessen Share-Host an (B1-11). Zwei neue Anfragen, Fähigkeitsflag `partner_setup_v1` in `FsHostFeatures`:

1. `FsRequest::PartnerUpdate(FsPartnerUpdate)` (kurz): `path` (Freigabeort der Seite, die das Gegengerät bezeichnet), `job_id`, `seq`, `record: Option<PartnerRecordWire>` (`None` = Setup entfernt oder Seite zeigt nicht mehr hierher), `results: Vec<PartnerResultWire>` (Ergebnisse ausgeführter Befehle). Antwort `FsResponse::PartnerUpdate { resolved: Option<String>, commands: Vec<PartnerCommandWire> }`: aufgelöster Ort der Seite auf dem Gegengerät und alle noch offenen Befehle.
2. `FsRequest::PartnerWatch(FsPartnerWatch { path, job_id })` (lang, wie `WatchExport`): Der Host schickt `FsResponse::Partner { event }` mit `Ready`, `Alive` und `Commands(Vec<PartnerCommandWire>)`, sobald im Ausgang des Gegenstücks ein Befehl liegt.

Befehle `PartnerCommandWire { request_id (16 Hex), action, issued_ms }` mit `action` ∈ `Run`, `SetEnabled { enabled }`, `Edit { settings }` (Koordinatorsicht, `serialize_kv`-Text), `Delete`. Ergebnis `PartnerResultWire { request_id, ok, message }`.

Wirkung „Effekt“ der Anfragen: `Read` (sie schreiben keine Datei der Freigabe; der Host schreibt nur in seine App-Daten). Rechteprüfung: Lesezugriff des Principals auf `path` (`FsAccess::check_read`) wie `WatchExport`.

Zustellung: mindestens einmal. Der Ausgang des Gegengeräts behält einen Befehl, bis ein Ergebnis mit seiner `request_id` eintrifft; der Koordinator merkt sich je Setup die letzten 64 ausgeführten `request_id` und führt keinen doppelt aus (P-05).

Verworfen: (a) Gegengerät → Koordinator über eine eigene Sitzung – nicht immer erlaubt (B1-9, B1-10). (b) Signalserver als Bote – der Server ist nur Router für Auffindbarkeit (ARCHITEKTUR „Kernprinzip“), kein Nachrichtenkanal für Inhalte. (c) Dateien in `.se-project`-Art im freigegebenen Ordner – verlangt Schreibrecht des Koordinators in den Ordner des Gegengeräts, das bei Richtung Gegengerät → Koordinator fehlen kann, und legt Verwaltungsdaten in Nutzerordner. (d) Nur kurze Anfragen mit Abfrage alle N Sekunden – wäre genau die Abfrage, die V3 ablehnt.

Ältere Gegenstellen ohne `partner_setup_v1`: der Koordinator schickt nichts und zeigt am eigenen Setup „Gegenstück nicht möglich: <Gerät> hat eine Version ohne Gegenstücke“.

### C5 Bedienung vom Gegengerät (V4 „verwaltbar“) und Sicherheit

| Befehl | Wirkung beim Koordinator | Erlaubt |
|---|---|---|
| `Run` | Lauf mit Ursache `Manual` über die Laufanforderung (C7) | immer; bei ausgeschaltetem Hintergrund-Sync Ergebnis „Hintergrund-Sync auf <Gerät> ausgeschaltet – Lauf nicht gestartet“ |
| `SetEnabled` | `enabled` setzen, `syncjobs::upsert` bzw. `save_managed` | immer (auch Projekt-Setups: das Projekt behält `enabled`, B1-17) |
| `Edit` | erlaubte Felder übernehmen, `upsert` | nicht bei `prj-`-Setups („Setup gehört zu Projekt <Name> – am Hauptgerät über `se project` ändern“); Regel R-SEC unten |
| `Delete` | `syncjobs::remove` (Zustand und Versionen bleiben wie bei `se sync remove`) | nicht bei `prj-`-Setups (gleicher Text); sonst immer (gleiche Macht wie das Entziehen der Freigabe) |

R-SEC (Feldregel für `Edit`): Übernommen werden nur `name`, Auslöser- und Zeitfelder (`trigger`, `interval_min`, `cal_*`, `rt_*`, `verify_interval_secs`, `verify_target_secs`, `active_from_min`, `active_to_min`, `catch_up`), Filter (`ignore`, `include_hidden`, `filter_*`), `conflict`, `direction`, `delete_policy`, `move_files`, `compare`, `modify_window_sec`, Versionierung (`versioning_scheme`, `retain_days`, `retain_count`, `use_recycle_bin`), Löschgrenzen (`max_delete*`), Bandbreite und Zuverlässigkeit (`bwlimit_kbps`, `max_transfers`, `atomic_copy`, `verify`, `retries`, `retry_delay_secs`). Jedes andere Feld muss dem aktuellen Wert gleichen, sonst Ablehnung mit Feldnamen („<Feld> nur auf <Gerät> änderbar“): Seiten, `run_before`, `run_after`, `run_cleanup`, `versions_location`, `cross_mounts`, `connect_match`, Tresor- und Projektfelder, `config_version`, `last_run`.
Zusätzlich: Schreibt das Setup vor der Änderung nicht in die Seite des Koordinators (Richtung von dort weg) und danach schon (`Both` oder Richtung zum Koordinator), lehnt der Koordinator ab, außer er gibt dem Gegengerät Schreibrecht (Direct: `DirectGrant.write` des Geräts; Raum: `members_may_write`). Ablehnungstext: „Richtung zu <Gerät> nur mit Schreibrecht dieses Geräts auf <Gerät> änderbar“. `may_widen` im Gegenstück zeigt den Oberflächen vorab, ob das gilt.
Gründe: Ohne die Regel könnte ein Gerät, dem der Koordinator nur Lesen (oder nichts) erlaubt, durch Umdrehen der Richtung Dateien des Koordinators überschreiben oder löschen. Befehle aus Setups würden auf dem Koordinator ausgeführt.

### C6 Keine zwei Setups für dasselbe Ordnerpaar (V6)

Paarkennung eines Setups: ungeordnetes Paar {(Geräte-ID, Ort)} beider Seiten. Lokale Seite: (eigene Geräte-ID, absoluter Pfad wie gespeichert). Share-Seite: (Geräte-ID des Ziels, vom Gegengerät gemeldeter aufgelöster Ort aus `PartnerUpdate.resolved`). Ein Gegenstück liefert beide Hälften selbst (aufgelöster eigener Ort, gemeldeter Ort des Koordinators).
Regel: Haben ein eigenes Setup und ein Gegenstück (oder zwei eigene Setups über Gegenstücke hinweg) dieselbe Paarkennung, gilt das mit dem kleineren Paar (Koordinator-Geräte-ID, Job-ID) in Bytefolge; das andere **ruht** auf seinem Koordinator: kein Lauf, keine Beobachtung, Anzeige „Ruht: dasselbe Ordnerpaar führt <Gerät> („<Name>“)“. Beide Geräte rechnen mit denselben Werten und kommen zum selben Ergebnis (P-06). Ruhen ist kein Löschen; der Nutzer löscht eines der beiden.
Verworfen: automatisches Löschen oder Zusammenführen (geschützter Bereich „löschst/überschreibst nichts ohne ausdrückliche Vorgabe“); Erkennung überlappender (verschachtelter) Paare – Ketten wie A:/p ↔ B:/q und B:/q ↔ C:/r sind im Bestand erlaubt; nur exakt gleiche Paare arbeiten gegeneinander.

### C7 Laufanforderung (für `Run` und `se sync run`)

`<sync-daten>/run-requests/<job-id>.req` (Inhalt: Anforderer, Zeit). Der Hintergrunddienst liest das Verzeichnis in jedem Takt, entfernt die Datei und reiht den Job mit Ursache `Manual` ein, wenn Hintergrund-Sync an ist und Änderungen erlaubt sind (`run_loop.rs:146-153`). Neu in der CLI: `se sync run <setup>` schreibt die Anforderung für ein eigenes Setup bzw. einen Befehl `Run` für ein Gegenstück.

### C8 Project Sync (V1)

Die verwalteten Setups `prj-…` des Hauptgeräts haben Seite B auf dem Mitglied (B1-17) und erzeugen damit Gegenstücke auf jedem Mitglied. Das Mitglied sieht sie in seiner Sync-Liste und in `project status` (Abschnitt „Setups des Hauptgeräts“), kann sie ausführen und pausieren; Bearbeiten und Löschen lehnt das Hauptgerät ab (C5). Das Projekt selbst ist auf dem Mitglied schon nach `join` sichtbar (`project/os/shared/members_join.rs:82`); diesen Weg ändert der Plan nicht.
Eigene Lesart (Annahme): V1 meint die Syncs des Projekts, nicht ein Erscheinen des Projekts auf einem Gerät, das ihm nicht beigetreten ist; ein Beitritt braucht den Ordner des Mitglieds, den nur das Mitglied wählt.

### C9 Oberflächen (V4, „Alle Oberflächen, in jedem Schritt“)

| Fähigkeit | CLI/MCP | Desktop | Android (Bridge + Compose) |
|---|---|---|---|
| Gegenstücke sehen (Richtung aus eigener Sicht, „geführt von <Gerät>“, eigener Ordner, andere Seite, Status, offene Befehle) | `se sync list` (Abschnitt „Von anderen Geräten geführt“), `se sync show <sel>`, `--json` | Fenster „Sync-Setups“: Abschnitt „Von anderen Geräten geführt“ | Seite „Sync“: Abschnitt mit Karten; `sync.partners` |
| Lauf anfordern | `se sync run <sel>` | Schaltfläche „Jetzt ausführen“ | Karte „Ausführen“; `sync.partnerCommand {action:"run"}` |
| Pausieren/Fortsetzen | `se sync enable/disable <sel>` | Schalter | Schalter; `sync.partnerCommand {action:"enable"/"disable"}` |
| Bearbeiten | `se sync edit <sel> …` (gleiche Optionen) | Editor im Gegenstück-Modus (nicht änderbare Felder mit Grund gesperrt) | Editor im Gegenstück-Modus; `sync.partnerCommand {action:"edit", job}` |
| Löschen (auf dem Koordinator) | `se sync remove <sel>` | „Löschen…“ mit Rückfrage „Setup auf <Gerät> löschen“ | „Löschen“; `sync.partnerCommand {action:"delete"}` |
| Gegenstück nur hier entfernen (Koordinator nicht mehr bekannt) | `se sync remove <sel> --local` | „Hier entfernen“ (nur sichtbar, wenn der Koordinator keine Beziehung mehr hat) | dito; `sync.partnerForget` |
| Stand des Gegenstücks am eigenen Setup | `se sync show` (Zeile „Gegenstück auf <Gerät>: <Ort> · zuletzt <Zeit>“ bzw. Fehler) | Zeile im Setup-Eintrag | Zeile auf der Karte |
| Ruhendes Setup (C6) | `list`/`show` „Ruht: …“ | Eintrag mit Hinweis | Karte mit Hinweis |

Selektor für Gegenstücke: `@<gerät>/<job-id>`, Name oder eindeutiger Anfang wie bei eigenen Setups (`cli/src/cli/sync_jobs.rs:316-355`); bei Mehrdeutigkeit zwischen eigenem Setup und Gegenstück Fundliste.

## D Arbeitsplan

### D1 Verträge

```rust
// engine/src/partner/core/types.rs
pub struct PartnerRecord { pub coordinator: DeviceRef, pub relation: Relation, pub job_id: String,
  pub seq: u64, pub received_ms: i64, pub own_side: Side, pub own_place: String,
  pub own_resolved: Option<String>, pub other: OtherSide, pub settings: String,
  pub has_commands: bool, pub status: PartnerStatus, pub project: Option<String>, pub may_widen: bool }
pub struct DeviceRef { pub device_id: String, pub label: String }
pub enum Relation { Direct, Room { room_id: String } }
pub enum Side { A, B }
pub struct OtherSide { pub display: String, pub device_id: Option<String>, pub resolved: Option<String> }
pub struct PartnerStatus { pub enabled: bool, pub last_run: i64, pub running: bool, pub blocked: Option<String>,
  pub last_when: i64, pub last_errors: u64, pub last_conflicts: u64, pub last_note: String }
pub enum PartnerAction { Run, SetEnabled { enabled: bool }, Edit { settings: String }, Delete }
pub struct PartnerCommand { pub request_id: String, pub action: PartnerAction, pub issued_ms: i64 }
pub struct PartnerResult { pub request_id: String, pub ok: bool, pub message: String }
pub fn invert(job: &SyncJob) -> SyncJob;                        // C3
pub fn check_edit(current: &SyncJob, wanted: &SyncJob, coordinator_side: Side, may_widen: bool)
  -> Result<SyncJob, String>;                                    // C5 R-SEC
pub fn pair_key(a: (&str, &str), b: (&str, &str)) -> PairKey;    // C6
pub fn winner<'a>(x: (&'a str, &'a str), y: (&'a str, &'a str)) -> (&'a str, &'a str);
```

Drahtformen in `engine/src/share/core/fs_request_partner.rs` (neu): `FsPartnerUpdate`, `FsPartnerWatch`, `PartnerRecordWire`, `PartnerCommandWire`, `PartnerResultWire`, `PartnerEvent`; Felder additiv mit `serde(default)`.

### D2 Meilensteine

| M | Ergebnis | Dateien | Abhängig | Benannte Prüfungen |
|---|---|---|---|---|
| M1 | Kern: Typen, Invertierung, Feldregel, Anzeige ohne Zugangsdaten, Paarkennung und Gewinner | neu `engine/src/partner/mod.rs`, `partner/core/{types,invert,edit_rule,display,pair}.rs`; `engine/src/lib.rs` (Modul) | – | P-01, P-02, P-04, P-06 |
| M2 | Ablage auf dem Gegengerät: Datensätze je Koordinator, Grenzen, Ausgang und Ergebnisse, Laufanforderungen | neu `partner/os/shared/{store,outbox,run_requests}.rs` | M1 | P-03, P-05 |
| M3 | Share-Draht und Host: Flag `partner_setup_v1`, `PartnerUpdate`, `PartnerWatch`, Einordnung in Effekt, Politik, Annahme, Protokollnamen; Host-Behandlung (Rechte, Auflösung, Speichern, Ausgang ausliefern); Client-Aufrufe am `PeerBackend`; `ShareService::partner_update_for_target`, `partner_watch_for_target` | neu `share/core/{fs_request_partner,peer_partner,service_partner}.rs`, `share/os/shared/host_partner.rs`; je eine Zeile in `fs_request.rs`, `fs_response.rs`, `wire_capabilities.rs`, `host_requests.rs`, `server_fs.rs`, `peer_request_policy.rs`, `server_admission.rs`, `peer_fs_logging.rs` | M1, M2 | P-07, P-09, P-10 |
| M4 | Koordinator im Hintergrunddienst: Verbindung je (Setup, Share-Seite), Ankündigen bei Änderung, Grabsteine für entfernte Seiten, Befehle anwenden (C5), Laufanforderungen einreihen (C7), Ruhen (C6), Stand je Setup `<sync-daten>/partner-links/<job>.json` | neu `daemon/os/shared/{partner_link,partner_apply,partner_hold}.rs`; `run_loop.rs` (Aufrufe, je höchstens 4 Zeilen) | M3 | P-11, P-12, P-13, P-14 |
| M5 | Project Sync: Projektname im Gegenstück, Ablehnung von Bearbeiten/Löschen, `project status` auf dem Mitglied nennt die Setups des Hauptgeräts | `daemon/os/shared/partner_apply.rs`, `project/os/shared/service.rs` (Status-Abschnitt) | M4 | P-15 |
| M6 | CLI/MCP: Abschnitt und Selektor in `se sync list/show`, Befehle `run`, `enable`, `disable`, `edit`, `remove [--local]` für Gegenstücke, Zeile „Gegenstück auf …“, „Ruht …“; MCP-Katalog nennt `se sync run` | neu `cli/src/cli/sync_partners.rs`; `cli/src/cli/sync_jobs.rs` (Verzweigung); `cli/src/cli/mcp/catalog.rs` | M4 | P-16 |
| M7 | Desktop: Abschnitt im Fenster „Sync-Setups“, Editor im Gegenstück-Modus, Rückfrage beim Löschen, Stand am eigenen Setup | neu `gui/src/app/core/sync_partners_ui.rs`; `menus_sync_jobs.rs`, `job_editor_ui.rs` (Verzweigung) | M4 | P-17 (Logik-Test der Anzeige-/Befehlsabbildung) |
| M8 | Android: Bridge `sync.partners`, `sync.partnerCommand`, `sync.partnerForget`; Kotlin `SyncApi`, Abschnitt auf `SyncScreen`, Editor-Modus | neu `mobile/src/mobile/os/shared/domains/sync_partners.rs`; `domains/mod.rs`; `android/.../api/SyncApi.kt`, `ui/sync/{SyncScreen,JobCards,JobEditorScreen,SyncViewModel}.kt` | M4 | P-18 |
| M9 | Doku: neues Teildokument `docs/oberflaechen/sync-gegenstuecke.md` (alle Zeilen mit `Datei:Zeile`), `INDEX.md`, `einstellungen.md` (Verweis), `project-sync.md` (C8), `ARCHITEKTUR.md` (Datenweg), `README.md` und `docs/SYNC_FEATURES.md` (Bedienung), `docs/tests/register.tsv` | Doku | M1–M8 | `python3 native/test-register.py` |
| M10 | Eine Task-Suite `native/test-partner-setups-task.py` + `.github/workflows/partner-setups-task.yml` (Muster `project-sync-task`), ein Lauf, Behebung, ein Release über `release.yml` | Suite | M1–M9 | Suite grün; Release mit 28 Dateien, `version.txt` |

### D3 Benannte Prüfungen

| ID | Test | Erwartung |
|---|---|---|
| P-01 | `partner_task_invert_is_an_involution` | `invert(invert(j)) == j` für alle `Direction`/`ConflictMode`; Seiten getauscht, `AtoB`↔`BtoA`, `SourceWins`↔`DestWins`, übrige Felder gleich |
| P-02 | `partner_task_edit_rule` | erlaubte Felder übernommen; Seite, Befehle, `versions_location`, `cross_mounts`, `connect_match` geändert → Ablehnung mit Feldname; Richtung zum Koordinator ohne `may_widen` → Ablehnung, mit → übernommen; Richtung, die schon schrieb, bleibt änderbar |
| P-03 | `partner_task_store_keys_records_by_coordinator` | Datensatz unter dem Hash der Principal-Geräte-ID; zweiter Koordinator kann ihn nicht überschreiben; Grenzen (2 MiB, 512 Datensätze, 64 MiB) lehnen ab; `None` entfernt Datensatz, Ausgang, Ergebnisse; ältere `seq` ignoriert |
| P-04 | `partner_task_record_strips_commands_and_credentials` | Einstellungen ohne Befehlstexte, `has_commands` gesetzt; `sftp://user:pw@host:22/p` → `sftp://host/p`; Share-Ort eines dritten Geräts mit Gerätenamen |
| P-05 | `partner_task_outbox_delivers_at_least_once_and_coordinator_dedups` | Befehl bleibt bis Ergebnis; doppelte Zustellung führt einmal aus; höchstens 32 offene Befehle je Gegenstück |
| P-06 | `partner_task_duplicate_pair_same_winner_on_both_devices` | gleiche Paarkennung, Gewinner unabhängig von der Reihenfolge der Eingabe und vom rechnenden Gerät; verschiedene Orte → kein Ruhen |
| P-07 | `partner_task_wire_roundtrip_and_feature` | `FsPartnerUpdate`/`FsPartnerWatch`/Antworten JSON hin und zurück; `partner_setup_v1` in `FsHostFeatures::host()` und `names()`; unbekannte Felder älterer/neuerer Fassung ohne Fehler |
| P-08 | `partner_task_share_side_realtime_is_push` | eine Share-Seite mit `watch_v1` meldet `ChangeSignalMode::Push`, ohne `watch_v1` `None` (belegt C2) |
| P-09 | `partner_task_host_refuses_path_outside_access` | Principal ohne Lesezugriff auf `path` → Ablehnung, nichts gespeichert |
| P-10 | `partner_task_host_update_returns_resolved_and_queued_commands` | Antwort nennt den aufgelösten Ort und alle offenen Befehle; `PartnerWatch` schickt `Ready`, dann `Commands`, sobald ein Befehl eingereiht wird |
| P-11 | `partner_task_link_announces_changes_and_tombstones` | Änderung von Einstellungen oder Status → neues `PartnerUpdate` mit größerer `seq`; entferntes Setup oder geänderte Seite → `record: None` an das alte Gerät, Grabstein danach entfernt |
| P-12 | `partner_task_commands_apply_run_enable_edit_delete` | `Run` → Laufanforderung; `SetEnabled` → `enabled` gespeichert; `Edit` nach R-SEC; `Delete` → Setup entfernt, Zustand bleibt; Ergebnis je `request_id` |
| P-13 | `partner_task_held_duplicate_does_not_run` | ruhendes Setup wird nicht eingereiht und nicht beobachtet; Text „Ruht: …“ |
| P-14 | `partner_task_run_request_enqueues_manual` | `run-requests/<id>.req` → Einreihung mit `Manual`, Datei entfernt; bei ausgeschaltetem Sync bleibt sie liegen und das Ergebnis nennt den Grund |
| P-15 | `partner_task_project_setup_refuses_edit_and_delete` | `prj-`-Setup: `Run`/`SetEnabled` ausgeführt, `Edit`/`Delete` abgelehnt mit Projekttext |
| P-16 | `partner_task_cli_partner_commands` | Parser und Ausgabe für `list`, `show`, `run`, `enable`, `disable`, `edit`, `remove --local`; Selektor `@gerät/id` |
| P-17 | `partner_task_desktop_partner_rows` | Zeilenmodell: invertierte Richtung, Koordinator, offene Befehle, gesperrte Felder mit Grund |
| P-18 | `partner_task_bridge_partner_json` | `sync.partners`-JSON-Felder und `sync.partnerCommand`-Eingaben inklusive Fehlern |

### D4 Zerstörungsfreiheits-Matrix

| Teilsystem | Erhaltene Eigenschaft | Gefährdung | Schutz | Prüfung |
|---|---|---|---|---|
| Gespeicherte Setups (`sync/jobs/*.conf`) | Format und Bedeutung unverändert | Gegenstücke im selben Verzeichnis würden geladen und ausgeführt | eigenes Verzeichnis `partner-setups/` (C3) | P-03, P-13 |
| Laufplanung | jeder bisherige Auslöser läuft wie zuvor | Ruhen trifft ein Setup ohne Duplikat | Ruhen nur bei exakt gleicher Paarkennung mit beiden Hälften aufgelöst | P-06, P-13 |
| Share-Protokoll | ältere Gegenstellen unberührt | neue Anfrage an alten Host | Flag `partner_setup_v1`, sonst keine Anfrage | P-07 |
| Share-Rechte | Host prüft jeden Zugriff | Gegenstück-Anfrage ohne Rechte | `check_read` auf `path`, Speicher je Principal, Grenzen | P-09, P-03 |
| Daten des Koordinators | Gegengerät erhält keine neue Schreibwirkung | `Edit` dreht Richtung | R-SEC (C5) | P-02, P-12 |
| Befehle und Zugangsdaten | verlassen das Gerät nicht | Einstellungen enthalten Befehle, Orte Benutzernamen | Bereinigung (C3) | P-04 |
| Project Sync | verwaltete Setups unverändert vom Projekt geschrieben | `Edit`/`Delete` vom Mitglied | Ablehnung (C5) | P-15 |
| Echtzeit | Push-Weg unverändert | – (keine Änderung) | – | P-08 |
| Android-Hintergrund | keine neue Dauerverbindung im periodischen Modus | `PartnerWatch` hält den Prozess | Verbindungen nur solange der Hintergrunddienst läuft; kein eigener Wecker | Suite-Prüfung der Taktpfade (P-11 ohne Dienst) |
| Oberflächen | bestehende Listen, Editoren, Befehle unverändert | Selektor trifft ein Gegenstück statt eines eigenen Setups | eigener Abschnitt, Fundliste bei Mehrdeutigkeit | P-16 |

Plattform: Rust-Teile plattformneutral unter `os/shared`; keine neuen Betriebssystemaufrufe. Rückwärtskompatibilität Draht: additive Felder, neues Flag; IPC: keine Änderung; Ablage: neue Verzeichnisse.

### D5 Oberflächen-Abgleich

Gegen `docs/oberflaechen/einstellungen.md:62-90`, `:140-150` (Sync-Setups) und `docs/oberflaechen/project-sync.md` §5: jede Zeile in C9 bekommt im neuen Teildokument ihren Beleg je Oberfläche; Lücken: keine geplant. „Bei Anschluss“ bleibt wie im Bestand auf Desktop/CLI beschränkt (`einstellungen.md:31`).

### D6 Grenzen dieses Plans

- G1 Echtzeit ohne Änderungssignal am Host bleibt Abfrage (C2).
- G2 Pfade eines Setups ändert nur der Koordinator (C5); das Gegengerät sieht den Grund im Editor.
- G3 Ein Gegenstück entsteht erst, wenn der Hintergrunddienst des Koordinators läuft und das Gegengerät erreicht; ohne Dienst bleibt die Ankündigung bis zum nächsten Start liegen.
- G4 Befehle eines Gegengeräts wirken erst, wenn der Koordinator erreichbar ist; die Oberfläche zeigt „wartet auf <Gerät>“.
- G5 Kein Praxistest auf Geräten in diesem Stapel (AGENTS.md: kein Release-Hindernis).
