//! Unified multi-anchor handle-bound mutating `Backend` + `BackendExtensions`
//! wrapper for `se mcp` file, patch, transfer, move, update, replace and undo
//! operations (Tor 2 T2-02, T2-03, R2-2, R2-7, R3-01, R3-02).
//!
//! Guarantees:
//! - Retains ONE confined anchor per `LocalBinding` (sorted longest-prefix-first).
//! - Pins every concrete nested parent directory `(ConfinedDirectory, identity)`
//!   on first touch and re-verifies its live OS identity across multi-step
//!   Stage -> Publish / Rename flows so swapping an intermediate subdirectory
//!   under an unchanged root anchor is caught immediately (`R3-02`).
//! - Executes ALL local mutations exclusively through retained/pinned
//!   `ConfinedDirectory` / `ConfinedLocalBackend` handles while protection is
//!   active — zero silent fallback to an unbound local backend, including for
//!   `copy_file`, `promote_staged*`, `put_batch`, `apply_dedupe_plan`, and
//!   unconfinable volumes (`R3-01`). Real remotes (`!is_local()`) stay on
//!   `self.fallback`.
#[path = "guarded_backend_ext.rs"]
mod ext;

use super::agent_route::Binding;
use super::project_guard::{LocalBinding, ProjectGuard};
use crate::local_access::ConfinedDirectory;
use crate::project::{check_control_plane_for, AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, BatchGet, BatchLimits, BatchPut, BatchPutOutcome,
    BatchSink, ConfinedLocalBackend, DedupeCandidate, DeleteDisposition, MountPathCapabilities,
    RootConfinement, Scheme, StagedWriteCapabilities, VfsMeta, VfsResult,
};
use std::collections::BTreeMap;
use std::ffi::OsStr;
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
    pub(super) pinned_parents: Arc<Mutex<BTreeMap<String, (ConfinedDirectory, String)>>>,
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
        let mut anchors = Vec::new();
        if view_binding.is_none() && fallback.is_local() {
            for bound in &bindings {
                let prefix = ext::anchor_prefix(&bound.parent_path);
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
            .find(|a| ext::prefix_matches(&a.prefix, path))
    }

    pub(super) fn read_backend_for(&self, path: &str) -> &BackendHandle {
        self.anchor_for(path)
            .and_then(|a| a.confined.as_ref())
            .unwrap_or(&self.fallback)
    }

    /// Resolves a handle-bound mutating backend for `path` (Tor 2 R3-01/R3-02):
    /// - View or remote backends execute on `self.fallback`.
    /// - Local non-view mutations pin the exact concrete parent directory via
    ///   step-by-step descent from the retained anchor and wrap that pinned
    ///   `ConfinedDirectory` directly in `ConfinedLocalBackend`.
    /// - When the volume does not support root confinement (`Ok(None)`),
    ///   refuses fail-closed whenever protection is enforcing/unreadable.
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
        let (pinned_dir, pinned_prefix) = self.pin_and_open_parent(anchor, path)?;
        match ConfinedLocalBackend::from_confined(pinned_dir, &pinned_prefix)? {
            Some(confined) => Ok(Arc::new(confined)),
            None => self.unconfinable_fallback(anchor, path),
        }
    }

    /// Like [`mutate_backend_for`], allowing `mkdir_all` when intermediate
    /// parents do not exist yet by using the retained anchor's confined handle
    /// after pinning the deepest existing ancestor.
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
        let _ = self.pin_deepest_existing_ancestor(anchor, path)?;
        match &anchor.confined {
            Some(confined) => Ok(confined.clone()),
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
        // Pin & verify BOTH concrete parent directories relative to their retained anchors (R3-01/R3-02).
        let (from, _) = self.pin_and_open_parent(src_anc, src)?;
        let (to, _) = self.pin_and_open_parent(dst_anc, dst)?;
        self.check_mutation(&[
            (src, Change::Tree, AccessReach::Tree),
            (dst, Change::Entry, AccessReach::Entry),
        ])?;
        from.rename(OsStr::new(sn), &to, OsStr::new(dn), replace)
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
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.open_write_new(path)
    }
    fn open_write_copy_stage(&self, path: &str) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.open_write_copy_stage(path)
    }
    fn open_write_copy_stage_sized(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?
            .open_write_copy_stage_sized(path, size)
    }
    fn open_write_copy_stage_unsynced(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?
            .open_write_copy_stage_unsynced(path, size)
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
        // Local cross-anchor copy falls back cleanly to handle-bound staged read+write.
        if let (Some(a), Some(b)) = (self.anchor_for(src), self.anchor_for(stage)) {
            if a.prefix == b.prefix {
                if let Some(confined) = &a.confined {
                    return confined.server_copy_to_stage(src, stage, size, cancel);
                }
            }
        }
        Ok(None)
    }
    fn open_write_fresh(&self, path: &str, size: u64) -> VfsResult<Option<WriteStream>> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.open_write_fresh(path, size)
    }
    fn copy_file(&self, src: &str, dst: &str) -> VfsResult<u64> {
        self.check_mutation(&[(dst, Change::Entry, AccessReach::Entry)])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.copy_file(src, dst);
        }
        let dst_backend = self.mutate_backend_for(dst)?;
        let mut reader = self.read_backend_for(src).open_read(src)?;
        let mut writer = dst_backend.open_write(dst)?;
        let n = io::copy(&mut reader, &mut writer)?;
        writer.flush()?;
        Ok(n)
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
        self.mutate_backend_for(path)?.remove_file(path)
    }
    fn remove_file_id(&self, path: &str, id: Option<&str>) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.remove_file_id(path, id)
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
        self.mutate_backend_for(stage)?.discard_copy_stage(stage)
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
