//! Form/list layout. Measurement uses galleys, never a speculative pass
//! over real controls. All closures (including validation) run exactly once.
use eframe::egui;
use std::hash::Hash;

pub(in crate::app) fn label_height(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(ui, Some(egui::TextWrapMode::Wrap), ui.available_width(), egui::TextStyle::Body)
        .size().y
}

pub(in crate::app) fn actions_height(ui: &egui::Ui, labels: &[&str]) -> f32 {
    let pad = 2.0 * ui.spacing().button_padding;
    let width = ui.available_width();
    let spacing = ui.spacing().item_spacing;
    let mut row_height = 0.0_f32;
    let mut x = 0.0;
    let mut height = 0.0;
    for label in labels {
        let galley = egui::WidgetText::from(*label).into_galley(
            ui, Some(egui::TextWrapMode::Wrap), (width - pad.x).max(1.0), egui::TextStyle::Button,
        );
        let size = galley.size() + pad;
        if x > 0.0 && x + size.x > width {
            height += row_height + spacing.y;
            row_height = 0.0;
            x = 0.0;
        }
        row_height = row_height.max(size.y).max(ui.spacing().interact_size.y);
        x += size.x + spacing.x;
    }
    height + row_height
}

#[derive(Clone, Copy)]
pub(in crate::app) struct Regions {
    id: egui::Id,
    inline_header: bool,
    reserve: f32,
    emergency: bool,
}

impl Regions {
    fn plan(ui: &egui::Ui, id: egui::Id, header: f32, footer: f32) -> Self {
        let gap = ui.spacing().item_spacing.y;
        let height = ui.available_height();
        let reserve = if footer > 0.0 { footer + gap } else { 0.0 };
        let row = ui.spacing().interact_size.y;
        Self {
            id,
            inline_header: header > 0.0 && header + gap + row + reserve > height,
            reserve,
            emergency: reserve >= height,
        }
    }

    /// The caller draws the footer immediately after this call. The actual
    /// height left after the header includes wrapping and any dynamic rows.
    pub(in crate::app) fn body<H, B>(
        self,
        ui: &mut egui::Ui,
        header: impl FnOnce(&mut egui::Ui) -> H,
        contents: impl FnOnce(&mut egui::Ui, H) -> B,
    ) -> B {
        if self.emergency {
            let value = header(ui);
            return contents(ui, value);
        }
        let scroll = |ui: &mut egui::Ui| {
            egui::ScrollArea::both()
                .id_salt(self.id)
                .min_scrolled_width(0.0)
                .min_scrolled_height(0.0)
                .max_height((ui.available_height() - self.reserve).max(0.0))
                .auto_shrink([false, false])
        };
        if self.inline_header {
            scroll(ui).show(ui, |ui| {
                let value = header(ui);
                contents(ui, value)
            }).inner
        } else {
            let value = header(ui);
            scroll(ui).show(ui, |ui| contents(ui, value)).inner
        }
    }

    /// egui 0.29 can start dragging the window behind a click-only button
    /// on press, moving the button away before release. Catch that drag
    /// beneath the actions without adding a tab stop or taking their clicks.
    /// In emergency layout the enclosing scroll area still owns the drag.
    pub(in crate::app) fn actions(
        self,
        ui: &mut egui::Ui,
        salt: impl Hash,
        draw: impl FnOnce(&mut egui::Ui),
    ) {
        let sense = egui::Sense { drag: !self.emergency, ..egui::Sense::hover() };
        ui.scope_builder(egui::UiBuilder::new().id_salt(salt).sense(sense), draw);
    }
}

pub(in crate::app) fn show<R>(
    ui: &mut egui::Ui,
    salt: impl Hash,
    header_height: f32,
    footer_height: f32,
    render: impl FnOnce(&mut egui::Ui, Regions) -> R,
) -> R {
    let regions = Regions::plan(ui, egui::Id::new(salt), header_height, footer_height);
    if !regions.emergency {
        return render(ui, regions);
    }
    egui::ScrollArea::both()
        .id_salt(regions.id.with("emergency"))
        .min_scrolled_height(0.0)
        .min_scrolled_width(0.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let result = render(ui, regions);
            let focused = ui.memory(|m| m.focused());
            if let Some(response) = focused.and_then(|id| ui.ctx().read_response(id)) {
                if response.layer_id == ui.layer_id() && response.gained_focus() {
                    response.scroll_to_me(None);
                }
            }
            result
        })
        .inner
}

/// Auto-generated widget IDs can follow a position when a list changes.
/// Bind a pointer click to the semantic target presented at press time.
/// Keyboard activation has no pointer-down phase and retains egui focus.
pub(in crate::app) fn clicked_for<T>(response: &egui::Response, scope: T) -> bool
where
    T: Clone + PartialEq + Send + Sync + 'static,
{
    let ctx = &response.ctx;
    let id = response.id.with("pressed_target");
    let (pressed, released) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_released()));
    if pressed && response.is_pointer_button_down_on() {
        ctx.data_mut(|d| d.insert_temp(id, Some(scope.clone())));
    }
    if released {
        let start = ctx.data_mut(|d| d.remove_temp::<Option<T>>(id)).flatten();
        response.clicked() && response.contains_pointer() && start.as_ref() == Some(&scope)
    } else {
        response.clicked()
    }
}
