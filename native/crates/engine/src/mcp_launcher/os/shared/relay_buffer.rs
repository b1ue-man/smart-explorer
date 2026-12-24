//! Bounded JSON-RPC I/O and the restart backlog. The stdio codec of
//! rmcp 3.5.1 does not impose a useful line cap. Allow 64 MiB per body
//! (including large tools/call payloads), plus an optional CRLF.
use super::{Event, GenerationChild, RelayBook};
use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::mpsc::{sync_channel, SyncSender};

pub(super) const EVENT_CAPACITY: usize = 2;
const MAX_JSONRPC_LINE_BYTES: usize = 64 * 1024 * 1024;
const MAX_QUEUE_BYTES: usize = MAX_JSONRPC_LINE_BYTES + 2;
const MAX_QUEUE_LINES: usize = 1024;

#[derive(Default)]
pub(super) struct Backlog {
    lines: VecDeque<Vec<u8>>,
    bytes: usize,
}

impl Backlog {
    pub(super) fn pop(&mut self) -> Option<Vec<u8>> {
        let line = self.lines.pop_front()?;
        self.bytes -= line.len();
        Some(line)
    }

    pub(super) fn push(&mut self, line: Vec<u8>) -> Result<(), Vec<u8>> {
        if let Some(cancelled) = RelayBook::cancelled_request(&line) {
            let index = self.lines.iter()
                .position(|queued| RelayBook::is_request_with_key(queued, &cancelled));
            if let Some(removed) = index.and_then(|i| self.lines.remove(i)) {
                self.bytes -= removed.len();
                return Ok(());
            }
        }
        if self.lines.len() >= MAX_QUEUE_LINES || line.len() > MAX_QUEUE_BYTES - self.bytes {
            return Err(line);
        }
        self.bytes += line.len();
        self.lines.push_back(line);
        Ok(())
    }
}

fn read_line(reader: &mut impl BufRead, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    if reader.take((max + 2) as u64).read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    let body = line.strip_suffix(b"\n").unwrap_or(&line);
    if body.strip_suffix(b"\r").unwrap_or(body).len() > max {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "JSON-RPC line exceeds 64 MiB"));
    }
    Ok(Some(line))
}

pub(super) fn pump<R: Read, E>(input: R, mut send: impl FnMut(Option<Vec<u8>>) -> Result<(), E>) {
    let mut reader = BufReader::new(input);
    loop {
        match read_line(&mut reader, MAX_JSONRPC_LINE_BYTES) {
            Ok(Some(line)) => {
                if send(Some(line)).is_err() {
                    return;
                }
            }
            result => {
                if let Err(error) = result {
                    eprintln!("se-mcp-launcher: closing relay pipe: {error}");
                }
                let _ = send(None);
                return;
            }
        }
    }
}

pub(super) fn connect(
    child: &mut GenerationChild,
    events: SyncSender<Event>,
    generation: u64,
    replay: Vec<Vec<u8>>,
) -> io::Result<SyncSender<Vec<u8>>> {
    let mut input = child.stdin.take().ok_or_else(|| io::Error::other("missing runtime stdin"))?;
    let output = child.stdout.take().ok_or_else(|| io::Error::other("missing runtime stdout"))?;
    let reader = events.clone();
    std::thread::Builder::new()
        .name("se-relay-runtime".into())
        .spawn(move || pump(output, |line| reader.send(Event::Runtime(generation, line))))?;
    if let Some(mut errors) = child.stderr.take() {
        std::thread::Builder::new()
            .name("se-relay-errors".into())
            .spawn(move || {
                let _ = io::copy(&mut errors, &mut io::stderr());
            })?;
    }
    let (writer, lines) = sync_channel::<Vec<u8>>(1);
    std::thread::Builder::new()
        .name("se-relay-writer".into())
        .spawn(move || {
            let mut write = |line: &[u8]| input.write_all(line).and_then(|()| input.flush());
            for line in replay {
                if write(&line).is_err() {
                    return;
                }
            }
            for line in lines {
                if write(&line).is_err() || events.send(Event::Written(generation)).is_err() {
                    return;
                }
            }
        })?;
    Ok(writer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_task_relay_bounds_lines_and_backlog_without_losing_cancel() {
        assert_eq!(read_line(&mut &b"1234\r\n"[..], 4).unwrap().unwrap(), b"1234\r\n");
        assert!(read_line(&mut &b"12345\n"[..], 4).is_err());
        assert!(read_line(&mut &b"12345"[..], 4).is_err());
        let mut queue = Backlog::default();
        let request = br#"{"id":12,"method":"tools/call"}"#;
        queue.push(request.to_vec()).unwrap();
        for _ in 1..MAX_QUEUE_LINES {
            queue.push(b"{}".to_vec()).unwrap();
        }
        assert!(queue.push(vec![0]).is_err());
        queue.push(br#"{"method":"notifications/cancelled","params":{"requestId":12}}"#.to_vec()).unwrap();
        assert_eq!(queue.bytes, 2 * (MAX_QUEUE_LINES - 1));
        while queue.pop().is_some() {}
        assert_eq!(queue.bytes, 0);
        queue.bytes = MAX_QUEUE_BYTES - 1;
        assert!(queue.push(b"{}".to_vec()).is_err());
    }
}
