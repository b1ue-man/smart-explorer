//! One decision per pass, after the native clipboard channel was drained.
use crate::app::{accel_key, view_selection::selection_properties, App};
use crate::app::frame_layout::workspace_budget;
use eframe::egui::{self, Key, Modifiers};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app) enum Owner {
    Security, Popup, Child, Help, Settings, Tool, Section, Explorer,
}

#[derive(Default)]
pub(in crate::app) struct Surfaces {
    pub security: bool,
    pub popup: bool,
    pub child: bool,
    pub sender: bool,
    pub help: bool,
    pub settings: bool,
    pub tool: bool,
    pub section: bool,
}

impl Surfaces {
    pub fn owner(&self) -> Owner {
        if self.security { Owner::Security }
        else if self.popup { Owner::Popup }
        else if self.sender || self.child { Owner::Child }
        else if self.help { Owner::Help }
        else if self.settings { Owner::Settings }
        else if self.tool { Owner::Tool }
        else if self.section { Owner::Section }
        else { Owner::Explorer }
    }
}

fn popup(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| {
        memory.any_popup_open() || memory.areas().visible_layer_ids().iter().any(|layer| {
            layer.order == egui::Order::Foreground && layer.id != egui::Id::new("omni_popup")
        })
    })
}

fn security(ctx: &egui::Context) -> bool {
    ctx.memory(|memory| memory.areas().visible_layer_ids().iter().any(|layer|
        layer.id == egui::Id::new("SSH-Hostschlüssel prüfen")
            || layer.id == egui::Id::new("share_rights_window")
    ))
}

impl App {
    pub(super) fn child_owns_input(&self) -> bool {
        self.show_analytics
            || self.copy_open
            || self.show_disclaimer
            || self.show_errors_dialog
            || self.show_connect
            || self.show_bisync_conflicts
            || self.show_preview
            || self.show_sync_jobs
            || self.show_daemon_log
            || self.show_share
            || self.job_editor.is_some()
            || self.merge.is_some()
            || self.remote_ctx.is_some()
            || self.picker.is_some()
            || self.rename_open.is_some()
            || (self.show_update_dialog && self.update_ready.is_some())
            || self.unsigned_update_prompt.is_some()
            || self.quickshare.send_dialog.open
    }

    pub(super) fn explorer_input(&mut self, ctx: &egui::Context) -> bool {
        let section = selection_properties::is_open(ctx) || workspace_budget::temporary(ctx);
        // Escape can surrender a TextEdit at begin-pass. A still-visible
        // omnibox must not then clear the underlying file selection.
        let omni_escape = ctx.input(|i| i.key_pressed(Key::Escape)) && ctx.memory(|m|
            m.areas().visible_layer_ids().iter().any(|layer| layer.id == egui::Id::new("omni_popup"))
        );
        let owner = Surfaces {
            security: self.show_disclaimer || security(ctx),
            popup: popup(ctx) || omni_escape,
            sender: self.quickshare.send_dialog.open,
            child: self.child_owns_input() || (self.text_tools.owns_keyboard() && self.text_tools.owner == crate::app::text_tools::KeyOwner::Explorer),
            help: self.show_help,
            settings: self.settings.open,
            tool: self.text_tools.owns_keyboard(),
            section,
        }.owner();
        if owner == Owner::Explorer {
            return true;
        }

        // Popup and child Escape belong to their widgets during layout. Do
        // not cancel a dialog just because it has no own Escape binding.
        self.accel_mode = false;
        self.alt_prev = ctx.input(|i| i.modifiers.alt);
        self.alt_dirty = true;
        self.filter_enter = false;
        self.omni_activate = None;
        let escape = || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        match owner {
            Owner::Help if escape() || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) => {
                self.show_help = false;
            }
            Owner::Settings if escape() => {
                self.settings.open = false;
                restore_focus(ctx, "settings");
            }
            Owner::Section if escape() => {
                if selection_properties::is_open(ctx) {
                    selection_properties::close(ctx);
                } else {
                    workspace_budget::files(ctx);
                }
            }
            _ => {}
        }
        false
    }

    /// Keep processing view jobs, without handing an unrelated dialog's
    /// keystrokes to the text tools' global F4 or the results' Delete path.
    pub(in crate::app) fn ui_owned_text_windows(&mut self, ctx: &egui::Context) {
        let blocked = self.child_owns_input() || self.settings.open || self.show_help || security(ctx);
        if !blocked && popup(ctx) {
            // The popup needs its own Escape during egui layout, but not a
            // concurrent result-list operation or the global hit shortcut.
            let previous = self.text_tools.owner;
            self.text_tools.owner = crate::app::text_tools::KeyOwner::Explorer;
            ctx.input_mut(|input| input.events.retain(|e| !matches!(e,
                egui::Event::Key { key: Key::F4, .. })));
            self.ui_text_tools_windows(ctx);
            if self.text_tools.owner == crate::app::text_tools::KeyOwner::Explorer
                && !(previous == crate::app::text_tools::KeyOwner::Results && self.text_tools.panel.rect.is_none()) {
                self.text_tools.owner = previous;
            }
            return;
        }
        if !blocked {
            self.ui_text_tools_windows(ctx);
            return;
        }
        let events = ctx.input_mut(|input| {
            let all = std::mem::take(&mut input.events);
            input.events.extend(all.iter().filter(|e| !matches!(e,
                egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy
                    | egui::Event::Cut | egui::Event::Paste(_)
            )).cloned());
            all
        });
        self.ui_text_tools_windows(ctx);
        ctx.input_mut(|input| input.events = events);
    }

    pub(super) fn track_accelerators(&mut self, ctx: &egui::Context) {
        let (alt, pressed, click) = ctx.input(|i| (
            i.modifiers.alt,
            i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. })),
            i.pointer.any_pressed(),
        ));
        if click {
            self.search_nav_from_filter = false;
            self.accel_mode = false;
        }
        if alt && !self.alt_prev {
            self.alt_dirty = false;
        }
        if alt && (pressed || click) {
            self.alt_dirty = true;
        }
        if !alt && self.alt_prev && !self.alt_dirty && !click {
            self.accel_mode = !self.accel_mode;
        }
        self.alt_prev = alt;
    }

    pub(super) fn handle_accelerator(&mut self, ctx: &egui::Context) -> bool {
        let targets = self.accel_all();
        let hit = ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                return Some(None);
            }
            for (c, _, action) in targets {
                if let Some(key) = accel_key(c) {
                    if i.consume_key(Modifiers::NONE, key) {
                        i.events.retain(|e| !matches!(e, egui::Event::Text(s) if s.eq_ignore_ascii_case(&c.to_string())));
                        return Some(Some(action));
                    }
                }
            }
            None
        });
        if let Some(action) = hit {
            self.accel_mode = false;
            if let Some(action) = action {
                self.exec_accel(action);
            }
            return true;
        }
        false
    }
}

pub(in crate::app) fn remember_focus(response: &egui::Response, scope: &'static str) {
    response.ctx.data_mut(|d| d.insert_temp(egui::Id::new(("return_focus", scope)), Some(response.id)));
}

pub(in crate::app) fn restore_focus(ctx: &egui::Context, scope: &'static str) {
    let id = ctx.data_mut(|d| d.remove_temp::<Option<egui::Id>>(egui::Id::new(("return_focus", scope)))).flatten();
    if let Some(id) = id.filter(|id| ctx.read_response(*id).is_some()) {
        ctx.memory_mut(|m| m.request_focus(id));
    }
}
