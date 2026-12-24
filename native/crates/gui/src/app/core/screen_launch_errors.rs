//! Keep the actions outside the scrolling diagnostic, including when a chosen
//! renderer cannot start. A close, update stop or failed window never opts in.
use crate::app::viewport_policy::{self, WindowProfile};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct ErrorWindow {
    message: String,
    choice: Option<&'static str>,
    chosen: Arc<AtomicBool>,
    profile: WindowProfile,
}

struct Actions {
    choice: Option<egui::Response>,
    close: egui::Response,
}

fn button_size(ui: &egui::Ui, text: &str) -> egui::Vec2 {
    let padding = ui.spacing().button_padding * 2.0;
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        (ui.available_width() - padding.x).max(1.0),
        egui::TextStyle::Button,
    );
    let size = galley.size() + padding;
    egui::vec2(size.x, size.y.max(ui.spacing().interact_size.y))
}

fn draw(ctx: &egui::Context, message: &str, choice: Option<&str>) -> Actions {
    egui::CentralPanel::default()
        .show(ctx, |ui| {
            // Reserve the measured rows before laying out the message, even on
            // the first frame after crossing the wrapping threshold.
            let close = button_size(ui, "Schließen");
            let spacing = ui.spacing().item_spacing;
            let (stack, height) = match choice.map(|text| button_size(ui, text)) {
                Some(size) if size.x + spacing.x + close.x > ui.available_width() => {
                    (true, size.y + spacing.y + close.y)
                }
                Some(size) => (false, size.y.max(close.y)),
                None => (false, close.y),
            };
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - height - spacing.y - 2.0).max(1.0))
                .min_scrolled_height(1.0)
                .show(ui, |ui| ui.add(egui::Label::new(message).wrap()));
            let buttons = |ui: &mut egui::Ui| Actions {
                choice: choice.map(|text| ui.add(egui::Button::new(text).wrap())),
                close: ui.add(egui::Button::new("Schließen").wrap()),
            };
            if stack {
                ui.vertical(buttons).inner
            } else {
                ui.horizontal(buttons).inner
            }
        })
        .inner
}

impl eframe::App for ErrorWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        viewport_policy::apply_viewport_policy(ctx, self.profile);
        if crate::app::update_stop_ui::close_requested(ctx)
            || ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let actions = draw(ctx, &self.message, self.choice);
        if actions.close.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if actions.choice.is_some_and(|button| button.clicked()) {
            self.chosen.store(true, Ordering::Release);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub(super) fn show(message: &str, choice: Option<&'static str>) -> bool {
    let profile = if choice.is_some() {
        WindowProfile::RendererChoice
    } else {
        WindowProfile::LaunchError
    };
    let mut options = eframe::NativeOptions {
        viewport: super::viewport("Bildschirm – Smart Explorer", profile),
        ..Default::default()
    };
    if choice.is_some() {
        options.renderer = eframe::Renderer::Glow;
    }
    let chosen = Arc::new(AtomicBool::new(false));
    let window = ErrorWindow {
        message: message.to_owned(),
        choice,
        chosen: Arc::clone(&chosen),
        profile,
    };
    let result = crate::app::screen_render_app::run_native(
        super::APP_ID,
        options,
        Box::new(move |cc| {
            crate::app::viewport_metrics::bind(cc);
            Ok(Box::new(window))
        }),
    );
    if let Err(error) = result {
        eprintln!("Smart Explorer: {message}\nFehlerfenster: {error}");
        return false;
    }
    chosen.load(Ordering::Acquire)
}

#[test]
fn g_desk_6_error_actions_visible_at_both_profile_minima() {
    let ctx = egui::Context::default();
    let message = "Lange Fehlermeldung. ".repeat(200);
    let choice = "Mit „Anzeige: Automatisch“ öffnen";
    for (profile, label) in [
        (WindowProfile::LaunchError, None),
        (WindowProfile::RendererChoice, Some(choice)),
    ] {
        let size = viewport_policy::profile_spec(profile).min_hint;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let _ = ctx.run(input, |ctx| {
            let actions = draw(ctx, &message, label);
            assert_eq!(actions.choice.is_some(), label.is_some());
            for button in actions.choice.into_iter().chain([actions.close]) {
                assert!(screen.contains_rect(button.rect));
                assert_eq!(button.interact_rect, button.rect);
                assert!(!button.clicked());
            }
        });
    }
}
