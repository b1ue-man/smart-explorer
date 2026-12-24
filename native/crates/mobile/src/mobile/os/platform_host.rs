//! Non-Android host adapter for `crate::mobile` unit tests (`R2-4-022`).
//!
//! Provides portable host stand-ins so `mobile/os/shared/` stays free of
//! `#[cfg(target_os = ...)]` branches and direct `libc` imports.
use std::sync::Arc;

use serde_json::Value;

use crate::mobile::ApiError;
use crate::share::access_approval::ConsentNotifier;
use crate::share::tcp_forward::ListenerAdmission;

#[cfg(unix)]
pub(crate) mod errno {
    pub(crate) use libc::{
        EACCES, EAGAIN, EBADF, EBUSY, ECONNREFUSED, ECONNRESET, EEXIST, EHOSTUNREACH, EINTR,
        EINVAL, EIO, EISDIR, ENETDOWN, ENETUNREACH, ENOENT, ENOMEM, ENOSPC, ENOTCONN, ENOTDIR,
        ENOTEMPTY, ENOTSUP, EROFS, ETIMEDOUT, EXDEV,
    };
}

#[cfg(not(unix))]
pub(crate) mod errno {
    pub(crate) const ENOENT: i32 = 2;
    pub(crate) const EINTR: i32 = 4;
    pub(crate) const EIO: i32 = 5;
    pub(crate) const EBADF: i32 = 9;
    pub(crate) const EAGAIN: i32 = 11;
    pub(crate) const ENOMEM: i32 = 12;
    pub(crate) const EACCES: i32 = 13;
    pub(crate) const EBUSY: i32 = 16;
    pub(crate) const EEXIST: i32 = 17;
    pub(crate) const EXDEV: i32 = 18;
    pub(crate) const ENOTDIR: i32 = 20;
    pub(crate) const EISDIR: i32 = 21;
    pub(crate) const EINVAL: i32 = 22;
    pub(crate) const ENOSPC: i32 = 28;
    pub(crate) const EROFS: i32 = 30;
    pub(crate) const ENOTEMPTY: i32 = 39;
    pub(crate) const ENOTSUP: i32 = 95;
    pub(crate) const ENETDOWN: i32 = 100;
    pub(crate) const ENETUNREACH: i32 = 101;
    pub(crate) const ECONNRESET: i32 = 104;
    pub(crate) const ENOTCONN: i32 = 107;
    pub(crate) const ETIMEDOUT: i32 = 110;
    pub(crate) const ECONNREFUSED: i32 = 111;
    pub(crate) const EHOSTUNREACH: i32 = 113;
}

pub(crate) fn tcp_bridge_admission() -> ListenerAdmission {
    ListenerAdmission::SameAccount
}

pub(crate) fn handle_app_launch(
    _method: &str,
    _args: &Value,
    _emit: fn(Value),
) -> Option<Result<Value, ApiError>> {
    None
}

pub(crate) fn exec_host_activity() -> u64 {
    0
}

pub(crate) fn install_exec_host_hooks(_wake: fn(), _notifier: Arc<dyn ConsentNotifier>) {}

pub(crate) fn observe_capture_begin(_session: u64, _generation: u64) {}

pub(crate) fn take_fixture_login_frame(_id: u64) -> Option<Option<crate::login::ViewerFrame>> {
    None
}

pub(crate) fn close_fixture_login(_id: u64) {}
