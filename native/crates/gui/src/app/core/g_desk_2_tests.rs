//! Deterministic production projections; App tests use the isolated GUI fixture only.
use super::workspace_budget::{Layout, Plan, Section, Sides};
use crate::app::central_tabs::tab_strip;
use crate::app::content_search_results_ui::results_dock::Dock;
use crate::app::frame_keyboard::input_owner::{Owner, Surfaces};
use crate::app::omni_accel::omni_selection::{Enter, Selection, Target};
use crate::app::share::window_ui::{effective_tab, route_label};
use crate::app::shell_commands::command_labels::{self as labels, Bar, ORDER};
use crate::app::{dialogs, shell_toolbar, theme, App, ClipKey, OmniAction, OmniCmd};
use eframe::egui::{self, Key, Modifiers};

fn input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
        focused: true,
        ..Default::default()
    }
}

fn press(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key { key, modifiers, pressed: true, repeat: false, physical_key: None }
}

#[test]
fn g_desk_2_d03_d10_top_surface_precedes_settings_and_files() {
    let mut surfaces = Surfaces { settings: true, ..Default::default() };
    assert_eq!(surfaces.owner(), Owner::Settings);
    surfaces.child = true;
    assert_eq!(surfaces.owner(), Owner::Child);
    surfaces.popup = true;
    assert_eq!(surfaces.owner(), Owner::Popup);
    surfaces.security = true;
    assert_eq!(surfaces.owner(), Owner::Security);
    surfaces = Surfaces { sender: true, ..Default::default() };
    assert_eq!(surfaces.owner(), Owner::Child);
    surfaces.sender = false;
    assert_eq!(surfaces.owner(), Owner::Explorer);
}

#[test]
#[ignore = "isolated GUI fixture; Suite crates-task"]
fn g_desk_2_d03_d10_sender_drain_and_settings_escape() {
    assert_eq!(std::env::var("SMART_EXPLORER_GUI_TASK").as_deref(), Ok("1"));
    let ctx = egui::Context::default();
    let mut app = App::new_for_gui_task();
    app.show_disclaimer = false;
    app.show_update_dialog = false;
    app.settings.open = false;
    app.tabs.push(Default::default());
    let count = app.tabs.len();
    app.selection.insert("unused-fixture".into());
    let (tx, rx) = crossbeam_channel::unbounded();
    app.clip_key_rx = Some(rx.clone());
    assert!(tx.send(ClipKey::Paste).is_ok());
    app.quickshare.send_dialog.open = true;
    app.accel_mode = true;
    let frame = |app: &mut App, events| {
        let _ = ctx.run(egui::RawInput { events, ..input(560.0, 360.0) },
            |ctx| app.update_keyboard(ctx));
    };
    frame(&mut app, vec![press(Key::Delete, Modifiers::NONE),
        press(Key::W, Modifiers::COMMAND), egui::Event::Paste("fixture".into())]);
    assert!(rx.is_empty() && !app.accel_mode);
    assert_eq!(app.tabs.len(), count);
    assert!(app.trash_worker.is_none() && app.trash_rx.is_none());
    assert_eq!(app.selection.len(), 1);
    app.quickshare.send_dialog.open = false;
    frame(&mut app, Vec::new());
    assert_eq!(app.tabs.len(), count);
    app.settings.open = true;
    app.show_connect = true;
    frame(&mut app, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(app.settings.open && app.show_connect);
    app.show_connect = false;
    frame(&mut app, vec![press(Key::Escape, Modifiers::NONE)]);
    assert!(!app.settings.open);
    frame(&mut app, vec![press(Key::W, Modifiers::COMMAND)]);
    assert_eq!(app.tabs.len(), count - 1);
}

#[test]
fn g_desk_2_d07_panes_and_dock_share_only_measured_space() {
    let sides = Sides::plan(784.0, true, 300.0, Some(360.0));
    assert!(!sides.places && !sides.summary);
    assert!(Sides::plan(1384.0, true, 300.0, Some(360.0)).summary);
    for (width, height, layout) in [
        (784.0, 400.0, Layout::Columns), (624.0, 380.0, Layout::Columns),
        (609.0, 350.0, Layout::Columns), (608.0, 420.0, Layout::Stacked),
        (464.0, 220.0, Layout::Switch),
    ] {
        let rect = egui::Rect::from_min_size(egui::pos2(8.0, 92.0), egui::vec2(width, height));
        let plan = Plan::plan(rect.size(), true, width + 16.0, 128.0, 60.0);
        assert_eq!(plan.layout, layout);
        let [a, b] = plan.panes(rect, 1);
        assert!(rect.contains_rect(b));
        if layout == Layout::Switch {
            assert!(!a.is_positive());
        } else {
            assert!(rect.contains_rect(a) && !a.intersects(b));
            assert!(a.width() >= 300.0 && b.width() >= 300.0);
        }
        let dock = Dock::plan(height, plan.reserve, 96.0, Section::Files);
        match dock {
            Dock::Below(max) => assert!(height - 440.0_f32.min(max) >= plan.reserve),
            Dock::Hidden => {
                assert!(height - plan.reserve < 96.0);
                assert_eq!(Dock::plan(height, plan.reserve, 96.0, Section::Results), Dock::Instead(height));
            }
            Dock::Instead(_) => panic!("a list may not be replaced without an explicit request"),
        }
    }
}

#[test]
fn g_desk_2_d07_command_partition_uses_theme_measurements() {
    let ctx = egui::Context::default();
    ctx.set_style(theme::style(egui::Theme::Light));
    for width in [480.0, 640.0, 800.0, 900.0, 1400.0] {
        let _ = ctx.run(input(width, 550.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let plan = Bar::measure(ui);
                let (direct, overflow) = ORDER.split_at(plan.direct);
                assert!(plan.remaining >= 160.0);
                assert_eq!(direct.iter().chain(overflow).copied().collect::<Vec<_>>(), ORDER);
                let used: f32 = direct.iter().map(|cmd| labels::width(ui, cmd.label())).sum();
                assert!(used + labels::width(ui, "»") <= ui.available_width());
                if width == 480.0 { assert!(plan.separate && !overflow.is_empty()); }
                if width == 1400.0 { assert!(!plan.separate && overflow.is_empty()); }
            });
        });
    }
}

#[test]
fn g_desk_2_d13_direct_last_and_ninth_tip_do_not_alias() {
    for count in [8, 9, 12] {
        assert_eq!(tab_strip::direct(8, count), Some(count - 1));
        for index in 0..count {
            let text = tab_strip::tips(index, count);
            assert_eq!(text.contains("Alt+9 — letzter Tab"), index + 1 == count);
            assert_eq!(text.contains("Alt, dann 9 — Tab 9"), index == 8);
        }
    }
}

#[test]
fn g_desk_2_d14_route_and_unavailable_trash_are_projections() {
    for (tab, area) in ["Geräte", "Räume", "Dieses Gerät", "Diagnose und Protokolle",
        "Verbindungen", "Diagnose und Protokolle", "Geräte", "Geräte", "Dieses Gerät", "Geräte"]
        .into_iter().enumerate()
    {
        assert_eq!(effective_tab(tab, true), tab);
        assert_eq!(effective_tab(tab, false), if tab == 5 { 3 } else { tab });
        assert!(route_label(tab, true).starts_with(&format!("Einstellungen → {area} → ")));
    }
    assert_eq!(route_label(5, false), route_label(3, true));
    assert_eq!(labels::SHARE, "Share öffnen …");
}

#[test]
#[ignore = "isolated GUI fixture; Suite crates-task"]
fn g_desk_2_d14_l29_omni_alias_and_split_dispatch_without_dial() {
    assert_eq!(std::env::var("SMART_EXPLORER_GUI_TASK").as_deref(), Ok("1"));
    let ctx = egui::Context::default();
    let mut app = App::new_for_gui_task();
    app.show_disclaimer = false;
    app.show_update_dialog = false;
    app.saved_connections.clear();
    app.tabs.push(Default::default());
    app.text_draft = "Share-Server".into();
    assert!(app.build_omni_items().is_empty());
    app.text_draft = ">Share-Server".into();
    assert!(app.build_omni_items().iter().any(|row|
        matches!(row.action, OmniAction::Cmd(OmniCmd::OpenShareSettings))));
    for tab in 0..10 {
        app.share_tab = tab;
        app.show_share = true;
        app.ui_share(&ctx);
        assert!(app.settings.open && !app.show_share && app.share_open_rx.is_none());
        assert_eq!(app.share_tab, tab);
        assert_eq!(app.settings.page, crate::app::settings_navigation::for_share_tab(tab));
    }
    app.settings.open = false;
    app.split = false;
    app.accel_mode = true;
    app.accel_push('S', egui::Rect::NOTHING, crate::app::AccelAct::Split);
    for (key, split) in [(Key::S, true), (Key::F6, false)] {
        let _ = ctx.run(egui::RawInput {
            events: vec![press(key, Modifiers::NONE)], ..input(480.0, 320.0)
        }, |ctx| app.update_keyboard(ctx));
        assert_eq!(app.split, split);
        assert!(!app.accel_mode);
    }
}

#[test]
fn g_desk_2_w03_w15_titles_and_wrapped_drop_text_fit_client() {
    let ctx = egui::Context::default();
    ctx.set_style(theme::style(egui::Theme::Light));
    let name = format!("{}.txt", "Ö".repeat(236));
    let _ = ctx.run(input(460.0, 320.0), |ctx| {
        for (short, id) in [("Umbenennen", "dialogs.0"), ("Ansicht", "view"), ("Zeilenvergleich", "merge_ui.0")] {
            let caption = dialogs::file_title(ctx, egui::Id::new(id), short, &name, 820.0);
            assert!(caption.contains(short) && caption.contains('…') && caption.contains(".txt"));
            let font = egui::TextStyle::Heading.resolve(&ctx.style());
            let width = ctx.fonts(|f| f.layout_no_wrap(caption, font, egui::Color32::WHITE).size().x);
            assert!(width < 400.0);
        }
        let galley = shell_toolbar::drop_text(ctx, format!("Hierher kopieren → SFTP · {name}"),
            egui::Color32::WHITE, 428.0, 200.0);
        assert!(galley.rows.len() > 1 && galley.size().y <= 201.0);
        assert_eq!(name.chars().count(), 240);
    });
}

#[test]
fn g_desk_2_w20_l29_german_shortcuts_and_action_names() {
    assert_eq!(labels::BACKGROUND, ["Einfügen", "Neuer Ordner (Strg+Umschalt+N)",
        "Alles auswählen (Strg+A)", "Aktualisieren (F5)", "In Dateien suchen… (Strg+Umschalt+F)"]);
    assert_eq!(labels::REPLACE_HELP, ("Strg+Umschalt+H", "In Dateien ersetzen"));
    assert_eq!(labels::SPLIT, "Zwei Bereiche   F6");
    assert_eq!(labels::SPLIT_HINT, "S · Zwei Bereiche");
    assert_eq!(labels::split_action(false), "Zwei Bereiche einschalten");
    assert_eq!(labels::split_action(true), "Zwei Bereiche ausschalten");
}

#[test]
fn g_desk_2_l19_reveal_rebind_and_reject_vanished_target() {
    let ctx = egui::Context::default();
    let mut state = Selection::default();
    let mut rows: Vec<_> = (0..20).map(|i| Target::Place(format!("remote-{i}:/same"))).collect();
    state.refresh(rows.clone());
    for _ in 0..17 { state.arrow(true); }
    assert_eq!(state.enter(), Enter::Reveal);
    for pass in 0..5 {
        let _ = ctx.run(egui::RawInput { time: Some(pass as f64), ..input(320.0, 200.0) }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(88.0).show(ui, |ui| {
                    for index in 0..20 {
                        let r = ui.selectable_label(state.index() == Some(index), format!("Ort {index}"));
                        state.row(&r, index, ui.clip_rect());
                    }
                });
            });
        });
    }
    assert_eq!(state.enter(), Enter::Activate(16));
    rows.swap(16, 2);
    state.refresh(rows.clone());
    assert_eq!(state.index(), Some(2));
    assert_eq!(state.enter(), Enter::Reveal);
    rows.remove(2);
    state.refresh(rows);
    assert_eq!(state.index(), None);
    assert_eq!(state.enter(), Enter::Reveal);
    let mut fresh = Selection::default();
    assert_eq!(fresh.enter(), Enter::Unmarked);
}
