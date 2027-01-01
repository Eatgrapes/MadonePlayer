use skia_safe::{Canvas, Point, Rect};

use super::{Control, Label, Menu, Palette, SettingsUi, fill, text, white};
use crate::{Accent, Appearance, components::settings::layout::Layout};

pub(super) fn panel(canvas: &Canvas, rect: Rect, palette: Palette) {
    canvas.draw_round_rect(
        rect,
        12.0,
        12.0,
        &fill(palette.color(0xffffffff, 0xff252527)),
    );
    let mut border = palette.ink(0.085);
    border
        .set_stroke(true)
        .set_stroke_width(1.0 / canvas.local_to_device_as_3x3().scale_x());
    canvas.draw_round_rect(rect, 12.0, 12.0, &border);
}

pub(super) fn switch(canvas: &Canvas, row: Rect, progress: f32, palette: Palette, hovered: bool) {
    let bounds = Rect::from_xywh(row.right - 50.0, row.center_y() - 10.5, 35.0, 21.0);
    canvas.draw_round_rect(bounds, 10.5, 10.5, &palette.ink(0.23));
    canvas.draw_round_rect(bounds, 10.5, 10.5, &palette.tint(progress));
    if hovered {
        canvas.draw_round_rect(bounds, 10.5, 10.5, &white(0.12));
    }
    let x = bounds.left + 10.5 + progress * 14.0;
    canvas.draw_circle((x, bounds.center_y() + 0.8), 9.0, &fill(0x27000000));
    canvas.draw_circle((x, bounds.center_y()), 8.8, &white(1.0));
}

impl SettingsUi {
    pub(super) fn draw_popup(&mut self, canvas: &Canvas, palette: Palette, menu: Menu) {
        let bounds = self.layout.popup(menu, self.prefs);
        canvas.draw_round_rect(
            bounds.with_offset((0.0, 4.0)),
            12.0,
            12.0,
            &self.assets.shadow,
        );
        panel(canvas, bounds, palette);
        for i in 0..menu.len() {
            let row = Layout::option(bounds, i);
            let hovered = self.hovered == Some(Control::Option(i));
            let ink = if hovered {
                canvas.draw_round_rect(row, 7.0, 7.0, &fill(palette.accent));
                white(1.0)
            } else {
                palette.ink(0.96)
            };
            if menu.selected(self.prefs) == i {
                self.assets
                    .check
                    .draw(canvas, Point::new(row.left + 13.0, row.center_y()), &ink);
            }
            let lang = match menu {
                Menu::Language => Menu::LANGUAGES[i],
                Menu::Startup => self.prefs.language,
            };
            text(
                canvas,
                &self.assets.text.get(lang).body,
                menu.option(i, lang),
                row.left + 26.0,
                row.center_y(),
                &ink,
            );
        }
    }

    pub(super) fn draw_appearance(&mut self, canvas: &Canvas, palette: Palette) {
        let layout = self.layout;
        let lang = self.prefs.language;
        panel(canvas, layout.group(62.0, 189.0), palette);
        for mode in [Appearance::Light, Appearance::Dark] {
            self.draw_preview(canvas, mode, palette);
        }
        let divider = layout
            .group(197.0, 1.0 / canvas.local_to_device_as_3x3().scale_x())
            .with_inset((15.0, 0.0));
        canvas.draw_rect(divider, &palette.ink(0.09));
        let fonts = self.assets.text.get(lang);
        let x = layout.content.left + 16.0;
        text(
            canvas,
            &fonts.body,
            lang.text(Label::AccentColor),
            x,
            224.0,
            &palette.ink(0.95),
        );
        for (i, accent) in Accent::ALL.into_iter().enumerate() {
            let center = layout.swatch(i);
            let radius = if self.hovered == Some(Control::Accent(accent)) {
                11.8
            } else {
                10.5
            };
            canvas.draw_circle(center, radius, &fill(accent.color()));
            if self.prefs.accent == accent {
                self.assets.check.draw(canvas, center, &white(1.0));
            }
        }
        let row = layout.transparency();
        panel(canvas, row, palette);
        text(
            canvas,
            &fonts.body,
            lang.text(Label::ReduceTransparency),
            x,
            row.center_y() - 10.0,
            &palette.ink(0.96),
        );
        text(
            canvas,
            &fonts.note,
            lang.text(Label::ReduceTransparencyHint),
            x,
            row.center_y() + 10.0,
            &palette.ink(0.60),
        );
        switch(
            canvas,
            row,
            self.transparency.value,
            palette,
            self.hovered == Some(Control::Transparency),
        );
    }

    fn draw_preview(&mut self, canvas: &Canvas, mode: Appearance, palette: Palette) {
        let bounds = self.layout.preview(mode);
        let dark = mode == Appearance::Dark;
        let preview = Palette { dark, ..palette };
        let bg = preview.color(0xffc2d6ec, 0xff394365);
        canvas.draw_round_rect(bounds, 8.0, 8.0, &fill(bg));
        let frame = bounds.with_inset((10.0, 9.0));
        canvas.draw_round_rect(frame.with_offset((0.0, 1.0)), 6.0, 6.0, &fill(0x24000000));
        canvas.draw_round_rect(
            frame,
            6.0,
            6.0,
            &fill(preview.color(0xfffefefe, 0xff1d1d21)),
        );
        let sidebar = Rect::from_xywh(
            frame.left + 3.0,
            frame.top + 3.0,
            32.0,
            frame.height() - 6.0,
        );
        canvas.draw_round_rect(sidebar, 4.0, 4.0, &preview.ink(0.075));
        for (i, color) in [0xffff6059, 0xffffbd44, 0xff28c840].into_iter().enumerate() {
            canvas.draw_circle(
                (sidebar.left + 5.0 + 4.7 * i as f32, sidebar.top + 5.0),
                1.45,
                &fill(color),
            );
        }
        let rect = |x, y, w, h| Rect::from_xywh(frame.left + x, frame.top + y, w, h);
        canvas.draw_round_rect(rect(6.0, 15.0, 26.0, 7.0), 3.0, 3.0, &preview.tint(0.75));
        for i in 0..3 {
            canvas.draw_round_rect(
                rect(9.0, 27.0 + 7.0 * i as f32, 17.0, 2.5),
                1.2,
                1.2,
                &preview.ink(0.19),
            );
        }
        let artwork = rect(42.0, 10.0, 22.0, 22.0);
        canvas.draw_round_rect(artwork, 4.0, 4.0, &fill(preview.accent));
        self.assets.note.draw(canvas, artwork.center(), &white(1.0));
        for (x, y, width) in [
            (69.0, 15.0, 24.0),
            (69.0, 22.0, 16.0),
            (42.0, 38.0, 50.0),
            (42.0, 45.0, 39.0),
        ] {
            canvas.draw_round_rect(rect(x, y, width, 3.0), 1.5, 1.5, &preview.ink(0.25));
        }
        if self.prefs.appearance == mode || self.hovered == Some(Control::Theme(mode)) {
            let selected = self.prefs.appearance == mode;
            let mut ring = if selected {
                fill(palette.accent)
            } else {
                palette.ink(0.26)
            };
            ring.set_stroke(true)
                .set_stroke_width(if selected { 2.8 } else { 1.5 });
            canvas.draw_round_rect(bounds.with_outset((3.0, 3.0)), 10.5, 10.5, &ring);
        }
        let lang = self.prefs.language;
        let font = &self.assets.text.get(lang).body;
        let label = lang.text(if dark { Label::Dark } else { Label::Light });
        let x = bounds.center_x() - font.measure_str(label, None).0 * 0.5;
        text(
            canvas,
            font,
            label,
            x,
            bounds.bottom + 22.0,
            &palette.ink(0.9),
        );
    }
}
