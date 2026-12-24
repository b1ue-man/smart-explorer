//! Deterministic frame/interaction checks. No application services, storage,
//! provider accounts or Quick Share channels are started here.
use super::{decision_body, dialog_regions, dialog_resize, dialog_titles, transient};
use crate::app::gui_design_task_capture::Capture;
use crate::app::job_editor_pages::{self, JobEditorPage};
use crate::app::quickshare_modules::quickshare_state::{QsSendDialogState, QsSendMode};
use crate::transfer::FolderConflict;
use eframe::egui::{self, pos2, vec2, Id, Pos2, Rect};

#[derive(Default)]
struct Frames {
    ctx: egui::Context,
    clock: f64,
    capture: Capture,
}

impl Frames {
    fn draw(&mut self, events: Vec<egui::Event>, mut draw: impl FnMut(&egui::Context)) {
        if self.clock == 0.0 {
            self.ctx.set_style(crate::app::theme::style(egui::Theme::Dark));
        }
        self.clock += 0.2;
        let output = self.ctx.run(egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(460.0, 320.0))),
            events,
            time: Some(self.clock),
            focused: true,
            ..Default::default()
        }, |ctx| draw(ctx));
        self.capture.record(&output);
    }

    fn settle(&mut self, mut draw: impl FnMut(&egui::Context)) {
        for _ in 0..4 {
            self.draw(Vec::new(), &mut draw);
        }
    }

    fn visible(&self, name: &str) -> Pos2 {
        self.capture.labels.iter().find_map(|(text, rect, clip)| {
            (text == name && clip.contains_rect(*rect)).then_some(rect.center())
        }).unwrap_or_else(|| panic!("not fully visible: {name}"))
    }
}

fn pointer(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn g_desk_1_d08_edge_owner_and_projection() {
    let wish = vec2(760.0, 520.0);
    let bounds = dialog_resize::Bounds {
        limit: vec2(960.0, 640.0),
        minimum: vec2(220.0, 96.0),
        client: Rect::from_min_size(Pos2::ZERO, vec2(1024.0, 768.0)),
        ppp: 1.0,
        viewport: egui::ViewportId::ROOT,
    };
    let small = dialog_resize::Bounds {
        limit: vec2(412.0, 234.0),
        client: Rect::from_min_size(Pos2::ZERO, vec2(460.0, 320.0)),
        ppp: 1.5,
        ..bounds
    };
    let mut state = dialog_resize::State::new(wish, bounds);
    state.observed = Some(wish);
    let layer = egui::LayerId::new(egui::Order::Middle, Id::new("editor"));
    let edge = Id::new(layer).with("edge_drag").with("right_bottom");
    let start = pos2(760.0, 520.0);
    let end = pos2(700.0, 500.0);
    let size = end.to_vec2();
    state.begin(layer, edge, start);
    assert_eq!(state.project(small, false), Some(small.limit));
    assert_eq!(state.finish(edge, end, size), None);
    assert_eq!(state.project(bounds, false), Some(wish));
    let dpi = dialog_resize::Bounds { ppp: 2.0, ..bounds };
    for (limits, correction) in [(dpi, false), (bounds, true)] {
        state.begin(layer, edge, start);
        assert!(state.project(limits, correction).is_some());
        assert_eq!(state.finish(edge, end, size), None);
    }
    for unrelated in [Id::new("scrollbar"), Id::new("title"), layer.id.with("move")] {
        state.begin(layer, unrelated, start);
        assert_eq!(state.finish(unrelated, end, size), None);
    }
    state.begin(layer, edge, start);
    assert_eq!(state.finish(edge, end, size), Some(size));
    assert_eq!(state.finish(edge, end, size), None);
    assert_eq!(state.wish, size);
}

#[test]
fn g_desk_1_w03_measured_middle_and_extension() {
    let mut frames = Frames::default();
    frames.draw(Vec::new(), |ctx| {
        let file = format!("{}Überblick.txt", "W".repeat(150));
        let title = dialog_titles::fit(ctx, "Ansicht", &file, 320.0);
        assert!(title.starts_with("Ansicht W") && title.contains('…') && title.ends_with(".txt"));
        assert_eq!(dialog_titles::fit(ctx, "Ansicht", &file, 0.0), "Ansicht");
        let heading = egui::TextStyle::Heading.resolve(&ctx.style());
        let color = ctx.style().visuals.text_color();
        let width = ctx.fonts(|f| f.layout_no_wrap(title, heading, color).size().x);
        assert!(width < 320.0);
    });
    let text = format!("{}.txt", "e\u{301}".repeat(50));
    let result = dialog_titles::shorten("", "", &text, |s| s.chars().count() <= 16);
    assert!(result.ends_with(".txt") && !result.contains("e…") && !result.contains("…\u{301}"));
    let family = "👨‍👩‍👧‍👦".repeat(12);
    let result = dialog_titles::shorten("", "", &family, |s| s.chars().count() <= 6);
    assert!(!result.contains('\u{200d}'));
}

#[test]
fn g_desk_1_d04_large_preview_keeps_decision_visible() {
    use crate::app::folder_conflict_ui::choice_allowed;
    assert!(!choice_allowed(FolderConflict::KeepBoth, false, false, true));
    assert!(!choice_allowed(FolderConflict::KeepBoth, true, true, false));
    assert!(choice_allowed(FolderConflict::KeepBoth, true, false, false));
    assert!(choice_allowed(FolderConflict::Skip, false, true, false));
    let mut frames = Frames::default();
    frames.settle(|ctx| {
        transient(ctx, Id::new("decision"), "Zielordner entscheiden")
            .default_size([520.0, 420.0])
            .collapsible(false)
            .show(ctx, |ui| {
                decision_body::show(ui, "preview", &["Übernehmen", "Abbrechen"], 0.0, |ui| {
                    ui.label("W".repeat(400));
                    for i in 0..50 {
                        ui.label(format!("Beispiel {i}"));
                        ui.label(format!("Auslassung {i}"));
                    }
                }, |ui, ()| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(false, egui::Button::new("Übernehmen"));
                        assert!(!ui.button("Abbrechen").clicked());
                    });
                });
            });
    });
    frames.visible("Übernehmen");
    frames.visible("Abbrechen");
}

#[test]
fn g_desk_1_d02_offer_and_d09_grant_press_identity() {
    let mut frames = Frames::default();
    let mut clicks = 0;
    let mut draw = |ctx: &egui::Context, scope| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let response = ui.button("Annehmen");
            if dialog_regions::clicked_for(&response, scope) {
                clicks += 1;
            }
        });
    };
    let first = ("A", 3, true);
    frames.settle(|ctx| draw(ctx, first));
    let pos = frames.visible("Annehmen");
    for released in [("B", 3, true), ("A", 4, true), ("A", 3, false), first] {
        frames.draw(pointer(pos, true), |ctx| draw(ctx, first));
        frames.draw(pointer(pos, false), |ctx| draw(ctx, released));
    }
    assert_eq!(clicks, 1);
}

#[test]
fn g_desk_1_d09_fifth_page_scrolls_to_field() {
    let mut frames = Frames::default();
    let mut page = JobEditorPage::General;
    let mut text = "ungültig".to_owned();
    let mut field = None;
    let mut draw = |ctx: &egui::Context| {
        transient(ctx, Id::new("job"), "Sync-Setup bearbeiten")
            .default_size([370.0, 195.0])
            .collapsible(false)
            .show(ctx, |ui| {
                let (saved, _) = job_editor_pages::form::<()>(
                    ui, &mut page, "✔ Speichern", None, true, |ui, active| {
                        if active == JobEditorPage::Transfer {
                            for n in 0..40 {
                                ui.label(format!("Eintrag {n}"));
                            }
                            job_editor_pages::edit(ui, "max_transfers", egui::TextEdit::singleline(&mut text));
                            field = ui.memory(|m| m.focused()).and_then(|id| ctx.read_response(id));
                        }
                        Err("Parallele Übertragungen".to_owned())
                    },
                );
                assert!(saved.is_none());
            });
    };
    frames.settle(&mut draw);
    let link = frames.visible("→ Übertragung & Befehle");
    for down in [true, false] {
        frames.draw(pointer(link, down), &mut draw);
    }
    frames.settle(&mut draw);
    assert_eq!(page, JobEditorPage::Transfer);
    let focused = field.expect("field has focus");
    assert!(focused.interact_rect.contains(focused.rect.center()));
    frames.visible("✔ Speichern");
    frames.visible("Abbrechen");
}

#[test]
fn g_desk_1_d02_multiline_d11_two_close_routes_no_command() {
    for title in [false, true] {
        let mut frames = Frames::default();
        let mut dlg = QsSendDialogState {
            open: true,
            mode: QsSendMode::Text,
            text: "Zeile\n".repeat(100),
            active_transfer_id: Some("laufend".into()),
            selected_target: Some("Empfänger".into()),
            ..Default::default()
        };
        let snapshot = crate::quickshare::QsSnapshot::default();
        let mut draw = |ctx: &egui::Context| {
            assert!(dlg.send_window(ctx, &snapshot).is_none());
        };
        frames.settle(&mut draw);
        let footer = frames.visible("Schließen");
        frames.visible("Senden");
        let pos = if title {
            let id = Id::new("quickshare_send_dialog");
            let rect = frames.ctx.memory(|m| m.area_rect(id)).unwrap();
            let spacing = &frames.ctx.style().spacing;
            let inset = spacing.window_margin.top + spacing.interact_size.y / 2.0;
            rect.right_top() + vec2(-inset, inset)
        } else {
            footer
        };
        for down in [true, false] {
            frames.draw(pointer(pos, down), &mut draw);
        }
        assert!(!dlg.open);
        frames.draw(Vec::new(), |ctx| assert!(dlg.send_window(ctx, &snapshot).is_none()));
        assert!(!dlg.open);
        assert_eq!(dlg.text.lines().count(), 100);
        assert_eq!(dlg.active_transfer_id.as_deref(), Some("laufend"));
        assert_eq!(dlg.selected_target.as_deref(), Some("Empfänger"));
    }
}
