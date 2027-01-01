//! Player UI in logical pixels, independent of the window system and event loop.

mod components;
mod drawing;
mod i18n;
mod motion;
mod preferences;

use std::time::Instant;

use components::{
    sidebar::{INSET, Sidebar, WIDTH},
    toolbar::Toolbar,
};
use motion::Motion;
use skia_safe::{Canvas, FontMgr, IRect, Point};

pub use components::settings::SettingsUi;
pub use components::sidebar::Page;
pub use components::toolbar::SearchInput;
pub use drawing::WINDOW_RADIUS;
pub use i18n::Language;
pub use preferences::{Accent, Appearance, Preferences, Startup};

const SIDEBAR_EXTENT: f32 = INSET + WIDTH + drawing::Glass::OUTSET;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAction {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
    OpenSettings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Window(WindowAction),
    Toggle,
    Link(Page),
    Back,
    Forward,
    Search,
    ClearSearch,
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
    preferences: Preferences,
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
        Self::with_preferences(height, Preferences::default())
    }

    pub fn with_preferences(height: f32, preferences: Preferences) -> Result<Self, &'static str> {
        let manager = FontMgr::default();
        let page = preferences.startup.page();
        let sidebar = Sidebar::new(&manager, height, page, preferences)?;
        let mut toolbar = Toolbar::new(manager, preferences.language)?;
        if page == Page::Search {
            toolbar.search.set_active(true, Instant::now());
        }
        Ok(Self {
            preferences,
            sidebar,
            toolbar,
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

    pub fn set_preferences(
        &mut self,
        preferences: Preferences,
        now: Instant,
    ) -> Result<(), &'static str> {
        if self.preferences.language != preferences.language {
            let manager = FontMgr::default();
            self.sidebar = Sidebar::new(&manager, self.height, self.selected(), preferences)?;
            self.sidebar.hover(self.hovered.and_then(Target::page), now);
            self.toolbar
                .search
                .set_language(&manager, preferences.language)?;
        } else if self.preferences.appearance != preferences.appearance
            || self.preferences.reduce_transparency != preferences.reduce_transparency
        {
            self.sidebar.resize(self.height, preferences.into());
        }
        self.preferences = preferences;
        if !preferences.keep_search && self.selected() != Page::Search {
            self.toolbar.search.clear(now);
        }
        Ok(())
    }

    pub fn resize(&mut self, height: f32, maximized: bool, now: Instant) {
        self.maximized = maximized;
        if height > 0.0 && height != self.height {
            self.height = height;
            self.sidebar.resize(height, self.preferences.into());
            self.update_hover(now);
        }
    }

    fn offset(&self) -> f32 {
        (self.open.value - 1.0) * SIDEBAR_EXTENT
    }

    pub fn animation_bounds(&self, scale: f32) -> IRect {
        let mut bounds = self.toolbar.redraw_bounds(self.open.active());
        if self.open.active() || (self.open.value > 0.0 && self.sidebar.animating()) {
            bounds.left = 0.0;
            bounds.right = bounds.right.max(SIDEBAR_EXTENT);
            bounds.bottom = self.height;
        }
        IRect::new(
            (bounds.left * scale).floor() as i32,
            0,
            (bounds.right * scale).ceil() as i32,
            (bounds.bottom * scale).ceil() as i32,
        )
    }

    fn hit_test(&self, mut point: Point) -> Option<Target> {
        if let Some(target) = self.toolbar.hit_test(point, self.open.value) {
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
        if self.pressed == Some(Target::Search)
            && let Some(point) = self.pointer
        {
            self.toolbar.search.point(point.x, true, now);
            self.update_hover(now);
            return true;
        }
        self.update_hover(now)
    }

    pub fn cancel_press(&mut self, now: Instant) {
        self.pressed = None;
        self.toolbar.search.blur(now);
        self.pointer_moved(None, now);
    }

    pub fn over_text(&self) -> bool {
        self.hovered == Some(Target::Search)
    }

    pub fn search_query(&self) -> &str {
        self.toolbar.search.query()
    }

    pub fn search_caret(&self) -> Option<(f32, f32)> {
        self.toolbar.search.caret_position()
    }

    pub fn search_input(&mut self, input: SearchInput<'_>, now: Instant) -> bool {
        let changed = self.toolbar.search.input(input, now);
        if changed {
            self.update_hover(now);
        }
        changed
    }

    pub fn next_redraw(&self) -> Option<Instant> {
        self.toolbar.search.next_redraw()
    }

    pub fn pointer_button(&mut self, down: bool, now: Instant) -> Option<WindowAction> {
        if down {
            match (self.hovered, self.pointer) {
                (Some(Target::Search), Some(point)) => {
                    self.toolbar.search.point(point.x, false, now)
                }
                (Some(Target::ClearSearch | Target::Link(Page::Search)), _) => {}
                _ => self.toolbar.search.blur(now),
            }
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
            Target::Link(Page::Settings) => return Some(WindowAction::OpenSettings),
            Target::Link(_) | Target::Back | Target::Forward => {
                if let Some(page) = self
                    .toolbar
                    .navigation
                    .follow(pressed, self.selected(), now)
                    .or(pressed.page())
                {
                    self.sidebar.select(page, pressed.page(), now);
                    self.toolbar.search.set_active(page == Page::Search, now);
                    if page != Page::Search && !self.preferences.keep_search {
                        self.toolbar.search.clear(now);
                    }
                }
            }
            Target::ClearSearch => {
                self.toolbar.search.clear(now);
                self.update_hover(now);
            }
            Target::Search => {}
        }
        None
    }

    /// The caller scales the canvas to logical pixels and requests another frame only
    /// while a transition is active.
    #[must_use]
    pub fn draw(&mut self, canvas: &Canvas, now: Instant) -> bool {
        let old_open = self.open.value;
        let mut moving = self.open.advance(now);
        let width =
            canvas.base_layer_size().width as f32 / canvas.local_to_device_as_3x3().scale_x();
        if self.toolbar.layout(width, self.open.value, now) || old_open != self.open.value {
            self.update_hover(now);
        }
        let pressed = self.pressed.filter(|target| Some(*target) == self.hovered);
        let palette = self.preferences.into();
        drawing::window(canvas, self.maximized, palette, |scale| {
            if self.open.value > 0.0 {
                let save = canvas.save();
                canvas.translate(((self.offset() * scale).round() / scale, 0.0));
                moving |= self.sidebar.draw(canvas, self.open.value, palette, now);
                canvas.restore_to_count(save);
            }
            moving |= self
                .toolbar
                .draw(canvas, self.open.value, pressed, palette, now);
        });
        moving
    }
}
