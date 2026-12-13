//! All operations here run under the same State lock as freeze and detach.
//! Nothing in a FUSE request can publish the delta to the project.
use std::ffi::OsStr;

use fuser::{Errno, FileHandle, INodeNo, OpenFlags, RenameFlags};

use super::attrs::{name, permissions};
use super::handles::Access;
use super::{Attr, Handles, Reply, State};

pub(super) fn open(
    state: &mut State,
    handles: &mut Handles,
    ino: INodeNo,
    flags: OpenFlags,
) -> Reply<FileHandle> {
    let access = Access::parse(flags)?;
    let fh = handles.reserve()?;
    state.acquire(ino.0, access.writable, access.truncate)?;
    handles.register(fh, ino, access);
    Ok(fh)
}

pub(super) fn node(
    state: &mut State,
    parent: INodeNo,
    child: &OsStr,
    mode: u32,
    umask: u32,
    dir: bool,
) -> Reply<Attr> {
    let ty = mode & libc::S_IFMT;
    let expected = if dir { libc::S_IFDIR } else { libc::S_IFREG };
    if ty != 0 && ty != expected {
        return Err(Errno::EPERM);
    }
    let perm = permissions(mode)? & !umask;
    Ok(state.create(parent.0, name(child)?, perm, dir)?)
}

pub(super) fn create(
    state: &mut State,
    handles: &mut Handles,
    parent: INodeNo,
    child: &OsStr,
    mode: u32,
    umask: u32,
    flags: i32,
) -> Reply<(Attr, FileHandle)> {
    let access = Access::parse(OpenFlags(flags))?;
    let fh = handles.reserve()?;
    let attr = node(state, parent, child, mode, umask, false)?;
    // CREATE names a new, already empty file. Never turn EEXIST into an
    // overwrite or expose an unacquired file on an open failure.
    if let Err(error) = state.acquire(attr.ino, access.writable, false) {
        state.remove(parent.0, name(child)?, false)?;
        return Err(error.into());
    }
    handles.register(fh, INodeNo(attr.ino), access);
    Ok((attr, fh))
}

pub(super) fn read(
    state: &mut State,
    handles: &Handles,
    ino: INodeNo,
    fh: FileHandle,
    offset: u64,
    size: u32,
) -> Reply<Vec<u8>> {
    if !handles.file(ino, fh)?.readable {
        return Err(Errno::EBADF);
    }
    let data = state.read(ino.0, offset, size)?;
    // In buffered mode a short reply before EOF would silently zero-fill.
    if data.len() != size as usize {
        let expected = state
            .attr(ino.0)?
            .size
            .saturating_sub(offset)
            .min(u64::from(size));
        if data.len() as u64 != expected {
            return Err(Errno::EIO);
        }
    }
    Ok(data)
}

pub(super) fn write(
    state: &mut State,
    handles: &Handles,
    ino: INodeNo,
    fh: FileHandle,
    offset: u64,
    data: &[u8],
) -> Reply<u32> {
    if !handles.file(ino, fh)?.writable {
        return Err(Errno::EBADF);
    }
    // Linux already chose the O_APPEND offset. Recomputing it would also
    // redirect writes of dirty mmap pages to EOF.
    let written = state.write(ino.0, offset, data)?;
    if written as usize != data.len() {
        return Err(Errno::EIO);
    }
    Ok(written)
}

pub(super) fn unlink(
    state: &mut State,
    handles: &mut Handles,
    parent: INodeNo,
    child: &OsStr,
) -> Reply<()> {
    let child = name(child)?;
    let old = state.lookup(parent.0, child)?;
    state.remove(parent.0, child, false)?;
    handles.unlink(INodeNo(old.ino));
    Ok(())
}

pub(super) fn rename(
    state: &mut State,
    handles: &mut Handles,
    from: (INodeNo, &OsStr),
    to: (INodeNo, &OsStr),
    flags: RenameFlags,
) -> Reply<()> {
    if !flags.is_empty() && flags != RenameFlags::RENAME_NOREPLACE {
        return Err(Errno::EINVAL);
    }
    let (INodeNo(parent), child) = from;
    let (INodeNo(new_parent), new_child) = to;
    let child = name(child)?;
    let new_child = name(new_child)?;
    let no_replace = flags == RenameFlags::RENAME_NOREPLACE;
    // State owns the atomic replacement. Remember only the victim's inode
    // to show nlink=0 on any still-open descriptor after a successful save.
    let victim = if no_replace || from == to {
        None
    } else {
        match state.lookup(new_parent, new_child) {
            Ok(attr) => Some(INodeNo(attr.ino)),
            Err(e) if e.raw_os_error() == Some(libc::ENOENT) => None,
            Err(e) => return Err(e.into()),
        }
    };
    state.rename(parent, child, new_parent, new_child, no_replace)?;
    if let Some(ino) = victim {
        handles.unlink(ino);
    }
    Ok(())
}
