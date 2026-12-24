use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

#[path = "get_tree.rs"]
mod get_tree;

pub use get_tree::{
    collect_local_tree, finish_local_tree_file, handle_get_tree, open_local_tree_file,
    LocalTreeEntry,
};

use super::promotion::{ensure_destination_parent_plain, promote_staged_replace};
use super::session::{emit, Inbound, Sink};
use super::{Frame, CHUNK};

const STAGE_ATTEMPTS: u32 = 16;
const COPY_BLOCK: u64 = 8 * 1024 * 1024;

/// Read a file `[offset, offset+len)` (len 0 = to EOF) -> `Data`* then `End`.
pub fn handle_read(
    sink: &Sink,
    id: u64,
    path: &str,
    offset: u64,
    len: u64,
    cancel: &AtomicBool,
) -> io::Result<()> {
    // Never waits on a FIFO, never reads a device (links are followed).
    let mut f = super::local_platform::open_regular_file(Path::new(path))?;
    if offset > 0 {
        f.seek(SeekFrom::Start(offset))?;
    }
    let mut remaining = if len == 0 { u64::MAX } else { len };
    let mut buf = vec![0u8; CHUNK];
    while remaining > 0 {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let want = remaining.min(buf.len() as u64) as usize;
        let n = f.read(&mut buf[..want])?;
        if n == 0 {
            break;
        }
        emit(sink, id, &Frame::Data(buf[..n].to_vec()))?;
        remaining -= n as u64;
    }
    emit(sink, id, &Frame::End)
}

/// Receive a byte stream (`Data`* `End`) into `path` via a temp + atomic rename.
pub fn handle_write(
    sink: &Sink,
    id: u64,
    path: &str,
    inbound: &dyn Inbound,
    cancel: &AtomicBool,
    promote: fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let (tmp, mut f) = create_staged_file(path, "write", id)?;
    if let Err(error) = emit(sink, id, &Frame::Progress { done: 0, total: 0 }) {
        drop(f);
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    let transfer = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err(io::Error::new(io::ErrorKind::Interrupted, "upload aborted"));
        }
        match inbound.recv_timeout(Duration::from_millis(100)) {
            Ok(Frame::Data(d)) if d.len() <= CHUNK => {
                if let Err(error) = f.write_all(&d) {
                    break Err(error);
                }
            }
            Ok(Frame::Data(_)) => {
                break Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "upload data frame exceeds the protocol chunk limit",
                ));
            }
            Ok(Frame::End) => {
                if cancel.load(Ordering::Relaxed) {
                    break Err(io::Error::new(io::ErrorKind::Interrupted, "upload aborted"));
                }
                break Ok(());
            }
            Ok(_) => {
                break Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unexpected frame in upload stream",
                ));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                break Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "upload aborted",
                ));
            }
        }
    };
    let transfer = transfer.and_then(|()| {
        if cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "upload aborted"));
        }
        f.sync_all()
    });
    drop(f);
    if let Err(error) = transfer {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io::Error::new(io::ErrorKind::Interrupted, "upload aborted"));
    }
    if let Err(error) = promote(&tmp, Path::new(path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    emit(sink, id, &Frame::Ok)
}

pub fn copy_file_safe(source: &str, destination: &str, id: u64) -> io::Result<u64> {
    copy_file_safe_cancellable(source, destination, id, &AtomicBool::new(false))
}

pub fn copy_file_safe_cancellable(
    source: &str,
    destination: &str,
    id: u64,
    cancel: &AtomicBool,
) -> io::Result<u64> {
    let canceled = || io::Error::new(io::ErrorKind::Interrupted, "agent copy canceled");
    if cancel.load(Ordering::Relaxed) {
        return Err(canceled());
    }
    let (staged, mut writer) = create_staged_file(destination, "copy", id)?;
    let copied = (|| {
        let mut reader = std::fs::File::open(source)?;
        let mut total = 0u64;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(canceled());
            }
            let block = io::copy(&mut (&mut reader).take(COPY_BLOCK), &mut writer)?;
            if block == 0 {
                break;
            }
            total = total
                .checked_add(block)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "copy size overflow"))?;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(canceled());
        }
        writer.sync_all()?;
        Ok(total)
    })();
    drop(writer);
    let result = copied.and_then(|copied| {
        if cancel.load(Ordering::Relaxed) {
            return Err(canceled());
        }
        promote_staged_replace(&staged, Path::new(destination))?;
        Ok(copied)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    result
}

pub fn create_staged_file(
    destination: &str,
    purpose: &str,
    _id: u64,
) -> io::Result<(std::path::PathBuf, std::fs::File)> {
    ensure_destination_parent_plain(Path::new(destination))?;
    let split = destination.rfind(['/', '\\']).map_or(0, |index| index + 1);
    let (parent, name) = destination.split_at(split);
    if name.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "staged destination has no file name",
        ));
    }
    for _ in 0..STAGE_ATTEMPTS {
        let mut bytes = [0u8; 8];
        getrandom::getrandom(&mut bytes).map_err(|error| {
            io::Error::other(format!("random source for agent stage failed: {error}"))
        })?;
        let tail = format!(".se-agent-{purpose}-{:016x}", u64::from_le_bytes(bytes));
        let path = std::path::PathBuf::from(format!(
            "{parent}{}",
            crate::vfs::fit_stage_name("", name, &tail)
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => {
                if let Err(error) = super::local_platform::secure_staging_file(&file) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(error);
                }
                return Ok((path, file));
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate agent staged file",
    ))
}

pub fn remove_path(path: &str, recursive: bool) -> io::Result<()> {
    let md = std::fs::symlink_metadata(path)?;
    if md.is_dir() {
        if recursive {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_dir(path)
        }
    } else {
        std::fs::remove_file(path)
    }
}

#[cfg(test)]
mod tree_tests {
    use super::collect_local_tree;
    use std::sync::atomic::AtomicBool;

    #[cfg(unix)]
    #[test]
    fn local_tree_preflight_rejects_links_and_literal_backslashes() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!(
            "se-agent-source-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join(r"literal\name"), b"x").unwrap();
        assert!(collect_local_tree(&root, &AtomicBool::new(false)).is_err());
        std::fs::remove_file(root.join(r"literal\name")).unwrap();
        symlink("missing", root.join("link")).unwrap();
        assert!(collect_local_tree(&root, &AtomicBool::new(false)).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
