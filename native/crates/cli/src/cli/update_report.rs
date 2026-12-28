//! The report of `se update` (text and JSON).
use super::*;

pub(super) fn print(
    report: &Report<'_>,
    status: &str,
    installed: Option<&Installed>,
    staged_signature: Option<&str>,
    helper_start: Option<HelperStart>,
    json: bool,
) -> Result<(), String> {
    let check = report.check;
    let note = handoff_note(status, helper_start);
    // `None` when this run installed and staged nothing.
    let signature = installed
        .map(|installed| installed.unsigned.map_or("verified", UnsignedFeed::code))
        .or(staged_signature);
    if json {
        let installed = installed.map(|installed| {
            serde_json::json!({
                "path": installed.target,
                "sha256": installed.sha256,
                "worker": installed.completed.worker,
                "worker_error": installed.completed.worker_error,
            })
        });
        let value = serde_json::json!({
            "status": status,
            "current_version": check.current_version,
            "feed_version": check.feed_version,
            "update_available": check.update_available,
            "source": check.source,
            "installation": report.installation,
            "installed": installed,
            "note": note,
            "signature": signature,
            "previous_update_error": report.failure.as_ref().and_then(|f| f.error.as_ref()),
            "update_failure": report.failure,
            "can_apply": report.can_apply,
            "active_blocker": report.active_blocker,
            "deferred_update": report.deferred,
            // The app's "Auto-Update pausiert (zurückgerollt auf v…)".
            "auto_update_paused_at": crate::updater::pinned_version(),
            "startup_check": crate::updater::startup_check_enabled(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
        );
        return Ok(());
    }
    println!("status\t{status}");
    println!("current_version\t{}", check.current_version);
    println!("feed_version\t{}", check.feed_version);
    println!("source\t{}", clean(&check.source));
    match report.installation {
        Installation::TerminalOnly { cli } => {
            println!("installation\tterminal_only\t{}", cli.display());
        }
        Installation::Desktop { cli, app } => {
            let (app, cli) = (app.display(), cli.display());
            println!("installation\tdesktop\t{app}\tse={cli}");
        }
    }
    if let Some(installed) = installed {
        let (path, sha256) = (installed.target.display(), &installed.sha256);
        println!("installed\t{path}\tsha256={sha256}");
        match (
            &installed.completed.worker,
            &installed.completed.worker_error,
        ) {
            (Some(handoff), _) => println!("worker\t{}", handoff_code(*handoff)),
            (None, Some(error)) => println!("worker\terror\t{}", clean(error)),
            (None, None) => println!("worker\tunknown"),
        }
    }
    if let Some(signature) = signature {
        println!("signature\t{signature}");
    }
    if let Some(note) = note {
        println!("note\t{note}");
    }
    for line in failure::lines(report.failure.as_ref()) {
        println!("{line}");
    }
    if !report.can_apply {
        println!("can_apply\tfalse\tinstallation is not writable by this account");
    }
    if let Some(blocker) = &report.active_blocker {
        println!("active_blocker\t{}\t{}", blocker.code, clean(blocker.reason));
    }
    if let Some(deferred) = &report.deferred {
        let warn = if deferred.long_deferred {
            "\tWARNING: deferred >24h"
        } else {
            ""
        };
        println!(
            "deferred_update\t{}\t{}\t{}s\tattempts={}{warn}",
            clean(&deferred.version),
            clean(&deferred.code),
            deferred.deferred_seconds,
            deferred.attempts
        );
    }
    if let Some(line) = paused_line(crate::updater::pinned_version().as_deref()) {
        println!("{line}");
    }
    println!(
        "startup_check\t{}",
        if crate::updater::startup_check_enabled() {
            "on"
        } else {
            "off"
        }
    );
    Ok(())
}

pub(super) fn handoff_note(
    status: &str,
    helper_start: Option<HelperStart>,
) -> Option<&'static str> {
    if status != "handed_to_updater" {
        return None;
    }
    match helper_start {
        Some(HelperStart::Background) => Some(DESKTOP_BACKGROUND_NOTE),
        _ => Some(DESKTOP_NOTE),
    }
}

/// The app shows an automatic-update pause after a rollback; the terminal
/// names it the same way.
pub(super) fn paused_line(pinned: Option<&str>) -> Option<String> {
    pinned.map(|version| format!("auto_update\tpaused after a rollback to {}", clean(version)))
}

pub(super) fn handoff_code(handoff: WorkerHandoff) -> &'static str {
    match handoff {
        WorkerHandoff::NotRunning => "not_running",
        WorkerHandoff::Current => "current",
        WorkerHandoff::Replaced => "replaced",
    }
}

pub(super) fn clean(value: &str) -> String {
    value.replace(['\t', '\r', '\n'], " ")
}
