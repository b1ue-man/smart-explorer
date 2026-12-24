//! Explicit generation and native-owned direct buffers for Android capture.
use jni::{
    objects::{JByteBuffer, JObject},
    sys::{jboolean, jint, jlong},
    Env, EnvUnowned, Outcome,
};

fn run_capture<'local, T>(
    unowned: &mut EnvUnowned<'local>,
    name: &str,
    fallback: impl FnOnce() -> T,
    work: impl FnOnce(&mut Env<'local>) -> jni::errors::Result<T>,
) -> T {
    let outcome = unowned
        .with_env(|env| -> jni::errors::Result<T> {
            let result = work(&mut *env);
            if result.is_err() {
                super::clear_pending_exception(env);
            }
            result
        })
        .into_outcome();
    match outcome {
        Outcome::Ok(value) => value,
        Outcome::Err(error) => {
            super::clear_unowned_exception(unowned);
            super::log_error(&format!("{name}: {error}"));
            fallback()
        }
        Outcome::Panic(_) => {
            super::clear_unowned_exception(unowned);
            super::log_error(&format!("{name}: Panik in der JNI-Brücke"));
            fallback()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenCaptureBegin(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    session: jlong,
    width: jint,
    height: jint,
    kind: jint,
) -> jlong {
    run_capture(&mut env, "screenCaptureBegin", || 0, |_| {
        let (Ok(session), Ok(width), Ok(height), Ok(kind)) = (
            u64::try_from(session),
            u32::try_from(width),
            u32::try_from(height),
            u32::try_from(kind),
        ) else {
            return Ok(0);
        };
        Ok(smart_explorer::mobile::screen_capture_begin(session, width, height, kind) as jlong)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenCaptureClaim(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    session: jlong,
    generation: jlong,
    owner: jint,
    bytes: jlong,
    buffer: jboolean,
) -> jlong {
    run_capture(&mut env, "screenCaptureClaim", || 0, |_| {
        let (Ok(session), Ok(generation), Ok(owner), Ok(bytes)) = (
            u64::try_from(session),
            u64::try_from(generation),
            u32::try_from(owner),
            u64::try_from(bytes),
        ) else {
            return Ok(0);
        };
        Ok(smart_explorer::mobile::screen_capture_claim(
            session, generation, owner, bytes, buffer,
        ) as jlong)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenCaptureBuffer<
    'local,
>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    token: jlong,
) -> JByteBuffer<'local> {
    run_capture(&mut unowned, "screenCaptureBuffer", JByteBuffer::default, |env| {
        let Some((address, length)) = u64::try_from(token)
            .ok()
            .and_then(smart_explorer::mobile::screen_capture_address)
        else {
            return Ok(JByteBuffer::default());
        };
        // SAFETY: the native arena owns this fixed allocation. The sole Kotlin
        // CaptureBuffer owner holds token through every access; duplicates are
        // scoped, and release runs only after its final reader exits.
        unsafe { env.new_direct_byte_buffer(address as *mut u8, length) }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenCaptureRelease(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    token: jlong,
) {
    run_capture(&mut env, "screenCaptureRelease", || (), |_| {
        if let Ok(token) = u64::try_from(token) {
            smart_explorer::mobile::screen_capture_release(token);
        }
        Ok(())
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_screenPushAdmitted<
    'local,
>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
    generation: jlong,
    src: JByteBuffer<'local>,
    offset: jint,
    length: jint,
    pts_us: jlong,
    flags: jint,
) -> jint {
    run_capture(&mut unowned, "screenPushAdmitted", || -3, |env| {
        let (Ok(session), Ok(generation)) = (u64::try_from(session), u64::try_from(generation))
        else {
            return Ok(-3);
        };
        Ok(
            super::screen_jni::with_direct_bytes(env, &src, offset, length, |bytes| {
                smart_explorer::mobile::screen_push_admitted(
                    session,
                    generation,
                    bytes,
                    u64::try_from(pts_us).unwrap_or(0),
                    flags as u32,
                )
            })
            .unwrap_or(-3),
        )
    })
}
