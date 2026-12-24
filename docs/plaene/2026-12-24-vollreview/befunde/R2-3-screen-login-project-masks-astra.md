# R2-3 · Engine: Bildschirm, Anmeldung, Projektabgleich und Masken

**Prüfstand 24.12.2026:** Quellstand `45209f42` (Review-Basis v0.5.231). Statische Prüfung nach P1–P5 und P8. Die Schweregrade sind Vorschläge für den Neon-Gegencheck, keine bereits bestätigten Urteile.

## Umfang und Maßstab

- **Gelesene Referenzen:** `AGENTS.md`, `docs/ARCHITEKTUR.md`, `docs/TODO.md`, `docs/plaene/2026-12-24-vollreview/review-parameter.md` sowie `docs/oberflaechen/{bildschirm,fernzugriff,project-sync,sync-gegenstuecke,masken,textansicht}.md`.
- **Quellbereich:** `native/crates/engine/Cargo.toml`, `src/lib.rs`, `src/login_entry.rs` und die elf Teilbäume `screen`, `login`, `rdp`, `elevate`, `remote_window`, `apps`, `project`, `partner`, `masks`, `textview`, `mcp_launcher`. **Alle folgenden Rust-Pfade sind relativ zu `native/crates/engine/src/`.** Der Umfang der Bestandsaufnahme ist nicht mit einer manuellen Prüfung jeder Zeile gleichzusetzen.
- **Vorgehen:** Struktur und Verbindungen mit fokussierten Graph-Abfragen und statischer Quelltextsuche erfassen; Fehler-, Abbruch-, Wiederanlauf- und Freigabepfade bis zum Besitzer des jeweiligen Zustands verfolgen; die Belege gegen vorhandene Schutzmaßnahmen, dokumentierte Grenzen und Plattformverträge prüfen. Vertieft wurden Bildträger, Aufnahme-/Codec-Lebenszyklen, Sitzungs-IPC, Prozessaufsicht, Projektjournale, Partnerantworten, Masken, Textquellen und der MCP-Neustart.
- **Abgrenzung:** Keine Bewertung von Hardwareverfügbarkeit, echtem 4:4:4, VA-API-4:4:4, EIS, Hostprozess-Versionsgleichheit oder der dokumentierten Cursor-Beschränkungen als Defekt. Keine Änderung der E29-Entscheidung zur GNOME-Freigabe. Kein Rückschluss auf nicht gelesene Aufrufer in GUI, CLI, Android oder Daemon. Die folgenden Prüfsignale sind Soll-Ergebnisse, keine ausgeführten Tests.
- **P1 für sämtliche Vorschläge:** Bestehende IDs, Metadaten, Freigaben, Konfigurationen und Nachrichten bis v0.5.231 weiterverwenden. Keine neuen Bestätigungen, manuelle Migration, Rechteausweitung oder Änderung am automatischen Update- und Neustartpfad. Betriebsfehler nicht durch Wiederholung einer bereits wirksamen Aktion kaschieren.

## K0 · Blocker

### R2-3-001 · Sprachpaket-Entfernung löscht eine reguläre Datei, die kein Sprachpaket ist

- **Parameter:** P4.1, P3.1, P5.3
- **Schweregrad:** K0
- **Code-Beleg:** `textview/mod.rs:56` exportiert `LanguageStore`. `textview/core/packs.rs:226–244,275–285`: `remove` fragt `pack_path` ab. Fehlt die Syntaxdatei, liefert der zweite Zweig jeden vorhandenen Eintrag unter dem rohen Paketnamen. Für einen regulären Eintrag folgt `fs::remove_file`. `added_packs` akzeptiert dagegen nur Ordner und Syntaxdateien (287–329).
- **Realer Auslösepfad & Auswirkung:** Im Sprachordner liegt eine separat abgelegte Datei `Notizen.txt`. Bei einem irrtümlichen Entfernungsauftrag für diesen Namen löscht die öffentliche Engine-Funktion die Datei ohne Sicherung, obwohl sie nie als Paket gelistet war. Der Befund betrifft ausschließlich den Sprachordner. Die Einstufung beruht auf tatsächlichem Löschen, nicht auf einem angenommenen Verlassen des Ordners.
- **Prüfung auf bestehende Absicherung:** `textview/core/pack_files.rs:43–55` prüft die Schreibweise, nicht den Typ. Die Prüfung eingebauter Sprachen erfolgt erst bei fehlendem Pfad. Die API fordert keinen Nachweis aus der Paketliste. `textview/tests/pack_tests.rs:75–85` prüft eingebaute, unbekannte und installierte Namen, nicht den namensgleichen losen Dateieintrag. `docs/oberflaechen/textansicht.md:26,29,37` definiert die beiden Paketformen und erlaubt nur das Entfernen hinzugefügter Pakete.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Auflisten und Entfernen müssen dieselbe Zuordnung von Paketname, Pfad und Eintragstyp nutzen. Vor dem Löschen Identität und Typ erneut prüfen; keine Links verfolgen. Eine lose Textdatei bleibt unverändert, ein vorhandenes Einzeldatei- oder Ordnerpaket bleibt unter seinem bisherigen Namen entfernbar, eingebaute Sprachen bleiben geschützt.

## K1 · Hoch

### R2-3-002 · Der Streaming-Schnitt verwirft einen bereits erkannten Maskentreffer

- **Parameter:** P3.2, P3.3, P4.3
- **Schweregrad:** K1
- **Code-Beleg:** `masks/core/matcher.rs:193–209` erweitert Treffer per `widen` auf Wortgrenzen. `masks/core/stream.rs:81–129,188–216`: `StreamMasker::push` weicht bei erschöpftem Rückhalt von `Cuts::word` auf `Cuts::char` aus. Die Auswahl für `render_bytes` behält nur vollständig vor dem Schnitt endende Treffer. `masks/core/render.rs:45–48,93–144` gibt nicht abgedeckte Abschnitte ohne erneute Suche aus.
- **Realer Auslösepfad & Auswirkung:** Bei einer sehr langen zusammenhängenden Kennung in einer fortlaufenden Befehlsausgabe kann ein bereits vollständig erkanntes Literal im ausgegebenen Teil liegen, während seine **erweiterte** Treffermarkierung über den Schnitt reicht. Die Markierung entfällt; der bereits ausgegebene Wert lässt sich beim nächsten Aufruf nicht mehr maskieren.
- **Prüfung auf bestehende Absicherung:** Die erste Schnittsuche respektiert die Treffer, die Ausweichentscheidung wiederholt diese Prüfung nicht. Das Problem betrifft weder die Leerlauffreigabe noch einen noch unvollständigen Regex-Treffer. `docs/oberflaechen/masken.md:14,94` verspricht Wortschutz; die dokumentierte Fenstergrenze betrifft unbeschränkt lange Regex-Treffer.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bereits geschützte Abschnitte beim erzwungenen Schnitt im Maskierungszustand behalten. Bei überlangen Wörtern die geschützte Variante speicherbegrenzt verarbeiten; bei fehlender sicherer Darstellung keinen Klartext ausgeben. Prüfsignal: Streaming und Gesamtabgleich schützen das vollständige Literal unabhängig von der Blockteilung; Kodierung, Platzhalter-Rückführung und zeitnahe Prompt-Ausgabe bleiben für bisherige Eingaben erhalten.

### R2-3-003 · Direct-TCP verwendet nach Abbruch eines Bildsatzes denselben Schreiber weiter

- **Parameter:** P1.3, P4.2, P4.3, P5.3
- **Schweregrad:** K1
- **Code-Beleg:** `screen/core/host_visibility.rs:64–66` → `screen/core/host_pipeline_actor_changes.rs:93–98` (`set_visible_rects`) → `screen/core/host_pipeline_actor.rs:190–192` → `screen/core/host_work_control.rs:39–55` (`interrupt`). `screen/core/host_pipeline_video.rs:46–71,158–195`: In `Pipeline::send_message` kann `work.cancelled` den Schreibvorgang verdrängen. Die veraltete Epoche führt vor `record_ended` zu `reset_stream`. `screen/core/host_pipeline.rs:362–370`, `screen/core/video_sink.rs:59–61,222–236`, `screen/core/video_route.rs:121–142,161–162` und `screen/os/shared/video_tcp_carrier.rs:82–83,155–167` halten den TCP-Schreiber unabhängig vom Bildgruppen-Reset.
- **Realer Auslösepfad & Auswirkung:** Während der Übertragung eines großen Bildes bremst der Empfänger. Ein geänderter Sichtbereich unterbricht den Schreibvorgang nach Längenfeld und Teildaten. `screen/os/shared/video_tcp_records.rs:254–269,284–332` hält den Restoffset nur lokal in `TcpRecordWriter::write_all`. Das nächste Bild beginnt mit einem neuen Längenfeld, obwohl `TcpRecordReader::recv` (155–176) noch Nutzdaten erwartet. Der Satz ist beschädigt, nachfolgende Satzgrenzen stimmen nicht mehr.
- **Prüfung auf bestehende Absicherung:** Ein regulärer Trägerfehler entfernt den Schreiber; der Epochenausstieg überspringt genau diesen Zweig. Der Schreib-Mutex serialisiert Zugriffe, bewahrt aber keinen Restoffset. Das ist kein Einwand gegen die vorgesehene Flusskontrolle einer langsamen zuverlässigen Verbindung.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Einen begonnenen Satz vollständig durch denselben Schreibbesitzer beenden oder die konkrete unvollständige Verbindung ausmustern, beide Hälften schließen und das nächste Schlüsselbild über den vorhandenen zuverlässigen Rückfallweg senden. Abbruch vor dem ersten Byte und abgeschlossener Satz erhalten die Verbindung. Prüfsignal: Sichtwechsel bei Rückstau führt nie zu vermischten Sätzen; unverändertes TLS- und Bildformat für alte Betrachter.

### R2-3-004 · Abbruch eines erhöht gestarteten Prozesses wartet auf blockierte Standardeingabe

- **Parameter:** P4.2, P4.3
- **Schweregrad:** K1
- **Code-Beleg:** `elevate/os/shared/child.rs:21–35,60–61,87–90` stellt den Eingabekanal bereit und bricht beim Verwerfen ab. `elevate/os/shared/direct.rs:31–56`: `DirectInput::stdin` hält den Mutex über `write_all`; `cancel` wartet auf denselben Mutex vor `tree.terminate()`. `elevate/os/shared/framed.rs:38–59` sendet Cancel vor `abort` über den gesperrten Schreiber. `elevate/os/shared/helper.rs:43–57,79–91` liest im selben `feed`-Thread Eingabe und Abbruch.
- **Realer Auslösepfad & Auswirkung:** Ein lang laufendes Programm liest seine Eingabe nicht. Ist die Pipe voll, wartet der schreibende Thread. Ein gleichzeitiger Abbruch erreicht die Prozessbeendigung nicht; im Helper kann bereits das Lesen des Abbruchrahmens hinter der blockierten Weiterleitung stehen. Der Aufrufer wartet trotz Abbruch bis zur Entlastung der Pipe oder bis zum eigenständigen Prozessende.
- **Prüfung auf bestehende Absicherung:** Das atomare Abbruchflag unterbricht keinen blockierenden Schreibaufruf. Die Eskalation in `elevate/os/linux_os/tree.rs:53–78` wirkt erst nach dem Aufruf von `terminate`. Ein unabhängiger Warte-Thread wartet auf das Prozessende, er löst es hier nicht aus.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Beendigung des Prozessbaums unabhängig vom Eingabe-Mutex auslösen. Im Helper Kontrolllesen und blockierendes Schreiben trennen, unter Rückstau eine unabhängige Abbruchmöglichkeit erhalten. Prüfsignal: Bei voller Pipe endet der Prozessbaum einschließlich PID-Namensräumen bzw. Windows-Job; im Erfolgsfall bleiben Reihenfolge von Eingabe und EOF sowie das bestehende Rahmenformat unverändert.

### R2-3-005 · Windows trennt den Login-Freigabekanal vor gesichertem Empfang der Antwort

- **Parameter:** P1.3, P4.2, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `login/os/windows/self_platform.rs:373–405`: `serve_grants` ermittelt die Clientidentität, ruft `self_channel::serve` auf und trennt sofort mit `DisconnectNamedPipe`. `login/os/shared/self_channel.rs:171–192` verarbeitet den Auftrag vor der Antwort; `call` liest diese separat. `login/core/wire.rs:81–94,135–140` schreibt Kopf und Inhalt, doch `login/os/windows/pipe.rs:75–95,105–116` hat ein absichtlich leeres `flush` und einen gepufferten Bytekanal.
- **Realer Auslösepfad & Auswirkung:** Wird der Client zwischen Anfrage und vollständigem Lesen unterbrochen, kann der Dienst die Änderung bereits ausgeführt haben und die Pipe trennen. Der Client erhält einen Lesefehler statt der Bestätigung. Der tatsächliche Freigabestand und die Rückmeldung stimmen nicht überein.
- **Prüfung auf bestehende Absicherung:** Erfolgreiches Schreiben belegt keine Abnahme durch den Client. Windows verwirft beim Trennen ungelesene Daten ([Microsoft: DisconnectNamedPipe, Remarks](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-disconnectnamedpipe), geprüft 24.12.2026). Die Lesezeitgrenze und SID-Prüfung ändern diese Semantik nicht.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Nach dem Senden zeitlich begrenzt und stoppbar auf das Schließen der Clientseite warten; kein unbegrenzt blockierendes Flush und kein neues Pflicht-ACK. Der bisherige `call` gibt den Kanal nach vollständigem Empfang frei. Prüfsignal: Ein kurz verzögerter Bestandsclient empfängt die vollständige Antwort genau einmal, ein hängender Client blockiert nicht den Dienststopp.

### R2-3-006 · GNOME-Desktopfreigabe verliert bei fehlgeschlagenem Start die Abschaltaufsicht

- **Parameter:** P3.3, P4.4, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `rdp/os/linux_os/gnome.rs:346–351` (`issue_credential`) → `rdp/os/linux_os/gnome_session.rs:177–220` (`switch_on`). Nach Aktivierung können Statusabfrage, Portermittlung, Listenerprüfung oder Start des Wächters scheitern. Bei frischer Sitzung wird das Ergebnis von `rdp disable` verworfen und die Sitzungsmarke entfernt.
- **Realer Auslösepfad & Auswirkung:** Der Dienst aktiviert die verwaltete Freigabe, die anschließende Statusabfrage fällt aus und das Abschalten scheitert im selben Störungsfenster. Der Aufrufer erhält nur den Startfehler. Für die weiterhin aktivierte Freigabe existiert kein laufender Sitzungswächter.
- **Prüfung auf bestehende Absicherung:** `watch` und `release_locked` (234–265) wiederholen fehlgeschlagenes Abschalten nur bei registrierter Sitzung. `release_orphan` (149–170) kann bei späterer Prüfung helfen, verwirft aber ebenfalls den Abschaltfehler. Dies betrifft den Sitzungsabschluss nach E29 (`docs/ARCHITEKTUR.md:35`), nicht die in `docs/TODO.md:63` behandelte Netzbindung.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Fehlgeschlagenes Abschalten als ausstehende Bereinigung vermerken, Start- und Abschaltfehler gemeinsam melden und automatisch erneut abschalten, solange keine neue berechtigte Sitzung die Freigabe besitzt. Prüfsignal: Nach Erholung des Dienstes ist die verwaiste Freigabe aus, eine zwischenzeitlich gültige Sitzung bleibt aktiv. Keine Änderung der Zugangsdatenvergabe oder KRdp-Loopback-Regel.

### R2-3-007 · Beim erneuten Projekt-Merge ersetzt der sichtbare Dateistand die fehlende Verzeichnisbestätigung

- **Parameter:** P1.1, P4.1, P4.4
- **Schweregrad:** K1
- **Code-Beleg:** `project/os/shared/agent_apply.rs:125–136,171–200`: `publish` schreibt vor Rename oder Löschen eine Quittung mit `done=false`. Erst nach `flush_parent` und erneuter Zielprüfung setzt es `done=true`. `completed` (32–62) akzeptiert auch die unfertige Quittung, wenn `after` dem sichtbaren Ziel entspricht. `project/os/shared/agent_plan.rs:211–219,354–393`: `View::reconcile` behandelt diesen Pfad als `already_applied` und kann `merged` schreiben.
- **Realer Auslösepfad & Auswirkung:** Die Umbenennung ist sichtbar, aber das Bestätigen des Elternverzeichnisses meldet einen E/A-Fehler. Der erste Merge meldet den Fehler. Ein erneuter Merge kann Erfolg melden, ohne die fehlende Bestätigung nachzuholen. Das betrifft auch ein bereits sichtbar entferntes Ziel. Ein tatsächlicher Verlust nach einem Stromausfall ist damit nicht nachgewiesen.
- **Prüfung auf bestehende Absicherung:** Der Inhaltsstempel bestätigt Sichtbarkeit, nicht Dauerhaftigkeit. Die eigenständige Bestätigung in `project/os/linux_os.rs:33–35` bzw. `project/os/windows.rs:53–55` erfolgt nur bei Publikation. Sicherung, Konflikterkennung und Abschlussprüfung der Arbeitskopie ersetzen sie nicht.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Unfertige Quittungen bei identischem Nachzustand als nachzubestätigen behandeln, auch vor der Gleichheitsabkürzung. Im publizierenden Lauf Identität und Zielzustand prüfen, Verzeichnis bestätigen und Quittung dauerhaft abschließen. Die Vorschau bleibt schreibfrei. Prüfsignal: Erneuter Bestätigungsfehler blockiert `merged`; nach Erfolg genau eine wirksame Änderung und unveränderte Sicherung, auch mit alter Quittung.

### R2-3-008 · Teilweise verworfene Ghost- und Kopiersichten lassen sich nicht weiter bereinigen

- **Parameter:** P4.2, P4.4, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `project/os/shared/agent_dispose.rs:81–117`: `View::discard` und `dispose` benennen den Index vor Verzeichnissynchronisation und Baumabbau in `discarded.json` um. `discard` (11–34) sucht nur `ghost.json`, sonst ruft es `View::resume` auf. `project/os/shared/agent.rs:327–350,387–410`: `resume` und `list` erkennen nur `index.json` und `ghost.json`.
- **Realer Auslösepfad & Auswirkung:** Scheitert nach dem Umbenennen das Entfernen einer gesperrten Datei in der Arbeitskopie, bleiben Arbeitsdaten und Aufräummarke zurück. Die Sicht verschwindet aus der Liste; derselbe Verwerfungsauftrag findet nach Freigabe der Datei den ursprünglichen Index nicht mehr. Gleiches gilt für einen Abbruch während der Delta-Bereinigung.
- **Prüfung auf bestehende Absicherung:** Projektsperre, Lease und Identitätsprüfung schützen den ersten Aufruf. Es gibt im Projektmodul keinen Wiederanlauf über die verbliebene Aufräummarke. Das ist kein Antrag, eine verworfene Sicht wieder zum Bearbeiten zu öffnen.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Bestehende Marke nur als Bereinigungsauftrag lesen, Projekt-, Arbeitsbaum- und Generationsbindung unter Sperre prüfen und fehlende, bereits entfernte Teilbäume tolerieren. Links weiter als Grenze behandeln. Prüfsignal: Wiederholung nach jeder Teiletappe beseitigt die verbliebenen privaten Daten, ohne aktive Ghost-Basen oder die Projektwurzel anzutasten.

### R2-3-009 · Partner-Koordinator löscht Laufantworten vor ihrer dauerhaften Übernahme

- **Parameter:** P1.1, P4.1, P4.4, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `partner/os/shared/run_requests.rs:147–192`: `record_outcome` schreibt atomar, `take_outcomes` löscht sämtliche eingelesenen Ergebnisdateien vor Rückgabe des Vektors, sogar im Lesefehlerzweig. `partner/os/shared/coordinator.rs:210–220`: `tick` ruft erst danach pro Ergebnis `Links::load`, `finish` und `save` auf; Lade- und Schreibfehler beenden die Schleife mit `?`.
- **Realer Auslösepfad & Auswirkung:** Bei zwei vorliegenden Antworten schlägt das erste Speichern wegen voller Platte fehl. Auch die zweite noch nicht verarbeitete Antwort fehlt beim nächsten Durchlauf. Ist die Anfrage nicht mehr eingereiht, erzeugt der Koordinator nach fünf Minuten statt des wirklichen Ergebnisses die Meldung „Laufantwort fehlt – vor erneutem Auftrag Stand prüfen“ (290–307).
- **Prüfung auf bestehende Absicherung:** `partner/os/shared/link_store.rs:80–87,153–165` dedupliziert und persistiert erst nach Entnahme. Der Zeitwächter erkennt die Lücke, rekonstruiert aber keinen Erfolg. `partner/os/shared/store_tests.rs:273–280` prüft die einmalige Entnahme, nicht die anschließende Speicherung in der Route. Die umgekehrte Reihenfolge in `partner/os/shared/outbox.rs:178–185` schützt nur den dortigen Übergang.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Ergebnisdatei pro Gerät, Job und Request-ID erst nach haltbarer Übernahme oder überprüftem Duplikat quittieren; temporäre Lesefehler wiederholen und unlesbare Inhalte getrennt melden. Prüfsignal: Nach Schreibfehler oder Neustart erreicht jede gültige Antwort genau einmal die Route, ohne den Sync-Auftrag erneut auszuführen oder Epoche und Rechte zu verändern.

### R2-3-010 · Der Maskenspeicher kann einen Stand schreiben, den er selbst nicht mehr lesen darf

- **Parameter:** P1.1, P3.5, P4.1, P5.3
- **Schweregrad:** K1
- **Code-Beleg:** `masks/os/shared/store_admin.rs:62–85,172–185` führt Änderungen über `MaskStore::change` zu `save`. `masks/core/admin.rs:46–99` ergänzt Werte und Pfadregeln. `masks/core/doc.rs:28–30,153–166,253–272` definiert 256 MiB für die versiegelte Datei und 4 MiB für den Zustand. `masks/os/shared/store.rs:204–244` schreibt die erzeugten Bytes ohne Abgleich; `load`, `read_state` und `read_bounded` (166–198,247–251,370–391) erzwingen die Grenzen.
- **Realer Auslösepfad & Auswirkung:** Eine bisher lesbare Konfiguration wächst durch zusätzliche aktive Pfadregeln über die Zustandsgrenze. Das Speichern kann Erfolg melden, die nächste Zustandsprüfung verweigert die Datei. Überschreitet die versiegelte Sammlung ihre eigene Grenze, scheitert bereits das Laden zur normalen Bearbeitung.
- **Prüfung auf bestehende Absicherung:** Die Schreibsperre serialisiert Änderungen; sie begrenzt keine kumulierte Größe. Die Zustandsprüfung in `masks/os/shared/guard.rs:36–46,61–62` schützt den Zugriff, stellt die letzte lesbare Version aber nicht wieder her. Die Schutzreaktion bei unlesbarem Speicher ist beabsichtigt, das Erzeugen eines solchen Standes nicht.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Die fertig kodierten Größen vor Änderungen an Markern, Sperrzustand und Nutzdateien gegen dieselben Grenzwerte prüfen; keinen Wert im Fehlertext ausgeben. Bestehende übergroße Stände ohne Löschen über einen authentifizierten, speicherbegrenzten Wiederherstellungspfad übernehmen. Prüfsignal: Jeder erfolgreich gespeicherte Stand ist lesbar; bei Überschreitung bleiben vorheriger Stand und Schutzwirkung erhalten.

### R2-3-011 · Der Textindex meldet ein vorzeitiges Dateiende als vollständigen Scan

- **Parameter:** P4.4, P5.2, P5.3
- **Schweregrad:** K1
- **Code-Beleg:** `textview/os/shared/file_source.rs:18–30,34–45` speichert die Öffnungslänge. `textview/core/source.rs:67–81` (`read_full_at`) bricht bei null gelesenen Bytes ab. `textview/core/line_scan.rs:88–105,151–154` (`walk_lines`) erklärt jeden kurzen Block zum letzten. `textview/core/document.rs:147–159,202–237,350–365`: `TextDocument::build_index` veröffentlicht stets die ursprüngliche Länge mit `complete=true`.
- **Realer Auslösepfad & Auswirkung:** Eine geöffnete Protokolldatei wird während der Indexierung gekürzt. Der Besucher sieht nur den verbliebenen Teil, der gemeldete Bytefortschritt reicht trotzdem bis zur alten Länge. Die Zeilenzahl gilt als endgültig; ein erneuter Aufbau desselben Dokuments kehrt sofort zurück.
- **Prüfung auf bestehende Absicherung:** Kurze Teilzugriffe und unterbrochene Leseoperationen werden wiederholt, aber das tatsächliche Ende wird nicht mit der gespeicherten Länge verglichen. Auch `textview/os/shared/vfs_source.rs:105–121` kann einen vorzeitig verkürzten Block zwischenspeichern. Das ist vom regulären kurzen Endblock zu unterscheiden.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Nur den erwarteten Rest lesen, EOF davor als geänderte oder unvollständige Quelle melden, betroffene Cacheblöcke verwerfen und den Index neu aufbaubar halten. Prüfsignal: Kein Vollständigkeitsstatus für den gekürzten Stand; regulärer Endblock, leere Datei, BOM und geteilte CRLF-Sequenz behalten die bisherige Zählung.

### R2-3-012 · VFS-Textquelle verwendet nach einem Teilfehler einen veralteten Streamoffset

- **Parameter:** P4.4, P5.2, P5.3
- **Schweregrad:** K1
- **Code-Beleg:** `textview/os/shared/vfs_source.rs:50–89,98–113,127–137`: `VfsSource::read_raw` hält für den sequenziellen Pfad ein Paar aus Position und Reader. Sowohl `io::copy` beim Überspringen als auch `read_fully` aktualisieren die gespeicherte Position erst nach Gesamterfolg. Bei `?` bleibt der teilweise verbrauchte Reader im Mutex.
- **Realer Auslösepfad & Auswirkung:** Liefert der Reader erst Bytes, danach einen vorübergehenden Fehler und anschließend wieder Daten, beginnt ein erneuter Zugriff auf denselben Bereich bereits weiter hinten. Die Ansicht kann Bytes unter falschen Offsets anzeigen oder im falschen Block speichern.
- **Prüfung auf bestehende Absicherung:** Der Mutex verhindert gleichzeitige Zugriffe, nicht den Positionsverlust. Die Wiederverwendung prüft nur die gespeicherte Position. Separate Bereichsleser sind nicht betroffen. Dieser Defekt setzt einen Lesefehler nach Teilerfolg voraus, kein vorzeitiges EOF wie R2-3-011.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den Reader während des Leseversuchs aus dem Slot nehmen und nur mit gesicherter Position wieder einsetzen. Bei Fehler mit bestehender Backend-, Pfad- und Objektbindung neu öffnen. Prüfsignal: Nach einem Teilfehler liefert ein Wiederholungszugriff exakt die Bytes des angeforderten Bereiches; Range- und sequenzielle Backends bleiben nutzbar.

### R2-3-013 · Zwei gleichnamige Syntaxinstallationen können einander überschreiben

- **Parameter:** P4.1, P4.2
- **Schweregrad:** K1
- **Code-Beleg:** `textview/core/packs.rs:182–217` (`LanguageStore::add`) prüft den Paketnamen vor dem Parsen und validiert Verweise nach der Installation. `textview/core/pack_cache.rs:124–131,165–173`: `install_file` ruft `rename_new` auf, das Existenzprüfung und `fs::rename` getrennt ausführt.
- **Realer Auslösepfad & Auswirkung:** Zwei Prozesse fügen gleichzeitig eine jeweils gültige Einzeldatei unter demselben Paketnamen hinzu. Haben beide die abschließende Existenzprüfung vor der ersten Umbenennung passiert, kann die zweite Datei die erste ersetzen. Beide Operationen können Erfolg melden, obwohl nur eine Version installiert ist.
- **Prüfung auf bestehende Absicherung:** Eindeutige Stufen schützen nur die temporären Namen. [Rust: std::fs::rename](https://doc.rust-lang.org/std/fs/fn.rename.html) ersetzt eine existierende Zieldatei (geprüft 24.12.2026). Eine nachträgliche Bereinigung über `remove(name)` ist zudem nicht an die eigene Installation gebunden. Prozessübergreifende Änderungen sind laut `docs/oberflaechen/textansicht.md:31` vorgesehen.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Publikation ohne Ersetzen verwenden und die Vergabe des logischen Paketnamens über Dateien und Ordner hinweg serialisieren. Nur die eigene nachgewiesene Stufe zurücknehmen. Prüfsignal: Ein Erfolg und ein bestehender Paketkonflikt; die zuerst veröffentlichte Syntax bleibt bytegleich. Bestehende Paketnamen und Cache-Schlüssel bleiben gültig.

### R2-3-014 · Der Byte-Import kann ein beim nächsten Laden unlesbares Syntaxpaket bestätigen

- **Parameter:** P3.5, P5.2, P5.3
- **Schweregrad:** K1
- **Code-Beleg:** `textview/core/pack_files.rs:14–18,96–105,128–141`: `read_capped` lehnt Dateien über 16 MiB ab, `gather(PackSource::Bytes)` kopiert ohne diesen Abgleich. `textview/core/packs.rs:182–221,311–326,335–345,388–405`: `add` installiert nach erfolgreichem Parsing, `added_packs` ersetzt beim Wiederlesen den Fehler durch eine leere Dateiliste. `loaded_definitions` überspringt das Paket; `check_links` sucht nur im verbleibenden Satz.
- **Realer Auslösepfad & Auswirkung:** Eine syntaktisch gültige große Definition aus dem dokumentierten Byte-Eingang wird gespeichert. Der Name bleibt in der Liste, weshalb die abschließende Namenssuche Erfolg melden kann. Der Highlighter lädt die Definition nicht.
- **Prüfung auf bestehende Absicherung:** `parse_all` prüft die Syntax, nicht die persistierte Lesbarkeit. Ein Paket ohne geladene Definition produziert keinen eigenen unaufgelösten Verweis im aufgebauten Satz. Der Dateipfad hat die Größenprüfung bereits; Bytes sind laut `docs/oberflaechen/textansicht.md:27` ein eigenständiger Eingang.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Den vorhandenen Grenzwert an allen Eingängen vor Veröffentlichung anwenden, beim Lesen die wirkliche Bytezahl begrenzen und die konkrete Ursache erhalten. Prüfsignal: Derselbe Inhalt ergibt als Datei und Bytequelle denselben Ausgang; kein Erfolg für eine übersprungene Definition, keine Löschung bereits installierter Dateien.

### R2-3-015 · KRdp behandelt einen nicht gespeicherten Empfänger beim Rechteentzug wie einen unbekannten Empfänger

- **Parameter:** P3.3, P4.1, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `rdp/os/linux_os/krdp_login.rs:141–157,192–215`: `read_recipients` setzt Lese- und Formatfehler mit einer leeren Liste gleich; `write_recipients` protokolliert Fehler, meldet sie aber nicht an `provision`. Bei einem Widerruf führen `rdp/os/shared/host_login.rs:203–208` und `rdp/os/linux_os/host_login.rs:144–161` zu `coverage_ended` in `rdp/os/linux_os/krdp_login.rs:222–252`.
- **Realer Auslösepfad & Auswirkung:** Die Ausgabe für einen berechtigten Betrachter gelingt trotz fehlgeschlagener Persistenz seiner Zuordnung. Endet später sein Recht, während eine Steuerberechtigung bestehen bleibt, kann die Erneuerung des verwalteten Kennworts ausfallen. Belegt ist die fehlende Rotation, nicht ein erfolgreicher Zugriff nach Rechteentzug.
- **Prüfung auf bestehende Absicherung:** Der Prozess-Mutex serialisiert die Operation, bestätigt aber nicht das Speichern. Der vorzeitige Erfolg in Zeile 233–235 stützt sich auf die unvollständige Liste. `rdp/core/krdp_login.rs:57–81` verlangt bei entfallenem Empfänger und verbleibender Steuerung Rotation, `docs/TODO.md:102,106` trennt diese Pflicht von der Loopback-Bindung. Der letzte Widerruf hat einen eigenen Entfernungspfad.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Empfängermetadaten privat und atomar bestätigen, fehlenden Erstbestand von Lesefehlern unterscheiden. Bei nicht bestätigter Zuordnung die automatische Bereinigung unter Beibehaltung der bisherigen Anmeldewege nachholen; ungeklärte Zuordnung beim Widerruf nicht als bestätigte leere Liste werten. Prüfsignal: Auch nach vorübergehendem Persistenzfehler wird die fällige Rotation einschließlich Dienstaktualisierung abgeschlossen. Keine neue Wallet-Abfrage oder Änderung der Loopback-Bindung.

### R2-3-016 · Ausgebliebene Android-Startantworten belegen die Bridge-Warteschlange dauerhaft

- **Parameter:** P4.2, P4.3, P4.4
- **Schweregrad:** K1
- **Code-Beleg:** `apps/os/android/bridge.rs:22–24,63–104,216–267`: `dispatch` hinterlegt einen `Attempt` in der prozessweiten Map `launches`. Nach Ablauf der Wartezeit und einer möglichen Verlängerung bleibt der Eintrag stehen. Nur `finish_launch` entfernt ihn nach einer gültigen Antwort (269–318); `end_local_consent` (365–373) entfernt nur bereits vorgemerkte Zustimmungsanfragen.
- **Realer Auslösepfad & Auswirkung:** Bleibt eine Antwort der lokalen Bridge endgültig aus, ist der Aufruf beendet, aber der Platz bleibt belegt. Mit insgesamt 64 offenen Starts und Zustimmungsanfragen lehnt die Engine weitere Aufträge mit `android_local_launch_queue_budget_exceeded` ab. Auch längst abgelaufene Versuche zählen mit.
- **Prüfung auf bestehende Absicherung:** `apps/os/android/bridge_admission.rs:22–44,69–106` verwaltet die Zulassung getrennt, nicht die Start-Map. Verspätete Ergebnisse sind ausdrücklich vorgesehen; `apps/os/host_lifecycle.rs:126–175` ordnet sie der Dispatch-ID zu. Diese Prüfung räumt unbeantwortete Einträge nicht auf.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Aktive Versuche und die Zuordnung verspäteter Antworten trennen. Nach Ende der Zulassung aktive Plätze freigeben, nötige Korrelation begrenzt am vorhandenen Beleg halten und nur die passende Dispatch-ID aktualisieren. Prüfsignal: Ausbleibende Antworten verbrauchen nicht das gesamte aktive Budget; eine späte gültige Antwort wird weiterhin zugeordnet, ohne einen zweiten Start auszulösen.

### R2-3-017 · Ein fehlgeschlagener Threadstart lässt bereits gestartete Kinder ohne verlässliche Aufsicht zurück

- **Parameter:** P4.2, P5.1, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `elevate/os/shared/direct.rs:71–140,151–174`: `spawn` startet das Kind vor beiden `pump`-Threads und übergibt den einzigen `Child` an die Waiter-Closure. Beim Fehler des Waiter-Starts verbleibt nur `input.cancel()`. `apps/os/linux_os/launch.rs:108–128`: `Platform::dispatch` ignoriert das Ergebnis von `app-launch-reaper` und meldet den erfolgreichen Start.
- **Realer Auslösepfad & Auswirkung:** Das Betriebssystem lässt den Prozessstart zu, verweigert aber bei erschöpftem Threadkontingent den folgenden Thread. Eine Ausgabepumpe kann dabei panisch abbrechen. Scheitert der Warte-Thread, fehlt für das bereits laufende Kind der Besitzer, der nach dem Ende den Status abholt. Unter Linux kann ein Zombie bis zum Elternprozessende verbleiben.
- **Prüfung auf bestehende Absicherung:** `elevate/os/linux_os/tree.rs:53–78,137–150` trennt Signalisieren und Abholen. `apps/os/linux_os/window_correlation.rs:163–168` prüft nur, ob das Kind bereits beendet ist. Ein späteres Ende erfasst diese Momentaufnahme nicht. Siehe [Rust: thread::spawn](https://doc.rust-lang.org/std/thread/fn.spawn.html#panics) und [Rust: Child](https://doc.rust-lang.org/std/process/struct.Child.html#warning) (geprüft 24.12.2026).
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Einen aufnahmebereiten Reaper vor dem Prozessstart sichern oder den Kindbesitz bis zur bestätigten Übernahme rückholbar halten. Pumpen fehlbar starten; bei gescheitertem Elevate-Aufbau den eingeschlossenen Prozessbaum beenden und abholen. Eine bereits gestartete normale Nutzer-App weiterlaufen lassen und ihren Status durch den Reaper abholen. Prüfsignal: Fehler bei jedem Threadstart liefert einen konsistenten Zustand ohne Panik, verwaistes Kind oder Doppelstart.

### R2-3-018 · Rekonstruierte Bilddaten fehlen in der Speicherabrechnung der Paketmontage

- **Parameter:** P3.5, P4.3
- **Schweregrad:** K1
- **Code-Beleg:** `screen/core/video_assembly.rs:13–16,74–99,176–179,234–247,320–342`: `Assembler::store` addiert nur das empfangene Fragment zu `picture.bytes`. `fec::reconstruct` in `screen/core/fec.rs:130–176` erzeugt rekonstruierte Daten zusätzlich zu den noch vorhandenen Paritätsfragmenten. `held_bytes` summiert nur `picture.bytes`.
- **Realer Auslösepfad & Auswirkung:** Bei einem Mehrblockbild kommen für einen Block mit 100 Datenfragmenten 80 Daten- und 20 Paritätsfragmente an. Nach der Rekonstruktion verbleiben 120 Fragmente im Block, abgerechnet sind 100. Wartet das Bild noch auf einen Folgeblock, bleibt die Differenz bestehen. Bei mehreren unvollständigen Bildern kann die reale Belegung den vorgesehenen Gesamtgrenzwert überschreiten.
- **Prüfung auf bestehende Absicherung:** Die Geometrie ist zulässig (`screen/core/video_packet.rs:31–45,152–170`). Bildzahl, Maximalgröße und Ablaufzeit begrenzen den Umfang weiterhin; es liegt kein unbegrenztes Wachstum vor. Die Verdrängung in `push` entscheidet jedoch mit dem zu kleinen Zähler.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Nach erfolgreichem Aufbau nicht mehr benötigte Paritätsdaten freigeben und die verbleibenden Fragmente exakt buchen. Temporären Arbeitsbedarf separat begrenzen. Prüfsignal: Die gezählten Nutzbytes entsprechen nach jedem Block den tatsächlich gehaltenen Fragmenten; dieselben Pakete ergeben dieselbe Nachricht und dieselbe Rekonstruktionszahl ohne Änderung an UDP oder QUIC.

### R2-3-019 · Das MCP-Relay puffert Nachrichten beim automatischen Neustart ohne Speicherbudget

- **Parameter:** P1.4, P3.5, P4.3
- **Schweregrad:** K1
- **Code-Beleg:** `mcp_launcher/os/shared/relay.rs:39,60–82,120–137`: `run` erzeugt einen unbegrenzten Ereigniskanal, `pump` sammelt die gesamte Zeile per `read_until`. `Relay::start` (141–164) wartet während eines Updates bis zu 15 Minuten. `wait` und `enqueue` (256–309) übernehmen weiter Nachrichten in eine `VecDeque`. `write_line` (352–360) schreibt synchron.
- **Realer Auslösepfad & Auswirkung:** Während die Laufzeit noch nicht wieder verfügbar ist, kann der Host bereits mehrere große Aufträge übergeben. Die Eingabepumpe nimmt sie weiter an; ihr Speicherbedarf summiert sich im Kanal und in der Warteschlange. Bei stockendem Empfänger kann auch der normale Ereigniskanal anwachsen. Der Umfang hängt von den ausstehenden Bytes ab, nicht von einer festen Grenze.
- **Prüfung auf bestehende Absicherung:** Lokale Pings werden beantwortet, passende Abbrüche können einen Auftrag aus der Warteschlange nehmen, und Ghost-Sitzungen haben eine eigene Abschlussregel. Keine dieser Regeln begrenzt eine einzelne Zeile oder den gesamten Rückstau. Der Zeitgrenzwert des Update-Wartens ist kein Bytebudget.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Gemeinsames Bytebudget für Eingabe, Ereignisse und Warteschlange mit Rückstau zum Sender; große gültige Nachrichten bei Bedarf geschützt und begrenzt auslagern. Einen unabhängigen Fortschritt für Antworten, Ping, Abbruch und Stopp erhalten. Prüfsignal: Speicher bleibt auch während des gesamten Updatefensters begrenzt, Bestandsaufträge bleiben geordnet, Ghost-Sitzungen werden nicht erneut gestartet und keine bereits wirksame Aktion wird wiederholt.

### R2-3-020 · DXGI verliert beim Desktopwechsel den Besitzer des geöffneten Desktop-Handles

- **Parameter:** P3.4, P4.2, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `screen/os/windows/capture_prepared.rs:264,330,406` aktiviert `following_input_desktop` aus `screen/os/windows/capture_dxgi.rs:143–147`. `screen/os/windows/dxgi_rebuild.rs:147–158` → `screen/os/windows/dxgi_prepared.rs:132–152` → `screen/os/windows/dxgi_desktop.rs:49–82`: `attach` öffnet den Eingabedesktop, bindet bei Namenswechsel den Thread und ruft anschließend bedingungslos `CloseDesktop(input)` auf.
- **Realer Auslösepfad & Auswirkung:** Gelingt die Bindung eines berechtigten Aufnahme-Threads an einen gewechselten Desktop, verwendet er das Handle beim Schließversuch noch. Die Rückgabe wird ignoriert, das Handle danach nicht mehr verwaltet. Bei weiteren erfolgreichen Wechseln bleiben offene Handles im Aufnahmeprozess zurück.
- **Prüfung auf bestehende Absicherung:** [Microsoft: CloseDesktop, Remarks](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-closedesktop) beschreibt das Scheitern bei noch verwendeten Desktop-Handles (geprüft 24.12.2026). Der Namensvergleich verhindert überflüssige Wechsel, nicht den Fehler nach erfolgreichem Wechsel. Der an einen festen Desktop gebundene Login-Helper ist hier nicht der Auslöser.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Auf dem Aufnahme-Thread eigene Desktop-Handles bis zur Ablösung halten und danach geprüft freigeben. Beim Abschluss die ursprüngliche Bindung wiederherstellen, sofern möglich; geliehene Handles aus `GetThreadDesktop` nie selbst schließen. Prüfsignal: Nach wiederholtem Wechsel wächst die Zahl offener eigener Handles nicht; unveränderte Berechtigungen und unveränderter Rückfall bei verweigertem Wechsel.

### R2-3-021 · WASAPI und Media Foundation gleichen COM-Initialisierungen nicht aus

- **Parameter:** P3.4, P4.2, P5.2
- **Schweregrad:** K1
- **Code-Beleg:** `screen/os/windows/audio_wasapi.rs:110–116,245–258,379–392`: `Capture::open` und `Output::open` rufen bei jedem Öffnen `com()` auf. Ein erfolgreicher `CoInitializeEx`-Aufruf erhält keinen Freigabewächter. `screen/os/windows/mf_common.rs:126–131,146–156`: `ensure_com` speichert nur ein Thread-Bool, auch wenn die Initialisierung scheitert.
- **Realer Auslösepfad & Auswirkung:** Bei erfolgreicher Initialisierung und anschließend fehlgeschlagenem Öffnen eines Audiogeräts bleibt die COM-Referenz des Threads bestehen. Ein erneuter Versuch im selben Thread erhöht die Zahl nicht ausgeglichener Initialisierungen. Im MF-Pfad kann der Thread nach echtem Initialisierungsfehler irrtümlich als bereit gelten und die Initialisierung nicht wiederholen.
- **Prüfung auf bestehende Absicherung:** `Event::drop` (Audio, 99–104) schließt das Ereignis, nicht das COM-Apartment. Auch ein zweiter erfolgreicher Aufruf mit `S_FALSE` erfordert einen Ausgleich; ein bereits bestehender inkompatibler Modus verleiht keinen eigenen Initialisierungsanteil ([Microsoft: CoInitializeEx](https://learn.microsoft.com/en-us/windows/win32/api/combaseapi/nf-combaseapi-coinitializeex), geprüft 24.12.2026). Ein konkreter Audiogeräteausfall durch diesen Zähler ist nicht behauptet.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Threadgebundenen COM-Besitz modellieren und erst nach Freigabe abhängiger Schnittstellen auf dem Initialisierungsthread ausgleichen. Vorhandenes Apartment bei `RPC_E_CHANGED_MODE` weiter nutzen, echte Fehler an den bestehenden Rückfallweg geben. Prüfsignal: Ausgeglichene eigene Initialisierungen bei Erfolg, frühem Fehler und Wiederöffnung; kein Abbau eines fremd initialisierten Apartments.

## K2 · Mittel

### R2-3-022 · Der globale Codec-Cache hält seine Sperre über Prozessstart und Antwortwartezeit

- **Parameter:** P4.2, P4.3
- **Schweregrad:** K2
- **Code-Beleg:** `screen/os/shared/host_worker_backend.rs:244–265`: `encoders` und `codec_trust` nutzen die Sitzungsabfrage. `screen/os/shared/host_worker_session_queries.rs:288–317,325–329`: `followed_offers` hält `OFFERS` beim Aufruf von `ask_in`. `ask_with` (144–205) startet einen Prozess, wartet auf die Antwort und anschließend auf dessen Ende.
- **Realer Auslösepfad & Auswirkung:** Nach Ablauf der Cachegültigkeit antwortet ein Abfrageprozess verzögert. Eine gleichzeitige Abfrage für eine neue Sitzung und das Eintragen des bereits abgeschlossenen Warm-ups (357–363) müssen auf die alte Abfrage warten. Betroffen ist die Aushandlung, nicht die laufende Dekodierung. Ein dauerhafter Deadlock ist nicht belegt.
- **Prüfung auf bestehende Absicherung:** Die Zeitgrenzen von fünf Sekunden für die Antwort und einer Sekunde für den Prozessausstieg (46–48) begrenzen diese Wartephasen, beseitigen aber nicht das Warten unter dem globalen Mutex. Der Generationsvergleich findet erst nach dem Sperren statt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Unter kurzer Sperre den Stand lesen und eine laufende Abfrage je Generation vormerken. Prozesskommunikation außerhalb der Sperre; das Ergebnis nur bei weiterhin passender Generation und Aktualität veröffentlichen. Prüfsignal: Gleichzeitige Aufrufer derselben Generation teilen eine Abfrage, ein Sitzungswechsel wartet nicht auf die alte und erhält keine veralteten Angebote.

### R2-3-023 · Linux-Effektivbenutzer wird im gemeinsamen Host-Adapter per FFI ermittelt

- **Parameter:** P2.2
- **Schweregrad:** K2
- **Code-Beleg:** `screen/os/shared/host_worker_session_queries.rs:293–305` (`followed_offers`) führt im gemeinsamen Modul unmittelbar `unsafe { libc::geteuid() }` aus. Die benachbarte Sitzungsentscheidung liegt bereits in `screen/os/linux_os/active_session_spawn.rs:98–111` (`has_own_session`, `for_worker`).
- **Realer Auslösepfad & Auswirkung:** Meldet der Sitzungsadapter kein Ziel, entscheidet der gemeinsame Code auf Linux selbst anhand der effektiven UID und der Sitzungsvariablen über das Kachelangebot. Dadurch hängt die gemeinsame Entscheidung direkt von einer Unix-API ab. Kein behaupteter Laufzeitfehler des UID-Abrufs.
- **Prüfung auf bestehende Absicherung:** Das Linux-`cfg` verhindert die Übersetzung auf Windows, nicht den in P2.2 und `AGENTS.md` ausdrücklich ausgeschlossenen Systemaufruf in `os/shared/`. Die Kachelregel selbst ist kein Defekt.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Eine typisierte Sitzungsentscheidung im Plattformadapter liefern. Prüfsignal: Root ohne eigene oder verfolgte Sitzung bietet unverändert nur Kacheln an; eine eigene Sitzung nutzt den lokalen Bestand, eine verfolgte den Bestand des Zielkontos. Kein neues IPC-Feld und keine Änderung der Systemrechte.

## K3 · Niedrig

### R2-3-024 · Hostprozess-Client überschreitet die Kohäsionsgrenze

- **Parameter:** P2.3
- **Schweregrad:** K3
- **Code-Beleg:** `screen/os/shared/host_worker_client.rs:1–530` umfasst 530 Zeilen. `SpawnJob`, `start_spawner`, `spawn` und `wait_for` (108–167) regeln die Prozessausführung; `WorkerLink` (242–473) regelt Sitzungsbindung, IPC, Fehler, Prozessende und Freigabe.
- **Realer Auslösepfad & Auswirkung:** Der reguläre Sitzungsstart und eigenständige Sitzungsabfragen verwenden denselben Spawner. Änderungen an dessen Laufzeit betreffen eine Datei, die zugleich die Antwort- und Abbruchlogik des Bildkanals trägt. Befund allein zur Wartbarkeit, kein abgeleiteter Funktionsausfall.
- **Prüfung auf bestehende Absicherung:** Leser, Protokollierung und Sitzungsabfragen sind bereits ausgelagert (39–56); der gemeinsame Spawner bleibt integriert. Die Überschreitung ist bestehende technische Schuld, kein neu eingeführter Versionsfehler.
- **Rückwärtskompatibler Lösungsvorschlag & Null-Regressions-Nachweis:** Beim nächsten substanziellen Eingriff Prozessstart und begrenztes Warten zusammen in ein internes Untermodul verlagern. Prüfsignal: Dateien unter der Projektgrenze, weiterhin genau ein langlebiger Spawner, gleiches Exit-/Timeout-Verhalten und unveränderte öffentliche Schnittstelle.

## Prüfgrenzen und Übergabe

**Bilanz:** 24 Befunde: K0 **1**, K1 **20**, K2 **2**, K3 **1**. Die IDs R2-3-001 bis R2-3-024 sind fortlaufend vergeben.

Folgende sechs Gegenproben erklären, warum aus der statischen Suche keine separaten Befunde zu diesen Stellen abgeleitet wurden:

1. **Login-Identität:** `login/os/linux_os/service.rs:45–60,86`, `login/os/linux_os/spawn.rs:86`, `login/os/windows/pipe.rs:182–235`, `login/core/authority.rs:93` und `login/core/gateway_types.rs:180` zeigen Peeridentifikation, Hashprüfung und Zielkontoprüfung als eigenständige Schritte. R2-3-005 betrifft nur den Antwortabschluss.
2. **Bild- und Eingabeprotokoll:** `screen/core/worker_request_wire.rs:20–77` begrenzt den Vorlauf und versieht optionale Einstellungen mit Standardwerten. `screen/core/input_calls.rs:27–79` teilt blockierende Texteingaben unter Erhalt der Zeichengrenzen. `screen/core/cursor_overlay.rs:39–42,124–170` prüft Aushandlung und Pixelgröße. `screen/core/decoder_health.rs:221–294` unterscheidet Fehler, Latenz und ausbleibende erste Bilder.
3. **Aufnahmeressourcen:** `screen/os/windows/capture_wgc.rs:139–160,218–267`, `screen/os/linux_os/pipewire_stream.rs:401–431`, `screen/os/linux_os/x11_capture_shm.rs:46–92` und `screen/os/linux_os/vaapi_surface.rs:99–150` enthalten explizite Freigabe- bzw. Bereichsprüfungen. Diese Belege sind kein Nachweis funktionierender Geräte.
4. **Fensterfamilien:** `remote_window/os/shared/family_source.rs:144–250` prüft vor der Ausgabe erneut die gültige Familiengrenze sowie beim Übernehmen eines Bildes die Grant-Identität. Aus der Behandlung von `WouldBlock` allein folgt kein belegter dauerhafter Bildverlust.
5. **Projekt und Partner:** `project/os/shared/submit.rs:318–355` veröffentlicht den Mitgliederauftrag über den gemeinsamen Zustand und erkennt eine laufende Abgabe. `partner/os/shared/coordinator.rs:348–425` prüft Route, bereits bekannte Anfragen, Epoche und Sequenz. Der Antwortverlust in R2-3-009 liegt nicht in dieser Eingangsprüfung.
6. **KRdp:** `rdp/os/linux_os/krdp.rs:269–321,370–395` behandelt Loopback-Argumente und die Dienstkonfiguration. R2-3-015 betrifft nur den Empfängernachweis für die Rotation.

**Offen:** Neon-Gegencheck für alle 24 IDs und endgültige Priorisierung durch die Gesamtleitung. Nicht ausgeführt: Builds, Tests, Hardwareversuche, Laufzeitmessungen, Veröffentlichung. Die Prüfung umfasst keine Produktcodeänderung und keinen Nachweis eines installierten Updates. Eine vollständige Beurteilung jedes plattformspezifischen Laufzeitpfades ist aus dieser statischen Prüfung nicht ableitbar.
