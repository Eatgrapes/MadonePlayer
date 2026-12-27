use std::time::Instant;

use skia_safe::{Canvas, Path, Point, paint::Cap};

use super::Y;
use crate::{
    Target, WindowAction,
    drawing::{Symbol, fill},
    motion::Motion,
};

const LIGHTS: [(f32, u32, WindowAction); 3] = [
    (28.0, 0xffff6059, WindowAction::Close),
    (50.0, 0xffffbd44, WindowAction::Minimize),
    (72.0, 0xff28c840, WindowAction::ToggleMaximize),
];

pub(super) struct TrafficLights {
    zoom: Symbol,
    hover: Motion,
}

impl TrafficLights {
    pub fn new() -> Self {
        Self {
            zoom: Symbol::from_path(
                Path::from_svg("M-3.4 -3.4h5L-3.4 1.6Z M3.4 3.4h-5L3.4 -1.6Z")
                    .expect("valid zoom symbol"),
            ),
            hover: Motion::default(),
        }
    }

    pub fn hit_test(point: Point) -> Option<WindowAction> {
        if (point.y - Y).abs() <= 11.0 {
            for (x, _, action) in LIGHTS {
                if (point.x - x).abs() <= 11.0 {
                    return Some(action);
                }
            }
        }
        None
    }

    pub fn hover(&mut self, active: bool, now: Instant) {
        self.hover.to(if active { 1.0 } else { 0.0 }, now, 0.092);
    }

    pub fn animating(&self) -> bool {
        self.hover.active()
    }

    pub fn draw(&mut self, canvas: &Canvas, pressed: Option<Target>, now: Instant) -> bool {
        let moving = self.hover.advance(now);
        for (x, color, action) in LIGHTS {
            canvas.draw_circle((x, Y), 6.85, &fill(color));
            if pressed == Some(Target::Window(action)) {
                canvas.draw_circle((x, Y), 6.85, &fill(0x37000000));
            }
        }
        if self.hover.value > 0.0 {
            let mut stroke = fill(0xff501412);
            stroke
                .set_alpha_f(0.84 * self.hover.value)
                .set_stroke(true)
                .set_stroke_width(1.45)
                .set_stroke_cap(Cap::Round);
            let x = LIGHTS[0].0;
            canvas.draw_line((x - 2.55, Y - 2.55), (x + 2.55, Y + 2.55), &stroke);
            canvas.draw_line((x + 2.55, Y - 2.55), (x - 2.55, Y + 2.55), &stroke);
            let x = LIGHTS[1].0;
            stroke
                .set_color(0xff704200)
                .set_alpha_f(0.87 * self.hover.value);
            canvas.draw_line((x - 3.3, Y), (x + 3.3, Y), &stroke);
            let mut zoom = fill(0xff005515);
            zoom.set_alpha_f(0.90 * self.hover.value);
            self.zoom.draw(canvas, Point::new(LIGHTS[2].0, Y), &zoom);
        }
        moving
    }
}
