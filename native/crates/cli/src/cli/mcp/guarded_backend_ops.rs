//! Checked handle-bound `rename`, staged `copy_file`, `promote`, `put_batch`,
//! and `apply_dedupe_plan` helpers for `GuardedBackend` (split from
//! `guarded_backend_ext.rs` to keep every file well under 500 lines;
//! Tor 2 R4-01, R4-02, R5-01, R5-03).
use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::Path;

use super::pins::{descend_retained, parent_prefix_of};
use super::GuardedBackend;
use crate::local_access::ConfinedDirectory;
use crate::project::{AccessReach, Change};
use crate::vfs::{BackendHandle, ConfinedLocalBackend, VfsResult};

fn observe_dst_leaf(
    dir: &ConfinedDirectory,
    name: &OsStr,
) -> VfsResult<Option<(std::fs::File, String)>> {
    match dir.entry(name) {
        Ok(f) => match ConfinedLocalBackend::entry_identity(&f)? {
            Some(id) => Ok(Some((f, id))),
            None => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Smart Explorer Projektschutz: Kopierziel ist keine reguläre Datei.",
            )),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl GuardedBackend {
    pub(super) fn rename_checked(&self, src: &str, dst: &str, replace: bool) -> VfsResult<()> {
        self.rename_checked_with_expected(src, dst, replace, None)
    }

    fn rename_checked_with_expected(
        &self,
        src: &str,
        dst: &str,
        replace: bool,
        expected_dst_id: Option<&str>,
    ) -> VfsResult<()> {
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
        if let Some(expected_id) = expected_dst_id {
            match observe_dst_leaf(&to, OsStr::new(dn))? {
                Some((live, live_id)) => {
                    drop(live);
                    if live_id != expected_id {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "Smart Explorer Projektschutz: Zieldatei wurde während des Kopiervorgangs ersetzt – bitte neu planen.",
                        ));
                    }
                }
                None => {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Smart Explorer Projektschutz: Zieldatei ist während des Kopiervorgangs verschwunden – bitte neu planen.",
                    ));
                }
            }
        }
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
            // Record baseline destination leaf state BEFORE copying bytes (R8-01).
            let initial_dst_id =
                observe_dst_leaf(&dst_dir, OsStr::new(dst_name))?.map(|(f, id)| {
                    drop(f);
                    id
                });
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
            // Re-probe destination leaf freshly right before permissions and reject
            // any concurrent creation, disappearance, or replacement (R7-02, R8-01).
            let post_dst = observe_dst_leaf(&dst_dir, OsStr::new(dst_name))?;
            match (&initial_dst_id, &post_dst) {
                (None, Some(_)) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "Smart Explorer Projektschutz: Zieldatei ist während des Kopiervorgangs neu entstanden – bitte neu planen.",
                    ));
                }
                (Some(_), None) => {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Smart Explorer Projektschutz: Zieldatei ist während des Kopiervorgangs verschwunden – bitte neu planen.",
                    ));
                }
                (Some(init), Some((_, post))) if init != post => {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        "Smart Explorer Projektschutz: Zieldatei wurde während des Kopiervorgangs ersetzt – bitte neu planen.",
                    ));
                }
                _ => {}
            }
            if let Some(perms) = src_perms {
                ConfinedLocalBackend::apply_opened_permissions(
                    perms,
                    &stage_file,
                    post_dst.as_ref().map(|(f, _)| f),
                )?;
            }
            stage_file.flush()?;
            drop(stage_file);
            drop(post_dst);
            before_promote();
            // Originally absent targets strictly use no-replace; existing targets
            // pass `expected_dst_id` all the way to the final handle-bound rename (R8-01).
            self.rename_checked_with_expected(
                &stage,
                dst,
                initial_dst_id.is_some(),
                initial_dst_id.as_deref(),
            )?;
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
