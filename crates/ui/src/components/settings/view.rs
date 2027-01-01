mod controls;

use ferraqua_icons::icons;
use skia_safe::{
    BlurStyle, Canvas, ClipOp, Font, FontMgr, MaskFilter, Paint, Point, Rect, font_style::Weight,
};

use super::{Control, Language, Menu, Section, SettingsUi};
use crate::{
    drawing::{Palette, Symbol, fill, localized_font, white},
    i18n::Label,
};
use controls::{panel, switch};

struct Fonts {
    title: Font,
    heading: Font,
    body: Font,
    note: Font,
}

impl Fonts {
    fn new(manager: &FontMgr, lang: Language) -> Result<Self, &'static str> {
        let font = |weight, size| localized_font(manager, lang, weight, size);
        Ok(Self {
            title: font(Weight::SEMI_BOLD, 20.0)?,
            heading: font(Weight::SEMI_BOLD, 13.5)?,
            body: font(Weight::NORMAL, 13.5)?,
            note: font(Weight::NORMAL, 12.0)?,
        })
    }
}

struct Text {
    en: Fonts,
    zh: Fonts,
}

impl Text {
    fn get(&self, language: Language) -> &Fonts {
        match language {
            Language::English => &self.en,
            Language::Chinese => &self.zh,
        }
    }
}

pub(super) struct Assets {
    text: Text,
    general: Symbol,
    appearance: Symbol,
    globe: Symbol,
    start: Symbol,
    search: Symbol,
    note: Symbol,
    arrows: Symbol,
    check: Symbol,
    shadow: Paint,
}

impl Assets {
    pub fn new() -> Result<Self, &'static str> {
        let manager = FontMgr::default();
        let mut shadow = fill(0x50000000);
        shadow.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, 7.0, true));
        Ok(Self {
            text: Text {
                en: Fonts::new(&manager, Language::English)?,
                zh: Fonts::new(&manager, Language::Chinese)?,
            },
            general: Symbol::new(icons::GEAR, 17.5),
            appearance: Symbol::new(icons::CIRCLE_LEFTHALF_FILL, 17.5),
            globe: Symbol::new(icons::GLOBE, 17.5),
            start: Symbol::new(icons::HOUSE_FILL, 17.0),
            search: Symbol::new(icons::SEARCH, 17.0),
            note: Symbol::new(icons::MUSIC_NOTE, 15.0),
            arrows: Symbol::new(icons::CHEVRON_UP_CHEVRON_DOWN, 13.5),
            check: Symbol::new(icons::CHECKMARK, 14.0),
            shadow,
        })
    }
}

fn text(canvas: &Canvas, font: &Font, value: &str, x: f32, center_y: f32, paint: &Paint) {
    let scale = canvas.local_to_device_as_3x3().scale_x();
    let snap = |v: f32| (v * scale).round() / scale;
    canvas.draw_str(
        value,
        (snap(x), snap(center_y + font.size() * 0.345)),
        font,
        paint,
    );
}

fn tile(canvas: &Canvas, icon: &mut Symbol, center: Point, color: u32) {
    let rect = Rect::from_xywh(center.x - 11.0, center.y - 11.0, 22.0, 22.0);
    canvas.draw_round_rect(rect, 5.5, 5.5, &fill(color));
    icon.draw(canvas, center, &white(1.0));
}

impl SettingsUi {
    pub(super) fn draw_view(&mut self, canvas: &Canvas, palette: Palette) {
        let lang = self.prefs.language;
        let fonts = self.assets.text.get(lang);
        let layout = self.layout;
        let selected = layout.tab(self.selection.value);
        canvas.draw_round_rect(selected, 9.0, 9.0, &fill(palette.accent));
        for section in Section::ALL {
            let row = layout.tab(section.index());
            if section != self.section && self.hovered == Some(Control::Tab(section)) {
                canvas.draw_round_rect(row, 9.0, 9.0, &palette.ink(0.055));
            }
            let (symbol, color) = match section {
                Section::General => (&mut self.assets.general, 0xff888991),
                Section::Appearance => (&mut self.assets.appearance, 0xff267ee9),
            };
            tile(
                canvas,
                symbol,
                Point::new(row.left + 19.0, row.center_y()),
                color,
            );
            let label = |ink: &Paint| {
                text(
                    canvas,
                    &fonts.body,
                    lang.text(section.label()),
                    row.left + 38.0,
                    row.center_y(),
                    ink,
                );
            };
            if self.selection.active() {
                for (clip, ink) in [
                    (ClipOp::Difference, palette.ink(0.9)),
                    (ClipOp::Intersect, white(1.0)),
                ] {
                    let save = canvas.save();
                    canvas.clip_rect(selected, clip, false);
                    label(&ink);
                    canvas.restore_to_count(save);
                }
            } else if section == self.section {
                label(&white(1.0));
            } else {
                label(&palette.ink(0.9));
            }
        }
        text(
            canvas,
            &fonts.title,
            lang.text(self.section.label()),
            layout.content.left,
            32.0,
            &palette.ink(0.97),
        );
        match self.section {
            Section::General => self.draw_general(canvas, palette),
            Section::Appearance => self.draw_appearance(canvas, palette),
        }
        if let Some(menu) = self.menu {
            self.draw_popup(canvas, palette, menu);
        }
    }

    fn draw_general(&mut self, canvas: &Canvas, palette: Palette) {
        let lang = self.prefs.language;
        let fonts = self.assets.text.get(lang);
        let layout = self.layout;
        panel(canvas, layout.group(66.0, 112.0), palette);
        let divider = layout
            .group(122.0, 1.0 / canvas.local_to_device_as_3x3().scale_x())
            .with_inset((15.0, 0.0));
        canvas.draw_rect(divider, &palette.ink(0.09));
        for menu in [Menu::Language, Menu::Startup] {
            let row = layout.row(menu);
            let y = row.center_y();
            let (icon, label, color) = match menu {
                Menu::Language => (&mut self.assets.globe, Label::Language, 0xff2886ed),
                Menu::Startup => (&mut self.assets.start, Label::OpenAtLaunch, 0xffef7d3f),
            };
            tile(canvas, icon, Point::new(row.left + 26.0, y), color);
            text(
                canvas,
                &fonts.body,
                lang.text(label),
                row.left + 47.0,
                y,
                &palette.ink(0.94),
            );
            let button = layout.popup_button(menu);
            let highlight = self.hovered == Some(Control::Popup(menu)) || self.menu == Some(menu);
            let color = match (palette.dark, highlight) {
                (true, true) => 0xff505052,
                (true, false) => 0xff3d3d40,
                (false, true) => 0xffe3e3e6,
                (false, false) => 0xfff1f1f3,
            };
            canvas.draw_round_rect(button, 7.0, 7.0, &fill(color));
            text(
                canvas,
                &fonts.body,
                menu.option(menu.selected(self.prefs), lang),
                button.left + 10.0,
                y,
                &palette.ink(0.97),
            );
            let arrow_box = Rect::from_xywh(button.right - 22.0, y - 9.0, 18.0, 18.0);
            canvas.draw_round_rect(arrow_box, 5.0, 5.0, &fill(palette.accent));
            self.assets
                .arrows
                .draw(canvas, arrow_box.center(), &white(1.0));
        }
        let search = layout.search();
        text(
            canvas,
            &fonts.heading,
            lang.text(Label::Search),
            search.left + 1.0,
            search.top - 19.0,
            &palette.ink(0.91),
        );
        panel(canvas, search, palette);
        tile(
            canvas,
            &mut self.assets.search,
            Point::new(search.left + 26.0, search.center_y()),
            0xff8c5de4,
        );
        text(
            canvas,
            &fonts.body,
            lang.text(Label::KeepSearch),
            search.left + 47.0,
            search.center_y() - 10.0,
            &palette.ink(0.96),
        );
        text(
            canvas,
            &fonts.note,
            lang.text(Label::KeepSearchHint),
            search.left + 47.0,
            search.center_y() + 11.0,
            &palette.ink(0.60),
        );
        switch(
            canvas,
            search,
            self.keep_search.value,
            palette,
            self.hovered == Some(Control::KeepSearch),
        );
    }
}
