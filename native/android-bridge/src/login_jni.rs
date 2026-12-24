//! Immediate login control; independent of bitmap and renderer ownership.
use jni::{objects::JObject, sys::jlong, EnvUnowned, Outcome};

fn run_void(unowned: &mut EnvUnowned<'_>, name: &str, work: impl FnOnce()) {
    match unowned
        .with_env(|env| -> jni::errors::Result<()> {
            work();
            super::clear_pending_exception(env);
            Ok(())
        })
        .into_outcome()
    {
        Outcome::Ok(()) => {}
        Outcome::Err(error) => {
            super::clear_unowned_exception(unowned);
            super::log_error(&format!("{name}: {error}"));
        }
        Outcome::Panic(_) => {
            super::clear_unowned_exception(unowned);
            super::log_error(&format!("{name}: Panik in der JNI-Brücke"));
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginClose<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
) {
    run_void(&mut unowned, "loginClose", || {
        if let Ok(id) = u64::try_from(session) {
            smart_explorer::mobile::login_close(id);
        }
    });
}

#[no_mangle]
pub extern "system" fn Java_app_smartexplorer_android_core_NativeBridge_loginRelease<'local>(
    mut unowned: EnvUnowned<'local>,
    _this: JObject<'local>,
    session: jlong,
) {
    run_void(&mut unowned, "loginRelease", || {
        if let Ok(id) = u64::try_from(session) {
            smart_explorer::mobile::login_release(id);
        }
    });
}
