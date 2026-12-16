//! Host-facing parts of Project Sync: the project list of this device
//! (`store`), the shared project files in a project folder (`shared_files`,
//! signed through `signed_io`), the member states and the hub's answers
//! (`member_state`, `answers`) and the read cache of remote files
//! (`cache`). The platform adapter (`platform`) holds the path rules.
#[cfg(windows)]
#[path = "windows.rs"]
pub mod platform;
#[cfg(not(windows))]
#[path = "linux_os.rs"]
pub mod platform;

#[cfg(any(windows, target_os = "linux"))]
mod ghost;
#[cfg(not(any(windows, target_os = "linux")))]
#[path = "ghost_stub.rs"]
mod ghost;

#[path = "shared/agent.rs"]
pub mod agent;
#[path = "shared/ambiguous.rs"]
pub mod ambiguous;
#[path = "shared/answers.rs"]
pub mod answers;
#[path = "shared/backend.rs"]
pub mod backend;
#[path = "shared/backend_read.rs"]
pub mod backend_read;
#[path = "shared/cache.rs"]
pub mod cache;
#[path = "shared/calls.rs"]
pub mod calls;
#[path = "shared/cleanup.rs"]
pub mod cleanup;
#[path = "shared/connection.rs"]
pub mod connection;
#[path = "shared/env.rs"]
pub mod env;
#[path = "shared/freeze.rs"]
pub mod freeze;
#[path = "shared/host_gate.rs"]
pub mod host_gate;
#[path = "shared/jobs.rs"]
pub mod jobs;
#[path = "shared/member_open.rs"]
pub mod member_open;
#[path = "shared/member_reply.rs"]
pub mod member_reply;
#[path = "shared/member_state.rs"]
pub mod member_state;
#[path = "shared/members.rs"]
pub mod members;
#[path = "shared/pair_gate.rs"]
pub mod pair_gate;
#[path = "shared/path_id.rs"]
pub mod path_id;
#[cfg(test)]
#[path = "shared/path_id_tests.rs"]
mod path_id_tests;
#[path = "shared/protect.rs"]
pub mod protect;
#[path = "shared/protect_control.rs"]
pub(super) mod protect_control;
#[cfg(test)]
#[path = "shared/protect_os_tests.rs"]
mod protect_os_tests;
#[cfg(test)]
#[path = "shared/protect_os_trust_tests.rs"]
mod protect_os_trust_tests;
#[path = "shared/protect_registry.rs"]
pub mod protect_registry;
#[path = "shared/protect_shell.rs"]
pub(super) mod protect_shell;
#[path = "shared/requests.rs"]
pub mod requests;
#[path = "shared/resolve.rs"]
pub mod resolve;
#[path = "shared/resolve_both.rs"]
pub mod resolve_both;
#[path = "shared/run_lock.rs"]
pub mod run_lock;
#[path = "shared/service.rs"]
pub mod service;
#[path = "shared/share_check.rs"]
pub mod share_check;
#[path = "shared/share_keys.rs"]
pub mod share_keys;
#[path = "shared/shared_files.rs"]
pub mod shared_files;
#[path = "shared/signed_io.rs"]
pub mod signed_io;
#[path = "shared/start.rs"]
pub mod start;
#[path = "shared/store.rs"]
pub mod store;
#[path = "shared/submit.rs"]
pub mod submit;
#[cfg(test)]
#[path = "shared/test_pair.rs"]
pub(crate) mod test_pair;
#[path = "shared/tick.rs"]
pub mod tick;
#[path = "shared/view.rs"]
pub mod view;
#[path = "shared/work.rs"]
pub mod work;
