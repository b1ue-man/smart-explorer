//! Read-only write-permission check for shared Linux installations.
use std::path::Path;

#[cfg(target_os = "android")]
pub fn can_update_installation(_root: &Path) -> bool {
    false
}

/// Whether the running OS account may modify `root` and its managed update
/// directories (`mcp/`, `versions/` if present), without mutating anything.
#[cfg(not(target_os = "android"))]
pub fn can_update_installation(root: &Path) -> bool {
    dir_writable_by_account(root)
        && sub_writable_if_present(&root.join("mcp"))
        && sub_writable_if_present(&root.join("versions"))
}

#[cfg(not(target_os = "android"))]
fn sub_writable_if_present(dir: &Path) -> bool {
    match std::fs::symlink_metadata(dir) {
        Ok(_) => dir_writable_by_account(dir),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

#[cfg(not(target_os = "android"))]
fn dir_writable_by_account(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;

    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return false;
    }
    let Ok(c_path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    if unsafe { libc::faccessat(libc::AT_FDCWD, c_path.as_ptr(), libc::W_OK, libc::AT_EACCESS) }
        != 0
    {
        return false;
    }
    let euid = unsafe { libc::geteuid() };
    if euid == 0 {
        // Root bypasses DAC_OVERRIDE on mode 0555 and foreign-owned dirs;
        // require matching ownership and owner-write bit.
        return meta.uid() == 0 && (meta.mode() & 0o200 != 0);
    }
    true
}

#[cfg(all(test, not(target_os = "android")))]
mod tests {
    use super::can_update_installation;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn update_ghost_safety_task_linux_write_gate_checks_owner_and_mode() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(can_update_installation(dir.path()));

        let mcp = dir.path().join("mcp");
        std::fs::create_dir(&mcp).unwrap();
        std::fs::set_permissions(&mcp, std::fs::Permissions::from_mode(0o555)).unwrap();
        assert!(
            !can_update_installation(dir.path()),
            "read-only mcp/ subdir must fail write gate"
        );
        std::fs::set_permissions(&mcp, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(can_update_installation(dir.path()));

        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        assert!(
            !can_update_installation(dir.path()),
            "read-only install root must fail write gate"
        );
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}
