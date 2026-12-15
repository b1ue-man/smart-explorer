//! Translate the virtual metadata, not metadata of the backing store.
use std::collections::HashMap;
use std::ffi::OsStr;
use std::time::SystemTime;

use fuser::{Errno, FileAttr, FileHandle, FileType, INodeNo, TimeOrNow};

use super::{Attr, Handles, Kind, Reply, State};

pub(super) fn name(value: &OsStr) -> Reply<&str> {
    let value = value.to_str().ok_or(Errno::EINVAL)?;
    if value.len() > 255 {
        return Err(Errno::ENAMETOOLONG);
    }
    if matches!(value, "" | "." | "..") || value.contains(['/', '\0']) {
        return Err(Errno::EINVAL);
    }
    Ok(value)
}

pub(super) fn kind(value: &Kind) -> FileType {
    match value {
        Kind::File => FileType::RegularFile,
        Kind::Dir => FileType::Directory,
        Kind::Link(_) => FileType::Symlink,
    }
}

pub(super) fn permissions(mode: u32) -> Reply<u32> {
    if mode & 0o7000 != 0 {
        return Err(Errno::EPERM);
    }
    Ok(mode & 0o777)
}

pub(super) struct Metadata {
    uid: u32,
    gid: u32,
    links: HashMap<INodeNo, String>,
}

pub(super) struct Change {
    pub(super) mode: Option<u32>,
    pub(super) uid: Option<u32>,
    pub(super) gid: Option<u32>,
    pub(super) size: Option<u64>,
    pub(super) mtime: Option<TimeOrNow>,
}

impl Metadata {
    pub(super) fn new(state: &mut State) -> Self {
        // Basis verifies the entire chain, including relative workspace
        // targets using "..". Never resolve a link via the live project.
        let links = state
            .basis()
            .entries()
            .values()
            .filter_map(|attr| match &attr.kind {
                Kind::Link(target) => Some((INodeNo(attr.ino), target.clone())),
                _ => None,
            })
            .collect();
        Self {
            // SAFETY: the effective IDs are infallible, argument-free queries,
            // matching the credentials fuser uses for SessionACL::Owner.
            uid: unsafe { libc::geteuid() },
            gid: unsafe { libc::getegid() },
            links,
        }
    }

    pub(super) fn readlink(&self, state: &mut State, ino: INodeNo) -> Reply<String> {
        let Kind::Link(target) = state.attr(ino.0)?.kind else {
            return Err(Errno::EINVAL);
        };
        // A link listed after the opening, and after any change by the host
        // every link, is checked against the namespace when it is followed.
        let known = self.links.get(&ino) == Some(&target) || state.live_link(ino.0);
        if !known
            || target.is_empty()
            || target.starts_with('/')
            || target.contains('\0')
            || !state.link_allowed(ino.0)
        {
            return Err(Errno::EPERM);
        }
        Ok(target)
    }

    pub(super) fn file_attr(&self, attr: Attr, handles: &Handles) -> FileAttr {
        let ino = INodeNo(attr.ino);
        let size = match &attr.kind {
            Kind::Link(target) => target.len() as u64,
            _ => attr.size,
        };
        FileAttr {
            ino,
            size,
            blocks: size.div_ceil(512),
            atime: attr.modified,
            mtime: attr.modified,
            ctime: attr.modified,
            crtime: attr.modified,
            kind: kind(&attr.kind),
            perm: (attr.perm & 0o777) as u16,
            // No hard links. Don't claim a directory is a leaf (nlink=2).
            nlink: u32::from(handles.linked(ino)),
            uid: self.uid,
            gid: self.gid,
            rdev: 0,
            blksize: 4096,
            flags: 0,
        }
    }

    pub(super) fn setattr(
        &self,
        state: &mut State,
        handles: &Handles,
        ino: INodeNo,
        fh: Option<FileHandle>,
        change: Change,
    ) -> Reply<FileAttr> {
        handles.check(ino, fh)?;
        if let Some(fh) = fh {
            if change.size.is_some() && !handles.file(ino, fh)?.writable {
                return Err(Errno::EBADF);
            }
        }
        if change.uid.is_some_and(|id| id != self.uid)
            || change.gid.is_some_and(|id| id != self.gid)
        {
            return Err(Errno::EPERM);
        }
        let perm = change.mode.map(permissions).transpose()?;
        let mtime = change.mtime.map(|time| match time {
            TimeOrNow::Now => SystemTime::now(),
            TimeOrNow::SpecificTime(time) => time,
        });
        // The mount is noatime; only mtime is part of the delta contract.
        let attr = state.setattr(ino.0, perm, change.size, mtime)?;
        Ok(self.file_attr(attr, handles))
    }
}
