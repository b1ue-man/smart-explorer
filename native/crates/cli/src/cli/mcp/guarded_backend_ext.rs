//! `BackendExtensions` implementation for `GuardedBackend` (split from
//! `guarded_backend.rs`; Tor 2 T2-02, T2-03, R2-2, R4-01..03, R4-13, R5-01, R5-02).
use super::pins::{anchor_prefix, descend_retained, prefix_matches, same_parent_key};
use super::{AnchoredDir, GuardedBackend, WriteStream};
use crate::cli::mcp::project_guard::LocalBinding;
use crate::project::{AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, ConfinedLocalBackend, VfsListing, VfsResult,
    VolumeIdentity,
};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

impl BackendExtensions for GuardedBackend {
    fn confined_local_root(&self, root: &str) -> VfsResult<Option<BackendHandle>> {
        self.check_mutation(&[(root, Change::Entry, AccessReach::Entry)])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            let Some(ext) = self.fallback.extensions() else {
                return Ok(None);
            };
            let Some(confined) = ext.confined_local_root(root)? else {
                return Ok(None);
            };
            return Ok(Some(Arc::new(Self {
                anchors: Vec::new(),
                pinned_parents: self.pinned_parents.clone(),
                fallback: confined,
                guard: self.guard.clone(),
                bindings: self.bindings.clone(),
                view_binding: self.view_binding.clone(),
            })));
        }
        // Derive prefix, handle, and identity together from `root` itself and
        // drop every wider ancestor anchor outside `root` (Tor 2 R5-02).
        let Some(anc) = self.anchor_for(root) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Wurzel `{root}` liegt außerhalb aller vorgebundenen Elternverzeichnisse."
                ),
            ));
        };
        let root_dir = descend_retained(anc, root)?;
        let root_id = root_dir.identity()?;
        let root_prefix = anchor_prefix(Path::new(root));
        let Some(confined_inner) =
            ConfinedLocalBackend::from_confined(root_dir.clone(), &root_prefix)?
        else {
            return Ok(None);
        };
        let confined: BackendHandle = Arc::new(confined_inner);
        let root_binding = LocalBinding::from_retained(
            PathBuf::from(&root_prefix),
            root_dir,
            root_id,
            anc.binding.change,
            anc.binding.reach,
        );
        let mut anchors: Vec<AnchoredDir> = self
            .anchors
            .iter()
            .filter(|a| prefix_matches(&root_prefix, &a.prefix) && a.prefix != root_prefix)
            .cloned()
            .collect();
        anchors.push(AnchoredDir {
            prefix: root_prefix.clone(),
            binding: root_binding.clone(),
            confined: Some(confined.clone()),
        });
        anchors.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
        let mut bindings = vec![root_binding];
        for b in &self.bindings {
            let bp = anchor_prefix(&b.parent_path);
            if prefix_matches(&root_prefix, &bp) && bp != root_prefix {
                bindings.push(b.clone());
            }
        }
        Ok(Some(Arc::new(Self {
            anchors,
            pinned_parents: self.pinned_parents.clone(),
            fallback: confined,
            guard: self.guard.clone(),
            bindings,
            view_binding: None,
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
        let (backend, reservation) = self.mutate_backend_for_stage(path)?;
        let res = backend.extensions().map_or_else(
            || backend.open_write_copy_stage_sized(path, size),
            |e| e.open_write_copy_stage_timed(path, size, mtime_ms),
        );
        if res.is_err() {
            if let Some(r) = reservation {
                self.rollback_stage_pin(r);
            }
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
