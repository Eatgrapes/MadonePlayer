use skia_safe::{AlphaType, Canvas, ColorType, IRect, ImageInfo, Picture};
use windows::Win32::Graphics::Direct3D11::*;

use super::{FORMAT, SAMPLES};
use crate::Error;

// Bound CPU-visible storage independently of window width. The sidebar fits
// in one mapping up to 200% scale.
const STRIP_WIDTH: i32 = 512;

pub(super) struct Staging {
    texture: ID3D11Texture2D,
    height: u32,
}

impl Staging {
    pub fn new(device: &ID3D11Device, height: u32) -> Result<Self, Error> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: STRIP_WIDTH as u32,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: FORMAT,
            SampleDesc: SAMPLES,
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: (D3D11_CPU_ACCESS_READ | D3D11_CPU_ACCESS_WRITE).0 as u32,
            ..Default::default()
        };
        let mut texture = None;
        // SAFETY: The descriptor requests one CPU-readable and writable BGRA subresource.
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        Ok(Self {
            texture: texture.ok_or(Error::Unavailable("missing staging texture"))?,
            height,
        })
    }

    pub fn reserve(&mut self, device: &ID3D11Device, height: u32) -> Result<(), Error> {
        if height > self.height {
            *self = Self::new(device, height)?;
        }
        Ok(())
    }

    pub fn paint(
        &mut self,
        context: &ID3D11DeviceContext,
        back: &ID3D11Texture2D,
        scene: &Picture,
        area: IRect,
    ) -> Result<(), Error> {
        assert!(area.height() > 0 && area.height() as u32 <= self.height);
        // Keep the same raster origin as a full frame. Moving a strip boundary
        // between frames changes Skia's antialiasing on fractional DPI scales.
        let first = area.left / STRIP_WIDTH * STRIP_WIDTH;
        for strip in (first..area.right).step_by(STRIP_WIDTH as usize) {
            let left = area.left.max(strip);
            let width = STRIP_WIDTH.min(area.right - strip);
            let height = area.height();
            let info = ImageInfo::new(
                (width, height),
                ColorType::BGRA8888,
                AlphaType::Premul,
                None,
            );
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            // SAFETY: Map waits for any previous copy. The exclusive staging borrow
            // and guard keep its pixels valid only until the canvas is dropped.
            unsafe { context.Map(&self.texture, 0, D3D11_MAP_READ_WRITE, 0, Some(&mut mapped))? };
            {
                let _unmap = Unmap(context, &self.texture);
                let pitch = mapped.RowPitch as usize;
                let len = info.compute_byte_size(pitch);
                // SAFETY: The strip fits the mapped subresource, including row padding.
                // Initialize the entire slice before lending it to Skia.
                let pixels = unsafe {
                    let ptr = mapped.pData.cast::<u8>();
                    ptr.write_bytes(0, len);
                    std::slice::from_raw_parts_mut(ptr, len)
                };
                let canvas = Canvas::from_raster_direct(&info, pixels, pitch, None)
                    .ok_or(Error::Unavailable("could not wrap the Direct3D texture"))?;
                canvas.translate((-(strip as f32), -(area.top as f32)));
                scene.playback(&canvas);
            }
            let source = D3D11_BOX {
                left: (left - strip) as u32,
                right: width as u32,
                bottom: height as u32,
                back: 1,
                ..Default::default()
            };
            // SAFETY: Source and destination formats match, the source is unmapped,
            // and the caller intersected the destination with the back-buffer bounds.
            unsafe {
                context.CopySubresourceRegion(
                    back,
                    0,
                    left as u32,
                    area.top as u32,
                    0,
                    &self.texture,
                    0,
                    Some(&source),
                );
            }
        }
        Ok(())
    }
}

struct Unmap<'a>(&'a ID3D11DeviceContext, &'a ID3D11Texture2D);

impl Drop for Unmap<'_> {
    fn drop(&mut self) {
        // SAFETY: A guard is constructed only after a successful map of subresource zero.
        unsafe { self.0.Unmap(self.1, 0) };
    }
}
