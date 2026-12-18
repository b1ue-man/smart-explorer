//! Human-readable and `--json` output formatting plus exit-code mapping for `se quickshare`.

use serde_json::json;

use crate::format::format_bytes;
use crate::quickshare::{
    now_unix_secs, QsBleMode, QsBleStatus, QsOfferSummary, QsPeer, QsSnapshot,
    QsTransferDirection, QsTransferRecord, QsTransferState, QsVisibility,
};

pub(super) const EXIT_OK: i32 = 0;
pub(super) const EXIT_ERROR: i32 = 1;
pub(super) const EXIT_USAGE: i32 = 2;
pub(super) const EXIT_REJECTED_OR_CANCELLED: i32 = 3;

pub(super) fn exit_code_for_transfer_state(state: QsTransferState) -> i32 {
    match state {
        QsTransferState::Completed => EXIT_OK,
        QsTransferState::Rejected | QsTransferState::Cancelled | QsTransferState::TimedOut => {
            EXIT_REJECTED_OR_CANCELLED
        }
        QsTransferState::Failed => EXIT_ERROR,
        QsTransferState::Connecting
        | QsTransferState::WaitingForAccept
        | QsTransferState::InProgress => EXIT_OK,
    }
}

pub(super) fn state_name(state: QsTransferState) -> &'static str {
    match state {
        QsTransferState::Connecting => "connecting",
        QsTransferState::WaitingForAccept => "waiting_for_accept",
        QsTransferState::InProgress => "in_progress",
        QsTransferState::Completed => "completed",
        QsTransferState::Rejected => "rejected",
        QsTransferState::Cancelled => "cancelled",
        QsTransferState::TimedOut => "timed_out",
        QsTransferState::Failed => "failed",
    }
}

pub(super) fn format_status_text(snap: &QsSnapshot, now_unix: u64) -> String {
    let mut out = String::new();
    let vis_label = snap.visibility.label(now_unix);
    let port = snap
        .bound_port
        .map(|p| p.to_string())
        .unwrap_or_else(|| "nicht gebunden".into());
    let cfg_port = snap
        .configured_port
        .map(|p| p.to_string())
        .unwrap_or_else(|| "auto".into());
    let ble = match &snap.ble_status {
        QsBleStatus::Inactive => "inaktiv".into(),
        QsBleStatus::Active { mode } => match mode {
            QsBleMode::Notify => "aktiv (notify)".into(),
            QsBleMode::Silent => "aktiv (silent)".into(),
        },
        QsBleStatus::Unavailable { reason } => format!("nicht verfügbar ({reason})"),
    };
    let active_transfers = snap
        .transfers
        .iter()
        .filter(|t| !t.state.is_terminal())
        .count();
    out.push_str(&format!(
        "Zustand:        {}\n",
        if snap.running { "aktiv" } else { "ruhend" }
    ));
    out.push_str(&format!("Sichtbarkeit:   {vis_label}\n"));
    if let QsVisibility::Temporary { until_unix } = snap.visibility.normalized_at(now_unix) {
        out.push_str(&format!("Ablauf (Unix):  {until_unix}\n"));
    }
    out.push_str(&format!("Gerätename:     {}\n", snap.device_name));
    out.push_str(&format!("Download-Ordner:{}\n", snap.download_dir));
    out.push_str(&format!("TCP-Port:       {port} (Konfiguration: {cfg_port})\n"));
    out.push_str(&format!(
        "BLE:            {} (aktiviert: {})\n",
        ble,
        if snap.ble_enabled { "ja" } else { "nein" }
    ));
    out.push_str(&format!(
        "Gefundene:      {} Gerät(e), {} offene(s) Angebot(e), {} aktive Übertragung(en) ({} gesamt)\n",
        snap.peers.len(),
        snap.pending_offers.len(),
        active_transfers,
        snap.transfers.len()
    ));
    if !snap.firewall_note.is_empty() {
        out.push_str(&format!("Firewall:       {}\n", snap.firewall_note));
    }
    if let Some(err) = &snap.last_error {
        out.push_str(&format!("Letzter Fehler: {err}\n"));
    }
    out
}

pub(super) fn format_devices_text(peers: &[QsPeer]) -> String {
    if peers.is_empty() {
        return "Keine Quick-Share-Geräte im LAN gefunden.\n".into();
    }
    let mut out = String::new();
    for peer in peers {
        let addrs: Vec<String> = peer.addresses.iter().map(ToString::to_string).collect();
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\n",
            peer.endpoint_id,
            peer.name,
            peer.device_type.label(),
            addrs.join(",")
        ));
    }
    out
}

pub(super) fn format_offers_text(offers: &[QsOfferSummary]) -> String {
    if offers.is_empty() {
        return "Keine offenen Quick-Share-Angebote.\n".into();
    }
    let mut out = String::new();
    for offer in offers {
        let mut details = Vec::new();
        if !offer.files.is_empty() {
            let names: Vec<&str> = offer.files.iter().map(|f| f.name.as_str()).collect();
            details.push(format!(
                "{} Datei(en) ({}): {}",
                offer.files.len(),
                format_bytes(offer.total_bytes),
                names.join(", ")
            ));
        }
        if let Some(title) = &offer.text_title {
            details.push(format!("Text/Link: {title}"));
        }
        if let Some(ssid) = &offer.wifi_ssid {
            details.push(format!("WLAN: {ssid}"));
        }
        out.push_str(&format!(
            "{}\tPIN {}\t{} ({})\t{}\n",
            offer.offer_id,
            offer.pin_code,
            offer.sender_name,
            offer.sender_device_type.label(),
            details.join("; ")
        ));
    }
    out
}

pub(super) fn format_transfers_text(transfers: &[QsTransferRecord], all: bool) -> String {
    let rows: Vec<&QsTransferRecord> = transfers
        .iter()
        .filter(|t| all || !t.state.is_terminal())
        .collect();
    if rows.is_empty() {
        return if all {
            "Keine Quick-Share-Übertragungen im Verlauf.\n".into()
        } else {
            "Keine aktiven Quick-Share-Übertragungen.\n".into()
        };
    }
    let mut out = String::new();
    for rec in rows {
        let dir = match rec.direction {
            QsTransferDirection::Incoming => "in",
            QsTransferDirection::Outgoing => "out",
        };
        let pin = rec
            .pin_code
            .as_deref()
            .map(|p| format!(" PIN={p}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}/{}{}\n",
            rec.transfer_id,
            dir,
            state_name(rec.state),
            rec.peer_name,
            format_bytes(rec.transferred_bytes),
            format_bytes(rec.total_bytes),
            pin
        ));
        for path in &rec.saved_paths {
            out.push_str(&format!("  gespeichert: {path}\n"));
        }
        for txt in &rec.received_texts {
            out.push_str(&format!("  text: {}\n", txt.preview));
            if let Some(saved) = &txt.saved_path {
                out.push_str(&format!("  text-datei: {saved}\n"));
            }
        }
        for wifi in &rec.received_wifi {
            // Never expose raw Wi-Fi passwords in plain text logs.
            out.push_str(&format!(
                "  wlan: {} ({}, Passwort über --json abrufbar)\n",
                wifi.ssid,
                wifi.security.label()
            ));
        }
        if let Some(note) = &rec.note {
            out.push_str(&format!("  hinweis: {note}\n"));
        }
        if let Some(err) = &rec.error {
            out.push_str(&format!("  fehler: {err}\n"));
        }
    }
    out
}

pub(super) fn format_config_text(snap: &QsSnapshot) -> String {
    let port = snap
        .configured_port
        .map(|p| p.to_string())
        .unwrap_or_else(|| "auto".into());
    let bound = snap
        .bound_port
        .map(|p| p.to_string())
        .unwrap_or_else(|| "nicht gebunden".into());
    format!(
        "Gerätename:      {}\nDownload-Ordner: {}\nTCP-Port:        {} (aktiv: {})\nBLE:             {}\nFirewall:        {}\n",
        snap.device_name,
        snap.download_dir,
        port,
        bound,
        if snap.ble_enabled { "on" } else { "off" },
        snap.firewall_note
    )
}

pub(super) fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let line = serde_json::to_string_pretty(value)
        .map_err(|e| format!("JSON serialisieren: {e}"))?;
    println!("{line}");
    Ok(())
}

pub(super) fn print_status(snap: &QsSnapshot, json_out: bool) -> Result<(), String> {
    if json_out {
        print_json(snap)
    } else {
        print!("{}", format_status_text(snap, now_unix_secs()));
        Ok(())
    }
}

pub(super) fn print_devices(peers: &[QsPeer], json_out: bool) -> Result<(), String> {
    if json_out {
        print_json(&json!({ "devices": peers }))
    } else {
        print!("{}", format_devices_text(peers));
        Ok(())
    }
}

pub(super) fn print_offers(offers: &[QsOfferSummary], json_out: bool) -> Result<(), String> {
    if json_out {
        print_json(&json!({ "offers": offers }))
    } else {
        print!("{}", format_offers_text(offers));
        Ok(())
    }
}

pub(super) fn print_transfers(
    transfers: &[QsTransferRecord],
    all: bool,
    json_out: bool,
) -> Result<(), String> {
    if json_out {
        let filtered: Vec<&QsTransferRecord> = transfers
            .iter()
            .filter(|t| all || !t.state.is_terminal())
            .collect();
        print_json(&json!({ "transfers": filtered }))
    } else {
        print!("{}", format_transfers_text(transfers, all));
        Ok(())
    }
}

pub(super) fn print_config(snap: &QsSnapshot, json_out: bool) -> Result<(), String> {
    if json_out {
        print_json(&json!({
            "device_name": snap.device_name,
            "download_dir": snap.download_dir,
            "listen_port": snap.configured_port,
            "bound_port": snap.bound_port,
            "ble_enabled": snap.ble_enabled,
            "firewall_note": snap.firewall_note,
        }))
    } else {
        print!("{}", format_config_text(snap));
        Ok(())
    }
}

pub(super) fn print_send_started(
    transfer_id: &str,
    snap: &QsSnapshot,
    json_out: bool,
) -> Result<(), String> {
    let record = snap.transfers.iter().find(|t| t.transfer_id == transfer_id);
    if json_out {
        print_json(&json!({
            "transfer_id": transfer_id,
            "transfer": record,
        }))
    } else {
        println!("Übertragung gestartet: {transfer_id}");
        Ok(())
    }
}

pub(super) fn print_send_result(rec: &QsTransferRecord, json_out: bool) -> Result<(), String> {
    if json_out {
        print_json(rec)
    } else {
        print!("{}", format_transfers_text(std::slice::from_ref(rec), true));
        Ok(())
    }
}
