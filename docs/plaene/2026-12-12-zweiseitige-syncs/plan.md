# Plan: zweiseitige Syncs (Gegenstücke)

Stand: 2026-12-12, Fassung 3 (nach Tor 1 Runde 2, Protokoll [`vier-augen-plan-review.md`](vier-augen-plan-review.md); Abarbeitung beider Runden in Abschnitt E; die nach Runde 2 offenen Befunde schließt der Autor, Tor 2 prüft ihre Tests). Auftrag wörtlich: [`auftrag.md`](auftrag.md). Fortschritt: [`fortschritt.md`](fortschritt.md).
Zeilennummern gelten für Commit `930634ca` (bis `1263e5cb` keine Codeänderung). Pfade relativ zu `native/crates/`, sofern nicht anders genannt.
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
- Sicherheit: kein Gerät erhält durch ein Gegenstück mehr Schreib- oder Lesewirkung auf einen Ort, als ihm die Freigaben des Geräts dieses Orts schon geben (C5); keine Befehle (`run_before`, `run_after`, `run_cleanup`), keine Zugangsdaten und keine physischen Pfade verlassen das Gerät (C3: nur Digest und Ordnername).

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
| B1-23 | „Bei Start“: der Dienst vergleicht die Sitzungsmarke des eigenen Geräts mit der gespeicherten und setzt für jedes Setup mit `OnStartup` einen ausstehenden Auslöser `PendingKind::Startup`; „Bei Anschluss“: neue Datenträger des eigenen Geräts, nur für lokale Seiten auf diesem Datenträger (`matches`), gebunden an die Datenträgerkennung; vor dem Lauf prüft `still_present` den Datenträger am Koordinator | `engine/src/daemon/os/shared/boot_marker.rs:9`, `:22-49`; `connect_triggers.rs:19-80`, `:95-119`; `run_loop.rs:176-179`; `job.rs:162-180`; `due.rs:96-101` |
| B1-24 | Laufursachen `RunCause::{Manual, Interval, Calendar, Change, Poll, Verify, Startup, Connect, Retry, …}`; ausstehende Auslöser `PendingKind::{Change, Connect, Startup, Verify, Confirmed, Other}`; `Manual` hat im Dienst keine Sonderbehandlung | `transfer/src/syncjobs/os/shared/job_state.rs:247-262`, `:329-343`; Suche `rg -n "RunCause::Manual" native/crates --type rust` (3 Treffer außerhalb von Tests, keiner im Dienst) |
| B1-25 | Android im periodischen Modus: `may_schedule` = `sync_enabled && permit_mutation && !defer_scheduling`; ohne `may_schedule` reiht der Takt nichts ein | `engine/src/daemon/os/shared/state.rs:172-174`; `run_loop.rs:181-185` |
| B1-26 | Host-Beobachtung scheitert in zwei Fällen: lokaler Ort, dessen nativer Wächter nicht startet oder später `Unavailable` meldet; wiederfreigegebene Verbindung ohne Änderungssignal (`change_signal` = `None`, „kann keine Änderungen melden“); der Host antwortet dann `Unavailable { unsupported }` und der Abonnent fragt aus der Ferne ab | `engine/src/share/os/shared/host_watch.rs:143-146`, `:187-204`, `:228-264`, `:311-329`; `daemon/os/shared/remote_watch.rs:49-60` |
| B1-27 | Der Host-Walk mit Ordnerschlüsseln liefert für einen Ordner, dessen Schlüssel der Aufrufer schon kennt, nur `Key { same }` statt des Teilbaums; er ist innerhalb von `share` als Funktion aufrufbar | `engine/src/share/os/shared/host_hash_walk.rs:302-340`; `host_hash_walk_keys.rs:1-8`; `engine/src/share/core/fs_request_ext.rs:77-102` (`FsHashWalk { keys, known }`) |
| B1-28 | `FsWatch` trägt nur `path`; `change_signal` bekommt bereits ein Abfrageintervall (`poll_interval`) | `engine/src/share/core/fs_request_ext.rs:154-156`; `storage/src/vfs/core/extension_calls.rs:372-383` |
| B1-29 | Wirkung der Felder: `DeletePolicy` `NoDelete` (nie löschen) < `Propagate` < `Mirror` (löscht Fremddateien); `ConflictMode::FileLevel` und `KeepBoth` überschreiben nichts still, alle übrigen schon; `move_files` löscht bei einseitiger Richtung die Quelle; `retain_days`/`retain_count` 0 = unbegrenzt; `max_delete`/`max_delete_pct` 0 = keine Grenze; `versions_location` ist `Auto`/`AppData` (kein Pfad) | `transfer/src/bisync/core/types.rs:83-97`, `:150-160`, `:226-235`, `:273-280`; `transfer/src/bisync/os/shared/version_retention.rs:47-49`; `transfer/src/syncjobs/core/types.rs:126-138`; `transfer/src/bisync/core/plan_decide.rs:88`, `transfer/src/bisync/os/shared/apply_actions.rs:280-296` |
| B1-30 | Schreibrecht einer Beziehung gilt nur zusammen mit einer schreibbaren, für diese Beziehung sichtbaren Freigabe (`may_write && root.access == ReadWrite`; Direct über `visible_to`); Project Sync prüft genau das für Ordner (`containing`, `sees_any`, `writable_in`) | `engine/src/share/core/relation_rights.rs:38-63`; `engine/src/project/os/shared/share_check.rs:296-360`, `:426` |
| B1-31 | Normalisierter Ortsvergleich: `store::resolve_existing` und `platform::fold_case()` | `engine/src/project/os/shared/service.rs:336-345` |
| B1-32 | Sicherheitsstopp: `BlockKind::{MassDelete{side}, DeleteLimit, SideEmpty{side}, ReplicaMissing{side}, …}`, Bestätigen über `syncjobs::confirm_block(id, kind)` (genau einmal) | `transfer/src/syncjobs/os/shared/job_state.rs:199-219`; `job_state_store.rs:275-290`; `mobile/src/mobile/os/shared/domains/sync_jobs.rs:195-210` |
| B1-33 | Wachhalten: `stream_holds` nimmt nur `WatchExport` vom Wachhalten aus | `engine/src/share/core/server_admission.rs:183-201` |
| B1-34 | Tresor-Syncs: Tresor-Jobs in `vault-jobs/` mit Seiten `vault-store://<site>`, allgemeine Setups mit Seite `vault://<SITE>/<pfad>`; ein Tresor-Ort kann auf einem Share-Gerät liegen | `transfer/src/syncjobs/core/vault_job.rs:1-6`; `engine/src/vault/mod.rs:7-10`; `engine/src/vault/core/registry_types.rs:80` |
| B1-35 | Verwaltungsfunktionen eigener Setups (vollständig, Suchbefehl `rg -o '"sync\.[A-Za-z]+"' native/crates/mobile/src/mobile/os/shared/domains/mod.rs`, 23 Treffer): `options`, `jobs`, `validate`, `save`, `delete`, `setEnabled`, `run`, `confirmBlock`, `versions`, `log`, `setLogVerbose`, `restoreVersion`, `mirror`, `conflicts`, `checkConflicts`, `resolve`, `skip`, `finishConflicts`, `mergeRows`, `mergeApply`, `mergeKeepBoth`, `mergeRetry`, `clearHashCache`; dazu Abbrechen eines laufenden Laufs (Android über den Abbruch der Bridge-Operation, Dienst über `job_supervisor.cancel_jobs`) | `mobile/src/mobile/os/shared/domains/mod.rs:198-224`; `engine/src/daemon/os/shared/job_supervisor.rs:269` |
| B1-36 | CLI-Vertrag: `select_job` löst über eigene Setups auf (ID, Name, eindeutiger Anfang); `se sync list --json` gibt ein JSON-Array eigener Setups aus | `cli/src/cli/sync_jobs.rs:182-189`, `:318-357` |
| B1-37 | Setup-Text: fehlende Schlüssel bekommen Standardwerte, ein unbekannter Wert eines bekannten Schlüssels verwirft das ganze Setup | `transfer/src/syncjobs/os/shared/persistence_codec.rs:145-147`, `:326` |

### B2 Wiederverwendung

- Share-Sitzung, Rechteprüfung, Ströme und Lebenszeichen (B1-10, B1-12) tragen die neuen Anfragen.
- `ShareService`-Muster `exec_for_target` (B1-15) für Anfragen des Hintergrunddienstes an ein Gerät.
- `persistence_codec` (B1-19) für die Einstellungen im Gegenstück.
- `job_triggers`/`enqueue_job` (B1-14) für angeforderte Läufe.
- Host-Walk mit Ordnerschlüsseln (B1-27) für die Host-Abfrage ohne Beobachtung.
- Freigabe-Hilfsfunktionen von Project Sync (B1-30) und Ortsnormalisierung (B1-31) für Rechte und Paarkennung.
- `syncjobs::confirm_block` (B1-32) und `job_supervisor.cancel_jobs` (B1-35) für Bestätigen und Abbrechen.

### B3 Lücken (neue Arbeit)

- L1 Kein Datensatz des Setups auf dem Gegengerät (V1, V2, V4).
- L2 Kein Weg vom Gegengerät zum führenden Gerät für Bedienung (V4 „verwaltbar“).
- L3 Keine Regel, die zwei Setups desselben Ordnerpaars auf beiden Geräten auseinanderhält (V6).
- L4 Oberflächen zeigen nur eigene Setups.
- L5 CLI kann einen Lauf nicht anfordern (für die Bedienung eines Gegenstücks nötig).
- L6 Lokale Auslöser „Bei Start“ und „Bei Anschluss“ des Gegengeräts erreichen den Koordinator nicht (B1-23).
- L7 Ein Host ohne Beobachtung lässt den Koordinator aus der Ferne abfragen (B1-26).

## C Entscheidungen

### C1 Wer führt (V6 „einer muss das management von triggern usw übernehmen“)

Entscheidung: Das Gerät, auf dem das Setup gespeichert ist (`sync/jobs/<id>.conf`), ist **Koordinator**. Es allein entscheidet über Läufe und führt sie aus. Ein Auslöser entsteht auf dem Gerät, auf dem sein Ereignis eintritt (Tabelle in C2); ein Auslöser des Gegengeräts erreicht den Koordinator als Laufbefehl. Jedes andere Gerät, das eine Seite des Setups über `share://direct/…` oder `share://room/…` bezeichnet, hält ein **Gegenstück**; Ausnahme Tresor-Seiten (C3).
Gründe: Der Bestand führt jeden Lauf aus einer Engine heraus, die beide Seiten vergleicht (Pairlock, Baseline, Versionen liegen beim Koordinator); ein Wechsel des Ausführenden würde Baseline und Versionen trennen. Der Koordinator erreicht das Gegengerät immer (B1-11).
Verworfen: (a) Beide Geräte führen eigene Setups wie Syncthing (jedes Gerät mit eigener Ordnerkonfiguration, `autoAcceptFolders`, Quelle: docs.syncthing.net/users/config.html, abgerufen 2026-12-12) – verlangt einen zweiten Abgleichsmechanismus ohne gemeinsame Baseline und widerspricht V6 „einer muss … übernehmen“. (b) Koordinator per Wahl (kleinste Geräte-ID) – trennt Lauf von gespeicherten Versionen und Baseline des anlegenden Geräts.

### C2 Gemeinsame Ausführung und lokale Arbeit (V3, V5, V6 „jeder mit seiner aktiven rolle“)

Rollen im Lauf (Bestand, unverändert): Der Koordinator plant und kopiert; der Host des Gegengeräts listet, rechnet Hashes (B1-6), beobachtet seinen Ordner mit dem eigenen Wächter und meldet Änderungen per Push (B1-4), prüft jede Schreibanfrage gegen seine Freigaben und führt sie auf seinem Datenträger aus.

Auslöser je Art und Seite (V6 „außer es sind halt lokale trigger, dann aber auch muss einer den job anstoßen“; Auslöserarten vollständig nach `Trigger::ALL`, `transfer/src/syncjobs/core/types.rs:58-65`):

| Auslöser | Ereignis an der lokalen Seite des Koordinators | Ereignis an einer Share-Seite auf dem Gegengerät | Weg zum Lauf |
|---|---|---|---|
| `Manual` | Bedienung am Koordinator | Bedienung am Gegengerät | Befehl `Run { cause: Manual }` → Laufanforderung (C7) |
| `Interval`, `Calendar` | Uhr des Koordinators | keines: die Uhr des Koordinators gilt für das ganze Setup | Bestand (`due.rs`) |
| `RealTime` | nativer Wächter des Koordinators | Host des Gegengeräts: nativer Wächter, sonst neue Host-Abfrage (unten); beides Push über `watch_v1` | Bestand (`realtime.rs`, `remote_watch.rs`) |
| `OnStartup` | neue Sitzungsmarke des Koordinators (B1-23) | neue Sitzungsmarke des Gegengeräts: dessen Dienst legt für jedes Gegenstück mit `OnStartup` einmal je Sitzung den Befehl `Run { cause: Startup }` in den Ausgang | Laufanforderung mit Ursache `Startup` (C7) |
| `OnConnect` | neuer Datenträger am Koordinator (B1-23) | neuer Datenträger am Gegengerät, auf dem der eigene Ordner des Gegenstücks liegt und der `connect_match` erfüllt (Regel von `connect_triggers::matches`, ausgewertet auf dem Gegengerät mit dessen Datenträgern): Befehl `Run { cause: Connect }` | Laufanforderung mit Ursache `Connect` (C7) |

Die Auswertung auf dem Gegengerät läuft in dessen Hintergrunddienst im Takt (neu `engine/src/partner/os/shared/local_triggers.rs`, ein Aufruf neben `boot_marker::register_startup` und `connections.poll`, `run_loop.rs:176-179`); die Sitzungsmarke für Gegenstücke liegt in `<sync-daten>/partner-startup-marker`, die gesehenen Datenträger im Speicher des Dienstes (wie `Connections`, `connect_triggers.rs:6-18`). Ohne laufenden Hintergrunddienst des Gegengeräts entstehen dort keine Auslöser (wie für eigene Setups). Wiedererreichbarkeit des Gegengeräts allein ist kein Auslöser: keine bestehende Auslöserart bedeutet das.

Host-Abfrage statt Fernabfrage (V3, V5): Kann der Host einen Ort nicht beobachten (B1-26), fragt er ihn selbst ab, sobald der Abonnent ein Abfrageintervall nennt. Neues Feld `FsWatch.poll_secs: Option<u64>` (`serde(default)`, `skip_serializing_if = "Option::is_none"`); `PeerBackend::change_signal` setzt es aus dem Intervall, das es schon erhält (B1-28, heute unbenutzt, `share/core/peer_extensions.rs:229-236`), in ganzen Sekunden, 0 → `None`. Damit `rt_poll_secs = 0` („0 = never poll“) auch auf dem Host keine Abfrage bedeutet, übergibt `remote_watch` für Share-Seiten (`share://`) bei `rt_poll_secs = 0` `Duration::ZERO` statt 300 s (`daemon/os/shared/remote_watch.rs:34`); für alle anderen Backends bleibt es bei 300 s, weil der Agent-Backend die Dauer selbst nutzt (`transfer/src/agent/core/extensions.rs:480-487`; UA-12). Der Host läuft dann je Wurzel alle `max(poll_secs, 30)` Sekunden den Host-Walk mit Ordnerschlüsseln (B1-27; `known` = Schlüssel der vorigen Runde) und meldet jeden Ordner mit geändertem Schlüssel als `Changed { paths }`, mehr als `MAX_NOTICE_PATHS` Ordner als `Overflow`; die erste Runde endet mit `Ready { complete: true }`. Wachgehalten wird nur während einer Runde (wie `working`, `host_watch.rs:165`). Speicher: 16 Byte je Ordner über `analysis_resources::Reservation`; reicht die Reservierung nicht, antwortet der Host wie bisher `Unavailable { unsupported: true }` und der Abonnent fragt aus der Ferne ab. Ältere Hosts ignorieren das unbekannte Feld (serde ohne `deny_unknown_fields`, serde.rs „Container attributes“, abgerufen 2026-12-12) und antworten wie bisher; ältere Abonnenten schicken kein `poll_secs` und bekommen wie bisher `Unavailable`. Ein Fähigkeitsflag ist dafür nicht nötig. Neu `engine/src/share/os/shared/host_watch_poll.rs`; in `host_watch.rs` nur die Verzweigung (Datei bleibt unter 500 Zeilen); `poll_secs` setzt der Peer-Abonnent in `engine/src/share/core/peer_watch.rs`.
Verworfen: ein zweiter Wächter im Hintergrunddienst des Gegengeräts, der dem Koordinator Änderungen meldet – doppelt zu B1-4. Fernabfrage behalten (G1 der Fassung 1) – die lokale Abfrage ist technisch möglich (Protokoll B-04).
Bericht an den Nutzer: V3 trifft für Share-Seiten mit beobachtbarem Ort im Bestand nicht zu (Push seit `watch_v1`); neu fragt auch ein Host ohne Beobachtung seinen Ort selbst ab.

### C3 Gegenstück: Inhalt und Ablage

- Ablage auf dem Gegengerät: `<sync-daten>/partner-setups/<k>/<job-id>.json` mit `<k>` = 16 Hex-Zeichen von SHA-256(Geräte-ID des Koordinators aus dem `PeerPrincipal`). Ein eigenes Verzeichnis außerhalb von `sync/jobs/`: `syncjobs::load_report` liest es nie, der Hintergrunddienst des Gegengeräts führt ein Gegenstück daher nie aus (strukturelle Sicherung gegen V6 „gegeneinander kämpfen“). Jede Datei wird atomar geschrieben (temporäre Datei, dann Umbenennen).
- Welche Seiten ein Gegenstück erzeugen: jede Seite der Form `share://direct/…` oder `share://room/…` auf dem Gerät dieser Seite. Keine Gegenstücke erzeugen Tresor-Seiten (B1-34): Tresor-Jobs aus `vault-jobs/` (Seiten `vault-store://<site>`) und Seiten `vault://<SITE>/<pfad>`. Grund: das Gerät des Tresor-Orts speichert nur verschlüsselte Blöcke, die Schlüssel bleiben beim Koordinator; ein Gegenstück könnte dort weder Inhalt noch Ordner zeigen, und Bearbeiten bräuchte die Schlüssel. Hinweis am Setup des Koordinators in der Zeile „Gegenstück“ (C9): „keines – Tresorinhalt auf <Gerät> ist verschlüsselt“, wenn der Ort einer Tresorseite mit `share://` beginnt. Hat ein Setup eine `vault://`-Seite und eine Share-Seite, erhält die Share-Seite ihr Gegenstück; dessen andere Seite heißt „Tresor „<Name>“ auf <Koordinator>“.
- Inhalt `PartnerRecord` (Vertrag D1): Koordinator (Geräte-ID, Bezeichnung aus der eigenen Beziehung des Gegengeräts), Beziehung (`direct` oder `room` mit Raum-ID), `job_id`, `epoch`, `seq`, `received_ms`, eigene Seite (`a` oder `b` in Koordinatorsicht), eigener Freigabeort (`/<freigabe>/<pfad>` wie im Locator), eigener physischer Ort (nur lokal: der Host setzt ihn beim Speichern aus seiner Auflösung, er steht nie auf dem Draht), eigener Digest (C6), andere Seite (`display`, Geräte-ID falls ein Gerät, `digest` falls bekannt), Einstellungen als `serialize_kv`-Text in Koordinatorsicht mit Seiten ersetzt durch ihre Anzeige und leeren Befehlen, `has_commands`, Status ohne Freitext des Koordinators (Tor 1 R2 B-07: `JobResult.note` enthält Fehlertexte mit Pfaden, `job_supervisor.rs:415`): `enabled`, `last_run`, `running`, `blocked` nur als strukturierter `BlockKind` (B1-32; den Text bildet das Gegengerät selbst, seitengebundene Felder `side` für die Anzeige invertiert, für `ConfirmBlock` unverändert in Koordinatorsicht, UA-13), letzter Lauf: Zeit, Fehlerzahl, Konfliktzahl, gelöschte Dateien, Dateizahlen je Richtung aus `JobResult` (`a_to_b`, `b_to_a`, `transfer/src/syncjobs/os/shared/results.rs:21-30`) und Fehlerart als `FailureKind`-Name (`job_state.rs:143-168`, z. B. `unreachable`), keine Notiz, `project` (Projektname bei `prj-`-Setups), `rights` (Recht des Gegengeräts auf die andere Seite: `none`, `read` oder `write`, C5).
- Anzeige der anderen Seite (keine physischen Pfade, keine Zugangsdaten; B-07, UA-07): lokaler Pfad des Koordinators → „Ordner „<letzter Pfadteil>“ auf <Koordinator>“; `sftp://`, `ftp://`, `ftps://`, `webdav://`, `webdavs://`, `smb://` → `<schema>://<host>/<pfad>` ohne Benutzer, Passwort, Port und Abfrageteil; UNC `\\server\freigabe\pfad` → `\\server\freigabe\<letzter Pfadteil>`; `gdrive://<pfad>` unverändert (enthält kein Konto, `engine/src/masks/core/scope.rs:101-106`); gespeicherte Verbindung `@<name>:/<pfad>` → `@<name>:/<letzter Pfadteil>`; Share-Ort eines dritten Geräts → „<Gerätename>: /<freigabe>/<pfad>“ (Freigabepfad, kein physischer Pfad); `vault://` → „Tresor „<Name>“ auf <Koordinator>“. Eigene Lesart (Annahme): der letzte Pfadteil eines Ordners ist als Anzeige zulässig; er steht schon heute als Ordnername in jeder Freigabeliste.
- Grenzen: Datensatz höchstens 2 MiB, je Koordinator höchstens 512 Gegenstücke und zusammen höchstens 64 MiB, über alle Koordinatoren höchstens 2048 Gegenstücke und 256 MiB (UA-04). Herleitung der 2 MiB: `ignore`, `keep` und `fixed` gehen vollständig mit; ein Project-Sync-Setup trägt bis zu 1000 Regeln je 1024 Byte (`project/core/rules.rs:89-91`) in `keep` und die Ausschlüsse zusätzlich in `ignore`, zusammen höchstens etwa 2 × 1000 × 1024 Byte ≈ 2 MiB. Überschreitung: `PartnerUpdate` antwortet `refused` mit „Gegenstück abgelehnt: <Gerät> hat die Grenze für Gegenstücke erreicht (<Grenze>)“; der Koordinator zeigt den Text am Setup. Prüfungen P-03, P-23.
- Epoche (UA-01): Der Koordinator erzeugt beim ersten Gebrauch eine Zufallsepoche (128 Bit, Hex, `<sync-daten>/partner-links/epoch`). Ein Datensatz mit anderer Epoche als der gespeicherte ersetzt ihn unabhängig von `seq`; bei gleicher Epoche gilt nur eine größere `seq`.
- Invertierung (V6 „auf der anderen seite invertiert“): Sicht des Gegengeräts = eigene Seite als A. Liegt die eigene Seite in Koordinatorsicht auf B: Seiten tauschen, `AtoB`↔`BtoA`, `SourceWins`↔`DestWins`, Dateizahlen des letzten Laufs `a_to_b`↔`b_to_a`; alle übrigen Felder unverändert (B1-18). Die Funktion ist eine Involution (P-01).

### C4 Kanal Koordinator ↔ Gegengerät

Entscheidung: Der Koordinator spricht das Gegengerät über dessen Share-Host an (B1-11). Zwei neue Anfragen, Fähigkeitsflag `partner_setup_v1` in `FsHostFeatures`:

1. `FsRequest::PartnerUpdate(FsPartnerUpdate)` (kurz) je (Setup, Share-Seite): `path` (Freigabeort der Seite), `job_id`, `epoch`, `seq`, `record: Option<PartnerRecordWire>` (`None` = Setup entfernt oder Seite zeigt nicht mehr hierher), `results: Vec<PartnerResultWire>`. Antwort `FsResponse::PartnerUpdate { digest: Option<String>, commands: Vec<PartnerCommandWire>, refused: Option<String> }`: Digest der Seite (C6) und alle noch offenen Befehle dieses Gegenstücks.
2. `FsRequest::PartnerWatch(FsPartnerWatch {})` (lang, wie `WatchExport`) **je Gegengerät und Beziehung ein Strom** für alle Gegenstücke dieses Koordinators (N-02). Der Host schickt `FsResponse::Partner { event }` mit `Ready`, `Alive` und `Commands { job_id, commands }`, sobald im Ausgang eines dieser Gegenstücke ein in diesem Strom noch nicht geschickter Befehl liegt; er liest den Ausgang alle 2 Sekunden, so dass Befehle anderer Prozesse spätestens nach 2 Sekunden gehen (UA-03).

Rechteprüfung (B-08): `PartnerUpdate` löst `path` mit `storage_roots::resolve(&path, &access, &p)` auf wie `WatchExport` (`host_watch.rs:193-204`); scheitert eine Wurzel, lehnt der Host ab und speichert nichts. `PartnerWatch` braucht nur die berechtigte Sitzung (`FsAccess::check_read`, `fs_access.rs:89-98`) und liefert ausschließlich Gegenstücke, die unter dem Schlüssel `<k>` dieses Principals liegen; ein Koordinator kann keinen Datensatz unter dem Schlüssel eines anderen schreiben oder lesen.

Befehle `PartnerCommandWire { request_id (16 Hex), action, issued_ms }`; `action` intern getaggt (`kind`): `Run { cause }` mit `cause` ∈ `Manual`, `Startup`, `Connect`; `SetEnabled { enabled }`; `Edit { base_seq, changes: Vec<{ key, from, to }> }` (Schlüssel und Werte von `serialize_kv` in Koordinatorsicht, nur geänderte Schlüssel, B-10); `Delete`; `Cancel`; `ConfirmBlock { kind }` (`BlockKind` wie angezeigt); `Unknown` (`#[serde(other)]`, nur an Einheitsvarianten zulässig, serde.rs „Variant attributes“; UA-06). Ein Befehl `Unknown` wird mit `ok: false` „von <Koordinator> nicht unterstützt (ältere Version)“ beantwortet. Befehlslisten (`commands`) werden als Liste von `serde_json::Value` übertragen und jeder Eintrag einzeln gelesen; ein Eintrag, der sich nicht lesen lässt (etwa eine unbekannte `cause` einer neueren Version), wird mit seiner `request_id`, falls lesbar, und `ok: false` „nicht unterstützt“ beantwortet, die übrigen Befehle gelten (UA-15). `PartnerEvent` ist intern getaggt (`kind`, N-08); ein unbekanntes Ereignis im Strom wird übergangen. Ergebnis `PartnerResultWire { request_id, ok, message }`.

Einordnung: Effekt `Read` (keine Datei der Freigabe wird geschrieben; der Host schreibt nur in seine App-Daten); `PartnerWatch` wird bei der Annahme wie `WatchExport` behandelt: kein Wachhalten, Zählung als Beobachtung für den Leerlauf-Abbau (`server_admission.rs:183-201`, UA-05).

Zustellung: mindestens einmal. Der Ausgang ist eine Datei je Befehl, `<sync-daten>/partner-setups/<k>/outbox/<job-id>/<request_id>.json`, atomar geschrieben (UA-03); er hält höchstens 32 offene Befehle je Gegenstück, ein 33. wird an der Oberfläche abgelehnt („zu viele offene Befehle für <Koordinator>“, N-01). Der Koordinator merkt sich je Setup die letzten 64 ausgeführten `request_id` und führt keinen doppelt aus; das Ergebnis geht mit dem nächsten `PartnerUpdate` zurück, der Host entfernt dann die Ausgangsdatei und behält die letzten 32 Ergebnisse je Gegenstück in `<k>/results/<job-id>.json` für die Oberflächen (P-05).

Ältere Gegenstellen ohne `partner_setup_v1`: der Koordinator schickt nichts und zeigt am eigenen Setup „Gegenstück nicht möglich: <Gerät> hat eine Version ohne Gegenstücke“.
Verworfen: (a) Gegengerät → Koordinator über eine eigene Sitzung – nicht immer erlaubt (B1-9, B1-10). (b) Signalserver als Bote – der Server ist nur Router für Auffindbarkeit (ARCHITEKTUR „Kernprinzip“), kein Nachrichtenkanal für Inhalte. (c) Dateien in `.se-project`-Art im freigegebenen Ordner – verlangt Schreibrecht des Koordinators in den Ordner des Gegengeräts, das bei Richtung Gegengerät → Koordinator fehlen kann, und legt Verwaltungsdaten in Nutzerordner. (d) Nur kurze Anfragen mit Abfrage alle N Sekunden – wäre genau die Abfrage, die V3 ablehnt. (e) Ein `PartnerWatch` je (Setup, Seite) – M × F Ströme bei Project Sync (Protokoll N-02).

### C5 Bedienung vom Gegengerät (V4 „verwaltbar“) und Sicherheit

Begriffe: G = Gegengerät, das den Befehl gibt; **andere Seite** O = die Seite des Setups, die nicht die eigene Seite von G ist (lokaler Ort des Koordinators oder ein entfernter Ort). `cur` = Setup vor, `new` = Setup nach dem Befehl, beide in Koordinatorsicht. Prädikate: `writes_O(j)` = Richtung `Both` oder Richtung in O hinein; `reads_O(j)` = Richtung `Both` oder Richtung aus O heraus; `moves_O(j)` = `move_files` und Richtung aus O heraus (O ist Quelle eines Verschiebens).

**Recht von G auf O (B-02)**, `rights(G, O)` ∈ `none` < `read` < `write`, bestimmt vom Koordinator bei jeder Ankündigung und bei jedem Befehl (neu `engine/src/partner/os/shared/rights.rs`):
- O ist kein lokaler Pfad des Koordinators (jedes Schema `share://`, `sftp://`, `ftp://`, `ftps://`, `webdav://`, `webdavs://`, `smb://`, `gdrive://`, `vault://`, `vault-store://`, `@<name>:`, UNC): `none`. Damit kann auch bei einem Setup mit Seiten auf zwei Fremdgeräten keines die Wirkung auf das andere erweitern.
- O ist ein lokaler Pfad: Beziehungen, über die der Share-Host des Koordinators G zulässt (dieselben Bedingungen wie `session_authorize.rs:158-230`): der `DirectGrant` mit `device_id` = G und `state == Accepted` (Freigaben `default_direct_exports.visible_to(G, Schlüssel)`, Schreibrecht `grant.write`) und jeder Raum mit `auto_join`, in dem ein Mitglied mit Geräte-ID G `is_admitted()` ist, also weder gesperrt noch wartend (`session_authorize.rs:176-190`, `room_relation_members.rs:86-97`; Freigaben `room.exports`, Schreibrecht `room.policy.members_may_write`). Gezählt werden ausschließlich Freigaben, deren Wurzel O **enthält** (Wurzel gleich O oder Vorfahr von O; `containing`, `share_check.rs:426`); eine Freigabe, die nur innerhalb von O liegt, gibt kein Recht auf O (Tor 1 R2 B-02: `writable_in`/`touched_by` zählen auch solche und werden deshalb nicht benutzt). `read`, wenn eine enthaltende Freigabe sichtbar ist; `write`, wenn eine enthaltende sichtbare Freigabe `root.access.allows_write()` erfüllt und die Beziehung schreiben darf (`relation_rights.rs:38-63`). Ortsvergleich normalisiert (C6). Von Project Sync werden nur `containing` und `sees_any` mitbenutzt (`pub(crate)`).

| Befehl | Wirkung beim Koordinator | Erlaubt |
|---|---|---|
| `Run { cause }` | Laufanforderung (C7) | immer; Ablehnungen nach C7 |
| `SetEnabled` | `enabled` setzen, `syncjobs::upsert` bzw. `save_managed` | immer (auch Projekt-Setups: das Projekt behält `enabled`, B1-17) |
| `Edit` | genannte Schlüssel prüfen und übernehmen (B-10, unten), `upsert` | nicht bei `prj-`-Setups („Setup gehört zu Projekt <Name> – am Hauptgerät über `se project` ändern“); sonst nach Feldregel R-SEC |
| `Delete` | `syncjobs::remove` (Zustand und Versionen bleiben wie bei `se sync remove`) | nicht bei `prj-`-Setups (gleicher Text); sonst immer (gleiche Macht wie das Entziehen der Freigabe) |
| `Cancel` | Abbruchanforderung (C7): der Dienst bricht einen laufenden Lauf dieses Setups ab (`job_supervisor.cancel_jobs`) | immer (Abbruch hält Wiederholbarkeit, AGENTS.md) |
| `ConfirmBlock { kind }` | `syncjobs::confirm_block(id, kind)` | wenn `!writes_O(cur) && !moves_O(cur)` (die zurückgehaltenen Löschungen treffen nur die Seite von G) oder `rights(G, O) == write`; sonst „Sicherheitsstopp nur auf <Koordinator> bestätigbar“ |

**Feldregel R-SEC für `Edit` (B-01)**: jedes Feld von `SyncJob` (`transfer/src/syncjobs/core/types.rs:68-184`) ist genau einer Gruppe zugeordnet; das nötige Recht eines `Edit` ist das größte seiner geänderten Felder; fehlt es, wird der ganze `Edit` mit Feldname abgelehnt („<Feld>: nur auf <Koordinator> änderbar“ bzw. „<Feld>: braucht Schreibrecht von <G> auf <Anzeige von O>“).

| Gruppe | Felder | Nötiges Recht |
|---|---|---|
| gesperrt | `id`, `source`, `target`, `enabled` (nur über `SetEnabled`), `last_run`, `run_before`, `run_after`, `run_cleanup`, `versions_location`, `cross_mounts`, `connect_match`, `config_version`, `kind`, `vault_site_a`, `vault_site_b`, `project`, `keep`, `fixed` | nie änderbar |
| frei | `name`, `trigger`, `interval_min`, `cal_time_min`, `cal_weekdays`, `cal_monthday`, `rt_debounce_secs`, `rt_max_latency_secs`, `rt_poll_secs`, `verify_interval_secs`, `verify_target_secs`, `active_from_min`, `active_to_min`, `catch_up`, `bwlimit_kbps`, `max_transfers`, `retries`, `retry_delay_secs` | keines (bestimmen nur Zeitpunkt und Tempo, keine Daten) |
| Richtung | `direction` | `write`, wenn `!writes_O(cur) && writes_O(new)`; sonst `read`, wenn `!reads_O(cur) && reads_O(new)`; sonst keines |
| Verschieben | `move_files` (auch über eine Richtungsänderung) | `write`, wenn `!moves_O(cur) && moves_O(new)`; sonst keines |
| Schutz von O | `conflict`, `delete_policy`, `versioning_scheme`, `retain_days`, `retain_count`, `use_recycle_bin`, `max_delete`, `max_delete_pct`, `max_delete_min`, `atomic_copy`, `verify`, `compare`, `modify_window_sec` | nur wenn `writes_O(new)`: `write` bei einer Änderung in die unsichere Richtung (unten); Änderungen in die sichere Richtung und alle Änderungen bei `!writes_O(new)` brauchen keines |
| Auswahl | `ignore`, `include_hidden`, `filter_min_size_kb`, `filter_max_size_kb`, `filter_max_age_days`, `filter_min_age_days` | `write` bei jeder Änderung, wenn `writes_O(new)` (welche Dateien von O überschrieben oder gelöscht werden); sonst `read` bei einer Erweiterung, wenn `reads_O(new)` (welche Dateien von O zu G gehen); Einschränkungen brauchen keines |

Unsichere Richtung je Feld der Gruppe „Schutz von O“ (Semantik B1-29): `conflict` neu ∉ {`FileLevel`, `KeepBoth`} und ungleich alt; `delete_policy` Rang `NoDelete` < `Propagate` < `Mirror` steigt; `versioning_scheme`, `compare`, `modify_window_sec` jede Änderung (keine sichere Richtung belegbar); `retain_days`, `retain_count` behalten weniger (0 = unbegrenzt); `use_recycle_bin`, `atomic_copy`, `verify` von an nach aus; `max_delete`, `max_delete_pct` Grenze steigt (0 = keine Grenze); `max_delete_min` steigt.
Erweiterung der Auswahl: ein Eintrag aus `ignore` entfällt; `include_hidden` von aus nach an; `filter_min_size_kb` oder `filter_min_age_days` sinkt; `filter_max_size_kb` oder `filter_max_age_days` steigt (0 = keine Grenze).
`rights` steht im Gegenstück, damit die Oberflächen gesperrte Felder vorab mit Grund zeigen; maßgeblich ist die Prüfung beim Koordinator zum Zeitpunkt des Befehls.
Gründe: Ohne die Regel könnte ein Gerät, dem der Koordinator nur Lesen (oder nichts) erlaubt, Dateien des Koordinators oder eines dritten Orts überschreiben, löschen, verschieben, ihre Schutzfunktionen abschalten oder sich nicht freigegebene Dateien schicken lassen. Befehle aus Setups würden auf dem Koordinator ausgeführt.

**Bearbeiten (B-10)**: `Edit` nennt nur geänderte Schlüssel mit altem und neuem Wert (`from`, `to`) und `base_seq` des Datensatzes, auf dem die Bearbeitung beruht. Die Oberfläche von G bildet die Änderung so: bearbeitete Sicht zurück invertieren (Involution, C3), mit `serialize_kv` schreiben, Schlüssel für Schlüssel mit dem Einstellungstext des Datensatzes vergleichen; Schlüssel, die G nicht kennt, kommen nicht vor (ein älteres G setzt kein neueres Feld zurück). Der Koordinator: unbekannter Schlüssel → Ablehnung „<Feld> kennt <Koordinator> nicht“; aktueller Wert ≠ `from` → Ablehnung „<Feld> wurde inzwischen auf <Koordinator> geändert (Stand <base_seq>)“; neuer Text mit `parse_kv_checked` (B1-37) – ein ungültiger Wert lehnt mit Feldname ab; dann R-SEC über `cur` → `new`; alles oder nichts.

**Verwaltungsfunktionen eigener Setups am Gegenstück (B-05)**, je Funktion aus B1-35:

| Funktion (Bridge / CLI / Desktop) | Entscheidung am Gegenstück |
|---|---|
| `jobs`, `options`, `validate` / `list`, `show` / Liste, Editor | angeboten: `sync.partners`, `se sync partners`, `se sync show @<gerät>/<id>`, Abschnitt „Von anderen Geräten geführt“ (C9) |
| `save` / `add`, `edit` / Editor | angeboten als `Edit` nach R-SEC; Neuanlegen am Gegenstück entfällt (ein neues Setup auf G ist ein eigenes Setup von G) |
| `delete` / `remove` / „Löschen…“ | angeboten als `Delete` (C5) |
| `setEnabled` / `enable`, `disable` / Schalter | angeboten als `SetEnabled` |
| `run` / `se sync run` (neu) / „Jetzt ausführen“ | angeboten als `Run { cause: Manual }` |
| Abbrechen eines laufenden Laufs | angeboten als `Cancel` |
| `confirmBlock` / „Trotzdem ausführen“ | angeboten als `ConfirmBlock` nach der Regel oben |
| `log`, `setLogVerbose` / `se sync log` / Protokoll | ausgeschlossen: Protokollzeilen enthalten lokale Pfade und Fehlermeldungen des Koordinators (A3, B-07). Sichtbar am Gegenstück: letzter Lauf (Zeit, Zahlen je Richtung, Fehler, Konflikte, Notiz) und Hinweis „Protokoll auf <Koordinator>“ |
| `mirror` / Schnellspiegel, `compare` / `se sync compare` / Vergleichen | ausgeschlossen: liest beide Seiten mit den Zugangsdaten des Koordinators und listet Dateinamen beider Seiten, auch gefilterte; Hinweis „Vergleichen auf <Koordinator>“ |
| `versions`, `restoreVersion` / Versionen | ausgeschlossen: Versionen liegen am Versionsort des Koordinators, Wiederherstellen schreibt mit dessen Zugangsdaten; Hinweis „Versionen auf <Koordinator>“ |
| `conflicts`, `checkConflicts`, `resolve`, `skip`, `finishConflicts`, `mergeRows`, `mergeApply`, `mergeKeepBoth`, `mergeRetry` / Konflikte | ausgeschlossen: lösen schreibt eine Seite mit den Zugangsdaten des Koordinators und zeigt Dateinamen; sichtbar: Zahl offener Konflikte im letzten Lauf und Hinweis „Konflikte auf <Koordinator> lösen“ |
| `clearHashCache` | entfällt: Gerätefunktion ohne Bezug zu einem Setup |

### C6 Keine zwei Setups für dasselbe Ordnerpaar (V6)

Normalform eines Orts (B-06), gebildet von dem Gerät, dem der Ort gehört: `store::resolve_existing` (B1-31), Trenner `/`, ohne abschließenden Trenner (außer der Wurzel), Groß-/Kleinschreibung gefaltet, wenn die Plattform dieses Geräts faltet (`platform::fold_case()`; Windows). **Digest** = SHA-256(Geräte-ID des Besitzers + `\n` + Normalform), 64 Hex-Zeichen; nur der Digest verlässt das Gerät (B-07).
- Lokale Seite: der Koordinator bildet den Digest selbst.
- Share-Seite: der Host des Gegengeräts bildet ihn beim `PartnerUpdate` aus der Auflösung und schickt ihn in der Antwort (`digest`).
- Kein Digest (dann kein Ruhen, Hinweis „Doppelprüfung nicht möglich: <Grund>“ an `show`): Share-Ort mit mehr als einer Wurzel (`/`, `/Verbindungen`, `storage_roots.rs:76-95`), Wurzel ohne physischen Ort (wiederfreigegebene Verbindung), jede andere Seitenart (entfernte Orte, Tresor).
Paarkennung eines Setups: ungeordnetes Paar der beiden Digests; nur wenn beide vorliegen.
Regel: Haben ein eigenes Setup und ein Gegenstück (oder zwei Gegenstücke verschiedener Koordinatoren) dieselbe Paarkennung, gilt das mit dem kleineren Paar (Koordinator-Geräte-ID, Job-ID) in Bytefolge; das andere **ruht** auf seinem Koordinator: kein Lauf, keine Beobachtung, Anzeige „Ruht: dasselbe Ordnerpaar führt <Gerät> („<Name>“)“. Beide Geräte rechnen mit denselben Werten und kommen zum selben Ergebnis (P-06). Ruhen ist kein Löschen; der Nutzer löscht eines der beiden.
Gewollte Verhaltensänderung bestehender Setups: Zwei schon vor dem Update bestehende Setups genau desselben Ordnerpaars auf zwei Geräten ruhen nach dem Update teilweise (das mit dem größeren Paar); der Bericht nennt das.
Verworfen: automatisches Löschen oder Zusammenführen (geschützter Bereich „löschst/überschreibst nichts ohne ausdrückliche Vorgabe“); Erkennung überlappender (verschachtelter) Paare – Ketten wie A:/p ↔ B:/q und B:/q ↔ C:/r sind im Bestand erlaubt; nur exakt gleiche Paare arbeiten gegeneinander.

### C7 Laufanforderung (für `Run`, `Cancel`, `se sync run`, `se sync cancel`)

`<sync-daten>/run-requests/<job-id>.<request_id>.req`, atomar geschrieben, Inhalt JSON `{ action: "run" | "cancel", cause: "manual" | "startup" | "connect", from: <Geräte-ID oder "local">, request_id, at_ms }`. Der Hintergrunddienst liest das Verzeichnis in jedem Takt (`run_loop.rs`, ein Aufruf neben `enqueue_job`), entfernt jede Datei und handelt:
- `cancel`: `job_supervisor.cancel_jobs({id})`; ohne laufenden Lauf des Dienstes Ergebnis „kein Lauf des Hintergrunddiensts aktiv“ (ein Lauf, den eine Oberfläche des Koordinators selbst ausführt, bleibt unberührt).
- `run` mit `manual`: Einreihen mit `RunCause::Manual`, wenn `job.enabled`; ein pausiertes Setup wird abgelehnt („<Name> ist auf <Gerät> pausiert – zuerst fortsetzen“), weil der Takt jeden laufenden Dienst-Lauf eines nicht aktiven Setups abbricht (`run_loop.rs:164-174`, Tor 1 R2 B-13); dieser Abbruch bleibt unverändert.
- `run` mit `startup` oder `connect` (Auslöser des Gegengeräts, C2): wenn `job.enabled` und `job.trigger` = `OnStartup` bzw. `OnConnect`, wird der Auslöser wie ein eigener als ausstehend gespeichert (`job_triggers::persist(id, PendingKind::Startup | PendingKind::Connect, now, None)`, `daemon/os/shared/job_triggers.rs:49`); die bestehende Planung entscheidet über Zeitfenster, Sperre und Fehlerserie (`due.rs:79-101`), so geht ein Auslöser nach einer Fehlerserie nicht verloren (UA-17). Die Datenträgerprüfung `still_present` greift nur für eine lokale Datenträgermarke des Koordinators (`job.rs:162-180`). Sonst verworfen mit Protokollzeile.
- Ablehnung ohne Einreihen, Datei entfernt, Ergebnis mit Grund (UA-02, UA-09): Hintergrund-Sync aus („Hintergrund-Sync auf <Gerät> ausgeschaltet – Lauf nicht gestartet“); periodischer Modus auf Android (`defer_scheduling`, B1-25: „<Gerät> führt Syncs im periodischen Modus aus – Lauf dort starten oder Dauerbetrieb einschalten“); Änderungen gesperrt (`!permit_mutation`: „Hintergrunddienst auf <Gerät> darf gerade nichts ändern“); ruhendes Setup (C6).
Ergebnisse von Anforderungen eines Gegengeräts gehen über die Verbindung des Setups zurück (C4); `se sync run` und `se sync cancel` prüfen dieselben Ablehnungsgründe vor dem Schreiben und geben sie sofort aus, lehnen bei nicht laufendem Hintergrunddienst ab (Lebenszeichen `write_heartbeat`, `run_loop.rs`; „Hintergrunddienst läuft nicht – Lauf nicht angefordert“, UA-16), sonst „angefordert“.
Vertrag zwischen Prozessen (Matrix D4): neues Verzeichnis; Oberflächen und Dienst kommen aus derselben Installation; ein älterer Dienst liest das Verzeichnis nicht, eine Anforderung bleibt dann liegen, bis der Dienst aktualisiert ist.
Neu in der CLI: `se sync run <setup>` und `se sync cancel <setup>` (eigenes Setup: Anforderung; Gegenstück `@<gerät>/<id>`: Befehl `Run` bzw. `Cancel`), `se sync confirm <setup>` (eigenes Setup: `syncjobs::confirm_block` mit der angezeigten Sperre wie `sync.confirmBlock`; Gegenstück: `ConfirmBlock`).

### C8 Project Sync (V1)

Die verwalteten Setups `prj-…` des Hauptgeräts haben Seite B auf dem Mitglied (B1-17) und erzeugen damit Gegenstücke auf jedem Mitglied. Das Mitglied sieht sie in seiner Sync-Liste und in `project status` (Abschnitt „Setups des Hauptgeräts“), kann sie ausführen und pausieren; Bearbeiten und Löschen lehnt das Hauptgerät ab (C5). Das Projekt selbst ist auf dem Mitglied schon nach `join` sichtbar (`project/os/shared/members_join.rs:82`); diesen Weg ändert der Plan nicht.
Eigene Lesart (Annahme): V1 meint die Syncs des Projekts, nicht ein Erscheinen des Projekts auf einem Gerät, das ihm nicht beigetreten ist; ein Beitritt braucht den Ordner des Mitglieds, den nur das Mitglied wählt.

### C9 Oberflächen (V4, „Alle Oberflächen, in jedem Schritt“)

| Fähigkeit | CLI/MCP | Desktop | Android (Bridge + Compose) |
|---|---|---|---|
| Gegenstücke sehen (Richtung aus eigener Sicht, „geführt von <Gerät>“, eigener Ordner, andere Seite, Status, offene Befehle und letzte Ergebnisse, Hinweise auf ausgeschlossene Funktionen aus C5) | `se sync partners [--json]` (neu), `se sync show @<gerät>/<id> [--json]`; `se sync list` und `se sync list --json` unverändert; nur in der Textform und nur wenn stderr ein Terminal ist (`IsTerminal`), eine Hinweiszeile auf stderr „<n> Setups von anderen Geräten: se sync partners“ (N-06) | Fenster „Sync-Setups“: Abschnitt „Von anderen Geräten geführt“ | Seite „Sync“: Abschnitt mit Karten; `sync.partners` |
| Lauf anfordern | `se sync run <sel>` (neu, auch für eigene Setups) | Schaltfläche „Jetzt ausführen“ | Karte „Ausführen“; `sync.partnerCommand {action:"run"}` |
| Laufenden Lauf abbrechen | `se sync cancel <sel>` (neu, auch für eigene Setups) | Schaltfläche „Abbrechen“ (nur bei `running`) | Karte „Abbrechen“; `sync.partnerCommand {action:"cancel"}` |
| Sicherheitsstopp bestätigen | `se sync confirm <sel>` (neu, auch für eigene Setups) | „Trotzdem ausführen“ (gesperrt mit Grund, wenn C5 es nicht erlaubt) | dito; `sync.partnerCommand {action:"confirmBlock", kind}` |
| Pausieren/Fortsetzen | `se sync enable/disable <sel>` | Schalter | Schalter; `sync.partnerCommand {action:"enable"/"disable"}` |
| Bearbeiten | `se sync edit <sel> …` (gleiche Optionen; gesperrte oder rechtlose Felder mit Grund abgelehnt) | Editor im Gegenstück-Modus (Felder ohne Recht mit Grund gesperrt) | Editor im Gegenstück-Modus; `sync.partnerCommand {action:"edit", changes, baseSeq}` |
| Löschen (auf dem Koordinator) | `se sync remove @<gerät>/<id>` | „Löschen…“ mit Rückfrage „Setup auf <Gerät> löschen“ | „Löschen“; `sync.partnerCommand {action:"delete"}` |
| Gegenstück nur hier entfernen | `se sync remove @<gerät>/<id> --local` | „Hier entfernen“ | dito; `sync.partnerForget` |
| Stand des Gegenstücks am eigenen Setup | `se sync show` (Zeile „Gegenstück auf <Gerät>: <Ort> · zuletzt <Zeit>“, Fehler, „keines – Tresorinhalt … verschlüsselt“) | Zeile im Setup-Eintrag | Zeile auf der Karte |
| Ruhendes Setup (C6) | `list`/`show`/`partners` „Ruht: …“ | Eintrag mit Hinweis | Karte mit Hinweis |

„Hier entfernen“ (UA-08) ist verfügbar, wenn der Koordinator keine Beziehung mehr zu diesem Gerät hat oder seit 14 Tagen keinen Stand geschickt hat (`received_ms`); der Hinweis lautet „Hier entfernt; <Koordinator> legt das Gegenstück bei der nächsten Verbindung wieder an, solange das Setup dort besteht“. Gleichzeitiges Schreiben desselben Datensatzes durch den Host ist zulässig: beide Ergebnisse (entfernt oder neu angelegt) sind gültige Zustände.

Selektor (B-09): Eigene Setups lösen genau wie heute auf (ID, Name, eindeutiger Anfang, `cli/src/cli/sync_jobs.rs:318-357`). Ein Gegenstück wählt ausschließlich die Form `@<gerät>/<job-id>` (`<gerät>` = Bezeichnung des Koordinators oder seine Geräte-ID, `<job-id>` genau); sie wird nur geprüft, wenn kein eigenes Setup passt. Name und Anfang wählen nie ein Gegenstück; damit wirkt `se sync remove` auf ein anderes Gerät nur mit dieser Form. MCP: der Katalog des Werkzeugs `se` nennt `se sync partners`, `run`, `cancel`, `confirm`.

## D Arbeitsplan

### D1 Verträge

```rust
// engine/src/partner/core/types.rs
// Drahtform (C4 `PartnerUpdate.record`): ohne physischen Ort, ohne eigenen Digest
pub struct PartnerAnnouncement { pub coordinator_label: String, pub relation: Relation,
  pub own_side: Side, pub own_place: String, pub other: OtherSide, pub settings: String,
  pub has_commands: bool, pub status: PartnerStatus, pub project: Option<String>, pub rights: Rights }
// gespeicherte Form auf dem Gegengerät (C3); `own_physical` wird gespeichert, nie gesendet (N-07)
pub struct PartnerRecord { pub coordinator: DeviceRef, pub job_id: String, pub epoch: String,
  pub seq: u64, pub received_ms: i64, pub own_physical: Option<String>,
  pub own_digest: Option<String>, pub announced: PartnerAnnouncement }
pub struct DeviceRef { pub device_id: String, pub label: String }
pub enum Relation { Direct, Room { room_id: String } }
pub enum Side { A, B }
pub enum Rights { None, Read, Write }                         // geordnet, C5
pub struct OtherSide { pub display: String, pub device_id: Option<String>, pub digest: Option<String> }
pub struct PartnerStatus { pub enabled: bool, pub last_run: i64, pub running: bool,
  pub blocked: Option<serde_json::Value>,   // `BlockKind` in Koordinatorsicht, kein Freitext (B-07, UA-13)
  pub last_when: i64, pub last_errors: u64, pub last_conflicts: u64, pub last_deleted: u64,
  pub last_failure: Option<String>,         // `FailureKind`-Name, kein Freitext (B-07)
  pub last_to_own: u64, pub last_to_other: u64 }
pub enum RunCauseWire { Manual, Startup, Connect }
pub struct KeyChange { pub key: String, pub from: String, pub to: String }
#[serde(tag = "kind")]
pub enum PartnerAction { Run { cause: RunCauseWire }, SetEnabled { enabled: bool },
  Edit { base_seq: u64, changes: Vec<KeyChange> }, Delete, Cancel,
  ConfirmBlock { kind: serde_json::Value }, #[serde(other)] Unknown }
pub struct PartnerCommand { pub request_id: String, pub action: PartnerAction, pub issued_ms: i64 }
pub struct PartnerResult { pub request_id: String, pub ok: bool, pub message: String }
pub fn invert(job: &SyncJob) -> SyncJob;                                  // C3
pub fn invert_status(status: &PartnerStatus) -> PartnerStatus;            // C3
pub struct EditContext { pub other: Side, pub rights: Rights, pub coordinator: String, pub other_display: String }
pub fn required_rights(cur: &SyncJob, new: &SyncJob, other: Side) -> Result<Rights, String>; // C5, Err = gesperrtes Feld
pub fn apply_edit(cur: &SyncJob, base_settings: &str, changes: &[KeyChange], ctx: &EditContext)
  -> Result<SyncJob, String>;                                             // C5 B-10 + R-SEC
pub fn may_confirm(cur: &SyncJob, other: Side, rights: Rights) -> bool;   // C5
pub fn display_other(locator: &str, names: &DisplayNames) -> String;      // C3
pub fn block_for_display(kind: &serde_json::Value, own_side: Side) -> serde_json::Value; // UA-13, Seite invertiert
pub fn place_digest(device_id: &str, normal_form: &str) -> String;        // C6
pub fn pair_key(a: &str, b: &str) -> (String, String);                    // C6, ungeordnet
pub fn winner<'a>(x: (&'a str, &'a str), y: (&'a str, &'a str)) -> (&'a str, &'a str);
// engine/src/partner/os/shared/rights.rs
pub fn rights(profiles: &ShareProfiles, partner_device: &str, other_locator: &str) -> Rights;  // C5 B-02
// engine/src/partner/os/shared/places.rs
pub fn normal_form(path: &Path) -> String;                                // C6 (resolve_existing, fold_case)
```

Drahtformen in `engine/src/share/core/fs_request_partner.rs` (neu): `FsPartnerUpdate { path, job_id, epoch, seq, record: Option<PartnerAnnouncement>, results }`, `FsPartnerWatch {}`, `PartnerResultWire`, `#[serde(tag = "kind")] PartnerEvent { Ready, Alive, Commands { job_id, commands: Vec<serde_json::Value> }, #[serde(other)] Unknown }` (N-08); Antwort `FsResponse::PartnerUpdate { digest, commands: Vec<serde_json::Value>, refused }`, jeder Befehl einzeln gelesen (UA-15); Felder additiv mit `serde(default)`. `FsWatch.poll_secs: Option<u64>` (C2) in `fs_request_ext.rs`.
Laufanforderung (C7): `engine/src/partner/os/shared/run_requests.rs`: `RunRequest { action: RunAction (Run | Cancel), cause: RunCauseWire, from: String, request_id: String, at_ms: i64 }`.

### D2 Meilensteine

| M | Ergebnis | Dateien | Abhängig | Benannte Prüfungen |
|---|---|---|---|---|
| M1 | Kern: Typen, Invertierung (Setup und Status), Feldregel R-SEC mit Rechten, Bearbeitung nach Schlüsseln, Bestätigungsregel, Anzeige ohne Zugangsdaten und Pfade, Digest, Paarkennung und Gewinner, Ausschluss der Tresor-Seiten | neu `engine/src/partner/mod.rs`, `partner/core/{types,invert,edit_rule,edit_apply,display,pair,sides}.rs`; `engine/src/lib.rs` (Modul) | – | P-01, P-02, P-04, P-06, P-19, P-25, P-26, P-37, P-38 |
| M2 | Ablage auf dem Gegengerät: Datensätze je Koordinator mit Epoche, Grenzen je Koordinator und gesamt, Ausgang je Befehl atomar, Ergebnisse, Laufanforderungen, lokales Entfernen | neu `partner/os/shared/{store,outbox,run_requests,places}.rs` | M1 | P-03, P-05, P-22, P-23, P-24, P-28 |
| M3 | Share-Draht und Host: Flag `partner_setup_v1`, `PartnerUpdate`, `PartnerWatch` je Gerät, Einordnung in Effekt, Politik, Annahme (kein Wachhalten), Protokollnamen; Host-Behandlung (Pfadprüfung über `storage_roots::resolve`, Digest, Speichern, Ausgang ausliefern); Client-Aufrufe; `ShareService::partner_update_for_target`, `partner_watch_for_target`; Host-Abfrage ohne Beobachtung (`FsWatch.poll_secs`) | neu `share/core/{fs_request_partner,peer_partner,service_partner}.rs`, `share/os/shared/{host_partner,host_watch_poll}.rs`; je eine Zeile in `fs_request.rs`, `fs_response.rs`, `wire_capabilities.rs`, `host_requests.rs`, `server_fs.rs`, `peer_request_policy.rs`, `server_admission.rs`, `peer_fs_logging.rs`; `fs_request_ext.rs` (Feld), `peer_watch.rs` (Feld setzen), `host_watch.rs` (Verzweigung) | M1, M2 | P-07, P-08, P-09, P-10, P-20, P-21, P-27, P-36, P-39 |
| M4 | Hintergrunddienst: Koordinator-Verbindung je Gegengerät (eigener Thread `se-partner-link`), Ankündigen bei Änderung, Grabsteine, Rechte je Ankündigung, Befehle anwenden (C5), Laufanforderungen verarbeiten mit Ablehnungen (C7), Ruhen (C6), Stand je Setup `<sync-daten>/partner-links/<job>.json`; auf dem Gegengerät lokale Auslöser „Bei Start“ und „Bei Anschluss“ (C2) | neu `daemon/os/shared/{partner_link,partner_apply,partner_hold,partner_requests}.rs`, `partner/os/shared/{rights,local_triggers}.rs`; `run_loop.rs` (Aufrufe, zusammen höchstens 4 Zeilen); `project/os/shared/share_check.rs` (drei Hilfsfunktionen `pub(crate)`) | M3 | P-11, P-12, P-13, P-14, P-29, P-30, P-31, P-32, P-41 |
| M5 | Project Sync: Projektname im Gegenstück, Ablehnung von Bearbeiten/Löschen, `project status` auf dem Mitglied nennt die Setups des Hauptgeräts | `daemon/os/shared/partner_apply.rs`, `project/os/shared/service.rs` (Status-Abschnitt) | M4 | P-15 |
| M6 | CLI/MCP: `se sync partners`, Selektor `@<gerät>/<id>`, `show`, `run`, `cancel`, `confirm`, `enable`, `disable`, `edit`, `remove [--local]`; Zeile „Gegenstück auf …“, „Ruht …“; Hinweiszeile auf stderr; MCP-Katalog | neu `cli/src/cli/sync_partners.rs`, `cli/src/cli/sync_requests.rs`; `cli/src/cli/sync_jobs.rs` (Verzweigungen, Datei bleibt unter 500 Zeilen); `cli/src/cli/mcp/catalog.rs` | M4 | P-16, P-40 |
| M7 | Desktop: Abschnitt im Fenster „Sync-Setups“, Editor im Gegenstück-Modus, Abbrechen, Trotzdem ausführen, Rückfrage beim Löschen, „Hier entfernen“, Hinweise auf ausgeschlossene Funktionen, Stand am eigenen Setup | neu `gui/src/app/core/sync_partners_ui.rs`, `gui/src/app/core/sync_partners_model.rs`; `menus_sync_jobs.rs`, `job_editor_ui.rs` (Verzweigung) | M4 | P-17 |
| M8 | Android: Bridge `sync.partners`, `sync.partnerCommand`, `sync.partnerForget`; Kotlin `SyncApi`, Abschnitt auf `SyncScreen`, Editor-Modus, Abbildung in `SyncViewModel` | neu `mobile/src/mobile/os/shared/domains/sync_partners.rs`; `domains/mod.rs`; `android/.../api/SyncApi.kt`, `ui/sync/{SyncScreen,JobCards,JobEditorScreen,SyncViewModel}.kt`, neu `ui/sync/PartnerCards.kt`, Test `SyncPartnerMappingTest.kt` | M4 | P-18, P-33 |
| M9 | Doku: neues Teildokument `docs/oberflaechen/sync-gegenstuecke.md` (alle Zeilen mit `Datei:Zeile`), `INDEX.md`, `einstellungen.md` (Verweis), `project-sync.md` (C8), `ARCHITEKTUR.md` (Datenweg), `README.md` und `docs/SYNC_FEATURES.md` (Bedienung, Grenzen, gewollte Verhaltensänderung C6), `docs/tests/register.tsv` | Doku | M1–M8 | `python3 native/test-register.py` |
| M10 | Eine Task-Suite `native/test-partner-setups-task.py` + `.github/workflows/partner-setups-task.yml` (Muster `project-sync-task`, mit Android-JVM-Test und Größenprüfung), ein Lauf, Behebung, ein Release über `release.yml` | Suite | M1–M9 | Suite grün (P-34 eingeschlossen); Release mit 28 Dateien, `version.txt` |

### D3 Benannte Prüfungen

| ID | Test | Erwartung |
|---|---|---|
| P-01 | `partner_task_invert_is_an_involution` | `invert(invert(j)) == j` für alle `Direction`/`ConflictMode`; Seiten getauscht, `AtoB`↔`BtoA`, `SourceWins`↔`DestWins`, übrige Felder gleich; `invert_status` tauscht `last_to_own`/`last_to_other` und ist ebenfalls eine Involution |
| P-02 | `partner_task_edit_rule` | je Gruppe aus C5: gesperrte Felder (`source`, `target`, Befehle, `versions_location`, `cross_mounts`, `connect_match`, `keep`, `fixed`) → Ablehnung mit Feldname; freie Felder ohne Recht übernommen; `direction` in O hinein ohne `write` → Ablehnung, mit → übernommen; `move_files` mit O als Quelle ohne/mit `write`; unter `Both` je ein Fall ohne und mit `write` für `conflict` (`NewerWins` abgelehnt, `KeepBoth`/`FileLevel` frei), `delete_policy` (`Mirror` abgelehnt, `NoDelete` frei), `versioning_scheme`, `retain_days`/`retain_count` (weniger abgelehnt, 0 frei), `use_recycle_bin`, `max_delete`/`max_delete_pct`/`max_delete_min`, `atomic_copy`, `verify`, `compare`; dieselben Felder bei Richtung von O weg frei; Auswahl: Erweiterung bei O als Quelle ohne `read` abgelehnt, mit `read` übernommen, Einschränkung frei; jede Auswahländerung bei `writes_O` ohne `write` abgelehnt |
| P-03 | `partner_task_store_keys_records_by_coordinator` | Datensatz unter dem Hash der Principal-Geräte-ID; zweiter Koordinator kann ihn nicht überschreiben; Grenzen je Koordinator (2 MiB, 512 Datensätze, 64 MiB) lehnen mit Text ab; `None` entfernt Datensatz, Ausgang, Ergebnisse; ältere `seq` bei gleicher Epoche ignoriert |
| P-04 | `partner_task_record_strips_commands_and_credentials` | Einstellungen ohne Befehlstexte, `has_commands` gesetzt; Seiten im Einstellungstext durch ihre Anzeige ersetzt |
| P-05 | `partner_task_outbox_delivers_at_least_once_and_coordinator_dedups` | Befehl bleibt bis Ergebnis; doppelte Zustellung führt einmal aus; höchstens 32 offene Befehle je Gegenstück, der 33. abgelehnt; letzte 32 Ergebnisse behalten |
| P-06 | `partner_task_duplicate_pair_same_winner_on_both_devices` | gleiche Paarkennung, Gewinner unabhängig von der Reihenfolge der Eingabe und vom rechnenden Gerät; Schreibweisen-Varianten ergeben denselben Digest (Groß/Klein bei faltender Plattform, `\` und `/`, abschließender Trenner, Verknüpfung über `resolve_existing`); verschiedene Orte → kein Ruhen; fehlender Digest (mehrere Wurzeln, Wurzel ohne physischen Ort, entfernter Ort) → kein Ruhen, Hinweis |
| P-07 | `partner_task_wire_roundtrip_and_feature` | `FsPartnerUpdate`/`FsPartnerWatch`/Antworten JSON hin und zurück; `partner_setup_v1` in `FsHostFeatures::host()` und `names()`; unbekannte Felder älterer/neuerer Fassung ohne Fehler; `FsWatch` ohne `poll_secs` serialisiert wie bisher |
| P-08 | `partner_task_share_side_realtime_is_push` | eine Share-Seite mit `watch_v1` meldet `ChangeSignalMode::Push`, ohne `watch_v1` `None` (belegt C2) |
| P-09 | `partner_task_host_refuses_path_outside_access` | Pfad außerhalb der sichtbaren Freigaben und Pfad in einer für das Gerät unsichtbaren Freigabe (`visible_to`) → Ablehnung, nichts gespeichert |
| P-10 | `partner_task_host_update_returns_digest_and_queued_commands` | Antwort nennt den Digest (nicht den Pfad) und alle offenen Befehle; `PartnerWatch` (ein Strom je Gerät) schickt `Ready`, dann `Commands { job_id }` für jedes Gegenstück dieses Koordinators, sobald ein Befehl im Ausgang liegt, und keines eines anderen Koordinators |
| P-11 | `partner_task_link_announces_changes_and_tombstones` | Änderung von Einstellungen, Status oder Rechten → neues `PartnerUpdate` mit größerer `seq`; entferntes Setup oder geänderte Seite → `record: None` an das alte Gerät, Grabstein danach entfernt |
| P-12 | `partner_task_commands_apply_run_enable_edit_delete` | `Run` → Laufanforderung mit Ursache; `SetEnabled` → `enabled` gespeichert; `Edit` nach R-SEC; `Delete` → Setup entfernt, Zustand bleibt; `Cancel` → Abbruchanforderung; `ConfirmBlock` erlaubt bei Richtung zu G, abgelehnt bei `writes_O` ohne `write`, bestätigt den `BlockKind` in Koordinatorsicht; Ergebnis je `request_id` |
| P-13 | `partner_task_held_duplicate_does_not_run` | ruhendes Setup wird nicht eingereiht und nicht beobachtet; Text „Ruht: …“ |
| P-14 | `partner_task_run_request_enqueues_manual` | `run-requests/<id>.<request_id>.req` mit `manual` → Einreihung mit `Manual`, Datei entfernt; manueller Lauf eines pausierten Setups → abgelehnt mit Text „… pausiert – zuerst fortsetzen“, kein Lauf (B-13); Ausschalten eines Setups bricht einen laufenden geplanten Lauf weiterhin ab (`run_loop.rs:164-174` unverändert); `startup`/`connect` bei passendem Auslöser und `enabled` → ausstehender Auslöser `PendingKind::Startup`/`Connect`, sonst verworfen; `cancel` → Abbruch des laufenden Laufs |
| P-15 | `partner_task_project_setup_refuses_edit_and_delete` | `prj-`-Setup: `Run`/`SetEnabled` ausgeführt, `Edit`/`Delete` abgelehnt mit Projekttext |
| P-16 | `partner_task_cli_partner_commands` | Parser und Ausgabe für `partners`, `show`, `run`, `cancel`, `confirm`, `enable`, `disable`, `edit`, `remove --local`; Regressionen: gleicher Name eigen/Gegenstück wählt das eigene, ein Anfang, der nur auf ein Gegenstück passt, bleibt „nicht gefunden“, `remove <Name eines Gegenstücks>` → nicht gefunden, `list --json` byte-gleich zum Bestand, Hinweiszeile auf stderr nur bei Terminal (N-06), `@<gerät>/<id>` wählt das Gegenstück |
| P-17 | `partner_task_desktop_partner_rows` | Zeilenmodell: invertierte Richtung, Koordinator, offene Befehle, Felder ohne Recht gesperrt mit Grund, Hinweise auf ausgeschlossene Funktionen (Protokoll, Vergleichen, Versionen, Konflikte), „Hier entfernen“ nach C9 |
| P-18 | `partner_task_bridge_partner_json` | `sync.partners`-JSON-Felder und `sync.partnerCommand`-Eingaben (`run`, `cancel`, `confirmBlock`, `enable`, `disable`, `edit`, `delete`) inklusive Fehlern |
| P-19 | `partner_task_widen_needs_writable_export` | `rights`: lokale Seite außerhalb jeder Freigabe → `none`; in einer Nur-Lese-Freigabe → `read`; in einer schreibbaren Freigabe ohne `grant.write` → `read`, mit → `write`; Freigabe für das Gerät unsichtbar → `none`; Raum: zugelassenes Mitglied mit `auto_join` und `members_may_write` → `write`, kein Mitglied → `none`, Raum ohne `auto_join` → `none`, gesperrtes oder wartendes Mitglied → `none`; schreibbare Freigabe nur innerhalb von O → höchstens `read` über eine O enthaltende Freigabe, ohne solche `none` (Tor 1 R2 B-02); `DirectGrant` nicht `Accepted` → `none`; SFTP-Seite → `none`; Share-Seite eines dritten Geräts → `none` |
| P-20 | `partner_task_host_without_watch_polls_locally_and_pushes` | Host ohne Beobachtung bei `poll_secs` > 0: erste Runde `Ready { complete: true }`, geänderte Datei → `Changed` mit ihrem Ordner, mehr als `MAX_NOTICE_PATHS` Ordner → `Overflow`; ohne `poll_secs` wie bisher `Unavailable { unsupported: true }` |
| P-21 | `partner_task_watch_holds_no_keep_awake` | `stream_holds` für `PartnerWatch`: kein Wachhalten, Zählung als Beobachtung (UA-05) |
| P-22 | `partner_task_store_accepts_new_coordinator_epoch` | neue Epoche mit kleinerer `seq` ersetzt den Datensatz; gleiche Epoche mit kleinerer `seq` nicht (UA-01) |
| P-23 | `partner_task_store_global_cap` | über alle Koordinatoren höchstens 2048 Datensätze und 256 MiB, Ablehnung mit Text (UA-04) |
| P-24 | `partner_task_outbox_cross_process_atomic` | Ausgang als eine Datei je Befehl, atomar; ein Befehl eines anderen Prozesses wird spätestens nach 2 s im Strom geschickt; eine halb geschriebene temporäre Datei wird nie gelesen (UA-03) |
| P-25 | `partner_task_record_display_all_schemes` | Anzeige für `sftp://user:pw@host:22/p?x=1`, `ftp://`, `ftps://`, `webdav://`, `webdavs://`, `smb://`, UNC, `gdrive://`, `@name:/p`, lokaler Pfad, Share-Ort eines dritten Geräts, `vault://` nach C3 (UA-07) |
| P-26 | `partner_task_wire_carries_no_physical_path` | ein Datensatz zu einem Setup mit lokalem Pfad `/home/alice/Dokumente` enthält auf dem Draht weder `/home/alice` noch einen anderen physischen Pfad, nur „Dokumente“ und Digests; die Antwort auf `PartnerUpdate` trägt keinen Pfad (B-07); ein letzter Lauf mit Notiz aus `error.to_string()` mit lokalem Pfad und ein Befehlsfehler erscheinen nur als Zahlen und `FailureKind`-Name, eine Sperre nur als `BlockKind` (Tor 1 R2 B-07) |
| P-27 | `partner_task_wire_unknown_action_is_answered` | unbekannte `kind` eines Befehls → `Unknown`, beantwortet mit `ok: false` „nicht unterstützt“; unbekanntes Ereignis wird übergangen (UA-06) |
| P-28 | `partner_task_forget_local_when_stale` | „Hier entfernen“ erlaubt ohne Beziehung oder nach 14 Tagen ohne Stand, sonst abgelehnt; erneute Ankündigung legt das Gegenstück wieder an (UA-08) |
| P-29 | `partner_task_edit_applies_only_named_keys_and_detects_stale_base` | nur genannte Schlüssel übernommen; `from` ≠ aktueller Wert → Ablehnung „inzwischen geändert“; unbekannter Schlüssel → Ablehnung; ungültiger Wert → Ablehnung mit Feldname; ein älteres Gegengerät ohne einen neueren Schlüssel setzt ihn nicht zurück (B-10) |
| P-30 | `partner_task_partner_local_triggers_start_run` | Gegengerät: neue Sitzungsmarke → je Gegenstück mit `OnStartup` genau ein `Run { cause: Startup }` je Sitzung; neuer Datenträger mit dem eigenen Ordner und passendem `connect_match` → `Run { cause: Connect }`, unpassender Datenträger → nichts; Koordinator reiht mit `Startup`/`Connect` ein (B-03) |
| P-31 | `partner_task_run_request_when_sync_off` | ausgeschalteter Hintergrund-Sync: Anforderung entfernt, Ergebnis „Hintergrund-Sync … ausgeschaltet – Lauf nicht gestartet“, kein späterer Lauf (UA-02) |
| P-32 | `partner_task_run_request_android_deferred` | `defer_scheduling`: Anforderung entfernt, Ergebnis nennt den periodischen Modus (UA-09) |
| P-33 | `SyncPartnerMappingTest` (Kotlin, JVM) | `SyncViewModel` bildet Gegenstücke ab: Richtung aus eigener Sicht, gesperrte Felder mit Grund, offene Befehle, Ergebnisse; die Suite führt den Test aus (UA-10) |
| P-34 | `partner_task_file_size_limits` (Prüfschritt der Suite) | `server_fs.rs`, `service.rs`, `run_loop.rs`, `cli/src/cli/sync_jobs.rs`, `host_watch.rs`, `ipc_host.rs` unter 500 Zeilen; jede neue Datei unter 500 Zeilen und 50 KiB (UA-11) |
| P-35 | `partner_task_vault_syncs_get_no_counterpart` | Tresor-Job (`vault-store://`) und `vault://`-Seite → kein `PartnerUpdate`, Zeile „keines – Tresorinhalt … verschlüsselt“ bei einem `share://`-Ort; die Share-Seite eines Setups mit einer `vault://`-Seite erhält ihr Gegenstück (B-11) |
| P-36 | `partner_task_host_poll_respects_zero_poll_secs` | `rt_poll_secs = 0` an einer Share-Seite: `remote_watch` übergibt `Duration::ZERO`, `FsWatch.poll_secs` = `None`, der Host fragt nicht ab; andere Backends erhalten weiter 300 s (UA-12) |
| P-37 | `partner_task_block_side_inverted_for_display_and_confirmed_unchanged` | `MassDelete { side: b }` erscheint auf dem Gegengerät mit eigener Seite B als Seite A; `ConfirmBlock` trägt `side: b` und `confirm_block` nimmt ihn an (UA-13) |
| P-38 | `partner_task_edit_repeated_key_ignore` | `ignore` mit drei Mustern: Entfernen eines Musters ergibt eine Änderung mit vollständiger alter und neuer Liste; der Koordinator schreibt genau die neuen Zeilen (UA-14) |
| P-39 | `partner_task_wire_unknown_nested_value_is_answered` | Befehlsliste mit einem `Run { cause: "spaeter" }` und einem gültigen `SetEnabled`: der erste wird mit `ok: false` beantwortet, der zweite ausgeführt (UA-15) |
| P-40 | `partner_task_cli_run_without_service_refused` | `se sync run`/`cancel` ohne frisches Lebenszeichen des Dienstes → Ablehnung mit Text, keine Datei in `run-requests/` (UA-16) |
| P-41 | `partner_task_partner_trigger_persisted_during_failures` | `run` mit `startup` bei `consecutive_failures > 0` → `PendingKind::Startup` gespeichert und nicht verworfen; `due_now` liefert danach `Retry` bzw. `Startup` nach seinen bestehenden Regeln (UA-17) |

### D4 Zerstörungsfreiheits-Matrix

| Teilsystem | Erhaltene Eigenschaft | Gefährdung | Schutz | Prüfung |
|---|---|---|---|---|
| Gespeicherte Setups (`sync/jobs/*.conf`) | Format und Bedeutung unverändert | Gegenstücke im selben Verzeichnis würden geladen und ausgeführt | eigenes Verzeichnis `partner-setups/` (C3) | P-03, P-13 |
| Laufplanung | jeder bisherige Auslöser läuft wie zuvor; der Abbruch laufender Dienst-Läufe ausgeschalteter Setups (`run_loop.rs:164-174`) bleibt unverändert, ein manueller Lauf eines pausierten Setups wird deshalb mit Text abgelehnt (C7); **gewollte Änderung:** von zwei bestehenden Setups genau desselben Ordnerpaars auf zwei Geräten ruht nach dem Update das mit dem größeren Paar (C6), sichtbar mit Text, im Bericht genannt | Ruhen trifft ein Setup ohne Duplikat | Ruhen nur bei gleicher Paarkennung aus zwei normalisierten Digests (C6) | P-06, P-13 |
| Lokale Auslöser des Gegengeräts | eigene Setups des Gegengeräts unverändert | Gegenstück-Auslöser schreiben in Zustände eigener Setups | eigene Marke `partner-startup-marker`, Befehle nur in den Ausgang | P-30 |
| Share-Protokoll | ältere Gegenstellen unberührt | neue Anfrage an alten Host; `poll_secs` an alten Host | Flag `partner_setup_v1`, sonst keine Anfrage; `poll_secs` als ignoriertes Zusatzfeld; vorwärtskompatible Befehle (`Unknown`) | P-07, P-20, P-27 |
| Share-Beobachtung | Push-Weg unverändert; ohne `poll_secs` Antwort wie bisher | Host-Abfrage belastet den Host | Takt mindestens 30 s, Speicher über `Reservation`, Wachhalten nur während einer Runde | P-08, P-20 |
| Share-Rechte | Host prüft jeden Zugriff | Gegenstück-Anfrage ohne Rechte | Pfadprüfung über `storage_roots::resolve` (C4), Speicher je Principal, Grenzen je Koordinator und gesamt | P-09, P-03, P-23 |
| Share-Annahme und Wachhalten | ein ruhiger Strom hält das Gerät nicht wach | `PartnerWatch` hielte das Gegengerät wach (Akku) | wie `WatchExport` in `stream_holds` | P-21 |
| Daten des Koordinators und dritter Orte | Gegengerät erhält keine Schreib- oder Lesewirkung über seine Freigaben hinaus | `Edit` dreht Richtung, schaltet `move_files` oder Schutzfunktionen um, erweitert Filter; `ConfirmBlock` gibt Löschungen frei | R-SEC je Feldgruppe (C5) mit `rights` je anderer Seite (B-02) | P-02, P-12, P-19 |
| Bearbeitung | Änderungen am Koordinator gehen nicht verloren | Bearbeitung auf altem Stand, älteres Gegengerät | nur genannte Schlüssel mit `from`-Prüfung (C5) | P-29 |
| Befehle, Zugangsdaten und Pfade | verlassen das Gerät nicht | Einstellungen enthalten Befehle, Orte Benutzernamen, Pfade Kontonamen | Bereinigung und Anzeige (C3), Digest statt Pfad (C6) | P-04, P-25, P-26 |
| Mehrere Prozesse auf Gegenstück-Dateien | kein halb geschriebener Zustand | Oberflächen schreiben Ausgang, Dienst liest und löscht; „Hier entfernen“ gleichzeitig mit neuer Ankündigung | eine Datei je Befehl, atomar; beide Ausgänge des Wettlaufs gültig (C9) | P-24, P-28 |
| App-Daten des Gegengeräts | begrenzter Speicher | viele Koordinatoren in einem Raum | Gesamtgrenze 2048 Datensätze / 256 MiB | P-23 |
| Project Sync | verwaltete Setups unverändert vom Projekt geschrieben | `Edit`/`Delete` vom Mitglied | Ablehnung (C5) | P-15 |
| Tresor-Syncs | Tresor-Jobs und Tresorseiten unverändert, Schlüssel bleiben beim Koordinator | Gegenstück auf einem Gerät mit verschlüsseltem Inhalt | kein Gegenstück für Tresor-Seiten (C3) | P-35 |
| Android-Hintergrund | keine neue Dauerverbindung im periodischen Modus; Gegengerät nicht wachgehalten | `PartnerWatch` hält den Prozess; Laufanforderungen bleiben im periodischen Modus liegen | Verbindungen nur solange der Hintergrunddienst läuft; Ablehnung mit Text bei `defer_scheduling` (C7) | P-21, P-32 |
| CLI-/MCP-Ausgabevertrag | `se sync list`, `list --json` und Selektoren eigener Setups unverändert | Gegenstücke im selben Suchraum oder Array | eigener Befehl `partners`, Form `@<gerät>/<id>` nur ohne eigenen Treffer (C9) | P-16 |
| Laufanforderungen (neuer Vertrag zwischen Prozessen) | ältere Dienste unberührt | Anforderung an einen älteren Dienst | Oberflächen und Dienst aus derselben Installation; Anforderung bleibt bis zur Aktualisierung liegen (C7) | P-14, P-31 |
| Oberflächen | bestehende Listen, Editoren, Befehle unverändert | neuer Abschnitt verdrängt eigene Setups | eigener Abschnitt | P-17, P-18, P-33 |

Plattform: Rust-Teile plattformneutral unter `os/shared`; keine neuen Betriebssystemaufrufe. Windows: Paarkennung mit gefalteter Groß-/Kleinschreibung und einheitlichen Trennern (C6, P-06); Datenträger für „Bei Anschluss“ über die bestehende `platform::drive_snapshot`. Android: periodischer Modus nach C7. Rückwärtskompatibilität Draht: additive Felder, neues Flag, `Unknown`-Varianten, Befehle einzeln gelesen; IPC-Protokoll zwischen Oberflächen und Dienst unverändert, neuer Vertrag zwischen Prozessen ist nur das Verzeichnis `run-requests/` (Zeile „Laufanforderungen“, N-05); Ablage: neue Verzeichnisse `partner-setups/`, `partner-links/`, `run-requests/`, ältere Versionen ignorieren sie.

### D5 Oberflächen-Abgleich

Gegen `docs/oberflaechen/einstellungen.md:62-90`, `:140-150` (Sync-Setups) und `docs/oberflaechen/project-sync.md` §5: jede Zeile in C9 bekommt im neuen Teildokument ihren Beleg je Oberfläche. Ausnahmen am Gegenstück mit Grund und Hinweis (C5, Tabelle „Verwaltungsfunktionen“): Protokoll, Schnellspiegel und Vergleichen, Versionen und Wiederherstellen, Konflikte und Zusammenführen; `clearHashCache` entfällt (Gerätefunktion). „Bei Anschluss“ bleibt für eigene Setups wie im Bestand auf Desktop/CLI beschränkt (`einstellungen.md:31`).

### D6 Grenzen dieses Plans

- G1 Ein Host ohne Beobachtung, dessen Speicherreservierung für die Ordnerschlüssel nicht reicht, bleibt bei der Fernabfrage (C2).
- G2 Pfade eines Setups ändert nur der Koordinator (C5); das Gegengerät sieht den Grund im Editor.
- G3 Ein Gegenstück entsteht erst, wenn der Hintergrunddienst des Koordinators läuft und das Gegengerät erreicht; ohne Dienst bleibt die Ankündigung bis zum nächsten Start liegen.
- G4 Befehle eines Gegengeräts wirken erst, wenn der Koordinator erreichbar ist; die Oberfläche zeigt „wartet auf <Gerät>“.
- G5 Kein Praxistest auf Geräten in diesem Stapel (AGENTS.md: kein Release-Hindernis).
- G6 Protokoll, Vergleichen, Versionen und Konflikte bleiben am Koordinator (C5).

## E Abarbeitung Tor 1 Runde 1

| Befund | Schwere | Geschlossen durch | Benannte Prüfung |
|---|---|---|---|
| B-01 | P0 | C5 Feldregel R-SEC: jede Feldgruppe mit nötigem Recht, sichere/unsichere Richtung je Feld | P-02, P-12 |
| B-02 | P0 | C5 `rights(G, O)` je anderer Seite über sichtbare, schreibbare Freigaben; nicht lokale Seiten `none` | P-19 |
| B-03 | P1 | C2 Auslöser-Tabelle je Art und Seite; „Bei Start“/„Bei Anschluss“ des Gegengeräts als `Run { cause }`; C7 Einreihen mit `Startup`/`Connect` | P-30, P-14 |
| B-04 | P1 | C2 Host-Abfrage mit Ordnerschlüsseln bei `FsWatch.poll_secs`; Matrixzeile „Share-Beobachtung“ | P-20 |
| B-05 | P1 | C5 Tabelle „Verwaltungsfunktionen“ (angeboten: `Cancel`, `ConfirmBlock`; ausgeschlossen mit Grund und Hinweis: Protokoll, Vergleichen, Versionen, Konflikte); C9-Zeilen; D5 | P-12, P-16, P-17, P-18 |
| B-06 | P1 | C6 Normalform und Digest beim Besitzer, Verhalten ohne Digest | P-06 |
| B-07 | P1 | C3 Anzeige ohne physische Pfade, C6 Digest statt aufgelöstem Pfad; A3 | P-26, P-25 |
| B-08 | P1 | C4 Pfadprüfung über `storage_roots::resolve` wie `WatchExport` | P-09 |
| B-09 | P1 | C9 Selektor: eigene wie heute, Gegenstücke nur `@<gerät>/<id>`; `list`/`--json` unverändert, `se sync partners` | P-16 |
| B-10 | P1 | C4/C5 `Edit { base_seq, changes[{key, from, to}] }` | P-29 |
| B-11 | P1 | C3 Tresor-Seiten ohne Gegenstück, Hinweis; Matrixzeile „Tresor-Syncs“ | P-35 |
| B-12 | P1 | D4 neue Zeilen: Annahme/Wachhalten, Android periodisch, Mehrprozess, Gesamtgrenze, Tresor, CLI-Vertrag, Laufanforderungen; Zeile „Laufplanung“ neu gefasst; Plattformzeile Windows | P-21, P-32, P-24, P-23, P-35, P-16, P-31 |
| N-01 | P2 | C4: 32 offene Befehle je Gegenstück | P-05 |
| N-02 | P2 | C4: ein `PartnerWatch` je Gegengerät und Beziehung | P-10 |
| N-03 | P2 | Kopfzeile: Zeilennummern gelten bis `1263e5cb` | – |
| N-04 | P2 | entfällt: Tresor-Seiten erzeugen keine Gegenstücke (C3), `invert` berührt `vault_site_*` nicht | P-01 |
| UA-01 … UA-11 | – | C3 Epoche; C7 Ablehnung bei ausgeschaltetem Sync; C4 Ausgang je Befehl; C3 Gesamtgrenze; C4 Annahme; C4 `Unknown`; C3 Anzeige; C9 „Hier entfernen“; C7 periodischer Modus; M8 Kotlin-Test; M10 Größenprüfung | P-22, P-31, P-24, P-23, P-21, P-27, P-25, P-28, P-32, P-33, P-34 |

Fremdbefunde (`Z-…`): keine.

### E2 Abarbeitung Tor 1 Runde 2 (nach Runde 2 vom Autor geschlossen, Tor 2 prüft die Tests)

| Befund | Schwere | Geschlossen durch | Benannte Prüfung |
|---|---|---|---|
| B-02 Rest | P0 | C5: nur Freigaben, die O enthalten (`containing`), `write` nur über eine enthaltende schreibbare Freigabe; Direct nur `Accepted`; Raum nur mit `auto_join` und zugelassenem Mitglied G; `writable_in` nicht benutzt | P-19 |
| B-07 Rest | P1 | C3/D1: Status ohne Freitext (Zahlen, `FailureKind`-Name, `BlockKind`) | P-26 |
| B-13 | P1 | C7: manueller Lauf eines pausierten Setups abgelehnt mit Text; `stale`-Abbruch unverändert; D4 Zeile „Laufplanung“ | P-14 |
| N-05 | P2 | D4 Plattformzeile: `run-requests/` als einziger neuer Vertrag zwischen Prozessen | – |
| N-06 | P2 | C9: Hinweiszeile nur bei Terminal | P-16 |
| N-07 | P2 | D1: `own_physical` gespeichert, Drahtform `PartnerAnnouncement` ohne ihn | P-26 |
| N-08 | P2 | C4/D1: `PartnerEvent` mit `tag = "kind"` | P-27 |
| UA-12 … UA-17 | – | C2 `Duration::ZERO` für Share-Seiten; C3 Seite im `BlockKind`; C5/`edit_apply` Liste für `ignore`; C4 Befehle einzeln gelesen; C7 Ablehnung ohne Dienst; C7 Partner-Auslöser als ausstehender Auslöser | P-36, P-37, P-38, P-39, P-40, P-41 |

## F Abweichungen in der Umsetzung (für Tor 2)

| Nr. | Abweichung | Grund | Betroffene Stellen | Wirkung |
|---|---|---|---|---|
| A-01 | Neue Funktion `persistence_codec::parse_kv_fields` (Lesen eines Setup-Texts ohne `SyncJob::validate`); `parse_kv_checked` ruft sie und prüft danach wie bisher | Die Sicht des Gegengeräts hat Anzeigen statt Orte als Seiten; `validate_sync_endpoints` würde sie ablehnen. Der Plan nannte keinen Weg, die angekündigten Einstellungen für den Editor zu lesen | `transfer/src/syncjobs/os/shared/persistence_codec.rs`; `partner::parse_view` | Verhalten von `parse_kv_checked` unverändert (gleiche Schritte, gleiche Fehlertexte); `parse_kv_fields` wird nur für Sichten benutzt, nie für ein gespeichertes oder laufendes Setup |
| A-02 | Signaturen gegenüber D1: `required_rights` liefert `Result<Requirement { rights, field }, &'static str>`; `apply_edit(cur, changes, ctx)` ohne `base_settings`; `EditContext` trägt zusätzlich `partner` und `base_seq` für die Texte; neue Kernteile `announce.rs` (`announcement`, `AnnounceFacts`), `announced_status`, `failure_name`, `parse_view`, `edit_changes`, `ShareSide::relation` | Der Feldname gehört in die Ablehnung (C5); `from` wird gegen den aktuellen Wert geprüft, der Basistext ist dafür nicht nötig; Ankündigung und Status sind reine Logik und gehören in `core` (P-26 ohne Dienst prüfbar) | `engine/src/partner/core/*` | Kein Verhaltensunterschied zu C3/C5 |
| A-03 | `PartnerAction::ConfirmBlock { block }` statt `{ kind }` | serde: „variant field name `kind` conflicts with internal tag“ (Compilerfehler, `tag = "kind"` aus C4) | `partner/core/types.rs`; Bridge-Eingabe `sync.partnerCommand {action:"confirmBlock", kind}` bleibt und wird auf `block` abgebildet (M8) | Drahtfeld heißt `block` |
| A-04 | Kein Fall „Share-Seite eines Setups mit `vault://`-Seite“: allgemeine Setups lehnen `vault://`-Seiten ab (`connect/core/location.rs:184-192`, `VAULT_SIDE_REFUSED`); `vault_on_share` prüft nur Tresor-Jobs | Bestand, in B1-34/C3 übersehen | `partner/core/sides.rs`; P-35 prüft stattdessen die Ablehnung durch die Endpunktprüfung | Weniger Fälle, keine Lücke |
| A-05 | Eine schon bestätigte Sperre (`Blocked::confirmed`) wird nicht angekündigt | Sie wartet nur auf den nächsten Lauf; eine zweite Bestätigung vom Gegengerät liefe in „Die Sperre hat sich inzwischen geändert“ (`job_state_store.rs:278-290`) | `partner/core/invert.rs` (`announced_status`) | Gegengerät zeigt „Trotzdem ausführen“ nur, solange es nötig ist |
| A-06 | P-29 und P-35 liegen schon in M1 (reine Kernlogik); P-06 und P-19 folgen mit `places.rs` (M2) bzw. `rights.rs` (M4) | Zuordnung der Prüfungen zu der Datei, deren Logik sie prüfen | `partner/core/edit_tests.rs`, `view_tests.rs` | Keine |
| A-07 | Je Laufanforderung eine eigene Datei mit Job- und Anforderungs-ID, Ergebnis zusätzlich nach Absender getrennt. Ergebnis vor Entfernung eines Ausgangsbefehls dauerhaft speichern. | Gleichzeitiges Starten und Abbrechen sowie Aufträge zweier Geräte dürfen einander nicht überschreiben. | `partner/os/shared/{run_requests,outbox}.rs`, C7, P-24 | Der Dienst liest die fertigen Dateien in zeitlicher Reihenfolge. |
| A-08 | Große Nachrichten separat begrenzt übertragen, Befehle nur vollständig bündeln | Die Grenze der normalen Steuerrahmen bleibt erhalten | `share/core/fs_request_partner.rs`, `share/os/shared/host_partner.rs` | Große Einstellungen und Befehle blockieren nicht den normalen Share-Verkehr |
| A-09 | Befehle tragen Epoche und Stand, Laufanforderungen zusätzlich eine Bindung an Schlüssel, Beziehung und Endpunkte | Keine alten Befehle auf ein neu zugeordnetes Paar anwenden | `partner/os/shared/{commands,coordinator,rights}.rs` | Veraltete Anforderung abgelehnt; Änderung desselben Felds weiterhin über den alten Feldwert geprüft |
| A-10 | Eigener Speicherpfad für Fernänderungen, gemeinsam gesperrt mit lokalen Schreibern; keine Bearbeitung oder Entfernung im Lauf | Lokales `remove` entfernt auch den Laufzustand; Fernentfernung soll ihn behalten | `syncjobs/os/shared/counterpart_persistence.rs` | Nur die geprüfte Konfiguration wird geändert oder entfernt |
| A-11 | Rückmeldung über ruhendes Gegenstück auch vom Host, ein Eintrag pro Koordinator und Job auf demselben Zielgerät | Zwei verschiedene fremde Koordinatoren können dasselbe Paar führen; mehrere Aliase eines Geräts dürfen sich nicht überschreiben | `partner/os/shared/{coordinator,link_store}.rs`, `share/os/shared/host_partner.rs` | Die Erkennung setzt den Austausch eindeutiger Ortskennungen voraus; keine verteilte Startsperre vor dem Austausch |
