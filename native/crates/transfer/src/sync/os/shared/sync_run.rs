//! One mirror holds the bisync pair lock through backups, publication and retention.
//! A dry run neither acquires the exclusive pair lock nor mutates or prunes versions.
use crate::bisync::versions::{RunVersions, VersionSide, VersionsContext};
use crate::bisync::{PairLock, StateOwner, Versioning, VersionsLocation};
use crate::vfs::Backend;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) struct MirrorRun {
    pub(super) versions: RunVersions,
    lock: Option<PairLock>,
    pair: String,
    dry_run: bool,
}
impl MirrorRun {
    pub(super) fn begin(
        src: &dyn Backend,
        src_root: &str,
        dst: &dyn Backend,
        dst_root: &str,
        dry_run: bool,
    ) -> io::Result<Self> {
        let pair = crate::bisync::pair_id_for(src, src_root, dst, dst_root);
        let versions = RunVersions::begin(VersionsContext::new(
            &pair,
            StateOwner::AdHoc,
            VersionsLocation::Auto,
            Versioning::default(),
        ));
        let lock = if dry_run {
            None
        } else {
            let lock =
                PairLock::acquire(&crate::bisync::pair_lock_id(src, src_root, dst, dst_root))?;
            versions.bind_lock(lock.id())?;
            Some(lock)
        };
        Ok(Self {
            versions,
            lock,
            pair,
            dry_run,
        })
    }
    pub(super) fn finish(
        &self,
        dst: &dyn Backend,
        dst_root: &str,
        cancel: &AtomicBool,
    ) -> io::Result<()> {
        if self.dry_run {
            return Ok(());
        }
        self.versions.finish()?;
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        let Some(lock) = &self.lock else {
            return Ok(());
        };
        crate::bisync::versions::prune_after_run(
            lock,
            &self.pair,
            &[VersionSide {
                side: crate::bisync::PairSide::B,
                backend: dst,
                root: dst_root,
            }],
            &self.versions.context().versioning,
            cancel,
        )
    }
}
