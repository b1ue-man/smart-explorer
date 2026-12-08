//! Project Sync: why a pair is frozen (`FrozenPair`) and how a caller
//! recognizes it in an `io::Error` (plan `docs/plaene/2026-12-08-project-sync`, C4).
//!
//! A writing taker of the pair lock (`PairLock::acquire`) refuses while a
//! freeze mark of the pair exists and returns `io::Error::other(FrozenPair)`.
//! A share host refuses a write of a frozen project folder with the same type;
//! across the wire only its text travels (`FrozenPair::from_text`).
use std::fmt;
use std::io;

/// Every message of a frozen pair starts with this word, also a text that
/// arrived over the wire, so a run can recognize a write error that only
/// survived as text in its error list.
pub(crate) const FROZEN_PREFIX: &str = "Eingefroren";

/// A pair whose project folder is frozen by a running `start` of a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrozenPair {
    /// Project name.
    pub project: String,
    /// Name of the device whose work froze the pair.
    pub device: String,
    /// The goal given with `start`.
    pub goal: String,
    /// A complete message that replaces the composed one (a refusal that
    /// arrived over the wire carries only its text).
    text: Option<String>,
}

impl FrozenPair {
    pub fn new(
        project: impl Into<String>,
        device: impl Into<String>,
        goal: impl Into<String>,
    ) -> Self {
        Self {
            project: project.into(),
            device: device.into(),
            goal: goal.into(),
            text: None,
        }
    }

    /// A refusal known only by its text. A text without the leading
    /// „Eingefroren“ gets it, so every frozen message is recognizable.
    pub fn from_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let text = if text.starts_with(FROZEN_PREFIX) {
            text
        } else {
            format!("{FROZEN_PREFIX}: {text}")
        };
        Self {
            project: String::new(),
            device: String::new(),
            goal: String::new(),
            text: Some(text),
        }
    }

    /// The finished text, if this refusal carries one instead of fields.
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
}

impl fmt::Display for FrozenPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(text) = &self.text {
            return f.write_str(text);
        }
        write!(
            f,
            "{FROZEN_PREFIX}: Projekt {}, Gerät {} arbeitet (Ziel {}) – nach `submit` wieder möglich",
            self.project, self.device, self.goal
        )
    }
}

impl std::error::Error for FrozenPair {}

/// The `FrozenPair` inside `error`, if the error is a freeze refusal (of any
/// `ErrorKind`: the pair lock uses `Other`, a share client `PermissionDenied`).
pub fn frozen_pair(error: &io::Error) -> Option<&FrozenPair> {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<FrozenPair>())
}

/// The frozen message inside an error text recorded by a run (`errors`
/// list): the text itself when it starts with „Eingefroren“, or the part
/// after a `": "` context prefix that does. `None` for any other text.
pub(crate) fn frozen_text(message: &str) -> Option<&str> {
    if message.starts_with(FROZEN_PREFIX) {
        return Some(message);
    }
    let marker = format!(": {FROZEN_PREFIX}");
    message.find(&marker).map(|index| &message[index + 2..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_sync_task_frozen_pair_text_and_recognition() {
        let frozen = FrozenPair::new("Alpha", "Laptop", "Login reparieren");
        assert_eq!(
            frozen.to_string(),
            "Eingefroren: Projekt Alpha, Gerät Laptop arbeitet (Ziel Login reparieren) – nach `submit` wieder möglich"
        );
        let error = io::Error::other(frozen.clone());
        assert_eq!(error.kind(), io::ErrorKind::Other);
        assert_eq!(frozen_pair(&error), Some(&frozen));
        assert!(frozen_pair(&io::Error::other("anders")).is_none());
        let denied = io::Error::new(
            io::ErrorKind::PermissionDenied,
            FrozenPair::from_text("Projekt Alpha ist gesperrt"),
        );
        let wire = frozen_pair(&denied).expect("wire refusal");
        assert_eq!(wire.text(), Some("Eingefroren: Projekt Alpha ist gesperrt"));
        assert_eq!(
            denied.to_string(),
            "Eingefroren: Projekt Alpha ist gesperrt"
        );
        assert_eq!(
            frozen_text(&error.to_string()),
            Some(frozen.to_string().as_str())
        );
        assert_eq!(frozen_text("Stufe: Eingefroren: X"), Some("Eingefroren: X"));
        assert_eq!(frozen_text("kein Zugriff"), None);
    }
}
