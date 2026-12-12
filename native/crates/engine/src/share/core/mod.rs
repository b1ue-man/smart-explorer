// Share filesystem protocol, client and dispatcher. Included in the Share namespace.
#[path = "analysis_admission.rs"]
mod analysis_admission;
#[path = "analysis_request_id.rs"]
mod analysis_request_id;
#[path = "analysis_resources.rs"]
mod analysis_resources;
#[path = "backend.rs"]
mod backend;
#[path = "backend_capabilities.rs"]
mod backend_capabilities;
#[path = "blocking.rs"]
mod blocking;
#[path = "capacity.rs"]
mod capacity;
#[path = "commit_wait.rs"]
mod commit_wait;
#[path = "export_config.rs"]
mod export_config;
#[path = "fair_admission.rs"]
mod fair_admission;
#[path = "framing.rs"]
mod framing;
#[path = "fs.rs"]
mod fs;
#[path = "fs_access.rs"]
mod fs_access;
#[path = "fs_capabilities.rs"]
mod fs_capabilities;
#[path = "fs_copy.rs"]
mod fs_copy;
#[path = "fs_delete.rs"]
mod fs_delete;
#[path = "fs_error.rs"]
mod fs_error;
#[path = "fs_guard_backend.rs"]
mod fs_guard_backend;
#[cfg(test)]
#[path = "fs_guard_gate_task_tests.rs"]
mod fs_guard_gate_task_tests;
#[cfg(test)]
#[path = "fs_guard_gate_wire_tests.rs"]
mod fs_guard_gate_wire_tests;
#[path = "fs_guard_hold.rs"]
pub(crate) mod fs_guard_hold;
#[path = "fs_paths.rs"]
mod fs_paths;
#[path = "fs_policy.rs"]
mod fs_policy;
#[path = "fs_response.rs"]
mod fs_response;
#[path = "host_evidence.rs"]
mod host_evidence;
#[path = "host_requests.rs"]
mod host_requests;
#[path = "mount_lease.rs"]
mod mount_lease;
#[path = "mount_lease_cleanup.rs"]
mod mount_lease_cleanup;
#[path = "mount_lease_client.rs"]
mod mount_lease_client;
#[cfg(test)]
#[path = "partner_task_tests.rs"]
mod partner_task_tests;
#[path = "peer_content_digest.rs"]
mod peer_content_digest;
#[path = "peer_duplicates.rs"]
mod peer_duplicates;
#[path = "peer_endpoint_source.rs"]
mod peer_endpoint_source;
#[path = "peer_extensions.rs"]
mod peer_extensions;
#[path = "peer_fs_logging.rs"]
mod peer_fs_logging;
#[path = "peer_hash_walk.rs"]
mod peer_hash_walk;
#[path = "peer_lease_release.rs"]
mod peer_lease_release;
#[path = "peer_list_batch.rs"]
mod peer_list_batch;
#[path = "peer_partner.rs"]
mod peer_partner;
#[path = "peer_read.rs"]
mod peer_read;
#[path = "peer_request.rs"]
mod peer_request;
#[path = "peer_storage_analysis.rs"]
mod peer_storage_analysis;
#[path = "peer_storage_snapshot.rs"]
mod peer_storage_snapshot;
#[path = "peer_stream.rs"]
mod peer_stream;
#[path = "peer_telemetry.rs"]
mod peer_telemetry;
#[path = "peer_walk.rs"]
mod peer_walk;
#[path = "peer_watch.rs"]
mod peer_watch;
#[path = "peer_writer.rs"]
mod peer_writer;
#[path = "reply_drain.rs"]
mod reply_drain;
#[path = "reply_linger.rs"]
pub mod reply_linger;
#[path = "server.rs"]
mod server;
#[path = "server_capabilities.rs"]
mod server_capabilities;
#[path = "server_transfer.rs"]
mod server_transfer;
#[path = "service.rs"]
mod service;
#[path = "service_partner.rs"]
mod service_partner;
#[path = "service_routes.rs"]
mod service_routes;
#[path = "storage_analysis_server.rs"]
mod storage_analysis_server;
#[path = "storage_snapshot.rs"]
mod storage_snapshot;
#[path = "walk.rs"]
mod walk;
#[path = "walk_assembly.rs"]
mod walk_assembly;
#[path = "wire.rs"]
mod wire;
