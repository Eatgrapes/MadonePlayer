use skia_safe::{Canvas, Color, Surface, canvas::AutoCanvasRestore, gpu::graphite::*};

use crate::{Error, images::ImageProvider};

#[cfg(target_os = "windows")]
static ICU: std::sync::Once = std::sync::Once::new();

pub(crate) struct Graphics {
    pub recorder: Recorder,
    pub context: Context,
}

impl Graphics {
    pub fn new(mut context: Context) -> Result<Self, Error> {
        #[cfg(target_os = "windows")]
        ICU.call_once(skia_safe::icu::init);

        let mut options = RecorderOptions::default();
        options.set_image_provider(ImageProvider::default());
        let recorder = context
            .make_recorder(Some(&options))
            .ok_or(Error::Graphite("create a recorder"))?;
        Ok(Self { recorder, context })
    }

    pub fn record(
        &mut self,
        surface: &mut Surface,
        draw: impl FnOnce(&Canvas),
    ) -> Result<Recording, Error> {
        {
            let canvas = surface.canvas();
            let _restore = AutoCanvasRestore::guard(canvas, true);
            canvas.clear(Color::BLACK);
            draw(canvas);
        }
        self.recorder
            .snap()
            .ok_or(Error::Graphite("record the frame"))
    }

    pub fn submit(&mut self, info: &InsertRecordingInfo<'_>) -> Result<(), Error> {
        let status = self.context.insert_recording(info);
        if status != InsertStatus::Success {
            return Err(Error::Recording(status));
        }
        if !self.context.submit(None) {
            return Err(Error::Graphite("submit the frame"));
        }
        Ok(())
    }
}
