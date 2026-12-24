//! Deterministic egui, layout and host contracts; no display connection.
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use eframe::egui::{self, pos2, vec2, Pos2, Rect, Vec2};

use super::desktop_grid_projection::{cell_rect, rows_for, EdgeHover, Projection};
use super::desktop_room_flyout::{columns, layout};
use super::windows::{Ownership, Snapshot};
use super::SurfaceState;
use crate::app::desktop_surface_host::desktop_surface_metrics::{Metrics, Output, SurfaceSpace};
use crate::app::desktop_surface_host::{monitor_at, NativeWindow, SurfaceHost};
use crate::app::share_apps_ui::surface_catalog_frame::{open_surface, SurfaceInput};
use crate::desktop::core::layout::{Cell, ItemId, LayoutError, MonitorLayout};
use crate::desktop::os::Monitor;
use crate::share::PeerOpenTarget;

fn screen() -> Rect {
    Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0))
}

fn file(name: &str) -> ItemId {
    ItemId::File { name: name.into() }
}

#[test]
fn g_desk_5_projection_preserves_sparse_layout_and_drop_identity() -> Result<(), LayoutError> {
    let mut layout = MonitorLayout::new("output", 8)?;
    let near = Cell { col: 3, row: 2 };
    let far = Cell { col: 13, row: 1 };
    let hidden = Cell { col: 1, row: 0 };
    let sparse = Cell { col: u32::MAX, row: 6 };
    let items = vec![(file("c"), sparse), (file("b"), far), (file("a"), near)];
    layout.cells.extend(items.iter().cloned());
    layout.cells.insert(ItemId::JoinRoom, hidden);
    let bytes = layout.to_json()?;
    let grid = Projection::new("output", screen(), items);
    assert_eq!(grid.body.height(), 694.0);
    assert_eq!(grid.pages.len(), 2);
    assert_eq!(grid.pages[0], [(file("a"), near)]);
    assert_eq!(grid.page_of(&file("b")), Some(1));
    assert_eq!(grid.pages[1][0].0, file("b"));
    assert_eq!(grid.pages[1][1].0, file("c"));
    let mut reached = BTreeSet::new();
    for page in 0..grid.pages.len() {
        for (item, rect) in grid.placed(page) {
            assert!(grid.body.contains_rect(rect));
            assert_eq!(grid.drop_cell(page, rect.center(), &layout), Some(layout.cells[&item]));
            assert!(reached.insert(item));
        }
    }
    assert_eq!(reached.len(), 3);
    let hole = cell_rect(grid.body, hidden).center();
    assert_eq!(grid.drop_cell(0, hole, &layout), None);
    let target = grid.drop_cell(1, hole, &layout).unwrap();
    assert!(layout.item_at(target).is_none());
    assert!(target.row < layout.rows);
    assert_eq!(grid.drop_cell(1, pos2(20.0, 715.0), &layout), None);
    let wide = Projection::new("output", screen(), vec![(file("a"), near)]);
    assert_eq!(wide.body, screen());
    assert_eq!(layout.to_json()?, bytes);
    Ok(())
}

#[test]
fn g_desk_5_edges_wait_again_and_remeasure_after_strip() {
    let area = Rect::from_min_size(Pos2::ZERO, vec2(128.0, 240.0));
    let grid = Projection::new("d", area, vec![
        (file("a"), Cell { col: 0, row: 0 }),
        (file("b"), Cell { col: 0, row: 1 }),
        (file("c"), Cell { col: 17, row: 0 }),
    ]);
    assert_eq!(rows_for(area), 2);
    assert_eq!(rows_for(grid.body), 1);
    assert_eq!(grid.pages.len(), 3);
    let mut edge = EdgeHover::default();
    let start = Instant::now();
    let mut turn = |millis, page| {
        let now = start + Duration::from_millis(millis);
        edge.update(now, Some(pos2(124.0, 80.0)), grid.body, page, 3).0
    };
    assert_eq!(turn(0, 0), 0);
    assert_eq!(turn(449, 0), 0);
    assert_eq!(turn(450, 0), 1);
    assert_eq!(turn(899, 1), 1);
    assert_eq!(turn(900, 1), 2);
}

#[test]
fn g_desk_5_flyout_mirrors_scrolls_to_last_member_and_falls_back() {
    assert_eq!((columns(416.0), columns(434.0)), (3, 4));
    let work = Rect::from_min_size(pos2(7.0, 30.0), vec2(552.0, 320.0));
    let anchor = Rect::from_min_size(pos2(455.0, 242.0), vec2(104.0, 108.0));
    for (count, rows) in [(21, 7), (29, 10)] {
        let plan = layout(work, anchor, count, Vec2::splat(12.0), 14.0);
        assert!(work.contains_rect(plan.rect));
        assert!(plan.rect.right() < anchor.left());
        assert_eq!(plan.rect.bottom(), anchor.bottom());
        assert_eq!(plan.inner_width, 416.0);
        assert_eq!(plan.cols, 3);
        assert_eq!(plan.content_height, (rows * 108 + (rows - 1) * 3) as f32);
        let viewport = Rect::from_min_size(Pos2::ZERO, vec2(plan.inner_width, plan.body_height));
        let offset = plan.content_height - plan.body_height;
        assert!(offset > 0.0);
        assert!(viewport.contains_rect(plan.member_rect(pos2(0.0, -offset), count - 1)));
    }
    let short = Rect::from_min_size(Pos2::ZERO, vec2(230.0, 120.0));
    let anchor = Rect::from_min_size(Pos2::ZERO, vec2(104.0, 108.0));
    let list = layout(short, anchor, 29, Vec2::splat(12.0), 14.0);
    assert!(list.list && short.contains_rect(list.rect));
    assert_eq!(list.member_rect(Pos2::ZERO, 28).height(), 22.0);
}

#[test]
fn g_desk_5_catalog_owns_selection_delete_and_clipboard_until_grid_click() {
    use egui::{Event, Key, Modifiers};
    let ctx = egui::Context::default();
    let state = SurfaceState::default();
    let mut keys = Ownership::default();
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        let grid = Snapshot::read(ctx, &state);
        let target = PeerOpenTarget::Direct { contact_id: "desktop-5".into() };
        open_surface(ctx, target, "Test".into());
        let search = Snapshot::read(ctx, &state);
        assert!(search.catalog.open && search.catalog.owns_input);
        let idle = Snapshot {
            catalog: SurfaceInput { open: true, owns_input: false },
            ..Snapshot::default()
        };
        ctx.input_mut(|i| {
            i.events = vec![
                key(Key::A), key(Key::Delete), Event::Copy, Event::Cut, Event::Paste("path".into()),
            ];
        });
        assert!(keys.events(ctx, grid, search, false).is_empty());
        assert!(keys.events(ctx, search, idle, false).is_empty());
        assert!(keys.events(ctx, idle, idle, false).is_empty());
        keys.grid_clicked = true;
        assert!(keys.events(ctx, idle, idle, true).is_empty());
        ctx.input_mut(|i| i.events = vec![key(Key::A)]);
        assert_eq!(keys.events(ctx, idle, idle, false), vec![key(Key::A)]);
        let blocked = Snapshot { blocked: true, ..idle };
        assert!(keys.events(ctx, blocked, idle, false).is_empty());
        assert!(keys.events(ctx, idle, blocked, false).is_empty());
    });
}

struct Host(Vec<Monitor>);

impl SurfaceHost for Host {
    fn monitor_key(&self) -> &str { "right" }
    fn monitors(&self) -> &[Monitor] { &self.0 }
    fn work_area(&self) -> Option<[i32; 4]> { None }
    fn native_window(&self) -> Option<NativeWindow> { Some(NativeWindow::Wayland) }
    fn surface_space(&self) -> SurfaceSpace { SurfaceSpace::LogicalOutput }
    fn request_repaint(&self) {}
}

#[test]
fn g_desk_5_logical_outputs_share_span_and_pointer_space_with_physical_x11() {
    let host = Host(vec![
        Monitor { key: "left".into(), primary: true, rect: Some([0, 0, 1280, 720]) },
        Monitor { key: "right".into(), primary: false, rect: Some([1280, 0, 2560, 720]) },
    ]);
    let output = Output {
        space: host.surface_space(),
        monitor: host.0[1].rect,
        desktop: Some([0, 0, 2560, 720]),
        work: None,
    };
    let span = Rect::from_min_size(pos2(-1280.0, 0.0), vec2(2560.0, 720.0));
    for native in [2.0, 150.0 / 120.0, 210.0 / 120.0] {
        let metrics = Metrics::new(output, screen(), None, native, 1.0);
        assert_eq!(metrics.work_area(), screen());
        assert_eq!(rows_for(metrics.work_area()), 6);
        assert_eq!(metrics.span_area(), span);
        let pointer = metrics.global_point(&host, pos2(-20.0, 40.0)).unwrap();
        assert_eq!(pointer, [1260, 40]);
        assert_eq!(monitor_at(&host, pointer).as_deref(), Some("left"));
    }
    let zoomed = Metrics::new(output, screen(), None, 2.0, 1.25);
    assert_eq!(zoomed.ppp, 2.5);
    assert_eq!(zoomed.global_point(&host, pos2(-20.0, 40.0)), Some([1255, 50]));
    let partial = Output { work: Some([1305, 50, 2530, 710]), ..output };
    let shifted = Rect::from_min_size(pos2(5.0, 2.0), screen().size());
    let partial = Metrics::new(partial, shifted, None, 2.0, 1.25);
    assert_eq!(partial.work_area().min, pos2(25.0, 42.0));
    assert_eq!(partial.span_area().min, pos2(-1019.0, 2.0));
    let physical = Output {
        space: SurfaceSpace::PhysicalPx,
        monitor: Some([1920, 0, 3840, 1080]),
        desktop: Some([0, 0, 3840, 1080]),
        work: Some([1920, 60, 3840, 1080]),
    };
    let x11 = Metrics::new(physical, screen(), None, 1.5, 1.0);
    assert_eq!(x11.span_area(), span);
    assert_eq!(x11.work_area().top(), 40.0);
    let panel = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 680.0));
    let assigned = Metrics::new(physical, panel, Some(pos2(1280.0, 40.0)), 1.5, 1.0);
    assert_eq!(assigned.work_area(), panel);
    let invalid = Metrics::new(physical, panel, None, f32::NAN, 1.0);
    assert_eq!(invalid.span_area(), panel);
    assert_eq!(invalid.work_area(), panel);
}
