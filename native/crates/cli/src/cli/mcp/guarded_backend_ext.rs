//! `BackendExtensions` implementation for `GuardedBackend` (split from
//! `guarded_backend.rs` to stay well under 500 lines; Tor 2 T2-02, T2-03, R2-2).
use super::{AnchoredDir, GuardedBackend, WriteStream};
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
        self.mutate_backend_for_pair(staged, destination)?
            .extensions()
            .map_or(Ok(false), |e| {
                e.replace_staged_reversible(staged, destination, retained)
            })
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
        let backend = self.mutate_backend_for(path)?;
        backend.extensions().map_or_else(
            || backend.open_write_copy_stage_sized(path, size),
            |e| e.open_write_copy_stage_timed(path, size, mtime_ms),
        )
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

pub(super) fn descend_retained(
    binding: &super::super::project_guard::LocalBinding,
    target_dir: &std::path::Path,
) -> VfsResult<crate::local_access::ConfinedDirectory> {
    let mut cur = binding.parent_handle.clone();
    let rel = target_dir
        .strip_prefix(&binding.parent_path)
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "Smart Explorer Projektschutz: Ordner `{}` liegt nicht unter gebundenem Anker `{}`.",
                    target_dir.display(),
                    binding.parent_path.display()
                ),
            )
        })?;
    for comp in rel.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::Normal(seg) => cur = cur.child(seg)?,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Smart Explorer Projektschutz: unzulässiger Pfadbestandteil beim Abstieg.",
                ));
            }
        }
    }
    Ok(cur)
}

pub(super) fn anchor_prefix(path: &std::path::Path) -> String {
    let fold = crate::project::fold_case();
    let raw = if fold {
        path.to_string_lossy().replace('\\', "/")
    } else {
        path.to_string_lossy().into_owned()
    };
    if raw == "/" {
        return "/".into();
    }
    if fold && raw.len() == 3 && raw.as_bytes()[1] == b':' && raw.ends_with('/') {
        return raw;
    }
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() && raw.starts_with('/') {
        "/".into()
    } else if fold && trimmed.len() == 2 && trimmed.as_bytes()[1] == b':' {
        format!("{trimmed}/")
    } else {
        trimmed.to_string()
    }
}

pub(super) fn prefix_matches(prefix: &str, path: &str) -> bool {
    let fold = crate::project::fold_case();
    let norm = if fold {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };
    if prefix == "/" {
        return norm.starts_with('/');
    }
    if fold && prefix.len() == 3 && prefix.as_bytes()[1] == b':' && prefix.ends_with('/') {
        let pl = norm.to_lowercase();
        let pre = prefix.to_lowercase();
        return pl.starts_with(&pre) || pl == pre.trim_end_matches('/');
    }
    let p = norm.trim_end_matches('/');
    if fold {
        let pl = p.to_lowercase();
        let pre = prefix.to_lowercase();
        pl == pre || pl.strip_prefix(&pre).is_some_and(|r| r.starts_with('/'))
    } else {
        p == prefix || p.strip_prefix(prefix).is_some_and(|r| r.starts_with('/'))
    }
}
