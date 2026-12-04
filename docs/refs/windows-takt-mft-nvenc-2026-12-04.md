# Windows-Taktauflösung, asynchrone MFT-Ereignisse, DXGI-Wartevertrag, NVENC-ABI und Loopback-TCP

Stand und Abrufdatum: **2026-12-04** (aktualisiert nach Tor-1-Vier-Augen-Review `Ä-04`, `Ä-08`, `Ä-09`, `Ä-13`, `F-01`). Primärquellen für den Action Plan `docs/plaene/2026-12-04-windows-bildrate-fix/plan.md`. Mit „Folgerung:“ markierte Aussagen sind aus den Primärquellen abgeleitete technische Schlüsse.

Projektstand (`native/Cargo.toml`, Commit `4364530c`, Rust ≥ 1.75): `windows = "0.58"` (im Workspace aktivierte relevante Features: `implement`, `Win32_Media_MediaFoundation`, `Win32_Graphics_Direct3D11`, `Win32_Graphics_Dxgi`, `Win32_System_Threading`, `Win32_System_Power`, `Win32_UI_WindowsAndMessaging`), `windows-core = "0.58"`, `windows-sys = "0.59"`.

---

## 1. Prozessgebundene Timerauflösung, `Condvar::wait_timeout` und `std::thread::sleep` unter Windows 10/11

| Vertrag | Befund | Quelle |
|---|---|---|
| `timeBeginPeriod(uPeriod)` ab Windows 10, Version 2004 | Vor Windows 10 2004 änderte `timeBeginPeriod` die systemweite Timerauflösung aller Prozesse. Seit Windows 10 Version 2004 gilt das Modell **pro Prozess**: Ein Prozess, der `timeBeginPeriod` **nicht** selbst aufruft, erhält für klassische Kernel-Timeouts (`dwMilliseconds`) keine höhere Auflösung als die Standard-Systemauflösung (typisch 15,625 ms = 64 Hz), selbst wenn ein Elternprozess oder Daemon auf derselben Maschine `timeBeginPeriod(1)` hält. Jeder `timeBeginPeriod(n)`-Aufruf muss im selben Prozess mit `timeEndPeriod(n)` gepaart werden; Windows verwaltet die Aufrufzählung pro Prozess intern. | Microsoft Learn, `timeBeginPeriod function (timeapi.h)`, https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod (geprüft 2026-12-04) |
| `SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, …)` mit `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION` | Mit `Version = PROCESS_POWER_THROTTLING_CURRENT_VERSION` (1) und `ControlMask = PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION` (0x4) erzwingt `StateMask = 0`, dass aktive und künftige `timeBeginPeriod`-Anfragen dieses Prozesses vom Scheduler eingehalten werden. Windows 11 ignoriert `timeBeginPeriod`-Anfragen für verdeckte, minimierte oder fensterlose Hintergrundprozesse (`CREATE_NO_WINDOW`) standardmäßig, sofern `IGNORE_TIMER_RESOLUTION` für diesen Prozess nicht explizit mit `StateMask = 0` gelöscht wird. | Microsoft Learn, `SetProcessInformation function (processthreadsapi.h)` und `PROCESS_POWER_THROTTLING_STATE`, https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation (geprüft 2026-12-04) |
| `CreateWaitableTimerExW(..., CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, ...)` und Rust `std::thread::sleep` (ab Rust 1.75) vs. `std::sync::Condvar::wait_timeout` | Ab Windows 10 Version 1803 (`CREATE_WAITABLE_TIMER_HIGH_RESOLUTION = 0x00000002`) weckt ein High-Resolution-Waitable-Timer unabhängig von `timeBeginPeriod` mit Unter-Millisekunden-Auflösung (~0,5 ms). **Seit Rust 1.75 (PR #116461)** nutzt `std::thread::sleep` in der Rust-Standardbibliothek unter Windows 10 1803+ genau diesen High-Resolution-Waitable-Timer (`SetWaitableTimer` + `WaitForSingleObject`), schläft bei kurzen Dauern (z. B. `250 µs` oder `1 ms`) also bereits ohne `timeBeginPeriod` hochauflösend (~0,25–1 ms). **`std::sync::Condvar::wait_timeout`** ruft dagegen `SleepConditionVariableSRW(..., dwMilliseconds, 0)` auf: Diese Funktion nimmt nur ganzzahlige Millisekunden entgegen und unterliegt weiterhin dem prozessgebundenen System-Timer-Tick (~15,625 ms ohne `timeBeginPeriod(1)`, bzw. ~1–2 ms mit `timeBeginPeriod(1)` + `StateMask = 0`). | Microsoft Learn, `CreateWaitableTimerExW`, https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-createwaitabletimerexw ; `SleepConditionVariableSRW`, https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-sleepconditionvariablesrw ; Rust 1.75 / PR #116461, https://github.com/rust-lang/rust/pull/116461 (geprüft 2026-12-04) |

**Folgerung:**
1. Im fensterlosen Kindprozess `smart_explorer --screen-host-worker` (`CREATE_NO_WINDOW`) ist `Condvar::wait_timeout` im Aufnahmefaden (`capture_thread.rs:100-109, 147-152`) ohne eigenes `timeBeginPeriod(1)` + `SetProcessInformation(..., StateMask = 0)` auf das ~15,625-ms-Systemraster gequantelt; `ProcessTimer` im Worker senkt dieses Raster auf ~1 ms (ganzzahlige Millisekunden plus Weckverspätung), ersetzt allein aber nicht die phasenjagdfreie Taktlogik in `dxgi_wait.rs`.
2. `std::thread::sleep` (z. B. `EVENT_POLL = 250 µs` in `mf_encoder.rs:65`) ist ab Rust 1.75 bereits hochauflösend und daher **nicht** auf 15,625 ms gerastert.

---

## 2. Asynchrone Media-Foundation-Transforms (`IMFMediaEventGenerator`)

| Vertrag | Befund | Quelle |
|---|---|---|
| Verpflichtendes Ereignismodell für Hardware-MFTs | Zertifizierte Hardware-Encoder-MFTs setzen `MF_TRANSFORM_ASYNC = TRUE`, werden mit `MF_TRANSFORM_ASYNC_UNLOCK = TRUE` entsperrt und melden Eingabebereitschaft (`METransformNeedInput`) sowie fertige Ausgaben (`METransformHaveOutput`) ausschließlich über `IMFMediaEventGenerator`. Ein direkter `ProcessOutput`-Aufruf ohne vorheriges `METransformHaveOutput` ist im asynchronen Vertrag unzulässig (`E_UNEXPECTED`). | Microsoft Learn, `Asynchronous MFTs` und `Hardware MFTs`, https://learn.microsoft.com/en-us/windows/win32/medfound/asynchronous-mfts ; https://learn.microsoft.com/en-us/windows/win32/medfound/hardware-mfts (geprüft 2026-12-04) |
| `IMFMediaEventGenerator::GetEvent` vs. `BeginGetEvent` / `EndGetEvent` | `GetEvent(MF_EVENT_FLAG_NO_WAIT)` kehrt ohne wartendes Ereignis sofort mit `MF_E_NO_EVENTS_AVAILABLE` zurück; `GetEvent(0)` blockiert ohne eigenes Timeout-Feld. `BeginGetEvent` erlaubt ereignisgesteuertes Warten über `IMFAsyncCallback`, sperrt aber bis zum abschließenden `EndGetEvent` jeden weiteren `GetEvent`-/`BeginGetEvent`-Aufruf mit `MF_E_MULTIPLE_SUBSCRIBERS`. | Microsoft Learn, `IMFMediaEventGenerator::GetEvent` und `BeginGetEvent`, https://learn.microsoft.com/en-us/windows/win32/api/mfobjects/nf-mfobjects-imfmediaeventgenerator-getevent ; https://learn.microsoft.com/en-us/windows/win32/api/mfobjects/nf-mfobjects-imfmediaeventgenerator-begingetevent (geprüft 2026-12-04) |

**Folgerung:** Da `std::thread::sleep(250 µs)` ab Rust 1.75 höchstens ≤ 1 ms pro Poll beisteuert, erklärt das Polling keine 12,9 ms Kodierzeit; zuerst müssen Teilmessungen innerhalb von `encode_us` klären, welche Teilstufe die Zeit verbraucht. Ein `BeginGetEvent`-Warter kommt erst bei gemessenem Bedarf in Betracht und muss die bestehende Frist `EVENT_DEADLINE = 2 s` (`mf_encoder.rs:63`) unverändert bewahren.

---

## 3. DXGI Desktop Duplication (`IDXGIOutputDuplication::AcquireNextFrame`)

| Vertrag | Befund | Quelle |
|---|---|---|
| `AcquireNextFrame(TimeoutInMilliseconds, pFrameInfo, ppDesktopResource)` | Wartet bis zu `TimeoutInMilliseconds` Millisekunden auf ein neues vom Desktop Window Manager (DWM) zusammengesetztes Bild oder eine Zeigeränderung. Bei `TimeoutInMilliseconds = 0` kehrt der Aufruf sofort mit `DXGI_ERROR_WAIT_TIMEOUT` (`0x887A0027`) zurück, wenn in genau diesem Augenblick kein neues Desktopbild bereitsteht. Vor einem erneuten `AcquireNextFrame` muss das vorherige Bild mit `ReleaseFrame` freigegeben sein (`DXGI_ERROR_INVALID_CALL` sonst). | Microsoft Learn, `IDXGIOutputDuplication::AcquireNextFrame`, https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_2/nf-dxgi1_2-idxgioutputduplication-acquirenextframe (geprüft 2026-12-04) |
| Akkumulation bei seltenem Abruf | Solange die Anwendung `AcquireNextFrame` nicht aufruft, aktualisiert die Ausgabeduplizierung intern den akkumulierten Frame-/Dirty-Rect-Stand in der Systemoberfläche; ein verspäteter `AcquireNextFrame`-Aufruf reduziert dadurch die effektive Bildrate auf die Aufrufrate des Aufnahmefadens. | Microsoft Learn, `Desktop Duplication API`, https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api (geprüft 2026-12-04) |

**Folgerung:**
1. Eine Umrechnung `wait.as_millis() as u32` (`dxgi_wait.rs:157-159`) schneidet jedes `0 < wait < 1 ms` auf `TimeoutInMilliseconds = 0` ab; jede positive Restwartezeit muss auf mindestens `1 ms` aufgerundet werden (`wait.as_nanos().div_ceil(1_000_000)`).
2. Ein Aufnahmefaden darf seine Schlafzeit (`Step::Sleep`) niemals in die Zukunft verschieben, solange seit dem letzten bedienten Zyklus bereits ein Verbraucher-Poll eingetroffen ist (`served < cadence.last`), ohne dass dazwischen eine Abholung stattfand.

---

## 4. NVENC-Headervergleich (`nv-codec-headers` Tags `n11.1.5.3`, `n12.0.16.0`, `n12.1.14.0`)

Abgerufen am 2026-12-04 direkt aus `https://raw.githubusercontent.com/FFmpeg/nv-codec-headers/<tag>/include/ffnvcodec/nvEncodeAPI.h`.

| Struktur / Konstante | `n11.1.5.3` (API 11.1) | `n12.0.16.0` (API 12.0) | `n12.1.14.0` (API 12.1, Windows-Treiber ≥ 531.61) |
|---|---|---|---|
| `NVENCAPI_VERSION` | `11 \| (1 << 24)` | `12 \| (0 << 24)` | `12 \| (1 << 24)` (`0x0100_000C`) |
| `NV_ENC_CONFIG_VER` | `v7 \| (1<<31)` | `v8 \| (1<<31)` | `v8 \| (1<<31)` (3584 B) |
| `NV_ENC_INITIALIZE_PARAMS_VER` | `v5 \| (1<<31)` | `v5 \| (1<<31)` | `v6 \| (1<<31)` (1808 B) |
| `NV_ENC_PIC_PARAMS_VER` | `v4 \| (1<<31)` | `v6 \| (1<<31)` | `v6 \| (1<<31)` (3360 B) |
| `NV_ENC_LOCK_BITSTREAM_VER` | `v1` | `v2` (`reserved1[218]`, `reserved2[64]` → **1512 B**) | `v1 \| (1<<31)` (`outputStats*`, `frameIdxDisplay`, `reserved1[220]`, `reserved2[63]`, `reservedInternal[8]` → **1552 B**) |
| `NV_ENC_REGISTER_RESOURCE_VER` | `v3` | `v4` (`reserved1[247]`) | `v4` (`chromaOffset[2]`, `reserved1[245]` → **1536 B**) |
| `_NV_ENC_CONFIG_HEVC` Bitfelder (Zeilen 1780–1796 in `n12.1.14.0`) | — | — | Bit 0 `useConstrainedIntraPred`, Bit 1 `disableDeblockAcrossSliceBoundary`, Bit 2 `outputBufferingPeriodSEI`, Bit 3 `outputPictureTimingSEI`, Bit 4 `outputAUD`, **Bit 5 `enableLTR`**, Bit 6 `disableSPSPPS`, **Bit 7 `repeatSPSPPS`**, Bit 8 `enableIntraRefresh`, **Bits 9–10 `chromaFormatIDC`**, **Bits 11–13 `pixelBitDepthMinus8`** |

**Folgerung:**
1. Die Mindestgrenze API 12.1 in `nvenc_api.rs` ist wegen der 40-Byte-Strukturänderung von `NV_ENC_LOCK_BITSTREAM` (1512 B → 1552 B) binär zwingend.
2. Die Bitpositionen in `nvenc_codecs.rs` (`HEVC_ENABLE_LTR = 1 << 5`, `HEVC_REPEAT_SPSPPS = 1 << 7`) stimmen exakt mit `nvEncodeAPI.h` `n12.1.14.0` überein, und `os/native_ffi/nvenc_ltr.rs` (unter Windows und Linux gemeinsam genutzt) aktiviert LTR erst nach positiver Capability-Abfrage (`ltr_frames >= FRAMES`).
3. Ein zweiter `nvEncInitializeEncoder`-Aufruf auf derselben Sitzung nach einem Fehlschlag ist im NVENC-Vertrag nicht als gültig zugesichert; sollte ein reales Host-Protokoll je einen LTR-Initialisierungsfehler belegen, müsste die Sitzung per `nvEncDestroyEncoder` geschlossen und frisch ohne LTR neu geöffnet werden.

---

## 5. Win32-Kindfenster (`WM_NCHITTEST = HTTRANSPARENT`, `WM_MOUSEWHEEL` / `WM_MOUSEHWHEEL`, `WM_MOUSEACTIVATE`) und Loopback-TCP (`TCP_NODELAY`)

| Vertrag | Befund | Quelle |
|---|---|---|
| `WM_NCHITTEST` → `HTTRANSPARENT` (-1) auf `WS_CHILD` | Bei `HTTRANSPARENT` setzt Windows die Treffersuche bei darunterliegenden Fenstern **desselben Threads** fort; Mausnachrichten gehen dadurch direkt an das Elternfenster, sofern Eltern- und Kindfenster auf demselben GUI-Thread erstellt wurden. | Microsoft Learn, `WM_NCHITTEST message`, https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-nchittest (geprüft 2026-12-04) |
| `WM_MOUSEWHEEL` und `WM_MOUSEHWHEEL` in `DefWindowProcW` | Sowohl für `WM_MOUSEWHEEL` als auch für `WM_MOUSEHWHEEL` dokumentiert Microsoft ausdrücklich, dass `DefWindowProc` die Nachricht automatisch die Elternkette hinauf an das Elternfenster weiterleitet, und rät von einer eigenen manuellen Weiterleitung ab. Ein Abfangen von `WM_MOUSEACTIVATE` mit `MA_NOACTIVATE` auf einem Kindfenster würde zudem verhindern, dass ein Klick das übergeordnete Betrachterfenster aktiviert. | Microsoft Learn, `WM_MOUSEWHEEL message` und `WM_MOUSEHWHEEL message`, https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-mousewheel ; https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-mousehwheel ; `WM_MOUSEACTIVATE message`, https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-mouseactivate (geprüft 2026-12-04) |
| `TCP_NODELAY` auf `std::net::TcpStream` (`setsockopt(IPPROTO_TCP, TCP_NODELAY)`) | Standardmäßig ist Nagles Algorithmus (`TCP_NODELAY = FALSE`) aktiviert: Kleine `send`-Aufrufe werden im Kernel zurückgehalten, solange bereits unbestätigte Daten unterwegs sind, bis ein ACK eintrifft oder ein volles Segment vorliegt. Werden Rahmenkopf (`1 Byte Tag` + `4 Byte Länge`) und Nutzlast in drei getrennten `write_all`-Syscalls auf einen ungepufferten `TcpStream` geschrieben (`ipc_protocol_screen_relay.rs:123-134`), während die Gegenseite in `read_exact(&mut [u8; 5])` auf mindestens 5 Bytes wartet, verzögert das Zusammenspiel aus Nagle und TCP Delayed ACK einzelne Rahmen unter Windows um bis zu ~200 ms. `set_nodelay(true)` plus ein zusammenhängender Schreibpuffer für Kopf und kleine Rahmen beseitigen diese Wartezeit vollständig. | Microsoft Learn, `TCP_NODELAY` (`IPPROTO_TCP socket options`), https://learn.microsoft.com/en-us/windows/win32/winsock/ipproto-tcp-socket-options (geprüft 2026-12-04) |
