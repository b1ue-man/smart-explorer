//! The same command ID is measured and drawn, whether inline or in ».
use eframe::egui;
pub(in crate::app) const SHARE: &str = "Share öffnen …";
pub(in crate::app) const SPLIT: &str = "Zwei Bereiche   F6";
pub(in crate::app) const SPLIT_HINT: &str = "S · Zwei Bereiche";
pub(in crate::app) const FIND: &str = "In Dateien suchen…   Strg+Umschalt+F";
pub(in crate::app) const REPLACE: &str = "In Dateien ersetzen…   Strg+Umschalt+H";
pub(in crate::app) const REPLACE_HELP: (&str, &str) = ("Strg+Umschalt+H", "In Dateien ersetzen");
pub(in crate::app) const BACKGROUND: [&str; 5] = [
    "Einfügen", "Neuer Ordner (Strg+Umschalt+N)", "Alles auswählen (Strg+A)",
    "Aktualisieren (F5)", "In Dateien suchen… (Strg+Umschalt+F)",
];

pub(in crate::app) fn split_action(split: bool) -> &'static str {
    if split { "Zwei Bereiche ausschalten" } else { "Zwei Bereiche einschalten" }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::app) enum Command {
    Recursive, New, Connect, Sync, Settings, Share, View,
}

pub(in crate::app) const ORDER: [Command; 7] = [
    Command::Recursive, Command::New, Command::Connect, Command::Sync,
    Command::Settings, Command::View, Command::Share,
];

impl Command {
    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Self::Recursive => "Rekursiv",
            Self::New => "Neu",
            Self::Connect => "Verbindung",
            Self::Sync => "Sync",
            Self::Settings => "Einstellungen",
            Self::Share => SHARE,
            Self::View => "Ansicht",
        }
    }
}

pub(in crate::app) fn width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let label = ui.fonts(|f| f.layout_no_wrap(text.into(), font, egui::Color32::WHITE).size().x);
    (label + 2.0 * ui.spacing().button_padding.x).ceil() + ui.spacing().item_spacing.x
}

pub(in crate::app) struct Bar {
    pub separate: bool,
    pub direct: usize,
    pub remaining: f32,
}

impl Bar {
    pub(in crate::app) fn measure(ui: &egui::Ui) -> Self {
        const MIN_PATH: f32 = 160.0;
        const PREFERRED_PATH: f32 = 220.0;
        let icons = 7.0 * (22.0 + ui.spacing().item_spacing.x);
        let budget = ui.available_width() - icons - 8.0;
        let widths = ORDER.map(|cmd| width(ui, cmd.label()));
        let overflow = width(ui, "»") + 4.0;
        // Keep the view menu beside navigation. Share can move to » on its
        // own rather than forcing the whole command bar onto a second row.
        let primary = widths[..ORDER.len() - 1].iter().sum::<f32>();
        let separate = ui.ctx().screen_rect().width() < 800.0
            || budget - overflow - primary < MIN_PATH;
        let path = (budget - overflow - primary).clamp(MIN_PATH, PREFERRED_PATH);
        let mut free = if separate { ui.available_width() } else { budget } - overflow;
        let mut direct = 0;
        for w in widths {
            if w > free || (!separate && free - w < path) { break; }
            free -= w;
            direct += 1;
        }
        let remaining = if separate { budget } else { free };
        Self { separate, direct, remaining: remaining.max(1.0) }
    }
}

pub(in crate::app) fn accessible(response: &egui::Response, label: String) {
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), label.clone())
    });
}
