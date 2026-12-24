//! Opaque login picture transfer. These methods never export a whole pixel buffer.
use jni::{
    objects::{JObject, JString},
    sys::{jint, jlong},
    Env, EnvUnowned, Outcome,
};

fn key(owner: jlong, picture: jlong, generation: jlong) -> Option<super::login_bitmap_owner::Key> {
    Some((
        u64::try_from(owner).ok()?,
        u64::try_from(picture).ok()?,
        u64::try_from(generation).ok()?,
    ))
}

fn finish_with_fallback<'local, T>(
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
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginImageOwnerCreate(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    heap: jlong,
) -> jlong {
    finish_with_fallback(&mut env, "loginImageOwnerCreate", || 0, |_| {
        Ok(u64::try_from(heap)
            .ok()
            .map_or(0, smart_explorer::mobile::login_image_owner_create) as jlong)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginImageOwnerClose(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    owner: jlong,
) {
    finish_with_fallback(&mut env, "loginImageOwnerClose", || (), |_| {
        if let Ok(owner) = u64::try_from(owner) {
            smart_explorer::mobile::login_image_owner_close(owner);
        }
        Ok(())
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginBitmapTake<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
    owner: jlong,
) -> JString<'local> {
    finish_with_fallback(&mut unowned, "loginBitmapTake", JString::default, |env| {
        let (Ok(session), Ok(owner)) = (u64::try_from(session), u64::try_from(owner)) else {
            return JString::from_str(env, "");
        };
        let ticket = match smart_explorer::mobile::login_bitmap_take(session, owner) {
            Ok(Some(ticket)) => ticket,
            Ok(None) => return JString::from_str(env, ""),
            Err(error) => {
                super::log_error(&error);
                return Ok(JString::default());
            }
        };
        let text = super::login_bitmap_owner::create(env, ticket)?;
        let Some(text) = text else {
            return JString::from_str(env, "");
        };
        match JString::from_str(env, &text) {
            Ok(result) => Ok(result),
            Err(error) => {
                super::clear_pending_exception(env);
                // Descriptor creation failed after publication into the registry.
                super::login_bitmap_owner::discard_descriptor(env, owner, &text);
                super::clear_pending_exception(env);
                Err(error)
            }
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginBitmapDiscard<
    'local,
>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    owner: jlong,
    descriptor: JString<'local>,
) {
    finish_with_fallback(&mut unowned, "loginBitmapDiscard", || (), |env| {
        if let Ok(owner) = u64::try_from(owner) {
            let descriptor = descriptor.try_to_string(env)?;
            super::login_bitmap_owner::discard_descriptor(env, owner, &descriptor);
            super::clear_pending_exception(env);
        }
        Ok(())
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginBitmapBorrow<
    'local,
>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    owner: jlong,
    picture: jlong,
    generation: jlong,
) -> JObject<'local> {
    finish_with_fallback(&mut unowned, "loginBitmapBorrow", JObject::default, |env| {
        match key(owner, picture, generation) {
            Some(key) => super::login_bitmap_owner::borrow(env, key),
            None => Ok(JObject::default()),
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginBitmapEndBorrow(
    mut unowned: EnvUnowned<'_>,
    _this: JObject<'_>,
    owner: jlong,
    picture: jlong,
    generation: jlong,
) {
    finish_with_fallback(&mut unowned, "loginBitmapEndBorrow", || (), |env| {
        if let Some(key) = key(owner, picture, generation) {
            super::login_bitmap_owner::end_borrow(env, key);
            super::clear_pending_exception(env);
        }
        Ok(())
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginBitmapRetire(
    mut unowned: EnvUnowned<'_>,
    _this: JObject<'_>,
    owner: jlong,
    picture: jlong,
    generation: jlong,
) {
    finish_with_fallback(&mut unowned, "loginBitmapRetire", || (), |env| {
        if let Some(key) = key(owner, picture, generation) {
            super::login_bitmap_owner::retire(env, key);
            super::clear_pending_exception(env);
        }
        Ok(())
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginRenderTargetClaim(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    owner: jlong,
    width: jint,
    height: jint,
) -> jlong {
    finish_with_fallback(&mut env, "loginRenderTargetClaim", || 0, |_| {
        let (Ok(owner), Ok(width), Ok(height)) = (
            u64::try_from(owner),
            u32::try_from(width),
            u32::try_from(height),
        ) else {
            return Ok(0);
        };
        Ok(super::login_bitmap_owner::target_claim(owner, width, height) as jlong)
    })
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginRenderTargetRelease(
    mut env: EnvUnowned<'_>,
    _this: JObject<'_>,
    owner: jlong,
    target: jlong,
) {
    finish_with_fallback(&mut env, "loginRenderTargetRelease", || (), |_| {
        if let (Ok(owner), Ok(target)) = (u64::try_from(owner), u64::try_from(target)) {
            super::login_bitmap_owner::target_release(owner, target);
        }
        Ok(())
    });
}
