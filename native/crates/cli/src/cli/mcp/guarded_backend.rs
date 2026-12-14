//! Unified multi-anchor handle-bound mutating `Backend` + `BackendExtensions`
//! wrapper for `se mcp` file, patch, transfer, move, update, replace and undo
//! operations (Tor 2 T2-02, T2-03, R2-2, R2-7).
//!
//! Guarantees:
//! - Retains ONE confined anchor per `LocalBinding` (sorted longest-prefix-first),
//!   so multi-directory `replace` / cross-folder `move` / symlink-resolved writes
//!   always execute through the matching retained `ConfinedDirectory` handle.
//! - Refuses any local mutation outside all retained anchors (zero silent
//!   fallback to an unbound local backend); real remotes (`!is_local()`) never
//!   enter local `ConfinedDirectory` APIs.
//! - Cross-folder local renames descend step-by-step from BOTH retained anchor
//!   handles (no unbound `open_root`), re-verify policy & identities, and call
//!   `ConfinedDirectory::rename`.
#[path = "guarded_backend_ext.rs"]
mod ext;

use super::agent_route::Binding;
use super::project_guard::{LocalBinding, ProjectGuard};
use crate::project::{check_control_plane_for, AccessReach, Change};
use crate::vfs::{
    Backend, BackendExtensions, BackendHandle, BatchGet, BatchLimits, BatchPut, BatchPutOutcome,
    BatchSink, ConfinedLocalBackend, DedupeCandidate, DeleteDisposition, MountPathCapabilities,
    RootConfinement, Scheme, StagedWriteCapabilities, VfsMeta, VfsResult,
};
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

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

    /// Resolves the authorized backend for a mutating operation on `path`:
    /// - View or remote backends execute on `self.fallback` (already confined or remote).
    /// - Local non-view mutations REQUIRE a matching retained anchor (fail-closed!).
    ///   If `ConfinedLocalBackend` is supported on that volume, returns its confined
    ///   handle; if the filesystem genuinely does not support confinement (`None`),
    ///   returns `self.fallback` ONLY after re-verifying the retained anchor binding.
    pub(super) fn mutate_backend_for(&self, path: &str) -> VfsResult<&BackendHandle> {
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return Ok(&self.fallback);
        }
        let Some(anchor) = self.anchor_for(path) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Pfad `{path}` liegt außerhalb aller vorgebundenen Elternverzeichnisse."
                ),
            ));
        };
        if let Some(confined) = &anchor.confined {
            return Ok(confined);
        }
        let fresh = self.guard.fresh();
        anchor
            .binding
            .reverify(&fresh)
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        Ok(&self.fallback)
    }

    pub(super) fn mutate_backend_for_pair(&self, a: &str, b: &str) -> VfsResult<&BackendHandle> {
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return Ok(&self.fallback);
        }
        let Some(anc_a) = self.anchor_for(a) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Smart Explorer Projektschutz: Pfad `{a}` liegt außerhalb vorgebundener Elternverzeichnisse."),
            ));
        };
        let Some(anc_b) = self.anchor_for(b) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Smart Explorer Projektschutz: Pfad `{b}` liegt außerhalb vorgebundener Elternverzeichnisse."),
            ));
        };
        if anc_a.prefix == anc_b.prefix {
            if let Some(confined) = &anc_a.confined {
                return Ok(confined);
            }
        }
        let fresh = self.guard.fresh();
        anc_a
            .binding
            .reverify(&fresh)
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        anc_b
            .binding
            .reverify(&fresh)
            .map_err(|e| io::Error::new(io::ErrorKind::PermissionDenied, e))?;
        Ok(&self.fallback)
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
        if src_anc.prefix == dst_anc.prefix {
            if let Some(confined) = &src_anc.confined {
                return if replace {
                    confined.rename(src, dst)
                } else {
                    confined.rename_no_replace(src, dst)
                };
            }
        }
        // Cross-anchor local rename: descend relative to BOTH retained anchor
        // handles (never opening unbound paths), re-verify, then `rename`.
        let src_os = Path::new(src);
        let dst_os = Path::new(dst);
        let (Some(sp), Some(sn), Some(dp), Some(dn)) = (
            src_os.parent(),
            src_os.file_name(),
            dst_os.parent(),
            dst_os.file_name(),
        ) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Smart Explorer Projektschutz: Umbenennung ohne Elternverzeichnis abgelehnt.",
            ));
        };
        let from = ext::descend_retained(&src_anc.binding, sp)?;
        let to = ext::descend_retained(&dst_anc.binding, dp)?;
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
        self.mutate_backend_for_pair(src, stage)?
            .server_copy_to_stage(src, stage, size, cancel)
    }
    fn open_write_fresh(&self, path: &str, size: u64) -> VfsResult<Option<WriteStream>> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for(path)?.open_write_fresh(path, size)
    }
    fn copy_file(&self, src: &str, dst: &str) -> VfsResult<u64> {
        self.check_mutation(&[(dst, Change::Entry, AccessReach::Entry)])?;
        self.mutate_backend_for_pair(src, dst)?.copy_file(src, dst)
    }
    fn rename(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.rename_checked(src, dst, true)
    }
    fn rename_no_replace(&self, src: &str, dst: &str) -> VfsResult<()> {
        self.rename_checked(src, dst, false)
    }
    fn promote_staged(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.mutate_backend_for_pair(staged, destination)?
            .promote_staged(staged, destination)
    }
    fn promote_staged_to_id(
        &self,
        staged: &str,
        destination: &str,
        id: Option<&str>,
    ) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.mutate_backend_for_pair(staged, destination)?
            .promote_staged_to_id(staged, destination, id)
    }
    fn promote_staged_no_replace(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.mutate_backend_for_pair(staged, destination)?
            .promote_staged_no_replace(staged, destination)
    }
    fn promote_copy_stage(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.mutate_backend_for_pair(staged, destination)?
            .promote_copy_stage(staged, destination)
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
        self.mutate_backend_for(path)?.mkdir_all(path)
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
        self.mutate_backend_for(root)?.put_tree(src, root)
    }
    fn batch_limits(&self, dir: &str) -> Option<BatchLimits> {
        self.read_backend_for(dir).batch_limits(dir)
    }
    fn put_batch(
        &self,
        entries: &[BatchPut],
        data: &mut dyn Read,
    ) -> VfsResult<Vec<BatchPutOutcome>> {
        let targets: Vec<(&str, Change, AccessReach)> = entries
            .iter()
            .map(|e| (e.path.as_str(), Change::Entry, AccessReach::Entry))
            .collect();
        self.check_mutation(&targets)?;
        let mut backend: Option<&BackendHandle> = None;
        for e in entries {
            let b = self.mutate_backend_for(&e.path)?;
            if backend.is_none() {
                backend = Some(b);
            }
        }
        backend.unwrap_or(&self.fallback).put_batch(entries, data)
    }
    fn get_batch(&self, items: &[BatchGet], sink: &mut dyn BatchSink) -> VfsResult<()> {
        self.fallback.get_batch(items, sink)
    }
    fn apply_dedupe_plan(&self, plan: &[DedupeCandidate]) -> VfsResult<usize> {
        let targets: Vec<(&str, Change, AccessReach)> = plan
            .iter()
            .map(|item| (item.path.as_str(), Change::Entry, AccessReach::Entry))
            .collect();
        self.check_mutation(&targets)?;
        for item in plan {
            let _ = self.mutate_backend_for(&item.path)?;
        }
        self.fallback.apply_dedupe_plan(plan)
    }
}
