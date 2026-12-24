# V2-3 · Verifikationsbericht (Neon-Gegencheck für R2-3)

- **Gegenstand:** Unabhängige Quelltext-Verifikation aller 24 Befunde (`R2-3-001` bis `R2-3-024`) aus `docs/plaene/2026-12-24-vollreview/befunde/R2-3-screen-login-project-masks-astra.md`
- **Basis-Stand:** Repository `smart-explorer`, Release-Basis `v0.5.231` (`45209f42`), Prüfdatum `2026-12-24`
- **Maßstab:** `docs/plaene/2026-12-24-vollreview/review-parameter.md` (Parameter `P1` bis `P5` und `P8`), `docs/ARCHITEKTUR.md`, `docs/TODO.md`, `docs/oberflaechen/textansicht.md`, `docs/oberflaechen/masken.md`
- **Methodik:** Statische, zeilengenaue Prüfung jeder genannten Datei, Zeilennummer, Funktion, Auslösekette, Sperre, Schutzabfrage und relevanter Aufrufer sowie Abgleich der drei Win32-Systemverträge (`DisconnectNamedPipe`, `CloseDesktop`, `CoInitializeEx`) gegen Microsoft Learn. Keine Builds, keine Tests, keine Code- oder Befundänderungen (strikt Zero-Compute).
- **Pfadkonvention:** Alle relativen Rust-Quellpfade beziehen sich auf `native/crates/engine/src/`, sofern nicht ausdrücklich mit vollständigem Repository-Pfad angegeben.

---

## (a) Zusammenfassung der Verifikation

### Urteilsverteilung (P8-Gegencheck)

| Neon-Urteil | Anzahl | IDs (vollständige Aufzählung) |
|---|---:|---|
| `BESTÄTIGT` | **14** | `R2-3-002`, `R2-3-003`, `R2-3-004`, `R2-3-005`, `R2-3-006`, `R2-3-008`, `R2-3-009`, `R2-3-010`, `R2-3-012`, `R2-3-015`, `R2-3-016`, `R2-3-022`, `R2-3-023`, `R2-3-024` |
| `ABGESTUFT` | **10** | `R2-3-001`, `R2-3-007`, `R2-3-011`, `R2-3-013`, `R2-3-014`, `R2-3-017`, `R2-3-018`, `R2-3-019`, `R2-3-020`, `R2-3-021` |
| `WIDERLEGT` | **0** | keine |
| `BEWUSSTE_GRENZE` | **0** | keine |
| **Gesamt** | **24** | `R2-3-001` bis `R2-3-024` |

### Schweregrad-Verteilung (Astra-Vorschlag vs. Finales Neon-Urteil)

| Schweregrad | Astra-Vorschlag | Finales Neon-Urteil | Differenz | Finale IDs (vollständige Aufzählung) |
|---|---:|---:|---:|---|
| `K0 (Blocker)` | 1 | **0** | −1 | keine |
| `K1 (Hoch)` | 20 | **12** | −8 | `R2-3-001`, `R2-3-002`, `R2-3-003`, `R2-3-004`, `R2-3-005`, `R2-3-006`, `R2-3-008`, `R2-3-009`, `R2-3-010`, `R2-3-012`, `R2-3-015`, `R2-3-016` |
| `K2 (Mittel)` | 2 | **11** | +9 | `R2-3-007`, `R2-3-011`, `R2-3-013`, `R2-3-014`, `R2-3-017`, `R2-3-018`, `R2-3-019`, `R2-3-020`, `R2-3-021`, `R2-3-022`, `R2-3-023` |
| `K3 (Niedrig)` | 1 | **1** | 0 | `R2-3-024` |
| **Gesamt** | **24** | **24** | **0** | `R2-3-001` bis `R2-3-024` |

**Gesamtbewertung der Qualität von R2-3:** Alle 24 technischen Defekte aus R2-3 sind am realen Quelltext reproduzierbar belegt (`0` False Positives, `0` fehlgedeutete bewusste Grenzen). Der Anti-Overreporting-Korrekturbedarf liegt ausschließlich in der Schweregrad-Kalibrierung: 10 Befunde wurden zu hoch eingestuft (`R2-3-001` von `K0` auf `K1`; neun Befunde von `K1` auf `K2`). Bei `R2-3-021` wurde zusätzlich korrigiert, dass der von Astra genannte Same-Thread-Retry-Pfad bei den realen WASAPI-Aufrufern (`audio_helper.rs` und `audio_viewer.rs`) nicht existiert.

---

## (b) Übersichtstabelle aller 24 IDs

| ID | Astra-Grad | Neon-Urteil | Finaler Grad | Kernbegründung |
|---|---|---|---|---|
| `R2-3-001` | K0 | `ABGESTUFT` | **K1** | Realer Löschdefekt in `pack_path`/`remove` für Nicht-Paket-Dateien im internen Sprachenordner, aber kein `K0`-Blocker: durch `check_pack_name` strikt auf `<App-Daten>/languages/` begrenzt, in GUI/Android nicht auswählbar, erfordert manuell abgelegte Fremddatei plus expliziten CLI-/API-Aufruf mit exaktem Dateinamen. |
| `R2-3-002` | K1 | `BESTÄTIGT` | **K1** | Reale Sicherheitslücke in `StreamMasker::push`: `widen` dehnt ein erkanntes Literal auf ein überlanges Wort (> 4 MiB); beim Fallback auf `Cuts::char` verwirft `.filter(\|hit\| hit.end <= cut)` den Treffer vollständig und gibt Klartext aus. |
| `R2-3-003` | K1 | `BESTÄTIGT` | **K1** | Realer Protokoll-Korruptionsbug: `tokio::select!` bricht `TcpRecordWriter::write_all` bei `work.cancelled` mitten im Record ab, `!work.current(work_epoch)` überspringt `record_ended`, `reset_stream` ist für `Messages` wirkungslos, und das nächste Bild zerstört die TCP-Satzgrenzen. |
| `R2-3-004` | K1 | `BESTÄTIGT` | **K1** | Realer Abbruch-Deadlock über alle drei Ebenen: `DirectInput::cancel` blockiert auf `stdin`-Mutex vor `tree.terminate()`, `FramedInput::cancel` auf `writer`-Mutex vor `abort`, `helper::feed` liest `Cancel` im blockierten Eingabe-Thread. |
| `R2-3-005` | K1 | `BESTÄTIGT` | **K1** | Reale Windows-Named-Pipe-Race-Condition: `serve_grants` ruft unmittelbar nach `self_channel::serve` mit No-Op-`flush` `DisconnectNamedPipe` auf, was ungelesene Antwortdaten im 64-KiB-Kernelpuffer laut Microsoft-Vertrag verwirft. |
| `R2-3-006` | K1 | `BESTÄTIGT` | **K1** | Realer E29-Cleanup-Defekt: Nach `grdctl rdp enable` verwerfen `switch_on` (Fehlerzweige) und `release_orphan` Fehler von `grdctl rdp disable` per `let _ =` und löschen trotzdem `gnome-session`; die auf allen Interfaces lauschende Freigabe bleibt ohne Wächter aktiv. |
| `R2-3-007` | K1 | `ABGESTUFT` | **K2** | Realer Durability-Retry-Fehler in `agent_apply::completed` (`\|\| receipt.after == current`) und `agent_plan::reconcile` (`\|\| m == l`), der fehlgeschlagenes `flush_parent` beim zweiten Merge übergeht; ohne gleichzeitigen Stromausfall liegt der Dateistand bereits sichtbar vor -> `K2`. |
| `R2-3-008` | K1 | `BESTÄTIGT` | **K1** | Realer Recovery-Defekt: `dispose` benennt `ghost.json`/`index.json` vor Baumabbau in `discarded.json` um; nach einem Dateisperr-Fehler (insbesondere unter Windows) verschwindet die Sicht aus `list()`, und kein erneutes `discard` findet sie mehr. |
| `R2-3-009` | K1 | `BESTÄTIGT` | **K1** | Realer Crash-Konsistenz-Defekt: `take_outcomes` löscht alle Ergebnisdateien (auch bei Lesefehler) vor Rückgabe an `Coordinator::tick`; scheitert `Links::load`/`links.save` oder stürzt der Prozess ab, sind alle Antworten verloren und werden nach 5 Minuten fälschlich als fehlend gemeldet. |
| `R2-3-010` | K1 | `BESTÄTIGT` | **K1** | Realer Self-Brick-Defekt: `MaskStore::save` prüft kodierte Größen nicht gegen `MAX_STATE_BYTES` (4 MiB) und `MAX_SEALED_BYTES` (256 MiB); ein `Actor::Agent` kann stärkend über die Grenze schreiben und `load`/`guard`/`lockdown_state` unlesbar machen. |
| `R2-3-011` | K1 | `ABGESTUFT` | **K2** | Realer Silent-Truncation-Defekt in `walk_lines`/`TextDocument::build_index` (`publish(self.len, true)` bei vorzeitigem EOF) und `VfsSource`-Cache; rein lesende Textansicht ohne Datenverlust bei seltener Verkürzung während des Scans -> `K2`. |
| `R2-3-012` | K1 | `BESTÄTIGT` | **K1** | Realer Offset-Korruptionsbug in `VfsSource::read_raw`: `io::copy` und `read_fully` lassen bei Fehler nach Teilerfolg den vorgerückten Reader mit altem `*pos` im Mutex, was Folgezugriffe und den 256-KiB-Blockcache still mit falschen Bytes füllt. |
| `R2-3-013` | K1 | `ABGESTUFT` | **K2** | Reales TOCTOU in `pack_cache::rename_new` (getrennte Existenzprüfung + `fs::rename`) und nicht-besitzgebundenes Rollback `self.remove(&name)`; enges Mikrosekunden-Rennen bei gleichzeitiger Installation gleichnamiger Sprachpakete -> `K2`. |
| `R2-3-014` | K1 | `ABGESTUFT` | **K2** | Reale Validierungslücke: `PackSource::Bytes` umgeht `MAX_SYNTAX_BYTES` (16 MiB), `added_packs` schluckt den Lesefehler, `check_links` prüft nicht geladene Definitionen nicht und `add` meldet Erfolg; extremer Größen-Randfall (> 16 MiB gegenüber typischen < 300 KiB) -> `K2`. |
| `R2-3-015` | K1 | `BESTÄTIGT` | **K1** | Realer Rechteentzugs-Defekt in KRdp: `write_recipients` ignoriert Schreibfehler und `read_recipients` wandelt Lese-/Formatfehler still in eine leere Liste um, sodass `coverage_ended` bei verbleibender Steuerung die fällige Kennwort-Rotation überspringt. |
| `R2-3-016` | K1 | `BESTÄTIGT` | **K1** | Reales permanentes Ressourcenleak in `apps/os/android/bridge.rs`: unbeantwortete `dispatch`-Versuche werden nach Timeout nie aus `state.launches` entfernt; nach 64 Timeouts blockiert `android_local_launch_queue_budget_exceeded` jeden weiteren App-Start dauerhaft. |
| `R2-3-017` | K1 | `ABGESTUFT` | **K2** | Reale Fehlerpfad-Defekte (`std::thread::spawn`-Panic in `direct.rs:159`, verlorenes `Child` bei `waiter`-Fehler in `direct.rs:134-139`, verworfenes `let _reaper` in `launch.rs:118-122`); nur bei Thread-Kontingent-Erschöpfung unmittelbar nach erfolgreichem `command.spawn()` auslösbar -> `K2`. |
| `R2-3-018` | K1 | `ABGESTUFT` | **K2** | Realer Buchungsfehler in `Assembler::store`: nach `fec::reconstruct` bleiben Paritäts-Shards im Block und rekonstruierte Shards fehlen in `picture.bytes`; durch 20-%-Parität, `MAX_ASSEMBLING = 8` und 50-ms-Timeout auf höchstens +20 % temporären Overhead begrenzt -> `K2`. |
| `R2-3-019` | K1 | `ABGESTUFT` | **K2** | Reale fehlende Speicher-/Zeilenbudgets (`mpsc::channel()`, `read_until(b'\n')`, `VecDeque` über bis zu 15 min `UPDATE_WAIT`) in `mcp_launcher/os/shared/relay.rs`; lokal auf die Stdio-Pipe des vertrauten Agent-Hosts begrenzt -> `K2`. |
| `R2-3-020` | K1 | `ABGESTUFT` | **K2** | Realer Win32-Handle-Leak in `dxgi_desktop::attach`: `CloseDesktop(input)` nach `SetThreadDesktop(input)` scheitert zwingend am aktiv genutzten Handle; nur bei tatsächlichem Win32-Desktop-Namenswechsel in berechtigtem Prozess mit 1 Handle je Wechsel -> `K2`. |
| `R2-3-021` | K1 | `ABGESTUFT` | **K2** | Realer COM-Vertragsbruch (fehlendes `CoUninitialize` in WASAPI/MF; blindes `READY = true` bei Fehler in `mf_common::ensure_com`); Astras Same-Thread-Retry-Pfad existiert bei den realen WASAPI-Aufrufern (`audio_helper.rs`, `audio_viewer.rs`) jedoch nicht und kein Geräteausfall ist belegt -> `K2`. |
| `R2-3-022` | K2 | `BESTÄTIGT` | **K2** | Realer P4.2-Mangel: `followed_offers` hält den globalen Mutex `OFFERS` über Subprozess-Start, bis zu 5 s Antwortwartezeit und 1 s Exit-Wartezeit und blockiert dabei neue Sitzungsgenerationen sowie `warm_up`. |
| `R2-3-023` | K2 | `BESTÄTIGT` | **K2** | Realer P2.2-Verstoß: `screen/os/shared/host_worker_session_queries.rs:297` ruft direkt `unsafe { libc::geteuid() }` mit `#[cfg(target_os = "linux")]` innerhalb von `os/shared/` auf. |
| `R2-3-024` | K3 | `BESTÄTIGT` | **K3** | Realer P2.3-Wartbarkeitsbefund: `screen/os/shared/host_worker_client.rs` hat exakt 530 Zeilen (> 500-Zeilen-Grenze) und vereint Prozess-Spawner und `WorkerLink`-IPC. |

---

## (c) Detaillierte Einzelprüfung (`R2-3-001` bis `R2-3-024`)

### R2-3-001 · Sprachpaket-Entfernung löscht eine reguläre Datei, die kein Sprachpaket ist

- **Astra-Grad:** K0 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K1** · **Parameter:** P4.1, P3.1, P5.3
- **Geprüfte Code-Belege:**
  - `textview/mod.rs:56`: exportiert `LanguageStore` öffentlich.
  - `textview/core/packs.rs:226-245` (`LanguageStore::remove`): ruft `check_pack_name(name)?` auf und wertet `self.pack_path(name)` aus. Bei `Some(path)` mit `!path.is_dir()` folgt `fs::remove_file(&path)?` (Zeile 231).
  - `textview/core/packs.rs:275-285` (`LanguageStore::pack_path`): prüft `self.folder.join(format!("{name}.{SYNTAX_EXTENSION}")).symlink_metadata().is_ok()`, sonst `self.folder.join(name).symlink_metadata().is_ok()` — **ohne** Prüfung, ob `dir` tatsächlich ein Verzeichnis ist (`is_dir()`).
  - `textview/core/packs.rs:287-331` (`LanguageStore::added_packs`): akzeptiert ausschließlich Verzeichnisse (`kind.is_dir()`, Zeile 303) oder reguläre Dateien mit Endung `.sublime-syntax` (`kind.is_file() && is_syntax_file_name(&file_name)`, Zeile 311).
  - `textview/core/pack_files.rs:43-56` (`check_pack_name`): verbietet führenden Punkt, abschließenden Punkt/Leerzeichen, Steuerzeichen sowie `/`, `\`, `:`, `*`, `?`, `"`, `<`, `>`, `|`; erlaubt aber Dateinamen mit innerem Punkt wie `Notizen.txt`.
  - Aufrufer-Gegenprobe: `native/crates/cli/src/cli/languages.rs:99-100` (`se languages remove <name>`) übergibt beliebige Nutzereingaben direkt an `store.remove(&name)`.
- **Erreichbarkeit, Guards und Begründung der Abstufung (`K0 → K1`):**
  - Der Code-Defekt ist 100 % real und über `se languages remove Notizen.txt` (sowie MCP `se` und `LanguageStore::remove`) direkt erreichbar: eine manuell in `<App-Daten>/languages/` abgelegte Nicht-Paket-Datei `Notizen.txt` (sowie ein Symlink) wird über `fs::remove_file` gelöscht, obwohl `list()`/`added_packs()` sie nie als Sprachpaket geführt haben.
  - Die Einstufung als `K0 (Blocker)` ist jedoch überhöht: `check_pack_name` schließt ein Verlassen des internen Ordners `<App-Daten>/languages/` aus; die Desktop-GUI (`settings_languages.rs`) und Android-App bieten Löschen nur auf Einträgen aus `list()` an, in denen `Notizen.txt` nicht erscheint; der Datenverlust tritt nur ein, wenn eine fremde Datei manuell im internen App-Sprachenordner liegt **und** ein expliziter Entfernungsbefehl mit exakt diesem Dateinamen samt Endung ausgeführt wird. Als realer ungewollter Lösch-Randfall im Delete-Pfad entspricht der Befund **`K1`**.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `pack_path` (bzw. ein geteilter Typ-/Auflösungs-Helfer für `added_packs`, `add` und `remove`) muss sicherstellen, dass `file` eine reguläre Nicht-Symlink-`.sublime-syntax`-Datei und `dir` ein echtes Nicht-Symlink-Verzeichnis ist (`!meta.file_type().is_symlink() && meta.file_type().is_dir()`). Bestehende Datei- und Ordnerpakete bleiben unter ihren Namen vollständig entfernbar; eingebaute Sprachen bleiben geschützt.

---

### R2-3-002 · Der Streaming-Schnitt verwirft einen bereits erkannten Maskentreffer

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P3.2, P3.3, P4.3
- **Geprüfte Code-Belege:**
  - `masks/core/matcher.rs:183-212`: `Matcher::find` wendet auf jeden Treffer `widen(bytes, hit.start, hit.end)` an (Zeile 209) und vereinigt überlappende Bereiche.
  - `masks/core/widen.rs:18-42`: dehnt Treffer ohne Längenbegrenzung über die gesamte ununterbrochene Folge aus Bezeichnerzeichen (`is_ident_char`) nach links und rechts aus.
  - `masks/core/stream.rs:33, 81-130, 188-233`: `MAX_EXTRA_PENDING = 4 * 1024 * 1024`. In `StreamMasker::push` liefert `cuts.word(self.pending.len() - hold)` bei einer am Pufferanfang stehenden Wortzeichenfolge `0`. Sobald `self.pending.len() > hold + MAX_EXTRA_PENDING`, fällt Zeile 117 auf `cut = cuts.char(self.pending.len() - hold)` zurück, **ohne** die Schleife aus Zeilen 102–112 zu wiederholen oder über den Schnitt ragende Treffer zu schützen. Zeile 119–124 filtert `scan.hits` mit `.filter(|hit| hit.end <= cut)` — ein von Byte `0` bis `> cut` geweitetes Wort fällt komplett heraus.
  - `masks/core/render.rs:45-49, 93-144`: `render_bytes` maskiert ausschließlich die übergebenen `hits` und gibt `&self.pending[..cut]` im Klartext aus; `self.pending.drain(..cut)` (Zeile 128) entfernt die Bytes endgültig.
- **Erreichbarkeit, Guards und Abgrenzung:**
  - Vollständig real erreichbar: Ein geschütztes Literal (z. B. 10 Bytes) in einer > 4 MiB langen ununterbrochenen Wort-/Bezeichnerkette (etwa minimiertes JSON/Base64/Logzeile ohne Trennzeichen) wird im ersten `push` über der Grenze auf das Wortanfangsende vorgerückt und im nächsten Block über `hold + 4 MiB` mitten im erweiterten Treffer abgeschnitten — das bereits erkannte Literal verlässt `StreamMasker::push` vollständig unmaskiert.
  - `docs/oberflaechen/masken.md:94` dokumentiert ausdrücklich nur die Grenze für *unbeschränkt lange Regex-Treffer*, nicht das Klartext-Ausgeben eines vollständig im Puffer liegenden Literals infolge von `widen`. Keine bewusste Grenze.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Beim erzwungenen Schnitt (`cut == 0` bei erschöpftem `MAX_EXTRA_PENDING`) darf ein Bereich, der von einem erkannten `hit` überdeckt wird (`hit.start < cut && hit.end > cut`), niemals als Klartext an `render_bytes` fallen: mindestens das vor `cut` liegende Segment im Maskierungszustand halten (z. B. durch gekapptes/fortlaufendes Maskieren des überlangen Wort-Treffers unter Beibehaltung der Wort-Maskierung für den Fortsetzungs-Tail im nächsten Chunk). Normale Wörter, Kodierungen, Rückführung und `STREAM_IDLE_RELEASE` bleiben unverändert.

---

### R2-3-003 · Direct-TCP verwendet nach Abbruch eines Bildsatzes denselben Schreiber weiter

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P1.3, P4.2, P4.3, P5.3
- **Geprüfte Code-Belege:**
  - `screen/core/host_visibility.rs:64-70` → `screen/core/host_pipeline_actor_changes.rs:93-99` (`set_visible_rects`, ebenso `set_mode` Z. 86, `rebind_reference` Z. 113, `request_keyframe(Reset)` Z. 264, `watch_route` Z. 49) → `screen/core/host_pipeline_actor.rs:190-192` → `screen/core/host_work_control.rs:39-57` (`interrupt` erhöht `epoch` und weckt `cancelled`).
  - `screen/core/host_pipeline_video.rs:158-202` (`Pipeline::send_message`): `tokio::select! { biased; _ = work.cancelled(work_epoch) => ..., result = writing => result }` (Zeilen 165–170) droppt das `writing`-Future mitten im Sendevorgang. Im `match written` greift Zeile 181 (`_ if !work.current(work_epoch)`) **vor** dem `Err(failure)`-Zweig (Zeilen 185–201) und überspringt `self.work.video().record_ended(...)` (Zeile 191). Stattdessen wird nur `self.reset_stream()` aufgerufen.
  - `screen/core/host_pipeline.rs:362-371` (`reset_stream`) ruft `gop.reset()` auf; in `screen/core/video_sink.rs:59-63` ist `PictureSink::reset` für `PictureSink::Messages` ein vollständiger No-Op.
  - `screen/core/video_route.rs:121-143, 161-163` und `screen/os/shared/video_tcp_carrier.rs:76-89, 153-167`: `VideoRoute` behält denselben `Arc<TcpRecordSender>` mit `Mutex<TcpRecordWriter>`.
  - `screen/os/shared/video_tcp_records.rs:254-270, 284-333`: `TcpRecordWriter::write_all` hält `(index, offset)` ausschließlich lokal auf dem Stack des Futures. Nach dem ersten `self.push(...)` stehen das 4-Byte-Längenfeld und erste Nutzbytes bereits im TLS-Stream (`conn.writer()`) bzw. TCP-Socket; beim Abbruch an `self.write.writable().await` gehen `index`/`offset` verloren. Der nächste `send`-Aufruf schreibt ein neues `u32`-Längenfeld mitten in den unvollständigen Vorgänger-Record, worauf `TcpRecordReader::recv` (Zeilen 155–178) korrupte Nutzdaten und falsche Längenköpfe liest.
- **Erreichbarkeit & Guards:** Direkt im regulären Betrieb unter `Delivery::Reliable` ("TCP") erreichbar, sobald während TCP-Rückstau ein Sicht-, Quellen-, Modus-, Routen- oder Keyframe-Reset-Interrupt eintrifft.
- **P1-Prüfung & Fix-Hinweis:** P1-konform (keine Änderung am TLS-Handshake oder Record-Drahtformat für Bestandsclients bis v0.5.231). In `TcpRecordWriter` einen Zustand „Record begonnen / abgebrochen“ (z. B. `in_progress: bool` / `poisoned: bool`) verfolgen: wird ein `send`-Future gedroppt, nachdem mindestens 1 Byte an `conn.writer()` übergeben wurde, markiert der Drop-Guard den Schreiber als defekt, trennt die Verbindung und veranlasst `VideoRoute::record_ended(...)`, sodass der bestehende Rückfall auf QUIC-Bildströme greift. Ein Abbruch vor dem ersten geschriebenen Byte (z. B. noch beim Warten auf den Mutex) erhält die Verbindung.

---

### R2-3-004 · Abbruch eines erhöht gestarteten Prozesses wartet auf blockierte Standardeingabe

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P4.2, P4.3
- **Geprüfte Code-Belege:**
  - `elevate/os/shared/child.rs:20-37, 60-62, 87-93`: `ElevatedInput` ist `Clone` für gleichzeitigen Zugriff von Eingabe- und Abbruchthreads; `ElevatedChild::drop` ruft `self.input.cancel()` auf.
  - `elevate/os/shared/direct.rs:31-58`: `DirectInput::stdin` sperrt `self.stdin.lock()` über das potenziell endlos blockierende `stdin.write_all(bytes)` (Zeilen 33–41). `DirectInput::cancel` sperrt in Zeile 53 **zuerst** denselben `self.stdin.lock()`, bevor es in Zeile 56 `self.tree.terminate()` erreicht.
  - `elevate/os/shared/framed.rs:38-61`: `FramedInput::send` sperrt `self.writer.lock()` über `wire::send_to_helper`; `FramedInput::cancel` ruft in Zeile 58 `self.send(&ToHelper::Cancel)` **vor** `(self.abort)()` (Zeile 59) auf.
  - `elevate/os/shared/helper.rs:43-58, 79-95`: `feed` liest im einzigen Eingabe-Thread sequenziell `wire::read_to_helper` und ruft synchron `input.stdin(&bytes)` auf; blockiert `input.stdin`, wird `ToHelper::Cancel` oder EOF nicht mehr gelesen. Selbst wenn `exec` bei abgebrochenem Ausgabekanal `child.input().cancel()` (Zeile 71) ruft, blockiert dies erneut an `DirectInput::cancel`'s `stdin.lock()`.
  - `elevate/os/linux_os/tree.rs:53-79`: `Tree::terminate` wirkt erst nach Aufruf.
- **Erreichbarkeit & Guards:** Realer, deterministischer Deadlock sobald ein erhöht gestarteter Prozess (z. B. über `se exec` / `se shell` / Ghost-Umgebung) seine Standardeingabe nicht liest, die OS-Pipe voll läuft und gleichzeitig ein Abbruch oder Drop des `ElevatedChild` eintritt.
- **P1-Prüfung & Fix-Hinweis:** P1-konform (unverändertes Helper-Rahmenformat). In `DirectInput::cancel` zuerst `self.tree.terminate()` ausführen (damit das Kind endet und der blockierte Pipe-Write mit `BrokenPipe` zurückkehrt) und `stdin` nur nicht-blockierend (`try_lock`) oder nach dem Beenden schließen; analog in `FramedInput::cancel` `abort()` und ein nicht-blockierendes Abbruchsignal unabhängig vom `writer`-Mutex ermöglichen; im Helper das Lesen von Kontrollframes von einem begrenzten blockierenden `stdin`-Schreibthread entkoppeln.

---

### R2-3-005 · Windows trennt den Login-Freigabekanal vor gesichertem Empfang der Antwort

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P1.3, P4.2, P5.2
- **Geprüfte Code-Belege:**
  - `login/os/windows/self_platform.rs:373-405` (`serve_grants`): ruft `self_channel::serve(&mut framed, &caller)` (Zeile 395) und unmittelbar danach `DisconnectNamedPipe(pipe.raw())` (Zeile 403) auf.
  - `login/os/shared/self_channel.rs:171-193`: `serve` führt die Zustandsänderung in `handle` (Zeilen 96–142: `Ledger`, `Policy`, `Network`) aus und schreibt danach die Antwort mit `wire::send`. `call` sendet den Request und ruft danach separat `wire::receive(&mut stream)` auf.
  - `login/core/wire.rs:81-94, 135-140`: `write_frame` schreibt Header und Nutzdaten und ruft `writer.flush()` auf.
  - `login/os/windows/pipe.rs:75-96, 105-120`: `create_with` erstellt eine `PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT`-Pipe mit 64 KiB Ausgabepuffer; `ClientStream::flush` (Zeilen 93–95) ist absichtlich ein leeres `Ok(())`.
- **Primärquellen- und Auslöse-Verifikation:**
  - Laut Microsoft Learn (`DisconnectNamedPipe`, Remarks) gilt verbindlich: *„Any unread data in the pipe is discarded.“*
  - Da `WriteFile` in den 64-KiB-Kernelpuffer sofort zurückkehrt und `flush()` ein No-Op ist, verwirft `DisconnectNamedPipe` die komplette Antwort, sobald der Client-Thread zwischen `wire::send` und vollständigem `wire::receive` kurz vom Scheduler verdrängt wird. Der Broker hat `Policy`/`Ledger`/`Network` bereits dauerhaft geändert, der Client erhält jedoch `ERROR_BROKEN_PIPE` → `UnexpectedEof`.
- **P1-Prüfung & Fix-Hinweis:** P1-konform (keine Protokolländerung, volle Kompatibilität mit Bestandsclients bis v0.5.231). Nach `self_channel::serve` vor `DisconnectNamedPipe` begrenzt (z. B. 1–2 s) und `stop`-abfragend über non-blocking `Read`/`PeekNamedPipe` auf das Schließen der Client-Seite (`ERROR_BROKEN_PIPE`) warten; Bestandsclients schließen ihr Handle unmittelbar nach `wire::receive` beim Rücksprung aus `call`. Kein blockierendes `FlushFileBuffers` verwenden.

---

### R2-3-006 · GNOME-Desktopfreigabe verliert bei fehlgeschlagenem Start die Abschaltaufsicht

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P3.3, P4.4, P5.2
- **Geprüfte Code-Belege:**
  - `rdp/os/linux_os/gnome.rs:346-352`: `issue_credential` ruft `session::switch_on()?` auf.
  - `rdp/os/linux_os/gnome_session.rs:177-221` (`switch_on`): nach erfolgreichem `grdctl rdp enable` (Zeile 182) können `grdctl status` (Zeile 185), Port-Parsing (Zeilen 186–189), `wait_listener` (Zeile 190) oder `spawn_watcher` (Zeile 214) scheitern. In beiden Fehlerzweigen (Zeilen 196–197 und Zeilen 216–217) wird das Ergebnis von `grdctl_run(&grdctl, &["rdp", "disable"], None)` per `let _ =` verworfen und anschließend bedingungslos `remove_session_marker()` aufgerufen; `SESSION` bleibt `None`, es läuft kein `gnome-session-watch`-Thread.
  - `rdp/os/linux_os/gnome_session.rs:149-172` (`release_orphan`, nur bei `gnome::probe` in `gnome.rs:22` aufgerufen): verwirft in Zeile 167 ebenfalls `let _ = grdctl_run(grdctl, &["rdp", "disable"], None)` und entfernt den Marker in Zeile 170 trotz fehlgeschlagenem `disable`.
  - Vergleich: `release_locked` (Zeilen 256–266) prüft `is_err()` korrekt und hält die Sitzung für den nächsten Wächter-Tick offen.
- **Erreichbarkeit & Abgrenzung zu E29 / `docs/TODO.md`:**
  - `docs/ARCHITEKTUR.md:35` und `docs/TODO.md:63` legen per Nutzerentscheidung E29 verbindlich fest, dass die von `se` verwaltete GNOME-Freigabe (die auf allen Netzwerkschnittstellen lauscht) nur während einer aktiven Remote-Desktop-Sitzung eingeschaltet sein darf. Scheitert `grdctl status` oder `wait_listener` und im selben Störungsfenster auch `grdctl rdp disable`, bleibt die Freigabe dauerhaft ohne Wächter und ohne Marker offen. Keine bewusste Grenze.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Bei fehlgeschlagenem `disable` in `switch_on` oder `release_orphan` den Session-Marker belassen (bzw. einen ausstehenden Bereinigungszustand vermerken), Start- und Abschaltfehler gemeinsam melden und das Abschalten periodisch nachholen, bis `disable` erfolgreich ist oder eine neue berechtigte Sitzung übernimmt.

---

### R2-3-007 · Beim erneuten Projekt-Merge ersetzt der sichtbare Dateistand die fehlende Verzeichnisbestätigung

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P1.1, P4.1, P4.4
- **Geprüfte Code-Belege:**
  - `project/os/shared/agent_apply.rs:125-136, 171-201` (`publish`): schreibt vor Rename/Delete `Receipt { ..., done: false }` (Zeilen 125–134), führt Rename/Delete aus (Zeile 182 bzw. 195), ruft erst danach `platform::flush_parent(&parent)?` (Zeile 197; `project/os/linux_os.rs:33-35` `sync_all`, `project/os/windows.rs:53-55` `confirm_publication_namespace`) sowie `unchanged(live, &w.path, &w.after)?` (Zeile 198) auf und schreibt erst in Zeilen 199–200 `done: true`.
  - `project/os/shared/agent_apply.rs:32-63` (`completed`): Zeile 54 gibt bei `if receipt.done || receipt.after.as_ref() == current` sofort `Ok(true)` zurück — auch wenn `receipt.done == false` ist.
  - `project/os/shared/agent_plan.rs:211-220, 279, 354-394` (`View::reconcile`): Zeile 217 prüft `if apply::completed(self, path, m, l)? || m == l { "already_applied" }`; für `"already_applied"` wird kein `Write` erzeugt (Zeile 279), `flush_parent` wird nicht nachgeholt und Zeile 388 schreibt `merged`.
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Der Code-Defekt ist real und verletzt den P4.1-Vertrag, nach dem ein fehlgeschlagener Teilschritt (`flush_parent`) beim Wiederanlauf nachgeholt statt als abgeschlossen verbucht werden muss.
  - Die Einstufung als `K1` ist jedoch etwas zu hoch: Der Pfad tritt nur ein, wenn Rename/Delete erfolgreich waren, danach `flush_parent` (bzw. das Schreiben von `done = true`) mit E/A-Fehler abbricht **und** ein erneuter Merge aufgerufen wird. Die Dateiinhalte bzw. Löschungen liegen dabei im OS-Cache bereits sichtbar am Ziel; ein Datenverlust droht erst bei einem zusätzlichen Absturz/Stromausfall vor dem regulären OS-Writeback. Als realer Durability-Recovery-Fehler ohne unmittelbaren Datenverlust im Normalbetrieb ist **`K2`** angemessen.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `completed` in einen dreiwertigen Zustand (`Pending`, `NeedsConfirmation`, `Done`) überführen und **vor** der Abkürzung `|| m == l` auswerten: bei `done == false && receipt.after == current` in der Vorschau (`publish == false`) schreibfrei bleiben, im publizierenden Lauf Zielzustand prüfen, `flush_parent` nachholen und `done = true` dauerhaft schreiben, bevor `merged` gesetzt wird. Bestehende Journal-Dateien im bisherigen JSON-Schema bleiben ohne Migration lesbar.

---

### R2-3-008 · Teilweise verworfene Ghost- und Kopiersichten lassen sich nicht weiter bereinigen

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P4.2, P4.4, P5.2
- **Geprüfte Code-Belege:**
  - `project/os/shared/agent_dispose.rs:81-118`: `dispose` benennt in Zeile 98 `ghost.json` bzw. `index.json` in `discarded.json` um, bevor `delta`, `work` und `base` bereinigt und entfernt werden (Zeilen 100–117).
  - `project/os/shared/agent_dispose.rs:11-34` (`discard`): sucht in Zeile 17 ausschließlich `home.join("ghost.json")`; fehlt diese, ruft Zeile 19 `View::resume(record, id)?.discard()` auf.
  - `project/os/shared/agent.rs:327-350` (`View::resume`) und `387-410` (`list`): suchen ausschließlich `ghost.json` und `index.json`.
  - Gegenprobe über das gesamte Modul `project/`: `discarded.json` wird außerhalb von `agent_dispose.rs:98,117` nirgends gelesen oder aufgeräumt.
- **Erreichbarkeit & Auswirkung:**
  - Hochrelevant und leicht auslösbar, insbesondere unter Windows: Hält ein Prozess (Editor, Build-Tool, Virenscanner) beim `view_discard` noch eine Datei in `work/` oder `delta/` offen, schlägt `clear()`/`remove_dir()` nach Zeile 98 fehl. Die Sicht verschwindet sofort aus `list()`, ein wiederholtes `discard` nach Freigabe der Datei scheitert mit `NotFound`, und die privaten Kopien/`delta`/`base`-Daten (sowie bei der letzten Ghost-Sicht `ghost-bases/<project-id>` in Zeilen 51–57) verbleiben dauerhaft unbereinigbar auf der Platte.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `discard` so erweitern, dass eine verbliebene `discarded.json` unter Projektsperre und Lease als reiner Bereinigungsauftrag (niemals für `resume`) gelesen wird, Projekt-/Generations-/Work-Bindung prüft, bereits entfernte Teilbäume (`delta`, `work`, `base`) idempotent überspringt und anschließend die `ghost-bases`-Bereinigung abschließt.

---

### R2-3-009 · Partner-Koordinator löscht Laufantworten vor ihrer dauerhaften Übernahme

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P1.1, P4.1, P4.4, P5.2
- **Geprüfte Code-Belege:**
  - `partner/os/shared/run_requests.rs:147-193`: `record_outcome` schreibt Ergebnisdateien atomar unter `results/`. `take_outcomes` (Zeilen 165–193) liest alle Dateien in einen `Vec<RequestOutcome>` und löscht in Zeile 188 **jede** Datei unmittelbar — sowohl vor der Rückgabe des Vektors als auch im `Err(error)`-Zweig nach einem (ggf. temporären) Lesefehler.
  - `partner/os/shared/coordinator.rs:210-220`: `Coordinator::tick` ruft `run_requests::take_outcomes(...)` auf und persistiert erst danach pro Ergebnis per `Links::load(&outcome.job_id)?` und `links.save(&outcome.job_id)?`; jeder Fehler beendet die Schleife über `?` und verwirft alle noch nicht verarbeiteten Elemente des bereits geleerten Vektors.
  - `partner/os/shared/coordinator.rs:290-308`: Nach 300 000 ms (5 Minuten) ersetzt der Waisenschutz die noch in `r.waiting` stehenden Request-IDs durch `ok: false` mit `"Laufantwort fehlt – vor erneutem Auftrag Stand prüfen"`.
  - Gegenprobe `partner/os/shared/outbox.rs:178-188`: `settle` zeigt das korrekte crash-konsistente Muster (erst `write_private_atomic`, erst danach `remove_file`).
- **Erreichbarkeit & Auswirkung:** Realer Crash- und E/A-Fehler-Verlust von Partner-Laufantworten (`ENOSPC`, vorübergehende Dateisperre, Prozessabbruch zwischen `take_outcomes` und `links.save`).
- **P1-Prüfung & Fix-Hinweis:** P1-konform (Dateiformat und Pfadschema unter `results/` bleiben unverändert). Ergebnisdateien einzeln auflisten/lesen (`peek_outcomes`), jede Datei erst nach erfolgreichem `links.save` oder geprüfter Duplikaterkennung per `ack_outcome` löschen und temporäre Lesefehler wiederholen statt die Datei im Fehlerzweig zu löschen.

---

### R2-3-010 · Der Maskenspeicher kann einen Stand schreiben, den er selbst nicht mehr lesen darf

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P1.1, P3.5, P4.1, P5.3
- **Geprüfte Code-Belege:**
  - `masks/os/shared/store_admin.rs:62-85, 172-186` (`MaskStore::change`) und `masks/os/shared/store.rs:302-312` (`allocate`) führen alle Änderungen zu `MaskStore::save`.
  - `masks/core/admin.rs:46-100`: `add_entries` und `add_scope` (sowie `admin_rules::add_scope_pattern`) begrenzen weder Eintrags- noch Regelanzahl.
  - `masks/core/doc.rs:28-30, 153-167, 253-273`: definiert `MAX_SEALED_BYTES = 256 * 1024 * 1024` (256 MiB) und `MAX_STATE_BYTES = 4 * 1024 * 1024` (4 MiB).
  - `masks/os/shared/store.rs:204-240` (`save`): schreibt `sealed` und `state` über `write_private_atomic` **ohne** Prüfung gegen `MAX_SEALED_BYTES` bzw. `MAX_STATE_BYTES`.
  - `masks/os/shared/store.rs:166-199` (`load`), `247-252` (`read_state`), `344-367` (`lockdown_state_in`), `370-392` (`read_bounded`) sowie `masks/os/shared/guard.rs:43-46, 61-62`: lehnen Dateien oberhalb dieser Grenzen hart ab (`"Datei größer als erlaubt"`).
- **Erreichbarkeit & Auswirkung:**
  - Da `Actor::Agent` über MCP `masks` (`add`, `add_path`) stärkende Regeln/Einträge ohne Nutzerbestätigung hinzufügen darf (und `allocate` bei festen Platzhaltern `lists.sealed` wachsen lässt), kann `save` erfolgreich eine `state.json` > 4 MiB oder `lists.sealed` > 256 MiB schreiben. Danach liefert `lockdown_state()` dauerhaft `Unknown` (Vollsperre), `MaskStore::guard()` bricht ab, und ab > 256 MiB `lists.sealed` schlägt selbst `load()` für `VerifiedUser` fehl, sodass nur noch `MaskStore::reset` (Totalverlust aller Listen) verbleibt.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. In `MaskStore::save` vor jeder Änderung an Side-Records (`MARKER`, `LOCKDOWN`, `GENERATION`) und Dateien prüfen, dass `sealed.len() as u64 <= MAX_SEALED_BYTES` und `state.len() as u64 <= MAX_STATE_BYTES` gilt; bei Überschreitung sauber ablehnen ohne Geheimniswerte im Fehlertext. Hinweis zu Astras Recovery-Vorschlag: Ein etwaiger Wiederherstellungspfad für bereits übergroße Bestände darf ausschließlich für `VerifiedUser` und erst nach Schlüssel-/AEAD-Verifikation greifen, damit die DoS-Schutzgrenze für unauthentifizierte Dateien nicht aufgeweicht wird.

---

### R2-3-011 · Der Textindex meldet ein vorzeitiges Dateiende als vollständigen Scan

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P4.4, P5.2, P5.3
- **Geprüfte Code-Belege:**
  - `textview/os/shared/file_source.rs:18-31, 34-46`: `FileSource::open` speichert `len = meta.len()`; `read_at` liefert `Ok(0)` ab `offset >= self.len`, und bei verkürzter Datei liefert der Plattformleser vorzeitig `Ok(0)`.
  - `textview/core/source.rs:67-82`: `read_full_at` bricht bei `Ok(0)` ab und gibt `Ok(filled)` zurück.
  - `textview/core/line_scan.rs:88-107, 151-155`: `walk_lines` setzt `let last = n < chunk_size;` und beendet bei jedem kurzen Block mit `Ok(WalkEnd::Finished)`.
  - `textview/core/document.rs:147-160, 202-238, 350-367`: `TextDocument::build_index` veröffentlicht in Zeile 236 `builder.publish(self.len, true)` — also die alte Öffnungslänge und `complete = true` unabhängig von den tatsächlich gelesenen Bytes; Zeile 208 (`if self.line_count().is_some()`) verhindert jeden Neuaufbau.
  - `textview/os/shared/vfs_source.rs:98-124`: `read_at` kürzt und cacht bei `< BLOCK` einen vorzeitig kurzen Block unter `self.block` (`block.truncate(n)`); bei `buf.len() >= BLOCK` (wie `INDEX_CHUNK = 1 MiB`) liest `read_raw` zudem ohne Begrenzung auf `self.len - offset`.
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Technisch real bei einer während des Indexaufbaus gekürzten/rotierten Datei oder einem Remote-Stream mit vorzeitigem EOF.
  - Abstufung auf **`K2`**: Es handelt sich um eine rein schreibgeschützte Darstellungsfunktion ohne Datenverlust, Sicherheitswirkung oder Absturz; im regulären Fall unveränderter Dateien tritt das Problem nicht auf.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `walk_lines` die tatsächlich gelesene Endposition zurückgeben lassen und den Leseumfang auf `self.len - chunk_start` begrenzen; weicht die erreichte Endposition vorzeitig von `self.len` ab, einen Änderungs-/Unvollständigkeitsfehler melden, betroffene `VfsSource`-Cacheblöcke verwerfen und `complete` auf `false` belassen. Reguläre Dateien (inkl. 0-Byte-Datei, BOM, geteilter CRLF) behalten identische Zeilenzählung.

---

### R2-3-012 · VFS-Textquelle verwendet nach einem Teilfehler einen veralteten Streamoffset

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P4.4, P5.2, P5.3
- **Geprüfte Code-Belege:**
  - `textview/os/shared/vfs_source.rs:50-80` (`VfsSource::read_raw`): hält im sequenziellen Pfad (`!self.ranged` oder `open_read_range` liefert `Ok(None)`) `Option<(u64, ReadStream)>` unter `self.stream`.
  - Zeilen 69–79: Sowohl `io::copy(&mut reader.by_ref().take(skip), &mut io::sink())?` (Zeile 71) als auch `read_fully(reader, buf)?` (Zeile 77; Zeilen 127–138) können nach teilweise gelesenen Bytes mit `Err(...)` über `?` abbrechen. `*pos` wird erst nach dem `?` erhöht (Zeile 72 bzw. 78), sodass der vorgerückte `reader` mit dem veralteten `*pos` im Mutex verbleibt.
  - Zeilen 62–65 & 105–113: Ein Folgezugriff auf denselben oder einen späteren Offset hält `*pos <= offset` für gültig, liest verschobene Bytes aus dem desynchronisierten Stream und legt sie in `read_at` (Zeile 112) sogar im 256-KiB-Blockcache unter dem falschen Offset ab.
- **Erreichbarkeit & Auswirkung:** Real erreichbar bei jedem nicht-ranged `vfs::Backend` (oder `open_read_range == None`), dessen Stream nach gelieferten Bytes einen transienten Lesefehler (z. B. `TimedOut`) meldet und danach weiterlesbar ist — führt zu stiller, gecachter Byte-Verschiebung in der Textansicht.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Den Eintrag mittels `guard.take()` vor dem Überspringen/Lesen aus `self.stream` entnehmen und nur nach fehlerfreiem Abschluss mit aktualisiertem `pos` wieder einsetzen; bei Fehler bleibt der Slot `None` und der nächste Aufruf öffnet den Stream sauber neu über `open_stream(offset)`.

---

### R2-3-013 · Zwei gleichnamige Syntaxinstallationen können einander überschreiben

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P4.1, P4.2
- **Geprüfte Code-Belege:**
  - `textview/core/packs.rs:182-222` (`LanguageStore::add`): prüft `self.pack_path(&name).is_some()` (Zeile 191) vor dem Parsen ohne Dateisperre; bei fehlgeschlagenem `check_links` (Zeilen 213–216) wird `let _ = self.remove(&name)` ohne Identitätsprüfung auf die eigene Installation aufgerufen.
  - `textview/core/pack_cache.rs:124-131, 135-162, 165-173`: `install_file` und `install_folder` rufen `rename_new` auf, das `target.symlink_metadata().is_ok()` und `fs::rename(stage, target)` als zwei getrennte Operationen ausführt. Unter POSIX und Windows ersetzt `std::fs::rename` eine zwischenzeitlich entstandene Zieldatei; zudem kollidieren gleichzeitige Datei- (`name.sublime-syntax`) und Ordnerinstallationen (`name/`) nicht einmal am selben Zielpfad.
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Technisch real und ein Verstoß gegen P4.1 (atomares No-Replace-Rename), da `docs/oberflaechen/textansicht.md:31` prozessübergreifende Änderungen am Sprachenordner vorsieht.
  - Abstufung auf **`K2`**: Erfordert parallele Installation zweier verschiedener gültiger Syntaxpakete exakt desselben Namens im Mikrosekunden-Rennfenster zwischen zwei Prozessen; keine Auswirkung auf Nutzerdateien, Sync oder Sicherheit.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Sprachordner-Lock für `add`/`remove` einführen, Einzeldateien über atomares No-Replace (z. B. `local_access`-NoReplace-Rename) publizieren und bei `check_links`-Fehler nur den eigenen bestätigten Eintrag (bzw. `check_links` bereits vor der Veröffentlichung auf dem geplanten Satz!) zurücknehmen/prüfen.

---

### R2-3-014 · Der Byte-Import kann ein beim nächsten Laden unlesbares Syntaxpaket bestätigen

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P3.5, P5.2, P5.3
- **Geprüfte Code-Belege:**
  - `textview/core/pack_files.rs:16, 96-105, 128-142`: `MAX_SYNTAX_BYTES = 16 * 1024 * 1024`. `read_capped` lehnt Dateien > 16 MiB über `fs::metadata(path)?.len()` ab (liest danach jedoch unbegrenzt mit `fs::read(path)`). `gather(PackSource::Bytes { file_name, bytes })` prüft `bytes.len()` überhaupt nicht gegen `MAX_SYNTAX_BYTES`.
  - `textview/core/packs.rs:182-222, 311-327, 335-367, 388-407`: `add` parst die übergroßen Bytes erfolgreich und installiert die Datei. Beim anschließenden `self.loaded_definitions()` ruft `added_packs()` `read_capped(&path)` auf, verschluckt den Fehler via `.unwrap_or_default()` (Zeile 320) und erzeugt `files: Vec::new()`. `loaded_definitions()` überspringt das Paket; `check_links(&set, &definitions)` sucht in `set.find_unlinked_contexts()` (wo das Paket gar nicht enthalten ist) und liefert fälschlich `Ok(())`; `self.list()` findet das Paket dennoch (mit `languages: []` und `problems: ["keine lesbare .sublime-syntax-Datei"]`), sodass `add()` `Ok(LanguagePack)` zurückgibt!
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Technisch 100 % real über die öffentliche Engine-API `LanguageStore::add(PackSource::Bytes { ... })` (laut `docs/oberflaechen/textansicht.md:27` ein regulärer Eingang).
  - Abstufung auf **`K2`**: Tritt nur bei einer einzelnen `.sublime-syntax`-Datei über 16 MiB auf (laut Kommentar in `pack_files.rs:15` sind reale Dateien < 300 KiB; laut `docs/oberflaechen/textansicht.md:69` nennt der Android-Picker selbst 16 MiB — [Annahme: Android-Caller nicht gelesen, da außerhalb des erlaubten Lesebereichs; Engine-API selbst ist ungeschützt]). Kein Datenverlust und kein Absturz, sondern inkonsistente Eingangsvalidierung und irreführendes `Ok(...)`.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `bytes.len() as u64 > MAX_SYNTAX_BYTES` bereits in `gather(PackSource::Bytes)` abweisen, `read_capped` über `File::open` + `.take(MAX_SYNTAX_BYTES + 1)` real begrenzen und `add` nach der Installation verifizieren lassen, dass das neu hinzugefügte Paket keine Ladeprobleme meldet.

---

### R2-3-015 · KRdp behandelt einen nicht gespeicherten Empfänger beim Rechteentzug wie einen unbekannten Empfänger

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P3.3, P4.1, P5.2
- **Geprüfte Code-Belege:**
  - `rdp/os/linux_os/krdp_login.rs:141-158`: `read_recipients` wandelt sowohl fehlende Datei als auch Lese- oder JSON-Formatfehler über `.ok().and_then(...).unwrap_or_default()` still in `Vec::new()` um. `write_recipients` schreibt ungeschützt nach `json.tmp` + `rename`, protokolliert Fehler nur per `eprintln!` und gibt `()` zurück.
  - `rdp/os/linux_os/krdp_login.rs:192-216`: `provision` ruft in Zeile 211 `write_recipients(&recipients)` auf und liefert in Zeile 215 das KRdp-Kennwort auch dann aus, wenn die Empfänger-Zuordnung nicht gespeichert werden konnte.
  - `rdp/os/shared/host_login.rs:203-209` → `rdp/os/linux_os/host_login.rs:144-161` (`withdraw` und `coverage_ended`) → `rdp/os/linux_os/krdp_login.rs:222-254`: `coverage_ended` berechnet `recipient_ended = recipients.iter().any(|viewer| !steers(viewer))` auf Basis von `read_recipients()`. Bei fehlender/unlesbarer Empfängerdatei ist `recipient_ended == false`; solange ein weiteres Gerät steuern darf (`steering_remains == true`), kehrt Zeile 233–235 ohne Rotation zurück — entgegen `rdp/core/krdp_login.rs:57-81` und `docs/TODO.md:102,106`.
- **Erreichbarkeit & Auswirkung:** Realer Rechteentzugs-Defekt (P3.3): Einem widerrufenen Gerät verbleibt das gültige `se-krdp`-Kennwort, solange ein weiteres Gerät Steuerrecht behält, wenn das Speichern oder spätere Lesen von `rdp-krdp-recipients.json` fehlschlug.
- **P1-Prüfung & Fix-Hinweis:** P1-konform (keine KWallet-Abfrage, unveränderte KRdp-Loopback-Regel). `write_recipients` über `support_dirs::write_private_atomic` mit `Result<(), String>` absichern und `provision` bei Persistenzfehler abbrechen (kein Kennwort ohne bestätigte Empfänger-Zuordnung ausgeben); `read_recipients` muss `NotFound` von Lese-/Formatfehlern unterscheiden und bei unklarer/unlesbarer Liste im Widerrufspfad sicherheitshalber rotieren (`recipient_ended = true`).

---

### R2-3-016 · Ausgebliebene Android-Startantworten belegen die Bridge-Warteschlange dauerhaft

- **Astra-Grad:** K1 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K1** · **Parameter:** P4.2, P4.3, P4.4
- **Geprüfte Code-Belege:**
  - `apps/os/android/bridge.rs:22-24, 92-101, 216-268`: `MAX_PENDING = 64`. `dispatch` prüft `state.launches.len() + state.consent_requests.len() >= MAX_PENDING` (Zeile 232) und lehnt danach mit `android_local_launch_queue_budget_exceeded` ab. Nach `reply.wait()` (und ggf. Verlängerung bis `admission::claimed_until`) entfernt `dispatch` den Eintrag bei `TimedOut` bewusst **nicht** (Kommentar Zeile 253–254).
  - `apps/os/android/bridge.rs:269-319` (`finish_launch`) und `365-373` (`end_local_consent`): Ausschließlich `finish_launch` entfernt einen Eintrag aus `state.launches`; `end_local_consent` entfernt nur `state.consent_requests`. Im Gegensatz zu `catalog` (Zeilen 159–163) und `icon` (Zeilen 402–406) existiert für `launches` keinerlei Verfall, Eviction oder Cleanup.
  - `apps/os/android/bridge_admission.rs:22-43, 69-107` und `apps/os/host_lifecycle.rs:128-176`: `AdmissionHold::drop` entfernt nur aus `admissions`, nicht aus `state.launches`; `note_dispatch_result` benötigt lediglich Korrelation über `request` und `dispatch_id`.
- **Erreichbarkeit & Auswirkung:** Bleiben im Lauf einer Android-App-Sitzung 64 Bridge-Antworten aus (z. B. verlorenes JNI-/Activity-Callback), ist die gesamte Android-App-Launch-Brücke dauerhaft bis zum App-Neustart blockiert.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Aktive, noch auf synchrone Antwort wartende Starts von einer separaten, zeit- und anzahlbegrenzten Zuordnungstabelle für verspätete Antworten trennen; nach Ablauf des `AdmissionHold`-Fensters den aktiven Slot sofort freigeben und verspätete Antworten über die begrenzte Korrelationsstruktur (mit TTL/FIFO-Verdrängung) an `note_dispatch_result` durchreichen.

---

### R2-3-017 · Ein fehlgeschlagener Threadstart lässt bereits gestartete Kinder ohne verlässliche Aufsicht zurück

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P4.2, P5.1, P5.2
- **Geprüfte Code-Belege:**
  - `elevate/os/shared/direct.rs:71-141, 151-175`: `command.spawn()` startet das Kind in Zeile 71. Anschließend ruft `pump` in Zeile 159 `std::thread::spawn` auf — bei einem OS-Threadstart-Fehler **panict** dies unabgefangen, während das Kind bereits läuft und nicht beendet/gereapt wird (`elevate/os/linux_os/tree.rs` hat keinen `Drop`). In Zeilen 102–139 wird `child` per `move` in die Waiter-Closure verschoben; scheitert `Builder::new().spawn`, ist `child` zerstört (unter Linux kein `wait()` → Zombie) und `input.cancel()` ruft `tree.terminate()` auf, das in `elevate/os/linux_os/tree.rs:64-70` erneut einen Thread für `SIGKILL` spawnen will und dessen Scheitern per `.ok()` ignoriert.
  - `apps/os/linux_os/launch.rs:108-128`: `Platform::dispatch` startet `command.spawn()`, ruft `window_correlation::record` auf (prüft in `window_correlation.rs:165` nur einmalig `child.try_wait()`), und verwirft dann mit `let _reaper = std::thread::Builder::new().name("app-launch-reaper".into()).spawn(move || { let _ = child.wait(); });` jeden Threadstart-Fehler still → garantierter Linux-Zombie nach App-Ende.
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Alle drei Code-Defekte (`std::thread::spawn`-Panic, verlorenes `Child` im `waiter`-Fehlerpfad, still verworfenes `let _reaper`) sind 100 % real und widersprechen P4.2, P5.1 und P5.2.
  - Abstufung auf **`K2`**: Die Auslösung erfordert eine OS-Thread-/PID-Kontingent-Erschöpfung (`EAGAIN`) exakt in dem kurzen Fenster unmittelbar nach einem noch erfolgreichen `command.spawn()`. Gegenüber regulär auslösbaren K1-Defekten (Deadlock, Stream-Korruption, Daten-/Antwortverlust, Sicherheits-Leak) ist dies ein seltener Ressourcen-Extremfall.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. `pump` auf `std::thread::Builder::new().spawn` mit `Result` umstellen; das `Child`-Handle erst nach erfolgreichem Waiter-Start (z. B. über einen Kanal an einen vorab bereitgestellten Reaper/Waiter) übergeben, sodass im Fehlerfall von `elevate` der Prozessbaum synchron beendet und gereapt werden kann und bei `apps/os/linux_os/launch.rs` ein vorhandener/vorab gestarteter Reaper-Thread das Abholen ohne neuen Threadstart garantiert.

---

### R2-3-018 · Rekonstruierte Bilddaten fehlen in der Speicherabrechnung der Paketmontage

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P3.5, P4.3
- **Geprüfte Code-Belege:**
  - `screen/core/video_assembly.rs:74-96, 176-179, 234-247, 320-343`: `Assembler::store` addiert ausschließlich empfangene Shards auf `picture.bytes` (Zeile 337). Erreicht `block.received >= block.data`, ruft Zeile 339 `fec::reconstruct(block.data, &mut block.shards)?` auf und setzt `block.done = true`.
  - `screen/core/fec.rs:130-177`: allokiert `missing.len()` neue Daten-Shards in `shards[0..k]` (Zeilen 169–175), belässt aber alle empfangenen Paritäts-Shards in `shards[k..k+m]`, obwohl `Picture::message()` (`video_assembly.rs:118`) nur `.take(block.data)` liest. `held_bytes()` summiert weiterhin nur `picture.bytes`.
  - `screen/core/video_packet.rs:31-46, 152-174`: bestätigt die zulässige Blockgeometrie (bis 100 Daten- und 20 Paritäts-Shards pro Block).
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Technisch 100 % real bei einem Mehrblock-Bild mit Paketverlust in Block A, während Block B noch unvollständig ist.
  - Abstufung auf **`K2`**: Es entsteht kein unbegrenztes Speicherwachstum, kein Absturz und kein Bildfehler. Da die Paritätsrate 20 % beträgt und `MAX_ASSEMBLING = 8`, `max_message` sowie `give_up_us` (≥ 50 ms) unverändert greifen, übersteigt die reale Belegung `byte_bound()` höchstens um ~20 % während des kurzen Montagefensters.
- **P1-Prüfung & Fix-Hinweis:** P1-konform (keine Drahtformatänderung). Nach erfolgreichem `fec::reconstruct` in `Assembler::store` sofort `block.shards.truncate(block.data)` ausführen und `picture.bytes` um `block.recovered * shard.len()` erhöhen bzw. um die freigegebenen Paritätsbytes vermindern (bei `received == data` bleibt die Summe danach exakt gleich den gehaltenen Nutz-Shards).

---

### R2-3-019 · Das MCP-Relay puffert Nachrichten beim automatischen Neustart ohne Speicherbudget

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P1.4, P3.5, P4.3
- **Geprüfte Code-Belege:**
  - `mcp_launcher/os/shared/relay.rs:39, 60-83`: `UPDATE_WAIT = 15 * 60` s; `channel()` in Zeile 70 ist ein unbegrenzter `std::sync::mpsc::channel`; `Relay::queue` ist eine unbegrenzte `VecDeque<Vec<u8>>`.
  - `mcp_launcher/os/shared/relay.rs:120-136` (`pump`): `reader.read_until(b'\n', &mut line)` hat keine maximale Zeilenlänge.
  - `mcp_launcher/os/shared/relay.rs:141-164, 256-310, 352-360`: `wait` und `enqueue` schieben während des Update-Wartens beliebig viele beliebig große Nachrichten in `self.queue`; `write_line` schreibt synchron.
  - Gegenprobe `mcp_launcher/core/relay.rs`: enthält ebenfalls keinerlei Längen- oder Bytebudget.
- **Erreichbarkeit & Begründung der Abstufung (`K1 → K2`):**
  - Technisch real und ein klares Fehlen der in P3.5/P4.3 geforderten Speicherbudgets.
  - Abstufung auf **`K2`**: Die Eingabe kommt lokal über `stdin` vom vertrauten Agent-Host (Claude Code, Codex oder lokale MCP-HTTP-Bridge), nicht aus dem Netz. Ein regulärer Host wartet im Normalbetrieb auf Antworten und flutet den Relay-Kanal während eines Updates nicht bis zum OOM; es handelt sich um eine fehlende Ressourcen-Härtung für extreme Nutzlasten/Rückstau.
- **P1-Prüfung & Fix-Hinweis:** **Kritischer P1-Hinweis:** Jede eingeführte Einzelzeilen-Obergrenze im Relay muss mindestens so groß sein wie das vom MCP-Server (`se mcp`) akzeptierte JSON-RPC-Limit, damit gültige große Werkzeugaufrufe (z. B. `write` großer Dateien) nicht regredieren. Rückstau durch begrenzte `sync_channel`-Kapazität und gemeinsames Bytebudget für Warteschlange/Eingabe bei getrenntem Fortschritt für Antworten, lokale `ping`-Antworten, `notifications/cancelled` und Ghost-Abbruch ist P1-konform.

---

### R2-3-020 · DXGI verliert beim Desktopwechsel den Besitzer des geöffneten Desktop-Handles

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P3.4, P4.2, P5.2
- **Geprüfte Code-Belege:**
  - `screen/os/windows/capture_prepared.rs:264, 330, 406`: aktiviert `.following_input_desktop()` (`capture_dxgi.rs:145-148`).
  - `screen/os/windows/dxgi_rebuild.rs:157` → `screen/os/windows/dxgi_prepared.rs:148-150` → `screen/os/windows/dxgi_desktop.rs:49-83`: `attach()` öffnet via `OpenInputDesktop` ein eigenes `HDESK`-Handle `input`, bindet bei Namenswechsel (`wanted != current`) den Thread mittels `SetThreadDesktop(input)` (Zeile 68) und ruft unmittelbar danach `let _ = unsafe { CloseDesktop(input) };` (Zeile 82) auf.
- **Primärquellen-Verifikation & Begründung der Abstufung (`K1 → K2`):**
  - Laut Microsoft Learn (`CloseDesktop`, Remarks) scheitert `CloseDesktop` zwingend, solange ein Thread des Prozesses diesen Desktop-Handle verwendet — also unmittelbar nach erfolgreichem `SetThreadDesktop(input)` immer. Der Kommentar in Zeilen 80–81 ist unzutreffend; das Ergebnis wird verworfen und das `HDESK`-Handle leakt dauerhaft.
  - Abstufung auf **`K2`**: Im unprivilegierten Nutzerprozess schlägt `OpenInputDesktop` für den Secure Desktop bereits in Zeilen 51–60 fehl und auf dem regulären Desktop `Default` bleibt `wanted == current`; der an einen festen Desktop gebundene Login-Helper nutzt `following_input_desktop()` nicht. Das Handle-Leak tritt daher nur bei tatsächlich erfolgreichem Win32-Desktop-Namenswechsel in einem berechtigten Prozess mit 1 Handle je Wechsel auf.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Das eigene `HDESK`-Handle thread-gebunden (z. B. in `thread_local!`-Guard mit `Drop`) behalten, erst nach erfolgreichem Wechsel auf einen neuen Desktop oder beim Thread-Ende schließen und geliehene Handles aus `GetThreadDesktop` niemals schließen.

---

### R2-3-021 · WASAPI und Media Foundation gleichen COM-Initialisierungen nicht aus

- **Astra-Grad:** K1 · **Neon-Urteil:** `ABGESTUFT` · **Finaler Grad:** **K2** · **Parameter:** P3.4, P4.2, P5.2
- **Geprüfte Code-Belege:**
  - `screen/os/windows/audio_wasapi.rs:110-116, 245-258, 379-392`: `com()` ruft `CoInitializeEx(None, COINIT_MULTITHREADED)` ohne gepaartes `CoUninitialize()` auf (weder im Fehlerpfad noch in `Drop` von `Capture` oder `Output`).
  - `screen/os/windows/mf_common.rs:126-131, 146-157`: `ensure_com()` ignoriert den Rückgabewert von `CoInitializeEx` über `let _ =` (Zeile 153), setzt den Thread-Local `READY` dennoch bedingungslos auf `true` (Zeile 154) und ruft bei Thread-Ende niemals `CoUninitialize()` auf.
  - Vergleich im selben Crate: `elevate/os/windows.rs:77-100` implementiert bereits einen RAII-`Com`-Guard mit `CoUninitialize` in `Drop`.
  - **Aufrufer-Gegenprobe (Korrektur an Astras Auslösepfad):**
    - `screen/os/shared/audio_helper.rs:56` ist der einzige Aufrufer von `Capture::open()`: ein dedizierter Kurzzeit-Helper-Prozess, der `Capture::open()` genau einmal aufruft und danach endet (kein Same-Thread-Retry).
    - `screen/os/shared/audio_viewer.rs:120-135` ist der einzige Aufrufer von `Output::open()`: jeder Start erzeugt einen neuen Einweg-Thread `screen-audio-output`, der `Output::open()` genau einmal aufruft und nach `IDLE_CLOSE` (2 s Stille) endet (ebenfalls kein Same-Thread-Retry).
- **Primärquellen-Verifikation & Begründung der Abstufung (`K1 → K2`):**
  - Laut Microsoft Learn (`CoInitializeEx`) muss jeder erfolgreiche Aufruf (`S_OK` und `S_FALSE`) mit `CoUninitialize()` ausgeglichen werden, während `RPC_E_CHANGED_MODE` keinen Referenzzähler erhöht und nicht abgebaut werden darf. Durch wiederholte `screen-audio-output`-Threads (nach jeder 2-s-Stillephase) wächst der MTA-Referenzzähler des Betrachter-Prozesses unausgeglichen, und in `mf_common::ensure_com` führt ein echter Initialisierungsfehler (ungleich `S_OK`, `S_FALSE`, `RPC_E_CHANGED_MODE`) zu einem dauerhaft falschen `READY = true`.
  - Abstufung auf **`K2`**: Astras behaupteter Same-Thread-Retry bei WASAPI existiert bei den realen Aufrufern nicht, und ein konkreter Audiogeräteausfall ist nicht belegt; es handelt sich um einen realen Win32-COM-Vertrags- und Fehlerbehandlungs-Mangel in `unsafe`.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Einen RAII-COM-Guard (`S_OK`/`S_FALSE` → `CoUninitialize` in `Drop` nach Freigabe aller COM-Schnittstellen auf demselben Thread; `RPC_E_CHANGED_MODE` → weiter nutzen ohne `CoUninitialize`; echte Fehler zurückgeben und `READY` nicht setzen) in beiden Modulen verwenden.

---

### R2-3-022 · Der globale Codec-Cache hält seine Sperre über Prozessstart und Antwortwartezeit

- **Astra-Grad:** K2 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K2** · **Parameter:** P4.2, P4.3
- **Geprüfte Code-Belege:**
  - `screen/os/shared/host_worker_backend.rs:244-267`: `encoders()` ruft `followed_offers`, `codec_trust()` ruft `followed_trust` (delegiert in `host_worker_session_queries.rs:325-330` an `followed_offers`).
  - `screen/os/shared/host_worker_session_queries.rs:46-48, 144-206, 288-318, 357-363`: `followed_offers` hält `OFFERS.lock()` (Zeile 308) während des gesamten Aufrufs `ask_in(program, &session, &SessionQuery::Encoders)` (Zeile 315) → `ask_with` startet einen Subprozess und wartet bis `QUERY_TIMEOUT` (5 s) auf die Antwort plus bis `EXIT_WAIT` (1 s) auf Prozessende.
- **Erreichbarkeit & Auswirkung:** Realer P4.2-Verstoß (langlaufende Subprozess-I/O unter globalem Mutex): Ein verzögerter Abfrageprozess blockiert bis zu ~6 s alle parallelen Aufrufer von `followed_offers`, `followed_trust` und das Schreiben des `warm_up`-Ergebnisses (Zeile 361), auch nach einem Sitzungswechsel. Kein Deadlock; Schweregrad **`K2`** passt exakt.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Unter kurzem Lock Cache-Treffer und In-Flight-Zustand je Generation prüfen, `ask_in` außerhalb der Sperre ausführen und das Ergebnis nur bei noch aktueller Generation eintragen.

---

### R2-3-023 · Linux-Effektivbenutzer wird im gemeinsamen Host-Adapter per FFI ermittelt

- **Astra-Grad:** K2 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K2** · **Parameter:** P2.2
- **Geprüfte Code-Belege:**
  - `screen/os/shared/host_worker_session_queries.rs:293-306`: `followed_offers` führt innerhalb von `os/shared/` unter `#[cfg(target_os = "linux")]` unmittelbar `unsafe { libc::geteuid() } == 0` aus.
  - `screen/os/linux_os/active_session_spawn.rs:98-110`: enthält bereits den Linux-Plattformadapter für `has_own_session` und `for_worker`.
- **Erreichbarkeit & Auswirkung:** Direkter Verstoß gegen P2.2 (`review-parameter.md:46`) und `AGENTS.md` („`os/shared` must stay free of direct Windows/Unix imports, shell/process FFI, ...“). Schweregrad **`K2`** nach P8 („Verletzung der Architektur-/Plattformgrenzen“) bestätigt.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Typisierte Abfrage (z. B. `session_target::worker_session_state()`) im Linux-Adapter und im Nicht-Linux-Stub kapseln, ohne das Laufzeitverhalten zu ändern (Root ohne eigene/verfolgte Sitzung bietet weiter nur Kacheln an).

---

### R2-3-024 · Hostprozess-Client überschreitet die Kohäsionsgrenze

- **Astra-Grad:** K3 · **Neon-Urteil:** `BESTÄTIGT` · **Finaler Grad:** **K3** · **Parameter:** P2.3
- **Geprüfte Code-Belege:**
  - `screen/os/shared/host_worker_client.rs:1-530`: umfasst exakt 530 Zeilen (überschreitet das 500-Zeilen-Limit aus P2.3 und `AGENTS.md`).
  - Zeilen 108–167 (`SpawnJob`, `SPAWNER`, `start_spawner`, `spawn`, `wait_for`) bündeln die globale Prozessstart-Infrastruktur mit `WorkerLink` (Zeilen 242–475: Sitzungsbindung, IPC, Fehlerbehandlung, `Drop`).
- **Auswirkung & Bewertung:** Bestehende technische Schuld ohne Funktionsfehler; Schweregrad **`K3`** nach P8 bestätigt.
- **P1-Prüfung & Fix-Hinweis:** P1-konform. Beim nächsten substanziellen Eingriff die Prozessstart-Infrastruktur (`SpawnJob`/`SPAWNER`/`spawn`/`wait_for`) als internes Untermodul auslagern, bei unverändertem langlebigem Spawner und unveränderter öffentlicher Schnittstelle.

---

## Prüfgrenzen, offene Punkte und Annahmen

- **Vollständig geprüfter Umfang:** Alle 24 Befunde (`R2-3-001` bis `R2-3-024`) wurden am Quelltext der jeweils genannten Dateien sowie gezielten Gegenproben in `native/crates/cli/src/cli/languages.rs`, `native/crates/engine/src/screen/os/shared/{audio_viewer.rs,audio_helper.rs}`, `native/crates/engine/src/masks/core/widen.rs`, `native/crates/engine/src/mcp_launcher/core/relay.rs`, `native/crates/engine/src/elevate/os/windows.rs` und `rg`-Aufrufersuchen in `project/`, `rdp/`, `apps/`, `partner/`, `daemon/`, `textview/`, `cli/src/cli/languages.rs` und `gui/src/app/core/settings_languages.rs` verifiziert.
- **Explizit gekennzeichnete fehlende Angaben / Annahmen:**
  - `[Annahme zu R2-3-014]`: Der Android-Aufrufer von `PackSource::Bytes` (`native/crates/mobile/src/mobile/os/shared/languages.rs`) lag außerhalb des für V2-3 freigegebenen Lesebereichs und wurde nicht eingesehen; laut `docs/oberflaechen/textansicht.md:69` nennt der Android-Picker eine 16-MiB-Grenze. Unabhängig vom Android-Aufrufer bleibt die fehlende Größenprüfung in der öffentlichen Engine-API `LanguageStore::add(PackSource::Bytes { ... })` selbst belegt.
  - `[Fehlende Angabe zu R2-3-019]`: Das genaue maximale JSON-RPC-Zeilenlimit des MCP-Servers (`native/crates/cli/src/cli/mcp/`) wurde außerhalb des V2-3-Lesebereichs nicht eingesehen; der Umsetzer muss dieses Limit vor dem Setzen des Relay-Zeilenbudgets prüfen, damit keine P1-Regression für große gültige MCP-Nachrichten entsteht.
  - `[Kein Laufzeit-/Hardware-Test]`: Diese Verifikation ist rein statisch (Zero-Compute); Laufzeit-, Windows- und Hardware-Verhalten wurden aus Quelltext und Primärdokumentation abgeleitet, nicht ausgeführt.
