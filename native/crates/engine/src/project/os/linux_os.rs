//! Linux and Android path rules of Project Sync (plan C4 „Pfadvergleich“,
//! B7-03): names compare exactly. Case-folding file systems (exFAT, NTFS,
//! `casefold` folders, Android's shared storage) are covered where it
//! matters by comparing folder identities (`host_gate`), not names.

/// Whether names compare without letter case.
pub fn fold_case() -> bool {
    false
}
