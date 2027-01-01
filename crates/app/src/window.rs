mod input;
#[cfg(windows)]
mod region;

use std::{
    error::Error,
    rc::Rc,
    time::{Duration, Instant},
};

use renderer::{FrameStatus, Renderer};
use ui::{Appearance, Preferences, SettingsUi, Ui, WindowAction};
use winit::{
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
    event_loop::ActiveEventLoop,
    window::{CursorIcon, ResizeDirection, Theme, Window},
};

enum View {
    Player(Box<Ui>),
    Settings(Box<SettingsUi>),
}

pub(super) struct AppWindow {
    renderer: Renderer<Rc<Window>>,
    view: View,
    resize_edge: Option<ResizeDirection>,
    cursor: CursorIcon,
    ime_position: Option<(f32, f32)>,
    last_layout: Option<(PhysicalSize<u32>, f64, bool)>,
    occluded: bool,
    pub next_frame: Option<Instant>,
}

fn native_theme(appearance: Appearance) -> Theme {
    match appearance {
        Appearance::Dark => Theme::Dark,
        Appearance::Light => Theme::Light,
    }
}

impl AppWindow {
    pub fn new(
        event_loop: &ActiveEventLoop,
        prefs: Preferences,
        parent: Option<&Window>,
    ) -> Result<Self, Box<dyn Error>> {
        let (title, size, min_size) = if parent.is_some() {
            (
                prefs.language.settings_title(),
                SettingsUi::SIZE,
                SettingsUi::MIN_SIZE,
            )
        } else {
            ("Madone Player", (1080.0, 720.0), (440.0, 440.0))
        };
        let size = LogicalSize::<f32>::from(size);
        let mut attributes = Window::default_attributes()
            .with_title(title)
            .with_theme(Some(native_theme(prefs.appearance)))
            .with_decorations(false)
            .with_transparent(cfg!(target_os = "linux"))
            .with_inner_size(size)
            .with_min_inner_size(LogicalSize::<f32>::from(min_size));
        if let Some(parent) = parent
            && let Ok(origin) = parent.outer_position()
        {
            let frame = parent.outer_size();
            let dialog = size.to_physical::<i32>(parent.scale_factor());
            attributes = attributes.with_position(PhysicalPosition::new(
                origin.x + (frame.width as i32 - dialog.width) / 2,
                origin.y + (frame.height as i32 - dialog.height) / 2,
            ));
        }
        #[cfg(target_os = "linux")]
        let attributes = match renderer::x11_visual(event_loop)? {
            Some(visual) => {
                use winit::platform::x11::WindowAttributesExtX11;
                attributes.with_x11_visual(visual)
            }
            None => attributes,
        };
        let window = event_loop.create_window(attributes)?;
        let view = if parent.is_some() {
            View::Settings(Box::new(SettingsUi::new(prefs)?))
        } else {
            let height = window
                .inner_size()
                .to_logical::<f32>(window.scale_factor())
                .height;
            View::Player(Box::new(Ui::with_preferences(height, prefs)?))
        };
        Ok(Self {
            renderer: Renderer::new(Rc::new(window))?,
            view,
            resize_edge: None,
            cursor: CursorIcon::Default,
            ime_position: None,
            last_layout: None,
            occluded: false,
            next_frame: None,
        })
    }

    pub fn native(&self) -> &Window {
        self.renderer.window()
    }

    pub fn request_redraw(&self) {
        if !self.occluded {
            self.native().request_redraw();
        }
    }

    pub fn preferences(&self) -> Option<Preferences> {
        match &self.view {
            View::Settings(ui) => Some(ui.preferences()),
            View::Player(_) => None,
        }
    }

    pub fn apply_preferences(&mut self, prefs: Preferences) -> Result<(), &'static str> {
        match &mut self.view {
            View::Player(ui) => ui.set_preferences(prefs, Instant::now())?,
            View::Settings(_) => self.native().set_title(prefs.language.settings_title()),
        }
        self.native()
            .set_theme(Some(native_theme(prefs.appearance)));
        self.last_layout = None;
        self.request_redraw();
        Ok(())
    }

    pub fn set_occluded(&mut self, hidden: bool) {
        self.occluded = hidden;
        if hidden {
            self.suspend();
        } else {
            self.request_redraw();
        }
    }

    pub fn suspend(&mut self) {
        self.cancel_press();
        self.next_frame = None;
        self.last_layout = None;
        self.renderer.suspend();
    }

    pub fn cancel_press(&mut self) {
        let now = Instant::now();
        match &mut self.view {
            View::Player(ui) => ui.cancel_press(now),
            View::Settings(ui) => ui.cancel_press(now),
        }
        self.sync_input();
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
        let now = Instant::now();
        let changed = match &mut self.view {
            View::Player(ui) => ui.pointer_moved(point, now),
            View::Settings(ui) => ui.pointer_moved(point, now),
        };
        self.sync_input();
        changed
    }

    pub fn pointer_button(&mut self, down: bool) -> Option<WindowAction> {
        if down && let Some(edge) = self.resize_edge {
            let _ = self.native().drag_resize_window(edge);
            return None;
        }
        let now = Instant::now();
        let action = match &mut self.view {
            View::Player(ui) => ui.pointer_button(down, now),
            View::Settings(ui) => ui.pointer_button(down, now),
        };
        self.sync_input();
        self.request_redraw();
        action
    }

    pub fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        if self.occluded {
            return Ok(());
        }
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
        let damage = match &self.view {
            View::Player(ui) if !changed => Some(ui.animation_bounds(scale as f32)),
            _ => None,
        };
        let mut animate = false;
        let status = self.renderer.render_region(size.into(), damage, |canvas| {
            let now = Instant::now();
            canvas.scale((scale as f32, scale as f32));
            animate = match &mut self.view {
                View::Player(ui) => {
                    ui.resize(size.to_logical::<f32>(scale).height, maximized, now);
                    ui.draw(canvas, now)
                }
                View::Settings(ui) => ui.draw(canvas, maximized, now),
            };
            // Only notify Wayland once a drawable has actually been acquired.
            window.pre_present_notify();
        })?;
        self.next_frame = match status {
            FrameStatus::Presented => {
                self.last_layout = Some(layout);
                self.sync_input();
                if animate {
                    window.request_redraw();
                }
                match &self.view {
                    View::Player(ui) => ui.next_redraw(),
                    View::Settings(_) => None,
                }
            }
            FrameStatus::Suspended => None,
            FrameStatus::Retry => Some(Instant::now() + Duration::from_millis(8)),
        };
        Ok(())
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
