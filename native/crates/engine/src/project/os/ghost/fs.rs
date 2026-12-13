//! Linux projection of one Ghost view. The runtime owns the lease, the
//! mountpoint and detachment. FUSE has no path back to a live project.
#[path = "attrs.rs"]
mod attrs;
#[path = "handles.rs"]
mod handles;
#[path = "io.rs"]
mod operations;

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use fuser::{
    BackgroundSession, Config, Errno, FileAttr, FileHandle, Filesystem, FopenFlags, Generation,
    INodeNo, InitFlags, KernelConfig, LockOwner, MountOption, OpenFlags, RenameFlags, ReplyAttr,
    ReplyCreate, ReplyData, ReplyDirectory, ReplyEmpty, ReplyEntry, ReplyOpen, ReplyStatfs,
    ReplyWrite, Request, SessionACL, TimeOrNow,
};

use super::{state::State, Attr, Kind};
use attrs::{name, Change, Metadata};
use handles::Handles;

type Reply<T> = Result<T, Errno>;
const TTL: Duration = Duration::ZERO;

fn with_state<T>(
    state: &Mutex<Option<State>>,
    action: impl FnOnce(&mut State) -> Reply<T>,
) -> Reply<T> {
    let mut slot = match state.lock() {
        Ok(slot) => slot,
        // Shutdown can still revoke a poisoned slot. Never use poisoned data.
        Err(e) if e.get_ref().is_none() => return Err(Errno::ESTALE),
        Err(_) => return Err(Errno::EIO),
    };
    action(slot.as_mut().ok_or(Errno::ESTALE)?)
}

pub(super) fn mount(
    work: &Path,
    state: Arc<Mutex<Option<State>>>,
    probe: crate::vfs::GhostLookup,
) -> io::Result<BackgroundSession> {
    let metadata = with_state(&state, |s| Ok(Metadata::new(s)))
        .map_err(|e| io::Error::from_raw_os_error(e.code()))?;
    let filesystem = Ghost {
        probe,
        state,
        metadata,
        handles: Mutex::new(Handles::default()),
    };
    let mut config = Config::default();
    config.acl = SessionACL::Owner;
    config.mount_options = vec![
        MountOption::FSName("se-ghost".into()),
        MountOption::Subtype("se-ghost".into()),
        MountOption::DefaultPermissions,
        MountOption::NoSuid,
        MountOption::NoDev,
        MountOption::NoAtime,
        MountOption::Exec,
        MountOption::RW,
    ];
    fuser::spawn_mount(filesystem, work, &config)
}

struct Ghost {
    probe: crate::vfs::GhostLookup,
    state: Arc<Mutex<Option<State>>>,
    metadata: Metadata,
    handles: Mutex<Handles>,
}

impl Ghost {
    /// State before handles, also for cached directory listings and release.
    /// No handle holds a State reference past the critical section. fuser's
    /// `From<io::Error>` preserves raw OS errors and otherwise returns EIO.
    fn with<T>(&self, action: impl FnOnce(&mut State, &mut Handles) -> Reply<T>) -> Reply<T> {
        with_state(&self.state, |state| {
            let mut handles = self.handles.lock().map_err(|_| Errno::EIO)?;
            action(state, &mut handles)
        })
    }

    fn entry(&self, reply: ReplyEntry, action: impl FnOnce(&mut State) -> Reply<Attr>) {
        match self.with(|state, handles| Ok(self.metadata.file_attr(action(state)?, handles))) {
            Ok(attr) => reply.entry(&TTL, &attr, Generation(0)),
            Err(e) => reply.error(e),
        }
    }

    fn empty(&self, reply: ReplyEmpty, action: impl FnOnce(&mut State, &mut Handles) -> Reply<()>) {
        match self.with(action) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(e),
        }
    }
}

fn attributes(reply: ReplyAttr, result: Reply<FileAttr>) {
    match result {
        Ok(attr) => reply.attr(&TTL, &attr),
        Err(e) => reply.error(e),
    }
}

fn opened(reply: ReplyOpen, result: Reply<FileHandle>) {
    match result {
        Ok(fh) => reply.opened(fh, FopenFlags::empty()),
        Err(e) => reply.error(e),
    }
}

// Keep the kernel's normal ENOSYS fallbacks for unadvertised operations,
// but never even answer a disabled operation as live after detachment.
macro_rules! refuse {
    ($method:ident($($arg:ty),*) -> $reply:ty, $error:ident) => {
        fn $method(&self, _: &Request, $(_: $arg,)* reply: $reply) {
            reply.error(match with_state(&self.state, |_| Ok(())) {
                Ok(()) => Errno::$error,
                Err(e) => e,
            });
        }
    };
}

impl Filesystem for Ghost {
    fn init(&mut self, _req: &Request, config: &mut KernelConfig) -> io::Result<()> {
        with_state(&self.state, |_| Ok(())).map_err(|e| io::Error::from_raw_os_error(e.code()))?;
        // fuser 0.18 defaults to write-through. No writeback or direct I/O:
        // Linux handles append offsets and executable/shared mappings. Older
        // kernels without atomic truncation issue a separate SETATTR.
        if config
            .capabilities()
            .contains(InitFlags::FUSE_ATOMIC_O_TRUNC)
        {
            config
                .add_capabilities(InitFlags::FUSE_ATOMIC_O_TRUNC)
                .map_err(|_| io::Error::from_raw_os_error(libc::EOPNOTSUPP))?;
        }
        Ok(())
    }

    fn lookup(&self, req: &Request, parent: INodeNo, child: &OsStr, reply: ReplyEntry) {
        if parent.0 == 1 && self.probe.acknowledge(req.pid(), child) {
            return reply.error(Errno::ENOENT);
        }
        self.entry(reply, |state| Ok(state.lookup(parent.0, name(child)?)?));
    }

    fn getattr(&self, _req: &Request, ino: INodeNo, fh: Option<FileHandle>, reply: ReplyAttr) {
        let result = self.with(|state, handles| {
            handles.check(ino, fh)?;
            Ok(self.metadata.file_attr(state.attr(ino.0)?, handles))
        });
        attributes(reply, result);
    }

    fn setattr(
        &self,
        _req: &Request,
        ino: INodeNo,
        mode: Option<u32>,
        uid: Option<u32>,
        gid: Option<u32>,
        size: Option<u64>,
        _atime: Option<TimeOrNow>,
        mtime: Option<TimeOrNow>,
        _ctime: Option<SystemTime>,
        fh: Option<FileHandle>,
        _crtime: Option<SystemTime>,
        _chgtime: Option<SystemTime>,
        _bkuptime: Option<SystemTime>,
        _flags: Option<fuser::BsdFileFlags>,
        reply: ReplyAttr,
    ) {
        let change = Change {
            mode,
            uid,
            gid,
            size,
            mtime,
        };
        let result = self.with(|s, h| self.metadata.setattr(s, h, ino, fh, change));
        attributes(reply, result);
    }

    fn readlink(&self, _req: &Request, ino: INodeNo, reply: ReplyData) {
        match self.with(|state, _| self.metadata.readlink(state, ino)) {
            Ok(target) => reply.data(target.as_bytes()),
            Err(e) => reply.error(e),
        }
    }

    fn mknod(
        &self,
        _req: &Request,
        parent: INodeNo,
        child: &OsStr,
        mode: u32,
        umask: u32,
        _rdev: u32,
        reply: ReplyEntry,
    ) {
        self.entry(reply, |state| {
            operations::node(state, parent, child, mode, umask, false)
        });
    }

    fn mkdir(
        &self,
        _req: &Request,
        parent: INodeNo,
        child: &OsStr,
        mode: u32,
        umask: u32,
        reply: ReplyEntry,
    ) {
        self.entry(reply, |state| {
            operations::node(state, parent, child, mode, umask, true)
        });
    }

    fn unlink(&self, _req: &Request, parent: INodeNo, child: &OsStr, reply: ReplyEmpty) {
        self.empty(reply, |s, h| operations::unlink(s, h, parent, child));
    }

    fn rmdir(&self, _req: &Request, parent: INodeNo, child: &OsStr, reply: ReplyEmpty) {
        self.empty(reply, |s, _| Ok(s.remove(parent.0, name(child)?, true)?));
    }

    fn rename(
        &self,
        _req: &Request,
        parent: INodeNo,
        child: &OsStr,
        new_parent: INodeNo,
        new_child: &OsStr,
        flags: RenameFlags,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |s, h| {
            operations::rename(s, h, (parent, child), (new_parent, new_child), flags)
        });
    }

    fn open(&self, _req: &Request, ino: INodeNo, flags: OpenFlags, reply: ReplyOpen) {
        opened(reply, self.with(|s, h| operations::open(s, h, ino, flags)));
    }

    fn create(
        &self,
        _req: &Request,
        parent: INodeNo,
        child: &OsStr,
        mode: u32,
        umask: u32,
        flags: i32,
        reply: ReplyCreate,
    ) {
        let result = self.with(|s, h| {
            let (attr, fh) = operations::create(s, h, parent, child, mode, umask, flags)?;
            Ok((self.metadata.file_attr(attr, h), fh))
        });
        match result {
            Ok((attr, fh)) => reply.created(&TTL, &attr, Generation(0), fh, FopenFlags::empty()),
            Err(e) => reply.error(e),
        }
    }

    fn read(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        size: u32,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        reply: ReplyData,
    ) {
        match self.with(|s, h| operations::read(s, h, ino, fh, offset, size)) {
            Ok(data) => reply.data(&data),
            Err(e) => reply.error(e),
        }
    }

    fn write(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        data: &[u8],
        _write_flags: fuser::WriteFlags,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        reply: ReplyWrite,
    ) {
        match self.with(|s, h| operations::write(s, h, ino, fh, offset, data)) {
            Ok(bytes) => reply.written(bytes),
            Err(e) => reply.error(e),
        }
    }

    fn flush(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        _owner: LockOwner,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |s, h| {
            if h.file(ino, fh)?.writable {
                s.sync(ino.0)?;
            }
            Ok(())
        });
    }

    fn release(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        _flags: OpenFlags,
        _lock_owner: Option<LockOwner>,
        flush: bool,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |s, h| h.release(s, ino, fh, flush));
    }

    fn fsync(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        _datasync: bool,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |s, h| {
            h.file(ino, fh)?;
            Ok(s.sync(ino.0)?)
        });
    }

    fn opendir(&self, _req: &Request, ino: INodeNo, _flags: OpenFlags, reply: ReplyOpen) {
        opened(reply, self.with(|s, h| h.opendir(s, ino)));
    }

    fn readdir(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        mut reply: ReplyDirectory,
    ) {
        match self.with(|s, h| h.readdir(s, ino, fh, offset, &mut reply)) {
            Ok(()) => reply.ok(),
            Err(e) => reply.error(e),
        }
    }

    fn releasedir(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        _flags: OpenFlags,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |_, h| h.releasedir(ino, fh));
    }

    fn fsyncdir(
        &self,
        _req: &Request,
        ino: INodeNo,
        fh: FileHandle,
        _datasync: bool,
        reply: ReplyEmpty,
    ) {
        self.empty(reply, |s, h| h.fsyncdir(s, ino, fh));
    }

    fn statfs(&self, _req: &Request, _ino: INodeNo, reply: ReplyStatfs) {
        // Like fuser's default: no capacity contract, no host filesystem probe.
        match with_state(&self.state, |_| Ok(())) {
            Ok(()) => reply.statfs(0, 0, 0, 0, 0, 4096, 255, 4096),
            Err(e) => reply.error(e),
        }
    }

    refuse!(link(INodeNo, INodeNo, &OsStr) -> ReplyEntry, EPERM);
    refuse!(symlink(INodeNo, &OsStr, &Path) -> ReplyEntry, EPERM);
    refuse!(access(INodeNo, fuser::AccessFlags) -> ReplyEmpty, EPERM);
    refuse!(setxattr(INodeNo, &OsStr, &[u8], i32, u32) -> ReplyEmpty, ENOSYS);
    refuse!(getxattr(INodeNo, &OsStr, u32) -> fuser::ReplyXattr, ENOSYS);
    refuse!(listxattr(INodeNo, u32) -> fuser::ReplyXattr, ENOSYS);
    refuse!(removexattr(INodeNo, &OsStr) -> ReplyEmpty, ENOSYS);
    refuse!(readdirplus(INodeNo, FileHandle, u64) -> fuser::ReplyDirectoryPlus, ENOSYS);
    refuse!(fallocate(INodeNo, FileHandle, u64, u64, i32) -> ReplyEmpty, ENOSYS);
    refuse!(lseek(INodeNo, FileHandle, i64, i32) -> fuser::ReplyLseek, ENOSYS);
    refuse!(copy_file_range(INodeNo, FileHandle, u64, INodeNo, FileHandle, u64, u64,
        fuser::CopyFileRangeFlags) -> ReplyWrite, ENOSYS);
    refuse!(getlk(INodeNo, FileHandle, LockOwner, u64, u64, i32, u32) -> fuser::ReplyLock, ENOSYS);
    refuse!(setlk(INodeNo, FileHandle, LockOwner, u64, u64, i32, u32, bool) -> ReplyEmpty, ENOSYS);
    refuse!(bmap(INodeNo, u32, u64) -> fuser::ReplyBmap, ENOSYS);
    refuse!(ioctl(INodeNo, FileHandle, fuser::IoctlFlags, u32, &[u8], u32)
        -> fuser::ReplyIoctl, ENOSYS);
    refuse!(poll(INodeNo, FileHandle, fuser::PollNotifier, fuser::PollEvents,
        fuser::PollFlags) -> fuser::ReplyPoll, ENOSYS);
}
