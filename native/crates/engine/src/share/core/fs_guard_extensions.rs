use super::GuardedBackend;
use crate::vfs::{self, BackendExtensions, VfsResult};
use std::{
    io::{Read, Write},
    sync::atomic::AtomicBool,
    time::Duration,
};

impl BackendExtensions for GuardedBackend {
    /// The served backend's timed one-step writer (`open_write_fresh` with
    /// the source time in its create request), behind the same write check.
    fn open_write_fresh_timed(
        &self,
        path: &str,
        size: u64,
        mtime_ms: i64,
    ) -> VfsResult<Option<Box<dyn Write + Send>>> {
        let hold = self.write(path)?;
        let writer = vfs::open_write_fresh_timed(&*self.inner, path, size, mtime_ms)?;
        Ok(writer.map(|writer| self.writer(writer, hold)))
    }

    fn directory_reservation_supported(&self, root: &str) -> bool {
        if self.read(root).is_err() {
            return false;
        }
        let supported = vfs::directory_reservation_supported(&*self.inner, root);
        supported && self.read(root).is_ok()
    }

    /// The checks after an operation leave out Project Sync's gate: it was
    /// checked before and its holder kept the project's host lock until the
    /// operation ended, so what is done is reported as done (R1-B-06).
    fn create_dir_exclusive(&self, path: &str) -> VfsResult<()> {
        let _hold = self.write(path)?;
        vfs::create_dir_exclusive(&*self.inner, path)?;
        self.write_ungated(path)
    }
    fn directory_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.read(path)?;
        let identity = vfs::directory_identity(&*self.inner, path)?;
        self.read(path)?;
        Ok(identity)
    }
    fn rename_reserved_directory(&self, source: &str, destination: &str) -> VfsResult<()> {
        let _source = self.destructive(source)?;
        let _destination = self.destructive(destination)?;
        vfs::rename_reserved_directory(&*self.inner, source, destination)?;
        self.write_ungated(destination)
    }
    fn file_identity(&self, path: &str) -> VfsResult<Option<String>> {
        self.read(path)?;
        let identity = vfs::file_identity(&*self.inner, path)?;
        self.read(path)?;
        Ok(identity)
    }

    fn capacity(&self, root: &str) -> VfsResult<vfs::CapacitySnapshot> {
        self.read(root)?;
        let snapshot = vfs::capacity(&*self.inner, root)?;
        self.read(root)?;
        Ok(snapshot)
    }

    fn previous_state_identities(&self) -> VfsResult<Vec<String>> {
        self.read(&self.inner.root_display())?;
        let identities = vfs::previous_state_identities(&*self.inner)?;
        self.read(&self.inner.root_display())?;
        Ok(identities)
    }
    fn sync_child_path(&self, parent: &str, literal_name: &str) -> VfsResult<String> {
        self.read(parent)?;
        if super::super::fs_policy::private_name(literal_name) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Pfad ist nicht freigegeben",
            ));
        }
        let child = vfs::sync_child_path(&*self.inner, parent, literal_name)?;
        self.read(&child)?;
        Ok(child)
    }
    fn sync_stat(&self, path: &str) -> VfsResult<vfs::VfsMeta> {
        self.read(path)?;
        let metadata = vfs::sync_stat(&*self.inner, path)?;
        self.read(path)?;
        Ok(metadata)
    }
    fn replace_staged_reversible(
        &self,
        staged: &str,
        destination: &str,
        retained: &str,
    ) -> VfsResult<bool> {
        let _staged = self.destructive(staged)?;
        let _destination = self.destructive(destination)?;
        let _retained = self.destructive(retained)?;
        let replaced = vfs::replace_staged_reversible(&*self.inner, staged, destination, retained)?;
        self.write_ungated(destination)?;
        Ok(replaced)
    }
    fn list_dir_tolerant(&self, path: &str) -> VfsResult<vfs::VfsListing> {
        self.read(path)?;
        let mut listing = vfs::list_dir_tolerant(&*self.inner, path)?;
        listing.entries = self.filter(path, listing.entries);
        listing
            .omitted
            .retain(|entry| !super::super::fs_policy::private_path(&entry.rel));
        Ok(listing)
    }
    fn open_read_regular(&self, path: &str, id: Option<&str>) -> VfsResult<Box<dyn Read + Send>> {
        self.read(path)?;
        Ok(self.reader(vfs::open_read_regular(&*self.inner, path, id)?))
    }
    fn open_write_copy_stage_timed(
        &self,
        path: &str,
        size: u64,
        mtime_ms: i64,
    ) -> VfsResult<Box<dyn Write + Send>> {
        let hold = self.write(path)?;
        let writer = vfs::open_write_copy_stage_timed(&*self.inner, path, size, mtime_ms)?;
        Ok(self.writer(writer, hold))
    }
    fn finish_stage(&self, stage: &str, finish: vfs::StageFinish) -> VfsResult<vfs::StageFinished> {
        let _hold = self.write(stage)?;
        vfs::finish_stage(&*self.inner, stage, finish)
    }
    fn sync_filesystem(&self, root: &str) -> VfsResult<bool> {
        let _hold = self.write(root)?;
        vfs::sync_filesystem(&*self.inner, root)
    }
    fn confirm_namespace(&self, parent: &str) -> VfsResult<bool> {
        let _hold = self.write(parent)?;
        let durable = vfs::confirm_namespace(&*self.inner, parent)?;
        self.write_ungated(parent)?;
        Ok(durable)
    }
    fn target_limits(&self, root: &str) -> vfs::TargetLimits {
        vfs::target_limits(&*self.inner, root)
    }
    fn unix_mode(&self, path: &str) -> VfsResult<Option<u32>> {
        self.read(path)?;
        vfs::unix_mode(&*self.inner, path)
    }
    fn volume_identity(&self, root: &str) -> VfsResult<Option<vfs::VolumeIdentity>> {
        self.read(root)?;
        vfs::volume_identity(&*self.inner, root)
    }
    fn supports_duplicate_search(&self, root: &str) -> VfsResult<bool> {
        self.read(root)?;
        vfs::supports_duplicate_search(&*self.inner, root)
    }
    fn find_duplicates(
        &self,
        root: &str,
        min_bytes: u64,
        progress: &crate::analytics::ReclaimProgress,
    ) -> VfsResult<Option<crate::analytics::DuplicateReport>> {
        self.read(root)?;
        if let Some(authority) = &self.authority {
            authority.register_cancel(&progress.cancel)?;
        }
        let report = vfs::find_duplicates(&*self.inner, root, min_bytes, progress)?;
        self.read(root)?;
        Ok(report.map(|report| super::reports::duplicates(report, &self.policy)))
    }
    fn supports_hash_walk(&self, root: &str) -> VfsResult<bool> {
        self.read(root)?;
        vfs::supports_hash_walk(&*self.inner, root)
    }
    fn hash_walk(
        &self,
        root: &str,
        request: vfs::HashWalkRequest,
        tx: crossbeam_channel::Sender<vfs::HashWalkItem>,
        cancel: &AtomicBool,
    ) -> VfsResult<bool> {
        self.read(root)?;
        super::stream::forward(
            self.authority.as_ref(),
            &self.policy,
            root,
            tx,
            cancel,
            |item| match item {
                vfs::HashWalkItem::Entry(entry) => &entry.rel,
                vfs::HashWalkItem::Omitted(omission) => &omission.rel,
            },
            |_| {},
            |output, cancelled| vfs::hash_walk(&*self.inner, root, request, output, cancelled),
        )
    }
    fn content_digest(
        &self,
        path: &str,
        cancel: &AtomicBool,
    ) -> VfsResult<Option<vfs::ContentDigest>> {
        self.read(path)?;
        let digest = vfs::content_digest(&*self.inner, path, cancel)?;
        // Access revoked while hashing: the digest is not handed out.
        self.read(path)?;
        Ok(digest)
    }
    fn content_md5(&self, path: &str, cancel: &AtomicBool) -> VfsResult<Option<String>> {
        self.read(path)?;
        let md5 = vfs::content_md5(&*self.inner, path, cancel)?;
        // Access revoked while hashing: the MD5 is not handed out.
        self.read(path)?;
        Ok(md5)
    }
    /// `content_md5` for many files together: only readable paths are asked,
    /// and an MD5 is handed out only while its path is still readable. Any
    /// other file gets `None`; its own `content_md5` then reports the denial.
    fn content_md5_many(
        &self,
        files: &[(&str, &vfs::VfsMeta)],
        cancel: &AtomicBool,
    ) -> VfsResult<Option<Vec<Option<String>>>> {
        let allowed: Vec<bool> = files
            .iter()
            .map(|(path, _)| self.read(path).is_ok())
            .collect();
        let asked: Vec<(&str, &vfs::VfsMeta)> = files
            .iter()
            .zip(&allowed)
            .filter(|(_, allowed)| **allowed)
            .map(|(file, _)| *file)
            .collect();
        let Some(answers) = vfs::content_md5_many(&*self.inner, &asked, cancel)? else {
            return Ok(None);
        };
        let mut answers = answers.into_iter();
        Ok(Some(
            files
                .iter()
                .zip(allowed)
                .map(|((path, _), allowed)| {
                    let md5 = if allowed {
                        answers.next().flatten()
                    } else {
                        None
                    };
                    md5.filter(|_| self.read(path).is_ok())
                })
                .collect(),
        ))
    }
    fn supports_recycle(&self, path: &str) -> VfsResult<bool> {
        self.read(path)?;
        vfs::supports_recycle(&*self.inner, path)
    }
    fn recycle(
        &self,
        path: &str,
        expected: &vfs::RecycleExpectation,
    ) -> VfsResult<vfs::RecycleOutcome> {
        let _hold = self.destructive(path)?;
        vfs::recycle(&*self.inner, path, expected)
    }
    fn change_signal_mode(&self, root: &str) -> VfsResult<Option<vfs::ChangeSignalMode>> {
        self.read(root)?;
        vfs::change_signal_mode(&*self.inner, root)
    }
    fn change_signal(
        &self,
        root: &str,
        poll_interval: Duration,
        tx: crossbeam_channel::Sender<vfs::ChangeNotice>,
    ) -> VfsResult<Option<vfs::ChangeSubscription>> {
        self.read(root)?;
        super::stream::subscribe(
            self.authority.clone(),
            self.policy.clone(),
            root.to_owned(),
            tx,
            |output| vfs::change_signal(&*self.inner, root, poll_interval, output),
        )
    }
}

#[cfg(test)]
mod reservation_compatibility_tests {
    use super::*;
    use crate::share::{export_config::ExportAccess, fs_host_policy::TargetPolicy};
    use crate::vfs::{Backend, Scheme, VfsMeta};
    use std::{
        io,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };

    #[derive(Default)]
    struct Provider {
        ordinary: AtomicUsize,
        strict: AtomicUsize,
    }
    impl Backend for Provider {
        fn scheme(&self) -> Scheme {
            Scheme::Webdav
        }
        fn root_display(&self) -> String {
            "/".into()
        }
        fn extensions(&self) -> Option<&dyn BackendExtensions> {
            Some(self)
        }
        fn list_dir(&self, _: &str) -> VfsResult<Vec<VfsMeta>> {
            Ok(Vec::new())
        }
        fn stat(&self, _: &str) -> VfsResult<VfsMeta> {
            Ok(VfsMeta::default())
        }
        fn open_read(&self, _: &str) -> VfsResult<Box<dyn Read + Send>> {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
        fn open_write(&self, _: &str) -> VfsResult<Box<dyn Write + Send>> {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
        fn rename(&self, _: &str, _: &str) -> VfsResult<()> {
            self.ordinary.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn rename_no_replace(&self, source: &str, destination: &str) -> VfsResult<()> {
            self.rename(source, destination)
        }
        fn remove_file(&self, _: &str) -> VfsResult<()> {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
        fn remove_dir(&self, _: &str) -> VfsResult<()> {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
        fn mkdir_all(&self, _: &str) -> VfsResult<()> {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
    }
    impl BackendExtensions for Provider {
        fn rename_reserved_directory(&self, _: &str, _: &str) -> VfsResult<()> {
            self.strict.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    #[test]
    fn batches_task_transfer_compat_share_guard_preserves_strict_dispatch_and_read_only_denial() {
        let provider = Arc::new(Provider::default());
        let writable = GuardedBackend::new(
            provider.clone(),
            TargetPolicy::new(ExportAccess::ReadWrite, false, false),
            None,
        );
        vfs::rename_reserved_directory(&writable, "/owned", "/final").unwrap();
        assert_eq!(provider.strict.load(Ordering::SeqCst), 1);
        assert_eq!(provider.ordinary.load(Ordering::SeqCst), 0);
        writable.rename_no_replace("/old", "/new").unwrap();
        assert_eq!(provider.ordinary.load(Ordering::SeqCst), 1);
        let readonly = GuardedBackend::new(
            provider.clone(),
            TargetPolicy::new(ExportAccess::ReadOnly, false, false),
            None,
        );
        assert!(readonly.stat("/owned").is_ok());
        assert_eq!(
            vfs::rename_reserved_directory(&readonly, "/owned", "/final")
                .unwrap_err()
                .kind(),
            io::ErrorKind::ReadOnlyFilesystem
        );
        assert_eq!(
            readonly
                .rename_no_replace("/old", "/new")
                .unwrap_err()
                .kind(),
            io::ErrorKind::ReadOnlyFilesystem
        );
        assert_eq!(provider.strict.load(Ordering::SeqCst), 1);
        assert_eq!(provider.ordinary.load(Ordering::SeqCst), 1);
    }
}
