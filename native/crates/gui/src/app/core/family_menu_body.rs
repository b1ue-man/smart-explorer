//! Only the local menu uses this scroll area. Its footer never shares a
//! response, command or permission with the remote program's close action.
use super::{app, egui, FamilyViewerApp, WindowOperation};
use crate::app::dialog_geometry::{self, dialog_regions, dialog_titles};
use crate::screen::core::wire_control::{ControlAction, ControlRequest, ViewerFrame};

const DISCONNECT: &str = "Verbindung trennen";

pub(super) fn window(
    ctx: &egui::Context,
    open: &mut bool,
    contents: impl FnOnce(&mut egui::Ui),
) -> Option<egui::Response> {
    let title = dialog_titles::fit(ctx, "Fenstermenü", "· Strg+Alt+M", 360.0);
    dialog_geometry::transient(ctx, egui::Id::new("family-menu"), title)
        .open(open)
        .default_size([360.0, 420.0])
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .vscroll(false)
        .show(ctx, |ui| {
            let footer = dialog_regions::actions_height(ui, &[DISCONNECT]);
            dialog_regions::show(ui, "family-menu-body", 0.0, footer, |ui, regions| {
                regions.body(ui, |_| (), |ui, ()| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    contents(ui);
                    let focus = ui.memory(|m| m.focused());
                    if let Some(response) = focus.and_then(|id| ui.ctx().read_response(id)) {
                        if response.layer_id == ui.layer_id() && response.gained_focus() {
                            response.scroll_to_me(None);
                        }
                    }
                });
                ui.button(DISCONNECT)
            })
        })
        .and_then(|shown| shown.inner)
}

fn close_program_button(ui: &mut egui::Ui, allowed: bool) -> egui::Response {
    ui.add_enabled(allowed, egui::Button::new("Programm schließen"))
}

impl FamilyViewerApp {
    pub(super) fn menu_contents(&mut self, ui: &mut egui::Ui) {
        ui.label(&self.title);
        if let Some(session) = &self.session {
            let info = session.info();
            ui.label(format!(
                "Verbindung: {} · {:?}",
                info.path.as_deref().unwrap_or("wird hergestellt"),
                info.state
            ));
            if let Some(family) = &info.family {
                if let Some(notice) = &family.notice {
                    ui.label(notice);
                }
            }
            // A codec reason or a stage's notice in German, never
            // the host's English key (fix 2026-11-19).
            let reason = info.reason.as_deref().map(|reason| {
                app::screen_texts::codec_reason_text(reason, None)
                    .unwrap_or_else(|| reason.to_string())
            });
            if let Some(reason) = reason.as_ref().or(info.notice.as_ref()) {
                ui.label(reason);
            }
        }
        if ui
            .add_enabled(
                self.target.control,
                egui::Checkbox::new(&mut self.control, "Steuern"),
            )
            .on_hover_text("Steuern benötigt eine mit Steuerrecht geöffnete Sitzung.")
            .changed()
        {
            if let Some(session) = &self.session {
                self.widget.release_input(session);
                app::family_viewer_session::disarm(session);
                session.send(ViewerFrame::ControlRequest(ControlRequest {
                    action: if self.control {
                        ControlAction::Take
                    } else {
                        ControlAction::Release
                    },
                }));
            }
        }
        if !self.target.control {
            ui.label("Zum Steuern in der Fensterliste „Steuern“ wählen und neu öffnen.");
        }
        let allowed = self.control && self.can_control();
        if ui
            .add_enabled(allowed, egui::Button::new("Fensterfokus bestätigen"))
            .clicked()
        {
            if let (Some(session), Some(snapshot)) = (&self.session, self.snapshot()) {
                let identity = snapshot
                    .focused_target()
                    .map(|t| t.identity)
                    .unwrap_or(snapshot.root);
                app::family_viewer_session::operate(
                    session,
                    identity,
                    WindowOperation::Focus,
                );
            }
        }
        ui.checkbox(&mut self.remote_resize, "Lokale Größe an Programm senden");
        let close = allowed
            && self.snapshot().is_some_and(|s| {
                s.members
                    .iter()
                    .any(|m| m.identity == s.root && m.operations.close)
            });
        if close_program_button(ui, close).clicked() {
            self.close_program();
        }
        if !close {
            ui.label(
                "Reguläres Schließen ist für das Hauptfenster aktuell nicht freigegeben.",
            );
        }
        if ui.button("Fensterzustand aktualisieren").clicked() {
            if let Some(session) = &self.session {
                session.send(ViewerFrame::FamilySnapshot);
            }
        }
        ui.checkbox(&mut self.diagnostics, "Diagnose anzeigen");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::theme;

    #[test]
    fn g_desk_4_d06_compact_menu_separates_disconnect_program_close_and_x() {
        let ctx = egui::Context::default();
        ctx.set_style(theme::style(egui::Theme::Light));
        let client = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 200.0));
        let mut open = true;
        let mut time = 0.0;
        let mut disconnects = 0;
        let mut closes = 0;
        let mut step = |pointer: Option<(egui::Pos2, bool)>| {
            time += 0.1;
            let mut input = egui::RawInput {
                screen_rect: Some(client),
                time: Some(time),
                ..Default::default()
            };
            if let Some((pos, pressed)) = pointer {
                input.events.push(egui::Event::PointerMoved(pos));
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut footer = None;
            let _ = ctx.run(input, |ctx| {
                footer = window(ctx, &mut open, |ui| {
                    ui.label("Die Sitzung erlaubt keine Steuerung. ".repeat(24));
                    let close = close_program_button(ui, false);
                    assert!(!close.enabled());
                    if close.clicked() {
                        closes += 1;
                    }
                });
                if open && footer.as_ref().is_some_and(egui::Response::clicked) {
                    disconnects += 1;
                }
            });
            footer
        };
        let _ = step(None);
        let _ = step(None);
        let button = step(None).expect("Menüfuß bei 320×200");
        assert!(client.contains_rect(button.rect));
        assert!(button.interact_rect.contains_rect(button.rect));
        for pressed in [true, false] {
            let _ = step(Some((button.rect.center(), pressed)));
        }

        // Target the window's title button, not the native viewport's X.
        let area = ctx.memory(|m| m.area_rect(egui::Id::new("family-menu"))).unwrap();
        let style = ctx.style();
        let heading = egui::TextStyle::Heading.resolve(&style);
        let row = ctx.fonts(|f| f.row_height(&heading)).max(style.spacing.interact_size.y);
        let margin = style.spacing.window_margin;
        let x = egui::pos2(area.right() - margin.right - row / 2.0, area.top() + margin.top + row / 2.0);
        for pressed in [true, false] {
            let _ = step(Some((x, pressed)));
        }
        assert!(!open);
        assert_eq!((disconnects, closes), (1, 0));
    }
}
