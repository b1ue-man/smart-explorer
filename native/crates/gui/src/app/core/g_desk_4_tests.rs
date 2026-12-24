//! Exercise the real detached egui layout without running a device job.
use super::{catalog, open_surface, surface_catalog_frame as frame, theme, Icon, PeerOpenTarget, State};
use eframe::egui;

fn device(contact: &str) -> PeerOpenTarget {
    PeerOpenTarget::Direct { contact_id: contact.into() }
}

fn input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0))),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

#[test]
fn g_desk_4_l01_surface_owner_follows_endpoint_not_label() {
    let ctx = egui::Context::default();
    let a = device("a");
    let b = device("b");
    let first = frame::window_id(&a);
    let second = frame::window_id(&b);
    assert_ne!(first, second);
    assert_eq!(frame::surface_input(&ctx), frame::SurfaceInput::default());
    let mut time = 0.0;
    for target in [&a, &b, &a] {
        open_surface(&ctx, target.clone(), "Werkstatt".into());
        let before = frame::surface_input(&ctx);
        assert!(before.open && before.owns_input);
        let mut ids = Vec::new();
        time += 0.1;
        let _ = ctx.run(input(time, vec![]), |ctx| {
            ids.clear();
            frame::windows(ctx, |ui, target| {
                ids.push(ui.layer_id().id);
                let mut state = State::default();
                frame::show(ui, &mut state, |ui, _, _| {
                    ui.label(target.endpoint_prefix());
                });
            });
        });
        assert_eq!(ids.iter().filter(|id| **id == frame::window_id(target)).count(), 1);
        assert_eq!(ctx.memory(|m| m.focused()), Some(frame::window_id(target).with("search")));
        assert!(frame::surface_input(&ctx).owns_input);
    }
    ctx.memory_mut(|m| m.surrender_focus(first.with("search")));
    let after = frame::surface_input(&ctx);
    assert!(after.open && !after.owns_input);
}

#[test]
fn g_desk_4_d05_page_boundary_and_search_reset() {
    let ctx = egui::Context::default();
    let id = egui::Id::new("program-search");
    let mut search = String::new();
    let rows: Vec<_> = (1..=13).map(|n| format!("App {n}")).collect();
    let mut page = 0;
    let mut render = |page: &mut usize, events, time| {
        let mut result = Vec::new();
        let _ = ctx.run(input(time, events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                result = catalog::select_page(ui, id, &mut search, page, Some(rows.as_slice()), |name, query| {
                    name.to_lowercase().contains(query)
                }).0;
            });
        });
        result
    };
    assert_eq!(render(&mut page, vec![], 0.0), rows[..12]);
    page = 1;
    assert_eq!(render(&mut page, vec![], 0.1), rows[12..]);
    ctx.memory_mut(|m| m.request_focus(id));
    // All thirteen entries still match; a page clamp would not reset it.
    assert_eq!(render(&mut page, vec![egui::Event::Text("App".into())], 0.2), rows[..12]);
    assert_eq!(page, 0);
    assert_eq!(search, "App");
}

#[test]
fn g_desk_4_d05_last_card_scrolls_and_dispatches_only_its_own_start() {
    let ctx = egui::Context::default();
    ctx.set_style(theme::style(egui::Theme::Light));
    let target = device("catalog");
    let id = frame::window_id(&target);
    open_surface(&ctx, target, "Werkstatt".repeat(40));
    let mut state = State::default();
    let image = egui::ColorImage::new([32, 32], ctx.style().visuals.text_color());
    let icon = Icon::Ready(ctx.load_texture("catalog-icon", image, egui::TextureOptions::LINEAR));
    let mut launches = Vec::new();
    let mut details = Vec::new();
    let mut time = 0.0;
    let mut step = |scroll: bool, events| {
        let mut last = None;
        time += 0.1;
        let _ = ctx.run(input(time, events), |ctx| {
            frame::windows(ctx, |ui, _| {
                frame::show(ui, &mut state, |ui, _, _| {
                    ui.label("Die Sitzung ist gesperrt. ".repeat(12));
                    for n in 1..=12 {
                        let app_id = format!("app-{n}");
                        let card = catalog::card(
                            ui,
                            id.with(&app_id),
                            &format!("{} {n}", "Langer Programmname ".repeat(5)),
                            &app_id,
                            Some(&icon),
                            None,
                            true,
                        );
                        if card.requested() {
                            launches.push(app_id.clone());
                        }
                        if card.details.clicked() {
                            details.push(app_id);
                        }
                        if n == 12 {
                            if scroll {
                                card.details.scroll_to_me(Some(egui::Align::BOTTOM));
                            }
                            last = Some(card);
                        }
                    }
                });
            });
        });
        last.expect("Die zwölfte Karte gehört zur ersten Seite")
    };
    step(false, vec![]);
    let before = step(false, vec![]);
    let header = ctx.read_response(id.with("search")).unwrap().rect;
    assert!(!before.details.interact_rect.contains_rect(before.details.rect));
    step(true, vec![]);
    for _ in 0..8 {
        step(false, vec![]);
    }
    let last = step(false, vec![]);
    assert_eq!(ctx.read_response(id.with("search")).unwrap().rect, header);
    for button in [last.start, last.details] {
        assert!(button.interact_rect.contains_rect(button.rect));
        assert!(button.rect.top() >= header.bottom());
        for pressed in [true, false] {
            step(false, pointer(button.rect.center(), pressed));
        }
    }
    assert_eq!(launches, ["app-12"]);
    assert_eq!(details, ["app-12"]);
}

#[test]
fn g_desk_4_d12_error_contrast_on_all_eight_opaque_surfaces() {
    fn luminance(color: egui::Color32) -> f64 {
        assert_eq!(color.a(), 255);
        let linear = |byte: u8| {
            let channel = f64::from(byte) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }
    for mode in [egui::Theme::Light, egui::Theme::Dark] {
        let ctx = egui::Context::default();
        ctx.set_style(theme::style(mode));
        let _ = ctx.run(input(0.0, vec![]), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let palette = theme::Palette::new(mode == egui::Theme::Dark);
                let ink = theme::danger(ui);
                assert_eq!(ink, palette.danger);
                let a = luminance(ink);
                for surface in [palette.surface, palette.panel, palette.subtle, palette.selection] {
                    let b = luminance(surface);
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(ratio >= 4.5, "{ink:?} / {surface:?}: {ratio}");
                }
            });
        });
    }
}
