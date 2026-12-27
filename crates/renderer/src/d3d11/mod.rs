mod staging;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use skia_safe::{Canvas, IRect, PictureRecorder, Rect};
use windows::{
    Win32::{
        Foundation::{HMODULE, HWND, RECT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};

use crate::{Error, FrameStatus};
use staging::Staging;

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const SAMPLES: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC {
    Count: 1,
    Quality: 0,
};

struct Target {
    chain: IDXGISwapChain1,
    staging: Staging,
    size: (u32, u32),
}

pub(crate) struct Backend {
    target: Option<Target>,
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    dxgi: IDXGIDevice3,
    factory: IDXGIFactory2,
    hwnd: HWND,
    name: String,
}

impl Backend {
    pub fn new(window: &impl HasWindowHandle) -> Result<Self, Error> {
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            return Err(Error::Unavailable("Direct3D requires a Win32 window"));
        };
        Self::open(HWND(handle.hwnd.get() as _))
    }

    fn open(hwnd: HWND) -> Result<Self, Error> {
        let mut device = None;
        let mut context = None;
        // SAFETY: Renderer owns the window and performs all D3D calls on its event thread.
        // The DXGI factory is obtained from the adapter actually selected by D3D.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.ok_or(Error::Unavailable("missing Direct3D device"))?;
            let context = context.ok_or(Error::Unavailable("missing immediate context"))?;
            let dxgi: IDXGIDevice3 = device.cast()?;
            dxgi.SetMaximumFrameLatency(1)?;
            let adapter = dxgi.GetAdapter()?;
            let description = adapter.GetDesc()?.Description;
            let name = String::from_utf16_lossy(description.split(|&c| c == 0).next().unwrap());
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
            Ok(Self {
                target: None,
                context,
                device,
                dxgi,
                factory,
                hwnd,
                name,
            })
        }
    }

    pub fn adapter_name(&self) -> &str {
        &self.name
    }

    pub fn suspend(&mut self) {
        if self.target.take().is_some() {
            // SAFETY: All back-buffer references have been released. Complete deferred
            // destruction before creating another flip swapchain on this HWND.
            unsafe {
                self.context.Flush();
                self.dxgi.Trim();
            }
        }
    }

    fn prepare(&mut self, size: (u32, u32)) -> Result<(), Error> {
        let (width, height) = size;
        if let Some(target) = &mut self.target {
            target.staging.reserve(&self.device, height)?;
            // SAFETY: Back buffers are borrowed only during a single frame.
            unsafe {
                target.chain.ResizeBuffers(
                    0,
                    width,
                    height,
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
            }
            target.size = size;
        } else {
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: FORMAT,
                SampleDesc: SAMPLES,
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let staging = Staging::new(&self.device, height)?;
            // SAFETY: This factory owns the selected adapter and the window is live.
            let chain = unsafe {
                self.factory
                    .CreateSwapChainForHwnd(&self.device, self.hwnd, &desc, None, None)?
            };
            self.target = Some(Target {
                chain,
                staging,
                size,
            });
        }
        Ok(())
    }

    pub fn render(
        &mut self,
        size: (u32, u32),
        damage: Option<IRect>,
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        match self.draw(size, damage, draw) {
            Err(Error::Direct3D(error))
                if matches!(
                    error.code(),
                    DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET
                ) =>
            {
                self.suspend();
                *self = Self::open(self.hwnd)?;
                Ok(FrameStatus::Retry)
            }
            result => result,
        }
    }

    fn draw(
        &mut self,
        size: (u32, u32),
        damage: Option<IRect>,
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        let bounds = IRect::from_wh(size.0 as i32, size.1 as i32);
        let area = if self
            .target
            .as_ref()
            .is_none_or(|target| target.size != size)
        {
            self.prepare(size)?;
            bounds
        } else {
            damage
                .and_then(|rect| IRect::intersect(&bounds, &rect))
                .unwrap_or(bounds)
        };
        let target = self.target.as_mut().unwrap();
        let mut recorder = PictureRecorder::new();
        draw(recorder.begin_recording(Rect::from(bounds), false));
        let scene = recorder
            .finish_recording_as_picture(None)
            .ok_or(Error::Unavailable("could not record the Skia frame"))?;
        // SAFETY: D3D11 exposes the current writable buffer at index zero.
        let back: ID3D11Texture2D = unsafe { target.chain.GetBuffer(0)? };
        target.staging.paint(&self.context, &back, &scene, area)?;

        let mut rect = RECT {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.bottom,
        };
        let mut params = DXGI_PRESENT_PARAMETERS::default();
        if area != bounds {
            params.DirtyRectsCount = 1;
            params.pDirtyRects = &mut rect;
        }
        // SAFETY: Every pixel in the submitted region was overwritten above. The
        // rectangle remains live through Present1, including for partial updates.
        unsafe { target.chain.Present1(1, DXGI_PRESENT(0), &params).ok()? };
        Ok(FrameStatus::Presented)
    }
}
