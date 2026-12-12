//! Linux and Android path rules of Project Sync (plan C4 „Pfadvergleich“,
//! B7-03): names compare exactly. Case-folding file systems (exFAT, NTFS,
//! `casefold` folders, Android's shared storage) are covered where it
//! matters by comparing folder identities (`host_gate`), not names.

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    false
}

pub(super) fn executable(meta: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111
}

// Never import privileged bits from the agent or the project.
pub(super) fn set_mode(
    file: &std::fs::File,
    original: &std::fs::Metadata,
    exec: u32,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(
        (original.permissions().mode() & 0o666) | (exec & 0o111),
    ))
}

pub(super) fn flush_parent(dir: &crate::local_access::ConfinedDirectory) -> std::io::Result<()> {
    dir.file().sync_all()
}
