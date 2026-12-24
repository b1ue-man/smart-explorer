//! Android core facade: JSON commands, tasks and events behind the JNI
//! bridge (`native/android-bridge`). The contract is
//! `docs/superpowers/plans/2026-09-25-android-apk/api.md`; `init`, `call` and
//! `poll_events` answer `{"ok": …}` or `{"err": {"kind", "message"}}`.
//!
//! Compiled for Android and for the Linux unit tests only. This module owns
//! the protocol, the task register, the event queue, the backend pool and the
//! file methods (`sys.* task.* loc.* fs.* scan.* index.* trash.*`), the
//! content search (`search.content.*`), the text view (`text.*`) and its
//! language packs (`languages.*`); every other method goes to
//! `domains::dispatch`.

#[path = "core/args.rs"]
mod args;
#[path = "core/config.rs"]
mod config;
#[path = "os/shared/content_search.rs"]
mod content_search;
#[path = "core/crumbs.rs"]
mod crumbs;
#[path = "os/shared/delete.rs"]
mod delete;
#[path = "os/shared/dispatch.rs"]
mod dispatch;
#[path = "os/shared/domains/mod.rs"]
mod domains;
#[path = "os/shared/drive.rs"]
mod drive;
#[path = "os/shared/edits.rs"]
mod edits;
#[path = "os/shared/edits_store.rs"]
mod edits_store;
#[path = "core/entry.rs"]
mod entry;
#[path = "core/error.rs"]
mod error;
#[path = "core/events.rs"]
mod events;
#[path = "os/shared/fs_edit.rs"]
mod fs_edit;
#[path = "os/shared/fs_list.rs"]
mod fs_list;
#[path = "os/shared/import.rs"]
mod import;
#[path = "os/shared/index.rs"]
mod index;
#[path = "os/shared/init.rs"]
mod init;
#[path = "os/shared/languages.rs"]
mod languages;
#[path = "core/location.rs"]
mod location;
#[path = "os/shared/places.rs"]
mod places;
#[path = "os/shared/pool.rs"]
mod pool;
#[path = "os/shared/runtime.rs"]
mod runtime;
#[path = "os/shared/scan.rs"]
mod scan;
#[path = "core/scanview.rs"]
mod scanview;
#[path = "os/shared/store.rs"]
mod store;
#[path = "os/shared/sys.rs"]
mod sys;
#[path = "core/tasks.rs"]
mod tasks;
#[path = "core/text_find.rs"]
mod text_find;
#[path = "core/text_json.rs"]
mod text_json;
#[path = "os/shared/text_view.rs"]
mod text_view;
#[path = "os/shared/transfer.rs"]
mod transfer;
#[path = "os/shared/trash.rs"]
mod trash;
#[cfg(target_os = "android")]
#[path = "os/platform_android.rs"]
mod os_platform;
#[cfg(not(target_os = "android"))]
#[path = "os/platform_host.rs"]
mod os_platform;
#[path = "os/unix_fd.rs"]
mod unix_fd;

#[cfg(test)]
#[path = "core/tests.rs"]
mod core_tests;
#[cfg(test)]
#[path = "os/shared/tests.rs"]
mod facade_tests;
#[cfg(test)]
#[path = "os/shared/review_m7_runtime_tests.rs"]
mod review_m7_runtime_tests;

#[allow(unused_imports)]
pub(crate) use config::HostSettings;
#[cfg(all(target_os = "android", feature = "android-instrumentation-fixtures"))]
pub use os_platform::fixtures::{
    android_fixture_capture_consume_still, android_fixture_capture_finish,
    android_fixture_capture_open, android_fixture_capture_pull_address,
    android_fixture_capture_release_reader, android_fixture_capture_release_viewer,
    android_fixture_capture_retire, android_fixture_capture_state, android_fixture_login_enqueue,
    android_fixture_login_finish, android_fixture_login_open, android_fixture_login_state,
};
/// This phone as screen host (SCR-M8) and viewer (SCR-M9): `screenPush`,
/// `screenControl` and `screenPull` of the JNI bridge.
pub use domains::{doc_fsync, doc_open, doc_read, doc_release, doc_size, doc_write};
pub use domains::{
    login_bitmap_take, login_close, login_image_owner_close, login_image_owner_create,
    login_release, login_render_target_claim, LoginBitmapLease, LoginBitmapTicket,
    LoginRenderTarget,
};
pub use domains::{
    screen_capture_address, screen_capture_begin, screen_capture_claim, screen_capture_release,
    screen_push_admitted,
};
pub use domains::{screen_control, screen_pull, screen_push};
pub(crate) use error::ApiError;
pub(crate) use runtime::{Runtime, TaskCtx};

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

/// Longest wait of one `poll_events`.
const MAX_POLL_WAIT: Duration = Duration::from_secs(30);

fn guarded(run: impl FnOnce() -> Result<serde_json::Value, ApiError>) -> String {
    let result = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
        Err(ApiError::internal(
            "Interner Fehler im Kern (Details im Absturzprotokoll)",
        ))
    });
    error::envelope(result)
}

/// First call: configures the host values and starts the runtime; later
/// calls only update the storage volumes. Never waits on network or daemon.
pub fn init(config: &str) -> String {
    guarded(|| init::init(config))
}

/// Runs one method synchronously (long work is started as a task).
pub fn call(method: &str, args: &str) -> String {
    guarded(|| {
        let rt = Runtime::get()?;
        let args: serde_json::Value = if args.trim().is_empty() {
            serde_json::Value::Object(Default::default())
        } else {
            serde_json::from_str(args)
                .map_err(|error| ApiError::invalid(format!("Argumente: {error}")))?
        };
        dispatch::dispatch(rt, method, &args)
    })
}

/// Waits up to `timeout` for events and returns at most 256 of them.
pub fn poll_events(timeout: Duration) -> String {
    guarded(|| {
        let rt = Runtime::get()?;
        let events = rt.hub().poll(timeout.min(MAX_POLL_WAIT));
        Ok(serde_json::Value::Array(events))
    })
}
