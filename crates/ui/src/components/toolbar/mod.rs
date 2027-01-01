mod navigation;
mod search;
mod traffic_lights;

use std::time::Instant;

use ferraqua_icons::icons;
use skia_safe::{Canvas, ClipOp, Contains, FontMgr, Point, RRect, Rect};

use super::sidebar::{INSET, WIDTH};
use crate::{
    Language, Target, WINDOW_RADIUS, WindowAction,
    drawing::{Palette, Symbol, fill},
    motion::Motion,
};
use navigation::Navigation;
use search::Search;
pub use search::SearchInput;
pub(crate) use traffic_lights::TrafficLights;

const Y: f32 = 30.0;
const HEADER_HEIGHT: f32 = 52.0;
const NAV_WIDTH: f32 = 60.0;
const SEARCH_WIDTH: f32 = 260.0;

fn capsule(canvas: &Canvas, bounds: Rect, emphasis: f32, opacity: f32, palette: Palette) {
    let radius = bounds.height() * 0.5;
    let pixel = 1.0 / canvas.local_to_device_as_3x3().scale_x();
    let shape = RRect::new_rect_xy(bounds, radius, radius);
    let save = canvas.save();
    canvas.clip_rrect(shape, ClipOp::Difference, true);
    canvas.draw_round_rect(
        bounds.with_offset((0.0, 2.0)),
        radius,
        radius,
        fill(0xff000000).set_alpha_f(if palette.dark { 0.33 } else { 0.09 } * opacity),
    );
    canvas.restore_to_count(save);
    canvas.draw_rrect(
        shape,
        fill(palette.color(0xffffffff, 0xff222222)).set_alpha_f(opacity),
    );
    let mut rim = palette.ink((0.14 + 0.27 * emphasis) * opacity);
    rim.set_stroke(true).set_stroke_width(pixel);
    let inset = pixel * 0.5;
    canvas.draw_round_rect(
        bounds.with_inset((inset, inset)),
        radius - inset,
        radius - inset,
        &rim,
    );
}

pub(crate) struct Toolbar {
    lights: TrafficLights,
    toggle: Symbol,
    toggle_hover: Motion,
    width: f32,
    pub navigation: Navigation,
    pub search: Search,
}

impl Toolbar {
    pub fn new(manager: FontMgr, language: Language) -> Result<Self, &'static str> {
        Ok(Self {
            lights: TrafficLights::new(),
            toggle: Symbol::new(icons::SIDEBAR_LEFT, 19.5),
            toggle_hover: Motion::default(),
            width: 0.0,
            navigation: Navigation::new(),
            search: Search::new(manager, language)?,
        })
    }

    fn toggle_x(open: f32) -> f32 {
        let collapsed = 108.0;
        collapsed + (INSET + WIDTH - 24.0 - collapsed) * open
    }

    fn navigation_bounds(open: f32) -> Rect {
        let left = 136.0 + (INSET + WIDTH + 14.0 - 136.0) * open;
        Rect::from_xywh(left, Y - 14.0, NAV_WIDTH, 28.0)
    }

    fn search_bounds(width: f32, open: f32) -> Rect {
        let left = ((width - SEARCH_WIDTH) * 0.5).max(Self::navigation_bounds(open).right + 14.0);
        let available = (width - left - 16.0).clamp(0.0, SEARCH_WIDTH);
        Rect::from_xywh(left, Y - 18.0, available, 36.0)
    }

    pub fn layout(&mut self, width: f32, open: f32, now: Instant) -> bool {
        self.width = width;
        self.search.layout(Self::search_bounds(width, open), now)
    }

    pub fn redraw_bounds(&self, sliding: bool) -> Rect {
        let mut bounds = Rect::new(
            18.0,
            0.0,
            Self::navigation_bounds(1.0).right + 4.0,
            HEADER_HEIGHT,
        );
        let expanded = Self::search_bounds(self.width, 1.0);
        if self.search.focused()
            && !sliding
            && !self.toggle_hover.active()
            && !self.lights.animating()
            && !self.navigation.animating()
        {
            bounds.left = self.search.bounds.left - 4.0;
        }
        // In compact windows the controls span the title bar. Keep the rounded
        // corners in the same clip as the full frame to preserve edge coverage.
        if expanded.right + 4.0 >= self.width - WINDOW_RADIUS {
            bounds.right = self.width;
        } else if self.search.needs_redraw()
            || (sliding && expanded != Self::search_bounds(self.width, 0.0))
        {
            bounds.right = if sliding {
                expanded.right
            } else {
                self.search.bounds.right
            } + 4.0;
        }
        bounds
    }

    pub fn hit_test(&self, point: Point, open: f32) -> Option<Target> {
        if let Some(action) = TrafficLights::hit_test(point) {
            return Some(Target::Window(action));
        }
        if (point.x - Self::toggle_x(open)).abs() <= 17.0 && (point.y - Y).abs() <= 17.0 {
            return Some(Target::Toggle);
        }
        let nav = Self::navigation_bounds(open);
        if nav.contains(point) {
            return Some(if point.x < nav.center_x() {
                Target::Back
            } else {
                Target::Forward
            });
        }
        if let Some(target) = self.search.hit_test(point) {
            return Some(target);
        }
        (point.y < HEADER_HEIGHT).then_some(Target::Window(WindowAction::Drag))
    }

    pub fn hover(&mut self, hovered: Option<Target>, now: Instant) {
        let controls =
            matches!(hovered, Some(Target::Window(action)) if action != WindowAction::Drag);
        self.lights.hover(controls, now);
        let toggle = hovered == Some(Target::Toggle);
        self.toggle_hover
            .to(if toggle { 1.0 } else { 0.0 }, now, 0.13);
        self.navigation.hover(hovered, now);
        self.search.hover(hovered, now);
    }

    pub fn draw(
        &mut self,
        canvas: &Canvas,
        open: f32,
        pressed: Option<Target>,
        palette: Palette,
        now: Instant,
    ) -> bool {
        let window_button = match pressed {
            Some(Target::Window(action)) => Some(action),
            _ => None,
        };
        let mut moving = self.lights.draw(canvas, window_button, now);
        moving |= self.toggle_hover.advance(now);
        let center = Point::new(Self::toggle_x(open), Y);
        let hover = self.toggle_hover.value;
        if hover > 0.0 {
            canvas.draw_circle(center, 16.0, &palette.ink(0.07 * hover));
        }
        self.toggle
            .draw(canvas, center, &palette.ink(0.74 + 0.24 * hover));
        moving |= self
            .navigation
            .draw(canvas, Self::navigation_bounds(open), palette, now);
        moving |= self.search.draw(canvas, palette, now);
        moving
    }
}
