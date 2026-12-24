use super::prelude::*;
use super::*;

use super::content_search_results_ui::results_dock::Dock;
use super::view_selection::selection_properties;
use workspace_budget::{Plan, Section, Sides};

#[path = "workspace_budget.rs"]
pub(in crate::app) mod workspace_budget;

#[cfg(test)]
#[path = "g_desk_2_tests.rs"]
mod g_desk_2_tests;

// TopBottomPanel clips and positions its frame using the previous height.
// Once the content has changed size, use the newly stored height for painting
// (in particular, a bottom panel must move its top edge, not its bottom).
fn content_panel(ctx: &egui::Context, panel: egui::TopBottomPanel, draw: impl FnOnce(&mut egui::Ui)) {
    let available = ctx.available_rect().height();
    let shown = panel.show(ctx, |ui| {
        let previous = ui.clip_rect().height();
        draw(ui);
        previous
    });
    let measured = shown.response.rect.height();
    if measured <= available && (measured - shown.inner).abs() > 0.5 {
        ctx.request_discard("Workspace panel height changed");
        if !ctx.will_discard() {
            ctx.request_repaint();
        }
    }
}

// Measure up to the budget even when the previous panel had only one row.
// Shrinking then allocates min(content height, cap), not a fixed-height bar.
fn panel_details(id: &'static str, cap: f32) -> egui::ScrollArea {
    egui::ScrollArea::vertical().id_salt(id)
        .min_scrolled_height(cap).max_height(cap)
        .auto_shrink([false, true])
}

impl App {
    pub(in crate::app) fn update_layout(&mut self, ctx: &egui::Context) {
        // The first-run notice is a true modal gate: do not build any of the
        // underlying interactive UI until it has been acknowledged. Rendering
        // a dim layer after the panels is not sufficient because those widgets
        // may already have consumed the current frame's pointer event.
        if self.show_disclaimer {
            self.ui_disclaimer(ctx);
            return;
        }
        // Security and async effects are not conditional on panel visibility.
        self.prepare_vaults(ctx);
        self.accel_targets.clear();
        let before_tabs = (self.active_tab, self.tab_id);
        // Use the same single-row frame for tabs, navigation and filters.
        // Reduce panel padding, never the controls or their hit targets.
        let style = ctx.style();
        let bar_frame = egui::Frame::side_top_panel(&style)
            .inner_margin(egui::Margin::symmetric(8.0, 1.0));
        let bar_height = style.spacing.interact_size.y + bar_frame.inner_margin.sum().y;
        egui::TopBottomPanel::top("tabbar")
            .frame(bar_frame)
            .min_height(bar_height)
            .show(ctx, |ui| self.ui_tabbar(ui));
        egui::TopBottomPanel::top("toolbar")
            .frame(bar_frame)
            .min_height(bar_height)
            .show(ctx, |ui| self.ui_toolbar(ui));

        let key = workspace_budget::key(ctx).with("active_tab");
        let active = (self.active_tab, self.tab_id);
        let previous = ctx.data_mut(|d| {
            let previous = d.get_temp::<(usize, u64)>(key);
            d.insert_temp(key, active);
            previous
        });
        if before_tabs != active || previous.is_some_and(|tab| tab != active) {
            if selection_properties::is_open(ctx) { selection_properties::close(ctx); }
            if workspace_budget::temporary(ctx) { workspace_budget::files(ctx); }
        }
        let split = self.split && self.tabs.len() >= 2;
        let sides = Sides::for_client(ctx, split, self.show_summary);
        let page = workspace_budget::current(ctx);
        let has_results = !self.text_tools.results.records.is_empty();
        if (page == Section::Places && sides.places)
            || (page == Section::Summary && sides.summary)
            || (page == Section::Results && (!has_results || !self.text_tools.panel.visible))
        {
            workspace_budget::files(ctx);
        }
        let compact = ctx.available_rect().height() < 470.0;
        let filter_space = ctx.available_rect().height();
        let filterbar = egui::TopBottomPanel::top("filterbar").frame(bar_frame);
        content_panel(ctx, filterbar, |ui| {
            self.workspace_controls(ui, sides, has_results);
            if self.show_filters {
                let cap = (filter_space - if split { 255.0 } else { 205.0 })
                    .clamp(28.0, 205.0);
                panel_details("filter.details", cap).show(ui, |ui| self.ui_filterbar(ui));
            }
        });

        let short = compact || ctx.available_rect().height() < 340.0;
        let status = egui::TopBottomPanel::bottom("status").min_height(22.0);
        content_panel(ctx, status, |ui| {
            if short {
                self.ui_compact_status(ui);
            } else {
                panel_details("status.details", 90.0).show(ui, |ui| self.ui_status(ui));
            }
        });

        let page = workspace_budget::current(ctx);
        let properties = selection_properties::is_open(ctx);
        if sides.places && page == Section::Files && !properties {
            egui::SidePanel::left("sidebar").resizable(true).default_width(190.0)
                .width_range(150.0..=300.0).show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.ui_sidebar(ui));
                });
        }
        if sides.summary && page == Section::Files && !properties {
            egui::SidePanel::right("summary").resizable(true).default_width(280.0)
                .width_range(220.0..=360.0).show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.ui_summary(ui));
                });
        }

        let margin = workspace_budget::margins(ctx);
        let size = ctx.available_rect().size() - margin;
        let plan = Plan::measure(ctx, size, split, self.appearance.row_height());
        let dock = Dock::prepare(ctx, plan.reserve + margin.y,
            if properties { Section::Properties } else { page });
        // Even Hidden must drain searches, progress replacements and repaint.
        self.ui_text_tools_panel(ctx);
        if self.text_tools.panel.rect.is_none() && self.text_tools.owner == text_tools::KeyOwner::Results {
            self.text_tools.owner = text_tools::KeyOwner::Explorer;
        }
        self.pane_rects.clear();
        if properties || matches!(page, Section::Places | Section::Summary) {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().id_salt("workspace.section").show(ui, |ui| {
                    if properties {
                        selection_properties::ui_inline_properties_section(ui, ctx);
                    } else if page == Section::Places {
                        self.ui_sidebar(ui);
                    } else {
                        self.ui_summary(ui);
                    }
                });
            });
        } else if !matches!(dock, Dock::Instead(_)) {
            self.ui_central(ctx);
        }

        if self.show_share {
            self.ui_share(ctx);
        }
        if self.settings.open {
            self.ui_settings(ctx);
        }
        if self.copy_open {
            self.ui_copy_dialog(ctx);
        }
        self.ui_transfer_window(ctx);
        if self.show_errors_dialog {
            self.ui_errors_dialog(ctx);
        }
        if self.rename_open.is_some() {
            self.ui_rename_dialog(ctx);
        }
        if self.show_help {
            self.ui_help_dialog(ctx);
        }
        if self.show_analytics {
            self.ui_analytics(ctx);
        }
        if self.show_update_dialog && self.update_ready.is_some() {
            self.ui_update_dialog(ctx);
        }
        if self.unsigned_update_prompt.is_some() {
            self.ui_unsigned_update_dialog(ctx);
        }
        if self.show_connect {
            self.ui_connect_dialog(ctx);
            if !self.show_connect { super::frame_keyboard::input_owner::restore_focus(ctx, "connect"); }
        }
        self.ui_bisync_conflicts(ctx);
        if self.merge.is_some() {
            self.ui_merge(ctx);
        }
        if self.show_sync_jobs {
            self.ui_sync_jobs(ctx);
        }
        // Window „Projekte“; collects finished project actions also while closed.
        self.ui_projects(ctx);
        super::sync_job_log_ui::show(ctx);
        if self.show_preview {
            self.ui_preview(ctx);
        }
        if self.show_daemon_log {
            self.ui_daemon_log(ctx);
        }
        if self.job_editor.is_some() {
            self.ui_job_editor(ctx);
        }
        if self.picker.is_some() {
            self.ui_picker(ctx);
        }
        self.ui_quickshare_banner(ctx);
        self.ui_quickshare_send_dialog(ctx);
        self.ui_mount_windows(ctx);
        self.vault_windows(ctx);
        self.ui_owned_text_windows(ctx);
        if self.remote_ctx.is_some() {
            self.ui_remote_ctx(ctx);
        }
        super::host_key_ui::window(self, ctx);
        super::share_rights_ui::window(self, ctx);
        // Alt key-overlay badges, drawn last so they sit above the toolbar/tabs.
        if self.accel_mode {
            self.draw_accel_overlay(ctx);
        }

        // Drag-over hint while the OS is dragging files onto the window.
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            self.ui_drop_overlay(ctx);
            ctx.request_repaint();
        }

        // Internal file drag (between tabs/panes; out to Explorer on Windows).
        // The pane and tab hit lists may not address a surface behind a window.
        if let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) {
            if self.drag_active && ctx.layer_id_at(pos).is_some_and(|layer| layer.order != egui::Order::Background)
            {
                self.pane_rects.clear();
                self.tab_header_rects.clear();
            }
        }
        self.handle_file_drag(ctx);

        // Trackpad scrolling: egui spreads each scroll delta over several frames
        // (exponential smoothing) but does NOT request those frames itself, so a
        // reactive app only repaints on the discrete OS events → the glide
        // stalls and stutters. Keep painting at full rate during scrolling and
        // for a short tail afterwards, so the smoothing runs to a clean stop.
        if ctx.input(|i| {
            i.raw_scroll_delta != egui::Vec2::ZERO || i.smooth_scroll_delta != egui::Vec2::ZERO
        }) {
            self.last_scroll_at = Some(std::time::Instant::now());
        }
        if let Some(t) = self.last_scroll_at {
            if t.elapsed() < std::time::Duration::from_millis(900) {
                ctx.request_repaint();
            } else {
                self.last_scroll_at = None;
            }
        }
    }

    fn workspace_controls(&mut self, ui: &mut egui::Ui, sides: Sides, results: bool) {
        let ctx = ui.ctx().clone();
        if self.name_filter_focus || self.folder_search_focus {
            self.show_filters = true;
        }
        let current = workspace_budget::current(&ctx);
        ui.horizontal_wrapped(|ui| {
            let title = if self.filter_is_active() { "Filter & Suche · aktiv" } else { "Filter & Suche" };
            if ui.selectable_label(self.show_filters, title).clicked() {
                self.show_filters = !self.show_filters;
                self.save_ui_state();
            }
            if selection_properties::is_open(&ctx) {
                if ui.button("Dateien").clicked() { selection_properties::close(&ctx); }
                return;
            }
            for (visible, page, label) in [
                (current != Section::Files, Section::Files, "Dateien"),
                (!sides.places, Section::Places, "Orte"),
                (!sides.summary && (self.show_summary || ctx.screen_rect().width() < 800.0),
                    Section::Summary, "Zusammenfassung"),
                (results, Section::Results, "Ergebnisse"),
            ] {
                if visible {
                    let r = ui.selectable_label(current == page, label);
                    if r.clicked() {
                        if page == Section::Results { self.text_tools.panel.visible = true; }
                        workspace_budget::choose(&r, page);
                    }
                }
            }
        });
    }
}
