//! `se quickshare` (alias `se qs`) command execution and transfer polling.
//!
//! Exit codes:
//! - `0`: success
//! - `1`: runtime / protocol / transfer error
//! - `2`: usage / argument validation error
//! - `3`: rejected, cancelled, or timed out

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::daemon::{
    quickshare_accept_offer, quickshare_cancel_transfer, quickshare_reject_offer,
    quickshare_release_discovery_lease, quickshare_renew_discovery_lease, quickshare_send,
    quickshare_set_visibility, quickshare_status_offline_or_peek, quickshare_status_peek,
    quickshare_update_settings, QsSettingPatch,
};
use crate::quickshare::{now_unix_secs, QsSendPayload, DISCOVERY_LEASE_TTL_SECS};

pub(super) use super::quickshare_args::QuickshareArgs;
use super::quickshare_args::{
    build_send_payload, parse_port_arg, resolve_cli_local_path, validate_visibility_args,
    BleToggle, QuickshareCmd,
};
use super::quickshare_output::{
    exit_code_for_transfer_state, print_config, print_devices, print_offers, print_send_result,
    print_send_started, print_status, print_transfers, EXIT_OK, EXIT_REJECTED_OR_CANCELLED,
    EXIT_USAGE,
};

struct DiscoveryLeaseGuard {
    client_id: String,
    active: bool,
}

impl DiscoveryLeaseGuard {
    fn acquire(prefix: &str, ttl_secs: u64) -> Result<Self, String> {
        let client_id = format!("{prefix}-{}", std::process::id());
        quickshare_renew_discovery_lease(client_id.clone(), Some(ttl_secs))?;
        Ok(Self {
            client_id,
            active: true,
        })
    }

    fn renew(&self, ttl_secs: u64) {
        let _ = quickshare_renew_discovery_lease(self.client_id.clone(), Some(ttl_secs));
    }
}

impl Drop for DiscoveryLeaseGuard {
    fn drop(&mut self) {
        if self.active {
            self.active = false;
            let _ = quickshare_release_discovery_lease(self.client_id.clone());
        }
    }
}

fn usage_error(msg: &str) -> Result<i32, String> {
    let _ = writeln!(io::stderr(), "se quickshare: {msg}");
    Ok(EXIT_USAGE)
}

fn install_interrupt_flag() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    let handler_flag = Arc::clone(&flag);
    let _ = ctrlc::set_handler(move || {
        handler_flag.store(true, Ordering::SeqCst);
    });
    flag
}

pub(super) fn run(args: QuickshareArgs) -> Result<i32, String> {
    match args.command {
        QuickshareCmd::Status { json } => {
            let snap = quickshare_status_offline_or_peek()?;
            print_status(&snap, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Visibility {
            mode,
            minutes,
            json,
        } => {
            let vis = match validate_visibility_args(mode, minutes, now_unix_secs()) {
                Ok(v) => v,
                Err(msg) => return usage_error(&msg),
            };
            let snap = quickshare_set_visibility(vis)?;
            print_status(&snap, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Devices { timeout, json } => {
            if !(1..=120).contains(&timeout) {
                return usage_error("--timeout muss zwischen 1 und 120 Sekunden liegen");
            }
            let interrupted = install_interrupt_flag();
            let lease = DiscoveryLeaseGuard::acquire("cli-devices", DISCOVERY_LEASE_TTL_SECS)?;
            let deadline = Instant::now() + Duration::from_secs(timeout);
            let mut next_renew = Instant::now() + Duration::from_secs(15);
            while Instant::now() < deadline && !interrupted.load(Ordering::SeqCst) {
                if Instant::now() >= next_renew {
                    lease.renew(DISCOVERY_LEASE_TTL_SECS);
                    next_renew = Instant::now() + Duration::from_secs(15);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            let snap = quickshare_status_offline_or_peek()?;
            drop(lease);
            print_devices(&snap.peers, json)?;
            Ok(if interrupted.load(Ordering::SeqCst) {
                EXIT_REJECTED_OR_CANCELLED
            } else {
                EXIT_OK
            })
        }
        QuickshareCmd::Send {
            target,
            paths,
            text,
            url,
            title,
            timeout,
            no_wait,
            json,
        } => {
            if !(5..=300).contains(&timeout) {
                return usage_error("--timeout muss zwischen 5 und 300 Sekunden liegen");
            }
            let payload = match build_send_payload(paths, text, url, title) {
                Ok(p) => p,
                Err(msg) => return usage_error(&msg),
            };
            run_send(target, payload, timeout, no_wait, json)
        }
        QuickshareCmd::Offers { json } => {
            let snap = quickshare_status_offline_or_peek()?;
            print_offers(&snap.pending_offers, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Accept {
            offer_id,
            dir,
            wait,
            json,
        } => {
            let resolved_dir = match dir {
                None => None,
                Some(raw) => match resolve_cli_local_path(&raw) {
                    Ok(p) => Some(p),
                    Err(msg) => return usage_error(&msg),
                },
            };
            let snap = quickshare_accept_offer(offer_id.clone(), resolved_dir)?;
            if !wait {
                print_transfers(&snap.transfers, true, json)?;
                return Ok(EXIT_OK);
            }
            wait_for_transfer(&offer_id, Duration::from_secs(300), json, false)
        }
        QuickshareCmd::Reject { offer_id, json } => {
            let snap = quickshare_reject_offer(offer_id)?;
            print_offers(&snap.pending_offers, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Cancel { transfer_id, json } => {
            let snap = quickshare_cancel_transfer(transfer_id)?;
            print_transfers(&snap.transfers, true, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Transfers { all, json } => {
            let snap = quickshare_status_offline_or_peek()?;
            print_transfers(&snap.transfers, all, json)?;
            Ok(EXIT_OK)
        }
        QuickshareCmd::Config {
            device_name,
            download_dir,
            port,
            ble,
            json,
        } => {
            if device_name.is_none() && download_dir.is_none() && port.is_none() && ble.is_none() {
                let snap = quickshare_status_offline_or_peek()?;
                print_config(&snap, json)?;
                return Ok(EXIT_OK);
            }
            let port_patch = match port.as_deref() {
                None => QsSettingPatch::Keep,
                Some(raw) => match parse_port_arg(raw) {
                    Ok(p) => p,
                    Err(msg) => return usage_error(&msg),
                },
            };
            let dn_patch = match device_name {
                None => QsSettingPatch::Keep,
                Some(v) if v.trim().is_empty() => QsSettingPatch::Clear,
                Some(v) => QsSettingPatch::Set(v),
            };
            let dd_patch = match download_dir {
                None => QsSettingPatch::Keep,
                Some(v) if v.trim().is_empty() => QsSettingPatch::Clear,
                Some(v) => match resolve_cli_local_path(&v) {
                    Ok(p) => QsSettingPatch::Set(p),
                    Err(msg) => return usage_error(&msg),
                },
            };
            let ble_opt = ble.map(|b| matches!(b, BleToggle::On));
            let snap = quickshare_update_settings(dn_patch, dd_patch, port_patch, ble_opt)?;
            print_config(&snap, json)?;
            Ok(EXIT_OK)
        }
    }
}

fn run_send(
    target: String,
    payload: QsSendPayload,
    timeout: u64,
    no_wait: bool,
    json: bool,
) -> Result<i32, String> {
    let known = quickshare_status_peek()?
        .map(|s| {
            s.peers
                .iter()
                .any(|p| p.endpoint_id == target || p.name.eq_ignore_ascii_case(&target))
        })
        .unwrap_or(false);
    let _lease = if !known {
        let lease = DiscoveryLeaseGuard::acquire("cli-send", DISCOVERY_LEASE_TTL_SECS)?;
        let discover_until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < discover_until {
            if let Some(snap) = quickshare_status_peek()? {
                if snap
                    .peers
                    .iter()
                    .any(|p| p.endpoint_id == target || p.name.eq_ignore_ascii_case(&target))
                {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Some(lease)
    } else {
        None
    };

    let (transfer_id, snap) = quickshare_send(target, payload, Some(timeout))?;
    drop(_lease);
    if no_wait {
        print_send_started(&transfer_id, &snap, json)?;
        return Ok(EXIT_OK);
    }
    wait_for_transfer(
        &transfer_id,
        Duration::from_secs(timeout.saturating_add(60)),
        json,
        true,
    )
}

fn wait_for_transfer(
    transfer_id: &str,
    max_wait: Duration,
    json: bool,
    emit_pin_stderr: bool,
) -> Result<i32, String> {
    let interrupted = install_interrupt_flag();
    let deadline = Instant::now() + max_wait;
    let mut printed_pin = false;
    loop {
        if interrupted.load(Ordering::SeqCst) {
            return cancel_wait(transfer_id, false, json);
        }
        let Some(snap) = quickshare_status_peek()? else {
            return Err("Hintergrunddienst wurde während der Übertragung beendet".into());
        };
        if let Some(rec) = snap.transfers.iter().find(|t| t.transfer_id == transfer_id) {
            if emit_pin_stderr && !printed_pin {
                if let Some(pin) = &rec.pin_code {
                    let _ = writeln!(io::stderr(), "Quick Share Bestätigungscode (PIN): {pin}");
                    printed_pin = true;
                }
            }
            if rec.state.is_terminal() {
                print_send_result(rec, json)?;
                return Ok(exit_code_for_transfer_state(rec.state));
            }
        }
        if Instant::now() >= deadline {
            return cancel_wait(transfer_id, true, json);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn cancellation_state(
    id: &str,
    result: Result<Option<crate::quickshare::QsTransferState>, String>,
) -> Result<crate::quickshare::QsTransferState, String> {
    let detail = match result {
        Ok(Some(state)) if state.is_terminal() => return Ok(state),
        Ok(Some(state)) => super::quickshare_output::state_name(state).to_owned(),
        Ok(None) => "Übertragung fehlt im Dienststatus".to_owned(),
        Err(error) => error,
    };
    Err(format!(
        "Abbruch für {id} nicht bestätigt: {detail}; Status mit se quickshare transfers prüfen"
    ))
}

fn cancel_wait(id: &str, timed_out: bool, json: bool) -> Result<i32, String> {
    let result = quickshare_cancel_transfer(id.to_owned()).map(|snapshot| {
        snapshot
            .transfers
            .iter()
            .find(|t| t.transfer_id == id)
            .map(|t| t.state)
    });
    let confirmed = cancellation_state(id, result);
    if json {
        let value = match &confirmed {
            Ok(state) => serde_json::json!({
                "transfer_id": id, "state": super::quickshare_output::state_name(*state),
                "cancelled": *state == crate::quickshare::QsTransferState::Cancelled,
                "wait_timed_out": timed_out,
            }),
            Err(error) => serde_json::json!({
                "transfer_id": id, "error":error, "cancelled":null, "wait_timed_out":timed_out,
            }),
        };
        super::file_output::line(value)?;
    }
    let state = confirmed?;
    if !json {
        if state == crate::quickshare::QsTransferState::Cancelled {
            let message = if timed_out {
                "Zeitüberschreitung beim Warten"
            } else {
                "Übertragung abgebrochen"
            };
            let _ = writeln!(io::stderr(), "se quickshare: {message}");
        } else {
            let _ = writeln!(
                io::stderr(),
                "se quickshare: {id}: {}",
                super::quickshare_output::state_name(state)
            );
        }
    }
    Ok(exit_code_for_transfer_state(state))
}

#[cfg(test)]
mod cancellation_tests {
    use super::cancellation_state;
    use crate::quickshare::QsTransferState::*;

    #[test]
    fn m8_quickshare_distinguishes_cancel_completion_and_ipc_failure() {
        for state in [Completed, Cancelled, Failed, TimedOut, Rejected] {
            assert_eq!(cancellation_state("t1", Ok(Some(state))).unwrap(), state);
        }
        for result in [Ok(None), Ok(Some(InProgress)), Err("ipc".into())] {
            let error = cancellation_state("t1", result).unwrap_err();
            assert!(error.contains("t1") && error.contains("se quickshare transfers"));
        }
    }
}
