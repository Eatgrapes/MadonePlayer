use skia_safe::{
    BlurStyle, Canvas, ClipOp, Color, Color4f, MaskFilter, Paint, RRect, Rect, TileMode,
    gradient::{Colors, Gradient, Interpolation, shaders},
};

use super::fill;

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

    pub fn new(bounds: Rect) -> Self {
        let mut shadow = fill(0x79000000);
        shadow.set_mask_filter(MaskFilter::blur(
            BlurStyle::Normal,
            Self::SHADOW_SIGMA,
            true,
        ));
        let mut material = gradient(bounds, [0x0dffffff, 0x08ffffff, 0x05ffffff]);
        material.set_mask_filter(MaskFilter::blur(BlurStyle::Inner, 5.0, true));
        let mut rim = gradient(bounds, [0x30ffffff, 0x10ffffff, 0x25ffffff]);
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
