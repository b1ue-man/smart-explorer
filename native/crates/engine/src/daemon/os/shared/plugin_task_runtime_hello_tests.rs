//! Agent plugin repair of 2026-11-14, cause U1: a daemon whose image lies outside every
//! installation tells the runtime so (instead of `reconnect_required`), and a
//! named root that does not load is still refused.
use super::{remembered_for, reply_for};
use crate::mcp_launcher::{
    RuntimeHello, RuntimeHelloReply, DAEMON_OUTSIDE_INSTALLATION, IPC_CONTRACT, STATE_CONTRACT,
};

fn hello(root: Option<String>) -> RuntimeHello {
    RuntimeHello {
        installation_id: "installation".into(),
        runtime_sha256: "a".repeat(64),
        ipc_contract_id: IPC_CONTRACT.into(),
        shared_state_contract_id: STATE_CONTRACT.into(),
        installation_root: root,
    }
}

#[test]
fn plugin_task_daemon_outside_an_installation_names_the_reason() {
    let answer = reply_for(Ok(None), &hello(None), "generation");
    assert!(!answer.accepted);
    assert_eq!(
        answer.error_code.as_deref(),
        Some(DAEMON_OUTSIDE_INSTALLATION)
    );
    assert_eq!(answer.daemon_generation, "generation");
    assert_eq!(answer.ipc_contract_id, IPC_CONTRACT);
    assert_eq!(answer.shared_state_contract_id, STATE_CONTRACT);
}

#[test]
fn plugin_task_daemon_refuses_a_root_that_is_no_installation() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().to_string_lossy().into_owned();
    let answer = reply_for(Ok(None), &hello(Some(root)), "generation");
    assert!(!answer.accepted);
    assert_eq!(answer.error_code.as_deref(), Some("reconnect_required"));
    let unreadable = reply_for(Err("image".into()), &hello(None), "generation");
    assert_eq!(unreadable.error_code.as_deref(), Some("reconnect_required"));
}

/// A bound request reuses the accepted negotiation only while the daemon
/// generation that accepted it is the published one (user report
/// 2026-11-29: every Share call of `se mcp` negotiated again after its
/// request connection was proven and lost it with 10054).
#[test]
fn plugin_task_accepted_hello_is_reused_only_for_the_same_daemon_generation() {
    let reply = |accepted: bool| RuntimeHelloReply {
        accepted,
        daemon_generation: "g1".into(),
        ipc_contract_id: IPC_CONTRACT.into(),
        shared_state_contract_id: STATE_CONTRACT.into(),
        error_code: None,
    };
    let slot = Some((reply(true), Some("/root".to_string())));
    let reused = remembered_for(&slot, Some("g1")).expect("same generation");
    assert_eq!(reused.0.daemon_generation, "g1");
    assert_eq!(reused.1.as_deref(), Some("/root"));
    assert!(remembered_for(&slot, Some("g2")).is_none());
    assert!(remembered_for(&slot, None).is_none());
    assert!(remembered_for(&None, Some("g1")).is_none());
    assert!(remembered_for(&Some((reply(false), None)), Some("g1")).is_none());
}
