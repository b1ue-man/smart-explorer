# Vier-Augen-Prüfung Tor 1: Plan „zweiseitige Syncs (Gegenstücke)“

| Angabe | Wert |
|---|---|
| Prüfgegenstand | `docs/plaene/2026-12-12-zweiseitige-syncs/plan.md`, Fassung 1, im Commit `1263e5cb4383e6c414d7c8403238f7b02bad1c5e` |
| Maßstab | Nutzerauftrag wörtlich in `auftrag.md` (2026-12-12); Code des Commits `1263e5cb` (zwischen `930634ca`, auf den sich die Zeilennummern des Plans beziehen, und `1263e5cb` ändern sich nur die drei Plandateien: `git diff --stat 930634ca 1263e5cb`) |
| Prüfer | delegierter Prüfagent (Tor 1), 2026-12-12 |
| Verfahren | jede Bestandsangabe B1-1 bis B1-22 und jeder Vertrag aus C1–C9 und D1–D6 am Quelltext nachgelesen; Suchbefehl aus B1-16 selbst ausgeführt; Devdoc-Abgleich serde (serde.rs, über Context7 `/websites/serde_rs`, abgerufen 2026-12-12) und Syncthing (docs.syncthing.net/users/config.html, abgerufen 2026-12-12). Kein Build, kein Test, keine Codeänderung. |

## Urteil

**`revisions`** (keine Freigabe).

Offene sperrende Befunde: **2 × P0, 10 × P1**. Nicht sperrend: **4 × P2**, **11 Umsetzungsauflagen**, **0 Fremdbefunde**.

Die Grundentscheidung des Plans trägt: ein Koordinator je Setup (C1), Gegenstück-Datensätze außerhalb von `sync/jobs/` (C3), Kanal über den Share-Host des Gegengeräts mit Fähigkeitsflag (C4), Invertierung als Involution (C3), Ruhen statt Löschen bei gleichem Ordnerpaar (C6). Die Befunde betreffen die Sicherheitsregel für Bearbeitungen vom Gegengerät (B-01, B-02), drei nicht oder nur teilweise behandelte Nutzervorgaben (B-03, B-04, B-05, B-11), die Wirksamkeit der Duplikaterkennung (B-06), Datenschutz der Pfade (B-07), eine dem Code widersprechende API-Annahme (B-08), den bestehenden CLI-Vertrag (B-09), den Bearbeitungsvertrag (B-10) und Lücken der Zerstörungsfreiheits-Matrix (B-12).

## Bestätigte Bestandsangaben

| Angabe | Ergebnis | Beleg |
|---|---|---|
| B1-1 Setup = `sync/jobs/<id>.conf`, `upsert`, `remove` | stimmt; Ergänzung: Tresor-Jobs liegen in `vault-jobs/` und werden von `load_report` ebenfalls geladen (siehe B-11) | `transfer/src/syncjobs/core/types.rs:68-184`; `persistence.rs:23`, `:225`, `:275`, `:304`; `vault_jobs_dir.rs:19` |
| B1-2 Share-Locator | stimmt; `<kontakt>` ist die Kontakt-ID, nicht die Geräte-ID | `engine/src/share/core/types.rs:182-237` |
| B1-3, B1-5 Echtzeit lokal/entfernt, Abfrage nur ohne Signal | stimmt | `daemon/os/shared/realtime.rs:162-185`; `remote_watch.rs:8-17`, `:49-60` |
| B1-4 Push über `watch_v1` | stimmt; der Host liefert einen Fehler statt Ereignissen, wenn er den Ort nicht beobachten kann (siehe B-04) | `share/core/peer_extensions.rs:224-228`; `share/os/shared/host_watch.rs:187-263` |
| B1-6 Host-Hashes und Host-Walk | stimmt | `wire_capabilities.rs:28`; `transfer/src/bisync/os/shared/snapshot_host_walk.rs:1-10` |
| B1-9, B1-10 Beziehungen und Sitzungszulassung | stimmt; Schreibrecht gilt laut Code nur „where an export is read-write“ (siehe B-02) | `direct_relation.rs:65-80`; `session_authorize.rs:133-230`; `relation_rights.rs:38-63` |
| B1-12 `serve_stream`, `WatchExport`, `PeerPrincipal` | stimmt; der Host kennt die Geräte-ID des Anfragenden über `PeerPrincipal` | `host_requests.rs:20-40`; `server_fs.rs:437-443` |
| B1-13 `FsHostFeatures` additiv mit `serde(default)` | stimmt | `wire_capabilities.rs:12-30` |
| B1-14 Takt, `load_configured_jobs`, `enqueue_job` | stimmt | `run_loop.rs:129-232` |
| B1-16 Schreibwege (Suchbefehl nachgezählt) | stimmt: 17 Treffer ohne Tests und Fixtures, identisch mit der Liste | Suchbefehl aus B1-16, ausgeführt 2026-12-12 |
| B1-17 Project-Sync-Setups | stimmt | `project/os/shared/jobs.rs:20-25`, `:77-121`, `:130-151` |
| B1-18 seitengebundene Felder | stimmt für allgemeine Setups; `vault_site_a`/`vault_site_b` sind ebenfalls seitengebunden (N-04) | `transfer/src/bisync/core/types.rs:83-98`; `syncjobs/core/types.rs:170-173` |
| B1-19 Codec | stimmt; fehlende Schlüssel bekommen Standardwerte, ein unbekannter Wert eines bekannten Schlüssels verwirft das ganze Setup (siehe B-10) | `persistence_codec.rs:14`, `:145-147`, `:326` |
| B1-21 CLI ohne `run` | stimmt | `cli/src/cli/sync_jobs.rs:49-72` |
| B1-22 Dateigrößen | stimmt (`wc -l`): `server_fs.rs` 492, `service.rs` 496, `ipc_host.rs` 499, `run_loop.rs` 486, `cli/src/cli/sync_jobs.rs` 470 | `wc -l` 2026-12-12 |
| C1 Verworfen (a) Syncthing | stimmt: „folders shared from this remote device are automatically added and synced locally“, Ordnerpfad „not sent to other devices“ | docs.syncthing.net/users/config.html, abgerufen 2026-12-12 |
| C4 Verworfen (b) Signalserver | stimmt | `docs/ARCHITEKTUR.md:13-16` („server als router nur“) |
| D1 Drahtformen additiv | stimmt: `FsRequest` ist intern getaggt (`tag = "op"`), unbekannte Felder werden ohne `deny_unknown_fields` ignoriert (serde.rs „Container attributes“); eine unbekannte `op` ist ein Fehler, daher ist das Flag `partner_setup_v1` nötig und ausreichend für Anfragen | `fs_request.rs:32`; serde.rs container-attrs, abgerufen 2026-12-12 |

## Sperrende Befunde

### B-01 (P0, Sicherheitslücke/Datenverlust): R-SEC lässt das Gegengerät die zerstörende Wirkung auf den Koordinator erhöhen

- Fundstelle: `plan.md:134` (Liste der frei übernommenen Felder), `plan.md:135` (Zusatzregel nur für die Richtung), `plan.md:216` (P-02).
- Mechanismus: Die Zusatzregel prüft nur, ob das Setup *überhaupt* in die Seite des Koordinators schreibt. Folgende frei übernommene Felder erhöhen ohne Schreibrecht die zerstörende Wirkung auf den Koordinator:
  - `move_files`: bei einseitiger Richtung löscht der Lauf die Quelle nach dem dauerhaften Kopieren (`transfer/src/bisync/core/plan_decide.rs:88`, `:241`; `transfer/src/bisync/os/shared/apply_actions.rs:280-296`, `move_finalize.rs:87`). Bei `AtoB` mit dem Koordinator auf A ist die Quelle der Koordinator: ein Gegengerät ohne jedes Schreibrecht setzt `move_files=true` und lässt damit alle Dateien des Koordinators löschen. Die Richtung ändert sich dabei nicht, die Zusatzregel greift nicht.
  - `conflict`: bei `Both` ersetzt `SourceWins`/`DestWins`/`NewerWins`/`OlderWins`/`LargerWins`/`SmallerWins` die strenge Konfliktbehandlung (`FileLevel`, „nothing is silently overwritten“, `transfer/src/bisync/core/types.rs:84-97`) durch stilles Überschreiben auf dem Koordinator.
  - `delete_policy`, `versioning_scheme`, `retain_days`, `retain_count`, `use_recycle_bin`, `max_delete`, `max_delete_pct`, `max_delete_min`, `atomic_copy`: bei einem Setup, das schon in den Koordinator schreibt, schalten sie Versionen, Papierkorb, Löschgrenzen und sichere Kopien auf dem Koordinator ab. Das widerspricht AGENTS.md „preserve existing behavior“ (Backups, Versionen nicht abschwächen) und A3 des Plans selbst („kein Gerät erhält … mehr Schreibwirkung“).
- Abnahmebedingung: R-SEC ordnet jedes Feld von `SyncJob` einer Wirkung auf die Koordinatorseite zu. Jede Änderung, die nach der Änderung auf der Koordinatorseite mehr schreibt, löscht, verschiebt oder still überschreibt oder dort Versionen, Papierkorb, Löschgrenzen oder sichere Kopien abschwächt, verlangt `may_widen` (nach B-02); Änderungen in die sichere Richtung bleiben frei. P-02 enthält je einen Fall für `move_files` (Koordinator Quelle), `conflict` unter `Both`, `delete_policy`, `versioning_scheme`/`retain_*`, `use_recycle_bin`, `max_delete*`, `atomic_copy`, jeweils ohne und mit `may_widen`.

### B-02 (P0, Sicherheitslücke): `may_widen` aus dem globalen Schreibflag gewährt Schreibwirkung außerhalb der Freigaben

- Fundstelle: `plan.md:103` (`may_widen`), `plan.md:135` („Direct: `DirectGrant.write` des Geräts; Raum: `members_may_write`“), `plan.md:242` (Matrixzeile „Daten des Koordinators“).
- Mechanismus: Im Code gilt das Schreibrecht einer Beziehung nur zusammen mit einer schreibbaren Freigabe: „A writing request is allowed only for `may_write && root.access == ReadWrite`“ (`engine/src/share/core/relation_rights.rs:42-45`), und ein Direct-Gerät sieht nur die ihm sichtbaren Freigaben (`relation_rights.rs:50-56`). Die Koordinatorseite eines Setups ist aber ein beliebiger lokaler Pfad (oft außerhalb jeder Freigabe) oder ein entfernter Ort (Share-Ort eines dritten Geräts, SFTP, FTP, WebDAV, SMB, Google Drive). Mit `may_widen` aus dem globalen Flag darf ein Gerät, dem der Koordinator nur eine einzige schreibbare Freigabe gibt, die Richtung so drehen, dass der Koordinator in einen beliebigen anderen lokalen Ordner oder mit seinen eigenen Zugangsdaten in ein drittes Gerät oder einen Server schreibt.
- Abnahmebedingung: `may_widen` wird je Koordinatorseite bestimmt: lokale Seite → nur, wenn sie in einer für genau diese Beziehung sichtbaren Freigabe mit `ReadWrite` liegt und die Beziehung `may_write` hat (dieselbe Auflösung wie eine Schreibanfrage des Geräts); jede nicht lokale Koordinatorseite → Erweiterung abgelehnt mit Text. Hat ein Setup Seiten auf zwei verschiedenen Fremdgeräten, darf keines der beiden die Wirkung auf das jeweils andere erweitern. P-02 (oder eigener Test `partner_task_widen_needs_writable_export`) prüft: lokale Seite außerhalb jeder Freigabe, innerhalb einer Nur-Lese-Freigabe, innerhalb einer schreibbaren Freigabe, SFTP-Seite, Share-Seite eines dritten Geräts.

### B-03 (P1 b): V6 „lokale trigger … muss einer den job anstoßen“ nur für Echtzeit behandelt

- Fundstelle: `plan.md:88` (Koordinator wertet „Bei Start“, „Bei Anschluss“ aus), `plan.md:95` (lokale Auslöser = nur Echtzeit-Push).
- Mechanismus: „Bei Start“ und „Bei Anschluss“ wertet der Hintergrunddienst nur für das eigene Gerät aus (`engine/src/daemon/os/shared/run_loop.rs:177-178`: `boot_marker::register_startup`, `connections.poll` über die eigenen Datenträger). Startet das Gegengerät neu, wird es nach einer Pause wieder erreichbar oder wird der Datenträger mit seiner Freigabe angeschlossen, erfährt der Koordinator davon nichts. Der Nutzer verlangt genau diesen Fall: „außer es sind halt lokale trigger, dann aber auch muss einer den job anstoßen“.
- Abnahmebedingung: Der Plan legt für jede Auslöserart (`Interval`, `Calendar`, `RealTime`, `OnStartup`, `OnConnect`, `syncjobs/core/types.rs:58-65`) und jede Seite fest, auf welchem Gerät das Ereignis entsteht und wie ein Ereignis des Gegengeräts den Lauf beim Koordinator anstößt (zum Beispiel ein `PartnerEvent`/Befehl mit Ursache `Startup`/`Connect` und Wiedererreichbarkeit nach Verbindungsabbruch), mit benanntem Test (etwa `partner_task_partner_local_triggers_start_run`).

### B-04 (P1 b): V3 bleibt dort unerfüllt, wo der Host nicht beobachten kann

- Fundstelle: `plan.md:96-98` (C2), `plan.md:257` (G1).
- Mechanismus: Kann der Host den Ort nicht beobachten (natives Beobachten scheitert, Dokumentanbieter, wiederfreigegebene Verbindung ohne Änderungssignal), antwortet `host_watch::setup` mit einem Fehler (`engine/src/share/os/shared/host_watch.rs:243`, `:256-261`) und der Koordinator fragt aus der Ferne ab (`daemon/os/shared/remote_watch.rs:49-60`, mindestens alle `rt_poll_secs`, ohne Angabe 300 s). Genau das beschreibt der Nutzer in V3 als Fehler: „ist n remote check statt dass die lokale installation wenn es denn eine gibt lokal checkt“. In diesem Fall gibt es eine lokale Installation (den Host), und eine lokale Prüfung ist technisch möglich (der Host listet und hasht seinen Ort bereits selbst, B1-6). G1 erklärt den Fall ohne technische Notwendigkeit zur Grenze.
- Abnahmebedingung: Der Plan sieht für einen Host ohne Beobachtung eine lokale Abfrage auf dem Host vor (Host fragt seinen eigenen Ort ab und meldet Änderungen über denselben Push-Weg) oder belegt je Fall die technische Unmöglichkeit; Matrixzeile für die Änderung an `host_watch`; benannter Test (etwa `partner_task_host_without_watch_polls_locally_and_pushes`).

### B-05 (P1 b): „verwaltbar“ (V4) deckt die Verwaltungsfunktionen eigener Setups nicht ab; D5 behauptet „Lücken: keine geplant“

- Fundstelle: `plan.md:153-166` (C9), `plan.md:253` (D5).
- Mechanismus: Eigene Setups haben heute zusätzlich zu Auflisten, Anzeigen, Ausführen, Pausieren, Bearbeiten und Löschen: Protokoll (Desktop `gui/src/app/core/menus_sync_jobs.rs:120`, CLI `se sync log`, Bridge `sync.log`), Vergleichen/Probelauf (`menus_sync_jobs.rs:135`, `se sync compare`, `sync.run` Probelauf), Versionen und Wiederherstellen (`menus_sync_jobs.rs:119`, `sync.versions`, `sync.restoreVersion`), Konflikte lösen und Zusammenführen (`sync.conflicts`, `sync.resolve`, `sync.merge*`), Sicherheitsstopp bestätigen (`sync.confirmBlock`) und Abbrechen eines laufenden Laufs (`mobile/src/mobile/os/shared/domains/mod.rs:200-222`; `cli/src/cli/sync_jobs.rs:49-72`). Keine davon steht in C9, auch nicht als begründete Ausnahme; das Gegenstück zeigt `blocked`, aber niemand auf dem Gegengerät kann den Stopp bestätigen.
- Abnahmebedingung: C9 enthält jede Verwaltungsfunktion eigener Setups mit einer Entscheidung je Funktion und Oberfläche: angeboten (der Koordinator führt aus; sicherheitsrelevante wie „Sicherheitsstopp bestätigen“ und „Version wiederherstellen“ nach der Rechte-Regel aus B-01/B-02) oder ausgeschlossen mit Grund und sichtbarem Hinweis; D5 führt jede Ausnahme auf. Benannte Prüfung in P-16/P-17/P-18 je neu angebotener Funktion.

### B-06 (P1 b): Paarkennung ohne Normalform – V6-Schutz greift bei verschiedener Schreibweise nicht

- Fundstelle: `plan.md:140-141` (C6), `plan.md:220` (P-06), `plan.md:239` (Matrix „Laufplanung“).
- Mechanismus: Die lokale Hälfte ist „absoluter Pfad wie gespeichert“, die Share-Hälfte der von `storage_roots::resolve` gelieferte physische Pfad (`engine/src/share/os/shared/storage_roots.rs:12-16`, `:97-126`). Gespeicherte Pfade und aufgelöste Pfade unterscheiden sich in Groß-/Kleinschreibung (Windows), Trennzeichen, abschließendem Trenner und Verknüpfungen; dann sind die Kennungen verschieden, beide Setups laufen weiter und arbeiten gegeneinander. Das Projektmodul vergleicht Orte bereits normalisiert (`engine/src/project/os/shared/service.rs:336-352`: `store::resolve_existing`, `platform::fold_case()`). Außerdem: die Geräte-ID eines Direct-Kontakts ist optional (`DirectContact.remote_device_id: Option<String>`, `direct_relation.rs:113`), und der Share-Ort `/` bzw. `/Verbindungen` löst in mehrere Wurzeln auf (`storage_roots.rs:76-95`).
- Abnahmebedingung: Der Plan legt die Normalform fest (vom Gerät gebildet, dem der Pfad gehört: `resolve_existing`, Groß-/Kleinschreibung nach Plattform dieses Geräts, einheitliche Trenner, ohne abschließenden Trenner) und das Verhalten bei fehlender Geräte-ID und bei mehreren Wurzeln (kein Ruhen, Hinweis). P-06 enthält Schreibweisen-Varianten (Groß/Klein unter Windows, `\` und `/`, abschließender Trenner).

### B-07 (P1, Datenschutz): physische Pfade gehen neu über den Draht, ohne Entscheidung

- Fundstelle: `plan.md:103-104` (eigener aufgelöster Ort, „lokaler Pfad des Koordinators“), `plan.md:112` (`resolved`), `plan.md:33` (A3 nennt nur Befehle und Zugangsdaten).
- Mechanismus: Das Share-Protokoll überträgt heute keine physischen Host-Pfade; Antworten nennen nur Freigabepfade (`fs_response.rs`, `wire*.rs`: kein Feld für physische Pfade; `storage_roots::Root.physical` bleibt im Host). Der Plan schickt den physischen Pfad des Gegengeräts an jeden Principal mit Lesezugriff und den lokalen Pfad des Koordinators an das Gegengerät (typisch mit Benutzername, etwa `C:\Users\<Name>\…`). Das ist eine Abschwächung im geschützten Bereich Datenschutz ohne Nutzervorgabe.
- Abnahmebedingung: Für die Paarkennung genügt Gleichheit: `resolved` wird als Digest der Normalform (B-06) übertragen, die Anzeige nutzt Freigabepfade bzw. den Gerätenamen; oder der Plan begründet eine Offenlegung ausdrücklich und begrenzt sie. Test `partner_task_wire_carries_no_physical_path`.

### B-08 (P1 c): Rechteprüfung über `FsAccess::check_read` widerspricht dem Code

- Fundstelle: `plan.md:117` („Lesezugriff des Principals auf `path` (`FsAccess::check_read`)“), `plan.md:241`.
- Mechanismus: `FsAccess::check_read(&self)` nimmt keinen Pfad und prüft nur die Sitzung (`engine/src/share/core/fs_access.rs:89-98`; für `Dynamic` immer `Ok`). Die Pfadprüfung von `WatchExport` geschieht über `storage_roots::resolve(&request.path, &access, …)` mit Ablehnung bei jeder gescheiterten Wurzel (`host_watch.rs:193-204`).
- Abnahmebedingung: C4 nennt die tatsächliche Pfadprüfung (Auflösung wie `WatchExport`, gescheiterte Wurzel → Ablehnung, nichts gespeichert); P-09 prüft einen Pfad außerhalb der sichtbaren Freigaben und einen Pfad in einer für das Gerät unsichtbaren Freigabe.

### B-09 (P1 a): Bestehender CLI-Vertrag (Selektor, `list --json`) wird gebrochen

- Fundstelle: `plan.md:166` (Selektor mit Fundliste bei Mehrdeutigkeit), `plan.md:157` (`--json`), `plan.md:247` (Matrix „Oberflächen“ nennt die Fundliste als Schutz).
- Mechanismus: `select_job` löst heute nur über eigene Setups auf (`cli/src/cli/sync_jobs.rs:318-357`). Mit Gegenstücken im selben Suchraum wird (1) ein bisher eindeutiger Name zur Fehlermeldung, sobald ein Gegenstück gleich heißt (typisch bei zwei Setups desselben Paars), und (2) ein bisher „not found“ gebliebener Selektor wirkt auf ein Gegenstück, bei `se sync remove` also als Löschen auf einem anderen Gerät. `se sync list --json` gibt heute ein JSON-Array eigener Setups aus (`sync_jobs.rs:182-189`); der Plan sagt nicht, wo Gegenstücke im JSON stehen. Skripte und MCP-Aufrufe über das Werkzeug `se` hängen an beiden.
- Abnahmebedingung: Eigene Setups lösen genau wie heute auf; Gegenstücke nur über `@<gerät>/<job-id>` (für `remove` ausschließlich so); das Array von `se sync list --json` bleibt unverändert, Gegenstücke stehen in einer eigenen Ausgabe (eigener Unterbefehl oder Schalter). P-16 enthält die Regressionsfälle: gleicher Name eigen/Gegenstück, Präfix nur auf ein Gegenstück, `list --json` unverändert.

### B-10 (P1): Bearbeitungsvertrag `Edit { settings }` ist in sich widersprüchlich und verliert Änderungen

- Fundstelle: `plan.md:103` (Einstellungen mit ersetzten Seiten, Zugangsdaten entfernt), `plan.md:115` (`Edit { settings }` als vollständiger Text in Koordinatorsicht), `plan.md:134` (Seiten müssen dem aktuellen Wert gleichen).
- Mechanismus: (1) Das Gegengerät kennt die echten Seiten nicht (ersetzt bzw. ohne Benutzername/Port), sein vollständiger Text weicht daher immer in `source`/`target` ab → jede Bearbeitung wird abgelehnt. (2) Fehlende Schlüssel erhalten Standardwerte (`persistence_codec.rs:145-147`): ein älteres Gegengerät setzt jedes neuere frei übernommene Feld still zurück; ein unbekannter Wert eines bekannten Schlüssels verwirft den ganzen Text (`persistence_codec.rs:326`). (3) Ohne Bezugsstand überschreibt eine Bearbeitung auf Grundlage eines alten Datensatzes zwischenzeitliche Änderungen am Koordinator.
- Abnahmebedingung: `Edit` überträgt nur die geänderten Schlüssel mit Werten und den `seq` des zugrunde liegenden Datensatzes; der Koordinator wendet nur diese Schlüssel an und lehnt ab, wenn einer davon seit diesem `seq` geändert wurde. Test `partner_task_edit_applies_only_named_keys_and_detects_stale_base`.

### B-11 (P1 b): Umfang V4 – Tresor-Syncs mit Ort auf einem Share-Gerät weder einbezogen noch begründet ausgeschlossen

- Fundstelle: `plan.md:88` (nur Seiten `share://direct/…`/`share://room/…`), `plan.md:102` (nur `sync/jobs/`), `plan.md:134` (Tresorfelder).
- Mechanismus: Ein Tresor-Ort kann auf einem Share-Gerät liegen (`engine/src/vault/core/registry_types.rs:80`: Ort „`gdrive://`, `share://`, …“); Tresor-Jobs liegen in `vault-jobs/` mit Seiten `vault-store://<site>` (`syncjobs/core/vault_job.rs:1-6`), allgemeine Setups können `vault://<SITE>/<pfad>` als Seite haben (`engine/src/vault/mod.rs:7-10`). Diese Syncs bestehen „mit einem direct share oder eben via gruppe einem gerät“ (V4), werden aber vom Präfixtest des Plans nicht erkannt.
- Abnahmebedingung: Der Plan entscheidet für `vault-store://` und `vault://` mit Share-Site: einbeziehen (Gegenstück ohne Schlüsselangaben) oder ausschließen mit Grund und Hinweis am Setup; Matrixzeile „Tresor-Syncs“; Test für die Entscheidung.

### B-12 (P1 d): Zerstörungsfreiheits-Matrix lässt berührte Teilsysteme aus

- Fundstelle: `plan.md:234-249` (D4).
- Fehlende Zeilen (je berührt vom Plan):
  1. Share-Host-Annahme und Wachhalten: `stream_holds` nimmt nur `WatchExport` vom Wachhalten aus (`engine/src/share/core/server_admission.rs:186-201`); ein `PartnerWatch` ohne dieselbe Ausnahme hält das Gegengerät wach (Android-Akku) und zählt als arbeitender Strom.
  2. Android als Koordinator: im periodischen Modus reiht der Dienst nichts ein (`run_loop.rs:180-185`, `controls.may_schedule`); Laufanforderungen (C7) bleiben dort liegen.
  3. Mehrere Prozesse auf denselben Gegenstück-Dateien: Oberflächen (Desktop, CLI, Android-Bridge) schreiben den Ausgang, der Host im Hintergrunddienst liest und löscht ihn.
  4. App-Daten des Gegengeräts: Grenzen gelten je Koordinator (C3), nicht gesamt; in einem Raum mit vielen Mitgliedern wächst der Speicher mit der Mitgliederzahl.
  5. Tresor-Syncs (B-11).
  6. CLI-/MCP-Ausgabevertrag (B-09).
  7. Die Zeile „Laufplanung“ behauptet „jeder bisherige Auslöser läuft wie zuvor“, obwohl zwei schon bestehende Setups desselben Paars nach dem Update gewollt ruhen; das ist eine beabsichtigte Verhaltensänderung bestehender Setups und gehört als solche in Matrix und Bericht.
- Plattformen: Windows-Pfadschreibweise fehlt in der Plattformzeile (`plan.md:249`), obwohl die Paarkennung davon abhängt (B-06).
- Abnahmebedingung: je Punkt eine Matrixzeile mit Gefährdung, Schutz und benannter Prüfung.

## Nicht sperrende Befunde

| ID | Schwere | Fundstelle | Befund | Empfehlung |
|---|---|---|---|---|
| N-01 | P2 | `plan.md:119` gegen `plan.md:219` | C4 nennt 64 gemerkte `request_id`, P-05 zusätzlich „höchstens 32 offene Befehle je Gegenstück“; die 32 stehen nicht im Vertrag | Grenze in C4 aufnehmen |
| N-02 | P2 | `plan.md:203` | „Verbindung je (Setup, Share-Seite)“: ein Hauptgerät mit M Mitgliedern und F Arbeitsordnern hält M × F `PartnerWatch`-Ströme (`project/os/shared/jobs.rs:99-120`) zusätzlich zu den `WatchExport`-Strömen | ein `PartnerWatch` je Gegengerät mit allen Setups |
| N-03 | P2 | `plan.md:4` | Zeilennummern für `930634ca`; geprüft: bis `1263e5cb` keine Codeänderung | – |
| N-04 | P2 | `plan.md:187`, `:63` | `invert(job)` ohne Seitenangabe; `vault_site_a`/`vault_site_b` sind seitengebunden und fehlen in B1-18 (relevant, falls B-11 Tresor-Syncs einbezieht) | Signatur `invert(job, own_side)`; Tresorfelder in die Invertierung |

## Umsetzungsauflagen

| ID | Fundstelle | Erwartetes Verhalten | Benannter Test |
|---|---|---|---|
| UA-01 | `plan.md:217` (ältere `seq` ignoriert) | Verliert der Koordinator seinen Stand (`partner-links`, Neuinstallation), beginnt `seq` neu; ein Epochenwert je Koordinatorinstallation lässt das Gegengerät den neuen Stand annehmen statt ihn dauerhaft als „älter“ zu verwerfen | `partner_task_store_accepts_new_coordinator_epoch` |
| UA-02 | `plan.md:129` gegen `plan.md:228` | `Run` bei ausgeschaltetem Hintergrund-Sync: genau ein Verhalten. C5 meldet „Lauf nicht gestartet“, P-14 lässt die Anforderung liegen (sie liefe später unerwartet). Entweder Ablehnung mit Ergebnis und entfernter Anforderung oder Warten mit Ergebnis „wartet“ | `partner_task_run_request_when_sync_off` |
| UA-03 | `plan.md:113`, `:201` | Ausgang als eine Datei je Befehl, atomar geschrieben; der Host erkennt neue Befehle anderer Prozesse spätestens im nächsten Takt und schickt `Commands` | `partner_task_outbox_cross_process_atomic` |
| UA-04 | `plan.md:105` | Gesamtgrenze über alle Koordinatoren (Datensätze, Bytes) auf dem Gegengerät mit Ablehnungstext | `partner_task_store_global_cap` |
| UA-05 | `plan.md:202` (`server_admission.rs`) | `PartnerWatch` wird wie `WatchExport` behandelt: kein Wachhalten, Zählung für den Leerlauf-Abbau | `partner_task_watch_holds_no_keep_awake` |
| UA-06 | `plan.md:115`, `:194` | `PartnerAction` und `PartnerEvent` vorwärtskompatibel: unbekannter Tag → Einheitsvariante mit `#[serde(other)]` (laut serde.rs nur für Einheitsvarianten intern oder benachbart getaggter Enums zulässig); ein unbekannter Befehl wird mit Ergebnis „von dieser Version nicht unterstützt“ beantwortet statt die ganze Antwort zu verwerfen | `partner_task_wire_unknown_action_is_answered` |
| UA-07 | `plan.md:104`, `:218` | Anzeige entfernter Orte ohne Benutzer, Passwort, Port, Abfrageteil und Konto für jede Schreibweise: `sftp://`, `ftp://`, `ftps://`, `webdav(s)://`, `smb://`, `gdrive://`, UNC, `@label:/pfad`, Share-Ort eines dritten Geräts | `partner_task_record_display_all_schemes` (Erweiterung von P-04) |
| UA-08 | `plan.md:162` | „Hier entfernen“ auch, wenn die Beziehung besteht, der Koordinator aber seit einer festgelegten Frist keinen Stand geschickt hat; Hinweis, dass der Koordinator das Gegenstück bei der nächsten Ankündigung neu anlegt | `partner_task_forget_local_when_stale` |
| UA-09 | `plan.md:146` | Android-Koordinator im periodischen Modus: Laufanforderungen übernimmt der periodische Worker oder sie werden mit Text abgelehnt | `partner_task_run_request_android_deferred` |
| UA-10 | `plan.md:207`, `:232` | Abbildung der Gegenstücke in `SyncViewModel.kt` (Richtung aus eigener Sicht, gesperrte Felder, offene Befehle) ist durch einen Kotlin-Test gedeckt, und die Suite führt ihn aus | `SyncPartnerMappingTest` |
| UA-11 | `plan.md:202-205` | `server_fs.rs` (492), `service.rs` (496), `run_loop.rs` (486), `cli/src/cli/sync_jobs.rs` (470) bleiben unter 500 Zeilen; neue Logik nur in den neuen Dateien | Größenprüfung in `native/test-partner-setups-task.py` (`partner_task_file_size_limits`) |

## Fremdbefunde

Keine. Während der Prüfung ist kein Fehlverhalten außerhalb der vom Plan berührten Teilsysteme belegt worden. (Die Zeilenangabe `types.rs:66-163` in `docs/oberflaechen/einstellungen.md`, Abschnitt „Bestand vor dem Stapel“, ist als historischer Lesestand `7e7203c9` gekennzeichnet und daher kein Fehler.)

## Prüfung der Nutzervorgaben V1–V7

| Vorgabe | Wirksam erfüllt? | Begründung |
|---|---|---|
| V1 Project Sync auf der anderen Seite einsehbar | ja, mit Annahme | C8: verwaltete Setups `prj-…` haben Seite B auf dem Mitglied (`project/os/shared/jobs.rs:99-104`) und erzeugen dort Gegenstücke; `project status` des Mitglieds nennt sie. Die Annahme in `plan.md:151` (ein Gerät, das nicht beigetreten ist, ist keine „andere Seite“) ist schlüssig: das Hauptgerät legt Setups erst nach `add_member` an, das ein vorheriges `join` des Mitglieds voraussetzt (`project-sync.md` §4.1). Die Bedienbarkeit dort hängt an B-05. |
| V2 Syncs nicht nur von einer Seite verwaltet | teilweise | Gegenstücke mit Befehlen (C4, C5); unvollständig durch B-05 (Protokoll, Vergleichen, Versionen, Konflikte, Sicherheitsstopp, Abbrechen) und B-10 (Bearbeiten scheitert nach Vertrag immer). |
| V3 lokal statt Fernabfrage | teilweise | Für Share-Seiten mit beobachtbarem Ort im Bestand erfüllt (B1-4, belegt). Für Hosts ohne Beobachtung bleibt die Fernabfrage ohne technische Notwendigkeit (B-04). |
| V4 automatisch angelegt und verwaltbar (Direct und Gruppe) | teilweise | Anlegen automatisch über `PartnerUpdate` für Direct und Raum; „verwaltbar“ unvollständig (B-05, B-10); Tresor-Syncs über Share ungeklärt (B-11). |
| V5 lokal Ausführbares lokal (Hashes) | ja für Share-Seiten | Host-Walk und Host-Hashes laufen auf dem Gerät der Daten (B1-6, belegt); der Plan ändert diesen Weg nicht. Die lokale Abfrage aus B-04 ist ein weiterer Fall derselben Vorgabe. |
| V6 nicht gegeneinander, invertiert, einer managt, lokale Trigger stoßen über einen an, gemeinsame Ausführung mit aktiver Rolle | teilweise | Ein Koordinator je Setup (C1) und Ablage außerhalb von `sync/jobs/` (C3) verhindern doppelte Ausführung desselben Setups; Invertierung als Involution (C3, P-01) ist korrekt für `Direction` und `ConflictMode` (`bisync/core/types.rs:51-55`, `:83-97`); Rollen im Lauf (C2) entsprechen dem Bestand. Lücken: Duplikaterkennung unwirksam bei verschiedener Schreibweise (B-06); lokale Auslöser außer Echtzeit fehlen (B-03); die Sicherheitsregel lässt das Gegengerät gegen den Koordinator arbeiten (B-01, B-02). |
| V7 Punkt „zweitens“ zurückgestellt, „setze das um“ | ja | Die Lesart in `plan.md:19` ist schlüssig: „1.“/„2.“ in V6 gliedern das „sicherstellen“; „zweitens“ bezieht sich auf den zweiten der angekündigten „änderungswünsche und volgeaufträge“, von denen die Nachricht nur „1.“ ausführt. |

## Prüfung der Zerstörungsfreiheits-Matrix (D4)

| Zeile | Urteil | Begründung |
|---|---|---|
| Gespeicherte Setups | stimmt | `syncjobs::load_report` liest nur `jobs/` und `vault-jobs/` (`persistence.rs:210-225`); `partner-setups/` liegt außerhalb. |
| Laufplanung | Aussage falsch formuliert | Ruhen ändert gewollt bestehende Setups (B-12 Punkt 7); Schutz nur bei wirksamer Normalform (B-06). |
| Share-Protokoll | stimmt | Flag-Gating für neue `op`; `FsHostFeatures` additiv (`wire_capabilities.rs:12-30`); Antworten nur auf neue Anfragen. Ergänzung: vorwärtskompatible Befehlsenums (UA-06). |
| Share-Rechte | unvollständig | Prüfweg widerspricht dem Code (B-08); Gesamtgrenze fehlt (UA-04). |
| Daten des Koordinators | unwirksam | R-SEC unvollständig (B-01); `may_widen` zu weit (B-02). |
| Befehle und Zugangsdaten | unvollständig | Physische Pfade neu auf dem Draht (B-07); Schreibweisen der Anzeige (UA-07). |
| Project Sync | stimmt | `upsert` lehnt verwaltete Setups ab, `save_managed` umgeht die Prüfung (`persistence.rs:271-286`); `SetEnabled` über `save_managed` bleibt beim nächsten `apply` erhalten (`jobs.rs:135-139`). |
| Echtzeit | stimmt für den Push-Weg | P-08 belegt C2; der Fall ohne Beobachtung ist B-04. |
| Android-Hintergrund | unvollständig | Wachhalten durch `PartnerWatch` (B-12 Punkt 1, UA-05); periodischer Modus als Koordinator (B-12 Punkt 2, UA-09). |
| Oberflächen | Schutz bricht den Bestand | Fundliste bei Mehrdeutigkeit ändert bestehende Selektoren; `list --json` unbestimmt (B-09). |
| fehlend | – | Mehrprozesszugriff auf Gegenstück-Dateien, App-Daten-Gesamtgrenze, Tresor-Syncs, CLI-/MCP-Ausgabevertrag (B-12). |
| Rückwärtskompatibilität | Draht: stimmt mit UA-06; IPC: die Laufanforderungsdatei `run-requests/` ist ein neuer prozessübergreifender Vertrag zwischen Oberflächen und Hintergrunddienst und gehört in die Zeile (Format, Ablage, Verhalten älterer Dienste, die sie nicht lesen); Ablage: neue Verzeichnisse, ältere Versionen ignorieren sie – stimmt | – |
| Plattformen | unvollständig | Windows-Pfadschreibweise für die Paarkennung (B-06); Android periodischer Modus (B-12). |

## Getroffene Entscheidungen des Prüfers

- B-01 und B-02 als P0 eingestuft: beide ließen ein Gerät ohne entsprechendes Schreibrecht Dateien des Koordinators löschen, überschreiben oder seine Schutzfunktionen abschalten (Sicherheitslücke und Datenverlust nach den Prüfstandards).
- B-08 als P1 (c) eingestuft, obwohl die Behebung klein ist: die Annahme des Plans widerspricht der Signatur im Code.
- Die Lesarten des Plans zu V1 (`plan.md:151`) und V7 (`plan.md:19`) als schlüssig angenommen.
- Fehlende Funktionen der Gegenstück-Bedienung (B-05) als sperrend eingestuft, weil D5 sie ausdrücklich verneint und V4 „verwaltbar“ verlangt.

## Abnahmebedingungen für die Schließprüfung

Jeder Befund B-01 bis B-12 ist geschlossen, wenn die dort genannte Abnahmebedingung in einer neuen Fassung von `plan.md` steht und der benannte Test in D3 aufgeführt ist. Die Umsetzungsauflagen UA-01 bis UA-11 übernimmt der Autor in `plan.md`; Tor 2 prüft jeden benannten Test.
