//! Project Sync (plan `docs/plaene/2026-12-08-project-sync`; user
//! 2026-12-08: „Ich nenn's Project Sync … Die Hauptidee ist, dass man eben
//! auf an einem Projekt auf unterschiedlichen Geräten arbeiten kann, nicht
//! unbedingt gleichzeitig, aber ohne dass man dann manuell immer daran denken
//! muss … dass die dann auf den anderen Geräten auch aktuell sind“).
//!
//! - A project is one folder on two or more devices. The shared part
//!   (`.se-project/project.json`: work folders, rules, cache lifetime)
//!   travels with the folder; the part of this device (`<AD>/projects/`)
//!   names its own folder and how it reaches the other devices (Share).
//! - `project://<PROJECT>/<path>` is the merged view of all devices' folders
//!   (equal files once, differing ones marked); remote-only files are read
//!   through a read cache with a fixed lifetime.
//! - Active work folders sync continuously; a work order (`start`) freezes
//!   them on this device and bars writes elsewhere in the project, `submit`
//!   syncs and returns conflicts.

mod core;
mod os;

pub use self::os::backend::{DeviceSource, ProjectViewBackend, Reach, WriteCheck};
pub use self::os::backend_read::{DeviceIssue, ViewEntry, ViewListing, QUERY_LIMIT, SKIP_FOR};
pub use self::os::env::{now_ms, open_location, own_backend, Env};
/// The share host gate (plan C4 „Schutz im Share-Host“).
pub use self::os::host_gate;
pub use self::os::resolve::{
    resolve, resolve_as, resolve_in, resolve_on_hub, Requester, ResolveReport,
};
pub use self::os::resolve_both::BOTH_LIMIT;
pub use self::os::run_lock::ProjectLockGuard;
pub use self::os::service::{
    list, list_in, status, status_in, status_view, status_view_in, wait, DeviceStatus,
    ProjectStatus, ProjectSummary, SUBMIT_INTERRUPTED,
};
pub(crate) use self::os::share_check::ProjectFolder;
pub use self::os::share_check::{check_hub, check_member, export_of, ShareCheck};
pub use self::os::start::{start, start_in, StartReport, StartWaits};
pub use self::os::submit::{submit, submit_as, submit_in, SubmitReport};
#[cfg(any(test, feature = "test-support"))]
pub use self::os::view::test_views;
pub use self::os::view::{
    device_sources, member_location, merged_listing, open_view, view_at, view_for_local,
    ProjectView, NO_CONTACT,
};
pub use self::os::{calls, cleanup, freeze, jobs, members, pair_gate, requests, run_lock, tick};

pub use self::core::files::{
    FileKind, HeartbeatFile, HubAnswer, HubReplyFile, MemberFile, MemberStateFile, Request,
    RequestKind, RequestResult, EVERYONE,
};
pub use self::core::locator::{
    is_project_locator, parse as parse_locator, view_path, ProjectLocator, PROJECT_SCHEME,
    THIS_DEVICE,
};
pub use self::core::merge::{merge, same, MergedEntry, THIS};
pub use self::core::policy::{
    check_resolve, check_start, decide, normalize, path_facts, validate_work_folders, within,
    Change, PathFacts, WriteDecision, WriteFacts,
};
pub use self::core::protect::{
    binding_fingerprint, change_auth_fingerprint, change_auth_fingerprint_pair, glob_could_overlap,
    has_glob_meta, is_weakening_or_rebinding, lexical_key, lexical_overlaps, lexical_within,
    validate_doc, validate_entry, validate_owner_account, validate_protected_path, AccessKind,
    AccessReach, ProtectedArea, ProtectedProjectEntry, ProtectedProjectsDoc, ProtectionSource,
    EXTRA_HOOK_CONFIG_TAILS, PROTECTED_MAX_BYTES, PROTECTED_SCHEMA,
};
pub use self::core::rules::{ProjectRules, SetupRules, AMBIGUOUS_BUILD_NAMES, DEFAULT_EXCLUDES};
pub use self::core::shell_scan::{
    base_program, extract_script_path_tokens, scan_shell, se_admin_refusal, CandidateKind,
    PathCandidate, ScanReport, ShellDialect, ShellInput,
};
pub use self::core::signed::SignedFile;
pub use self::core::types::{
    is_project_id, validate_cache_minutes, validate_name, validate_order_text, Member,
    ProjectProtection, ProjectRecord, ProjectShared, Role, SharedMember, DEFAULT_CACHE_MINUTES,
    MAX_CACHE_MINUTES, MIN_CACHE_MINUTES, PROJECT_DIR,
};
pub use self::core::work::{
    acknowledge, open_requests, ConflictRecord, FreezeState, Keep, MemberSeen, PairFreeze,
    SessionMark, WorkFile, WorkState, STARTING_ORDER, SUBMITTING_ORDER,
};
pub use self::os::answers::{
    apply_reply, read_reply, update_reply, update_reply_locked, Applied, HubPlace,
};
pub use self::os::cache::{cache_root, sweep_all, ReadCache};
pub use self::os::jobs::{hold_storage, STORAGE_MISSING};
pub use self::os::member_state::{
    add_request, adopt_member, own_state, publish_own, publish_own_locked, read_fresh, record_seen,
    write_join_files, Fresh, OwnPlace, READ_LIMIT,
};
pub use self::os::path_id;
pub use self::os::platform::{
    current_os_account, fold_case, system_protected_path, verify_hook_program_trust,
};
#[cfg(windows)]
pub use self::os::platform::{
    ensure_strict_dir_at, lock_strict_file_at, read_strict_trusted_at, remove_strict_trusted_at,
    verify_handle_owner_and_dacl, verify_strict_dir,
};
#[cfg(target_os = "linux")]
pub use self::os::platform::{
    ensure_strict_directory_below, lock_strict_file_below, read_strict_trusted_below,
    remove_strict_file_below, trusted_directories_below, write_strict_file_below,
};
pub use self::os::protect::{
    check_control_plane, check_control_plane_for, check_control_plane_glob, check_direct_access,
    check_view_authorization, control_planes, evaluate_shell, evaluate_shell_in_view,
    evaluate_shell_with_env, inherited_path_vars, load_snapshot, load_snapshot_with,
    load_system_protection, parse_system_bytes, LocalProtection, ProtectionSnapshot,
    SystemProtection,
};
pub use self::os::protect_registry::{
    apply_doc_mutation, entry_for_record, mutate_system_registry, set_local_protection,
    LocalMutationOutcome, RegistryAction, RegistryMutationOutcome, WeakeningAuth,
};
pub use self::os::share_keys::{ContactKey, ShareKeys};
pub use self::os::shared_files::{
    check, device_file_name, heartbeat_path, join, member_path, publish, read_checked, read_signed,
    read_signed_within, reply_path, shared_path, state_path, write_signed, Checked,
};
#[cfg(any(test, feature = "test-support"))]
pub use self::os::signed_io::test_keys;
pub use self::os::signed_io::{open as open_signed, seal, ProjectKeys, StaticKeys};
pub use self::os::store::{
    relative_below, resolve_existing, unreadable_entry, ProjectLoad, ProjectStore, StoreGuard,
    PROJECTS_DIR,
};
pub use self::os::work::{
    write_check_in, write_check_local, write_check_local_in, write_check_with,
};

/// Local snapshots for cooperating agents; independent of the multi-device view.
pub use self::os::agent;
