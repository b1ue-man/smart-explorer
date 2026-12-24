//! Direct3D 11 presenter of the Windows viewer (plan 2026-11-17 P8; core
//! side `core/screen_direct.rs`). It draws FFmpeg's D3D11VA textures with
//! the video processor (NV12 → BGRA, scaling, letterbox) into a flip-model
//! swap chain of a child window (`screen_d3d11_window.rs`), on the device
//! the decoder uses (`screen::os::viewer_d3d11`), under the device's lock.
//!
//! Swap chain as Moonlight-qt (`app/streaming/video/ffmpeg-renderers/
//! d3d11va.cpp:551-647` at 28629dc1): `DXGI_SWAP_EFFECT_FLIP_DISCARD`, five
//! buffers (three queued, one back buffer, one DWM holds for DirectFlip;
//! three starve AMD drivers there), `DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING`
//! where `CheckFeatureSupport` reports tearing, and `Present(0,
//! DXGI_PRESENT_ALLOW_TEARING)` while „Niedrigste Latenz“ is on there, else
//! `Present(0, 0)` and DWM keeps the newest picture without tearing. The
//! switch applies live, from the next picture on (P9,
//! `screen_present::direct_allows_tearing`); the swap chain keeps the
//! tearing flag either way, so switching never recreates it.
//! No waitable object and no `SetMaximumFrameLatency(1)`: with sync interval
//! 0 that makes `Present` block on DWM like sync interval 1 (Moonlight's
//! finding, same lines), which is the delay this path removes. Window
//! changes by DXGI are off (`DXGI_MWA_NO_WINDOW_CHANGES`), so presenting
//! from the decode thread never needs the window's thread. Swap chain
//! creation and `ResizeBuffers` happen on the window's thread
//! (`Surface::update`), under the same mutex as presenting.
use std::ffi::c_void;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows::core::Interface;
use windows::Win32::Foundation::{BOOL, HWND};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_UNSPECIFIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGIFactory5, IDXGIOutput, IDXGISwapChain1,
    DXGI_FEATURE_PRESENT_ALLOW_TEARING, DXGI_MWA_NO_ALT_ENTER, DXGI_MWA_NO_WINDOW_CHANGES,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use super::screen_direct::{DirectPresenter, HeldShow};
use super::screen_direct_layout::PixelRect;
use crate::screen::core::gpu_picture::GpuPicture;
use crate::screen::core::pixel_convert::FrameSize;
use crate::screen::os::viewer_d3d11::{self, ViewerDevice};

#[path = "screen_d3d11_blit.rs"]
mod blit;
#[path = "screen_d3d11_window.rs"]
mod window;
use blit::Processor;
pub use window::Surface;

/// Swap chain buffers (module head).
const BUFFERS: u32 = 5;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct State {
    swap_chain: Option<IDXGISwapChain1>,
    /// Back buffer size.
    size: (u32, u32),
    /// The picture rectangle relative to the child.
    dest: PixelRect,
    processor: Option<Processor>,
    /// The picture drawn last with its session owner (kept for redraws on resize).
    shown: Option<(GpuPicture, usize)>,
    /// A picture not drawn yet, with the session it belongs to.
    held: Option<(GpuPicture, usize)>,
}

pub struct Presenter {
    device: Arc<ViewerDevice>,
    tearing: bool,
    state: Mutex<State>,
    picture_size: AtomicU64,
    active: AtomicBool,
    failed: AtomicBool,
}

fn pack_size(size: Option<FrameSize>) -> u64 {
    match size {
        Some(size) if size.width > 0 && size.height > 0 => {
            (u64::from(size.width) << 32) | u64::from(size.height)
        }
        _ => 0,
    }
}

fn unpack_size(packed: u64) -> Option<FrameSize> {
    (packed != 0).then(|| FrameSize::new((packed >> 32) as u32, packed as u32))
}

// SAFETY: the D3D interfaces belong to the free-threaded viewer device and
// are used under `state`'s mutex and the device lock only.
unsafe impl Send for Presenter {}
// SAFETY: as above.
unsafe impl Sync for Presenter {}

fn factory(device: &ViewerDevice) -> io::Result<IDXGIFactory2> {
    // SAFETY: queries on the live device.
    unsafe {
        let dxgi: IDXGIDevice = device.device.cast()?;
        Ok(dxgi.GetAdapter()?.GetParent::<IDXGIFactory2>()?)
    }
}

fn tearing_supported(factory: &IDXGIFactory2) -> bool {
    let Ok(factory5) = factory.cast::<IDXGIFactory5>() else {
        return false;
    };
    let mut allowed = BOOL(0);
    // SAFETY: the out value and its size are passed together.
    let checked = unsafe {
        factory5.CheckFeatureSupport(
            DXGI_FEATURE_PRESENT_ALLOW_TEARING,
            &mut allowed as *mut BOOL as *mut c_void,
            std::mem::size_of::<BOOL>() as u32,
        )
    };
    checked.is_ok() && allowed.as_bool()
}

fn take_owned(slot: &mut Option<(GpuPicture, usize)>, owner: usize) -> Option<GpuPicture> {
    if slot.as_ref().is_some_and(|(_, of)| *of == owner) {
        slot.take().map(|(picture, _)| picture)
    } else {
        None
    }
}

impl Presenter {
    pub fn new() -> io::Result<Arc<Self>> {
        let device = viewer_d3d11::shared()?;
        let tearing = tearing_supported(&factory(&device)?);
        Ok(Arc::new(Self {
            device,
            tearing,
            state: Mutex::new(State::default()),
            picture_size: AtomicU64::new(0),
            active: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        }))
    }

    fn sync_size(&self, state: &State) {
        let size = state
            .shown
            .as_ref()
            .or(state.held.as_ref())
            .map(|(picture, _)| picture.size);
        self.picture_size.store(pack_size(size), Ordering::Release);
    }

    fn flags(&self) -> u32 {
        if self.tearing {
            DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32
        } else {
            0
        }
    }

    /// On the window's thread: the swap chain of `hwnd` at `width` ×
    /// `height` with the picture at `dest`; redraws the shown picture when
    /// anything changed.
    pub(super) fn configure(
        &self,
        hwnd: HWND,
        width: u32,
        height: u32,
        dest: PixelRect,
    ) -> io::Result<()> {
        let mut state = lock(&self.state);
        let size = (width.max(1), height.max(1));
        let changed = state.size != size || state.dest != dest;
        if state.swap_chain.is_none() {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0,
                Height: size.1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: BUFFERS,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_UNSPECIFIED,
                Flags: self.flags(),
            };
            let _guard = self.device.lock();
            let factory = factory(&self.device)?;
            // SAFETY: a live child window of this thread and a checked
            // description; DXGI keeps its own reference to the device.
            let swap_chain = unsafe {
                let swap_chain = factory.CreateSwapChainForHwnd(
                    &self.device.device,
                    hwnd,
                    &desc,
                    None,
                    None::<&IDXGIOutput>,
                )?;
                factory.MakeWindowAssociation(
                    hwnd,
                    DXGI_MWA_NO_WINDOW_CHANGES | DXGI_MWA_NO_ALT_ENTER,
                )?;
                swap_chain
            };
            state.swap_chain = Some(swap_chain);
        } else if state.size != size {
            let _guard = self.device.lock();
            if let Some(swap_chain) = &state.swap_chain {
                // SAFETY: no back buffer reference is held between frames.
                unsafe {
                    swap_chain.ResizeBuffers(
                        0,
                        size.0,
                        size.1,
                        DXGI_FORMAT_UNKNOWN,
                        DXGI_SWAP_CHAIN_FLAG(self.flags() as i32),
                    )?
                };
            }
        }
        state.size = size;
        state.dest = dest;
        if changed && self.active.load(Ordering::Acquire) {
            if let Some((picture, owner)) = state.shown.take() {
                let drawn = self.draw(&mut state, &picture);
                state.shown = Some((picture, owner));
                drawn?;
            }
        }
        Ok(())
    }

    /// Releases the swap chain (the window goes away), dropping COM/FFmpeg objects safely.
    pub(super) fn close(&self) {
        self.failed.store(true, Ordering::Release);
        self.active.store(false, Ordering::Release);
        let (processor, swap_chain, shown, held) = {
            let mut state = lock(&self.state);
            let out = (
                state.processor.take(),
                state.swap_chain.take(),
                state.shown.take(),
                state.held.take(),
            );
            self.sync_size(&state);
            out
        };
        {
            let _guard = self.device.lock();
            drop(processor);
            drop(swap_chain);
        }
        drop(shown);
        drop(held);
    }

    fn fail(&self, error: io::Error) -> io::Error {
        self.failed.store(true, Ordering::Release);
        self.active.store(false, Ordering::Release);
        error
    }
}

impl DirectPresenter for Presenter {
    fn present(&self, picture: GpuPicture, owner: usize) -> io::Result<bool> {
        let (result, old_held, old_shown) = {
            let mut state = lock(&self.state);
            if state.swap_chain.is_none() {
                let old_held = state.held.replace((picture, owner));
                self.sync_size(&state);
                (Ok(false), old_held, None)
            } else {
                let drawn = self
                    .draw(&mut state, &picture)
                    .map_err(|error| self.fail(error));
                match drawn {
                    Ok(()) => {
                        let old_held = state.held.take();
                        let old_shown = state.shown.replace((picture, owner));
                        self.sync_size(&state);
                        self.active.store(true, Ordering::Release);
                        (Ok(true), old_held, old_shown)
                    }
                    Err(error) => (Err(error), None, None),
                }
            }
        };
        drop(old_held);
        drop(old_shown);
        result
    }

    fn hold(&self, picture: GpuPicture, owner: usize) {
        let old = {
            let mut state = lock(&self.state);
            let old = state.held.replace((picture, owner));
            self.sync_size(&state);
            old
        };
        drop(old);
    }

    fn show_held(&self, owner: usize) -> io::Result<HeldShow> {
        let (result, old_shown, dropped) = {
            let mut state = lock(&self.state);
            if state.held.as_ref().is_none_or(|(_, of)| *of != owner) {
                (Ok(HeldShow::Empty), None, None)
            } else if state.swap_chain.is_none() {
                (Ok(HeldShow::WaitingSurface), None, None)
            } else if let Some((picture, pic_owner)) = state.held.take() {
                let drawn = self
                    .draw(&mut state, &picture)
                    .map_err(|error| self.fail(error));
                match drawn {
                    Ok(()) => {
                        let old_shown = state.shown.replace((picture, pic_owner));
                        self.sync_size(&state);
                        self.active.store(true, Ordering::Release);
                        (Ok(HeldShow::Shown), old_shown, None)
                    }
                    Err(error) => {
                        self.sync_size(&state);
                        (Err(error), None, Some(picture))
                    }
                }
            } else {
                (Ok(HeldShow::Empty), None, None)
            }
        };
        drop(old_shown);
        drop(dropped);
        result
    }

    fn clear_owner(&self, owner: usize) {
        let (old_shown, old_held) = {
            let mut state = lock(&self.state);
            let old_shown = take_owned(&mut state.shown, owner);
            let old_held = take_owned(&mut state.held, owner);
            self.sync_size(&state);
            (old_shown, old_held)
        };
        drop(old_shown);
        drop(old_held);
    }

    fn picture_size(&self) -> Option<FrameSize> {
        unpack_size(self.picture_size.load(Ordering::Acquire))
    }

    fn active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    fn set_active(&self, on: bool) {
        self.active.store(on, Ordering::Release);
    }

    fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}
