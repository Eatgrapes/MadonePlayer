use std::rc::Rc;

use ash::vk;

use super::{config::render_usage, device::Device};
use crate::Error;

/// One device-local color image for surfaces that cannot be Vulkan input attachments.
/// Both rendering and copies use the same queue, so all swapchain images can share it.
pub(super) struct CopyTarget {
    pub image: vk::Image,
    pub commands: Vec<vk::CommandBuffer>,
    memory: vk::DeviceMemory,
    pool: vk::CommandPool,
    device: Rc<Device>,
}

impl CopyTarget {
    pub fn new(
        device: Rc<Device>,
        extent: vk::Extent2D,
        format: vk::Format,
        images: &[vk::Image],
    ) -> Result<Self, Error> {
        let size = vk::Extent3D {
            width: extent.width,
            height: extent.height,
            depth: 1,
        };
        let image_info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(size)
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .usage(render_usage());
        let mut target = Self {
            image: vk::Image::null(),
            memory: vk::DeviceMemory::null(),
            pool: vk::CommandPool::null(),
            commands: Vec::new(),
            device,
        };
        let gpu = &target.device;
        // SAFETY: The new image is not used until it has dedicated, compatible storage.
        // Every acquired handle is owned by target, including on partial initialization.
        unsafe {
            target.image = gpu.raw.create_image(&image_info, None)?;
            let requirements = gpu.raw.get_image_memory_requirements(target.image);
            let allocation = vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(gpu.memory_type(requirements.memory_type_bits)?);
            target.memory = gpu.raw.allocate_memory(&allocation, None)?;
            gpu.raw.bind_image_memory(target.image, target.memory, 0)?;
            let pool_info = vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family);
            target.pool = gpu.raw.create_command_pool(&pool_info, None)?;
            let buffers = vk::CommandBufferAllocateInfo::default()
                .command_pool(target.pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(images.len() as u32);
            target.commands = gpu.raw.allocate_command_buffers(&buffers)?;
        }
        for (&command, &image) in target.commands.iter().zip(images) {
            target.record(command, image, size)?;
        }
        Ok(target)
    }

    fn record(
        &self,
        command: vk::CommandBuffer,
        image: vk::Image,
        size: vk::Extent3D,
    ) -> Result<(), Error> {
        use vk::{AccessFlags as Access, ImageLayout as Layout, PipelineStageFlags as Stage};
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::SIMULTANEOUS_USE);
        let color = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1);
        let region = vk::ImageCopy::default()
            .src_subresource(color)
            .dst_subresource(color)
            .extent(size);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let barrier = vk::ImageMemoryBarrier::default()
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(range);
        let discard = barrier
            .old_layout(Layout::UNDEFINED)
            .new_layout(Layout::TRANSFER_DST_OPTIMAL)
            .dst_access_mask(Access::TRANSFER_WRITE);
        let visible = vk::MemoryBarrier::default()
            .src_access_mask(Access::MEMORY_WRITE)
            .dst_access_mask(Access::TRANSFER_READ);
        let present = barrier
            .old_layout(Layout::TRANSFER_DST_OPTIMAL)
            .new_layout(Layout::PRESENT_SRC_KHR)
            .src_access_mask(Access::TRANSFER_WRITE);
        let raw = &self.device.raw;
        // SAFETY: The two images have identical extents and formats. Graphite leaves the source
        // in TRANSFER_SRC, and the submit waits on acquisition before discarding the destination.
        unsafe {
            raw.begin_command_buffer(command, &begin)?;
            raw.cmd_pipeline_barrier(
                command,
                Stage::ALL_COMMANDS,
                Stage::TRANSFER,
                vk::DependencyFlags::empty(),
                &[visible],
                &[],
                &[discard],
            );
            raw.cmd_copy_image(
                command,
                self.image,
                Layout::TRANSFER_SRC_OPTIMAL,
                image,
                Layout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
            raw.cmd_pipeline_barrier(
                command,
                Stage::TRANSFER,
                Stage::BOTTOM_OF_PIPE,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[present],
            );
            raw.end_command_buffer(command)?;
        }
        Ok(())
    }
}

impl Drop for CopyTarget {
    fn drop(&mut self) {
        // SAFETY: The swapchain drains submissions and releases its surfaces before this target.
        unsafe {
            self.device.raw.destroy_command_pool(self.pool, None);
            self.device.raw.destroy_image(self.image, None);
            self.device.raw.free_memory(self.memory, None);
        }
    }
}
