use super::*;
use eframe::egui::{pos2, Pos2};
use WindowProfile::*;

fn explorer(client: Vec2) -> Sample {
    let key = Key {
        profile: Explorer,
        native: 1.0,
        zoom: 1.0,
        dpi: None,
        work: None,
        monitor_px: None,
        frame_px: Vec2::ZERO,
        mode: Mode::Normal,
        minimum: Vec2::ZERO,
    };
    Sample {
        key: key.with_limits(client),
        geometry: Geometry { client, ..Default::default() },
        lost: false,
        intervention: false,
        time: 1.0,
    }
}

#[test]
fn g_desk_6_profiles_keep_ids_and_no_permanent_maximum() {
    for (profile, desired, minimum, id) in [
        (Explorer, [1400, 900], [460, 320], None),
        (AccessConsent, [520, 400], [420, 320], None),
        (ScreenAndGrid, [1280, 800], [460, 300], Some("app.smartexplorer.screen")),
        (LaunchError, [480, 160], [300, 140], Some("app.smartexplorer.screen")),
        (RendererChoice, [560, 200], [320, 160], Some("app.smartexplorer.screen")),
        (FamilyViewer, [960, 640], [320, 200], Some("app.smartexplorer.family")),
        (DesktopSurfaceWindow, [1024, 768], [320, 240], Some("app.smartexplorer.desktop")),
    ] {
        let mut builder = egui::ViewportBuilder::default();
        if let Some(name) = id {
            builder = builder.with_app_id(name);
        }
        let builder = initial_viewport_builder(builder, profile);
        let points = |[w, h]: [i32; 2]| vec2(w as f32, h as f32);
        assert_eq!(builder.inner_size, Some(points(desired)));
        assert_eq!(builder.min_inner_size, Some(points(minimum)));
        assert_eq!(builder.max_inner_size, None);
        assert_eq!(builder.app_id.as_deref(), id);
        assert_eq!(builder.position, None);
    }
}

#[test]
fn g_desk_6_only_a_free_untouched_launch_maximizes_once() {
    let builder = initial_viewport_builder(egui::ViewportBuilder::default(), Explorer);
    let desired = profile_spec(Explorer).desired;
    assert_eq!(free_start_size(&builder), Some(desired));
    assert_eq!(free_start_size(&builder.clone().with_fullscreen(false)), None);
    assert_eq!(free_start_size(&builder.with_position([-500.0, 64.0])), None);
    let launch = || Policy {
        start: Some(FreeStart { requested: desired, first: None }),
        ..Default::default()
    };
    let mut policy = launch();
    let first = explorer(desired);
    let second = Sample { time: 2.0, ..first };
    assert!(!policy.update(first).maximize);
    assert!(!policy.update(first).maximize); // same paint
    assert!(policy.update(second).maximize);
    assert!(!policy.update(Sample { time: 3.0, ..first }).maximize);
    assert!(!Policy::default().update(first).maximize); // restore

    for size in [vec2(640.0, 700.0), vec2(800.0, 550.0)] {
        let mut policy = launch();
        policy.update(first);
        let output = policy.update(Sample { time: 2.0, ..explorer(size) });
        assert!(!output.maximize);
        assert_eq!(output.restore_size, None);
        assert_eq!(output.restore_position, None);
        assert!(!policy.update(second).maximize);
    }
    for mode in [Mode::Normal, Mode::Assigned, Mode::Maximized, Mode::Fullscreen, Mode::Minimized] {
        let mut policy = launch();
        policy.update(first);
        let mut changed = second;
        changed.key.mode = mode;
        changed.intervention = mode == Mode::Normal;
        assert!(!policy.update(changed).maximize);
        assert!(!policy.update(second).maximize);
    }
}

#[test]
fn g_desk_6_viewport_commands_follow_dpi_in_points_without_size_feedback() {
    let ctx = egui::Context::default();
    let mut last = None;
    for native in [2.0, 2.0, 1.0, 1.0, 2.0, 2.0] {
        let pixels = vec2(1920.0, 1080.0);
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, pixels / native)),
            ..Default::default()
        };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point =
            Some(native);
        let output = ctx.run(input, |ctx| {
            apply_viewport_policy(ctx, Explorer);
            assert_eq!(ctx.screen_rect().size() * ctx.pixels_per_point(), pixels);
        });
        let mut sizes = Vec::new();
        for cmd in &output.viewport_output[&egui::ViewportId::ROOT].commands {
            assert!(!matches!(cmd, ViewportCommand::InnerSize(_) | ViewportCommand::MaxInnerSize(_)));
            if let ViewportCommand::MinInnerSize(size) = cmd {
                sizes.push(*size);
            }
        }
        if last == Some(native) {
            assert!(sizes.is_empty());
        } else {
            assert_eq!(sizes, [vec2(460.0, 320.0)]);
            let expected = if native == 2.0 { vec2(920.0, 640.0) } else { vec2(460.0, 320.0) };
            assert_eq!(sizes[0] * native, expected);
        }
        last = Some(native);
    }
}

#[test]
fn g_desk_6_work_budget_snap_and_negative_restore_are_one_shot() {
    let mut sample = explorer(vec2(1400.0, 900.0));
    let work = Rect::from_min_size(pos2(-1366.0, -768.0), vec2(1366.0, 728.0));
    sample.key.work = Some(WorkArea { monitor: 9, rect: work });
    sample.key.native = 1.5;
    sample.key.frame_px = vec2(16.0, 44.0);
    sample.key = sample.key.with_limits(sample.geometry.client);
    sample.geometry.outer_px = Some(Rect::from_min_size(pos2(4000.0, 0.0), vec2(2116.0, 1394.0)));
    sample.lost = true;
    let mut policy = Policy::default();
    let output = policy.update(sample);
    assert_eq!(output.minimum, Some(vec2(460.0, 320.0)));
    assert_eq!(output.restore_size, Some(vec2(900.0, 456.0)));
    assert_eq!(output.restore_position, Some(work.min / 1.5));
    let repeated = policy.update(sample);
    assert_eq!(repeated.restore_size, None);
    assert_eq!(repeated.restore_position, None);

    sample.lost = false;
    sample.geometry.outer_px = Some(Rect::from_min_size(pos2(-20.0, 0.0), vec2(960.0, 1040.0)));
    sample.key.mode = Mode::Assigned;
    sample.key = sample.key.with_limits(vec2(629.0, 664.0));
    let snap = policy.update(sample);
    assert_eq!(snap.restore_position, None);
    assert_eq!(snap.restore_size, None);
    assert_eq!(sample.key.minimum.x * 1.5, 690.0);
    assert!(sample.key.minimum.x * 1.5 + sample.key.frame_px.x <= 960.0);
    assert_eq!(sample.key.with_limits(vec2(330.0, 180.0)).minimum, vec2(330.0, 180.0));
    assert_eq!(budget_pt(work, vec2(2000.0, 1000.0), 1.5), Vec2::splat(1.0));
    assert_eq!(explorer(vec2(301.0, 261.0)).key.minimum, vec2(301.0, 261.0));
}

#[test]
fn g_desk_6_monitor_zoom_frame_profile_and_mode_invalidate_only_their_viewport() {
    let mut policy = Policy::default();
    let mut sample = explorer(vec2(900.0, 600.0));
    let area = WorkArea {
        monitor: 5,
        rect: Rect::from_min_size(Pos2::ZERO, vec2(3840.0, 2100.0)),
    };
    let mut check = |sample: Sample| {
        assert!(policy.update(sample).minimum.is_some());
        assert!(policy.update(sample).minimum.is_none());
    };
    check(sample);
    sample.key.work = Some(area);
    check(sample);
    sample.key.work = Some(WorkArea { monitor: 6, ..area });
    check(sample);
    sample.key.work = Some(WorkArea { monitor: 6, rect: area.rect.shrink(8.0) });
    check(sample);
    sample.key.frame_px = vec2(10.0, 40.0);
    check(sample);
    sample.key.zoom = 1.25;
    check(sample);
    sample.key.native = 1.25;
    sample.key.zoom = 1.0;
    check(sample);
    sample.key.profile = ScreenAndGrid;
    sample.key = sample.key.with_limits(sample.geometry.client);
    check(sample);
    sample.key.mode = Mode::Maximized;
    check(sample);
    assert_ne!(state_id(egui::ViewportId::ROOT), state_id(egui::ViewportId::from_hash_of(5)));
}
