//! Paket R6 of plan `docs/plaene/2026-11-28-ersetzen-masken-shell` (Teil E):
//! a local Cancel of a running Share Exec (MCP `job_cancel`, Ctrl+C of
//! `se exec`) ends as `Cancelled` for the caller and on the host.
//!
//! The input forwarders (`exec_client_input::forward`, `forward_v3`) end with
//! one `Cancel` and then drop their sender. The active loop must take that
//! closed input as the end of input after a Cancel and wait for the host's
//! `Cancelled` terminal, instead of failing with `input_closed` and sending a
//! second Cancel the host rejects as out of order.
use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::*;
use crate::share::exec_job::test_runner::{TestExecPlan, TestExecRunner};
use crate::share::exec_protocol::{recv_client_frame, send_server_frame, ServerProtocolState};
use crate::share::exec_types::{ExecStart, ExecTerminalKind};
use crate::share::keepalive::transport_purpose::overrides::{hold, ProfileOverrides};
use crate::share::node_routes::test_fixture::{
    argv_start, enabled_grant, make_identity, start_client_node, ExecLoopbackHost,
};

/// No heartbeat falls into the exchange; an unresponsive host still ends it.
fn slow_heartbeats() -> ExecHeartbeatPolicy {
    ExecHeartbeatPolicy {
        interval: Duration::from_secs(2),
        peer_timeout: Duration::from_secs(10),
        write_timeout: Duration::from_secs(1),
    }
}

fn cancelled(exec_id: &ExecId) -> ExecTerminal {
    ExecTerminal {
        exec_id: exec_id.clone(),
        kind: ExecTerminalKind::Cancelled,
        exit_code: None,
        signal: None,
        message: None,
        stdout_bytes: 0,
        stderr_bytes: 0,
        output_truncated: false,
        shell: None,
    }
}

/// The host's order rules after an accepted `Start` of `start`.
fn running_host(start: &ExecStart) -> ServerProtocolState {
    let mut state = ServerProtocolState::default();
    state
        .accept(&ClientFrame::Start {
            digest: start.digest().expect("start digest"),
            start: start.clone(),
        })
        .expect("host accepts the start");
    state
}

/// The host side of one running Exec stream: every client frame passes the
/// host's order rules, Cancel is answered with the `Cancelled` terminal and
/// the result handshake ends the stream. Returns the client frames in order.
async fn cancelling_host<R, W>(
    mut read: R,
    mut write: W,
    start: ExecStart,
) -> Result<Vec<ClientFrame>, String>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let exec_id = start.exec_id.clone();
    let mut state = running_host(&start);
    let mut seen = Vec::new();
    send_server_frame(
        &mut write,
        &ServerFrame::Started {
            exec_id: exec_id.clone(),
        },
    )
    .await
    .map_err(|error| format!("Started: {error}"))?;
    loop {
        let frame = recv_client_frame(&mut read)
            .await
            .map_err(|error| format!("client stream after {seen:?}: {error}"))?;
        state
            .accept(&frame)
            .map_err(|error| format!("host rejects {frame:?} after {seen:?}: {error}"))?;
        seen.push(frame.clone());
        match frame {
            ClientFrame::Cancel { .. } => {
                state.terminal();
                send_server_frame(&mut write, &ServerFrame::Terminal(cancelled(&exec_id)))
                    .await
                    .map_err(|error| format!("Terminal: {error}"))?;
            }
            ClientFrame::Ping { sequence, .. } => {
                send_server_frame(
                    &mut write,
                    &ServerFrame::Pong {
                        exec_id: exec_id.clone(),
                        sequence,
                    },
                )
                .await
                .map_err(|error| format!("Pong: {error}"))?;
            }
            ClientFrame::ResultAck { .. } => {
                send_server_frame(
                    &mut write,
                    &ServerFrame::ResultAcknowledged {
                        exec_id: exec_id.clone(),
                    },
                )
                .await
                .map_err(|error| format!("ResultAcknowledged: {error}"))?;
                return Ok(seen);
            }
            _ => {}
        }
    }
}

#[test]
fn share_cancel_task_input_closed_after_cancel_waits_for_the_cancelled_terminal() {
    runtime().block_on(async {
        let start = argv_start("sleep").expect("start");
        let exec_id = start.exec_id.clone();
        // A second Cancel before the host's terminal is out of order for the
        // host: that is why the client must send exactly one.
        let mut rules = running_host(&start);
        rules
            .accept(&ClientFrame::Cancel {
                exec_id: exec_id.clone(),
            })
            .expect("first Cancel");
        assert!(rules
            .accept(&ClientFrame::Cancel {
                exec_id: exec_id.clone(),
            })
            .is_err());

        let (client, server) = tokio::io::duplex(64 * 1024);
        let (client_read, client_write) = tokio::io::split(client);
        let (server_read, server_write) = tokio::io::split(server);
        // What the forwarders hand over for an MCP `exec` without
        // `keep_stdin_open` that `job_cancel` ends: EOF, one Cancel, closed.
        let (input_tx, input_rx) = mpsc::channel(4);
        input_tx.send(ExecClientInput::StdinEof).await.unwrap();
        input_tx.send(ExecClientInput::Cancel).await.unwrap();
        drop(input_tx);
        let (event_tx, mut event_rx) = mpsc::channel(8);
        let host = tokio::spawn(cancelling_host(server_read, server_write, start));
        let result = tokio::time::timeout(
            Duration::from_secs(5),
            run(
                client_write,
                client_read,
                input_rx,
                event_tx,
                exec_id.clone(),
                false,
                slow_heartbeats(),
                Box::pin(pending()),
            ),
        )
        .await
        .expect("the cancelled Exec ends");
        let terminal = result.expect("a Cancel ends as the host's terminal, not as input_closed");
        assert_eq!(terminal.kind, ExecTerminalKind::Cancelled);
        let frames = host.await.unwrap().expect("host stream");
        assert_eq!(
            frames,
            vec![
                ClientFrame::StdinEof {
                    exec_id: exec_id.clone()
                },
                ClientFrame::Cancel {
                    exec_id: exec_id.clone()
                },
                ClientFrame::ResultAck {
                    exec_id: exec_id.clone()
                },
            ]
        );
        let mut events = Vec::new();
        while let Ok(event) = event_rx.try_recv() {
            events.push(event);
        }
        assert_eq!(
            events,
            vec![
                ExecClientEvent::Started,
                ExecClientEvent::Terminal(cancelled(&exec_id)),
            ]
        );
    });
}

#[test]
fn share_cancel_task_input_closed_without_cancel_stays_a_local_failure() {
    runtime().block_on(async {
        let exec_id = argv_start("sleep").expect("start").exec_id;
        let (client, server) = tokio::io::duplex(64 * 1024);
        let (client_read, client_write) = tokio::io::split(client);
        let (mut server_read, _server_write) = tokio::io::split(server);
        // The owner went away without a Cancel (all senders dropped).
        let (input_tx, input_rx) = mpsc::channel::<ExecClientInput>(1);
        drop(input_tx);
        let (event_tx, _event_rx) = mpsc::channel(8);
        let error = tokio::time::timeout(
            Duration::from_secs(5),
            run(
                client_write,
                client_read,
                input_rx,
                event_tx,
                exec_id.clone(),
                false,
                slow_heartbeats(),
                Box::pin(pending()),
            ),
        )
        .await
        .expect("the abandoned Exec ends")
        .expect_err("a closed input without Cancel stays a failure");
        assert_eq!(error.kind, ExecClientFailureKind::Local);
        assert_eq!(error.code, "input_closed");
        assert_eq!(
            recv_client_frame(&mut server_read).await.unwrap(),
            ClientFrame::Cancel { exec_id }
        );
    });
}

#[test]
fn share_cancel_task_cancel_of_a_running_peer_exec_ends_cancelled_on_both_sides() {
    for (variant, exec_reuse) in [("share-exec/3", None), ("share-exec/2", Some(false))] {
        let _plan = hold(ProfileOverrides {
            exec_reuse,
            ..ProfileOverrides::default()
        });
        let client_id = make_identity("r6-cancel-client").expect("client identity");
        let host = ExecLoopbackHost::start_for_client(&client_id, enabled_grant()).expect("host");
        let client = start_client_node(&client_id).expect("client");
        let started = Arc::new(AtomicBool::new(false));
        let hook = Arc::clone(&started);
        host.node
            .0
            .exec_host
            .set_test_runner(Some(TestExecRunner::new(move |_| {
                Ok(TestExecPlan::HoldUntilStopped {
                    started: Arc::clone(&hook),
                })
            })));
        let start = argv_start("sleep").expect("start");
        let exec_id = start.exec_id.clone();
        let mut session = client
            .0
            .start_exec(host.endpoint.clone(), client_id.clone(), start)
            .expect("start exec");
        // MCP `exec` without `keep_stdin_open` closes stdin after the start.
        session.send(ExecClientInput::StdinEof).expect("stdin EOF");
        assert!(
            wait_until(Duration::from_secs(10), || started.load(Ordering::Acquire)),
            "{variant}: the host never started the process"
        );
        // The daemon's control owner sends exactly this for `job_cancel`
        // and Ctrl+C (`exec_lifetime.rs`, `ExecLifetime::cancel`).
        session.send(ExecClientInput::Cancel).expect("cancel");
        let terminal = loop {
            match session.next_event().expect("event") {
                ExecClientEvent::Terminal(terminal) => break terminal,
                ExecClientEvent::Failed(failure) => {
                    panic!("{variant}: the cancel ended as a failure: {failure:?}")
                }
                _ => {}
            }
        };
        assert_eq!(terminal.kind, ExecTerminalKind::Cancelled, "{variant}");
        session.finish().expect("finish the cancelled session");
        assert!(
            wait_until(Duration::from_secs(5), || {
                host.node
                    .0
                    .exec_registry()
                    .redacted_history()
                    .iter()
                    .any(|view| {
                        view.exec_id == exec_id
                            && view
                                .terminal
                                .as_ref()
                                .is_some_and(|end| end.kind == ExecTerminalKind::Cancelled)
                    })
            }),
            "{variant}: the host did not record the incoming Exec as cancelled"
        );
    }
}

fn wait_until(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    while std::time::Instant::now() < deadline {
        if predicate() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    predicate()
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("test runtime")
}
