//! [`TextSource`] over a `vfs::Backend` path, so remote files are shown
//! without downloading them whole. Backends with range reads answer each
//! read with one range request; small reads go through one cached 256 KiB
//! block (scrolling reads neighbouring lines). Backends without range reads
//! keep one open stream and skip forward, reopening only to go back.
use std::io::{self, Read};
use std::sync::{Mutex, PoisonError};

use crate::textview::TextSource;
use crate::vfs::BackendHandle;

type ReadStream = Box<dyn Read + Send>;

const BLOCK: u64 = 256 * 1024;

/// A file of a backend as random-access bytes.
pub struct VfsSource {
    backend: BackendHandle,
    path: String,
    id: Option<String>,
    len: u64,
    ranged: bool,
    stream: Mutex<Option<(u64, ReadStream)>>,
    block: Mutex<Option<(u64, Vec<u8>)>>,
}

impl VfsSource {
    /// Looks up `path` (its length and backend id); folders, links to
    /// nothing and special files are refused.
    pub fn open(backend: BackendHandle, path: &str) -> io::Result<Self> {
        let meta = backend.stat(path)?;
        if meta.is_dir || meta.special {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{path} ist keine Datei"),
            ));
        }
        let ranged = backend.supports_range_reads(path);
        Ok(Self {
            backend,
            path: path.to_string(),
            id: meta.id,
            len: meta.size,
            ranged,
            stream: Mutex::new(None),
            block: Mutex::new(None),
        })
    }

    fn read_raw(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        if self.ranged {
            if let Some(mut reader) = self.backend.open_read_range(
                &self.path,
                self.id.as_deref(),
                offset,
                buf.len() as u64,
            )? {
                return read_fully(&mut reader, buf);
            }
        }
        let mut guard = self.stream.lock().unwrap_or_else(PoisonError::into_inner);
        read_stream(&mut guard, offset, buf, || self.open_stream(offset))
    }

    fn open_stream(&self, offset: u64) -> io::Result<(u64, ReadStream)> {
        if let Some(reader) = self
            .backend
            .open_read_at(&self.path, self.id.as_deref(), offset)?
        {
            return Ok((offset, reader));
        }
        Ok((0, self.backend.open_read(&self.path)?))
    }
}

impl TextSource for VfsSource {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        if offset >= self.len || buf.is_empty() {
            return Ok(0);
        }
        if buf.len() as u64 >= BLOCK {
            let wanted = (self.len - offset).min(buf.len() as u64) as usize;
            return self.read_raw(offset, &mut buf[..wanted]);
        }
        let start = offset / BLOCK * BLOCK;
        let mut cached = self.block.lock().unwrap_or_else(PoisonError::into_inner);
        if cached.as_ref().map(|(s, _)| *s) != Some(start) {
            let size = BLOCK.min(self.len - start) as usize;
            let mut block = vec![0u8; size];
            *cached = None;
            self.read_raw(start, &mut block)?;
            *cached = Some((start, block));
        }
        let Some((_, block)) = cached.as_ref() else {
            return Ok(0);
        };
        let from = (offset - start) as usize;
        if from >= block.len() {
            return Ok(0);
        }
        let n = buf.len().min(block.len() - from);
        buf[..n].copy_from_slice(&block[from..from + n]);
        Ok(n)
    }
}

// Take ownership before either operation: even an Err can mean that
// the underlying reader advanced. Only put a known cursor back.
fn read_stream(
    slot: &mut Option<(u64, ReadStream)>,
    offset: u64,
    buf: &mut [u8],
    open: impl FnOnce() -> io::Result<(u64, ReadStream)>,
) -> io::Result<usize> {
    let (pos, mut reader) = match slot.take() {
        Some(stream) if stream.0 <= offset => stream,
        _ => open()?,
    };
    let skip = offset - pos;
    if skip > 0 && io::copy(&mut reader.by_ref().take(skip), &mut io::sink())? != skip {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let n = read_fully(&mut reader, buf)?;
    *slot = Some((offset + n as u64, reader));
    Ok(n)
}

fn read_fully(reader: &mut dyn Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => filled += n,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Partial(bool);

    impl Read for Partial {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                return Err(io::Error::other("connection reset"));
            }
            self.0 = true;
            buf[0] = b'x';
            Ok(1)
        }
    }

    #[test]
    fn textview_task_stream_error_discards_partial_read_and_skip_offsets() {
        for offset in [0, 3] {
            let mut slot: Option<(u64, ReadStream)> = Some((0, Box::new(Partial(false))));
            let mut buf = [0; 2];
            assert!(read_stream(&mut slot, offset, &mut buf, || unreachable!()).is_err());
            assert!(slot.is_none());
            read_stream(&mut slot, offset, &mut buf, || {
                Ok((offset, Box::new(io::Cursor::new(b"ok"))))
            }).unwrap();
            assert_eq!(buf, *b"ok");
            assert_eq!(slot.unwrap().0, offset + 2);
        }
    }
}
