//! One shared catalog presentation. Filter by name and App-ID, but keep
//! textures, clones and icon requests bounded by the current page.
use super::{Icon, State, CLARIFYING};
use crate::app::dialog_geometry::dialog_regions;
use crate::apps::CatalogApp;
use eframe::egui;

const PAGE: usize = 12;
const START: &str = "Starten";

pub(super) struct Page {
    scope: egui::Id,
    apps: Vec<CatalogApp>,
    pub(super) changed: bool,
}

fn page_label(page: usize, pages: usize, count: usize) -> String {
    format!("Seite {page} von {pages} · {count} Programme")
}

pub(super) fn header_height(ui: &egui::Ui, state: &State) -> f32 {
    // Budget the unfiltered count before the edit for this pass.
    let count = state.catalog.as_ref().map_or(0, |catalog| catalog.apps.len());
    let last = count.div_ceil(PAGE).max(1);
    let widest = page_label(last, last, count);
    ui.spacing().interact_size.y
        + ui.spacing().item_spacing.y
        + dialog_regions::actions_height(ui, &["Zurück", &widest, "Weiter"])
}

pub(super) fn header(ui: &mut egui::Ui, state: &mut State, search_id: egui::Id) -> Page {
    let source = state.catalog.as_ref().map(|catalog| catalog.apps.as_slice());
    let (apps, changed) = select_page(
        ui,
        search_id,
        &mut state.search,
        &mut state.page,
        source,
        |app, needle| {
            app.name.to_lowercase().contains(needle)
                || app.app_id.as_str().to_lowercase().contains(needle)
        },
    );
    Page {
        scope: search_id,
        apps,
        changed,
    }
}

pub(super) fn select_page<T: Clone>(
    ui: &mut egui::Ui,
    search_id: egui::Id,
    search: &mut String,
    page: &mut usize,
    source: Option<&[T]>,
    matches: impl Fn(&T, &str) -> bool,
) -> (Vec<T>, bool) {
    let previous = *page;
    let changed = ui
        .add(
            egui::TextEdit::singleline(search)
                .id(search_id)
                .hint_text("Programme suchen")
                .desired_width(ui.available_width()),
        )
        .changed();
    if changed {
        *page = 0;
    }
    let needle = search.to_lowercase();
    let apps: Vec<_> = source
        .unwrap_or_default()
        .iter()
        .filter(|app| needle.is_empty() || matches(app, &needle))
        .collect();
    let pages = apps.len().div_ceil(PAGE).max(1);
    *page = (*page).min(pages - 1);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(*page > 0, egui::Button::new("Zurück"))
            .clicked()
        {
            *page -= 1;
        }
        let label = if source.is_some() {
            page_label(*page + 1, pages, apps.len())
        } else {
            "Seite –".to_owned()
        };
        ui.label(label);
        if ui
            .add_enabled(*page + 1 < pages, egui::Button::new("Weiter"))
            .clicked()
        {
            *page += 1;
        }
    });
    let visible = apps
        .into_iter()
        .skip(*page * PAGE)
        .take(PAGE)
        .cloned()
        .collect();
    (visible, changed || previous != *page)
}

pub(super) fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    page: Page,
    open_receipt: bool,
    launch: &mut Option<CatalogApp>,
) -> Option<(String, Vec<CatalogApp>)> {
    let catalog = state.catalog.as_ref()?;
    ui.separator();
    ui.label(format!(
        "Benutzer: {} · Sitzung: {}",
        catalog.session.user_id, catalog.session.session_id
    ));
    for limit in &catalog.limits {
        ui.small(limit);
    }
    if !catalog.session.interactive || !catalog.session.unlocked {
        ui.label("Die Hostsitzung ist nicht interaktiv oder gesperrt; ein Start wartet, bis sie entsperrt ist.");
    }
    let visible = page.apps;
    state.icons.retain(|app, _| visible.iter().any(|v| v.app_id == *app));
    if open_receipt {
        ui.label(CLARIFYING);
    }
    let scope = page.scope.with(&catalog.revision);
    for app in &visible {
        let enabled = !state.busy && !open_receipt && launch.is_none() && app.can_launch;
        let id = scope.with(app.app_id.as_str());
        if card(
            ui,
            id,
            &app.name,
            app.app_id.as_str(),
            state.icons.get(&app.app_id),
            app.unavailable_reason.as_deref(),
            enabled,
        )
        .requested()
        {
            *launch = Some(app.clone());
        }
    }
    if visible.is_empty() {
        ui.label("Keine für diese Beziehung sichtbaren Programme passen zur Suche.");
    }
    Some((catalog.revision.clone(), visible))
}

fn icon(ui: &mut egui::Ui, icon: Option<&Icon>) {
    match icon {
        Some(Icon::Ready(texture)) => {
            ui.image((texture.id(), egui::vec2(32.0, 32.0)));
        }
        Some(Icon::Loading) => {
            ui.spinner();
        }
        Some(Icon::Unavailable(reason)) => {
            ui.label("◇").on_hover_text(format!("Appsymbol nicht verfügbar: {reason}"));
        }
        None => {
            ui.label("◇").on_hover_text("Kein bestätigtes Appsymbol im Katalog.");
        }
    }
}

pub(super) struct Card {
    scope: egui::Id,
    pub(super) start: egui::Response,
    pub(super) details: egui::Response,
}

impl Card {
    pub(super) fn requested(&self) -> bool {
        for response in [&self.start, &self.details] {
            if response.gained_focus() {
                response.scroll_to_me(None);
            }
        }
        dialog_regions::clicked_for(&self.start, self.scope)
    }
}

pub(super) fn card(
    ui: &mut egui::Ui,
    id: egui::Id,
    name: &str,
    app_id: &str,
    image: Option<&Icon>,
    reason: Option<&str>,
    enabled: bool,
) -> Card {
    ui.push_id(id, |ui| {
        ui.group(|ui| {
            let start = ui.horizontal(|ui| {
                icon(ui, image);
                let action = egui::WidgetText::from(START)
                    .into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button)
                    .size()
                    .x
                    + 2.0 * ui.spacing().button_padding.x;
                let width = ui.available_width() - ui.spacing().item_spacing.x - action;
                let title = |ui: &mut egui::Ui| ui.add(egui::Label::new(name).wrap());
                let start = |ui: &mut egui::Ui| ui.add_enabled(enabled, egui::Button::new(START));
                if width < 6.0 * ui.text_style_height(&egui::TextStyle::Body) {
                    ui.vertical(|ui| {
                        title(ui);
                        start(ui)
                    }).inner
                } else {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width.floor(), 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        title,
                    );
                    start(ui)
                }
            }).inner;
            if let Some(reason) = reason {
                ui.small(format!("Start nicht verfügbar: {reason}"));
            }
            let details = ui.collapsing("App-ID", |ui| ui.add(egui::Label::new(app_id).wrap()));
            Card { scope: id, start, details: details.header_response }
        }).inner
    }).inner
}
