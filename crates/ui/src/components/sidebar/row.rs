use std::time::Instant;

use skia_safe::{Canvas, Color4f, Font, Point, Rect, TextBlob};

use super::{ICON_X, LEFT, Page, view::Element};
use crate::{
    Language,
    drawing::{Palette, Symbol, white},
    motion::Motion,
};

const LABEL_X: f32 = LEFT + 39.0;

pub(super) struct Row {
    pub bounds: Rect,
    pub page: Option<Page>,
    highlight: Motion,
    icon: Option<Symbol>,
    text: Option<TextBlob>,
}

impl Row {
    pub fn new(
        element: &Element,
        regular: &Font,
        heading: &Font,
        selected: Page,
        language: Language,
    ) -> Self {
        let (page, text, icon) = match *element {
            Element::Section(title) => (
                None,
                TextBlob::from_str(language.text(title), heading),
                None,
            ),
            Element::Link(page, label, icon) => {
                let size = match page {
                    Page::FavoriteSongs => 10.5,
                    Page::Genres => 20.0,
                    Page::Search | Page::Songs => 17.5,
                    _ => 18.5,
                };
                (
                    Some(page),
                    TextBlob::from_str(language.text(label), regular),
                    Some(Symbol::new(icon, size)),
                )
            }
            Element::Footer(page, icon) => (Some(page), None, Some(Symbol::new(icon, 19.5))),
        };
        Self {
            bounds: Rect::default(),
            page,
            text,
            icon,
            highlight: Motion::at(if page == Some(selected) { 1.0 } else { 0.0 }),
        }
    }

    pub fn highlight(&mut self, selected: Page, hovered: Option<Page>, now: Instant) {
        let Some(page) = self.page else { return };
        let active = page == selected;
        let seconds = if active || self.highlight.target == 1.0 {
            0.21
        } else {
            0.13
        };
        let target = if active {
            1.0
        } else if Some(page) == hovered {
            0.48
        } else {
            0.0
        };
        self.highlight.to(target, now, seconds);
    }

    pub fn advance(&mut self, now: Instant) -> bool {
        self.highlight.advance(now)
    }

    pub fn animating(&self) -> bool {
        self.highlight.active()
    }

    pub fn draw(&mut self, canvas: &Canvas, opacity: f32, palette: Palette) {
        let ink = |alpha| palette.ink(alpha * opacity);
        let scale = canvas.local_to_device_as_3x3().scale_x();
        let snap = |v: f32| (v * scale).round() / scale;
        let y = snap(self.bounds.center_y());
        let Some(page) = self.page else {
            if let Some(text) = &self.text {
                canvas.draw_text_blob(text, (snap(LEFT + 10.0), snap(y + 4.0)), &ink(0.60));
            }
            return;
        };
        let emphasis = self.highlight.value;
        if emphasis > 0.0 {
            let inset = 1.0 - emphasis;
            let bounds = self.bounds.with_inset((3.0 * inset, inset));
            let radius = bounds.height() * 0.5;
            canvas.draw_round_rect(bounds, radius, radius, &ink(0.072 * emphasis));
        }
        if let Some(icon) = &mut self.icon {
            let center = Point::new(snap(ICON_X), y);
            if page == Page::FavoriteSongs {
                let tile = Rect::from_xywh(center.x - 8.0, y - 8.0, 16.0, 16.0);
                canvas.draw_round_rect(tile, 3.4, 3.4, &white(0.97 * opacity));
                icon.draw(canvas, center, &palette.tint(opacity));
            } else {
                let mut paint = ink(0.79 + 0.21 * emphasis);
                if emphasis > 0.48 {
                    let amount = (emphasis - 0.48) / 0.52;
                    let mut color = paint.color4f();
                    let accent = Color4f::from(palette.accent);
                    for i in 0..3 {
                        color[i] += (accent[i] - color[i]) * amount;
                    }
                    paint.set_color4f(color, None);
                }
                icon.draw(canvas, center, &paint);
            }
        }
        if let Some(text) = &self.text {
            canvas.draw_text_blob(
                text,
                (snap(LABEL_X), snap(y + 5.0)),
                &ink(0.84 + 0.16 * emphasis),
            );
        }
    }
}
