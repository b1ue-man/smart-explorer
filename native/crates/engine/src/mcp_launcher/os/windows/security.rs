//! Reject reparse points and write grants outside the trusted principals:
//! the object's owner, the running account, Administrators, SYSTEM and
//! TrustedInstaller; on an ancestor also the package the launcher runs in
//! (a packaged host such as Claude Desktop from MSIX, see
//! [`own_package_capability`]).
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Authorization::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ALL_ACCESS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
};
#[cfg(test)]
#[path = "security_tests.rs"]
mod security_tests;
// Documented ACE_HEADER byte values; independent of binding alias widths.
const ALLOW_ACE: u8 = 0;
const DENY_ACE: u8 = 1;
const AUDIT_ACE: u8 = 2;
const INHERIT_ONLY_FLAG: u8 = 8;

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
struct Descriptor(PSECURITY_DESCRIPTOR);
impl Drop for Descriptor {
    fn drop(&mut self) {
        unsafe {
            LocalFree(self.0);
        }
    }
}
fn descriptor(path: &Path) -> Result<(Descriptor, PSID, *mut ACL), String> {
    let mut sd = std::ptr::null_mut();
    let mut owner = std::ptr::null_mut();
    let mut acl = std::ptr::null_mut();
    let result = unsafe {
        GetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            &mut acl,
            std::ptr::null_mut(),
            &mut sd,
        )
    };
    if result != 0 {
        return Err(format!("runtime_acl_read {}: {result}", path.display()));
    }
    Ok((Descriptor(sd), owner, acl))
}
pub(super) fn owner(path: &Path) -> Result<Vec<u8>, String> {
    let (_sd, owner, _) = descriptor(path)?;
    if owner.is_null() || unsafe { IsValidSid(owner) } == 0 {
        return Err("runtime_acl_owner_invalid".into());
    }
    if !trusted_owner(owner)? {
        return Err("runtime_installation_owner_untrusted".into());
    }
    let size = unsafe { GetLengthSid(owner) };
    let mut value = vec![0u8; size as usize];
    if unsafe { CopySid(size, value.as_mut_ptr() as _, owner) } == 0 {
        return Err("runtime_acl_owner_copy".into());
    }
    Ok(value)
}
pub(super) fn check(path: &Path, expected_owner: &[u8]) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_attributes() & 0x400 != 0 {
        return Err(format!("runtime_reparse_point: {}", path.display()));
    }
    let (_sd, owner, acl) = descriptor(path)?;
    let expected_sid = expected_owner.as_ptr() as PSID;
    // An elevated setup creates Administrators-owned objects in the user's
    // own profile, a later unelevated update user-owned ones: any trusted
    // owner, as for the ancestors.
    if acl.is_null()
        || owner.is_null()
        || !(unsafe { EqualSid(owner, expected_sid) } != 0 || trusted_owner(owner)?)
    {
        return Err(format!(
            "runtime_acl_owner_or_dacl_invalid: {}",
            path.display()
        ));
    }
    let mut info: ACL_SIZE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe {
        GetAclInformation(
            acl,
            &mut info as *mut _ as _,
            std::mem::size_of_val(&info) as u32,
            AclSizeInformation,
        )
    } == 0
    {
        return Err("runtime_acl_unreadable".into());
    }
    // FILE_WRITE_DATA/APPEND/EA/ATTRIBUTES, DELETE_CHILD, DELETE, WRITE_DAC,
    // WRITE_OWNER. Generic rights are expanded before testing this mask.
    const MUTATING: u32 = 0x0000_0156 | 0x0001_0000 | 0x0004_0000 | 0x0008_0000;
    for index in 0..info.AceCount {
        let mut raw = std::ptr::null_mut();
        if unsafe { GetAce(acl, index, &mut raw) } == 0 {
            return Err("runtime_acl_ace_unreadable".into());
        }
        let header = unsafe { &*(raw as *const ACE_HEADER) };
        // Inherit-only entries do not apply here, but descendants are checked independently.
        if header.AceFlags & INHERIT_ONLY_FLAG != 0 {
            continue;
        }
        if header.AceType == ALLOW_ACE {
            let ace = unsafe { &*(raw as *const ACCESS_ALLOWED_ACE) };
            if file_rights(ace.Mask) & MUTATING != 0 {
                let sid = &ace.SidStart as *const u32 as PSID;
                // The running account's own grant is not foreign: an elevated
                // setup's Administrators-owned root still carries it.
                if unsafe { EqualSid(sid, owner) } == 0 && !trusted_owner(sid)? {
                    return Err(format!(
                        "runtime_acl_foreign_write_grant: {}",
                        path.display()
                    ));
                }
            }
        } else if header.AceType != DENY_ACE && header.AceType != AUDIT_ACE {
            return Err(format!("runtime_acl_ace_unsupported: {}", path.display()));
        }
    }
    Ok(())
}
/// Protected DACL for a directory this process just created (a capability
/// probe under the user's temp folder): full access for the directory's owner
/// and SYSTEM only, nothing inherited. The owner is the token's default owner
/// (the user, or Administrators for an elevated updater), so `check` finds no
/// foreign write grant afterwards. Installations are never repaired this way.
pub(super) fn make_private_directory(path: &Path) -> Result<(), String> {
    let (_sd, owner, _) = descriptor(path)?;
    if owner.is_null() || unsafe { IsValidSid(owner) } == 0 {
        return Err("runtime_acl_owner_invalid".into());
    }
    if !trusted_owner(owner)? {
        return Err(format!("runtime_probe_owner_untrusted: {}", path.display()));
    }
    let mut system = [0u64; 16];
    let mut system_length = std::mem::size_of_val(&system) as u32;
    if unsafe {
        CreateWellKnownSid(
            WinLocalSystemSid,
            std::ptr::null_mut(),
            system.as_mut_ptr() as _,
            &mut system_length,
        )
    } == 0
    {
        return Err("runtime_probe_system_sid".into());
    }
    let owner_length = unsafe { GetLengthSid(owner) } as usize;
    let ace = std::mem::offset_of!(ACCESS_ALLOWED_ACE, SidStart);
    let acl_length = std::mem::size_of::<ACL>() + 2 * ace + owner_length + system_length as usize;
    let mut acl = vec![0u64; acl_length.div_ceil(std::mem::size_of::<u64>())];
    let acl_pointer = acl.as_mut_ptr() as *mut ACL;
    let inherit = OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE;
    if unsafe {
        InitializeAcl(acl_pointer, acl_length as u32, ACL_REVISION) == 0
            || AddAccessAllowedAceEx(acl_pointer, ACL_REVISION, inherit, FILE_ALL_ACCESS, owner)
                == 0
            || AddAccessAllowedAceEx(
                acl_pointer,
                ACL_REVISION,
                inherit,
                FILE_ALL_ACCESS,
                system.as_mut_ptr() as _,
            ) == 0
    } {
        return Err(format!(
            "runtime_probe_acl_build: {}",
            std::io::Error::last_os_error()
        ));
    }
    let result = unsafe {
        SetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            acl_pointer,
            std::ptr::null_mut(),
        )
    };
    if result != 0 {
        return Err(format!(
            "runtime_probe_acl_write {}: {result}",
            path.display()
        ));
    }
    Ok(())
}

pub(super) fn protect(path: &Path) -> Result<(), String> {
    // Installation inherits the installer's protected root ACL. Fail rather
    // than silently repairing an attacker-writable installation at runtime.
    let value = owner(path)?;
    check(path, &value)
}

fn trusted_owner(owner: PSID) -> Result<bool, String> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    if unsafe {
        IsWellKnownSid(owner, WinLocalSystemSid) != 0
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0
    } {
        return Ok(true);
    }
    let mut raw = std::ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let token = unsafe { OwnedHandle::from_raw_handle(raw as _) };
    let mut length = 0;
    unsafe {
        GetTokenInformation(
            token.as_raw_handle() as _,
            TokenUser,
            std::ptr::null_mut(),
            0,
            &mut length,
        );
    }
    let mut data = vec![0u8; length as usize];
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle() as _,
            TokenUser,
            data.as_mut_ptr() as _,
            length,
            &mut length,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let user = unsafe { std::ptr::read_unaligned(data.as_ptr() as *const TOKEN_USER) };
    Ok(unsafe { EqualSid(owner, user.User.Sid) != 0 } || trusted_installer(owner))
}

/// The capability SID (`S-1-15-3-…`) of the package this process runs in,
/// when it has package identity. A packaged host (Claude Desktop, MSIX)
/// starts the launcher inside its package; Windows then shows the
/// virtualized `%LOCALAPPDATA%` with the ACL of the package's
/// `LocalCache\Local`, which grants this SID full access. The grant belongs
/// to the very package that starts the launcher, so it is no foreign
/// trustee (user 2026-11-30: se did not start in Claude Desktop, every start
/// failed with `runtime_ancestor_replace_grant` for that SID).
fn own_package_capability() -> Option<String> {
    use windows_sys::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
    static OWN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    OWN.get_or_init(|| {
        const INSUFFICIENT_BUFFER: u32 = 122;
        let mut length = 0u32;
        // Without package identity: APPMODEL_ERROR_NO_PACKAGE (15700).
        if unsafe { GetCurrentPackageFamilyName(&mut length, std::ptr::null_mut()) }
            != INSUFFICIENT_BUFFER
            || length == 0
        {
            return None;
        }
        let mut name = vec![0u16; length as usize];
        if unsafe { GetCurrentPackageFamilyName(&mut length, name.as_mut_ptr()) } != 0 {
            return None;
        }
        let family = String::from_utf16_lossy(&name[..length.saturating_sub(1) as usize]);
        // The AppContainer name of a package is its family name, lower case
        // as Windows keeps it (`AppContainer\Mappings`).
        let moniker: Vec<u16> = family
            .to_lowercase()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut sid = std::ptr::null_mut();
        if unsafe { DeriveAppContainerSidFromAppContainerName(moniker.as_ptr(), &mut sid) } != 0
            || sid.is_null()
        {
            return None;
        }
        let container = sid_text(sid);
        unsafe { FreeSid(sid) };
        capability_of_container(&container)
    })
    .clone()
}

/// The capability form of an AppContainer SID: the same identifiers below
/// `S-1-15-3` instead of `S-1-15-2`.
fn capability_of_container(container: &str) -> Option<String> {
    let rest = container.strip_prefix("S-1-15-2-")?;
    (rest.split('-').count() == 7 && rest.split('-').all(|part| part.parse::<u32>().is_ok()))
        .then(|| format!("S-1-15-3-{rest}"))
}

pub(super) fn check_ancestor(path: &Path) -> Result<(), String> {
    check_ancestor_for(path, own_package_capability().as_deref())
}

fn check_ancestor_for(path: &Path, own_package: Option<&str>) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_attributes() & 0x400 != 0 {
        return Err(format!("runtime_ancestor_reparse: {}", path.display()));
    }
    let (_sd, owner, acl) = descriptor(path)?;
    if owner.is_null() || acl.is_null() {
        return Err("runtime_ancestor_acl_missing".into());
    }
    // An object's owner can change its DACL even without an explicit allow ACE.
    if !trusted_owner(owner)? {
        return Err(format!(
            "runtime_ancestor_owner_untrusted: {}",
            path.display()
        ));
    }
    let mut info: ACL_SIZE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe {
        GetAclInformation(
            acl,
            &mut info as *mut _ as _,
            std::mem::size_of_val(&info) as u32,
            AclSizeInformation,
        )
    } == 0
    {
        return Err("runtime_ancestor_acl_unreadable".into());
    }
    // Creation of a fresh sibling is harmless; replacement/deletion and ACL
    // ownership changes of this existing path would break the root binding.
    // Every real ancestor contains the protected root, so it cannot be turned
    // into a new reparse point without first deleting that protected child.
    const REPLACING: u32 = 0x0000_0040 | 0x0001_0000 | 0x0004_0000 | 0x0008_0000;
    for index in 0..info.AceCount {
        let mut raw = std::ptr::null_mut();
        if unsafe { GetAce(acl, index, &mut raw) } == 0 {
            return Err("runtime_ancestor_ace_unreadable".into());
        }
        let header = unsafe { &*(raw as *const ACE_HEADER) };
        if header.AceFlags & INHERIT_ONLY_FLAG != 0 {
            continue;
        }
        if header.AceType == ALLOW_ACE {
            let ace = unsafe { &*(raw as *const ACCESS_ALLOWED_ACE) };
            let rights = file_rights(ace.Mask);
            if rights & REPLACING == 0 {
                continue;
            }
            let sid = &ace.SidStart as *const u32 as PSID;
            // A standard user's private Temp may be administratively owned
            // while granting that current user full access. Trust the actual
            // token user, never every trustee merely because the owner is trusted.
            if !trusted_owner(sid)? && own_package != Some(sid_text(sid).as_str()) {
                return Err(format!(
                    "runtime_ancestor_replace_grant: {} (mask={:#010x}, mapped={rights:#010x}, trustee={})",
                    path.display(), ace.Mask, sid_text(sid)
                ));
            }
        } else if header.AceType != DENY_ACE && header.AceType != AUDIT_ACE {
            return Err(format!(
                "runtime_ancestor_ace_unsupported: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

fn file_rights(mut mask: u32) -> u32 {
    let mapping = GENERIC_MAPPING {
        GenericRead: FILE_GENERIC_READ,
        GenericWrite: FILE_GENERIC_WRITE,
        GenericExecute: FILE_GENERIC_EXECUTE,
        GenericAll: FILE_ALL_ACCESS,
    };
    unsafe { MapGenericMask(&mut mask, &mapping) };
    mask
}

fn sid_text(sid: PSID) -> String {
    let mut raw = std::ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut raw) } == 0 {
        return "unavailable".into();
    }
    let mut length = 0;
    while length < 256 && unsafe { *raw.add(length) } != 0 {
        length += 1;
    }
    let text = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(raw, length) });
    unsafe { LocalFree(raw as _) };
    text
}

fn trusted_installer(owner: PSID) -> bool {
    // Resolve the OS service namespace rather than accepting an arbitrary
    // service SID or relying on a guessed hard-coded account SID.
    let name = "NT SERVICE\\TrustedInstaller"
        .encode_utf16()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let mut sid_bytes = 0;
    let mut domain_len = 0;
    let mut usage = 0;
    unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut sid_bytes,
            std::ptr::null_mut(),
            &mut domain_len,
            &mut usage,
        );
    }
    if sid_bytes == 0 || sid_bytes > 65536 || domain_len > 65536 {
        return false;
    }
    let mut sid = vec![0u64; (sid_bytes as usize).div_ceil(8)];
    let mut domain = vec![0u16; domain_len as usize];
    unsafe {
        LookupAccountNameW(
            std::ptr::null(),
            name.as_ptr(),
            sid.as_mut_ptr() as _,
            &mut sid_bytes,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut usage,
        ) != 0
            && EqualSid(owner, sid.as_ptr() as _) != 0
    }
}
