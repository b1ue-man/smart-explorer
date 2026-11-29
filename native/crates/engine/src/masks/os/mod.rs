//! Host side of the mask lists: the sealed store in the app data, the side
//! records in the se secret store, the integrity guard and the guarded
//! paths. Platform facts (system configuration directories of the agent
//! hosts, case rules of paths, the code pages of the system) come from the
//! per-OS adapters.
#[path = "shared/guard.rs"]
pub(crate) mod guard;
#[path = "shared/guarded.rs"]
pub(crate) mod guarded;
#[path = "shared/side.rs"]
mod side;
#[path = "shared/store.rs"]
pub(crate) mod store;
#[path = "shared/store_admin.rs"]
mod store_admin;
#[path = "shared/store_lock.rs"]
pub(crate) mod store_lock;
#[path = "shared/system_set.rs"]
pub(crate) mod system_set;

#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(not(windows))]
#[path = "linux_os.rs"]
mod platform;

#[cfg(windows)]
#[path = "codepages_windows.rs"]
mod codepages;
#[cfg(not(windows))]
#[path = "codepages_linux_os.rs"]
mod codepages;

#[cfg(test)]
#[path = "shared/guarded_tests.rs"]
mod guarded_tests;
#[cfg(test)]
#[path = "shared/store_lock_tests.rs"]
mod store_lock_tests;
#[cfg(test)]
#[path = "shared/store_random_tests.rs"]
mod store_random_tests;
#[cfg(test)]
#[path = "shared/store_tests.rs"]
mod store_tests;
