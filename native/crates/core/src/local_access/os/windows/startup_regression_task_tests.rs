//! Real existing Windows data: a protected DACL's owner is accepted only for the
//! effective user or the default owner. The repair test of this file moved to
//! daemon/os/shared/startup_regression_task_access_tests.rs (plan D13).
use super::*;

#[test]
fn startup_regression_task_only_effective_user_or_default_owner_is_accepted() {
    use windows_sys::Win32::Security::{CreateWellKnownSid, WinWorldSid};
    let security = PrivateSecurity::new(true).unwrap();
    assert!(security.accepts_owner(security.sid()));
    let default_owner = unsafe { (*(security.default_owner.as_ptr().cast::<TOKEN_OWNER>())).Owner };
    assert!(security.accepts_owner(default_owner));
    let mut sid = [0u64; 16];
    let mut bytes = std::mem::size_of_val(&sid) as u32;
    win(unsafe {
        CreateWellKnownSid(
            WinWorldSid,
            std::ptr::null_mut(),
            sid.as_mut_ptr().cast(),
            &mut bytes,
        )
    })
    .unwrap();
    assert!(!security.accepts_owner(sid.as_mut_ptr().cast()));
    assert!(!security.accepts_owner(std::ptr::null_mut()));
}

#[test]
fn private_objects_accept_data_reparse_points_and_reject_junctions() {
    let dir = tempfile::tempdir().unwrap();
    let real_dir = dir.path().join("real_dir");
    crate::support_dirs::ensure_private_dir(&real_dir).unwrap();

    // Directory junction (name-surrogate reparse point) must still be refused.
    let junction = dir.path().join("junction_dir");
    let mklink = std::process::Command::new("cmd.exe")
        .args(["/c", "mklink", "/J"])
        .arg(&junction)
        .arg(&real_dir)
        .output()
        .unwrap();
    assert!(mklink.status.success(), "mklink /J failed");
    assert_eq!(
        crate::support_dirs::ensure_private_dir(&junction)
            .unwrap_err()
            .kind(),
        io::ErrorKind::PermissionDenied
    );
    let _ = std::fs::remove_dir(&junction);

    // Private file remains readable and updatable even when WOF data compression
    // attaches `FILE_ATTRIBUTE_REPARSE_POINT` (`IO_REPARSE_TAG_WOF`). Use a
    // non-resident (>4 KiB) payload with `/f` so NTFS actually attaches WOF.
    let secret_path = real_dir.join("wof_config.txt");
    let payload = "compact-os-ok\n".repeat(1024);
    crate::support_dirs::write_private_atomic(&secret_path, payload.as_bytes()).unwrap();
    let _ = std::process::Command::new("compact.exe")
        .args(["/c", "/f", "/exe:xpress4k"])
        .arg(&secret_path)
        .output();
    assert_eq!(
        crate::support_dirs::read_private_text(&secret_path, 64 * 1024).unwrap(),
        payload
    );
    let rw = crate::support_dirs::open_private_file_rw(&secret_path).unwrap();
    drop(rw);
    crate::support_dirs::write_private_atomic(&secret_path, b"compact-os-v2").unwrap();
    assert_eq!(
        crate::support_dirs::read_private_text(&secret_path, 1024).unwrap(),
        "compact-os-v2"
    );
}
