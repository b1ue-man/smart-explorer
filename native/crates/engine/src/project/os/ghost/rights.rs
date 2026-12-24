//! Conservative Linux publication. A replacement must not silently
//! discard access controls or change the owner to the account running se.
use crate::local_access::ConfinedDirectory as Dir;
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;

/// The refusal names the entry (`what`, with its project path) and every
/// condition that applies, so a caller can remove exactly that cause.
fn refused(what: &str, conditions: &[String]) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "Ghost: keine sichere Übergabe für {what}: {}",
            conditions.join("; ")
        ),
    )
}

/// Names of the extended attributes of `file` (ACLs are `system.posix_acl_*`).
fn xattr_names(file: &File) -> io::Result<Vec<String>> {
    // SAFETY: size zero queries the required size without writing a buffer.
    let len = unsafe { libc::flistxattr(file.as_raw_fd(), std::ptr::null_mut(), 0) };
    if len < 0 {
        return Err(io::Error::last_os_error());
    }
    if len == 0 {
        return Ok(Vec::new());
    }
    let mut names = vec![0u8; len as usize + 256];
    // SAFETY: the buffer is writable for its full length.
    let len = unsafe { libc::flistxattr(file.as_raw_fd(), names.as_mut_ptr().cast(), names.len()) };
    if len < 0 {
        return Err(io::Error::last_os_error());
    }
    names.truncate(len as usize);
    let list: Vec<String> = names
        .split(|b| *b == 0)
        .filter(|n| !n.is_empty())
        .map(|n| String::from_utf8_lossy(n).into_owned())
        .collect();
    // Attributes can appear between the two calls; never report none then.
    Ok(if list.is_empty() {
        vec!["(unbenannt)".into()]
    } else {
        list
    })
}

fn safe(file: &File, what: &str) -> io::Result<Metadata> {
    let m = file.metadata()?;
    let xattrs = xattr_names(file)?;
    let mut conditions = Vec::new();
    if !xattrs.is_empty() {
        conditions.push(format!(
            "Zusatzattribute vorhanden ({}), die ein Ersetzen verlieren würde",
            xattrs.join(", ")
        ));
    }
    if m.mode() & 0o7000 != 0 {
        conditions.push(format!(
            "Sonderbits setuid/setgid/sticky gesetzt (Modus {:04o})",
            m.mode() & 0o7777
        ));
    }
    if m.permissions().readonly() {
        conditions.push(format!(
            "schreibgeschützt (Modus {:04o}, kein Schreibrecht für den Besitzer)",
            m.mode() & 0o7777
        ));
    }
    if !m.is_dir() && !m.is_file() {
        conditions.push("kein regulärer Eintrag (weder Datei noch Ordner)".into());
    } else if m.is_file() && m.nlink() != 1 {
        conditions.push(format!("Mehrfachlinks (Linkanzahl {})", m.nlink()));
    }
    if !conditions.is_empty() {
        return Err(refused(what, &conditions));
    }
    Ok(m)
}

fn named(kind: &str, path: &str) -> String {
    if path.is_empty() {
        format!("{kind} Projektwurzel")
    } else {
        format!("{kind} {path}")
    }
}

fn parent_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

// Access the already verified file, not its pathname (which could have
// been replaced). A write bit for another user is not our permission.
fn writable(file: &File, what: &str) -> io::Result<Metadata> {
    let m = safe(file, what)?;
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
        return Err(denied(what, "kein Schreibrecht", &m));
    }
    Ok(m)
}

/// A failed access check of the effective IDs, with the entry's owner and mode.
fn denied(what: &str, missing: &str, m: &Metadata) -> io::Error {
    let error = io::Error::last_os_error();
    // SAFETY: argument-free queries of the effective IDs.
    let (uid, gid) = unsafe { (libc::geteuid(), libc::getegid()) };
    refused(
        what,
        &[format!(
            "{missing} für das Konto von se ({uid}:{gid}) bei Besitzer {}:{} und Modus {:04o} ({error})",
            m.uid(),
            m.gid(),
            m.mode() & 0o7777
        )],
    )
}

fn parent_ok(parent: &Dir, what: &str) -> io::Result<()> {
    let m = safe(parent.file(), what)?;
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
        return Err(denied(what, "kein Schreib- und Durchsuchrecht", &m));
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
    path: &str,
    file: &File,
    from: Option<&File>,
    parent: &Dir,
    exec: u32,
) -> io::Result<()> {
    let target = named("Datei", path);
    let meta = match from {
        Some(old) => writable(old, &target)?,
        None => file.metadata()?,
    };
    let identity = match from {
        Some(_) => meta.clone(),
        None => safe(parent.file(), &named("Ordner", parent_of(path)))?,
    };
    owner(file, &identity)?;
    super::super::platform::set_mode(file, &meta, exec)?;
    let actual = safe(file, &format!("die neue Fassung von {target}"))?;
    if actual.uid() != identity.uid()
        || actual.gid() != identity.gid()
        || actual.mode() & 0o666 != meta.mode() & 0o666
    {
        return Err(refused(
            &target,
            &[format!(
                "Besitzer oder Rechte ließen sich nicht übernehmen (erwartet {}:{} Modus {:04o}, \
                 erhalten {}:{} Modus {:04o})",
                identity.uid(),
                identity.gid(),
                meta.mode() & 0o666,
                actual.uid(),
                actual.gid(),
                actual.mode() & 0o666
            )],
        ));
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
    parent_ok(&parent, &named("Ordner", parent_of(path)))?;
    let target = named("Datei", path);
    let source = if existed {
        let f = super::super::agent::tree::open(root, path)?;
        writable(&f, &target)?
    } else {
        parent.file().metadata()?
    };
    // An unprivileged user cannot assign a different owner. Do not start
    // publishing in the hope that the subsequent chown will work.
    // SAFETY: argument-free queries of the effective IDs.
    let (uid, gid) = unsafe { (libc::geteuid(), libc::getegid()) };
    if uid != 0 && (uid != source.uid() || gid != source.gid()) {
        let what = if existed {
            target
        } else {
            named("Ordner", parent_of(path))
        };
        return Err(refused(
            &what,
            &[format!(
                "Besitzer {}:{} weicht vom Konto von se ({uid}:{gid}) ab, das ihn ohne root nicht \
                 übernehmen kann",
                source.uid(),
                source.gid()
            )],
        ));
    }
    Ok(())
}

/// `path`: the project path of the new directory.
pub(in crate::project::os) fn make_dir(parent: &Dir, name: &OsStr, path: &str) -> io::Result<Dir> {
    let parent_meta = safe(parent.file(), &named("Ordner", parent_of(path)))?;
    let child = parent.create_dir(name)?;
    owner(child.file(), &parent_meta)?;
    parent.file().sync_all()?;
    Ok(child)
}

pub(in crate::project::os) fn check_target(
    path: &str,
    parent: &Dir,
    current: &File,
    previous: &(Metadata, File),
) -> io::Result<()> {
    parent_ok(parent, &named("Ordner", parent_of(path)))?;
    let target = named("Datei", path);
    let m = writable(current, &target)?;
    let old = &previous.0;
    if m.dev() != old.dev()
        || m.ino() != old.ino()
        || m.uid() != old.uid()
        || m.gid() != old.gid()
        || m.mode() != old.mode()
        || m.ctime() != old.ctime()
        || m.ctime_nsec() != old.ctime_nsec()
    {
        return Err(refused(
            &target,
            &[
                "seit der Prüfung auf dem Host verändert (Inode, Besitzer, Modus oder ctime)"
                    .into(),
            ],
        ));
    }
    Ok(())
}

/// Match the Windows target snapshot contract without exposing the
/// platform's file metadata to the shared merge orchestrator.
pub(in crate::project::os) fn snapshot(_: &str, file: &File) -> io::Result<(Metadata, File)> {
    // Pin the original inode through publication, even though Windows
    // needs its original file handle released before a replace.
    Ok((file.metadata()?, file.try_clone()?))
}
