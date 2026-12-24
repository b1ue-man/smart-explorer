//! `conn.forgetHostKey`: removes every matching `(host, port)` entry from the
//! SFTP host-key store (`known_hosts_sftp.txt`) — including `host`, `host:port`,
//! OpenSSH `[host]:port`, IPv6 `[addr]`/`[addr]:port`, and comma-separated host
//! lists — under the same lock file the SFTP client takes, and drops pooled
//! sessions and `SeDocumentsProvider` engines for that host/port so the next
//! connect asks for confirmation again (`R2-4-006`).
//! `conn.trustHostKey`: pins the unknown key named in a `host_key_unknown`
//! error after the person confirmed it, only if the server still presents
//! exactly that fingerprint.
use std::fs::OpenOptions;
use std::io::{self, Read, Write};
use std::path::Path;

use serde_json::{json, Value};

use super::args::{io_error, str_arg};
use super::connections::find;
use crate::creds::Protocol;
use crate::mobile::{ApiError, Runtime};

const STORE_NAME: &str = "known_hosts_sftp.txt";
const LOCK_NAME: &str = "known_hosts_sftp.lock";
const MAX_STORE_BYTES: u64 = 1024 * 1024;
const DEFAULT_SSH_PORT: u16 = 22;

pub(super) fn trust(args: &Value) -> Result<Value, ApiError> {
    let key = crate::sftp::unknown_host_key(str_arg(args, "message")?)
        .ok_or_else(|| ApiError::invalid("Die Meldung nennt keinen unbekannten Hostschlüssel."))?;
    let pinned = crate::sftp::trust_host_key(&key.host, key.port, &key.fingerprint, false)
        .map_err(|error| io_error("Hostschlüssel speichern", error))?;
    Ok(json!({
        "host": pinned.host,
        "port": pinned.port,
        "algorithm": pinned.algorithm,
        "fingerprint": pinned.fingerprint,
    }))
}

pub(super) fn forget(rt: &Runtime, args: &Value) -> Result<Value, ApiError> {
    let connection = find(str_arg(args, "id")?)?;
    if connection.protocol != Protocol::Sftp {
        return Err(ApiError::new(
            "unsupported",
            "Hostschlüssel gibt es nur bei SFTP-Verbindungen.",
        ));
    }
    let removed = forget_host_port_in(
        &crate::support_dirs::app_data_dir(),
        &connection.host,
        connection.port,
    )
    .map_err(|error| io_error("Hostschlüssel vergessen", error))?;
    evict_matching_sftp_sessions(rt, &connection);
    Ok(json!({ "removed": removed }))
}

fn evict_matching_sftp_sessions(rt: &Runtime, target: &crate::creds::SavedConnection) {
    let target_host = normalize_host(&target.host);
    let target_port = if target.port == 0 {
        DEFAULT_SSH_PORT
    } else {
        target.port
    };
    let mut matching = vec![target.clone()];
    if let Ok(saved) = crate::creds::load_connections_checked() {
        for candidate in saved {
            if candidate.protocol == Protocol::Sftp
                && normalize_host(&candidate.host) == target_host
                && (if candidate.port == 0 {
                    DEFAULT_SSH_PORT
                } else {
                    candidate.port
                }) == target_port
                && candidate.account() != target.account()
            {
                matching.push(candidate);
            }
        }
    }
    for conn in matching {
        let scope = crate::connect::RemovedEndpointScope::for_saved_connection(&conn);
        rt.drop_backends(&|key| scope.matches_key(key));
        super::sync_conflicts::forget_matching(&|location| scope.matches_key(location));
        super::sync_versions::forget_matching(&|location| scope.matches_key(location));
        super::docs_revoke::withdraw_connection(&conn.account());
    }
}

/// Returns whether an entry matching `host_port` (e.g. `"nas:22"`, `"[::1]:2222"`) was removed.
pub(super) fn forget_in(dir: &Path, host_port: &str) -> io::Result<bool> {
    let (host, port) = parse_host_port(host_port).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Ungültiger SFTP-Hosteintrag")
    })?;
    forget_host_port_in(dir, &host, port)
}

pub(super) fn forget_host_port_in(dir: &Path, host: &str, port: u16) -> io::Result<bool> {
    let target_host = normalize_host(host);
    if target_host.is_empty() {
        return Ok(false);
    }
    let target_port = if port == 0 { DEFAULT_SSH_PORT } else { port };
    let store = dir.join(STORE_NAME);
    let lock_path = dir.join(LOCK_NAME);
    require_regular_if_present(&lock_path)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)?;
    lock.lock()?;
    match std::fs::symlink_metadata(&store) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(not_regular()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&store)?
        .take(MAX_STORE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_STORE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "SFTP known-hosts file exceeds its 1 MiB limit",
        ));
    }
    let text = String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "SFTP known-hosts file is not valid UTF-8",
        )
    })?;
    let (body, changed) = rewrite_known_hosts(&text, &target_host, target_port);
    if !changed {
        return Ok(false);
    }
    let staged = dir.join(format!("{STORE_NAME}.forget"));
    // A leftover from an interrupted run is replaced; never follow a link.
    match std::fs::remove_file(&staged) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)?;
    file.write_all(body.as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&staged, &store)?;
    Ok(true)
}

fn normalize_host(raw: &str) -> String {
    let trimmed = raw.trim();
    let unbracketed = trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(trimmed);
    unbracketed.trim().to_ascii_lowercase()
}

fn parse_host_port(token: &str) -> Option<(String, u16)> {
    let trimmed = token.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with("|1|") {
        return None;
    }
    if let Some(after_open) = trimmed.strip_prefix('[') {
        let (inside, rest) = after_open.split_once(']')?;
        let host = normalize_host(inside);
        if host.is_empty() {
            return None;
        }
        if rest.is_empty() {
            return Some((host, DEFAULT_SSH_PORT));
        }
        let port = rest.strip_prefix(':')?.parse::<u16>().ok().filter(|p| *p > 0)?;
        return Some((host, port));
    }
    if trimmed.matches(':').count() == 1 {
        if let Some((h, p)) = trimmed.rsplit_once(':') {
            if let Ok(port) = p.parse::<u16>() {
                if port > 0 && !h.is_empty() {
                    return Some((normalize_host(h), port));
                }
            }
        }
    }
    Some((normalize_host(trimmed), DEFAULT_SSH_PORT))
}

fn rewrite_known_hosts(text: &str, target_host: &str, target_port: u16) -> (String, bool) {
    let mut kept = Vec::new();
    let mut changed = false;
    for line in text.lines() {
        let trimmed_start = line.trim_start();
        if trimmed_start.is_empty()
            || trimmed_start.starts_with('#')
            || trimmed_start.starts_with('@')
        {
            kept.push(line.to_string());
            continue;
        }
        let lead_len = line.len() - trimmed_start.len();
        let host_len = trimmed_start
            .find(char::is_whitespace)
            .unwrap_or(trimmed_start.len());
        let host_field = &trimmed_start[..host_len];
        let suffix = &trimmed_start[host_len..];
        let mut remaining = Vec::new();
        let mut positive_remaining = 0usize;
        let mut line_changed = false;
        for token in host_field.split(',') {
            let matched = parse_host_port(token)
                .is_some_and(|(h, p)| h == target_host && p == target_port);
            if matched {
                line_changed = true;
            } else {
                if !token.trim().is_empty() && !token.trim_start().starts_with('!') {
                    positive_remaining += 1;
                }
                remaining.push(token);
            }
        }
        if !line_changed {
            kept.push(line.to_string());
        } else {
            changed = true;
            if positive_remaining > 0 {
                let prefix = &line[..lead_len];
                kept.push(format!("{prefix}{}{suffix}", remaining.join(",")));
            }
        }
    }
    let mut body = kept.join("\n");
    if !body.is_empty() {
        body.push('\n');
    }
    (body, changed)
}

fn require_regular_if_present(path: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(()),
        Ok(_) => Err(not_regular()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn not_regular() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "SFTP host-key store is not a regular file",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luecken_task_trust_host_key_needs_a_message_that_names_an_unknown_key() {
        // None of these reaches the network: the key is parsed first.
        assert!(trust(&json!({})).is_err());
        assert!(trust(&json!({"message": "SFTP host key changed for x:22"})).is_err());
        assert!(trust(&json!({
            "message": "[se-host-key-unknown host=x port=22 type=ssh-ed25519 fp=MD5:00]"
        }))
        .is_err());
        assert!(trust(&json!({
            "message": "[se-host-key-unknown host= port=22 type=ssh-ed25519 fp=SHA256:aa]"
        }))
        .is_err());
    }

    #[test]
    fn review_r2_4_006_forget_host_key_matches_openssh_brackets_ipv6_and_comma_lists() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = dir.path().join(STORE_NAME);
        let initial = concat!(
            "# comment line stays\n",
            "@revoked [nas.local]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIrevoked\n",
            "[NAS.local]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAInas2222\n",
            "nas.local ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAInas22\n",
            "alias.local,[2001:db8::1]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIshared\n",
            "[2001:db8::2] ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIipv6default\n",
        );
        std::fs::write(&store, initial).expect("seed known_hosts");

        assert!(forget_host_port_in(dir.path(), "nas.local", 2222).expect("remove [nas]:2222"));
        assert!(!forget_host_port_in(dir.path(), "nas.local", 2222).expect("idempotent"));
        let after_first = std::fs::read_to_string(&store).expect("read after first");
        assert!(after_first.contains("# comment line stays"));
        assert!(after_first.contains("@revoked [nas.local]:2222"));
        assert!(!after_first.contains("AAAAC3NzaC1lZDI1NTE5AAAAInas2222"));
        assert!(after_first.contains("nas.local ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAInas22"));

        // Bracketed or bare IPv6 with non-default port inside a comma-separated list retains `alias.local`.
        assert!(
            forget_host_port_in(dir.path(), "[2001:DB8::1]", 2222).expect("remove comma ipv6:2222")
        );
        let after_comma = std::fs::read_to_string(&store).expect("read after comma");
        assert!(after_comma.contains("alias.local ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIshared"));
        assert!(!after_comma.contains("[2001:db8::1]:2222"));

        // Default port 22 matches `[2001:db8::2]` and bare `nas.local`.
        assert!(forget_host_port_in(dir.path(), "2001:db8::2", 22).expect("remove ipv6 port 22"));
        assert!(forget_in(dir.path(), "nas.local:22").expect("remove bare host port 22"));
        let final_text = std::fs::read_to_string(&store).expect("read final");
        assert!(!final_text.contains("AAAAC3NzaC1lZDI1NTE5AAAAIipv6default"));
        assert!(!final_text.contains("AAAAC3NzaC1lZDI1NTE5AAAAInas22"));
        assert!(final_text.contains("alias.local ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIshared"));
    }
}
