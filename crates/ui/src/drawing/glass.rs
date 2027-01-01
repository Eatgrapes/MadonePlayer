use skia_safe::{
    BlurStyle, Canvas, ClipOp, Color, Color4f, MaskFilter, Paint, RRect, Rect, TileMode,
    gradient::{Colors, Gradient, Interpolation, shaders},
};

use super::{Palette, fill};

fn gradient(bounds: Rect, colors: [u32; 3]) -> Paint {
    let colors = colors.map(|color| Color4f::from(Color::new(color)));
    let stops = Colors::new_evenly_spaced(&colors, TileMode::Clamp, None);
    let gradient = Gradient::new(stops, Interpolation::default());
    let mut paint = fill(0xffffffff);
    paint.set_dither(true);
    paint.set_shader(shaders::linear_gradient(
        ((bounds.left, bounds.top), (bounds.right, bounds.bottom)),
        &gradient,
        None,
    ));
    paint
}

pub(crate) struct Glass {
    shape: RRect,
    shadow: Paint,
    material: Paint,
    rim: Paint,
}

impl Glass {
    const SHADOW_SIGMA: f32 = 9.0;
    pub const OUTSET: f32 = 3.0 * Self::SHADOW_SIGMA + 2.0;

    pub fn new(bounds: Rect, palette: Palette) -> Self {
        let mut shadow = fill(palette.color(0x24000000, 0x79000000));
        shadow.set_mask_filter(MaskFilter::blur(
            BlurStyle::Normal,
            Self::SHADOW_SIGMA,
            true,
        ));
        let material = if palette.solid {
            fill(palette.color(0xffededf0, 0xff29292b))
        } else {
            let colors = if palette.dark {
                [0x0dffffff, 0x08ffffff, 0x05ffffff]
            } else {
                [0x0a494960, 0x12494960, 0x0e494960]
            };
            let mut material = gradient(bounds, colors);
            material.set_mask_filter(MaskFilter::blur(BlurStyle::Inner, 5.0, true));
            material
        };
        let mut rim = if palette.dark {
            gradient(bounds, [0x30ffffff, 0x10ffffff, 0x25ffffff])
        } else {
            gradient(bounds, [0xc0ffffff, 0x60ffffff, 0x12000000])
        };
        rim.set_stroke(true).set_stroke_width(0.9);
        Self {
            shape: RRect::new_rect_xy(bounds, 18.0, 18.0),
            shadow,
            material,
            rim,
        }
    }

    pub fn draw(&self, canvas: &Canvas) {
        let save = canvas.save();
        canvas.clip_rrect(self.shape, ClipOp::Difference, true);
        canvas.translate((0.0, 3.0));
        canvas.draw_rrect(self.shape, &self.shadow);
        canvas.restore_to_count(save);

        canvas.draw_rrect(self.shape, &self.material);
        canvas.draw_rrect(self.shape, &self.rim);
    }
}
