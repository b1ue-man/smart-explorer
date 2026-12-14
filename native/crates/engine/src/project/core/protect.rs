//! Platform-neutral core model of project folder protection (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`):
//! system registry schema & validation, binding fingerprints, change
//! authorization digests, access reach, glob overlap and workspace hook-config
//! control-plane tails. Zero filesystem or OS calls.
#[path = "protect_match.rs"]
mod match_ops;

pub use match_ops::{
    glob_could_overlap, has_glob_meta, lexical_key, lexical_overlaps, lexical_within,
    split_absolute_lexical,
};

use super::types::{is_project_id, ProjectProtection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Current schema version of `protected-projects.json`.
pub const PROTECTED_SCHEMA: u32 = 1;
/// Hard read limit for the system protection registry (1 MiB).
pub const PROTECTED_MAX_BYTES: u64 = 1024 * 1024;

/// Additional workspace/profile hook-config tails protected as control-plane
/// files when project protection is active, layered on top of
/// `masks::host_setting_tails()` without modifying `HOST_SETTING_TAILS` for
/// unprotected (`Off`) Project Sync setups (plan T1-16, R2-B).
pub const EXTRA_HOOK_CONFIG_TAILS: &[&str] = &[
    ".claude/hooks.json",
    ".gemini/config/hooks.json",
    // Precautionary configuration file (not treated as an AGY hook install proof).
    ".gemini/config/config.json",
    ".agents/hooks.json",
    ".agent/hooks.json",
    ".agents/mcp_config.json",
    "_agents/hooks.json",
    "_agent/hooks.json",
];

/// Direction of a direct (non-view) access check — typed to eliminate boolean
/// inversion bugs (Tor 2 T2-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessKind {
    Read,
    Write,
}

/// Reach of a file or folder operation against protected roots / control planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessReach {
    /// Affects only the target path itself (`write`, `edit`, `mkdir`, `apply_patch` add/update).
    /// Matches when `target` is inside (or equal to) a protected root.
    Entry,
    /// Affects the target and its entire subtree (`remove`, `move` source, `replace`,
    /// destructive ancestor shell commands, recursive Strict search).
    /// Matches in BOTH directions: `target <= protected` OR `protected <= target`.
    Tree,
}

/// One entry in the system-wide trusted `protected-projects.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectedProjectEntry {
    /// Configured absolute project folder path.
    pub root: String,
    /// Canonicalized root recorded at registration time so a later symlink swap
    /// does not silently release protection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canonical_root: Option<String>,
    /// Protection mode (must be != `Off` in the system registry).
    pub mode: ProjectProtection,
    /// Optional human-readable project label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Bound Smart Explorer project ID (32 lowercase hex digits). Required for
    /// view/merge authorization against a system entry (plan R2-A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Bound OS account identity (`uid:<u32>` on Unix, `sid:S-1-...` on Windows).
    /// Required together with `project_id` for view/merge authorization (plan R2-A).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_account: Option<String>,
}

/// Top-level document of `protected-projects.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectedProjectsDoc {
    pub schema: u32,
    #[serde(default)]
    pub projects: Vec<ProtectedProjectEntry>,
}

impl Default for ProtectedProjectsDoc {
    fn default() -> Self {
        Self {
            schema: PROTECTED_SCHEMA,
            projects: Vec::new(),
        }
    }
}

/// Where a protected area originates from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionSource {
    Local,
    System,
    Both,
}

/// Effective protected area merged from local store and/or system registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtectedArea {
    pub root: String,
    pub canonical_root: String,
    /// All lexical and canonical root spellings associated with this area
    /// (preserves both local and system spellings when merged, Tor 2 T2-11).
    pub all_roots: Vec<String>,
    pub mode: ProjectProtection,
    pub local_mode: ProjectProtection,
    pub system_mode: ProjectProtection,
    pub name: String,
    pub project_id: Option<String>,
    pub owner_account: Option<String>,
    pub system_project_id: Option<String>,
    pub system_owner_account: Option<String>,
    pub source: ProtectionSource,
    /// Non-empty when local and system (or duplicate) entries at the same root
    /// disagree on `project_id` or `owner_account` (plan R2-A: never "healed"
    /// by taking a mode maximum!).
    pub binding_conflict: Option<String>,
}

impl ProtectedArea {
    pub fn has_system_entry(&self) -> bool {
        matches!(
            self.source,
            ProtectionSource::System | ProtectionSource::Both
        )
    }
}

/// Validates an OS account binding (`uid:<u32>` or `sid:S-1-...`).
pub fn validate_owner_account(text: &str) -> Result<(), String> {
    if let Some(rest) = text.strip_prefix("uid:") {
        if !rest.is_empty()
            && rest.bytes().all(|b| b.is_ascii_digit())
            && rest.parse::<u32>().is_ok()
        {
            return Ok(());
        }
        return Err(format!(
            "Ungültige Unix-Kontobindung `{text}` (erwartet uid:<u32>)."
        ));
    }
    if let Some(rest) = text.strip_prefix("sid:") {
        if rest.starts_with("S-1-")
            && rest.len() <= 184
            && rest[4..]
                .split('-')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        {
            return Ok(());
        }
        return Err(format!(
            "Ungültige Windows-Kontobindung `{text}` (erwartet sid:S-1-...)."
        ));
    }
    Err(format!(
        "Ungültige Kontobindung `{text}` – erwartet `uid:<u32>` oder `sid:S-1-...`."
    ))
}

/// Validates a configured path string without performing any OS I/O.
pub fn validate_protected_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.trim() != path {
        return Err(
            "Geschützter Pfad darf nicht leer sein oder Rand-Leerzeichen enthalten.".into(),
        );
    }
    if path.bytes().any(|b| b == 0 || b == b'\n' || b == b'\r') {
        return Err("Geschützter Pfad enthält ungültige Steuerzeichen.".into());
    }
    let parts = split_absolute_lexical(path)
        .ok_or_else(|| format!("Geschützter Pfad `{path}` ist kein gültiger absoluter Pfad."))?;
    if parts.segments.is_empty() {
        return Err(format!(
            "Die Dateisystemwurzel `{path}` darf nicht als Projektordner registriert werden."
        ));
    }
    if parts.segments.iter().any(|s| s == "..") {
        return Err(format!(
            "Geschützter Pfad `{path}` darf kein `..` enthalten."
        ));
    }
    Ok(())
}

/// Validates one entry of `protected-projects.json`.
pub fn validate_entry(entry: &ProtectedProjectEntry) -> Result<(), String> {
    validate_protected_path(&entry.root)?;
    if let Some(canon) = &entry.canonical_root {
        validate_protected_path(canon)?;
    }
    if entry.mode == ProjectProtection::Off {
        return Err(format!(
            "Systemeintrag `{}` hat Modus `off` – Einträge ohne Schutz müssen entfernt werden.",
            entry.root
        ));
    }
    if let Some(id) = &entry.project_id {
        if !is_project_id(id) {
            return Err(format!(
                "Systemeintrag `{}` hat ungültige project_id `{id}`.",
                entry.root
            ));
        }
    }
    if let Some(owner) = &entry.owner_account {
        validate_owner_account(owner)?;
    }
    Ok(())
}

/// Validates an entire `ProtectedProjectsDoc` including duplicate/conflicting roots.
pub fn validate_doc(doc: &ProtectedProjectsDoc, fold_case: bool) -> Result<(), String> {
    if doc.schema != PROTECTED_SCHEMA {
        return Err(format!(
            "Unbekannte Schema-Version {} in protected-projects.json (erwartet {PROTECTED_SCHEMA}).",
            doc.schema
        ));
    }
    for (i, entry) in doc.projects.iter().enumerate() {
        validate_entry(entry)?;
        let key_i = lexical_key(&entry.root, fold_case);
        let canon_i = entry
            .canonical_root
            .as_deref()
            .and_then(|c| lexical_key(c, fold_case));
        for other in &doc.projects[i + 1..] {
            let key_j = lexical_key(&other.root, fold_case);
            let canon_j = other
                .canonical_root
                .as_deref()
                .and_then(|c| lexical_key(c, fold_case));
            let same_lex = key_i.is_some() && key_i == key_j;
            let same_canon = canon_i.is_some() && canon_i == canon_j;
            let cross_match =
                (canon_i.is_some() && canon_i == key_j) || (canon_j.is_some() && canon_j == key_i);
            if same_lex || same_canon || cross_match {
                return Err(format!(
                    "Doppelter oder kanonisch kollidierender Systemeintrag für `{}` und `{}`.",
                    entry.root, other.root
                ));
            }
        }
    }
    Ok(())
}

/// Length-prefixed field encoding into a SHA-256 hasher so no two distinct
/// tuples can ever collide across field boundaries.
fn hash_opt(hasher: &mut Sha256, value: Option<&str>) {
    match value {
        None => hasher.update([0u8]),
        Some(text) => {
            hasher.update([1u8]);
            hasher.update((text.len() as u64).to_be_bytes());
            hasher.update(text.as_bytes());
        }
    }
}

fn hash_binding(hasher: &mut Sha256, entry: Option<&ProtectedProjectEntry>) {
    match entry {
        None => hasher.update([0u8]),
        Some(e) => {
            hasher.update([1u8]);
            hash_opt(hasher, Some(&e.root));
            hash_opt(hasher, e.canonical_root.as_deref());
            hash_opt(hasher, Some(e.mode.label()));
            hash_opt(hasher, e.project_id.as_deref());
            hash_opt(hasher, e.owner_account.as_deref());
        }
    }
}

fn hex_prefix(digest: &[u8], bytes: usize) -> String {
    digest[..bytes].iter().map(|b| format!("{b:02x}")).collect()
}

/// State-comparison fingerprint of one complete binding
/// `(root, canonical_root, mode, project_id, owner_account)` (16 hex chars).
pub fn binding_fingerprint(entry: Option<&ProtectedProjectEntry>) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"se-protect-binding-v1\0");
    hash_binding(&mut hasher, entry);
    hex_prefix(&hasher.finalize(), 8)
}

/// Action-bound confirmation digest over `(action, old_binding, target_binding)`
/// (plan R2-F: separates old-state comparison from concrete target authorization
/// so approval for target A never validates target B; 16 hex chars).
pub fn change_auth_fingerprint(
    action: &str,
    old_binding: Option<&ProtectedProjectEntry>,
    target_binding: Option<&ProtectedProjectEntry>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"se-protect-change-v1\0");
    hash_opt(&mut hasher, Some(action));
    hash_binding(&mut hasher, old_binding);
    hash_binding(&mut hasher, target_binding);
    hex_prefix(&hasher.finalize(), 8)
}

/// Combined confirmation digest when one CLI command weakens BOTH local and
/// system protection (Tor 2 T2-05: binds BOTH transitions explicitly so neither
/// is synthesized from the other).
pub fn change_auth_fingerprint_pair(
    local_action: &str,
    local_old: Option<&ProtectedProjectEntry>,
    local_target: Option<&ProtectedProjectEntry>,
    sys_action: &str,
    sys_old: Option<&ProtectedProjectEntry>,
    sys_target: Option<&ProtectedProjectEntry>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"se-protect-change-pair-v1\0");
    hash_opt(&mut hasher, Some(local_action));
    hash_binding(&mut hasher, local_old);
    hash_binding(&mut hasher, local_target);
    hash_opt(&mut hasher, Some(sys_action));
    hash_binding(&mut hasher, sys_old);
    hash_binding(&mut hasher, sys_target);
    hex_prefix(&hasher.finalize(), 8)
}

/// Whether changing from `old` to `new` weakens or alters an existing binding
/// (plan T1-08, R2-F, Tor 2 T2-05: lowering mode, removing, or changing
/// root/canonical_root/project_id/owner_account symmetrically in either
/// direction — including `None -> Some` which grants view/merge authority!).
pub fn is_weakening_or_rebinding(
    old: Option<&ProtectedProjectEntry>,
    new: Option<&ProtectedProjectEntry>,
    fold_case: bool,
) -> bool {
    let Some(old) = old else {
        return false;
    };
    let Some(new) = new else {
        return true;
    };
    if new.mode < old.mode {
        return true;
    }
    if lexical_key(&old.root, fold_case) != lexical_key(&new.root, fold_case) {
        return true;
    }
    let old_canon = old
        .canonical_root
        .as_deref()
        .map(|s| lexical_key(s, fold_case));
    let new_canon = new
        .canonical_root
        .as_deref()
        .map(|s| lexical_key(s, fold_case));
    if old_canon != new_canon {
        return true;
    }
    if old.project_id != new.project_id {
        return true;
    }
    if old.owner_account != new.owner_account {
        return true;
    }
    false
}
