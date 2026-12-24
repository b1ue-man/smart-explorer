//! The input desktop of the thread that duplicates (plan 2026-11-17 P9).
//!
//! `DuplicateOutput` duplicates the desktop of the calling thread's desktop
//! only while that desktop is the input desktop. A process that runs as
//! LOCAL_SYSTEM in the user's window station (the verified login helper,
//! `login_source.rs`) or a thread that was started while another desktop was
//! the input one keeps its old desktop after a switch (UAC prompt, lock
//! screen and back) and gets `E_ACCESSDENIED` or `DXGI_ERROR_ACCESS_LOST`
//! for every new duplication. Sunshine therefore puts its capture thread on
//! the input desktop before each duplication (`syncThreadDesktop` in
//! `src/platform/windows/misc.cpp`: `OpenInputDesktop` with
//! `GENERIC_ALL`, `SetThreadDesktop`, `CloseDesktop`). This does the same,
//! and only when the names differ, so an ordinary user process, whose thread
//! is on `Default` and who cannot open the secure desktop, is not touched.
use windows::Win32::Foundation::{GENERIC_ALL, HANDLE};
use windows::Win32::System::StationsAndDesktops::{
    CloseDesktop, GetThreadDesktop, GetUserObjectInformationW, OpenInputDesktop, SetThreadDesktop,
    DESKTOP_ACCESS_FLAGS, DESKTOP_CONTROL_FLAGS, HDESK, UOI_NAME,
};
use windows::Win32::System::Threading::GetCurrentThreadId;

/// UTF-16 units read of a desktop name.
const NAME_UNITS: usize = 256;

fn name_of(desktop: HDESK) -> Option<String> {
    let mut name = [0u16; NAME_UNITS];
    let mut needed = 0u32;
    // SAFETY: a desktop handle is a user object handle; the buffer holds
    // `NAME_UNITS` units and the length passed is its size in bytes.
    unsafe {
        GetUserObjectInformationW(
            HANDLE(desktop.0),
            UOI_NAME,
            Some(name.as_mut_ptr().cast::<std::ffi::c_void>()),
            (NAME_UNITS * 2) as u32,
            Some(&mut needed),
        )
    }
    .ok()?;
    let end = name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(NAME_UNITS);
    Some(String::from_utf16_lossy(&name[..end]))
}

struct Attached {
    original: HDESK, // borrowed from GetThreadDesktop, never closed here
    owned: HDESK,
}

fn close(desktop: HDESK) {
    // SAFETY: an OpenInputDesktop handle no longer bound to this thread.
    if let Err(error) = unsafe { CloseDesktop(desktop) } {
        eprintln!("screen capture: CloseDesktop: {error}");
    }
}

// Only the handle we opened belongs to us. A failed reset must never
// be followed by closing a handle that might still be bound.
fn detach<T: Copy + Eq, E>(
    current: T,
    original: T,
    owned: T,
    restore: impl FnOnce(T) -> Result<(), E>,
    release: impl FnOnce(T),
) -> Result<(), E> {
    if current == owned {
        restore(original)?;
    }
    release(owned);
    Ok(())
}

impl Drop for Attached {
    fn drop(&mut self) {
        // SAFETY: the guard lives only on the owning thread. The original
        // is borrowed, the owned handle is released after a successful reset.
        let result = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.and_then(|current| {
            detach(current, self.original, self.owned, |handle| unsafe {
                SetThreadDesktop(handle)
            }, close)
        });
        if let Err(error) = result {
            eprintln!("screen capture: restore desktop: {error}");
        }
    }
}

thread_local! {
    static ATTACHED: std::cell::RefCell<Option<Attached>> = const { std::cell::RefCell::new(None) };
}

/// Puts the calling thread on the input desktop when it is on another one.
pub(super) fn attach() {
    // SAFETY: no handle is inherited; ownership passes to ATTACHED only
    // after a successful switch.
    let Ok(input) = (unsafe {
        OpenInputDesktop(
            DESKTOP_CONTROL_FLAGS(0),
            false,
            DESKTOP_ACCESS_FLAGS(GENERIC_ALL.0),
        )
    }) else {
        // The secure desktop of a user process: capture pauses there.
        return;
    };
    // SAFETY: only borrow this thread's current desktop.
    let Ok(current) = (unsafe { GetThreadDesktop(GetCurrentThreadId()) }) else {
        close(input);
        return;
    };
    let (Some(wanted), Some(previous)) = (name_of(input), name_of(current)) else {
        close(input);
        return;
    };
    if wanted == previous {
        close(input);
        return;
    }
    ATTACHED.with(|attached| {
        let mut slot = attached.borrow_mut();
        let original = slot.as_ref().map_or(current, |binding| binding.original);
        // SAFETY: input is live, of this window station and thread-local.
        if let Err(error) = unsafe { SetThreadDesktop(input) } {
            eprintln!("screen capture: desktop_attach failed: {error}");
            close(input);
            return;
        }
        // The previous owned desktop is no longer bound. Do not close
        // the new one until the next successful switch or thread exit.
        if let Some(binding) = slot.as_mut() {
            close(std::mem::replace(&mut binding.owned, input));
        } else {
            *slot = Some(Attached { original, owned: input });
        }
        eprintln!("screen capture: desktop_attach: thread moved from {previous} to {wanted}");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_task_desktop_restores_before_closing_only_owned_handle() {
        let steps = std::cell::RefCell::new(Vec::new());
        detach(2, 1, 2, |h| {
            steps.borrow_mut().push(h);
            Ok::<_, ()>(())
        }, |h| steps.borrow_mut().push(h)).unwrap();
        assert_eq!(steps.into_inner(), [1, 2]);
        assert!(detach(2, 1, 2, |_| Err(()), |_| unreachable!()).is_err());
        detach(3, 1, 2, |_| -> Result<(), ()> { unreachable!() }, |h| assert_eq!(h, 2)).unwrap();
    }
}
