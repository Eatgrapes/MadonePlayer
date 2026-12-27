mod config;
mod copy;
mod device;
mod swapchain;

use std::rc::Rc;

use ash::vk;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use skia_safe::Canvas;

use self::{device::Device, swapchain::Swapchain};
use crate::{Error, FrameStatus, graphite::Graphics};

pub(crate) struct Backend {
    chain: Option<Swapchain>,
    graphics: Graphics,
    device: Rc<Device>,
}

impl Backend {
    pub fn new(window: &(impl HasWindowHandle + HasDisplayHandle)) -> Result<Self, Error> {
        let (device, graphics) = Device::open(window)?;
        Ok(Self {
            chain: None,
            graphics,
            device,
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.device.name
    }

    pub fn suspend(&mut self) {
        if self.chain.is_some() {
            // SAFETY: This thread exclusively owns both Graphite and the presentation queue.
            // Wait only when retiring a swapchain, never between ordinary frames.
            let _ = unsafe { self.device.raw.device_wait_idle() };
            self.graphics.context.check_async_work_completion();
            self.chain.take();
        }
    }

    pub fn render(
        &mut self,
        size: (u32, u32),
        _damage: Option<skia_safe::IRect>,
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        if self
            .chain
            .as_ref()
            .is_some_and(|chain| chain.outdated || chain.requested_size != size)
        {
            self.suspend();
        }
        if self.chain.is_none() {
            self.chain = match Swapchain::new(self.device.clone(), &mut self.graphics, size) {
                Err(Error::Vulkan(vk::Result::ERROR_OUT_OF_DATE_KHR)) => {
                    return Ok(FrameStatus::Retry);
                }
                result => result?,
            };
        }
        let Some(chain) = self.chain.as_mut() else {
            return Ok(FrameStatus::Suspended);
        };
        match chain.render(&mut self.graphics, draw) {
            Err(Error::Vulkan(vk::Result::ERROR_OUT_OF_DATE_KHR)) => {
                chain.outdated = true;
                Ok(FrameStatus::Retry)
            }
            result => result,
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.suspend();
    }
}
