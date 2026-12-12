// Share filesystem host adapters. Included in the Share namespace.
#[path = "shared/analysis_spool.rs"]
mod analysis_spool;
#[path = "shared/analysis_tasks.rs"]
mod analysis_tasks;
#[path = "shared/fs_host_destructive.rs"]
mod fs_host_destructive;
#[path = "shared/fs_host_policy.rs"]
mod fs_host_policy;
#[cfg(test)]
#[path = "shared/fs_host_policy_task_tests.rs"]
mod fs_host_policy_task_tests;
#[path = "shared/fs_local_paths.rs"]
mod fs_local_paths;
#[path = "shared/host_duplicate_verify.rs"]
mod host_duplicate_verify;
#[path = "shared/host_hash_file.rs"]
mod host_hash_file;
#[path = "shared/host_hash_walk.rs"]
mod host_hash_walk;
#[path = "shared/host_list.rs"]
mod host_list;
#[path = "shared/host_mutations.rs"]
mod host_mutations;
#[path = "shared/host_partner.rs"]
mod host_partner;
#[path = "shared/host_remove_tree.rs"]
mod host_remove_tree;
#[path = "shared/host_stream.rs"]
mod host_stream;
#[path = "shared/host_watch.rs"]
mod host_watch;
#[path = "shared/storage_analysis_host.rs"]
mod storage_analysis_host;
#[path = "shared/storage_duplicate_host.rs"]
mod storage_duplicate_host;
#[path = "shared/storage_roots.rs"]
mod storage_roots;
