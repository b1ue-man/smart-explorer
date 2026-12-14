//! The records of Project Sync (plan `docs/plaene/2026-12-08-project-sync`,
//! C1): the definition every device of a project shares
//! (`.se-project/project.json`, kept and signed by the hub), the part of one
//! device (`<AD>/projects/<id>.conf`) and the names of the shared files.
//! Pure data; reading and writing live in `os/shared/`.
use serde::{Deserialize, Serialize};

/// Folder of the shared project data inside every member's project folder;
/// never synced, never a work folder.
pub const PROJECT_DIR: &str = ".se-project";
/// The shared definition below [`PROJECT_DIR`] (hub only).
pub const SHARED_FILE: &str = "project.json";
/// A member's signed membership below [`PROJECT_DIR`] (in its own folder).
pub const MEMBER_FILE: &str = "member.json";
/// Published device states below [`PROJECT_DIR`]: `state/<device>.json`.
pub const STATE_DIR: &str = "state";
/// The hub's replies below [`STATE_DIR`]: `state/hub/<device>.json` and
/// `state/hub/heartbeat.json`.
pub const HUB_DIR: &str = "hub";
/// The hub's sign of life below [`HUB_DIR`].
pub const HEARTBEAT_FILE: &str = "heartbeat.json";
/// Default lifetime of a fetched remote file in the read cache (C2;
/// assumption: the user named no value, „nach einer fixen Zeit“).
pub const DEFAULT_CACHE_MINUTES: u32 = 15;
/// Shortest accepted cache lifetime.
pub const MIN_CACHE_MINUTES: u32 = 1;
/// Longest accepted cache lifetime (one day).
pub const MAX_CACHE_MINUTES: u32 = 24 * 60;
/// Format version of the shared definition.
pub const SHARED_VERSION: u32 = 1;
/// Longest goal and reason of a work order (C4).
pub const MAX_ORDER_TEXT: usize = 500;

/// A member as every device of the project names it (C1 „Orte der anderen
/// Mitglieder“): its device ID and where it offers its folder. The Share
/// locator with a contact ID differs per device and is not shared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedMember {
    /// The device's Share identity.
    pub device_id: String,
    /// Display name.
    pub label: String,
    /// Name of the export (Freigabe) that holds the member's folder.
    pub export: String,
    /// Path of the folder below that export (`/`, may be empty).
    #[serde(default)]
    pub path: String,
}

/// What every device of a project agrees on (C1). Changed only on the hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectShared {
    #[serde(default = "shared_version")]
    pub version: u32,
    /// 32 lowercase hex digits, the same on every device.
    pub id: String,
    pub name: String,
    /// The hub: the device the project was created on; it runs every sync.
    pub hub_device_id: String,
    #[serde(default)]
    pub hub_label: String,
    /// Active work folders, relative to the project folder with `/`; `.`
    /// is the whole folder (user: „aktive Arbeitsordner, die dauerhaft
    /// gesüngt werden“).
    #[serde(default)]
    pub work_folders: Vec<String>,
    /// Sync rules in gitignore form, applied after the built-in rules;
    /// `!pattern` takes an excluded path back in (user: „standardmässig
    /// ausgeschlossen … aber manuell eingeschlossen werden kann“).
    #[serde(default)]
    pub rules: Vec<String>,
    /// Lifetime of a fetched remote file in the read cache.
    #[serde(default = "default_cache_minutes")]
    pub cache_minutes: u32,
    /// Every device besides the hub.
    #[serde(default)]
    pub members: Vec<SharedMember>,
    /// Set by `leave` on the hub: every member removes its part.
    #[serde(default)]
    pub dissolved: bool,
}

fn shared_version() -> u32 {
    SHARED_VERSION
}

fn default_cache_minutes() -> u32 {
    DEFAULT_CACHE_MINUTES
}

impl ProjectShared {
    pub fn new(id: String, name: String, hub_device_id: String, hub_label: String) -> Self {
        Self {
            version: SHARED_VERSION,
            id,
            name,
            hub_device_id,
            hub_label,
            work_folders: Vec::new(),
            rules: Vec::new(),
            cache_minutes: DEFAULT_CACHE_MINUTES,
            members: Vec::new(),
            dissolved: false,
        }
    }

    /// The member with `device_id`.
    pub fn member(&self, device_id: &str) -> Option<&SharedMember> {
        self.members
            .iter()
            .find(|member| member.device_id == device_id)
    }

    /// Display name of a device of this project.
    pub fn label_of(&self, device_id: &str) -> String {
        if device_id == self.hub_device_id {
            return self.hub_label.clone();
        }
        self.member(device_id)
            .map(|member| member.label.clone())
            .unwrap_or_else(|| device_id.chars().take(12).collect())
    }
}

/// The role of this device in a project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Created the project; runs every sync (C1).
    #[default]
    Hub,
    /// Joined it; syncs only through the hub.
    Member,
}

/// Another device of the project as this device reaches it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The device's Share identity (`DirectContact::remote_device_id` on
    /// this side), the same on every device.
    pub device_id: String,
    /// Display name.
    pub label: String,
    /// The device's project folder as this device opens it:
    /// `share://direct/<contact>/<export>/<path>`.
    pub location: String,
}

/// Direct-access protection level of a project folder against AI agent tools
/// outside Smart Explorer / open agent views (plan 2026-12-14).
///
/// Ordered strictly by strength (`Off < SeOnly < GhostOnly < Strict`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ProjectProtection {
    /// No folder protection: classic Project Sync write rules apply.
    #[default]
    Off,
    /// Host file writes and project-targeting host shells are blocked in every
    /// `WorkState`; Smart Explorer MCP tools work without a view requirement.
    SeOnly,
    /// Host file writes, project-targeting host shells, and direct `se mcp`
    /// mutations/local shells are blocked outside an authorized open Ghost or
    /// agent view (`view_ghost`/`view_open` + `view_merge`).
    GhostOnly,
    /// Like `GhostOnly`, plus host read/search tools targeting the protected
    /// folder (or recursively walking an ancestor) are blocked.
    Strict,
}

impl ProjectProtection {
    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }

    pub fn is_active(self) -> bool {
        self != Self::Off
    }

    pub fn requires_view(self) -> bool {
        matches!(self, Self::GhostOnly | Self::Strict)
    }

    pub fn blocks_host_read(self) -> bool {
        self == Self::Strict
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::SeOnly => "se_only",
            Self::GhostOnly => "ghost_only",
            Self::Strict => "strict",
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "off" | "aus" => Ok(Self::Off),
            "se-only" | "se_only" | "se" => Ok(Self::SeOnly),
            "ghost-only" | "ghost_only" | "ghost" => Ok(Self::GhostOnly),
            "strict" | "streng" => Ok(Self::Strict),
            other => Err(format!(
                "Unbekannte Schutzstufe `{other}` – erlaubt sind off, se-only, ghost-only oder strict."
            )),
        }
    }
}

/// The part of a project that belongs to this device (`<id>.conf`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    /// This device's project folder (absolute local path).
    pub root: String,
    #[serde(default)]
    pub role: Role,
    /// The hub's Share identity.
    #[serde(default)]
    pub hub_device_id: String,
    /// The devices this device reaches: on the hub every member, on a
    /// member the hub (with its folder location).
    #[serde(default)]
    pub members: Vec<Member>,
    /// This device's copy of the shared definition (offline status and
    /// checks); on the hub the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<ProjectShared>,
    /// Local direct-access protection level (mutable policy, excluded from
    /// structural view identity checks so existing views survive mode changes).
    #[serde(default, skip_serializing_if = "ProjectProtection::is_off")]
    pub protection: ProjectProtection,
}

impl ProjectRecord {
    /// Structural identity of the project definition, excluding the mutable
    /// `protection` policy (plan 2026-12-14, T1-14).
    pub fn structural_eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.root == other.root
            && self.role == other.role
            && self.hub_device_id == other.hub_device_id
            && self.members == other.members
            && self.shared == other.shared
    }

    pub fn is_hub(&self) -> bool {
        self.role == Role::Hub
    }

    /// The active work folders (empty without a known definition).
    pub fn work_folders(&self) -> &[String] {
        self.shared
            .as_ref()
            .map(|shared| shared.work_folders.as_slice())
            .unwrap_or(&[])
    }

    /// The hub's folder as this member reaches it.
    pub fn hub_location(&self) -> Option<&str> {
        self.members
            .iter()
            .find(|member| member.device_id == self.hub_device_id)
            .map(|member| member.location.as_str())
    }
}

/// Whether `text` is a project ID: 32 lowercase hex digits.
pub fn is_project_id(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Checks a project name: 1 to 80 characters, no `/`, `\`, `:`, control
/// characters or leading `@` or `.` (the name is the host of a
/// `project://` locator).
pub fn validate_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 80 {
        return Err("Ein Projektname hat 1 bis 80 Zeichen.".into());
    }
    if trimmed != name {
        return Err("Ein Projektname beginnt und endet nicht mit Leerzeichen.".into());
    }
    if name.starts_with('@') || name.starts_with('.') {
        return Err("Ein Projektname beginnt nicht mit `@` oder `.`.".into());
    }
    if name
        .chars()
        .any(|c| c == '/' || c == '\\' || c.is_control() || c == ':')
    {
        return Err("Ein Projektname enthält kein `/`, `\\`, `:` und keine Steuerzeichen.".into());
    }
    Ok(())
}

/// Checks the goal or the reason of a work order (C4: both 1–500 chars).
pub fn validate_order_text(field: &str, text: &str) -> Result<(), String> {
    let count = text.trim().chars().count();
    if count == 0 || count > MAX_ORDER_TEXT {
        return Err(format!(
            "`{field}` ist Pflicht und hat 1 bis {MAX_ORDER_TEXT} Zeichen – Start Work verlangt Ziel und Grund."
        ));
    }
    Ok(())
}

/// Checks a cache lifetime in minutes.
pub fn validate_cache_minutes(minutes: u32) -> Result<(), String> {
    if !(MIN_CACHE_MINUTES..=MAX_CACHE_MINUTES).contains(&minutes) {
        return Err(format!(
            "Die Cache-Dauer liegt zwischen {MIN_CACHE_MINUTES} und {MAX_CACHE_MINUTES} Minuten."
        ));
    }
    Ok(())
}
