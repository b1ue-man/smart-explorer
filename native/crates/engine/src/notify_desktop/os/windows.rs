//! A hidden window owns a Shell notification icon while its balloon lives;
//! subsequent notices arriving within the 30-second balloon window update the
//! existing icon via `NIM_MODIFY` and reset the idle timer instead of blocking.
use std::time::Duration;

use crossbeam_channel::Receiver;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, LoadIconW, PeekMessageW, TranslateMessage,
    IDI_APPLICATION, MSG, PM_REMOVE,
};

use super::coalesce::{run_coalesced_balloon_loop, BalloonDriver};
use crate::syncjobs::ProblemNotice;

const BALLOON_HOLD: Duration = Duration::from_secs(30);
const MESSAGE_PUMP_TICK: Duration = Duration::from_millis(100);

pub(super) fn run_worker(receiver: Receiver<ProblemNotice>) {
    let mut driver = Win32BalloonDriver { active: None };
    run_coalesced_balloon_loop(
        receiver,
        &mut driver,
        BALLOON_HOLD,
        MESSAGE_PUMP_TICK,
        |error| {
            crate::daemon::log_worker(&format!("system notification failed: {error}"));
        },
    );
}

struct ActiveBalloon {
    window: HWND,
    data: NOTIFYICONDATAW,
}

struct Win32BalloonDriver {
    active: Option<ActiveBalloon>,
}

impl Win32BalloonDriver {
    fn destroy_active(&mut self) {
        if let Some(active) = self.active.take() {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &active.data);
                DestroyWindow(active.window);
            }
        }
    }
}

impl Drop for Win32BalloonDriver {
    fn drop(&mut self) {
        self.destroy_active();
    }
}

impl BalloonDriver for Win32BalloonDriver {
    fn show(&mut self, notice: &ProblemNotice) -> Result<(), String> {
        self.destroy_active();
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                class.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of_val(&data) as u32;
        data.hWnd = window;
        data.uID = 1;
        data.uFlags = NIF_ICON | NIF_TIP | NIF_INFO;
        data.hIcon = unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) };
        text(&mut data.szTip, "Smart Explorer");
        text(&mut data.szInfoTitle, &notice.title);
        text(&mut data.szInfo, &notice.text);
        data.dwInfoFlags = NIIF_WARNING;
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0;
        if !added {
            unsafe {
                DestroyWindow(window);
            }
            return Err("Windows hat die Systembenachrichtigung nicht angenommen".into());
        }
        self.active = Some(ActiveBalloon { window, data });
        Ok(())
    }

    fn update(&mut self, notice: &ProblemNotice) -> Result<(), String> {
        let Some(active) = self.active.as_mut() else {
            return self.show(notice);
        };
        text(&mut active.data.szInfoTitle, &notice.title);
        text(&mut active.data.szInfo, &notice.text);
        active.data.uFlags = NIF_ICON | NIF_TIP | NIF_INFO;
        active.data.dwInfoFlags = NIIF_WARNING;
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &active.data) } != 0 {
            Ok(())
        } else {
            // Recreate the tray icon if Explorer restarted while the balloon lived.
            self.show(notice)
        }
    }

    fn pump(&mut self) {
        let Some(active) = self.active.as_ref() else {
            return;
        };
        let mut message: MSG = unsafe { std::mem::zeroed() };
        while unsafe { PeekMessageW(&mut message, active.window, 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    fn dismiss(&mut self) {
        self.destroy_active();
    }
}

fn text<const N: usize>(buffer: &mut [u16; N], value: &str) {
    buffer.fill(0);
    let mut at = 0;
    for character in value.chars().filter(|character| *character != '\0') {
        let mut encoded = [0; 2];
        let units = character.encode_utf16(&mut encoded);
        if at + units.len() >= N {
            break;
        }
        buffer[at..at + units.len()].copy_from_slice(units);
        at += units.len();
    }
}
