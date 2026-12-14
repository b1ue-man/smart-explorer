//! Effective project folder protection engine (plan
//! `docs/plaene/2026-12-14-projektordner-schutz/plan.md`):
//! merges system-wide trusted registry and local `ProjectStore`, delegates
//! control-plane/access checks (`protect_control.rs`) and shell evaluation
//! (`protect_shell.rs`).
use std::path::{Path, PathBuf};

use super::path_id;
use super::store::ProjectStore;
use crate::project::core::protect::{
    glob_could_overlap, lexical_overlaps, lexical_within, validate_doc, AccessReach, ProtectedArea,
    ProtectedProjectEntry, ProtectedProjectsDoc, ProtectionSource, PROTECTED_MAX_BYTES,
};
use crate::project::core::types::{ProjectProtection, ProjectRecord};
use crate::project::os::platform;

pub use super::protect_control::{
    check_control_plane, check_control_plane_for, check_control_plane_glob, check_direct_access,
    check_view_authorization, control_planes,
};
pub use super::protect_shell::{
    evaluate_shell, evaluate_shell_in_view, evaluate_shell_with_env, inherited_path_vars,
};

/// State of the system-wide trusted `protected-projects.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SystemProtection {
    Absent,
    Active(Vec<ProtectedProjectEntry>),
    Unreadable(String),
}

/// State of the user-local `ProjectStore` for protection decisions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalProtection {
    Empty,
    Active(Vec<ProjectRecord>),
    Broken(String),
}

/// Complete live protection snapshot combining system and local truth.
#[derive(Clone, Debug)]
pub struct ProtectionSnapshot {
    pub system: SystemProtection,
    pub local: LocalProtection,
    pub areas: Vec<ProtectedArea>,
}

impl ProtectionSnapshot {
    /// True if any protection is active OR either protection store is unreadable/broken.
    pub fn is_enforcing(&self) -> bool {
        self.unreadable_reason().is_some() || !self.areas.is_empty()
    }

    /// True if any protected area requires a bound view (`GhostOnly`/`Strict`)
    /// OR either protection store is unreadable/broken.
    pub fn has_view_required_or_broken(&self) -> bool {
        self.unreadable_reason().is_some() || self.areas.iter().any(|a| a.mode.requires_view())
    }

    /// True if any protected area blocks host reads (`Strict`) OR either store
    /// is unreadable/broken (fail-closed: a broken store may have held `Strict`).
    pub fn blocks_host_reads(&self) -> bool {
        self.unreadable_reason().is_some() || self.areas.iter().any(|a| a.mode.blocks_host_read())
    }

    /// Highest effective protection level among all active areas (or `Off`).
    pub fn max_effective_level(&self) -> ProjectProtection {
        self.areas
            .iter()
            .map(|a| a.mode)
            .max()
            .unwrap_or(ProjectProtection::Off)
    }

    /// Highest effective protection level overlapping `root` (or `Off`).
    pub fn effective_mode_for_root(&self, root: &Path) -> ProjectProtection {
        let raw = root.to_string_lossy();
        let forms = match path_id::resolve_path(&raw, None, false) {
            path_id::ResolveOutcome::Resolved(r) => r.forms(),
            path_id::ResolveOutcome::Unresolved { lexical, .. } => vec![
                path_id::plain_path(&lexical).to_string_lossy().into_owned(),
                path_id::plain_path(root).to_string_lossy().into_owned(),
            ],
        };
        self.matching_areas(&forms, AccessReach::Entry, None)
            .into_iter()
            .map(|a| a.mode)
            .max()
            .unwrap_or(ProjectProtection::Off)
    }

    /// Combined fail-closed error text when either system registry or local store
    /// cannot be trusted.
    pub fn unreadable_reason(&self) -> Option<String> {
        match (&self.system, &self.local) {
            (SystemProtection::Unreadable(s), LocalProtection::Broken(l)) => Some(format!(
                "System-Schutzliste unlesbar ({s}); lokale Projektliste beschädigt ({l})"
            )),
            (SystemProtection::Unreadable(s), _) => Some(format!(
                "System-Schutzliste nicht vertrauenswürdig/unlesbar: {s}"
            )),
            (_, LocalProtection::Broken(l)) => {
                Some(format!("Lokale Projektliste beschädigt/unlesbar: {l}"))
            }
            _ => None,
        }
    }

    /// All protected root path forms (every local and system configured/canonical spelling).
    pub fn protected_root_paths(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for area in &self.areas {
            for p in &area.all_roots {
                let pb = PathBuf::from(p);
                if !out.contains(&pb) {
                    out.push(pb);
                }
            }
        }
        out
    }

    /// Matching protected areas overlapping `forms` with `reach`, sorted from
    /// innermost (most specific) to outermost.
    pub fn matching_areas(
        &self,
        forms: &[String],
        reach: AccessReach,
        exempt_canonical_root: Option<&str>,
    ) -> Vec<&ProtectedArea> {
        let fold = platform::fold_case();
        let mut hits: Vec<&ProtectedArea> = self
            .areas
            .iter()
            .filter(|area| {
                if let Some(exempt) = exempt_canonical_root {
                    if area.binding_conflict.is_none()
                        && same_root(&area.canonical_root, exempt, fold)
                    {
                        return false;
                    }
                }
                forms.iter().any(|f| {
                    area.all_roots
                        .iter()
                        .any(|root| lexical_overlaps(f, root, reach, fold))
                })
            })
            .collect();
        hits.sort_by_key(|a| std::cmp::Reverse(a.canonical_root.len()));
        hits
    }

    /// Matching protected areas for a glob pattern `pattern`.
    pub fn matching_glob(
        &self,
        pattern: &str,
        reach: AccessReach,
        exempt_canonical_root: Option<&str>,
    ) -> Vec<&ProtectedArea> {
        let fold = platform::fold_case();
        self.areas
            .iter()
            .filter(|area| {
                if let Some(exempt) = exempt_canonical_root {
                    if area.binding_conflict.is_none()
                        && same_root(&area.canonical_root, exempt, fold)
                    {
                        return false;
                    }
                }
                area.all_roots
                    .iter()
                    .any(|root| glob_could_overlap(pattern, root, reach, fold))
            })
            .collect()
    }
}

/// Loads the system-wide trusted registry from the OS-fixed path.
pub fn load_system_protection() -> SystemProtection {
    match platform::read_system_protected(PROTECTED_MAX_BYTES) {
        Ok(None) => SystemProtection::Absent,
        Ok(Some(bytes)) => parse_system_bytes(&bytes),
        Err(error) => SystemProtection::Unreadable(error.to_string()),
    }
}

pub fn parse_system_bytes(bytes: &[u8]) -> SystemProtection {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => return SystemProtection::Unreadable(format!("ungültiges UTF-8: {e}")),
    };
    let doc: ProtectedProjectsDoc = match serde_json::from_str(text) {
        Ok(d) => d,
        Err(e) => return SystemProtection::Unreadable(format!("ungültiges JSON: {e}")),
    };
    if let Err(reason) = validate_doc(&doc, platform::fold_case()) {
        return SystemProtection::Unreadable(reason);
    }
    SystemProtection::Active(doc.projects)
}

/// Loads the complete live protection snapshot (default local store + OS system registry).
pub fn load_snapshot() -> ProtectionSnapshot {
    load_snapshot_with(&ProjectStore::open_default(), load_system_protection())
}

/// Loads a protection snapshot using an explicit store and system state (tests & guards).
pub fn load_snapshot_with(store: &ProjectStore, system: SystemProtection) -> ProtectionSnapshot {
    let local = match store.load() {
        Ok(load) if !load.broken.is_empty() => {
            let list: Vec<String> = load
                .broken
                .iter()
                .map(|(f, r)| format!("{f}: {r}"))
                .collect();
            LocalProtection::Broken(list.join("; "))
        }
        Ok(load) if load.projects.is_empty() => LocalProtection::Empty,
        Ok(load) => LocalProtection::Active(load.projects),
        Err(error) => LocalProtection::Broken(error.to_string()),
    };
    let areas = merge_areas(&local, &system);
    ProtectionSnapshot {
        system,
        local,
        areas,
    }
}

fn push_unique_root(roots: &mut Vec<String>, candidate: &str, fold: bool) {
    if !roots.iter().any(|r| same_root(r, candidate, fold)) {
        roots.push(candidate.to_string());
    }
}

fn append_conflict(slot: &mut Option<String>, msg: String) {
    match slot {
        Some(existing) => {
            existing.push_str("; ");
            existing.push_str(&msg);
        }
        None => *slot = Some(msg),
    }
}

fn merge_areas(local: &LocalProtection, system: &SystemProtection) -> Vec<ProtectedArea> {
    let fold = platform::fold_case();
    let mut areas: Vec<ProtectedArea> = Vec::new();
    let current_acct = platform::current_os_account().ok();

    if let LocalProtection::Active(records) = local {
        for rec in records {
            if rec.protection == ProjectProtection::Off {
                continue;
            }
            let canon = path_id::plain_path(&path_id::resolve_best_effort(Path::new(&rec.root)))
                .to_string_lossy()
                .into_owned();
            let existing = areas.iter_mut().find(|a| {
                a.all_roots
                    .iter()
                    .any(|r| same_root(r, &rec.root, fold) || same_root(r, &canon, fold))
            });
            if let Some(area) = existing {
                push_unique_root(&mut area.all_roots, &rec.root, fold);
                push_unique_root(&mut area.all_roots, &canon, fold);
                area.local_mode = area.local_mode.max(rec.protection);
                area.mode = area.local_mode.max(area.system_mode);
                if area.project_id.as_deref() != Some(rec.id.as_str()) {
                    append_conflict(
                        &mut area.binding_conflict,
                        format!(
                            "kanonische Kollision lokaler Projekte ({} vs {})",
                            area.project_id.as_deref().unwrap_or("?"),
                            rec.id
                        ),
                    );
                }
            } else {
                let mut all_roots = Vec::with_capacity(2);
                push_unique_root(&mut all_roots, &rec.root, fold);
                push_unique_root(&mut all_roots, &canon, fold);
                areas.push(ProtectedArea {
                    root: rec.root.clone(),
                    canonical_root: canon,
                    all_roots,
                    mode: rec.protection,
                    local_mode: rec.protection,
                    system_mode: ProjectProtection::Off,
                    name: rec.name.clone(),
                    project_id: Some(rec.id.clone()),
                    owner_account: current_acct.clone(),
                    system_project_id: None,
                    system_owner_account: None,
                    source: ProtectionSource::Local,
                    binding_conflict: None,
                });
            }
        }
    }

    if let SystemProtection::Active(entries) = system {
        for entry in entries {
            let live_canon =
                path_id::plain_path(&path_id::resolve_best_effort(Path::new(&entry.root)))
                    .to_string_lossy()
                    .into_owned();
            let stored_canon_mismatch = match Path::new(&entry.root).symlink_metadata() {
                Ok(_) => entry.canonical_root.as_deref().and_then(|stored| {
                    (!same_root(stored, &live_canon, fold)).then(|| {
                        format!(
                            "gespeicherter kanonischer Systempfad `{stored}` weicht vom aktuellen Ordner `{live_canon}` ab"
                        )
                    })
                }),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => Some(format!(
                    "aktueller Pfad `{}` nicht prüfbar ({e})",
                    entry.root
                )),
            };
            let canon = entry
                .canonical_root
                .clone()
                .unwrap_or_else(|| live_canon.clone());
            let existing = areas.iter_mut().find(|a| {
                a.all_roots.iter().any(|r| {
                    same_root(r, &entry.root, fold)
                        || same_root(r, &canon, fold)
                        || same_root(r, &live_canon, fold)
                })
            });
            if let Some(area) = existing {
                push_unique_root(&mut area.all_roots, &entry.root, fold);
                push_unique_root(&mut area.all_roots, &canon, fold);
                push_unique_root(&mut area.all_roots, &live_canon, fold);
                if let Some(msg) = stored_canon_mismatch {
                    append_conflict(&mut area.binding_conflict, msg);
                } else if let Some(stored) = entry.canonical_root.as_deref() {
                    if !same_root(stored, &area.canonical_root, fold) {
                        append_conflict(
                            &mut area.binding_conflict,
                            format!(
                                "kanonischer Pfad lokal=`{}` vs system=`{stored}`",
                                area.canonical_root
                            ),
                        );
                    }
                }
                if area.has_system_entry() {
                    // Canonical collision of two system entries: keep the first
                    // binding intact and mark an explicit binding conflict (T2-11).
                    append_conflict(
                        &mut area.binding_conflict,
                        format!(
                            "kanonische Kollision zweier Systemeinträge (`{}` und `{}`)",
                            area.root, entry.root
                        ),
                    );
                } else {
                    if let (Some(lid), Some(sid)) = (&area.project_id, &entry.project_id) {
                        if lid != sid {
                            append_conflict(
                                &mut area.binding_conflict,
                                format!("project_id lokal={lid} vs system={sid}"),
                            );
                        }
                    }
                    if let (Some(lo), Some(so)) = (&area.owner_account, &entry.owner_account) {
                        if lo != so {
                            append_conflict(
                                &mut area.binding_conflict,
                                format!("owner_account lokal={lo} vs system={so}"),
                            );
                        }
                    }
                    area.system_project_id = entry.project_id.clone();
                    area.system_owner_account = entry.owner_account.clone();
                    area.source = ProtectionSource::Both;
                }
                area.system_mode = area.system_mode.max(entry.mode);
                area.mode = area.local_mode.max(area.system_mode);
            } else {
                let mut all_roots = Vec::with_capacity(3);
                push_unique_root(&mut all_roots, &entry.root, fold);
                push_unique_root(&mut all_roots, &canon, fold);
                push_unique_root(&mut all_roots, &live_canon, fold);
                areas.push(ProtectedArea {
                    root: entry.root.clone(),
                    canonical_root: canon,
                    all_roots,
                    mode: entry.mode,
                    local_mode: ProjectProtection::Off,
                    system_mode: entry.mode,
                    name: entry.name.clone().unwrap_or_else(|| entry.root.clone()),
                    project_id: entry.project_id.clone(),
                    owner_account: entry.owner_account.clone(),
                    system_project_id: entry.project_id.clone(),
                    system_owner_account: entry.owner_account.clone(),
                    source: ProtectionSource::System,
                    binding_conflict: stored_canon_mismatch,
                });
            }
        }
    }
    areas
}

pub(super) fn same_root(a: &str, b: &str, fold: bool) -> bool {
    lexical_within(a, b, fold) && lexical_within(b, a, fold)
}

pub(super) fn refusal_text(
    area: &ProtectedArea,
    target: &str,
    min_mode: ProjectProtection,
) -> String {
    let guidance = if area.mode.requires_view() || min_mode.requires_view() {
        "Bearbeitung ist ausschließlich im Projektkonto über eine geöffnete Smart-Explorer-Sicht (`project view_ghost` bzw. `project view_open` und `project view_merge`) zulässig."
    } else {
        "Bearbeitung ist ausschließlich über Smart-Explorer-Werkzeuge (`se mcp`) zulässig."
    };
    format!(
        "Smart Explorer Projektschutz (`{}`): Direkter Zugriff auf `{target}` im geschützten Projekt `{}` (`{}`) ist ohne Ausnahme verweigert. {guidance}",
        area.mode.label(),
        area.name,
        area.root
    )
}
