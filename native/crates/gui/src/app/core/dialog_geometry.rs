//! Reachable, resizable dialog geometry. Storage contains only dialog-kind keys
//! and numeric dimensions; titles, paths and widget memory are never persisted.
use eframe::egui;

#[path = "dialog_regions.rs"]
pub(in crate::app) mod dialog_regions;
#[path = "dialog_resize.rs"]
mod dialog_resize;
#[path = "dialog_titles.rs"]
pub(in crate::app) mod dialog_titles;
#[path = "decision_body.rs"]
pub(in crate::app) mod decision_body;
#[cfg(test)]
#[path = "g_desk_1_tests.rs"]
mod g_desk_1_tests;

pub(in crate::app) const SYNC_PARTNER_EDITOR: &str = "sync_partner_editor";

// Closed set of dialog kinds. Never extend this with a path or a dynamic title.
pub(in crate::app) const KEYS: &[&str] = &[
    "analytics_ui.0",
    "bisync_conflict_ui.0",
    "bisync_ui.0",
    "connect_dialog_ui.0",
    crate::app::content_search_dialog::DIALOG_KEY,
    "copy_dialog.0",
    "dialogs.0",
    "dialogs.1",
    "dialogs.2",
    "dialogs.3",
    "error_log_ui.0",
    "host_key_ui.0",
    "job_editor_ui.0",
    "licenses_ui.0",
    "menus_sync_jobs.0",
    "menus_sync_jobs.1",
    "merge_ui.0",
    "mount_recovery",
    "mount_discard",
    "mount_ui.0",
    "mount_ui_draft.0",
    "picker.analytics",
    "picker.bisync",
    "picker.copy",
    "picker.mask_scope",
    "picker.mirror",
    "picker.open",
    "picker.reclaim",
    "picker.save",
    "picker.source",
    "picker.target",
    "projects_ui.0",
    "reclaim_ui.0",
    "settings_ui.0",
    "share_access_dialog_ui.0",
    "share_access_room_ui.0",
    "share_rights_ui.0",
    "share_screen_codec_ui.0",
    "share_screen_codec_ui.1",
    "share_window_ui.0",
    "sync_exit_gate.0",
    "sync_exit_gate.rdp",
    SYNC_PARTNER_EDITOR,
    "sync_partner_review",
    "sync_job_log_ui.0",
    "sync_job_state_ui.0",
    "sync_versions_ui.0",
    "transfer_window.0",
    "vault_actions_ui.0",
    "vault_add_ui.0",
    "vault_check_ui.0",
    "vault_compare_ui.0",
    "vault_compare_ui.1",
    "vault_create_ui.0",
    "vault_settings_ui.0",
    "vault_sync_editor_ui.0",
    "vault_unlock_ui.0",
    "vault_unlock_ui.1",
];

pub(super) struct DialogWindow<'open> {
    window: egui::Window<'open>,
    key: Option<&'static str>,
    id: egui::Id,
    title_id: egui::Id,
    default_size: egui::Vec2,
    minimum: egui::Vec2,
    maximum: egui::Vec2,
}

fn content_limit(ctx: &egui::Context) -> egui::Vec2 {
    let measured = reachable_rect(ctx).size() - dialog_titles::chrome(ctx);
    super::theme::window_content_limit(ctx).min(measured).max(egui::Vec2::splat(1.0))
}

pub(super) fn window<'open>(
    ctx: &egui::Context,
    key: &'static str,
    title: impl Into<egui::WidgetText>,
) -> DialogWindow<'open> {
    let mut dialog = transient(ctx, egui::Id::new(key), title).vscroll(true);
    dialog.key = KEYS.iter().copied().find(|&registered| registered == key);
    dialog
}

/// Direct windows have the same limits, but no disk key and no implicit scroll.
pub(in crate::app) fn transient<'open>(
    ctx: &egui::Context,
    id: egui::Id,
    title: impl Into<egui::WidgetText>,
) -> DialogWindow<'open> {
    let limit = content_limit(ctx);
    let title = title.into();
    let fitted = dialog_titles::fit(ctx, "", title.text(), limit.x);
    let title = if fitted == title.text() { title } else { fitted.into() };
    DialogWindow {
        title_id: egui::Id::new(title.text()),
        window: egui::Window::new(title).id(id).resizable(true).constrain_to(reachable_rect(ctx)),
        key: None,
        id,
        default_size: egui::vec2(340.0, 420.0),
        minimum: egui::vec2(220.0, 96.0),
        maximum: limit,
    }
}

impl<'open> DialogWindow<'open> {
    pub(super) fn show<R>(
        mut self,
        ctx: &egui::Context,
        contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> Option<egui::InnerResponse<Option<R>>> {
        let limit = self.maximum.min(content_limit(ctx)).max(egui::Vec2::splat(1.0));
        let bounds = dialog_resize::Bounds {
            limit,
            minimum: self.minimum.min(limit),
            client: ctx.screen_rect(),
            ppp: ctx.pixels_per_point(),
            viewport: ctx.input(|i| i.raw.viewport_id),
        };
        let saved = self.key.and_then(super::dialog_geometry_store::load);
        let picker = self.key.filter(|key| key.starts_with("picker.") && saved.is_none());
        let fresh = picker.filter(|_| ctx.memory(|memory| memory.area_rect(self.id).is_none()));
        let initial = saved.map(egui::Vec2::from).unwrap_or_else(|| {
            if picker.is_some() && self.default_size == picker_initial_size(ctx) {
                picker_wish(ctx)
            } else {
                self.default_size
            }
        });
        let state_id = self.id.with(("dialog_projection", self.key));
        let title_id = state_id.with("title");
        let title_changed = ctx.data_mut(|d| {
            let previous = d.get_temp::<egui::Id>(title_id);
            d.insert_temp(title_id, self.title_id);
            previous.is_some_and(|id| id != self.title_id)
        });
        let mut state = ctx.data(|d| d.get_temp::<dialog_resize::State>(state_id))
            .unwrap_or_else(|| dialog_resize::State::new(initial, bounds));
        let correction_id = state_id.with("picker_initial_correction");
        let correction = ctx.data_mut(|d| d.remove_temp::<f32>(correction_id));
        if let Some(height) = correction {
            state.wish.y = height;
        }
        let projection = state.project(bounds, correction.is_some());
        self.window = self.window.default_size(bounds.project(state.wish))
            .min_size(bounds.minimum).max_size(limit);
        if let Some(size) = projection {
            self.window = self.window.min_size(size).max_size(size);
        }
        let result = self.window.show(ctx, |ui| {
            let popup_height = (ctx.screen_rect().height() - ui.spacing().menu_margin.sum().y)
                .max(ui.spacing().interact_size.y);
            ui.spacing_mut().combo_height = popup_height;
            if self.key.is_some() && super::dialog_geometry_store::failed() {
                ui.colored_label(
                    super::theme::warning(ui),
                    "Die Dialoggröße konnte nicht dauerhaft gespeichert werden.",
                );
            }
            contents(ui)
        });
        if let Some(response) = result.as_ref().filter(|r| r.inner.is_some()) {
            let size = bounds.project(response.response.rect.size() - dialog_titles::chrome(ctx));
            if let Some(key) = fresh {
                let list_id = egui::Id::new(("picker_list_height", key));
                if let Some(list) = ctx.data(|data| data.get_temp::<f32>(list_id)) {
                    ctx.data_mut(|data| data.insert_temp(correction_id, (size.y - list).max(0.0) + 160.0));
                    ctx.request_repaint();
                }
            }
            let stable = projection.is_none() && fresh.is_none() && !title_changed;
            let change = state.observe(ctx, response.response.layer_id, size, stable);
            if let (Some(key), Some(wish)) = (self.key, change) {
                super::dialog_geometry_store::save(key, [wish.x, wish.y]);
            }
        } else {
            // A collapsed window has no active edges or observed content.
            state = dialog_resize::State::new(state.wish, bounds);
        }
        ctx.data_mut(|data| data.insert_temp(state_id, state));
        result
    }

    pub(super) fn default_size(mut self, size: impl Into<egui::Vec2>) -> Self {
        self.default_size = size.into();
        self
    }
    pub(super) fn default_width(mut self, width: f32) -> Self {
        self.default_size.x = width;
        self
    }
    pub(super) fn open(mut self, open: &'open mut bool) -> Self {
        self.window = self.window.open(open);
        self
    }
    pub(super) fn id(mut self, id: egui::Id) -> Self {
        self.id = id;
        self.window = self.window.id(id);
        self
    }
    pub(super) fn collapsible(mut self, value: bool) -> Self {
        self.window = self.window.collapsible(value);
        self
    }
    pub(super) fn resizable(mut self, value: bool) -> Self {
        self.window = self.window.resizable(value);
        self
    }
    pub(super) fn vscroll(mut self, value: bool) -> Self {
        self.window = self.window.vscroll(value);
        self
    }
    pub(super) fn max_size(mut self, value: impl Into<egui::Vec2>) -> Self {
        self.maximum = value.into();
        self
    }
    pub(super) fn max_width(mut self, value: f32) -> Self {
        self.maximum.x = value;
        self
    }
    pub(super) fn max_height(mut self, value: f32) -> Self {
        self.maximum.y = value;
        self
    }
    pub(super) fn min_width(mut self, value: f32) -> Self {
        self.minimum.x = value;
        self
    }
    pub(super) fn constrain_to(mut self, value: egui::Rect) -> Self {
        let value = if value.width() > 0.0 && value.height() > 0.0 {
            value
        } else {
            egui::Rect::from_min_size(value.center(), egui::Vec2::splat(1.0))
        };
        self.window = self.window.constrain_to(value);
        self
    }
    pub(super) fn constrain(mut self, value: bool) -> Self {
        self.window = self.window.constrain(value);
        self
    }
    pub(super) fn anchor(mut self, align: egui::Align2, offset: impl Into<egui::Vec2>) -> Self {
        self.window = self.window.anchor(align, offset);
        self
    }
    pub(super) fn order(mut self, order: egui::Order) -> Self {
        self.window = self.window.order(order);
        self
    }
}

/// Height left in the actual viewport, including nested scroll areas.
pub(super) fn remaining_height(ui: &egui::Ui, action_rows: f32) -> f32 {
    let visible = (ui.clip_rect().max.y - ui.cursor().min.y).max(0.0);
    let reserve = action_rows * (ui.spacing().interact_size.y + ui.spacing().item_spacing.y);
    (ui.available_height().min(visible) - reserve).max(1.0)
}

/// The previous horizontal-row calculation had an 80-point list floor.
/// The initial target doubles that usable list, not the old outer window.
/// Header/footer dimensions follow current font metrics and control spacing.
pub(super) fn picker_initial_size(ctx: &egui::Context) -> egui::Vec2 {
    picker_wish(ctx).min(super::theme::window_content_limit(ctx))
}

fn picker_wish(ctx: &egui::Context) -> egui::Vec2 {
    let style = ctx.style();
    let row = style.spacing.interact_size.y;
    let label = ctx.fonts(|fonts| fonts.row_height(&egui::TextStyle::Body.resolve(&style)));
    let spacing = style.spacing.item_spacing.y;
    let header = 2.0 * row + label + 6.0 + 4.0 * spacing;
    let footer = row + label + 6.0 + 4.0 * spacing;
    egui::vec2(760.0, 160.0 + header + footer)
}

pub(super) fn picker_footer_height(ui: &egui::Ui) -> f32 {
    ui.spacing().interact_size.y
        + ui.text_style_height(&egui::TextStyle::Body)
        + 6.0
        + 4.0 * ui.spacing().item_spacing.y
}

fn reachable_rect(ctx: &egui::Context) -> egui::Rect {
    let screen = ctx.screen_rect();
    screen.shrink2(egui::vec2(
        (screen.width() / 4.0).min(16.0),
        (screen.height() / 4.0).min(16.0),
    ))
}

#[cfg(test)]
#[path = "batches_dialog_task_tests.rs"]
mod batches_task_tests;
