use std::rc::Rc;

use ash::vk::{self, Handle};
use skia_safe::{
    Canvas, Surface,
    gpu::{
        MutableTextureState,
        graphite::{self, InsertRecordingInfo, vk as gvk},
        vk as sk,
    },
};

use super::{
    config::{self, Format, Path},
    copy::CopyTarget,
    device::Device,
};
use crate::{Error, FrameStatus, graphite::Graphics};

const FRAMES_IN_FLIGHT: usize = 2;
const ACQUIRE_TIMEOUT_NS: u64 = 50_000_000;

#[derive(Clone, Copy, Default)]
struct Frame {
    acquired: vk::Semaphore,
    complete: vk::Fence,
}

pub(super) struct Swapchain {
    pub requested_size: (u32, u32),
    pub outdated: bool,
    device: Rc<Device>,
    handle: vk::SwapchainKHR,
    frames: [Frame; FRAMES_IN_FLIGHT],
    next_frame: usize,
    // Presentation waits can outlast a submission fence. Reuse only on image reacquisition.
    present_ready: Vec<vk::Semaphore>,
    surfaces: Vec<Surface>,
    copy: Option<CopyTarget>,
    final_state: MutableTextureState,
}

impl Swapchain {
    pub fn new(
        device: Rc<Device>,
        graphics: &mut Graphics,
        size: (u32, u32),
    ) -> Result<Option<Self>, Error> {
        let caps = device.capabilities()?;
        let Some(extent) = config::extent(&caps, size) else {
            return Ok(None);
        };
        let format = device.format()?;
        let path = Path::select(caps.supported_usage_flags)?;
        let usage = path.swapchain_usage(caps.supported_usage_flags);
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(device.surface())
            .min_image_count(config::image_count(&caps))
            .image_format(format.surface.format)
            .image_color_space(format.surface.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(config::composite_alpha(caps.supported_composite_alpha)?)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true);
        let layout = match path {
            Path::Direct => sk::ImageLayout::PRESENT_SRC_KHR,
            Path::Copy => sk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        };
        let final_state = sk::mutable_texture_states::new_vulkan(layout, sk::QUEUE_FAMILY_IGNORED);
        // SAFETY: The old swapchain has been retired and the new configuration was queried
        // from this surface and physical device.
        let handle = unsafe { device.swapchain.create_swapchain(&info, None)? };
        let mut chain = Self {
            requested_size: size,
            outdated: false,
            device,
            handle,
            frames: [Frame::default(); FRAMES_IN_FLIGHT],
            next_frame: 0,
            present_ready: Vec::new(),
            surfaces: Vec::new(),
            copy: None,
            final_state,
        };
        // SAFETY: The swapchain is live and owns every successful allocation on error paths.
        let images = unsafe { chain.device.swapchain.get_swapchain_images(handle)? };
        chain.create_sync(images.len())?;
        match path {
            Path::Direct => {
                for image in images {
                    chain
                        .surfaces
                        .push(wrap(graphics, image, extent, format, usage)?);
                }
            }
            Path::Copy => {
                let copy =
                    CopyTarget::new(chain.device.clone(), extent, format.surface.format, &images)?;
                chain.surfaces.push(wrap(
                    graphics,
                    copy.image,
                    extent,
                    format,
                    config::render_usage(),
                )?);
                chain.copy = Some(copy);
            }
        }
        Ok(Some(chain))
    }

    fn create_sync(&mut self, image_count: usize) -> Result<(), Error> {
        let semaphore = vk::SemaphoreCreateInfo::default();
        let fence = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        // SAFETY: Every handle is created on the device used to submit and destroy it.
        unsafe {
            for frame in &mut self.frames {
                frame.acquired = self.device.raw.create_semaphore(&semaphore, None)?;
                frame.complete = self.device.raw.create_fence(&fence, None)?;
            }
            for _ in 0..image_count {
                self.present_ready
                    .push(self.device.raw.create_semaphore(&semaphore, None)?);
            }
        }
        Ok(())
    }

    pub fn render(
        &mut self,
        graphics: &mut Graphics,
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        let frame = self.frames[self.next_frame];
        let gpu = &self.device;
        // SAFETY: The fence covers this slot's previous acquire wait, not presentation.
        let acquired = unsafe {
            gpu.raw.wait_for_fences(&[frame.complete], true, u64::MAX)?;
            gpu.swapchain.acquire_next_image(
                self.handle,
                ACQUIRE_TIMEOUT_NS,
                frame.acquired,
                vk::Fence::null(),
            )
        };
        let (index, suboptimal) = match acquired {
            Ok(image) => image,
            Err(vk::Result::NOT_READY | vk::Result::TIMEOUT) => return Ok(FrameStatus::Retry),
            Err(e) => return Err(e.into()),
        };
        // If drawing or submitting fails, never reuse this slot with an unconsumed semaphore.
        self.outdated = true;
        let ready = self.present_ready[index as usize];
        let target = if self.copy.is_some() {
            0
        } else {
            index as usize
        };
        let surface = &mut self.surfaces[target];
        let mut recording = graphics.record(surface, draw)?;
        let info = InsertRecordingInfo::new(&mut recording)
            .target_surface_with_state(surface, &self.final_state);
        // SAFETY: This slot's previous submission completed. Reset only after acquisition.
        unsafe { gpu.raw.reset_fences(&[frame.complete])? };
        if let Some(copy) = &self.copy {
            graphics.submit(&info)?;
            let commands = [copy.commands[index as usize]];
            let waits = [frame.acquired];
            let signals = [ready];
            let submit = vk::SubmitInfo::default()
                .wait_semaphores(&waits)
                .wait_dst_stage_mask(&[vk::PipelineStageFlags::ALL_COMMANDS])
                .command_buffers(&commands)
                .signal_semaphores(&signals);
            // SAFETY: Graphite submitted on this queue. The copy waits for the destination
            // and has a memory dependency on Graphite's writes to the shared source.
            unsafe { gpu.raw.queue_submit(gpu.queue, &[submit], frame.complete)? };
        } else {
            // SAFETY: Both are live binary semaphores. Each acquire has exactly one GPU wait,
            // and each image signals its own presentation semaphore once per acquisition.
            let (waits, signals) = unsafe {
                (
                    [gvk::backend_semaphores::make_vulkan(
                        frame.acquired.as_raw() as _,
                    )],
                    [gvk::backend_semaphores::make_vulkan(ready.as_raw() as _)],
                )
            };
            graphics.submit(&info.wait_semaphores(&waits).signal_semaphores(&signals))?;
            // SAFETY: A zero-batch fence covers the preceding Graphite submission on this queue.
            unsafe { gpu.raw.queue_submit(gpu.queue, &[], frame.complete)? };
        }
        let waits = [ready];
        let chains = [self.handle];
        let indices = [index];
        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&waits)
            .swapchains(&chains)
            .image_indices(&indices);
        // SAFETY: The acquired image transitions to PRESENT_SRC_KHR before ready is signaled.
        let changed = unsafe { gpu.swapchain.queue_present(gpu.queue, &present)? };
        self.outdated = suboptimal || changed;
        self.next_frame = (self.next_frame + 1) % FRAMES_IN_FLIGHT;
        Ok(FrameStatus::Presented)
    }
}

fn wrap(
    graphics: &mut Graphics,
    image: vk::Image,
    extent: vk::Extent2D,
    format: Format,
    usage: vk::ImageUsageFlags,
) -> Result<Surface, Error> {
    let info = gvk::TextureInfo {
        format: format.skia,
        image_usage_flags: usage.as_raw(),
        ..Default::default()
    };
    // SAFETY: Each image is wrapped once before first use. The swapchain owns it until all
    // work completes, and drops the borrowing surface before releasing the underlying image.
    let texture = unsafe {
        gvk::backend_textures::make_vulkan(
            (extent.width as i32, extent.height as i32),
            &info,
            sk::ImageLayout::UNDEFINED,
            sk::QUEUE_FAMILY_IGNORED,
            image.as_raw() as _,
            &sk::Alloc::default(),
        )
    };
    graphite::surfaces::wrap_backend_texture(
        &mut graphics.recorder,
        &texture,
        format.color,
        None,
        None,
    )
    .ok_or(Error::Graphite("wrap a Vulkan render target"))
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.surfaces.clear();
        self.copy.take();
        // SAFETY: Backend drains this queue before dropping the chain. A partially built
        // chain has never been submitted, and Vulkan allows null handles in destroy calls.
        unsafe {
            for frame in &self.frames {
                self.device.raw.destroy_semaphore(frame.acquired, None);
                self.device.raw.destroy_fence(frame.complete, None);
            }
            for &ready in &self.present_ready {
                self.device.raw.destroy_semaphore(ready, None);
            }
            self.device.swapchain.destroy_swapchain(self.handle, None);
        }
    }
}
