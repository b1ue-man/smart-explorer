//! Connections an MCP session keeps open like the tabs of the explorer: one
//! slot per key (a saved login, an SSH login, the anchor of a Share mount,
//! the working root), opened by the first call that needs it and reused by
//! every later one. Concurrent first calls of one key wait for the single
//! open; different keys open in parallel. A connection that failed is
//! removed, so the next call opens it again exactly once.
use crate::vfs::{Backend, BackendHandle};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, OnceLock};

type Slot<V> = Arc<OnceLock<Result<V, String>>>;

pub(super) struct Slots<V> {
    slots: Mutex<HashMap<String, Slot<V>>>,
}

impl<V> Default for Slots<V> {
    fn default() -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
        }
    }
}

impl<V: Clone> Slots<V> {
    /// The connection of `key`, opened with `open` when there is none; the
    /// flag tells whether this call opened it. A failed open keeps nothing.
    pub(super) fn get_or_open(
        &self,
        key: &str,
        open: impl FnOnce() -> Result<V, String>,
    ) -> Result<(V, bool), String> {
        let slot = self
            .slots
            .lock()
            .map_err(|_| poisoned())?
            .entry(key.to_string())
            .or_default()
            .clone();
        let mut fresh = false;
        let result = slot.get_or_init(|| {
            fresh = true;
            open()
        });
        if result.is_err() {
            self.remove_generation(key, &slot);
        }
        result.clone().map(|value| (value, fresh))
    }

    fn remove_generation(&self, key: &str, slot: &Slot<V>) -> bool {
        let Ok(mut slots) = self.slots.lock() else {
            return false;
        };
        if !slots.get(key).is_some_and(|s| Arc::ptr_eq(s, slot)) {
            return false;
        }
        slots.remove(key);
        true
    }

    /// OnceLock::get never waits for a concurrent login. Compare identities
    /// outside the map lock, then evict only that exact generation.
    pub(super) fn evict_where(&self, matches: impl Fn(&V) -> bool) -> usize {
        let snapshot = match self.slots.lock() {
            Ok(slots) => slots.clone(),
            Err(_) => return 0,
        };
        snapshot
            .into_iter()
            .filter(|(key, slot)| {
                slot.get()
                    .and_then(|r| r.as_ref().ok())
                    .is_some_and(&matches)
                    && self.remove_generation(key, slot)
            })
            .count()
    }

    pub(super) fn evict(&self, key: &str) {
        if let Ok(mut slots) = self.slots.lock() {
            slots.remove(key);
        }
    }
}

fn poisoned() -> String {
    "connection cache is poisoned".to_string()
}

/// What a failed operation says about its connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Failure {
    /// The connection itself is gone or unreachable.
    Connection,
    /// The file, folder, name or right was the problem; the connection works.
    Entry,
    /// Not decidable from the kind; a probe decides.
    Unknown,
}

pub(super) fn classify(kind: io::ErrorKind) -> Failure {
    use io::ErrorKind as K;
    match kind {
        K::ConnectionReset
        | K::ConnectionAborted
        | K::ConnectionRefused
        | K::NotConnected
        | K::BrokenPipe
        | K::UnexpectedEof
        | K::TimedOut
        | K::HostUnreachable
        | K::NetworkUnreachable
        | K::NetworkDown => Failure::Connection,
        K::NotFound
        | K::PermissionDenied
        | K::AlreadyExists
        | K::InvalidInput
        | K::InvalidData
        | K::InvalidFilename
        | K::DirectoryNotEmpty
        | K::IsADirectory
        | K::NotADirectory
        | K::ReadOnlyFilesystem
        | K::StorageFull
        | K::QuotaExceeded
        | K::FileTooLarge
        | K::CrossesDevices
        | K::Unsupported => Failure::Entry,
        _ => Failure::Unknown,
    }
}

/// Whether `backend` no longer reaches `probe`, a path that existed when the
/// connection was opened: any failure other than a missing entry or a
/// refused right counts as a broken connection.
pub(super) fn connection_broken(backend: &dyn Backend, probe: &str) -> bool {
    match backend.stat(probe) {
        Ok(_) => false,
        Err(error) => !matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
        ),
    }
}

/// The same connection object (data address only: vtable addresses of one
/// type may differ between codegen units).
pub(super) fn same_backend(left: &BackendHandle, right: &BackendHandle) -> bool {
    std::ptr::eq(
        Arc::as_ptr(left) as *const (),
        Arc::as_ptr(right) as *const (),
    )
}

#[cfg(test)]
#[path = "tab_cache_tests.rs"]
mod tests;
