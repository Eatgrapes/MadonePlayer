use glutin::{
    api::egl::{config::Config, display::Display},
    config::{Api, ColorBufferType, ConfigTemplateBuilder},
    prelude::*,
};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle, RawWindowHandle};

use crate::Error;

/// Choose the X11 visual before creating the window. Wayland has no visual IDs.
pub fn x11_visual(display: &impl HasDisplayHandle) -> Result<Option<u32>, Error> {
    let handle = display.display_handle()?.as_raw();
    if !matches!(handle, RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)) {
        return Ok(None);
    }
    Ok(Some(choose(display, None)?.native_visual()))
}

pub(super) fn choose(
    owner: &impl HasDisplayHandle,
    window: Option<RawWindowHandle>,
) -> Result<Config, Error> {
    let handle = owner.display_handle()?;
    // SAFETY: The display is borrowed from the live event loop or retained window.
    let display = unsafe { Display::new(handle.as_raw())? };
    let mut template = ConfigTemplateBuilder::new()
        .with_api(Api::GLES2)
        .with_depth_size(0)
        .with_stencil_size(8)
        .with_alpha_size(8);
    if let Some(window) = window {
        template = template.compatible_with_native_window(window);
    }
    // SAFETY: Any supplied native window belongs to this display.
    let configs = unsafe { display.find_configs(template.build())? };
    configs
        .filter(|config| {
            config.alpha_size() == 8
                && matches!(
                    config.color_buffer_type(),
                    Some(ColorBufferType::Rgb {
                        r_size: 8,
                        g_size: 8,
                        b_size: 8
                    })
                )
        })
        .min_by_key(|config| {
            (
                !config.supports_transparency().unwrap_or(false),
                !config.hardware_accelerated(),
                !config.api().contains(Api::GLES3),
                config.num_samples(),
                config.depth_size(),
            )
        })
        .ok_or(Error::Unavailable(
            "no compatible RGBA8 EGL window configuration",
        ))
}
