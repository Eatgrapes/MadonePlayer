mod window;

use std::{
    error::Error,
    time::{Duration, Instant},
};

use renderer::FrameStatus;
use window::PlayerWindow;
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::ModifiersState,
    window::WindowId,
};

/// Run the native player window and event loop on the main thread.
pub fn run() -> Result<(), Box<dyn Error>> {
    let event_loop = EventLoop::new()?;
    let mut player = Player::default();
    event_loop.run_app(&mut player)?;
    player.error.map_or(Ok(()), Err)
}

#[derive(Default)]
struct Player {
    window: Option<PlayerWindow>,
    modifiers: ModifiersState,
    occluded: bool,
    error: Option<Box<dyn Error>>,
}

impl Player {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if self.window.is_none() {
            self.window = Some(PlayerWindow::new(event_loop)?);
        }
        self.occluded = false;
        self.request_redraw();
        Ok(())
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window
            && !self.occluded
        {
            window.native().request_redraw();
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
        if let Some(window) = &mut self.window {
            window.suspend();
        }
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            event_loop.set_control_flow(ControlFlow::Wait);
            self.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.as_mut() else {
            return;
        };
        if window.native().id() != id {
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
                window.suspend();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.request_redraw()
            }
            WindowEvent::CursorMoved { position, .. } => {
                if window.pointer_moved(Some(position)) {
                    self.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if window.pointer_moved(None) {
                    self.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                window.pointer_button(state == ElementState::Pressed, event_loop);
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() => {
                if window.keyboard(&event, self.modifiers) {
                    self.request_redraw();
                }
            }
            WindowEvent::Ime(event) => {
                if window.ime(event) {
                    self.request_redraw();
                }
            }
            WindowEvent::Focused(false) => {
                self.modifiers = ModifiersState::empty();
                window.cancel_press();
                self.request_redraw();
            }
            WindowEvent::RedrawRequested if !self.occluded => {
                event_loop.set_control_flow(ControlFlow::Wait);
                match window.draw() {
                    Ok(FrameStatus::Presented) => {
                        if let Some(deadline) = window.next_redraw() {
                            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                        }
                    }
                    Ok(FrameStatus::Suspended) => {}
                    Ok(FrameStatus::Retry) => event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + Duration::from_millis(8),
                    )),
                    Err(error) => self.fail(event_loop, error),
                }
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.window.take();
    }
}
