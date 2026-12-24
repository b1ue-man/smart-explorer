# V1-1 · Verifikationsbericht Core, Storage und se-agent (Neon-Gegencheck für Astra R1-1)

**Geprüfter Befundbericht:** `docs/plaene/2026-12-24-vollreview/befunde/R1-1-core-storage-astra.md` (20 Befunde: `R1-1-001` bis `R1-1-020`)  
**Maßstab:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` (P1 bis P8), `docs/ARCHITEKTUR.md`, `docs/TODO.md`  
**Quellstand:** 24.12.2026, HEAD `45209f42`  
**Prüfmethode und Prüfgrenze:** Unabhängige statische Quelltext- und Aufrufer-Verifikation jeder einzelnen der 20 IDs direkt an den zitierten Dateien in `native/crates/core/src/`, `native/crates/storage/src/`, `se-agent/src/`, `se-agent/tests/` sowie an den konkreten Aufruf- und Guard-Stellen in `native/crates/transfer/src/`, `native/crates/engine/src/`, `native/crates/cli/src/`, `native/crates/gui/src/` und `native/crates/mobile/src/`. Gemäß Zero-Compute-Vorgabe wurden keine Cargo-, Compiler-, Build-, Test- oder Laufzeitprüfungen ausgeführt; alle Aussagen beruhen ausschließlich auf den gelesenen Quelldateien, Konfigurations- und Dokumentationsdateien.

---

## (a) Zusammenfassungstabelle

### Urteilsverteilung (20 geprüfte Befunde)

| Neon-Urteil | Anzahl | Betroffene IDs (vollständige Liste) |
|---|---:|---|
| `BESTÄTIGT` | 16 | `R1-1-002`, `R1-1-003`, `R1-1-004`, `R1-1-005`, `R1-1-006`, `R1-1-007`, `R1-1-010`, `R1-1-011`, `R1-1-013`, `R1-1-014`, `R1-1-015`, `R1-1-016`, `R1-1-017`, `R1-1-018`, `R1-1-019`, `R1-1-020` |
| `ABGESTUFT` | 3 | `R1-1-001` (`K0` → `K1`), `R1-1-009` (`K1` → `K2`), `R1-1-012` (`K1` → `K2`) |
| `WIDERLEGT` | 1 | `R1-1-008` (`K1` → entfällt) |
| `BEWUSSTE_GRENZE` | 0 | keine |
| **Gesamt** | **20** | `R1-1-001` bis `R1-1-020` |

### Schweregrad-Verteilung vor und nach Neon-Gegenprüfung

| Schweregrad | Astra (vor Prüfung) | Neon (final) | Finale IDs (vollständige Liste) |
|---|---:|---:|---|
| `K0` (Blocker) | 2 | 1 | `R1-1-002` |
| `K1` (Hoch) | 11 | 9 | `R1-1-001`, `R1-1-003`, `R1-1-004`, `R1-1-005`, `R1-1-006`, `R1-1-007`, `R1-1-010`, `R1-1-011`, `R1-1-013` |
| `K2` (Mittel) | 5 | 7 | `R1-1-009`, `R1-1-012`, `R1-1-014`, `R1-1-015`, `R1-1-016`, `R1-1-017`, `R1-1-018` |
| `K3` (Niedrig) | 2 | 2 | `R1-1-019`, `R1-1-020` |
| Widerlegt (entfällt) | 0 | 1 | `R1-1-008` |
| **Gesamt** | **20** | **20** | 19 bestätigte/abgestufte Befunde, 1 widerlegter Befund |

---

## (b) Übersichtstabelle aller 20 IDs

| ID | Astra-Grad | Neon-Urteil | Finaler Grad | Kernbegründung |
|---|---|---|---|---|
| `R1-1-001` | K0 | `ABGESTUFT` | K1 | Echte TOCTOU-Race in `default_key()` (Linux, Android, Windows und In-Prozess-Threads), aber streng einmalig bei Profil-Erstanlage mit schmalem Mikrosekunden-Zeitfenster; Nutzdateien behalten den gewünschten Inhalt, nur die Undo-Sicherung von Lauf A geht verloren (P8-K1 Concurrency-Edge-Case). |
| `R1-1-002` | K0 | `BESTÄTIGT` | K0 | `publish()` wirft Pre-Publish- und `promote_staged`-Fehler in `PublishError::Failed` zusammen; `process()` löscht per `writer.abandon(entry)` aktiv Sicherung und Eintrag und entfernt bei Ein-Datei-Lauf den gesamten Lauf (`undo_id: None`), obwohl das Remote-Ziel bereits überschrieben sein kann (gilt für FTP, SFTP/Agent, WebDAV, SMB, Google Drive und Share/Peer). |
| `R1-1-003` | K1 | `BESTÄTIGT` | K1 | `undo_renames()` gibt nur eine Anzahl `open: usize` zurück, keine blockierten Pfade/Ordnerpräfixe; bei blockierter Rückbenennung bearbeitet `undo` trotzdem Kind-Rückbenennungen und Inhalts-Einträge unter dem neu belegten Originalpfad (kann fremde Dateien bei passendem Hash überschreiben oder Inhaltseinträge vorschnell als `restored` markieren). |
| `R1-1-004` | K1 | `BESTÄTIGT` | K1 | `rename_in_folder()` prüft nach Abschluss aller Schritte der Kette `!names.contains(&item.from)` pauschal für jeden Schritt und meldet dadurch jede von `order()` geplante Umbenennungskette (`a.txt → aa.txt`, `aa.txt → aaaa.txt`) deterministisch als `VerifyFailed`. |
| `R1-1-005` | K1 | `BESTÄTIGT` | K1 | `ReplaceSelection::Files` dedupliziert nicht; im realen Code direkt erreichbar über MCP `replace` (`cli/mcp/replace_tool.rs:240,408`) und Android-Brücke (`mobile/.../content_search_replace.rs:256–272`). Führt auf seriellen Backends zu Doppelersetzung samt unvollständigem Erst-Undo und auf lokalen Backends zu konkurrierenden Worker-Threads auf derselben Datei. |
| `R1-1-006` | K1 | `BESTÄTIGT` | K1 | `write_record()`/`begin()`/`finish()` begrenzen die serialisierte JSON-Größe von `RunRecord` nicht; `read_record()` lehnt jede Datei oberhalb `RECORD_LIMIT` (1 MiB) hart ab (`replace_journal_seal.rs:191–193`). Große Ersatztexte (1 MiB ASCII oder kürzere Texte mit JSON-Escaping) machen `history` zu `Unreadable` und blockieren `undo` vollständig. |
| `R1-1-007` | K1 | `BESTÄTIGT` | K1 | `write_private_atomic()` (Linux/Android) und `FileStore::write_entry()`/`delete()` führen nach erfolgtem `rename`/`unlink` noch `sync_directory`/`directory.sync_all()` aus; ein Fehler dort veranlasst `commit_secret_and_metadata()` zu einem falschen Rollback des Geheimnisses bei bereits geänderter `connections.txt` (inkl. fälschlicher Meldung „vorheriger Zustand wiederhergestellt“ und Rückschreiben gelöschter Passwörter). |
| `R1-1-008` | K1 | `WIDERLEGT` | — | Durch expliziten Caller-Guard in `AgentBackend::supports_bulk_tree()` (`native/crates/transfer/src/agent/core/backend.rs:109–115`: `self.root_confined.is_none()` mit Kommentar zu exakt diesem Landlock-`/tmp`-Spool) geschützt; zudem existiert im gesamten Produktivcode kein einziger Aufrufer von `Backend::put_tree()`. |
| `R1-1-009` | K1 | `ABGESTUFT` | K2 | Fehlende Cancel-Weitergabe in `handle_put_tree`→`publish_local` und `Frame::Copy`→`copy_file_safe` ist im `agent_proto`-Code real (inkl. `session.abort_all()` bei Verbindungsabbruch), aber im Produktivstand v0.5.231 existieren keine aktiven Aufrufer von `PutTree` und kein aktiver Produktiv-Initiator von `Frame::Copy` (aktive Serverkopien laufen über `Frame::CopyToStage` mit 8-MiB-Cancel-Prüfung). |
| `R1-1-010` | K1 | `BESTÄTIGT` | K1 | `EntryStage::create` (`BatchPut`, aktiver Standard-Uploadpfad kleiner Dateien über SSH-Agent) und `create_staged_file` (`Write`, `Copy`, `PutTree`) hängen 39 bzw. 42–55 Bytes ungekürzt an den Dateinamen an, ohne `fit_stage_name` zu nutzen; gültige Dateinamen ab ~205–217 Bytes scheitern mit `ENAMETOOLONG`. |
| `R1-1-011` | K1 | `BESTÄTIGT` | K1 | `apptrash::restore_in()` bildet bei Kollision über `numbered_name()` Namen > 255 Bytes (`ENAMETOOLONG`, kein `AlreadyExists`) und bricht ab; die Android-Papierkorb-Ansicht (`trash.rs:74`) ist schreibgeschützt ohne Zielnamenswahl, sodass betroffene Dateien nicht direkt aus der App wiederherstellbar sind. |
| `R1-1-012` | K1 | `ABGESTUFT` | K2 | `oauth_flow.rs:32–37` führt nur einen einzelnen `stream.read(&mut buf)` ohne Zeilenende-Schleife und ohne `EINTR`/Cancel-Behandlung aus — realer TCP-Framing-Defekt, im praktischen Betrieb auf `127.0.0.1` mit gepufferten Standard-Browsern jedoch selten auslösbar. |
| `R1-1-013` | K1 | `BESTÄTIGT` | K1 | `content_replace_write.rs::publish()` erhält keinen Abbruchmerker (`run.stopped()`) und führt nach einem Abbruch während langsamer Stage-Uploads (`write_all`, `flush`, `finish_stage`, `stat`) dennoch `promote_staged()` aus und überschreibt das Ziel. |
| `R1-1-014` | K2 | `BESTÄTIGT` | K2 | `RunWriter::finish()` verwirft Fehler von `seal_replace_file()` per `let _ =` (`replace_journal_run.rs:234`); bei Schreibfehler bleibt `run.sealed` als `Running` mit Nullzählern zurück, während der Lauf ohne Warnung `Ok` meldet. |
| `R1-1-015` | K2 | `BESTÄTIGT` | K2 | `content_replace_write.rs::publish()` (genutzt von Ersetzen und Undo) ruft nach lokalem `promote_staged()` nie `vfs::confirm_namespace()` auf, entgegen dem dokumentierten Vertrag (`docs/ARCHITEKTUR.md:135`, `docs/refs/post-publication-namespace.md`, P4.1). |
| `R1-1-016` | K2 | `BESTÄTIGT` | K2 | `cloud/os/linux_os.rs:1–4` verwirft den `spawn()`-Fehler von `xdg-open` und liefert stets `Ok(())`; Linux-GUI (`settings_cloud.rs:143`, ohne Host-Opener und ohne Abbruch) wartet 300 s vergeblich, und die vorhandene CLI-Fehlerwarnung (`cli/connections/gdrive.rs:202–204`) ist unter Linux toter Code. |
| `R1-1-017` | K2 | `BESTÄTIGT` | K2 | `create_staged_file()` erzeugt `.se-agent-{write,copy,tree}-<id>-<nonce>-<attempt>.part`, was `vfs::is_staging_name()` nicht erkennt (`staging_names.rs:152–171`); liegengebliebene Stages werden nicht nur in `analytics_walk.rs:88`, sondern auch in `bisync`, `share`, `daemon`, `vault` und `reclaim` als Nutzdateien behandelt. |
| `R1-1-018` | K2 | `BESTÄTIGT` | K2 | `linux_systemd_creds.rs:114–148` räumt den gestarteten Kindprozess bei frühen Fehlern (`stdin.write_all` z. B. `EPIPE`/`BrokenPipe` auf Systemen mit systemd < 256, `thread::Builder::spawn`, `try_wait`-Fehler) weder mit `kill()` noch mit `wait()` auf und verliert das `reader`-JoinHandle auf Fehler-/Timeoutpfaden. |
| `R1-1-019` | K3 | `BESTÄTIGT` | K3 | `vfs/os/shared/local_dirs.rs:139–143` enthält ein leeres `#[cfg(all(test, unix))] mod mkdir_tests` mit ungenutztem `std::os::unix::fs::symlink`-Import ohne Tests und ohne Registereintrag in `docs/tests/register.tsv`. |
| `R1-1-020` | K3 | `BESTÄTIGT` | K3 | `vfs/core/extensions.rs` umfasst exakt 503 Zeilen und 21.394 Bytes und liegt damit über der 500-Zeilen-Grenze (`AGENTS.md`, `review-parameter.md` P2.3/P8 K3). |

---

## (c) Detaillierte Einzelprüfung aller 20 Befunde

### R1-1-001 · Parallele Erstnutzung kann Originalsicherungen dauerhaft unlesbar machen

- **Astra-Einstufung:** `K0` (P1.1, P4.1, P4.2) · **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace.rs:43–71`: `content_replace()` ruft bei `!request.dry_run` direkt `ReplaceJournal::open_default()?` auf (Zeile 62), ohne prozessinterne oder prozessübergreifende Initialisierungssperre. Weitere direkte Aufrufer von `ReplaceJournal::open_default()` ohne Sperre sind `native/crates/cli/src/cli/replace.rs:186`, `native/crates/cli/src/cli/mcp/replace_tool_journal.rs:24`, `native/crates/gui/src/app/core/content_replace_run.rs:265`, `native/crates/gui/src/app/core/content_replace_history.rs:208,251,274` und `native/crates/mobile/src/mobile/os/shared/content_search_undo.rs:29,54,82`.
  - `native/crates/storage/src/vfs/os/shared/replace_journal.rs:442–461` (`default_key`):
    1. Zeile 449: `read()` ruft `creds::get_secret_checked("replace:journal:key")` auf.
    2. Zeile 452–454: Bei `Ok(None)` wird `JournalKey::generate()` erzeugt und über `creds::set_secret_untracked` gespeichert.
    3. Zeile 455–460: Ein zweites `read()` liest den Wert zurück. Der Kommentar in Zeile 443 (`"(the stored one is used, so two processes agree on it)"`) ist sachlich unzutreffend: Wenn Akteur A Zeile 455 beendet, bevor Akteur B Zeile 453 ausführt, hält A `fresh_A`, während B den Eintrag mit `fresh_B` überschreibt.
  - `native/crates/core/src/creds/os/linux_file_store.rs:64–136` (`FileStore::set/get`): Die Dateisperre `acquire_lock(&directory)` (`store.lock`) gilt jeweils nur für einen einzelnen `get`- oder `set`-Aufruf; `set` ersetzt vorhandene Datensätze per `renameat` ohne Existenz-Vorbedingung.
  - **Ergänzung zum Wirkungsbereich:** Anders als im Astra-Text auf Linux verengt, betrifft dasselbe Muster auch Android (`linux_file_store.rs`), Windows (`native/crates/core/src/creds/os/windows.rs:54–66`, wo `Entry::set_password` ebenfalls überschreibt und keine Sperre existiert) sowie parallele Threads im selben Prozess (z. B. zwei parallele MCP-`replace`-Jobs in `se mcp` oder gleichzeitiges Öffnen der Historie in der GUI während des ersten Ersetzungslaufs).
- **Begründung für `ABGESTUFT` (`K0` → `K1`):**
  1. Das Zeitfenster ist streng einmalig in der gesamten Lebensdauer eines Nutzerprofils (nur solange `replace:journal:key` im Geheimnisspeicher noch nicht existiert; nach einmaliger Anlage kehrt Zeile 449 sofort zurück).
  2. Auf Linux schützt `store.lock` jeden `get`- und `set`-Aufruf einzeln; für die Fehlabfolge muss Akteur B Zeile 449 (`get` → `None`) exakt im Mikrosekunden-Fenster zwischen Akteur As `get`-Ende und As `set`-Beginn passieren (nur `JournalKey::generate()` + `to_hex()`), und A muss anschließend Zeile 455 (`get`) abschließen, bevor B `set` ausführt.
  3. Selbst im Eintrittsfall enthalten die ersetzten Zieldateien den beauftragten Ersatztext; verloren geht ausschließlich die verschlüsselte Undo-Rücksicherung von Lauf A.
  4. Gemäß `review-parameter.md` P8 entspricht ein realer, aber streng auf eine einmalige Initialisierungs-Race begrenzter Concurrency-Defekt dem Schweregrad `K1` („Realer Fehler in Edge-Cases/Concurrency/Fehlerhandling“), nicht einem regulären `K0`-Blocker.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. In `replace_journal.rs` einen prozessinternen `Mutex<()>` plus eine prozessübergreifende Sperrdatei (`support_dirs::open_private_lock(&dir.join(".key.lock"))` + `lock()`, analog zu `creds/os/shared.rs:218–240` `store_write_guard`) um die Folge `get` → `generate` → `set` legen (plattformübergreifend für Linux, Android und Windows) und unter der Sperre erneut lesen. Bestehender Account `replace:journal:key` und das Journalformat bleiben unverändert.

---

### R1-1-002 · Verlorene FTP-Umbenennungsantwort löscht die Sicherung einer bereits ersetzten Datei

- **Astra-Einstufung:** `K0` (P1.1, P4.1, P4.4) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K0`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:232–287` (`publish`): Fehler vor der Veröffentlichung (Stage-Erstellung, `write_all`, `flush`, `finish_stage`, Zeilen 242–268) und Fehler von `backend.promote_staged(&stage, path)` (Zeilen 282–285) werden identisch auf `Err(PublishError::Failed(error))` abgebildet.
  - `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:133–150` (`process`): Bei `Err(PublishError::Failed(error))` (Zeilen 146–149) wird bedingungslos `writer.abandon(entry)` aufgerufen und `ReplaceSkip::WriteFailed(error)` gemeldet.
  - `native/crates/storage/src/vfs/os/shared/replace_journal_run.rs:143–147` (`abandon`) löscht sofort `<index>.entry` und `<index>.backup`, ohne `self.applied` zu erhöhen. Bei einem Ein-Datei-Lauf löscht `RunWriter::finish()` (Zeilen 220–223) daraufhin bei `self.applied == 0` per `std::fs::remove_dir_all(&self.dir)` das gesamte Laufverzeichnis und liefert `undo_id: None`.
  - `native/crates/storage/src/ftp/core/ftp.rs:167–183,384–386`, `native/crates/storage/src/ftp/core/staging.rs:184–193`, `native/crates/storage/src/ftp/core/io_adapters.rs:129–148`: Bricht die TCP-Verbindung nach Ausführung von `RNTO` auf dem Server vor Empfang der Antwort ab, markiert `with_stream_mutation` die Verbindung als `Suspect` und reicht den I/O-Fehler durch.
  - **Ergänzung zum Wirkungsbereich:** Der Fehler beschränkt sich nicht auf FTP, sondern betrifft jedes Remote-Backend mit netzwerkbasierter `promote_staged`-Operation (FTP/FTPS, SFTP/SSH-Agent, WebDAV, SMB, Google Drive und Share/Peer).
  - `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:130–149` bestätigt, dass `undo` einen verbliebenen `pending`-Eintrag anhand von `original_sha256` und `new_sha256` korrekt auflösen kann (bei `original_sha256` ohne Aktion, bei `new_sha256` mit vollständiger Wiederherstellung).
  - Kein Guard, keine bewusste Grenze in `docs/ARCHITEKTUR.md` oder `docs/TODO.md`; im Gegenteil verlangt `AGENTS.md` (und `review-parameter.md` P4.1) Reversibilität als harte Invariante bei Überschreibpfaden.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. `PublishError` um eine Variante für unklaren Ausgang nach Aufruf von `promote_staged` (z. B. `Uncertain(String)`) erweitern; dabei `entry` als `pending` im Journal belassen und den Lauf als zu bewahren zählen (`self.applied` bzw. eigener Zähler `retained`), sodass `finish()` die `undo_id` liefert. Wichtig für die Robustheit: Auch wenn eine sofortige frische Zielprüfung wegen fortbestehender Netzstörung scheitert, darf die Sicherung niemals verworfen werden. Keine Format-, Protokoll- oder UX-Änderung.

---

### R1-1-003 · Undo arbeitet nach einem Namenskonflikt im neu belegten Pfad weiter

- **Astra-Einstufung:** `K1` (P4.1, P4.4, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:44–77`: `undo_renames()` gibt lediglich `VfsResult<usize>` (`open`) zurück; die anschließende Schleife über `entries(journal, &dir, id)?` prüft für keinen einzigen Inhaltseintrag, ob dessen Datei oder ein Elternordner zuvor nicht zurückbenannt werden konnte.
  - `native/crates/storage/src/vfs/os/shared/replace_journal_rename.rs:104–145` (`undo_renames`): Auch innerhalb der Rückbenennungen (rückwärts sortiert, Elternordner vor Kindern) prüft die Schleife nicht, ob ein Elternordner zuvor blockiert war.
  - `native/crates/storage/src/vfs/os/shared/replace_journal_undo.rs:114–154` (`restore`): Verifiziert am Pfad `entry.path` (`alt.txt`) lediglich die Bytes per SHA-256.
  - **Bestätigte reale Fehlerfolgen (drei konkrete Pfade):**
    1. Datei `alt.txt` (Inhalt `alt`) wurde zu `neu.txt` (Inhalt `neu`). Vor Undo entsteht eine unabhängige `alt.txt` mit Inhalt `neu` → `undo_renames` scheitert (`der frühere Name ist wieder belegt`), `restore` findet `current == entry.new_sha256` an `alt.txt`, überschreibt die fremde `alt.txt` mit `alt` und markiert den Eintrag als `restored`; `neu.txt` bleibt unverändert.
    2. Entsteht vor Undo eine unabhängige `alt.txt` mit Inhalt `alt` (z. B. manuell zurückkopiert oder aus Git ausgecheckt), markiert `replace_journal_undo.rs:132–133` (`current == entry.original_sha256`) den Inhaltseintrag fälschlich als `restored`, obwohl `neu.txt` noch den geänderten Inhalt `neu` trägt; ein späteres zweites Undo nach Räumen von `alt.txt` benennt `neu.txt` nach `alt.txt` um, ohne dessen Inhalt jemals wiederherzustellen.
    3. Bei blockiertem Elternordner (`ErdeOrdner` → `WeltOrdner` scheitert, weil neuer Ordner `WeltOrdner` existiert) laufen Kind-Rückbenennungen (`WeltOrdner/Erde-innen.txt` → `WeltOrdner/Welt-innen.txt`) und Inhalts-Wiederherstellungen ungehindert im neu angelegten Ordner `WeltOrdner`.
  - Verifiziert in `native/crates/storage/src/vfs/os/shared/content_replace_names_tests.rs:148–212`: Der vorhandene Test prüft ausschließlich den konfliktfreien Fall.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. `undo_renames()` führt eine Menge blockierter Originalpfade (`path_before`) sowie blockierter Ordnerpräfixe (`record.folder == true`) mit (auch für unlesbare `.rename`-Datensätze: bei unlesbarem Rename-Record konservativ alle abhängigen Schritte bzw. bei fehlender Zuordnung die Inhaltsphase sperren). Blockierte Kind-Renames und Inhalts-Einträge als `skipped` mit Hinweis auf die blockierte Rückbenennung belassen und `open += 1` zählen; kein neues Journalformat erforderlich.

---

### R1-1-004 · Erfolgreiche Umbenennungskette wird als Teilfehler gemeldet

- **Astra-Einstufung:** `K1` (P4.1, P5.2, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace_names.rs:178–209` (`rename_in_folder`):
    - `order(single, &key)` (Zeilen 215–247) sortiert die Umbenennungskette `a.txt → aa.txt` und `aa.txt → aaaa.txt` korrekt in `[aa.txt → aaaa.txt, a.txt → aa.txt]`.
    - Beide Aufrufe von `rename_one()` gelingen (`names.moved()` hält den aktuellen Belegungsstand nach); beide Elemente landen in `done`.
    - Nach der Schleife listet Zeile 199 den Ordner einmal neu (`listed = Names::list(run.backend, &parent)`) und prüft in Zeile 203 für jedes `item` in `done`: `names.contains(&item.to) && !names.contains(&item.from)`.
    - Für `aa.txt → aaaa.txt` ist `names.contains("aa.txt")` jedoch `true`, weil `a.txt → aa.txt` den Namen planmäßig übernommen hat. Damit ergibt `shown == false`, und Zeile 207 ruft `run.skip("aa.txt", ReplaceSkip::VerifyFailed)` statt `run.renamed(...)` auf.
  - Auswirkung: Dry-Run zählt 2 Umbenennungen (`content_replace_names.rs:188–190`), der reale Lauf zählt 1 Erfolg + 1 `VerifyFailed` und speichert `names_changed = 1` im Journal, obwohl beide Umbenennungen fehlerfrei stattfanden.
  - Verifiziert in `native/crates/storage/src/vfs/os/shared/content_replace_names_tests.rs:326–350`: Der Test prüft `order()` isoliert, nicht `rename_in_folder()`.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Aus `done` die Menge `reclaimed` aller Zielnamen `item.to` bilden; bei der Rückleseprüfung verlangen, dass `names.contains(&item.to)` für jedes Element in `done` gilt und `!names.contains(&item.from)` nur dann, wenn `item.from` nicht in `reclaimed` enthalten ist. Keine Format- oder Schnittstellenänderung.

---

### R1-1-005 · Doppelte Dateiauswahl ersetzt mehrfach und lässt Undo unvollständig

- **Astra-Einstufung:** `K1` (P4.1, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace.rs:351–380` (`content_stage`):
    - `ReplaceSelection::All` dedupliziert in `forward()` über `seen: HashSet<String>` (Zeilen 396, 429).
    - `ReplaceSelection::Hits(hits)` gruppiert je Datei über `by_file()` (Zeilen 367, 458–475).
    - `ReplaceSelection::Files(files)` (Zeilen 353–365) sendet jeden Eintrag ungesehen mit `listed: None` an die Worker.
  - **Reale Oberflächen-Erreichbarkeit (über Astras Lesebereich hinaus nachgewiesen):**
    1. **MCP-Werkzeug `replace`:** `native/crates/cli/src/cli/mcp/args.rs:65–79` (`opt_strings`), `native/crates/cli/src/cli/mcp/replace_tool.rs:235–240,408` und `native/crates/cli/src/cli/mcp/replace_tool_run.rs:252–262,317` reichen eine vom MCP-Client übergebene `files`-Liste ohne Deduplizierung direkt als `ReplaceSelection::Files(files)` an `vfs::content_replace` durch (während `Choice::Hits` in `replace_tool_run.rs:268–274` dedupliziert wird).
    2. **Android-Brücke:** `native/crates/mobile/src/mobile/os/shared/content_search_replace.rs:256–272` (`parse_request`) reicht das JSON-Array `files` bei `selection == "files"` ohne Deduplizierung direkt an `ReplaceSelection::Files(files)` durch.
    3. Desktop-GUI (`native/crates/gui/src/app/core/content_replace_run.rs:96–110`) und CLI (`native/crates/cli/src/cli/replace.rs:205`) erzeugen `ReplaceSelection::Files` nicht.
  - **Auswirkung verifiziert:**
    - Auf nichtlokalen Backends (`threads = 1`, `content_replace.rs:333–337`): `["a.txt", "a.txt"]` mit `x → xx` liest beim zweiten Durchlauf das bereits veröffentlichte `xx`, ersetzt zu `xxxx` und legt zwei Einträge `0` (`x → xx`) und `1` (`xx → xxxx`) an. `replace_journal_undo.rs:46–77,108` arbeitet in aufsteigender Indexreihenfolge (`0` vor `1`): Eintrag `0` scheitert (`seit dem Ersetzen geändert`), Eintrag `1` stellt nur `xx` her, Laufstatus wird `PartlyUndone`.
    - Auf lokalen Backends (`threads = rayon::current_num_threads().max(1)`): Zwei Worker-Threads verarbeiten dieselbe Datei gleichzeitig (nichtdeterministische Race zwischen Doppelersetzung, `Changed`-Skip und konkurrierendem `publish`).
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. In `content_replace.rs:353–365` exakt identische literale `rel`-Strings mittels `HashSet<&str>` in Eingabereihenfolge deduplizieren (kein Case-Folding, keine Unicode-Normalisierung). Optional zusätzlich in `replace_tool_run.rs:257` dieselbe exakte Deduplizierung bei `bind_local_path` anwenden. Bestehende Journale bleiben unverändert lesbar.

---

### R1-1-006 · Ersetzungsjournal schreibt Laufköpfe oberhalb der eigenen Lesegrenze

- **Astra-Einstufung:** `K1` (P1.1, P4.1, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/replace_journal.rs:36`: `const RECORD_LIMIT: u64 = 1024 * 1024;`.
  - `native/crates/storage/src/vfs/os/shared/replace_journal.rs:218–227` (`read_record`): Öffnet `run.sealed` mit `RECORD_LIMIT`. `native/crates/storage/src/vfs/os/shared/replace_journal_seal.rs:191–193` bricht bei `plain.len() + (length - TAG_BYTES) > limit` mit `InvalidData("Journaldatei größer als erwartet")` ab.
  - `native/crates/storage/src/vfs/os/shared/replace_journal.rs:229–237` (`write_record`) und `346–376` (`begin`) sowie `replace_journal_run.rs:224–236` (`finish`): Serialisieren `RunRecord` samt vollständiger Felder `pattern` und `replacement` ohne Größenprüfung gegen `RECORD_LIMIT` und versiegeln in 1-MiB-Chunks (`seal_into` unterstützt beliebige Mehr-Chunk-Dateien).
  - Geprüft über `agent_proto/os/shared/content_replace.rs:223–254` (`ReplaceProgram::new`) und `agent_proto/os/shared/content_match.rs:38–117` sowie alle Aufrufer in CLI, MCP, GUI und Mobile: Für `replacement` existiert nirgends eine Längenbegrenzung.
  - Durch JSON-Escaping (z. B. `\n`, `\"`, `\\` verdoppeln die Länge, Steuerzeichen `\u00XX` versechsfachen sie) überschreitet `run.sealed` die 1-MiB-Grenze bereits bei deutlich kleineren Ersatztexten (ab ~175 KiB bis 1 MiB). Danach zeigt `history()` den Lauf als `Unreadable` (`replace_journal.rs:275–295`) und `undo()` scheitert vor Öffnen der intakten Backups an Zeile 35 (`replace_journal_undo.rs:35–41`).
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Hinweis für den Fix: `undo()` benötigt `pattern` und `replacement` gar nicht (nur `location` und `state`). Eine Auslagerung übergroßer `pattern`/`replacement`-Texte in optionale versiegelte Begleitdateien mit gekürzter Vorschau und additiven `#[serde(default)]`-Referenzfeldern im `RunRecord` plus höherer, dennoch begrenzter Lesegrenze (oder speicherbegrenzter Lesepfad) für bestehende Alt-Köpfe wahrt volle Rückwärtskompatibilität, ohne die zulässige Ersetzungslänge einzuschränken.

---

### R1-1-007 · Später Verzeichnis-Sync-Fehler trennt Verbindung und gespeicherte Anmeldung

- **Astra-Einstufung:** `K1` (P1.1, P4.1, P5.2) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/core/src/creds/os/shared.rs:205–216,242–247,273–302,325–344`: `save_connection_with_secret` und `remove_connection` koordinieren Secret-Mutation und `save_connections_to` über `transaction::commit_secret_and_metadata`.
  - `native/crates/core/src/support_dirs.rs:83–113` (`write_private_atomic`): Ruft in Zeile 106 `crate::host::replace_local_file(&stage, path)?` (Unix: `std::fs::rename`, `native/crates/core/src/host/os/unix_replace.rs:7–9`) und erst in Zeile 107 `crate::creds::private_storage::sync_directory(parent)` (Unix: `native/crates/core/src/creds/os/private_storage_unix.rs:177–179` → `directory(path, false)?.sync_all()`, während Windows in `private_storage_windows.rs:78–82` stets `Ok(())` liefert) auf.
  - Schlägt Zeile 107 fehl (z. B. `EIO`, `EROFS` oder `EINVAL` auf Dateisystemen ohne Verzeichnis-`fsync`), ist `connections.txt` bereits atomar ersetzt. `write_private_atomic` gibt dennoch `Err` zurück.
  - `native/crates/core/src/creds/core/transaction.rs:9–37`: Interpretiert jeden `Err` von `commit_metadata` als unterbliebene Metadatenänderung, führt `rollback_secret()` aus und meldet „vorheriger Zustand wiederhergestellt“.
    - Bei `save_connection_with_secret`: Neue Verbindung steht in `connections.txt`, ihr neues Geheimnis wurde gelöscht (bzw. auf das alte zurückgesetzt).
    - Bei `remove_connection`: Verbindung ist aus `connections.txt` entfernt, das gelöschte Passwort wurde per `restore_secret` wieder in `secrets-v1/` zurückgeschrieben.
  - Verifiziert auch für den ersten Schritt (`mutate_secret`): In `native/crates/core/src/creds/os/linux_file_store_fs.rs:231–254` (`write_entry`, Zeile 244 `rename_in`, Zeile 246 `directory.sync_all`) und `native/crates/core/src/creds/os/linux_file_store.rs:138–152` (`delete`, Zeile 147 `unlink_in`, Zeile 148 `scrub`, Zeile 149 `directory.sync_all`) wird ebenfalls nach bereits wirksamer Mutation bei einem `sync_all`-Fehler `Err` zurückgegeben, woraufhin `commit_secret_and_metadata` Zeile 15 abbricht, ohne `connections.txt` nachzuziehen.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Intern einen typisierten Commit-Status (`NotCommitted(E)` vs. `CommittedDurabilityUnconfirmed(E)` vs. `Confirmed`) zwischen `write_private_atomic` / `FileStore` und `commit_secret_and_metadata` einführen; unter derselben `store_write_guard`-Sperre nur bei `NotCommitted` kompensieren, bei `CommittedDurabilityUnconfirmed` keinen zerstörerischen Rollback fahren (bzw. bei `mutate_secret`-Post-Commit-Sync-Fehler den Istzustand abgleichen) und die unbestätigte Dauerhaftigkeit klar melden. TSV-, Account- und Secret-Format bleiben unverändert.

---

### R1-1-008 · Berechtigter Baum-Upload scheitert unter `--serve-root` am temporären Verzeichnis

- **Astra-Einstufung:** `K1` (P4.4, P5.3) · **Neon-Urteil:** **`WIDERLEGT`** · **Finaler Grad:** **— (entfällt)**
- **Quelltext- und Aufrufer-Prüfung (Gegenbeleg):**
  - Zwar trifft der lokale Befund innerhalb von `storage` und `se-agent` technisch zu (`se-agent/src/main.rs:27–49`, `agent_proto/os/linux_os/sandbox.rs:98–145`, `agent_proto/os/shared/put_tree.rs:97–107,238`, `agent_proto/os/shared/promotion.rs:12–35,74–77`: Landlock unter `--serve-root` sperrt `/tmp`, wo `StagingArea::create` spoolen will).
  - **Gegenbeleg 1 — Expliziter Caller-Guard in `AgentBackend`:** `native/crates/transfer/src/agent/core/deploy.rs:176–202` (der einzige Produktiv-Starter von `se-agent --serve-root` im gesamten Repository) erzeugt das Backend über `AgentBackend::from_root_confined_streams_with_reconnect(..., sftp.root_display())` (`native/crates/transfer/src/agent/core/backend_open.rs:33–41`) und setzt `self.root_confined = Some(root)`. Daraufhin schaltet **`native/crates/transfer/src/agent/core/backend.rs:109–115`** den Bulk-Tree-Pfad für wurzelgebundene Agenten ausdrücklich ab und dokumentiert exakt diese Ursache:
    ```rust
    fn supports_bulk_tree(&self) -> bool {
        // The remote PutTree receiver currently spools under the system temp
        // directory. A root-confined agent cannot write there under Landlock,
        // so advertise the generic per-entry fallback until that spool lives
        // inside the confined root.
        self.root_confined.is_none()
    }
    ```
  - **Gegenbeleg 2 — Unerreichbarkeit im gesamten Produktivcode:** Die vollständige Suche nach allen `.put_tree(`- und `Frame::PutTree`-Verwendungen über `native/crates/` und `se-agent/` zeigt, dass kein einziger Produktivpfad (weder Transfer-Engine noch Sync, CLI, GUI, MCP, Daemon oder Android) `Backend::put_tree()` aufruft (`native/crates/transfer/src/transfer/os/shared/downloads.rs:108` nutzt ausschließlich `get_tree()` und prüft vorher `be.supports_bulk_tree()`). Die einzigen Aufrufer von `.put_tree()` sind reine Forwarding-Wrapper (`vfs/core/cache.rs:439`, `cli/mcp/guarded_backend.rs:446`, `share/core/fs_guard_backend.rs:391`) sowie zwei Tests (`native/crates/transfer/src/agent/core/tests.rs:275`, `native/crates/engine/src/daemon/os/shared/backend_server_tests.rs:120`). Produktive Verzeichnis-Uploads über den SSH-Agenten laufen über `BatchPut` und Einzel-Stages direkt im Zielordner und funktionieren unter `--serve-root`.
  - Astra hatte `native/crates/transfer/src/` nicht im Lesebereich und konnte daher weder den expliziten Guard in `backend.rs:109–115` noch die fehlenden Produktivaufrufer erkennen. Nach `review-parameter.md` P8 (`WIDERLEGT`: durch den oben belegten Guard-Codepfad `AgentBackend::supports_bulk_tree()` bereits geschützt und im Produktivcode unerreichbar) ist der K1-Befund „Berechtigter Baum-Upload scheitert unter `--serve-root`“ zu widerlegen.
  - **Sachlicher Hinweis ohne eigenen Befund:** Sollte `PutTree` künftig für `--serve-root`-Agenten produktiv aktiviert werden, müsste der Spool wie im Kommentar `backend.rs:112–113` vermerkt in die gebundene Wurzel verlagert werden.

---

### R1-1-009 · Der Agent veröffentlicht nach einem Abbruch weiterhin Dateien

- **Astra-Einstufung:** `K1` (P4.1, P4.3) · **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - Die Code-Belege in `storage` stimmen exakt:
    - `native/crates/storage/src/agent_proto/core/server_session.rs:126–129,178–180,241–273`: `Frame::End` entfernt nur `uploads`, nicht `cancels`; `Frame::Cancel` (sowie `abort_all()` bei Verbindungsabbruch in `server.rs:152,225`) setzt `cancel = true` bis `close(id)`.
    - `native/crates/storage/src/agent_proto/os/shared/put_tree.rs:190–220,236–261` und `promotion.rs:164–185`: Nach Empfang von `Frame::End` ruft `handle_put_tree` `publish_local` ohne `cancel` auf; Verzeichnisanlage, Spool-Kopie (`io::copy`) und `promote_staged_replace` prüfen keinen Abbruch. (Dieselbe Lücke besteht im Daemon-Pendant `native/crates/engine/src/daemon/os/shared/backend_transfer.rs:61`.)
    - `native/crates/storage/src/agent_proto/core/server.rs:302–304` und `transfer.rs:112–129`: `Frame::Copy` ruft `copy_file_safe(&src, &dst, id)` ohne `cancel` auf.
  - **Begründung für `ABGESTUFT` (`K1` → `K2`) durch Aufrufer-Gegenprobe:**
    1. Wie bei `R1-1-008` belegt, hat `Frame::PutTree` im gesamten Produktivcode von v0.5.231 keinen Aufrufer.
    2. Für `Frame::Copy` (`AgentBackend::copy_file`, `native/crates/transfer/src/agent/core/backend.rs:270–276`) zeigt die vollständige Aufrufer-Suche über `native/crates/`: Aktive Serverkopien der Transfer-Engine nutzen `server_copy_to_stage` → `Frame::CopyToStage` (`stage_ops.rs:68–104`, prüft `cancel` alle 8 MiB), nicht `Frame::Copy`. `Backend::copy_file()` wird in v0.5.231 produktiv ausschließlich in Forwarding-Wrappern sowie auf der Share-Host-Seite bei eingehendem `Ctrl::Fs(FsReq::Copy)` (`native/crates/engine/src/share/core/server_fs.rs:357` → `fs_copy.rs:22` → `fs_access.rs:222`) aufgerufen (Kompatibilitätspfad für Altclients oder direkte API-Aufrufer).
    3. Der Defekt in den `agent_proto`-Serverhandlern ist dennoch real (insbesondere bei Verbindungsabbruch `session.abort_all()` während `join_workers` mit 5-s-Timeout in `server.rs:50–79` und auf dem `FsReq::Copy`-Kompatibilitätspfad), rechtfertigt mangels aktiver v0.5.231-Produktivaufrufer aber `K2` statt `K1`.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Interne abbrechbare Varianten (`copy_file_safe_cancellable`, `publish_local_cancellable`) in `agent_proto` verwenden und aus `server.rs` bzw. `handle_put_tree` (und analog `backend_transfer.rs`) mit `&context.cancel` aufrufen, blockweise kopieren (z. B. 8 MiB analog `stage_ops.rs:13`) und unmittelbar vor `promote_staged_replace` nochmals prüfen; unveröffentlichte Stages aufräumen. Bestehende öffentliche Signaturen und Wire-Frames bleiben unverändert.

---

### R1-1-010 · Gültige lange Zieldateinamen scheitern an Agent-Stages

- **Astra-Einstufung:** `K1` (P5.3, P2.4) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/agent_proto/os/shared/batch_put.rs:66–97` (`EntryStage::create`): Hängt `.se-agent-batch-{nonce:016x}-{attempt:x}.part` (39 Bytes bei `attempt < 16`) ungekürzt an `destination` an. Da `Frame::BatchPut` der aktive Standard-Uploadpfad der Transfer-Engine für kleine Dateien (≤ 16 MiB) über SSH-Agenten ist (`native/crates/transfer/src/agent/core/backend.rs:125–143`), scheitert jeder reguläre Upload einer gültigen Datei mit 217–255 Bytes Dateinamenlänge auf ext4/xfs/btrfs/tmpfs/NTFS deterministisch mit `ENAMETOOLONG`.
  - `native/crates/storage/src/agent_proto/os/shared/transfer.rs:48–56,112–114,131–166` (`create_staged_file`, genutzt von `Frame::Write`, `Frame::Copy` und `StagedLocalFile::publish_local` in `promotion.rs:175`): Hängt `.se-agent-{purpose}-{id:x}-{nonce:x}-{attempt:x}.part` (~42–55 Bytes) ungekürzt an `destination` an. `Frame::Write` ist aktiv über `AgentBackend::open_write` (`backend.rs:243–245`) erreichbar.
  - `native/crates/storage/src/agent_proto/core/batch_limits.rs:106–127` begrenzt nur die Gesamtpfadlänge (`ITEM_PATH_MAX - NUMBERED_SUFFIX_MAX`), nicht die Dateinamen-Komponente.
  - `native/crates/storage/src/vfs/core/staging_names.rs:6–26` (`fit_stage_name`) ist bereits über `se-agent/src/vfs.rs:7` in den Standalone-Agenten eingebunden und wird in `native/crates/storage/src/agent_proto/os/shared/range_stage.rs:471–483` bereits produktiv genutzt.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Nur den Basisdateinamen (nach dem letzten `/` bzw. `\`) per `crate::vfs::fit_stage_name("", name, &tail)` kürzen; Elternpfad, exklusive Anlage und unveränderter Zielname bei der Promotion bleiben erhalten. Idealerweise gemeinsam mit `R1-1-017` umsetzen (für `create_staged_file` direkt das anerkannte `<base>.se-agent-<purpose>-<16 hex>`-Format mit `getrandom` + `fit_stage_name`, für `EntryStage::create` `fit_stage_name("", name, &batch_tail)` — auch `is_batch_stage` in `stage_ops.rs:171–189` und `is_part_stage` in `staging_names.rs:152–171` bleiben damit bei gekürzter nichtleerer Basis vollständig gültig). Hinweis: Bei `batch_put.rs:126` (`numbered_name(name, index)`) besteht für Namenskollisionen ab ~251 Bytes eine verwandte Längengrenze analog `R1-1-011`.

---

### R1-1-011 · Papierkorb kann lange Namen bei einer Kollision nicht wiederherstellen

- **Astra-Einstufung:** `K1` (P4.1, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/apptrash/os/shared/store.rs:51–66`: `move_to_trash_in` verschiebt eine 255-Byte-Datei problemlos in `<volume>/.SmartExplorer-Papierkorb/<id>/<name>`.
  - `native/crates/storage/src/apptrash/os/shared/store.rs:115–142` (`restore_in`): Versucht bei `index = 1` den Originalnamen; liefert `crate::vfs::promote_local_copy` (`vfs/mod.rs:249` → `local_platform.rs:196–198` → `android_fs/os/rename.rs:60–109,244–252`) bei belegtem Originalnamen `AlreadyExists`, erzeugt `numbered_name(&record.name, record.is_dir, 2)` (`apptrash/core/record.rs:106–114`) einen 259-Byte-Namen (allgemein ab 252 Bytes Namenslänge > 255 Bytes). Der zweite `promote_local_copy`-Aufruf scheitert mit `ENAMETOOLONG` (nicht `AlreadyExists`), und die Schleife bricht mit `Err` ab.
  - **Aufrufer-Prüfung auf Android:** `native/crates/mobile/src/mobile/os/shared/trash.rs:74,82–115` ruft `apptrash::restore(id)` direkt auf. Die Papierkorb-Ansicht ist `readOnly: true` ohne Option zum Wiederherstellen unter einem wählbaren Zielnamen, und `.SmartExplorer-Papierkorb` wird in regulären Dateilisten ausgeblendet (`apptrash::excluded_name`). Die Datei bleibt zwar sicher im Papierkorb, lässt sich aber bei bestehender Kollision nicht direkt über die App wiederherstellen.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. In `apptrash/core/record.rs::numbered_name` (bzw. einer Hilfsfunktion für `index > 1`) den Stamm an UTF-8-Zeichengrenzen kürzen, wenn die resultierende Komponente 255 Bytes (oder 255 UTF-16-Einheiten) überschreitet, sodass ` ({index})` und nach Möglichkeit die Dateiendung Platz finden (Achtung: auch den Randfall einer extrem langen Endung nach dem letzten Punkt sauber begrenzen, z. B. Endung nur behalten, wenn danach mindestens 1 Stammzeichen verbleibt). `index == 1`, `rename_no_replace` und das JSON-Record-Format bleiben unverändert.

---

### R1-1-012 · Ein auf zwei Lesevorgänge verteilter OAuth-Rückruf bricht die Anmeldung ab

- **Astra-Einstufung:** `K1` (P4.3, P5.3) · **Neon-Urteil:** **`ABGESTUFT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/cloud/os/oauth_flow.rs:30–40`: Nach `accept_with_deadline` setzt der Code `read_timeout = 10s`, liest aber in Zeile 33 nur genau einmal mit `stream.read(&mut buf)` in einen 4.096-Byte-Puffer und übergibt `req.lines().next()` sofort an `parse_redirect()` (`cloud/core/cloud.rs:117–132`).
  - Bei einer über zwei TCP-`read`-Vorgänge aufgeteilten Anfragezeile fehlen `code` oder `state` (oder ein vor dem Zeilenende abgeschnittener `code`-Wert geht bei vorangestelltem `state` korrupt an den Token-Endpunkt). Zudem wird `ErrorKind::Interrupted` (`EINTR`) nicht wiederholt und `cancelled` während des Lesens nicht erneut geprüft.
- **Begründung für `ABGESTUFT` (`K1` → `K2`):**
  - Die TCP-Framing-Lücke ist im Quelltext 100 % real. Im produktiven Betrieb läuft der Rückruf jedoch über `127.0.0.1` (Loopback-MTU 65.536 Bytes unter Linux/Android, Loopback-Fastpath unter Windows), und Standard-Browser (Chrome, Firefox, Edge, Android Custom Tabs) senden den gesamten ~300–800 Bytes langen HTTP/1.1-Anfragekopf gepuffert in einem einzigen `send()`-Aufruf. Der Fehler tritt daher praktisch nur bei ungepufferten/fragmentierenden Clients, lokalen Proxys oder `EINTR` auf. Das entspricht einem mittleren Robustheits- und Protokollfehler (`K2`), nicht einem hochkritischen Alltags-Edge-Case (`K1`).
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. In `oauth_flow.rs` bis zum ersten `\n` (mit Obergrenze z. B. 8 KiB, Gesamtfrist, Wiederholung bei `ErrorKind::Interrupted` und `cancelled`-Prüfung in kurzen Lese-Slices) in einer Schleife lesen; bei EOF ohne vollständige Zeile oder Überschreitung des Größenbudgets getrennt und klar melden. OAuth-Parameter, `state`-Prüfung und Token-Speicherung bleiben unverändert.

---

### R1-1-013 · Abbruch während der Ersetzungs-Stage verhindert das nachfolgende Überschreiben nicht

- **Astra-Einstufung:** `K1` (P4.1, P4.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K1`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace.rs:130–132,243–260,343–347`: `Run::stopped()` prüft `cancel || gone`.
  - `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:109–150`: Die letzte Prüfung von `run.stopped()` steht in Zeile 109 vor `run.writer()` und `writer.backup(...)`.
  - `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:232–287` (`publish`): Erhält weder `cancel` noch `run.stopped()`. Während eines potenziell langen Uploads über `open_write_copy_stage_sized` (z. B. FTP `ftp/core/ftp.rs:364–376`, SFTP, WebDAV, Share, Google Drive), `writer.write_all(content)` (Zeile 255), `writer.flush()` (Zeile 256), `finish_stage` (Zeile 263) und `backend.stat(path)` (Zeile 269) wird kein Abbruch geprüft. Selbst wenn der Nutzer während des Uploads abgebrochen hat, führt Zeile 282 anschließend `backend.promote_staged(&stage, path)` aus und überschreibt das Ziel; `summary()` meldet danach zugleich `canceled: true` und die nach dem Abbruch überschriebene Datei.
  - Prüfung auf `BEWUSSTE_GRENZE`: Die Modulkommentare (`content_replace.rs:14–16`, `cli/replace.rs:144`) beschreiben das Istverhalten („between two files“), es existiert jedoch in `docs/TODO.md`, `docs/ARCHITEKTUR.md` und `docs/plaene/2026-11-28-ersetzen-masken-shell/plan.md` keine Nutzerentscheidung, die ein Überschreiben nach bereits erfolgtem Abbruch verlangt; P4.3 fordert ausdrücklich zeitnahe Cancellation-Prüfung beim Ersetzen.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. `publish()` um einen Abbruch-Prüfer (`stopped: &dyn Fn() -> bool` bzw. `&AtomicBool`, für `replace_journal_undo.rs` einfach `|| false`) erweitern: in Blöcken schreiben (z. B. 256 KiB) mit Prüfung vor jedem Block, vor `flush()`, vor `finish_stage()` und unmittelbar vor `promote_staged()`. Bei Abbruch vor `promote_staged()` Stage verwerfen (`discard`) und Journal-Eintrag abräumen (`writer.abandon`); bei Fehler während/nach `promote_staged()` gemäß `R1-1-002` als unklar erhalten. Bereits vorher geänderte Dateien behalten ihr Undo.

---

### R1-1-014 · Der Journalabschluss verschweigt eine fehlgeschlagene Statusaktualisierung

- **Astra-Einstufung:** `K2` (P4.1, P5.2) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/replace_journal_run.rs:213–237` (`RunWriter::finish`):
    - Zeile 232: `let plain = serde_json::to_vec(&record).unwrap_or_default();`
    - Zeile 234: `let _ = seal_replace_file(&self.key, &header_label(&id), &plain, &path);`
  - Schlägt `seal_replace_file` vor dem Rename fehl, bleibt das in `begin()` (`replace_journal.rs:360–373`) geschriebene `run.sealed` unverändert auf `state: "running"` mit `files_changed: 0, replacements: 0, names_changed: 0`. `finish()` gibt still `Some(id)` zurück, `content_replace` liefert `Ok(summary)` ohne Fehlermeldung oder Hinweis, und `history()` (`replace_journal.rs:260–274`) meldet den beendeten Lauf dauerhaft als `Running` mit Nullwerten.
  - Die vorhandenen Einzeldatei-Sicherungen und `undo()` bleiben lesbar, sodass `K2` exakt den P5.2- und P8-Kriterien entspricht.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. `finish()` soll `Option<(String, Option<io::Error>)>` (oder ein kleines Ergebnis-Struct) zurückgeben und das `unwrap_or_default()` in Zeile 232 durch saubere Fehlerbehandlung ersetzen (damit ein Serialisierungsfehler niemals leere Bytes über ein intaktes `run.sealed` schreibt). `content_replace` behält `undo_id` in `ReplaceSummary` bei und meldet den Status-Schreibfehler sichtbar als Diagnose/Skip-Hinweis ohne Verwerfen des Laufs. Bestehende `run.sealed`-Dateien bleiben kompatibel.

---

### R1-1-015 · Ersetzen und Undo bestätigen den lokalen Verzeichniseintrag nicht

- **Astra-Einstufung:** `K2` (P4.1) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/content_replace_write.rs:254–286` (`publish`, aufgerufen sowohl von `process` Zeile 133 als auch von `replace_journal_undo.rs:149` `restore`): Synchronisiert die Stage (`DurableFile::flush` in `local_stage.rs:22–25` und `finish_local_stage` in `local_stage.rs:66–75`) und ruft dann `backend.promote_staged(&stage, path)` (`local.rs:323–330` → Unix `unix_replace.rs:7–9` `std::fs::rename`) auf. Danach endet `publish()` sofort ohne `vfs::confirm_namespace(backend, parent)`.
  - Verifiziert gegen die vorhandene Infrastruktur und Architektur-Verträge: `vfs::confirm_namespace` (`extension_calls.rs:185–192` → `local_extensions.rs:112–114` → `vfs/os/linux_os/namespace_flush.rs:12–40`) existiert und wird in `bisync` (`apply_stage.rs:34,52`), `transfer` (`folder_reservation.rs:434`) und `mount` (`recovery_import.rs:15`) genutzt; `docs/ARCHITEKTUR.md:135` und `docs/refs/post-publication-namespace.md:54–60` trennen Datei-Flush und Verzeichnis-Bestätigung ausdrücklich.
  - Auch Umbenennungen in `content_replace_names.rs` und `replace_journal_rename.rs` rufen `confirm_namespace` derzeit nicht auf.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Nach erfolgreichem `promote_staged(&stage, path)` den Elternpfad im Backend-Format bestimmen (Achtung bei Wurzel- und Windows-Laufwerkspfaden wie `/datei.txt` → `/` und `C:/datei.txt` → `C:/`, nicht `C:`) und `super::confirm_namespace(backend, parent)` aufrufen. `Ok(false)` (z. B. FTP, generisches FUSE, Remote-Backends ohne Extension) bleibt Erfolg ohne Einschränkung; ein `Err` nach bereits gelungenem `promote_staged` darf gemäß `R1-1-002` die Sicherung nicht löschen, sondern muss den Zustand als veröffentlicht mit fehlgeschlagener Dauerhaftigkeitsbestätigung behandeln.

---

### R1-1-016 · Fehlender Linux-Browserstarter führt zum Warten auf einen nie gestarteten Browser

- **Astra-Einstufung:** `K2` (P4.3, P5.2) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/cloud/os/linux_os.rs:1–4`:
    ```rust
    pub fn open_url(url: &str) -> Result<(), String> {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        Ok(())
    }
    ```
  - `native/crates/storage/src/cloud/mod.rs:32–43` und `native/crates/storage/src/cloud/os/oauth_flow.rs:24–30,66–90`: `super::open_url(&url)?` erwartet einen Fehler, falls der Plattformstarter versagt, und wartet sonst bis zu 300 s in `accept_with_deadline`.
  - **Aufrufer-Gegenprobe bestätigt reale Doppelwirkung:**
    1. **Desktop-GUI** (`native/crates/gui/src/app/core/settings_cloud.rs:143`): Registriert keinen Host-Opener (`set_url_opener` wird nur von CLI und Android aufgerufen, belegt durch `opener.rs:3–4` und Repository-Suche) und ruft `crate::cloud::authorize(p)` ohne Abbruchmöglichkeit auf. Bei fehlendem `xdg-open` zeigt die GUI fälschlich „Browser zur Google-Anmeldung geöffnet…“ (Zeile 150) und blockiert 300 s bis zum Timeout.
    2. **CLI** (`native/crates/cli/src/cli/connections/gdrive.rs:200–208`): Registriert einen Host-Opener, der die URL zuerst auf `stderr` druckt und dann `if let Err(error) = crate::cloud::open_platform_url(url) { eprintln!("se: the browser could not be opened: {error}"); }` ausführt. Weil `linux_os::open_url` stets `Ok(())` liefert, wird dieser Fehlerhinweis unter Linux nie ausgegeben.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. In `linux_os.rs` den `spawn()`-Fehler mit Programmname (`xdg-open`) und OS-Fehlermeldung (ohne OAuth-URL mit `state`/`code_challenge`) als `Err(...)` zurückgeben. Da der CLI-Host-Opener (`gdrive.rs:200–205`) den Fehler selbst loggt und `()` zurückgibt, bleibt der manuelle Link-Rückweg im Terminal voll funktionsfähig, während die Linux-GUI sofort eine klare Fehlermeldung erhält. (Randbeobachtung außerhalb des Astra-Befunds: `cloud/os/windows.rs:12–21` ignoriert analog den Rückgabewert `<= 32` von `ShellExecuteW`.)

---

### R1-1-017 · Die Speicheranalyse zählt liegengebliebene Agent-Stages als Nutzdateien

- **Astra-Einstufung:** `K2` (P2.4, P4.4, P5.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/agent_proto/os/shared/transfer.rs:56,113,131–166` (`create_staged_file`, verwendet für `write`, `copy` und via `promotion.rs:175` / `put_tree.rs:260` für `tree`): Erzeugt temporäre Dateien im Schema `<destination>.se-agent-{purpose}-{id:x}-{nonce:x}-{attempt:x}.part`.
  - `native/crates/storage/src/vfs/core/staging_names.rs:34–41,152–171` (`is_staging_name`, `is_part_stage`): `is_part_stage` erkennt ausschließlich `agent-batch-` und `upload-` mit exakt zwei Hex-Segmenten; `is_unique_stage` verlangt ein 16-stelliges Hex-Ende ohne `.part`; `is_agent_spool` verlangt Präfix `.se-agent-` und Suffix `.spool`. Damit liefert `is_staging_name()` für `.se-agent-{write,copy,tree}-… .part` stets `false`.
  - `native/crates/storage/src/analytics/os/shared/analytics_walk.rs:86–92,132–136`: Filtert über `apptrash::excluded_name`, `vfs::is_engine_name` (`sync_signature.rs:26–28`) und `vfs::is_staging_name`. Liegengebliebene Agent-Stages werden daher als reguläre Nutzdateien mitgezählt.
  - **Erweiterte Aufrufer-Prüfung über `is_staging_name`:** Dieselbe Lücke wirkt über die Speicheranalyse hinaus auch in `analytics/os/shared/reclaim/finder_walk.rs:343`, `analytics/os/shared/analytics_mft.rs:86`, `bisync` (`apply_boundary.rs:41,55`, `snapshot_policy.rs:158`, `snapshot_host_walk.rs:155`, `incremental_collect.rs:419`), `share` (`host_list.rs:21`), `daemon` (`job_triggers.rs:35`) und `vault` (`dir_map.rs:253`, `sync_rules.rs:162`).
  - **Wichtige Sicherheits-Gegenprobe zum Fix:** `is_staging_name` dient an mehreren Stellen zugleich als Sicherheits-/Freigabe-Prädikat (`android_fs/os/rename.rs:155`, `share/os/shared/host_mutations.rs:74`, `share/core/server_transfer.rs:331`), und `agent_proto/core/transfer_engine_task_bounds_tests.rs:266–290` (Zeile 283) testet explizit `!is_discardable_stage("a.se-agent-write-1-2-0.part")`.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. `is_staging_name` und `is_discardable_stage` **nicht** auf die schwache Altform `.se-agent-write-<id>-<zeit>-<versuch>.part` ausweiten. Stattdessen `create_staged_file()` (gemeinsam mit `R1-1-010`) auf das bereits anerkannte, kryptografisch zufällige und längenbegrenzte Format `<base>.se-agent-<purpose>-<16 hex>` (`getrandom` 64 Bit + `crate::vfs::fit_stage_name`, wie `range_stage.rs:471–483`) umstellen. Kein bestehender Test verlangt `.part` für `create_staged_file` (`server_tests.rs:98` prüft nur `.contains(".se-agent-tree-")`), `is_unique_stage` / `is_staging_name` / `is_discardable_stage` erkennen das neue Format sofort, und die Negativprobe `a.se-agent-write-1-2-0.part` bleibt gültig.

---

### R1-1-018 · Frühfehler nach dem Start von systemd-creds umgehen die Prozessbereinigung

- **Astra-Einstufung:** `K2` (P4.2, P5.2) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K2`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/core/src/creds/os/key_protector.rs:84–119` (`PlatformProtector::protect/recover`) ruft unter Linux `linux_systemd_creds::protect/recover` → `run()` auf (in langlebigen Prozessen wie Daemon, GUI und `se mcp`).
  - `native/crates/core/src/creds/os/linux_systemd_creds.rs:99–164` (`run`): Nach `command.spawn()` (Zeilen 114–116) bestehen vier vorzeitige Rücksprünge ohne `child.kill()` und ohne `child.wait()`:
    1. Zeile 118–120: `stdin.write_all(input)?` — **praktisch realistischer Auslösepfad:** Auf Linux-Systemen mit `systemd < 256` (z. B. Ubuntu 22.04/24.04 mit systemd 255) oder bei fehlendem Host-Schlüssel beendet sich `systemd-creds --user encrypt …` sofort mit Fehler und schließt `stdin`. Trifft `write_all` auf die bereits geschlossene Pipe (`EPIPE` / `BrokenPipe`), kehrt `run()` über `?` sofort zurück, `protect()` fällt per `.ok()?` auf `app-key-file` zurück, und der `systemd-creds`-Kindprozess bleibt als nicht eingesammelter Zombie im Elternprozess bestehen.
    2. Zeile 122–125: `child.stdout.take().ok_or_else(...)?`.
    3. Zeile 126–135: `std::thread::Builder::new().name("systemd-creds-out".into()).spawn(...)?`.
    4. Zeile 146: `Err(error)` aus `child.try_wait()` verlässt die Funktion ebenfalls ohne `kill()`, `wait()` und ohne `reader.join()`.
  - Ergänzende Beobachtung: Auch im Timeout-Zweig (Zeilen 141–145) wird zwar `child.kill()` und `child.wait()` aufgerufen, `reader` jedoch nicht gejoint.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Direkt nach `command.spawn()` einen RAII-Prozesswächter anlegen, der im `Drop` (solange nicht nach erfolgreichem `try_wait() == Ok(Some(_))` entschärft) offene Pipe-Enden schließt, bei laufendem Prozess `kill()` ausführt und per `wait()` einsammelt; bei bereits gestartetem `reader`-Thread diesen nach Beendigung des Kindes ebenfalls geordnet joinen. Hüterauswahl, `keyring-v2` und Geheimnisformat bleiben identisch.

---

### R1-1-019 · Leeres Unix-Testmodul in der gemeinsamen Ordnerlogik

- **Astra-Einstufung:** `K3` (P2.5) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K3`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/os/shared/local_dirs.rs:139–143` enthält wörtlich:
    ```rust
    #[cfg(all(test, unix))]
    mod mkdir_tests {
        use super::*;
        use std::os::unix::fs::symlink;
    }
    ```
  - Produktionscode in `local_dirs.rs:101–137` enthält keinen Unix-Import und nutzt korrekt `crate::local_access`.
  - Geprüft gegen `docs/tests/register.tsv` und `native/crates/`: Kein Test und keine Registerzeile referenziert `mkdir_tests`.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Zeilen 139–143 ersatzlos entfernen; keine Auswirkung auf Tests, Testregister oder Produktionsverhalten.

---

### R1-1-020 · BackendExtensions überschreitet die Dateigrenze

- **Astra-Einstufung:** `K3` (P2.3) · **Neon-Urteil:** **`BESTÄTIGT`** · **Finaler Grad:** **`K3`**
- **Quelltext- und Aufrufer-Prüfung:**
  - `native/crates/storage/src/vfs/core/extensions.rs` besitzt gemessen per `wc -lc` exakt **503 Zeilen** und **21.394 Bytes** (die 50-KiB-Grenze ist eingehalten, die 500-Zeilen-Grenze aus `AGENTS.md` und `review-parameter.md` P2.3 / P8 K3 um 3 Zeilen überschritten).
  - `VersionArchivePolicy` (Zeilen 18–25) ist in `extensions.rs` definiert, während die übrigen Erweiterungstypen bereits in `extension_types.rs` liegen.
- **P1-Prüfung & verfeinerter Fix-Hinweis:** P1-konform. Wie von Astra benannt, beim nächsten fachlichen Eingriff `VersionArchivePolicy` nach `extension_types.rs` verschieben und an der bisherigen Stelle (`extensions.rs` und `vfs/mod.rs`) re-exportieren; die Datei fällt damit unter 500 Zeilen bei unveränderten Typ- und Importpfaden.

---

## Offene Punkte und Grenzen dieser Verifikation

- **Ungeprüfte Laufzeitaspekte (Zero-Compute-Grenze):** Keine Builds, keine Unit- oder Integrationstests, keine Überprüfung der eingebetteten vorgefertigten `se-agent`-Binärartefakte (die bei Umsetzung von `R1-1-009`, `R1-1-010` und `R1-1-017` im regulären Remote-Build/Release neu erzeugt werden müssen) und keine Live-Ausführung gegen externe FTP-/OAuth-/systemd-Systeme.
- **Dokumentierte Annahmen:**
  - Annahme zu `R1-1-012`: Auf realen Endgeräten senden Desktop-Browser und Android Custom Tabs den ~300–800 Bytes langen HTTP/1.1-Callback-Anfragekopf über `127.0.0.1` gepuffert in einem TCP-Segment; die Bewertung `ABGESTUFT` (`K1` → `K2`) stützt sich auf diese Netzwerkpraxis bei zugleich vollständig bestätigtem TCP-Framing-Defekt im Code.
  - Annahme zu `R1-1-001`: Zwei parallele Prozesse oder Threads greifen in einem bislang ungenutzten Profil nur selten exakt im Mikrosekunden-Fenster zwischen erstem `get` und erstem `set` auf `ReplaceJournal::open_default()` zu; darauf stützt sich die Abstufung von `K0` auf `K1` trotz bestätigtem Verlust der Undo-Sicherungen im Eintrittsfall.
- **Verwandte Randbeobachtungen (zur Transparenz, nicht als neue IDs gezählt):**
  - `native/crates/storage/src/cloud/os/windows.rs:12–21` ignoriert analog zu `R1-1-016` den Rückgabewert `<= 32` von `ShellExecuteW`.
  - `native/crates/storage/src/agent_proto/os/shared/batch_put.rs:126` (`numbered_name`) teilt bei Kollisionen ab ~251 Bytes das Muster von `R1-1-011`.
  - `native/crates/engine/src/daemon/os/shared/backend_transfer.rs:61` (`publish_backend_tree`) reicht analog zu `R1-1-009` kein `cancel` weiter.
