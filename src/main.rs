#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::{
    error::Error,
    rc::Rc,
    time::{Duration, Instant},
};

use renderer::{FrameStatus, Renderer};
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

fn main() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let mut player = Player::default();
    event_loop.run_app(&mut player)?;
    player.error.map_or(Ok(()), Err)
}

#[derive(Default)]
struct Player {
    renderer: Option<Renderer<Rc<Window>>>,
    occluded: bool,
    error: Option<Box<dyn Error>>,
}

impl Player {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if self.renderer.is_none() {
            let attributes = Window::default_attributes().with_title("Madone Player");
            let window = event_loop.create_window(attributes)?;
            self.renderer = Some(Renderer::new(Rc::new(window))?);
        }
        self.occluded = false;
        self.request_redraw();
        Ok(())
    }

    fn request_redraw(&self) {
        if let Some(renderer) = &self.renderer
            && !self.occluded
        {
            renderer.window().request_redraw();
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Box<dyn Error>) {
        self.error = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler for Player {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Err(error) = self.start(event_loop) {
            self.fail(event_loop, error);
        }
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.occluded = true;
        event_loop.set_control_flow(ControlFlow::Wait);
        if let Some(renderer) = &mut self.renderer {
            renderer.suspend();
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            event_loop.set_control_flow(ControlFlow::Wait);
            self.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        if renderer.window().id() != id {
            return;
        }
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::Occluded(true) => self.suspended(event_loop),
            WindowEvent::Occluded(false) => {
                self.occluded = false;
                self.request_redraw();
            }
            WindowEvent::Resized(size) if size.width == 0 || size.height == 0 => {
                event_loop.set_control_flow(ControlFlow::Wait);
                renderer.suspend();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.request_redraw()
            }
            WindowEvent::RedrawRequested if !self.occluded => {
                event_loop.set_control_flow(ControlFlow::Wait);
                let window = Rc::clone(renderer.window());
                // Wayland waits for a compositor callback after this notification. Issue it
                // only for an acquired frame, never on timeout or while minimized.
                match renderer.render(window.inner_size().into(), |_| window.pre_present_notify()) {
                    Ok(FrameStatus::Presented | FrameStatus::Suspended) => {}
                    Ok(FrameStatus::Retry) => event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + Duration::from_millis(8),
                    )),
                    Err(error) => self.fail(event_loop, error.into()),
                }
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.renderer.take();
    }
}
