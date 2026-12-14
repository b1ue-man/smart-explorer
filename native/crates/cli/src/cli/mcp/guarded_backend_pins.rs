//! Handle-bound parent descent, pending-stage pinning, and path-prefix
//! utilities for `GuardedBackend` (Tor 2 R2-2, R3-02, R4-01, R4-03, R4-13).
//!
//! Lifetime invariant (`R4-13`):
//! - Only directories with at least one in-flight staged file hold a pinned
//!   `ConfinedDirectory` descriptor in `pinned_parents`.
//! - Active pins are NEVER evicted while a stage is still pending.
//! - As soon as the last pending stage in a directory is promoted, renamed,
//!   replaced, discarded, or removed (or if stage creation fails), the pin is
//!   removed and its OS directory handle is closed immediately.
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::{AnchoredDir, GuardedBackend};
use crate::local_access::ConfinedDirectory;
use crate::vfs::VfsResult;

pub(super) struct PinEntry {
    pub(super) handle: ConfinedDirectory,
    pub(super) identity: String,
    pub(super) pending_stages: BTreeSet<String>,
}

pub(super) type PinMap = Arc<Mutex<BTreeMap<String, PinEntry>>>;

impl GuardedBackend {
    /// Descends from retained `anchor` to the concrete immediate parent of
    /// `stage_path`, verifies any existing pin, registers `stage_path` as an
    /// active pending stage, and returns `(pinned_handle, exact_parent_prefix)`
    /// (Tor 2 R3-02, R4-01, R4-13).
    pub(super) fn pin_stage_parent(
        &self,
        anchor: &AnchoredDir,
        stage_path: &str,
    ) -> VfsResult<(ConfinedDirectory, String)> {
        let (parent_exact, parent_key) = parent_prefix_of(stage_path)?;
        let dir = descend_retained(anchor, &parent_exact)?;
        let live_id = dir.identity()?;
        let stage_key = pin_key(stage_path);
        let mut pins = self
            .pinned_parents
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = pins.get_mut(&parent_key) {
            let held_id = entry.handle.identity()?;
            if live_id != entry.identity || held_id != entry.identity {
                return Err(swapped_err(&parent_exact));
            }
            entry.pending_stages.insert(stage_key);
            return Ok((entry.handle.clone(), parent_exact));
        }
        let mut pending_stages = BTreeSet::new();
        pending_stages.insert(stage_key);
        pins.insert(
            parent_key,
            PinEntry {
                handle: dir.clone(),
                identity: live_id,
                pending_stages,
            },
        );
        Ok((dir, parent_exact))
    }

    /// Descends from retained `anchor` to the concrete immediate parent of
    /// `path`, verifying against any active pin for that parent WITHOUT adding
    /// a new long-lived pin (Tor 2 R4-13).
    pub(super) fn open_verified_parent(
        &self,
        anchor: &AnchoredDir,
        path: &str,
    ) -> VfsResult<(ConfinedDirectory, String)> {
        let (parent_exact, parent_key) = parent_prefix_of(path)?;
        let dir = descend_retained(anchor, &parent_exact)?;
        let live_id = dir.identity()?;
        let pins = self
            .pinned_parents
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = pins.get(&parent_key) {
            let held_id = entry.handle.identity()?;
            if live_id != entry.identity || held_id != entry.identity {
                return Err(swapped_err(&parent_exact));
            }
            return Ok((entry.handle.clone(), parent_exact));
        }
        Ok((dir, parent_exact))
    }

    /// Walks downward component-by-component from `anchor.binding.parent_handle`
    /// along `path`, stopping ONLY at `io::ErrorKind::NotFound` (propagating
    /// symlinks, `PermissionDenied`, `NotADirectory`, etc. immediately!) and
    /// verifying against any active pin on the deepest existing ancestor
    /// (Tor 2 R4-03).
    pub(super) fn open_deepest_existing_ancestor(
        &self,
        anchor: &AnchoredDir,
        path: &str,
    ) -> VfsResult<(ConfinedDirectory, String)> {
        let (anchor_exact, segs) = split_anchor_and_relative(&anchor.prefix, path)?;
        let mut cur = anchor.binding.parent_handle.clone();
        let mut cur_exact = anchor_exact;
        for seg in segs {
            match cur.child(OsStr::new(&seg)) {
                Ok(child) => {
                    cur = child;
                    cur_exact = join_exact(&cur_exact, &seg);
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) => return Err(e),
            }
        }
        let live_id = cur.identity()?;
        let key = pin_key(&cur_exact);
        let pins = self
            .pinned_parents
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = pins.get(&key) {
            let held_id = entry.handle.identity()?;
            if live_id != entry.identity || held_id != entry.identity {
                return Err(swapped_err(&cur_exact));
            }
            return Ok((entry.handle.clone(), cur_exact));
        }
        Ok((cur, cur_exact))
    }

    /// Releases `stage_path` from its parent's pending-stage set, closing the
    /// pinned directory descriptor immediately once no pending stages remain
    /// in that parent (Tor 2 R4-13).
    pub(super) fn release_stage_pin(&self, stage_path: &str) {
        let Ok((_, parent_key)) = parent_prefix_of(stage_path) else {
            return;
        };
        let stage_key = pin_key(stage_path);
        let mut pins = self
            .pinned_parents
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = pins.get_mut(&parent_key) {
            entry.pending_stages.remove(&stage_key);
            if entry.pending_stages.is_empty() {
                pins.remove(&parent_key);
            }
        }
    }
}

pub(super) fn same_parent_key(a: &str, b: &str) -> bool {
    match (parent_prefix_of(a), parent_prefix_of(b)) {
        (Ok((_, ka)), Ok((_, kb))) => ka == kb,
        _ => false,
    }
}

pub(super) fn descend_retained(
    anchor: &AnchoredDir,
    target_dir: &str,
) -> VfsResult<ConfinedDirectory> {
    let (_, segs) = split_anchor_and_relative(&anchor.prefix, target_dir)?;
    let mut cur = anchor.binding.parent_handle.clone();
    for seg in segs {
        cur = cur.child(OsStr::new(&seg))?;
    }
    Ok(cur)
}

/// Splits `path` into `(exact_parent_for_vfs, normalized_pin_key)`, preserving
/// exact VFS casing on Windows and literal backslashes on Unix.
pub(super) fn parent_prefix_of(path: &str) -> VfsResult<(String, String)> {
    let fold = crate::project::fold_case();
    let trimmed = if fold {
        let t = path.trim_end_matches(['/', '\\']);
        if t.len() == 2 && t.as_bytes()[1] == b':' {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Smart Explorer Projektschutz: Laufwerkswurzel `{path}` hat keinen Elternordner."),
            ));
        }
        t
    } else {
        path.trim_end_matches('/')
    };
    let sep_pos = if fold {
        trimmed.rfind(['/', '\\'])
    } else {
        trimmed.rfind('/')
    };
    let Some(pos) = sep_pos else {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "Smart Explorer Projektschutz: Pfad `{path}` hat keinen absoluten Elternordner."
            ),
        ));
    };
    let exact = if pos == 0 {
        "/".to_string()
    } else if fold && pos == 2 && trimmed.as_bytes()[1] == b':' {
        format!("{}/", &trimmed[..2])
    } else {
        trimmed[..pos].to_string()
    };
    let key = pin_key(&exact);
    Ok((exact, key))
}

fn split_anchor_and_relative(
    anchor_prefix: &str,
    target: &str,
) -> VfsResult<(String, Vec<String>)> {
    let fold = crate::project::fold_case();
    let norm_a = if fold {
        anchor_prefix.replace('\\', "/")
    } else {
        anchor_prefix.to_string()
    };
    let norm_t = if fold {
        target.replace('\\', "/")
    } else {
        target.to_string()
    };
    if norm_a.starts_with('/') != norm_t.starts_with('/') {
        return Err(outside_anchor_err(target, anchor_prefix));
    }
    let a_segs: Vec<&str> = norm_a.split('/').filter(|s| !s.is_empty()).collect();
    let t_segs: Vec<&str> = norm_t.split('/').filter(|s| !s.is_empty()).collect();
    if t_segs.len() < a_segs.len() {
        return Err(outside_anchor_err(target, anchor_prefix));
    }
    for (a, t) in a_segs.iter().zip(t_segs.iter()) {
        let eq = if fold {
            a.eq_ignore_ascii_case(t)
        } else {
            a == t
        };
        if !eq {
            return Err(outside_anchor_err(target, anchor_prefix));
        }
    }
    let mut rel = Vec::with_capacity(t_segs.len() - a_segs.len());
    for seg in &t_segs[a_segs.len()..] {
        if *seg == "." || *seg == ".." || seg.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Smart Explorer Projektschutz: unzulässiger Pfadbestandteil beim Abstieg.",
            ));
        }
        rel.push((*seg).to_string());
    }
    let exact_anchor = if a_segs.is_empty() {
        "/".to_string()
    } else if norm_t.starts_with("//") {
        format!("//{}", t_segs[..a_segs.len()].join("/"))
    } else if norm_t.starts_with('/') {
        format!("/{}", t_segs[..a_segs.len()].join("/"))
    } else if fold && a_segs.len() == 1 && t_segs[0].len() == 2 && t_segs[0].as_bytes()[1] == b':' {
        format!("{}/", t_segs[0])
    } else {
        t_segs[..a_segs.len()].join("/")
    };
    Ok((exact_anchor, rel))
}

fn join_exact(base: &str, seg: &str) -> String {
    if base.ends_with('/') {
        format!("{base}{seg}")
    } else {
        format!("{base}/{seg}")
    }
}

fn pin_key(path: &str) -> String {
    let p = anchor_prefix(Path::new(path));
    if crate::project::fold_case() {
        p.to_lowercase()
    } else {
        p
    }
}

fn swapped_err(dir: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "Smart Explorer Projektschutz: Unterordner `{dir}` wurde zwischen Schritt und Veröffentlichung ausgetauscht."
        ),
    )
}

fn outside_anchor_err(target: &str, anchor: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "Smart Explorer Projektschutz: Ordner `{target}` liegt nicht unter gebundenem Anker `{anchor}`."
        ),
    )
}

pub(super) fn anchor_prefix(path: &Path) -> String {
    let fold = crate::project::fold_case();
    let raw = if fold {
        path.to_string_lossy().replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    };
    if raw == "/" {
        return "/".into();
    }
    if fold && raw.len() == 3 && raw.as_bytes()[1] == b':' && raw.ends_with('/') {
        return raw;
    }
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() && raw.starts_with('/') {
        "/".into()
    } else if fold && trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        format!("{trimmed}/")
    } else {
        trimmed.to_string()
    }
}

pub(super) fn prefix_matches(prefix: &str, path: &str) -> bool {
    let fold = crate::project::fold_case();
    let norm = if fold {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };
    if prefix == "/" {
        return norm.starts_with('/');
    }
    if fold && prefix.len() == 3 && prefix.as_bytes()[1] == b':' && prefix.ends_with('/') {
        let pl = norm.to_lowercase();
        let pre = prefix.to_lowercase();
        return pl.starts_with(&pre) || pl == pre.trim_end_matches('/');
    }
    let p = norm.trim_end_matches('/');
    if fold {
        let pl = p.to_lowercase();
        let pre = prefix.to_lowercase();
        pl == pre || pl.strip_prefix(&pre).is_some_and(|r| r.starts_with('/'))
    } else {
        p == prefix || p.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
    }
}
