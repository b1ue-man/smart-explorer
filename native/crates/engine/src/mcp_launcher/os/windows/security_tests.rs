//! Actual isolated DACLs; no mutation of the runner's existing ancestors.
use super::super::package::{
    capability_of_container, container_of, current_family, nearest_packaged, ProcessFacts,
};
use super::*;

fn set_dacl(path: &Path, extra: &str) {
    let sid = sid_text(owner(path).unwrap().as_ptr() as _);
    let sddl = format!("D:P(A;OICI;FA;;;{sid})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA){extra}")
        .encode_utf16()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let mut descriptor = std::ptr::null_mut();
    assert_ne!(
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        },
        0
    );
    let descriptor = Descriptor(descriptor);
    let mut present = 0;
    let mut defaulted = 0;
    let mut acl = std::ptr::null_mut();
    assert_ne!(
        unsafe { GetSecurityDescriptorDacl(descriptor.0, &mut present, &mut acl, &mut defaulted) },
        0
    );
    assert_ne!(present, 0);
    assert_eq!(
        unsafe {
            SetNamedSecurityInfoW(
                wide(path).as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                acl,
                std::ptr::null_mut(),
            )
        },
        0
    );
}

#[test]
fn batches_p13_windows_ancestor_creation_rights_do_not_authorize_owned_file_mutation() {
    let root = tempfile::tempdir().unwrap();
    for grant in ["(A;;GW;;;BU)", "(A;;0x00000116;;;BU)"] {
        set_dacl(root.path(), grant);
        check_ancestor(root.path()).unwrap();
        let expected_owner = owner(root.path()).unwrap();
        assert!(check(root.path(), &expected_owner)
            .unwrap_err()
            .starts_with("runtime_acl_foreign_write_grant:"));
    }
    const REPLACING: u32 = 0x0000_0040 | 0x0001_0000 | 0x0004_0000 | 0x0008_0000;
    assert_eq!(file_rights(0x4000_0000) & REPLACING, 0);
    assert_eq!(file_rights(0x1000_0000) & REPLACING, REPLACING);

    // Grants that let a trustee replace this ancestor itself stay rejected.
    let replacing = tempfile::tempdir().unwrap();
    for grant in [
        "(A;;0x00000040;;;BU)",
        "(A;;SD;;;BU)",
        "(A;;WD;;;BU)",
        "(A;;WO;;;BU)",
        "(A;;GA;;;BU)",
    ] {
        set_dacl(replacing.path(), grant);
        let error = check_ancestor(replacing.path()).unwrap_err();
        assert!(
            error.starts_with("runtime_ancestor_replace_grant:"),
            "{grant}: {error}"
        );
        assert!(error.contains("trustee=S-1-5-32-545"), "{grant}: {error}");
    }
    // A grant only for future children cannot replace this ancestor itself.
    set_dacl(replacing.path(), "(A;OIIO;GA;;;BU)");
    check_ancestor(replacing.path()).unwrap();
}

#[test]
fn batches_p13_windows_ancestor_trust_follows_token_user_not_object_owner() {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let root = tempfile::tempdir().unwrap();
    let mut raw = std::ptr::null_mut();
    assert_ne!(
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) },
        0
    );
    let token = unsafe { OwnedHandle::from_raw_handle(raw as _) };
    let mut bytes = 0;
    unsafe {
        GetTokenInformation(
            token.as_raw_handle() as _,
            TokenUser,
            std::ptr::null_mut(),
            0,
            &mut bytes,
        );
    }
    let mut storage = vec![0u64; (bytes as usize).div_ceil(8)];
    assert_ne!(
        unsafe {
            GetTokenInformation(
                token.as_raw_handle() as _,
                TokenUser,
                storage.as_mut_ptr() as _,
                bytes,
                &mut bytes,
            )
        },
        0
    );
    let user = unsafe { &*(storage.as_ptr() as *const TOKEN_USER) };
    assert!(trusted_owner(user.User.Sid).unwrap());
    set_dacl(root.path(), "");
    check_ancestor(root.path()).unwrap();
    // Neither BUILTIN Users nor Everyone becomes trusted through an admin owner.
    for kind in [WinBuiltinUsersSid, WinWorldSid] {
        let mut sid = [0u64; 16];
        let mut length = std::mem::size_of_val(&sid) as u32;
        assert_ne!(
            unsafe {
                CreateWellKnownSid(
                    kind,
                    std::ptr::null_mut(),
                    sid.as_mut_ptr() as _,
                    &mut length,
                )
            },
            0
        );
        assert!(!trusted_owner(sid.as_mut_ptr() as _).unwrap());
    }
}

fn token_user() -> Vec<u64> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut raw = std::ptr::null_mut();
    assert_ne!(
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) },
        0
    );
    let token = unsafe { OwnedHandle::from_raw_handle(raw as _) };
    let mut bytes = 0;
    unsafe {
        GetTokenInformation(
            token.as_raw_handle() as _,
            TokenUser,
            std::ptr::null_mut(),
            0,
            &mut bytes,
        );
    }
    let mut storage = vec![0u64; (bytes as usize).div_ceil(8)];
    assert_ne!(
        unsafe {
            GetTokenInformation(
                token.as_raw_handle() as _,
                TokenUser,
                storage.as_mut_ptr() as _,
                bytes,
                &mut bytes,
            )
        },
        0
    );
    let user = unsafe { &*(storage.as_ptr() as *const TOKEN_USER) };
    let length = unsafe { GetLengthSid(user.User.Sid) };
    let mut sid = vec![0u64; (length as usize).div_ceil(8)];
    assert_ne!(
        unsafe { CopySid(length, sid.as_mut_ptr() as _, user.User.Sid) },
        0
    );
    sid
}

fn set_owner(path: &Path, owner: PSID) {
    assert_eq!(
        unsafe {
            SetNamedSecurityInfoW(
                wide(path).as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        },
        0
    );
}

/// An elevated setup's default owner is Administrators, while the profile
/// folder hands down the running account's full access (the suite runner is
/// elevated, which this case needs to set that owner).
#[test]
fn install_owner_task_elevated_setup_root_trusts_the_running_account() {
    let root = tempfile::tempdir().unwrap();
    let mut user = token_user();
    let user_text = sid_text(user.as_mut_ptr() as _);
    let mut admins = [0u64; 16];
    let mut length = std::mem::size_of_val(&admins) as u32;
    assert_ne!(
        unsafe {
            CreateWellKnownSid(
                WinBuiltinAdministratorsSid,
                std::ptr::null_mut(),
                admins.as_mut_ptr() as _,
                &mut length,
            )
        },
        0
    );
    set_owner(root.path(), admins.as_mut_ptr() as _);
    set_dacl(root.path(), &format!("(A;OICI;FA;;;{user_text})"));
    let expected = owner(root.path()).unwrap();
    check(root.path(), &expected).unwrap();
    // A later unelevated update adds files the running account owns.
    let file = root.path().join("se.exe");
    std::fs::write(&file, b"payload").unwrap();
    set_owner(&file, user.as_mut_ptr() as _);
    check(&file, &expected).unwrap();
    // Every other account's write grant stays foreign.
    set_dacl(
        root.path(),
        &format!("(A;OICI;FA;;;{user_text})(A;;GW;;;BU)"),
    );
    assert!(check(root.path(), &expected)
        .unwrap_err()
        .starts_with("runtime_acl_foreign_write_grant:"));
}

/// User 2026-11-30: se did not start in Claude Desktop (MSIX). Inside its
/// package Windows shows `%LOCALAPPDATA%` with the package's own full-access
/// grant; that grant is trusted for the package the launcher runs in, and a
/// grant for any other package stays rejected.
#[test]
fn mcp_launcher_task_packaged_host_grant_is_trusted_only_for_its_own_package() {
    assert_eq!(
        capability_of_container(
            "S-1-15-2-3557520199-3666692283-3112367039-3524159787-2791857073-3163583606-3692855932"
        )
        .as_deref(),
        Some(
            "S-1-15-3-3557520199-3666692283-3112367039-3524159787-2791857073-3163583606-3692855932"
        )
    );
    for not_container in [
        "S-1-5-32-545",
        "S-1-15-3-1-2-3-4-5-6-7",
        "S-1-15-2-1-2-3",
        "S-1-15-2-a-b-c-d-e-f-g",
    ] {
        assert_eq!(
            capability_of_container(not_container),
            None,
            "{not_container}"
        );
    }
    // The observed trustee in Claude Desktop (2026-12-03) is the capability
    // form of the lower-case family name's AppContainer SID.
    assert_eq!(
        container_of("Claude_pzs8sxrjxfjjc")
            .and_then(|container| capability_of_container(&container))
            .as_deref(),
        Some(
            "S-1-15-3-3557520199-3666692283-3112367039-3524159787-2791857073-3163583606-3692855932"
        )
    );
    // The test process has no package identity of its own.
    assert_eq!(current_family(), None);
    // Claude Desktop starts its Claude Code without package identity: the
    // launcher takes the package of its nearest packaged ancestor.
    let parents = |pid: u32| match pid {
        40 => Some(30),
        30 => Some(20),
        20 => Some(10),
        41 => Some(31),
        42 => Some(0),
        43 => Some(43),
        44 => Some(99),
        _ => None,
    };
    let facts = |pid: u32| {
        let (created, family) = match pid {
            30 => (90, None),
            20 => (80, Some("Claude_pzs8sxrjxfjjc")),
            10 => (70, Some("Other_family")),
            // A PID reused by a process younger than the child.
            31 => (120, Some("Claude_pzs8sxrjxfjjc")),
            _ => return None,
        };
        Some(ProcessFacts {
            created,
            family: family.map(str::to_string),
        })
    };
    assert_eq!(
        nearest_packaged(40, 100, parents, facts).as_deref(),
        Some("Claude_pzs8sxrjxfjjc")
    );
    // Reused PID, no parent, a self-parent, an unreadable parent, no entry.
    for start in [41, 42, 43, 44, 45] {
        assert_eq!(
            nearest_packaged(start, 100, parents, facts),
            None,
            "{start}"
        );
    }
    let own = "S-1-15-3-1-2-3-4-5-6-7";
    let folder = tempfile::tempdir().unwrap();
    set_dacl(folder.path(), &format!("(A;OICI;FA;;;{own})"));
    check_ancestor_for(folder.path(), Some(own)).unwrap();
    for other in [None, Some("S-1-15-3-7-6-5-4-3-2-1")] {
        let error = check_ancestor_for(folder.path(), other).unwrap_err();
        assert!(
            error.starts_with("runtime_ancestor_replace_grant:"),
            "{other:?}: {error}"
        );
        assert!(error.contains(own), "{error}");
    }
}
