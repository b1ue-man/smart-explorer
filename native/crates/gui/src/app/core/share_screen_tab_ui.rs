//! Tab „Bildschirm“ (tab 9) of „Geräte & Freigaben“ (SCR-M2): the screen
//! sessions this device hosts with „Beenden“ and „Alle beenden“, and the
//! open confirmations for the screen, answered like in the consent window
//! („Diesmal erlauben“, „Immer erlauben“, „Ablehnen“). A reader thread takes
//! both from the running background worker once a second while the tab is
//! drawn; it never starts a worker (without one there are no sessions).
//! Who may watch or control this device is set per device on „Zugriff“.
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};

use crate::app::theme;
use crate::screen::core::registry::SessionView;
use crate::share::access_approval::{ApprovalDecision, ApprovalView};
use crate::share::access_grant::Capability;
use crate::share::consent_launch::approval_context_complete;

/// Interval of the reader.
const POLL: Duration = Duration::from_secs(1);
/// The reader ends this long after the tab was last drawn.
const IDLE: Duration = Duration::from_secs(10);
/// Delay before allowing buttons arm on newly arrived requests (prevents row-shift misclicks).
const ARM_DELAY: Duration = Duration::from_millis(600);

#[derive(Default)]
struct TabState {
    sessions: Vec<SessionView>,
    approvals: Vec<ApprovalView>,
    first_seen_at: HashMap<String, Instant>,
    loaded: bool,
    error: Option<String>,
    reader: bool,
    drawn: Option<Instant>,
}

fn state() -> &'static Arc<Mutex<TabState>> {
    static STATE: OnceLock<Arc<Mutex<TabState>>> = OnceLock::new();
    STATE.get_or_init(Arc::default)
}

fn lock(state: &Mutex<TabState>) -> MutexGuard<'_, TabState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether an open confirmation is about the screen.
pub fn is_screen_request(view: &ApprovalView) -> bool {
    matches!(
        view.capability,
        Capability::ScreenView | Capability::ScreenControl
    )
}

/// One row of a running session.
pub fn session_row(session: &SessionView) -> String {
    let mode = match session.mode {
        crate::screen::core::wire_hello::SessionMode::Control => "steuert",
        crate::screen::core::wire_hello::SessionMode::Preview => "Vorschau",
        _ => "sieht zu",
    };
    let name = if session.device_name.trim().is_empty() {
        "Gerät ohne Namen"
    } else {
        &session.device_name
    };
    let state = match session.state.key() {
        "streaming" => "verbunden",
        "starting" => "wird gestartet",
        "paused" => "pausiert",
        "ended" => "beendet",
        "failed" => "fehlgeschlagen",
        _ => "Sitzungszustand nicht bekannt",
    };
    format!("{name} · {mode} · {state}")
}

/// Draws the tab (called from `share_window_ui.rs` for `TAB_SCREEN`).
pub fn ui(ui: &mut egui::Ui) {
    let shared = state().clone();
    {
        let mut current = lock(&shared);
        current.drawn = Some(Instant::now());
        if !current.reader {
            current.reader = true;
            let (slot, ctx) = (shared.clone(), ui.ctx().clone());
            let started = std::thread::Builder::new()
                .name("share-screen-tab".into())
                .spawn(move || read(&slot, &ctx));
            if started.is_err() {
                current.reader = false;
            }
        }
    }
    let (sessions, approvals, first_seen_at, loaded, error) = {
        let current = lock(&shared);
        (
            current.sessions.clone(),
            current.approvals.clone(),
            current.first_seen_at.clone(),
            current.loaded,
            current.error.clone(),
        )
    };
    ui.label(
        RichText::new(
            "Wer diesen Bildschirm ansehen oder steuern darf, stellst du im Reiter \
             „Befehle“ je Gerät unter „Bildschirm- und Befehlsrechte …“ ein (Rechte \
             „Bildschirm ansehen“ und „Bildschirm steuern“); dieselben Rechte stehen \
             auf der Seite des Geräts unter „Alle Rechte dieses Geräts“.",
        )
        .small()
        .color(theme::muted(ui)),
    );
    open_all_devices(ui);
    if let Some(error) = &error {
        ui.colored_label(theme::danger(ui), format!("Nicht lesbar: {error}"));
    }
    theme::section(ui, "Offene Rückfragen");
    if approvals.is_empty() {
        ui.label("Keine offene Rückfrage für den Bildschirm.");
    }
    let mut any_warming_up = false;
    for request in &approvals {
        let armed = first_seen_at
            .get(request.id.as_str())
            .is_some_and(|seen| seen.elapsed() >= ARM_DELAY);
        if !armed {
            any_warming_up = true;
        }
        let can_allow = armed && approval_context_complete(request);
        ui.push_id(("screen_approval", request.id.as_str()), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::share::consent_launch::request_line(request));
                if ui
                    .add_enabled(can_allow, egui::Button::new("Diesmal erlauben"))
                    .clicked()
                {
                    decide(&shared, ui.ctx(), request, ApprovalDecision::Once);
                }
                if ui
                    .add_enabled(can_allow, egui::Button::new("Immer erlauben"))
                    .clicked()
                {
                    decide(&shared, ui.ctx(), request, ApprovalDecision::Always);
                }
                if ui.button("Ablehnen").clicked() {
                    decide(&shared, ui.ctx(), request, ApprovalDecision::Deny);
                }
            });
        });
    }
    if any_warming_up {
        ui.ctx().request_repaint_after(Duration::from_millis(150));
    }
    crate::app::share_screen_codec_ui::ui(ui);
    crate::app::ui_screen_portal_section(ui);
    theme::section(ui, "Laufende Sitzungen");
    if !loaded {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Lese die Sitzungen …");
        });
        return;
    }
    if sessions.is_empty() {
        ui.label("Kein Gerät sieht diesen Bildschirm.");
        return;
    }
    for session in &sessions {
        ui.push_id(("screen_session", session.id.as_str()), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(session_row(session));
                if ui.button("Beenden").clicked() {
                    stop(&shared, ui.ctx(), Some(session.id.clone()));
                }
            });
            egui::CollapsingHeader::new("Statistik und Diagnose")
                .id_salt(("screen_statistics", &session.id))
                .show(ui, |ui| {
                    ui.label(format!(
                        "{} Bilder/s · {} kbit/s",
                        session.fps, session.bitrate_kbps
                    ));
                    ui.monospace(format!(
                        "Quelle: {}\nZustand: {}\nKodierung: {}\nVerbindung: {}",
                        session.source,
                        session.state.key(),
                        session.codec.as_deref().unwrap_or("unbekannt"),
                        session.path
                    ));
                });
        });
    }
    if sessions.len() > 1 && ui.button("Alle beenden").clicked() {
        stop(&shared, ui.ctx(), None);
    }
}

/// „Alle Geräte“ (SCR-M7): the group view of every device in its own window.
fn open_all_devices(ui: &mut egui::Ui) {
    let id = egui::Id::new("screen_tab_launch_error");
    let button = crate::app::screen_launch::all_devices_button();
    if crate::app::screen_launch::show_button(ui, &button) {
        let result = crate::app::screen_launch::open_grid(None);
        ui.data_mut(|data| match result {
            Ok(()) => data.remove::<String>(id),
            Err(error) => data.insert_temp(id, error),
        });
    }
    if let Some(error) = ui.data(|data| data.get_temp::<String>(id)) {
        ui.colored_label(theme::danger(ui), error);
    }
}

fn stop(shared: &Arc<Mutex<TabState>>, ctx: &egui::Context, session: Option<String>) {
    let slot = shared.clone();
    let wake = ctx.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("share-screen-stop".into())
        .spawn(move || {
            match crate::daemon::screen_stop(session.clone()) {
                Ok(_) => {
                    let refreshed = crate::daemon::screen_sessions();
                    let mut current = lock(&slot);
                    current.error = None;
                    if let Ok((_, sessions)) = refreshed {
                        current.sessions = sessions;
                    } else if let Some(target_id) = session.as_deref() {
                        current.sessions.retain(|s| s.id != target_id);
                    } else {
                        current.sessions.clear();
                    }
                }
                Err(error) => {
                    lock(&slot).error = Some(error);
                }
            }
            wake.request_repaint();
        })
    {
        lock(shared).error = Some(format!("Sitzung konnte nicht beendet werden: {error}"));
    }
}

fn decide(
    shared: &Arc<Mutex<TabState>>,
    ctx: &egui::Context,
    request: &ApprovalView,
    decision: ApprovalDecision,
) {
    let id = request.id.as_str().to_string();
    let slot = shared.clone();
    let wake = ctx.clone();
    if let Err(error) = std::thread::Builder::new()
        .name("share-screen-decide".into())
        .spawn(move || {
            match crate::daemon::decide_access_approval(&id, decision) {
                Ok(_) => {
                    let refreshed = crate::daemon::access_approvals();
                    let mut current = lock(&slot);
                    current.error = None;
                    if let Ok(pending) = refreshed {
                        update_approvals(&mut current, pending);
                    } else {
                        current.approvals.retain(|r| r.id.as_str() != id.as_str());
                        current.first_seen_at.remove(&id);
                    }
                }
                Err(error) => {
                    lock(&slot).error = Some(error);
                }
            }
            wake.request_repaint();
        })
    {
        lock(shared).error = Some(format!("Rückfrage konnte nicht beantwortet werden: {error}"));
    }
}

fn update_approvals(current: &mut TabState, pending: Vec<ApprovalView>) {
    let now = Instant::now();
    let filtered: Vec<ApprovalView> = pending.into_iter().filter(is_screen_request).collect();
    current
        .first_seen_at
        .retain(|id, _| filtered.iter().any(|req| req.id.as_str() == id.as_str()));
    for req in &filtered {
        current
            .first_seen_at
            .entry(req.id.as_str().to_string())
            .or_insert(now);
    }
    current.approvals = filtered;
}

/// Reads sessions and confirmations once a second until the tab rests.
fn read(shared: &Arc<Mutex<TabState>>, ctx: &egui::Context) {
    loop {
        let idle = lock(shared)
            .drawn
            .is_none_or(|drawn| drawn.elapsed() > IDLE);
        if idle {
            lock(shared).reader = false;
            return;
        }
        let sessions = crate::daemon::screen_sessions();
        let approvals = crate::daemon::access_approvals();
        {
            let mut current = lock(shared);
            let poll_error = sessions
                .as_ref()
                .err()
                .or(approvals.as_ref().err())
                .cloned();
            if poll_error.is_some() {
                current.error = poll_error;
            }
            if let Ok((_, sessions)) = sessions {
                current.sessions = sessions;
                current.loaded = true;
            }
            if let Ok(pending) = approvals {
                update_approvals(&mut current, pending);
            }
        }
        ctx.request_repaint();
        std::thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::core::session_state::SessionState;
    use crate::screen::core::wire_hello::SessionMode;

    #[test]
    fn screen_task_gui_tab_rows() {
        let session = SessionView {
            id: "4".into(),
            device_id: "laptop".into(),
            device_name: "Laptop".into(),
            relation: "direct".into(),
            room_id: None,
            mode: SessionMode::Control,
            source: "synthetic".into(),
            codec: Some("tiles".into()),
            encoder: Some("tiles".into()),
            encoder_stage: None,
            decoder_stage: None,
            profile: None,
            path: "relay".into(),
            started_at: 0,
            bitrate_kbps: 1200,
            fps: 30,
            controlling: true,
            state: SessionState::Streaming,
            chain: None,
            stations: None,
            audio: None,
        };
        assert_eq!(session_row(&session), "Laptop · steuert · verbunden");
        let request: ApprovalView = serde_json::from_value(serde_json::json!({
            "id": "ab".repeat(16),
            "device_name": "Laptop",
            "device_id": "laptop",
            "fingerprint": "fp",
            "relation": "direct",
            "room": null,
            "capability": "screen_view",
            "account_label": null,
            "command": null,
            "requested_at": 0,
            "surface": "window",
        }))
        .unwrap();
        assert!(is_screen_request(&request));
        let exec = ApprovalView {
            capability: Capability::ExecCommands,
            ..request
        };
        assert!(!is_screen_request(&exec));
    }
}
