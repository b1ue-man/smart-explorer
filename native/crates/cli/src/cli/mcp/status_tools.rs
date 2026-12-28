//! `status` and `connections`: the same documents as `se doctor --json`,
//! `se share status --json`, `se background status --json` and
//! `se connections list --json`, condensed and annotated with the target to
//! use and how commands run there.
use super::response;
use super::session::Session;
use rmcp::model::CallToolResult;
use serde_json::{json, Value};

pub(super) fn status(session: &Session) -> Result<CallToolResult, String> {
    let runtime = crate::mcp_launcher::status_value();
    if runtime["state"] == "update_in_progress" || runtime["state"] == "update_recovery_required" {
        return Ok(response::ok(
            json!({"mcp":{"runtime":runtime,"update_failure":update_failure(),"update_deferred":update_deferred(),"session_directory":session.directory,"jobs":session.jobs.list().iter().map(|job|job.summary_value()).collect::<Vec<_>>()}}),
        ));
    }
    let _operation = crate::mcp_launcher::operation()?;
    session.negotiate_runtime()?;
    let (installation, healthy) = crate::cli::doctor::doctor_value()?;
    let share = match crate::cli::share::status_value() {
        Ok(value) => share_summary(&value),
        Err(error) => json!({ "error": error }),
    };
    let running = session
        .jobs
        .list()
        .iter()
        .filter(|job| job.end().is_none())
        .count();
    Ok(response::ok(json!({
        "healthy": healthy,
        "installation": installation,
        "share": share,
        "mcp": {
            "server": "smart-explorer",
            "version": env!("CARGO_PKG_VERSION"),
            "executable": session.executable,
            "session_directory": session.directory,
            "running_jobs": running,
            "runtime": crate::mcp_launcher::status_value(),
            "update_failure": update_failure(),
            "update_deferred": update_deferred(),
        },
        "plugins": crate::cli::plugin::status_value(),
        "background": crate::cli::background::status_value(),
        "desktop": crate::desktop::status_value(),
        "vaults": crate::cli::vault::output::vaults_summary(),
        "sync_setups": sync_summary(),
    })))
}

/// The update helper's last failure or the unfinished update of this
/// installation: `error`, German `reason`, `next_action` (what happens next
/// on its own) and `pending` (`updater::UpdateFailure`); `null` without one.
/// The runtime state alone only says `update_recovery_required`.
fn update_failure() -> Value {
    crate::updater::last_update_failure()
        .and_then(|failure| serde_json::to_value(failure).ok())
        .unwrap_or(Value::Null)
}

fn update_deferred() -> Value {
    crate::updater::load_deferred_update()
        .and_then(|deferred| serde_json::to_value(deferred).ok())
        .unwrap_or(Value::Null)
}

/// How many sync setups exist and how to read them; the settings themselves
/// stay in `se sync list --json` (`se` tool).
fn sync_summary() -> Value {
    match crate::syncjobs::load_report() {
        Ok(report) => json!({
            "count": report.jobs.len(),
            "broken": report.broken.len(),
            "full_list": "se tool with [\"sync\",\"list\",\"--json\"]",
        }),
        Err(error) => json!({ "error": error.to_string() }),
    }
}

/// The parts of `se share status --json` an agent needs; recent events and
/// historic requests stay in the full command (`se` tool).
fn share_summary(status: &Value) -> Value {
    let count = |key: &str| status[key].as_array().map_or(0, Vec::len);
    json!({
        "worker": status["worker"],
        "contacts": status["contacts"],
        "rooms": status["rooms"],
        "routes": status["routes"],
        "route_measurement_note": status["route_measurement_note"],
        // R3/R9 (plan 2026-11-06): rejected sessions with reason and way to
        // allow them are `routes.access`; devices that cannot open this
        // device's exports and open rights are these two.
        "access_gaps": status["access_gaps"],
        "rights_pending": status["rights_pending"],
        // E17 (plan M22): the Direct-code renewal and the devices it waits
        // for, the same object as `se share status --json`; `null` without one.
        "code_renewal": status["code_renewal"],
        "pending_requests": status["pending_requests"],
        "requests": count("requests"),
        "grants": count("grants"),
        "full_status": "se tool with [\"share\",\"status\",\"--json\"]",
    })
}

pub(super) fn connections() -> Result<CallToolResult, String> {
    let rows = crate::cli::connections::connections_value()?;
    let mut items = match rows {
        Value::Array(items) => items,
        _ => Vec::new(),
    };
    for row in &mut items {
        annotate(row, &crate::cli::exec_peer::os_of);
    }
    Ok(response::ok(json!({ "connections": items })))
}

/// Adds `target` and `exec` (how commands run there), and for a Share peer
/// its `os` once an Exec answer named it (`os_of`), else null: Windows peers
/// run commands in PowerShell, Linux and Android peers in the login shell.
fn annotate(row: &mut Value, os_of: &dyn Fn(&str) -> Option<String>) {
    let protocol = row["protocol"].as_str().unwrap_or_default().to_string();
    let kind = row["kind"].as_str().unwrap_or_default().to_string();
    let (target, exec) = if protocol == "gdrive" {
        ("gdrive:///".to_string(), None)
    } else if protocol == "share" {
        let endpoint = row["endpoint"]
            .as_str()
            .or_else(|| row["account"].as_str())
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_string();
        let exec = matches!(kind.as_str(), "direct" | "room-member").then_some("share");
        (format!("{endpoint}/"), exec)
    } else {
        let label = row["label"].as_str().unwrap_or_default();
        (format!("@{label}:/"), (protocol == "sftp").then_some("ssh"))
    };
    let os = (exec == Some("share"))
        .then(|| os_of(target.as_str()))
        .flatten();
    if let Value::Object(fields) = row {
        fields.insert("target".into(), json!(target));
        fields.insert("exec".into(), json!(exec));
        if exec == Some("share") {
            fields.insert("os".into(), json!(os));
        }
    }
}

// Stage tests of the vault functions of `se mcp` (VLT-M9): Linux only, and
// `#[ignore]`d until their stage gives them `SMART_EXPLORER_VAULT_SE_BIN`.
#[cfg(all(test, target_os = "linux"))]
#[path = "vault_task_client.rs"]
mod vault_task_client;
#[cfg(all(test, target_os = "linux"))]
#[path = "vault_task_tests.rs"]
mod vault_task_tests;

#[cfg(test)]
mod tests {
    use super::{annotate, share_summary, sync_summary};
    use serde_json::json;

    #[test]
    fn luecken_task_mcp_status_has_background_and_sync_setups() {
        let background = crate::cli::background::status_value();
        for key in [
            "sync_at_login",
            "paused",
            "check_interval_seconds",
            "autopause",
        ] {
            assert!(background.get(key).is_some(), "missing {key}");
        }
        let sync = sync_summary();
        assert!(sync.get("count").is_some() || sync.get("error").is_some());
    }

    #[test]
    fn mcp_task_connections_name_their_target_and_exec_kind() {
        let known =
            |endpoint: &str| (endpoint == "share://direct/c1/").then(|| "windows".to_string());
        let annotate = |row: &mut serde_json::Value| annotate(row, &known);
        let mut sftp = json!({"protocol": "sftp", "label": "prod", "account": "sftp://a@h:22/srv"});
        annotate(&mut sftp);
        assert_eq!(sftp["target"], "@prod:/");
        assert_eq!(sftp["exec"], "ssh");
        let mut dav = json!({"protocol": "webdav", "label": "cloud"});
        annotate(&mut dav);
        assert_eq!(dav["exec"], json!(null));
        let mut drive = json!({"protocol": "gdrive", "label": "Google Drive"});
        annotate(&mut drive);
        assert_eq!(drive["target"], "gdrive:///");
        assert_eq!(drive["exec"], json!(null));
        let mut peer =
            json!({"protocol": "share", "kind": "direct", "endpoint": "share://direct/c1"});
        annotate(&mut peer);
        assert_eq!(peer["target"], "share://direct/c1/");
        assert_eq!(peer["exec"], "share");
        // The OS a Share peer's Exec answer named; unknown before.
        assert_eq!(peer["os"], "windows");
        let mut other =
            json!({"protocol": "share", "kind": "room-member", "endpoint": "share://room/r/d"});
        annotate(&mut other);
        assert_eq!(other["exec"], "share");
        assert!(other["os"].is_null());
        assert!(sftp.get("os").is_none());
        let summary =
            share_summary(&json!({"worker": {"running": true}, "grants": [1, 2], "events": [1]}));
        assert_eq!(summary["grants"], 2);
        assert!(summary.get("events").is_none());
    }

    #[test]
    fn code_renewal_surface_task_mcp_share_summary_carries_the_renewal_object() {
        // E17 (code-oberflaechen co-mcp): `share.code_renewal` is the object of
        // `se share status --json`; without a renewal it is null, and the other
        // parts of the share summary stay as they are.
        let status = json!({
            "contacts": [{"id": "c1"}],
            "routes": {"direct": 1},
            "grants": [],
            "code_renewal": {
                "active": true,
                "generation": 3,
                "pending_devices": 2,
                "pending_names": ["P", "Q"],
                "summary": "Direct code is being renewed, 2 devices pending"
            },
        });
        let summary = share_summary(&status);
        assert_eq!(summary["code_renewal"], status["code_renewal"]);
        assert_eq!(summary["contacts"], status["contacts"]);
        assert_eq!(summary["routes"], status["routes"]);
        assert_eq!(summary["grants"], 0);

        let without = share_summary(&json!({"contacts": [], "routes": null, "grants": []}));
        assert!(without.get("code_renewal").is_some());
        assert!(without["code_renewal"].is_null());
    }
}
