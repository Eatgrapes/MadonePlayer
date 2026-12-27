use ferraqua_icons::IconData;
use skia_safe::{Canvas, Image, ImageInfo, Matrix, Paint, Path, Point, surfaces};

use super::white;

pub(crate) struct Symbol {
    path: Path,
    mask: Option<(f32, Image)>,
}

impl Symbol {
    pub fn new(icon: IconData, size: f32) -> Self {
        let scale = size / 56.0;
        let path = Path::from_svg(icon.path())
            .expect("valid Framework7 SVG path")
            .with_transform(&Matrix::scale_translate(
                (scale, scale),
                (-size * 0.5, -size * 0.5),
            ));
        Self::from_path(path)
    }

    pub fn from_path(path: Path) -> Self {
        Self { path, mask: None }
    }

    // Keeping paths off the swapchain avoids a full-window MSAA pass for tiny icons.
    fn rasterize(&self, scale: f32) -> Image {
        let b = self.path.bounds();
        let half = (b.left.abs().max(b.right).max(b.top.abs()).max(b.bottom) * scale).ceil();
        let size = 2 * half as i32;
        let mut mask = surfaces::raster(&ImageInfo::new_a8((size, size)), None, None)
            .expect("valid icon size");
        mask.canvas()
            .translate((half, half))
            .scale((scale, scale))
            .draw_path(&self.path, &white(1.0));
        mask.image_snapshot()
    }

    pub fn draw(&mut self, canvas: &Canvas, center: Point, paint: &Paint) {
        let matrix = canvas.local_to_device_as_3x3();
        let scale = matrix.scale_x();
        if self.mask.as_ref().is_none_or(|(dpi, _)| *dpi != scale) {
            self.mask = Some((scale, self.rasterize(scale)));
        }
        let (_, mask) = self.mask.as_ref().unwrap();
        let center = matrix.map_point(center);
        let half = mask.width() as f32 * 0.5;
        let origin = (center.x.round() - half, center.y.round() - half);
        let save = canvas.save();
        canvas.reset_matrix().draw_image(mask, origin, Some(paint));
        canvas.restore_to_count(save);
    }
}
