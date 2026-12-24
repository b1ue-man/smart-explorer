//! The room the replace journal may take (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part E, R3): before each
//! backup the free space of the journal's volume is read; the backup is
//! made only when the volume keeps, after it and after everything other
//! threads of the run hold for their backups, the reserve free. Otherwise
//! the file stays unchanged and is skipped with the reason
//! (`ReplaceSkip::JournalFull`), so every replaced file keeps its backup and
//! the journal never fills the volume.
//!
//! The reserve is Android's low-storage threshold, the point from which
//! Android reports a volume as low and starts freeing space (AOSP
//! `StorageManager.getStorageLowBytes`: `DEFAULT_STORAGE_THRESHOLD_PERCENT_LOW
//! = 5` of the volume's total size, at most `DEFAULT_THRESHOLD_MAX_BYTES =
//! 500 MiB`; frameworks/base `core/java/android/os/storage/StorageManager.java`,
//! branch main, read 2026-11-28). The same five per cent are what ext4 keeps
//! for root by default (`mke2fs.conf` `reserved_ratio = 5.0`). Windows names
//! no such number; the same rule applies there (assumption: it leaves the
//! system as much room as on Android and Linux). Without the volume's total
//! size the reserve is the upper bound, 500 MiB.
//!
//! What a backup takes is counted from above: the sealed original
//! (`sealed_len`) and its record, which is written and rewritten once
//! through a temporary file beside it, each file rounded up by one cluster
//! of 64 KiB (the largest default NTFS cluster of volumes up to 256 TB,
//! Microsoft "Default cluster size for NTFS, FAT, and exFAT"; ext4 uses
//! 4 KiB; a larger cluster is covered by the reserve). A run
//! holds the room for rewriting its own record from its start.
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::super::replace_journal_seal::sealed_len;
use crate::agent_proto::ReplaceSkip;

/// Share of the volume's total size kept free (AOSP, see above).
const RESERVE_PERCENT: u64 = 5;
/// Upper bound of the reserve (AOSP `DEFAULT_THRESHOLD_MAX_BYTES`).
const RESERVE_MAX: u64 = 500 * 1024 * 1024;
/// Room one journal file may take beyond its length (one cluster).
pub(super) const FILE_SLACK: u64 = 64 * 1024;
/// Length of a record without its texts (field names, numbers, hashes).
const RECORD_BASE: u64 = 512;
/// The most bytes JSON writes for one byte of text (`\u00XX`).
const RECORD_ESCAPE: u64 = 6;

/// The room on the journal's volume as the system reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct JournalSpace {
    /// Bytes this process may still write there.
    pub(crate) available: u64,
    /// The volume's total size, where known.
    pub(crate) total: Option<u64>,
}

/// Reads the room on the volume holding a folder.
pub(crate) type SpaceProbe = Arc<dyn Fn(&Path) -> io::Result<JournalSpace> + Send + Sync>;

/// The probe of the running system: the volume's free and total size
/// (`statvfs` `f_bavail`/`f_blocks`, Windows `GetDiskFreeSpaceExW` with the
/// caller's quota), without a UTF-8 path the free size alone.
pub(super) fn system_probe() -> SpaceProbe {
    Arc::new(|dir: &Path| {
        if let Some(text) = dir.to_str() {
            let snapshot = super::super::local_capacity::query(text)?;
            if let Some(available) = snapshot.available_bytes {
                return Ok(JournalSpace {
                    available,
                    total: snapshot.total_bytes,
                });
            }
        }
        let available = crate::agent_proto::available_space(dir)?;
        Ok(JournalSpace {
            available,
            total: None,
        })
    })
}

/// The bytes kept free on a volume of `total` bytes.
pub(in super::super) fn reserve(total: Option<u64>) -> u64 {
    total.map_or(RESERVE_MAX, |total| {
        (total.saturating_mul(RESERVE_PERCENT) / 100).min(RESERVE_MAX)
    })
}

/// The most bytes a sealed record with these texts takes on the volume.
pub(in super::super) fn record_need(texts: &[&str]) -> u64 {
    let texts: u64 = texts.iter().map(|text| text.len() as u64).sum();
    sealed_len(RECORD_BASE + RECORD_ESCAPE.saturating_mul(texts)) + FILE_SLACK
}

/// The room one backup takes: `(all of it, the part still needed after the
/// backup and its first record are written)`.
pub(in super::super) fn backup_need(original: u64, record: u64) -> (u64, u64) {
    let backup = sealed_len(original) + FILE_SLACK;
    // The record is written once, then rewritten as applied through a
    // temporary file beside the written one.
    (backup + 2 * record, record)
}

/// `Ok` when `need` more bytes leave the reserve free on a volume with
/// `space`, besides the `held` bytes already promised.
pub(in super::super) fn check(
    space: JournalSpace,
    held: u64,
    need: u64,
) -> Result<(), ReplaceSkip> {
    let reserve = reserve(space.total);
    if space.available >= held.saturating_add(need).saturating_add(reserve) {
        return Ok(());
    }
    Err(ReplaceSkip::JournalFull {
        needed: need,
        available: space.available.saturating_sub(held),
        reserve,
    })
}

/// The room one run holds on the journal's volume, shared by its threads.
pub(super) struct Ledger {
    probe: SpaceProbe,
    dir: PathBuf,
    held: Mutex<u64>,
}

impl Ledger {
    /// A ledger for the run folder `dir` that holds `base` bytes from the
    /// start (the rewrites of the run's own record).
    pub(super) fn new(probe: SpaceProbe, dir: PathBuf, base: u64) -> Self {
        Self {
            probe,
            dir,
            held: Mutex::new(base),
        }
    }

    /// Holds `need` bytes if the volume has them; else the reason the file
    /// stays unchanged.
    pub(super) fn hold(&self, need: u64) -> Result<(), ReplaceSkip> {
        let mut held = self
            .held
            .lock()
            .map_err(|_| ReplaceSkip::BackupFailed("Ersetzungsjournal gesperrt".to_string()))?;
        let space = (self.probe)(&self.dir).map_err(|error| {
            ReplaceSkip::BackupFailed(format!(
                "freier Platz des Ersetzungsjournals nicht feststellbar: {error}"
            ))
        })?;
        check(space, *held, need)?;
        *held = held.saturating_add(need);
        Ok(())
    }

    /// Gives back `bytes` held before (written meanwhile, or not needed).
    pub(super) fn release(&self, bytes: u64) {
        if let Ok(mut held) = self.held.lock() {
            *held = held.saturating_sub(bytes);
        }
    }
}

/// `space` checked once for a run's start: its own record must fit.
pub(super) fn check_start(probe: &SpaceProbe, dir: &Path, need: u64) -> io::Result<()> {
    let space = probe(dir)?;
    check(space, 0, need).map_err(|skip| io::Error::other(skip.message()))
}
