//! Windows path rules of Project Sync (plan C4 „Pfadvergleich“, B7-03):
//! NTFS and the other Windows file systems compare names without letter
//! case, across all of Unicode, not only ASCII.

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    true
}
