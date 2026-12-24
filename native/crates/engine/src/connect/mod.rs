//! Connect orchestration: turn a `ConnectForm` (or a saved connection) into a
//! live backend, off the UI thread. Keeps app.rs thin - it only renders the
//! form and drains the result.
//!
//! Routing once connected (decided in app.rs):
//!  * SFTP / FTP / FTPS  -> a `RemoteState` backend; navigation walks it via
//!    `rscan` (remote scan path).
//!  * Network share      -> authenticated with `net::NetConnection`; the UNC path
//!    is then browsed by the LOCAL scanner (std::fs handles UNC), so no
//!    `RemoteState` - only the live `NetConnection` is kept alive.

#[path = "os/shared/cleanup.rs"]
mod cleanup;
#[path = "core/cleanup_report.rs"]
mod cleanup_report;
#[path = "os/shared/connection_edit.rs"]
mod connection_edit;
#[path = "os/shared/connection_edit_refs.rs"]
mod connection_edit_refs;
#[path = "os/shared/connector.rs"]
mod connector;
#[path = "core/endpoint.rs"]
mod endpoint;
#[path = "core/local_endpoint.rs"]
mod local_endpoint;
#[path = "core/location.rs"]
mod location;
#[path = "os/shared/location_prefs.rs"]
mod location_prefs;
#[path = "core/location_project.rs"]
mod location_project;
#[path = "os/shared/persistence.rs"]
mod persistence;
#[path = "os/shared/poll_signal.rs"]
mod poll_signal;
#[path = "core/removal_scope.rs"]
mod removal_scope;
#[path = "os/shared/resolution.rs"]
mod resolution;
#[path = "os/shared/ssh_session.rs"]
mod ssh_session;
#[path = "core/types.rs"]
mod types;

pub use cleanup::cleanup_removed_endpoint_state;
pub use connection_edit::{same_secret_kind, save_edited_connection, ConnectionEdit};
#[allow(unused_imports)]
pub use connector::open_saved_at;
pub use connector::open_saved_at_for_mount;
pub use connector::{open_gdrive, spawn_connect};
pub use endpoint::parse_remote_url;
#[allow(unused_imports)]
pub use endpoint::{gdrive_endpoint, remote_endpoint};
pub use endpoint::{is_remote_url, saved_and_path};
pub use local_endpoint::local_endpoint_path;
pub use location::paths_overlap as location_paths_overlap;
pub use location::{local_root, saved_location, validate_sync_endpoints, EndpointSpec};
pub use location_prefs::{
    favorites_path, load_dir_sort, load_favorites, save_dir_sort, save_favorites,
};
#[allow(unused_imports)]
pub use persistence::build_saved;
pub use poll_signal::{poll_subscription, PollNotice};
pub use removal_scope::{location_key, CleanupReport, MountScope, RemovedEndpointScope};
pub use resolution::{resolve_endpoint, resolve_endpoint_for};
pub use ssh_session::open_saved_ssh;
pub use types::{ConnectForm, ConnectResult, Connected, RemoteState};

#[cfg(test)]
#[path = "os/shared/remote_drive_task_tests.rs"]
mod remote_drive_task_tests;
#[cfg(test)]
#[path = "core/sync_paths_task_tests.rs"]
mod sync_paths_task_tests;

#[cfg(any(test, feature = "test-support"))]
#[path = "os/shared/sync_reliability_task_provider_fixture.rs"]
pub mod sync_reliability_task_provider_fixture;
#[cfg(test)]
#[path = "os/shared/sync_reliability_task_provider_tests.rs"]
mod sync_reliability_task_provider_tests;

#[cfg(all(test, target_os = "linux"))]
#[path = "os/shared/sync_reliability_task_provider_ftps_tests.rs"]
mod sync_reliability_task_provider_ftps_tests;

#[cfg(test)]
#[path = "os/shared/smb_segments_end_to_end_tests.rs"]
mod smb_segments_end_to_end_tests;

#[cfg(test)]
#[path = "os/shared/sync_reliability_task_share_versions_tests.rs"]
mod sync_reliability_task_share_versions_tests;
