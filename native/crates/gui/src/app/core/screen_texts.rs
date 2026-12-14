//! The German texts of the desktop viewer (SCR-M7, U25-9): states of a
//! session, error codes of the host, reasons a session ended and reasons
//! input does not reach the host. Every state, every `ScreenErrorCode` and
//! every `EndReason` has its own text (`screen_texts_tests.rs`); a code of
//! a newer host stays visible as „Fehler des Geräts: {Code}“.
use crate::screen::core::session_state::SessionState;
use crate::screen::core::wire_control::{ControlBlock, InputHeld};
use crate::screen::core::wire_hello::ScreenErrorCode;

#[path = "screen_codec_notice.rs"]
mod codec_notice;
pub use codec_notice::{codec_detail_text, codec_reason_text};

/// `base` with `: detail` when the host gave a diagnostic text.
fn with_detail(base: &str, detail: Option<&str>) -> String {
    match detail.map(str::trim).filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{base}: {detail}"),
        None => base.to_string(),
    }
}

/// Why the host cannot capture (`no_display`), from `STATE.reason`.
fn no_display_reason(reason: &str) -> String {
    match reason {
        "pipewire_missing" => "PipeWire fehlt auf dem Gerät",
        "capture_unavailable" => "keine Aufnahme verfügbar",
        "window_capture_unsupported" => "Fensteraufnahme braucht Windows 10 ab Version 1903",
        "portal_denied" => "die Freigabe wurde am Gerät abgelehnt",
        "monitor_not_found" => "Bildschirm nicht gefunden",
        "window_not_found" => "Fenster nicht gefunden",
        "portal_selects_source" => "die Quelle wählt der Nutzer am Gerät",
        "source_identity_unavailable" => "Android bestätigt keine Paketidentität. Android-Systemauswahl öffnen und die Quelle am Gerät auswählen",
        "no_display" => "keine Anzeige",
        other => other,
    }
    .to_string()
}

/// The status line of a session in `state`; empty while it streams.
pub fn state_text(state: SessionState, reason: Option<&str>) -> String {
    match state {
        SessionState::Connecting => "Verbindung wird aufgebaut …".into(),
        SessionState::WaitingForApproval => "Wartet auf die Bestätigung am Gerät …".into(),
        SessionState::WaitingForPortal => {
            "Wartet auf die Auswahl im Systemdialog des Geräts …".into()
        }
        SessionState::Starting => "Anzeige startet …".into(),
        SessionState::Streaming => String::new(),
        // One literal: Android's `screen_state_secure_desktop` is this text
        // word for word (`screen_task_android_strings_match_desktop_sources`).
        SessionState::SecureDesktop => {
            "Windows zeigt den sicheren Desktop (Sperrbildschirm, Anmeldung oder UAC); den zeigt nur die Maschinenanmeldung: Geräte → dieses Gerät → „Was ich auf diesem Gerät nutze“ → Maschinenanmeldung"
                .into()
        }
        SessionState::WindowMinimized => "Fenster ist minimiert".into(),
        SessionState::ViewerHidden => {
            "Diese Ansicht ist nicht sichtbar; die Bildübertragung pausiert".into()
        }
        SessionState::HostLocked => "Das Gerät ist gesperrt".into(),
        SessionState::SessionInactive => "Die Benutzersitzung des Geräts ist nicht aktiv".into(),
        SessionState::NoDisplay => {
            let base = "Das Gerät kann seinen Bildschirm nicht aufnehmen";
            match reason.filter(|reason| !reason.is_empty()) {
                Some(reason) => format!("{base}: {}", no_display_reason(reason)),
                None => base.into(),
            }
        }
        SessionState::Ended => match reason.filter(|reason| !reason.is_empty()) {
            Some(reason) => end_reason_text(reason, None),
            None => "Sitzung beendet".into(),
        },
        SessionState::Unknown => "Unbekannter Zustand des Geräts".into(),
    }
}

/// The text of an error code of the host (`HELLO_ERROR`, `ERROR`).
pub fn error_text(code: &str, detail: Option<&str>) -> String {
    // The rest of a text was not typed (round 12 rest, `input_receipt.rs`).
    if code == crate::screen::core::input_receipt::INPUT_STOPPED {
        if let Some(text) = crate::screen::core::input_receipt::stopped_detail_text(detail) {
            return text;
        }
    }
    let Some(known) = ScreenErrorCode::from_key(code) else {
        return format!("Fehler des Geräts: {code}");
    };
    match known {
        ScreenErrorCode::PermissionDenied => "Das Gerät erlaubt diesen Zugriff nicht".into(),
        ScreenErrorCode::RightNotGranted => {
            "Dieses Gerät darf den Bildschirm nur ansehen, nicht steuern".into()
        }
        ScreenErrorCode::ApprovalDenied => "Der Nutzer am Gerät hat abgelehnt".into(),
        ScreenErrorCode::ApprovalCancelled => "Die Anfrage wurde abgebrochen".into(),
        // Codex 11/16: the host's reason (a source that is gone) follows.
        ScreenErrorCode::NoDisplay => {
            with_detail("Das Gerät hat keinen Bildschirm für die Anzeige", detail)
        }
        ScreenErrorCode::IndicatorUnavailable => {
            "Bildschirmfreigabe braucht die Desktop-App auf dem Gerät".into()
        }
        ScreenErrorCode::ControlBusy => {
            "Das Gerät wird schon von einem anderen Gerät gesteuert".into()
        }
        ScreenErrorCode::ControlUnavailable => "Dieses Gerät lässt sich hier nicht steuern".into(),
        ScreenErrorCode::HostShutdown => "Das Gerät hat die Freigabe beendet".into(),
        ScreenErrorCode::ScreenUnsupported => {
            "Das Gerät kennt die Bildschirmfreigabe nicht (ältere Version)".into()
        }
        ScreenErrorCode::ApprovalUnavailable => "Am Gerät kann niemand gefragt werden".into(),
        // A full metadata queue of the host is no failed capture (round 10,
        // `host_session_control.rs`): the request may be asked again.
        ScreenErrorCode::CaptureFailed
            if detail.is_some_and(|detail| detail.starts_with("metadata_queue_full")) =>
        {
            "Zu viele Anfragen warten auf das Gerät; bitte erneut versuchen".into()
        }
        ScreenErrorCode::CaptureFailed => {
            with_detail("Die Aufnahme am Gerät ist fehlgeschlagen", detail)
        }
        // A chosen codec the host cannot keep is named (user rule 2026-11-18).
        ScreenErrorCode::EncoderFailed => codec_detail_text(detail)
            .unwrap_or_else(|| with_detail("Die Kodierung am Gerät ist fehlgeschlagen", detail)),
        ScreenErrorCode::SessionLimit => {
            "Das Gerät bedient schon die höchstmögliche Zahl von Ansichten".into()
        }
    }
}

/// The text of a reason key of `EndReason` (and of the relay itself).
fn end_reason_text(key: &str, detail: Option<&str>) -> String {
    match key {
        "viewer_closed" | "ended" => "Sitzung beendet".into(),
        "host_stopped" => "Das Gerät hat die Ansicht beendet".into(),
        "capability_narrowed" => "Das Recht für diese Ansicht wurde entzogen".into(),
        "grant_expired" => "Das Recht für diese Ansicht ist abgelaufen".into(),
        "update_stop" => "Das Gerät wird aktualisiert".into(),
        "connection_lost" => "Die Verbindung zum Gerät ist abgebrochen".into(),
        "connection_failed" => with_detail("Die Verbindung zum Gerät ist fehlgeschlagen", detail),
        "failed" => codec_detail_text(detail)
            .unwrap_or_else(|| with_detail("Die Sitzung ist fehlgeschlagen", detail)),
        "session_changed" => {
            "Die Benutzersitzung am Gerät hat gewechselt; die Ansicht konnte nicht neu aufgebaut werden"
                .into()
        }
        // A refusal with the host's reason arrives as `encoder_failed:
        // chosen_codec_unavailable: …` (user rule 2026-11-18).
        other => codec_detail_text(Some(other))
            .or_else(|| codec_detail_text(detail))
            .unwrap_or_else(|| error_text(other, detail)),
    }
}

/// The text of the end of a relayed session (`RelayEnd.code` and `.detail`;
/// the daemon module keeps that type private): a reason key of `EndReason`
/// or an error code of the host (`host_shutdown` is both).
pub fn end_text(code: &str, detail: Option<&str>) -> String {
    end_reason_text(code, detail)
}

/// Why input does not reach the host.
pub fn blocked_text(block: ControlBlock) -> &'static str {
    match block {
        ControlBlock::ElevatedWindow => {
            "Das Fenster am Gerät läuft mit höheren Rechten; Eingaben sind blockiert"
        }
        ControlBlock::SecureDesktop => "Windows zeigt den sicheren Desktop; Eingaben sind gesperrt",
        ControlBlock::ControlUnavailable => "Dieses Gerät erlaubt hier keine Fernsteuerung",
        ControlBlock::UnsupportedOnHost => "Dieses Gerät kann noch keine Eingaben annehmen",
        ControlBlock::Other => "Eingaben sind blockiert",
    }
}

/// Why the host dropped the input batch (E2): it is not carried out later
/// (U5: „wartet“ promised that), the input itself is not blocked.
pub fn held_text(held: InputHeld) -> &'static str {
    match held {
        InputHeld::ViewerHidden => "Eingabe verworfen: das Bild ist verdeckt oder minimiert",
        InputHeld::WaitingForPicture => "Eingabe verworfen: noch kein aktuelles Bild angezeigt",
        InputHeld::ReleasePending => "Eingabe verworfen: gehaltene Tasten werden erst gelöst",
        InputHeld::BacklogFull => "Eingabe verworfen: zu viele Eingaben warten noch auf das Gerät",
        InputHeld::Other => "Eingabe vom Gerät verworfen",
    }
}

/// Why „Steuern“ is currently unavailable even though the permission allows it.
pub fn control_unavailable_hint(
    hello: &crate::screen::core::wire_hello::ScreenHelloOk,
) -> Option<&'static str> {
    use crate::screen::core::wire_hello::HostPlatform;
    use crate::share::access_grant::CapabilityDecision;
    if hello.authorization.control == CapabilityDecision::Off
        || super::screen_toolbar_ui::input_possible(hello)
    {
        return None;
    }
    if hello
        .limits
        .iter()
        .any(|limit| limit == "android_accessibility_restricted")
    {
        return Some(
            "Steuerung nicht verfügbar: Eingeschränkte Einstellungen und Bedienungshilfe für Smart Explorer auf dem Android-Gerät erlauben und neu verbinden",
        );
    }
    if hello.platform == HostPlatform::Android
        || hello
            .limits
            .iter()
            .any(|limit| limit == "android_accessibility_off")
    {
        return Some(
            "Steuerung nicht verfügbar: Bedienungshilfe für Smart Explorer auf dem Android-Gerät aktivieren und neu verbinden",
        );
    }
    Some("Dieses Gerät nimmt derzeit keine Fernsteuerung an")
}

/// Active control hint shown over the picture while steering is switched on.
pub fn control_status_hint(
    hello: Option<&crate::screen::core::wire_hello::ScreenHelloOk>,
    held: Option<InputHeld>,
    blocked: Option<ControlBlock>,
    input_ready: bool,
) -> Option<&'static str> {
    if let Some(hint) = hello.and_then(control_unavailable_hint) {
        return Some(hint);
    }
    if let Some(held) = held {
        return Some(held_text(held));
    }
    if let Some(block) = blocked {
        return Some(blocked_text(block));
    }
    if hello.is_some_and(super::screen_toolbar_ui::control_offered) && !input_ready {
        return Some("Warte auf ein vollständiges aktuelles Bild …");
    }
    None
}

#[cfg(test)]
#[path = "screen_texts_tests.rs"]
mod tests;
