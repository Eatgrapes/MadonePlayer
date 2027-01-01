mod glass;
mod palette;
mod symbol;
mod window;

use skia_safe::{
    Color, Font, FontHinting, FontMgr, FontStyle, Paint,
    font::Edging,
    font_style::{Slant, Weight, Width},
};

pub(crate) use glass::Glass;
pub(crate) use palette::Palette;
pub(crate) use symbol::Symbol;
pub use window::WINDOW_RADIUS;
pub(crate) use window::window;

pub(crate) fn fill(argb: u32) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(Color::new(argb));
    paint
}

pub(crate) fn white(opacity: f32) -> Paint {
    let mut paint = fill(0xffffffff);
    paint.set_alpha_f(opacity);
    paint
}

pub(crate) fn font(manager: &FontMgr, weight: Weight, size: f32) -> Result<Font, &'static str> {
    let style = FontStyle::new(weight, Width::NORMAL, Slant::Upright);
    #[cfg(windows)]
    let families = ["Segoe UI Variable Text", "Segoe UI"];
    #[cfg(target_os = "linux")]
    let families = ["Inter", "Noto Sans", "DejaVu Sans"];
    let face = families
        .iter()
        .find_map(|name| manager.match_family_style(name, style))
        .or_else(|| manager.legacy_make_typeface(None, style))
        .ok_or("No system UI font available")?;
    let mut font = Font::new(face, size);
    font.set_baseline_snap(true)
        .set_subpixel(true)
        .set_edging(Edging::AntiAlias)
        .set_hinting(FontHinting::Normal);
    Ok(font)
}

pub(crate) fn localized_font(
    manager: &FontMgr,
    language: crate::Language,
    weight: Weight,
    size: f32,
) -> Result<Font, &'static str> {
    let mut font = font(manager, weight, size)?;
    if language == crate::Language::Chinese && font.unichar_to_glyph('音' as i32) == 0 {
        let style = FontStyle::new(weight, Width::NORMAL, Slant::Upright);
        #[cfg(windows)]
        let families = ["Microsoft YaHei UI", "Microsoft YaHei"];
        #[cfg(target_os = "linux")]
        let families = ["Noto Sans CJK SC", "Source Han Sans SC"];
        if let Some(face) = families
            .iter()
            .find_map(|name| manager.match_family_style(name, style))
            .or_else(|| manager.match_family_style_character("", style, &["zh-Hans"], '音' as i32))
        {
            font.set_typeface(face);
        }
    }
    Ok(font)
}
