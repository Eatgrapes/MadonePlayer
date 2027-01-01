mod input;
#[cfg(windows)]
mod region;

use std::{error::Error, rc::Rc, time::Instant};

use renderer::{FrameStatus, Renderer};
use ui::{Ui, WindowAction};
use winit::{
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    window::{CursorIcon, ResizeDirection, Theme, Window},
};

pub(super) struct PlayerWindow {
    renderer: Renderer<Rc<Window>>,
    ui: Ui,
    resize_edge: Option<ResizeDirection>,
    cursor: CursorIcon,
    ime_position: Option<(f32, f32)>,
    last_layout: Option<(PhysicalSize<u32>, f64, bool)>,
}

impl PlayerWindow {
    pub fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("Madone Player")
            .with_theme(Some(Theme::Dark))
            .with_decorations(false)
            .with_transparent(cfg!(target_os = "linux"))
            .with_inner_size(LogicalSize::new(1080.0, 720.0))
            .with_min_inner_size(LogicalSize::new(440.0, 440.0));
        #[cfg(target_os = "linux")]
        let attributes = match renderer::x11_visual(event_loop)? {
            Some(visual) => {
                use winit::platform::x11::WindowAttributesExtX11;
                attributes.with_x11_visual(visual)
            }
            None => attributes,
        };
        let window = event_loop.create_window(attributes)?;
        let height = window
            .inner_size()
            .to_logical::<f32>(window.scale_factor())
            .height;
        Ok(Self {
            renderer: Renderer::new(Rc::new(window))?,
            ui: Ui::new(height)?,
            resize_edge: None,
            cursor: CursorIcon::Default,
            ime_position: None,
            last_layout: None,
        })
    }

    pub fn native(&self) -> &Window {
        self.renderer.window()
    }

    pub fn suspend(&mut self) {
        self.cancel_press();
        self.last_layout = None;
        self.renderer.suspend();
    }

    pub fn cancel_press(&mut self) {
        self.ui.cancel_press(Instant::now());
        self.sync_input();
    }

    pub fn next_redraw(&self) -> Option<Instant> {
        self.ui.next_redraw()
    }

    pub fn pointer_moved(&mut self, position: Option<PhysicalPosition<f64>>) -> bool {
        let window = self.native();
        let scale = window.scale_factor();
        let point = position.map(|pos| pos.to_logical::<f32>(scale));
        let edge = point
            .and_then(|pos| resize_edge(pos, window.inner_size().to_logical(scale)))
            .filter(|_| !window.is_maximized());
        self.resize_edge = edge;
        let point = point.filter(|_| edge.is_none()).map(|p| (p.x, p.y));
        let changed = self.ui.pointer_moved(point, Instant::now());
        self.sync_input();
        changed
    }

    pub fn pointer_button(&mut self, down: bool, event_loop: &ActiveEventLoop) {
        if down && let Some(edge) = self.resize_edge {
            let _ = self.native().drag_resize_window(edge);
            return;
        }
        let action = self.ui.pointer_button(down, Instant::now());
        self.sync_input();
        let Some(action) = action else { return };
        let window = self.native();
        match action {
            WindowAction::Close => event_loop.exit(),
            WindowAction::Minimize => window.set_minimized(true),
            WindowAction::ToggleMaximize => window.set_maximized(!window.is_maximized()),
            WindowAction::Drag => {
                let _ = window.drag_window();
            }
        }
    }

    pub fn draw(&mut self) -> Result<FrameStatus, Box<dyn Error>> {
        let window = Rc::clone(self.renderer.window());
        let size = window.inner_size();
        let scale = window.scale_factor();
        let maximized = window.is_maximized();
        let layout = (size, scale, maximized);
        let changed = self.last_layout != Some(layout);
        #[cfg(windows)]
        if changed && size.width != 0 && size.height != 0 {
            region::apply(&window, maximized)?;
        }
        let damage = (!changed).then(|| self.ui.animation_bounds(scale as f32));
        let mut animate = false;
        let status = self.renderer.render_region(size.into(), damage, |canvas| {
            let now = Instant::now();
            self.ui
                .resize(size.to_logical::<f32>(scale).height, maximized, now);
            canvas.scale((scale as f32, scale as f32));
            animate = self.ui.draw(canvas, now);
            // Only notify Wayland once a drawable has actually been acquired.
            window.pre_present_notify();
        })?;
        if status == FrameStatus::Presented {
            self.last_layout = Some(layout);
            self.sync_input();
            if animate {
                window.request_redraw();
            }
        }
        Ok(status)
    }
}

fn resize_edge(point: LogicalPosition<f32>, size: LogicalSize<f32>) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    const EDGE: f32 = 5.0;
    let left = point.x < EDGE;
    let right = point.x >= size.width - EDGE;
    let top = point.y < EDGE;
    let bottom = point.y >= size.height - EDGE;
    if !(left || right || top || bottom) {
        return None;
    }
    let corner = ui::WINDOW_RADIUS;
    match (
        point.x < corner,
        point.y < corner,
        point.x >= size.width - corner,
        point.y >= size.height - corner,
    ) {
        (true, true, ..) => Some(NorthWest),
        (true, _, _, true) => Some(SouthWest),
        (_, true, true, _) => Some(NorthEast),
        (_, _, true, true) => Some(SouthEast),
        _ if left => Some(West),
        _ if right => Some(East),
        _ if top => Some(North),
        _ => Some(South),
    }
}
