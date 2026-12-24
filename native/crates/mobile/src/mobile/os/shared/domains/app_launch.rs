//! Local Kotlin/JNI half of P5, not a remotely callable launch-authority API.
//! Main integrates `handle` in domains::dispatch and installs the Android bridge
//! result/consent sinks using the original authenticated peer's E4 context.
use crate::mobile::{ApiError, Runtime};
use serde_json::Value;

pub(super) fn handle(method: &str, args: &Value) -> Option<Result<Value, ApiError>> {
    crate::mobile::os_platform::handle_app_launch(method, args, emit)
}

fn emit(event: Value) {
    if let Some(rt) = Runtime::installed() {
        rt.emit(event);
    }
}
