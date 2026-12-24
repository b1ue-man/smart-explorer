//! Google Drive backend (#19, slice 2) - `impl vfs::Backend` over the Drive v3
//! REST API, so Drive plugs into the same browse/scan/sync machinery as SFTP &
//! co. Auth (PKCE OAuth, token refresh) lives in `cloud.rs`; this module only
//! makes authenticated REST calls.
//!
//! Drive is ID-addressed, not path-addressed, so we keep a `path -> fileId`
//! cache and resolve lazily from the My-Drive root (`"root"`). Forward-slash
//! paths are the app's convention; `"/"` is the Drive root.
//!
//! NOTE: this code follows the documented Drive v3 API but cannot be exercised
//! in the headless build env (no OAuth client). It compiles for host +
//! windows-gnu and is gated behind an explicit, user-configured connection.

#[path = "core/absent_write.rs"]
mod absent_write;
#[path = "core/api.rs"]
mod api;
#[path = "core/auth.rs"]
mod auth;
#[path = "core/backend.rs"]
mod backend;
#[path = "os/shared/binding_store.rs"]
mod binding_store;
#[path = "core/cache.rs"]
mod cache;
#[path = "core/cache_store.rs"]
mod cache_store;
#[path = "core/capacity.rs"]
mod capacity;
#[path = "core/change_scope.rs"]
mod change_scope;
#[path = "core/changes.rs"]
mod changes;
#[path = "core/chunk_stream.rs"]
mod chunk_stream;
#[path = "core/content_digest.rs"]
mod content_digest;
#[path = "os/shared/copy_writer.rs"]
mod copy_writer;
#[path = "core/core.rs"]
mod core;
#[path = "core/create_pacer.rs"]
mod create_pacer;
#[path = "core/duplicates.rs"]
mod duplicates;
#[path = "core/extensions.rs"]
mod extensions;
#[path = "core/file_list.rs"]
mod file_list;
#[path = "core/folder_create_journal.rs"]
mod folder_create_journal;
#[path = "os/shared/folder_create_journal_store.rs"]
mod folder_create_journal_store;
#[path = "core/folder_reservation.rs"]
mod folder_reservation;
#[path = "core/http.rs"]
mod http;
#[path = "core/id_pool.rs"]
mod id_pool;
#[path = "core/identity.rs"]
mod identity;
#[path = "core/key_locks.rs"]
mod key_locks;
#[path = "core/listing.rs"]
mod listing;
#[path = "core/listing_query.rs"]
mod listing_query;
#[path = "core/metadata.rs"]
mod metadata;
#[path = "core/names.rs"]
mod names;
#[path = "core/new_object.rs"]
mod new_object;
#[path = "core/overload.rs"]
mod overload;
#[path = "core/promotion.rs"]
mod promotion;
#[path = "core/promotion_api.rs"]
mod promotion_api;
#[path = "core/promotion_checks.rs"]
mod promotion_checks;
#[path = "core/resolution.rs"]
mod resolution;
#[path = "core/resumable.rs"]
mod resumable;
#[path = "core/resumable_session.rs"]
mod resumable_session;
#[path = "core/sized_writer.rs"]
mod sized_writer;
#[path = "core/stage_time.rs"]
mod stage_time;
#[path = "core/state.rs"]
mod state;
#[path = "core/sync_bindings.rs"]
mod sync_bindings;
#[path = "core/sync_listing.rs"]
mod sync_listing;
#[path = "core/sync_projection.rs"]
mod sync_projection;
#[path = "core/sync_projection_names.rs"]
mod sync_projection_names;
#[path = "core/transfer.rs"]
mod transfer;
#[path = "core/transfer_ops.rs"]
mod transfer_ops;
#[path = "core/trash.rs"]
mod trash;

#[cfg(test)]
#[path = "core/abgleich_task_creation_time_tests.rs"]
mod abgleich_task_creation_time_tests;
#[cfg(test)]
#[path = "core/abgleich_task_drive_digest_tests.rs"]
mod abgleich_task_drive_digest_tests;
#[cfg(test)]
#[path = "core/absent_engine_task_tests.rs"]
mod absent_engine_task_tests;
#[cfg(test)]
#[path = "core/absent_write_tests.rs"]
mod absent_write_tests;
#[cfg(test)]
#[path = "core/mutation_reconcile_tests.rs"]
mod mutation_reconcile_tests;
#[cfg(test)]
#[path = "core/range_tests.rs"]
mod range_tests;
#[cfg(test)]
#[path = "core/read_retry_tests.rs"]
mod read_retry_tests;
#[cfg(test)]
#[path = "core/remote_provider_task_tests.rs"]
mod remote_provider_task_tests;
#[cfg(any(test, feature = "test-support"))]
#[path = "core/sync_conflict_task_fixture.rs"]
mod sync_conflict_task_fixture;
#[cfg(test)]
#[path = "core/sync_conflict_task_safety_tests.rs"]
mod sync_conflict_task_safety_tests;
#[cfg(test)]
#[path = "core/sync_conflict_task_tests.rs"]
mod sync_conflict_task_tests;
#[cfg(any(test, feature = "test-support"))]
#[path = "core/task_drive.rs"]
mod task_drive;
#[cfg(any(test, feature = "test-support"))]
#[path = "core/task_http.rs"]
mod task_http;
#[cfg(test)]
#[path = "core/transfer_engine_task_ops_tests.rs"]
mod transfer_engine_task_ops_tests;
#[cfg(test)]
#[path = "core/transfer_engine_task_tests.rs"]
mod transfer_engine_task_tests;

pub use state::GDriveBackend;

#[cfg(any(test, feature = "test-support"))]
#[path = "core/sync_reliability_task_fixture.rs"]
pub mod sync_reliability_task_fixture;
#[cfg(test)]
#[path = "core/sync_reliability_task_identity_tests.rs"]
mod sync_reliability_task_identity_tests;
#[cfg(test)]
#[path = "core/sync_reliability_task_live_tests.rs"]
mod sync_reliability_task_live_tests;
#[cfg(test)]
#[path = "core/sync_reliability_task_names_tests.rs"]
mod sync_reliability_task_names_tests;
#[cfg(test)]
#[path = "core/sync_reliability_task_notebook_tests.rs"]
mod sync_reliability_task_notebook_tests;
#[cfg(test)]
#[path = "core/sync_reliability_task_resume_tests.rs"]
mod sync_reliability_task_resume_tests;

#[cfg(any(test, feature = "test-support"))]
#[path = "core/gui_task_fixture.rs"]
mod gui_task_fixture;
#[cfg(any(test, feature = "test-support"))]
#[path = "core/gui_task_http.rs"]
pub mod gui_task_http;
#[cfg(test)]
#[path = "core/gui_task_tests.rs"]
mod gui_task_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_paging_tests.rs"]
mod sync_reliability_task_paging_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_migration_tests.rs"]
mod sync_reliability_task_migration_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_hint_tests.rs"]
mod sync_reliability_task_hint_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_oauth_tests.rs"]
mod sync_reliability_task_oauth_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_auth_failure_tests.rs"]
mod sync_reliability_task_auth_failure_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_lost_ack_tests.rs"]
mod sync_reliability_task_lost_ack_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_roundtrip_tests.rs"]
mod sync_reliability_task_roundtrip_tests;
#[cfg(test)]
#[path = "core/sync_reliability_task_spelling_migration_tests.rs"]
mod sync_reliability_task_spelling_migration_tests;

#[cfg(any(test, feature = "test-support"))]
#[path = "core/sync_reliability_task_legacy_fixture.rs"]
mod sync_reliability_task_legacy_fixture;

#[cfg(any(test, feature = "test-support"))]
#[path = "core/sync_reliability_task_live_fixture.rs"]
mod sync_reliability_task_live_fixture;

#[cfg(any(test, feature = "test-support"))]
#[path = "core/sync_reliability_task_auth_fixture.rs"]
mod sync_reliability_task_auth_fixture;

#[cfg(test)]
#[path = "core/sync_reliability_task_cache_migration_tests.rs"]
mod sync_reliability_task_cache_migration_tests;

#[cfg(test)]
#[path = "core/sync_reliability_task_legacy_missing_tests.rs"]
mod sync_reliability_task_legacy_missing_tests;
