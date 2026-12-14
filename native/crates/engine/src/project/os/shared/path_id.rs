//! Single Engine-OS path identity & resolution primitive (plan T1-09, R2-I).
//!
//! Shared by `project`, `masks`, `mcp/mask_layer_guard` and `cli/hook_paths_resolve`
//! so there is only ONE link-aware component resolver in the repository:
//! - Never collapses `..` before resolving preceding symlinks/junctions.
//! - Resolves relative symlink targets against the link's own parent directory.
//! - Distinguishes new children below an existing/resolved folder (`L/new.rs`),
//!   dangling symlinks (`L -> ../P/missing`, whose target is still returned and
//!   checked!), and unresolvable errors (`SymlinkLoop`, `PermissionDenied`,
//!   ambiguous Windows device paths `\\.\...` / `\??\...`).
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use crate::project::core::protect::{lexical_overlaps, lexical_within, AccessReach};
use crate::project::os::platform;

/// Maximum symlink hops followed before reporting a loop (POSIX `SYMLOOP_MAX`).
const MAX_SYMLINK_HOPS: usize = 40;

/// Result of resolving an absolute or base-relative local path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveOutcome {
    /// Cleanly resolved up to its deepest existing component (or dangling link).
    Resolved(ResolvedPath),
    /// Cannot be trusted as safe for a write target (symlink loop, permission
    /// error while traversing, or ambiguous device path).
    Unresolved { lexical: PathBuf, reason: String },
}

/// Resolved path carrying both lexical and canonical representations plus any
/// dangling symlink target that must still be checked against protected roots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPath {
    /// Lexical path (with base joined and `~` expanded, before symlink chasing).
    pub lexical: PathBuf,
    /// Link-resolved path with non-existent suffix appended cleanly.
    pub canonical: PathBuf,
    /// When a symlink existed whose target did not exist, the resolved lexical
    /// path through that dangling link (so `L -> ../P/new` is still caught!).
    pub dangling_target: Option<PathBuf>,
}

impl ResolvedPath {
    /// Every normalized string representation that must be checked against
    /// protected roots and control planes.
    pub fn forms(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(3);
        let push = |out: &mut Vec<String>, p: &Path| {
            let s = plain_path(p).to_string_lossy().into_owned();
            if !out.contains(&s) {
                out.push(s);
            }
        };
        push(&mut out, &self.canonical);
        push(&mut out, &self.lexical);
        if let Some(d) = &self.dangling_target {
            push(&mut out, d);
        }
        out
    }
}

/// Strips Windows `\\?\C:\...` and `\\?\UNC\server\share\...` verbatim prefixes
/// while preserving drive/UNC identity and leaving other device prefixes intact.
pub fn plain_path(path: &Path) -> PathBuf {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return path.to_path_buf();
    };
    let head = match prefix.kind() {
        Prefix::VerbatimDisk(letter) => format!("{}:", char::from(letter)),
        Prefix::VerbatimUNC(server, share) => format!(
            r"\\{}\{}",
            server.to_string_lossy(),
            share.to_string_lossy()
        ),
        _ => return path.to_path_buf(),
    };
    let mut plain = PathBuf::from(format!("{head}\\"));
    plain.extend(components.filter(|part| !matches!(part, Component::RootDir)));
    plain
}

/// Whether `path` uses an opaque Windows device prefix (`\\.\...`, `\??\...`,
/// `\\?\GLOBALROOT\...`, `\\?\Volume{...}`) that cannot be safely matched by
/// ordinary path comparison.
pub fn is_ambiguous_device_path(raw: &str) -> bool {
    let unified = raw.replace('\\', "/");
    if unified.starts_with("//./") || unified.starts_with("/??/") {
        return true;
    }
    if let Some(rest) = unified.strip_prefix("//?/") {
        let lower = rest.to_ascii_lowercase();
        let is_disk = rest.len() >= 2
            && rest.as_bytes()[0].is_ascii_alphabetic()
            && rest.as_bytes()[1] == b':';
        let is_unc = lower.starts_with("unc/");
        if !is_disk && !is_unc {
            return true;
        }
    }
    false
}

/// Expands leading `~` or `~/...` against the current user's home directory.
pub fn expand_tilde(raw: &str) -> PathBuf {
    if raw == "~" {
        if let Some(home) = crate::support_dirs::home_dir() {
            return home;
        }
    } else if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = crate::support_dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(raw)
}

/// Resolves `raw` relative to an optional absolute `base` (when `raw` is not
/// itself absolute) by chasing every existing symlink/junction component-by-component
/// BEFORE collapsing any `..` segment.
pub fn resolve_path(raw: &str, base: Option<&Path>, expand_home: bool) -> ResolveOutcome {
    if is_ambiguous_device_path(raw) {
        return ResolveOutcome::Unresolved {
            lexical: PathBuf::from(raw),
            reason: format!("Unklarer Gerätepfad `{raw}` kann nicht sicher geprüft werden."),
        };
    }
    let expanded = if expand_home {
        expand_tilde(raw)
    } else {
        PathBuf::from(raw)
    };
    let combined = if expanded.is_absolute() {
        expanded
    } else if let Some(base) = base {
        base.join(&expanded)
    } else {
        return ResolveOutcome::Unresolved {
            lexical: expanded,
            reason: format!("Relativer Pfad `{raw}` ohne verlässliches Ausgangsverzeichnis."),
        };
    };
    resolve_absolute(&combined)
}

/// Component-by-component symlink-aware resolution of an absolute `path`.
pub fn resolve_absolute(path: &Path) -> ResolveOutcome {
    let raw_str = path.to_string_lossy();
    if is_ambiguous_device_path(&raw_str) {
        return ResolveOutcome::Unresolved {
            lexical: path.to_path_buf(),
            reason: format!("Unklarer Gerätepfad `{raw_str}`."),
        };
    }
    let lexical = lexical_normalize_preserving_root(path);
    let mut queue: VecDeque<OsString> = VecDeque::new();
    let mut current = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => current.push(p.as_os_str()),
            Component::RootDir => current.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => queue.push_back(OsString::from("..")),
            Component::Normal(seg) => queue.push_back(seg.to_os_string()),
        }
    }
    if current.as_os_str().is_empty() {
        return ResolveOutcome::Unresolved {
            lexical,
            reason: format!("Pfad `{}` ist nicht absolut.", path.display()),
        };
    }

    let mut hops = 0usize;
    let mut existing = true;
    let mut dangling = false;
    while let Some(seg) = queue.pop_front() {
        if seg == ".." {
            current.pop();
            continue;
        }
        let next = current.join(&seg);
        if !existing {
            current = next;
            continue;
        }
        match std::fs::symlink_metadata(&next) {
            Ok(meta) if meta.file_type().is_symlink() || is_reparse_junction(&meta) => {
                hops += 1;
                if hops > MAX_SYMLINK_HOPS {
                    return ResolveOutcome::Unresolved {
                        lexical,
                        reason: format!(
                            "Symlink-Schleife bei `{}` (mehr als {MAX_SYMLINK_HOPS} Sprünge).",
                            next.display()
                        ),
                    };
                }
                let target = match std::fs::read_link(&next) {
                    Ok(target) => target,
                    Err(error) => {
                        return ResolveOutcome::Unresolved {
                            lexical,
                            reason: format!("Link `{}` nicht lesbar: {error}", next.display()),
                        };
                    }
                };
                if is_ambiguous_device_path(&target.to_string_lossy()) {
                    return ResolveOutcome::Unresolved {
                        lexical,
                        reason: format!(
                            "Link `{}` verweist auf unklaren Gerätepfad.",
                            next.display()
                        ),
                    };
                }
                // Check whether the immediate target (relative to `current`) exists;
                // if not, continue chasing lexically so a dangling symlink into a
                // protected root (`L -> ../P/missing`) is still caught!
                let resolved_link = if target.is_absolute() {
                    target
                } else {
                    current.join(&target)
                };
                if std::fs::symlink_metadata(&resolved_link).is_err() {
                    dangling = true;
                }
                let mut prepend: Vec<OsString> = Vec::new();
                if resolved_link.is_absolute() {
                    current = PathBuf::new();
                    for c in resolved_link.components() {
                        match c {
                            Component::Prefix(p) => current.push(p.as_os_str()),
                            Component::RootDir => current.push(c.as_os_str()),
                            Component::CurDir => {}
                            Component::ParentDir => prepend.push(OsString::from("..")),
                            Component::Normal(s) => prepend.push(s.to_os_string()),
                        }
                    }
                } else {
                    for c in resolved_link.components() {
                        match c {
                            Component::CurDir => {}
                            Component::ParentDir => prepend.push(OsString::from("..")),
                            Component::Normal(s) => prepend.push(s.to_os_string()),
                            Component::Prefix(_) | Component::RootDir => {}
                        }
                    }
                }
                for item in prepend.into_iter().rev() {
                    queue.push_front(item);
                }
            }
            Ok(_) => {
                current = next;
            }
            Err(error) if is_missing_path_error(&error) => {
                existing = false;
                current = next;
            }
            Err(error) => {
                return ResolveOutcome::Unresolved {
                    lexical,
                    reason: format!("Pfad `{}` nicht auflösbar: {error}", next.display()),
                };
            }
        }
    }

    // For an existing resolved path, also canonicalize the deepest existing
    // prefix to normalize OS casing / mount paths (e.g. Windows 8.3 short names).
    let canonical = canonicalize_deepest_existing(&current);
    let dangling_target = dangling.then(|| plain_path(&canonical));
    ResolveOutcome::Resolved(ResolvedPath {
        lexical: plain_path(&lexical),
        canonical: plain_path(&canonical),
        dangling_target,
    })
}

/// Best-effort adapter preserving the `PathBuf` signature of the 4 former
/// duplicate resolvers (`store::resolve_existing`, `masks::guarded::resolve_existing`,
/// `mcp/mask_layer_guard::effective`, `cli/hook_paths_resolve::resolve_links`).
pub fn resolve_best_effort(path: &Path) -> PathBuf {
    if !path.is_absolute() {
        return canonicalize_deepest_existing(path);
    }
    match resolve_absolute(path) {
        ResolveOutcome::Resolved(resolved) => resolved.canonical,
        ResolveOutcome::Unresolved { .. } => canonicalize_deepest_existing(path),
    }
}

/// Component-wise check whether `inner` lies within `outer` on the current platform.
pub fn path_within(inner: &Path, outer: &Path) -> bool {
    let fold = platform::fold_case();
    lexical_within(
        &plain_path(inner).to_string_lossy(),
        &plain_path(outer).to_string_lossy(),
        fold,
    )
}

/// Component-wise overlap check according to `reach` on the current platform.
pub fn path_overlaps(target: &Path, protected: &Path, reach: AccessReach) -> bool {
    let fold = platform::fold_case();
    lexical_overlaps(
        &plain_path(target).to_string_lossy(),
        &plain_path(protected).to_string_lossy(),
        reach,
        fold,
    )
}

fn canonicalize_deepest_existing(path: &Path) -> PathBuf {
    let mut missing: Vec<OsString> = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(resolved) = std::fs::canonicalize(&current) {
            let mut out = resolved;
            for part in missing.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (current.file_name().map(OsString::from), current.parent()) {
            (Some(name), Some(parent)) => {
                missing.push(name);
                current = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

fn lexical_normalize_preserving_root(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(p) => out.push(p.as_os_str()),
            Component::RootDir => out.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(seg) => out.push(seg),
        }
    }
    out
}

fn is_missing_path_error(error: &io::Error) -> bool {
    if error.kind() == io::ErrorKind::NotFound {
        return true;
    }
    // `ENOTDIR` on Unix (e.g. `existing_file/child`) means the child does not exist.
    #[cfg(unix)]
    if error.raw_os_error() == Some(libc::ENOTDIR) {
        return true;
    }
    false
}

#[cfg(windows)]
fn is_reparse_junction(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_junction(_meta: &std::fs::Metadata) -> bool {
    false
}
