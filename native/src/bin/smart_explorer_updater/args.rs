use std::path::PathBuf;

use super::hash::normalize_sha256;

const CURRENT_PROTOCOL_ARGS: &[&str] = &[
    "--target-sha256",
    "--helper-target",
    "--cli-staged",
    "--cli-target",
    "--cli-sha256",
    "--archive",
    "--manifest",
    "--pin-file",
];
const CURRENT_VALUE_ARGS: &[&str] = &[
    "--install-mode",
    "--launcher-staged",
    "--launcher-sha256",
    "--target",
    "--target-sha256",
    "--staged",
    "--staged-sha256",
    "--helper-target",
    "--helper-sha256",
    "--cli-staged",
    "--cli-target",
    "--cli-sha256",
    "--archive",
    "--parent-pid",
    "--version",
    "--last-applied",
    "--error-file",
    "--manifest",
    "--pin-file",
];
const CURRENT_REQUIRED_ARGS: &[&str] = &[
    "--apply",
    "--target",
    "--target-sha256",
    "--staged",
    "--staged-sha256",
    "--helper-target",
    "--helper-sha256",
    "--cli-staged",
    "--cli-target",
    "--cli-sha256",
    "--archive",
    "--parent-pid",
    "--version",
    "--last-applied",
    "--error-file",
    "--manifest",
    "--pin-file",
];
const LEGACY_VALUE_ARGS: &[&str] = &[
    "--target",
    "--staged",
    "--staged-sha256",
    "--helper-sha256",
    "--parent-pid",
    "--version",
    "--last-applied",
    "--error-file",
];
const LEGACY_REQUIRED_ARGS: &[&str] = &[
    "--apply",
    "--target",
    "--staged",
    "--staged-sha256",
    "--parent-pid",
    "--version",
    "--last-applied",
    "--error-file",
];

#[derive(Debug)]
pub(crate) enum ApplyRequest {
    Current(Box<ApplyArgs>),
    Legacy(Box<LegacyApplyArgs>),
}

impl ApplyRequest {
    pub(crate) fn parse(raw: &[String]) -> Result<Self, String> {
        if CURRENT_PROTOCOL_ARGS.iter().any(|key| has_key(raw, key)) {
            ApplyArgs::parse(raw).map(Box::new).map(Self::Current)
        } else {
            LegacyApplyArgs::parse(raw).map(Box::new).map(Self::Legacy)
        }
    }

    pub(crate) fn error_file(&self) -> &std::path::Path {
        match self {
            Self::Current(args) => &args.error_file,
            Self::Legacy(args) => &args.error_file,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstallMode {
    GuiAck,
    /// An automatic update without the main window: the new app acknowledges
    /// its start, restarts the daemon and the desktop shell and opens no window.
    Background,
    Verified,
    CliOnly,
}

impl InstallMode {
    /// The modes that start the new app and wait for its acknowledgement.
    pub(crate) fn starts_app(self) -> bool {
        matches!(self, Self::GuiAck | Self::Background)
    }
    /// The acknowledged start of the new app.
    pub(crate) fn app_args(self) -> &'static [&'static str] {
        match self {
            Self::Background => &["--updated", "--resume-background"],
            _ => &["--updated"],
        }
    }
    /// The start of the restored app after a failed update.
    pub(crate) fn rollback_args(self) -> &'static [&'static str] {
        match self {
            Self::Background => &["--update-rollback", "--resume-background"],
            _ => &["--update-rollback"],
        }
    }
}

#[derive(Debug)]
pub(crate) struct ApplyArgs {
    pub(crate) install_mode: InstallMode,
    pub(crate) target: PathBuf,
    pub(crate) target_sha256: String,
    pub(crate) staged: PathBuf,
    pub(crate) staged_sha256: String,
    pub(crate) helper_target: PathBuf,
    pub(crate) helper_sha256: String,
    pub(crate) cli_staged: PathBuf,
    pub(crate) cli_target: PathBuf,
    pub(crate) cli_sha256: String,
    pub(crate) launcher_staged: Option<PathBuf>,
    pub(crate) launcher_sha256: Option<String>,
    pub(crate) archive: PathBuf,
    pub(crate) parent_pid: u32,
    pub(crate) version: String,
    pub(crate) last_applied: PathBuf,
    pub(crate) error_file: PathBuf,
    pub(crate) manifest: PathBuf,
    pub(crate) pin_file: PathBuf,
}

/// Arguments emitted by Smart Explorer 0.5.119. That caller had
/// already installed the feed's CLI and helper before launching the helper,
/// so the compatibility worker replaces only the app. The staged app hash is
/// mandatory here even though the historical parser treated it as optional.
#[derive(Debug)]
pub(crate) struct LegacyApplyArgs {
    pub(crate) target: PathBuf,
    pub(crate) staged: PathBuf,
    pub(crate) staged_sha256: String,
    pub(crate) helper_sha256: Option<String>,
    pub(crate) parent_pid: u32,
    pub(crate) version: String,
    pub(crate) last_applied: PathBuf,
    pub(crate) error_file: PathBuf,
}

impl ApplyArgs {
    pub(crate) fn parse(raw: &[String]) -> Result<Self, String> {
        validate_shape(raw, CURRENT_VALUE_ARGS, CURRENT_REQUIRED_ARGS, "Update")?;
        if has_key(raw, "--elevated") {
            return Err(
                "Update darf nicht aus einem erhoehten Helfer in die GUI weitergereicht werden; Installer verwenden"
                    .to_string(),
            );
        }
        if has_key(raw, "--launcher-staged") != has_key(raw, "--launcher-sha256") {
            return Err(
                "Launcherpfad und erwarteter SHA-256 muessen gemeinsam angegeben werden".into(),
            );
        }
        let install_mode = match arg_value(raw, "--install-mode").as_deref() {
            None | Some("gui_ack") => InstallMode::GuiAck,
            Some("background") => InstallMode::Background,
            Some("verified") => InstallMode::Verified,
            Some("cli_only") => InstallMode::CliOnly,
            Some(_) => return Err("Unbekannter Installationsabschluss".into()),
        };
        Ok(Self {
            install_mode,
            target: PathBuf::from(required_arg(raw, "--target")?),
            target_sha256: required_sha256(raw, "--target-sha256")?,
            staged: PathBuf::from(required_arg(raw, "--staged")?),
            staged_sha256: required_sha256(raw, "--staged-sha256")?,
            helper_target: PathBuf::from(required_arg(raw, "--helper-target")?),
            helper_sha256: required_sha256(raw, "--helper-sha256")?,
            cli_staged: PathBuf::from(required_arg(raw, "--cli-staged")?),
            cli_target: PathBuf::from(required_arg(raw, "--cli-target")?),
            cli_sha256: required_sha256(raw, "--cli-sha256")?,
            launcher_staged: arg_value(raw, "--launcher-staged").map(PathBuf::from),
            launcher_sha256: optional_sha256(raw, "--launcher-sha256")?,
            archive: PathBuf::from(required_arg(raw, "--archive")?),
            parent_pid: required_arg(raw, "--parent-pid")?
                .parse()
                .map_err(|e| format!("parent pid ungueltig: {}", e))?,
            version: required_arg(raw, "--version")?,
            last_applied: PathBuf::from(required_arg(raw, "--last-applied")?),
            error_file: PathBuf::from(required_arg(raw, "--error-file")?),
            manifest: PathBuf::from(required_arg(raw, "--manifest")?),
            pin_file: PathBuf::from(required_arg(raw, "--pin-file")?),
        })
    }
}

impl LegacyApplyArgs {
    fn parse(raw: &[String]) -> Result<Self, String> {
        validate_shape(raw, LEGACY_VALUE_ARGS, LEGACY_REQUIRED_ARGS, "Legacy")?;
        let helper_sha256 = optional_sha256(raw, "--helper-sha256")?;
        if has_key(raw, "--elevated") {
            return Err(
                "Legacy-Update darf nicht ueber einen nicht atomaren UAC-Handoff fortgesetzt werden; Installer verwenden"
                    .to_string(),
            );
        }
        Ok(Self {
            target: PathBuf::from(required_arg(raw, "--target")?),
            staged: PathBuf::from(required_arg(raw, "--staged")?),
            staged_sha256: required_sha256(raw, "--staged-sha256")?,
            helper_sha256,
            parent_pid: required_arg(raw, "--parent-pid")?
                .parse()
                .map_err(|e| format!("parent pid ungueltig: {}", e))?,
            version: required_arg(raw, "--version")?,
            last_applied: PathBuf::from(required_arg(raw, "--last-applied")?),
            error_file: PathBuf::from(required_arg(raw, "--error-file")?),
        })
    }
}

fn validate_shape(
    raw: &[String],
    value_args: &[&str],
    required_args: &[&str],
    protocol: &str,
) -> Result<(), String> {
    let mut seen = Vec::new();
    let mut index = 1usize;
    while index < raw.len() {
        let key = raw[index].as_str();
        if seen.contains(&key) {
            return Err(format!("{protocol}-Argument {key} ist doppelt"));
        }
        seen.push(key);
        match key {
            "--apply" | "--elevated" => index += 1,
            key if value_args.contains(&key) => {
                if index + 1 >= raw.len() {
                    return Err(format!("Argument {key} fehlt"));
                }
                index += 2;
            }
            _ => return Err(format!("Unbekanntes {protocol}-Argument {key}")),
        }
    }
    for key in required_args {
        if !seen.contains(key) {
            return Err(format!("Argument {key} fehlt"));
        }
    }
    Ok(())
}

fn required_arg(raw: &[String], key: &str) -> Result<String, String> {
    arg_value(raw, key).ok_or_else(|| format!("Argument {} fehlt", key))
}

fn required_sha256(raw: &[String], key: &str) -> Result<String, String> {
    normalize_sha256(&required_arg(raw, key)?).map_err(|error| format!("Argument {key}: {error}"))
}

fn optional_sha256(raw: &[String], key: &str) -> Result<Option<String>, String> {
    arg_value(raw, key)
        .map(|value| normalize_sha256(&value).map_err(|error| format!("Argument {key}: {error}")))
        .transpose()
}

pub(crate) fn arg_value(raw: &[String], key: &str) -> Option<String> {
    let mut index = 1usize;
    while index < raw.len() {
        let candidate = raw[index].as_str();
        if candidate == key {
            return raw.get(index + 1).cloned();
        }
        index += if matches!(candidate, "--apply" | "--elevated") {
            1
        } else {
            2
        };
    }
    None
}

pub(crate) fn has_key(raw: &[String], key: &str) -> bool {
    let mut index = 1usize;
    while index < raw.len() {
        let candidate = raw[index].as_str();
        if candidate == key {
            return true;
        }
        index += if matches!(candidate, "--apply" | "--elevated") {
            1
        } else {
            2
        };
    }
    false
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
