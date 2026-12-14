//! Checked handle-bound `rename`, staged `copy_file`, `promote`, `put_batch`,
//! and `apply_dedupe_plan` helpers for `GuardedBackend` (split from
//! `guarded_backend_ext.rs` to keep every file well under 500 lines;
//! Tor 2 R4-01, R4-02, R5-01, R5-03).
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;

use super::pins::{descend_retained, parent_prefix_of};
use super::GuardedBackend;
use crate::project::{AccessReach, Change};
use crate::vfs::{BackendHandle, ConfinedLocalBackend, VfsResult};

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
        self.copy_file_checked_inner(src, dst, || {})
    }

    #[cfg(test)]
    pub(in crate::cli::mcp) fn copy_file_with_pre_promote_hook(
        &self,
        src: &str,
        dst: &str,
        before_promote: impl FnOnce(),
    ) -> VfsResult<u64> {
        self.copy_file_checked_inner(src, dst, before_promote)
    }

    fn copy_file_checked_inner(
        &self,
        src: &str,
        dst: &str,
        before_promote: impl FnOnce(),
    ) -> VfsResult<u64> {
        self.check_mutation(&[(dst, Change::Entry, AccessReach::Entry)])?;
        if self.view_binding.is_some() || !self.fallback.is_local() {
            return self.fallback.copy_file(src, dst);
        }
        // Exclusive sibling stage inside pinned concrete parent; single-open
        // source for bytes + platform permissions (R7-01); fresh post-copy
        // destination leaf probe, identity recheck before replace, and
        // no-replace promotion when destination was absent (R7-02).
        let Some(dst_anc) = self.anchor_for(dst) else {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Smart Explorer Projektschutz: Ziel `{dst}` liegt außerhalb vorgebundener Elternverzeichnisse."),
            ));
        };
        let stage = crate::vfs::unique_staging_path(self, dst, "copy")?;
        let (Some(stage_name), Some(dst_name)) =
            (Path::new(&stage).file_name(), Path::new(dst).file_name())
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Smart Explorer Projektschutz: Kopierziel ohne Dateinamen abgelehnt.",
            ));
        };
        let (dst_dir, dst_prefix, reservation) = self.pin_stage_parent(dst_anc, &stage)?;
        match ConfinedLocalBackend::from_confined(dst_dir.clone(), &dst_prefix) {
            Ok(Some(_)) => {}
            Ok(None) => {
                self.rollback_stage_pin(reservation);
                return self
                    .unconfinable_fallback(dst_anc, dst)?
                    .copy_file(src, dst);
            }
            Err(err) => {
                self.rollback_stage_pin(reservation);
                return Err(err);
            }
        }
        let mut created = false;
        let res = (|| {
            let mut stage_file =
                dst_dir.open_file(OsStr::new(stage_name), true, true, false, true)?;
            created = true;
            let (n, src_perms) = if let Some(src_anc) = self.anchor_for(src) {
                let (src_parent, _) = parent_prefix_of(src)?;
                let Some(src_name) = Path::new(src).file_name() else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "Smart Explorer Projektschutz: Kopierquelle ohne Dateinamen.",
                    ));
                };
                let src_dir = descend_retained(src_anc, &src_parent)?;
                let mut src_file =
                    src_dir.open_file(OsStr::new(src_name), false, false, false, false)?;
                let copied = io::copy(&mut src_file, &mut stage_file)?;
                let perms = ConfinedLocalBackend::opened_permissions(&src_file)?;
                (copied, Some(perms))
            } else {
                let mut opened = self.read_backend_for(src).open_read_with_perms(src)?;
                let copied = io::copy(&mut opened.reader, &mut stage_file)?;
                (copied, opened.perms)
            };
            // Probe destination leaf freshly right before applying permissions (R7-02).
            let dst_existing = match dst_dir.entry(OsStr::new(dst_name)) {
                Ok(f) => Some(f),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e),
            };
            let dst_expected_id = match dst_existing.as_ref() {
                Some(f) => match ConfinedLocalBackend::entry_identity(f)? {
                    Some(id) => Some(id),
                    None => {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Smart Explorer Projektschutz: Kopierziel ist keine reguläre Datei.",
                        ));
                    }
                },
                None => None,
            };
            if let Some(perms) = src_perms {
                ConfinedLocalBackend::apply_opened_permissions(
                    perms,
                    &stage_file,
                    dst_existing.as_ref(),
                )?;
            }
            stage_file.flush()?;
            drop(stage_file);
            drop(dst_existing);
            before_promote();
            match dst_expected_id {
                None => self.promote_checked(&stage, dst, None, false, false)?,
                Some(expected_id) => {
                    let live = match dst_dir.entry(OsStr::new(dst_name)) {
                        Ok(f) => f,
                        Err(e) if e.kind() == io::ErrorKind::NotFound => {
                            return Err(io::Error::new(
                                io::ErrorKind::Interrupted,
                                "Smart Explorer Projektschutz: Zieldatei ist während des Kopiervorgangs verschwunden – bitte neu planen.",
                            ));
                        }
                        Err(e) => return Err(e),
                    };
                    let live_id = ConfinedLocalBackend::entry_identity(&live)?;
                    drop(live);
                    if live_id.as_deref() != Some(expected_id.as_str()) {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "Smart Explorer Projektschutz: Zieldatei wurde während des Kopiervorgangs ersetzt – bitte neu planen.",
                        ));
                    }
                    self.promote_checked(&stage, dst, None, true, false)?;
                }
            }
            Ok(n)
        })();
        if res.is_err() {
            if created {
                let _ = dst_dir.remove(OsStr::new(stage_name), false);
            }
            self.rollback_stage_pin(reservation);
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
