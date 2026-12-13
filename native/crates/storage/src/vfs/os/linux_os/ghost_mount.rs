//! A FUSE type, subtype or path alone cannot qualify a confined root.
//! A fresh negative lookup on this very descriptor must come back through
//! our own matching in-process filesystem. No probe file is ever written.
use super::ConfinedLocalBackend;
use crate::local_access::ConfinedDirectory;
use std::ffi::OsStr;
use std::io;
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct Challenge {
    tid: u32,
    name: String,
    seen: AtomicBool,
}

pub struct GhostMountProbe(Arc<Challenge>);
pub struct GhostLookup(Arc<Challenge>);

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Ghost: falsche Mount-Instanz",
    )
}

impl GhostMountProbe {
    /// Create and consume on the same thread, without holding the FUSE
    /// state lock. Only the server for this mount gets the other half.
    pub fn pair() -> io::Result<(Self, GhostLookup)> {
        let mut bytes = [0; 16];
        getrandom::getrandom(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        // Linux fills the FUSE input header from task_pid(current), not
        // the process group. A different process relaying the name fails.
        let tid = unsafe { libc::syscall(libc::SYS_gettid) };
        let challenge = Arc::new(Challenge {
            tid: u32::try_from(tid).map_err(|_| refused())?,
            name: format!(".se-probe-{:032x}", u128::from_le_bytes(bytes)),
            seen: AtomicBool::new(false),
        });
        Ok((Self(challenge.clone()), GhostLookup(challenge)))
    }

    pub fn bind(self, held: ConfinedDirectory, root: &str) -> io::Result<ConfinedLocalBackend> {
        if !held.has_mount_identity() || self.0.tid == 0 {
            return Err(refused());
        }
        let mut info = std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe { libc::fstatfs(held.file().as_raw_fd(), info.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        if unsafe { info.assume_init() }.f_type as u64 & 0xffff_ffff != 0x6573_5546 {
            return Err(refused());
        }
        held.verify_reopen_support()?;
        match held.entry(OsStr::new(&self.0.name)) {
            Err(error)
                if error.raw_os_error() == Some(libc::ENOENT)
                    && self.0.seen.load(Ordering::Acquire) => {}
            _ => return Err(refused()),
        }
        // No second resolution of the name after the challenge.
        Ok(ConfinedLocalBackend::from_held(held, root))
    }
}

impl GhostLookup {
    pub fn acknowledge(&self, tid: u32, name: &OsStr) -> bool {
        tid == self.0.tid
            && name == OsStr::new(&self.0.name)
            && !self.0.seen.swap(true, Ordering::AcqRel)
    }
}
