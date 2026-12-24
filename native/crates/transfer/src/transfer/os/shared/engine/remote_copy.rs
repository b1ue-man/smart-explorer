//! Remote → remote: inside one account the target server copies itself when
//! it can; between different connections the bytes stream directly (a reader
//! thread keeps a few chunks ahead of the writer); a connection that cannot
//! read and write at once (FTP) bridges through a local temporary file.
use super::ops::{nanos, At, Meter, OpError, OpResult, Outcome, COPY_BUFFER, STREAM_DEPTH};
use super::publish::{self, Destination};
use super::queue::FileWork;
use super::source::{unchanged_since_listing, RemoteCheck};
use super::Engine;
use crate::vfs::Backend;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Source and target of one copy.
#[derive(Clone, Copy)]
pub struct Pair<'a> {
    pub source: &'a dyn Backend,
    pub target: &'a dyn Backend,
}

/// Server copies land in a private stage like any other upload; a few names
/// are tried when one is taken.
const SERVER_STAGE_ATTEMPTS: usize = 8;

pub(super) fn copy<'e>(
    engine: &Engine<'e>,
    pair: Pair<'e>,
    file: &FileWork,
    parent_created: bool,
    meter: &Meter<'_>,
) -> OpResult {
    if engine.resume {
        if let Some(outcome) = super::upload::resume_check(engine, pair.target, file, file.size)? {
            return Ok(outcome);
        }
    }
    if engine.view.source.same_namespace(engine.view.target) {
        if let Some(outcome) = server_copy(engine, pair, file, meter)? {
            return Ok(outcome);
        }
    }
    let expected = pair
        .source
        .read_size(&file.source, file.size)
        .map_err(OpError::source)?;
    let same_connection = std::ptr::addr_eq(pair.source, pair.target)
        || pair.source.flow_key(&file.source) == pair.target.flow_key(engine.view.target_dir);
    if same_connection && !pair.target.concurrent_read_write() {
        return bridge(engine, pair, file, parent_created, meter, expected);
    }
    // A large file goes in parts when the source reads ranges and the target
    // takes them (after the server-side copy, which is cheaper still).
    if let Some(outcome) = super::segments_copy::try_split(engine, pair, file, meter, expected)? {
        return Ok(outcome);
    }
    stream(engine, pair, file, parent_created, meter, expected)
}

/// `Ok(None)` when the target cannot copy on the server (stream instead).
/// A server copy is only a shortcut: when it fails for any other reason than
/// a taken stage name or congestion, its stage is discarded and the file is
/// streamed, which attributes a real problem to the side that has it (a
/// locked source must not end the job as a refusing target).
fn server_copy(
    engine: &Engine<'_>,
    pair: Pair<'_>,
    file: &FileWork,
    meter: &Meter<'_>,
) -> Result<Option<Outcome>, OpError> {
    let path = engine.folders.path_of(&file.rel);
    for _ in 0..SERVER_STAGE_ATTEMPTS {
        let stage = publish::stage_name(&path);
        // The target server copies while this thread waits for its answer.
        let answer = meter.timed_target(|| {
            pair.target
                .server_copy_to_stage(&file.source, &stage, file.size, engine.stop_flag())
        });
        match answer {
            Ok(None) => return Ok(None),
            Ok(Some(copied)) => {
                if copied != file.size {
                    publish::discard(engine, pair.target, &stage);
                    return Err(OpError::source(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "{}: Quelle wurde während der Übertragung geändert",
                            file.source
                        ),
                    )));
                }
                meter.add(copied);
                if engine.stopped() {
                    publish::discard(engine, pair.target, &stage);
                    return Err(OpError::canceled());
                }
                // The server copied whatever the source was by then: it is
                // published only while that is still the listed file (K21).
                if let Err(changed) = unchanged_since_listing(pair.source, file) {
                    publish::discard(engine, pair.target, &stage);
                    return Err(changed);
                }
                return publish::publish(engine, pair.target, file, &stage, path).map(Some);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) if crate::vfs::congestion_of(&error).is_some() => {
                publish::discard(engine, pair.target, &stage);
                return Err(OpError::target(error));
            }
            Err(_) => {
                publish::discard(engine, pair.target, &stage);
                if engine.stopped() {
                    return Err(OpError::canceled());
                }
                return Ok(None);
            }
        }
    }
    Err(OpError::target(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "Keine freie Kopierstufe",
    )))
}

/// Direct stream between two connections: a reader thread fills chunks
/// (bounded, `STREAM_DEPTH`), this thread writes them.
fn stream(
    engine: &Engine<'_>,
    pair: Pair<'_>,
    file: &FileWork,
    parent_created: bool,
    meter: &Meter<'_>,
    expected: Option<u64>,
) -> OpResult {
    let reader = pair
        .source
        .open_read_id(&file.source, file.id.as_deref())
        .map_err(OpError::source)?;
    let mut destination = publish::open(
        engine,
        pair.target,
        file,
        expected,
        parent_created,
        engine.folders.known_absent(&file.rel),
    )?;
    let mut check = RemoteCheck::new(file, expected);
    // The reader thread books its read time here; this thread books the rest.
    let read_ns = AtomicU64::new(0);
    let written = std::thread::scope(|scope| {
        let (sender, chunks) = crossbeam_channel::bounded::<io::Result<Vec<u8>>>(STREAM_DEPTH - 1);
        let stop = engine.stop_flag();
        let limit = expected;
        let timer = &read_ns;
        let spawned = std::thread::Builder::new()
            .name("transfer-reader".into())
            .spawn_scoped(scope, move || {
                read_ahead(reader, sender, stop, limit, timer)
            });
        if let Err(error) = spawned {
            // The process refuses threads: overload, the file waits.
            return Err(OpError::source(super::ops::thread_refusal(error)));
        }
        let mut written = 0u64;
        for chunk in chunks {
            if engine.stopped() {
                return Err(OpError::canceled());
            }
            let bytes = chunk.map_err(OpError::source)?;
            meter.timed_cpu(|| check.update(file, written, &bytes))?;
            meter
                .timed_target(|| destination.writer().write_all(&bytes))
                .map_err(OpError::target)?;
            written += bytes.len() as u64;
            meter.add(bytes.len() as u64);
        }
        Ok(written)
    });
    meter.add_source_ns(read_ns.load(Ordering::Acquire));
    let written = match written {
        Ok(_) if engine.stopped() => {
            publish::abandon(engine, pair.target, destination);
            return Err(OpError::canceled());
        }
        Ok(written) => written,
        Err(error) => {
            publish::abandon(engine, pair.target, destination);
            return Err(error);
        }
    };
    if let Err(error) = check.finish(pair.source, file, written) {
        publish::abandon(engine, pair.target, destination);
        return Err(error);
    }
    publish::complete(engine, pair.target, file, destination, || Ok(()))
}

/// Reads ahead into chunks until the end, an error, the stop flag or a
/// writer that went away; at most one byte beyond `limit` is ever read.
fn read_ahead(
    mut reader: Box<dyn Read + Send>,
    sender: crossbeam_channel::Sender<io::Result<Vec<u8>>>,
    stop: &std::sync::atomic::AtomicBool,
    limit: Option<u64>,
    read_ns: &AtomicU64,
) {
    let mut read_total = 0u64;
    loop {
        if stop.load(Ordering::Acquire) {
            return;
        }
        let wanted = match limit {
            Some(limit) => limit
                .saturating_sub(read_total)
                .saturating_add(1)
                .min(COPY_BUFFER as u64) as usize,
            None => COPY_BUFFER,
        };
        let mut chunk = vec![0u8; wanted];
        let began = Instant::now();
        let result = reader.read(&mut chunk);
        read_ns.fetch_add(nanos(began.elapsed()), Ordering::AcqRel);
        let read = match result {
            Ok(0) => return,
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                let _ = sender.send(Err(error));
                return;
            }
        };
        chunk.truncate(read);
        read_total += read as u64;
        if sender.send(Ok(chunk)).is_err() {
            return;
        }
    }
}

fn local_spool_error(error: io::Error) -> OpError {
    OpError::at(
        At::Source,
        io::Error::other(format!("Lokaler Zwischenspeicher (Temp): {error}")),
    )
}

/// One connection that cannot read and write at once: the whole file goes
/// to a local temporary file first (checked before the writer opens), then
/// up to the target.
fn bridge(
    engine: &Engine<'_>,
    pair: Pair<'_>,
    file: &FileWork,
    parent_created: bool,
    meter: &Meter<'_>,
    expected: Option<u64>,
) -> OpResult {
    let temp_dir = crate::support_dirs::temp_dir();
    super::super::local_stage::ensure_local_space(&temp_dir, expected.unwrap_or(file.size))
        .map_err(|msg| local_spool_error(io::Error::other(msg)))?;
    let mut spool = tempfile::tempfile_in(&temp_dir).map_err(local_spool_error)?;
    let mut buffer = vec![0u8; COPY_BUFFER];
    let mut check = RemoteCheck::new(file, expected);
    let mut reader = pair
        .source
        .open_read_id(&file.source, file.id.as_deref())
        .map_err(OpError::source)?;
    let mut spooled = 0u64;
    loop {
        if engine.stopped() {
            return Err(OpError::canceled());
        }
        let limit = check.limit(spooled, buffer.len());
        let read = match meter.timed_source(|| reader.read(&mut buffer[..limit])) {
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(OpError::source(error)),
        };
        if read == 0 {
            break;
        }
        meter.timed_cpu(|| check.update(file, spooled, &buffer[..read]))?;
        spool
            .write_all(&buffer[..read])
            .map_err(local_spool_error)?;
        spooled += read as u64;
        meter.add_hidden(read as u64);
    }
    drop(reader);
    check.finish(pair.source, file, spooled)?;
    spool.seek(SeekFrom::Start(0)).map_err(local_spool_error)?;
    let mut destination = publish::open(
        engine,
        pair.target,
        file,
        Some(spooled),
        parent_created,
        engine.folders.known_absent(&file.rel),
    )?;
    let uploaded = upload_spool(engine, &mut spool, &mut destination, &mut buffer, meter);
    if let Err(error) = uploaded {
        publish::abandon(engine, pair.target, destination);
        return Err(error);
    }
    publish::complete(engine, pair.target, file, destination, || Ok(()))
}

fn upload_spool(
    engine: &Engine<'_>,
    spool: &mut std::fs::File,
    destination: &mut Destination,
    buffer: &mut [u8],
    meter: &Meter<'_>,
) -> Result<(), OpError> {
    loop {
        if engine.stopped() {
            return Err(OpError::canceled());
        }
        let read = match spool.read(buffer) {
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(local_spool_error(error)),
        };
        if read == 0 {
            return Ok(());
        }
        meter
            .timed_target(|| destination.writer().write_all(&buffer[..read]))
            .map_err(OpError::target)?;
        meter.add(read as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_copy_local_spool_errors_do_not_implicate_remote_target_capacity() {
        let full = io::Error::new(io::ErrorKind::StorageFull, "No space left on device");
        let mapped = local_spool_error(full);
        assert!(matches!(mapped.at, At::Source));
        assert_ne!(mapped.error.kind(), io::ErrorKind::StorageFull);
        assert!(mapped
            .error
            .to_string()
            .contains("Lokaler Zwischenspeicher (Temp):"));
    }
}
