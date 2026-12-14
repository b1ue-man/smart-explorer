//! The viewer's decoupled direct-UDP task (`video_udp.rs`): owns the viewer's
//! UDP sockets and ICE-style `Checks` in its own background loop so decoder
//! backpressure never drops kernel UDP packets or stalls keepalive replies.
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::{random, Sockets, MAX_ERRORS, RECV_BYTES};
use crate::screen::core::gop_stream::now_us;
use crate::screen::core::video_transport::udp_checks::{Checks, Incoming};
use crate::screen::core::video_transport::udp_wire::{Envelope, Side};
use crate::screen::core::video_transport::{StunServer, VideoAnswer};

/// Non-blocking packet channel capacity between the viewer UDP task and assembler.
const DIRECT_PACKET_QUEUE: usize = 1024;
/// Maximum queued datagrams drained synchronously per wake-up burst.
const RECV_BATCH_LIMIT: usize = 64;

/// Handle to the viewer's decoupled direct-UDP receive and check task.
pub struct ViewerUdpHandle {
    pub answer_tx: mpsc::Sender<Vec<u8>>,
    pub packets: mpsc::Receiver<Vec<u8>>,
    pub task: JoinHandle<()>,
}

/// The viewer's side: gathered before `VIDEO_OFFER`, then spawned into its own
/// non-blocking UDP task so decoder backpressure never stalls checks or recv.
pub struct ViewerLink {
    sockets: Arc<Sockets>,
    candidates: Vec<SocketAddr>,
}

impl ViewerLink {
    pub async fn gather(stun: Option<StunServer>) -> io::Result<Self> {
        let sockets = Sockets::bind().await?;
        let candidates = sockets.candidates(stun.as_ref()).await;
        Ok(Self {
            sockets: Arc::new(sockets),
            candidates,
        })
    }

    pub fn candidates(&self) -> Vec<String> {
        self.candidates.iter().map(SocketAddr::to_string).collect()
    }

    /// Spawns the decoupled UDP receive/check task and returns its channels.
    pub fn spawn(self) -> ViewerUdpHandle {
        let (answer_tx, answer_rx) = mpsc::channel::<Vec<u8>>(4);
        let (packets_tx, packets) = mpsc::channel::<Vec<u8>>(DIRECT_PACKET_QUEUE);
        let sockets = self.sockets;
        let task = tokio::spawn(async move {
            viewer_link_loop(sockets, answer_rx, packets_tx).await;
        });
        ViewerUdpHandle {
            answer_tx,
            packets,
            task,
        }
    }
}

async fn handle_viewer_datagram(
    sockets: &Sockets,
    checks: &mut Option<Checks>,
    packets_tx: &mpsc::Sender<Vec<u8>>,
    bytes: &[u8],
    from: SocketAddr,
) {
    let Some(active) = checks.as_mut() else {
        return;
    };
    match active.on_packet(bytes, from, now_us()) {
        Incoming::Picture(inner) => {
            // Strictly non-blocking: never stall socket draining or keepalives.
            let _ = packets_tx.try_send(inner);
        }
        Incoming::Reply { packet, to } => {
            let _ = sockets.send_to(&packet, to).await;
        }
        Incoming::Nothing => {}
    }
}

async fn viewer_link_loop(
    sockets: Arc<Sockets>,
    mut answer_rx: mpsc::Receiver<Vec<u8>>,
    packets_tx: mpsc::Sender<Vec<u8>>,
) {
    let mut checks: Option<Checks> = None;
    let mut errors = 0u32;
    let mut buf4 = vec![0u8; RECV_BYTES];
    let mut buf6 = vec![0u8; RECV_BYTES];
    let mut scratch = vec![0u8; RECV_BYTES];
    loop {
        if packets_tx.is_closed() {
            return;
        }
        let wait = checks.as_ref().map(|c| c.due_us().saturating_sub(now_us()));
        let tick_sleep = async {
            match wait {
                Some(us) => tokio::time::sleep(Duration::from_micros(us)).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            got = sockets.recv_into(&mut buf4, &mut buf6) => match got {
                Ok((bytes, from)) => {
                    errors = 0;
                    handle_viewer_datagram(&sockets, &mut checks, &packets_tx, bytes, from).await;
                    let mut drained = 0usize;
                    while drained < RECV_BATCH_LIMIT {
                        match sockets.try_recv_into(&mut scratch) {
                            Some(Ok((len, from))) => {
                                errors = 0;
                                handle_viewer_datagram(
                                    &sockets,
                                    &mut checks,
                                    &packets_tx,
                                    &scratch[..len],
                                    from,
                                )
                                .await;
                                drained += 1;
                            }
                            Some(Err(_)) => {
                                errors += 1;
                                if errors > MAX_ERRORS {
                                    return;
                                }
                                break;
                            }
                            None => break,
                        }
                    }
                }
                Err(_) => {
                    errors += 1;
                    if errors > MAX_ERRORS {
                        return;
                    }
                }
            },
            got = answer_rx.recv(), if checks.is_none() => match got {
                Some(payload) => {
                    if let Ok(answer) = serde_json::from_slice::<VideoAnswer>(&payload) {
                        if answer.validate().is_ok() {
                            if let (Ok(key), Ok(seed_bytes)) = (answer.key_bytes(), random::<8>()) {
                                if let Ok(envelope) = Envelope::new(&key, answer.session, Side::Viewer) {
                                    let now = now_us();
                                    let mut active = Checks::new(
                                        Arc::new(envelope),
                                        answer.candidates(),
                                        u64::from_be_bytes(seed_bytes),
                                        now,
                                    );
                                    for (packet, to) in active.tick(now) {
                                        let _ = sockets.send_to(&packet, to).await;
                                    }
                                    checks = Some(active);
                                }
                            }
                        }
                    }
                }
                None => return,
            },
            () = tick_sleep => {
                if let Some(active) = checks.as_mut() {
                    for (packet, to) in active.tick(now_us()) {
                        let _ = sockets.send_to(&packet, to).await;
                    }
                }
            },
        }
    }
}
