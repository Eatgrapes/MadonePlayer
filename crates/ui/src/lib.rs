//! Player UI in logical pixels, independent of the window system and event loop.

mod components;
mod drawing;
mod motion;

use std::time::Instant;

use components::{
    sidebar::{INSET, Sidebar, WIDTH},
    toolbar::Toolbar,
};
use motion::Motion;
use skia_safe::{Canvas, IRect, Point};

pub use components::sidebar::Page;
pub use drawing::WINDOW_RADIUS;

const SIDEBAR_EXTENT: f32 = INSET + WIDTH + drawing::Glass::OUTSET;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Window(WindowAction),
    Toggle,
    Link(Page),
}

impl Target {
    fn page(self) -> Option<Page> {
        match self {
            Self::Link(page) => Some(page),
            _ => None,
        }
    }
}

pub struct Ui {
    sidebar: Sidebar,
    toolbar: Toolbar,
    open: Motion,
    height: f32,
    maximized: bool,
    pointer: Option<Point>,
    hovered: Option<Target>,
    pressed: Option<Target>,
}

impl Ui {
    pub fn new(height: f32) -> Result<Self, &'static str> {
        Ok(Self {
            sidebar: Sidebar::new(height)?,
            toolbar: Toolbar::new(),
            open: Motion::at(1.0),
            height,
            maximized: false,
            pointer: None,
            hovered: None,
            pressed: None,
        })
    }

    pub fn selected(&self) -> Page {
        self.sidebar.selected
    }

    pub fn resize(&mut self, height: f32, maximized: bool, now: Instant) {
        self.maximized = maximized;
        if height > 0.0 && height != self.height {
            self.height = height;
            self.sidebar.resize(height);
            self.update_hover(now);
        }
    }

    fn offset(&self) -> f32 {
        (self.open.value - 1.0) * SIDEBAR_EXTENT
    }

    /// All animated content currently lives in the sidebar and its shadow.
    pub fn animation_bounds(&self, scale: f32) -> IRect {
        IRect::from_wh(
            (SIDEBAR_EXTENT * scale).ceil() as i32,
            (self.height * scale).ceil() as i32,
        )
    }

    fn hit_test(&self, mut point: Point) -> Option<Target> {
        if let Some(target) = Toolbar::hit_test(point, self.open.value) {
            return Some(target);
        }
        point.x -= self.offset();
        self.sidebar
            .hit_test(point, self.open.value)
            .map(Target::Link)
    }

    fn update_hover(&mut self, now: Instant) -> bool {
        let target = self.pointer.and_then(|point| self.hit_test(point));
        if self.hovered == target {
            return false;
        }
        self.hovered = target;
        self.toolbar.hover(target, now);
        self.sidebar.hover(target.and_then(Target::page), now);
        true
    }

    /// Returns whether the change in hover state needs a frame.
    pub fn pointer_moved(&mut self, point: Option<(f32, f32)>, now: Instant) -> bool {
        self.pointer = point.map(Point::from);
        self.update_hover(now)
    }

    pub fn cancel_press(&mut self, now: Instant) {
        self.pressed = None;
        self.pointer_moved(None, now);
    }

    pub fn pointer_button(&mut self, down: bool, now: Instant) -> Option<WindowAction> {
        if down {
            if self.hovered == Some(Target::Window(WindowAction::Drag)) {
                return Some(WindowAction::Drag);
            }
            self.pressed = self.hovered;
            return None;
        }
        let pressed = self.pressed.take()?;
        if self.hovered != Some(pressed) {
            return None;
        }
        match pressed {
            Target::Window(action) => return Some(action),
            Target::Toggle => self.open.to(1.0 - self.open.target, now, 0.30),
            Target::Link(page) => self.sidebar.select(page, now),
        }
        None
    }

    /// The caller scales the canvas to logical pixels and requests another frame only
    /// while a transition is active.
    #[must_use]
    pub fn draw(&mut self, canvas: &Canvas, now: Instant) -> bool {
        let old_open = self.open.value;
        let mut moving = self.open.advance(now);
        if old_open != self.open.value {
            self.update_hover(now);
        }
        let pressed = self.pressed.filter(|target| Some(*target) == self.hovered);
        drawing::window(canvas, self.maximized, |scale| {
            if self.open.value > 0.0 {
                let save = canvas.save();
                canvas.translate(((self.offset() * scale).round() / scale, 0.0));
                moving |= self.sidebar.draw(canvas, self.open.value, now);
                canvas.restore_to_count(save);
            }
            moving |= self.toolbar.draw(canvas, self.open.value, pressed, now);
        });
        moving
    }
}
