//! Only sample the viewport being updated. No global DPI override or foreground-window
//! lookup: an unrelated top-level window may have focus while this one is moving.
use crate::app::viewport_policy::{NativeMetrics, WorkArea};
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::OnceLock;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindow, GW_OWNER};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

pub(in crate::app) fn main_window_id() -> Option<&'static str> {
    None
}

fn root_id() -> egui::Id {
    egui::Id::new("native_root_window_handle")
}

/// A read-only identity for the lifetime of this eframe root, not an owned handle.
/// The same Context can host child viewports; never use the root HWND for those.
pub(in crate::app) fn bind(cc: &eframe::CreationContext<'_>) {
    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(win) = handle.as_raw() {
            cc.egui_ctx.data_mut(|d| d.insert_temp(root_id(), win.hwnd.get()));
        }
    }
}

type Arranged = unsafe extern "system" fn(HWND) -> windows::Win32::Foundation::BOOL;
type Dpi = unsafe extern "system" fn(HWND) -> u32;

/// IsWindowArranged appeared in Windows 10 1903. Do not introduce either a
/// mandatory import on older Windows versions or a DLL search path.
fn queries() -> &'static (Option<Arranged>, Option<Dpi>) {
    static FUNCTIONS: OnceLock<(Option<Arranged>, Option<Dpi>)> = OnceLock::new();
    FUNCTIONS.get_or_init(|| {
        let dll: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        // SAFETY: user32 is already imported by the GUI for its whole lifetime.
        // Both literal export names are NUL-terminated. Cast only the matching
        // exports to the documented WINAPI signatures BOOL(HWND), UINT(HWND).
        unsafe {
            let module = GetModuleHandleW(dll.as_ptr());
            if module.is_null() {
                return (None, None);
            }
            let arranged = GetProcAddress(module, c"IsWindowArranged".as_ptr().cast())
                .map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, Arranged>(p));
            let dpi = GetProcAddress(module, c"GetDpiForWindow".as_ptr().cast())
                .map(|p| std::mem::transmute::<unsafe extern "system" fn() -> isize, Dpi>(p));
            (arranged, dpi)
        }
    })
}

fn work_area(monitor: HMONITOR) -> Option<WorkArea> {
    if monitor.0.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a live output supplied by user32 and a correctly sized local
    // MONITORINFO. If it disappeared between the calls we have no safe budget.
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return None;
    }
    let work = info.rcWork;
    let rect = egui::Rect::from_min_max(
        egui::pos2(work.left as f32, work.top as f32),
        egui::pos2(work.right as f32, work.bottom as f32),
    );
    rect.is_positive().then_some(WorkArea {
        monitor: monitor.0 as usize,
        rect,
    })
}

pub(in crate::app) fn sample(ctx: &egui::Context, outer_px: Option<egui::Rect>) -> NativeMetrics {
    let root = (ctx.viewport_id() == egui::ViewportId::ROOT)
        .then(|| ctx.data(|d| d.get_temp::<isize>(root_id())))
        .flatten()
        .map(|raw| HWND(raw as *mut _));
    let mut metrics = NativeMetrics::default();
    if let Some(hwnd) = root {
        let (arranged, dpi) = *queries();
        // SAFETY: eframe owns the root being updated; these queries do not
        // mutate the window or transfer ownership. Zero DPI means unavailable.
        metrics.arranged = arranged.is_some_and(|query| unsafe { query(hwnd) }.as_bool());
        metrics.dpi = dpi.map(|query| unsafe { query(hwnd) }).filter(|&d| d > 0);
    }
    let Some(outer) = outer_px else {
        return metrics;
    };
    let rect = RECT {
        left: outer.min.x as i32,
        top: outer.min.y as i32,
        right: outer.max.x as i32,
        bottom: outer.max.y as i32,
    };
    // SAFETY: the signed desktop rectangle lives through both calls. Windows
    // selects the largest overlap, not the output containing the top-left pixel.
    let overlap = unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) };
    metrics.lost = overlap.0.is_null();
    metrics.work = if metrics.lost {
        // SAFETY: owner and output handles are borrowed only during this query.
        root.and_then(|hwnd| unsafe { GetWindow(hwnd, GW_OWNER) }.ok())
            .and_then(|owner| work_area(unsafe { MonitorFromWindow(owner, MONITOR_DEFAULTTONULL) }))
            .or_else(|| work_area(unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST) }))
    } else {
        work_area(overlap)
    };
    metrics
}

#[test]
fn g_desk_6_windows_native_properties_drive_and_unc_paths() {
    assert_eq!(super::properties_support(), super::PropertiesSupport::NativeProperties);
    assert_eq!(super::local_path_line_ending(), "\r\n");
    assert_eq!(super::format_local_path_for_copy("C:/A B/äß"), r"C:\A B\äß");
    assert_eq!(super::format_local_path_for_copy("//pc/share/neu"), r"\\pc\share\neu");
}
