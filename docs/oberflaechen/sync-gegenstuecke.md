# Sync-Setups auf beiden Geräten

Quellstand 2026-12-12. Der Rechner, auf dem du ein Setup anlegst, bleibt sein **Koordinator**. Bei einer Direct- oder Raumfreigabe erscheint auf dem beteiligten Gerät automatisch ein **Gegenstück**, sobald der Dienst des Koordinators die Freigabe erreicht. Du musst dort kein zweites Setup anlegen.

Beispiel: Der PC kopiert von seinem Ordner A in den freigegebenen Ordner B des Tablets. Auf dem Tablet ist der eigene Ordner A, die Kopierrichtung also B → A. Auch „Quelle gewinnt“ und „Ziel gewinnt“, die Ergebniszahlen und die Seite eines Sicherheitsstopps wechseln die Perspektive. Die Dateien fließen weiterhin vom PC zum Tablet. Der Koordinator behält den Vergleichsstand und entscheidet über den Lauf (`partner/core/invert.rs:12,47,113`, `partner/os/shared/coordinator.rs:169`).

## Bedienen

Desktop: **Sync-Setups → Von anderen Geräten geführt**. Android: **Sync → Von anderen Geräten geführt**. Im Terminal zuerst `se sync partners --json` aufrufen. Den ausgegebenen Selektor `@<Gerät>/<vollständige Job-ID>` als ein Argument übernehmen, bei Leerzeichen in Anführungszeichen. Eigene Setups haben Vorrang. Ein Name oder ID-Anfang allein wählt nie ein Gegenstück. Die JSON-Liste `se sync list --json` enthält weiterhin nur eigene Setups. MCP: Werkzeug `se`, etwa `{"args":["sync","partners","--json"]}` (`cli/sync_partners.rs:63,104,133`, `cli/mcp/catalog.rs:205`).

In der Tabelle steht **S** für diesen Selektor. Belege: `cli/` unter `native/crates/cli/src/`, Desktop unter `native/crates/gui/src/app/core/`, Android unter `android/app/src/main/java/app/smartexplorer/android/ui/sync/`, sonst relativ zu `native/crates/engine/src/`. Die Android-Bridge leitet `sync.partners`, `sync.partnerCommand` und `sync.partnerForget` weiter (`native/crates/mobile/src/mobile/os/shared/domains/mod.rs:207`).

| Vorgang | CLI / MCP nach `se sync` | Desktop | Android |
|---|---|---|---|
| Koordinator, Richtung, Status, offene Befehle und Ergebnisse | `partners`, `show S --json` · `cli/sync_partners.rs:133,172,206` | `sync_partners_ui.rs:51,70` | `SyncScreen.kt:181`, `PartnerCards.kt:27` |
| Lauf beim Dienst anfordern | `run S` · `cli/sync_requests.rs:11` | Jetzt ausführen · `sync_partners_ui.rs:171` | Ausführen · `PartnerCards.kt:92` |
| Dienstlauf abbrechen | `cancel S` · `cli/sync_requests.rs:26` | Abbrechen · `sync_partners_ui.rs:168` | Abbrechen · `PartnerCards.kt:87` |
| Angezeigten Sicherheitsstopp bestätigen, ohne einen Lauf zu starten | `confirm S` · `cli/sync_requests.rs:33` | Trotzdem ausführen · `sync_partners_ui.rs:125` | Trotzdem ausführen · `PartnerCards.kt:69` |
| Pausieren / fortsetzen | `disable S`, `enable S` · `cli/sync_requests.rs:75` | Aktiv · `sync_partners_ui.rs:175` | Schalter · `PartnerCards.kt:82` |
| Einstellungen ändern | `edit S --trigger realtime` · `cli/sync_requests.rs:79` | Bearbeiten · `sync_partner_editor.rs:141` | Bearbeiten · `PartnerEditor.kt:28`, `SyncViewModel.kt:412` |
| Setup **beim Koordinator** entfernen | `remove S` · `cli/sync_requests.rs:55` | Löschen · `sync_partners_ui.rs:184` | Löschen · `PartnerCards.kt:105` |
| Anzeige **nur hier** entfernen | `remove S --local` · `cli/sync_requests.rs:65` | Hier entfernen · `sync_partners_ui.rs:191` | Hier entfernen · `PartnerCards.kt:112` |
| Eigenes Setup: Bestätigung der Gegenseite und Probleme | `show <eigene ID>` · `cli/sync_jobs.rs:246` | `menus_sync_jobs.rs:178` | `JobCards.kt:131` |
| Dasselbe Ordnerpaar ruht | `list` (Text), `show`, `partners` · `cli/sync_jobs.rs:213`, `cli/sync_partners.rs:197` | `menus_sync_jobs.rs:91`, `sync_partners_ui.rs:97` | `JobCards.kt:132`, `PartnerCards.kt:27` |
| Projektmitglied: Setups des Hauptgeräts | `se project status <Projekt>` · `cli/project_cli_output.rs:96` | `projects_ui_detail.rs:289` | `ProjectsScreen.kt:207` |

Die CLI vervollständigt `@<Gerät>/<Job-ID>` bei `show`, `edit`, `run`, `cancel`, `confirm`, `enable`, `disable` und `remove`. Die JSON-Antwort eines eingereihten Partnerauftrags nennt `selector`, `queued: true` und `request_id`. Das bestätigt die Aufnahme in die Warteschlange, nicht den Abschluss auf dem koordinierenden Gerät. `compare`, `log`, `versions`, `restore` und `resolve` verwenden nur eigene Aufträge.

## Was passiert nach dem Klick?

- **Offline:** Ein offener Befehl ist noch keine Bestätigung. Er wartet lokal auf den Koordinator. Dieser prüft Gerät, Freigabe, Ordnerpaar und aktuelle Rechte erneut. Nach einem Ordnerwechsel kann er alte Befehle ablehnen. Bei Verbindungsabbruch nicht blind noch einmal auslösen, sondern das Ergebnis nachsehen. Maximal 32 offene Befehle und 32 gespeicherte Ergebnisse je Gegenstück (`partner/os/shared/outbox.rs:15,47`, `partner/os/shared/coordinator.rs:348`).
- **Echtzeit:** Der Share-Host beobachtet den eigenen Ordner und berechnet unterstützte Dateihashes vor Ort. Falls der Wächter fehlt, kann der Host selbst im eingestellten Intervall prüfen und Änderungen melden. Null schaltet diese Abfrage ab. Der Koordinator behält die bisherige Rückfallstrategie, wenn der Host keine Meldungen liefern kann. Sitzungsstart und passende neue Datenträger auf dem Gegengerät melden nur einen Anlass; der Dienst des Koordinators plant den Lauf (`share/os/shared/host_hash_walk_local.rs:24`, `share/os/shared/host_watch_poll.rs:21`, `daemon/os/shared/local_triggers.rs:46`).
- **Lauf:** Ein pausiertes Setup zuerst fortsetzen. Ist der Hintergrund-Sync aus oder läuft Android nur periodisch, wird die Anforderung nicht für später aufbewahrt. Abbrechen betrifft den Dienst, nicht einen separat im Fenster gestarteten Lauf. Auch für eigene Setups benötigen `run` und `cancel` einen laufenden Dienst (`daemon/os/shared/partner_requests.rs:38,83,170`).
- **Bearbeiten:** Nur geänderte Felder werden übertragen. Bei einer konkurrierenden Änderung desselben Felds neu öffnen. Ordner, lokale Befehle und gerätegebundene Einstellungen lassen sich nur am Koordinator ändern. Eine Erweiterung der Leseauswahl erfordert dort Leserecht, zusätzliche Schreibzugriffe oder weniger Schutz für eine beschriebene Seite Schreibrecht. Während eines Laufs sind Bearbeiten und Löschen gesperrt. Protokoll, Vergleich, Versionen und Konfliktauflösung bleiben beim Koordinator (`partner/core/edit_rule.rs:44,50,94`, `partner/core/edit_apply.rs:129`, `partner/os/shared/commands.rs:184,223`).
- **Entfernen:** Ein vom Gegenstück gelöschtes Setup verliert seine Konfiguration, nicht den Vergleichsstand, die Versionen oder die synchronisierten Dateien. „Hier entfernen“ geht erst ohne aktive Beziehung oder nach 14 Tagen ohne Aktualisierung. Solange das Setup besteht, erscheint es bei erneuter Ankündigung wieder (`native/crates/transfer/src/syncjobs/os/shared/counterpart_persistence.rs:49`, `partner/os/shared/store.rs:410`).
- **Projekt:** Das Mitglied sieht nur die zum Projekt gehörenden Setups seines Hauptgeräts. Ausführen und Pausieren bleiben möglich, Konfiguration und Entfernung erfolgen über die Projektverwaltung des Hauptgeräts. Die Anzeige ersetzt weder den Beitritt noch die Freigabe. Project Sync selbst bleibt auf Direktkontakte beschränkt (`project/os/shared/service.rs:278`, `partner/os/shared/commands.rs:35`; [Project Sync](project-sync.md)).

## Grenzen

**Bereits doppelt angelegte Setups:** Sind für beide Ordner eindeutige Ortskennungen ausgetauscht, ruht bei zwei verschiedenen Koordinatoren das Setup mit der größeren Kennung (Gerät, dann Job). Das betrifft auch schon vorhandene Setups. Kein Setup wird automatisch gelöscht. Vor dem Austausch oder bei fehlenden Kennungen, etwa bei Sammelwurzeln oder weitergereichten Verbindungen, ist das keine globale Sperre. Den Hinweis zur Doppelprüfung beachten und dasselbe Paar nicht zweimal einrichten. Verschachtelte Paare sind nicht identisch (`partner/os/shared/places.rs:12,20`, `partner/os/shared/link_store.rs:198,245`).

Ohne Unterstützung für `partner_setup_v1` bleibt die Dateiübertragung von der Gegenstückfunktion unabhängig. Bei Tresor-Jobs entsteht kein Gegenstück: Der Share-Host sieht nur verschlüsselte Daten. Bei einer Verbindung zwischen zwei verschiedenen Share-Geräten kann jedes Gerät sein eigenes Gegenstück erhalten; für mehrere Seiten desselben Geräts gibt es pro Koordinator und Job nur einen Eintrag (`share/core/peer_partner.rs:28`, `partner/core/sides.rs:32`, `partner/os/shared/coordinator.rs:28`).
