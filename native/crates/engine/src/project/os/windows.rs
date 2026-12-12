//! Windows path rules of Project Sync (plan C4 „Pfadvergleich“, B7-03):
//! NTFS and the other Windows file systems compare names without letter
//! case, across all of Unicode, not only ASCII.

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    true
}

pub(super) fn executable(_: &std::fs::Metadata) -> u32 {
    0
}

pub(super) fn set_mode(_: &std::fs::File, _: &std::fs::Metadata, _: u32) -> std::io::Result<()> {
    Ok(())
}

pub(super) fn flush_parent(dir: &crate::local_access::ConfinedDirectory) -> std::io::Result<()> {
    dir.confirm_publication_namespace()
}
