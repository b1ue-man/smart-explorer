# R1-1 · Core, Storage und se-agent · Astra

**Quellstand:** 24.12.2026, HEAD `45209f42`. **Einstufung vor Neon-Gegenprüfung:** 2 × K0, 11 × K1, 5 × K2, 2 × K3.

**Methode und Grenzen.** Statischer Querschnitt über 558 Rust-Dateien (Core 133, Storage 421, se-agent 4) und die drei Paketmanifeste. Ausgewählte Aufrufketten bis zum OS-Adapter, Fehlerzweig oder Journalzustand vertieft. Die Musterprüfung umfasste `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `unsafe`, `let _ =`, `.ok()`, Plattformimporte, Plattformauswahl und Dateigrößen. Kein zeilenweiser Vollnachweis für 108.660 Quellzeilen, keine gezielte Schwachstellensuche, keine Kryptanalyse, keine Builds oder Tests. Die P1-Nachweise sind aus den Verträgen abgeleitete Soll-Ergebnisse für die Gegenprüfung, keine ausgeführten Tests.

**Gegenprobe für alle IDs:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` P1–P5/P8, `AGENTS.md`, `docs/ARCHITEKTUR.md` und `docs/TODO.md`. Keine dort dokumentierte Nutzerentscheidung verlangt eine der nachstehenden Fehlerfolgen. Die Aussagen zu Bibliotheks- und Protokolleinstiegen gelten für die genannten öffentlichen Funktionen bzw. den direkten Agent-Dispatcher. Aufrufer in Transfer, Engine, CLI, GUI und Mobile, vorgefertigte Agent-Binaries und das Testregister liegen außerhalb des Lesebereichs. Keine Behauptung, dass jede Oberfläche jeden Fall auslöst. Alle Vorschläge kommen ohne zusätzliche Freigabe, Rückfrage, Einrichtung oder Änderung des Updatepfads aus.

## K0 · Blocker

### R1-1-001 · Parallele Erstnutzung kann Originalsicherungen dauerhaft unlesbar machen

**Parameter:** P1.1, P4.1, P4.2 · **Schweregrad:** K0

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/content_replace.rs:43–66` (`content_replace`), `native/crates/storage/src/vfs/os/shared/replace_journal.rs:170–180,339–375,442–461` (`open_default`, `begin`, `default_key`), `native/crates/core/src/creds/os/shared.rs:43–45,76–78`, `native/crates/core/src/creds/os/linux_os.rs:48–54`, `native/crates/core/src/creds/os/linux_file_store.rs:64–106` (`FileStore::set/get`), `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:23–43` (`undo`).

**Auslösepfad und Auswirkung:** Annahme: Zwei Prozesse starten im selben Linux-Profil erstmals je einen echten Ersetzungslauf. Beide lesen vor dem ersten Speichern „nicht vorhanden“. Prozess A speichert seinen Journalwert, liest ihn zurück und öffnet sein Journal. Prozess B speichert anschließend seinen frisch erzeugten Wert über denselben Account und liest ihn zurück. A schreibt Laufkopf und Original mit seinem bereits gehaltenen Wert. Nach Ende von A öffnet das Standardjournal nur noch mit dem Wert von B. Der Lauf von A scheitert bereits beim Lesen des Kopfes. Wenn das Ersetzen die einzige Originalfassung überschrieben hat, fehlt damit die nutzbare Rücksicherung.

**Absicherung geprüft:** Die Dateisperre gilt je `get` bzw. `set`, nicht über die Folge Lesen–Anlegen–Lesen. `set` ersetzt vorhandene Datensätze. Das abschließende Lesen verhindert keine spätere Überschreibung; der Mutex des Ersetzungslaufs schützt nur diesen Lauf. Das Problem ist die Koordination der erstmaligen Anlage, nicht das Speicherformat.

**Fix und P1-Nachweis:** Bei fehlendem Wert eine private prozessübergreifende Initialisierungssperre im Profil nehmen, unter dieser Sperre erneut lesen und nur bei weiter bestehender Abwesenheit einmal anlegen. Lesefehler nicht als Abwesenheit behandeln. Bestehenden Account, Wert und Journalformat erhalten. Soll: Beide gleichzeitig angelegten Läufe lassen sich nach Neustart rückgängig machen, ein vorhandener Wert wird nie rotiert. Ein bereits überschriebener Wert lässt sich durch den Fix nicht zurückholen.

### R1-1-002 · Verlorene FTP-Umbenennungsantwort löscht die Sicherung einer bereits ersetzten Datei

**Parameter:** P1.1, P4.1, P4.4 · **Schweregrad:** K0

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:119–150,254–286` (`process`, `publish`), `native/crates/storage/src/ftp/core/ftp.rs:165–183,364–385` (`FtpBackend::publish/promote_staged`), `native/crates/storage/src/ftp/core/staging.rs:135–193` (`publish_with`), `native/crates/storage/src/ftp/core/io_adapters.rs:129–148` (`with_stream_mutation`), `native/crates/storage/src/vfs/os/shared/replace_journal_run.rs:133–147,213–223` (`applied`, `abandon`, `finish`).

**Auslösepfad und Auswirkung:** Annahme: Ein FTP-Server führt das Ersetzen per RNTO aus; vor Empfang seiner Bestätigung bricht die Verbindung ab. Das Backend reicht den Fehler weiter. `publish` meldet `Failed`; `process` ruft `abandon` auf und entfernt Eintrag und Originalsicherung. Betrifft der Lauf nur diese Datei, entfernt `finish` zusätzlich den Lauf und gibt keine Undo-ID zurück. Auf dem Server stehen bereits die neuen Bytes.

**Absicherung geprüft:** Die Stage-Prüfung und das abschließende STOR-Ergebnis liegen vor RNTO. Die Pool-Markierung `Suspect` korrigiert keinen Veröffentlichungszustand. `written_back` läuft nur bei gemeldetem Erfolg. `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:130–149` könnte einen offenen Eintrag anhand von Original- und Zielhash auflösen, erhält ihn aber nicht mehr. Die dokumentierte FTP-Grenze beim exklusiven Anlegen verlangt keine Löschung dieser Sicherung.

**Fix und P1-Nachweis:** Fehler vor Veröffentlichungsbeginn von unklarem Ausgang nach dem Aufruf trennen. Bei unklarem Ausgang Original und `pending`-Eintrag samt Lauf-ID behalten, das Ziel frisch prüfen und eine Abweichung als Konflikt melden. Kein blindes Wiederholen von RNTO. Soll: Nach Antwortverlust bleibt Undo möglich; nach gesichert unterbliebener Änderung bleibt die Zieldatei unangetastet. Vorhandene Journalfelder und FTP-Befehle genügen.

## K1 · Hoch

### R1-1-003 · Undo arbeitet nach einem Namenskonflikt im neu belegten Pfad weiter

**Parameter:** P4.1, P4.4, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/content_replace.rs:296–325` (`drive`), `native/crates/storage/src/vfs/os/shared/content_replace_names.rs:104–121,275–288` (`replace_names`, `rename_one`), `native/crates/storage/src/vfs/os/shared/replace_journal_rename.rs:98–145,149–176` (`undo_renames`, `restore`), `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:42–85,120–150` (`undo`, `restore`).

**Auslösepfad und Auswirkung:** Lokaler Lauf mit Inhalt und Namen: `alt.txt` mit Inhalt `alt` wird zu `neu.txt` mit Inhalt `neu`. Annahme: Vor Undo wird eine unabhängige `alt.txt` mit Inhalt `neu` angelegt. Die Rückbenennung meldet „der frühere Name ist wieder belegt“. Die Inhaltsphase greift trotzdem auf `alt.txt` zu, erkennt den passenden Zielhash und schreibt dort `alt`. Die eigentlich geänderte `neu.txt` bleibt stehen; der Inhaltseintrag wird als wiederhergestellt markiert. Bei einem blockierten Elternordner laufen auch nachfolgende Kind-Rückbenennungen im wieder belegten Verzeichnis.

**Absicherung geprüft:** Rückwärtsreihenfolge und No-Replace schützen den einzelnen Namensschritt. An die Inhaltsphase geht nur die Anzahl offener Schritte, keine Liste blockierter Originalpfade. Der Inhaltsvergleich belegt Bytegleichheit, nicht die Zuordnung zum erfolgreichen Namensschritt. Der vorhandene Positivfall `native/crates/storage/src/vfs/os/shared/content_replace_names_tests.rs:148–212` lässt den Originalpfad frei.

**Fix und P1-Nachweis:** Gescheiterte Rückbenennungen als Abhängigkeiten nach Originalpfad und Verzeichnispräfix führen. Betroffene Kind- und Inhaltseinträge unverändert offen lassen; unabhängige Einträge weiter bearbeiten. Soll: Beide Dateien bleiben im Konfliktfall unverändert; nach Freiwerden des Namens stellt ein erneutes Undo Name und Inhalt wieder her. Kein neues Datensatzformat nötig.

### R1-1-004 · Erfolgreiche Umbenennungskette wird als Teilfehler gemeldet

**Parameter:** P4.1, P5.2, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/agent_proto/os/shared/content_replace.rs:329–349` (`ReplaceProgram::rename`), `native/crates/storage/src/vfs/os/shared/content_replace_names.rs:168–209,215–247,258–288` (`rename_in_folder`, `order`, `rename_one`), `native/crates/storage/src/vfs/os/shared/content_replace.rs:145–150,173–182,243–260` (`skip`, `renamed`, `summary`).

**Auslösepfad und Auswirkung:** Im selben Ordner liegen `a.txt` und `aa.txt`. Bei der normalen Ersetzung `a` → `aa` nur in Dateinamen wird zuerst `aa.txt` → `aaaa.txt`, dann `a.txt` → `aa.txt` ausgeführt. Die Endliste enthält beide Sollnamen. Beim ersten Schritt fordert der Code dennoch die Abwesenheit von `aa.txt`. Ergebnis: einmal `VerifyFailed`, einmal Erfolg statt zwei Erfolgen; Vorschau und tatsächlicher Zähler weichen ab.

**Absicherung geprüft:** `order` gibt den Namen korrekt frei, `Names::moved` führt den Belegungsstand fort. Erst die gemeinsame Schlussprüfung ignoriert die geplante Wiederbelegung. `native/crates/storage/src/vfs/os/shared/content_replace_names_tests.rs:326–349` prüft die Sortierung der Kette, nicht ihre Schlussprüfung.

**Fix und P1-Nachweis:** Bei der Rückleseprüfung verlangen, dass sämtliche erfolgreichen Ziele existieren und nur nicht wiederverwendete Quellen fehlen. Die Sollmenge aus den tatsächlich gelungenen Schritten bilden. Soll: zwei Erfolge für die Kette, weiterhin Konflikt bei fremd belegtem Ziel, unveränderte Reihenfolge und Undo-Datensätze.

### R1-1-005 · Doppelte Dateiauswahl ersetzt mehrfach und lässt Undo unvollständig

**Parameter:** P4.1, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/agent_proto/os/shared/content_replace.rs:77–87` (`ReplaceSelection`), `native/crates/storage/src/vfs/os/shared/content_replace.rs:43–70,95–102,331–380,413–438,457–475` (`prepare`, `content_stage`, `forward`, `by_file`), `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:41–85,119–140` (`process`), `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:46–77,93–109,130–149` (`undo`, `entries`, `restore`).

**Auslösepfad und Auswirkung:** Annahme: Der Aufrufer der öffentlichen VFS-Funktion übergibt zweimal denselben relativen Pfad in `Files`. Bei einem schreibbaren nichtlokalen Backend mit einem Worker ändert `x` → `xx` den Dateiinhalt erst in `xx`, anschließend in `xxxx`. Undo prüft zuerst den ältesten Eintrag, meldet dort eine Änderung und stellt mit dem zweiten nur `xx` wieder her. Es ist ein zweites Undo nötig.

**Absicherung geprüft:** Nur `All` verwendet eine Menge bereits gesehener Pfade. Nur `Hits` gruppiert pro Datei. `Files` reicht jeden Eintrag ohne ursprüngliche Größe oder Zeit weiter. Die zweite Verarbeitung liest den gerade veröffentlichten Zustand als neue Ausgangslage. Kein Nachweis, welche Oberflächen Duplikate übergeben.

**Fix und P1-Nachweis:** Exakt gleiche relative Pfade je Lauf vor dem Versand einmalig in Eingabereihenfolge übernehmen. Nicht nach Kleinbuchstaben, Unicode-Normalform oder bloßem Dateinamen zusammenfassen. Soll: Ein Eintrag, eine Ersetzung und ein Undo; verschiedene literale Pfade bleiben getrennt. Bestehende Journale weiterhin lesen.

### R1-1-006 · Ersetzungsjournal schreibt Laufköpfe oberhalb der eigenen Lesegrenze

**Parameter:** P1.1, P4.1, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/agent_proto/os/shared/content_replace.rs:223–253` (`ReplaceProgram::new`), `native/crates/storage/src/vfs/os/shared/replace_journal.rs:32–36,218–237,260–295,339–375` (`RECORD_LIMIT`, `read_record`, `write_record`, `history`, `begin`), `native/crates/storage/src/vfs/os/shared/replace_journal_run.rs:224–236` (`finish`), `native/crates/storage/src/vfs/os/shared/replace_journal_seal.rs:187–193` (`open_from`), `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:35–43` (`undo`).

**Auslösepfad und Auswirkung:** Annahme: Ein lokaler VFS-Lauf ersetzt einen Treffer durch 1.048.576 ASCII-Zeichen im Normalmodus; genügend Speicherplatz ist vorhanden. Bereits der Ersetzungstext füllt die gesamte Lesegrenze aus. Der vollständige JSON-Kopf ist größer. Schreiben und Ersetzen laufen durch, die Historie zeigt anschließend `Unreadable`, Undo scheitert am Kopf vor dem Zugriff auf die Sicherung.

**Absicherung geprüft:** `native/crates/storage/src/vfs/os/shared/replace_journal_space.rs:85–118` kalkuliert den Platz inklusive JSON-Escaping, erzwingt aber keine Lesbarkeit. Die Lesegrenze betrifft den deserialisierbaren Kopf, nicht das Dateivolumen. Bei `Files` wird die lokale Ersetzung nicht als Agent-Suchrahmen versandt. Die Sicherung ist noch vorhanden, daher K1 statt K0.

**Fix und P1-Nachweis:** Lese- und Schreibvertrag für den vollständigen serialisierten Kopf vereinheitlichen. Große Texte separat in begrenzten, versiegelten Abschnitten halten; im bisherigen Kopf kompatible Vorschau und additive Referenz ablegen. Vorhandene übergroße Köpfe über einen speicherbegrenzten Lesepfad erschließen. Soll: Kurze Köpfe unverändert lesbar; beim Grenzfall sind Historie und Undo nach Neustart nutzbar, ohne die zulässige Ersetzungslänge zu verkürzen.

### R1-1-007 · Später Verzeichnis-Sync-Fehler trennt Verbindung und gespeicherte Anmeldung

**Parameter:** P1.1, P4.1, P5.2 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/core/src/creds/os/shared.rs:205–216,242–247,273–301,325–344` (`save_connections_to`, `save_connection_with_secret`, `remove_connection`), `native/crates/core/src/creds/core/transaction.rs:9–35` (`commit_secret_and_metadata`, `rollback_error`), `native/crates/core/src/support_dirs.rs:83–112` (`write_private_atomic`), `native/crates/core/src/host/os/unix_replace.rs:7–9`, `native/crates/core/src/creds/os/private_storage_unix.rs:177–179`.

**Auslösepfad und Auswirkung:** Annahme: Beim Anlegen einer Verbindung in Linux gelingt das Speichern der Anmeldung und das Umbenennen der neuen `connections.txt`. Erst die anschließende Synchronisierung des Elternverzeichnisses meldet einen I/O-Fehler. Der neue Listeneintrag ist jetzt sichtbar, die Transaktion löscht jedoch die neu gespeicherte Anmeldung und meldet „vorheriger Zustand wiederhergestellt“. Beim Entfernen ist der umgekehrte Zustand möglich: Eintrag bereits entfernt, Anmeldung zurückgeschrieben.

**Absicherung geprüft:** Die Schreibsperre serialisiert Prozesse, trennt aber nicht die Zeitpunkte vor und nach Rename. Das Löschen des alten Stage-Pfads macht ein gelungenes Rename nicht rückgängig. Auch `native/crates/core/src/creds/os/linux_file_store_fs.rs:231–253` (`write_entry`) und `native/crates/core/src/creds/os/linux_file_store.rs:138–152` (`delete`) können nach Rename bzw. Unlink einen Sync-Fehler liefern. Die Transaktion behandelt dort jeden Fehler wie eine unterbliebene Mutation.

**Fix und P1-Nachweis:** Intern zwischen nicht veröffentlicht, sichtbar mit unbestätigter Dauerhaftigkeit und bestätigt unterscheiden. Unter derselben Sperre den Istzustand beider Teile abgleichen; nur bei belegtem Rückstand kompensieren und das Ergebnis prüfen. Unbestätigte Dauerhaftigkeit ausdrücklich melden. Soll: Fehler vor Rename bewahrt den Altstand; Fehler danach führt nie zu einer falschen Wiederherstellungsmeldung oder zur Kombination aus neuem Eintrag und zurückgenommener Anmeldung. TSV, Accountnamen und Secret-Format bleiben gleich.

### R1-1-008 · Berechtigter Baum-Upload scheitert unter `--serve-root` am temporären Verzeichnis

**Parameter:** P4.4, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `se-agent/src/main.rs:27–49` (`main`), `native/crates/storage/src/agent_proto/os/linux_os/sandbox.rs:61–65,98–145` (`restrict_filesystem`), `native/crates/storage/src/agent_proto/core/server.rs:340–343` (`dispatch`), `native/crates/storage/src/agent_proto/os/shared/put_tree.rs:97–106,229–239` (`BufferedTreeReceiver::create`, `handle_put_tree`), `native/crates/storage/src/agent_proto/os/shared/promotion.rs:12–35,73–86` (`StagingArea::create`, `spool_root`).

**Auslösepfad und Auswirkung:** Annahme: Linux mit erfolgreicher Root-Bindung auf `/srv/daten`, schreibbarem Ziel `/srv/daten/import` und Prozess-Temp-Verzeichnis `/tmp`. Ein gültiges `PutTree` prüft das Ziel und versucht unmittelbar danach, sein Spool-Verzeichnis in `/tmp` anzulegen. Diese Erstellung ist außerhalb des zugelassenen Baums nicht gestattet. Der Upload endet bereits vor dem Empfang der ersten Baumzeile.

**Absicherung geprüft:** Die Root-Beschränkung arbeitet wie vorgesehen. Die Sonderbehandlung in `main` schaltet nur den externen Digest-Cache ab. Der gemeinsame Spool wählt unter Linux ausnahmslos das Prozess-Temp-Verzeichnis. Ein bereits innerhalb der Root liegendes Temp-Verzeichnis ist nicht betroffen.

**Fix und P1-Nachweis:** Für den gebundenen Agenten vor dem Workerstart einen eigenen privaten Spool-Kontext innerhalb des erlaubten Speichers bereitstellen. Interne Ablage von den Nutzdateien und vom Veröffentlichungsziel trennen; für den Root-Zielfall private temporäre Handles ohne sichtbare Zielkinder verwenden. Keine Ausweitung der Root-Rechte. Soll: Gültiger Import gelingt, ein abgebrochener oder ungültiger Empfang legt keine Nutzdatei an. Ungebundener Betrieb und Wire-Format bleiben gleich.

### R1-1-009 · Der Agent veröffentlicht nach einem Abbruch weiterhin Dateien

**Parameter:** P4.1, P4.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/agent_proto/core/server_session.rs:116–129,168–185,240–259` (`route`, `route_upload`, `close`, `cancel`), `native/crates/storage/src/agent_proto/core/server.rs:236–239,302–304,340–343,356–359` (`dispatch`), `native/crates/storage/src/agent_proto/os/shared/put_tree.rs:190–220,236–261` (`BufferedTree::publish_local`, `handle_put_tree`), `native/crates/storage/src/agent_proto/os/shared/promotion.rs:164–185` (`StagedLocalFile::publish_local`), `native/crates/storage/src/agent_proto/os/shared/transfer.rs:112–129` (`copy_file_safe`).

**Auslösepfad und Auswirkung:** Annahme: Ein mehrteiliger `PutTree` ist vollständig empfangen. Während die erste Datei aus dem Spool kopiert wird, trifft `Cancel` ein. Die Schleifen legen trotzdem noch Verzeichnisse an bzw. veröffentlichen die folgenden Dateien. Auch beim regulären `Copy` reicht der Dispatcher das vorhandene Abbruchsignal nicht an die lokale Kopie weiter. Damit kann ein Ziel noch nach dem Abbruch ersetzt werden.

**Absicherung geprüft:** `End` entfernt den Upload-Sender, nicht den aktiven Abbruchmerker. `Cancel` setzt ihn bis zum Workerabschluss. Die letzte Prüfung im Baumempfang steht vor `receiver.accept`; die Veröffentlichungsfunktionen erhalten den Merker nicht. Die blockweise Abbruchprüfung in `native/crates/storage/src/agent_proto/os/shared/stage_ops.rs:68–104` betrifft `CopyToStage`, nicht `Copy`.

**Fix und P1-Nachweis:** Abbrechbare interne Varianten mit demselben Merker verwenden, vor Verzeichnisanlage, zwischen Kopierblöcken und unmittelbar vor Veröffentlichung prüfen. Schon veröffentlichte Einträge nicht pauschal löschen, unveröffentlichte eigene Stages aufräumen. Soll: Abbruch vor dem ersten Rename lässt das Ziel unverändert; nach dem ersten Rename bleibt genau der schon bestätigte Teil erhalten. Bestehende Frames und synchrone API-Aufrufer bleiben kompatibel.

### R1-1-010 · Gültige lange Zieldateinamen scheitern an Agent-Stages

**Parameter:** P5.3, P2.4 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/agent_proto/core/server.rs:255–264,302–304,340–343,351–354` (`dispatch`), `native/crates/storage/src/agent_proto/os/shared/transfer.rs:48–56,112–114,131–159` (`create_staged_file`), `native/crates/storage/src/agent_proto/os/shared/promotion.rs:164–175` (`publish_local`), `native/crates/storage/src/agent_proto/os/shared/batch_put.rs:66–91,159–166,203–225` (`EntryStage::create`, `handle_put_batch`), `native/crates/storage/src/vfs/core/staging_names.rs:6–26` (`fit_stage_name`).

**Auslösepfad und Auswirkung:** Annahme: Kurzes, schreibbares Zielverzeichnis auf einem Dateisystem mit einer 255-Byte-Komponentengrenze. Eine Datei mit 250 ASCII-Bytes im Namen passt. Bei `Write`, `Copy`, `PutTree` und `BatchPut` hängt der Agent den vollständigen temporären Suffix an diese 250 Bytes. Der temporäre Name überschreitet die Grenze; die Erstellung scheitert, obwohl der endgültige Name gültig ist.

**Absicherung geprüft:** `native/crates/storage/src/agent_proto/core/batch_limits.rs:106–127` prüft den Gesamtpfad für das Ergebnisframe, nicht die erzeugte Komponente. Die Wiederholungen behandeln nur Namenskollisionen. `native/crates/storage/src/agent_proto/os/shared/range_stage.rs:471–482` nutzt die vorhandene Längenanpassung, die vier genannten Pfade nicht. `se-agent/src/vfs.rs:1–6` bindet sie bereits ein.

**Fix und P1-Nachweis:** Nur den Basisanteil der temporären Komponente mit `fit_stage_name` kürzen. Elternpfad, Suffix, exklusive Anlage und endgültige Nutzerschreibweise unverändert lassen. Soll: Normale Namen bleiben bytegleich, 250 ASCII-Bytes und gültige Mehrbyte-Namen erreichen das Ziel unter dem vollständigen Originalnamen.

### R1-1-011 · Papierkorb kann lange Namen bei einer Kollision nicht wiederherstellen

**Parameter:** P4.1, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/apptrash/mod.rs:306–321` (`move_to_trash`, `restore`), `native/crates/storage/src/apptrash/os/shared/store.rs:51–66,114–141` (`move_to_trash_in`, `restore_in`), `native/crates/storage/src/apptrash/core/record.rs:104–113` (`numbered_name`), `native/crates/storage/src/vfs/mod.rs:249`, `native/crates/storage/src/vfs/os/linux_os/local_platform.rs:192–198`, `native/crates/storage/src/android_fs/os/rename.rs:60–107,243–251` (`rename_no_replace`, `checked_rename`).

**Auslösepfad und Auswirkung:** Annahme: Auf einem Android-Volume mit 255-Byte-Komponenten wird eine Datei mit 255 ASCII-Bytes im Namen in den Papierkorb verschoben. Vor der Wiederherstellung ist der Originalname erneut belegt. Der zweite Versuch hängt ` (2)` an und benötigt 259 Bytes. Die Wiederherstellung bricht ab, obwohl ein kürzerer freier Ausweichname möglich wäre. Die Nutzdatei bleibt im Papierkorb.

**Absicherung geprüft:** Die App legt die Nutzdatei unter ihrem unveränderten Namen im separaten Slot ab. Der erste Versuch liefert `AlreadyExists`; nur dieser Fehler löst die nächste Nummer aus. Keine Stufe der Rename-Kette passt den Kandidaten an die Längengrenze an. Die dokumentierte Android-Rename-Einschränkung betrifft Konkurrenz beim letzten Fallback, nicht diesen Längenfehler.

**Fix und P1-Nachweis:** Ausschließlich bei Kollision und zu langem Kandidaten den Stamm an Zeichengrenzen kürzen, Platz für die Nummer und möglichst die Erweiterung freihalten. Den ersten Versuch, die No-Replace-Regel und das gespeicherte Original unverändert lassen. Soll: Der vorhandene Eintrag wird nicht überschrieben; die wiederhergestellte Datei ist unter dem tatsächlich zurückgegebenen Ausweichpfad erreichbar.

### R1-1-012 · Ein auf zwei Lesevorgänge verteilter OAuth-Rückruf bricht die Anmeldung ab

**Parameter:** P4.3, P5.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/cloud/core/cloud.rs:116–132,177–190` (`parse_redirect`, `authorize_cancellable`), `native/crates/storage/src/cloud/os/oauth_flow.rs:24–43,66–90` (`authorize`, `accept_with_deadline`).

**Auslösepfad und Auswirkung:** Annahme: Der Browser sendet einen gültigen Rückruf über die lokale TCP-Verbindung. Der erste Lesevorgang liefert nur den Anfang der Anfragezeile, der Rest mit dem vollständigen Zustand folgt im nächsten Teil. Der Code wertet den ersten Teil sofort aus. Fehlt der Code, erscheint „Keine Autorisierung erhalten“; bei fehlendem oder nur teilweise gelesenem Zustand scheitert der Zustandsvergleich. Der vollständige Rückruf wird nicht mehr gelesen.

**Absicherung geprüft:** Die 300-Sekunden-Frist betrifft das Annehmen der Verbindung. Ein 4.096-Byte-Puffer und der Lese-Timeout garantieren nicht, dass die erste Zeile mit einem einzigen `read` vollständig vorliegt. Der Parser kann den fehlenden Teil nicht nachladen. Das ist unabhängig von der in TODO beschriebenen Ablaufzeit eines bereits erteilten Zugangs.

**Fix und P1-Nachweis:** Die erste Anfragezeile bis zum Zeilenende mit Größenbudget, Gesamtfrist und Abbruchprüfung sammeln; Abbruch, vorzeitiges EOF und Größenüberschreitung getrennt melden. Erst dann unverändert Code und Zustand prüfen. Soll: Ein vollständiger Rückruf liefert bei beliebiger Aufteilung dasselbe Ergebnis. Die Zustandsprüfung bleibt zwingend, Browserablauf und gespeicherte Anmeldung ändern sich nicht.

### R1-1-013 · Abbruch während der Ersetzungs-Stage verhindert das nachfolgende Überschreiben nicht

**Parameter:** P4.1, P4.3 · **Schweregrad:** K1

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/content_replace.rs:128–143,243–260,338–349` (`Run::stopped`, `summary`, `content_stage`), `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:109–140,231–287` (`process`, `publish`), `native/crates/storage/src/ftp/core/ftp.rs:360–385` (`open_write_copy_stage_sized`, `promote_staged`).

**Auslösepfad und Auswirkung:** Annahme: Das Abbruchsignal wird während eines langen FTP-Uploads der Stage gesetzt, der Upload selbst endet erfolgreich. Der Worker prüft noch die Zielmetadaten und veröffentlicht die Stage, obwohl der Nutzer vor Beginn der Veröffentlichung abgebrochen hat. Die Zusammenfassung kann zugleich `canceled` und eine zusätzliche geänderte Datei ausweisen.

**Absicherung geprüft:** Der Worker prüft vor der Datei und unmittelbar vor Öffnen des Journals. Zwischen Backup, Stage-Schreiben, `flush`, `finish_stage`, abschließendem Stat und `promote_staged` fehlt die Abbruchprüfung. Die Metadatenprüfung schützt vor externen Änderungen, nicht vor dem Abbruch. Der FTP-Writer erhält hier keinen Merker des Laufs.

**Fix und P1-Nachweis:** Abbruchprüfung in die Veröffentlichung übergeben, blockweise schreiben und unmittelbar vor dem irreversiblen Schritt erneut prüfen. Bei sicher unterbliebener Veröffentlichung nur die eigene Stage und den überflüssigen Pending-Eintrag entfernen; nach begonnener Veröffentlichung unklare Ergebnisse wie in R1-1-002 behandeln. Soll: Abbruch während des Schreibens lässt das bisherige Ziel stehen; früher erfolgreich geänderte Dateien behalten Undo. Der eigenständige Undo-Pfad bleibt nutzbar.

## K2 · Mittel

### R1-1-014 · Der Journalabschluss verschweigt eine fehlgeschlagene Statusaktualisierung

**Parameter:** P4.1, P5.2 · **Schweregrad:** K2

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/replace_journal.rs:35–49,260–274,360–375` (`RunState`, `history`, `begin`), `native/crates/storage/src/vfs/os/shared/replace_journal_run.rs:211–237` (`RunWriter::finish`), `native/crates/storage/src/vfs/os/shared/content_replace.rs:243–260,325` (`summary`, `drive`).

**Auslösepfad und Auswirkung:** Annahme: Mindestens eine Datei wurde erfolgreich ersetzt. Ein I/O-Fehler verhindert vor dem abschließenden Rename das Neuschreiben des Laufkopfs. `finish` ignoriert das Ergebnis von `seal_replace_file` und liefert die Lauf-ID. Die laufende Operation meldet ihre tatsächlichen Zähler, die spätere Historie zeigt weiterhin `Running` mit den anfänglichen Nullwerten.

**Absicherung geprüft:** Die Platzreserve in `native/crates/storage/src/vfs/os/shared/replace_journal_space.rs:85–118` ersetzt keine I/O-Fehlerbehandlung. Bereits vorhandene Einzeldateisicherungen können weiterhin wiederherstellbar sein. Der Zustand `Running` ist für Abstürze vorgesehen; hier läuft der Abschluss regulär zurück, ohne den beobachteten Fehler zu melden.

**Fix und P1-Nachweis:** ID und Statusfehler getrennt zurückgeben, die ID in der Zusammenfassung bewahren und die nicht persistierten Zähler über den bestehenden Diagnoseweg melden. Nach Rücklesen den Kopf bei Bedarf aus den verfügbaren Laufdaten vervollständigen. Soll: Keine Wiederholung der Ersetzung, kein Verwerfen des Laufs, unveränderte Lesbarkeit alter Laufköpfe.

### R1-1-015 · Ersetzen und Undo bestätigen den lokalen Verzeichniseintrag nicht

**Parameter:** P4.1 · **Schweregrad:** K2

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:133–140,254–286` (`process`, `publish`), `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:149–153` (`restore`), `native/crates/storage/src/vfs/os/shared/local_stage.rs:17–25,66–75` (`DurableFile::flush`, `finish_local_stage`), `native/crates/storage/src/vfs/os/shared/local.rs:321–330` (`promote_staged`), `native/crates/storage/src/vfs/os/linux_os/local_platform.rs:190`, `native/crates/core/src/host/os/unix_replace.rs:7–9`.

**Auslösepfad und Auswirkung:** Auf einem lokalen Linux-Volume mit unterstützter Verzeichnisbestätigung werden die Stage-Daten vor Rename synchronisiert. Die Veröffentlichung endet direkt nach Rename. Beim Ersetzen führt ein passender Inhaltsvergleich zur Erfolgsmeldung, beim Undo reicht der Rückgabewert von `publish`. Eine Störung, die erst beim Synchronisieren des Zielverzeichnisses auftritt, wird in beiden Pfaden nicht erfasst.

**Absicherung geprüft:** `native/crates/storage/src/vfs/core/extension_calls.rs:185–192`, `native/crates/storage/src/vfs/os/shared/local_extensions.rs:112–114` und `native/crates/storage/src/vfs/os/linux_os/namespace_flush.rs:12–41` bieten die gesonderte Prüfung an. `docs/ARCHITEKTUR.md:135` trennt sie explizit vom Inhaltsflush. Das Synchronisieren des privaten Journalordners ist keine Bestätigung des Zielordners. Kein beobachteter Datenverlust behauptet.

**Fix und P1-Nachweis:** Nach einer gelungenen Veröffentlichung für den echten Backend-Elternpfad `confirm_namespace` verwenden. `Ok(false)` weiterhin als nicht verfügbare Garantie behandeln, nicht als neues Nutzungsverbot. Bei Fehler nach Rename den Inhalt als veröffentlicht mit offener Bestätigung behandeln, Sicherung und Wiederanlauf erhalten. Soll: Ein bestätigungsfähiges lokales Ziel erhält die Prüfung, FTP bleibt ohne zusätzliche Voraussetzung nutzbar.

### R1-1-016 · Fehlender Linux-Browserstarter führt zum Warten auf einen nie gestarteten Browser

**Parameter:** P4.3, P5.2 · **Schweregrad:** K2

**Code-Beleg:** `native/crates/storage/src/cloud/mod.rs:19–21,30–43` (`open_platform_url`, `open_url`), `native/crates/storage/src/cloud/os/opener.rs:19–33` (`open_with_host`), `native/crates/storage/src/cloud/os/linux_os.rs:1–4` (`open_url`), `native/crates/storage/src/cloud/os/oauth_flow.rs:24–31,66–89` (`authorize`, `accept_with_deadline`).

**Auslösepfad und Auswirkung:** Annahme: Linux-Sitzung ohne registrierten Host-Öffner, eine konfigurierte Client-ID und kein ausführbares `xdg-open`. Der fehlgeschlagene Start wird verworfen; `open_url` liefert Erfolg. Ohne manuell gestarteten Rückruf oder Abbruch endet die Anmeldung erst nach 300 Sekunden mit einer Zeitüberschreitung statt mit der Startursache.

**Absicherung geprüft:** Der Host-Öffner ist optional und wird hier nicht aufgerufen. Das Fragezeichen bei `super::open_url(&url)?` kann nur einen tatsächlich zurückgereichten Fehler erkennen. Die Callback-Prüfung kennt das Startresultat nicht.

**Fix und P1-Nachweis:** Den unmittelbaren Spawn-Fehler mit Programmname und OS-Ursache, aber ohne Anmelde-URL melden. Wenn die bestehende Host-Integration bereits einen manuellen Link anbietet, diesen Rückweg offenhalten. Soll: Der direkte Plattformweg meldet den fehlgeschlagenen Start sofort; funktionsfähige Browser und der registrierte Host-Öffner behalten ihren Ablauf.

### R1-1-017 · Die Speicheranalyse zählt liegengebliebene Agent-Stages als Nutzdateien

**Parameter:** P2.4, P4.4, P5.3 · **Schweregrad:** K2

**Code-Beleg:** `native/crates/storage/src/agent_proto/os/shared/transfer.rs:56,112–114,131–156` (`create_staged_file`), `native/crates/storage/src/agent_proto/os/shared/put_tree.rs:260`, `native/crates/storage/src/agent_proto/os/shared/promotion.rs:164–175`, `native/crates/storage/src/vfs/core/staging_names.rs:28–41,111–127,151–189` (`is_staging_name`, `is_part_stage`, `is_agent_spool`), `native/crates/storage/src/analytics/os/shared/analytics_walk.rs:80–93,132–136` (`scan_entries_with`).

**Auslösepfad und Auswirkung:** Annahme: Ein Agent endet während einer Übertragung ungeordnet. Ein regulärer temporärer Eintrag im Format `<Name>.se-agent-write-<ID>-<Zeit>-<Versuch>.part` bleibt im Zielordner. Die lokale Speicheranalyse desselben Ordners berücksichtigt Dateigröße und Anzahl wie bei einer Nutzdatei. Dasselbe Namensschema verwenden `copy` und `tree`.

**Absicherung geprüft:** Die `.part`-Erkennung umfasst nur `agent-batch` und `upload`; `.spool` ist ein eigenes Format. `native/crates/storage/src/vfs/core/sync_signature.rs:16–28` erkennt ausschließlich Replikamarker und Versionsordner. Die absichtlich engere Löschberechtigung ist kein Gegenbeleg: `native/crates/storage/src/agent_proto/core/transfer_engine_task_bounds_tests.rs:265–289` schließt `a.se-agent-write-1-2-0.part` ausdrücklich aus `is_discardable_stage` aus.

**Fix und P1-Nachweis:** Für neue Schreib-, Kopier- und Baum-Stages eine bereits eindeutig als intern erkannte, längenbegrenzte Namensform mit exklusiver Anlage verwenden. Erkennung für die Analyse getrennt von einer Lösch- oder Rename-Berechtigung halten; Altformen ohne Eigentumsnachweis weder pauschal löschen noch freigeben. Soll: Neue liegengebliebene Stages verfälschen die Analyse nicht; reguläre `.part`-Dateien bleiben sichtbar. Die enge Negativprobe für `is_discardable_stage` bleibt gültig.

### R1-1-018 · Frühfehler nach dem Start von systemd-creds umgehen die Prozessbereinigung

**Parameter:** P4.2, P5.2 · **Schweregrad:** K2

**Code-Beleg:** `native/crates/core/src/creds/os/key_protector.rs:84–109` (`PlatformProtector::protect/recover`), `native/crates/core/src/creds/os/linux_systemd_creds.rs:46–73,99–152` (`protect`, `recover`, `run`).

**Auslösepfad und Auswirkung:** Annahme: Der Hilfsprozess wurde erfolgreich gestartet, aber das Betriebssystem lehnt den Start des Threads `systemd-creds-out` wegen erschöpfter Thread-Ressourcen ab. Das Fragezeichen gibt sofort einen Fehler zurück. Der laufende oder bereits beendete Kindprozess wird auf diesem Weg weder gestoppt noch per `wait` eingesammelt. Dasselbe gilt für den frühen Eingabefehler vor dem Reader-Start. In einem langlebigen Elternprozess fehlt damit eine garantierte Freigabe des Prozessstatus.

**Absicherung geprüft:** Die Timeout-Schleife beginnt erst nach diesen Rücksprungstellen. Nur ihr Timeout-Zweig ruft `kill` und `wait` auf; die Aufrufer erhalten keinen Prozess-Handle. Der vorhandene Rückfall auf den Dateihüter bei der Erstanlage übernimmt keine Prozessbereinigung.

**Fix und P1-Nachweis:** Direkt nach `spawn` einen Prozesswächter einsetzen, der bei jedem frühen Fehler die Pipe-Enden schließt, einen noch laufenden Prozess beendet und ihn einsammelt. Nach regulärem `try_wait` den Wächter deaktivieren; einen gestarteten Reader geordnet beenden. Soll: Kein offenes Kind nach simuliertem Reader-Startfehler, dieselbe Hüterauswahl und unveränderte Lesbarkeit von `keyring-v2`.

## K3 · Niedrig

### R1-1-019 · Leeres Unix-Testmodul in der gemeinsamen Ordnerlogik

**Parameter:** P2.5 · **Schweregrad:** K3

**Code-Beleg:** `native/crates/storage/src/vfs/os/shared/local_dirs.rs:101–143` (`ensure_plain_component`, `validate_plain_component`, `mkdir_tests`).

**Auslösepfad und Auswirkung:** Bei `cfg(all(test, unix))` entsteht ein leeres Modul mit zwei nicht verwendeten Imports. Weder ein Test noch ein Hilfsaufruf verwendet das importierte `symlink`. Die Stelle erzeugt einen irreführenden Treffer bei der Kontrolle von Plattformimporten.

**Absicherung geprüft:** Das Attribut schließt die Stelle vollständig aus dem Produktionspfad aus. Die aktive Ordnerprüfung ruft `crate::local_access` auf. Daher ausdrücklich **kein produktiver Unix-Import** und keine Behauptung über fehlenden Linkschutz.

**Fix und P1-Nachweis:** Nur den leeren Block entfernen. Soll: Keine Änderung an Testnamen, Testregister, öffentlicher Schnittstelle oder Ordnerverhalten; in dieser Datei bleibt kein ungenutzter Unix-Import zurück.

### R1-1-020 · BackendExtensions überschreitet die Dateigrenze

**Parameter:** P2.3 · **Schweregrad:** K3

**Code-Beleg:** `native/crates/storage/src/vfs/core/extensions.rs:1–34,181–200,232–279,448–503` (`VersionArchivePolicy`, `BackendExtensions`).

**Auslösepfad und Auswirkung:** Die Datei hat 503 Zeilen und 21.394 Bytes. Wer die Erweiterungen für Stage-Abschluss, Verzeichnisbestätigung, Hash-Walk oder Transfernachweise wesentlich ändert, trifft auf eine bereits über der Zeilengrenze liegende Datei. Die Grenze von 50 KiB wird nicht erreicht. Das ist eine Wartungsaufgabe, kein Laufzeitfehler.

**Absicherung geprüft:** Die freien Aufruffunktionen sind ausgelagert, die Policy-Definition und der gesamte Erweiterungs-Trait liegen weiterhin in derselben Datei. Der Bestand ist nach AGENTS.md technische Schuld; kein eigenständiger Umbau vor einem fachlichen Eingriff erforderlich.

**Fix und P1-Nachweis:** Beim nächsten wesentlichen Eingriff `VersionArchivePolicy` mit ihren dokumentierten Varianten zu den Erweiterungstypen verschieben und am bisherigen Pfad reexportieren. Soll: Datei unter 500 Zeilen; identische Trait-Signaturen, Defaults, Typidentität und Importpfade für vorhandene Backends.

## Gegenproben ohne zusätzlichen Befund

- **Core:** Die Broker-`unwrap`-Stelle in `native/crates/core/src/local_access/os/windows/broker.rs:39–45` ist auf Tests und Testunterstützung beschränkt. Die Linux-Quarantäne arbeitet mit erfassten Einträgen (`native/crates/core/src/local_access/os/linux/quarantine.rs:31–82,128–181`); Windows bindet die Umbenennung an das Handle (`native/crates/core/src/local_access/os/windows/quarantine.rs:64–86,200–219`). Die Port-Makros dokumentieren den statischen Bindungsvertrag in `native/crates/core/src/ports.rs:39–79`. Die tatsächlichen höherliegenden Provider waren nicht freigegeben.
- **Tresor und Anmeldedaten:** `native/crates/core/src/cryptomator/core/content_stream.rs:113–124,188–215,289–318,351–355` unterscheidet den expliziten Abschluss mit Fehlerweitergabe vom Aufräumen in `Drop`. `native/crates/core/src/creds/os/linux_file_store.rs:96–135` hält alte Datensätze während der schrittweisen Migration lesbar. Keine Aussage über die Laufzeitinteroperabilität mit einem externen Tresor.
- **FTP und Agent:** `native/crates/storage/src/ftp/core/data_finish.rs:22–40` behandelt Datenflush und terminale Antwort getrennt; `native/crates/storage/src/ftp/core/metadata_probe.rs:9–35` interpretiert die nicht eindeutige Metadatenprobe nicht als Abwesenheit. `native/crates/storage/src/agent_proto/core/frame_io.rs:19–68` behandelt kurze Längenlesungen und prüft das Framebudget. `native/crates/storage/src/agent_proto/core/request_origin.rs:29–48` markiert Hintergrundanfragen nur bei ausgehandelter Unterstützung.
- **Prüfgrenzen:** Die festen Scannergrenzen stehen bereits in `docs/TODO.md:307–319` und werden nicht erneut als Befund gezählt. Der statische Querschnitt von Scanner, Remote-Scanner, Filter, Host-Papierkorb und Quellenmedien ergab keinen zusätzlichen hier ausreichend abgesicherten P8-Fall. Das ist keine Freigabe der nicht ausgeführten Plattform- oder Integrationstests.
