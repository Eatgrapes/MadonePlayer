mod layout;
mod view;

use std::time::Instant;

use skia_safe::{Canvas, Point};

use super::toolbar::TrafficLights;
use crate::{
    Accent, Appearance, Language, Preferences, Startup, WindowAction,
    drawing::{self, Glass},
    i18n::Label,
    motion::Motion,
};
use layout::Layout;
use view::Assets;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    General,
    Appearance,
}

impl Section {
    const ALL: [Self; 2] = [Self::General, Self::Appearance];

    fn index(self) -> f32 {
        match self {
            Self::General => 0.0,
            Self::Appearance => 1.0,
        }
    }

    fn label(self) -> Label {
        match self {
            Self::General => Label::General,
            Self::Appearance => Label::Appearance,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Language,
    Startup,
}

impl Menu {
    const LANGUAGES: [Language; 2] = [Language::Chinese, Language::English];

    fn len(self) -> usize {
        match self {
            Self::Language => Self::LANGUAGES.len(),
            Self::Startup => Startup::ALL.len(),
        }
    }

    fn selected(self, prefs: Preferences) -> usize {
        match self {
            Self::Language => Self::LANGUAGES
                .iter()
                .position(|&lang| lang == prefs.language),
            Self::Startup => Startup::ALL.iter().position(|&page| page == prefs.startup),
        }
        .unwrap()
    }

    fn option(self, index: usize, language: Language) -> &'static str {
        match self {
            Self::Language => Self::LANGUAGES[index].name(),
            Self::Startup => language.text(Startup::ALL[index].label()),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Window(WindowAction),
    Tab(Section),
    Popup(Menu),
    Option(usize),
    Theme(Appearance),
    Accent(Accent),
    KeepSearch,
    Transparency,
}

pub struct SettingsUi {
    prefs: Preferences,
    section: Section,
    menu: Option<Menu>,
    layout: Layout,
    assets: Assets,
    sidebar: Glass,
    lights: TrafficLights,
    selection: Motion,
    keep_search: Motion,
    transparency: Motion,
    pointer: Option<Point>,
    hovered: Option<Control>,
    pressed: Option<Control>,
}

impl SettingsUi {
    pub const SIZE: (f32, f32) = (670.0, 384.0);
    pub const MIN_SIZE: (f32, f32) = (560.0, 364.0);

    pub fn new(prefs: Preferences) -> Result<Self, &'static str> {
        let layout = Layout::new(Self::SIZE.0, Self::SIZE.1);
        Ok(Self {
            prefs,
            section: Section::General,
            menu: None,
            layout,
            assets: Assets::new()?,
            sidebar: Glass::new(layout.sidebar, prefs.into()),
            lights: TrafficLights::new(),
            selection: Motion::default(),
            keep_search: Motion::at(u8::from(prefs.keep_search) as f32),
            transparency: Motion::at(u8::from(prefs.reduce_transparency) as f32),
            pointer: None,
            hovered: None,
            pressed: None,
        })
    }

    pub fn preferences(&self) -> Preferences {
        self.prefs
    }

    pub fn pointer_moved(&mut self, point: Option<(f32, f32)>, now: Instant) -> bool {
        self.pointer = point.map(Point::from);
        self.update_hover(now)
    }

    fn update_hover(&mut self, now: Instant) -> bool {
        let hovered = self.pointer.and_then(|point| {
            self.layout
                .hit_test(point, self.section, self.menu, self.prefs)
        });
        if self.hovered == hovered {
            return false;
        }
        self.hovered = hovered;
        self.lights.hover(
            matches!(hovered, Some(Control::Window(action)) if action != WindowAction::Drag),
            now,
        );
        true
    }

    pub fn cancel_press(&mut self, now: Instant) {
        self.pressed = None;
        self.menu = None;
        self.pointer_moved(None, now);
    }

    pub fn dismiss_menu(&mut self, now: Instant) -> bool {
        if self.menu.take().is_none() {
            return false;
        }
        self.pressed = None;
        self.update_hover(now);
        true
    }

    pub fn pointer_button(&mut self, down: bool, now: Instant) -> Option<WindowAction> {
        if down {
            if self.hovered.is_none() && self.dismiss_menu(now) {
                return None;
            }
            if self.hovered == Some(Control::Window(WindowAction::Drag)) {
                return Some(WindowAction::Drag);
            }
            self.pressed = self.hovered;
            return None;
        }
        let pressed = self.pressed.take()?;
        if self.hovered != Some(pressed) {
            return None;
        }
        let previous = self.prefs;
        match pressed {
            Control::Window(action) => return Some(action),
            Control::Tab(section) => {
                self.section = section;
                self.selection.to(section.index(), now, 0.20);
            }
            Control::Popup(menu) => self.menu = Some(menu),
            Control::Option(index) => match self.menu.take()? {
                Menu::Language => self.prefs.language = Menu::LANGUAGES[index],
                Menu::Startup => self.prefs.startup = Startup::ALL[index],
            },
            Control::Theme(theme) => self.prefs.appearance = theme,
            Control::Accent(accent) => self.prefs.accent = accent,
            Control::KeepSearch => {
                self.prefs.keep_search = !self.prefs.keep_search;
                self.keep_search
                    .to(u8::from(self.prefs.keep_search) as f32, now, 0.18);
            }
            Control::Transparency => {
                self.prefs.reduce_transparency = !self.prefs.reduce_transparency;
                self.transparency
                    .to(u8::from(self.prefs.reduce_transparency) as f32, now, 0.18);
            }
        }
        if previous.appearance != self.prefs.appearance
            || previous.reduce_transparency != self.prefs.reduce_transparency
        {
            self.sidebar = Glass::new(self.layout.sidebar, self.prefs.into());
        }
        self.update_hover(now);
        None
    }

    #[must_use]
    pub fn draw(&mut self, canvas: &Canvas, maximized: bool, now: Instant) -> bool {
        let mut moving = self.selection.advance(now);
        moving |= self.keep_search.advance(now);
        moving |= self.transparency.advance(now);
        let palette = self.prefs.into();
        drawing::window(canvas, maximized, palette, |scale| {
            let size = canvas.base_layer_size();
            let layout = Layout::new(size.width as f32 / scale, size.height as f32 / scale);
            if self.layout.sidebar != layout.sidebar {
                self.sidebar = Glass::new(layout.sidebar, palette);
            }
            self.layout = layout;
            self.update_hover(now);
            self.sidebar.draw(canvas);
            let pressed = match self.pressed {
                Some(Control::Window(action)) if self.pressed == self.hovered => Some(action),
                _ => None,
            };
            moving |= self.lights.draw(canvas, pressed, now);
            self.draw_view(canvas, palette);
        });
        moving
    }
}
