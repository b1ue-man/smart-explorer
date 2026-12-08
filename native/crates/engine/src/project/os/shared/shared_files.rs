//! The signed project files inside a project folder (plan C1 „Signierte
//! Projektdateien“, C4, C5): `.se-project/project.json` (hub),
//! `.se-project/member.json` and `.se-project/state/<X>.json` (member X),
//! `.se-project/state/hub/<X>.json` and `.se-project/state/hub/heartbeat.json`
//! (hub). Every function works through a `vfs::Backend`, so the same code
//! reads and writes this device's folder and another device's folder over
//! Share. Reading checks place, signature and sequence number ([`check`]);
//! a file of one kind at the place of another fails.
use std::cmp::Ordering;
use std::io::{self, Read, Write};
use std::sync::mpsc;
use std::time::Duration;

use serde::{de::DeserializeOwned, Serialize};

use super::signed_io::{self, ProjectKeys};
use crate::project::core::files::FileKind;
use crate::project::core::signed::SignedFile;
use crate::project::core::types::{
    HEARTBEAT_FILE, HUB_DIR, MEMBER_FILE, PROJECT_DIR, SHARED_FILE, STATE_DIR,
};
use crate::project::core::work::WorkFile;
use crate::vfs::{Backend, BackendHandle};

/// Read limit of one project file.
const MAX_SHARED_BYTES: u64 = 1024 * 1024;

/// `base` joined with the `/`-separated `relative` (empty = `base`).
pub fn join(base: &str, relative: &str) -> String {
    if relative.is_empty() {
        return base.to_string();
    }
    let base = base.trim_end_matches(['/', '\\']);
    format!("{base}/{}", relative.trim_start_matches('/'))
}

fn data_path(root: &str, parts: &[&str]) -> String {
    let mut path = join(root, PROJECT_DIR);
    for part in parts {
        path = join(&path, part);
    }
    path
}

/// A device ID as a file name: only `[A-Za-z0-9_-]`, anything else as `_`.
pub fn device_file_name(device_id: &str) -> String {
    let safe: String = device_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(96)
        .collect();
    format!("{safe}.json")
}

/// `.se-project/project.json` in the folder `root`.
pub fn shared_path(root: &str) -> String {
    data_path(root, &[SHARED_FILE])
}

/// `.se-project/member.json`.
pub fn member_path(root: &str) -> String {
    data_path(root, &[MEMBER_FILE])
}

/// `.se-project/state/<device>.json`.
pub fn state_path(root: &str, device_id: &str) -> String {
    data_path(root, &[STATE_DIR, &device_file_name(device_id)])
}

/// `.se-project/state/hub/<member>.json`.
pub fn reply_path(root: &str, member_id: &str) -> String {
    data_path(root, &[STATE_DIR, HUB_DIR, &device_file_name(member_id)])
}

/// `.se-project/state/hub/heartbeat.json`.
pub fn heartbeat_path(root: &str) -> String {
    data_path(root, &[STATE_DIR, HUB_DIR, HEARTBEAT_FILE])
}

/// The signed file at `path`; `None` when there is none.
pub fn read_signed(backend: &dyn Backend, path: &str) -> io::Result<Option<SignedFile>> {
    let mut reader = match backend.open_read(path) {
        Ok(reader) => reader,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    reader
        .by_ref()
        .take(MAX_SHARED_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SHARED_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{path} ist größer als 1 MiB"),
        ));
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{path}: {error}")))
}

/// [`read_signed`] with a time limit (C4 „Lauf eines Mitgliedspaars“
/// Schritt 1: 3 s); a read that does not finish in time is left to end on
/// its own and reported as `Err`.
pub fn read_signed_within(
    backend: BackendHandle,
    path: &str,
    wait: Duration,
) -> Result<Option<SignedFile>, String> {
    read_in_time(backend, path, wait)?.map_err(|error| error.to_string())
}

/// [`read_signed`] with a time limit that keeps the read's own error: the
/// outer `Err` says only that no answer came within `wait` (C9 „nur kurze
/// Schritte“), the inner one is what [`read_signed`] returned.
pub fn read_in_time(
    backend: BackendHandle,
    path: &str,
    wait: Duration,
) -> Result<io::Result<Option<SignedFile>>, String> {
    let (send, receive) = mpsc::channel();
    let owned = path.to_owned();
    std::thread::Builder::new()
        .name("se-project-read".into())
        .spawn(move || {
            // The receiver may be gone after the time limit.
            let _ = send.send(read_signed(backend.as_ref(), &owned));
        })
        .map_err(|error| format!("Lesefaden nicht startbar: {error}"))?;
    match receive.recv_timeout(wait) {
        Ok(read) => Ok(read),
        Err(mpsc::RecvTimeoutError::Timeout) => {
            Err(format!("keine Antwort binnen {} s", wait.as_secs()))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err("Lesefaden ohne Ergebnis beendet".into()),
    }
}

/// Writes `file` to `path` through a stage next to it, then replaces.
pub fn write_signed(backend: &dyn Backend, path: &str, file: &SignedFile) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(file).map_err(io::Error::other)?;
    let parent = match path.rfind('/') {
        Some(at) => &path[..at],
        None => "",
    };
    if !parent.is_empty() {
        backend.mkdir_all(parent)?;
    }
    let mut nonce = [0u8; 8];
    getrandom::getrandom(&mut nonce).map_err(|error| io::Error::other(error.to_string()))?;
    let nonce: String = nonce.iter().map(|byte| format!("{byte:02x}")).collect();
    let stage = format!("{path}.se-stage-{nonce}");
    let written = (|| {
        let mut writer = backend.open_write_new(&stage)?;
        writer.write_all(&bytes)?;
        writer.flush()
    })();
    if let Err(error) = written {
        let _ = backend.remove_file(&stage);
        return Err(error);
    }
    let replaced = if backend.rename_overwrites() {
        backend.rename(&stage, path)
    } else {
        match backend.remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                let _ = backend.remove_file(&stage);
                return Err(error);
            }
        }
        backend.rename(&stage, path)
    };
    if replaced.is_err() {
        let _ = backend.remove_file(&stage);
    }
    replaced
}

/// Signs `payload` as a file of `kind` for `recipient` and writes it to
/// `path`. `seq` comes from [`WorkFile::next_seq`] under the store lock.
#[allow(clippy::too_many_arguments)]
pub fn publish<T: Serialize>(
    backend: &dyn Backend,
    path: &str,
    keys: &dyn ProjectKeys,
    project_id: &str,
    kind: FileKind,
    recipient: &str,
    seq: i64,
    now_ms: i64,
    payload: &T,
) -> Result<(), String> {
    let file = signed_io::seal(keys, project_id, kind, recipient, seq, now_ms, payload)?;
    write_signed(backend, path, &file).map_err(|error| format!("{path}: {error}"))
}

/// What reading one signed file gave (C1, C5 „Folgenummern“).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked<T> {
    /// No file at the place.
    Missing,
    /// A valid file with a sequence number greater than the last processed
    /// one; the caller marks it processed.
    New { seq: i64, value: T },
    /// The last processed file again (same sequence number, valid
    /// signature): its content still holds, no message.
    Unchanged { seq: i64, value: T },
    /// Refused (place, signature, smaller sequence number, unreadable):
    /// shown in `status` as „ungültige Projektdatei <Ort>: <Grund>“.
    Refused(String),
}

impl<T> Checked<T> {
    /// The sequence number and content of a valid file, new or unchanged.
    pub fn valid(self) -> Option<(i64, T)> {
        match self {
            Checked::New { seq, value } | Checked::Unchanged { seq, value } => Some((seq, value)),
            Checked::Missing | Checked::Refused(_) => None,
        }
    }

    /// The text `status` shows for a refused file at `place`.
    pub fn refusal(&self, place: &str) -> Option<String> {
        match self {
            Checked::Refused(reason) => Some(format!("ungültige Projektdatei {place}: {reason}")),
            _ => None,
        }
    }
}

/// Checks `file` (read from one place) as a file of `kind` from `sender` in
/// project `project_id` for this device, and its sequence number against
/// the last one `work` processed of this sender and kind.
pub fn check<T: DeserializeOwned>(
    keys: &dyn ProjectKeys,
    file: Option<SignedFile>,
    project_id: &str,
    kind: FileKind,
    sender: &str,
    work: &WorkFile,
) -> Checked<T> {
    let Some(file) = file else {
        return Checked::Missing;
    };
    let value = match signed_io::open::<T>(keys, &file, project_id, kind, sender) {
        Ok(value) => value,
        Err(reason) => return Checked::Refused(reason),
    };
    match work.seq_order(sender, kind.name(), file.seq) {
        Ordering::Greater => Checked::New {
            seq: file.seq,
            value,
        },
        Ordering::Equal => Checked::Unchanged {
            seq: file.seq,
            value,
        },
        Ordering::Less => Checked::Refused(format!(
            "Folgenummer {} kleiner als die zuletzt verarbeitete",
            file.seq
        )),
    }
}

/// [`read_signed`] and [`check`] in one; a read error is a refusal.
pub fn read_checked<T: DeserializeOwned>(
    backend: &dyn Backend,
    path: &str,
    keys: &dyn ProjectKeys,
    project_id: &str,
    kind: FileKind,
    sender: &str,
    work: &WorkFile,
) -> Checked<T> {
    checked(
        keys,
        read_signed(backend, path),
        project_id,
        kind,
        sender,
        work,
    )
}

/// [`check`] of a read already done; a read error is a refusal (as in
/// [`read_checked`]).
pub fn checked<T: DeserializeOwned>(
    keys: &dyn ProjectKeys,
    read: io::Result<Option<SignedFile>>,
    project_id: &str,
    kind: FileKind,
    sender: &str,
    work: &WorkFile,
) -> Checked<T> {
    match read {
        Ok(file) => check(keys, file, project_id, kind, sender, work),
        Err(error) => Checked::Refused(error.to_string()),
    }
}

#[cfg(test)]
#[path = "shared_files_tests.rs"]
mod tests;
