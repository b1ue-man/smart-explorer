//! The checked start of the root helper (Linux): pkexec and `sudo -n` start
//! `/bin/sh -c <checked_start.sh> se-elevate <source> <sha256> <args>…`
//! instead of the se program itself. As root, the script copies the se
//! program into a fresh root-only directory, compares the copy's SHA-256
//! with the one of the program that asked, and starts only that copy
//! (`exec <copy> elevated <args>…`). The se file a user's process can write
//! is never started as root: a file swapped between the request and the
//! start gives another SHA-256 and nothing runs (exit 120). AGENTS.md:
//! „bind every staged executable to an expected SHA-256 and revalidate it
//! immediately before replacement or relaunch“.
//!
//! - The expected SHA-256 is the one of the program that asks: se itself
//!   hashes its running image (`/proc/self/exe`) and the script copies that
//!   image (`/proc/<pid>/exe`, also after an update replaced the file);
//!   the desktop app asks for the `se` beside it and hashes that file.
//! - The started copy removes itself and its directory first thing
//!   ([`discard_checked_copy`]); it runs from memory afterwards.
//! - The polkit dialog (pkexec of polkit 124, `src/programs/pkexec.c`
//!   lines 805-822) shows „Authentication is needed to run
//!   `$(cmdline_short)' as the super user“, where `cmdline_short` is the
//!   command line, or for more than 80 bytes its first 38 bytes, „ ... “
//!   and its last 37 bytes. The script's first line is the no-op
//!   `: Smart Explorer checked se …`, so the dialog reads „/bin/sh -c :
//!   Smart Explorer checked se ... <end of the command>“.
use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::super::types::ElevateError;

/// The shell that runs the script (root-owned on every supported system).
pub const SH: &str = "/bin/sh";
/// `$0` of the script: the name in its error messages.
const SCRIPT_NAME: &str = "se-elevate";
/// The script (first line: what the polkit dialog shows).
pub const SCRIPT: &str = include_str!("checked_start.sh");
/// Directories the script may place its copy in (`checked_start.sh`).
const COPY_BASES: [&str; 3] = ["/tmp", "/var/tmp", "/root"];
/// Prefix of the copy's directory (`mktemp -d <base>/se-elevate.XXXXXXXX`).
const COPY_DIR_PREFIX: &str = "se-elevate.";
/// File name of the copy.
const COPY_NAME: &str = "se";

/// Exit status of the script when the copy's SHA-256 differs (121: no
/// directory could hold a runnable copy; 122: `sha256sum` is missing).
#[cfg(test)]
pub const EXIT_HASH_DIFFERS: i32 = 120;

/// The program the root side copies and the SHA-256 it must have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requested {
    pub source: PathBuf,
    pub sha256: String,
}

/// The se program of this request: this program's running image when it is
/// `se`, else the `se` beside it (the desktop app has no `se elevated`).
pub fn requested_program() -> Result<Requested, ElevateError> {
    let current = std::env::current_exe()
        .map_err(|error| ElevateError::Failed(format!("cannot find this program: {error}")))?;
    let own_name = current.file_name().and_then(|name| name.to_str());
    if matches!(own_name, Some("se") | Some("se (deleted)")) {
        return Ok(Requested {
            sha256: sha256_of(Path::new("/proc/self/exe"))?,
            source: PathBuf::from(format!("/proc/{}/exe", std::process::id())),
        });
    }
    let se = current.with_file_name("se");
    if !se.is_file() {
        return Err(ElevateError::Failed(format!(
            "{} is missing; the elevated helper is part of the se program",
            se.display()
        )));
    }
    Ok(Requested {
        sha256: sha256_of(&se)?,
        source: se,
    })
}

/// The arguments after `/bin/sh`: the script, its name, the program, its
/// SHA-256 and the helper's arguments after `se elevated`.
pub fn shell_args(requested: &Requested, helper: &[String]) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "-c".into(),
        SCRIPT.into(),
        SCRIPT_NAME.into(),
        requested.source.clone().into_os_string(),
        requested.sha256.clone().into(),
    ];
    args.extend(helper.iter().map(OsString::from));
    args
}

/// Lower-case hexadecimal SHA-256 of the file at `path`, read through one
/// open file (`/proc/self/exe` is the running image itself).
pub fn sha256_of(path: &Path) -> Result<String, ElevateError> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).map_err(|error| {
        ElevateError::Failed(format!("cannot read {}: {error}", path.display()))
    })?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| ElevateError::Failed(error.to_string()))?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

/// The helper's first step: when this program is the checked copy of the
/// script, its file and directory go (the running image stays in memory).
/// Anything else is left alone.
pub fn discard_checked_copy() {
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        return;
    }
    let Ok(exe) = std::fs::read_link("/proc/self/exe") else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    if let Some(dir) = checked_copy_dir(&exe, meta.uid(), meta.mode()) {
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_dir(dir);
    }
}

/// The copy's directory when `exe` is `<base>/se-elevate.<suffix>/se` and
/// that directory belongs to root with mode 0700 (what the script makes).
pub fn checked_copy_dir(exe: &Path, dir_uid: u32, dir_mode: u32) -> Option<&Path> {
    if exe.file_name()? != COPY_NAME {
        return None;
    }
    let dir = exe.parent()?;
    let name = dir.file_name()?.to_str()?;
    let suffix = name.strip_prefix(COPY_DIR_PREFIX)?;
    let base = dir.parent()?.to_str()?;
    let fitting = !suffix.is_empty()
        && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && COPY_BASES.contains(&base)
        && dir_uid == 0
        && dir_mode & 0o7777 == 0o700;
    fitting.then_some(dir)
}

/// What polkit 124 shows of a command line (`cmdline_short`,
/// `src/programs/pkexec.c` lines 807-810).
#[cfg(test)]
pub fn polkit_cmdline_short(command_line: &str) -> String {
    let bytes = command_line.as_bytes();
    if bytes.len() <= 80 {
        return command_line.to_string();
    }
    let mut short = bytes[..38].to_vec();
    short.extend_from_slice(b" ... ");
    short.extend_from_slice(&bytes[bytes.len() - 37..]);
    String::from_utf8_lossy(&short).into_owned()
}
