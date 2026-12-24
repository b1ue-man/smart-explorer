use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::io::AsRawFd;

#[test]
fn review_task_private_objects_are_restrictive_before_data_is_written() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("private/child");
    ensure_directory(&directory).unwrap();
    assert_eq!(
        std::fs::metadata(&directory.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o7777,
        0o700
    );
    assert_eq!(
        std::fs::metadata(&directory).unwrap().permissions().mode() & 0o7777,
        0o700
    );
    let file = create_file(&directory.join("secret")).unwrap();
    assert_eq!(
        file.metadata().unwrap().permissions().mode() & 0o7777,
        0o600
    );
    assert_eq!(file.metadata().unwrap().len(), 0);
    assert_eq!(
        unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFL) } & libc::O_NONBLOCK,
        0,
        "create_file must clear O_NONBLOCK"
    );
    let reopened = open_file(&directory.join("secret"), false).unwrap();
    assert_eq!(
        unsafe { libc::fcntl(reopened.as_raw_fd(), libc::F_GETFL) } & libc::O_NONBLOCK,
        0,
        "open_file must clear O_NONBLOCK"
    );
    let lock_file = open_or_create_lock_file(&directory.join("store.lock")).unwrap();
    assert_eq!(
        lock_file.metadata().unwrap().permissions().mode() & 0o7777,
        0o600
    );
    assert_eq!(
        unsafe { libc::fcntl(lock_file.as_raw_fd(), libc::F_GETFL) } & libc::O_NONBLOCK,
        0,
        "open_or_create_lock_file must clear O_NONBLOCK"
    );
}

#[test]
fn review_task_private_objects_refuse_links_and_tighten_owned_old_modes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("old");
    std::fs::write(&path, b"private").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    let file = open_file(&path, false).unwrap();
    assert_eq!(
        file.metadata().unwrap().permissions().mode() & 0o7777,
        0o600
    );
    drop(file);
    symlink(&path, root.path().join("link")).unwrap();
    assert!(open_file(&root.path().join("link"), false).is_err());
    std::fs::hard_link(&path, root.path().join("hardlink")).unwrap();
    assert!(open_file(&path, false).is_err());
    assert!(create_file(&root.path().join("link")).is_err());
    let folder = root.path().join("folder");
    ensure_directory(&folder).unwrap();
    symlink(&folder, root.path().join("parent-link")).unwrap();
    assert!(create_file(&root.path().join("parent-link/secret")).is_err());
    // R1-1-SEC-009: intermediate symlinks on deeper private subpaths must also
    // be refused instead of followed via canonicalize(parent).
    assert!(ensure_directory(&root.path().join("parent-link/nested")).is_err());
    assert!(create_file(&root.path().join("parent-link/nested/secret")).is_err());
    assert!(!folder.join("nested").exists());
    ensure_directory(&folder.join("existing_sub")).unwrap();
    std::fs::write(folder.join("existing_sub/secret"), b"x").unwrap();
    assert!(open_file(&root.path().join("parent-link/existing_sub/secret"), false).is_err());
    let fifo = root.path().join("fifo");
    let name = std::ffi::CString::new(fifo.as_os_str().as_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(open_file(&fifo, false).is_err());
}
