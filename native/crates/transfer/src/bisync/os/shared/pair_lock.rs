//! Device-wide exclusion of one sync pair (V3, Y18/Y45/Y79): a run, a
//! conflict resolution or a version restore holds the pair's lock, so the
//! desktop window, the background service and the Android facade never work
//! on the same pair at once. The lock is a file lock in the sync data
//! directory; the operating system releases it when its holder ends, also
//! after a crash. A freeze mark of a project (`freeze_marks`) makes every
//! writing taker refuse the pair; reading takers and the project module's
//! probe take the same lock without that check.
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::vfs::Backend;

/// How often a waiting caller tries again.
const RETRY_SLICE: Duration = Duration::from_millis(200);
/// Longest accepted lock identity (hex digits).
const MAX_ID_LEN: usize = 64;

/// Held while one run, conflict resolution or restore of a pair is in
/// progress; released when dropped. Only `acquire`/`acquire_wait` hand it
/// out, and both refuse a frozen pair (Project Sync, plan C4): every writing
/// function takes `&PairLock`, so nothing writes into a frozen pair.
#[derive(Debug)]
pub struct PairLock {
    id: String,
    _file: File,
}

/// The pair's lock held by a purely reading taker (preview planning,
/// recorded paths, pending merges): no freeze check, and no way to turn it
/// into a `PairLock`. It excludes every other holder like a `PairLock`.
#[derive(Debug)]
pub struct PairReadLock {
    id: String,
    _file: File,
}

/// The pair's lock taken by the project module to prove that no run of a
/// pair it just froze is still working: it can only be held and released.
#[derive(Debug)]
pub struct PairProbe {
    id: String,
    _file: File,
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::PairLock {}
    impl Sealed for super::PairReadLock {}
}

/// A held pair lock of either kind, for the functions that only need proof
/// of the held lock and write nothing the user owns.
pub trait PairHeld: sealed::Sealed + Sized {
    /// The lock identity (`pair_lock_id`, lower case).
    fn id(&self) -> &str;
    /// Takes another pair's lock of the same kind (identity migration).
    #[doc(hidden)]
    fn acquire_alongside(lock_id: &str) -> io::Result<Self>;
}

impl PairHeld for PairLock {
    fn id(&self) -> &str {
        &self.id
    }
    fn acquire_alongside(lock_id: &str) -> io::Result<Self> {
        PairLock::acquire(lock_id)
    }
}

impl PairHeld for PairReadLock {
    fn id(&self) -> &str {
        &self.id
    }
    fn acquire_alongside(lock_id: &str) -> io::Result<Self> {
        PairLock::acquire_for_reading(lock_id)
    }
}

impl PairLock {
    /// Takes the pair's lock without waiting. `ErrorKind::WouldBlock` when
    /// another run, resolution or restore of the pair holds it, in this or in
    /// another process ("läuft bereits"). A frozen pair (freeze mark present)
    /// releases the lock at once and returns `io::Error::other(FrozenPair)`
    /// (`ErrorKind::Other`, recognized by `bisync::frozen_pair`).
    pub fn acquire(lock_id: &str) -> io::Result<PairLock> {
        let (id, file) = take(lock_id)?;
        #[cfg(any(test, feature = "test-support"))]
        hooks::after_try_lock(&id);
        let marks = match super::freeze_marks::reasons(&id) {
            Ok(marks) => marks,
            Err(error) => {
                drop(file);
                // Unknown freeze state: refuse to write rather than risk it.
                return Err(error);
            }
        };
        if let Some(mark) = marks
            .iter()
            .find(|mark| mark.info.is_some())
            .or_else(|| marks.first())
        {
            drop(file);
            return Err(io::Error::other(mark.refusal()));
        }
        Ok(PairLock { id, _file: file })
    }

    /// Waits up to `wait` for the lock: `ErrorKind::WouldBlock` when it stays
    /// taken, `ErrorKind::Interrupted` once `cancel` is set. A frozen pair
    /// returns its `FrozenPair` error at once, without waiting.
    pub fn acquire_wait(
        lock_id: &str,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> io::Result<PairLock> {
        wait_for(wait, cancel, || Self::acquire(lock_id))
    }

    /// A reading taker's lock without waiting; never checks freeze marks.
    pub fn acquire_for_reading(lock_id: &str) -> io::Result<PairReadLock> {
        let (id, file) = take(lock_id)?;
        Ok(PairReadLock { id, _file: file })
    }

    /// `acquire_for_reading` waiting up to `wait`, like `acquire_wait`.
    pub fn acquire_for_reading_wait(
        lock_id: &str,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> io::Result<PairReadLock> {
        wait_for(wait, cancel, || Self::acquire_for_reading(lock_id))
    }

    /// The project module's probe without waiting; never checks freeze marks.
    pub fn try_acquire_ignoring_freeze(lock_id: &str) -> io::Result<PairProbe> {
        let (id, file) = take(lock_id)?;
        Ok(PairProbe { id, _file: file })
    }

    /// `try_acquire_ignoring_freeze` waiting up to `wait`, like `acquire_wait`.
    pub fn acquire_ignoring_freeze_wait(
        lock_id: &str,
        wait: Duration,
        cancel: &AtomicBool,
    ) -> io::Result<PairProbe> {
        wait_for(wait, cancel, || Self::try_acquire_ignoring_freeze(lock_id))
    }

    /// The lock identity (`pair_lock_id`, lower case).
    pub fn id(&self) -> &str {
        &self.id
    }
}

impl PairReadLock {
    /// The lock identity (`pair_lock_id`, lower case).
    pub fn id(&self) -> &str {
        &self.id
    }
}

impl PairProbe {
    /// The lock identity (`pair_lock_id`, lower case).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Releases the lock (the same as dropping the probe).
    pub fn release(self) {}
}

/// Opens the pair's lock file and takes its lock without waiting.
fn take(lock_id: &str) -> io::Result<(String, File)> {
    let id = lock_id.to_ascii_lowercase();
    let path = lock_path(&id)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)?;
    match file.try_lock() {
        Ok(()) => Ok((id, file)),
        Err(TryLockError::WouldBlock) => Err(busy()),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Retries `attempt` while it reports `WouldBlock`, up to `wait`; any other
/// result (success, a frozen pair, another error) returns at once.
fn wait_for<T>(
    wait: Duration,
    cancel: &AtomicBool,
    mut attempt: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    let deadline = Instant::now().checked_add(wait);
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(interrupted());
        }
        match attempt() {
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            result => return result,
        }
        if cancel.load(Ordering::Acquire) {
            return Err(interrupted());
        }
        let now = Instant::now();
        if deadline.is_some_and(|deadline| now >= deadline) {
            return Err(busy());
        }
        std::thread::sleep(
            deadline.map_or(RETRY_SLICE, |deadline| RETRY_SLICE.min(deadline - now)),
        );
    }
}

fn interrupted() -> io::Error {
    io::Error::new(
        io::ErrorKind::Interrupted,
        "Warten auf die Synchronisierungssperre abgebrochen",
    )
}

/// Test hook: runs between the successful `try_lock` and the freeze check of
/// `PairLock::acquire` on this thread, so a test can set a mark exactly there.
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod hooks {
    use std::cell::RefCell;

    type Hook = Box<dyn FnMut(&str)>;

    thread_local! {
        static AFTER_TRY_LOCK: RefCell<Option<Hook>> = RefCell::new(None);
    }

    /// Installs (`Some`) or removes (`None`) the hook for this thread.
    pub fn set_after_try_lock(hook: Option<Hook>) {
        AFTER_TRY_LOCK.with(|slot| *slot.borrow_mut() = hook);
    }

    pub(super) fn after_try_lock(lock_id: &str) {
        let hook = AFTER_TRY_LOCK.with(|slot| slot.borrow_mut().take());
        if let Some(mut hook) = hook {
            hook(lock_id);
            AFTER_TRY_LOCK.with(|slot| {
                let mut slot = slot.borrow_mut();
                if slot.is_none() {
                    *slot = Some(hook);
                }
            });
        }
    }
}

/// Unordered identity of a pair for its lock: A↔B and B↔A exclude each other,
/// since two jobs may list the same folders the other way round.
pub fn pair_lock_id(a: &dyn Backend, root_a: &str, b: &dyn Backend, root_b: &str) -> String {
    let mut parts = [(a.state_identity(), root_a), (b.state_identity(), root_b)];
    parts.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    feed(&mut hash, b"smart-explorer/bisync-pair-lock/v1");
    for (identity, root) in &parts {
        feed(&mut hash, &(identity.len() as u64).to_be_bytes());
        feed(&mut hash, identity.as_bytes());
        feed(&mut hash, &(root.len() as u64).to_be_bytes());
        feed(&mut hash, root.as_bytes());
    }
    format!("{hash:016x}")
}

fn feed(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
}

fn lock_path(lock_id: &str) -> io::Result<PathBuf> {
    if lock_id.is_empty()
        || lock_id.len() > MAX_ID_LEN
        || !lock_id.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid sync pair lock id",
        ));
    }
    Ok(crate::support_dirs::sync_data_dir()
        .join("locks")
        .join(format!("pair-{lock_id}.lock")))
}

fn busy() -> io::Error {
    io::Error::new(
        io::ErrorKind::WouldBlock,
        "Eine Synchronisierung oder Konfliktauflösung dieses Paars läuft bereits.",
    )
}

#[cfg(test)]
#[path = "pair_lock_tests.rs"]
mod tests;
