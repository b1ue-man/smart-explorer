//! Conservative Linux publication. A replacement must not silently
//! discard access controls or change the owner to the account running se.
use crate::local_access::ConfinedDirectory as Dir;
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;

fn refused() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Ghost: Rechte, Zusatzattribute oder Mehrfachlinks verhindern eine sichere Übergabe",
    )
}

fn safe(file: &File) -> io::Result<Metadata> {
    let m = file.metadata()?;
    // SAFETY: size zero queries the required size without writing a buffer.
    let len = unsafe { libc::flistxattr(file.as_raw_fd(), std::ptr::null_mut(), 0) };
    if len < 0 {
        return Err(io::Error::last_os_error());
    }
    if len != 0
        || m.mode() & 0o7000 != 0
        || m.permissions().readonly()
        || !m.is_dir() && (!m.is_file() || m.nlink() != 1)
    {
        return Err(refused());
    }
    Ok(m)
}

// Access the already verified file, not its pathname (which could have
// been replaced). A write bit for another user is not our permission.
fn writable(file: &File) -> io::Result<Metadata> {
    let m = safe(file)?;
    // SAFETY: the live fd is pinned, and the empty pathname is terminated.
    if unsafe {
        libc::syscall(
            libc::SYS_faccessat2,
            file.as_raw_fd(),
            c"".as_ptr(),
            libc::W_OK,
            libc::AT_EMPTY_PATH | libc::AT_EACCESS,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(m)
}

fn parent_ok(parent: &Dir) -> io::Result<()> {
    safe(parent.file())?;
    // SAFETY: live directory descriptor and NUL-terminated constant.
    if unsafe {
        libc::faccessat(
            parent.file().as_raw_fd(),
            c".".as_ptr(),
            libc::W_OK | libc::X_OK,
            libc::AT_EACCESS,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn owner(file: &File, from: &Metadata) -> io::Result<()> {
    let current = file.metadata()?;
    if current.uid() != from.uid() || current.gid() != from.gid() {
        // SAFETY: operates only on the newly created file/directory handle.
        if unsafe { libc::fchown(file.as_raw_fd(), from.uid(), from.gid()) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub(in crate::project::os) fn prepare(
    file: &File,
    from: Option<&File>,
    parent: &Dir,
    exec: u32,
) -> io::Result<()> {
    let meta = match from {
        Some(old) => writable(old)?,
        None => file.metadata()?,
    };
    let identity = match from {
        Some(_) => meta.clone(),
        None => safe(parent.file())?,
    };
    owner(file, &identity)?;
    super::super::platform::set_mode(file, &meta, exec)?;
    let actual = safe(file)?;
    if actual.uid() != identity.uid()
        || actual.gid() != identity.gid()
        || actual.mode() & 0o666 != meta.mode() & 0o666
    {
        return Err(refused());
    }
    Ok(())
}

pub(in crate::project::os) fn preflight(root: &Dir, path: &str, existed: bool) -> io::Result<()> {
    let mut parent = root.clone();
    for part in path.split('/').take(path.matches('/').count()) {
        match parent.child(OsStr::new(part)) {
            Ok(child) => parent = child,
            Err(e) if e.kind() == io::ErrorKind::NotFound && !existed => break,
            Err(e) => return Err(e),
        }
    }
    parent_ok(&parent)?;
    let source = if existed {
        let f = super::super::agent::tree::open(root, path)?;
        writable(&f)?
    } else {
        parent.file().metadata()?
    };
    // An unprivileged user cannot assign a different owner. Do not start
    // publishing in the hope that the subsequent chown will work.
    let uid = unsafe { libc::geteuid() };
    if uid != 0 && (uid != source.uid() || unsafe { libc::getegid() } != source.gid()) {
        return Err(refused());
    }
    Ok(())
}

pub(in crate::project::os) fn make_dir(parent: &Dir, name: &OsStr) -> io::Result<Dir> {
    let parent_meta = safe(parent.file())?;
    let child = parent.create_dir(name)?;
    owner(child.file(), &parent_meta)?;
    parent.file().sync_all()?;
    Ok(child)
}

pub(in crate::project::os) fn check_target(
    parent: &Dir,
    current: &File,
    previous: &Metadata,
) -> io::Result<()> {
    parent_ok(parent)?;
    let m = writable(current)?;
    let old = previous;
    if m.dev() != old.dev()
        || m.ino() != old.ino()
        || m.uid() != old.uid()
        || m.gid() != old.gid()
        || m.mode() != old.mode()
        || m.ctime() != old.ctime()
        || m.ctime_nsec() != old.ctime_nsec()
    {
        return Err(refused());
    }
    Ok(())
}
