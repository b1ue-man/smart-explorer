use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Refuses to copy or move the folder `src` to `target` when `target` is
/// `src` itself or lies below it, compared by real directory object identity
/// (resolving links and respecting per-directory filesystem case sensitivity).
pub fn validate_directory_target(src: &Path, target: &Path) -> io::Result<()> {
    let (src_base, src_missing) = split_existing_base(src)?;
    let (target_base, target_missing) = split_existing_base(target)?;
    let overlaps = if src_missing.is_empty() {
        target_base
            .ancestors()
            .any(|ancestor| same_existing_object(&src_base, ancestor))
    } else {
        same_existing_object(&src_base, &target_base)
            && target_missing.len() >= src_missing.len()
            && target_missing[..src_missing.len()] == src_missing[..]
    };
    if overlaps {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "cannot copy or move a directory into itself or its descendant: {} -> {}",
                src.display(),
                target.display()
            ),
        ));
    }
    Ok(())
}

/// The older per-file folder preparation (the engine's folder register does
/// this once per folder now); kept for the safety regression tests.
#[cfg(any(test, feature = "test-support"))]
pub(super) fn prepare_target_parent(root: &Path, target: &Path) -> io::Result<()> {
    let root = absolute_normalized(root)?;
    let target = absolute_normalized(target)?;
    let relative = target.strip_prefix(&root).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "destination escapes the selected root: {} is outside {}",
                target.display(),
                root.display()
            ),
        )
    })?;
    if relative.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "file destination cannot equal the selected destination directory",
        ));
    }

    ensure_plain_directory_tree(&root)?;
    let resolved_root = std::fs::canonicalize(&root)?;
    let parent_relative = relative.parent().unwrap_or_else(|| Path::new(""));
    let mut current = root.clone();
    for component in parent_relative.components() {
        let Component::Normal(name) = component else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "destination contains an unsafe path component",
            ));
        };
        current.push(name);
        ensure_plain_directory(&current)?;
        let resolved = std::fs::canonicalize(&current)?;
        if !resolved.starts_with(&resolved_root) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "destination ancestor resolves outside the selected root: {}",
                    current.display()
                ),
            ));
        }
    }

    match std::fs::symlink_metadata(&target) {
        Ok(metadata) if crate::local_access::metadata_is_link_like(&target, &metadata) => {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "destination is a link or reparse point: {}",
                    target.display()
                ),
            ))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(any(test, feature = "test-support"))]
fn ensure_plain_directory_tree(path: &Path) -> io::Result<()> {
    let mut current = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => current.push(prefix.as_os_str()),
            Component::RootDir => current.push(std::path::MAIN_SEPARATOR_STR),
            Component::Normal(name) => {
                current.push(name);
                ensure_plain_directory(&current)?;
            }
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "destination root contains a parent component",
                ))
            }
        }
    }
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
fn ensure_plain_directory(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => validate_plain_directory(path, &metadata),
        Err(error) if error.kind() == io::ErrorKind::NotFound => match std::fs::create_dir(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let metadata = std::fs::symlink_metadata(path)?;
                validate_plain_directory(path, &metadata)
            }
            Err(error) => Err(error),
        },
        Err(error) => Err(error),
    }
}

#[cfg(any(test, feature = "test-support"))]
fn validate_plain_directory(path: &Path, metadata: &std::fs::Metadata) -> io::Result<()> {
    if crate::local_access::metadata_is_link_like(path, metadata) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "destination ancestor is a link or reparse point: {}",
                path.display()
            ),
        ));
    }
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!(
                "destination ancestor is not a directory: {}",
                path.display()
            ),
        ));
    }
    Ok(())
}

fn absolute_normalized(path: &Path) -> io::Result<PathBuf> {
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
                        "path escapes its filesystem root",
                    ));
                }
            }
            Component::Normal(name) => normalized.push(name),
        }
    }
    Ok(normalized)
}

fn split_existing_base(path: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    let mut probe = absolute_normalized(path)?;
    let mut missing = Vec::new();
    while !probe.try_exists()? {
        let name = probe.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "path has no existing ancestor")
        })?;
        missing.push(name.to_os_string());
        probe = probe
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "path has no parent"))?
            .to_path_buf();
    }
    missing.reverse();
    let canonical = std::fs::canonicalize(probe)?;
    Ok((canonical, missing))
}

fn same_existing_object(left: &Path, right: &Path) -> bool {
    match (
        super::super::platform::path_identity(left),
        super::super::platform::path_identity(right),
    ) {
        (Ok(left_id), Ok(right_id))
            if left_id != Default::default() && right_id != Default::default() =>
        {
            left_id == right_id
        }
        _ => left == right,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_directory_target_compares_object_identity_and_preserves_distinct_cases() {
        let temp = tempfile::tempdir().unwrap();
        let src = temp.path().join("Build");
        std::fs::create_dir_all(&src).unwrap();

        assert!(validate_directory_target(&src, &src).is_err());
        assert!(validate_directory_target(&src, &src.join("nested/out")).is_err());
        assert!(validate_directory_target(&src, &temp.path().join("Build_other")).is_ok());

        // On case-sensitive filesystems (`Build` and `build` coexist as two
        // distinct directory objects), copying `Build` into `build` is valid.
        let lower = temp.path().join("build");
        if std::fs::create_dir(&lower).is_ok()
            && super::super::platform::path_identity(&src).ok()
                != super::super::platform::path_identity(&lower).ok()
        {
            assert!(validate_directory_target(&src, &lower).is_ok());
            assert!(validate_directory_target(&src, &lower.join("sub")).is_ok());
        }
    }

    #[cfg(unix)]
    #[test]
    fn selected_link_root_is_rejected_before_writing_outside() {
        use std::os::unix::fs::symlink;

        let base = std::env::temp_dir().join(format!(
            "se-copy-root-link-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let victim = base.join("victim");
        let root = base.join("selected");
        std::fs::create_dir_all(&victim).unwrap();
        symlink(&victim, &root).unwrap();
        assert!(prepare_target_parent(&root, &root.join("file.txt")).is_err());
        assert!(!victim.join("file.txt").exists());
        std::fs::remove_file(root).ok();
        std::fs::remove_dir_all(base).ok();
    }
}
