//! Host-key trust store of the SSH client.
//!
//! Smart Explorer's own pins live in `<App-Daten>/known_hosts_sftp.txt`, one
//! `host:port SHA256:<fingerprint>` line each, written only after a person
//! confirmed the key (or it was found in OpenSSH's files). OpenSSH's
//! `~/.ssh/known_hosts` and the system-wide `ssh_known_hosts` are read too,
//! so a host already trusted with `ssh` is trusted here; they are never
//! written. A changed or revoked key and every storage or corruption error
//! fail closed; an `@revoked` entry of OpenSSH's files refuses a key even
//! when Smart Explorer pinned it. OpenSSH's files are read through links like
//! `ssh` does, only up to 1 MiB each, and without owner or mode checks (as
//! `ssh`); `@cert-authority` lines are skipped.
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use super::host_key::{openssh_host_name, parse_known_hosts_line, patterns_match, HostKeyVerdict};

const MAX_KNOWN_HOSTS_BYTES: u64 = 1024 * 1024;
const MAX_OPENSSH_REVOKED_SCAN_BYTES: u64 = 64 * 1024 * 1024;
const MAX_OPENSSH_LINE_BYTES: usize = 32 * 1024;
const STORE_NAME: &str = "known_hosts_sftp.txt";
const LOCK_NAME: &str = "known_hosts_sftp.lock";

fn app_data_dir() -> PathBuf {
    crate::support_dirs::app_data_dir()
}

fn pin_label(host: &str, port: u16) -> String {
    let bare = host
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host);
    if bare.contains(':') {
        format!("[{bare}]:{port}")
    } else {
        format!("{bare}:{port}")
    }
}

pub(super) fn fingerprint(key: &russh::keys::PublicKey) -> String {
    key.fingerprint(Default::default()).to_string()
}

/// Decides about `key` presented by `host:port`.
pub(super) fn verify(
    host: &str,
    port: u16,
    key: &russh::keys::PublicKey,
) -> io::Result<HostKeyVerdict> {
    verify_in(&app_data_dir(), &openssh_files(), host, port, key)
}

fn verify_in(
    directory: &Path,
    openssh: &[PathBuf],
    host: &str,
    port: u16,
    key: &russh::keys::PublicKey,
) -> io::Result<HostKeyVerdict> {
    // OpenSSH's files come first: an `@revoked` entry refuses the key even
    // when Smart Explorer pinned it ("never accepted", sshd(8)).
    let recorded = openssh_verdict_all(openssh, &openssh_host_name(host, port), key)?;
    if matches!(recorded, HostKeyVerdict::Revoked { .. }) {
        return Ok(recorded);
    }
    let label = pin_label(host, port);
    if let Some(pinned) = pinned_fingerprint(&directory.join(STORE_NAME), &label)? {
        return Ok(if pinned == fingerprint(key) {
            HostKeyVerdict::Trusted
        } else {
            HostKeyVerdict::Changed {
                source: STORE_NAME.into(),
            }
        });
    }
    Ok(recorded)
}

/// What OpenSSH's files say about `key` for `name`, across all of them:
/// revoked beats trusted beats changed beats unknown. OpenSSH accepts a key
/// "if any matching line has the proper key", so a stale key of the same type
/// in the user file does not outvote the system file that lists this one.
fn openssh_verdict_all(
    openssh: &[PathBuf],
    name: &str,
    key: &russh::keys::PublicKey,
) -> io::Result<HostKeyVerdict> {
    let mut verdict = HostKeyVerdict::Unknown;
    for path in openssh {
        match openssh_verdict(path, name, key)? {
            HostKeyVerdict::Unknown => {}
            HostKeyVerdict::Trusted => verdict = HostKeyVerdict::Trusted,
            changed @ HostKeyVerdict::Changed { .. } => {
                if verdict == HostKeyVerdict::Unknown {
                    verdict = changed;
                }
            }
            revoked @ HostKeyVerdict::Revoked { .. } => return Ok(revoked),
        }
    }
    Ok(verdict)
}

/// Pins `fingerprint` for `host:port`. An existing different pin stays
/// unless `replace` is set (renewing a legitimately changed key).
pub(super) fn pin(host: &str, port: u16, fingerprint: &str, replace: bool) -> io::Result<()> {
    pin_in(&app_data_dir(), host, port, fingerprint, replace)
}

fn pin_in(
    directory: &Path,
    host: &str,
    port: u16,
    fingerprint: &str,
    replace: bool,
) -> io::Result<()> {
    if !fingerprint.starts_with("SHA256:") || fingerprint.contains(char::is_whitespace) {
        return Err(invalid(
            "host-key fingerprint must be an SHA256: fingerprint",
        ));
    }
    let label = pin_label(host, port);
    if label.contains(char::is_whitespace) {
        return Err(invalid("host name must not contain whitespace"));
    }
    let _lock = lock_store(directory)?;
    let path = directory.join(STORE_NAME);
    let entries = load_known_hosts(&path)?;
    match entries.iter().find(|(host, _)| host == &label) {
        Some((_, existing)) if existing == fingerprint => Ok(()),
        Some(_) if !replace => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "{label} already has a different pinned host key; confirm the new one with \
                 `se connections trust-host-key {label} --replace` or forget the old one first"
            ),
        )),
        Some(_) => {
            let mut kept: Vec<(String, String)> = entries
                .into_iter()
                .filter(|(host, _)| host != &label)
                .collect();
            kept.push((label, fingerprint.to_string()));
            rewrite(&path, &kept)
        }
        None => append(&path, &label, fingerprint),
    }
}

/// Removes the pin of `host:port`; `Ok(false)` when there was none.
pub(super) fn forget(host: &str, port: u16) -> io::Result<bool> {
    forget_in(&app_data_dir(), host, port)
}

fn forget_in(directory: &Path, host: &str, port: u16) -> io::Result<bool> {
    let label = pin_label(host, port);
    let _lock = lock_store(directory)?;
    let path = directory.join(STORE_NAME);
    let entries = load_known_hosts(&path)?;
    let before = entries.len();
    let kept: Vec<(String, String)> = entries
        .into_iter()
        .filter(|(host, _)| host != &label)
        .collect();
    if kept.len() == before {
        return Ok(false);
    }
    rewrite(&path, &kept)?;
    Ok(true)
}

/// Whether Smart Explorer pinned a key for `host:port` (a server known
/// before SHA-1 signatures were dropped may still use them).
pub(super) fn has_pin(host: &str, port: u16) -> bool {
    has_pin_in(&app_data_dir(), host, port)
}

fn has_pin_in(directory: &Path, host: &str, port: u16) -> bool {
    pinned_fingerprint(&directory.join(STORE_NAME), &pin_label(host, port))
        .ok()
        .flatten()
        .is_some()
}

fn pinned_fingerprint(path: &Path, label: &str) -> io::Result<Option<String>> {
    Ok(load_known_hosts(path)?
        .into_iter()
        .find(|(host, _)| host == label)
        .map(|(_, fingerprint)| fingerprint))
}

/// OpenSSH's user and system files, as `ssh` reads them by default.
fn openssh_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Some(home) = crate::support_dirs::home_dir() {
        files.push(home.join(".ssh").join("known_hosts"));
    }
    super::system_known_hosts::push_system_known_hosts(&mut files);
    files
}

fn openssh_verdict(
    path: &Path,
    name: &str,
    key: &russh::keys::PublicKey,
) -> io::Result<HostKeyVerdict> {
    // `ssh` follows a link such as a dotfiles-managed `~/.ssh/known_hosts`;
    // anything that is not a regular file (opening a FIFO without a writer
    // would block for good) cannot vouch for a key.
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) | Err(_) => return Ok(HostKeyVerdict::Unknown),
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(_) => return Ok(HostKeyVerdict::Unknown),
    };
    let metadata = match file.metadata() {
        Ok(metadata) => metadata,
        Err(_) => return Ok(HostKeyVerdict::Unknown),
    };
    if !metadata.file_type().is_file() {
        return Ok(HostKeyVerdict::Unknown);
    }
    if metadata.len() > MAX_OPENSSH_REVOKED_SCAN_BYTES {
        return Err(invalid(
            "OpenSSH known_hosts file exceeds 64 MiB revocation scan limit",
        ));
    }
    let source = path.display().to_string();
    let mut reader = BufReader::new(file);
    let mut offset = 0u64;
    let mut verdict = HostKeyVerdict::Unknown;
    let mut line_buf = Vec::new();
    loop {
        line_buf.clear();
        let (consumed, overlong) = match read_bounded_line(&mut reader, &mut line_buf) {
            Ok(step) => step,
            Err(_) => return Ok(HostKeyVerdict::Unknown),
        };
        if consumed == 0 {
            break;
        }
        offset = offset.saturating_add(consumed);
        if offset > MAX_OPENSSH_REVOKED_SCAN_BYTES {
            return Err(invalid(
                "OpenSSH known_hosts file exceeds 64 MiB revocation scan limit",
            ));
        }
        if overlong {
            continue;
        }
        let line = String::from_utf8_lossy(&line_buf);
        let Some(entry) = parse_known_hosts_line(&line) else {
            continue;
        };
        if !entry.revoked && offset > MAX_KNOWN_HOSTS_BYTES {
            // Positive vouching stops at 1 MiB, while `@revoked` entries are
            // enforced across the whole file up to the 64 MiB safety limit.
            continue;
        }
        if !patterns_match(entry.patterns, name) {
            continue;
        }
        let Ok(recorded) = russh::keys::parse_public_key_base64(entry.key_base64) else {
            continue;
        };
        let same_key = recorded.key_data() == key.key_data();
        if entry.revoked {
            if same_key {
                return Ok(HostKeyVerdict::Revoked { source });
            }
            continue;
        }
        if same_key {
            verdict = HostKeyVerdict::Trusted;
        } else if recorded.algorithm() == key.algorithm() && verdict != HostKeyVerdict::Trusted {
            verdict = HostKeyVerdict::Changed {
                source: source.clone(),
            };
        }
    }
    Ok(verdict)
}

fn read_bounded_line(
    reader: &mut impl BufRead,
    out: &mut Vec<u8>,
) -> io::Result<(u64, bool)> {
    let mut consumed = 0u64;
    let mut overlong = false;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok((consumed, overlong));
        }
        if let Some(newline) = available.iter().position(|&b| b == b'\n') {
            let take = newline + 1;
            if !overlong && out.len() + take <= MAX_OPENSSH_LINE_BYTES {
                out.extend_from_slice(&available[..take]);
            } else {
                overlong = true;
            }
            reader.consume(take);
            consumed = consumed.saturating_add(take as u64);
            return Ok((consumed, overlong));
        }
        let chunk_len = available.len();
        if !overlong && out.len() + chunk_len <= MAX_OPENSSH_LINE_BYTES {
            out.extend_from_slice(available);
        } else {
            overlong = true;
            out.clear();
        }
        reader.consume(chunk_len);
        consumed = consumed.saturating_add(chunk_len as u64);
    }
}

fn lock_store(directory: &Path) -> io::Result<File> {
    crate::support_dirs::ensure_private_dir(directory)?;
    let lock_path = directory.join(LOCK_NAME);
    reject_non_regular_if_present(&lock_path, "SFTP host-key lock")?;
    let lock = crate::support_dirs::open_private_lock(&lock_path)?;
    lock.lock()?;
    Ok(lock)
}

fn append(path: &Path, label: &str, fingerprint: &str) -> io::Result<()> {
    reject_non_regular_if_present(path, "SFTP known-hosts file")?;
    let mut bytes = match open_existing_regular(path)? {
        Some(mut existing) => {
            let len = existing.metadata()?.len();
            if len > MAX_KNOWN_HOSTS_BYTES {
                return Err(invalid("SFTP known-hosts file exceeds its 1 MiB limit"));
            }
            let mut buf = Vec::with_capacity(usize::try_from(len).unwrap_or(0) + 128);
            existing.read_to_end(&mut buf)?;
            if !buf.is_empty() && !buf.ends_with(b"\n") {
                buf.push(b'\n');
            }
            buf
        }
        None => Vec::new(),
    };
    bytes.extend_from_slice(format!("{label} {fingerprint}\n").as_bytes());
    crate::support_dirs::write_private_atomic(path, &bytes)
}

fn rewrite(path: &Path, entries: &[(String, String)]) -> io::Result<()> {
    reject_non_regular_if_present(path, "SFTP known-hosts file")?;
    let mut bytes = Vec::new();
    for (host, fingerprint) in entries {
        bytes.extend_from_slice(format!("{host} {fingerprint}\n").as_bytes());
    }
    crate::support_dirs::write_private_atomic(path, &bytes)
}

fn load_known_hosts(path: &Path) -> io::Result<Vec<(String, String)>> {
    let mut file = match open_existing_regular(path)? {
        Some(file) => file,
        None => return Ok(Vec::new()),
    };
    let metadata = file.metadata()?;
    if metadata.len() > MAX_KNOWN_HOSTS_BYTES {
        return Err(invalid("SFTP known-hosts file exceeds its 1 MiB limit"));
    }
    let capacity = usize::try_from(metadata.len())
        .map_err(|_| invalid("SFTP known-hosts length does not fit this platform"))?;
    let mut bytes = Vec::with_capacity(capacity);
    Read::by_ref(&mut file)
        .take(MAX_KNOWN_HOSTS_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_KNOWN_HOSTS_BYTES {
        return Err(invalid("SFTP known-hosts file exceeds its 1 MiB limit"));
    }
    let text = String::from_utf8(bytes)
        .map_err(|_| invalid("SFTP known-hosts file is not valid UTF-8"))?;
    let mut entries: Vec<(String, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 2 {
            return Err(invalid(format!(
                "invalid SFTP known-host entry on line {}",
                index + 1
            )));
        }
        if let Some((_, previous)) = entries.iter().find(|(host, _)| host == fields[0]) {
            if previous != fields[1] {
                return Err(invalid(format!(
                    "conflicting SFTP host keys for {}",
                    fields[0]
                )));
            }
            continue;
        }
        entries.push((fields[0].to_string(), fields[1].to_string()));
    }
    Ok(entries)
}

fn open_existing_regular(path: &Path) -> io::Result<Option<File>> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(permission("SFTP known-hosts file is not a regular file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }
    let file = File::open(path)?;
    validate_regular_file(&file, "SFTP known-hosts file")?;
    Ok(Some(file))
}

fn reject_non_regular_if_present(path: &Path, label: &str) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(()),
        Ok(_) => Err(permission(format!("{label} is not a regular file"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn validate_regular_file(file: &File, label: &str) -> io::Result<()> {
    if file.metadata()?.file_type().is_file() {
        Ok(())
    } else {
        Err(permission(format!("{label} is not a regular file")))
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn permission(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message.into())
}

#[cfg(test)]
#[path = "known_hosts_tests.rs"]
mod tests;
