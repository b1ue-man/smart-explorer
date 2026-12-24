use std::io;

use crate::vfs::BackendHandle;

pub(super) fn join_path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else if parent == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", parent.trim_end_matches('/'), name)
    }
}

pub(in crate::daemon) fn validate_backend_destination(
    backend: &BackendHandle,
    path: &str,
) -> io::Result<()> {
    for ancestor in backend_ancestors(path)? {
        match backend.stat(&ancestor) {
            Ok(metadata) if metadata.is_symlink => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!("daemon tree destination ancestor is link-like: {ancestor}"),
                ));
            }
            Ok(metadata) if !metadata.is_dir => {
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    format!("daemon tree destination ancestor is not a directory: {ancestor}"),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

pub(super) fn require_plain_backend_directory(
    backend: &BackendHandle,
    path: &str,
) -> io::Result<()> {
    let metadata = backend.stat(path)?;
    if metadata.is_symlink || !metadata.is_dir {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("daemon tree destination is not a plain directory: {path}"),
        ));
    }
    Ok(())
}

pub(super) fn validate_backend_file_destination(
    backend: &BackendHandle,
    path: &str,
) -> io::Result<()> {
    match backend.stat(path) {
        Ok(metadata) if metadata.is_dir || metadata.is_symlink => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "daemon tree file destination is a directory or link-like entry",
        )),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(super) fn backend_ancestors(path: &str) -> io::Result<Vec<String>> {
    let unc = path.starts_with("//") && !path.starts_with("///");
    let absolute = path.starts_with('/') && !unc;
    let bytes = path.as_bytes();
    let drive_prefixed =
        bytes.get(1) == Some(&b':') && bytes.first().is_some_and(u8::is_ascii_alphabetic);
    let drive_absolute = drive_prefixed && bytes.get(2) == Some(&b'/');
    if drive_prefixed && !drive_absolute {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "daemon tree destination uses a drive-relative path",
        ));
    }
    let mut current = if absolute { "/" } else { "" }.to_string();
    let mut ancestors = if absolute {
        vec!["/".to_string()]
    } else {
        Vec::new()
    };
    for (index, component) in path
        .split('/')
        .filter(|component| !component.is_empty())
        .enumerate()
    {
        if matches!(component, "." | "..") || component.contains('\\') || component.contains('\0') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "daemon tree destination contains an unsafe path component",
            ));
        }
        if drive_absolute && index == 0 {
            current = format!("{component}/");
        } else if unc && index == 0 {
            current = format!("//{component}");
            continue;
        } else {
            current = join_path(&current, component);
        }
        ancestors.push(current.clone());
    }
    if ancestors.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "daemon tree destination root is empty",
        ));
    }
    Ok(ancestors)
}
