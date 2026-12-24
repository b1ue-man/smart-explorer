//! Binary path of this phone as screen host (SCR-M8, C4): pictures of the
//! app's MediaCodec encoder or accessibility stills go to the core with
//! `screenPush` from a direct `ByteBuffer` (no copy into a Java array), and
//! the app takes the core's control messages with `screenControl`. As viewer
//! (SCR-M9) the app takes the pictures of a session with `screenPull` into
//! the decoder's direct input buffer. No call throws a Java exception; a
//! picture's bytes are never logged.
use jni::objects::{JByteBuffer, JObject, JString};
use jni::sys::{jint, jlong};
use jni::{Env, EnvUnowned, Outcome};
use std::time::Duration;

/// `screenPush` answer when the bridge itself failed (buffer unreadable).
const PUSH_BRIDGE_ERROR: jint = -3;
/// `screenPull` answer when the bridge itself failed (buffer not direct).
const PULL_BRIDGE_ERROR: jint = -4;

fn direct_buffer_parts(env: &mut Env<'_>, buf: &JByteBuffer<'_>) -> Option<(*mut u8, usize)> {
    let address = match env.get_direct_buffer_address(buf) {
        Ok(addr) => addr,
        Err(_) => {
            super::clear_pending_exception(env);
            return None;
        }
    };
    let capacity = match env.get_direct_buffer_capacity(buf) {
        Ok(cap) => cap,
        Err(_) => {
            super::clear_pending_exception(env);
            return None;
        }
    };
    if address.is_null() || capacity > isize::MAX as usize {
        return None;
    }
    Some((address, capacity))
}

/// Runs `read` on the bytes `offset..offset + length` of the direct buffer
/// `src`; `None` when the buffer is not direct or the range does not fit.
pub(super) fn with_direct_bytes<R>(
    env: &mut Env<'_>,
    src: &JByteBuffer<'_>,
    offset: jint,
    length: jint,
    read: impl FnOnce(&[u8]) -> R,
) -> Option<R> {
    let start = usize::try_from(offset).ok()?;
    let length = usize::try_from(length).ok()?;
    let (address, capacity) = direct_buffer_parts(env, src)?;
    if length > isize::MAX as usize || start.checked_add(length)? > capacity {
        return None;
    }
    // SAFETY: the range lies within the buffer's capacity (checked above);
    // the app keeps the buffer alive and unwritten while this JNI call runs
    // (it hands the buffer over until the call returns), and the slice does
    // not leave `read`.
    let bytes = unsafe { std::slice::from_raw_parts(address.add(start).cast_const(), length) };
    Some(read(bytes))
}

/// Runs `write` on the whole direct buffer `dst`; `None` when the buffer is
/// not direct or has no address.
fn with_direct_bytes_mut<R>(
    env: &mut Env<'_>,
    dst: &JByteBuffer<'_>,
    write: impl FnOnce(&mut [u8]) -> R,
) -> Option<R> {
    let (address, capacity) = direct_buffer_parts(env, dst)?;
    // SAFETY: the address and capacity are the buffer's own; the app hands
    // the buffer over (the decoder's input buffer, not yet queued) and does
    // not touch it until this JNI call returns; the slice does not leave
    // `write`.
    let bytes = unsafe { std::slice::from_raw_parts_mut(address, capacity) };
    Some(write(bytes))
}

/// `external fun screenPush(session: Long, src: ByteBuffer, offset: Int,
/// length: Int, ptsUs: Long, flags: Int): Int` — 0 taken, −1 unknown or
/// ended session, −2 empty or too large, −3 the buffer was not readable.
#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenPush<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
    src: JByteBuffer<'local>,
    offset: jint,
    length: jint,
    pts_us: jlong,
    flags: jint,
) -> jint {
    let outcome = unowned
        .with_env(|env| -> jni::errors::Result<jint> {
            let Ok(session) = u64::try_from(session) else {
                return Ok(PUSH_BRIDGE_ERROR);
            };
            let pts = u64::try_from(pts_us).unwrap_or(0);
            let pushed = with_direct_bytes(env, &src, offset, length, |bytes| {
                smart_explorer::mobile::screen_push(session, bytes, pts, flags as u32)
            });
            super::clear_pending_exception(env);
            Ok(pushed.unwrap_or(PUSH_BRIDGE_ERROR))
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(code) => code,
        Outcome::Err(error) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error(&format!("screenPush: {error}"));
            PUSH_BRIDGE_ERROR
        }
        Outcome::Panic(_) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error("screenPush: Panik in der JNI-Brücke");
            PUSH_BRIDGE_ERROR
        }
    }
}

/// `external fun screenControl(session: Long, timeoutMs: Int): String?` —
/// the next control message (JSON) or `null` after the timeout.
#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenControl<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
    timeout_ms: jint,
) -> JString<'local> {
    let outcome = unowned
        .with_env(|env| -> jni::errors::Result<JString<'local>> {
            let Ok(session) = u64::try_from(session) else {
                return Ok(JString::default());
            };
            let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
            let result = match smart_explorer::mobile::screen_control(session, timeout) {
                Some(message) => JString::from_str(env, message),
                None => Ok(JString::default()),
            };
            if result.is_err() {
                super::clear_pending_exception(env);
            }
            result
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(text) => text,
        Outcome::Err(error) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error(&format!("screenControl: {error}"));
            JString::default()
        }
        Outcome::Panic(_) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error("screenControl: Panik in der JNI-Brücke");
            JString::default()
        }
    }
}

/// `external fun screenPull(session: Long, dst: ByteBuffer, timeoutMs: Int):
/// Int` — returns bytes written, −1 timeout, −2 ended, −3 too small, −4 not direct.
#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenPull<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
    dst: JByteBuffer<'local>,
    timeout_ms: jint,
) -> jint {
    let outcome = unowned
        .with_env(|env| -> jni::errors::Result<jint> {
            let Ok(session) = u64::try_from(session) else {
                return Ok(PULL_BRIDGE_ERROR);
            };
            let timeout = Duration::from_millis(u64::try_from(timeout_ms).unwrap_or(0));
            let pulled = with_direct_bytes_mut(env, &dst, |bytes| {
                smart_explorer::mobile::screen_pull(session, bytes, timeout)
            });
            super::clear_pending_exception(env);
            Ok(pulled.unwrap_or(PULL_BRIDGE_ERROR))
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(code) => code,
        Outcome::Err(error) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error(&format!("screenPull: {error}"));
            PULL_BRIDGE_ERROR
        }
        Outcome::Panic(_) => {
            super::clear_unowned_exception(&mut unowned);
            super::log_error("screenPull: Panik in der JNI-Brücke");
            PULL_BRIDGE_ERROR
        }
    }
}
