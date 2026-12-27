use objc2::{
    MainThreadMarker,
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_core_foundation::CGSize;
use objc2_metal::{
    MTLCommandBuffer, MTLCommandQueue, MTLCreateSystemDefaultDevice, MTLDevice, MTLDrawable,
    MTLPixelFormat, MTLTexture,
};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use raw_window_metal::Layer;
use skia_safe::{
    Canvas, ColorType,
    gpu::graphite::{self, mtl},
};

use crate::{Error, FrameStatus, graphite::Graphics};

pub(crate) struct Backend {
    graphics: Graphics,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    layer: Retained<CAMetalLayer>,
    owns_sublayer: bool,
    size: (u32, u32),
    name: String,
}

impl Backend {
    pub fn new(window: &impl HasWindowHandle) -> Result<Self, Error> {
        let _main = MainThreadMarker::new().ok_or(Error::Unavailable(
            "Metal window setup requires the main thread",
        ))?;
        let RawWindowHandle::AppKit(handle) = window.window_handle()?.as_raw() else {
            return Err(Error::Unavailable("expected an AppKit view"));
        };
        let device = MTLCreateSystemDefaultDevice().ok_or(Error::Unavailable("no Metal device"))?;
        let queue = device
            .newCommandQueue()
            .ok_or(Error::Unavailable("no Metal command queue"))?;
        // SAFETY: Both objects are retained by the Metal backend context on construction.
        let backend = unsafe {
            mtl::BackendContext::new(
                Retained::as_ptr(&device) as mtl::Handle,
                Retained::as_ptr(&queue) as mtl::Handle,
            )
        };
        let context = mtl::context_factory::make_metal(&backend, None)
            .ok_or(Error::Graphite("create a Metal context"))?;
        let graphics = Graphics::new(context)?;
        // SAFETY: AppKit supplies a live NSView on the main thread. The helper tracks its
        // native bounds and backing scale without replacing the host view's existing layer.
        let layer = unsafe { Layer::from_ns_view(handle.ns_view) };
        let owns_sublayer = !layer.pre_existing();
        // SAFETY: into_raw transfers a non-null CAMetalLayer with a +1 retain count.
        let layer = unsafe { Retained::<CAMetalLayer>::from_raw(layer.into_raw().as_ptr().cast()) }
            .expect("Layer owns a non-null CAMetalLayer");
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setFramebufferOnly(false);
        layer.setPresentsWithTransaction(false);
        Ok(Self {
            graphics,
            queue,
            layer,
            owns_sublayer,
            size: (0, 0),
            name: device.name().to_string(),
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.name
    }

    pub fn suspend(&mut self) {
        if self.size != (0, 0) {
            self.size = (0, 0);
            self.layer.setDrawableSize(CGSize::new(0.0, 0.0));
            self.graphics.context.check_async_work_completion();
        }
    }

    pub fn render(
        &mut self,
        size: (u32, u32),
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        if self.size != size {
            self.layer
                .setDrawableSize(CGSize::new(size.0.into(), size.1.into()));
            self.size = size;
        }
        autoreleasepool(|_| {
            let Some(drawable) = self.layer.nextDrawable() else {
                return Ok(FrameStatus::Retry);
            };
            let texture = drawable.texture();
            let dimensions = (texture.width() as i32, texture.height() as i32);
            // SAFETY: The drawable and its retained texture live through wrapping and submission.
            let target = unsafe {
                mtl::backend_textures::make_metal(
                    dimensions,
                    Retained::as_ptr(&texture) as mtl::Handle,
                )
            };
            let mut surface = graphite::surfaces::wrap_backend_texture(
                &mut self.graphics.recorder,
                &target,
                ColorType::BGRA8888,
                None,
                None,
            )
            .ok_or(Error::Graphite("wrap a Metal drawable"))?;
            let mut recording = self.graphics.record(&mut surface, draw)?;
            self.graphics
                .submit(&graphite::InsertRecordingInfo::new(&mut recording))?;

            // The queue preserves ordering between Graphite's work and the presentation buffer.
            let command = self
                .queue
                .commandBuffer()
                .ok_or(Error::Unavailable("no Metal command buffer"))?;
            let present: Retained<ProtocolObject<dyn MTLDrawable>> = (&drawable).into();
            command.presentDrawable(&present);
            command.commit();
            Ok(FrameStatus::Presented)
        })
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.graphics.context.submit_and_wait();
        if self.owns_sublayer {
            self.layer.removeFromSuperlayer();
        }
    }
}
