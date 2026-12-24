//! Dropdown identities are opaque: never derive an endpoint from painted text.
//! Rebind on every revision, including the pass between Enter and dispatch.
use crate::app::{App, OmniAction, OmniCmd, OmniItem};
use eframe::egui;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Target {
    Command(OmniCmd),
    Place(String),
    Connection { account: String, target: String },
}

#[derive(Clone, Default)]
pub(in crate::app) struct Selection {
    draft: String,
    tab: u64,
    rows: Vec<Target>,
    revision: u64,
    selected: Option<Target>,
    removed: bool,
    visible: bool,
    follow: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum Enter {
    Activate(usize),
    Reveal,
    Unmarked,
}

fn key(ctx: &egui::Context) -> egui::Id {
    crate::app::frame_layout::workspace_budget::key(ctx).with("omni.selection")
}

impl Selection {
    pub(in crate::app) fn load(ctx: &egui::Context, app: &App, items: &[OmniItem], edited: bool) -> Self {
        let id = key(ctx);
        let mut state = ctx.data_mut(|d| d.remove_temp::<Self>(id)).unwrap_or_default();
        if edited || state.draft != app.text_draft || state.tab != app.tab_id {
            state = Self { draft: app.text_draft.clone(), tab: app.tab_id, ..Self::default() };
        }
        let rows = items.iter().map(|item| match &item.action {
            OmniAction::Cmd(cmd) => Target::Command(*cmd),
            OmniAction::Go(place) => Target::Place(place.clone()),
            OmniAction::Connect(i) => {
                // Slots refer to this immutable App snapshot only.
                let saved = &app.saved_connections[*i];
                Target::Connection { account: saved.account(), target: saved.to_target() }
            }
        }).collect();
        state.refresh(rows);
        state
    }

    pub(in crate::app) fn store(self, ctx: &egui::Context) {
        let id = key(ctx);
        ctx.data_mut(|d| d.insert_temp(id, self));
    }

    pub(in crate::app) fn refresh(&mut self, rows: Vec<Target>) {
        if self.rows == rows { return; }
        let previous = self.index();
        self.rows = rows;
        self.revision = self.revision.wrapping_add(1);
        let current = self.index();
        if previous != current {
            self.visible = false;
            self.follow = current.is_some();
        }
        if self.selected.is_some() && current.is_none() {
            self.selected = None;
            // Do not turn disappearance into an implicit command/dial.
            self.removed = true;
        }
    }

    pub(in crate::app) fn index(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row == selected)
    }

    pub(in crate::app) fn arrow(&mut self, down: bool) {
        if self.rows.is_empty() { return; }
        let next = match (down, self.index()) {
            (true, Some(i)) => Some((i + 1).min(self.rows.len() - 1)),
            (true, None) => Some(0),
            (false, Some(i)) => i.checked_sub(1),
            (false, None) => return,
        };
        self.selected = next.map(|i| self.rows[i].clone());
        self.follow = true;
        self.visible = false;
        self.removed = false;
    }

    pub(in crate::app) fn enter(&mut self) -> Enter {
        match self.index() {
            Some(i) if self.visible => Enter::Activate(i),
            Some(_) => {
                self.follow = true;
                Enter::Reveal
            }
            None if self.removed => Enter::Reveal,
            None => Enter::Unmarked,
        }
    }

    pub(in crate::app) fn row(&mut self, response: &egui::Response, index: usize, clip: egui::Rect) -> bool {
        let selected = self.selected.as_ref() == self.rows.get(index);
        if selected {
            self.visible = clip.contains_rect(response.rect);
            if std::mem::take(&mut self.follow) {
                response.scroll_to_me(Some(egui::Align::Center));
            }
        }
        if crate::app::dialog_geometry::dialog_regions::clicked_for(
            response, (self.revision, self.rows[index].clone()),
        ) {
            self.selected = Some(self.rows[index].clone());
            self.removed = false;
            self.visible = clip.contains_rect(response.rect);
            return true;
        }
        false
    }
}
