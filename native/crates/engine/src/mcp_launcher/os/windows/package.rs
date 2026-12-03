//! The package whose file-system view the launcher runs in.
//!
//! A packaged host (Claude Desktop from the Microsoft Store, MSIX) starts the
//! launcher inside its package. Windows then shows the virtualized
//! `%LOCALAPPDATA%` with the ACL of the package's `LocalCache\Local`, which
//! grants the package's capability SID (`S-1-15-3-…`) full access. That grant
//! belongs to the very package that starts the launcher, so it is no foreign
//! trustee (user 2026-11-30: se did not start in Claude Desktop, every start
//! failed with `runtime_ancestor_replace_grant` for that SID).
//!
//! Claude Desktop 18.19841 starts its embedded Claude Code without package
//! identity but inside that virtualization (2026-12-03: `GetPackageFamilyName`
//! gave 15700 for the embedded `claude.exe`, its MCP logs lay in the
//! package's `LocalCache`, and the launcher failed for Claude's SID although
//! it trusted its own package). Without an identity of its own, the launcher
//! takes the package of the nearest ancestor process that has one: the host
//! that started it.
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::{FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::FreeSid;

/// What the ancestor walk needs to know about one process.
pub(super) struct ProcessFacts {
    /// Creation time (FILETIME ticks); a parent is always older than its child.
    pub(super) created: u64,
    pub(super) family: Option<String>,
}

/// The capability SID of the package the launcher runs in: its own package,
/// else the package of its nearest packaged ancestor.
pub(super) fn own_package_capability() -> Option<String> {
    static OWN: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    OWN.get_or_init(|| {
        let family = current_family().or_else(ancestor_family)?;
        capability_of_container(&container_of(&family)?)
    })
    .clone()
}

/// The package family of the nearest ancestor of `start` that has package
/// identity. The walk stops at a parent that is not older than its child:
/// its PID was reused after the real parent ended, so it is no ancestor.
/// Creation times strictly decrease along the walk, so it ends.
pub(super) fn nearest_packaged(
    start: u32,
    start_created: u64,
    parent_of: impl Fn(u32) -> Option<u32>,
    facts: impl Fn(u32) -> Option<ProcessFacts>,
) -> Option<String> {
    let (mut pid, mut created) = (start, start_created);
    while let Some(parent) = parent_of(pid) {
        if parent == 0 || parent == pid {
            return None;
        }
        let found = facts(parent)?;
        if found.created >= created {
            return None;
        }
        if found.family.is_some() {
            return found.family;
        }
        (pid, created) = (parent, found.created);
    }
    None
}

/// The capability form of an AppContainer SID: the same identifiers below
/// `S-1-15-3` instead of `S-1-15-2`.
pub(super) fn capability_of_container(container: &str) -> Option<String> {
    let rest = container.strip_prefix("S-1-15-2-")?;
    (rest.split('-').count() == 7 && rest.split('-').all(|part| part.parse::<u32>().is_ok()))
        .then(|| format!("S-1-15-3-{rest}"))
}

/// The family of this process's own package identity.
pub(super) fn current_family() -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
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
    Some(String::from_utf16_lossy(
        &name[..length.saturating_sub(1) as usize],
    ))
}

fn ancestor_family() -> Option<String> {
    let parents = parent_map()?;
    let own = std::process::id();
    let created = facts(own)?.created;
    nearest_packaged(own, created, |pid| parents.get(&pid).copied(), facts)
}

/// Process id to parent process id, from one snapshot.
fn parent_map() -> Option<std::collections::HashMap<u32, u32>> {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let _owner = unsafe { OwnedHandle::from_raw_handle(snapshot as _) };
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of_val(&entry) as u32;
    let mut parents = std::collections::HashMap::new();
    let mut next = unsafe { Process32FirstW(snapshot, &mut entry) };
    while next != 0 {
        parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
        next = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    Some(parents)
}

fn facts(pid: u32) -> Option<ProcessFacts> {
    use windows_sys::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const INSUFFICIENT_BUFFER: u32 = 122;
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let _handle = unsafe { OwnedHandle::from_raw_handle(raw as _) };
    let mut created: FILETIME = unsafe { std::mem::zeroed() };
    let (mut exited, mut kernel, mut user) = (created, created, created);
    if unsafe { GetProcessTimes(raw, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let created = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    let mut length = 0u32;
    let family = match unsafe { GetPackageFamilyName(raw, &mut length, std::ptr::null_mut()) } {
        INSUFFICIENT_BUFFER if length > 0 => {
            let mut name = vec![0u16; length as usize];
            (unsafe { GetPackageFamilyName(raw, &mut length, name.as_mut_ptr()) } == 0)
                .then(|| String::from_utf16_lossy(&name[..length.saturating_sub(1) as usize]))
        }
        _ => None,
    };
    Some(ProcessFacts { created, family })
}

/// The AppContainer SID (`S-1-15-2-…`) of a package family. The AppContainer
/// name of a package is its family name, lower case as Windows keeps it
/// (`AppContainer\Mappings`).
pub(super) fn container_of(family: &str) -> Option<String> {
    use windows_sys::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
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
    let container = super::security::sid_text(sid);
    unsafe { FreeSid(sid) };
    Some(container)
}
