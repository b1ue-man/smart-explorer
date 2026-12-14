//! `BackendExtensions` and checked bulk/promote helpers for `GuardedBackend`
//! (split from `guarded_backend.rs`; Tor 2 T2-02, T2-03, R2-2, R4-01..03, R4-13).
use super::pins::{anchor_prefix, parent_prefix_of, same_parent_key};
use super::{AnchoredDir, GuardedBackend, WriteStream};
use crate::project::{AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, StageDurability, StageFinish, VfsListing, VfsResult,
    VolumeIdentity,
};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl BackendExtensions for GuardedBackend {
    fn confined_local_root(&self, root: &str) -> VfsResult<Option<BackendHandle>> {
        self.check_mutation(&[(root, Change::Entry, AccessReach::Entry)])?;
        let base = self.mutate_backend_for(root)?;
        let Some(ext) = base.extensions() else {
            return Ok(None);
        };
        let Some(confined) = ext.confined_local_root(root)? else {
            return Ok(None);
        };
        let mut anchors = self.anchors.clone();
        if let Some(anc) = self.anchor_for(root) {
            anchors.insert(
                0,
                AnchoredDir {
                    prefix: anchor_prefix(Path::new(root)),
                    binding: anc.binding.clone(),
                    confined: Some(confined.clone()),
                },
            );
            anchors.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
        }
        Ok(Some(Arc::new(Self {
            anchors,
            pinned_parents: self.pinned_parents.clone(),
            fallback: confined,
            guard: self.guard.clone(),
            bindings: self.bindings.clone(),
            view_binding: self.view_binding.clone(),
        })))
    }
    fn create_dir_exclusive(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        let backend = self.mutate_backend_for(path)?;
        backend.extensions().map_or_else(
            || backend.create_dir_new(path),
            |e| e.create_dir_exclusive(path),
        )
    }
    fn directory_reservation_supported(&self, root: &str) -> bool {
        self.read_backend_for(root)
            .extensions()
            .is_some_and(|e| e.directory_reservation_supported(root))
    }
    fn directory_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.read_backend_for(path)
            .extensions()
            .map_or(Ok(None), |e| e.directory_identity(path))
    }
    fn rename_reserved_directory(&self, source: &str, destination: &str) -> VfsResult<()> {
        self.rename_checked(source, destination, false)
    }
    fn file_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.read_backend_for(path)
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
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.extensions().map_or(Ok(false), |e| {
                e.replace_staged_reversible(staged, destination, retained)
            });
        }
        let b_staged = self.mutate_backend_for(staged)?;
        let _ = self.mutate_backend_for(destination)?;
        let _ = self.mutate_backend_for(retained)?;
        if !same_parent_key(staged, destination) || !same_parent_key(staged, retained) {
            return Ok(false);
        }
        let replaced = b_staged.extensions().map_or(Ok(false), |e| {
            e.replace_staged_reversible(staged, destination, retained)
        })?;
        if replaced {
            self.release_stage_pin(staged);
        }
        Ok(replaced)
    }
    fn list_dir_tolerant(&self, path: &str) -> VfsResult<VfsListing> {
        self.read_backend_for(path).extensions().map_or_else(
            || self.list_dir(path).map(VfsListing::complete),
            |e| e.list_dir_tolerant(path),
        )
    }
    fn open_read_regular(&self, path: &str, id: Option<&str>) -> VfsResult<Box<dyn Read + Send>> {
        self.read_backend_for(path).extensions().map_or_else(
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
        let backend = self.mutate_backend_for_stage(path)?;
        let res = backend.extensions().map_or_else(
            || backend.open_write_copy_stage_sized(path, size),
            |e| e.open_write_copy_stage_timed(path, size, mtime_ms),
        );
        if res.is_err() {
            self.release_stage_pin(path);
        }
        res
    }
    fn creates_stages_exclusively(&self) -> bool {
        self.anchors
            .first()
            .and_then(|a| a.confined.as_ref())
            .unwrap_or(&self.fallback)
            .extensions()
            .is_some_and(|e| e.creates_stages_exclusively())
    }
    fn stage_proven(&self, stage: &str) -> bool {
        self.read_backend_for(stage)
            .extensions()
            .is_some_and(|e| e.stage_proven(stage))
    }
    fn finish_stage(
        &self,
        stage: &str,
        finish: crate::vfs::StageFinish,
    ) -> VfsResult<crate::vfs::StageFinished> {
        self.check_mutation(&[(stage, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(stage)?
            .extensions()
            .map_or_else(|| Ok(Default::default()), |e| e.finish_stage(stage, finish))
    }
    fn sync_filesystem(&self, root: &str) -> VfsResult<bool> {
        self.read_backend_for(root)
            .extensions()
            .map_or(Ok(false), |e| e.sync_filesystem(root))
    }
    fn confirm_namespace(&self, parent: &str) -> VfsResult<bool> {
        self.read_backend_for(parent)
            .extensions()
            .map_or(Ok(false), |e| e.confirm_namespace(parent))
    }
    fn target_limits(&self, root: &str) -> crate::vfs::TargetLimits {
        self.read_backend_for(root)
            .extensions()
            .map_or_else(Default::default, |e| e.target_limits(root))
    }
    fn unix_mode(&self, path: &str) -> VfsResult<Option<u32>> {
        self.read_backend_for(path)
            .extensions()
            .map_or(Ok(None), |e| e.unix_mode(path))
    }
    fn volume_identity(&self, root: &str) -> VfsResult<Option<VolumeIdentity>> {
        self.read_backend_for(root)
            .extensions()
            .map_or(Ok(None), |e| e.volume_identity(root))
    }
    fn supports_remove_tree(&self, path: &str) -> VfsResult<bool> {
        self.read_backend_for(path)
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
        let backend = match self.mutate_backend_for(path) {
            Ok(b) => b,
            Err(err) => {
                return Err(crate::vfs::RecursiveDeleteFailure {
                    planned: 0,
                    removed: 0,
                    error: err,
                });
            }
        };
        match backend.extensions() {
            Some(ext) => ext.remove_tree(path, cancel, progress),
            None => Err(crate::vfs::RecursiveDeleteFailure {
                planned: 0,
                removed: 0,
                error: io::Error::new(io::ErrorKind::Unsupported, "remove_tree unsupported"),
            }),
        }
    }
}

impl GuardedBackend {
    pub(super) fn rename_checked(&self, src: &str, dst: &str, replace: bool) -> VfsResult<()> {
        self.check_mutation(&[
            (src, Change::Tree, AccessReach::Tree),
            (dst, Change::Entry, AccessReach::Entry),
        ])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return if replace {
                self.fallback.rename(src, dst)
            } else {
                self.fallback.rename_no_replace(src, dst)
            };
        }
        let Some(src_anc) = self.anchor_for(src) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Smart Explorer Projektschutz: Quelle `{src}` liegt außerhalb vorgebundener Elternverzeichnisse."),
            ));
        };
        let Some(dst_anc) = self.anchor_for(dst) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Smart Explorer Projektschutz: Ziel `{dst}` liegt außerhalb vorgebundener Elternverzeichnisse."),
            ));
        };
        let (Some(sn), Some(dn)) = (Path::new(src).file_name(), Path::new(dst).file_name()) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Smart Explorer Projektschutz: Umbenennung ohne Dateinamen abgelehnt.",
            ));
        };
        let (from, _) = self.open_verified_parent(src_anc, src)?;
        let (to, _) = self.open_verified_parent(dst_anc, dst)?;
        self.check_mutation(&[
            (src, Change::Tree, AccessReach::Tree),
            (dst, Change::Entry, AccessReach::Entry),
        ])?;
        from.rename(OsStr::new(sn), &to, OsStr::new(dn), replace)?;
        self.release_stage_pin(src);
        Ok(())
    }

    pub(super) fn copy_file_checked(&self, src: &str, dst: &str) -> VfsResult<u64> {
        self.check_mutation(&[(dst, Change::Entry, AccessReach::Entry)])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.copy_file(src, dst);
        }
        // Exclusive sibling stage inside pinned concrete parent, preserve source
        // permissions, flush, fresh protection check, atomic promote, cleanup (R4-02).
        let stage = crate::vfs::unique_staging_path(self, dst, "copy")?;
        let dst_backend = self.mutate_backend_for_stage(&stage)?;
        let mut created = false;
        let res = (|| {
            let src_backend = self.read_backend_for(src);
            let src_mode = src_backend
                .extensions()
                .and_then(|e| e.unix_mode(src).ok().flatten());
            let dst_mode = dst_backend
                .extensions()
                .and_then(|e| e.unix_mode(dst).ok().flatten());
            let mut reader = src_backend.open_read(src)?;
            let mut writer = dst_backend.open_write_new(&stage)?;
            created = true;
            let n = io::copy(&mut reader, &mut writer)?;
            writer.flush()?;
            drop(writer);
            if let Some(mut mode) = src_mode {
                if let Some(dm) = dst_mode {
                    mode &= dm;
                }
                if let Some(ext) = dst_backend.extensions() {
                    let _ = ext.finish_stage(
                        &stage,
                        StageFinish {
                            mtime_ms: None,
                            mode: Some(mode & 0o777),
                            durability: StageDurability::NotRequired,
                        },
                    )?;
                }
            }
            self.promote_checked(&stage, dst, None, true, false)?;
            Ok(n)
        })();
        if res.is_err() {
            if created {
                let _ = dst_backend.remove_file(&stage);
            }
            self.release_stage_pin(&stage);
        }
        res
    }

    pub(super) fn promote_checked(
        &self,
        staged: &str,
        destination: &str,
        id: Option<&str>,
        replace: bool,
        copy_stage: bool,
    ) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return if copy_stage {
                self.fallback.promote_copy_stage(staged, destination)
            } else if !replace {
                self.fallback.promote_staged_no_replace(staged, destination)
            } else if id.is_some() {
                self.fallback.promote_staged_to_id(staged, destination, id)
            } else {
                self.fallback.promote_staged(staged, destination)
            };
        }
        // Local promote is a handle-bound rename across verified pinned parents (R3-01/R3-02).
        self.rename_checked(staged, destination, replace)
    }

    pub(super) fn put_batch_checked(
        &self,
        entries: &[crate::vfs::BatchPut],
        data: &mut dyn std::io::Read,
    ) -> VfsResult<Vec<crate::vfs::BatchPutOutcome>> {
        let targets: Vec<(&str, Change, AccessReach)> = entries
            .iter()
            .map(|e| (e.path.as_str(), Change::Entry, AccessReach::Entry))
            .collect();
        self.check_mutation(&targets)?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.put_batch(entries, data);
        }
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let mut common_parent: Option<String> = None;
        let mut common_backend: Option<BackendHandle> = None;
        for entry in entries {
            let b = self.mutate_backend_for(&entry.path)?;
            let (_, parent_key) = parent_prefix_of(&entry.path)?;
            match &common_parent {
                None => {
                    common_parent = Some(parent_key);
                    common_backend = Some(b);
                }
                Some(prev) if prev == &parent_key => {}
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "Smart Explorer Projektschutz: Batch über verschiedene Elternordner nutzt Einzel-Handles.",
                    ));
                }
            }
        }
        common_backend
            .ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "empty batch"))?
            .put_batch(entries, data)
    }

    pub(super) fn apply_dedupe_checked(
        &self,
        plan: &[crate::vfs::DedupeCandidate],
    ) -> VfsResult<usize> {
        let targets: Vec<(&str, Change, AccessReach)> = plan
            .iter()
            .map(|item| (item.path.as_str(), Change::Entry, AccessReach::Entry))
            .collect();
        self.check_mutation(&targets)?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.apply_dedupe_plan(plan);
        }
        if plan.is_empty() {
            return Ok(0);
        }
        let mut common_anchor: Option<String> = None;
        let mut confined_handle: Option<BackendHandle> = None;
        for item in plan {
            let _ = self.mutate_backend_for(&item.path)?;
            let Some(anc) = self.anchor_for(&item.path) else {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Smart Explorer Projektschutz: Dedupe-Ziel außerhalb gebundener Anker.",
                ));
            };
            match &common_anchor {
                None => {
                    common_anchor = Some(anc.prefix.clone());
                    confined_handle = anc.confined.clone();
                }
                Some(prev) if prev == &anc.prefix => {}
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        "Smart Explorer Projektschutz: Dedupe über verschiedene Anker nicht erlaubt.",
                    ));
                }
            }
        }
        match confined_handle {
            Some(confined) => confined.apply_dedupe_plan(plan),
            None => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Smart Explorer Projektschutz: Dedupe benötigt handle-gebundene Eingrenzung.",
            )),
        }
    }
}
