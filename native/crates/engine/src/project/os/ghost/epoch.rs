//! A crashed FUSE process may leave a disconnected mount in the host
//! namespace. Only detach a dead, recorded instance under the held lease.
use super::{private, Dir};
use serde::{Deserialize, Serialize};
use std::io::{self, Result};
use std::path::Path;
use std::process::Command;

#[derive(Serialize, Deserialize)]
struct Receipt {
    epoch: String,
    bare: String,
    mounted: String,
}

pub(super) fn record(receipt: &Path, point: &Path, bare: &str, mounted: &str) -> Result<()> {
    let epoch = point
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(stale)?;
    let saved = Receipt {
        epoch: epoch.to_owned(),
        bare: bare.into(),
        mounted: mounted.into(),
    };
    private::write_private_atomic(receipt, &serde_json::to_vec(&saved)?)
}

fn stale() -> io::Error {
    io::Error::other("Ghost: vorherige Mount-Instanz nicht sicher freigegeben")
}

fn disconnected(point: &Path, mounted: &str) -> Result<bool> {
    let id = mounted
        .strip_prefix("unix-mounted:")
        .and_then(|s| s.split_once(':'))
        .ok_or_else(stale)?
        .0;
    let escaped = point
        .to_str()
        .ok_or_else(stale)?
        .replace('\\', "\\134")
        .replace(' ', "\\040")
        .replace('\t', "\\011")
        .replace('\n', "\\012");
    Ok(std::fs::read_to_string("/proc/self/mountinfo")?
        .lines()
        .any(|line| {
            let mut cols = line.split_ascii_whitespace();
            cols.next() == Some(id)
                && cols.nth(3) == Some(escaped.as_str())
                && line.contains(" - fuse.se-ghost se-ghost ")
        }))
}

pub(in crate::project::os) fn recover(receipt: &Path, carrier: &Path) -> Result<()> {
    let raw = match private::read_private_text(receipt, 8192) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let saved: Receipt = serde_json::from_str(&raw)?;
    if !crate::project::is_project_id(&saved.epoch) {
        return Err(stale());
    }
    let point = carrier.join(saved.epoch);
    match std::fs::symlink_metadata(&point) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return std::fs::remove_file(receipt),
        Err(e) if e.raw_os_error() == Some(libc::ENOTCONN) => {
            if !disconnected(&point, &saved.mounted)? {
                return Err(stale());
            }
            let status = Command::new("/usr/bin/fusermount3")
                .env_clear()
                .arg("-u")
                .arg("--")
                .arg(&point)
                .status()?;
            if !status.success() {
                return Err(stale());
            }
        }
        Ok(meta) if meta.is_dir() => (),
        _ => return Err(stale()),
    }
    if Dir::open_root(&point)?.identity()? != saved.bare {
        return Err(stale());
    }
    std::fs::remove_dir(point)?;
    std::fs::remove_file(receipt)
}
