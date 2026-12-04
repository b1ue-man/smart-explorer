//! Text and JSON of `se screen` (SCR-M2). Text lines are tab-separated
//! `key<TAB>value` like the other `se` commands; JSON follows the contracts
//! of the strand plan: `probe` `{"device","supported","platform","view",
//! "control","monitors","input","codecs","limits"}` (since plan 2026-11-17
//! P5 also `virtual_display` from a host that names it), `bench` `{"codec",
//! "encoder","decoder","path","frames_sent","frames_shown","fps_mean",
//! "fps_min","latency_ms":{"p50","p95","max"},"bitrate_kbps":{"mean","max"},
//! "keyframes","recoveries","corrupt_frames","static_psnr_db"}` (`null` =
//! infinite; when the report carries the stations of the path, also
//! `stages_ms`, an object `station -> {"p50","p95"}` in ms: the report is
//! printed as it is, the text shows one `stage_ms` line per station; since
//! BK0 of plan 2026-11-14 „Bildkette“ also `source`, `host_timing` and
//! `host_chain` when present), `sessions` `{"sessions":[…]}` (each session
//! with `chain` and `stations` once the host has statistics; the text adds a
//! `session_chain` and one `session_stage_us` line per station; `chain`
//! names „Übertragung“ and the measured rate, `delivery=`,
//! `measured_kbps=` and `measured_age_ms=` in the text), `stop`
//! `{"stopped"}` and
//! `devices` `{"devices":[{"target","device_id","name","relation","room",
//! "online","probe"}]}`.
use serde::Serialize;
use serde_json::{json, Value};

use super::DeviceChoice;
use crate::daemon::ScreenProbeReport;
use crate::screen::core::bench::BenchReport;
use crate::screen::core::frame_timing::{ChainReport, HostStations, StationUs};
use crate::screen::core::registry::SessionView;

/// JSON (pretty) or the text of `text`.
pub(super) fn print<T: Serialize>(json: bool, value: &T, text: impl FnOnce() -> String) {
    if json {
        let rendered = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into());
        println!("{rendered}");
    } else {
        print!("{}", text());
    }
}

fn lines(lines: Vec<String>) -> String {
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

fn listed(values: &[String]) -> String {
    if values.is_empty() {
        "-".into()
    } else {
        values.join(",")
    }
}

pub(super) fn probe_text(report: &ScreenProbeReport) -> String {
    let platform = report.platform.map_or("-".to_string(), |platform| {
        json!(platform).as_str().unwrap_or("-").to_string()
    });
    let codecs: Vec<String> = report
        .codecs
        .iter()
        .map(|offer| match offer.profile {
            Some(profile) => format!("{}:{}", offer.codec.key(), profile.key()),
            None => offer.codec.key().to_string(),
        })
        .collect();
    let supported = if report.supported { "yes" } else { "no" };
    lines(vec![
        format!("screen\t{}\tsupported={supported}", report.device),
        format!("platform\t{platform}"),
        format!("view\t{}", report.view.key()),
        format!("control\t{}", report.control.key()),
        format!("codecs\t{}", listed(&codecs)),
        format!("monitors\t{}", report.monitors.len()),
        format!("limits\t{}", listed(&report.limits)),
        // The key, then the German line the viewers show.
        format!(
            "virtual_display\t{}",
            report
                .virtual_display
                .as_ref()
                .map_or("-".to_string(), |display| format!(
                    "{}\t{}",
                    display.chain_key(),
                    display.text()
                ))
        ),
    ])
}

/// The JSON of `probe` (`se screen probe --json`, the MCP tool `screen`):
/// the report with `virtual_display.text`, the German line the viewers
/// show for the host's answer.
pub(super) fn probe_json(report: &ScreenProbeReport) -> Result<Value, String> {
    let mut value = serde_json::to_value(report).map_err(|error| error.to_string())?;
    if let (Some(display), Some(object)) = (
        report.virtual_display.as_ref(),
        value
            .get_mut("virtual_display")
            .and_then(Value::as_object_mut),
    ) {
        object.insert("text".into(), Value::String(display.text()));
    }
    Ok(value)
}

fn number(value: f64) -> String {
    format!("{value:.1}")
}

/// The stations of the path in the order a picture passes them
/// (`stages_ms` of a measurement); other stations follow alphabetically.
const STAGE_ORDER: [&str; 11] = [
    "tick_jitter",
    "capture",
    "convert",
    "encode",
    "worker_handoff",
    "send",
    "network",
    "decode",
    "capture_to_arrival",
    "input",
    "input_inject",
];

/// One `stage_ms` line per station of `report["stages_ms"]` with its `p50` and
/// `p95` in ms; none when the report carries no stations (or none readable).
pub(super) fn stage_lines(report: &Value) -> Vec<String> {
    let Some(Value::Object(stages)) = report.get("stages_ms") else {
        return Vec::new();
    };
    let mut names: Vec<&String> = stages.keys().collect();
    let rank = |name: &str| {
        STAGE_ORDER
            .iter()
            .position(|known| *known == name)
            .unwrap_or(STAGE_ORDER.len())
    };
    names.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
    names
        .into_iter()
        .filter_map(|name| {
            let station = &stages[name];
            let p50 = station.get("p50")?.as_f64()?;
            let p95 = station.get("p95")?.as_f64()?;
            Some(format!(
                "stage_ms\t{name}\tp50={}\tp95={}",
                number(p50),
                number(p95)
            ))
        })
        .collect()
}

pub(super) fn bench_text(report: &BenchReport) -> String {
    let recoveries: Vec<String> = report
        .recoveries
        .iter()
        .map(|value| number(*value))
        .collect();
    let psnr = report.static_psnr_db.map_or("inf".to_string(), number);
    let stages = serde_json::to_value(report).map_or_else(|_| Vec::new(), |v| stage_lines(&v));
    let mut rows = vec![
        format!(
            "bench\tcodec={}\tencoder={}\tdecoder={}\tpath={}",
            report.codec, report.encoder, report.decoder, report.path
        ),
        format!(
            "frames\tsent={}\tshown={}\tcorrupt={}\tkeyframes={}",
            report.frames_sent, report.frames_shown, report.corrupt_frames, report.keyframes
        ),
        // Plan 2026-11-17 P3: the decoder's counters.
        format!(
            "decoder\tlate={}\tdecode_errors={}\topen_failures={}",
            report.late_frames, report.decode_errors, report.decoder_open_failures
        ),
        format!(
            "fps\tmean={}\tmin={}",
            number(report.fps_mean),
            number(report.fps_min)
        ),
        format!(
            "latency_ms\tp50={}\tp95={}\tmax={}",
            number(report.latency_ms.p50),
            number(report.latency_ms.p95),
            number(report.latency_ms.max)
        ),
        format!(
            "bitrate_kbps\tmean={}\tmax={}",
            number(report.bitrate_kbps.mean),
            number(report.bitrate_kbps.max)
        ),
    ];
    rows.extend(stages);
    if let Some(failure) = &report.failure {
        rows.push(format!("failure\t{failure}"));
    }
    if let Some(source) = &report.source {
        rows.push(format!("source\t{source}"));
    }
    match report.host_timing.as_deref() {
        Some("unsupported_by_host") => rows.push(
            "host_timing\tunsupported_by_host\tthe host reports no stations (older version)".into(),
        ),
        Some(state) => rows.push(format!("host_timing\t{state}")),
        None => {}
    }
    if let Some(chain) = &report.host_chain {
        rows.push(format!("host_chain\t{}", chain_text(chain)));
    }
    rows.push(format!("recoveries_ms\t{}", listed(&recoveries)));
    rows.push(format!("static_psnr_db\t{psnr}"));
    lines(rows)
}

/// `key=value` of every stage and limit; `-` where the host reports none.
pub(super) fn chain_text(chain: &ChainReport) -> String {
    let text = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".into());
    let flag = |value: Option<bool>| value.map_or("-".to_string(), |on| on.to_string());
    let count = |value: Option<u64>| value.map_or("-".to_string(), |n| n.to_string());
    let fps = |value: Option<u32>| value.map_or("-".to_string(), |n| n.to_string());
    [
        format!("capture={}", text(&chain.capture_path)),
        format!("fallback={}", text(&chain.capture_fallback)),
        format!("convert={}", text(&chain.convert)),
        format!("rate_capped={}", flag(chain.capture_rate_capped)),
        format!("cursor_embedded={}", flag(chain.cursor_embedded)),
        format!("readbacks={}", count(chain.readbacks)),
        format!("recoveries_continued={}", count(chain.recoveries_continued)),
        format!("recoveries_keyframe={}", count(chain.recoveries_keyframe)),
        format!("fps={}/{}", fps(chain.target_fps), fps(chain.wanted_fps)),
        format!("encode_capacity_fps={}", fps(chain.encode_capacity_fps)),
        format!("fps_limit={}", text(&chain.fps_limit)),
        format!("rate_limit={}", text(&chain.rate_limit)),
        format!("rate_ceiling_kbps={}", count(chain.rate_ceiling_kbps)),
        // Plan 2026-11-17: the rate the encoder is given and its honour.
        format!("encoder_rate_kbps={}", count(chain.encoder_rate_kbps)),
        format!("rate_honour={}", text(&chain.rate_honour)),
        // User 2026-11-25: „Übertragung“ (`--transport`) and the rate the
        // host measured, under the keys of the JSON.
        format!(
            "delivery={}",
            chain.delivery.map_or("-", |delivery| delivery.key())
        ),
        format!("measured_kbps={}", count(chain.measured_kbps)),
        format!("measured_age_ms={}", count(chain.measured_age_ms)),
        format!(
            "capture_compositor_fps={}",
            fps(chain.capture_compositor_fps)
        ),
        format!("capture_acquires_fps={}", fps(chain.capture_acquires_fps)),
        format!(
            "capture_empty_polls_fps={}",
            fps(chain.capture_empty_polls_fps)
        ),
    ]
    .join("\t")
}

/// One `session_stage_us` line per station of `stations` in path order.
fn station_lines(id: &str, stations: &HostStations) -> Vec<String> {
    let named: [(&str, Option<StationUs>); 7] = [
        ("tick_jitter", stations.tick_jitter),
        ("capture", stations.capture),
        ("convert", stations.convert),
        ("encode", stations.encode),
        ("worker_handoff", stations.worker_handoff),
        ("send", stations.send),
        ("input_inject", stations.input_inject),
    ];
    named
        .into_iter()
        .filter_map(|(name, station)| {
            let station = station?;
            Some(format!(
                "session_stage_us\t{id}\t{name}\tp50={}\tp95={}",
                station.p50_us, station.p95_us
            ))
        })
        .collect()
}

pub(super) fn sessions_json(sessions: &[SessionView]) -> Value {
    json!({ "sessions": sessions })
}

pub(super) fn sessions_text(sessions: &[SessionView]) -> String {
    let mut rows = vec![format!("sessions\t{}", sessions.len())];
    rows.extend(sessions.iter().map(|session| {
        let controlling = if session.controlling { "yes" } else { "no" };
        [
            "session".to_string(),
            session.id.clone(),
            session.device_name.clone(),
            session.relation.clone(),
            session.room_id.clone().unwrap_or_else(|| "-".into()),
            session.mode.key().to_string(),
            session.source.clone(),
            session.state.key().to_string(),
            session.codec.clone().unwrap_or_else(|| "-".into()),
            session.path.clone(),
            format!("{}fps", session.fps),
            format!("{}kbps", session.bitrate_kbps),
            format!("controlling={controlling}"),
        ]
        .join("\t")
    }));
    // BK0: stages, limits and station times of each session.
    for session in sessions {
        if let Some(chain) = &session.chain {
            rows.push(format!(
                "session_chain\t{}\t{}",
                session.id,
                chain_text(chain)
            ));
        }
        if let Some(stations) = &session.stations {
            rows.extend(station_lines(&session.id, stations));
        }
    }
    lines(rows)
}

pub(super) fn stop_json(count: usize) -> Value {
    json!({ "stopped": count })
}

/// One device with the result of its probe (`--probe`).
type Probed = Option<Result<ScreenProbeReport, String>>;

pub(super) fn devices_json(choices: &[DeviceChoice], probes: &[Probed]) -> Value {
    let devices: Vec<Value> = choices
        .iter()
        .zip(probes)
        .map(|(choice, probe)| {
            let probe = match probe {
                Some(Ok(report)) => serde_json::to_value(report).unwrap_or(Value::Null),
                Some(Err(error)) => json!({ "error": error }),
                None => Value::Null,
            };
            json!({
                "target": choice.endpoint,
                "device_id": choice.device_id,
                "name": choice.name,
                "relation": choice.relation,
                "room": choice.room,
                "online": choice.online,
                "probe": probe,
            })
        })
        .collect();
    json!({ "devices": devices })
}

pub(super) fn devices_text(choices: &[DeviceChoice], probes: &[Probed]) -> String {
    let mut rows = vec![format!("devices\t{}", choices.len())];
    rows.extend(choices.iter().zip(probes).map(|(choice, probe)| {
        let room = choice.room.as_deref().unwrap_or("-");
        let online = if choice.online { "online" } else { "offline" };
        let facts = match probe {
            Some(Ok(report)) if report.supported => {
                format!(
                    "\tview={}\tcontrol={}",
                    report.view.key(),
                    report.control.key()
                )
            }
            Some(Ok(_)) => "\tscreen=unsupported".to_string(),
            Some(Err(error)) => format!("\tprobe_error={}", error.replace(['\t', '\n'], " ")),
            None => String::new(),
        };
        format!(
            "device\t{}\t{}\t{}\t{room}\t{online}{facts}",
            choice.endpoint, choice.name, choice.relation
        )
    }));
    lines(rows)
}
