use skia_safe::{Contains, Point, Rect};

use super::{Control, Menu, Section};
use crate::{Accent, Appearance, Preferences, WindowAction, components::toolbar::TrafficLights};

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub sidebar: Rect,
    pub content: Rect,
}

impl Layout {
    pub fn new(width: f32, height: f32) -> Self {
        let sidebar = Rect::from_xywh(8.0, 8.0, (width * 0.265).clamp(158.0, 202.0), height - 16.0);
        let center = (sidebar.right + width) * 0.5;
        let half = ((width - sidebar.right) * 0.5 - 24.0).min(300.0);
        Self {
            sidebar,
            content: Rect::new(center - half, 0.0, center + half, height),
        }
    }

    pub fn tab(self, index: f32) -> Rect {
        Rect::from_xywh(
            self.sidebar.left + 8.0,
            58.0 + 39.0 * index,
            self.sidebar.width() - 16.0,
            36.0,
        )
    }

    pub fn group(self, y: f32, height: f32) -> Rect {
        Rect::from_xywh(self.content.left, y, self.content.width(), height)
    }

    pub fn row(self, menu: Menu) -> Rect {
        self.group(
            match menu {
                Menu::Language => 66.0,
                Menu::Startup => 122.0,
            },
            56.0,
        )
    }

    pub fn popup_button(self, menu: Menu) -> Rect {
        let row = self.row(menu);
        Rect::from_xywh(row.right - 168.0, row.center_y() - 13.0, 153.0, 26.0)
    }

    pub fn popup(self, menu: Menu, prefs: Preferences) -> Rect {
        let button = self.popup_button(menu);
        let height = menu.len() as f32 * 29.0 + 10.0;
        let top = button.center_y() - 19.5 - menu.selected(prefs) as f32 * 29.0;
        Rect::from_xywh(button.right - 177.0, top.max(8.0), 177.0, height)
    }

    pub fn option(popup: Rect, index: usize) -> Rect {
        Rect::from_xywh(
            popup.left + 5.0,
            popup.top + 5.0 + index as f32 * 29.0,
            popup.width() - 10.0,
            29.0,
        )
    }

    pub fn search(self) -> Rect {
        self.group(228.0, 74.0)
    }

    pub fn preview(self, mode: Appearance) -> Rect {
        let x = self.content.center_x()
            + if mode == Appearance::Light {
                -78.0
            } else {
                78.0
            };
        Rect::from_xywh(x - 62.0, 77.0, 124.0, 76.0)
    }

    pub fn swatch(self, index: usize) -> Point {
        let from_right = (Accent::ALL.len() - index - 1) as f32;
        Point::new(self.content.right - 27.0 - 31.0 * from_right, 224.0)
    }

    pub fn transparency(self) -> Rect {
        self.group(272.0, 68.0)
    }

    pub fn hit_test(
        self,
        point: Point,
        section: Section,
        menu: Option<Menu>,
        prefs: Preferences,
    ) -> Option<Control> {
        if let Some(menu) = menu {
            let popup = self.popup(menu, prefs);
            return (0..menu.len())
                .find(|&index| Self::option(popup, index).contains(point))
                .map(Control::Option);
        }
        if let Some(action) = TrafficLights::hit_test(point) {
            return Some(Control::Window(action));
        }
        if point.y < 52.0 {
            return Some(Control::Window(WindowAction::Drag));
        }
        for tab in Section::ALL {
            if self.tab(tab.index()).contains(point) {
                return Some(Control::Tab(tab));
            }
        }
        match section {
            Section::General => {
                for menu in [Menu::Language, Menu::Startup] {
                    if self.row(menu).contains(point) {
                        return Some(Control::Popup(menu));
                    }
                }
                self.search().contains(point).then_some(Control::KeepSearch)
            }
            Section::Appearance => {
                for theme in [Appearance::Light, Appearance::Dark] {
                    let mut preview = self.preview(theme).with_outset((6.0, 6.0));
                    preview.bottom += 24.0;
                    if preview.contains(point) {
                        return Some(Control::Theme(theme));
                    }
                }
                for (i, accent) in Accent::ALL.into_iter().enumerate() {
                    let center = self.swatch(i);
                    if (point.x - center.x).hypot(point.y - center.y) <= 15.0 {
                        return Some(Control::Accent(accent));
                    }
                }
                self.transparency()
                    .contains(point)
                    .then_some(Control::Transparency)
            }
        }
    }
}
