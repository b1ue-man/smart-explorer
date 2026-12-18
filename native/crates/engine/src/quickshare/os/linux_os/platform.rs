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

/// Atomically promotes `part_path` to `dest_path` without replacing an existing
/// destination. Uses raw `libc::syscall(libc::SYS_renameat2, ...)` so it compiles
/// on both glibc and `x86_64-unknown-linux-musl`.
pub fn promote_no_replace(part_path: &Path, dest_path: &Path) -> io::Result<()> {
    let src = c_path(part_path)?;
    let dst = c_path(dest_path)?;
    // SAFETY: both C strings are NUL-terminated and live for the duration of the syscall.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            src.as_ptr(),
            libc::AT_FDCWD,
            dst.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if rc == 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        Some(libc::ENOSYS | libc::EINVAL | libc::EOPNOTSUPP) => {
            std::fs::hard_link(part_path, dest_path)?;
            let _ = std::fs::remove_file(part_path);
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
