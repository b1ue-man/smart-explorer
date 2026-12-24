//! Android OS adapter for `crate::mobile` (`R2-4-022`).
//!
//! Keeps target-specific bridges (`apps::os::platform::bridge`, Android exec
//! host activity/consent hooks, TCP listener admission, POSIX errno constants
//! for `SeDocumentsProvider`, and debug instrumentation fixtures) out of
//! `mobile/os/shared/`.
use std::sync::Arc;

use serde_json::{json, Value};

use crate::mobile::ApiError;
use crate::share::access_approval::ConsentNotifier;
use crate::share::tcp_forward::ListenerAdmission;

#[cfg(feature = "android-instrumentation-fixtures")]
#[path = "shared/domains/android_image_fixtures.rs"]
pub(crate) mod fixtures;

pub(crate) mod errno {
    pub(crate) use libc::{
        EACCES, EAGAIN, EBADF, EBUSY, ECONNREFUSED, ECONNRESET, EEXIST, EHOSTUNREACH, EINTR,
        EINVAL, EIO, EISDIR, ENETDOWN, ENETUNREACH, ENOENT, ENOMEM, ENOSPC, ENOTCONN, ENOTDIR,
        ENOTEMPTY, ENOTSUP, EROFS, ETIMEDOUT, EXDEV,
    };
}

pub(crate) fn tcp_bridge_admission() -> ListenerAdmission {
    ListenerAdmission::AnyLocal
}

pub(crate) fn handle_app_launch(
    method: &str,
    args: &Value,
    emit: fn(Value),
) -> Option<Result<Value, ApiError>> {
    use crate::apps::os::platform::bridge;
    if !matches!(
        method,
        "apps.hostRegister"
            | "apps.hostCatalog"
            | "apps.hostCatalogFailed"
            | "apps.hostLaunchResult"
            | "apps.hostConsent"
            | "apps.hostDeny"
    ) {
        return None;
    }
    let run = || -> Result<Value, ApiError> {
        let error = |e: std::io::Error| ApiError::new("app_launch", e.to_string());
        let string = |key: &str| {
            args.get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| ApiError::new("invalid", format!("Missing {key}")))
        };
        match method {
            "apps.hostRegister" => bridge::set_event_sink(emit).map_err(error)?,
            "apps.hostCatalog" => {
                let catalog = serde_json::from_value(
                    args.get("catalog")
                        .cloned()
                        .ok_or_else(|| ApiError::new("invalid", "Missing catalog"))?,
                )
                .map_err(|e| ApiError::new("invalid", e.to_string()))?;
                bridge::publish_catalog(string("challenge")?, catalog).map_err(error)?;
            }
            "apps.hostCatalogFailed" => {
                bridge::catalog_failed(string("challenge")?, string("reason")?).map_err(error)?
            }
            "apps.hostLaunchResult" => {
                let state = serde_json::from_value(
                    args.get("state")
                        .cloned()
                        .ok_or_else(|| ApiError::new("invalid", "Missing state"))?,
                )
                .map_err(|e| ApiError::new("invalid", e.to_string()))?;
                bridge::finish_launch(string("challenge")?, state, string("reason")?.into())
                    .map_err(error)?;
            }
            "apps.hostConsent" => bridge::confirm_local(string("request_id")?).map_err(error)?,
            "apps.hostDeny" => bridge::deny_local(string("request_id")?).map_err(error)?,
            _ => return Err(ApiError::new("invalid", "Unknown local app host method")),
        }
        Ok(json!({}))
    };
    Some(run())
}

pub(crate) fn exec_host_activity() -> u64 {
    crate::share::exec_host_activity()
}

pub(crate) fn install_exec_host_hooks(wake: fn(), notifier: Arc<dyn ConsentNotifier>) {
    crate::share::set_exec_host_listener(wake);
    crate::share::consent_launch::approvals().set_notifier(notifier);
}

#[cfg(feature = "android-instrumentation-fixtures")]
pub(crate) fn observe_capture_begin(session: u64, generation: u64) {
    if generation != 0 {
        crate::screen::os::android_capture_fixture::observed_begin(session, generation);
    }
}

#[cfg(not(feature = "android-instrumentation-fixtures"))]
pub(crate) fn observe_capture_begin(_session: u64, _generation: u64) {}

#[cfg(feature = "android-instrumentation-fixtures")]
pub(crate) fn take_fixture_login_frame(id: u64) -> Option<Option<crate::login::ViewerFrame>> {
    crate::mobile::domains::login_image_fixture::take(id)
}

#[cfg(not(feature = "android-instrumentation-fixtures"))]
pub(crate) fn take_fixture_login_frame(_id: u64) -> Option<Option<crate::login::ViewerFrame>> {
    None
}

#[cfg(feature = "android-instrumentation-fixtures")]
pub(crate) fn close_fixture_login(id: u64) {
    crate::mobile::domains::login_image_fixture::close(id);
}

#[cfg(not(feature = "android-instrumentation-fixtures"))]
pub(crate) fn close_fixture_login(_id: u64) {}
