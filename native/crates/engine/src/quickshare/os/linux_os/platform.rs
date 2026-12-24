//! Linux filesystem promotion (raw `SYS_renameat2(RENAME_NOREPLACE)` for glibc & musl
//! with `hard_link` fallback), disk free space query, default download folder, and firewall note.

use std::ffi::CString;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::quickshare::core::proto_offline::OS_TYPE_LINUX;
use crate::quickshare::core::proto_sharing::SHARING_OS_UNKNOWN;

pub fn local_os_type_offline() -> i32 {
    OS_TYPE_LINUX
}

pub fn local_os_type_sharing() -> i32 {
    SHARING_OS_UNKNOWN
}

fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))
}

/// Retain the directory file descriptor for creation, promotion and cleanup.
/// A path change aborts promotion but must not redirect cleanup.
pub(crate) struct PinnedDirectory {
    dir: std::fs::File,
    path: PathBuf,
}

use std::os::fd::AsRawFd;
use crate::quickshare::os::source;

/// Create only relative to previously validated, open directories. A
/// symlink swap cannot redirect mkdir into an unrelated directory tree.
pub(crate) fn ensure_directory(path: &Path) -> io::Result<()> {
    let mut parent = source::directory(Path::new("."))?;
    let flags = libc::O_DIRECTORY | libc::O_PATH;
    for segment in path.components() {
        let leaf = Path::new(segment.as_os_str());
        let fd = parent.as_raw_fd();
        parent = match source::open_at(fd, leaf, flags) {
            Ok(dir) => dir,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let name = c_path(leaf)?;
                // SAFETY: fd is pinned by parent and name is NUL-terminated.
                if unsafe { libc::mkdirat(fd, name.as_ptr(), 0o777) } != 0 {
                    let err = io::Error::last_os_error();
                    if err.kind() != io::ErrorKind::AlreadyExists {
                        return Err(err);
                    }
                }
                source::open_at(fd, leaf, flags)?
            }
            Err(error) => return Err(error),
        };
    }
    Ok(())
}

impl PinnedDirectory {
    pub(crate) fn pin(path: &Path) -> io::Result<Self> {
        Ok(Self { dir: source::directory(path)?, path: path.to_owned() })
    }

    pub(crate) fn create(&self, name: &Path) -> io::Result<std::fs::File> {
        source::open_at(self.dir.as_raw_fd(), name, libc::O_CREAT | libc::O_EXCL | libc::O_WRONLY)
    }

    fn verify_part(&self, name: &Path, file: &std::fs::File) -> io::Result<()> {
        let now = source::open_at(self.dir.as_raw_fd(), name, libc::O_PATH)?;
        if source::identity(file)? != source::identity(&now)? {
            return Err(io::Error::other("Staging-Datei ausgetauscht"));
        }
        Ok(())
    }

    pub(crate) fn promote(
        &self, name: &Path, file: &std::fs::File, destination: &Path,
    ) -> io::Result<()> {
        if source::identity(&source::directory(&self.path)?)? != source::identity(&self.dir)? {
            return Err(io::Error::other("Zielordner ausgetauscht"));
        }
        self.verify_part(name, file)?;
        rename_at(self.dir.as_raw_fd(), name, destination)
    }

    pub(crate) fn remove(&self, name: &Path, file: &std::fs::File) -> io::Result<()> {
        self.verify_part(name, file)?;
        unlink_at(self.dir.as_raw_fd(), &c_path(name)?)
    }
}

fn unlink_at(dir: i32, name: &CString) -> io::Result<()> {
    // SAFETY: name is NUL-terminated and the caller keeps the directory open.
    if unsafe { libc::unlinkat(dir, name.as_ptr(), 0) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Preserve the standalone platform helper's existing two-path API.
pub fn promote_no_replace(part_path: &Path, dest_path: &Path) -> io::Result<()> {
    rename_at(libc::AT_FDCWD, part_path, dest_path)
}

fn rename_at(dir: i32, part: &Path, dest: &Path) -> io::Result<()> {
    let src = c_path(part)?;
    let dst = c_path(dest)?;
    // SAFETY: NUL-terminated strings are live and dir is a borrowed fd or AT_FDCWD.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2, dir, src.as_ptr(), dir, dst.as_ptr(), libc::RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        Some(libc::ENOSYS | libc::EINVAL | libc::EOPNOTSUPP) => {
            // SAFETY: same arguments as above, no symlink-follow flag.
            if unsafe { libc::linkat(dir, src.as_ptr(), dir, dst.as_ptr(), 0) } != 0 {
                return Err(io::Error::last_os_error());
            }
            if let Err(error) = unlink_at(dir, &src) {
                // Publication already happened. Never retry under a second name.
                eprintln!("Quick Share: Staging-Link nicht entfernt: {error}");
            }
            Ok(())
        }
        _ => Err(err),
    }
}

pub fn available_disk_space(dir: &Path) -> Option<u64> {
    let path = c_path(dir).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `path` is NUL-terminated and `stat` is a valid aligned struct.
    let rc = unsafe { libc::statvfs(path.as_ptr(), &mut stat) };
    if rc != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    let avail = (stat.f_bavail as u64).checked_mul(stat.f_frsize as u64)?;
    Some(avail)
}

pub fn default_download_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DOWNLOAD_DIR") {
        let p = PathBuf::from(xdg);
        if p.is_dir() {
            return p;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let candidate = PathBuf::from(home).join("Downloads");
        if candidate.is_dir() {
            return candidate;
        }
    }
    crate::support_dirs::app_data_dir().join("quickshare-downloads")
}

pub fn firewall_note(bound_port: Option<u16>, configured_port: Option<u16>) -> String {
    match (bound_port, configured_port) {
        (Some(port), Some(_)) => format!(
            "Linux-Firewall: Peer-Setup öffnet 5353/UDP (mDNS); bei aktiver Host-Firewall (ufw/firewalld/nftables/iptables) festen TCP-Port {port} eingehend erlauben."
        ),
        (Some(port), None) => format!(
            "Linux-Firewall: Peer-Setup öffnet 5353/UDP (mDNS), nicht den dynamischen TCP-Port {port}. Bei aktiver Host-Firewall festen Port via `se quickshare config --port <PORT>` setzen und freigeben."
        ),
        (None, Some(port)) => format!(
            "Linux-Firewall: Peer-Setup öffnet 5353/UDP (mDNS); konfigurierter TCP-Port {port} muss bei aktiver Host-Firewall eingehend erlaubt sein."
        ),
        (None, None) => "Linux-Firewall: Peer-Setup öffnet 5353/UDP (mDNS); für eingehende Transfers hinter einer Host-Firewall festen TCP-Port konfigurieren.".into(),
    }
}

#[cfg(test)]
mod tests {
    use crate::quickshare::core::inbound::InboundStorage;
    use crate::quickshare::os::shared::staging::{
        find_safe_existing_ancestor, FsInboundStorage, StagedFile,
    };

    #[test]
    fn quickshare_pinned_directory_rejects_replacement_and_cleans_original() {
        let dst = tempfile::tempdir().unwrap();
        let original = dst.path().join("downloads");
        let moved = dst.path().join("moved");
        std::fs::create_dir(&original).unwrap();
        let part = StagedFile::create(original.clone(), "file".into(), "test", 42, 0).unwrap();
        std::fs::rename(&original, &moved).unwrap();
        std::fs::create_dir(&original).unwrap();
        let name = std::fs::read_dir(&moved).unwrap().next().unwrap().unwrap().file_name();
        std::fs::write(original.join(&name), b"unrelated").unwrap();
        assert!(part.promote_collision_free().is_err());
        assert_eq!(std::fs::read_dir(&moved).unwrap().count(), 0);
        assert_eq!(std::fs::read(original.join(name)).unwrap(), b"unrelated");
        assert!(!original.join("file").exists());

        let link_dir = dst.path().join("symlink-dl");
        std::os::unix::fs::symlink(dst.path(), &link_dir).unwrap();
        assert!(find_safe_existing_ancestor(&link_dir).is_none());
        assert!(FsInboundStorage::new(link_dir).available_space().is_none());
    }
}
