mod traffic_lights;

use std::time::Instant;

use ferraqua_icons::icons;
use skia_safe::{Canvas, Point};

use super::sidebar::{INSET, WIDTH};
use crate::{
    Target, WindowAction,
    drawing::{Symbol, white},
    motion::Motion,
};
use traffic_lights::TrafficLights;

const Y: f32 = 30.0;

pub(crate) struct Toolbar {
    lights: TrafficLights,
    toggle: Symbol,
    toggle_hover: Motion,
}

impl Toolbar {
    pub fn new() -> Self {
        Self {
            lights: TrafficLights::new(),
            toggle: Symbol::new(icons::SIDEBAR_LEFT, 19.5),
            toggle_hover: Motion::default(),
        }
    }

    fn toggle_x(open: f32) -> f32 {
        let collapsed = 108.0;
        collapsed + (INSET + WIDTH - 24.0 - collapsed) * open
    }

    pub fn hit_test(point: Point, open: f32) -> Option<Target> {
        if let Some(action) = TrafficLights::hit_test(point) {
            return Some(Target::Window(action));
        }
        if (point.x - Self::toggle_x(open)).abs() <= 17.0 && (point.y - Y).abs() <= 17.0 {
            return Some(Target::Toggle);
        }
        (point.y < 52.0).then_some(Target::Window(WindowAction::Drag))
    }

    pub fn hover(&mut self, hovered: Option<Target>, now: Instant) {
        let controls =
            matches!(hovered, Some(Target::Window(action)) if action != WindowAction::Drag);
        self.lights.hover(controls, now);
        let toggle = hovered == Some(Target::Toggle);
        self.toggle_hover
            .to(if toggle { 1.0 } else { 0.0 }, now, 0.13);
    }

    pub fn draw(
        &mut self,
        canvas: &Canvas,
        open: f32,
        pressed: Option<Target>,
        now: Instant,
    ) -> bool {
        let mut moving = self.lights.draw(canvas, pressed, now);
        moving |= self.toggle_hover.advance(now);
        let center = Point::new(Self::toggle_x(open), Y);
        let hover = self.toggle_hover.value;
        if hover > 0.0 {
            canvas.draw_circle(center, 16.0, &white(0.07 * hover));
        }
        self.toggle
            .draw(canvas, center, &white(0.74 + 0.24 * hover));
        moving
    }
}
