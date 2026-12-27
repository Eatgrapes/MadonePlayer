use skia_safe::{Font, FontMgr, FontStyle, TextBlob, TextBlobBuilder};
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct Line {
    manager: FontMgr,
    fonts: Vec<Font>,
    stops: Vec<(usize, f32)>,
    pub blob: Option<TextBlob>,
}

impl Line {
    pub fn new(manager: FontMgr, font: Font) -> Self {
        Self {
            manager,
            fonts: vec![font],
            stops: vec![(0, 0.0)],
            blob: None,
        }
    }

    fn font_index(&mut self, character: char) -> usize {
        let code = character as i32;
        if let Some(i) = self
            .fonts
            .iter()
            .position(|f| f.unichar_to_glyph(code) != 0)
        {
            return i;
        }
        let Some(face) = self.manager.match_family_style_character(
            self.fonts[0].typeface().family_name(),
            FontStyle::normal(),
            &[],
            code,
        ) else {
            return 0;
        };
        let mut font = self.fonts[0].clone();
        font.set_typeface(face);
        self.fonts.push(font);
        self.fonts.len() - 1
    }

    // Keep the click positions and the displayed glyphs on the same advances.
    pub fn set(&mut self, text: &str) {
        self.stops.truncate(1);
        let mut builder = TextBlobBuilder::new();
        let mut x = 0.0;
        for (byte, cluster) in text.grapheme_indices(true) {
            let index = self.font_index(cluster.chars().next().unwrap());
            let font = &self.fonts[index];
            let glyphs = builder.alloc_run(font, cluster.chars().count(), (x, 0.0), None);
            font.text_to_glyphs(cluster, glyphs);
            x += font.measure_str(cluster, None).0;
            self.stops.push((byte + cluster.len(), x));
        }
        self.blob = builder.make();
    }

    pub fn x(&self, byte: usize) -> f32 {
        self.stops[self.stops.partition_point(|&(b, _)| b <= byte) - 1].1
    }

    pub fn nearest(&self, x: f32) -> usize {
        self.stops
            .windows(2)
            .find(|pair| x < (pair[0].1 + pair[1].1) * 0.5)
            .map_or_else(|| self.stops.last().unwrap().0, |pair| pair[0].0)
    }
}
