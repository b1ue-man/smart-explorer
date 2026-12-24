//! Model position, not visibility, decides the meaning of a digit.
use crate::app::{theme, AccelAct, App};
use eframe::egui;

pub(in crate::app) fn direct(digit_index: usize, count: usize) -> Option<usize> {
    match digit_index {
        8 => count.checked_sub(1),
        n if n < 8 && n < count => Some(n),
        _ => None,
    }
}

pub(in crate::app) fn tips(index: usize, count: usize) -> String {
    let n = index + 1;
    let mut hints = Vec::new();
    if index < 8 {
        hints.push(format!("Alt+{n} — Tab {n}"));
    }
    if n == count {
        hints.push("Alt+9 — letzter Tab".to_owned());
    }
    if n == 9 {
        hints.push("Alt, dann 9 — Tab 9".to_owned());
    }
    hints.join("\n")
}

impl App {
    pub(in crate::app) fn ui_tabbar(&mut self, ui: &mut egui::Ui) {
        enum Action { Switch(usize), Close(usize), New }
        let mut action = None;
        let mut rects = Vec::new();
        let key = ui.id().with("last_active");
        let active = (self.active_tab, self.tab_id);
        let changed = ui.data_mut(|d| {
            let previous = d.get_temp::<(usize, u64)>(key);
            d.insert_temp(key, active);
            previous != Some(active)
        });
        let count = self.tabs.len();
        ui.horizontal(|ui| {
            let width = (ui.available_width() - ui.spacing().item_spacing.x - 26.0).max(0.0);
            egui::ScrollArea::horizontal().id_salt("tabbar_scroll")
                .max_width(width).min_scrolled_width(0.0).auto_shrink([false, true])
                .show(ui, |ui| {
                    let clip = ui.clip_rect().intersect(ui.ctx().screen_rect());
                    ui.horizontal(|ui| {
                        for i in 0..count {
                            let selected = i == self.active_tab;
                            let title = self.tab_title(i);
                            let label = if i < 9 { format!("{}·{title}", i + 1) } else { title };
                            let mut resp = ui.selectable_label(selected, label);
                            let hints = tips(i, count);
                            if !hints.is_empty() { resp = resp.on_hover_text(hints); }
                            let visible = resp.rect.intersect(clip);
                            if visible.is_positive() { rects.push((i, visible)); }
                            if (changed && selected) || resp.gained_focus() {
                                resp.scroll_to_me(None);
                            }
                            if self.drag_active && i != self.drag_source_tab && resp.contains_pointer() {
                                ui.painter().rect_stroke(visible, 2.0,
                                    egui::Stroke::new(2.0, theme::accent(ui)));
                            }
                            if resp.clicked() && !selected { action = Some(Action::Switch(i)); }
                            if resp.middle_clicked() { action = Some(Action::Close(i)); }
                            if selected && count > 1 {
                                let close = ui.small_button("×").on_hover_text("Tab schließen (Strg+W)");
                                if close.gained_focus() { close.scroll_to_me(None); }
                                if close.clicked() { action = Some(Action::Close(i)); }
                            }
                        }
                    });
                });
            let r = ui.add_sized([26.0, 22.0], egui::Button::new("+"))
                .on_hover_text("Neuer Tab (Strg+T)");
            self.accel_push('T', r.rect, AccelAct::NewTab);
            if r.clicked() { action = Some(Action::New); }
        });
        self.tab_header_rects = rects;
        match action {
            Some(Action::Switch(i)) => self.switch_tab(i),
            Some(Action::Close(i)) => {
                self.close_tab(i);
                self.tab_header_rects.clear();
            }
            Some(Action::New) => self.new_tab(),
            None => {}
        }
    }
}
