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

#[path = "shared/answers.rs"]
pub mod answers;
#[path = "shared/cache.rs"]
pub mod cache;
#[path = "shared/member_state.rs"]
pub mod member_state;
#[path = "shared/shared_files.rs"]
pub mod shared_files;
#[path = "shared/share_keys.rs"]
pub mod share_keys;
#[path = "shared/signed_io.rs"]
pub mod signed_io;
#[path = "shared/store.rs"]
pub mod store;
