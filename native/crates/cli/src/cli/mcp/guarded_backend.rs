//! Unified handle-bound mutating `Backend` + `BackendExtensions` wrapper for
//! `se mcp` file, patch, transfer, move, update, replace and undo operations
//! (Tor 2 T2-02 & T2-03).
//!
//! Guarantees:
//! - Every final path (including `KeepBoth` reserved names, `Update` targets,
//!   renames, staged promotes, `replace` per-file publishes/renames, `undo`
//!   restores, directory creations and source removals) is re-checked against
//!   fresh `ProjectGuard` AND every retained `LocalBinding` right before the
//!   OS syscall.
//! - When local confinement is supported by the filesystem, mutations execute
//!   through `ConfinedLocalBackend::from_confined` on the already-verified
//!   `ConfinedDirectory` handle without reopening paths; cross-folder local
//!   renames execute through `ConfinedDirectory::rename` on freshly verified
//!   source & destination directory handles.
#[path = "guarded_backend_ext.rs"]
mod ext;

use super::agent_route::Binding;
use super::project_guard::{LocalBinding, ProjectGuard};
use crate::local_access::ConfinedDirectory;
use crate::project::{check_control_plane_for, fold_case, AccessReach, Change};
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

pub(super) struct GuardedBackend {
    inner: BackendHandle,
    fallback: BackendHandle,
    confined_prefix: Option<String>,
    guard: Arc<ProjectGuard>,
    bindings: Vec<LocalBinding>,
    view_binding: Option<Arc<Binding>>,
}

impl GuardedBackend {
    pub(super) fn wrap(
        fallback: BackendHandle,
        guard: ProjectGuard,
        bindings: Vec<LocalBinding>,
        view_binding: Option<Arc<Binding>>,
    ) -> Result<BackendHandle, String> {
        let mut inner = fallback.clone();
        let mut confined_prefix = None;
        if view_binding.is_none() && fallback.is_local() {
            if let Some(anchor) = bindings.last() {
                let prefix = slash_prefix(&anchor.parent_path);
                if let Some(confined) =
                    ConfinedLocalBackend::from_confined(anchor.parent_handle.clone(), &prefix)
                        .map_err(|e| {
                            format!(
                        "Smart Explorer Projektschutz: Elternhandle `{}` nicht bindbar ({e}).",
                        anchor.parent_path.display()
                    )
                        })?
                {
                    inner = Arc::new(confined);
                    confined_prefix = Some(prefix);
                }
            }
        }
        Ok(Arc::new(Self {
            inner,
            fallback,
            confined_prefix,
            guard: Arc::new(guard),
            bindings,
            view_binding,
        }))
    }

    fn covers(&self, path: &str) -> bool {
        let Some(prefix) = self.confined_prefix.as_deref() else {
            return false;
        };
        let norm = path.replace('\\', "/");
        let p = norm.trim_end_matches('/');
        if prefix.is_empty() {
            return p.starts_with('/');
        }
        if fold_case() {
            let pl = p.to_lowercase();
            let pre = prefix.to_lowercase();
            pl == pre || pl.strip_prefix(&pre).is_some_and(|r| r.starts_with('/'))
        } else {
            p == prefix || p.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
        }
    }

    fn backend_for(&self, path: &str) -> &BackendHandle {
        if self.covers(path) {
            &self.inner
        } else {
            &self.fallback
        }
    }

    fn backend_for_pair(&self, a: &str, b: &str) -> &BackendHandle {
        if self.covers(a) && self.covers(b) {
            &self.inner
        } else {
            &self.fallback
        }
    }

    fn check_mutation(&self, targets: &[(&str, Change, AccessReach)]) -> VfsResult<()> {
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

    fn rename_checked(&self, src: &str, dst: &str, replace: bool) -> VfsResult<()> {
        self.check_mutation(&[
            (src, Change::Tree, AccessReach::Tree),
            (dst, Change::Entry, AccessReach::Entry),
        ])?;
        if self.covers(src) && self.covers(dst) {
            return if replace {
                self.inner.rename(src, dst)
            } else {
                self.inner.rename_no_replace(src, dst)
            };
        }
        if self.fallback.is_local() && self.view_binding.is_none() {
            let src_os = Path::new(src);
            let dst_os = Path::new(dst);
            if let (Some(sp), Some(sn), Some(dp), Some(dn)) = (
                src_os.parent(),
                src_os.file_name(),
                dst_os.parent(),
                dst_os.file_name(),
            ) {
                let from = ConfinedDirectory::open_root(sp)?;
                let to = ConfinedDirectory::open_root(dp)?;
                self.check_mutation(&[
                    (src, Change::Tree, AccessReach::Tree),
                    (dst, Change::Entry, AccessReach::Entry),
                ])?;
                return from.rename(OsStr::new(sn), &to, OsStr::new(dn), replace);
            }
        }
        if replace {
            self.fallback.rename(src, dst)
        } else {
            self.fallback.rename_no_replace(src, dst)
        }
    }
}

fn slash_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() && raw.starts_with('/') {
        "/".into()
    } else {
        trimmed.to_string()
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
        self.backend_for(path).list_dir(path)
    }
    fn list_dir_for_sync(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.backend_for(path).list_dir_for_sync(path)
    }
    fn has_duplicate_file_names(&self) -> bool {
        self.fallback.has_duplicate_file_names()
    }
    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        self.backend_for(path).stat(path)
    }
    fn try_exists(&self, path: &str) -> VfsResult<bool> {
        self.backend_for(path).try_exists(path)
    }
    fn item_id(&self, path: &str) -> VfsResult<Option<String>> {
        self.backend_for(path).item_id(path)
    }
    fn open_read(&self, path: &str) -> VfsResult<ReadStream> {
        self.backend_for(path).open_read(path)
    }
    fn open_read_id(&self, path: &str, id: Option<&str>) -> VfsResult<ReadStream> {
        self.backend_for(path).open_read_id(path, id)
    }
    fn open_read_at(
        &self,
        path: &str,
        id: Option<&str>,
        offset: u64,
    ) -> VfsResult<Option<ReadStream>> {
        self.backend_for(path).open_read_at(path, id, offset)
    }
    fn open_write(&self, path: &str) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).open_write(path)
    }
    fn open_write_new(&self, path: &str) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).open_write_new(path)
    }
    fn open_write_copy_stage(&self, path: &str) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).open_write_copy_stage(path)
    }
    fn open_write_copy_stage_sized(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path)
            .open_write_copy_stage_sized(path, size)
    }
    fn open_write_copy_stage_unsynced(&self, path: &str, size: u64) -> VfsResult<WriteStream> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path)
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
        self.backend_for_pair(src, stage)
            .server_copy_to_stage(src, stage, size, cancel)
    }
    fn open_write_fresh(&self, path: &str, size: u64) -> VfsResult<Option<WriteStream>> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).open_write_fresh(path, size)
    }
    fn copy_file(&self, src: &str, dst: &str) -> VfsResult<u64> {
        self.check_mutation(&[(dst, Change::Entry, AccessReach::Entry)])?;
        self.backend_for_pair(src, dst).copy_file(src, dst)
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
        self.backend_for_pair(staged, destination)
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
        self.backend_for_pair(staged, destination)
            .promote_staged_to_id(staged, destination, id)
    }
    fn promote_staged_no_replace(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.backend_for_pair(staged, destination)
            .promote_staged_no_replace(staged, destination)
    }
    fn promote_copy_stage(&self, staged: &str, destination: &str) -> VfsResult<()> {
        self.check_mutation(&[
            (staged, Change::Entry, AccessReach::Entry),
            (destination, Change::Entry, AccessReach::Entry),
        ])?;
        self.backend_for_pair(staged, destination)
            .promote_copy_stage(staged, destination)
    }
    fn remove_file(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).remove_file(path)
    }
    fn remove_file_id(&self, path: &str, id: Option<&str>) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).remove_file_id(path, id)
    }
    fn remove_dir(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Tree, AccessReach::Tree)])?;
        self.backend_for(path).remove_dir(path)
    }
    fn mkdir_all(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).mkdir_all(path)
    }
    fn create_dir(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).create_dir(path)
    }
    fn create_dir_new(&self, path: &str) -> VfsResult<()> {
        self.check_mutation(&[(path, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(path).create_dir_new(path)
    }
    fn discard_copy_stage(&self, stage: &str) -> VfsResult<()> {
        self.check_mutation(&[(stage, Change::Entry, AccessReach::Entry)])?;
        self.backend_for(stage).discard_copy_stage(stage)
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
        self.backend_for(root).staged_write_capabilities(root)
    }
    fn root_confinement(&self, root: &str) -> RootConfinement {
        if self.covers(root) {
            self.inner.root_confinement(root)
        } else {
            self.fallback.root_confinement(root)
        }
    }
    fn mount_path_capabilities(&self, root: &str) -> VfsResult<MountPathCapabilities> {
        self.backend_for(root).mount_path_capabilities(root)
    }
    fn is_local(&self) -> bool {
        self.fallback.is_local()
    }
    fn put_tree(&self, src: &Path, root: &str) -> VfsResult<u64> {
        self.check_mutation(&[(root, Change::Tree, AccessReach::Tree)])?;
        self.backend_for(root).put_tree(src, root)
    }
    fn batch_limits(&self, dir: &str) -> Option<BatchLimits> {
        self.backend_for(dir).batch_limits(dir)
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
        self.fallback.put_batch(entries, data)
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
        self.fallback.apply_dedupe_plan(plan)
    }
}
