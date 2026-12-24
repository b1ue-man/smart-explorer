//! Decoder/transport run anchor, including a blocked next() call.
use super::screen_decode_thread::DecodeState;
use super::screen_session::{refusal_end, Backend, EndInfo, Outgoing, Shared, StreamLink};
use crate::screen::core::wire_control::ViewerFrame;
use crate::{daemon::StreamRequest, share::PeerOpenTarget};
use std::{
    io,
    sync::{mpsc, Arc},
};
pub(super) fn run(
    backend: Backend,
    peer: PeerOpenTarget,
    request: StreamRequest,
    shared: Arc<Shared>,
    (outbox, inbox): (mpsc::Sender<Outgoing>, mpsc::Receiver<Outgoing>),
    take_control: bool,
) {
    // The decoders of this thread belong to this session alone (C23).
    let epoch = shared
        .local
        .epoch
        .load(std::sync::atomic::Ordering::Acquire);
    crate::screen::core::decoder_health::enter_session(epoch);
    let wake = backend.wake.clone();
    // B-36: the decoder waits for the continuation only when announced.
    let continues = request.gop_continue || !request.gop_continue_decoders.is_empty();
    let link = match (backend.open)(peer, request, &shared) {
        Ok(link) => link,
        Err(message) => {
            shared.end(refusal_end(&message));
            wake();
            return;
        }
    };
    let StreamLink {
        memory,
        mut next,
        send,
        close,
    } = link;
    if shared
        .presentation
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .closed
    {
        shared.retirement.watch_memory(&memory);
        shared.retirement.close();
    } else {
        *shared
            .memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = memory.clone();
    }
    if let Err(error) = spawn_sender(inbox, send, close.clone(), shared.clone()) {
        let _ = close();
        shared.retirement.close();
        *shared
            .memory
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        shared.end(EndInfo {
            text: format!("Sende-Thread konnte nicht starten: {error}"),
            code: None,
        });
        wake();
        return;
    }
    // Route decode-thread control frames through the non-blocking sender channel
    // so `next()` never stalls on a busy/backpressured IPC write socket.
    let queued = outbox.clone();
    let decode_send: SendFrame = Arc::new(move |frame: &ViewerFrame| {
        queued
            .send(Outgoing::Passthrough(frame.clone()))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "viewer sender closed"))
    });
    let mut state = DecodeState::new(shared, backend.decoder.clone(), decode_send, take_control);
    state.announce_continuation(continues);
    loop {
        let asked = std::time::Instant::now();
        let next_event = next();
        match next_event {
            Ok(event) => {
                // A record read within 0.2 ms of asking: a hint that records
                // were waiting, no queue depth (statistics, `screen_flow.rs`).
                let waited = asked.elapsed() < super::screen_chain_window::flow::QUEUED_WITHIN;
                if waited && matches!(event, crate::daemon::StreamEvent::Record { .. }) {
                    state.count_queued();
                }
                let last = state.on_event(event);
                if last || state.take_wake() {
                    wake();
                }
                if last {
                    break;
                }
            }
            Err(_) => {
                state.connection_lost();
                wake();
                break;
            }
        }
    }
    // The session's sums for the viewer log (statistics, user 2026-11-19).
    state.log_flow();
    drop(state);
    drop(next);
    drop(memory);
    super::screen_render_owner::notify_all();
    // Lets the sender thread go.
    let _ = outbox.send(Outgoing::Close);
}

pub(super) type SendFrame = Arc<dyn Fn(&ViewerFrame) -> io::Result<()> + Send + Sync>;

/// Starts the session's threads; the stream opens on the first of them.
pub fn spawn(
    backend: Backend,
    peer: PeerOpenTarget,
    request: StreamRequest,
    shared: Arc<Shared>,
    (outbox, inbox): (mpsc::Sender<Outgoing>, mpsc::Receiver<Outgoing>),
    take_control: bool,
) {
    let (failed, wake) = (shared.clone(), backend.wake.clone());
    let started = std::thread::Builder::new()
        .name("screen-viewer-decode".into())
        .spawn(move || {
            super::screen_decode_run::run(
                backend,
                peer,
                request,
                shared,
                (outbox, inbox),
                take_control,
            )
        });
    if let Err(error) = started {
        failed.end(EndInfo {
            text: format!("Die Sitzung konnte nicht starten: {error}"),
            code: None,
        });
        wake();
    }
}

/// Writes the queued frames to the host; ends with the session.
fn spawn_sender(
    inbox: mpsc::Receiver<Outgoing>,
    send: SendFrame,
    close: Arc<dyn Fn() -> io::Result<()> + Send + Sync>,
    shared: Arc<Shared>,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name("screen-viewer-send".into())
        .spawn(move || {
            while let Ok(item) = inbox.recv() {
                match item {
                    Outgoing::Frame(mut frame) => {
                        if matches!(frame, ViewerFrame::Input(_)) {
                            shared.note_input_dequeued();
                        }
                        shared.decoder_mode(&mut frame);
                        if send(&frame).is_err() {
                            break;
                        }
                    }
                    Outgoing::Passthrough(frame) => {
                        if send(&frame).is_err() {
                            break;
                        }
                    }
                    Outgoing::Close => break,
                }
            }
            shared.clear_queued_inputs();
            let _ = close();
        })
        .map(|_| ())
}
