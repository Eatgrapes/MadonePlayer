use std::time::Instant;

use ferraqua_icons::{IconData, icons};
use skia_safe::{Canvas, Point, Rect};

use super::{Y, capsule};
use crate::{
    Page, Target,
    drawing::{Palette, Symbol},
    motion::Motion,
};

struct Arrow {
    pages: Vec<Page>,
    icon: Symbol,
    emphasis: Motion,
}

impl Arrow {
    fn new(icon: IconData) -> Self {
        Self {
            pages: Vec::new(),
            icon: Symbol::new(icon, 14.5),
            emphasis: Motion::default(),
        }
    }

    fn hover(&mut self, hovered: bool, now: Instant) {
        let strength = if self.pages.is_empty() {
            0.0
        } else if hovered {
            1.0
        } else {
            0.65
        };
        self.emphasis.to(strength, now, 0.14);
    }

    fn draw(&mut self, canvas: &Canvas, x: f32, palette: Palette, now: Instant) -> bool {
        let moving = self.emphasis.advance(now);
        let center = Point::new(x, Y);
        let strength = self.emphasis.value;
        if strength > 0.65 {
            canvas.draw_circle(center, 11.5, &palette.ink((strength - 0.65) * 0.24));
        }
        self.icon
            .draw(canvas, center, &palette.ink(0.24 + 0.72 * strength));
        moving
    }
}

pub(crate) struct Navigation {
    back: Arrow,
    forward: Arrow,
}

impl Navigation {
    pub fn new() -> Self {
        Self {
            back: Arrow::new(icons::CHEVRON_LEFT),
            forward: Arrow::new(icons::CHEVRON_RIGHT),
        }
    }

    pub fn follow(&mut self, target: Target, current: Page, now: Instant) -> Option<Page> {
        let next = match target {
            Target::Link(page) if page != current => {
                self.forward.pages.clear();
                self.back.pages.push(current);
                page
            }
            Target::Back => {
                let page = self.back.pages.pop()?;
                self.forward.pages.push(current);
                page
            }
            Target::Forward => {
                let page = self.forward.pages.pop()?;
                self.back.pages.push(current);
                page
            }
            _ => return None,
        };
        self.hover(Some(target), now);
        Some(next)
    }

    pub fn hover(&mut self, target: Option<Target>, now: Instant) {
        self.back.hover(target == Some(Target::Back), now);
        self.forward.hover(target == Some(Target::Forward), now);
    }

    pub fn animating(&self) -> bool {
        self.back.emphasis.active() || self.forward.emphasis.active()
    }

    pub fn draw(&mut self, canvas: &Canvas, bounds: Rect, palette: Palette, now: Instant) -> bool {
        capsule(canvas, bounds, 0.0, 1.0, palette);
        let x = bounds.center_x();
        let pixel = 1.0 / canvas.local_to_device_as_3x3().scale_x();
        let divider = Rect::from_xywh((x / pixel).floor() * pixel, Y - 6.0, pixel, 12.0);
        canvas.draw_rect(divider, &palette.ink(0.11));
        let back = self.back.draw(canvas, x - 15.0, palette, now);
        let forward = self.forward.draw(canvas, x + 15.0, palette, now);
        back || forward
    }
}
