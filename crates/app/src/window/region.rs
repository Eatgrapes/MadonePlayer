use std::error::Error;

use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub(super) fn apply(window: &Window, maximized: bool) -> Result<(), Box<dyn Error>> {
    let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
        unreachable!("winit on Windows uses a Win32 window");
    };
    // SAFETY: The window owns this HWND on the event thread. On success Windows
    // takes ownership of the region. A null region restores the full window.
    unsafe {
        let region = if maximized {
            0
        } else {
            let r = (ui::WINDOW_RADIUS * window.scale_factor() as f32).round() as i32;
            let size = window.outer_size();
            let width = size.width as i32 + 1;
            let height = size.height as i32 + 1;
            let region = CreateRoundRectRgn(0, 0, width, height, 2 * r, 2 * r);
            if region == 0 {
                return Err("Could not create the window region".into());
            }
            region
        };
        if SetWindowRgn(handle.hwnd.get(), region, 1) == 0 {
            if region != 0 {
                DeleteObject(region);
            }
            return Err("Could not apply the window region".into());
        }
    }
    Ok(())
}
