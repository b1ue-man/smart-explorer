//! Per-mount handles, never inode numbers. A mismatched release must not
//! consume a real handle or decrement the writer count of either inode.
use std::collections::{HashMap, HashSet};

use fuser::{Errno, FileHandle, FileType, INodeNo, OpenAccMode, OpenFlags, ReplyDirectory};

use super::{attrs, Kind, Reply, State};

#[derive(Clone, Copy)]
pub(super) struct Access {
    pub(super) readable: bool,
    pub(super) writable: bool,
    pub(super) truncate: bool,
}

impl Access {
    pub(super) fn parse(flags: OpenFlags) -> Reply<Self> {
        // This filesystem only supports buffered I/O. Reject mode 3 rather
        // than accepting OpenFlags::acc_mode's fallback to read-only.
        if flags.0 & libc::O_DIRECT != 0 || flags.0 & libc::O_ACCMODE == libc::O_ACCMODE {
            return Err(Errno::EINVAL);
        }
        let mode = flags.acc_mode();
        let writable = mode != OpenAccMode::O_RDONLY;
        let truncate = flags.0 & libc::O_TRUNC != 0;
        if truncate && !writable {
            return Err(Errno::EACCES);
        }
        Ok(Self {
            readable: mode != OpenAccMode::O_WRONLY,
            writable,
            truncate,
        })
    }
}

struct Listed {
    ino: INodeNo,
    kind: FileType,
    name: String,
}

enum Open {
    File(Access),
    Directory(Vec<Listed>),
}

#[derive(Default)]
pub(super) struct Handles {
    next: u64,
    open: HashMap<FileHandle, (INodeNo, Open)>,
    unlinked: HashSet<INodeNo>,
}

impl Handles {
    // Reserve before a create or truncating open: no fallible allocation of
    // an ID between a successful State::acquire and registering the handle.
    pub(super) fn reserve(&mut self) -> Reply<FileHandle> {
        self.next = self.next.checked_add(1).ok_or(Errno::EMFILE)?;
        self.open.try_reserve(1).map_err(|_| Errno::ENOMEM)?;
        Ok(FileHandle(self.next))
    }

    pub(super) fn register(&mut self, fh: FileHandle, ino: INodeNo, access: Access) {
        self.open.insert(fh, (ino, Open::File(access)));
    }

    fn get(&self, ino: INodeNo, fh: FileHandle) -> Reply<&Open> {
        match self.open.get(&fh) {
            Some((bound, handle)) if *bound == ino => Ok(handle),
            _ => Err(Errno::EBADF),
        }
    }

    pub(super) fn check(&self, ino: INodeNo, fh: Option<FileHandle>) -> Reply<()> {
        if let Some(fh) = fh {
            self.get(ino, fh)?;
        }
        Ok(())
    }

    pub(super) fn file(&self, ino: INodeNo, fh: FileHandle) -> Reply<Access> {
        match self.get(ino, fh)? {
            Open::File(access) => Ok(*access),
            Open::Directory(_) => Err(Errno::EBADF),
        }
    }

    pub(super) fn opendir(&mut self, state: &mut State, ino: INodeNo) -> Reply<FileHandle> {
        if state.attr(ino.0)?.kind != Kind::Dir {
            return Err(Errno::ENOTDIR);
        }
        let fh = self.reserve()?;
        // openat/fsync on a dirfd does not need to list a package tree.
        self.open.insert(fh, (ino, Open::Directory(Vec::new())));
        Ok(fh)
    }

    fn directory(&mut self, ino: INodeNo, fh: FileHandle) -> Reply<&mut Vec<Listed>> {
        match self.open.get_mut(&fh) {
            Some((bound, Open::Directory(listing))) if *bound == ino => Ok(listing),
            _ => Err(Errno::EBADF),
        }
    }

    pub(super) fn readdir(
        &mut self,
        state: &mut State,
        ino: INodeNo,
        fh: FileHandle,
        offset: u64,
        reply: &mut ReplyDirectory,
    ) -> Reply<()> {
        let listing = self.directory(ino, fh)?;
        let start = usize::try_from(offset).map_err(|_| Errno::EINVAL)?;
        // Stable cookies between getdents calls; rewinddir starts a new
        // listing. State always includes "." and "..", even on an empty dir.
        if start == 0 || listing.is_empty() {
            *listing = state
                .list(ino.0)?
                .into_iter()
                .map(|(name, attr)| Listed {
                    ino: INodeNo(attr.ino),
                    kind: attrs::kind(&attr.kind),
                    name,
                })
                .collect();
        }
        for (index, entry) in listing.iter().enumerate().skip(start) {
            if reply.add(entry.ino, index as u64 + 1, entry.kind, &entry.name) {
                if index == start {
                    return Err(Errno::EINVAL);
                }
                break;
            }
        }
        Ok(())
    }

    pub(super) fn fsyncdir(
        &mut self,
        state: &mut State,
        ino: INodeNo,
        fh: FileHandle,
    ) -> Reply<()> {
        self.directory(ino, fh)?;
        Ok(state.sync(ino.0)?)
    }

    fn pinned(&self, ino: INodeNo) -> bool {
        self.open.values().any(|(bound, _)| *bound == ino)
    }

    pub(super) fn unlink(&mut self, ino: INodeNo) {
        if self.pinned(ino) {
            self.unlinked.insert(ino);
        }
    }

    pub(super) fn linked(&self, ino: INodeNo) -> bool {
        !self.unlinked.contains(&ino)
    }

    fn forget(&mut self, ino: INodeNo, fh: FileHandle) {
        self.open.remove(&fh);
        if self.unlinked.contains(&ino) && !self.pinned(ino) {
            self.unlinked.remove(&ino);
        }
    }

    pub(super) fn release(
        &mut self,
        state: &mut State,
        ino: INodeNo,
        fh: FileHandle,
        flush: bool,
    ) -> Reply<()> {
        let access = self.file(ino, fh)?;
        let sync = if flush && access.writable {
            state.sync(ino.0)
        } else {
            Ok(())
        };
        // Release is final even after a sync error. A dup/close FLUSH is not.
        self.forget(ino, fh);
        state.release(ino.0, access.writable)?;
        sync.map_err(Errno::from)
    }

    pub(super) fn releasedir(&mut self, ino: INodeNo, fh: FileHandle) -> Reply<()> {
        self.directory(ino, fh)?;
        self.forget(ino, fh);
        Ok(())
    }
}
