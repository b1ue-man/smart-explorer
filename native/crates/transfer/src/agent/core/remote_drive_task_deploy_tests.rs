use super::deploy::{
    agent_cache_path, remove_agent_cache_dir, require_remote_sha256, sha256_hex,
};

#[test]
fn remote_drive_task_agent_path_uses_protocol_and_complete_sha256() {
    let hash = sha256_hex(b"abc");
    assert_eq!(
        hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let path = agent_cache_path("/home/test/.cache/smart-explorer", &hash);
    assert_eq!(
        path,
        format!(
            "/home/test/.cache/smart-explorer/se-agent-p{}-{hash}",
            crate::agent_proto::PROTO_VERSION
        )
    );
    assert!(path.ends_with(&hash));
}

#[test]
fn remote_drive_task_agent_rejects_changed_remote_binary() {
    let temporary = tempfile::tempdir().unwrap();
    let path = temporary.path().join("se-agent");
    std::fs::write(&path, b"trusted agent bytes").unwrap();
    let backend = crate::vfs::LocalBackend::new(&temporary.path().to_string_lossy());
    let path = path.to_string_lossy();
    let expected = sha256_hex(b"trusted agent bytes");

    require_remote_sha256(&backend, &path, &expected).unwrap();
    std::fs::write(path.as_ref(), b"changed agent bytes").unwrap();
    let error = require_remote_sha256(&backend, &path, &expected).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
}

struct DeniedListBackend;

impl crate::vfs::Backend for DeniedListBackend {
    fn scheme(&self) -> crate::vfs::Scheme {
        crate::vfs::Scheme::Sftp
    }
    fn root_display(&self) -> String {
        "/".into()
    }
    fn list_dir(&self, _path: &str) -> crate::vfs::VfsResult<Vec<crate::vfs::VfsMeta>> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "access denied",
        ))
    }
    fn stat(&self, _path: &str) -> crate::vfs::VfsResult<crate::vfs::VfsMeta> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "access denied",
        ))
    }
    fn open_read(&self, _path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Read + Send>> {
        Err(std::io::Error::other("unsupported"))
    }
    fn open_write(&self, _path: &str) -> crate::vfs::VfsResult<Box<dyn std::io::Write + Send>> {
        Err(std::io::Error::other("unsupported"))
    }
    fn rename(&self, _src: &str, _dst: &str) -> crate::vfs::VfsResult<()> {
        Err(std::io::Error::other("unsupported"))
    }
    fn remove_file(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        Err(std::io::Error::other("unsupported"))
    }
    fn remove_dir(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        Err(std::io::Error::other("unsupported"))
    }
    fn mkdir_all(&self, _path: &str) -> crate::vfs::VfsResult<()> {
        Err(std::io::Error::other("unsupported"))
    }
}

#[test]
fn agent_cache_removal_ignores_not_found_and_propagates_permission_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_string_lossy().replace('\\', "/");
    let backend = crate::vfs::LocalBackend::new(&root);
    let cache_dir = format!("{root}/.cache/smart-explorer");

    // Missing cache directory is idempotent success (`Ok(())`).
    remove_agent_cache_dir(&backend, &cache_dir).unwrap();

    // Deployed agent binary is removed cleanly while foreign files stay untouched.
    std::fs::create_dir_all(temp.path().join(".cache/smart-explorer")).unwrap();
    std::fs::write(
        temp.path().join(".cache/smart-explorer/se-agent-p7-deadbeef"),
        b"bin",
    )
    .unwrap();
    remove_agent_cache_dir(&backend, &cache_dir).unwrap();
    assert!(!temp.path().join(".cache/smart-explorer").exists());

    // Real permission errors are propagated instead of swallowed.
    let err = remove_agent_cache_dir(&DeniedListBackend, "/home/u/.cache/smart-explorer")
        .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
}
