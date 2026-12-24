use crate::app::theme;
use super::prelude::*;
use super::*;

use crate::app::frame_layout::workspace_budget::{Layout, Plan};

#[path = "tab_strip.rs"]
pub(in crate::app) mod tab_strip;

impl App {
    /// Render the central area: a single table, or two side-by-side panes in
    /// split mode. Each pane renders via `ui_table`; the non-focused pane's
    /// tab state is swapped into the working fields just for its render.
    pub(in crate::app) fn ui_central(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::central_panel(&ctx.style()).fill(theme::Palette::new(ctx.style().visuals.dark_mode).surface))
            .show(ctx, |ui| {
            if !self.split || self.tabs.len() < 2 {
                self.pane_rects.clear();
                self.current_render_tab = self.active_tab;
                self.ui_current_content(ui);
                return;
            }
            let n = self.tabs.len();
            self.focused_pane = self.focused_pane.min(1);
            // Keep pane indices valid and ensure the focused pane shows the
            // active tab.
            for p in self.panes.iter_mut() {
                if *p >= n {
                    *p = 0;
                }
            }
            if self.panes[0] != self.active_tab && self.panes[1] != self.active_tab {
                self.panes[self.focused_pane] = self.active_tab;
            }
            if self.panes[0] == self.panes[1] {
                // Keep the focused pane's tab; move the other to a free one.
                let other = 1 - self.focused_pane;
                self.panes[other] = (0..n)
                    .find(|&i| i != self.panes[self.focused_pane])
                    .unwrap_or(self.panes[self.focused_pane]);
            }
            let panes = self.panes;
            let mut focus_to: Option<usize> = None;
            // Set by either pane's header right-click → run after the loop to
            // avoid borrowing self while rendering.
            let mut sync_panes_req = false;
            let mut save_setup_req = false;

            let full = ui.available_rect_before_wrap()
                .intersect(ui.clip_rect()).intersect(ctx.screen_rect());
            let plan = Plan::measure(ctx, full.size(), true, self.appearance.row_height());
            let rects = plan.panes(full, self.focused_pane);
            let line = egui::Stroke::new(1.0, theme::palette(ui).border);
            match plan.layout {
                Layout::Columns => { ui.painter().vline(full.center().x, full.y_range(), line); }
                Layout::Stacked => { ui.painter().hline(full.x_range(), full.center().y, line); }
                _ => {}
            }
            self.pane_rects.clear();

            for (slot, &rect) in rects.iter().enumerate() {
                if !rect.is_positive() { continue; }
                let tab_idx = panes[slot];
                self.pane_rects.push((tab_idx, rect));
                let focused = tab_idx == self.active_tab;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(rect));
                    ui.push_id(("pane", tab_idx), |ui| {
                        ui.horizontal(|ui| {
                            let switching = plan.layout == Layout::Switch;
                            let width = if switching {
                                (ui.available_width() - ui.spacing().item_spacing.x) * 0.5
                            } else { ui.available_width() };
                            for (position, &index) in panes.iter().enumerate() {
                                if !switching && slot != position { continue; }
                                let marker = if index == self.active_tab { "●" } else { "○" };
                                let title = self.tab_title(index);
                                let resp = ui.add_sized([width.max(0.0), 22.0],
                                    egui::Button::new(format!("{marker} {title}"))
                                        .frame(false).truncate());
                                if resp.clicked() || (switching && position != slot &&
                                    self.drag_active && resp.contains_pointer()) {
                                    focus_to = Some(position);
                                    ctx.request_repaint();
                                }
                                // Both headers remain in their model slots while a drag
                                // hovers. Otherwise the newly inactive target oscillates.
                                if switching {
                                    if let Some((_, hit)) = self.pane_rects.last_mut() {
                                        hit.min.y = hit.min.y.max(resp.rect.bottom());
                                    }
                                }
                                // Right-click either pane header → sync the two open
                                // folders (the split-view sync the user asked for).
                                resp.context_menu(|ui| {
                                    if ui.button("⇄ Diese beiden Ordner synchronisieren").clicked() {
                                        sync_panes_req = true;
                                        ui.close_menu();
                                    }
                                    if ui.button("+ Als Sync-Setup speichern…").clicked() {
                                        save_setup_req = true;
                                        ui.close_menu();
                                    }
                                });
                            }
                        });
                        ui.separator();
                        if focused {
                            self.current_render_tab = tab_idx;
                            if self.root_path.is_empty() && !self.scan_running {
                                self.ui_landing(ui);
                            } else {
                                self.ui_pane_search(ui);
                                self.ui_table(ui);
                            }
                        } else {
                            self.swap_with_tab(tab_idx);
                            self.current_render_tab = tab_idx;
                            if self.root_path.is_empty() && !self.scan_running {
                                self.ui_landing(ui);
                            } else {
                                self.ui_pane_search(ui);
                                self.band_suppressed = true; // band belongs to the focused pane
                                self.ui_table(ui);
                                self.band_suppressed = false;
                            }
                            self.swap_with_tab(tab_idx);
                        }
                        // Click anywhere in this pane focuses it (both panes).
                        let pressed = ui.input(|i| i.pointer.any_pressed());
                        if pressed {
                            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                                if focus_to.is_none() && rect.contains(pos) && ui.rect_contains_pointer(rect) {
                                    focus_to = Some(slot);
                                }
                            }
                        }
                    });
                });
            }
            self.current_render_tab = self.active_tab;
            if let Some(slot) = focus_to {
                self.focused_pane = slot;
                self.switch_tab(panes[slot]);
                if plan.layout == Layout::Switch && !rects[slot].is_positive() {
                    self.pane_rects.clear();
                }
            }
            // Outline the focused pane so it's obvious which one a top-bar tab
            // selection (and keyboard actions) will apply to.
            let fr = if plan.layout == Layout::Switch { full } else { rects[self.focused_pane.min(1)] };
            ui.painter().rect_stroke(
                fr.shrink(1.0),
                4.0,
                egui::Stroke::new(2.0_f32, theme::accent(ui)),
            );
            if sync_panes_req {
                self.sync_split_panes();
            }
            if save_setup_req {
                self.begin_pane_sync_setup(panes[0], Some(panes[1]));
            }
        });
    }

    pub(in crate::app) fn new_tab(&mut self) {
        let cur = self.root_path.clone();
        // A fresh tab has no backend; if the current tab is remote, open the new
        // one at a LOCAL default instead of the (unreachable-without-backend)
        // remote path. The current tab's connection is parked with its TabState
        // by switch_tab and is unaffected.
        let cur_is_remote = self.remote.is_some();
        self.tabs.push(TabState::default());
        let idx = self.tabs.len() - 1;
        self.switch_tab(idx);
        let target = if cur.is_empty() || cur_is_remote {
            self.home.clone()
        } else {
            PathBuf::from(cur.replace('/', std::path::MAIN_SEPARATOR_STR))
        };
        self.navigate_local_navigated(target, false);
    }

    pub(in crate::app) fn close_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 || i >= self.tabs.len() {
            return;
        }
        if i == self.active_tab {
            let to = if i + 1 < self.tabs.len() {
                i + 1
            } else {
                i - 1
            };
            self.switch_tab(to);
        }
        let t = self.tabs.remove(i);
        // Closing the final partner ends a split; viewport projection never does.
        if self.tabs.len() < 2 { self.split = false; }
        if let Some(h) = t.scan_handle {
            h.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        if self.active_tab > i {
            self.active_tab -= 1;
        }
    }

    /// Compact per-pane name filter/search, shown at the top of each split pane
    /// so the two panes filter independently. Operates on the currently
    /// swapped-in tab's filter (each pane is rendered inside its own swap), and
    /// commits + recomputes immediately for that pane.
    pub(in crate::app) fn ui_pane_search(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Suche");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.text_draft)
                    .hint_text("Filtern (Name/Regex/Glob)…")
                    .desired_width((ui.available_width() - 100.0).max(60.0)),
            );
            if resp.changed() {
                self.filter.text = self.text_draft.clone();
                self.recompute_view();
            }
            // Cycle the match mode (substring → regex → glob) so each pane can
            // choose its own.
            let mode_label = match self.filter.text_mode {
                crate::types::TextMode::Substring => "abc",
                crate::types::TextMode::Regex => ".*",
                crate::types::TextMode::Glob => "*?",
            };
            if ui
                .small_button(mode_label)
                .on_hover_text("Modus: Text / Regex / Glob")
                .clicked()
            {
                self.filter.text_mode = match self.filter.text_mode {
                    crate::types::TextMode::Substring => crate::types::TextMode::Regex,
                    crate::types::TextMode::Regex => crate::types::TextMode::Glob,
                    crate::types::TextMode::Glob => crate::types::TextMode::Substring,
                };
                self.recompute_view();
            }
            if !self.text_draft.is_empty()
                && ui
                    .small_button("×")
                    .on_hover_text("Filter löschen")
                    .clicked()
            {
                self.text_draft.clear();
                self.filter.text.clear();
                self.recompute_view();
            }
        });
    }

    pub(in crate::app) fn tab_title(&self, i: usize) -> String {
        // Per-tab path + connection (active tab's live in the App fields).
        let (p, remote_label) = if i == self.active_tab {
            (
                &self.root_path,
                self.remote.as_ref().map(|r| r.label.as_str()),
            )
        } else {
            let t = &self.tabs[i];
            (
                &t.root_path,
                t.remote.as_ref().map(|r| r.label.as_str()),
            )
        };
        if p.is_empty() && remote_label.is_none() {
            return "Startseite".to_string();
        }
        let t = p.trim_end_matches('/');
        let base = t.rsplit('/').next().unwrap_or(t);
        let base = if base.is_empty() { "/" } else { base };

        // Remote/share tabs get a marker + the connection name, so they're
        // identifiable (the bare folder name isn't enough).
        let title = if let Some(label) = remote_label {
            // "sftp://user@host:port" -> "user@host:port"
            let host = label.split("://").nth(1).unwrap_or(label);
            format!("{host} · {base}")
        } else {
            base.to_string()
        };

        if title.chars().count() > 24 {
            let mut out: String = title.chars().take(23).collect();
            out.push('…');
            out
        } else {
            title
        }
    }
}
