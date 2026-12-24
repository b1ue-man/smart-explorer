//! Why a replacement left a file, folder or name unchanged (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part C; names: plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2): the reason with a stable key
//! for machine output and its German text for the user. Plain data without
//! serde: this source is part of the se-agent as well.

/// Why a file was left unchanged, or a file or folder kept its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaceSkip {
    /// Contains NUL bytes (no text file).
    Binary,
    /// The file is write-protected.
    ReadOnly,
    /// The memory for the file could not be reserved.
    TooLarge,
    /// Could not be opened, read or decoded; the text names the cause.
    Unreadable(String),
    /// A folder the search could not list; the text names the cause.
    UnlistableFolder(String),
    /// The file changed since the search, or while it was replaced.
    Changed,
    /// An ANSI file and a replacement whose own text has characters
    /// Windows-1252 lacks (Notepad++ refuses it there as well).
    NotAnsi,
    /// Not a regular file (folder, link, special file) or not present.
    NotRegular,
    /// The encrypted copy of the original could not be kept; the file stays
    /// unchanged.
    BackupFailed(String),
    /// The new content could not be published; the file stays unchanged.
    WriteFailed(String),
    /// The volume of the replace journal lacks the room for the encrypted
    /// copy of the original (bytes it needs, bytes free, bytes kept free for
    /// the system); the file stays unchanged.
    JournalFull {
        needed: u64,
        available: u64,
        reserve: u64,
    },
    /// The new name cannot be a name on the target; the text names why
    /// (empty, `.`/`..`, a separator, NUL, a Windows rule, too long).
    NameInvalid(String),
    /// An entry with the new name exists already; nothing is overwritten.
    NameExists,
    /// Two entries of the same folder would get the same name.
    NameCollision,
    /// The backend cannot rename without overwriting.
    RenameUnsupported,
    /// The rename failed; the text names the cause.
    RenameFailed(String),
    /// Reading back after writing or renaming did not show the change: the
    /// content read differs from the content written, or the folder does
    /// not list the new name (or still lists the old one). The change stays
    /// in the journal.
    VerifyFailed,
}

impl ReplaceSkip {
    /// A stable key for machine output.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::ReadOnly => "read_only",
            Self::TooLarge => "too_large",
            Self::Unreadable(_) => "unreadable",
            Self::UnlistableFolder(_) => "unlistable_folder",
            Self::Changed => "changed",
            Self::NotAnsi => "not_ansi",
            Self::NotRegular => "not_regular",
            Self::BackupFailed(_) => "backup_failed",
            Self::WriteFailed(_) => "write_failed",
            Self::JournalFull { .. } => "journal_full",
            Self::NameInvalid(_) => "name_invalid",
            Self::NameExists => "name_exists",
            Self::NameCollision => "name_collision",
            Self::RenameUnsupported => "rename_unsupported",
            Self::RenameFailed(_) => "rename_failed",
            Self::VerifyFailed => "verify_failed",
        }
    }

    /// A size as the reasons and the surfaces' journal history write it:
    /// `512 B`, `3,5 KiB`, `1,2 GiB`.
    pub fn size_text(bytes: u64) -> String {
        byte_text(bytes)
    }

    /// The reason in German, for the user.
    pub fn message(&self) -> String {
        match self {
            Self::Binary => "keine Textdatei (enthält NUL-Bytes)".to_string(),
            Self::ReadOnly => "schreibgeschützt".to_string(),
            Self::TooLarge => "zu groß (Speicher nicht reservierbar)".to_string(),
            Self::Unreadable(cause) => format!("nicht lesbar: {cause}"),
            Self::UnlistableFolder(cause) => format!("Ordner nicht lesbar: {cause}"),
            Self::Changed => "seit der Suche geändert".to_string(),
            Self::NotAnsi => {
                "ANSI-Datei, der Ersatztext enthält Zeichen außerhalb von Windows-1252".to_string()
            }
            Self::NotRegular => "keine reguläre Datei oder nicht vorhanden".to_string(),
            Self::BackupFailed(cause) => {
                format!("Sicherung des Originals fehlgeschlagen, Datei unverändert: {cause}")
            }
            Self::WriteFailed(cause) => {
                if cause.contains("Ersetzungsjournal") {
                    format!("Schreiben fehlgeschlagen: {cause}")
                } else {
                    format!("Schreiben fehlgeschlagen, Datei unverändert: {cause}")
                }
            }
            Self::JournalFull {
                needed,
                available,
                reserve,
            } => format!(
                "nicht ersetzt, Datei unverändert: zu wenig freier Platz für die Sicherung im \
                 Ersetzungsjournal (nötig {}, frei {}, davon für das System freigehalten {})",
                byte_text(*needed),
                byte_text(*available),
                byte_text(*reserve)
            ),
            Self::NameInvalid(cause) => format!("neuer Name ungültig, nicht umbenannt: {cause}"),
            Self::NameExists => {
                "nicht umbenannt: ein Eintrag mit dem neuen Namen besteht schon".to_string()
            }
            Self::NameCollision => "nicht umbenannt: ein anderer Eintrag desselben Ordners \
                                    bekäme denselben Namen"
                .to_string(),
            Self::RenameUnsupported => "nicht umbenannt: die Verbindung kann nicht umbenennen, \
                                        ohne zu überschreiben"
                .to_string(),
            Self::RenameFailed(cause) => format!("Umbenennen fehlgeschlagen: {cause}"),
            Self::VerifyFailed => "Prüfung nach dem Speichern fehlgeschlagen: neu gelesen \
                                   zeigt sich die Änderung nicht (im Ersetzungsjournal vermerkt)"
                .to_string(),
        }
    }
}

/// `512 B`, `3,5 KiB`, `1,2 GiB` (binary units, one decimal, German comma).
fn byte_text(bytes: u64) -> String {
    const UNITS: [&str; 6] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit]).replace('.', ",")
}

impl std::fmt::Display for ReplaceSkip {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message())
    }
}
