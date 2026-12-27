use skia_safe::{Canvas, Color, RRect, Rect};

use super::fill;

pub const WINDOW_RADIUS: f32 = 24.0;
const BACKGROUND: u32 = 0xff181818;
const BORDER: u32 = 0xff4d4d4d;

pub(crate) fn window(canvas: &Canvas, maximized: bool, content: impl FnOnce(f32)) {
    let scale = canvas.local_to_device_as_3x3().scale_x();
    if maximized {
        canvas.clear(Color::new(BACKGROUND));
        content(scale);
        return;
    }
    let size = canvas.base_layer_size();
    let bounds = Rect::from_wh(size.width as f32, size.height as f32);
    let radius = (WINDOW_RADIUS * scale).round();
    let shape = RRect::new_rect_xy(bounds, radius, radius);
    let save = canvas.save();
    canvas.reset_matrix();
    canvas.clear(Color::TRANSPARENT);
    canvas.draw_rrect(shape, &fill(BORDER));
    canvas.clip_rrect(shape.with_inset((1.0, 1.0)), None, true);
    canvas.draw_paint(&fill(BACKGROUND));
    canvas.scale((scale, scale));
    content(scale);
    canvas.restore_to_count(save);
}
