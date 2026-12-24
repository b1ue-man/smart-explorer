//! Each device request is one independently wrapped, scrollable card. Neither
//! its order in the list nor a button's coordinates are an approval identity.
use super::{command_text, fingerprint, relation, ApprovalDecision, ApprovalView, State};
use crate::app::theme;
use crate::share::consent_launch::{
    approval_context, approval_context_complete, capability_label, request_line,
};
use eframe::egui;

#[derive(Default)]
pub(super) struct Press(Option<(String, &'static str)>);

impl Press {
    fn activated(&mut self, response: &egui::Response, id: &str, action: &'static str) -> bool {
        if !response.enabled() {
            return false;
        }
        let pointer_click = response.clicked_by(egui::PointerButton::Primary);
        if response.is_pointer_button_down_on() || pointer_click {
            // A fast click may deliver both edges in one frame. Only latch a
            // *new* press on this enabled, visible action, never a held pointer.
            let pressed_here = response.ctx.input(|input| {
                input.events.iter().any(|event| {
                    matches!(event, egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        pos,
                        ..
                    } if response.interact_rect.contains(*pos))
                })
            });
            if pressed_here {
                self.0 = Some((id.to_owned(), action));
            }
        }
        if pointer_click {
            return self.0.take().is_some_and(|(down, button)| down == id && button == action);
        }
        // Preserve focused keyboard and accessibility activation.
        response.clicked()
    }
}

pub(super) fn request_block(
    ui: &mut egui::Ui,
    state: &State,
    view: &ApprovalView,
    armed: bool,
    press: &mut Press,
) -> Option<ApprovalDecision> {
    ui.set_width(ui.available_width().max(1.0));
    ui.add(egui::Label::new(egui::RichText::new(request_line(view)).heading()).wrap());
    ui.add_space(6.0);
    row(ui, "Gerät", &format!("{} ({})", view.device_name, view.device_id));
    row(ui, "Beziehung", &relation(view));
    row(ui, "Fingerabdruck", &fingerprint(&view.fingerprint));
    row(ui, "Recht", capability_label(view.capability));
    if let Some(account) = &view.account_label {
        row(ui, "Konto", account);
    }
    if let Some(command) = &view.command {
        row(ui, "Befehl", &command_text(command));
    }
    for detail in approval_context(view) {
        ui.add(egui::Label::new(detail).wrap());
    }
    if view.older_client_terminal {
        ui.add_space(4.0);
        let note = format!(
            "Älteres Smart Explorer auf {}: das Terminal wartet dort höchstens 60 Sekunden.",
            view.device_name
        );
        ui.colored_label(theme::warning(ui), note);
    }
    ui.add_space(6.0);
    let id = view.id.as_str();
    let idle = state.sending.is_none();
    let allow = armed && idle && approval_context_complete(view);
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (text, enabled, decision) in [
            ("Diesmal erlauben", allow, ApprovalDecision::Once),
            ("Immer erlauben", allow, ApprovalDecision::Always),
            ("Ablehnen", idle, ApprovalDecision::Deny),
        ] {
            let response = ui.add_enabled(enabled, egui::Button::new(text).wrap());
            if press.activated(&response, id, text) {
                clicked = Some(decision);
            }
        }
        if state.sending.as_deref() == Some(id) {
            ui.spinner();
        }
    });
    clicked
}

/// Bound the value independently of the longest device name/command. Avoid a
/// remembered Grid column width forcing this card wider than its scroll area.
fn row(ui: &mut egui::Ui, label: &str, value: &str) {
    if ui.available_width() < 280.0 {
        ui.strong(label);
        ui.add(egui::Label::new(value).wrap());
    } else {
        ui.horizontal_top(|ui| {
            ui.allocate_ui(egui::vec2(110.0, 0.0), |ui| {
                ui.strong(label);
            });
            ui.add(egui::Label::new(value).wrap());
        });
    }
}

#[test]
fn g_desk_6_consent_press_requires_same_request_and_action() {
    for (up_id, up_action, accepted) in [
        ("req-1", "Diesmal erlauben", true),
        ("req-2", "Diesmal erlauben", false),
        ("req-1", "Immer erlauben", false),
    ] {
        let ctx = egui::Context::default();
        let mut press = Press::default();
        let mut pos = egui::Pos2::ZERO;
        let mut result = false;
        for edge in [None, Some(true), Some(false)] {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(420.0, 320.0),
                )),
                ..Default::default()
            };
            if let Some(pressed) = edge {
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                });
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // Deliberately reuse one widget ID and hit rectangle.
                    let response = ui.button("Diesmal erlauben");
                    pos = response.rect.center();
                    let (id, action) = if edge == Some(false) {
                        (up_id, up_action)
                    } else {
                        ("req-1", "Diesmal erlauben")
                    };
                    result |= press.activated(&response, id, action);
                });
            });
        }
        assert_eq!(result, accepted);
    }
}
