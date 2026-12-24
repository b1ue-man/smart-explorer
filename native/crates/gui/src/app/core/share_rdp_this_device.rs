//! Page „Dieses Gerät“: whether other devices reach this device's Remote
//! Desktop and which of this device's services they use right now (design
//! 3.4 and 8 T-L1). The background service sets Remote Desktop up by itself
//! when a device receives „Bildschirm steuern: Erlauben“; this page reads
//! the result (the same read-only probe the service uses), shows the
//! service's setup state (an open administrator prompt of Smart Explorer,
//! a declined or impossible setup) and lists every running target tunnel
//! with a handling to close it.
use crate::app::theme;
use crate::rdp::HostProbe;
use crate::share::tcp_forward::{TunnelId, TunnelRole, TunnelView};
use eframe::egui;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The probe is read again at most this often while the page shows (a
/// display rate: the Windows probe starts PowerShell).
const PROBE_EVERY: Duration = Duration::from_secs(60);
/// The running target tunnels are read at this display rate.
const TUNNELS_EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
struct State {
    probe: Option<HostProbe>,
    probe_at: Option<Instant>,
    probing: bool,
    tunnels: Vec<TunnelView>,
    tunnels_at: Option<Instant>,
    /// The background service's setup state (design 3.4, threat T-R6).
    setup: Option<crate::rdp::host_setup::SetupStatus>,
    /// P4: passwords of this device's accounts other devices stored here.
    stored_passwords: usize,
    listing: bool,
    error: Option<String>,
}
type Shared = Arc<Mutex<State>>;

/// The lines of this device's Remote Desktop state.
pub fn probe_lines(probe: &HostProbe) -> Vec<String> {
    let mut lines = Vec::new();
    match probe.preferred_service() {
        Some(service) => lines.push(format!(
            "Remote Desktop dieses Geräts ist für Geräte mit „Bildschirm steuern: Erlauben“ bereit ({}, Port {}).",
            service.id,
            service.port.map_or_else(|| "–".into(), |port| port.to_string())
        )),
        None => lines.push(
            "Remote Desktop dieses Geräts ist noch nicht startbar; der Hintergrunddienst richtet es ein, sobald ein Gerät „Bildschirm steuern: Erlauben“ hat und erscheint."
                .into(),
        ),
    }
    lines.extend(probe.unavailable_reason.iter().cloned());
    for service in &probe.services {
        if let Some(reason) = &service.unavailable_reason {
            lines.push(format!("{}: {reason}", service.id));
        }
    }
    lines.extend(probe.diagnostics.iter().cloned());
    lines
}

pub fn this_device(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Remote Desktop und Dienste für andere Geräte").strong());
    let id = egui::Id::new("this-device-rdp");
    let shared: Shared = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(State::default())))
            .clone()
    });
    refresh(ui.ctx(), &shared);
    let mut close = None;
    let mut forget = false;
    {
        let state = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(setup) = &state.setup {
            for line in setup.lines() {
                ui.horizontal_wrapped(|ui| {
                    if setup.running {
                        ui.spinner();
                    }
                    ui.label(line);
                });
            }
        }
        match &state.probe {
            Some(probe) => {
                for line in probe_lines(probe) {
                    ui.label(line);
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Remote Desktop dieses Geräts wird geprüft …");
                });
            }
        }
        let targets: Vec<&TunnelView> = state
            .tunnels
            .iter()
            .filter(|tunnel| tunnel.role == TunnelRole::Target)
            .collect();
        if targets.is_empty() {
            ui.label("Gerade nutzt kein anderes Gerät einen Dienst dieses Geräts.");
        }
        for tunnel in targets {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Genutzt von {} · Ziel {} · {} Verbindungen",
                    tunnel.initiator_node,
                    super::super::share_tcp_ui::destination_text(&tunnel.destination),
                    tunnel.active_connections
                ));
                if ui
                    .add_enabled(!tunnel.closing, egui::Button::new("Beenden"))
                    .clicked()
                {
                    close = Some(tunnel.id.clone());
                }
            });
        }
        if state.stored_passwords > 0 {
            ui.horizontal_wrapped(|ui| {
                let count = match state.stored_passwords {
                    1 => "ein Kennwort".to_string(),
                    many => format!("{many} Kennwörter"),
                };
                ui.label(format!(
                    "Andere Geräte haben hier {count} für die Remote-Desktop-Anmeldung hinterlegt; das Ende von „Bildschirm steuern“ löscht sie."
                ));
                forget = ui.button("Hinterlegte Kennwörter löschen").clicked();
            });
        }
        if let Some(error) = &state.error {
            ui.colored_label(theme::danger(ui), error);
        }
    }
    if let Some(id) = close {
        close_tunnel(ui.ctx(), &shared, id);
    }
    if forget {
        spawn(ui.ctx(), &shared, "this-device-rdp-forget", |state| {
            crate::rdp::host_login::forget_all();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.stored_passwords = crate::rdp::host_login::stored_count();
        });
    }
}

fn refresh(ctx: &egui::Context, shared: &Shared) {
    ctx.request_repaint_after(TUNNELS_EVERY);
    let (probe, list) = {
        let mut state = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let probe = !state.probing && state.probe_at.is_none_or(|at| at.elapsed() >= PROBE_EVERY);
        let list = !state.listing
            && state
                .tunnels_at
                .is_none_or(|at| at.elapsed() >= TUNNELS_EVERY);
        state.probing |= probe;
        state.listing |= list;
        (probe, list)
    };
    if probe {
        spawn(ctx, shared, "this-device-rdp-probe", |state| {
            let probe = crate::rdp::probe_local_host();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.probe = Some(probe);
            state.probe_at = Some(Instant::now());
            state.probing = false;
        });
    }
    if list {
        spawn(ctx, shared, "this-device-tunnels", |state| {
            let result = crate::daemon::tcp_list();
            let setup = crate::daemon::share_worker_snapshot()
                .ok()
                .and_then(|snapshot| snapshot.rdp_setup);
            let stored = crate::rdp::host_login::stored_count();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            state.stored_passwords = stored;
            if let Some(setup) = setup {
                // A setup that just ended shows its new result: probe again.
                if state
                    .setup
                    .as_ref()
                    .is_some_and(|old| old.state != setup.state)
                {
                    state.probe_at = None;
                }
                state.setup = Some(setup);
            }
            state.tunnels_at = Some(Instant::now());
            state.listing = false;
            match result {
                Ok(tunnels) => state.tunnels = tunnels,
                Err(error) => state.error = Some(error),
            }
        });
    }
}

fn close_tunnel(ctx: &egui::Context, shared: &Shared, id: TunnelId) {
    spawn(ctx, shared, "this-device-tunnel-close", move |state| {
        let result = crate::daemon::tcp_close(id);
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        state.tunnels_at = None;
        if let Err(error) = result {
            state.error = Some(error);
        }
    });
}

fn spawn(
    ctx: &egui::Context,
    shared: &Shared,
    name: &str,
    work: impl FnOnce(&Shared) + Send + 'static,
) {
    let (state, context) = (shared.clone(), ctx.clone());
    if let Err(error) = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            work(&state);
            context.request_repaint();
        })
    {
        let mut state = shared.lock().unwrap_or_else(PoisonError::into_inner);
        state.probing = false;
        state.listing = false;
        state.error = Some(error.to_string());
    }
}
