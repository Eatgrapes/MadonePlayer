mod row;
mod view;

use std::time::Instant;

use skia_safe::{Canvas, Contains, FontMgr, Point, Rect, font_style::Weight};

use crate::{
    Preferences,
    drawing::{Glass, Palette, localized_font},
};
use row::Row;
pub use view::Page;
use view::{Element, SIDEBAR};

pub(crate) const INSET: f32 = 8.0;
pub(crate) const WIDTH: f32 = 196.0;
const TOP: f32 = 56.0;
const LEFT: f32 = INSET + 7.0;
const ICON_X: f32 = LEFT + 21.0;

pub(crate) struct Sidebar {
    rows: Box<[Row]>,
    glass: Glass,
    pub selected: Page,
}

impl Sidebar {
    pub fn new(
        manager: &FontMgr,
        height: f32,
        selected: Page,
        prefs: Preferences,
    ) -> Result<Self, &'static str> {
        let regular = localized_font(manager, prefs.language, Weight::NORMAL, 14.0)?;
        let heading = localized_font(manager, prefs.language, Weight::SEMI_BOLD, 12.0)?;
        let rows = SIDEBAR
            .iter()
            .map(|element| Row::new(element, &regular, &heading, selected, prefs.language))
            .collect();
        let mut sidebar = Self {
            rows,
            glass: Glass::new(Self::bounds(height), prefs.into()),
            selected,
        };
        sidebar.layout(height);
        Ok(sidebar)
    }

    fn bounds(height: f32) -> Rect {
        Rect::from_xywh(INSET, INSET, WIDTH, height - 2.0 * INSET)
    }

    pub fn resize(&mut self, height: f32, palette: Palette) {
        self.glass = Glass::new(Self::bounds(height), palette);
        self.layout(height);
    }

    fn layout(&mut self, height: f32) {
        let mut y = TOP;
        let width = WIDTH - 14.0;
        let sections = SIDEBAR
            .iter()
            .filter(|e| matches!(e, Element::Section(_)))
            .count();
        let links = SIDEBAR.len() - sections - 1;
        let available = height - TOP - 64.0 - sections as f32 * 34.0;
        let row_height = (available / links as f32).clamp(28.0, 36.0);
        for (row, element) in self.rows.iter_mut().zip(SIDEBAR) {
            row.bounds = match element {
                Element::Section(_) => {
                    y += 34.0;
                    Rect::from_xywh(LEFT, y - 22.0, width, 22.0)
                }
                Element::Link(..) => {
                    let bounds = Rect::from_xywh(LEFT, y, width, row_height);
                    y += row_height;
                    bounds
                }
                Element::Footer(..) => Rect::from_xywh(ICON_X - 18.0, height - 54.0, 36.0, 36.0),
            };
        }
    }

    fn opacity(open: f32) -> f32 {
        let t = ((open - 0.35) / 0.65).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn hit_test(&self, point: Point, open: f32) -> Option<Page> {
        if Self::opacity(open) == 0.0 {
            return None;
        }
        self.rows
            .iter()
            .find(|row| row.bounds.contains(point))?
            .page
    }

    pub fn hover(&mut self, page: Option<Page>, now: Instant) {
        for row in &mut self.rows {
            row.highlight(self.selected, page, now);
        }
    }

    pub fn select(&mut self, page: Page, hovered: Option<Page>, now: Instant) {
        self.selected = page;
        self.hover(hovered, now);
    }

    pub fn animating(&self) -> bool {
        self.rows.iter().any(Row::animating)
    }

    pub fn draw(&mut self, canvas: &Canvas, open: f32, palette: Palette, now: Instant) -> bool {
        let mut moving = false;
        self.glass.draw(canvas);
        let opacity = Self::opacity(open);
        for row in &mut self.rows {
            moving |= row.advance(now);
            if opacity > 0.0 {
                row.draw(canvas, opacity, palette);
            }
        }
        moving
    }
}
