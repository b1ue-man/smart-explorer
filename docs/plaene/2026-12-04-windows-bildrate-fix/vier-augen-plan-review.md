# Vier-Augen-Prüfprotokoll zum Action Plan „Windows-Bildrate“ (Tor 1)

Prüfgegenstand: [`plan.md`](plan.md) und [`windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) (beide unversioniert im Arbeitsbaum, Basis-Commit `4364530c` auf `main`) · Prüfer: unabhängiger Zweitprüfer, nicht der Autor des Plans

| Runde | Datum | Geprüfte Fassung | Ergebnis |
|---|---|---|---|
| 1 | 2026-12-04 | Erste Fassung (M1–M7) | Keine Freigabe; 17 Änderungen (Ä-01 bis Ä-17) und 10 Befunde (F-01 bis F-10). Das vollständige Protokoll steht unverändert in **Anhang A**. |
| 2 | 2026-12-04 | Überarbeitete Fassung (M1–M6, 342 Zeilen) und überarbeitete Referenz (74 Zeilen) | Freigabe mit drei Auflagen (N-01 bis N-03) und sechs Korrekturen (N-04 bis N-09), Abschnitt R2-1 |
| 3 | 2026-12-04 | Endfassung (M1–M6, 363 Zeilen) | **Abschließende Freigabe zur Umsetzung**, mit einer verbindlichen Umsetzungsvorgabe für M6 (R3-2), Abschnitt R3-1 |

Schreibumfang beider Runden: ausschließlich diese Datei. `plan.md`, die Referenz und sämtlicher Quellcode blieben unverändert.

Methode in Runde 2: Jeder Punkt Ä-01 bis Ä-17 und F-01 bis F-10 und jeder neue Planbestandteil wurde gegen den Quelltext auf `4364530c` gehalten. Geprüft wurden außerdem die bestehenden Tests, das Schema in `native/test-register.py`, die Oberflächen in `docs/oberflaechen/bildschirm.md` und die Android-App (`android/app/src/main`). Grenzen der Prüfung: Nach `AGENTS.md` wurde lokal nichts gebaut, kompiliert oder getestet, und es gab keine Windows-Messung. Aussagen zur Wirkung sind aus Code und Statistikwerten hergeleitet und als Modellrechnung gekennzeichnet.

---

## R3-1. Abschließendes Abnahmeurteil (Runde 3)

> [!IMPORTANT]
> **Freigabe zur Umsetzung von M1 bis M6.** Tor 1 ist damit abgeschlossen.
>
> - Die drei Auflagen N-01, N-02 und N-03 sowie die Korrekturen N-04 bis N-09 sind vollständig und widerspruchsfrei in `plan.md` eingearbeitet (Abschnitt R3-2).
> - Die Prüfung der Endfassung ergab einen weiteren Fehler in der Berechnung der neuen Statistikzeile „Aufnahme-Takt“ (R3-2). Er betrifft nur die Anzeige, kein bestehendes Verhalten.
> - **R3-2 ist Teil dieser Freigabe:** Die Vorgabe ist bei der Umsetzung von M6 einzuhalten und in Tor 2 nachzuweisen. Nach der Plan-Regel „weitere gefundene Fehler werden automatisch aufgenommen“ braucht das keine weitere Planrunde.
> - Eine Beobachtung zum Prüfmaß der Abholungen (R3-3) erfordert keine Planänderung, nur eine Toleranz in Tor 2.
>
> **Zerstörungsfreiheit:** Nach dieser Prüfung beschädigt der Plan keines der Teilsysteme aus der Pflichtliste. Die Bewertung aus R2-5 gilt unverändert, jetzt ohne Vorbehalt, weil N-01, N-02 und N-04 eingearbeitet sind.
>
> **Wirksamkeit** (Modellrechnung, keine Hardwaremessung):
> - M2 hebt die Bildrate bei bewegtem Inhalt von 1–4 B/s auf die Zielrate, zunächst etwa 76 B/s.
> - M4 baut die Verzögerung von Bild und Steuerung ab (`Latenz p95` von 161 ms auf unter 50 ms erwartet).
> - Die neue Zeile „Aufnahme-Takt“ macht die Begrenzungsstelle sichtbar. Für den ruhigen Bildschirm gilt das nur zusammen mit R3-2.
>
> Grenzen dieser Prüfung wie bisher: Es wurde lokal nichts gebaut und nichts getestet (`AGENTS.md`), und es gab keine Windows-Messung. Geprüft wurde statisch: `python3 native/test-register.py` läuft auf dem Ist-Stand fehlerfrei durch (Rückgabewert 0).

## R3-2. Nachprüfung N-01 bis N-09 und neuer Befund

| Punkt | Urteil | Beleg in der Endfassung |
|---|---|---|
| N-01 | erledigt, widerspruchsfrei | `served < last` ist ersatzlos gestrichen (Plan 3.1 U1, 3.2, M2 Nr. 3). Der Zweig „late“ wird nur durch `open_poll` ausgelöst. Eine bediente Abfrage hinterlegt ihren Zeitpunkt (`fresh.take()` → `taken_at` → `schedule.served(taken_at)`). Weil dieser Zeitpunkt gleich `cadence.last` ist, liegt der nächste Fälligkeitszeitpunkt `last + interval` immer danach. Ein Poll bei `due + ε` löst also keine zweite Abholung aus. Der Test M2 (a)(3) prüft ±1 ms Jitter. Die F-10-Aussage ist angepasst und stimmt jetzt. |
| N-02 | erledigt | `CAPTURE_COUNTERS => Some(24)` in `tag_limit`, Helfer nach dem Vorbild von `ENCODER_FLOOR`, Roundtrip über `read_message` (M6 Nr. 3). Tag 31 ist frei (`worker_wire.rs:44-82`, `worker_capture_wire.rs:15-21`). |
| N-03 | erledigt, mit Fehler R3-2 | Die Zähler werden unabhängig von gesendeten Bildern aus `capture_loop` neben `flush_cursor` versandt, die Differenz gesättigt gebildet, `None` statt 0. Die Zeitbasis der Ratenrechnung ist fehlerhaft, siehe R3-2. |
| N-04 | erledigt | Die neue Testdatei wird aus `screen_view.rs` eingebunden, dort steht das bestehende `#[path = "screen_view_tests.rs"]` in Zeile 487. Dadurch löst `super::codecs` unverändert auf. Tabelle 4.3: 488 → 491 Zeilen. |
| N-05 | erledigt | Alle vier Aufrufer genannt. `AtomicU32` mit `u32::MAX` als „nicht vorhanden“. `json!(None)` ergibt `null`, deshalb bleibt die Prüfung `rttMs` ist null in `screen_view_tests.rs:168` gültig. |
| N-06 | erledigt | `self.mapper`, `take_batch()`, `release_input` richtig benannt. |
| N-07 | erledigt | Plan 4.2 grenzt sauber ab: Werte im Android-Kernereignis, keine Anzeige in der Kotlin-App. Die Nachführung von `bildschirm.md:114` ist vorgesehen. |
| N-08 | erledigt | `exact_frame` wird über beobachtbaren Zustand geprüft (`acquires`, geliefertes CPU-Bild, kein `renew`). |
| N-09 | erledigt | Die Annahme „ein `ThreadedGrabber` je Worker“ ist benannt, Zurücksetzen bei `start()`, gesättigte Differenz. |
| Register | richtig | Die Testnamen `bildkette_task_win_capture_schedule_reads_before_due` (`register.tsv:2293`), `screen_task_android_view_bridge_shapes` (`:4205`) und `wahlgilt_named_codec_offers_no_tiles_to_the_host` (`:4210`) gibt es. Für die geänderten und verschobenen Tests ändert der Plan nur `Datei` und `Schützt`. Die bestehenden Kategorien (`K5`, `K4`, `K1`) bleiben, das ist zulässig. |

**R3-2 (neuer Befund, verbindliche Umsetzungsvorgabe für M6, Prio P1) — Zeitbasis der Raten in der Zeile „Aufnahme-Takt“.**

Was der Plan vorsieht:
- Der Worker sendet die Zähler, sobald „mindestens 1 s seit dem letzten Versand“ vergangen ist. Geprüft wird das in jedem Aufnahmetakt (Plan M6, Zeile 313).
- Der Daemon bildet je `Pipeline::second` die Differenz zum „Vorsekundenstand“ und zeigt `None`, wenn in der Sekunde kein Stand kam (Zeile 315).

Warum das falsch rechnet:
1. Wegen des Taktrasters ist der tatsächliche Sendeabstand 1 s plus bis zu ein Takt, bei 76 B/s also etwa 1,000–1,013 s. Er läuft deshalb gegen das 1-s-Raster des Daemons auseinander.
2. Nach dieser Rechnung (Modell) bleibt dadurch etwa alle 77 s eine Daemon-Sekunde ohne Stand. Die Zeile springt dann für eine Sekunde auf „nicht gemeldet“.
3. Die folgende Differenz umfasst etwa 2 s und zeigt die **doppelte** Rate.

Dasselbe tritt nach jeder Pause der Aufnahmestufe auf, etwa bei `quiet` oder einer Wartezeit auf eine Bestellung. Bestehendes Verhalten ist nicht betroffen, aber die neue Statistik zeigt zeitweise falsche Werte und verfälscht die Nachweissignatur aus Plan 6.2.

Vorgabe für die Umsetzung, ohne Änderung von Architektur, Tag oder Rahmengröße:
- Die Rate wird **über die tatsächlich vergangene Zeit** zwischen zwei Ständen berechnet: `Δzähler × 1 000 000 / Δt_µs`.
- `Δt` stammt entweder aus der Ankunftszeit der beiden Stände im Daemon (`now_us()` beim Lesen in `host_worker_reader.rs`) oder aus einem Zeitstempel des Workers. Ein Zeitstempel ist im bestehenden 24-Byte-Format nicht enthalten; dann wäre die Rahmengröße zu ändern. Deshalb wird die Ankunftszeit empfohlen.
- „nicht gemeldet“ erscheint erst, wenn **länger als 2,5 s** kein Stand eingetroffen ist, nicht schon nach einer Sekunde ohne Stand.
- Zusätzlicher deterministischer Test in M6: Stände mit 1,013 s Abstand und eine Lücke von 2 s liefern immer die richtige Rate pro Sekunde und kein „nicht gemeldet“. Erst nach mehr als 2,5 s ohne Stand erscheint `None`.

## R3-3. Beobachtung ohne Planänderung

**Prüfmaß „Abholungen = Verbraucherzyklen“.** Der Test M2 (a) prüft die reine `Schedule`-Logik und kann das deterministisch verlangen. Im echten Zusammenspiel der Fäden gibt es ein schmales Fenster: Ein Poll fällt zwischen den Beginn einer geplanten Abholung und `reading = true`. Er setzt dann `open_poll`, und nach der Veröffentlichung folgt eine zweite Abholung. `release()` verwirft dabei das ältere, nicht genommene Bild. Das ist funktional korrekt (die Grenze von zwei Bildern bleibt), aber nicht immer genau eine Abholung je Zyklus.

Für die Nachweissignatur in Tor 2 gilt deshalb: Abholungen ≈ Ziel, mit einem kleinen Überschuss. Erst ein Verhältnis Abholungen / gesendet nahe 2 wäre ein Befund.

---

## R2-1. Abnahmeurteil Runde 2

> [!IMPORTANT]
> **Freigabe zur Umsetzung unter drei Auflagen (N-01, N-02, N-03).** Diese drei Punkte müssen vor dem ersten Code-Commit in `plan.md` stehen. Danach ist keine weitere Vollprüfung nötig: Es genügt der Abgleich dieser drei Stellen im Plan, auch im Rahmen von Tor 2.
>
> - Alle 17 Änderungen aus Runde 1 sind sachlich eingearbeitet, 16 davon vollständig.
> - Ä-05 (Aufnahmetaktung) enthält eine neue Bedingung, die je Takt eine überflüssige zweite Abholung auslöst (N-01).
> - Ä-15 (neue Aufnahmezähler) braucht zwei Präzisierungen: die Größengrenze im Leseweg des Daemons (N-02) und die Lieferung der Zähler, wenn kein Bild gesendet wird (N-03).
> - Die übrigen Befunde N-04 bis N-09 sind Kompilier- oder Schreibkorrekturen. Sie gefährden kein bestehendes Verhalten: Ein Versäumnis fällt spätestens im Remote-Lauf von `crates-task.yml` als Kompilier- oder Testfehler auf. Sie werden bei der Umsetzung erledigt und in Tor 2 abgehakt.
>
> Nach Einarbeitung der Auflagen führt der Plan nach dieser Prüfung zu keinem neuen Fehler und beschädigt kein bestehendes Teilsystem aus der Pflichtliste (Abschnitt R2-5).
>
> Wirksamkeit:
> - Die Bildrate wird durch M2 von 1–4 B/s auf die Zielrate gehoben, zunächst etwa 76 B/s. Das ist eine Modellrechnung, nicht gemessen.
> - Die Verzögerung bei Bild und Steuerung (`Latenz p95 161 ms`) wird durch M4 abgebaut.

---

## R2-2. Nachprüfung der Änderungen Ä-01 bis Ä-17

| Punkt | Urteil | Beleg in der überarbeiteten Fassung und Gegenprüfung am Code |
|---|---|---|
| Ä-01 | erledigt | Plan 2.1/2.2: Beleg B ist als Umschreibung ohne Primärquelle eingeordnet, der Scheinbeweis ist gestrichen. `HostStats.fps = self.second_frames` (`core/host_mode.rs:347`) und `dropped_before_encode` (`:350`) sind richtig zitiert. Der Primärbeleg A stimmt mit dem Screenshot überein. |
| Ä-02 | erledigt | M1: `ProcessTimer` mit `Option<TimerPeriod>` + `honour_timer_resolution()` in `timer_resolution.rs`, leerer Typ in `timer_resolution_other.rs`. Beide sind schon über `os/mod.rs:312-318` eingebunden, `mod.rs` wird nicht berührt. Der Aufruf in `host_worker_run::run()` (`:177`) nach dem Abzweig für Abfragen ist richtig gesetzt. |
| Ä-03 | erledigt | `screen_launch.rs` bleibt unverändert. |
| Ä-04 | erledigt | Referenz §1 Zeile 15 und §2-Folgerung sind korrigiert (Rust 1.75, PR #116461). Plan 2.3 Nachweis 2 nennt die 12,9 ms richtig als offen. U8 ist gestrichen. |
| Ä-05 | **erledigt bis auf N-01** | `Slot`-Felder, `capture_thread_slot.rs` als Untermodul von `capture_thread.rs`, `raise_priority()`, `wake_slop` im Vorlauf, `timeout_ms` per `div_ceil`: alles richtig. Die Auslösebedingung des Zweigs „late“ enthält aber zusätzlich `self.served.is_none_or(\|served\| served < last)` (Plan Zeile 201). Folge siehe N-01. |
| Ä-06 | erledigt | Bestandstest wird angepasst (nicht „bleibt grün“). Der neue Phasenjagd-Test mit eingetragenen Polls gegen beide Weckraster kommt in die neue Datei `bildkette_capture_phase_task_tests.rs`, eingebunden in `capture_source.rs` (402 → ~405 Zeilen). |
| Ä-07 | erledigt | `exact_frame` setzt `open_poll` und ruft `notify_all`. `renew` nach `MAX_BLOCK` bleibt (`capture_thread.rs:392-397`). Zum Testverfahren siehe N-08. |
| Ä-08 | erledigt | `EVENT_DEADLINE = 2 s` und `amf_encode.rs` bleiben unverändert. Gedrosselte Teilmessung in `mf_encode_trace.rs`. `deliver` (`host_worker_encode.rs:248-268`) wandert in das bestehende Untermodul `host_worker_encoding.rs` (eingebunden in `:341-342`), damit wird `host_worker_encode.rs` (499 Zeilen) entlastet. |
| Ä-09 | erledigt | Das frühere M4 (NVENC) ist gestrichen. Für den Fall eines späteren Belegs ist „Sitzung zerstören, neu öffnen ohne LTR“ vorgesehen. |
| Ä-10 | erledigt | `fps_limit` mit den echten Feldern und Kennungen. Gegenprüfung der Bestandstests: `bildkette_task_stats_limits_name_the_holding_station` (Grundwerte `sent = target = 60`, `capacity 90`) liefert in neuer Reihenfolge weiter `viewer`, `encode_time`, `source`, `link`. `bildkette_task_stats_fields_complete_with_synthetic_source` (`:149`, `viewer`) bleibt gültig. `fps_limit` wird nur angezeigt (GUI `screen_stats_chain.rs:20-37`, CLI `output.rs:233`), keine Steuerentscheidung hängt daran. |
| Ä-11 | **erledigt bis auf N-04/N-05** | Kein neues Relay-Tag. Die Pings laufen dauerhaft im Takt `PING_INTERVAL` (`core/viewer_client_tasks.rs:255-274`), der `Pong` kommt als `RELAY_HOST` beim Betrachter an (`screen_ipc_relay_loop.rs:104-109`). Die Desktop-Stelle (`screen_decode_events.rs:369`) und die Android-Stelle (`screen_view_run.rs:473`) sind richtig benannt. `now_us()` ist die Wanduhr (`gop_stream.rs:99-104`). |
| Ä-12 | erledigt bis auf N-06 | M5 ist als risikoarm ohne Messbeleg gekennzeichnet. |
| Ä-13 | erledigt | `screen_d3d11_window.rs` bleibt unverändert. |
| Ä-14 | erledigt | `ipc_listener.rs:134` (`accept_loop`, wird auch vom Fensterkanal genutzt, `ipc_window_channel.rs:123`) und `ipc_proof.rs:167` (`connect_with_token`). Alle Clients gehen über `connect` → `connect_token` → `connect_with_token` (`ipc_proof.rs:121-136`). Damit sind beide Richtungen der Bild-, Eingabe- und Steuerverbindung abgedeckt. |
| Ä-15 | **erledigt bis auf N-02/N-03/N-07** | Zähler über `ChainReport` mit `serde(default, skip_serializing_if)`, also verträglich mit älteren Gegenstellen: `ChainReport` hat kein `deny_unknown_fields` (`frame_timing.rs:128-141`). Der Worker-Pipe-Rahmen 31 wird nur auf Anforderung gesendet; Tag 31 ist frei (`worker_wire.rs:44-82`, `worker_capture_wire.rs:15-21`). `StreamWire` hat kein `deny_unknown_fields` (`worker_request_wire.rs:60-74`). Die CLI hängt Felder hinten an, wie bisher üblich (zuletzt `delivery`/`measured_*`, `output.rs:240-247`), so bleibt die Präfixprüfung `bildkette_bench_tests.rs:58` gültig. |
| Ä-16 | erledigt | Tabelle 4.3 ist vollständig und stimmt mit `wc -l` auf `4364530c` überein. Ergänzung nötig, falls N-04 wie empfohlen gelöst wird: `screen_view.rs` 488 → ~491 Zeilen. |
| Ä-17 | erledigt bis auf N-08 | Registerschema `Datei⇥Test⇥Urteil⇥Kategorie⇥Schützt⇥Suite` mit `behalten`/`K5`/`crates-task` stimmt mit `native/test-register.py:28-30` überein. |

## R2-3. Nachprüfung der Befunde F-01 bis F-10

| Befund | Urteil | Bemerkung |
|---|---|---|
| F-01 | erledigt | Referenz §1/§2 korrigiert |
| F-02 | erledigt | Neue Testdatei, Bestandstest angepasst |
| F-03 | erledigt | `div_ceil`-Aufrundung, `Duration::ZERO` → 0 |
| F-04 | erledigt | Siehe Ä-07 |
| F-05 | erledigt | Durch Verzicht auf ein neues Relay-Tag vermieden |
| F-06 | erledigt | Teilmessung M3 |
| F-07 | erledigt | Tabelle 4.3 |
| F-08 | erledigt | Registerschema korrigiert |
| F-09 | erledigt bis auf N-08 | Kein Wanduhr-Schwellentest für `ProcessTimer`; das `exact_frame`-Kriterium in M2 (c) ist aber eine Zeitschranke (N-08) |
| F-10 | dokumentiert, richtig | Keine Änderung. Wegen N-01 tritt der Randfall in der vorliegenden Fassung **häufiger** statt seltener auf; mit der Korrektur nach N-01 gilt die Aussage im Plan wieder. |

---

## R2-4. Neue Befunde in Runde 2

| ID | Prio | Fundort | Befund und Auswirkung | Notwendige Korrektur im Plan |
|---|---|---|---|---|
| **N-01** | **P0 (Auflage)** | Plan M2, Zeile 201/202, `dxgi_wait.rs` (`served` wird auf den **geplanten** Zeitpunkt `due` gesetzt, `:98-102`) | Die zusätzliche Bedingung `served < last` löst nach jeder bedienten Abfrage eine zweite Abholung aus, wenn der Poll des Verbrauchers auch nur minimal nach dem geplanten Zeitpunkt kommt. Bei `Takt-Abweichung p50 0,9 ms` ist das etwa jeder zweite Takt, und nach einer Abholung im Zweig „late“ jeder folgende. Ablauf:<br>1. Der Poll bei `due + ε` nimmt das Bild P1.<br>2. `last > served` löst eine sofortige Abholung P2 aus.<br>3. Danach ist `served = last`, also geplante Abholung vor dem nächsten Poll. `release()` (`capture_thread.rs:156-165`) verwirft P2 ungenutzt und setzt `last = None`.<br>Folgen: doppelte GPU-Umwandlung je Takt; der neue Zähler zeigt `Abholungen ≈ 2 × gesendet`, das verfälscht die Nachweissignatur aus Plan 6.2; F-10 tritt häufiger auf. Die Funktion bleibt korrekt (`CaptureGrant`: zwei Bilder bleiben die Obergrenze), aber die Spezifikation erzeugt neue Ineffizienz und falsche Statistik. | Der Zweig „late“ wird **nur** durch `open_poll` ausgelöst, also wenn ein Poll kein frisches Bild vorfand oder `exact_frame` wartet. Die Bedingung `served < last` entfällt ersatzlos. Optional: Beim Entnehmen eines Bildes (`fresh.take()`) die Zeit des entnehmenden Polls als bedient vermerken. Ergänzung im Test M2 (a): genau **eine** Abholung je Verbraucherzyklus, auch bei Poll-Jitter von ±1 ms um `due`. |
| **N-02** | **P1 (Auflage)** | `core/worker_wire.rs:95-121` (`tag_limit`), `:127, :174` | Jeder vom Daemon gelesene Rahmen braucht einen Eintrag in `tag_limit`. Ein unbekanntes Tag wird als `invalid("unknown host process frame")` abgelehnt, und die Verbindung zum Worker bricht ab. Der Plan nennt nur „liest analog zu `ENCODER_FLOOR`“ in `host_worker_reader.rs`, nicht `tag_limit`. | In M6 ausdrücklich `CAPTURE_COUNTERS => Some(24)` in `tag_limit` ergänzen und die vorhandenen `write_message`/`decode_*`-Helfer nach dem Vorbild von `ENCODER_FLOOR` (`:386-395`) verwenden. Der geplante Roundtrip-Test muss über `read_message` laufen, nicht nur über den Decoder. |
| **N-03** | **P1 (Auflage)** | Plan M6, Zeile 292 (Senden in `deliver` vor `send_mark`) | Die Zähler kommen nur mit einem **gesendeten Bild** an. Auf einem ruhigen Bildschirm oder bei der Phasenjagd in Sekunden ohne Bild gibt es keinen neuen Stand. Wie die Sekundendifferenz dann aussieht (alter Wert, 0 oder „nicht gemeldet“), ist nicht festgelegt. Gerade der Zweck von Ä-15 ist es aber, einen ruhigen Bildschirm (Kompositor 0, leere Abfragen ≈ Takt) vom Fehler zu unterscheiden. | Die Zähler unabhängig von gesendeten Bildern höchstens einmal je Sekunde aus der Aufnahmestufe senden. Vorbild ist `flush_cursor` (`host_worker_capture_stage.rs:81-83`), dessen Rahmen der Daemon schon als unaufgeforderten Rahmen liest (`host_worker_reader.rs:129-133`). Die Differenz wird gesättigt gebildet (`saturating_sub`), weil `start()` die Zähler bei einem neuen `ThreadedGrabber` auf 0 setzt. Eine Sekunde ohne Stand zeigt „nicht gemeldet“, nicht 0. |
| N-04 | P2 | Plan 4.3 Zeile 162, M6 (`screen_view_rtt_task_tests.rs` „eingebunden in `screen_view_json.rs`“) | Der zu verschiebende Test `wahlgilt_named_codec_offers_no_tiles_to_the_host` nutzt `super::codecs::codec_args` (`screen_view_tests.rs:462ff.`). Im Untermodul `json_shapes` zeigt `super` auf eine andere Ebene, der Test kompiliert dort nicht unverändert. | Die neue Testdatei wie `screen_view_tests.rs` aus `screen_view.rs` einbinden (`:487`; 488 → ~491 Zeilen, in Tabelle 4.3 nachtragen), oder die Pfade im Test anpassen. |
| N-05 | P2 | M6, Signaturänderung `stats_fields(&stats, rtt_ms)` | Es gibt vier Aufrufer: `screen_view_run.rs:443`, `screen_view_tests.rs:152`, `:433` und **`screen_view_delivery_tests.rs:45`**. Den letzten führt der Plan nicht auf. | `screen_view_delivery_tests.rs` in die Dateiliste von M6 aufnehmen. `rtt_ms` in `ViewSession` threadsicher speichern, zum Beispiel als `AtomicU32` mit Kennwert für „nicht vorhanden“, weil `begin_connection(&self)` (`screen_view_epoch.rs:15`) über eine geteilte Referenz arbeitet. |
| N-06 | P2 | Plan M5, Zeile 248 | `self.capture.next_batch()` gibt es nicht. Tatsächlich heißt es `self.mapper` mit `take_batch()` (`screen_view_widget.rs:159-170`, `screen_input_map.rs:161`). `release_input` ruft bisher `flush(session, true)` (`:177`) und muss beim Entfall des Parameters weiter alles leeren. | Bezeichner korrigieren. `release_input` ausdrücklich nennen. |
| N-07 | P2 | Plan 4.2 Zeile 143 (Android) | Die Felder kommen im Android-Kernereignis `stats` an. Die Android-App zeigt aber bisher weder `chain`-Statistik noch `rttMs` an: Kein Kotlin-Verbraucher liest `rttMs` oder `fpsLimit`, nur `virtualDisplay`, `rateCeilingKbps` und `delivery` (`ScreenSession.kt:172-173`, `ScreenViewDelivery.kt:35`). `docs/oberflaechen/bildschirm.md:114` hält das ausdrücklich fest („Android zeigt die neuen Statistikwerte nicht“). Die Formulierung „voller Gleichstand“ trifft für die Android-Oberfläche also nicht zu. | Plan 4.2 und die Nachführung von `bildschirm.md` ehrlich formulieren: Die Werte stehen im Android-Kernereignis bereit, eine Anzeige in der App gibt es weiterhin nicht. Diese bestehende Lücke wird durch den Plan weder größer noch kleiner. Eine Anzeige in der App ist eine eigene Oberflächenentscheidung. |
| N-08 | P2 | Plan M2 Prüfergebnis (c), Plan 6.1 Zeile 311 | „`exact_frame` ohne `MAX_BLOCK`-Wartezeit“ ist eine Zeitschranke in einem Test mit Fäden. Sie widerspricht der eigenen Regel „ohne echte Wartezeiten“ (F-09). | Das Ergebnis über einen beobachtbaren Zustand prüfen (Abholung ausgelöst, `renew` nicht gesetzt, Zähler `acquires` gestiegen) statt über die Dauer. Wird doch eine Dauer geprüft, dann nur mit großem Abstand, zum Beispiel unter 10 × `MAX_BLOCK`. |
| N-09 | P2 | Plan 4.1/M6 | `screen::os::capture_counters()` liest globale Zähler, nach dem Muster von `capture_facts()` (`os/windows/chain_facts.rs:14`). Das setzt wie bisher einen Aufnahmefaden je Worker-Prozess voraus. | Annahme im Plan benennen. Die Zähler beim `start()` eines neuen `ThreadedGrabber` zurücksetzen, die Differenz gesättigt bilden (siehe N-03). |

---

## R2-5. Zerstörungsfreiheit je Teilsystem (überarbeitete Fassung, mit Auflagen)

| Teilsystem | Urteil | Begründung |
|---|---|---|
| Desktop Duplication / Windows Graphics Capture | ohne neue Fehlergefahr | `capture_dxgi.rs` und `capture_wgc.rs` bleiben unverändert. Ein Update nur für den Zeiger kehrt unter 1 ms zurück und zählt nicht als bedient; `AcquireNextFrame` blockiert ereignisgesteuert, deshalb entsteht keine Leerlaufschleife. Auf ruhigem Bildschirm wartet der Faden fast durchgehend in `AcquireNextFrame`. Befehle (`reopen`, `set_capture_active`) warten höchstens bis zum Ende einer solchen Abholung, also höchstens ein Intervall statt bisher `MAX_BLOCK`. |
| GPU-/CPU-Pfad, `CaptureGrant` | ohne neue Fehlergefahr (mit N-01) | Höchstens zwei Quellbilder (`release()` unverändert). Ohne N-01 doppelte Umwandlung je Takt (Ineffizienz, kein Speicherbruch) |
| `exact_frame` / `reopen` | ohne neue Fehlergefahr | `request_exact`, `renew` und `command` bleiben unverändert. Die W1-Tests bleiben maßgeblich. |
| B-36, Media Foundation, NVENC, AMF, OpenH264, Kacheln | ohne neue Fehlergefahr | Keine Änderung im Kodierer außer einer gedrosselten Protokollzeile. `EVENT_DEADLINE = 2 s` bleibt. |
| Loopback-IPC und Authentifizierung | ohne neue Fehlergefahr | `TCP_NODELAY` ändert kein Byte auf dem Draht. `write_relay` schreibt bytegleich. Der Proof-Handshake profitiert mit. |
| Worker-Pipe (Daemon ↔ Worker) | ohne neue Fehlergefahr (mit N-02) | Rahmen 31 nur auf Anforderung. Ohne Eintrag in `tag_limit` würde die Verbindung zum Worker abbrechen. |
| Netz (STATS, Gegenstellen anderer Versionen) | ohne neue Fehlergefahr | Optionale Felder. JSON-Zuwachs ≈ 100 B bei `MAX_CONTROL_BYTES = 64 KiB` (`wire.rs:71`) |
| Gleichstand der Oberflächen | ohne neue Fehlergefahr (mit N-07) | Desktop und CLI zeigen Zeile und Felder. Android erhält die Werte im Kernereignis, die App zeigt sie nicht an (bestehend, dokumentiert). MCP über die CLI (`se`) |
| Schichtgrenzen `core/` und `os/shared/` | eingehalten | `pong_rtt_ms` und `fps_limit` in `core/` ohne OS-Bezug. `ProcessTimer` und `capture_counters` über bestehende `#[path]`/`cfg_attr`-Paare (`os/mod.rs:312-318, 468-472`). Die Exportzeile `pub use chain_facts::{capture_counters, capture_facts, capture_fallback_bits};` bleibt unter 100 Zeichen, also einzeilig. |
| Dateigrößen | eingehalten (mit N-04) | Alle berührten Dateien bleiben unter 500 Zeilen. Die größte Byte-Zahl liegt unter 21 KiB. |
| Linux und Android | ohne neue Fehlergefahr | `capture_counters()` liefert dort `None` → „Aufnahme-Takt: nicht gemeldet“. Die geänderte Ursache bei `fps_limit` gilt plattformgleich. |
| `register.tsv`, `crates-task.yml` | eingehalten (mit N-08) | Schema richtig. Verschobene und geänderte Tests sind benannt. |

## R2-6. Wirksamkeit und Nachweis an den Statistikfeldern

- **Bildrate:** M2 beseitigt die Phasenjagd. Jeder Poll, der kein frisches Bild vorfindet, löst sofort eine Abholung aus. Zusammen mit M1 (Weckraster ~1 ms) und dem Vorlauf mit gemessener Weckverspätung liegt das Bild in der Regel vor dem nächsten Poll bereit.
  - Erwartet bei bewegtem Inhalt (Modellrechnung): `gesendet ≈ Ziel`, zunächst 76 B/s. Die Rate führt sich bis 120 B/s selbst nach, wenn der Median der Kodierzeit unter 8,3 ms fällt (`rate_cadence.rs:125-127`).
  - Ob die 12,9 ms Kodierzeit unter Last sinken, ist offen (M3 misst es). Auch ohne Sinken ist der Schritt von 1–4 auf etwa 76 B/s eine Steigerung um mehr als das Zwanzigfache.
- **Verzögerung:** M4 entfernt das Zusammenspiel von Nagle und verzögerter Bestätigung auf beiden Richtungen der lokalen Verbindung. Erwartet: `Latenz p95` sinkt von 161 ms auf die Summe der Stationen (< 50 ms), und Eingaben kommen ohne diese Verzögerung an.
- **Nachweis an den Statistikfeldern:** Nur mit N-01 und N-03 trägt die neue Zeile „Aufnahme-Takt“ die Unterscheidung aus Plan 6.2. Zu erwarten sind dann:

  | Zustand | Kompositor | Abholungen | gesendet |
  |---|---|---|---|
  | Vor dem Fix | hoch | ≈ 1–4 | ≈ 1–4 |
  | Nach dem Fix, bewegter Inhalt | ≈ Ziel | ≈ Ziel | ≈ Ziel |
  | Ruhiger Bildschirm | ≈ 0 | ≈ Takt (Abholversuche) | ≈ 0 |

  Bei einem ruhigen Bildschirm zeigt „begrenzt durch“ künftig `Quelle`.
- Eine Hardwaremessung ist nach `AGENTS.md` keine Release-Voraussetzung. Fehlt sie, ist das im Release-Bericht als ungeprüft auszuweisen.

---

# Anhang A — Protokoll Runde 1 (unverändert)

> [!NOTE]
> Stand von Runde 1. Die Abschnittsnummern 1 bis 10 und die Fundstellen beziehen sich auf die erste Planfassung.

## 1. Abnahmeergebnis

> [!IMPORTANT]
> **Keine Freigabe in der vorliegenden Fassung. Der Plan muss vor Umsetzungsbeginn geändert werden** (Änderungsliste in Abschnitt 9, Punkte Ä-01 bis Ä-17).
>
> Die Kernursache U1 (Phasenjagd des Aufnahmefadens) ist im Code belegt und erklärt die 1–4 B/s vollständig. Die Meilensteine M2 und M5 sind wirksam und notwendig. Mehrere andere Teile des Plans beruhen aber auf Code, den es nicht gibt (`SessionTimer::acquire()`, `slot.dropped`, `Command::Exact`, `pacer_dropped_frames`, `EVENT_WAIT = 500 ms`, `windows/mod.rs`). Eine Begründung (U2) ist für den eingesetzten Rust-Stand widerlegt. Drei Maßnahmen würden bestehendes Verhalten verändern oder beschädigen, wenn man sie wie geschrieben umsetzt:
> - M3 senkt die Ereignisfrist des MFT von 2 s auf 500 ms.
> - M7 führt ein neues Relay-Tag ein, das ein älterer Betrachter als Fehler behandelt und dann die Sitzung beendet.
> - M6.2 kann die Fensteraktivierung des Betrachters unterdrücken.
>
> Außerdem nennt der Plan für das Testregister falsche Spaltenwerte (`Status = active`), die `native/test-register.py` ablehnt.

Freigabefähig wird der Plan, wenn alle Punkte der Priorität **P0** und **P1** aus Abschnitt 9 eingearbeitet sind. Danach genügt eine kurze Nachprüfung der geänderten Abschnitte.

---

## 2. Prüfung der Belege (Statistikwerte)

| Punkt | Befund | Folge für den Plan |
|---|---|---|
| Angehängter Screenshot `1b18d3f1-…-142009.png` | Gesichtet. Er zeigt **HEVC**: `NVIDIA HEVC Encoder MFT`, `FFmpeg hevc [D3D11VA]`, `2284×1428 @ 1 B/s gesendet`, `Bildrate 76 von 120 B/s, begrenzt durch Kodierzeit`, `Verworfen 166`, `Latenz p50 28 ms, p95 161 ms`, `Gastgeber Kodierung p50 12.9 ms, p95 26.0 ms`, `Takt-Abweichung p50 0.9 ms`, `Records sofort gelesen (unter 0,2 ms) 1/s (36 gesamt)`. Der Plan ordnet den Screenshot richtig als Beleg A ein. | Der Ergebnisauftrag zu diesem Review schreibt dem Screenshot H.264-Werte zu. Das ist falsch und betrifft nicht den Plan. |
| Beleg B („H.264, Media Foundation“) | Zu Beleg B gibt es keine Primärquelle. Sein Wortlaut entspricht **keinem** Format des aktuellen Codes: `Empfangen: 2 B/s (Ziel 76)`, `Gezeigt:`, `(Wunsch 120)`, `4 vor Kodierung`, Doppelpunkt-Schreibweise. Geprüft: `gui/src/app/core/screen_stats_chain.rs:116-121` liefert „Bildrate {target} von {wanted} B/s, begrenzt durch …“, `screen_flow.rs:184` liefert „Records sofort gelesen (unter 0,2 ms) …“. | **Ä-01:** Beleg B ist als Umschreibung ohne Primärquelle zu kennzeichnen. Der Schluss „in **beiden** Belegen identisch, also bewiesen“ (Nachweis 1, `p50 = 12.9`, `p95 = 26.0`, `76`) ist zu streichen. Stimmen zwei Werte überein, die wahrscheinlich aus derselben Quelle umgeschrieben wurden, ist das kein zweiter Beleg. |
| `1 B/s gesendet` gegen `empfangen 4/s` (A) | Die Zahlen widersprechen sich, vermutlich wegen unterschiedlicher Mittelungsfenster: Der Gastgeber berechnet die Rate aus `STATS`, der Betrachter aus `screen_flow::Rate`. Die Gleichsetzung im Plan („1–4 B/s gesendet = 2–4 B/s empfangen“, Abschnitt 2.2 Punkt 2) ist so nicht belegt. | Ä-01: Den Widerspruch benennen. Für den Ausschluss von Netzverlust genügen die UDP-Zähler (`0`) und `Verworfen beim Betrachter 0`. |
| `Wiederholt gezeichnet 0` (A) gegen `2457` (B) | Der Plan erklärt den Unterschied mit „Texturpfad in Beleg B“. Beleg B nennt aber selbst `Anzeige: Direct3D 11 · Pfad: Direkt`. Die Erklärung widerspricht also ihrem eigenen Beleg. | Ä-01: Die Erklärung entfernen oder als ungeklärt kennzeichnen. Für die Bildrate spielt der Wert keine Rolle. |

---

## 3. Gegenprüfung der Ursachen U1 bis U8

Urteilsstufen: **bestätigt** (Code belegt Mechanismus und Wirkung) · **teilweise** (Mechanismus belegt, Begründung oder Fundstellen falsch) · **unbelegt** (kein Code- oder Messbeleg) · **widerlegt** (Code oder Laufzeitvertrag widerspricht).

### U1 — Phasenjagd des Aufnahmefadens: **bestätigt (Kern)**, Teile der Begründung **falsch**

Belegt (Fundstellen auf `4364530c`):
- Der Verbraucher-Poll `ThreadedGrabber::capture_picture(false)` ruft bei **jedem** Poll `slot.cadence.record(Instant::now())` auf (`os/windows/capture_thread.rs:433`). Ein leerer Poll liefert `SourcePicture::Unchanged` zurück (`:452-458`) und weckt den Aufnahmefaden **nicht**: Es gibt kein `notify` auf diesem Pfad.
- `Schedule::step` (`os/windows/dxgi_wait.rs:106-153`) legt `due = cadence.last + interval` fest. Weil `cadence.last` immer der jüngste Poll ist, liegt `due` immer in der Zukunft. Die Untergrenzen `served` und `open_after = now − interval` (`:122-136`) heben `due` nur an, solange `due <= floor` gilt. Gegen das Vorrücken durch leere Polls helfen sie nicht.
- Für `Step::Sleep` wartet der Aufnahmefaden in `Condvar::wait_timeout` (`capture_thread.rs:100-109`, `idle` `:147-152`). Unter Windows wird daraus `SleepConditionVariableSRW` mit einer Millisekunden-Frist. Ohne eigene Timerauflösung im Prozess wird diese Frist auf das Systemraster von etwa 15,6 ms gerundet.
- `timeout_ms` schneidet ab statt aufzurunden (`dxgi_wait.rs:157-159`, `wait.as_millis()`): Jede Wartezeit unter 1 ms wird zu `AcquireNextFrame(0)` (`capture_dxgi.rs:326`).
- Der Aufnahmefaden `screen-capture` ruft `raise_priority()` nicht auf (`capture_thread.rs:210-281`). Die Stufe `screen-worker-capture` ruft es auf (`os/shared/host_worker_capture_stage.rs:12`).
- Der Worker-Prozess startet mit `CREATE_NO_WINDOW` (`os/windows/worker_job.rs:60`). `timeBeginPeriod` wird nur in `SessionTimer::start` gehalten (`timer_resolution.rs:147-153`). Dieses läuft im Daemon über `core/host_session_clock.rs:31`. Im Worker gibt es keinen Aufruf.
- Ein bestehender Test deckt den Fehler nicht ab: `bildkette_task_win_capture_schedule_reads_before_due` (`os/windows/bildkette_capture_task_tests.rs:125-178`) prüft das „Verschlafen“ bei `ms(33)`, ohne dass die Polls bei 20 und 30 in die `cadence` eingetragen werden. Gerade dieses Eintragen verschiebt im Echtbetrieb `due` nach vorn.

Modellrechnung (Annahme: GPU-Umwandlung `lead ≈ 0,2–0,9 ms`, Verbrauchertakt `T = 13,158 ms` bei 76 B/s, Weckraster 15,625 ms, der Bildinhalt ändert sich): Der Aufnahmefaden erfasst nur, wenn ein Weck-Tick in das Fenster `[due − lead, due)` fällt. Erwartete Treffer pro Sekunde ≈ 64 · lead / T ≈ **1,0–4,4 B/s**. Das passt zu `1 B/s gesendet` und `4/s empfangen`.

Was in der Begründung des Plans falsch ist:
- **„`slot.dropped` (`capture_thread.rs:367`) zählt beim Aufbau auf 166“: widerlegt.** `Slot` hat kein Feld `dropped` (`capture_thread.rs:71-88`). „Verworfen“ zählt `state.dropped += 1` in `host_worker_capture_stage.rs:44-49`. Dort ersetzt ein neu aufgenommenes Bild ein Bild, das in der Stufe noch auf den Kodierer wartet. Richtige Erklärung für die 166: Während der Kodierer beim Aufbau blockiert ist (Öffnen, erste Bilder), nimmt die Stufe weiter im Takt auf. Nach jedem Verwerfen ist `refresh = true` (`:53-56`), deshalb liefert die nächste Aufnahme `slot.last` erneut als Bild (`capture_thread.rs:454-456`), auch ohne neues Kompositorbild. Im Dauerbetrieb kommen nur 1–4 Bilder pro Sekunde, der Kodierer ist frei, „Verworfen“ steigt nicht mehr. Das stützt U1 sogar, nur über einen anderen Zähler als den, den der Plan nennt.
- **„`Command::Exact` und `Command::Reopen` wecken die Condvar sofort“ (Matrix 4.1): widerlegt.** Es gibt kein `Command`-Enum. `exact_frame` (`capture_thread.rs:359-408`) wartet bis zu `MAX_BLOCK`. Erst dann setzt es `renew` und ruft `notify_all`. `reopen` läuft über `ThreadedGrabber::command` (`:303-327`).
- **„Latenz p95 161 ms entsteht durch Alterung im Slot“: unbelegt.** `capture_ts_us` wird beim Poll der Stufe gestempelt (`host_worker_capture_stage.rs:141`), nicht bei der Aufnahme durch den Kompositor. Alterung im Slot geht deshalb nicht in „Latenz“ ein. Wahrscheinlicher ist U4 (Abschnitt U4).
- Abweichende Fundstellen: `host_worker_run.rs:171` ist `run()` in `:177`. `capture_thread.rs:334` ist nicht `wait_timeout`, das steht in `:106`. `daemon/os/shared/screen_host_run.rs:151` gibt es nicht. `SessionTimer` startet in `core/host_session_clock.rs:31`.

### U2 — 250-µs-Abfrageschleife im MFT als Ursache für 12,9 ms Kodierzeit: **widerlegt** (für den eingesetzten Rust-Stand)

- Seit **Rust 1.75** (rust-lang/rust PR #116461) nutzt `std::thread::sleep` unter Windows einen Waitable Timer mit `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`. `sleep(250 µs)` schläft dann etwa 0,25–1 ms, nicht 15,6 ms. Das CI baut mit dem stabilen Werkzeugsatz aus `.github/actions/native-setup`. Lokal ist `rustc 1.75.0` installiert, also mindestens dieser Stand. Die Referenz [`windows-takt-mft-nvenc-2026-12-04.md`](../../refs/windows-takt-mft-nvenc-2026-12-04.md) §1 behauptet in Zeile 15 das Gegenteil („nicht für `std::thread::sleep`“). **Sie ist an dieser Stelle zu korrigieren** (Ä-04). `Condvar::wait_timeout` (SRW) bleibt dagegen gerastert. Das betrifft U1, nicht U2.
- Der Plan nennt eine Frist von 500 ms (`EVENT_WAIT`) und `keep_late` in `mf_encoder.rs:281, 315`. Tatsächlich gilt `EVENT_DEADLINE = 2 s` (`mf_encoder.rs:63`) und `EVENT_POLL` steht in Zeile `:65`. In `mf_encoder.rs` gibt es keinen `keep_late`-Aufruf. `keep_late` liegt in `mf_d3d_linger.rs:59` und gehört zum Lebenszeitschutz der GPU-Eingabe, nicht zu dieser Ereignisfrist.
- Woher 12,9 / 26,0 ms kommen, ist damit **offen**. `encode_us` misst in `host_worker_encode.rs:358-476` den gesamten Ablauf: Skalierung, GPU-Umwandlung (Videoprozessor), `ProcessInput`, Warten auf `HaveOutput`, Ausgabe und `prepare_owned`. Mögliche Ursachen, unbelegt:
  - (a) Die GPU taktet bei 1–4 Bildern pro Sekunde in einen niedrigen Leistungszustand herunter.
  - (b) Das NVIDIA-MFT hält trotz `CODECAPI_AVLowLatencyMode` (`mf_media.rs:220, 383`) intern zurück.
  - (c) Die Umwandlung wartet auf Synchronisation. Sie wird als eigene Station nicht gemeldet („Gastgeber Umwandlung nicht gemeldet“).
- `capacity_fps` berechnet sich als 1 000 000 / **Median** von `max(capture_us, encode_us)` (`core/rate_cadence.rs:113-121`, `host_pipeline_produce.rs:349, 493-500`), nicht als gleitender Mittelwert (so steht es in Plan-Nachweis 1). Ergebnis bleibt ≈ 76.

### U3 — Rangfolge in `fps_limit`: **teilweise**

- Der Mechanismus ist belegt: `capacity < wanted` wird zuerst geprüft (`core/chain_meter.rs:105-118`). Deshalb erscheint „Kodierzeit“, obwohl nur 1 von 76 B/s gesendet wird.
- Code und Lösung im Plan sind **erfunden**: Felder wie `pacer_dropped_frames`, `macroblock_ceiling_fps` und `bitrate_fps_cap` gibt es nicht. Die Kennungen `"macroblocks"`, `"bitrate"`, `"sharpness"` und `"none"` gibt es ebenfalls nicht. Tatsächlich hat `RateFacts` die Felder `back_pressure: bool` und `capacity_fps` (`chain_meter.rs:84-101`), und die Kennungen lauten `encode_time | source | link | viewer`. Übersetzt werden sie in `gui/.../screen_stats_chain.rs:20-37`, die CLI gibt `fps_limit=` aus (`cli/src/cli/screen/output.rs:233`). Würde M7 wie geschrieben umgesetzt, entstünden neue Kennungen ohne Übersetzung. Das widerspräche der eigenen Entscheidung des Plans („keine neuen String-Codes“), und das bestehende `"viewer"` würde zu `"none"` (Ä-10).

### U4 — Fehlendes `TCP_NODELAY` und drei Schreibaufrufe je Relay-Rahmen: **bestätigt** und **stärker als im Plan gewichtet**

- `write_relay` schreibt Tag (1 B), Länge (4 B) und Nutzlast als drei einzelne `write_all` direkt auf einen rohen `TcpStream` (`daemon/os/shared/ipc_protocol_screen_relay.rs:123-134`). Betroffen sind:
  - Daemon zum Betrachter: `screen_ipc.rs:373-381`
  - Betrachter zum Daemon: `screen_ipc_client_send.rs:26-27`, unter anderem für `INPUT`
- Auf keiner dieser Verbindungen ist `set_nodelay` gesetzt. Es fehlt bei `ipc_listener.rs:134 accept()` und bei `ipc_proof.rs:167 connect_timeout`. Andere Kanäle im Projekt setzen es (`ipc_analysis.rs:35`, `mount_proxy.rs:15`, `cli/.../shell_session/*.rs`).
- Folge (Annahme auf Basis des bekannten Zusammenspiels von Nagle und verzögerter Bestätigung unter Windows): Das 1-Byte-Tag geht sofort raus. Der Längenkopf wartet, bis das Tag bestätigt ist. Der Empfänger blockiert in `read_exact(&mut [u8; 5])` und bestätigt verzögert, unter Windows bis 200 ms. Das passt zu **`Latenz p95 161 ms`**. Weil Eingaben denselben Weg nehmen, passt es auch zur gemeldeten **Steuerungsverzögerung**. Die Bildrate des Gastgebers (`1 B/s gesendet`) erklärt es nicht.
- Fundstellen im Plan veraltet: `ipc_listener.rs:236` ist tatsächlich `:134`, `ipc_proof.rs:166` ist `:167`.

### U5 — Ein Eingabe-Batch je egui-Frame, Timer im Betrachter, D3D11-Kindfenster: **teilweise / unbelegt**

- `flush(session, false)` sendet einen Batch und fordert bei Rückstand ein Neuzeichnen an (`gui/.../screen_view_widget.rs:159-170, 494-496`). `ViewerSession::send` ist nichtblockierend (`screen_session.rs:467-480`). Der Mechanismus ist belegt. Einen Messbeleg für einen Rückstau über 256 Ereignisse gibt es nicht: Bewegungen werden in `screen_input_map.rs` zusammengefasst. M6.1 ist risikoarm (Ä-12).
- **M6.2 `WM_MOUSEACTIVATE → MA_NOACTIVATE`: Risiko einer Regression.** Erreicht ein Klick das Kindfenster, verhindert `MA_NOACTIVATE`, dass das Hauptfenster des Betrachters aktiviert wird. Die Tastatur bliebe dann bei der vorherigen Anwendung. Die Begründung „`DefWindowProcW` leitet `WM_MOUSEHWHEEL` nicht weiter“ ist falsch: Laut Microsoft Learn leitet `DefWindowProc` beide Mausrad-Nachrichten an das Elternfenster weiter. Einen Fehlerbericht dazu gibt es nicht (Ä-13).
- Der Timer im Betrachter ist unbelegt. Der Betrachter hat ein sichtbares Fenster, und `PreciseWait`/`std::thread::sleep` sind ohnehin hochauflösend. Höchstens optional (Ä-03).

### U6 — `rtt_us` wird verworfen: **teilweise**

- Belegt: `clock.on_pong(pong, now_us())` verwirft das zurückgegebene `ClockSample` (`screen_ipc_relay_loop.rs:96-103`). `rttMs` ist fest `null` (`mobile/.../screen_view_json.rs:105-112`).
- Nicht erwähnt im Plan: Der Daemon **reicht den `Pong` bereits weiter** als `RELAY_HOST` (`:104-109`). Der Desktop ignoriert ihn (`gui/.../screen_decode_events.rs:369`). Weil `now_us()` die Wanduhr ist (`core/gop_stream.rs:99-104`) und auf demselben Rechner in allen Prozessen gleich läuft, kann der Betrachter die Umlaufzeit selbst berechnen: `now_us() − ping_sent_us − (sent_us − received_us)`, wie in `core/metrics.rs:194-216`. Dafür braucht es keine Protokolländerung.
- **Risiko des neuen Tags `RELAY_RTT = 9`:** `decode_event` antwortet auf ein unbekanntes Tag mit `Err("unknown screen relay frame")` (`screen_ipc_client.rs:456`). Bei einer Versionsabweichung zwischen laufendem Daemon und Betrachterprozess, etwa während einer Aktualisierung, beendet das die Sitzung. Die Behauptung „volle Kompatibilität“ (Plan 4.2, Zeile 6) stimmt für den lokalen IPC-Weg nicht (Ä-11).

### U7 — Fehlender Rückfall ohne LTR in NVENC: **unbelegt**

- LTR wird nur eingeschaltet, wenn die Fähigkeitsabfrage ihn bestätigt: `ltr_frames(api, encoder, guid) >= FRAMES`, kein globales `IGNORED`, und `invalidation` ist gesetzt (`os/native_ffi/nvenc_ltr.rs:76-98`). Die Aussage, auch aktuelle Treiber lehnten LTR beim Initialisieren ab, hat keinen Beleg. Ob der direkte NVENC-Pfad in Beleg A überhaupt scheiterte und warum, ist **unbekannt**. Das ließe sich nur aus dem Worker-Protokoll klären („screen encoder: …“).
- Technisches Risiko: Ein zweites `nvEncInitializeEncoder` auf derselben Sitzung nach einem Fehlschlag ist im NVENC-Vertrag nicht als zulässig beschrieben. Sicherer ist es, die Sitzung zu zerstören und neu zu öffnen. Mit der Bildrate hat U7 nichts zu tun (Ä-09).

### U8 — Weitere 1-ms- und 8-ms-Pausen: **weitgehend widerlegt**

- Alle genannten Stellen nutzen `std::thread::sleep`, das ab Rust 1.75 hochauflösend ist (siehe U2): `capture_dxgi.rs:219`, `mf_d3d_input.rs:156`, `cursor_overlay.rs:335`. Gerastert bleiben nur Waits über `Condvar`/SRW, also U1. Die genannte Konstante `capture_dxgi.rs:163 WAIT_PAUSE` gibt es nicht. Die Stelle in `capture_wgc.rs` (`POLL_PAUSE`) ist im Code nicht auffindbar (grep ohne Treffer). Folge für den Plan: U8 als Begründung für M1 streichen (Ä-04).

---

## 4. Gegenprüfung der Meilensteine M1 bis M7

| M | Urteil | Befund | Notwendige Korrektur |
|---|---|---|---|
| **M1** | **ändern** | Baut auf `SessionTimer::acquire()` mit eigener Referenzzählung auf. Das gibt es nicht. Vorhanden sind `SessionTimer::start(interval)` (startet einen eigenen Taktfaden), das private `TimerPeriod` und die private Funktion `honour_timer_resolution` (`timer_resolution.rs:51-104, 140-202`). `timeBeginPeriod`/`timeEndPeriod` zählt das Betriebssystem selbst, wenn die Aufrufe paarweise erfolgen. `screen/os/mod.rs` hat bereits **482 Zeilen**. | Ä-02: Neuen öffentlichen RAII-Typ `ProcessTimer` (`TimerPeriod` + `honour_timer_resolution`) in `timer_resolution.rs` anlegen, den leeren Gegenpart in `shared/timer_resolution_other.rs`. Beide werden über das bestehende `#[path]`-Paar eingebunden (`os/mod.rs:313-318`), ohne dass `mod.rs` wächst. Im Worker zu Beginn von `host_worker_run::run()` halten. Wirkung: Bei 1 ms gerastertes `Condvar`-Warten im Aufnahmefaden. **Allein nicht ausreichend**, siehe Modell in Abschnitt 6. |
| **M2** | **notwendig, Spezifikation ändern** | Der Kern-Fix ist richtig gedacht. Er bezieht sich aber auf `Slot`, `Command` und `Taken`. `Command` und `Taken` gibt es nicht, und `Slot` hat andere Felder (`capture_thread.rs:71-88`). `windows/mod.rs` gibt es nicht: `capture_thread` wird in `capture_source.rs:385` eingebunden, `dxgi_wait` in `capture_dxgi.rs:53`. Neuer `bool`-Parameter in `Schedule::step`: Der bestehende Test `…_schedule_reads_before_due` kompiliert dann nicht mehr. Die Aussage „bestehende Tests bleiben grün“ (Akzeptanz M2) ist so falsch. `exact_frame` zählt nicht als Poll und würde weiter bis zu `MAX_BLOCK` warten. | Ä-05, Ä-06, Ä-07 (Abschnitt 9) |
| **M3** | **zurückstellen** (Ersatz: Messung) | Die Begründung ist widerlegt (U2). Wie geschrieben würde die Frist von 2 s auf 500 ms fallen. Dann gibt es mehr Fehlabbrüche des Kodierers bei langsamen ersten Bildern oder 4K-IDR auf schwacher GPU, mit Rückfall auf andere Kodierer. Die COM-Callback-Verwaltung (`BeginGetEvent` noch offen bei Ablauf der Frist → `MF_E_MULTIPLE_SUBSCRIBERS` bei jedem weiteren `GetEvent`) ist ein zusätzliches Risiko, dem höchstens ≤ 1 ms Gewinn je Ereignis gegenübersteht. | Ä-08: M3 durch Teilmessungen innerhalb von `encode_us` ersetzen (Umwandlung, Warten auf `NeedInput`, Warten auf `HaveOutput`, Ausgabe). Mindestens als Protokollzeile, besser als eigene Station. Den Waiter nur dann umsetzen, wenn die Messung die Abfrageschleife belegt, und dann `EVENT_DEADLINE = 2 s` unverändert lassen. `amf_encode.rs:447` braucht keine Änderung (U8). |
| **M4** | **streichen oder an Beleg binden** | U7 ist unbelegt (LTR hängt an der Fähigkeitsabfrage). Erneutes Initialisieren derselben Sitzung ist riskant. `nvenc_encode.rs` hat 499 Zeilen, `nvenc_ltr.rs` wird auch unter Linux genutzt (`linux_os/hw_codecs.rs:32` bindet `nvenc_encode.rs` ein). | Ä-09 |
| **M5** | **notwendig, freigabefähig mit Präzisierung** | Der Mechanismus ist belegt (U4). Bytegleich auf dem Draht, keine Änderung am Handshake. | Ä-14: `set_nodelay(true)` direkt nach `accept()` (`ipc_listener.rs:134`) und in `ipc_proof::connect` (`:167`) setzen. Die Fundstellen für das Fensterkanal-Paar in `ipc_window_channel.rs` beim Umsetzen neu bestimmen. Für `write_relay` genügt `NODELAY` mit Kopf und Nutzlast in einem Puffer bis 4 KiB, darüber zwei Schreibaufrufe. Prüfung über einen `Write`-Spy und Lesen mit `read_relay_budgeted`. |
| **M6** | **M6.1 optional, M6.2 streichen** | Siehe U5 | Ä-12, Ä-13 |
| **M7** | **ändern** | `fps_limit`: Felder und Kennungen sind erfunden (U3). `RELAY_RTT` verletzt die Verträglichkeit zwischen Versionen (U6). Der bestehende Test `screen_view_tests.rs:168` (`rttMs` ist null) bricht. Diese Datei hat bereits **500 Zeilen**. | Ä-10, Ä-11 |

---

## 5. Zerstörungsfreiheit je Teilsystem (Pflichtliste aus dem Prüfauftrag)

| Teilsystem | Urteil nach Einarbeitung der Änderungsliste | Begründung / Bedingung |
|---|---|---|
| Desktop Duplication | ohne neue Fehlergefahr | `capture_dxgi.rs` bleibt unverändert. Die Aufrundung von `timeout_ms` verlängert ein `AcquireNextFrame` höchstens um < 1 ms. `held`-Rahmen, `DXGI_ERROR_ACCESS_LOST` und erstes Vollbild bleiben unberührt. Bedingung: M2 holt nach einem unbedienten Poll ab, statt zu schlafen. Das ist auf ruhigem Bildschirm ungefährlich, weil `AcquireNextFrame` ereignisgesteuert blockiert. |
| Windows Graphics Capture | ohne neue Fehlergefahr | Läuft über denselben `ThreadedGrabber` und `Schedule` und profitiert von M2 in gleicher Weise. |
| GPU- und CPU-Pfad | ohne neue Fehlergefahr | M2 holt höchstens ein Bild je Poll des Verbrauchers ab, wie bisher vorgesehen. `release()` verwirft weiter ungenommene Bilder (`capture_thread.rs:156-165`). Bedingung: M3 bleibt zurückgestellt (Ä-08), sonst Risiko für Ereignisfrist und `MF_E_MULTIPLE_SUBSCRIBERS`. |
| Standbild `exact_frame` | **Bedingung Ä-07** | Ohne Ä-07 unverändert, also weiterhin bis `MAX_BLOCK` Wartezeit. Mit Ä-07 schneller. In beiden Fällen bleiben `renew`/`request_exact` und die W1-Tests (`bildkette_w1_thread_task_tests.rs`) erhalten. |
| `reopen` | ohne neue Fehlergefahr | `ThreadedGrabber::command` bleibt unverändert. |
| `CaptureGrant` | ohne neue Fehlergefahr | `worker.admit` und `capture_grant()` in `host_worker_capture_stage.rs:99, 158` bleiben unberührt. Höchstens zwei Bilder gleichzeitig (Stufe `:42-49`, Faden `release`). |
| B-36 Referenz-Fortsetzung | ohne neue Fehlergefahr, **wenn M4 entfällt** | Mit M4 wie geschrieben drohen bei Neuinitialisierung derselben Sitzung ein unklarer Zustand und ein falsches `RefHistory`. |
| Media Foundation | ohne neue Fehlergefahr, **wenn M3 entfällt** | Siehe M3 |
| NVENC, AMF, OpenH264 | ohne neue Fehlergefahr | AMF unverändert (Ä-08), OpenH264 unberührt. NVENC nur bei Ä-09 berührt. |
| Kacheln | ohne neue Fehlergefahr | `note_dropped_picture` in der Stufe bleibt unberührt. Die Kachelrate profitiert von M2. |
| Loopback-IPC | ohne neue Fehlergefahr | `NODELAY` ändert kein Byte auf dem Draht. Bedingung: kein neues Relay-Tag (Ä-11). |
| Gleichstand der Oberflächen | **Bedingung Ä-10, Ä-11, Ä-15** | `fps_limit` mit bestehenden Kennungen, deshalb ohne Übersetzungsbedarf für GUI, CLI (`fps_limit=`) und Android (`fpsLimit`). Die Umlaufzeit muss auf Desktop und Android gleich berechnet werden. `docs/oberflaechen/bildschirm.md` muss die geänderte Bedeutung von „begrenzt durch“ und die nun gefüllte Umlaufzeit nachführen. Der Plan sieht keine Aktualisierung dieser Doku vor. |
| Schichtgrenzen `core/` und `os/shared/` | **Bedingung Ä-02** | `ProcessTimer` gehört in das bestehende Modulpaar `timer_resolution`/`timer_resolution_other`. `host_worker_run.rs` (`os/shared`) ruft es plattformneutral auf. Kein `#[cfg]` in `core/`. |
| Dateigrößen | **Bedingung Ä-16** | Siehe Abschnitt 8 |
| Linux und Android | ohne neue Fehlergefahr | Die Änderung an `fps_limit` wirkt auch auf Linux- und Android-Gastgeber (gleiche Logik, korrektere Ursache). `NODELAY` wirkt auch für den eingebetteten Daemon unter Android. |
| `register.tsv` und `crates-task.yml` | **Bedingung Ä-17** | Siehe Abschnitt 8 |

---

## 6. Wirksamkeit und Nachweis an den Statistikfeldern

**Bildrate (Gastgeber).**
- Ursache ist U1. Wirksam ist nur **M2**. M1 hilft, genügt aber allein nicht.
- Modell nur mit M1: `Condvar`-Frist auf ganze ms aufgerundet, Weckzeit zwischen `start` und `start + 2 ms`, Fenster `lead ≈ 0,5 ms`. Treffer je Zyklus etwa 25 %, also etwa **19 von 76 B/s**. Das ist eine Annahme aus dem Modell, nicht gemessen.
- Mit M2: Nach jedem unbedienten Poll holt der Faden sofort ab. Erwartet wird bei bewegtem Inhalt eine gesendete Rate gleich dem Ziel, zunächst 76 B/s, weil `capacity` aus dem bisherigen Median stammt.
- Steigt die Bildrate, taktet die GPU voraussichtlich hoch. Wenn die Kodierzeit unter 8,3 ms fällt, steigt das Ziel auf bis zu 120 B/s, weil sich `cadence_fps` selbst nachführt (`rate_cadence.rs:125-127`). Das ist ebenfalls eine Annahme; das Hochtakten ist nicht gemessen.

**Verzögerung (Bild und Steuerung).** Wirksam ist **M5**. Erwartet wird, dass „Latenz p95“ von 161 ms auf die Summe der Stationen fällt (ungefähr Netz-p95 + Kodierung + Dekodierung + Anzeige, < 50 ms). Eingaben kommen ohne Verzögerung durch die verzögerte Bestätigung an.

**Lücke im Nachweis (zu beheben, Ä-15).** Kein Statistikfeld zeigt, wie viele Bilder der Kompositor liefert oder wie oft der Aufnahmefaden abholt. Deshalb ist **1 B/s bei ruhigem Bildschirm** (richtig, `Unchanged`) heute nicht von **1 B/s durch Phasenjagd** (Fehler) zu unterscheiden. Auch der Nachweis „aufgenommen wird wesentlich mehr“, den der Nutzer verlangt, ist an der Oberfläche nicht möglich. Erforderlich sind:
- Neue Zähler im Aufnahmefaden, je Sekunde: *Abholversuche*, *Kompositorbilder*, *leere Polls des Verbrauchers*. Sie laufen über `CaptureFacts`/`ChainReport` und erscheinen als neue Zeile, zum Beispiel „Aufnahme Kompositor N B/s, Abholungen M/s, leere Abfragen K/s“, gleich auf allen Oberflächen aus `docs/oberflaechen/bildschirm.md`: Desktop-Overlay, CLI `host_chain`, Android `stats`.
- Nachweisszenario für Tor 2: bewegter Inhalt, zum Beispiel Videowiedergabe. Erwartete Signatur **vor** dem Fix: Kompositor hoch, Abholungen ≈ gesendet ≈ 1–4. **Nach** dem Fix: Abholungen ≈ gesendet ≈ Ziel, „begrenzt durch“ zeigt `Kodierzeit` oder `Wunsch des Betrachters`, `Latenz p95 < 50 ms`.

Diese Messung ist nach `AGENTS.md` **keine Voraussetzung für das Release**. Fehlt sie, ist das im Release-Bericht als nicht geprüft auszuweisen.

---

## 7. Zusätzlich gefundene Fehler, Lücken und Risiken (in den Plan aufzunehmen)

| ID | Fundort | Befund | Auswirkung | Aufnahme |
|---|---|---|---|---|
| F-01 | `docs/refs/windows-takt-mft-nvenc-2026-12-04.md:15` | Falsche Aussage zu `std::thread::sleep` (siehe U2) | Darauf gestützte Fehlentscheidungen M3 und U8 | Ä-04 |
| F-02 | `os/windows/bildkette_capture_task_tests.rs:125-178` | Der Test bildet das Eintragen der Polls nicht ab und hat den Fehler deshalb nicht gefunden | Regressionslücke | Ä-06 |
| F-03 | `os/windows/dxgi_wait.rs:157-159` | Abschneiden statt Aufrunden | `AcquireNextFrame(0)` im Fenster unter 1 ms | im Plan (M2), bestätigt |
| F-04 | `capture_thread.rs:359-408` | `exact_frame` gilt nicht als Abfrage. Standbilder warten bis `MAX_BLOCK` (100 ms) und erneuern dann die Aufnahmesitzung | Langsamere Standbilder, unnötiges `renew` | Ä-07 |
| F-05 | `daemon/os/shared/screen_ipc_client.rs:456` | Ein unbekanntes Relay-Tag beendet die Sitzung | Jede künftige Erweiterung des Relays ist bei Versionsabweichung nicht verträglich | Ä-11. Eine allgemeine Toleranz für unbekannte Tags ist eine eigene Entscheidung und gehört nicht in diesen Plan. |
| F-06 | Stationsmessung `encode_us` | Umwandlung beim MFT-GPU-Pfad nicht als eigene Station gemeldet; 12,9 ms nicht zuordenbar | Kodierzeit-Deckel (76) nicht erklärbar | Ä-08 |
| F-07 | `mobile/.../screen_view_tests.rs` (500 Zeilen), `bildkette_capture_thread_task_tests.rs` (483), `screen/os/mod.rs` (482), `daemon/mod.rs` (464) | Nahe an oder auf der Grenze von 500 Zeilen | Neue Tests müssen in neue Dateien | Ä-16 |
| F-08 | Plan 6.1 | `register.tsv` hat die Spalten `Datei, Test, Urteil (behalten\|unklar), Kategorie (K1–K5\|U), Schützt, Suite` (`native/test-register.py:28-30`). `Status = active` ist ungültig | Die Registerprüfung im CI schlägt fehl | Ä-17 |
| F-09 | Plan 6.1 M1 | Genauigkeitstest „`precise_sleep` ≤ 4 ms“ auf dem geteilten Runner `windows-2025` | Wackliger Test (Wanduhr) | Ä-17 |
| F-10 | `capture_thread.rs:156-165` | `release()` verwirft bei ungenommenem Bild `fresh` **und** `last`. Scheitert die folgende Abholung, liefert ein Schlüsselbild-Poll kein `last` mehr | Vorbestehend, nach M2 seltener; kein Handlungsbedarf in diesem Batch | nur dokumentieren |

---

## 8. Tests, Register, CI und Dateigrößen

- **Register:** Jeder neue oder umbenannte Test braucht eine Zeile `Datei⇥Test⇥behalten⇥K5⇥<Schützt mit Planbezug>⇥crates-task`. Geänderte Tests (`…_schedule_reads_before_due`, `bildkette_task_stats_limits_name_the_holding_station`, der Android-Test mit `rttMs`) brauchen einen angepassten „Schützt“-Text. Prüfung mit `python3 native/test-register.py`, das nur den Quelltext liest.
- **CI:** Rein logische Tests (`Schedule`, `timeout_ms`, `fps_limit`, `write_relay`-Spy, Berechnung der Umlaufzeit) laufen auf Linux und Windows ohne GPU. Windows-spezifische Tests laufen in der Matrix `os: windows-2025` von `crates-task.yml` (`:96`). Tests mit Wanduhr-Schwellen sind zu vermeiden. Für den Lebenszyklus von `ProcessTimer` genügt die Rückgabeprüfung (`timeGetDevCaps`/`timeBeginPeriod` == `TIMERR_NOERROR`), wie in `timer_resolution.rs:217-221`.
- **Dateigrößen (Ist auf `4364530c`, `wc -l`):** `capture_thread.rs` 498, `nvenc_encode.rs` 499, `screen_view_widget.rs` 499, `screen_session.rs` 497, `amf_encode.rs` 495, `screen_ipc_client.rs` 494, `screen_view_run.rs` 490, `mf_encoder.rs` 489, `os/mod.rs` 482, `screen_view_tests.rs` 500. Die Byte-Angaben im Plan sind etwas zu hoch, liegen aber alle unter 50 KiB. Jede Änderung an Dateien ab 480 Zeilen braucht vorher eine Auslagerung. Das hat der Plan für `capture_thread.rs` und `screen_ipc_client.rs` vorgesehen. Für `os/mod.rs`, `screen_view_tests.rs` und `bildkette_capture_thread_task_tests.rs` fehlt es.

---

## 9. Verbindliche Änderungsliste für den Plan vor Umsetzungsbeginn

P0 = ohne diese Änderung entsteht ein neuer Fehler oder die Umsetzung scheitert · P1 = ohne sie fehlt Wirksamkeit oder Nachweis · P2 = Korrektheit der Dokumentation.

| Nr. | Prio | Änderung |
|---|---|---|
| Ä-01 | P2 | Abschnitt 2: Beleg B als Umschreibung ohne Primärquelle kennzeichnen. Die Beweisführung über „identisch in beiden Belegen“ streichen. Den Widerspruch 1 B/s gesendet gegen 4/s empfangen benennen. Die Erklärung für „Wiederholt gezeichnet“ streichen. |
| Ä-02 | P0 | M1: `ProcessTimer` neu als `pub struct` in `timer_resolution.rs` (RAII über `TimerPeriod` + `honour_timer_resolution`) anlegen, den leeren Typ in `timer_resolution_other.rs`. Keine Erweiterung von `os/mod.rs`. Kein Bezug auf das nicht vorhandene `SessionTimer::acquire()`. Im Worker in `host_worker_run::run()` (`:177`) für die ganze Laufzeit halten. |
| Ä-03 | P2 | M1: Den Timer im Betrachter (`screen_launch.rs`) als optional und unbelegt kennzeichnen oder streichen. |
| Ä-04 | P0 | U2/U8 und die Referenz §1 korrigieren: Rust ≥ 1.75 `std::thread::sleep` ist hochauflösend. Gerastert ist nur `Condvar::wait_timeout`. U8 als Ursache streichen. |
| Ä-05 | P0 | M2 an den echten Code binden: Felder `fresh/last/reading/renew/published/cadence` (`capture_thread.rs:71-88`). Modulanbindung von `capture_thread_slot.rs` als Untermodul in `capture_thread.rs` (`#[path]`), nicht in einem nicht vorhandenen `windows/mod.rs`. Regel: Gab es seit dem letzten bedienten Zyklus einen Poll (`served < cadence.last`) und läuft keine Abholung, wird `due = cadence.last` gesetzt (Zweig „late“, sofortiges `Acquire` mit `wait = interval.min(MAX_BLOCK)`), statt in die Zukunft zu schlafen. `Sleep` gibt es nur bis zum nächsten erwarteten Poll, nachdem ein Bild für den laufenden Zyklus geliefert oder eine Abholung nach mindestens 1 ms ohne Ergebnis abgelaufen ist. Zusätzlich die gemessene Weckverspätung in den Vorlauf einrechnen (`lead = Lesekosten + Weckverspätung`), damit die Abholung vor dem Fälligkeitszeitpunkt beibehalten wird. `timeout_ms` per `div_ceil` aufrunden. `raise_priority()` am Anfang von `run()`. |
| Ä-06 | P0 | M2-Tests: Den bestehenden Test `…_schedule_reads_before_due` auf die neue Signatur anpassen (nicht „bleibt grün“). Einen neuen, deterministischen Test der Phasenjagd **mit** eingetragenen Polls (13,158 ms) gegen zwei Weckraster: 15,625 ms und auf ganze ms aufgerundet plus 0–1 ms. Erwartung: In jedem Verbraucherzyklus genau ein `Acquire`, kein Dauer-`Sleep`. Neue Testdatei, weil `bildkette_capture_thread_task_tests.rs` 483 Zeilen hat. |
| Ä-07 | P1 | `exact_frame` zählt als offene Abfrage: Poll vermerken und `notify_all` zu Beginn, damit der Aufnahmefaden sofort abholt. `renew` nach `MAX_BLOCK` und `request_exact` bleiben unverändert. Die W1-Tests müssen unverändert grün bleiben. |
| Ä-08 | P0 | M3 zurückstellen. Stattdessen Teilmessungen innerhalb von `encode_us` (Umwandlung, Warten auf `NeedInput` und `HaveOutput`, Ausgabe, `prepare_owned`) mindestens im Worker-Protokoll. Nur bei Beleg den Ereigniswarter umsetzen, mit **`EVENT_DEADLINE = 2 s` unverändert**. `amf_encode.rs` nicht anfassen. |
| Ä-09 | P1 | M4 streichen oder auf einen Protokollbeleg (NVENC-Fehlercode bei `nvEncInitializeEncoder` mit LTR) bedingen. Wenn umgesetzt: zerstören und neu öffnen ohne LTR statt erneuter Initialisierung derselben Sitzung. Linux-Mitnutzung von `nvenc_encode.rs` berücksichtigen. |
| Ä-10 | P0 | M7/U3: `fps_limit` nur mit den tatsächlichen Feldern (`target_fps, wanted_fps, capacity_fps, sent_fps, back_pressure`) und Kennungen (`source, link, encode_time, viewer`). Neue Reihenfolge: zuerst `sent*4 < target*3` → `link`/`source`, dann `capacity < wanted` → `encode_time`, sonst `viewer`. Test mit A-Werten (120/76/76/1 → `source`, 120/76/76/76 → `encode_time`, 120/140/120/120 → `viewer`). Den bestehenden Test `…limits_name_the_holding_station` prüfen (`base` mit `sent = target`, bleibt gültig). |
| Ä-11 | P0 | M7/U6: Kein neues Tag `RELAY_RTT`. Der Betrachter berechnet die Umlaufzeit aus dem bereits weitergereichten `RELAY_HOST`-`Pong` (`now_us()` ist die Wanduhr, gemeinsame Rechenfunktion in `engine::screen::core`, genutzt von Desktop `screen_decode_events.rs:369` und Android `screen_view_run.rs`). Den Android-Test `screen_view_tests.rs:168` und den Kommentar `screen_view_json.rs:105-106` anpassen, ohne die 500 Zeilen zu überschreiten. Entfällt damit auch die Auslagerung von `screen_ipc_client_decode.rs`, muss `screen_ipc_client.rs` (494) nicht verändert werden. |
| Ä-12 | P2 | M6.1 als risikoarme Verbesserung ohne Messbeleg kennzeichnen. Die Netto-Zeilen von `screen_view_widget.rs` (499) dürfen nicht wachsen. |
| Ä-13 | P0 | M6.2 (`WM_MOUSEACTIVATE`/`WM_MOUSEHWHEEL`) streichen: keine belegte Ursache, Risiko für die Aktivierung, falsche Begründung. |
| Ä-14 | P1 | M5: Fundstellen korrigieren (`ipc_listener.rs:134`, `ipc_proof.rs:167`). U4 als Hauptursache für `Latenz p95 161 ms` und die Steuerungsverzögerung ausweisen (statt U1). |
| Ä-15 | P1 | Neue Statistikzeile mit den Zählern des Aufnahmefadens (Abschnitt 6) auf Desktop-Overlay, CLI (`host_chain`, Text und JSON) und Android `stats`. Nachführen in `docs/oberflaechen/bildschirm.md` gleich mit: geänderte Bedeutung von „begrenzt durch“, gefüllte „Umlaufzeit“/`rttMs`. Nachweisszenario und erwartete Signatur vor und nach dem Fix in Tor 2 aufnehmen, ohne das Release davon abhängig zu machen. |
| Ä-16 | P1 | Dateigrößen-Tabelle um `os/mod.rs` (482), `screen_view_tests.rs` (500), `bildkette_capture_thread_task_tests.rs` (483) und `daemon/mod.rs` (464) ergänzen, jeweils mit Auslagerungs- oder Neudatei-Strategie. |
| Ä-17 | P0 | Abschnitt 6.1: Registerzeilen im gültigen Format (Abschnitt 8). Keine Wanduhr-Schwellen in CI-Tests. Den M3-Test und die NVENC-Mock-Tests nur, wenn M3 oder M4 bleiben. |

---

## 10. Quellen

- Quelltext auf `4364530c`: `native/crates/engine/src/screen/os/windows/{capture_thread.rs, dxgi_wait.rs, capture_dxgi.rs, timer_resolution.rs, worker_thread.rs, worker_job.rs, mf_encoder.rs, mf_d3d_linger.rs, mf_media.rs, nvenc_encode.rs, nvenc_ltr.rs, amf_encode.rs, capture_source.rs, bildkette_capture_task_tests.rs}`, `native/crates/engine/src/screen/os/native_ffi/nvenc_ltr.rs`, `native/crates/engine/src/screen/os/shared/{host_worker_capture_stage.rs, host_worker_encode.rs, timer_resolution_other.rs}`, `native/crates/engine/src/screen/os/mod.rs`, `native/crates/engine/src/screen/core/{chain_meter.rs, rate_cadence.rs, rate_control.rs, host_pipeline_produce.rs, metrics.rs, gop_stream.rs, bildkette_stats_task_tests.rs}`, `native/crates/engine/src/daemon/os/shared/{ipc_protocol_screen_relay.rs, ipc_protocol_screen.rs, ipc_protocol_screen_switch.rs, screen_ipc.rs, screen_ipc_relay_loop.rs, screen_ipc_client.rs, screen_ipc_client_send.rs, ipc_listener.rs, ipc_proof.rs}`, `native/crates/gui/src/app/core/{screen_stats_chain.rs, screen_stats_overlay.rs, screen_flow.rs, screen_view_widget.rs, screen_session.rs, screen_decode_events.rs}`, `native/crates/gui/src/app/os/windows/screen_d3d11_window.rs`, `native/crates/mobile/src/mobile/os/shared/domains/{screen_view_json.rs, screen_view_tests.rs}`, `native/crates/cli/src/cli/screen/output.rs`.
- `docs/tests/register.tsv`, `native/test-register.py:28-30`, `.github/workflows/crates-task.yml:96`, `docs/oberflaechen/bildschirm.md`, `docs/refs/windows-takt-mft-nvenc-2026-12-04.md`.
- Rust `std::thread::sleep` unter Windows mit hochauflösendem Waitable Timer seit Rust 1.75 (rust-lang/rust PR #116461, Versionshinweise 1.75; Abruf 2026-12-04).
- Microsoft Learn: `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL` („DefWindowProc propagates the message to the window's parent“), `WM_MOUSEACTIVATE`, `IMFMediaEventGenerator::BeginGetEvent` (`MF_E_MULTIPLE_SUBSCRIBERS`). Stand der lokalen Referenz 2026-12-04.
- Angehängter Screenshot `1b18d3f1-3973-4e0b-974b-c5015256957d-screenshot-20261204-142009.png` (gesichtet 2026-12-04).
