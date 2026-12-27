use std::{ffi::CStr, rc::Rc};

use ash::{
    khr,
    vk::{self, Handle},
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use skia_safe::gpu::{graphite, vk as sk};

use super::config::{Format, Path};
use crate::{Error, graphite::Graphics};

struct Instance {
    entry: ash::Entry,
    raw: ash::Instance,
    surface_api: khr::surface::Instance,
    surface: vk::SurfaceKHR,
    api_version: u32,
}

impl Instance {
    fn new(window: &(impl HasDisplayHandle + HasWindowHandle)) -> Result<Self, Error> {
        let display = window.display_handle()?.as_raw();
        let handle = window.window_handle()?.as_raw();
        let extensions = ash_window::enumerate_required_extensions(display)?;
        // SAFETY: The entry owns the loader until after the instance has been destroyed.
        let entry = unsafe { ash::Entry::load()? };
        // SAFETY: The loader is live and ash supplies the output storage.
        let api_version = unsafe { entry.try_enumerate_instance_version()? }
            .filter(|&v| v >= vk::API_VERSION_1_1)
            .ok_or(Error::Unavailable("Graphite requires Vulkan 1.1 or later"))?;
        let app = vk::ApplicationInfo::default()
            .application_name(c"MadonePlayer")
            .api_version(api_version);
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(extensions);
        // SAFETY: All pointers in the create info remain live for this call.
        let raw = unsafe { entry.create_instance(&info, None)? };
        let mut instance = Self {
            surface_api: khr::surface::Instance::new(&entry, &raw),
            surface: vk::SurfaceKHR::null(),
            raw,
            entry,
            api_version,
        };
        // SAFETY: Both handles come from the same window, owned by Renderer until backend drop.
        instance.surface = unsafe {
            ash_window::create_surface(&instance.entry, &instance.raw, display, handle, None)?
        };
        Ok(instance)
    }

    fn candidate(&self, physical: vk::PhysicalDevice) -> Result<Adapter, Error> {
        // SAFETY: The physical device and surface belong to this live instance.
        unsafe {
            let props = self.raw.get_physical_device_properties(physical);
            if props.api_version < vk::API_VERSION_1_1 {
                return Err(Error::Unavailable(
                    "the adapter does not support Vulkan 1.1",
                ));
            }
            let extensions = self.raw.enumerate_device_extension_properties(physical)?;
            if !extensions
                .iter()
                .any(|ext| ext.extension_name_as_c_str() == Ok(khr::swapchain::NAME))
            {
                return Err(Error::Unavailable("VK_KHR_swapchain is unavailable"));
            }
            let families = self
                .raw
                .get_physical_device_queue_family_properties(physical);
            for (index, family) in families.iter().enumerate() {
                let index = index as u32;
                if family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                    && self.surface_api.get_physical_device_surface_support(
                        physical,
                        index,
                        self.surface,
                    )?
                {
                    let caps = self
                        .surface_api
                        .get_physical_device_surface_capabilities(physical, self.surface)?;
                    let path = Path::select(caps.supported_usage_flags)?;
                    Format::select(
                        &self
                            .surface_api
                            .get_physical_device_surface_formats(physical, self.surface)?,
                    )?;
                    return Ok(Adapter {
                        physical,
                        family: index,
                        name: CStr::from_ptr(props.device_name.as_ptr())
                            .to_string_lossy()
                            .into_owned(),
                        kind: props.device_type,
                        path,
                    });
                }
            }
        }
        Err(Error::Unavailable(
            "no queue supports both graphics and presentation",
        ))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: Device holds the instance until its swapchains and device have been destroyed.
        unsafe {
            self.surface_api.destroy_surface(self.surface, None);
            self.raw.destroy_instance(None);
        }
    }
}

struct Adapter {
    physical: vk::PhysicalDevice,
    family: u32,
    name: String,
    kind: vk::PhysicalDeviceType,
    path: Path,
}

pub(super) struct Device {
    pub raw: ash::Device,
    pub queue: vk::Queue,
    pub family: u32,
    pub swapchain: khr::swapchain::Device,
    pub name: String,
    physical: vk::PhysicalDevice,
    instance: Rc<Instance>,
}

impl Device {
    pub fn open(
        window: &(impl HasDisplayHandle + HasWindowHandle),
    ) -> Result<(Rc<Self>, Graphics), Error> {
        let instance = Rc::new(Instance::new(window)?);
        // SAFETY: The instance is live for enumeration and all returned devices.
        let devices = unsafe { instance.raw.enumerate_physical_devices()? };
        let mut candidates = Vec::new();
        let mut error = Error::Unavailable("no Vulkan adapter found");
        for physical in devices {
            match instance.candidate(physical) {
                Ok(adapter) => candidates.push(adapter),
                Err(reason) => error = reason,
            }
        }
        // Prefer native presentation on hardware, then the lower-power integrated adapter.
        candidates.sort_by_key(|a| {
            (
                a.kind == vk::PhysicalDeviceType::CPU,
                a.path == Path::Copy,
                a.kind != vk::PhysicalDeviceType::INTEGRATED_GPU,
            )
        });
        for adapter in candidates {
            match Self::create(instance.clone(), adapter) {
                Ok(pair) => return Ok(pair),
                Err(reason) => error = reason,
            }
        }
        Err(error)
    }

    fn create(instance: Rc<Instance>, adapter: Adapter) -> Result<(Rc<Self>, Graphics), Error> {
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(adapter.family)
            .queue_priorities(&[1.0])];
        let extensions = [khr::swapchain::NAME.as_ptr()];
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extensions);
        // SAFETY: The selected adapter supports both the extension and queue zero of this family.
        let raw = unsafe { instance.raw.create_device(adapter.physical, &info, None)? };
        // SAFETY: Queue zero was requested above.
        let queue = unsafe { raw.get_device_queue(adapter.family, 0) };
        let device = Rc::new(Self {
            swapchain: khr::swapchain::Device::new(&instance.raw, &raw),
            physical: adapter.physical,
            family: adapter.family,
            name: adapter.name,
            instance,
            queue,
            raw,
        });
        let graphics = device.create_graphics()?;
        Ok((device, graphics))
    }

    fn create_graphics(&self) -> Result<Graphics, Error> {
        let instance = &self.instance;
        let resolve = |request: sk::GetProcOf| {
            // SAFETY: Graphite requests functions for the handles supplied to its builder below.
            unsafe {
                match request {
                    sk::GetProcOf::Instance(handle, name) => instance
                        .entry
                        .get_instance_proc_addr(vk::Instance::from_raw(handle as u64), name),
                    sk::GetProcOf::Device(handle, name) => instance
                        .raw
                        .get_device_proc_addr(vk::Device::from_raw(handle as u64), name),
                }
                .map_or(std::ptr::null(), |f| f as *const _)
            }
        };
        // SAFETY: Backend drops Graphics before Device. The resolver is used only during setup.
        let backend = unsafe {
            sk::BackendContext::new_builder(
                instance.raw.handle().as_raw() as _,
                self.physical.as_raw() as _,
                self.raw.handle().as_raw() as _,
                (self.queue.as_raw() as _, self.family as usize),
                &resolve,
                Some(instance.api_version.into()),
            )
            .with_extensions(&["VK_KHR_surface"], &["VK_KHR_swapchain"])
            .build()
        };
        let context = graphite::vk::context_factory::make_vulkan(&backend, None)
            .ok_or(Error::Graphite("create a Vulkan context"))?;
        Graphics::new(context)
    }

    pub fn surface(&self) -> vk::SurfaceKHR {
        self.instance.surface
    }

    pub fn capabilities(&self) -> Result<vk::SurfaceCapabilitiesKHR, Error> {
        // SAFETY: The surface and adapter are both retained by this device.
        Ok(unsafe {
            self.instance
                .surface_api
                .get_physical_device_surface_capabilities(self.physical, self.surface())?
        })
    }

    pub fn format(&self) -> Result<Format, Error> {
        // SAFETY: The surface and adapter are both retained by this device.
        let formats = unsafe {
            self.instance
                .surface_api
                .get_physical_device_surface_formats(self.physical, self.surface())?
        };
        Format::select(&formats)
    }

    pub fn memory_type(&self, mask: u32) -> Result<u32, Error> {
        // SAFETY: The adapter remains valid for the lifetime of its instance.
        let props = unsafe {
            self.instance
                .raw
                .get_physical_device_memory_properties(self.physical)
        };
        (0..props.memory_type_count)
            .filter(|i| mask & (1 << i) != 0)
            .max_by_key(|&i| {
                props.memory_types[i as usize]
                    .property_flags
                    .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .ok_or(Error::Unavailable(
                "no compatible memory for a Vulkan color image",
            ))
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: All child objects have been dropped and the queue has been drained.
        unsafe { self.raw.destroy_device(None) };
    }
}
