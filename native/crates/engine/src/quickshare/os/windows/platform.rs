//! Windows filesystem promotion (no-replace `MoveFileExW` + pre-rename Mark-of-the-Web),
//! disk free space query, default download folder, and firewall note.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, MoveFileExW, MOVEFILE_WRITE_THROUGH,
};

use crate::quickshare::core::proto_offline::OS_TYPE_WINDOWS;
use crate::quickshare::core::proto_sharing::SHARING_OS_WINDOWS;

pub fn local_os_type_offline() -> i32 {
    OS_TYPE_WINDOWS
}

pub fn local_os_type_sharing() -> i32 {
    SHARING_OS_WINDOWS
}

fn wide_nul(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

/// Best-effort Mark-of-the-Web (`:Zone.Identifier`, `ZoneId=3`) written onto the
/// `.part` staging file BEFORE atomic promotion rename.
fn write_zone_identifier(part_path: &Path) {
    let mut ads = OsString::from(part_path.as_os_str());
    ads.push(":Zone.Identifier");
    let _ = std::fs::write(PathBuf::from(ads), b"[ZoneTransfer]\r\nZoneId=3\r\n");
}

/// Atomically promotes `part_path` to `dest_path` without ever overwriting an
/// existing destination (`MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`).
pub fn promote_no_replace(part_path: &Path, dest_path: &Path) -> io::Result<()> {
    write_zone_identifier(part_path);
    let src = wide_nul(part_path);
    let dst = wide_nul(dest_path);
    // SAFETY: both wide strings are NUL-terminated and live for the duration of the call.
    let ok = unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

use crate::quickshare::os::source;
pub(crate) use crate::quickshare::os::source::ensure_directory;

pub(crate) struct PinnedDirectory {
    path: PathBuf,
    pins: Vec<std::fs::File>,
}

impl PinnedDirectory {
    pub(crate) fn pin(path: &Path) -> io::Result<Self> {
        Ok(Self { path: path.to_owned(), pins: source::directory(path)? })
    }

    fn verify(&self) -> io::Result<()> {
        let current = source::directory(&self.path)?;
        let last = |pins: &[std::fs::File]| {
            pins.last().ok_or_else(|| io::Error::other("Zielordner fehlt"))
                .and_then(source::identity)
        };
        if last(&current)? != last(&self.pins)? {
            return Err(io::Error::other("Zielordner ausgetauscht"));
        }
        Ok(())
    }

    pub(crate) fn create(&self, name: &Path) -> io::Result<std::fs::File> {
        self.verify()?;
        std::fs::OpenOptions::new().write(true).create_new(true).open(self.path.join(name))
    }

    fn verify_part(&self, name: &Path, file: &std::fs::File) -> io::Result<PathBuf> {
        use std::os::windows::fs::OpenOptionsExt;
        self.verify()?;
        let path = self.path.join(name);
        let current = std::fs::OpenOptions::new().access_mode(0x80)
            .custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        if source::identity(&current)? != source::identity(file)? {
            return Err(io::Error::other("Staging-Datei ausgetauscht"));
        }
        Ok(path)
    }

    pub(crate) fn promote(
        &self, name: &Path, file: &std::fs::File, destination: &Path,
    ) -> io::Result<()> {
        let part = self.verify_part(name, file)?;
        promote_no_replace(&part, &self.path.join(destination))
    }

    pub(crate) fn remove(&self, name: &Path, file: &std::fs::File) -> io::Result<()> {
        std::fs::remove_file(self.verify_part(name, file)?)
    }
}

pub fn available_disk_space(dir: &Path) -> Option<u64> {
    let wide = wide_nul(dir);
    let mut free_available: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut total_free: u64 = 0;
    // SAFETY: `wide` is NUL-terminated and output pointers are valid stack locals.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_available,
            &mut total_bytes,
            &mut total_free,
        )
    };
    (ok != 0).then_some(free_available)
}

pub fn default_download_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let candidate = PathBuf::from(profile).join("Downloads");
        if candidate.is_dir() {
            return candidate;
        }
    }
    crate::support_dirs::app_data_dir().join("quickshare-downloads")
}

pub fn firewall_note(bound_port: Option<u16>, _configured_port: Option<u16>) -> String {
    match bound_port {
        Some(port) => format!(
            "Windows-Firewall: TCP-Port {port} und mDNS (5353/UDP) werden programmbasiert durch die Smart-Explorer-Peer-Regeln für se.exe und Smart Explorer.exe abgedeckt."
        ),
        None => "Windows-Firewall: Smart-Explorer-Peer-Regeln erlauben TCP und UDP für se.exe und Smart Explorer.exe in allen Profilen.".into(),
    }
}
