mod config;

use std::{ffi::CStr, num::NonZeroU32};

use glutin::{
    api::egl::{
        config::Config, context::PossiblyCurrentContext, display::Display, surface::Surface,
    },
    context::{ContextApi, ContextAttributesBuilder},
    display::GetGlDisplay,
    error::ErrorKind,
    prelude::*,
    surface::{SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle};
use skia_safe::{
    Canvas, ColorType, IRect, Surface as SkiaSurface,
    canvas::AutoCanvasRestore,
    gpu::{self, DirectContext, SurfaceOrigin, gl},
};

use crate::{Error, FrameStatus};
pub use config::x11_visual;

pub(crate) struct Backend {
    state: Option<State>,
    config: Config,
    window: RawWindowHandle,
    name: String,
}

impl Backend {
    pub fn new(owner: &(impl HasDisplayHandle + HasWindowHandle)) -> Result<Self, Error> {
        let window = owner.window_handle()?.as_raw();
        let config = config::choose(owner, Some(window))?;
        let state = State::new(&config, window, (NonZeroU32::MIN, NonZeroU32::MIN))?;
        let name = renderer_name(&config.display());
        Ok(Self {
            state: Some(state),
            config,
            window,
            name,
        })
    }

    pub fn adapter_name(&self) -> &str {
        &self.name
    }

    pub fn suspend(&mut self) {
        self.state = None;
    }

    pub fn render(
        &mut self,
        size: (u32, u32),
        _damage: Option<IRect>,
        draw: impl FnOnce(&Canvas),
    ) -> Result<FrameStatus, Error> {
        let size = (
            NonZeroU32::new(size.0).unwrap(),
            NonZeroU32::new(size.1).unwrap(),
        );
        if self.state.is_none() {
            self.state = Some(State::new(&self.config, self.window, size)?);
        }
        let state = self.state.as_mut().unwrap();
        match state.present(&self.config, size, draw) {
            Err(Error::Egl(e))
                if matches!(
                    e.error_kind(),
                    ErrorKind::ContextLost | ErrorKind::BadSurface
                ) =>
            {
                self.suspend();
                Ok(FrameStatus::Retry)
            }
            Err(Error::Flush(_)) if state.skia.is_device_lost() => {
                self.suspend();
                Ok(FrameStatus::Retry)
            }
            result => result.map(|()| FrameStatus::Presented),
        }
    }
}

struct State {
    target: Option<SkiaSurface>,
    skia: DirectContext,
    context: PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
}

impl State {
    fn new(
        config: &Config,
        window: RawWindowHandle,
        size: (NonZeroU32, NonZeroU32),
    ) -> Result<Self, Error> {
        let display = config.display();
        let context_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(Some(window));
        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(window, size.0, size.1);
        // SAFETY: Renderer keeps the native window alive until both EGL objects are gone.
        let (context, surface) = unsafe {
            (
                display.create_context(config, &context_attrs)?,
                display.create_window_surface(config, &attrs)?,
            )
        };
        let context = context.make_current(&surface)?;
        surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN))?;
        let interface = gl::Interface::new_load_with_cstr(|name| display.get_proc_address(name))
            .ok_or(Error::Unavailable("could not load OpenGL ES functions"))?;
        let skia = gpu::direct_contexts::make_gl(interface, None)
            .ok_or(Error::Unavailable("could not initialize Skia GLES"))?;
        Ok(Self {
            target: None,
            skia,
            context,
            surface,
        })
    }

    fn bind(&self) -> Result<(), glutin::error::Error> {
        if !self.context.is_current() {
            self.context.make_current(&self.surface)?;
        }
        Ok(())
    }

    fn present(
        &mut self,
        config: &Config,
        size: (NonZeroU32, NonZeroU32),
        draw: impl FnOnce(&Canvas),
    ) -> Result<(), Error> {
        self.bind()?;
        let dimensions = (size.0.get() as i32, size.1.get() as i32);
        if self
            .target
            .as_ref()
            .is_none_or(|s| (s.width(), s.height()) != dimensions)
        {
            self.target = None;
            self.surface.resize(&self.context, size.0, size.1);
            let buffer = gpu::backend_render_targets::make_gl(
                dimensions,
                config.num_samples() as usize,
                config.stencil_size() as usize,
                gl::FramebufferInfo {
                    fboid: 0,
                    format: gl::Format::RGBA8.into(),
                    ..Default::default()
                },
            );
            self.target = Some(
                gpu::surfaces::wrap_backend_render_target(
                    &mut self.skia,
                    &buffer,
                    SurfaceOrigin::BottomLeft,
                    ColorType::RGBA8888,
                    None,
                    None,
                )
                .ok_or(Error::Unavailable("could not wrap the EGL framebuffer"))?,
            );
        }
        let target = self.target.as_mut().unwrap();
        {
            let canvas = target.canvas();
            let _restore = AutoCanvasRestore::guard(canvas, true);
            draw(canvas);
        }
        self.skia.flush_and_submit_surface(target, None)?;
        self.surface.swap_buffers(&self.context)?;
        Ok(())
    }
}

impl Drop for State {
    fn drop(&mut self) {
        // Another window's context may be current on this event thread.
        if self.bind().is_ok() {
            self.target = None;
            self.skia.release_resources_and_abandon();
            let _ = self.context.make_not_current_in_place();
        } else {
            self.skia.abandon();
        }
    }
}

fn renderer_name(display: &Display) -> String {
    let address = display.get_proc_address(c"glGetString");
    if !address.is_null() {
        // SAFETY: glGetString is a GLES core entry point. Its GL_RENDERER string
        // is owned by the current context and copied before the context changes.
        unsafe {
            let get_string: unsafe extern "system" fn(u32) -> *const std::ffi::c_char =
                std::mem::transmute(address);
            let name = get_string(0x1f01);
            if !name.is_null() {
                return CStr::from_ptr(name).to_string_lossy().into_owned();
            }
        }
    }
    display.version_string()
}
