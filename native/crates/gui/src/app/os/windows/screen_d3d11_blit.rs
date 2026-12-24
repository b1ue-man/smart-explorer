//! Video-processor setup and blit/present step for the Windows Direct3D 11
//! presenter (`screen_d3d11_present.rs`). Drops all input/output views and the
//! swap-chain back buffer before `IDXGISwapChain1::Present`.
use std::io;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Texture2D, ID3D11VideoProcessor, ID3D11VideoProcessorEnumerator,
    ID3D11VideoProcessorInputView, ID3D11VideoProcessorOutputView, D3D11_TEX2D_VPIV,
    D3D11_TEX2D_VPOV, D3D11_TEXTURE2D_DESC, D3D11_VIDEO_COLOR, D3D11_VIDEO_COLOR_0,
    D3D11_VIDEO_COLOR_RGBA, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
    D3D11_VIDEO_PROCESSOR_COLOR_SPACE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_STREAM, D3D11_VIDEO_USAGE_OPTIMAL_SPEED, D3D11_VPIV_DIMENSION_TEXTURE2D,
    D3D11_VPOV_DIMENSION_TEXTURE2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_RATIONAL;
use windows::Win32::Graphics::Dxgi::{DXGI_PRESENT, DXGI_PRESENT_ALLOW_TEARING};

use super::super::screen_direct_layout::{blit_rects, colour_space_bits, PixelRect};
use super::super::screen_present::{direct_allows_tearing, low_latency};
use super::{Presenter, State};
use crate::screen::core::gpu_picture::GpuPicture;
use crate::screen::core::pixel_convert::YuvMatrix;
use crate::screen::os::ffmpeg_frame::D3d11Frame;

pub(super) struct Processor {
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    /// Input texture size and output size it was made for.
    key: (u32, u32, u32, u32),
}

fn rect(rect: PixelRect) -> RECT {
    RECT {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

impl Presenter {
    fn processor(&self, state: &mut State, input: (u32, u32)) -> io::Result<()> {
        let key = (input.0, input.1, state.size.0, state.size.1);
        if state.processor.as_ref().is_some_and(|p| p.key == key) {
            return Ok(());
        }
        let rate = DXGI_RATIONAL {
            Numerator: 60,
            Denominator: 1,
        };
        let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: input.0,
            InputHeight: input.1,
            OutputFrameRate: rate,
            OutputWidth: state.size.0,
            OutputHeight: state.size.1,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
        };
        // SAFETY: a checked description on the live video device.
        let (enumerator, processor) = unsafe {
            let enumerator = self
                .device
                .video_device
                .CreateVideoProcessorEnumerator(&desc)?;
            let processor = self
                .device
                .video_device
                .CreateVideoProcessor(&enumerator, 0)?;
            (enumerator, processor)
        };
        state.processor = Some(Processor {
            enumerator,
            processor,
            key,
        });
        Ok(())
    }

    /// Draws `picture` into the back buffer and presents it.
    pub(super) fn draw(&self, state: &mut State, picture: &GpuPicture) -> io::Result<()> {
        let frame = picture
            .surface
            .downcast_ref::<D3d11Frame>()
            .ok_or_else(|| io::Error::other("no D3D11 picture"))?;
        if !Arc::ptr_eq(frame.device(), &self.device) {
            return Err(io::Error::other("picture of another Direct3D 11 device"));
        }
        let Some(swap_chain) = state.swap_chain.clone() else {
            return Ok(());
        };
        let mut texture_desc = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: a live texture and an out structure.
        unsafe { frame.texture().GetDesc(&mut texture_desc) };
        let _guard = self.device.lock();
        self.processor(state, (texture_desc.Width, texture_desc.Height))?;
        let Some(processor) = state.processor.as_ref() else {
            return Ok(());
        };
        let (width, height) = (state.size.0 as i32, state.size.1 as i32);
        let rects = blit_rects(width, height, state.dest, frame.size());
        let video = &self.device.video_context;
        // SAFETY: views of live resources of the viewer device, created and
        // used under its lock; views and back buffer drop before `Present`.
        unsafe {
            {
                let back_buffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
                let output_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                    ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
                    },
                };
                let mut output: Option<ID3D11VideoProcessorOutputView> = None;
                self.device.video_device.CreateVideoProcessorOutputView(
                    &back_buffer,
                    &processor.enumerator,
                    &output_desc,
                    Some(&mut output as *mut Option<ID3D11VideoProcessorOutputView>),
                )?;
                let output = output.ok_or_else(|| io::Error::other("no output view"))?;
                let input_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                    FourCC: 0,
                    ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                        Texture2D: D3D11_TEX2D_VPIV {
                            MipSlice: 0,
                            ArraySlice: frame.index(),
                        },
                    },
                };
                let mut input: Option<ID3D11VideoProcessorInputView> = None;
                self.device.video_device.CreateVideoProcessorInputView(
                    frame.texture(),
                    &processor.enumerator,
                    &input_desc,
                    Some(&mut input as *mut Option<ID3D11VideoProcessorInputView>),
                )?;
                let vp = &processor.processor;
                let black = D3D11_VIDEO_COLOR {
                    Anonymous: D3D11_VIDEO_COLOR_0 {
                        RGBA: D3D11_VIDEO_COLOR_RGBA {
                            R: 0.0,
                            G: 0.0,
                            B: 0.0,
                            A: 1.0,
                        },
                    },
                };
                let bt709 = frame.matrix() == YuvMatrix::Bt709;
                let input_space = D3D11_VIDEO_PROCESSOR_COLOR_SPACE {
                    _bitfield: colour_space_bits(Some((bt709, frame.full_range()))),
                };
                let output_space = D3D11_VIDEO_PROCESSOR_COLOR_SPACE {
                    _bitfield: colour_space_bits(None),
                };
                video.VideoProcessorSetStreamColorSpace(vp, 0, &input_space);
                video.VideoProcessorSetOutputColorSpace(vp, &output_space);
                video.VideoProcessorSetStreamFrameFormat(
                    vp,
                    0,
                    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                );
                video.VideoProcessorSetStreamAutoProcessingMode(vp, 0, false);
                video.VideoProcessorSetOutputBackgroundColor(vp, false, &black);
                let target = rect(PixelRect::new(0, 0, width, height));
                video.VideoProcessorSetOutputTargetRect(vp, true, Some(&target as *const RECT));
                let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                    Enable: rects.is_some().into(),
                    pInputSurface: ManuallyDrop::new(input),
                    ..Default::default()
                };
                if let Some((source, dest)) = rects {
                    let (source, dest) = (rect(source), rect(dest));
                    video.VideoProcessorSetStreamSourceRect(
                        vp,
                        0,
                        true,
                        Some(&source as *const RECT),
                    );
                    video.VideoProcessorSetStreamDestRect(vp, 0, true, Some(&dest as *const RECT));
                }
                let blit = video.VideoProcessorBlt(vp, &output, 0, std::slice::from_ref(&stream));
                ManuallyDrop::drop(&mut stream.pInputSurface);
                blit?;
            }
            // P9: „Niedrigste Latenz“ applies from this picture on.
            let flags = if direct_allows_tearing(low_latency(), self.tearing) {
                DXGI_PRESENT_ALLOW_TEARING
            } else {
                DXGI_PRESENT(0)
            };
            swap_chain.Present(0, flags).ok()?;
        }
        Ok(())
    }
}
