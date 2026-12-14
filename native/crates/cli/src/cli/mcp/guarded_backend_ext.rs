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
        let p_s = anchor_prefix(
            Path::new(staged)
                .parent()
                .unwrap_or_else(|| Path::new(staged)),
        );
        let p_d = anchor_prefix(
            Path::new(destination)
                .parent()
                .unwrap_or_else(|| Path::new(destination)),
        );
        let p_r = anchor_prefix(
            Path::new(retained)
                .parent()
                .unwrap_or_else(|| Path::new(retained)),
        );
        if p_s != p_d || p_s != p_r {
            return Ok(false);
        }
        b_staged.extensions().map_or(Ok(false), |e| {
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

impl GuardedBackend {
    /// Descends from retained `anchor` to the concrete immediate parent of
    /// `path`, pins `(ConfinedDirectory, identity)` on first touch, and
    /// verifies unchanged identity on every subsequent touch (Tor 2 R3-02).
    pub(super) fn pin_and_open_parent(
        &self,
        anchor: &AnchoredDir,
        path: &str,
    ) -> VfsResult<(crate::local_access::ConfinedDirectory, String)> {
        let p = std::path::Path::new(path);
        let parent_dir = p.parent().unwrap_or(p);
        let dir = descend_retained(&anchor.binding, parent_dir)?;
        let live_id = dir.identity()?;
        let key = anchor_prefix(parent_dir);
        let mut pins = self
            .pinned_parents
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some((pinned_handle, pinned_id)) = pins.get(&key) {
            let held_id = pinned_handle.identity()?;
            if &live_id != pinned_id || &held_id != pinned_id {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "Smart Explorer Projektschutz: Unterordner `{}` wurde zwischen Schritt und Veröffentlichung ausgetauscht.",
                        parent_dir.display()
                    ),
                ));
            }
            return Ok((pinned_handle.clone(), key));
        }
        pins.insert(key.clone(), (dir.clone(), live_id));
        Ok((dir, key))
    }

    /// Pins the deepest existing ancestor of `path` beneath `anchor` (used for
    /// `mkdir_all` / `put_tree` before missing subfolders are created).
    pub(super) fn pin_deepest_existing_ancestor(
        &self,
        anchor: &AnchoredDir,
        path: &str,
    ) -> VfsResult<(crate::local_access::ConfinedDirectory, String)> {
        let mut cur = std::path::Path::new(path);
        while cur != anchor.binding.parent_path.as_path() {
            if let Ok(dir) = descend_retained(&anchor.binding, cur) {
                let live_id = dir.identity()?;
                let key = anchor_prefix(cur);
                let mut pins = self
                    .pinned_parents
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if let Some((pinned_handle, pinned_id)) = pins.get(&key) {
                    let held_id = pinned_handle.identity()?;
                    if &live_id != pinned_id || &held_id != pinned_id {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            format!(
                                "Smart Explorer Projektschutz: Unterordner `{}` wurde während des Vorgangs ausgetauscht.",
                                cur.display()
                            ),
                        ));
                    }
                    return Ok((pinned_handle.clone(), key));
                }
                pins.insert(key.clone(), (dir.clone(), live_id));
                return Ok((dir, key));
            }
            match cur.parent() {
                Some(parent) if parent != cur => cur = parent,
                _ => break,
            }
        }
        Ok((anchor.binding.parent_handle.clone(), anchor.prefix.clone()))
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
        // Every entry must be pinned & belong to a single confined anchor; otherwise
        // return Unsupported so the caller uses handle-bound per-file writes (R3-01).
        let mut common_prefix: Option<String> = None;
        let mut common_backend: Option<crate::vfs::BackendHandle> = None;
        for entry in entries {
            let b = self.mutate_backend_for(&entry.path)?;
            let parent_key = anchor_prefix(
                std::path::Path::new(&entry.path)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new(&entry.path)),
            );
            match &common_prefix {
                None => {
                    common_prefix = Some(parent_key);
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
        let mut confined_handle: Option<crate::vfs::BackendHandle> = None;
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
