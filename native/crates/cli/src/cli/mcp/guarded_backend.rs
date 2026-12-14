//! Unified multi-anchor handle-bound mutating `Backend` + `BackendExtensions`
//! wrapper for `se mcp` file, patch, transfer, move, update, replace and undo
//! operations (Tor 2 T2-02, T2-03, R2-2, R2-7, R3-01, R3-02, R4-01..03, R4-13).
//!
//! Guarantees:
//! - Retains ONE confined anchor per `LocalBinding` (sorted longest-prefix-first).
//! - Pins concrete nested parent directories `(ConfinedDirectory, identity)`
//!   for the exact lifetime of pending staged files (`guarded_backend_pins.rs`)
//!   and releases the handle once the last stage in that parent completes.
//! - Executes ALL local mutations exclusively through retained/verified
//!   `ConfinedDirectory` / `ConfinedLocalBackend` handles while protection is
//!   active — zero silent fallback to an unbound local backend, including for
//!   `copy_file`, `server_copy_to_stage`, `promote_staged*`, `mkdir_all`,
//!   `put_tree`, `put_batch`, `apply_dedupe_plan`, and unconfinable volumes.
#[path = "guarded_backend_ext.rs"]
mod ext;
#[path = "guarded_backend_ops.rs"]
mod ops;
#[path = "guarded_backend_pins.rs"]
mod pins;

use super::agent_route::Binding;
use super::project_guard::{LocalBinding, ProjectGuard};
use crate::project::{check_control_plane_for, AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, BatchGet, BatchLimits, BatchPut, BatchPutOutcome,
    BatchSink, ConfinedLocalBackend, DedupeCandidate, DeleteDisposition, MountPathCapabilities,
    OpenedReadSource, RootConfinement, Scheme, StagedWriteCapabilities, VfsMeta, VfsResult,
};
use pins::{anchor_prefix, prefix_matches, same_parent_key, PinMap, StageReservation};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

pub(super) type ReadStream = Box<dyn Read + Send>;
pub(super) type WriteStream = Box<dyn Write + Send>;

#[derive(Clone)]
pub(super) struct AnchoredDir {
    pub(super) prefix: String,
    pub(super) binding: LocalBinding,
    pub(super) confined: Option<BackendHandle>,
}

pub(super) struct GuardedBackend {
    pub(super) anchors: Vec<AnchoredDir>,
    pinned_parents: PinMap,
    pub(super) fallback: BackendHandle,
    pub(super) guard: Arc<ProjectGuard>,
    pub(super) bindings: Vec<LocalBinding>,
    pub(super) view_binding: Option<Arc<Binding>>,
}

impl GuardedBackend {
    pub(super) fn wrap(
        fallback: BackendHandle,
        guard: ProjectGuard,
        bindings: Vec<LocalBinding>,
        view_binding: Option<Arc<Binding>>,
    ) -> Result<BackendHandle, String> {
        Self::wrap_arc(fallback, guard, bindings, view_binding).map(|g| g as BackendHandle)
    }

    pub(super) fn wrap_arc(
        fallback: BackendHandle,
        guard: ProjectGuard,
        bindings: Vec<LocalBinding>,
        view_binding: Option<Arc<Binding>>,
    ) -> Result<Arc<Self>, String> {
        let mut anchors = Vec::new();
        if view_binding.is_none() && fallback.is_local() {
            for bound in &bindings {
                let prefix = anchor_prefix(&bound.parent_path);
                let confined =
                    ConfinedLocalBackend::from_confined(bound.parent_handle.clone(), &prefix)
                        .map_err(|e| {
                            format!(
                        "Smart Explorer Projektschutz: Elternhandle `{}` nicht bindbar ({e}).",
                        bound.parent_path.display()
                    )
                        })?
                        .map(|c| Arc::new(c) as BackendHandle);
                anchors.push(AnchoredDir {
                    prefix,
                    binding: bound.clone(),
                    confined,
                });
            }
            anchors.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
        }
        Ok(Arc::new(Self {
            anchors,
            pinned_parents: Arc::new(Mutex::new(BTreeMap::new())),
            fallback,
            guard: Arc::new(guard),
            bindings,
            view_binding,
        }))
    }

    pub(super) fn anchor_for(&self, path: &str) -> Option<&AnchoredDir> {
        self.anchors
            .iter()
            .find(|a| prefix_matches(&a.prefix, path))
    }

    pub(super) fn read_backend_for(&self, path: &str) -> &BackendHandle {
        self.anchor_for(path)
            .and_then(|a| a.confined.as_ref())
            .unwrap_or(&self.fallback)
    }

    /// Resolves a handle-bound mutating backend for `path` without adding a
    /// long-lived pin (verifying against any active stage pin; Tor 2 R4-13).
    pub(super) fn mutate_backend_for(&self, path: &str) -> VfsResult<BackendHandle> {
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return Ok(self.fallback.clone());
        }
        let Some(anchor) = self.anchor_for(path) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Pfad `{path}` liegt außerhalb aller vorgebundenen Elternverzeichnisse."
                ),
            ));
        };
        let (parent_dir, parent_prefix) = self.open_verified_parent(anchor, path)?;
        match ConfinedLocalBackend::from_confined(parent_dir, &parent_prefix)? {
            Some(confined) => Ok(Arc::new(confined)),
            None => self.unconfinable_fallback(anchor, path),
        }
    }

    /// Resolves a handle-bound mutating backend for a staged file `stage_path`,
    /// returning an owned [`StageReservation`] that rolls back ONLY this
    /// caller's registration on `from_confined` or writer error (Tor 2 R5-01).
    fn mutate_backend_for_stage(
        &self,
        stage_path: &str,
    ) -> VfsResult<(BackendHandle, Option<StageReservation>)> {
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return Ok((self.fallback.clone(), None));
        }
        let Some(anchor) = self.anchor_for(stage_path) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Pfad `{stage_path}` liegt außerhalb aller vorgebundenen Elternverzeichnisse."
                ),
            ));
        };
        let (parent_dir, parent_prefix, reservation) = self.pin_stage_parent(anchor, stage_path)?;
        match ConfinedLocalBackend::from_confined(parent_dir, &parent_prefix) {
            Ok(Some(confined)) => Ok((Arc::new(confined), Some(reservation))),
            Ok(None) => {
                self.rollback_stage_pin(reservation);
                self.unconfinable_fallback(anchor, stage_path)
                    .map(|b| (b, None))
            }
            Err(err) => {
                self.rollback_stage_pin(reservation);
                Err(err)
            }
        }
    }

    /// Descends from the retained anchor to the deepest existing ancestor of
    /// `path` (stopping ONLY on `NotFound`) and wraps THAT concrete ancestor
    /// handle directly in `ConfinedLocalBackend` for `mkdir_all`/`put_tree`
    /// (Tor 2 R4-03).
    pub(super) fn mutate_backend_for_mkdir_all(&self, path: &str) -> VfsResult<BackendHandle> {
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return Ok(self.fallback.clone());
        }
        let Some(anchor) = self.anchor_for(path) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Pfad `{path}` liegt außerhalb aller vorgebundenen Elternverzeichnisse."
                ),
            ));
        };
        let (deepest_dir, deepest_prefix) = self.open_deepest_existing_ancestor(anchor, path)?;
        match ConfinedLocalBackend::from_confined(deepest_dir, &deepest_prefix)? {
            Some(confined) => Ok(Arc::new(confined)),
            None => self.unconfinable_fallback(anchor, path),
        }
    }

    pub(super) fn unconfinable_fallback(
        &self,
        anchor: &AnchoredDir,
        path: &str,
    ) -> VfsResult<BackendHandle> {
        let fresh = self.guard.fresh();
        let snap = fresh.snapshot();
        if snap.is_enforcing() || snap.unreadable_reason().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Dateisystem für `{path}` unterstützt keine handle-gebundene Eingrenzung – ungebundene lokale Mutation verweigert."
                ),
            ));
        }
        anchor
            .binding
            .reverify(&fresh)
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        Ok(self.fallback.clone())
    }

    pub(super) fn check_mutation(&self, targets: &[(&str, Change, AccessReach)]) -> VfsResult<()> {
        let denied = |msg: String| io::Error::new(io::ErrorKind::PermissionDenied, msg);
        if let Some(binding) = &self.view_binding {
            let snapshot = self.guard.fresh().snapshot();
            binding
                .view
                .verify_live_authorization(&snapshot)
                .map_err(|e| {
                    denied(format!(
                        "Smart Explorer Projektschutz: Sichtberechtigung ungültig ({e})."
                    ))
                })?;
            if snapshot.is_enforcing() {
                for (path, _, reach) in targets {
                    check_control_plane_for(Path::new(path), *reach, Some(binding.view.path()))
                        .map_err(denied)?;
                }
            }
            return Ok(());
        }
        let fresh = self.guard.fresh();
        for bound in &self.bindings {
            bound.reverify(&fresh).map_err(denied)?;
        }
        for (path, change, reach) in targets {
            fresh
                .check_local_reach(Path::new(path), *change, *reach)
                .map_err(denied)?;
        }
        Ok(())
    }

    fn open_staged_writer(
        &self,
        path: &str,
        open: impl FnOnce(&BackendHandle) -> VfsResult<WriteStream>,
    ) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        let (backend, reservation) = self.mutate_backend_for_stage(path)?;
        let res = open(&backend);
        if res.is_err() {
            if let Some(r) = reservation {
                self.rollback_stage_pin(r);
            }
        }
        res
    }
}

impl Backend for GuardedBackend {
    fn scheme(&self) -> Scheme {
        self.fallback.scheme()
    }
    fn root_display(&self) -> String {
        self.fallback.root_display()
    }
    fn state_identity(&self) -> String {
        self.fallback.state_identity()
    }
    fn namespace_identity(&self) -> String {
        self.fallback.namespace_identity()
    }
    fn extensions(&self) -> Option<&dyn BackendExtensions> {
        Some(self)
    }
    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.read_backend_for(path).list_dir(path)
    }
    fn list_dir_for_sync(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.read_backend_for(path).list_dir_for_sync(path)
    }
    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.read_backend_for(path).stat(path)
    }
    fn try_exists(&self, path: &str) -> VfsResult<bool> {
        self.read_backend_for(path).try_exists(path)
    }
    fn item_id(&self, path: &str) -> VfsResult<Option<String>> {
        self.read_backend_for(path).item_id(path)
    }
    fn open_read(&self, path: &str) -> VfsResult<ReadStream> {
        self.read_backend_for(path).open_read(path)
    }
    fn open_read_with_perms(&self, path: &str) -> VfsResult<OpenedReadSource> {
        self.read_backend_for(path).open_read_with_perms(path)
    }
    fn open_read_id(&self, path: &str, id: Option<&str>) -> VfsResult<ReadStream> {
        self.read_backend_for(path).open_read_id(path, id)
    }
    fn open_read_at(
        &self,
        path: &str,
        id: Option<&str>,
        offset: u64,
    ) -> VfsResult<Option<ReadStream>> {
        self.read_backend_for(path).open_read_at(path, id, offset)
    }
    fn open_write(&self, path: &str) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.open_write(path)
    }
    fn open_write_new(&self, path: &str) -> VfsResult<WriteStream> {
        self.open_staged_writer(path, |b| b.open_write_new(path))
    }
    fn open_write_copy_stage(&self, path: &str) -> VfsResult<WriteStream> {
        self.open_staged_writer(path, |b| b.open_write_copy_stage(path))
    }
    fn open_write_copy_stage_sized(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.open_staged_writer(path, |b| b.open_write_copy_stage_sized(path, size))
    }
    fn open_write_copy_stage_unsynced(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.open_staged_writer(path, |b| b.open_write_copy_stage_unsynced(path, size))
    }
    fn server_copy_to_stage(
        &self,
        src: &str,
        stage: &str,
        size: u64,
        cancel: &AtomicBool,
    ) -> VfsResult<Option<u64>> {
        self.check_mutation(&[(stage, Change::Entry, AccessReach::Entry)])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.server_copy_to_stage(src, stage, size, cancel);
        }
        // Only run the fast-path inside the pinned concrete stage parent directory;
        // cross-directory local copies return `Ok(None)` so the caller uses the
        // handle-bound staged writer (Tor 2 R4-01).
        if !same_parent_key(src, stage) {
            return Ok(None);
        }
        let (stage_backend, reservation) = self.mutate_backend_for_stage(stage)?;
        let res = stage_backend.server_copy_to_stage(src, stage, size, cancel);
        if !matches!(res, Ok(Some(_))) {
            if let Some(r) = reservation {
                self.rollback_stage_pin(r);
            }
        }
        res
    }
    fn open_write_fresh(&self, path: &str, size: u64) -> VfsResult<Option<WriteStream>> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        let (backend, reservation) = self.mutate_backend_for_stage(path)?;
        let res = backend.open_write_fresh(path, size);
        if !matches!(res, Ok(Some(_))) {
            if let Some(r) = reservation {
                self.rollback_stage_pin(r);
            }
        }
        res
    }
    fn copy_file(&self, src: &str, dst: &str) -> VfsResult<u64> {
        self.copy_file_checked(src, dst)
    }
    fn rename(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.rename_checked(src, dst, true)
    }
    fn rename_no_replace(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.rename_checked(src, dst, false)
    }
    fn promote_staged(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.promote_checked(staged, destination, None, true, false)
    }
    fn promote_staged_to_id(
        &self,
        staged: &str,
        destination: &str,
        id: Option<&str>,
    ) -> VfsResult<()> {
        self.promote_checked(staged, destination, id, true, false)
    }
    fn promote_staged_no_replace(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.promote_checked(staged, destination, None, false, false)
    }
    fn promote_copy_stage(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.promote_checked(staged, destination, None, true, true)
    }
    fn remove_file(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.remove_file(path)?;
        self.release_stage_pin(path);
        Ok(())
    }
    fn remove_file_id(&self, path: &str, id: Option<&str>) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.remove_file_id(path, id)?;
        self.release_stage_pin(path);
        Ok(())
    }
    fn remove_dir(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Tree, AccessReach::Tree)])?;
        self.mutate_backend_for(path)?.remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for_mkdir_all(path)?.mkdir_all(path)
    }
    fn create_dir(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.create_dir(path)
    }
    fn create_dir_new(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.create_dir_new(path)
    }
    fn discard_copy_stage(&self, stage: &str) -> VfsResult<()> {
        self.check_mutation(&[(stage, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(stage)?.discard_copy_stage(stage)?;
        self.release_stage_pin(stage);
        Ok(())
    }
    fn delete_disposition(&self) -> DeleteDisposition {
        self.fallback.delete_disposition()
    }
    fn flow_key(&self, path: &str) -> String {
        self.fallback.flow_key(path)
    }
    fn flow_identity(&self, path: &str) -> String {
        self.fallback.flow_identity(path)
    }
    fn rename_overwrites(&self) -> bool {
        self.fallback.rename_overwrites()
    }
    fn staged_write_capabilities(&self, root: &str) -> StagedWriteCapabilities {
        self.read_backend_for(root).staged_write_capabilities(root)
    }
    fn root_confinement(&self, root: &str) -> RootConfinement {
        self.read_backend_for(root).root_confinement(root)
    }
    fn mount_path_capabilities(&self, root: &str) -> VfsResult<MountPathCapabilities> {
        self.read_backend_for(root).mount_path_capabilities(root)
    }
    fn is_local(&self) -> bool {
        self.fallback.is_local()
    }
    fn put_tree(&self, src: &Path, root: &str) -> VfsResult<u64> {
        self.check_mutation(&[(root, Change::Tree, AccessReach::Tree)])?;
        self.mutate_backend_for_mkdir_all(root)?.put_tree(src, root)
    }
    fn batch_limits(&self, dir: &str) -> Option<BatchLimits> {
        self.read_backend_for(dir).batch_limits(dir)
    }
    fn put_batch(
        &self,
        entries: &[BatchPut],
        data: &mut dyn Read,
    ) -> VfsResult<Vec<BatchPutOutcome>> {
        self.put_batch_checked(entries, data)
    }
    fn get_batch(&self, items: &[BatchGet], sink: &mut dyn BatchSink) -> VfsResult<()> {
        self.fallback.get_batch(items, sink)
    }
    fn apply_dedupe_plan(&self, plan: &[DedupeCandidate]) -> VfsResult<usize> {
        self.apply_dedupe_checked(plan)
    }
}
