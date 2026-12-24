# R1-3 · CLI, MCP, HTTP-Bridge und Oberflächenparität

**Statische Review · 24.12.2026 · Basis `45209f42` · Astra 6.3 · Neon-Gegencheck ausstehend**

| K0 Blocker | K1 Hoch | K2 Mittel | K3 Niedrig | Gesamt |
|---:|---:|---:|---:|---:|
| 4 | 16 | 11 | 2 | 33 |

**Zuerst absichern:** Quelldaten beim Patch-Verschieben (001), wörtliche Dateinamen (002), Link statt Linkziel beim Verschieben (003) sowie parallele Profiländerungen (004). Die Befundnummern in der Matrix tragen das Präfix `R1-3-`. Ein vorhandener Befehl beweist keine übereinstimmende Semantik: So ist die lokale Dateiregel für MCP-`move` im Katalog vorhanden, im Auftrag aber nicht ausführbar (005).

## Grundlage und Darstellung

1. **Maßstab:** `docs/plaene/2026-12-24-vollreview/review-parameter.md`, `AGENTS.md`, `docs/ARCHITEKTUR.md`, `docs/AI_AGENT_PLUGIN.md` (kurz **Plugin**), `docs/oberflaechen/INDEX.md` und die 16 unten zugeordneten Teildokumente. `docs/TODO.md` ausschließlich zur Abgrenzung. Ziel: ein Bericht, keine Implementierung.
2. **Erster Durchgang:** Dokumentierte Nutzerwege mit Clap-Parser, Aufrufverteilung, Ausgaben, Vervollständigungen, MCP-Katalog und Bridge-Routing abgleichen. Primärquellen sind die lokalen Verträge und der Quelltext. Für Jobs und Seiten zusätzlich fokussierte Graphify-Abfrage zu `JobRegistry`, `job_value`, `hits_page` und `spawn_worker`.
3. **Zweiter Durchgang:** Je Abweichung die erreichbare Auslösekette, vorhandene Gegenmaßnahmen, den Rückweg bei Fehler und den kleinsten kompatiblen Eingriff abgleichen. Die jeweils beschriebene **Abnahme** ist das erwartete Ergebnis einer späteren Prüfung, kein Laufzeitnachweis. Alle Szenarien benennen ihre Voraussetzungen; es wurden keine Benutzerdateien bewegt, gelöscht oder überschrieben.
4. **Prüfgrenze:** Erfasst wurden `native/crates/cli/Cargo.toml`, alle 399 Rust-Dateien in `native/crates/cli/src/` einschließlich Testquellen, `native/crates/cli/src/cli/plugin/assets/SKILL.md`, alle 30 Rust-Dateien in `native/src/` und die vier Dateien `http-bridge.mjs`, `session-pool.mjs`, `stdio-child.mjs`, `http-bridge.test.mjs` in `native/mcp-http-bridge/`. Bereichsweite Textprüfung mit gezielter Lektüre der relevanten Aufrufketten, keine Behauptung einer manuellen Einzelprüfung jeder Quellzeile. GUI-Symbolabgleich nur in `native/crates/gui/src/app/core/settings_*.rs` und `share_*.rs`. Android, GUI außerhalb der beiden Dateimuster, Engine, darunterliegende Betriebssystem- und Provider-Implementierungen, Launcher-Interna, Installer-Skripte, Workspace-Manifest und Testregister lagen außerhalb des Lesebereichs. Keine Aussage über deren Laufzeitverhalten, Registrierungs-Vollständigkeit oder Installierbarkeit auf echter Hardware. Kein Cargo-, Node-, Test-, Build-, Commit-, Push- oder Release-Lauf.

**Leseschlüssel:** Für Matrix und Querprüfung steht `D/` für `docs/oberflaechen/`, `C/` für `native/crates/cli/src/cli/`, `M/` für dessen `mcp/`, `G/` für `native/crates/gui/src/app/core/`. Die GUI-Spalte nennt den Desktop- und Android-Vertrag, keine Prüfung der Mobilimplementierung. „Über `se`“ bezeichnet das allgemeine MCP-Werkzeug mit CLI-Argumenten, Exit-Code und erfasster Ausgabe, **nicht** ein eigenständiges Fachschema. Seine Grenzen sind Rekursion, vorhandene Rechte-, Masken- und Projektregeln sowie fehlendes interaktives Terminal (`M/cli_tool.rs:29–95`). Die Bridge leitet die Werkzeuge sitzungsbezogen weiter. „Einstieg belegt“ bedeutet ausschließlich, dass die genannten Wege vorhanden sind.

## 16-Bereiche-Matrix · P6.1/P6.2

| Nr. · Vertrag | Desktop / Android | CLI `se` | MCP direkt / über `se` | Abgleich |
|---|---|---|---|---|
| 1 · `D/explorer.md` | Rekursive Ansicht unterhalb eines Ordners | `ls`, `ls -R --json`, `stat`, `cat`, `analyze`; `C/view_cmds.rs` | `root`, `list`, `stat`, `read`, `write`, `edit`, `mkdir`, `remove`; Rekursion über `se` | Wurzel nicht selbst Teil der Rekursionsliste. Verändertes Pfadziel 002, Ausgabe 019/023. |
| 2 · `D/dateisuche.md` | Treffer, Filter, Ersetzen und Vorschau nach Fachvertrag | `search`, `grep`, `replace` mit Journal; `C/grep.rs:62–90` | `search`, `grep`, `replace`, `apply_patch`, `job_status` | Versteckte Ordner und Ignore-Dateien bei grep opt-in wie `M/grep_tool.rs:104–110`. Move 001, Start 007, Seiten 011/012/030, Schema 025/031. |
| 3 · `D/textansicht.md`, `D/medien.md` | Textansicht, Sprachpakete; Medien im Android-Viewer, Desktop mit externem Player | `languages list/add/remove/folder` mit JSON; `cat`, Dateiübertragung | `read` ab Byte oder Zeile, Sprachpakete über `se` | Sprachverwaltung belegt. Handy-Ausrichtung, Mediensteuerung und Zoom sind Viewer-Funktionen, keine CLI-Einstellungen. |
| 4 · `D/masken.md` | Desktop: Masken und Agentensperre; Android ohne lokalen MCP-Server | `masks`, `hook`, `plugin` | `masks`, Maskierung und Rückführung in `M/mask_layer.rs`, geschützte Aufrufe über `se` | Bewusst keine Klarwertliste im MCP-Werkzeug. Profil und Anzeige von Hook-Fehlern 004/024/028. |
| 5 · `D/share-exec.md` | Geräte, Räume, Rechte, Konten, Programmlisten und Jobs; kein Desktop-Terminaldialog als Pflicht; `G/share_exec_ui.rs:94–119` | `share` mit `grants` und `exec`, `connections`, `exec`, `shell` | `status`, `connections`, `exec`, `shell`, `sessions`, `job_status`, `job_input`, `job_cancel`; Verwaltung über `se` | E13 bleibt bestehen. Share-Arbeitsordner 006, Lebenszyklus 008–010, Eingabe/Warten 026/027. |
| 6 · `D/einstellungen.md` | Einstellungen für Hintergrunddienst, Pause, Prüfintervall und Integration; `G/settings_background.rs:9–52,94–120,183–206` | `background status/enable/disable/cadence/pause/resume/autopause/log`, `integration`, `plugin` | `status.background`, `status.plugins`, Änderung über `se` | Dienststart samt Rücknahme in `C/background.rs:134–147`. Maschinenantworten 022, Plugin 004/024/028. |
| 7 · `D/laufwerke.md` | Desktop: Laufwerke und Gerätebaum; Android: Dokumentanbieter | `drive runtime/install-runtime/mount/list/unmount/retry/set/open/devices`; `C/drive.rs`, `C/drive_options.rs` | Über `se` | Einstieg belegt. Windows-Buchstaben und Linux-Einhängepfade sind OS-spezifisch. Reale Treiber nicht geprüft. |
| 8 · `D/uebertragungen.md` | Ordnerkonflikte, Dateiregel „Neuere ersetzen ältere“, Wiederaufnahme | `cp/get/put/mv`, `--folder-conflict`, `--conflict update`, `--resume-job` | `copy` und `move`, Status/Abbruch; CLI-Wiederaufnahme über `se` | Merge als Standard der CLI-/MCP-Ordneroption. Lokalregel für Move 003/005, Ausgabe 023. |
| 9 · `D/tresore.md` | Tresorverwaltung, Sperren, Öffnen und Abgleich nach Plattform | `vault` mit `sync`, `compare`, `resolve`; Mount per `drive mount` | Über `se`, Zusammenfassung `status.vaults` | Einstieg belegt. Externes Öffnen im Terminal durch Export; keine neue Passwortfreigabe. Tresor-Auflösung ersetzt keinen normalen Sync (017). |
| 10 · `D/bildschirm.md` | Betrachter, Steuerung, Quellen, Fenster und Raster | `screen devices/probe/windows/families/snapshot/input/view/grid/bench/codec`, Sitzungsverwaltung | `screen`, `screen_window`, `screen_input`; Betrachter und Diagnose über `se` | `M/screen_tool.rs:32–85`: MCP-Vorschau 1568 px, Wartewert 30 s; kein Anspruch auf eine interaktive Bildfläche im JSON-Kanal. |
| 11 · `D/fernzugriff.md` | Geräteseite für Anmeldung, Dienste, RDP, Apps und Fensterfamilien | `login`, `tcp`, `rdp`, `apps`, `screen families` | `login`, `tcp_forward`, `rdp`, `apps`, `screen`, `screen_window`; Einrichtung über `se` | Einstieg belegt. Für RDP-Probe übergibt `C/apps.rs:184–193` kein explizites Zeitlimit, `M/apps_tool.rs:60–65` standardmäßig 30 s. Effektiver Daemon-Standard unbekannt, daher kein Laufzeitbefund dazu. |
| 12 · `D/desktop-launcher.md` | se Desktop; Android-Startbildschirm mit systemeigener Auswahl | `desktop status/enable/disable/remove/part/config/restart` | `status.desktop`, Änderungen über `se` | Desktop-Einstiege belegt. Android-Launcher-Auswahl ist kein lokaler Desktop-Befehl. |
| 13 · `D/sync-gegenstuecke.md`, `D/einstellungen.md` | Eigene Setups, Partner, Zeitplan, Konflikte und Versionen; `G/settings_ui.rs:126–129` | `sync list/partners/show/add/edit/remove/run/cancel/confirm/enable/disable/log/compare` | `status.sync_setups`, Details und Aktionen über `se` | Tatsächliche Restlücke 017, Status 021, JSON 022, Kandidaten 032. `compare` nur für eigene Setups ist kein Partnerbefund. |
| 14 · `D/project-sync.md` | Projekt, Mitglieder, Arbeitszustand, Start/Submit, Konflikte | `project`, `project://`, `C/project_cli.rs` und `C/project_protect_cli.rs` | `project` mit Agentensicht und `wait`; Dateiwerkzeuge im freigegebenen Kontext | `wait` ist agentenspezifisch. Falscher Pfad 002; hängen gebliebene Jobs sperren Sichtwechsel 008. |
| 15 · `D/quickshare.md` | Desktop-Gerätebereich `G/share_window_ui.rs:67–73`; dokumentierte Android-Plattformausnahme | `quickshare` / `qs`, Sichtbarkeit, Suche, Senden, Angebote, Annahme, Ablehnung, Abbruch, Transfers | Über `se`; bestehende Zustimmung für Sichtbarkeit und Annahme bleibt | Status und Vervollständigung ohne Dienststart gewollt. Unbestätigter Abbruch 018. |
| 16 · `D/einstellungen.md`, Plugin | Verbindungen und Update; lokaler Desktop-Rollback `G/settings_updates.rs:166–270` | `update --check --json`, `--startup-check`, `doctor --json`, `connections`, `plugin` | `status`, `connections`, Verwaltung über `se` | `C/connections.rs:89–129` und `C/connections/output.rs:88–103` enthalten Bearbeiten, SMB und Anmeldeart. Keine Übernahme historischer Fehlstellen. Verbindungsfehler 020, Update 029, Sitzungsgrenzen 014–016. |

## Querprüfung und Abgrenzung

- **P1/P2:** `native/src/main.rs` startet die App, `native/src/lib.rs` ist Fassade. `native/src/bin/se.rs:4–89` verzweigt vor Clap zu Login, RDP, Laufzeitprüfung, Exec-Supervisor, Mount, Uplink, Wächter, Daemon, Windows-Pfadpflege und Bildschirm-Worker. `native/src/bin/se_mcp_launcher.rs:1–9` delegiert an den Launcher. `native/src/bin/bench.rs` ist ein separates Programm. CLI bindet GUI ein; libc und Windows-Abhängigkeiten sind zielgebunden. Keine Rust-Datei oberhalb von 500 Zeilen in diesem Lesebereich. Die lokale Versionsdopplung ist 033.
- **Update und Neustart:** `native/src/bin/smart_explorer_updater.rs:94–134,163–246,291–343` prüft Artefakte, erneuert den Stopp, koordiniert Ersetzung, verifizierten Neustart und Rückfall. `native/src/bin/smart_explorer_updater/mcp.rs:57–166,213–252` enthält Wiederaufnahme, Bindung und Rollback; `installer.rs:197–228` im selben Unterordner begrenzt den Worker-Neustart. `M/update_stop.rs:26–81` vergleicht Markeridentitäten, behandelt Lock-Belegung und quittiert ausgehandelte Transaktionen. `M/server.rs:443–498` überwacht den laufenden Server und räumt Sitzung, RDP und Login auf. Kein Nachweis über tatsächlichen Installer- oder Handoff-Erfolg.
- **P3 defensiv:** `M/server.rs:93–160`, `M/mask_layer.rs:141–163`, `M/mask_layer_guard.rs`, `M/project_guard.rs:113–129`, `M/guarded_backend.rs:383–445` und `M/shell_tool_guard.rs:36–141` binden Maskierung, Projektregeln, Backend-Prüfungen und Sitzungszustand ein. `C/hook.rs:149–269,385–427` unterscheidet Host-Antworten; `C/hook_policy.rs:279–378`, `C/hook_paths.rs:172–216,336–390` und `C/hook_project_protect.rs:35–136,179–273,365–408` behandeln Zugriffsregeln, Aufrufkontext und nicht lesbaren Schutzstatus. Projekthinweise aus `C/hook_project.rs:90–163` sind nicht mit der verbindlichen Schutzentscheidung gleichzusetzen. Keine Aussage über vollständige Sicherheit der externen Hosts.
- **Shell/Bridge:** `C/shell_session/server.rs:82,128–141,187–225,407–410` verwendet Loopback, getrennte Tokens und eine begrenzte Anmeldung. `C/shell_session/registry.rs:39–48,86–136` trennt öffentliche Anzeige, private Speicherung und begrenztes Lesen. Terminal-Ein-/Ausgabe und Signalwiederherstellung liegen in `C/os/terminal_unix.rs` und `C/os/terminal_windows.rs`; PTY-/ConPTY-Implementierungen außerhalb der CLI wurden nicht begutachtet. `native/mcp-http-bridge/http-bridge.mjs:15,38–47,241–309,312–328,360–365`: 8 MiB für deklarierten und gelesenen Body, Fehlerpfade 400/413/503/500, gemeinsames Schließen bei SIGTERM/SIGINT. Kindprozessende ist kein Nachweis einer Fortsetzung seines Jobzustands.
- **P5-Zählung:** In den 399 CLI-Rust-Dateien einschließlich Tests und Kommentaren ergeben wörtliche Treffer 1.874 `.unwrap()`, 262 `.expect(`, 123 `panic!`, 67 Wörter `unsafe`, 222 `let _ =` und 197 `.ok()`. Der Filter der Vorgabewerte 82/22/14 ist unbekannt. Die 61 `unsafe {`-Blöcke sind nachvollziehbar: 55 im Produktivpfad plus sechs in `links_task_tests.rs`, `shell_session/pty_test_transport.rs` und `vault/task_env.rs`. Hinzu kommen ein `unsafe extern`-Handler und fünf Worttreffer ohne Unsafe-Code. Produktive Blöcke: `C/os/terminal_unix.rs` 23, `C/os/terminal_windows.rs` 17, `C/os/linux_os.rs` 5, `C/os/windows.rs` 7, `M/os/linux_os.rs` 2, `M/os/windows.rs` 1. Geprüfte Grenzen: Initialisierung erst nach erfolgreichem Lesen der Terminalattribute, Signal-Pipe und Descriptor-Lebensdauer, Pufferlängen und getaggte Windows-Eingaberecords, Moduswechsel und Rückstellung, Protokoll-stdout. Kein aus der reinen Trefferzahl abgeleiteter Defekt. `M/jobs.rs:272–279` erwartet unmittelbar nach einem JSON-Objektliteral ein Objekt; `M/agent_route.rs:283–306` und `C/shell_session/local_transport.rs:46–56` sind Testpfade. Fehlerbefunde folgen den tatsächlich wirksamen Aufrufern, einschließlich impliziter Fehler bei stdout.
- **Gemeinsame Gegenprobe für jede ID:** Abgleich mit `docs/TODO.md` und `docs/ARCHITEKTUR.md`: Für die jeweils beanstandete Auswirkung fand sich keine bewusste Nutzerentscheidung oder Hardwaregrenze. Abweichungen zwischen einer gewollten Regel und ihrer fehlerhaften Ausführung sind unten getrennt. `docs/TODO.md:64` (E13: MCP darf Exec-, Terminal- und Bildschirmrechte mit `--yes` vergeben) ist **kein Befund**. Keine Empfehlung verlangt neue Freigaben, zusätzliche Eingaben, geänderte Standardrechte, eine Neuinstallation oder einen Protokollbruch. Die Fixvorschläge belassen existierende Datenformate und Aufrufe; Erweiterungen sind additiv. Die abschließende Triage verbleibt beim Gesamtmanager.

## Befunde nach P8

### R1-3-001 · Patch-Move löscht die Quelle vor der Veröffentlichung des Ziels

**Parameter:** P4.1, P5.2, P5.3 · **Schweregrad:** K0 (Blocker)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/server.rs:325–329` → `native/crates/cli/src/cli/mcp/patch_tool.rs:95–146,161–187` (`Plan::file`, `Plan::hunk`): Bei einem einzelnen `Update File` mit `Move to` steht die Quelle vor dem Ziel, ihr `current` wird `None`. `action` und `apply_guarded` (:197–203,268–330) durchlaufen genau diese Reihenfolge. `native/crates/cli/src/cli/mcp/patch_tool_publish.rs:112–134` (`remove`) löscht; erst danach erstellt `publish_guarded` (:40–108) Stage und Ziel.
- **Auslösepfad und Auswirkung:** Ein vorhandener Text wird auf einen bislang freien Namen verschoben. Scheitert die private Stage an einem vollen Datenträger oder ist das Ziel seit der Planung belegt, ist die Quelle bereits weg. Das Ziel enthält den Text nicht. Die Antwort nennt nur Teilerfolg und Fehler, keinen wiederherstellbaren Inhalt.
- **Absicherung und Abgrenzung:** Vollständige Hunk-Prüfung, Masken, Elternbindung und ETag sichern einzelne Pfade. `applied/failed/not_applied` macht die Reihenfolge sichtbar, stellt die Datei aber nicht wieder her. `docs/oberflaechen/dateisuche.md:40` fordert keine globale Patch-Transaktion; das Problem betrifft schon **eine** Verschiebung.
- **Kompatibler Fix und Abnahme:** Abhängige Quell-/Zielpaare gruppieren. Erst geschützt stagen, Zielzustand prüfen, veröffentlichen und verifizieren, dann die unveränderte Quelle entfernen. Für Ketten und Zyklen gesicherte Zwischenstände bis zur Bestätigung halten. Unabhängige Dateiresultate beibehalten. Bei Stage-, Kollisions- und Löschfehler bleibt mindestens eine verifizierte Fassung erhalten; keine parallele Fassung wird ersetzt.

### R1-3-002 · Rand-Leerzeichen ändern das Ziel einer Löschung

**Parameter:** P1.1, P3.1, P5.3, P6.2 · **Schweregrad:** K0 (Blocker)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/file_tools.rs:59–61,308–335` (`target_spec`, `remove`) → `native/crates/cli/src/cli/mcp/targets.rs:99–124,180–204` (`resolve_access`, `resolve_under`). Der dort aufgerufene Parser `native/crates/cli/src/cli/mcp/root_path.rs:85–100` (`place`) wendet `trim()` auf den gesamten Namen an. `native/crates/cli/src/cli/ops.rs:179–194` (`remove`) entfernt den so bestimmten Eintrag. Analog: `native/crates/cli/src/cli/mcp/agent_route.rs:51–53,98–102` (`Binding::map`), `native/crates/cli/src/cli/mcp/patch_tool.rs:59–65` (`spelling`), `native/crates/cli/src/cli/target.rs:365–372,392–408` (`join_under`) und `native/crates/cli/src/cli/sync_jobs/options.rs:420–439` (`location`).
- **Auslösepfad und Auswirkung:** Linux, gewöhnlicher lokaler Arbeitsordner, zwei reguläre Dateien `bericht` und `bericht␠` (␠ bezeichnet ein abschließendes U+0020). Das angegebene MCP-Ziel `bericht␠` wird zu `bericht`. Der Erfolg nennt den gekürzten Pfad; genau die nicht ausgewählte Datei fehlt.
- **Absicherung und Abgrenzung:** `Args::opt_string` erhält den Wert unverändert (`native/crates/cli/src/cli/mcp/args.rs:31–37`). Die Kürzung erfolgt **vor** Masken-, Projekt- und Wurzelschutz. Beide Geschwister liegen im erlaubten Verzeichnis. Auch eine spätere Prüfung auf unzulässige Endzeichen kann das bereits entfernte Zeichen nicht mehr sehen.
- **Kompatibler Fix und Abnahme:** Selektoren und Pfadanteile getrennt behandeln; nur syntaktische Felder normalisieren. Nicht darstellbare Namen eindeutig melden, nie still den gekürzten Nachbarn wählen. Vorhandene Locations nicht umschreiben. Abnahme: Name mit und ohne Leerzeichen bleibt bei Liste, Zugriff, Patch, Löschung und Sync-Auswahl unterscheidbar; leeres Ziel und `.` behalten die dokumentierte Bedeutung.

### R1-3-003 · `mv --conflict update` bewegt das Linkziel statt des Links

**Parameter:** P3.1, P4.1, P5.3, P6.1 · **Schweregrad:** K0 (Blocker)

- **Code-Beleg:** `native/crates/cli/src/cli/mod.rs:223,345–359` (`Command::Mv`) → `native/crates/cli/src/cli/update_copy.rs:23–33,66–103` (`run_cli`, `run`) ruft auch im Move-Modus `native/crates/cli/src/cli/link_paths.rs:31–50` (`source_root`) auf. Der aufgelöste lokale Pfad ersetzt `src`. `native/crates/cli/src/cli/transfer.rs:14–42` (`transfer_plan_as`) übernimmt nur den ursprünglichen Namen. `native/crates/cli/src/cli/update_copy.rs:106–159` bildet die Quellliste aus dem realen Ordner und entfernt ihn, sobald er leer ist.
- **Auslösepfad und Auswirkung:** Ein ausdrücklich ausgewählter lokaler Ordnerlink zeigt auf ein leeres Verzeichnis. Bei rekursivem Update-Move in einen getrennten Zielordner werden das Zielverzeichnis angelegt und bei leerer Liste unmittelbar Erfolg und `remove_dir` für den realen Quellordner erreicht. Der Link bleibt defekt zurück. Bei verschiebbaren Einträgen ist der reale Inhalt die Auftragsquelle.
- **Absicherung und Abgrenzung:** `native/crates/cli/src/cli/link_paths.rs:1–12` und die Hilfe unterscheiden Copy von Move. `native/crates/cli/src/cli/ops_move.rs:225–234` versucht im Normalpfad ein Rename des Links und lehnt den Kopierersatz ab. Dieser Zweig wird hier nicht erreicht; die Prüfung auf `EntryKind::Link` sieht erst das bereits aufgelöste Ziel. Der Fall benötigt keinen eingeschlossenen Backend-Root.
- **Kompatibler Fix und Abnahme:** Vor jedem Folgen einer Quelle nach Modus verzweigen. Den Link nur als eigenen Eintrag über den vorhandenen sicheren Rename-Pfad verschieben; für nicht vergleichbare Kollisionen die bestehende Link-Fehlermeldung nutzen. Kopierregel und reguläre Update-Moves beibehalten. Leeres und befülltes Linkziel müssen einschließlich Inhalt unverändert bleiben.

### R1-3-004 · Claude-Refresh kann parallel gespeicherte Nutzerfelder überschreiben

**Parameter:** P1.1, P4.1, P4.2 · **Schweregrad:** K0 (Blocker)

- **Code-Beleg:** `native/crates/cli/src/cli/plugin/claude.rs:11–13` und `native/crates/cli/src/cli/plugin/files.rs:365–372` rufen `write_claude` auf. `native/crates/cli/src/cli/plugin/files.rs:57–80,95–108` baut aus dem gelesenen Stand A die vollständige `.mcp.json`. Erst `native/crates/cli/src/cli/plugin/managed.rs:58–80,91–115,125–126` (`write_set`) sperrt und liest Stand B als `before`. `native/crates/cli/src/cli/plugin/files.rs:378–390,425–434` prüft nur `command` und `args`. `native/crates/cli/src/cli/plugin/managed.rs:20–47` (`replace`) schreibt den aus A erzeugten Inhalt über B.
- **Auslösepfad und Auswirkung:** Ein Editor speichert zwischen den beiden Lesevorgängen eine ergänzte Serverkonfiguration, etwa einen neuen `env`-Eintrag. Die zwei von se verwalteten Felder ändern sich nicht. Die Integration kann erfolgreich abschließen, während das neue Nutzerfeld verschwindet.
- **Absicherung und Abgrenzung:** Der Integrationslock koordiniert se-Schreiber, nicht den Editor. Beide Vorabvergleiche in `replace` vergleichen mit B, nicht mit der Merge-Basis A. `native/crates/cli/src/cli/plugin/batches_managed_task_tests.rs:13–62` prüft den Vergleich und die Feldzuständigkeit getrennt, nicht diesen Übergang.
- **Kompatibler Fix und Abnahme:** Merge aus exakt dem Snapshot erzeugen, der als `before` an `replace` geht, oder bei A ≠ B erneut auf B zusammenführen. Marker und Eigentumsbereich bleiben unverändert. Abnahme: Parallele Ergänzungen von `env`, `allowedTools` und eigenen Servern bleiben erhalten; bei geänderten verwalteten Feldern bleibt es beim bestehenden Konflikt.

### R1-3-005 · Die angekündigte lokale Update-Regel ist im dedizierten MCP-Move unerreichbar

**Parameter:** P2.4, P6.1, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `docs/oberflaechen/uebertragungen.md:13` und `native/crates/cli/src/cli/mcp/catalog.rs:196,280–291` (`transfer_tool`) bieten `move.file_conflict=update` für lokale Pfade an. `native/crates/cli/src/cli/mcp/transfer_tools.rs:64–95,116–157` (`start`) umschließt beide Seiten. `native/crates/cli/src/cli/mcp/project_guard.rs:113–127` (`guard_target`) bindet auch normale lokale Ziele; `native/crates/cli/src/cli/mcp/guarded_backend.rs:438–443` liefert `requires_backend_dispatch() == true`. `native/crates/cli/src/cli/update_copy.rs:94–103` (`run`) lehnt genau das ab.
- **Auslösepfad und Auswirkung:** Zwei reguläre lokale Dateien, Ziel älter, kein Projekt, kein Override der Ordnerregel. Die CLI kann die Regel ausführen, das direkte MCP-Werkzeug liefert „moves only between unguarded local paths“ statt des Update-Ergebnisses.
- **Absicherung und Abgrenzung:** `native/crates/cli/src/cli/mcp/mcp_protect_worker_tests.rs:164–189` verlangt ausdrücklich die sichere Ablehnung durch den heutigen Guard, `native/crates/cli/src/cli/update_copy_tests.rs:116–144` prüft den Erfolg ohne ihn. Beanstandet wird nicht die Ablehnung eines ungesicherten Ausführungspfads, sondern die im Katalog und im Oberflächenvertrag zugesagte, unter diesen Bedingungen fehlende Funktion für lokale Paare. Ein CLI-Aufruf ist kein Ersatz für die beworbene Tool-Funktion.
- **Kompatibler Fix und Abnahme:** Bis ein geschützter Pfad verfügbar ist, die Einschränkung ausdrücklich im Katalog und vor dem Jobstart melden. Die Update-Entscheidung mit backendgebundener Veröffentlichung und geschütztem Entfernen verbinden. Den Guard nicht abstreifen. Erwartet: gleich, Ziel neuer, Quelle neuer und gleichzeitig verschieden groß liefern dieselben Entscheidungen und Zähler wie die CLI; fremde Backends und verweigerte Mutationen bleiben ausgeschlossen.

### R1-3-006 · Neue benannte Exec-Sitzung verliert den Share-Arbeitsordner

**Parameter:** P1.3, P6.1, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/root_tool.rs:81–95` (`exec_home`) trennt Peer und `share_path`. `native/crates/cli/src/cli/mcp/exec_tool.rs:110–145,178–186,204–245` (`start`, `run_remote`, `RemoteHome::plain`, `root_home`) übernimmt bei neuer benannter Sitzung nur den Peer. `native/crates/cli/src/cli/mcp/exec_session_job.rs:86–112` (`open_port`) und `native/crates/cli/src/cli/shell_session/target_spec.rs:95–118` setzen dadurch kein `share_cwd`; `native/crates/cli/src/cli/shell_session/transports.rs:109–113,342` leitet den leeren Wert weiter.
- **Auslösepfad und Auswirkung:** Ein Arbeitsziel zeigt auf einen Unterordner einer Share-Freigabe. Der erste `exec` ohne `target` und `cwd`, aber mit neuem Sitzungsnamen, startet nicht mit diesem Share-Ordner als Vorgabe. Bei vom Ordner abweichendem Standardverzeichnis des Peers beziehen sich relative Dateinamen auf den falschen Ort.
- **Absicherung und Abgrenzung:** Für **bereits offene** Sitzungen gibt es einen eigenen Zweig. Für Einzelbefehle und `shell` ist die Übersetzung vorhanden (`native/crates/cli/src/cli/mcp/shell_tool.rs:151–156,302–310`). `native/crates/cli/src/cli/mcp/root_tool.rs:140–146` behauptet generell fehlende Unterstützung, entgegen Plugin:176–180 und `native/crates/cli/src/cli/mcp/catalog.rs:202,208,214`.
- **Kompatibler Fix und Abnahme:** Beim ersten Öffnen dasselbe `root_home` verwenden, beim Wiederverwenden das aktuelle Verzeichnis erhalten. Hinweis an Capability und tatsächlichen Fall binden. Abnahme: erster Aufruf im Share-Ordner, relative Unterordner korrekt, expliziter absoluter Pfad respektiert, späterer Verzeichniswechsel bleibt erhalten; klare bestehende Ablehnung bei alten Peers.

### R1-3-007 · Argumentfehler wird erst nach Start oder Abbruch des Jobs erkannt

**Parameter:** P4.1, P5.2, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/server.rs:93–123,147–160,290–324,376–384` (`call_tool`, `dispatch`) ruft zuerst `start` und danach `started_job_answer` auf. `native/crates/cli/src/cli/mcp/replace_tool.rs:215–233,282–337` (`call`, `start`) startet den Worker ohne Auslesen der Seitenparameter. `native/crates/cli/src/cli/mcp/job_view.rs:22–47` prüft erst jetzt `wait_seconds` und `max_bytes` mit `native/crates/cli/src/cli/mcp/args.rs:48–63` (`opt_u64`). `cancel_tool` (:149–163) setzt den Abbruch vor dem Parsen des Wartewerts.
- **Auslösepfad und Auswirkung:** Ein nicht lokal schemavalidierender Client übermittelt bei einer sonst gültigen Ersetzung die Wartezeit als Text statt Zahl. Der Server meldet einen Argumentfehler ohne Job-ID, obwohl die Arbeit bereits gestartet wurde. Bei `job_cancel` kann ein entsprechend fehlerhafter Aufruf den Job bereits gestoppt haben.
- **Absicherung und Abgrenzung:** Der Katalog beschreibt Integer, der eigene Handler erhält ein JSON-Objekt. Maskenaufbereitung, Namensprüfung, Projektfreigabe und `agent_route::admit` validieren die Seitenparameter nicht. Bei Parsefehler greift der spätere Zweig `ClientCancelled` nicht. Es wird nicht behauptet, dass jeder Client fehlerhafte Felder sendet.
- **Kompatibler Fix und Abnahme:** Warte- und Seitenoptionen einmal vor Jobanlage, Worker-Übergabe und Abbruch typisieren. Dieselben validierten Werte für die Antwort verwenden. Abnahme: Feldfehler ergibt keine Mutation, keinen zusätzlichen Job, keinen Abbruch; gültige Werte einschließlich Null-Wartezeit behalten ihr Verhalten.

### R1-3-008 · Fehlgeschlagener Worker-Start hinterlässt einen dauerhaft laufenden Job

**Parameter:** P1.4, P4.2, P4.4, P5.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/jobs.rs:348–385` (`JobRegistry::create_with`) trägt den Job ohne Ende mit Operation-Guard ein. `spawn_worker` (:421–438) reicht den Thread-Startfehler nur zurück. `native/crates/cli/src/cli/mcp/exec_ssh_job.rs:64–75,151–190` und `native/crates/cli/src/cli/mcp/exec_share_job.rs:132–162` verlassen zudem nach Registrierung bei fehlgeschlagenem stdin/EOF vor dem Worker den Startpfad. `native/crates/cli/src/cli/mcp/agent_route.rs:241–246` blockiert Sichtwechsel, solange ein Job ohne Ende existiert.
- **Auslösepfad und Auswirkung:** Ist beim Start eines Transfers kein weiterer Worker-Thread verfügbar, erhält der Aufrufer einen Startfehler. In `job_status` bleibt der Eintrag `running`. Selbst nach Entlastung des Systems kann die Sitzung nicht zur nächsten Projektsicht wechseln. Derselbe Zustand entsteht bei geschlossenem Eingabekanal vor dem Exec-Worker.
- **Absicherung und Abgrenzung:** `catch_unwind` läuft nur **im** erzeugten Thread. `Job::cancel` (:147–152) setzt Flag und Control, aber nicht das Ende. `finish` (:238–255) würde die Operation freigeben. `native/crates/cli/src/cli/mcp/cli_tool.rs:97–123` deckt nur einige Vorstufen des CLI-Kindes ab.
- **Kompatibler Fix und Abnahme:** Registrierung bis zur erfolgreichen Worker-Übergabe durch einen Start-Guard sichern. Bei Fehler Kanal und gestartetes Kind geordnet beenden, `Failed` samt Ursache setzen und Operation freigeben. Abnahme: Thread- und EOF-Fehler hinterlassen keinen laufenden Eintrag; gültige IDs, bestehende Statuswerte und reguläre Worker bleiben erhalten.

### R1-3-009 · Wartender Sitzungsauftrag lässt sich hinter einem Dauerbefehl nicht abbrechen

**Parameter:** P4.2, P4.3 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/shell_registry.rs:54–75` (`get_or_open_with`) liefert denselben Port. `native/crates/cli/src/cli/mcp/exec_session_job.rs:64–80,114–130,160–207` (`start_with`, `run`) hält `exec_lock` bis nach `sink.wait()`. Der nächste Worker kommt vor dem Lock weder zu `set_control` noch zur Timeout-Einrichtung. `native/crates/cli/src/cli/mcp/jobs.rs:137–159` (`cancel`) findet dann kein Control.
- **Auslösepfad und Auswirkung:** Befehl A läuft in der Sitzung ohne Zeitlimit. B ist als Job in derselben Sitzung registriert und wartet. `job_cancel` für B markiert nur das Flag. Solange A läuft, bleibt B sichtbar laufend, auch nach Rückkehr des Abbruchaufrufs.
- **Absicherung und Abgrenzung:** Die vorgeschriebene Serialisierung ist sinnvoll. Plugin:597–600 definiert aber den sitzungsweiten Abbruch. `native/crates/cli/src/cli/mcp/job_view.rs:149–163` begrenzt nur das Warten des RPC. Die nachgestellte Prüfung in `run` verhindert einen späteren Befehl, löst die aktuelle Blockade nicht.
- **Kompatibler Fix und Abnahme:** Abbrechbare Warteschlange pro Port, Control für die richtige Port-Generation vor Eintritt und kurzen Zustandslock für Prüfung und Fortschreibung verwenden. Keine parallelen Befehle zulassen. Abnahme: wartender Abbruch erreicht das vereinbarte Sitzungsende, auch wenn A nicht von selbst endet; kein verspätetes Signal trifft die Folgesitzung.

### R1-3-010 · Timeout-Threads überdauern abgeschlossene Befehle; Startfehler bleiben teils unsichtbar

**Parameter:** P3.5, P4.2, P4.3, P5.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/exec_session_job.rs:193–205,300–313` (`run`, `try_timeout_cancel`), `native/crates/cli/src/cli/mcp/shell_tool_local.rs:153–166` (`execute`) und `native/crates/cli/src/cli/mcp/exec_ssh_job.rs:170–190` (`arm_timeout`) erzeugen je Befehl einen Thread, der die gesamte Frist schläft. Die ersten beiden Aufrufer verwerfen den Rückgabewert von `spawn`.
- **Auslösepfad und Auswirkung:** Viele kurze Befehle mit vorsorglich langer Frist beenden ihre Arbeit sofort, die Timer-Threads samt gehaltenen Referenzen bleiben bis Fristende. Ist danach die Thread-Grenze erreicht, läuft ein bereits gestarteter lokaler oder benannter Befehl trotz bestellter Frist ohne diesen Timer.
- **Absicherung und Abgrenzung:** Die Prüfung von `finished` bzw. `job.end()` vermeidet späte Abbrüche erst nach dem Aufwachen. Kein Jobende weckt den Timer. SSH reicht den Startfehler weiter, was die ergänzende Aufräumfrage 008 auslöst.
- **Kompatibler Fix und Abnahme:** Abbrechbare Fristverwaltung an das Jobende koppeln, beispielsweise mit gemeinsamem Timer und Abschlussbenachrichtigung. Bei Einrichtungsausfall den gestarteten Auftrag kontrolliert beenden und Fehler melden. Abnahme: nach kurzen Befehlen keine wartenden Frist-Threads pro erledigtem Job, langer Befehl endet fristgerecht, kein Signal für den Nachfolger.

### R1-3-011 · Abgeschlossene Jobs beschädigen gültiges UTF-8 an Seitengrenzen

**Parameter:** P5.3, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/job_view.rs:191–227` (`job_value`) übergibt bei Textströmen `ended` an `native/crates/cli/src/cli/mcp/spool.rs:169–193` (`text_page`), nicht das Erreichen des Streamendes. `native/crates/cli/src/cli/mcp/response.rs:24,104–118` erlaubt 1.024 Byte, `native/crates/cli/src/cli/mcp/cli_tool.rs:91–95` erzeugt zwei Ströme.
- **Auslösepfad und Auswirkung:** Ein beendeter CLI-Job liefert auf stdout 511 ASCII-Bytes, danach `ä` und einen Zeilenumbruch. Bei ausdrücklich gewählten 1.024 Byte und damit 512 Byte je Strom endet Seite 1 innerhalb des Umlauts. `lossy=true` und `next_offset=512` verbrauchen das erste Byte, Seite 2 beginnt mit einem alleinstehenden Fortsetzungsbyte. Zusammenfügen stellt das Zeichen nicht wieder her.
- **Absicherung und Abgrenzung:** `text_page` hält das unvollständige Zeichen nur bei noch nicht erreichtem Ende zurück. Für `matches` berechnet `job_value` bereits die richtige Endbedingung. Die vollständigen Spool-Bytes allein verhindern den Fehler in der Antwort nicht.
- **Kompatibler Fix und Abnahme:** Abschluss des Jobs **und** Ende des gelesenen Fensters mit der Streamlänge vergleichen. Byte-Offsets und Bedeutung von `lossy` beibehalten. Abnahme: gültige 2-, 3- und 4-Byte-Zeichen über Seiten exakt zusammensetzen; tatsächlich ungültige Endbytes bleiben gekennzeichnet.

### R1-3-012 · Großer JSON-Treffer blockiert die gesamte nachfolgende Trefferliste

**Parameter:** P4.3, P5.3, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/search.rs:150–153` (`hit_json`) enthält Vollpfad und relativen Pfad. `native/crates/cli/src/cli/mcp/search_tool.rs:72–84,123–154` schreibt JSON-Zeilen in `hits`. Auch `native/crates/cli/src/cli/mcp/grep_tool.rs:153–161,211–230` nutzt diesen Strom für JSON. `native/crates/cli/src/cli/mcp/job_view.rs:205–218,240–256` (`hits_page`) setzt die Menge konsumierter Bytes ohne Zeilenende auf null.
- **Auslösepfad und Auswirkung:** Ein einzelner Treffer in mehrfach verschachtelten Ordnern mit 600 Byte relativem Pfad überschreitet durch die doppelte Pfadangabe ein gültiges Seitenbudget von 1.024 Byte. Die Antwort enthält leere `items` und denselben `next_offset`. Wiederholung mit der angegebenen Position erreicht weder diesen noch folgende Treffer.
- **Absicherung und Abgrenzung:** Das Fenster ist begrenzt. Die Teilzeilenbehandlung :261–275 gilt ausschließlich für `matches`. Der vorhandene Prüffall :316–320 beginnt mit vollständigen Treffern. Der Client erfährt nicht, dass die leere Seite unvollständig ist.
- **Kompatibler Fix und Abnahme:** Wenn kein vollständiger Datensatz ins volle Fenster passt, explizite Größeninformation mit Fortsetzungsweg liefern; für Datensätze über dem Clientlimit begrenzte, rekonstruierbare Fragmente ergänzen. Keine defekte JSON-Zeile still überspringen. Abnahme: endlicher Fortschritt ohne Trefferverlust, normales `items`-Format unverändert.

### R1-3-013 · MCP-`se` meldet erfolgreichen Abschluss trotz verlorener Ausgabe

**Parameter:** P4.1, P5.2, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/cli_tool.rs:124–174,198–231` (`start`, `capture`, `copy_stream`) beendet die Leser bei Pipe- oder Append-Fehler ohne Fehlerwert und verwirft `join`-Ergebnisse. `native/crates/cli/src/cli/mcp/jobs.rs:194–206,238–255` (`append`, `finish`) speichert den frühen Fehler nicht. `native/crates/cli/src/cli/mcp/mask_layer_stream.rs:51–92,110–128` und `native/crates/cli/src/cli/mcp/spool.rs:87–112` erlauben einen erfolgreichen leeren Abschluss-Flush.
- **Auslösepfad und Auswirkung:** Ein kurzer CLI-Befehl hat sein JSON bereits erfolgreich in die Pipe geschrieben. Die Sitzungsplatte ist beim Speichern voll. Ohne nachlaufende Maskenbytes wird der Job mit `completed`, Exit-Code 0 und unvollständiger oder leerer Ausgabe gemeldet.
- **Absicherung und Abgrenzung:** Der Eingabeschreiber propagiert Fehler. Die Leser tun das nicht. Die Abschlussprüfung erfasst nur den letzten Flush. Das widerspricht dem vollständigen Mitschnitt aus Plugin:415–419 und der Zusage in `Job::append`.
- **Kompatibler Fix und Abnahme:** Leserfehler je Strom dauerhaft speichern und beim Join auswerten. Kind geordnet weiter auslesen oder stoppen, Teilausgabe kennzeichnen und tatsächlichen Prozesscode neben `failed` erhalten. Abnahme: voller Datenträger und Pipe-Lesefehler ergeben niemals einen vollständigen Erfolgsstatus. Ein normaler fachlicher Exit-Code ungleich null bleibt ein ausgeführter Befehl.

### R1-3-014 · Zurückgespiegelte Gateway-Kennung wechselt die Bridge-Sitzung

**Parameter:** P1.3, P3.3, P4.2, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/mcp-http-bridge/session-pool.mjs:134–167,170–202` (`resolveSessionTarget`, `_acquireEntry`) wählt beim alleinigen Gateway-Header den Schlüssel `gw:g`, meldet jedoch `g` zurück. `native/mcp-http-bridge/http-bridge.mjs:272–283` setzt dies als `Mcp-Session-Id`. Beim Echo hat der MCP-Header Vorrang und erzeugt `mcp:g`. Auch `deleteSession` (`native/mcp-http-bridge/session-pool.mjs:291–302`) verwendet diese Auflösung.
- **Auslösepfad und Auswirkung:** Ein Gateway setzt in einer Anfrage mit `X-Hub-Gateway-Session` ein Arbeitsziel. Der Client übernimmt die Antwortkennung zusätzlich zum fortgeführten Gateway-Header. Der Folgeaufruf hat eine neue Sitzung ohne dieses Ziel. DELETE mit der zurückgegebenen Kennung trifft nicht den ursprünglichen Eintrag.
- **Absicherung und Abgrenzung:** Die Headerpräzedenz in Plugin:877–881 ist gewollt. Sie löst weder die Zuordnung des ausgegebenen Werts noch den Namensraumwechsel. `__default__` besitzt einen expliziten Rückweg, Gateway-Kennungen nicht. Bei fortlaufendem CH-Header greift dessen Vorrang.
- **Kompatibler Fix und Abnahme:** Eine rückauflösbare, kollisionsfreie Antwortkennung an den Sitzungsdatensatz binden und bestehende Gateway-Zugriffe weiter unterstützen. Keine globale Gleichsetzung von CH-, Gateway- und MCP-Namensräumen. Abnahme: Setzen, Anzeigen, Jobstatus und DELETE treffen trotz Echo dieselbe Sitzung; explizit getrennte Sitzungen bleiben getrennt.

### R1-3-015 · Bridge verdrängt laufende Hintergrundjobs als inaktive Sitzungen

**Parameter:** P4.2, P4.3, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/mcp-http-bridge/session-pool.mjs:179–220,223–235,261–288` (`_acquireEntry`, `_pickLruIdleKey`, `reapIdle`, `execute`) zählt nur laufende RPCs und ausstehende Child-Antworten. Nach `native/crates/cli/src/cli/mcp/job_view.rs:22–47` ist ein Auftrag mit `wait_seconds=0` noch aktiv, sein RPC aber beendet. `native/mcp-http-bridge/stdio-child.mjs:413–480` (`shutdown`) schließt stdin; `native/crates/cli/src/cli/mcp/server.rs:476–497` → `native/crates/cli/src/cli/mcp/session.rs:83–97` (`close`) bricht laufende Jobs ab.
- **Auslösepfad und Auswirkung:** Poolgröße zwei mit vorgewärmtem Default und einer expliziten Sitzung A. A startet eine längere Kopie und erhält sofort die Job-ID. Bei Ankunft von B wird A gegenüber dem ungenutzten Default als Opfer bevorzugt. Die Kopie wird abgebrochen, ihr Status ist über ein neu erzeugtes Kind nicht wiederherstellbar.
- **Absicherung und Abgrenzung:** `inFlight` und `pendingCount` schützen nur offene Requests. Plugin:882–890 verspricht Verdrängung inaktiver Sitzungen und 503 bei belegtem Pool. Explizites DELETE und Shutdown sind hier nicht der Auslöser.
- **Kompatibler Fix und Abnahme:** Bei der Kandidatenauswahl laufende Jobs separat berücksichtigen, etwa per sitzungsgebundener Aktivitätsmeldung oder begrenztem, gegen Rennen gesichertem Jobstatus-Abgleich. Tatsächlich freien Default zuerst nutzen, sonst 503. Abnahme: laufende Hintergrundarbeit bleibt beobachtbar, beendete inaktive Sitzungen sind weiter verdrängbar, DELETE und Shutdown funktionieren.

### R1-3-016 · HTTP-Frist verwirft die RPC-Zuordnung, nicht den noch wartenden Auftrag

**Parameter:** P4.2, P4.3, P5.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/mcp-http-bridge/http-bridge.mjs:45,303–308` setzt die Standardfrist auf 180 s. `native/mcp-http-bridge/stdio-child.mjs:303–319,370–379,409–410` (`_rawCall`, `handleRpc`) löscht beim Ablauf den Pending-Eintrag und lehnt das Promise ab. Die Weiterleitung von `notifications/cancelled` benötigt genau diese Zuordnung. `native/mcp-http-bridge/session-pool.mjs:285–288` senkt `inFlight`.
- **Auslösepfad und Auswirkung:** Eine länger als drei Minuten dauernde Kopie mit einer über der Bridge-Frist liegenden ersten Wartezeit und entsprechend längerer Clientfrist liefert HTTP 500 statt der erwarteten Job-ID. Das Kind erhält kein Abbruchsignal aus diesem Timeout. Der ursprüngliche Aufruf kann weiterlaufen; seine späte Antwort wird nicht mehr zugeordnet.
- **Absicherung und Abgrenzung:** `native/crates/cli/src/cli/mcp/job_view.rs:39–47` sieht Abbruch des gerade gestarteten Jobs bei Client-Cancellation vor. `native/crates/cli/src/cli/mcp/server.rs:331–351` hat für Projektoperationen ebenfalls einen Cancellation-Wächter. Der Timer löst beide Wege nicht aus. Ein Fristfehler belegt weder Erfolg noch Rücknahme der Mutation.
- **Kompatibler Fix und Abnahme:** Vor Freigabe der Zuordnung gezielt die bestehende Cancellation für die interne RPC-ID senden, Übergang bis zur Beendigung begrenzt verfolgen und einen ungewissen Abschluss ausdrücklich melden. Keine automatische Wiederholung. Abnahme: Startaufruf erhält seinen Abbruch, ein reiner `job_status`-Timeout lässt den beobachteten Job wie in `native/crates/cli/src/cli/mcp/job_view.rs:99–102` vorgesehen weiterlaufen.

### R1-3-017 · Normale Sync-Setups: Version zurückholen und konkreten Konflikt lösen fehlen

**Parameter:** P6.1, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `docs/oberflaechen/einstellungen.md:158,236` benennt die GUI-Aktionen; `native/crates/gui/src/app/core/settings_ui.rs:126–129` öffnet die Setup-Verwaltung. `native/crates/cli/src/cli/sync_jobs.rs:58–98,155–198` (`Command`, `run`) und `native/crates/cli/src/cli/sync_requests.rs:11–54` enthalten weder Versionswiederherstellung noch Einzelkonfliktlösung. `native/crates/cli/src/cli/mcp/catalog.rs:62–95` bietet kein ergänzendes Sync-Tool; `native/crates/cli/src/cli/mcp/status_tools.rs:61–72` (`sync_summary`) verweist auf `se sync`.
- **Auslösepfad und Auswirkung:** Für ein eigenes reguläres Setup mit gespeicherter älterer Version oder ungelöstem Dateikonflikt kann der Benutzer im Terminal bzw. über MCP zwar vergleichen und einen Lauf anfordern, die konkrete Version oder Konfliktseite aber nicht als Setup-Aktion auswählen.
- **Absicherung und Abgrenzung:** `docs/TODO.md:144` ist ein offener Auftrag, keine Produktgrenze. Die dort ebenfalls genannten Vorgänge Ausführen, Vergleichen und Sicherheitsstopp bestätigen sind im aktuellen Code vorhanden. Weder die gespeicherte Konfliktstrategie noch `vault resolve` oder die Projektauflösung bearbeiten diesen regulären Einzelkonflikt.
- **Kompatibler Fix und Abnahme:** Additive Listen-, Wiederherstellungs- und Auflösungsaktionen an dieselben fachlichen Dienste wie die GUI anbinden, mit stabilen IDs, JSON und Live-Kandidaten. Vorhandene Backup-, Sperr-, Versions- und Konfliktregeln unverändert durchlaufen. Abnahme: exakt ausgewählte Datei und Version, gleiche Konfliktentscheidung wie in der GUI, keine Baseline-Fortschreibung bei Fehler.

### R1-3-018 · Quick Share meldet einen Abbruch ohne Bestätigung des Dienstes

**Parameter:** P4.3, P5.2, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/quickshare.rs:157–162,257–268` führen wartende Annahme bzw. Senden zu `wait_for_transfer` (:271–307). Bei Strg+C verwirft Zeile 282 den Fehler von `quickshare_cancel_transfer` und meldet „Übertragung abgebrochen“. Bei Timeout wird der Abbruchfehler ebenfalls verworfen. `native/crates/cli/src/cli/quickshare_output.rs:11–14` definiert Code 3 für Ablehnung oder Abbruch.
- **Auslösepfad und Auswirkung:** Bricht während des Wartens die IPC-Verbindung ab und wird Strg+C verarbeitet, fehlt jede Bestätigung des Dienstes. Trotzdem steht ein abgeschlossener Abbruch auf stderr. Auch im JSON-Modus fehlt eine eindeutige Zustandsauskunft. Ob der Transfer endete, ist dann unbekannt.
- **Absicherung und Abgrenzung:** Die direkte Aktion `Cancel` (:169–172) propagiert Fehler. Im Interrupt-Zweig wird nicht einmal der nächste Snapshot gelesen. Bei Zeitüberschreitung ist die Wartefrist korrekt gemeldet, der Ausgang der Stop-Anforderung fehlt.
- **Kompatibler Fix und Abnahme:** Antwort bzw. Fehler der Abbruchanforderung auswerten. Bestätigtes Ende, angeforderten Abbruch und unbekannten Ausgang mit Transfer-ID sowie Hinweis auf `quickshare transfers` trennen. Code 3 für bestätigten Abbruch erhalten, echten IPC-Fehler über den vorhandenen Fehlerpfad melden. Abnahme: keine Erfolgsaussage bei unterbrochenem IPC.

### R1-3-019 · Ausgabefehler in `ls` und `stat` können statt eines CLI-Fehlers eine Panic auslösen

**Parameter:** P5.1, P5.2, P6.2 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/view_cmds.rs:8–21` → `native/crates/cli/src/cli/ops.rs:9–23,39–55` (`list`, `stat`): `println!` schreibt ohne falliblen Rückgabewert. `native/crates/cli/src/cli/mod.rs:276–289` (`run`) übersetzt nur `Err` in stderr und Code 1, `native/src/bin/se.rs:89` übernimmt den Rückgabecode.
- **Auslösepfad und Auswirkung:** Bei einer großen flachen Liste beendet ein nachgeschalteter Leser die Pipe vor dem letzten Ausgabeblock. Schlägt das nächste Schreiben mit BrokenPipe fehl, löst die Druckroutine eine Panic aus. Eine volle umgeleitete Ausgabe hat denselben Fehlerpfad. K1 wegen der erforderlichen I/O-Fehlerbedingung.
- **Absicherung und Abgrenzung:** Der `Result`-Rückgabetyp erfasst nur Fehler der Auflistung und Stat-Abfrage. `cat_observed` in `native/crates/cli/src/cli/ops.rs:62–77` behandelt Schreiben und Flush bereits fallibel. `catch_unwind` der MCP-Worker läuft nicht im CLI-Kindprozess.
- **Kompatibler Fix und Abnahme:** Falliblen gesperrten Writer mit explizitem Flush einsetzen, BrokenPipe wie bei der etablierten CLI-Ausgabe einordnen und Schreibursachen kontrolliert melden. Abnahme: keine Panic bei früh geschlossenem Leser oder vollem Ziel; erfolgreiche Textausgabe bleibt bytegleich.

### R1-3-020 · Fehler einer Verbindung wartet auf die Anmeldung einer unabhängigen Verbindung

**Parameter:** P4.2, P4.3, P4.4 · **Schweregrad:** K1 (Hoch)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/targets.rs:333–357` (`open`) öffnet eine gespeicherte Verbindung in `native/crates/cli/src/cli/mcp/tab_cache.rs:29–47` (`get_or_open`) unter Slot-Mutex. `native/crates/cli/src/cli/mcp/file_tools.rs:137–144` (`stat`) → `native/crates/cli/src/cli/mcp/targets.rs:298–328` (`io_error`, `evict`) → `native/crates/cli/src/cli/mcp/tab_cache.rs:51–68` (`evict_where`) nimmt blockierend jeden Slot, bevor das Backend verglichen wird.
- **Auslösepfad und Auswirkung:** Eine langsame SFTP-Anmeldung A läuft, während für eine bereits gecachte Verbindung B ein Verbindungsabbruch gemeldet wird. Die Rückgabe des Fehlers B wartet auf A, obwohl A kein Backend von B besitzt. Der Aufrufer sieht die Ursache erst nach Ende der Anmeldung.
- **Absicherung und Abgrenzung:** Der globale Cache-Lock wird früh freigegeben, die Einzel-Locks aber nicht. `classify` (:100–112) wählt bei ConnectionReset direkt Eviction. Die gemeinsamen Lese-Permits in `native/crates/cli/src/cli/mcp/agent_route.rs:212–223` lassen die gleichzeitigen Aufrufe zu. Kein Nachweis eines dauerhaften Deadlocks, sondern konkrete gegenseitige Verzögerung.
- **Kompatibler Fix und Abnahme:** Öffnungszustand und fertiges Handle trennen. Öffnen außerhalb des Mutex, pro Schlüssel ein gemeinsames laufendes Ergebnis, gezielte Invalidierung fertiger Handles mit Identitäts-/Generationsprüfung. Abnahme: B antwortet trotz pausierter Anmeldung A; gleichzeitiges Öffnen desselben Schlüssels bleibt zusammengefasst und ein neuer Login wird nicht verworfen.

### R1-3-021 · Eigene Sync-Jobs verlieren Koordinationshinweise in JSON

**Parameter:** P5.2, P6.1, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/sync_jobs.rs:202–215,236–249` (`list`, `print_job`) wertet `partner::held_reason` bzw. `partner::own_notes` nur im Textzweig aus. `native/crates/cli/src/cli/sync_jobs/output.rs:13–26,29–104,127–141` (`job_value`, `job_value_impl`, `list_json`) enthält diese Ergebnisse nicht.
- **Auslösepfad und Auswirkung:** Ein eigener Job wartet auf die Bestätigung der Gegenseite. Die Textausgabe erläutert die Zurückstellung; ein Agent mit `sync list --json` bzw. `sync show --json` erhält nicht dieselbe Begründung aus der Partnerkoordination.
- **Absicherung und Abgrenzung:** Der serialisierte `JobState` ersetzt die zusätzlichen Abfragen nicht. `native/crates/cli/src/cli/sync_partners.rs:202–234` setzt `hold` ausdrücklich für die Partnerzeile. `native/crates/cli/src/cli/mcp/status_tools.rs:63–72` meldet lediglich Anzahl und Verweis. `docs/oberflaechen/sync-gegenstuecke.md:23` verlangt die Rückmeldung eigener Setups.
- **Kompatibler Fix und Abnahme:** Koordinationsinformationen einmal ermitteln und eigene Listen-/Detailantworten um optionale Felder für Grund und Hinweise ergänzen. `partner_settings` und Wire-Format unverändert halten. Abnahme: gleicher Grund und gleiche Hinweise wie im Text; bei nicht zurückgestelltem Job kein falscher Warnwert.

### R1-3-022 · Sync-Aktionen und Hintergrundsteuerung bieten keine einheitliche JSON-Antwort

**Parameter:** P6.1, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/sync_jobs.rs:75–114,188–194,270–283` (`Command`, `JobArgs`, `set_enabled`) kennt für `run`, `cancel`, `confirm`, `remove`, `enable` und `disable` kein `--json`. `native/crates/cli/src/cli/sync_requests.rs:11–76,133–144` ruft `queue` für diese Partneraktionen mit `false` auf. `native/crates/cli/src/cli/background.rs:38–85,94–128,134–147` (`Command`, `run`) hat für `enable`, `disable`, `cadence`, `pause`, `resume` und `log` nur Text.
- **Auslösepfad und Auswirkung:** Ein Agent fordert einen Partnerlauf an und will dessen Request-ID speichern. `sync edit --json` liefert diese strukturiert, `sync run` nur als Teil einer formatierten Textzeile. Bei einer automatisierten Pause des Hintergrunddienstes gilt dasselbe für die gemeldete Restpause.
- **Absicherung und Abgrenzung:** Der allgemeine MCP-Aufruf kapselt CLI-Text, strukturiert aber nicht den fachlichen Inhalt. Ein nachträglicher Status ist nicht die Bestätigung einer bestimmten Anforderung. Der vorhandene JSON-Zweig in `queue` belegt die mögliche Unterscheidung.
- **Kompatibler Fix und Abnahme:** Option additiv für die genannten Aktionen durchreichen, lokale Anwendung, Warteschlange und reine Anzeige deutlich unterscheiden. Für Partner vorhandene `request_id` wiederverwenden. Abnahme: Standardtext und Exit-Codes unverändert; jede JSON-Antwort ist eindeutig der ausgelösten Aktion zuzuordnen.

### R1-3-023 · Flache Dateiliste, Metadaten und Übertragungsentscheidungen fehlen als CLI-JSON

**Parameter:** P5.3, P6.1, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/ops_args.rs:8–29,31–91` (`PathArg`, `LsArgs`, `CopyArgs`, `MoveArgs`) bindet `ls --json` an Rekursion und bietet keine JSON-Option für `stat`, `cp`, `get`, `put` und `mv` (`native/crates/cli/src/cli/mod.rs:212–225`). `native/crates/cli/src/cli/view_cmds.rs:8–21` ruft `native/crates/cli/src/cli/ops.rs:9–55` (`list`, `stat`) mit Tab-/Zeilentext auf. `native/crates/cli/src/cli/update_copy.rs:21–43` (`run_cli`) verteilt Entscheidungen und Ziel auf stderr und stdout.
- **Auslösepfad und Auswirkung:** Bei Namen mit Tabulatoren oder Zeilenumbrüchen ist die flache Textliste kein eindeutiger Datensatzstrom. Bei Update-Transfers muss ein Auswerter die Zähler aus Meldungen extrahieren, obwohl die MCP-Antwort sie als Felder kennt.
- **Absicherung und Abgrenzung:** `docs/oberflaechen/explorer.md:10` beschreibt die Einschränkung korrekt, nennt aber keine technische Notwendigkeit. `ls -R` ändert Umfang und Kosten. `native/crates/cli/src/cli/mcp/file_tools.rs:41–57,72–144` und `native/crates/cli/src/cli/mcp/transfer_tools.rs:178–205` besitzen strukturierte Ergebnisse für die direkten Werkzeuge, nicht für das Terminal.
- **Kompatibler Fix und Abnahme:** Optionale strukturierte Antworten mit Metadaten, Auslassungen, Ziel, behaltenen Verzeichnissen und Regelzählern aus denselben Fachwerten liefern. Abnahme: flache Liste ohne Unterbaumzugriff, Sonderzeichen verlustfrei, identische Entscheidungen; bisherige Textspalten, `-R --json` und Exit-Codes bleiben stabil.

### R1-3-024 · Codex-Installation verschweigt im Text einen fehlgeschlagenen Hook-Schritt

**Parameter:** P5.2, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/plugin/codex_hooks.rs:23–31,76–103,114–120` (`hooks_table`, `apply`, `apply_event`) liefert bei inkompatibler vorhandener Hook-Struktur einen Konflikt. `native/crates/cli/src/cli/plugin/codex.rs:219–226,261–267` (`configure`) legt diesen unter `hook.error` ab und meldet `installed:true`. `native/crates/cli/src/cli/plugin.rs:184–203,255–285` (`run`, `print`) berücksichtigt im Text nur `error` der obersten Ebene, den Installationswert und `next`.
- **Auslösepfad und Auswirkung:** Bei auffindbarer Codex-CLI und einer lesbaren TOML-Datei mit einer Hook-Gruppe, die kein Array von Tabellen ist, kann der MCP-Eintrag gelingen, die Hook-Integration aber scheitern. Die normale Ausgabe meldet nur „installed“ mit Neustarthinweis. Das Teilproblem ist erst in JSON sichtbar.
- **Absicherung und Abgrenzung:** Die Trennung von Registrierung und Hook ist ausdrücklich beabsichtigt. `apply` bearbeitet zunächst eine Kopie. Weder der unveränderte Hook-Teil noch die anschließende Serverprüfung ersetzen die fehlende Rückmeldung an der Konsole.
- **Kompatibler Fix und Abnahme:** Erfolgreiche Registrierung bestehen lassen, den konkreten Teilschritt mitsamt Ursache auch im Text darstellen und optional einen zusammenfassenden Teilstatus ergänzen. Keine Änderung der Hostrechte. Abnahme: vollständiger und teilweiser Erfolg bleiben für Menschen und Agenten unterscheidbar, bisherige JSON-Felder und Exit-Semantik bleiben erhalten.

### R1-3-025 · `apply_patch` deklariert sein obligatorisches Eingabefeld als optional

**Parameter:** P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/catalog.rs:184,338–352` (`tools`, `tool`) übergibt eine leere Pflichtliste und erzeugt daher kein `required`. `native/crates/cli/src/cli/mcp/patch_tool.rs:45–52,218–226` (`properties`, `apply_patch`) nennt das Feld und verlangt es zur Laufzeit.
- **Auslösepfad und Auswirkung:** Ein aus dem veröffentlichten Schema generierter Aufruf mit nur dem Ziel wird als vollständig betrachtet. Der Handler antwortet mit „missing required argument `patch`“.
- **Absicherung und Abgrenzung:** Weder ein Standardpatch noch ein alternativer Eingabekanal existiert. Die Prüfung zur Laufzeit verhindert eine Änderung, korrigiert jedoch nicht die falsche Eingabebeschreibung.
- **Kompatibler Fix und Abnahme:** `patch` als Pflichtfeld im vorhandenen Schema deklarieren. Abnahme: korrekte Aufrufe unverändert; fehlendes Feld ist für Clients bereits aus `tools/list` erkennbar.

### R1-3-026 · `job_input` verspricht nachträgliche Eingabe für CLI-Kinder ohne Eingabekanal

**Parameter:** P6.1, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/catalog.rs:230–236,243–250` (`tools`) nennt laufende `se`-Jobs als Empfänger. `native/crates/cli/src/cli/mcp/cli_tool.rs:22–27,79–96,177–205` (`CliControl`, `start`, `capture`) verwendet Null-stdin oder einen einmaligen Schreiber. `CliControl` implementiert nur `cancel`. `native/crates/cli/src/cli/mcp/jobs.rs:87–97` (`JobControl`) weist `stdin` und `eof` standardmäßig zurück.
- **Auslösepfad und Auswirkung:** Wer nach dem Start eines noch laufenden CLI-Jobs Daten oder EOF per `job_input` senden will, erreicht keinen Eingabekanal. Das gilt auch dann, wenn der initiale `stdin`-Text erfolgreich übergeben wurde.
- **Absicherung und Abgrenzung:** `native/crates/cli/src/cli/mcp/job_view.rs:119–146` (`input_tool`) prüft Scope und laufenden Zustand, delegiert danach aber an das Control. Eine frühere Schutzablehnung ist möglich; reines EOF lässt `native/crates/cli/src/cli/mcp/shell_protect.rs:354–364` durch, doch **kein** positiver Pfad für `CliControl` ist vorhanden. Auch die Eigenbeschreibung von `se.stdin` sagt, dass anschließend geschlossen wird.
- **Kompatibler Fix und Abnahme:** Katalog auf tatsächlich nachspeisbare Aufträge begrenzen und auf das einmalige `se.stdin` verweisen. Optional vorhandene Eingabefähigkeit im Jobstatus ausweisen. Abnahme: die Hilfe verspricht keinen offenen CLI-Kanal, initiale Übergabe und bestehende Schutzregeln für echte Eingabekanäle bleiben erhalten.

### R1-3-027 · `job_status` verspricht Rückkehr bei neuer Ausgabe, wartet aber weiter

**Parameter:** P4.3, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/catalog.rs:220–224` (`tools`) verspricht „new output or the end“, während die Feldhilfe nur das Ende nennt. `native/crates/cli/src/cli/mcp/job_view.rs:97–110` (`status_tool`) ruft `native/crates/cli/src/cli/mcp/wait.rs:31–67` (`wait_for`) auf. Bei einer Versionsänderung wird erneut nur Ende, Frist oder Clientabbruch geprüft.
- **Auslösepfad und Auswirkung:** Ein laufender Exec-Auftrag schreibt eine Rückfrage und wartet auf Eingabe. Ein Client wartet wie beschrieben per `job_status` mit Wartezeit auf die Ausgabe. Die Benachrichtigung weckt die Schleife, die Antwort kommt aber erst mit Fristablauf oder Ende.
- **Absicherung und Abgrenzung:** `Job::changed` in `native/crates/cli/src/cli/mcp/jobs.rs:227–230` sendet tatsächlich ein Signal. Die Progress-Meldung ist kein Ergebnis mit der angeforderten Ausgabeseite. Polling ohne Wartezeit funktioniert.
- **Kompatibler Fix und Abnahme:** Vertrag auf den vorhandenen End-/Fristmodus präzisieren; für frühe Rückgabe bei tatsächlich neuen Bytes einen optionalen Modus mit Offsetprüfung anbieten. Abnahme: bisherige Warteaufrufe unverändert, Hilfe nennt den richtigen Modus, Ausgabe kann ohne unnötige Wartefrist gelesen werden.

### R1-3-028 · Rollback einer Plugin-Dateigruppe unterschlägt Wiederherstellungsfehler

**Parameter:** P1.1, P4.1, P5.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/plugin/files.rs:82–108,111–118` (`write_claude`, `write_codex_skill`) übergibt Dateien und Marker an `native/crates/cli/src/cli/plugin/managed.rs:117–139` (`write_set`). Beim Fehler einer Folge-Ersetzung behandelt `read(path).ok().flatten()` auch Lesefehler wie einen fehlenden Vergleich; Rückgabewerte von `replace` und `remove_file` gehen verloren.
- **Auslösepfad und Auswirkung:** Eine Datei wurde bereits ersetzt. Der nächste Schreibvorgang scheitert wegen Platzmangel. Wenn derselbe Platzmangel das erneute Staging der bisherigen Fassung verhindert, bleibt die neue Datei neben dem alten Marker. Gemeldet wird ausschließlich der erste Fehler; der nächste Lauf kann auf abweichende Fingerprints treffen.
- **Absicherung und Abgrenzung:** Der Vergleich mit den zuletzt selbst geschriebenen Bytes schützt parallele Änderungen, ist aber keine Bestätigung der Rücknahme. `native/crates/cli/src/cli/plugin/codex.rs:233–258` sammelt für die äußere Registrierung bereits Rückrollfehler; es hat keinen Zugang zu den hier verworfenen Ursachen.
- **Kompatibler Fix und Abnahme:** Den Vergleichsschutz beibehalten, vorherige Fassungen bis zum Gruppenabschluss wiederherstellbar halten und Fehler mit Pfad und verbleibendem Zustand zusammenführen. Abnahme: nach Fehler sind entweder alle eigenen Änderungen zurückgenommen oder jede noch abweichende Datei ist als Wiederherstellungsfall benannt.

### R1-3-029 · Fehlstart der automatischen MCP-Updatebeobachtung bleibt unbemerkt

**Parameter:** P1.4, P4.4, P5.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/server.rs:443–460` (`serve`) startet `se-mcp-auto-update` mit `Builder::spawn` und verwirft den Startfehler über `.ok()`. Sowohl `spawn_if_due(AutoTrigger::Observer)` beim Start als auch die Wiederholungen liegen ausschließlich in dieser Closure. `native/crates/cli/src/cli/mcp/status_tools.rs:24–48` meldet keinen Startzustand dieses Beobachters.
- **Auslösepfad und Auswirkung:** Scheitert das Erzeugen genau dieses Threads vorübergehend, während die anschließende Runtime-Erzeugung gelingt, kann die Sitzung Anfragen bedienen. Aus diesem MCP-Prozess stammt dann weder der geplante Initialaufruf noch der periodische Aufruf. Es erscheint kein Hinweis.
- **Absicherung und Abgrenzung:** `UpdateStop` verarbeitet einen vorhandenen Stoppauftrag, ersetzt keine fällige Prüfung. Ein separat laufender Hintergrunddienst kann diese Aufgabe übernehmen; der Befund beansprucht keinen systemweiten Ausfall.
- **Kompatibler Fix und Abnahme:** Startfehler sichtbar erfassen und die Beobachtung über die erfolgreich gestartete Runtime oder begrenzten Wiederanlauf selbsttätig herstellen. Abnahme: einmaliger Startfehler lässt MCP bedienbar, meldet den lokalen Zustand und führt zum Wiederanlauf ohne doppelte Beobachter oder Nutzeraktion.

### R1-3-030 · Drei Replace-Ströme teilen einen einzigen Fortsetzungsoffset

**Parameter:** P5.3, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/replace_tool.rs:319–323` (`start`) eröffnet `changes`, `previews` und `renames`. `native/crates/cli/src/cli/mcp/replace_tool_run.rs:144–173,181–227,436–442` (`rename_records`, `record`, `append_all`) erzeugt unterschiedlich lange Zeilen. `native/crates/cli/src/cli/mcp/catalog.rs:222–229` und `native/crates/cli/src/cli/mcp/job_view.rs:104–110,172–186,205–227` (`Offsets::of`, `job_value`) kennen für alle drei nur `hits_offset`.
- **Auslösepfad und Auswirkung:** Ein noch laufender Auftrag mit Inhalts- und Namensänderungen liefert zwei nicht leere Ströme. Liegt die Seitengrenze in einem Strom innerhalb eines Mehrbytezeichens und im zweiten auf ASCII, sind die jeweiligen nächsten Bytepositionen verschieden. Eine einzige Folgeanfrage kann nicht beide ausgegebenen Positionen verwenden.
- **Absicherung und Abgrenzung:** Die Antwort liefert pro Stream einen eigenen `next_offset`. Getrennte Folgeanfragen mit ignorierten Nebenströmen sind möglich; deshalb kein behaupteter Totalverlust. Auch bei korrekter UTF-8-Behandlung bleibt das gemeinsame Eingabefeld unzureichend.
- **Kompatibler Fix und Abnahme:** Optionale Offsets je Strom ergänzen, bei fehlendem spezifischem Wert weiterhin `hits_offset` verwenden. Abnahme: unterschiedlich lange Vorschau-, Änderungs- und Umbenennungsseiten lassen sich parallel ohne ausgelassene oder doppelte Bytes zusammensetzen; bestehende Abfragen bleiben gültig.

### R1-3-031 · Replace-Hilfe verspricht sämtliche grep-Optionen einschließlich Ergebnisgrenze

**Parameter:** P6.1, P6.2 · **Schweregrad:** K2 (Mittel)

- **Code-Beleg:** `native/crates/cli/src/cli/mcp/replace_tool.rs:55–90,215–231` (`DESCRIPTION`, `properties`, `call`) schreibt „every field of `grep`“, nutzt aber nur `grep_tool::query`. `native/crates/cli/src/cli/mcp/grep_tool.rs:49–54,90–133` trennt diese Kriterien von `request` mit `context_lines`, `output`, `format` und `max_results`. `native/crates/cli/src/cli/mcp/catalog.rs:338–352` schließt zusätzliche Properties aus.
- **Auslösepfad und Auswirkung:** Ein Client übernimmt die grep-Abfrage mit begrenzter Trefferzahl in die Ersetzungsvorschau. Ein schematreuer Client lehnt die Anfrage ab; bei bloßer Feldweitergabe wirkt die behauptete Grenze im gemeinsamen Suchparser nicht.
- **Absicherung und Abgrenzung:** `files` und `hits` bieten eine ausdrückliche Auswahl, übernehmen aber keine implizite Ergebnisgrenze. Das veröffentlichte Schema enthält die vier Felder nicht. Es handelt sich nicht um das Fehlen identischer Darstellungsformate bei fachlich verschiedenen Aktionen.
- **Kompatibler Fix und Abnahme:** Beschreibung auf die gemeinsamen Suchkriterien beschränken, alle vier grep-spezifischen Felder benennen und für die Auswahl der tatsächlich angezeigten Treffer auf `hits` verweisen. Abnahme: Beschreibung und Schema stimmen überein, existierende Ersetzungs-, Vorschau- und Undo-Semantik bleibt erhalten.

### R1-3-032 · Live-Vervollständigung kennt keine Gegenstück-Selektoren

**Parameter:** P6.1, P6.2 · **Schweregrad:** K3 (Niedrig)

- **Code-Beleg:** `native/crates/cli/src/cli/mod.rs:276–283` (`run`) lädt dynamische Clap-Kandidaten. `native/crates/cli/src/cli/sync_jobs.rs:101–107,345–357` (`JobArgs`, `job_candidates`) liefert nur `load_report().jobs`. `native/crates/cli/src/cli/sync_partners.rs:56–77,103–106` (`find`, `resolve`, `selector`) lädt Gegenstücke separat und kennt `@Gerät/Job-ID`.
- **Auslösepfad und Auswirkung:** Ein lokales Gerät hat nur von einer Gegenstelle koordinierte Jobs. `sync partners --json` nennt gültige Selektoren. Bei `sync show` oder `sync run` erscheinen diese in der Job-Vervollständigung nicht.
- **Absicherung und Abgrenzung:** Die Registrierung in `native/crates/cli/src/cli/completions.rs` ist dynamisch, der Fehler liegt in der an den Parser gebundenen Datenquelle. Das manuelle Einfügen des Selektors funktioniert. `compare` und `log` sollen keine unzulässigen Gegenstücke vorschlagen.
- **Kompatibler Fix und Abnahme:** Für partnerfähige Aktionen die lokal gespeicherten stabilen Selektoren mit Gerät und Jobname ergänzen. Keine Netzwerkabfrage und kein Daemonstart während Completion. Abnahme: eigene und Partner-IDs erscheinen nur bei passenden Aktionen, bisherige IDs bleiben gleich.

### R1-3-033 · `iroh`-Version wird im CLI-Manifest zweimal lokal festgelegt

**Parameter:** P2.4, P2.5 · **Schweregrad:** K3 (Niedrig)

- **Code-Beleg:** `native/crates/cli/Cargo.toml:25,40–41` setzt `iroh` bei Produktivabhängigkeiten und Linux-Dev-Abhängigkeiten separat auf exakt `1.3.0`. `AGENTS.md:198–200` verlangt die Versionsdefinition im Workspace und Vererbung in der Crate.
- **Auslösepfad und Auswirkung:** Beim Aktualisieren einer zentralen Versionsvorgabe folgen diese beiden Einträge nicht automatisch. Schon der aktuelle deklarative Zustand verlangt parallele Pflege. Keine Behauptung über eine gegenwärtig abweichende aufgelöste Version.
- **Absicherung und Abgrenzung:** Beide Literale sind derzeit gleich. Die Zielbedingung steuert die zusätzlichen Testfeatures, verknüpft aber die Versionsangaben nicht. Das Root-Manifest war nicht zur Einsicht freigegeben.
- **Kompatibler Fix und Abnahme:** Nach Gegenprüfung der zentralen Deklaration die Version einmal dort führen und beide Verwendungen erben lassen. `unstable-custom-transports`, Linux-`test-utils` und effektive Default-Features unverändert erhalten. Abnahme: eine Versionsquelle und dieselbe Featureauswahl je Ziel.

## Übergabe

Die 33 Bewertungen sind fachliche Vorschläge zur Einzelprüfung am Quelltext. Offen bleiben die Neon-Urteile pro ID, die Bestätigung der Verwaltung von Versionen und Konflikten im nicht freigegebenen Sync-Dialogcode, die konkrete Daemon-Vorgabe für die App-RDP-Probe sowie Laufzeitnachweise auf Windows und Linux. Reale Geräte, Mobilcode, Installationspakete und Testregister waren nicht Teil des Prüfzugriffs. Das Ergebnis enthält weder Produktänderungen noch neue Freigabeschritte.
