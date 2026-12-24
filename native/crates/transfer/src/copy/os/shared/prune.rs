//! After a move, the source folders that became empty are removed, deepest
//! first, never outside the selected folders and never a folder that still
//! holds anything (a file that could not be moved keeps its folders).
use std::collections::HashSet;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Reported cleanup problems per move (the rest is counted by the caller's
/// issue log anyway).
const MAX_PRUNE_ERRORS: usize = 100;

/// Removes the empty ones among `directories` that lie inside one of the
/// selected folders `roots`.
pub fn prune_empty_dirs(
    roots: &[PathBuf],
    directories: &[PathBuf],
) -> Vec<(String, String)> {
    let normalized_roots: Vec<PathBuf> = roots
        .iter()
        .filter_map(|root| lexical_normalized(root).ok())
        .filter(|root| is_plain_existing_dir(root))
        .collect();
    if normalized_roots.is_empty() {
        return Vec::new();
    }
    let mut candidates: Vec<(usize, PathBuf, PathBuf)> = Vec::new();
    let mut seen = HashSet::new();
    for directory in directories {
        let Ok(normalized) = lexical_normalized(directory) else {
            continue;
        };
        if !seen.insert(normalized.clone()) {
            continue;
        }
        if let Some((root_idx, rel)) = normalized_roots.iter().enumerate().find_map(|(idx, root)| {
            let rel = normalized.strip_prefix(root).ok()?;
            rel.components()
                .all(|comp| matches!(comp, Component::Normal(_)))
                .then(|| (idx, rel.to_path_buf()))
        }) {
            candidates.push((root_idx, rel, normalized));
        }
    }
    candidates.sort_by_key(|(_, _, path)| std::cmp::Reverse(path.components().count()));
    let mut errors = Vec::new();
    for (root_idx, rel, directory) in candidates {
        let root = &normalized_roots[root_idx];
        match verify_plain_confined_target(root, &rel, &directory) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) => {
                if errors.len() < MAX_PRUNE_ERRORS {
                    errors.push((directory.to_string_lossy().into_owned(), error.to_string()));
                }
                continue;
            }
        }
        match std::fs::remove_dir(&directory) {
            Ok(()) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
                ) => {}
            Err(error) if errors.len() < MAX_PRUNE_ERRORS => {
                errors.push((directory.to_string_lossy().into_owned(), error.to_string()));
            }
            Err(_) => {}
        }
    }
    errors
}

fn is_plain_existing_dir(path: &Path) -> bool {
    crate::local_access::symlink_metadata(path)
        .map(|meta| meta.is_dir() && !crate::local_access::metadata_is_link_like(path, &meta))
        .unwrap_or(false)
}

/// Walks every component from `root` down `rel` without following links or
/// redirecting reparse points, and confirms canonical containment.
/// Returns `Ok(false)` when a component no longer exists or is link-like.
fn verify_plain_confined_target(root: &Path, rel: &Path, target: &Path) -> io::Result<bool> {
    if !is_plain_existing_dir(root) {
        return Ok(false);
    }
    let mut current = root.to_path_buf();
    for component in rel.components() {
        let Component::Normal(part) = component else {
            return Ok(false);
        };
        current.push(part);
        match crate::local_access::symlink_metadata(&current) {
            Ok(meta) => {
                if !meta.is_dir() || crate::local_access::metadata_is_link_like(&current, &meta) {
                    return Ok(false);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    let canonical_root = match std::fs::canonicalize(root) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    let canonical_target = match std::fs::canonicalize(target) {
        Ok(path) => path,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if !canonical_target.starts_with(&canonical_root) {
        return Ok(false);
    }
    Ok(is_plain_existing_dir(target))
}

fn lexical_normalized(path: &Path) -> io::Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(std::path::MAIN_SEPARATOR_STR),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "path escapes filesystem root",
                    ));
                }
            }
            Component::Normal(name) => normalized.push(name),
        }
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pruning_never_crosses_an_explicit_directory_root() {
        let base = std::env::temp_dir().join(format!("se_prune_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let selected = base.join("selected/child");
        let unrelated = base.join("unrelated/child");
        std::fs::create_dir_all(&selected).unwrap();
        std::fs::create_dir_all(&unrelated).unwrap();
        let errors = prune_empty_dirs(
            &[base.join("selected")],
            &[
                unrelated.clone(),
                base.join("unrelated"),
                base.join("selected/../unrelated/child"),
                base.join("selected/../unrelated"),
                selected.clone(),
            ],
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert!(unrelated.exists());
        assert!(
            !selected.exists(),
            "an empty folder inside the selection goes"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn pruning_refuses_dotdot_and_symlinked_subdirectories() {
        use std::os::unix::fs::symlink;

        let base = std::env::temp_dir().join(format!(
            "se_prune_links_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let selected = base.join("selected");
        let plain_empty = selected.join("plain_empty");
        let outside = base.join("outside");
        let outside_empty = outside.join("empty_victim");
        std::fs::create_dir_all(&plain_empty).unwrap();
        std::fs::create_dir_all(&outside_empty).unwrap();
        let link = selected.join("bridge");
        symlink(&outside, &link).unwrap();

        let errors = prune_empty_dirs(
            &[selected.clone()],
            &[
                selected.join("../outside/empty_victim"),
                link.join("empty_victim"),
                link.clone(),
                plain_empty.clone(),
            ],
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert!(outside_empty.exists(), "external folder behind symlink stays");
        assert!(
            crate::local_access::symlink_metadata(&link).is_ok(),
            "symlink itself is not removed by prune_empty_dirs"
        );
        assert!(!plain_empty.exists(), "plain empty folder inside root is pruned");
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_dir_all(&base);
    }
}
