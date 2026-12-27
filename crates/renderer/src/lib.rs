//! Native Skia rendering with Direct3D 11 on Windows and Graphite/Vulkan on Linux.

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
compile_error!("renderer supports Windows and Linux");

#[cfg(windows)]
mod d3d11;
#[cfg(target_os = "linux")]
mod graphite;
#[cfg(target_os = "linux")]
mod images;
#[cfg(target_os = "linux")]
mod vulkan;

#[cfg(windows)]
use d3d11::Backend;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
pub use skia_safe as skia;
use thiserror::Error;
#[cfg(target_os = "linux")]
use vulkan::Backend;

#[derive(Debug, Error)]
pub enum Error {
    #[error("window handle unavailable: {0}")]
    Window(#[from] raw_window_handle::HandleError),
    #[error("{0}")]
    Unavailable(&'static str),
    #[cfg(windows)]
    #[error("Direct3D 11 error: {0}")]
    Direct3D(#[from] windows::core::Error),
    #[cfg(target_os = "linux")]
    #[error("Graphite failed to {0}")]
    Graphite(&'static str),
    #[cfg(target_os = "linux")]
    #[error("Graphite rejected the recording ({0:?})")]
    Recording(skia::gpu::graphite::InsertStatus),
    #[cfg(target_os = "linux")]
    #[error("Vulkan loader unavailable: {0}")]
    Loader(#[from] ash::LoadingError),
    #[cfg(target_os = "linux")]
    #[error("Vulkan error: {0:?}")]
    Vulkan(#[from] ash::vk::Result),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum FrameStatus {
    Presented,
    /// The window has no drawable area. Wait for a resize or resume event.
    Suspended,
    /// The presentation target changed or was busy. Request a fresh frame.
    Retry,
}

/// Owns the handle provider so the native window outlives all GPU resources.
/// Construct and draw on the window's event thread.
pub struct Renderer<W> {
    backend: Backend,
    window: W,
}

impl<W: HasWindowHandle + HasDisplayHandle> Renderer<W> {
    pub fn new(window: W) -> Result<Self, Error> {
        let backend = Backend::new(&window)?;
        Ok(Self { backend, window })
    }

    pub fn window(&self) -> &W {
        &self.window
    }

    pub fn adapter_name(&self) -> &str {
        self.backend.adapter_name()
    }

    /// Release size-dependent presentation resources while the window is hidden.
    pub fn suspend(&mut self) {
        self.backend.suspend();
    }

    /// Use the current physical pixel size. The callback paints one complete frame and is
    /// skipped when no drawable can be acquired. No background redraw loop is started.
    pub fn render(
        &mut self,
        size: (u32, u32),
        draw: impl FnOnce(&skia::Canvas),
    ) -> Result<FrameStatus, Error> {
        self.render_region(size, None, draw)
    }

    /// `damage` is the region changed since the last presentation in physical pixels.
    /// Always paint the full scene. A new target or backend may need every pixel.
    pub fn render_region(
        &mut self,
        size: (u32, u32),
        damage: Option<skia::IRect>,
        draw: impl FnOnce(&skia::Canvas),
    ) -> Result<FrameStatus, Error> {
        if size.0 == 0 || size.1 == 0 {
            self.suspend();
            return Ok(FrameStatus::Suspended);
        }
        self.backend.render(size, damage, draw)
    }
}
