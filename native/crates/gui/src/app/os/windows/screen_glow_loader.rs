//! Native OpenGL entrypoint resolution and texture allocation for `egui_glow` (Windows).
use std::{
    ffi::{c_void, CStr},
    num::NonZeroU32,
};

use eframe::egui_glow::{glow, GlOperationError};

pub(in crate::app) type GenTextures = unsafe extern "system" fn(i32, *mut u32);

pub(in crate::app) fn resolve_gen_textures(
    get_proc: Option<&dyn Fn(&CStr) -> *const c_void>,
) -> Result<GenTextures, String> {
    let name = CStr::from_bytes_with_nul(b"glGenTextures\0").map_err(|e| e.to_string())?;
    let address =
        get_proc.ok_or_else(|| "GL context has no function loader".to_owned())?(name);
    if address.is_null() {
        return Err("GL context has no glGenTextures".into());
    }
    // SAFETY: `get_proc` resolves the active WGL/EGL context's `glGenTextures` entrypoint.
    Ok(unsafe { std::mem::transmute::<*const c_void, GenTextures>(address) })
}

pub(in crate::app) fn native_texture(
    create: GenTextures,
) -> Result<glow::Texture, GlOperationError> {
    let mut name = 0;
    unsafe {
        create(1, &mut name);
    }
    NonZeroU32::new(name)
        .map(glow::NativeTexture)
        .ok_or_else(GlOperationError::texture_creation_failed)
}
