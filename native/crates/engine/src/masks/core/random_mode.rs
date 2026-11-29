//! The random placeholder setting of an entry and of the store (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp D10).
use serde::{Deserialize, Serialize};

use super::model::EntryId;

/// Whether an entry's hits get random placeholders (plan
/// docs/plaene/2026-11-29-namen-sperre-mcp D10): `On`, `Off` or `Default`
/// (as the store's general setting says, which is on unless the user turned
/// it off).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RandomMode {
    On,
    Off,
    #[default]
    Default,
}

impl RandomMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
            Self::Default => "default",
        }
    }

    /// `on`/`an`, `off`/`aus`, `default`/`allgemein`/`wie allgemein`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "on" | "an" | "ein" | "true" => Some(Self::On),
            "off" | "aus" | "false" => Some(Self::Off),
            "default" | "allgemein" | "wie allgemein" | "general" => Some(Self::Default),
            _ => None,
        }
    }

    /// The stored form: `None` follows the general setting.
    pub(crate) fn stored(self) -> Option<bool> {
        match self {
            Self::On => Some(true),
            Self::Off => Some(false),
            Self::Default => None,
        }
    }

    pub(crate) fn from_stored(stored: Option<bool>) -> Self {
        match stored {
            Some(true) => Self::On,
            Some(false) => Self::Off,
            None => Self::Default,
        }
    }

    /// Whether random placeholders apply under the general setting `general`.
    pub fn effective(self, general: bool) -> bool {
        self.stored().unwrap_or(general)
    }
}

/// The random setting of one entry in a list summary (D10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct EntryRandom {
    pub entry: EntryId,
    pub setting: RandomMode,
    /// What applies now (the setting, or the general one for `default`).
    pub random: bool,
}
