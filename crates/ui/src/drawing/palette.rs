use skia_safe::Paint;

use super::fill;
use crate::{Appearance, Preferences};

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub dark: bool,
    pub accent: u32,
    pub solid: bool,
}

impl From<Preferences> for Palette {
    fn from(prefs: Preferences) -> Self {
        Self {
            dark: prefs.appearance == Appearance::Dark,
            accent: prefs.accent.color(),
            solid: prefs.reduce_transparency,
        }
    }
}

impl Palette {
    pub fn color(self, light: u32, dark: u32) -> u32 {
        if self.dark { dark } else { light }
    }

    pub fn ink(self, opacity: f32) -> Paint {
        let mut paint = fill(self.color(0xff151517, 0xffffffff));
        paint.set_alpha_f(opacity);
        paint
    }

    pub fn tint(self, opacity: f32) -> Paint {
        let mut paint = fill(self.accent);
        paint.set_alpha_f(opacity);
        paint
    }
}
