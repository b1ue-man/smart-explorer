//! Host browser and loopback callback; the coordinator alone commits credentials.
use crate::cloud::core_impl::{build_auth_url, parse_redirect, pkce_pair, random_b64};
use crate::cloud::{Provider, Tokens};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAX_REQUEST_LINE_BYTES: usize = 8 * 1024;
const REQUEST_READ_TIMEOUT: Duration = Duration::from_secs(10);
const READ_SLICE_TIMEOUT: Duration = Duration::from_millis(150);

pub fn authorize(p: Provider, cancelled: &AtomicBool) -> Result<Tokens, String> {
    let (cfg, generation) =
        super::coordinator::begin_authorize(p).map_err(|error| error.to_string())?;
    if cfg.client_id.trim().is_empty() {
        return Err("Kein OAuth Client-ID konfiguriert".into());
    }
    // Loopback listener on an ephemeral port.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{}", port);
    let (verifier, challenge) = pkce_pair()?;
    let state = random_b64(16)?;
    let url = build_auth_url(p, &cfg.client_id, &redirect, &challenge, &state);

    super::open_url(&url)?;

    // Wait (with timeout) for the single redirect request.
    listener.set_nonblocking(false).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(300);
    listener.set_ttl(64).ok();
    let (mut stream, _) = accept_with_deadline(&listener, deadline, cancelled)?;
    let first = read_request_line(&mut stream, deadline, cancelled)?;
    let (code, got_state) =
        parse_redirect(&first).ok_or_else(|| "Keine Autorisierung erhalten".to_string())?;
    if got_state != state {
        return Err("Sicherheitsfehler (state stimmt nicht)".into());
    }

    // Exchange the code for tokens.
    let tokens = super::oauth_http::post_token(
        &crate::cloud::core_impl::refresh_endpoint(p).map_err(|error| error.to_string())?,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("client_id", &cfg.client_id),
            ("client_secret", &cfg.client_secret),
            ("code_verifier", &verifier),
        ],
    )
    .map_err(|error| error.to_string())?;
    let tokens = super::coordinator::finish_authorize(p, &cfg, generation, tokens, cancelled)
        .map_err(|error| error.to_string())?;
    let _ = stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n\
          <html><body style='font-family:sans-serif'><h3>Smart Explorer</h3>\
          <p>Anmeldung abgeschlossen. Sie koennen dieses Fenster schliessen.</p>\
          </body></html>",
    );
    Ok(tokens)
}

fn read_request_line(
    stream: &mut std::net::TcpStream,
    deadline: Instant,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let read_deadline = deadline.min(Instant::now() + REQUEST_READ_TIMEOUT);
    let _ = stream.set_nonblocking(false);
    read_request_line_with(read_deadline, cancelled, |chunk, remaining| {
        let slice = READ_SLICE_TIMEOUT.min(remaining).max(Duration::from_millis(1));
        let _ = stream.set_read_timeout(Some(slice));
        stream.read(chunk)
    })
}

fn read_request_line_with(
    read_deadline: Instant,
    cancelled: &AtomicBool,
    mut read_chunk: impl FnMut(&mut [u8], Duration) -> io::Result<usize>,
) -> Result<String, String> {
    let mut accumulated = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Anmeldung abgebrochen".into());
        }
        let now = Instant::now();
        if now >= read_deadline {
            return Err("Zeitüberschreitung beim Lesen der OAuth-Antwort".into());
        }
        let remaining = read_deadline.saturating_duration_since(now);
        match read_chunk(&mut chunk, remaining) {
            Ok(0) => {
                return Err("Verbindung beim OAuth-Rückruf vorzeitig geschlossen".into());
            }
            Ok(n) => {
                if let Some(newline) = chunk[..n].iter().position(|&byte| byte == b'\n') {
                    let part = &chunk[..newline];
                    if accumulated.len().saturating_add(part.len()) > MAX_REQUEST_LINE_BYTES {
                        return Err(
                            "OAuth-Rückruf überschreitet die zulässige Anfragegröße".into()
                        );
                    }
                    accumulated.extend_from_slice(part);
                    if accumulated.last() == Some(&b'\r') {
                        accumulated.pop();
                    }
                    return Ok(String::from_utf8_lossy(&accumulated).into_owned());
                }
                if accumulated.len().saturating_add(n) > MAX_REQUEST_LINE_BYTES {
                    return Err("OAuth-Rückruf überschreitet die zulässige Anfragegröße".into());
                }
                accumulated.extend_from_slice(&chunk[..n]);
            }
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(ref e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn accept_with_deadline(
    listener: &std::net::TcpListener,
    deadline: Instant,
    cancelled: &AtomicBool,
) -> Result<(std::net::TcpStream, std::net::SocketAddr), String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Anmeldung abgebrochen".into());
        }
        match listener.accept() {
            Ok(pair) => {
                let _ = listener.set_nonblocking(false);
                return Ok(pair);
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err("Zeitüberschreitung bei der Anmeldung".into());
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{read_request_line, read_request_line_with, MAX_REQUEST_LINE_BYTES};
    use crate::cloud::core_impl::parse_redirect;
    use std::io::{self, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    #[test]
    fn fragmented_and_interrupted_oauth_callbacks_reassemble_with_bounded_budget() {
        // 1. Fragmented loopback TCP callback across multiple writes/reads.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let sender = std::thread::spawn(move || {
            let mut client = TcpStream::connect(addr).unwrap();
            client.set_nodelay(true).ok();
            client.write_all(b"GET /?co").unwrap();
            client.flush().unwrap();
            std::thread::sleep(Duration::from_millis(20));
            client.write_all(b"de=4%2Ffrag_code&sta").unwrap();
            client.flush().unwrap();
            std::thread::sleep(Duration::from_millis(20));
            client
                .write_all(b"te=state_ok_123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .unwrap();
            client.flush().unwrap();
        });
        let (mut server_stream, _) = listener.accept().unwrap();
        let line = read_request_line(
            &mut server_stream,
            Instant::now() + Duration::from_secs(5),
            &AtomicBool::new(false),
        )
        .unwrap();
        sender.join().unwrap();
        assert_eq!(
            parse_redirect(&line),
            Some(("4/frag_code".to_string(), "state_ok_123".to_string()))
        );

        // 2. EINTR retry followed by two partial chunks.
        let mut step = 0usize;
        let line = read_request_line_with(
            Instant::now() + Duration::from_secs(2),
            &AtomicBool::new(false),
            |buf, _| {
                step += 1;
                match step {
                    1 => Err(io::Error::new(io::ErrorKind::Interrupted, "eintr")),
                    2 => {
                        let part = b"GET /?code=abc";
                        buf[..part.len()].copy_from_slice(part);
                        Ok(part.len())
                    }
                    _ => {
                        let part = b"&state=xyz HTTP/1.1\r\n";
                        buf[..part.len()].copy_from_slice(part);
                        Ok(part.len())
                    }
                }
            },
        )
        .unwrap();
        assert_eq!(
            parse_redirect(&line),
            Some(("abc".to_string(), "xyz".to_string()))
        );

        // 3. Premature EOF without newline is distinguished.
        let eof_err = read_request_line_with(
            Instant::now() + Duration::from_secs(2),
            &AtomicBool::new(false),
            |buf, _| {
                let part = b"GET /?code=incomplete";
                if buf[0] == 0 {
                    buf[..part.len()].copy_from_slice(part);
                    // Signal second call via a local toggle instead:
                    Ok(0)
                } else {
                    Ok(0)
                }
            },
        )
        .unwrap_err();
        assert!(eof_err.contains("vorzeitig geschlossen"), "{eof_err}");

        let mut sent_partial = false;
        let partial_eof = read_request_line_with(
            Instant::now() + Duration::from_secs(2),
            &AtomicBool::new(false),
            |buf, _| {
                if !sent_partial {
                    sent_partial = true;
                    let part = b"GET /?code=cut";
                    buf[..part.len()].copy_from_slice(part);
                    Ok(part.len())
                } else {
                    Ok(0)
                }
            },
        )
        .unwrap_err();
        assert!(
            partial_eof.contains("vorzeitig geschlossen"),
            "{partial_eof}"
        );

        // 4. Size budget overflow is rejected before allocation grows unbounded.
        let oversize = read_request_line_with(
            Instant::now() + Duration::from_secs(2),
            &AtomicBool::new(false),
            |buf, _| {
                buf.fill(b'a');
                Ok(buf.len())
            },
        )
        .unwrap_err();
        assert!(
            oversize.contains("Anfragegröße") && MAX_REQUEST_LINE_BYTES == 8 * 1024,
            "{oversize}"
        );

        // 5. Cancellation during stalled read aborts promptly.
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_trigger = cancel.clone();
        let cancel_err = read_request_line_with(
            Instant::now() + Duration::from_secs(5),
            &cancel,
            |_, _| {
                cancel_trigger.store(true, Ordering::Release);
                Err(io::Error::new(io::ErrorKind::WouldBlock, "wait"))
            },
        )
        .unwrap_err();
        assert_eq!(cancel_err, "Anmeldung abgebrochen");
    }
}
