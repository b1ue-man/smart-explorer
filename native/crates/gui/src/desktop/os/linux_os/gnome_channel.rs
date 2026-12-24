//! The socket the GNOME surfaces connect to (U34-13): the extension starts
//! the surfaces, so they are no child processes of the shell and reach it
//! over `desktop.sock` instead of standard input and output. A connection is
//! accepted only from the same user (`SO_PEERCRED`) with a first frame that is
//! the greeting `{protocol 1, monitor "gnome-<index>", token}` and carries the
//! content of `desktop.token` (compared in constant time). Anything else is
//! closed, as is a connection that sends no greeting within five seconds (a
//! program that only connects must not hold a thread).
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

use super::gnome_control::RuntimeFiles;
use crate::desktop::core::protocol::{check_hello, read_frame, ShellMessage, SurfaceMessage};
use crate::desktop::os::surface_link::{surface_streams, FrameSender};

/// How long a connection has for its greeting.
pub const HELLO_WAIT: Duration = Duration::from_secs(5);
/// Upper bound on concurrent in-flight greeting handshakes on `desktop.sock`.
pub const MAX_CONCURRENT_HELLOS: usize = 16;

/// A surface that passed the greeting.
#[derive(Debug)]
pub struct Accepted {
    pub stream: UnixStream,
    /// The process behind the socket (`SO_PEERCRED`).
    pub pid: u32,
    /// The monitor index of `gnome-<index>`.
    pub index: u32,
}

#[derive(Debug)]
pub enum ListenerEvent {
    Accepted(Accepted),
    /// A connection that was closed, with the reason (`surface_hello_rejected`).
    Rejected(String),
}

/// `(uid, pid)` of the process at the other end.
pub type PeerFn = dyn Fn(&UnixStream) -> io::Result<(u32, u32)> + Send + Sync;

/// The credentials of the peer of a Unix socket (`SO_PEERCRED`).
pub fn peer_credentials(stream: &UnixStream) -> io::Result<(u32, u32)> {
    let mut credentials = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `credentials` and `length` are valid for the call and `length`
    // is the size of the structure the kernel fills in.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            std::ptr::addr_of_mut!(credentials).cast(),
            &mut length,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((credentials.uid, u32::try_from(credentials.pid).unwrap_or(0)))
}

/// The listener of the shell.
pub struct GnomeListener {
    events: Receiver<ListenerEvent>,
    socket: PathBuf,
    alive: Arc<AtomicBool>,
}

struct AliveGuard(Arc<AtomicBool>);

impl Drop for AliveGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

struct HelloSlotGuard(Arc<AtomicUsize>);

impl Drop for HelloSlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn try_acquire_hello_slot(active: &Arc<AtomicUsize>, limit: usize) -> Option<HelloSlotGuard> {
    let mut cur = active.load(Ordering::Acquire);
    loop {
        if cur >= limit {
            return None;
        }
        match active.compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Some(HelloSlotGuard(active.clone())),
            Err(actual) => cur = actual,
        }
    }
}

impl GnomeListener {
    /// Listens on `desktop.sock` in the runtime folder `files`.
    pub fn bind(files: &RuntimeFiles) -> io::Result<GnomeListener> {
        GnomeListener::bind_with(files, Arc::new(peer_credentials), HELLO_WAIT)
    }

    /// Like [`GnomeListener::bind`] with the peer check and the wait for the
    /// greeting given (the suite's stand-ins).
    pub fn bind_with(
        files: &RuntimeFiles,
        peer: Arc<PeerFn>,
        hello_wait: Duration,
    ) -> io::Result<GnomeListener> {
        GnomeListener::bind_with_limit(files, peer, hello_wait, MAX_CONCURRENT_HELLOS)
    }

    pub fn bind_with_limit(
        files: &RuntimeFiles,
        peer: Arc<PeerFn>,
        hello_wait: Duration,
        max_hellos: usize,
    ) -> io::Result<GnomeListener> {
        let socket = files.socket_path();
        if let Some(parent) = socket.parent() {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            if !parent.exists() {
                std::fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(parent)?;
            } else {
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        // A socket of an earlier shell is no longer served.
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket)?;
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        }
        let (sender, events) = mpsc::channel();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let active_hellos = Arc::new(AtomicUsize::new(0));
        let limit = max_hellos.max(1);
        let files = files.clone();
        std::thread::Builder::new()
            .name("gnome-accept".into())
            .spawn(move || {
                let _alive_guard = AliveGuard(worker_alive);
                for incoming in listener.incoming() {
                    let stream = match incoming {
                        Ok(stream) => stream,
                        Err(error) => {
                            if sender
                                .send(ListenerEvent::Rejected(format!(
                                    "desktop.sock accept: {error}"
                                )))
                                .is_err()
                            {
                                return;
                            }
                            std::thread::sleep(Duration::from_millis(50));
                            continue;
                        }
                    };
                    let Some(slot) = try_acquire_hello_slot(&active_hellos, limit) else {
                        drop(stream);
                        if sender
                            .send(ListenerEvent::Rejected(
                                "zu viele gleichzeitige Begrüßungen".into(),
                            ))
                            .is_err()
                        {
                            return;
                        }
                        continue;
                    };
                    let (files, peer, worker_sender) =
                        (files.clone(), peer.clone(), sender.clone());
                    let spawned = std::thread::Builder::new()
                        .name("gnome-hello".into())
                        .spawn(move || {
                            let _slot = slot;
                            greet(stream, &files, &*peer, hello_wait, &worker_sender);
                        });
                    if let Err(error) = spawned {
                        if sender
                            .send(ListenerEvent::Rejected(format!(
                                "gnome-hello Start fehlgeschlagen: {error}"
                            )))
                            .is_err()
                        {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            })?;
        Ok(GnomeListener {
            events,
            socket,
            alive,
        })
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// The connections and refusals since the last call.
    pub fn drain(&self) -> Vec<ListenerEvent> {
        self.events.try_iter().collect()
    }
}

fn own_uid() -> u32 {
    // SAFETY: `getuid` has no arguments and cannot fail.
    unsafe { libc::getuid() }
}

/// The index of the greeting's monitor `gnome-<index>`.
fn index_of(monitor: &str) -> Option<u32> {
    monitor.strip_prefix("gnome-")?.parse().ok()
}

fn greet(
    mut stream: UnixStream,
    files: &RuntimeFiles,
    peer: &PeerFn,
    hello_wait: Duration,
    events: &Sender<ListenerEvent>,
) {
    let reject = |why: String| {
        let _ = events.send(ListenerEvent::Rejected(why));
    };
    let (uid, pid) = match peer(&stream) {
        Ok(credentials) => credentials,
        Err(error) => return reject(format!("Gegenstelle unbekannt: {error}")),
    };
    if uid != own_uid() {
        return reject(format!("fremder Benutzer {uid}"));
    }
    let Some(token) = files.read_token() else {
        return reject("desktop.token fehlt".into());
    };
    if stream.set_read_timeout(Some(hello_wait)).is_err() {
        return reject("Lesefrist nicht setzbar".into());
    }
    let hello = match read_frame::<_, SurfaceMessage>(&mut stream) {
        Ok(Some(hello)) => hello,
        Ok(None) => return reject("Verbindung ohne Begrüßung beendet".into()),
        Err(error) => return reject(format!("keine Begrüßung: {error}")),
    };
    if let Err(error) = check_hello(&hello, None, Some(&token)) {
        return reject(error.to_string());
    }
    let SurfaceMessage::Hello { monitor, .. } = &hello else {
        return reject("erste Nachricht ist keine Begrüßung".into());
    };
    let Some(index) = index_of(monitor) else {
        return reject(format!("Monitor {monitor:?} ist kein GNOME-Monitor"));
    };
    if stream.set_read_timeout(None).is_err() {
        return reject("Lesefrist nicht löschbar".into());
    }
    let _ = events.send(ListenerEvent::Accepted(Accepted { stream, pid, index }));
}

/// The surface's end (U34-13): connects to `desktop.sock` of the shell. The
/// greeting with the token is the surface's first frame, sent by the caller;
/// `stop` and the end of the connection end the process like the standard
/// streams do (`surface_link::surface_streams`).
pub fn surface_socket<W>(
    path: &Path,
    token: &str,
    wake: W,
) -> io::Result<(FrameSender<SurfaceMessage>, Receiver<ShellMessage>)>
where
    W: Fn() + Send + 'static,
{
    if token.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "kein Token für den Wächter",
        ));
    }
    let stream = UnixStream::connect(path)?;
    let reader = stream.try_clone()?;
    surface_streams(reader, stream, wake)
}
