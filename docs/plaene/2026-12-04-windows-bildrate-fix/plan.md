# Action Plan: Behebung der einstelligen Bildrate und Steuerungsverzögerungen bei der Windows-zu-Windows-Bildschirmübertragung

Stand: **2026-12-04 (Tor 2 abgenommen + Nachbesserung aus Remote-Suite-Lauf `47392223559` auf `windows-2025` eingearbeitet; bereit für bestätigenden Remote-Suite-Lauf und Release)** · Basis-Commit: `4364530c` (`main`) · Vier-Augen-Prüfprotokolle: Tor 1 [`vier-augen-plan-review.md`](vier-augen-plan-review.md) (`Ä-01`–`Ä-17`, `F-01`–`F-10`, `N-01`–`N-09`, **`R3-2`**) & Tor 2 [`vier-augen-umsetzung-review.md`](vier-augen-umsetzung-review.md) (`B-01`–`B-03`, `A-01`–`A-11`, `O-01`, `O-02`, `O-05`, `O-06`) · Externe Primärquellen: [`docs/refs/windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) · Oberflächenvertrag: [`docs/oberflaechen/bildschirm.md`](../../oberflaechen/bildschirm.md)

---

## 1. Auftrag, wörtliche Nutzervorgaben und Vier-Augen-Freigabeablauf

### 1.1 Wörtliche Nutzervorgaben vom 2026-12-04

1. **Ursachen- und Statistiknachweis:**
   > „ich habe ein problem bei der bildschirmübertragung und steuerung zwischen zwei windows rechnern. diese eine ursache sollst du im code finden.
   > in den statistiken siehst du wie nur eine einstellige anzahl an bildern empfangen wird. aufgenommen wird wesentlich mehr uns auch sonst sehe ich auf den ersten blick in den statistiken keinen grund für die begrenzung. warum kommen nur so wenige bilder an. finde alle möglichen ursachen. anhand der statistiken musst du nachweisen können an welcher oder welchen stellen die limitierung statt finden. sie reflektieren sich nicht in den verworfenen bildern, die zahl entsteht rein beim verbindungsaufbau und steigt danach nicht mehr.“

2. **Zerstörungsfreie Behebung mit Vier-Augen-Abnahme:**
   > „manage das sichere fixen der wahrscheinlichsen uns möglichen ursachen. dabei muss sicher gestellt werden dass nichts anderes zerstört wird, es wird also erst n action plan aufgestellt der dann nach dem vier augen prinzip abgenommen werden muss unter der sicherheit dass der action plan zu keinen neuen fehlern führt. wenn dies bestätigt ist wird der action plan umgesetzt, das ergebnis ggegen den action plan reviewed und abweichungen davon erneut nach dem vier augenprinzip auf zerstörungsfreiheit und effektivität gegengeprüft bevor released wird. die bildrate muss sich massiv bessern danach, ohne andere dinge zu zerstören. weitere gefundene fehler während des erstellen, reviiewens oder umsetzen des actionplans sind automatisch mit aufzunehmen.“

### 1.2 Verbindlicher Ablauf (Vier-Augen-Tore und Release-Pfad)

1. **Tor 1 — Abgeschlossene Vier-Augen-Planprüfung mit eingearbeiteten Auflagen `N-01` bis `N-09`:** Nach Runde 2 von [`vier-augen-plan-review.md`](vier-augen-plan-review.md) („Freigabe zur Umsetzung unter drei Auflagen `N-01`, `N-02`, `N-03`“) sind sämtliche Auflagen `N-01` bis `N-03` sowie sämtliche Präzisierungen `N-04` bis `N-09` in dieser Datei eingearbeitet; vor Umsetzungsbeginn blieben sämtliche Quellcode-Dateien und `vier-augen-plan-review.md` unverändert.
2. **Umsetzung M1 bis M6 + Oberflächen-Dokumentation + einheitliche Task-Suite:** Vollständige Umsetzung aller freigegebenen Meilensteine M1 bis M6 in geordneten Meilenstein-Commits, Nachführung von [`docs/oberflaechen/bildschirm.md`](../../oberflaechen/bildschirm.md) und [`docs/tests/register.tsv`](../../tests/register.tsv) (statisch geprüft über `python3 native/test-register.py`), Einhaltung von `< 500 Zeilen` und `< 50 KiB` für alle berührten Produkt- und Testdateien sowie Abdeckung über die gemeinsame Remote-Task-Suite (`.github/workflows/crates-task.yml`).
3. **Tor 2 — Vier-Augen-Review der Umsetzung gegen den Action Plan:** Vollständiger Diff-Abgleich gegen M1 bis M6 (einschließlich Gegenprüfung von `N-01` bis `N-09`). Jede während Review oder Umsetzung zusätzlich entdeckte Ursache wird in diesen Plan aufgenommen; jede Abweichung vom freigegebenen Plan durchläuft vor Freigabe erneut eine Vier-Augen-Prüfung auf Zerstörungsfreiheit und Wirksamkeit.
4. **Remote-Suite und genau ein vollständiges Release:** Einmaliger Lauf von `.github/workflows/crates-task.yml` auf Remote-CI (Mindest-Timeout 30 Minuten), Behebung etwaiger Befunde im selben Kandidaten, anschließend genau ein Dispatch von `.github/workflows/release.yml` mit der vollständigen `main`-SHA bis zur geprüften Veröffentlichung aller 28 Release-Assets. Reale Hardwaremessungen (Abschnitt 6.2) sind nach `AGENTS.md` niemals eine Release-Voraussetzung; ein nicht durchgeführter Live-Lauf wird im Release-Bericht ehrlich als ungeprüft ausgewiesen.

---

## 2. Beobachtete Statistikwerte und codebasierter Nachweis der Limitierungsstellen (`Ä-01`)

Beobachtete Messwerte aus dem Primärbeleg, aus dem Quellcode bewiesene Mechanismen, Modellrechnungen (Annahmen) und ungeklärte Punkte sind nachfolgend strikt getrennt.

### 2.1 Primärbeleg und Einordnung der sekundären Umschreibung (`Ä-01`)

- **Primärbeleg A (einziger vorliegender Original-Screenshot `1b18d3f1-3973-4e0b-974b-c5015256957d-screenshot-20261204-142009.png`):**
  - `Codec hevc (main)` · `Kodierer NVIDIA HEVC Encoder MFT [GPU input (D3D11)] (Hardware)` · `Dekodierer FFmpeg hevc [D3D11VA] (Hardware)` · `Anzeige direkt (Direct3D 11)`
  - `2284×1428 @ 1 B/s gesendet` · `336 kbit/s (Ziel 94484)` · `Pfad direkt` · `Umlaufzeit – ms`
  - `Verworfen 166` (laut Nutzerbeobachtung beim Verbindungsaufbau entstanden, danach konstant) · `Schlüsselbilder 1` · `Rücksetzungen 1` · `Latenz p50 28 ms, p95 161 ms`
  - `Bilder empfangen 4/s · dekodiert 4/s · angezeigt 4/s` · `Records sofort gelesen (unter 0,2 ms) 1/s (36 gesamt)` · `Schlüsselbild-Anfragen 0 (Dekodierfehler 0, Beitritt 0, Rücksetzung 0)`
  - `Aufnahme Desktop Duplication` · `Umwandlung GPU, Rücklesungen 0` · `Zeiger im Bild nicht gemeldet, Aufnahmerate begrenzt nein`
  - `Bildrate 76 von 120 B/s, begrenzt durch Kodierzeit` · `Datenrate begrenzt durch Datenrate wie gemessen` · `Kodierer-Rate 94484 kbit/s (noch nicht beurteilt)` · `Erholungen: Fortsetzung 0, Schlüsselbild 1`
  - `Übertragung UDP` · `Datenrate gemessen 94,5 Mbit/s (vor 119 s)` · `Bildweg UDP direkt` · `Verworfen: unvollständig (UDP) 0` · `Verworfen: Kette unterbrochen (UDP) 0` · `Wiederhergestellt (UDP) 0 Bilder, 0 von 0 verlorenen Paketen`
  - `Gastgeber Takt-Abweichung p50 0.9 ms, p95 3.3 ms` · `Gastgeber Aufnahme p50 0.3 ms, p95 0.7 ms` · `Gastgeber Umwandlung nicht gemeldet` · `Gastgeber Kodierung p50 12.9 ms, p95 26.0 ms` · `Gastgeber Übergabe Hostprozess p50 0.1 ms, p95 0.1 ms` · `Gastgeber Senden p50 0.4 ms, p95 0.8 ms`
  - `Netz p50 11.6 ms, p95 12.5 ms` · `Dekodierung p50 1.0 ms, p95 2.9 ms` · `Übergabe an die Anzeige p50 0.0 ms, p95 0.0 ms` · `Verworfen beim Betrachter 0` · `Wiederholt gezeichnet 0` · `Ton: aus`
- **Hinweis zur sekundären Textaufzählung („Beleg B: H.264 / Media Foundation“):** Die im früheren Auftragsrahmen zitierte H.264-Liste mit Doppelpunkt-Schreibweise (`Empfangen: 2 B/s (Ziel 76)`, `Gezeigt: 2 B/s`, `(Wunsch 120)`, `4 vor Kodierung`) besitzt **keine Primärquelle** und entspricht keinem Ausgabeformat des aktuellen Codes (`native/crates/gui/src/app/core/screen_stats_chain.rs:116-121` formatiert `"Bildrate {} von {} B/s, begrenzt durch {}"`, `screen_flow.rs:184` formatiert `"Records sofort gelesen (unter 0,2 ms) …"`). Sie ist daher eine nacherzählte Umschreibung ohne eigenen Beweiswert und wird nicht als zweiter unabhängiger Messbeleg herangezogen.

### 2.2 Ausschlussbeweis: Wo die Bilder NICHT verloren gehen (`Ä-01`)

1. **Scheinbarer Unterschied `1 B/s gesendet` gegen `Bilder empfangen 4/s · dekodiert 4/s · angezeigt 4/s`:** Beide Zahlen weichen voneinander ab, weil sie aus unterschiedlichen Fenstern stammen (`HostStats.fps` in `native/crates/engine/src/screen/core/host_mode.rs:347` zählt `self.second_frames` im letzten 1-Sekunden-Intervall des Gastgebers, während der Betrachter `empfangen/dekodiert/angezeigt` lokal in `screen_flow::Rate` mittelt). Beide liegen jedoch im selben einstelligen Bereich (1–4 B/s).
2. **Kein Verlust auf dem Netzweg:** `Verworfen: unvollständig (UDP) 0`, `Verworfen: Kette unterbrochen (UDP) 0`, `Wiederhergestellt (UDP) 0 Bilder, 0 von 0 verlorenen Paketen`, `Schlüsselbild-Anfragen 0`. Auf dem UDP-Direktweg ging kein einziges Paket und kein einziges Bild verloren.
3. **Kein Verlust im Betrachter oder Dekodierer:** `Verworfen beim Betrachter 0`, `Dekodierung p50 1.0 ms, p95 2.9 ms`, `Übergabe an die Anzeige p50 0.0 ms, p95 0.0 ms`, `Records sofort gelesen (unter 0,2 ms) 1/s (36 gesamt)`.
4. **Kein laufendes Verwerfen vor der Kodierung:** `Verworfen` (`HostStats.dropped_before_encode`, gespeist aus `state.dropped` in `native/crates/engine/src/screen/os/shared/host_worker_capture_stage.rs:46` plus `pacer.dropped_before_encode()` in `host_mode.rs:350`) steht bei `166` und steigt nach dem Verbindungsaufbau nicht mehr an; `Gastgeber Senden` beträgt `p50 0.4 ms, p95 0.8 ms`.

Damit steht fest: **Im Dauerbetrieb übergibt der Aufnahmefaden `screen-capture` im Kindprozess `smart_explorer --screen-host-worker` tatsächlich nur 1 bis 4 Bilder pro Sekunde an die Aufnahmestufe**, ohne dass `Verworfen` steigt.

### 2.3 Code-Nachweis für die beobachteten Statistikwerte (`Ä-01`, `Ä-04`, `Ä-05`, `Ä-10`, `Ä-11`, `Ä-14`)

#### Nachweis 1 — Warum im Dauerbetrieb nur 1–4 B/s aufgenommen werden, `Gastgeber Aufnahme p50 = 0.3 ms` misst und `Verworfen = 166` nur beim Aufbau entsteht (Ursache U1)

1. **Drei beteiligte Stellen im Kindprozess `smart_explorer --screen-host-worker`:**
   - Der Worker startet unter Windows als fensterloser Prozess mit `CREATE_NO_WINDOW` (`native/crates/engine/src/screen/os/windows/worker_job.rs:60`, Einstieg `host_worker_run::run()` in `os/shared/host_worker_run.rs:177`). `SessionTimer::start` (`os/windows/timer_resolution.rs:150-153`: `TimerPeriod::begin()` + `honour_timer_resolution()`) läuft nur im **Daemon-Prozess** über `core/host_session_clock.rs:31`, **nicht** im Worker-Kindprozess.
   - Die Aufnahmestufe `screen-worker-capture` (`os/shared/host_worker_capture_stage.rs:11-13`) setzt ihre Fadenpriorität mit `worker_thread::raise_priority()` hoch und taktet über `PreciseWait` (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, `os/windows/worker_thread.rs:31-79`) präzise mit dem Sitzungstakt von **76 B/s** (`T = 13,158 ms`, belegt durch `Gastgeber Takt-Abweichung p50 0.9 ms, p95 3.3 ms`).
   - Bei jedem Takt ruft `capture_once` (`host_worker_capture_stage.rs:153`) `ThreadedGrabber::capture_picture(refresh)` (`os/windows/capture_thread.rs:418-472`) auf. In `capture_thread.rs:433` trägt **jeder** Poll bedingungslos `slot.cadence.record(Instant::now())` ein; liegt kein frisches Bild in `slot.fresh` und läuft gerade kein Readback (`!slot.reading`, `slot.last.is_some()`), kehrt der Aufruf in `:452-458` sofort nach **0,3 ms** (`Gastgeber Aufnahme p50 0.3 ms, p95 0.7 ms`) mit `Ok(SourcePicture::Unchanged)` zurück — **ohne `shared.changed` zu wecken**.
2. **Phasenjagd im Aufnahmefaden `screen-capture` (`capture_thread.rs:210-281` + `dxgi_wait.rs:106-159`):**
   - `screen-capture` ruft `raise_priority()` nicht auf und schläft bei `Step::Sleep(pause)` über `idle` → `Condvar::wait_timeout` (`capture_thread.rs:100-109, 147-152`), also unter Windows in `SleepConditionVariableSRW(..., dwMilliseconds, 0)`. Ohne eigene Timerauflösung im Worker-Prozess rundet der Kernel diese Wartezeit auf das Systemraster von **~15,625 ms (64 Hz)** ([`docs/refs/windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) §1).
   - `Schedule::step` (`os/windows/dxgi_wait.rs:106-153`) setzt `due = cadence.last + interval`. Weil jeder leere Poll des Verbrauchers `cadence.last` alle `13,158 ms` auf den jüngsten Poll vorrückt, liegt `due` beim Aufwachen des Aufnahmefadens nach `~15,625 ms` bereits wieder in der Zukunft (`26,316 ms`). Die Untergrenzen `self.served` und `open_after = now - interval` (`dxgi_wait.rs:122-136`) heben `due` nur an, wenn `due <= floor` gilt, verhindern aber **nicht**, dass leere Verbraucher-Polls `due` immer weiter vor `now` herschieben!
   - Da die GPU-Vorlaufzeit `lead = self.lead()` (`dxgi_wait.rs:94-96, 145`) kurz ist (`~0,2–0,9 ms`), gilt fast bei jedem Aufwachen `now < due - lead`, sodass `Schedule::step` erneut `Step::Sleep` liefert statt `AcquireNextFrame` aufzurufen.
   - Fällt ein Weckzeitpunkt doch in das schmale Fenster `[due - lead, due)`, schneidet `timeout_ms` (`dxgi_wait.rs:157-159`: `u32::try_from(wait.as_millis())`) jede Wartezeit unter `1 ms` auf **`0 ms`** (`AcquireNextFrame(0)`, `capture_dxgi.rs:326`) ab (`F-03`).
   - **Modellrechnung (Annahme: bewegter Bildinhalt, `lead ≈ 0,2–0,9 ms`, Verbrauchertakt `T = 13,158 ms` bei 76 B/s, Weckraster `15,625 ms`):** Erwartete Trefferate, mit der ein Weck-Tick in `[due - lead, due)` landet: $64 \cdot \text{lead} / T \approx \mathbf{1{,}0\text{ bis }4{,}4\text{ B/s}}$. Das deckt sich exakt mit den beobachteten `1 B/s gesendet` und `4/s empfangen`.
3. **Warum `Verworfen = 166` ausschließlich beim Verbindungsaufbau entsteht und danach stehenbleibt (`Ä-05`):**
   - `Verworfen` zählt `state.dropped += 1` in `host_worker_capture_stage.rs:44-49`, immer dann, wenn `capture_loop` ein noch in `state.slot` auf den Kodierer wartendes Bild durch ein neues ersetzt.
   - Solange der Kodierer beim Verbindungsaufbau (Öffnen, Initialisierung, erstes Schlüsselbild) blockiert ist, pollt `capture_loop` weiter im Takt; nach jedem Verwerfen wird `refresh = waiting.is_some() || ...` (`host_worker_capture_stage.rs:53-56`) `true`, wodurch `ThreadedGrabber::capture_picture(true)` (`capture_thread.rs:454-456`) `slot.last.clone()` erneut als `SourcePicture::Frame` herausgibt — selbst ohne neues Kompositorbild — und `state.dropped` bei jedem Takt um 1 erhöht (`166` Ticks ≈ 1,4–2,2 s Aufbau-/Anlaufphase).
   - Im anschließenden Dauerbetrieb liefert `screen-capture` wegen der Phasenjagd nur noch 1–4 B/s mit `refresh = false`; der Kodierer ist bei jedem eintreffenden Bild längst frei (`state.slot` ist leer), sodass `state.dropped` nie wieder steigt.

#### Nachweis 2 — Warum `Bildrate 76 von 120 B/s, begrenzt durch Kodierzeit` angezeigt wird (Ursachen U2-Offen + U3)

1. **Herkunft der `76 B/s`:** `EncodeCapacity` (`native/crates/engine/src/screen/core/rate_cadence.rs:113-121`, gefüttert mit `max(capture_us, encode_us)` aus `core/host_pipeline_produce.rs:349, 493-500`) bestimmt die Tragfähigkeit über den **Median** der Produktionszeit: Aus `Gastgeber Kodierung p50 = 12.9 ms` (`~13 000 µs`) folgt $\lfloor 1\,000\,000 / 13\,000 \rfloor = \mathbf{76\text{ B/s}}$, womit `cadence_fps` den Wunsch `120 B/s` auf `76 B/s` deckelt.
2. **Warum die Ursache der `12,9 ms / 26,0 ms` Kodierzeit im Code offen ist (`Ä-04`, `Ä-08`, `F-06`):** `std::thread::sleep(EVENT_POLL)` (`250 µs` in `os/windows/mf_encoder.rs:65`) nutzt seit Rust 1.75 unter Windows 10 1803+ bereits einen High-Resolution-Waitable-Timer (~0,25–1 ms, [`docs/refs/windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) §1) und erklärt daher **keine** 12,9 ms. `encode_us` (`os/shared/host_worker_encode.rs:358-476`) umfasst auf dem D3D11-MFT-Pfad mehrere nicht getrennt gemessene Schritte (`Gastgeber Umwandlung nicht gemeldet`): Warten auf `METransformNeedInput`, D3D11-Videoprozessor/Sample-Übergabe (`gpu.sample` + `ProcessInput`), Warten auf `METransformHaveOutput`, `process_output` und `prepare_owned`. Ob die 12,9 ms aus heruntergetaktetem GPU-P-State bei 1–4 B/s, interner MFT-Pufferung trotz `CODECAPI_AVLowLatencyMode` (`mf_media.rs:220, 383`) oder GPU-Synchronisation stammen, ist ohne Teilmessung **unbekannt** und wird in M3 durch Teilmessungen im Worker-Protokoll geklärt.
3. **Warum trotzdem fälschlich `begrenzt durch Kodierzeit` statt `Quelle` dasteht (Ursache U3, `Ä-10`):** In `core/chain_meter.rs:105-118` prüft `RateFacts::fps_limit()` zuerst `capacity < self.wanted_fps` (`"encode_time"`, `Zeilen 106-111`) und erst danach `u64::from(self.sent_fps) * 4 < u64::from(self.target_fps) * 3` (`"link"` / `"source"`, `Zeilen 114-116`). Solange `76 < 120` gilt, wird der Zweig `"source"` niemals erreicht, selbst wenn nur `1` von `76 B/s` gesendet wird.

#### Nachweis 3 — Warum `Latenz p95 = 161 ms` und Steuerungsverzögerung auftreten (Ursache U4, `Ä-14`)

- `capture_ts_us` wird erst beim Poll der Aufnahmestufe gestempelt (`os/shared/host_worker_capture_stage.rs:141`), nicht im Kompositor; eine Wartezeit vor dem Poll geht daher nicht in `Latenz` ein.
- Zwischen lokalem Daemon und Betrachterfenster laufen jedoch sämtliche Bild-Records (`RELAY_RECORD` in `daemon/os/shared/screen_ipc.rs:373-381`) ebenso wie sämtliche Steuereingaben (`INPUT` über `screen_ipc_client_send.rs:26-27`) durch `write_relay` (`daemon/os/shared/ipc_protocol_screen_relay.rs:123-134`) über einen ungepufferten Loopback-`TcpStream`, auf dem weder bei `ipc_listener.rs:134` (`accept()`) noch bei `ipc_proof.rs:167` (`connect_timeout()`) `set_nodelay(true)` gesetzt ist.
- `write_relay` führt pro Rahmen **drei getrennte `write_all`-Syscalls** aus (`1 Byte Tag`, `4 Byte Länge`, `Payload`). Unter Windows geht das 1-Byte-Tag sofort auf die Verbindung; solange dafür kein ACK vorliegt, hält Nagles Algorithmus den 4-Byte-Längenkopf und die Nutzlast zurück, während die Gegenseite in `read_exact(&mut [u8; 5])` (`ipc_protocol_screen_relay.rs:150`) auf mindestens 5 Bytes wartet und erst über TCP Delayed ACK (unter Windows bis 200 ms) bestätigt (Modellannahme aus dem dokumentierten Zusammenspiel von Nagle und Delayed ACK, [`docs/refs/windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) §5). Das erklärt sowohl **`Latenz p95 = 161 ms`** (bei `Netz p95 = 12,5 ms` und `Dekodierung p95 = 2,9 ms`) als auch die verzögerte Maus-/Tastatursteuerung.

#### Nachweis 4 — Warum `Umlaufzeit – ms` und `Kodierer-Rate (noch nicht beurteilt)` erscheinen (`Ä-11`)

- **`Umlaufzeit – ms` (Ursache U6):** In `daemon/os/shared/screen_ipc_relay_loop.rs:96-109` verwirft das Relay den Rückgabewert `ClockSample { rtt_us, .. }` von `clock.on_pong(pong, now_us())`, reicht aber denselben `HostFrame::Pong(pong)` bereits vollständig als `RELAY_HOST` an den Betrachter weiter (`:104-109`). Sowohl der Desktop-Betrachter (`gui/src/app/core/screen_decode_events.rs:369`: `HostFrame::Pong(_) => {}`) als auch Android (`mobile/src/mobile/os/shared/domains/screen_view_run.rs:473`: `HostFrame::Pong(_) => {}`) ignorieren diesen `Pong` bislang, sodass `SessionInfo.rtt_ms` (`None` → `"–"`) und `stats["rttMs"]` (`null` in `screen_view_json.rs:110`) leer bleiben.
- **`Kodierer-Rate 94484 kbit/s (noch nicht beurteilt)`:** `HonourMeter` (`core/rate_honour.rs:42, 199`) benötigt 60 Nicht-Schlüsselbilder mit jeweils ≥ 50 % Budgetfüllung; bei 1–4 B/s und `336 kbit/s` wurden in 119 s noch keine 60 solchen Bilder erreicht (`HonourVerdict::Pending`).

---

## 3. Vollständiges Ursachen- und Befundregister (`U1–U7`, `F-01–F-10`, `N-01–N-09`) und Entscheidungen

### 3.1 Ursachen U1 bis U7 (gegen Code `4364530c` verifiziert)

| ID | Status nach Tor-1-Prüfung | Exakte Fundstellen (`4364530c`) | Verworfene Option (und Grund) | Gewählte zerstörungsfreie Lösung (Meilenstein) |
|---|---|---|---|---|
| **U1** | **Bestätigt (Hauptursache für 1–4 B/s)** | `os/windows/capture_thread.rs:71-88, 100-109, 147-152, 210-281, 359-408, 433-471`, `os/windows/dxgi_wait.rs:79-159`, `os/windows/timer_resolution.rs:51-104`, `os/windows/worker_job.rs:60`, `os/shared/host_worker_run.rs:177` | *Verworfen:* (a) Nur `ProcessTimer` (1 ms) ohne Taktkorrektur in `dxgi_wait.rs` (~19 von 76 B/s im Modell). (b) Zweig „late“ zusätzlich an `served < last` koppeln (`N-01`: löst bei jedem Poll um `due + ε` eine überflüssige zweite Abholung aus). | **M1 + M2:** (1) Öffentlicher RAII-Typ `ProcessTimer` in `timer_resolution.rs` / `timer_resolution_other.rs`, gehalten in `host_worker_run::run()`. (2) `worker_thread::raise_priority()` zu Beginn von `capture_thread::run()`. (3) Zweig „late“ (`due = last`, sofortiges `Step::Acquire`) wird **ausschließlich** durch `open_poll` ausgelöst (`capture_picture` ohne frisches Bild oder wartendes `exact_frame`), **ohne** `served < last` (`N-01`), und `fresh.take()` vermerkt den entnehmenden Poll-Zeitstempel als bedient; zusätzlich `wake_slop` in `Schedule::lead()` und `div_ceil`-Aufrundung in `timeout_ms`. |
| **U2** | **Alte Polling-Erklärung widerlegt (`Ä-04`); Ursache der 12,9 ms offen (`F-06`)** | `os/windows/mf_encoder.rs:63-65, 228-348`, `os/shared/host_worker_encode.rs:358-476`, `core/rate_cadence.rs:113-121` | *Verworfen:* Sofortiger Umbau auf `BeginGetEvent` mit Absenkung der Frist auf 500 ms. *Grund:* `std::thread::sleep(250 µs)` ist ab Rust 1.75 hochauflösend; Absenkung von `EVENT_DEADLINE = 2 s` auf 500 ms und offene COM-Callbacks (`MF_E_MULTIPLE_SUBSCRIBERS`) gefährden 4K-/Anlauf-Schlüsselbilder auf langsameren GPUs (`Ä-08`). | **M3 (Teilmessung statt blindem Umbau):** Periodische Teilstufen-Zeitmessung innerhalb von `encode_us` (`need_input`, `sample_submit`, `have_output`, `process_output`, `prepare_owned`) ins Host-Protokoll (`EVENT_DEADLINE = 2 s` und `amf_encode.rs` bleiben unangetastet). Ein asynchroner Ereigniswarter wird erst bei gemessenem Nachweis und ausschließlich unter Beibehaltung von `EVENT_DEADLINE = 2 s` gebaut. |
| **U3** | **Mechanismus bestätigt (`Ä-10`)** | `core/chain_meter.rs:84-118`, `gui/src/app/core/screen_stats_chain.rs:20-37`, `cli/src/cli/screen/output.rs:233` | *Verworfen:* Neue `fps_limit`-Kennungen einführen. *Grund:* Bricht Übersetzung und Oberflächen-Gleichstand (`viewer` würde verdrängt). | **M6:** In `RateFacts::fps_limit()` mit den bestehenden Feldern (`sent_fps`, `target_fps`, `wanted_fps`, `capacity_fps`, `back_pressure`) und den vier bestehenden Kennungen (`source | link | encode_time | viewer`) zuerst `u64::from(self.sent_fps) * 4 < u64::from(self.target_fps) * 3` prüfen (`link` / `source`), danach `capacity < wanted_fps` (`encode_time`), sonst `viewer`. |
| **U4** | **Bestätigt (Hauptursache für `Latenz p95 = 161 ms` & Steuerungsverzug, `Ä-14`)** | `daemon/os/shared/ipc_listener.rs:134`, `ipc_proof.rs:167`, `ipc_protocol_screen_relay.rs:123-134`, `screen_ipc.rs:373-381`, `screen_ipc_client_send.rs:26-27` | *Verworfen:* Umbau des lokalen IPC-Transports. *Grund:* Unnötiger Eingriff in den bewährten `ipc_proof`-Handshake. | **M4:** `let _ = stream.set_nodelay(true);` direkt nach `listener.accept()` (`ipc_listener.rs:134`, deckt auch `ipc_window_channel.rs:123` ab) und nach `TcpStream::connect_timeout` (`ipc_proof.rs:167`, deckt alle IPC-Clients inkl. `ipc_window_channel.rs:321` ab); `write_relay` sendet Kopf + Nutzlast `<= 4096 B` in **einem** Puffer und darüber in **zwei** Schreibaufrufen (`5-Byte-Kopf` + `Payload`). |
| **U5** | **M5 als risikoarme Verbesserung übernommen (`Ä-12`, `N-06`); D3D11-Eingriff gestrichen (`Ä-13`)** | `gui/src/app/core/screen_view_widget.rs:159-178, 494-496`, `gui/src/app/os/windows/screen_d3d11_window.rs:36-48` | *Verworfen:* `WM_MOUSEACTIVATE -> MA_NOACTIVATE` und eigene `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL`-Weiterleitung in `screen_d3d11_window.rs`. *Grund:* `DefWindowProcW` leitet beide Mausrad-Nachrichten bereits an das Elternfenster weiter; `MA_NOACTIVATE` kann die Fensteraktivierung des Betrachters unterdrücken (`Ä-13`). | **M5:** Ausschließlich die risikoarme Vereinfachung von `ViewWidget::flush` über `self.mapper` / `mapper.take_batch()` und `release_input` in `screen_view_widget.rs` (ohne Messbeleg für > 256 Events, reduziert zugleich die Dateigröße von 499 auf ~494 Zeilen); `screen_d3d11_window.rs` und `screen_launch.rs` bleiben unverändert. |
| **U6** | **Bestätigt (`Ä-11`, `N-04`, `N-05`, `N-07`)** | `daemon/os/shared/screen_ipc_relay_loop.rs:96-109`, `core/metrics.rs:194-216`, `gui/src/app/core/screen_decode_events.rs:369`, `mobile/.../screen_view_run.rs:443, 473`, `screen_view_json.rs:105-112` | *Verworfen:* Neues Relay-Tag `RELAY_RTT = 9`. *Grund:* `screen_ipc_client.rs:456` bricht bei unbekanntem Relay-Tag die Sitzung ab (`F-05`, Versionsunverträglichkeit zwischen laufendem Daemon und älterem Betrachter). | **M6:** Kein neues Relay-Tag. Gemeinsame Funktion `pong_rtt_ms(pong, received_us)` in `engine::screen::core::metrics` berechnet die Umlaufzeit aus dem bereits über `RELAY_HOST` weitergereichten `HostFrame::Pong` (`now_us()` ist prozessübergreifend dieselbe Wanduhr), genutzt von Desktop (`screen_decode_events.rs`) und im Android-Kernereignis `stats` (`screen_view_run.rs` / `screen_view_epoch.rs` mit `AtomicU32` / `screen_view_json.rs`). |
| **U7** | **Unbelegt — keine aktive Codeänderung in diesem Batch (`Ä-09`)** | `os/windows/nvenc_encode.rs`, `os/native_ffi/nvenc_ltr.rs:76-98` (auch von `os/linux_os/hw_codecs.rs:32` eingebunden) | *Verworfen:* Unbedingtes zweites `nvEncInitializeEncoder` auf derselben NVENC-Sitzung. *Grund:* LTR hängt bereits an der Capability-Abfrage (`ltr_frames >= FRAMES`); ein zweites `nvEncInitializeEncoder` auf derselben Sitzung ist im NVENC-Vertrag ungesichert. | Kein Eingriff ohne Protokollbeleg. Sollte ein Host-Log je einen `nvEncInitializeEncoder`-Fehler mit aktivem LTR nachweisen, wird in einem gesonderten Schritt die Sitzung per `nvEncDestroyEncoder` geschlossen und frisch ohne LTR neu geöffnet (unter Beachtung der Linux-Mitnutzung). |

### 3.2 Aufgenommene Befunde `F-01` bis `F-10` (Runde 1) und `N-01` bis `N-09` (Runde 2)

| ID | Befund | Behandlung in diesem Plan |
|---|---|---|
| **F-01** | Falsche Aussage zu `std::thread::sleep` in `windows-takt-mft-nvenc-2026-12-04.md:15` | Korrigiert in [`docs/refs/windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) §1 und §2 sowie Abschnitt 2.3/3.1 (`Ä-04`). |
| **F-02** | `bildkette_task_win_capture_schedule_reads_before_due` trug Zwischen-Polls nicht in `cadence` ein | Neuer Phasenjagd-Regressionstest mit eingetragenen 13,158-ms-Polls in neuer Testdatei `bildkette_capture_phase_task_tests.rs` + Signaturanpassung des Bestandstests (`Ä-06`, M2). |
| **F-03** | `dxgi_wait::timeout_ms` schneidet `< 1 ms` auf `0 ms` ab | Aufrundung per `div_ceil(1_000_000)` in `dxgi_wait.rs` (`Ä-05`, M2). |
| **F-04** | `exact_frame` (`capture_thread.rs:359-408`) gilt nicht als offene Abfrage und weckt `screen-capture` erst nach `MAX_BLOCK` (100 ms) mit `renew` | `exact_frame` markiert sofort `open_poll = true` und ruft `changed.notify_all()` zu Beginn auf; `renew` nach `MAX_BLOCK` bei ruhigem Bildschirm bleibt unverändert (`Ä-07`, M2). |
| **F-05** | `screen_ipc_client.rs:456` beendet die Sitzung bei unbekanntem Relay-Tag | Durch Verzicht auf `RELAY_RTT` (`Ä-11`, M6) vollständig vermieden; allgemeine Tag-Toleranz bleibt als eigenständige künftige Protokollentscheidung außerhalb dieses Batches dokumentiert. |
| **F-06** | Umwandlung und MFT-Wartezeiten innerhalb von `encode_us` auf dem GPU-MFT-Pfad nicht getrennt sichtbar | Durch periodische Teilstufen-Messung ins Worker-Protokoll in M3 abgedeckt (`Ä-08`). |
| **F-07** | `screen_view_tests.rs` (500 Z.), `host_worker_encode.rs` (499 Z.), `capture_thread.rs` (498 Z.), `screen_view.rs` (488 Z.), `bildkette_capture_thread_task_tests.rs` (483 Z.), `screen/os/mod.rs` (482 Z.), `daemon/mod.rs` (464 Z.) | Vollständige Auslagerungs- und Neudatei-Strategie in Abschnitt 4.3 festgelegt (`Ä-16`, `N-04`). |
| **F-08** | Ungültige Spaltenangabe `Status = active` für `docs/tests/register.tsv` | Korrigiert auf das exakte 6-Spalten-Schema `Datei\tTest\tbehalten\tK5\t<Schützt>\tcrates-task` aus `native/test-register.py:29-31` (`Ä-17`, Abschnitt 6.1). |
| **F-09** | Wanduhr-Schwellentest (`<= 4 ms`) auf geteiltem CI-Runner `windows-2025` wäre wacklig | Gestrichen; auch der `exact_frame`-Test in M2 prüft beobachtbaren Zustand statt einer engen Zeitschranke (`Ä-17`, `N-08`, Abschnitt 6.1). |
| **F-10** | `release()` (`capture_thread.rs:156-165`) verwirft bei ungenommenem Bild `fresh` und `last` zugleich | Als vorbestehender Randfall dokumentiert; durch den Wegfall von `served < last` (`N-01`) entsteht keine Doppelabholung, sodass `F-10` nach M2 seltener statt häufiger auftritt. |
| **N-01** | **Auflage P0:** `served < last` in `Schedule::step` würde bei Poll-Jitter `due + ε` eine zweite Abholung je Takt auslösen (`Abholungen ≈ 2 × gesendet`, doppelte GPU-Umwandlung) | `served < last` entfällt ersatzlos; der Zweig „late“ wird ausschließlich durch `open_poll` (und `due <= now`) ausgelöst, und `fresh.take()` vermerkt den entnehmenden Poll-Zeitstempel für `schedule.served(...)`. Test M2 (a) prüft ±1 ms Poll-Jitter auf exakt 1 Abholung je Zyklus (Abschnitt 5 M2). |
| **N-02** | **Auflage P1:** `CAPTURE_COUNTERS = 31` benötigt zwingend einen Eintrag in `worker_wire::tag_limit` (`worker_wire.rs:95-122`), sonst bricht `read_message` die Worker-Verbindung ab | `CAPTURE_COUNTERS => Some(24)` in `tag_limit`, Sende-/Dekodierhelfer über `write_message` analog `ENCODER_FLOOR` und Roundtrip-Test über `worker_wire::read_message` verbindlich in M6 aufgenommen (Abschnitt 5 M6). |
| **N-03** | **Auflage P1:** Senden von `CAPTURE_COUNTERS` nur in `deliver` liefert auf ruhigem Bildschirm oder in bildlosen Sekunden keinen Zählerstand | Unabhängiger, auf höchstens einmal je Sekunde gedrosselter Versand `flush_capture_counters` direkt in `host_worker_capture_stage::capture_loop` (neben `flush_cursor`, `:81-83`), Differenzbildung via `saturating_sub`, und `"nicht gemeldet"` (`None`) statt `0` oder Alt-Wert in Sekunden ohne Stand (Abschnitt 5 M6, Abschnitt 6.2). |
| **N-04** | `screen_view_rtt_task_tests.rs` würde in `screen_view_json.rs` wegen `super::codecs::codec_args` nicht unverändert kompilieren | `screen_view_rtt_task_tests.rs` wird wie `screen_view_tests.rs` direkt in `screen_view.rs:488` eingebunden (`488 → ~491 Z.`, Tabelle 4.3 & M6). |
| **N-05** | Vierter Aufrufer `screen_view_delivery_tests.rs:45` von `stats_fields` fehlte; `begin_connection(&self)` benötigt threadsicheren `rtt_ms`-Speicher | Alle vier Aufrufer inkl. `screen_view_delivery_tests.rs:45` in M6 und Tabelle 4.3 aufgenommen; `rtt_ms` wird in `ViewSession` als `AtomicU32` (`u32::MAX` = `None`) geführt. |
| **N-06** | Falsche Methodennamen `self.capture.next_batch()` statt `self.mapper` / `take_batch()` und fehlende Nennung von `release_input` | Bezeichner in M5 auf `self.mapper`, `mapper.take_batch()` und `release_input` (`screen_view_widget.rs:159-178`) korrigiert. |
| **N-07** | Android-App zeigt `chain`-Statistik und `rttMs` in der Kotlin-UI bislang nicht an (`bildschirm.md:114`) | Abschnitt 4.2, M6 und die Nachführung von `docs/oberflaechen/bildschirm.md` benennen präzise: Bereitstellung im Android-Kernereignis `stats`, unverändert keine Anzeige in der Kotlin-App. |
| **N-08** | Zeitschranke für `exact_frame`-Test in M2 widersprach dem Verzicht auf Wanduhr-Schwellen (`F-09`) | Prüfung in M2 (c) und Abschnitt 6.1 auf beobachtbaren Zustand (`reopened == 0`, exaktes CPU-Bild geliefert, `acquires` durch `open_poll` erhöht) umgestellt. |
| **N-09** | `screen::os::capture_counters()` liest prozessglobale Zähler analog `capture_facts()` (`windows/chain_facts.rs:14`) | Annahme „ein `ThreadedGrabber` je `screen-host-worker`-Prozess“ ausdrücklich dokumentiert, Zähler-Reset bei `start()` und Differenz via `saturating_sub` festgelegt (Abschnitt 4.1 & M6). |
| **`R3-2`** | **Verbindliche Freigabevorgabe aus Runde 3 (P1):** Wegen des Aufnahmetaktrasters (`1,000–1,013 s`) läuft der 1-s-Versand des Workers gegen das 1-s-Raster von `Pipeline::second` auseinander (~alle 77 s eine Sekunde ohne Stand → falsches `"nicht gemeldet"`, danach ~2-s-Differenz → doppelte Rate) | In M6 synchron eingearbeitet und umgesetzt: Der Daemon stempelt jeden eingetroffenen `CAPTURE_COUNTERS`-Rahmen in `host_worker_reader.rs` mit seiner Ankunftszeit `now_us()`, berechnet die Raten über die tatsächlich verstrichene Zeit **`Δzähler × 1_000_000 / Δt_µs`** (`saturating_sub`) und zeigt `"nicht gemeldet"` (`None`) erst nach **mehr als `2,5 s`** (`> 2_500_000 µs`) ohne neuen Stand; zusätzlich leert `Pipeline::second` (`host_mode.rs`) `host.drain_chain(&mut meter)` auch in bildlosen/rückgestauten Sekunden, und der deterministische Test prüft `1,013 s`-Abstände, `2 s`-Lücke und `> 2,5 s`-Ausbleiben. |

---

## 4. Zerstörungsfreiheits-Matrix, Oberflächen-Übersicht und Dateigrößen-Budget

### 4.1 Zerstörungsfreiheit für sämtliche bestehenden Subsysteme und Gegenstellen-Versionen

| Teilsystem / Vertrag | Nachweis der Zerstörungsfreiheit |
|---|---|
| **Desktop Duplication & Windows Graphics Capture** | `capture_dxgi.rs` und `capture_wgc.rs` bleiben unverändert. `timeout_ms` verlängert `AcquireNextFrame` höchstens um `< 1 ms`. Auf ruhigem Bildschirm blockiert `AcquireNextFrame` ereignisgesteuert bis höchstens `interval.min(MAX_BLOCK)`, danach markiert `Schedule` den Zyklus als bedient und schläft sauber bis zum nächsten Poll; Befehle (`reopen`, `set_capture_active`) warten höchstens ein Intervall (`<= MAX_BLOCK`). |
| **GPU- und CPU-Pfad, `CaptureGrant`, `reopen`, `exact_frame` (W1)** | `worker.admit`, `capture_grant()` (`host_worker_capture_stage.rs:99, 158`) und `release()` (`capture_thread.rs:156-165`, maximal 2 gehaltene Quellbilder) bleiben unberührt. Durch `N-01` (kein `served < last`) findet je Verbraucherzyklus genau eine Abholung statt (keine doppelte GPU-Umwandlung). `ThreadedGrabber::command` (`reopen`) bleibt unverändert. `exact_frame` weckt den Aufnahmefaden sofort für das nächste Kompositorbild und behält `renew` nach `MAX_BLOCK` bei stillem Bildschirm exakt bei (`bildkette_w1_thread_task_tests.rs` bleibt unverändert grün). |
| **Media Foundation, NVENC, AMF, OpenH264, B-36 Referenz-Fortsetzung, Kacheln** | `EVENT_DEADLINE = 2 s` in `mf_encoder.rs:63` bleibt unangetastet; kein COM-Callback-Risiko (`MF_E_MULTIPLE_SUBSCRIBERS`), keine Änderung an `nvenc_encode.rs`, `amf_encode.rs`, OpenH264, `RefHistory` oder `note_dropped_picture`. |
| **Rückwärtskompatibilität auf Netz, Daemon-IPC und Worker-Pipe (`N-02`, `N-03`, `N-09`)** | 1. **Netz (`HostStats` / `ChainReport`):** Kein neues Steuerframe-Tag; `PONG` fließt bereits. Neue `ChainReport`-Felder tragen `#[serde(default, skip_serializing_if = "Option::is_none")]` (~100 B JSON-Zuwachs bei `MAX_CONTROL_BYTES = 64 KiB`; ältere Betrachter ignorieren sie, ältere Gastgeber liefern `None` → `"nicht gemeldet"` / `-`). 2. **Daemon-IPC:** `TCP_NODELAY` ändert kein einziges Byte auf dem Draht; **kein** neues Relay-Tag (`RELAY_RTT` entfällt). 3. **Worker-Pipe (`worker_wire.rs`):** `StreamMark::BYTES = 72` bleibt unverändert; `tag_limit` erhält `CAPTURE_COUNTERS => Some(24)` (`N-02`). `CAPTURE_COUNTERS = 31` wird aus `capture_loop` höchstens 1×/s gesendet (`N-03`), **ausschließlich** wenn der Daemon `#[serde(default)] capture_counters: true` in `StreamWire` gesetzt hat (zweiseitig kompatibel mit älterem Daemon und älterem Worker). Wie `capture_facts()` (`windows/chain_facts.rs:14`) setzt `capture_counters()` die bestehende Architektur-Invariante voraus, dass ein `screen-host-worker`-Prozess genau eine Sitzung / einen aktiven `ThreadedGrabber` bedient (`N-09`, Reset auf `0` bei `start()`, Differenz per `saturating_sub`). |
| **Linux (X11 / PipeWire-Wayland) und Android** | `core/` bleibt 100 % frei von OS-Abhängigkeiten und `#[cfg]`; `os/shared/` bleibt frei von direktem FFI. Unter Linux und Android liefert `capture_counters()` `None` (`Aufnahme-Takt: nicht gemeldet`); `fps_limit`, `TCP_NODELAY` und `pong_rtt_ms` wirken plattformübergreifend konsistent. |

### 4.2 Darstellung auf den Oberflächen aus `docs/oberflaechen/bildschirm.md` (`Ä-10`, `Ä-11`, `Ä-15`, `N-07`)

| Oberfläche | Konkrete Darstellung und bestehende Grenze |
|---|---|
| **Desktop-Betrachter (`screen_stats_overlay.rs`, `screen_stats_chain.rs`)** | `Umlaufzeit <N> ms` (aus `HostFrame::Pong`); neue Zeile direkt unter `Aufnahme …`: `Aufnahme-Takt: Kompositor <F> B/s, Abholungen <A>/s, leere Abfragen <E>/s` (`Aufnahme-Takt: nicht gemeldet`, sobald noch kein zweiter Zählerstand vorlag oder länger als `2,5 s` kein Stand eingetroffen ist, etwa bei älterem Gastgeber, pausiertem Stream oder Quelle ohne Windows-Aufnahmefaden, `N-03` / `R3-2`); `Bildrate <target> von <wanted> B/s, begrenzt durch Quelle|Leitung|Kodierzeit|Wunsch des Betrachters` mit korrigierter Rangfolge. |
| **Desktop-Fenster Tab 9 („Geräte & Freigaben“)** | Unveränderte Bedienung; Fenster-IPC nutzt automatisch `TCP_NODELAY` über `ipc_listener::accept_loop` und `ipc_proof::connect_with_token`. |
| **CLI (`se screen sessions`, `se screen bench`, Text & JSON) und MCP (`se`)** | JSON `chain` enthält (sofern `Some`) `capture_compositor_fps`, `capture_acquires_fps`, `capture_empty_polls_fps` sowie korrigiertes `fps_limit`; Text `session_chain` / `host_chain` hängt am Ende `capture_compositor_fps=<N\|->`, `capture_acquires_fps=<N\|->`, `capture_empty_polls_fps=<N\|->` an (hält bestehende Präfixprüfungen wie `bildkette_bench_tests.rs:58` intakt). |
| **Android-Kernereignis vs. Kotlin-App (`screen_view_run.rs`, `screen_view_json.rs`, `N-07`)** | Das Kernereignis `stats` der Android-Bridge stellt nun das gefüllte `"rttMs": <u32\|null>` sowie in `"chain"` (sofern `Some`) `"captureCompositorFps"`, `"captureAcquiresFps"`, `"captureEmptyPollsFps"` und das korrigierte `"fpsLimit"` bereit. Die Kotlin-App (`ScreenSession.kt:172-173`, `ScreenViewDelivery.kt:35`) wertet wie bisher dokumentiert (`docs/oberflaechen/bildschirm.md:114`: „Android zeigt die neuen Statistikwerte nicht“) nur `virtualDisplay`, `rateCeilingKbps` und `delivery` aus und besitzt weiterhin keine allgemeine Statistik-Anzeige; diese bestehende UI-Grenze bleibt unverändert (eine eigene Statistik-Ansicht in der Android-App wäre eine separate Oberflächenentscheidung außerhalb dieses Plans). |
| **Dokumentation (`docs/oberflaechen/bildschirm.md`)** | Wird im selben Umsetzungs-Batch in Abschnitt 4 („Statistik der Bildkette“, inkl. ehrlicher Präzisierung von Zeile `:114` für Android gemäß `N-07`) um die drei `chain.capture_*_fps`-Felder, die korrigierte Prüfungsreihenfolge von `chain.fps_limit` und die aus `PONG` berechnete `Umlaufzeit` / `rttMs` nachgeführt. |

### 4.3 Vollständiges Dateigrößen-Budget (`< 500 Zeilen` und `< 50 KiB`, `Ä-16`, `F-07`, `N-04`, `N-05`)

Gemessen auf Basis-Commit `4364530c` (`wc -l -c`):

| Datei (relativ zu `native/crates/`) | Ist (Zeilen / Bytes) | Strategie zur sicheren Einhaltung von `< 500 Zeilen` (`<= 499`) und `< 50 KiB` | Ziel-Zeilen |
|---|---|---|---|
| `engine/src/screen/os/mod.rs` | **482 Z.** / 16 509 B | **0 neue Zeilen:** `pub mod timer_resolution;` steht bereits in `:312-318`; in `:472` wird die einzeilige `pub use chain_facts::{capture_counters, capture_facts, capture_fallback_bits};` (< 100 Zeichen) genutzt. | **482 Z.** |
| `engine/src/daemon/mod.rs` | **464 Z.** / 17 004 B | **Unverändert** (kein `RELAY_RTT`, keine neuen Exporte nötig). | **464 Z.** |
| `engine/src/screen/os/windows/capture_thread.rs` | **498 Z.** / 17 739 B | Auslagerung von `Meta`, `Slot`, `Shared`, `lock`, `wait`, `release`, `publish` und den atomaren `CaptureCounters` in `#[path = "capture_thread_slot.rs"] mod slot;` direkt in `capture_thread.rs` (eingebunden aus `capture_source.rs:385`). | ~340 Z. (`capture_thread_slot.rs` ~190 Z.) |
| `engine/src/screen/os/windows/bildkette_capture_thread_task_tests.rs` | **483 Z.** / 16 999 B | **Unverändert.** Neue M2-Tests kommen in eine eigene Testdatei `bildkette_capture_phase_task_tests.rs`, eingebunden in `capture_source.rs` (402 → ~405 Z.). | **483 Z.** (neu: ~170 Z.) |
| `engine/src/screen/os/windows/mf_encoder.rs` | **489 Z.** / 19 887 B | Auslagerung von `await_input` und der periodischen Teilstufen-Protokollierung in `#[path = "mf_encode_trace.rs"] mod trace;`. | ~470 Z. (`mf_encode_trace.rs` ~95 Z.) |
| `engine/src/screen/os/shared/host_worker_encode.rs` | **499 Z.** / 19 641 B | Verschiebung von `deliver(...)` (`:248-268`) in das bereits in `:341` eingebundene Untermodul `host_worker_encoding.rs` (Ist: **281 Z.** / 11 959 B). | ~478 Z. (`host_worker_encoding.rs` ~310 Z.) |
| `engine/src/daemon/os/shared/screen_ipc_client.rs` | **494 Z.** / 18 260 B | **Unverändert** (da `RELAY_RTT` gemäß `Ä-11` entfällt). | **494 Z.** |
| `gui/src/app/core/screen_view_widget.rs` | **499 Z.** / 19 206 B | Wegfall des `all: bool`-Parameters und der `if !all`-Verzweigung in `flush` reduziert die Zeilenzahl netto. | ~494 Z. |
| `gui/src/app/core/screen_session.rs` | **497 Z.** / 17 929 B | **Unverändert** (`rtt_ms: Option<u32>` existiert bereits). | **497 Z.** |
| `mobile/src/mobile/os/shared/domains/screen_view.rs` | **488 Z.** / 18 976 B | Einbindung `#[cfg(test)] #[path = "screen_view_rtt_task_tests.rs"] mod rtt_tests;` neben `screen_view_tests.rs` in `:488` (`N-04`, +3 Z.). | **491 Z.** |
| `mobile/src/mobile/os/shared/domains/screen_view_run.rs` | **490 Z.** / 19 034 B | `rtt_ms: AtomicU32` (+1 Feld, +1 Init-Zeile) und Hilfsmethoden (`note_pong`, `rtt_ms`, Reset in `begin_connection`) in `screen_view_epoch.rs` (Ist: **111 Z.**); in `screen_view_run.rs` ändern sich `:443` und `:473` (+2 Z.). | ~494 Z. (`screen_view_epoch.rs` ~130 Z.) |
| `mobile/src/mobile/os/shared/domains/screen_view_tests.rs` | **500 Z.** / 20 166 B | Umzug des letzten Tests `wahlgilt_named_codec_offers_no_tiles_to_the_host` (`:462-500`, 39 Z.) nach `screen_view_rtt_task_tests.rs` (eingebunden in `screen_view.rs:488`, `N-04`), Anpassung der zwei `stats_fields`-Aufrufe in `:152` und `:433`. | ~461 Z. (`screen_view_rtt_task_tests.rs` ~95 Z.) |
| Übrige geänderte Dateien (`timer_resolution.rs` 237 Z., `timer_resolution_other.rs` 14 Z., `dxgi_wait.rs` 159 Z., `capture_source.rs` 402 Z., `windows/chain_facts.rs` 57 Z., `linux_os/chain_facts.rs` 44 Z., `android/chain_info.rs` 22 Z., `host_worker_run.rs` 343 Z., `host_worker_capture_stage.rs` 205 Z., `host_worker_reader.rs` 201 Z., `host_worker_stream.rs` 254 Z., `host_worker_source.rs` 414 Z., `frame_timing.rs` 450 Z., `worker_wire.rs` 414 Z., `worker_request_wire.rs` 245 Z., `chain_meter.rs` 388 Z., `metrics.rs` 293 Z., `host_mode.rs` 409 Z., `bildkette_stats_task_tests.rs` 394 Z., `bildkette_capture_task_tests.rs` 289 Z., `ipc_listener.rs` 348 Z., `ipc_proof.rs` 237 Z., `ipc_protocol_screen_relay.rs` 161 Z., `screen_stats_chain.rs` 198 Z., `screen_decode_events.rs` 376 Z., `cli/src/cli/screen/output.rs` 369 Z., `screen_view_json.rs` 196 Z., `screen_view_delivery_tests.rs` 93 Z.) | 14–450 Z. / ≤ 18,6 KiB | Alle deutlich unterhalb von 500 Zeilen und 50 KiB (`frame_timing.rs` ~464 Z., `worker_wire.rs` ~440 Z., `host_worker_capture_stage.rs` ~232 Z., `screen_view_delivery_tests.rs` 93 Z.). | ≤ 465 Z. |

---

## 5. Detaillierter Meilenstein-Arbeitsplan (M1 bis M6)

### Meilenstein M1 — Prozessweite Timerauflösung (`ProcessTimer`) im `screen-host-worker` (`Ä-02`, `Ä-03`)

- **Betroffene Dateien:**
  - `native/crates/engine/src/screen/os/windows/timer_resolution.rs`
  - `native/crates/engine/src/screen/os/shared/timer_resolution_other.rs`
  - `native/crates/engine/src/screen/os/shared/host_worker_run.rs`
- **Konkrete Änderungen:**
  1. In `os/windows/timer_resolution.rs` einen neuen öffentlichen RAII-Typ `pub struct ProcessTimer { _period: Option<TimerPeriod> }` mit `pub fn acquire() -> Self` ergänzen, der `TimerPeriod::begin()` (`timeGetDevCaps` → `timeBeginPeriod(period_min)`) und `honour_timer_resolution()` (`SetProcessInformation` mit `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`, `StateMask = 0`) aufruft und beim Drop `timeEndPeriod` paarweise freigibt (Windows zählt geschachtelte `timeBeginPeriod`/`timeEndPeriod`-Paare im selben Prozess selbst).
  2. In `os/shared/timer_resolution_other.rs` den plattformneutralen Gegenpart `pub struct ProcessTimer;` mit `impl ProcessTimer { pub fn acquire() -> Self { Self } }` anlegen. Beide sind bereits über `#[path]` in `screen/os/mod.rs:312-318` veröffentlicht (`os/mod.rs` bleibt unverändert).
  3. In `os/shared/host_worker_run.rs` innerhalb von `pub(super) fn run() -> i32` (`:177`, direkt nach dem Kurzabzweig `if queries::requested()` bei `:200`) `let _process_timer = super::super::timer_resolution::ProcessTimer::acquire();` für die gesamte Laufzeit des Streaming-Workers halten. `screen_launch.rs` bleibt unverändert (`Ä-03`).
- **Abhängigkeiten:** Keine.
- **Prüfbares Ergebnis:** Unter Windows liefert `ProcessTimer::acquire()` auf `windows-2025` einen aktiven `TimerPeriod` (`period_ms() >= 1`, kein Wanduhr-Schwellentest); `Condvar::wait_timeout` im fensterlosen Worker wird auf ~1 ms statt ~15,625 ms gerastert.

### Meilenstein M2 — Phasenjagd-freie Aufnahmetaktung ohne Doppelabholung, `exact_frame`-Sofortweckung, `timeout_ms`-Aufrundung und Aufnahmefaden-Zähler (`Ä-05`, `Ä-06`, `Ä-07`, `F-02`–`F-04`, `N-01`, `N-08`, `N-09`)

- **Betroffene Dateien:**
  - `native/crates/engine/src/screen/os/windows/dxgi_wait.rs`
  - `native/crates/engine/src/screen/os/windows/capture_thread.rs`
  - `native/crates/engine/src/screen/os/windows/capture_thread_slot.rs` *(neu, per `#[path = "capture_thread_slot.rs"] mod slot;` in `capture_thread.rs` eingebunden)*
  - `native/crates/engine/src/screen/os/windows/capture_source.rs`
  - `native/crates/engine/src/screen/os/windows/bildkette_capture_task_tests.rs`
  - `native/crates/engine/src/screen/os/windows/bildkette_capture_phase_task_tests.rs` *(neu, per `#[cfg(test)] #[path = ...]` in `capture_source.rs` eingebunden)*
- **Konkrete Änderungen:**
  1. **Modultrennung und Zähler (`capture_thread_slot.rs`, `N-09`):** `Meta`, `Slot` (`fresh`, `last`, `paused`, `error`, `reading`, `active`, `stop`, `renew`, `published`, `cadence`, `meta` sowie neu `open_poll: bool` und `taken_at: Option<Instant>`), `Shared`, `lock`, `wait`, `release`, `publish` und die sitzungsbezogenen Atomzähler `CaptureCounters` (`acquires`, `frames`, `empty_polls`, `active: AtomicBool`, beim `start()` eines neuen `ThreadedGrabber` auf `0` zurückgesetzt und aktiviert) wandern nach `capture_thread_slot.rs`.
  2. **Priorität, Weckung und `taken_at`-Vermerk (`capture_thread.rs`, `N-01`, `Ä-07`):**
     - Am Anfang von `run(...)` (`capture_thread.rs:211`) `crate::screen::os::worker_thread::raise_priority();` aufrufen.
     - In `ThreadedGrabber::capture_picture` (`:433`): Sei `poll_at = Instant::now()`. `slot.cadence.record(poll_at);` wird eingetragen. Entnimmt `slot.fresh.take()` sofort ein bereitstehendes Bild (`:440`), setzt es `slot.open_poll = false` und `slot.taken_at = Some(poll_at)` (damit `run()` diesen Poll-Zeitpunkt an `schedule.served(poll_at)` meldet und ein Poll bei `due + ε` keine zweite Abholung auslöst, `N-01`). Ist `slot.fresh` dagegen `None`, setzt es `slot.open_poll = true` und ruft (falls `!slot.reading`) `self.shared.changed.notify_all()`, sodass ein in `idle()` schlafender Aufnahmefaden sofort aufwacht; kehrt `capture_picture(false)` in `:457` mit `SourcePicture::Unchanged` zurück, zählt `empty_polls` um 1 hoch.
     - In `ThreadedGrabber::exact_frame` (`:374`, `Ä-07` / `F-04`): Direkt beim Eintritt in die Warteschleife `slot.open_poll = true;` setzen und `self.shared.changed.notify_all();` aufrufen, damit `screen-capture` sofort das nächste Kompositorbild mit `d3d_input::request_exact()` abholt, statt erst bis `MAX_BLOCK` (`100 ms`) zu schlafen; die bestehende `renew`-Erneuerung nach `MAX_BLOCK` bei stillem Bildschirm (`:392-397`) bleibt unverändert erhalten.
     - Vor jedem `grabber.capture_waiting_picture(...)` (`:265`) zählt `acquires` um 1 hoch und `slot.open_poll` wird beim Start der Abholung zurückgesetzt (trifft während der Abholung ein neuer Poll ein, setzt dieser `open_poll` wieder); in `publish` bei `Ok(SourcePicture::Frame(_))` (`:179`) zählt `frames` um 1 hoch.
  3. **Takt- und Vorlauflogik ohne Doppelabholung (`dxgi_wait.rs`, `N-01`, `F-03`):**
     - `Schedule` führt neben `costs: [Duration; COSTS]` auch `wake_slop: [Duration; COSTS]` (gemessene Überschreitung `actual_wake.saturating_duration_since(planned_wake)` aus `idle`), sodass `lead(&self)` `max_cost.saturating_add(max_wake_slop).min(MAX_INTERVAL)` liefert (`Ä-05`).
     - Vor jedem `schedule.step(...)`-Aufruf übernimmt `run()` ein etwaiges `slot.taken_at.take()` in `schedule.served(taken_at)`.
     - `Schedule::step(&self, now: Instant, cadence: &Cadence, open_poll: bool) -> Step`:
       - Ist `open_poll == true`, gibt `step` **sofort** den Zweig „late“ mit `due = last` zurück: `Step::Acquire { wait: interval.min(MAX_BLOCK), due: Some(last) }` — niemals `Step::Sleep`! **Die Bedingung `served < last` entfällt gemäß `N-01` ersatzlos**, sodass nach einem bereits durch `fresh.take()` bedienten Poll bei `due + ε` niemals eine zweite Abholung für denselben Takt ausgelöst wird.
       - Ist `open_poll == false`, berechnet `step` wie bisher `due` aus `last + interval` unter Anhebung über `[self.served, open_after]` und klemmt den Vorlauf auf `lead = self.lead().min(interval)` (damit `start = due - lead` auch bei einer Weckverspätung `> interval` nie vor `self.served` fällt); gilt `due <= now`, greift `Step::Acquire`, andernfalls `Step::Sleep((start - now).min(MAX_BLOCK))` vor `start = due - lead` bzw. die reguläre Vorlauf-Abholung `Step::Acquire` in `[start, due)`.
       - `schedule.served(due)` wird nach einem veröffentlichten Bild sowie nach einer regulär über mindestens `1 ms` ohne neues Kompositorbild abgelaufenen Abholung (`Ok(SourcePicture::Unchanged)`) aufgerufen.
     - `timeout_ms(wait: Duration) -> u32` rundet jede Dauer `> 0` auf ganze Millisekunden auf (`F-03`): `if wait.is_zero() { 0 } else { u32::try_from(wait.as_nanos().div_ceil(1_000_000)).unwrap_or(u32::MAX) }`.
- **Abhängigkeiten:** M1.
- **Prüfbares Ergebnis:**
  - `bildkette_task_win_capture_schedule_reads_before_due` in `bildkette_capture_task_tests.rs` ist auf die erweiterte `step`-Signatur angepasst und grün.
  - Neue deterministische Tests in `bildkette_capture_phase_task_tests.rs`:
    - (a) Phasenjagd- und Jitter-Simulation **mit** eingetragenen 13,158-ms-Verbraucher-Polls gegen (1) 15,625-ms-Weckraster ohne `ProcessTimer` (liefert `118` von `120` Abholungen in `cycles - 4..=cycles`, während `wake_slop` auf `interval` sättigt — phasenjagd- und doppelabholungsfrei statt `1–4` vor M2), (2) 1-ms-Aufrundung + 0–1 ms Weckverspätung mit `ProcessTimer` (`120 == 120` ab Zyklus 1, belegt den Zusatznutzen von M1) und (3) Verbraucher-Poll-Jitter von `±1 ms` um `due` (`N-01`, `120 == 120` ohne Doppelabholung), jeweils mit `timeout_ms >= 1`;
    - (b) `timeout_ms`-Grenzwerttest (`0 ns -> 0`, `1 ns -> 1`, `499 µs -> 1`, `1 ms -> 1`, `1_001 µs -> 2`);
    - (c) `exact_frame`-Sofortweckung geprüft über **beobachtbaren Zustand** ohne wacklige Zeitschranke (`N-08`): Ein im Fake-Grabber bereitgestelltes exaktes Bild wird über den `open_poll`-Weckpfad abgeholt (`acquires` gestiegen, exaktes CPU-Bild geliefert, `reopened == 0` / kein `renew` ausgelöst), während sämtliche W1-Tests in `bildkette_w1_thread_task_tests.rs` (einschließlich `renew` nach `MAX_BLOCK` auf stillem Bildschirm) unverändert grün bleiben.

### Meilenstein M3 — Periodische Teilstufen-Zeitmessung innerhalb von `encode_us` im Worker-Protokoll (`Ä-08`, `F-06`)

- **Betroffene Dateien:**
  - `native/crates/engine/src/screen/os/windows/mf_encoder.rs`
  - `native/crates/engine/src/screen/os/windows/mf_encoder_restart.rs`
  - `native/crates/engine/src/screen/os/windows/mf_encode_trace.rs` *(neu, per `#[path = "mf_encode_trace.rs"] mod trace;` in `mf_encoder.rs` eingebunden)*
  - `native/crates/engine/src/screen/os/shared/host_worker_encode.rs`
  - `native/crates/engine/src/screen/os/shared/host_worker_encoding.rs`
- **Konkrete Änderungen:**
  1. `EVENT_DEADLINE = Duration::from_secs(2)` (`mf_encoder.rs:63`), `EVENT_POLL` (`:65`) und `amf_encode.rs` bleiben **vollständig unverändert**.
  2. `mf_encode_trace.rs` nimmt das ausgelagerte `await_input` sowie einen leichtgewichtigen Ringpuffer (64 Proben, ohne Heap-Allokation im Frame-Pfad) für die vier Teilstufen von `AsyncEncoder::encode_once` (`mf_encoder.rs:281-348`) auf:
     - `need_input_us` (`await_input`),
     - `sample_submit_us` (`gpu.sample` / `mf_capture_media::input_sample` + `ProcessInput`),
     - `have_output_us` (Wartezeit in `next_event` bis `Event::HaveOutput`),
     - `process_output_us` (`mf_capture_output::process_output` + `append_unit_sample` + `finish`).
     Alle 120 kodierten Bilder (höchstens einmal alle 5 s) gibt `trace` eine kompakte Diagnosezeile mit Nearest-Rank-`p50`/`p95` auf `stderr` (das Host-Protokoll `host_worker_log.rs`) aus.
  3. In `host_worker_encode.rs` wandert `deliver(...)` (`:248-268`) nach `host_worker_encoding.rs` (hält `host_worker_encode.rs` unter 480 Zeilen), und `encode` protokolliert `prepare_owned_us` gedrosselt mit, sobald `encode_us >= 8_000 µs` auftritt.
- **Abhängigkeiten:** Keine.
- **Prüfbares Ergebnis:** Deterministischer Unit-Test für `mf_encode_trace` prüft Perzentilberechnung, Drosselung (keine Einzelbild-Flut) und Rücksetzung; `EVENT_DEADLINE` bleibt exakt `2 s`.

### Meilenstein M4 — `TCP_NODELAY` und gebündeltes `write_relay` auf dem Loopback-IPC (`Ä-14`, behebt U4)

- **Betroffene Dateien:**
  - `native/crates/engine/src/daemon/os/shared/ipc_listener.rs`
  - `native/crates/engine/src/daemon/os/shared/ipc_listener_tests.rs`
  - `native/crates/engine/src/daemon/os/shared/ipc_proof.rs`
  - `native/crates/engine/src/daemon/os/shared/ipc_protocol_screen_relay.rs`
- **Konkrete Änderungen:**
  1. In `ipc_listener.rs:134` (`accept_loop`, direkt im Zweig `Ok((stream, peer)) =>` vor `admit(stream, peer)`) `let _ = stream.set_nodelay(true);` setzen (deckt sowohl den Haupt-Daemon-Listener als auch den Fensterkanal in `ipc_window_channel.rs:123` ab).
  2. In `ipc_proof.rs:167` (`connect_with_token`, direkt nach `TcpStream::connect_timeout`) `let _ = stream.set_nodelay(true);` setzen (deckt sämtliche IPC-Clients einschließlich `ipc_window_channel.rs:321` ab).
  3. In `ipc_protocol_screen_relay.rs:123-134` (`write_relay`):
     - Für `payload.len() <= 4096` Kopf (`[tag, len_be[0..4]]`) und Nutzlast in einen Stack-Puffer `[0u8; 5 + 4096]` legen und mit **einem einzigen** `writer.write_all(&buf[..5 + payload.len()])` schreiben.
     - Für `payload.len() > 4096` den vollständigen 5-Byte-Kopf in einem `write_all(&head)` und die Nutzlast im zweiten `write_all(payload)` schreiben (kein 1-Byte-Tag-Write mehr), gefolgt von `writer.flush()`.
- **Abhängigkeiten:** Keine.
- **Prüfbares Ergebnis:** `Write`-Spy-Test in `ipc_protocol_screen_relay.rs` beweist exakt **1** `write`-Aufruf bis `4096 B` und exakt **2** `write`-Aufrufe (erster `5 B`) über `4096 B` bei bytegleicher Rücklesung über `read_relay_budgeted`; Socket-Test prüft `nodelay() == Ok(true)` auf beiden Seiten von `ipc_listener` + `ipc_proof::connect_token`.

### Meilenstein M5 — Risikoarme Entleerung mehrerer Eingabe-Batches in `ViewWidget::flush` (`Ä-12`, `Ä-13`, `N-06`, `O-01`)

- **Betroffene Dateien:**
  - `native/crates/gui/src/app/core/screen_view_widget.rs`
  - `native/crates/gui/src/app/core/screen_input_map.rs` *(Entfernen des unbenutzten `has_backlog`, `O-01`)*
- **Konkrete Änderungen:**
  1. In `screen_view_widget.rs:159-178, 494-496` (als risikoarme Verbesserung ohne vorliegenden Messbeleg für > 256 Einzelereignisse pro Frame, da `screen_input_map.rs` Zeigerbewegungen zusammenfasst) entfällt der Bool-Parameter `all` an `flush(&mut self, session: &ViewerSession)`: Über `let Some(mapper) = self.mapper.as_mut()` entleert `while let Some(batch) = mapper.take_batch()` (`screen_input_map.rs:161`) alle fertigen 256er-Batches direkt in den nichtblockierenden Kanal `session.send(ViewerFrame::Input(batch))` (`N-06`). Sowohl `release_input(&mut self, session: &ViewerSession)` (`:173-178`, nach `mapper.release_all()`) als auch der reguläre Eingabepfad (`:494-496`) rufen `self.flush(session)` auf und leeren damit stets sämtliche fertigen Batches. Netto sinkt `screen_view_widget.rs` von 499 auf ~494 Zeilen.
  2. `screen_d3d11_window.rs` bleibt vollständig unverändert (`Ä-13`).
- **Abhängigkeiten:** Keine.
- **Prüfbares Ergebnis:** Bestehende Eingabe- und Widget-Tests bleiben grün; Zeilenzahl von `screen_view_widget.rs` liegt unter 496 Zeilen.

### Meilenstein M6 — Korrekte `fps_limit`-Rangfolge, rückwärtskompatible `Pong`-Umlaufzeit und unabhängige 1-Hz-Aufnahmefaden-Zähler (`Ä-10`, `Ä-11`, `Ä-15`, `N-02`–`N-05`, `N-07`, `N-09`, `R3-2`)

- **Betroffene Dateien:**
  - `native/crates/engine/src/screen/core/chain_meter.rs`
  - `native/crates/engine/src/screen/core/frame_timing.rs`
  - `native/crates/engine/src/screen/core/metrics.rs`
  - `native/crates/engine/src/screen/core/host_mode.rs`
  - `native/crates/engine/src/screen/core/worker_wire.rs`
  - `native/crates/engine/src/screen/core/worker_request_wire.rs`
  - `native/crates/engine/src/screen/core/bildkette_stats_task_tests.rs`
  - `native/crates/engine/src/screen/core/bildkette_win_fps_stats_task_tests.rs` *(neu, per `#[cfg(test)] #[path = ...]` in `chain_meter.rs` eingebunden, hält `bildkette_stats_task_tests.rs` bei 432 Z. `< 500`)*
  - `native/crates/engine/src/screen/os/mod.rs` *(0 Netto-Zeilen, einzeiliges `pub use` in `:472`)*
  - `native/crates/engine/src/screen/os/windows/chain_facts.rs`
  - `native/crates/engine/src/screen/os/linux_os/chain_facts.rs`
  - `native/crates/engine/src/screen/os/android/chain_info.rs`
  - `native/crates/engine/src/screen/os/shared/host_worker_capture_stage.rs`
  - `native/crates/engine/src/screen/os/shared/host_worker_reader.rs`
  - `native/crates/engine/src/screen/os/shared/host_worker_stream.rs`
  - `native/crates/engine/src/screen/os/shared/bildkette_chain_task_tests.rs` *(499 → 498 Z.)*
  - `native/crates/gui/src/app/core/screen_decode_events.rs`
  - `native/crates/gui/src/app/core/screen_stats_chain.rs`
  - `native/crates/gui/src/app/core/screen_stats_chain_tests.rs`
  - `native/crates/cli/src/cli/screen/output.rs`
  - `native/crates/cli/src/cli/screen/bildkette_bench_tests.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_run.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_epoch.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_json.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_tests.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_delivery_tests.rs`
  - `native/crates/mobile/src/mobile/os/shared/domains/screen_view_rtt_task_tests.rs` *(neu, per `#[cfg(test)] #[path = ...]` in `screen_view.rs:488` eingebunden)*
  - `docs/oberflaechen/bildschirm.md`
- **Konkrete Änderungen:**
  1. **`RateFacts::fps_limit` (`core/chain_meter.rs:105-118`, `Ä-10`):**
     - Verwendet ausschließlich die bestehenden Felder (`sent_fps`, `target_fps`, `capacity_fps`, `wanted_fps`, `back_pressure`) und die vier bestehenden Kennungen (`"source"`, `"link"`, `"encode_time"`, `"viewer"`):
       - Zuerst: `if u64::from(self.sent_fps) * 4 < u64::from(self.target_fps) * 3 { return if self.back_pressure { "link" } else { "source" }; }`
       - Danach: `if self.capacity_fps.is_some_and(|capacity| capacity < self.wanted_fps) { return "encode_time"; }`
       - Sonst: `"viewer"`.
  2. **Umlaufzeit ohne neues Relay-Tag (`Ä-11`, `N-04`, `N-05`, `N-07`):**
     - `core/metrics.rs` ergänzt `pub fn pong_rtt_ms(pong: &Pong, received_us: u64) -> Option<u32>` auf Basis von `ClockSync::on_pong` (gerundet auf Millisekunden, `None` bei rückwärts laufender Uhr).
     - Desktop `gui/src/app/core/screen_decode_events.rs:369` wertet `HostFrame::Pong(pong)` mit `now_us()` aus und schreibt `info.rtt_ms = pong_rtt_ms(&pong, now_us())` (in `new_epoch` wird `info.rtt_ms = None` zurückgesetzt).
     - Android (`N-05`): `ViewSession` erhält `rtt_ms: AtomicU32` mit Kennwert `u32::MAX` für „nicht vorhanden“ (`None`); `begin_connection(&self)` in `screen_view_epoch.rs:15` setzt `self.rtt_ms.store(u32::MAX, Ordering::SeqCst)` zurück; `HostFrame::Pong(pong)` in `screen_view_run.rs:473` speichert `pong_rtt_ms(&pong, now_us())`. `stats_fields(stats: &HostStats, rtt_ms: Option<u32>) -> Value` in `screen_view_json.rs:105-113` schreibt `json!(rtt_ms)` in `"rttMs"` (Kommentar `:105-106` aktualisiert), und alle **vier** Aufrufer werden nachgeführt: `screen_view_run.rs:443` (`session.rtt_ms()`), `screen_view_tests.rs:152` (`None`), `screen_view_tests.rs:433` (`None`) und `screen_view_delivery_tests.rs:45` (`None`).
     - Um `screen_view_tests.rs` (Ist: 500 Z.) unter 500 Zeilen zu senken (`N-04`), zieht `wahlgilt_named_codec_offers_no_tiles_to_the_host` (`:462-500`) unverändert in `screen_view_rtt_task_tests.rs` um, eingebunden auf derselben Modulebene in `screen_view.rs:488`.
  3. **Rückwärtskompatible, bildunabhängige Aufnahmefaden-Zähler (`Ä-15`, `N-02`, `N-03`, `N-07`, `N-09`):**
     - `core/frame_timing.rs` ergänzt in `ChainReport` drei optionale Felder (`#[serde(default, skip_serializing_if = "Option::is_none")]`): `capture_compositor_fps: Option<u32>`, `capture_acquires_fps: Option<u32>`, `capture_empty_polls_fps: Option<u32>` sowie `CaptureThreadTotals { pub acquires: u64, pub frames: u64, pub empty_polls: u64 }`.
     - **Worker-Pipe-Vertrag (`worker_wire.rs`, `worker_request_wire.rs`, `N-02`):**
       - In `worker_wire.rs`: `pub const CAPTURE_COUNTERS: u8 = 31;`, in `tag_limit` (`:95-122`) ausdrücklich `CAPTURE_COUNTERS => Some(24)`, sowie `send_capture_counters(writer: &mut impl Write, totals: CaptureThreadTotals) -> io::Result<()>` (über `write_message(writer, CAPTURE_COUNTERS, &...)`) und `decode_capture_counters(payload: &[u8]) -> io::Result<CaptureThreadTotals>` exakt nach dem Vorbild von `ENCODER_FLOOR` (`:386-395`). `StreamMark::BYTES = 72` bleibt unverändert.
       - In `StreamOrder` / `StreamWire` (`worker_request_wire.rs`): `#[serde(default)] pub capture_counters: bool` (vom neuen Daemon auf `true` gesetzt).
     - **Bildunabhängiger Versand höchstens einmal je Sekunde (`host_worker_capture_stage.rs`, `N-03`, `N-09`):**
       - In `capture_loop` (`host_worker_capture_stage.rs:81-83`, direkt neben `flush_cursor(&shared.output)`) prüft `flush_capture_counters(&shared, &mut last_counters_sent)` in jedem Aufnahmetakt — **unabhängig davon, ob ein Bild kodiert wurde oder `Unchanged` vorlag** — ob `order.capture_counters == true`, mindestens `1 s` seit dem letzten Versand vergangen ist (bzw. noch kein Stand gesendet wurde) und `screen::os::capture_counters()` `Some(totals)` liefert, und sendet dann `CAPTURE_COUNTERS` unter dem `shared.output`-Lock.
       - `host_worker_reader.rs` liest `worker_wire::CAPTURE_COUNTERS` als unaufgeforderten Rahmen ein und stempelt ihn sofort mit seiner Ankunftszeit `arrived_us = now_us()`; `drain_stream_chain` übergibt alle eingetroffenen `(totals, arrived_us)`-Paare an `ChainMeter::on_capture_counters` — sowohl in `host_capture::produce` als auch in `Pipeline::second` (`host_mode.rs:341`), damit Zählerstände auch in Sekunden ohne `produce`-Aufruf (Rückstau/Vorschau) zuverlässig übernommen werden.
       - Gemäß **`R3-2`** (und **`O-06`**) berechnet `ChainMeter::on_capture_counters` aus dem neu eingetroffenen Stand gegenüber dem vorherigen Stand die Differenz per **`saturating_sub`** (robust gegen einen Zähler-Reset auf `0` bei `ThreadedGrabber::start()`, `N-03` / `N-09`) und normiert sie über die tatsächlich verstrichene Ankunftszeit **`Δzähler × 1_000_000 / Δt_µs`**; liegt `Δt_µs > CAPTURE_COUNTERS_STALE_US` (`2,5 s`, etwa nach einer längeren Aufnahmepause), verwirft `on_capture_counters` den veralteten Bezugspunkt (`counters_rates = None`) und setzt den neuen Stand als frischen Ausgangspunkt (`O-06`). `ChainMeter::report_at` zeigt die zuletzt berechneten Raten bis einschließlich `2,5 s` (`CAPTURE_COUNTERS_STALE_US = 2_500_000 µs`) nach dem letzten eingetroffenen Stand an und setzt sie erst nach **mehr als `2,5 s`** ohne Stand (bzw. vor dem zweiten Stand, bei älterem Worker, Linux/Android, Testbild oder pausiertem Stream) auf **`None`** (**`"nicht gemeldet"`**, niemals `0` und niemals ein dauerhaft veralteter Wert, `N-03` / `R3-2`).
     - **Oberflächen und Dokumentation (`N-07`):** `screen_stats_chain.rs` ergänzt `Aufnahme-Takt: Kompositor {frames} B/s, Abholungen {acquires}/s, leere Abfragen {empty}/s` (bzw. `Aufnahme-Takt: nicht gemeldet`), `cli/src/cli/screen/output.rs` hängt `capture_compositor_fps=`, `capture_acquires_fps=`, `capture_empty_polls_fps=` hinten an `chain_text` an (JSON automatisch über `ChainReport`), das Android-Kernereignis `stats` enthält die Werte in `chain` (`camel`), und `docs/oberflaechen/bildschirm.md` dokumentiert die neuen Felder, `fps_limit`, `Umlaufzeit`/`rttMs` sowie ehrlich den Fortbestand der fehlenden Statistik-Anzeige in der Android-Kotlin-App (`:114`).
- **Abhängigkeiten:** M2, M3.
- **Prüfbares Ergebnis:**
  - `bildkette_stats_task_tests.rs`: Mit den Werten aus Primärbeleg A (`wanted_fps: 120, capacity_fps: Some(76), target_fps: 76, sent_fps: 1, back_pressure: false`) liefert `fps_limit()` `"source"`, bei `sent_fps: 76` `"encode_time"` und bei `capacity_fps: Some(140), target_fps: 120, sent_fps: 120` `"viewer"`; der bestehende Test `bildkette_task_stats_limits_name_the_holding_station` bleibt gültig.
  - Roundtrip-Test für `CAPTURE_COUNTERS` über `send_capture_counters` **und `worker_wire::read_message`** (`tag_limit(CAPTURE_COUNTERS) == Some(24)`, `N-02`), Kompatibilitätstest für Alt-Daemon (`capture_counters: false`) und Alt-Worker (kein Stand → `None` / `"nicht gemeldet"`, `N-03`), deterministischer `R3-2`-Test in `bildkette_win_fps_stats_task_tests.rs` für `1,013 s`-Abstände, `2 s`-Lücke ohne `"nicht gemeldet"` und ohne doppelte Rate sowie `> 2,5 s`-Ausbleiben (`None`) samt `saturating_sub`-Test nach Zähler-Reset auf `0` (`N-03` / `N-09`), CLI `chain_text`, Desktop `chain_lines` + `DecodeState`-`Pong`/`new_epoch` sowie `pong_rtt_ms` auf Android (`screen_view_rtt_task_tests.rs`).

---

## 6. Testregister, Remote-Suite, Tor-2-Nachweissignatur und Release (`Ä-15`, `Ä-17`, `N-03`, `N-08`)

### 6.1 Gültiges Registerformat (`docs/tests/register.tsv`) und CI-Regeln (`Ä-17`, `F-08`, `F-09`, `N-04`, `N-08`)

- **Exaktes Schema aus `native/test-register.py:29-31`:**
  `Datei\tTest\tUrteil\tKategorie\tSchützt\tSuite`
  - Jeder neue Test erhält eine Zeile der Form:
    `<relativer Pfad>\t<Testname>\tbehalten\tK5\tWindows-Bildrate-Fix 2026-12-04 (<Meilenstein>): <konkrete geschützte Aussage>\tcrates-task`
  - Bei bestehenden geänderten oder verschobenen Tests (`bildkette_task_win_capture_schedule_reads_before_due`, `bildkette_task_stats_limits_name_the_holding_station`, `screen_task_android_view_bridge_shapes` sowie dem aus `screen_view_tests.rs` nach `screen_view_rtt_task_tests.rs` verschobenen Test `wahlgilt_named_codec_offers_no_tiles_to_the_host`) werden `Datei` bzw. `Schützt` synchron angepasst.
  - Pflichtprüfung vor jedem Commit/Push: `python3 native/test-register.py` (liest ausschließlich Quelltext, startet keinen Compiler).
- **Keine wackligen Wanduhr-Schwellen auf geteilten CI-Runnern (`F-09`, `N-08`):** Kein Test prüft reale Schlaf- oder Fadenlaufzeiten gegen knappe Millisekunden-Obergrenzen; `ProcessTimer` prüft auf `windows-2025` deterministisch `TIMERR_NOERROR` / `period_ms() >= 1`, `exact_frame` prüft beobachtbaren Zustand (`reopened == 0`, geliefertes Bild, `acquires`-Zähler), und alle Phasenjagd-, Jitter-, `fps_limit`-, `write_relay`-, `CAPTURE_COUNTERS`- und `pong_rtt_ms`-Tests arbeiten mit expliziten `Instant`/`u64`-Werten ohne echte Wartezeiten.

### 6.2 Erwartete Nachweissignatur für Tor 2 (ohne Release-Blockade gemäß `AGENTS.md`, `Ä-15`, `N-01`, `N-03`)

Mit der doppelabholungsfreien Taktung (`N-01`) und dem bildunabhängigen 1-Hz-Zählerversand (`N-03`) trennt die neue Zeile `Aufnahme-Takt` alle drei Betriebszustände eindeutig:

| Zustand | `Kompositor` (`B/s`) | `Abholungen` (`/s`) | `gesendet` (`B/s`) | `begrenzt durch` |
|---|---|---|---|---|
| **Vor dem Fix (Phasenjagd bei bewegtem Inhalt)** | hoch (unabgeholt) / `≈ 1–4` | `≈ 1–4` (leere Abfragen `≈ 72–75/s`) | `≈ 1–4` | fälschlich `Kodierzeit` |
| **Nach dem Fix, bewegter Inhalt (Modellprognose)** | `≈ Ziel` | `≈ Ziel` | `≈ Ziel` (zunächst ~76 B/s, bei sinkender `encode_us < 8,3 ms` selbstnachführend bis 120 B/s) | `Kodierzeit` (< Wunsch) oder `Wunsch des Betrachters` |
| **Nach dem Fix, ruhiger Bildschirm** | `≈ 0` | `≈ Takt` | `≈ 0` | `Quelle` |

Zusätzlich erwartet bei Tor 2: `Latenz p95 < 50 ms` (statt `161 ms`), `Umlaufzeit` als reale Millisekundenzahl (statt `– ms`) und verzögerungsfreie Eingabesteuerung. Nach abgeschlossenem Vier-Augen-Diff-Review (Tor 2) und grünem Remote-Lauf von `.github/workflows/crates-task.yml` folgt unmittelbar genau ein vollständiger Release-Lauf über `.github/workflows/release.yml` mit der `main`-SHA; ein mangels Live-Windows-Paar nicht auf Hardware ausgeführter Praxistest blockiert das Release niemals (`AGENTS.md`) und wird ehrlich im Abschlussbericht vermerkt.

---

## 7. Abgleichmatrix aller Prüfpunkte aus Runde 1 (`Ä-01`–`Ä-17`) und Runde 2 (`N-01`–`N-09`)

| Punkt | Prio | Einarbeitung in dieser finalisierten Fassung |
|---|---|---|
| `Ä-01`..`Ä-17` | P0–P2 | Vollständig erhalten wie in Runde 2 bestätigt (Abschnitte 2 bis 6). |
| **`N-01`** | **P0 (Auflage)** | M2 & Abschnitt 3.1/3.2: Bedingung `served < last` in `Schedule::step` ersatzlos gestrichen; Zweig „late“ wird ausschließlich durch `open_poll` (und `due <= now`) ausgelöst; `fresh.take()` vermerkt den entnehmenden Poll-Zeitpunkt für `schedule.served(...)`; Test M2 (a) prüft `±1 ms` Poll-Jitter auf exakt 1 `Acquire` je Verbraucherzyklus. |
| **`N-02`** | **P1 (Auflage)** | M6.3 & Abschnitt 4.1: `CAPTURE_COUNTERS => Some(24)` in `worker_wire::tag_limit` (`worker_wire.rs:95-122`), `write_message`/`decode_capture_counters` analog `ENCODER_FLOOR` und Roundtrip-Test über `worker_wire::read_message` festgelegt. |
| **`N-03`** | **P1 (Auflage)** | M6.3 & Abschnitt 4.2/6.2: Bildunabhängiger Versand `flush_capture_counters` höchstens 1×/s direkt aus `host_worker_capture_stage::capture_loop` (`:81-83`, neben `flush_cursor`); Differenz per `saturating_sub`; Sekunde ohne Stand liefert `None` (`"nicht gemeldet"`), niemals `0` oder Alt-Wert. |
| `N-04` | P2 | Abschnitt 4.3 & M6.2: `screen_view_rtt_task_tests.rs` wird in `screen_view.rs:488` eingebunden (`488 → 491 Z.`), sodass `super::codecs::codec_args` im verschobenen Test unverändert auflöst. |
| `N-05` | P2 | Abschnitt 4.3 & M6.2: Alle vier Aufrufer von `stats_fields` inkl. `screen_view_delivery_tests.rs:45` benannt; `rtt_ms` in `ViewSession` threadsicher als `AtomicU32` (`u32::MAX` = `None`) für `begin_connection(&self)` spezifiziert. |
| `N-06` | P2 | M5: Exakte Bezeichner `self.mapper`, `mapper.take_batch()` und `release_input` (`screen_view_widget.rs:159-178`) eingesetzt. |
| `N-07` | P2 | Abschnitt 4.2 & M6.3: Ehrlich abgegrenzt, dass das Android-Kernereignis `stats` die Werte bereitstellt, die Kotlin-App (`bildschirm.md:114`) aber weiterhin keine Statistik-Ansicht rendert. |
| `N-08` | P2 | M2 Prüfergebnis (c) & Abschnitt 6.1: `exact_frame`-Sofortweckung wird über beobachtbaren Zustand (`reopened == 0`, geliefertes Bild, `acquires`-Zähler) statt über eine Zeitschranke geprüft. |
| `N-09` | P2 | Abschnitt 4.1 & M2/M6: Annahme „ein aktiver `ThreadedGrabber` je `screen-host-worker`-Prozess“ analog `capture_facts()` benannt, Reset bei `start()` und `saturating_sub` festgelegt. |
| **`R3-2`** | **P1 (Freigabevorgabe R3)** | M6 & Abschnitt 3.3/4.2: Ratenberechnung über `Δzähler × 1_000_000 / Δt_µs` anhand der Daemon-Ankunftszeit `now_us()`, `"nicht gemeldet"` (`None`) erst nach `> 2,5 s` (`> 2_500_000 µs`), `drain_chain` zusätzlich in `Pipeline::second` und deterministischer Test für `1,013 s`-Abstände, `2 s`-Lücke und `> 2,5 s`-Ausbleiben umgesetzt. |

---

## 8. Umsetzungsstand, Tor-2-Abweichungen (`A-01`–`A-11`) und behobene Tor-2-Befunde (2026-12-04)

**Status: Tor 2 abgenommen nach Behebung von `B-01` bis `B-03` (einschließlich Einarbeitung von `O-01`, `O-02`, `O-05` und `O-06`; siehe [`vier-augen-umsetzung-review.md`](vier-augen-umsetzung-review.md) Abschnitte 1, 2, 4 und 6).**

### 8.1 Umgesetzte Meilensteine M1 bis M6

- **M1 (`ProcessTimer`):** Vollständig umgesetzt in `os/windows/timer_resolution.rs`, `os/shared/timer_resolution_other.rs` und `os/shared/host_worker_run.rs` (`os/mod.rs` 482 Z., 0 neue Zeilen) inkl. Windows-Test `win_fps_fix_task_process_timer_acquires_and_nests_cleanly`.
- **M2 (Phasenjagd-freie Aufnahmetaktung, `Slot`, `exact_frame`, Zähler):** Vollständig umgesetzt in `dxgi_wait.rs` (inkl. `lead = self.lead().min(interval)`), `capture_thread_slot.rs`, `capture_thread.rs` (inkl. Borrow-Fix `B-01` in `exact_frame`), `capture_source.rs`, `bildkette_capture_task_tests.rs` und `bildkette_capture_phase_task_tests.rs` (inkl. `O-05`: 250-ms-Takt `> MAX_BLOCK` im Rahmen von `MAX_INTERVAL = 1 s`).
- **M3 (Teilstufenmessung Kodierer):** Vollständig umgesetzt in `mf_encode_trace.rs`, `mf_encoder.rs` und `mf_encoder_restart.rs` (`EVENT_DEADLINE = 2 s` und `amf_encode.rs` unverändert) sowie `host_worker_encode.rs` und `host_worker_encoding.rs`.
- **M4 (`TCP_NODELAY` & gebündeltes `write_relay`):** Vollständig umgesetzt in `ipc_listener.rs`, `ipc_proof.rs`, `ipc_listener_tests.rs` (inkl. `nodelay().ok()`-Fix `B-02`) und `ipc_protocol_screen_relay.rs`.
- **M5 (`ViewWidget::flush`):** Vollständig umgesetzt in `screen_view_widget.rs` und `screen_input_map.rs` (unbenutztes `has_backlog` entfernt gemäß `O-01`; `screen_d3d11_window.rs` unverändert).
- **M6 (einschließlich `R3-2`, `O-06` und `Pipeline::second`-`drain_chain`):** Vollständig umgesetzt über `core/` (`frame_timing.rs`, `chain_meter.rs` mit Verwerfen von `counters_prev` bei `Δt > 2,5 s` gemäß `O-06`, `host_mode.rs`, `metrics.rs`, `worker_wire.rs`, `worker_request_wire.rs`, `bildkette_stats_task_tests.rs`, `bildkette_win_fps_stats_task_tests.rs`), `os/` (`mod.rs`, `windows/chain_facts.rs`, `linux_os/chain_facts.rs`, `android/chain_info.rs`, `host_worker_capture_stage.rs`, `host_worker_reader.rs`, `host_worker_stream.rs`, `bildkette_chain_task_tests.rs`), Desktop (`screen_decode_events.rs`, `screen_stats_chain.rs`, `screen_stats_chain_tests.rs`), CLI (`cli/src/cli/screen/output.rs`, `bildkette_bench_tests.rs`), Android (`screen_view.rs`, `screen_view_run.rs`, `screen_view_epoch.rs` mit `pub(in super::super)` gemäß `B-03`, `screen_view_json.rs`, `screen_view_tests.rs`, `screen_view_delivery_tests.rs`, `screen_view_rtt_task_tests.rs`), [`docs/oberflaechen/bildschirm.md`](../../oberflaechen/bildschirm.md) und [`docs/tests/register.tsv`](../../tests/register.tsv).

### 8.2 In Tor 2 geprüfte und freigegebene Abweichungen (`A-01` bis `A-11`)

- **`A-01` (M3):** `mf_encoder_restart.rs` ruft beim System-Memory-Neustart `self.trace.reset()` auf (in M3-Dateiliste nachgetragen; verhindert Einmischen alter Proben).
- **`A-02` (M3):** `log_slow_encode` liegt in `host_worker_encoding.rs` (hält `host_worker_encode.rs` bei 479 Z.) und gibt neben `prepare_owned_us` auch `encode_us` und `convert_us` gedrosselt aus.
- **`A-03` (M4):** Der `TCP_NODELAY`-Socket-Test liegt in `ipc_listener_tests.rs` (in M4-Dateiliste nachgetragen).
- **`A-04` (M2):** `capture_picture` ruft `notify_all` nur beim Übergang `open_poll: false → true` auf (vermeidet redundante Weckaufrufe).
- **`A-05` (M2):** `exact_frame` hält `open_poll = true` über die gesamte Warteschleife und setzt es an jedem Ausgang (`Err`, `Frame`, `Paused`, Fristende) sauber auf `false`.
- **`A-06` (M2):** `ThreadedGrabber::command` setzt bei `reset == true` (`reopen`, Deaktivieren) auch `open_poll` und `taken_at` zurück.
- **`A-07` (M2):** `deactivate_counters()` deaktiviert die Atomzähler bei fehlgeschlagenem Thread-Start sowie in `ThreadedGrabber::drop` nach `join` (`None` statt eingefrorener Alt-Werte).
- **`A-08` (M6):** `on_capture_counters` behält bei `Δt = 0` die bestehende Rate mit neuem Zeitstempel bei; die Leser-Warteschlange in `host_worker_reader.rs` ist auf 8 Einträge begrenzt.
- **`A-09` (M6):** In `bildkette_chain_task_tests.rs` wurden zwei Doc-Kommentare einzeilig gefasst, um mit `capture_counters: false` bei 498 Zeilen (`< 500`) zu bleiben.
- **`A-10` (Dateigrößen):** Reale Zeilenzahlen liegen in allen berührten/neuen `.rs`-Dateien unter `500 Zeilen` (`<= 498`, `mf_encoder.rs` `496 Z.`, `capture_thread.rs` `403 Z.`, `bildkette_capture_phase_task_tests.rs` `362 Z.`, `host_mode.rs` `416 Z.`, `host_pipeline_actor_wait.rs` `245 Z.`, `bildkette_chain_credit_task_tests.rs` `202 Z.`) und unter `50 KiB` (Maximum `20 007 B`).
- **`A-11` (Tor-2-Status):** Die drei in Tor 2 gefundenen Kompilierbefunde (`B-01` Borrow in `capture_thread.rs`, `B-02` `nodelay().ok()` in `ipc_listener_tests.rs`, `B-03` Sichtbarkeit `pub(in super::super)` in `screen_view_epoch.rs`) sowie die Qualitätskorrekturen `O-01` (`has_backlog` entfernt), `O-02` (`rustfmt`-konforme Formatierung aller sechs Stellen), `O-05` (255-ms-Takt `> MAX_BLOCK` in Test (c)) und `O-06` (Verwerfen von `counters_prev` nach `> 2,5 s` Pause) sind vollständig behoben.

### 8.3 Automatisch aufgenommene und behobene Befunde aus Remote-Suite-Lauf `47392223559` (`windows-2025`, 2026-12-04)

1. **Neu gefundener Produktfehler bei `Snapshot`-Überholung nach `gop.finish()` (`screen_task_ipc_still_snapshot_roundtrip` in `node_screen_still_tests.rs:132`):**
   - **Ursache:** In `Pipeline::snapshot_epoch` (`core/host_capture_snapshot.rs:171-180`) wird nach vollständigem Schreiben des Standbilds `gop.finish()` aufgerufen und `Ok(())` zurückgegeben. Fiel ein `interrupt()` (z. B. `watch_route()`-Routenwechsel auf Loopback) in das schmale Zeitfenster zwischen `gop.finish(); Ok(())` und `PipelineActor::settle` (`core/host_pipeline_actor_wait.rs:54-81`), überschrieb `settle` bei `overtaken == true` bisher auch `WorkCompletion::Snapshot(Ok(()))` pauschal mit `WorkCompletion::Snapshot(Err(Interrupted))` und reihte `self.job_snapshot` erneut in `self.pending.snapshot` ein. Dadurch sendete der Host dasselbe `640×360`-Standbild ein zweites Mal vor der nächsten `320×180`-Anforderung des Betrachters.
   - **Behebung & Test:** In `PipelineActor::settle` (`host_pipeline_actor_wait.rs:56-65`) bleibt `ok @ WorkCompletion::Snapshot(Ok(())) => ok` bei `overtaken == true` unverändert erhalten und wird **nicht** erneut eingereiht; ausschließlich `WorkCompletion::Snapshot(Err(_))` wird bei `overtaken == true` auf `Err(Interrupted)` abgebildet und über `self.pending.snapshot = self.job_snapshot.take()` wiederholt. Abgesichert durch den deterministischen Unit-Test `win_fps_fix_task_overtaken_snapshot_requeues_only_on_error_not_after_finish` in `core/bildkette_chain_credit_task_tests.rs` (sowohl für `Err(_)` als auch für `Ok(())` mit und ohne bereits wartende Folgeanforderung).
2. **Präzisierung der `Grid15Ms625`-Aussage in `win_fps_fix_task_capture_schedule_defeats_phase_chase_and_jitter` (`os/windows/bildkette_capture_phase_task_tests.rs:145-169`):**
   - Ohne `ProcessTimer` ist ein Weckquant des groben Systemrasters (`15,625 ms`) länger als das Bildintervall bei 76 B/s (`13,158 ms`), sodass in den ersten Zyklen bis zur Sättigung von `wake_slop` auf `interval` genau zwei Zyklen übersprungen werden (`118` von `120` Abholungen statt `1–4` vor M2, ohne Phasenjagd und ohne Doppelabholung). Mit aktivem `ProcessTimer` (M1, `HighRes1Ms` und `PollJitter1Ms`) werden ab Zyklus 1 exakt `120` von `120` Abholungen erreicht. Der Test prüft nun beides explizit (`(cycles - 4..=cycles).contains(&grid_acquires)` / `118` für `Grid15Ms625` sowie `120 == 120` für `HighRes1Ms` und `PollJitter1Ms`).
