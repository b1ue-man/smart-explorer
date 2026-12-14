//! `BackendExtensions` implementation for `GuardedBackend` (split from
//! `guarded_backend.rs` to stay well under 500 lines; Tor 2 T2-02 & T2-03).
use super::{slash_prefix, GuardedBackend, WriteStream};
use crate::project::{AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, VfsListing, VfsResult, VolumeIdentity,
};
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl BackendExtensions for GuardedBackend {
    fn confined_local_root(&self, root: &str) -> VfsResult<Option<BackendHandle>> {
        self.check_mutation(&[(root, Change::Entry, AccessReach::Entry)])?;
        let Some(ext) = self.backend_for(root).extensions() else {
            return Ok(None);
        };
        let Some(confined) = ext.confined_local_root(root)? else {
            return Ok(None);
        };
        Ok(Some(Arc::new(Self {
            inner: confined.clone(),
            fallback: confined,
            confined_prefix: Some(slash_prefix(Path::new(root))),
            guard: self.guard.clone(),
            bindings: self.bindings.clone(),
            view_binding: self.view_binding.clone(),
        })))
    }
    fn create_dir_exclusive(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).extensions().map_or_else(
            || self.create_dir_new(path),
            |e| e.create_dir_exclusive(path),
        )
    }
    fn directory_reservation_supported(&self, root: &str) -> bool {
        self.backend_for(root)
            .extensions()
            .is_some_and(|e| e.directory_reservation_supported(root))
    }
    fn directory_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.backend_for(path)
            .extensions()
            .map_or(Ok(None), |e| e.directory_identity(path))
    }
    fn rename_reserved_directory(&self, source: &str, destination: &str) -> VfsResult<()> {
        self.rename_checked(source, destination, false)
    }
    fn file_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.backend_for(path)
            .extensions()
            .map_or(Ok(None), |e| e.file_identity(path))
    }
    fn replace_staged_reversible(
        &self,
        staged: &str,
        destination: &str,
        retained: &str,
    ) -> VfsResult<bool> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
            (retained, Change::Entry, AccessReach::Entry),
        ])?;
        self.backend_for_pair(staged, destination)
            .extensions()
            .map_or(Ok(false), |e| {
                e.replace_staged_reversible(staged, destination, retained)
            })
    }
    fn list_dir_tolerant(&self, path: &str) -> VfsResult<VfsListing> {
        self.backend_for(path).extensions().map_or_else(
            || self.list_dir(path).map(VfsListing::complete),
            |e| e.list_dir_tolerant(path),
        )
    }
    fn open_read_regular(&self, path: &str, id: Option<&str>) -> VfsResult<Box<dyn Read + Send>> {
        self.backend_for(path).extensions().map_or_else(
            || self.open_read_id(path, id),
            |e| e.open_read_regular(path, id),
        )
    }
    fn open_write_copy_stage_timed(
        &self,
        path: &str,
        size: u64,
        mtime_ms: i64,
    ) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).extensions().map_or_else(
            || self.open_write_copy_stage_sized(path, size),
            |e| e.open_write_copy_stage_timed(path, size, mtime_ms),
        )
    }
    fn creates_stages_exclusively(&self) -> bool {
        self.inner
            .extensions()
            .is_some_and(|e| e.creates_stages_exclusively())
    }
    fn stage_proven(&self, stage: &str) -> bool {
        self.backend_for(stage)
            .extensions()
            .is_some_and(|e| e.stage_proven(stage))
    }
    fn finish_stage(
        &self,
        stage: &str,
        finish: crate::vfs::StageFinish,
    ) -> VfsResult<crate::vfs::StageFinished> {
        self.check_mutation(&[(stage, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(stage)
            .extensions()
            .map_or_else(|| Ok(Default::default()), |e| e.finish_stage(stage, finish))
    }
    fn sync_filesystem(&self, root: &str) -> VfsResult<bool> {
        self.backend_for(root)
            .extensions()
            .map_or(Ok(false), |e| e.sync_filesystem(root))
    }
    fn confirm_namespace(&self, parent: &str) -> VfsResult<bool> {
        self.backend_for(parent)
            .extensions()
            .map_or(Ok(false), |e| e.confirm_namespace(parent))
    }
    fn target_limits(&self, root: &str) -> crate::vfs::TargetLimits {
        self.backend_for(root)
            .extensions()
            .map_or_else(Default::default, |e| e.target_limits(root))
    }
    fn unix_mode(&self, path: &str) -> VfsResult<Option<u32>> {
        self.backend_for(path)
            .extensions()
            .map_or(Ok(None), |e| e.unix_mode(path))
    }
    fn volume_identity(&self, root: &str) -> VfsResult<Option<VolumeIdentity>> {
        self.backend_for(root)
            .extensions()
            .map_or(Ok(None), |e| e.volume_identity(root))
    }
    fn supports_remove_tree(&self, path: &str) -> VfsResult<bool> {
        self.backend_for(path)
            .extensions()
            .map_or(Ok(false), |e| e.supports_remove_tree(path))
    }
    fn remove_tree(
        &self,
        path: &str,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(crate::vfs::RecursiveDeleteProgress),
    ) -> Result<crate::vfs::RecursiveDeleteReport, crate::vfs::RecursiveDeleteFailure> {
        if let Err(err) = self.check_mutation(&[(path, Change::Tree, AccessReach::Tree)]) {
            return Err(crate::vfs::RecursiveDeleteFailure {
                planned: 0,
                removed: 0,
                error: err,
            });
        }
        match self.backend_for(path).extensions() {
            Some(ext) => ext.remove_tree(path, cancel, progress),
            None => Err(crate::vfs::RecursiveDeleteFailure {
                planned: 0,
                removed: 0,
                error: io::Error::new(io::ErrorKind::Unsupported, "remove_tree unsupported"),
            }),
        }
    }
}
