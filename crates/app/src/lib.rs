mod preferences;
mod window;

use std::{error::Error, time::Instant};

use ui::{Preferences, WindowAction};
use window::AppWindow;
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
    let mut player = Player {
        preferences: preferences::load(),
        ..Player::default()
    };
    event_loop.run_app(&mut player)?;
    player.error.map_or(Ok(()), Err)
}

#[derive(Default)]
struct Player {
    window: Option<AppWindow>,
    settings: Option<AppWindow>,
    preferences: Preferences,
    modifiers: ModifiersState,
    error: Option<Box<dyn Error>>,
}

impl Player {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if self.window.is_none() {
            self.window = Some(AppWindow::new(event_loop, self.preferences, None)?);
        }
        for window in self.window.iter_mut().chain(&mut self.settings) {
            window.set_occluded(false);
        }
        Ok(())
    }

    fn open_settings(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if let Some(settings) = &self.settings {
            settings.native().set_minimized(false);
            settings.native().focus_window();
        } else {
            let parent = self.window.as_ref().map(AppWindow::native);
            let window = AppWindow::new(event_loop, self.preferences, parent)?;
            window.request_redraw();
            self.settings = Some(window);
        }
        Ok(())
    }

    fn change_preferences(&mut self, prefs: Preferences) -> Result<(), Box<dyn Error>> {
        self.preferences = prefs;
        for window in self.window.iter_mut().chain(&mut self.settings) {
            window.apply_preferences(prefs)?;
        }
        if let Err(error) = preferences::save(prefs) {
            eprintln!("Could not save settings: {error}");
        }
        Ok(())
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
        event_loop.set_control_flow(ControlFlow::Wait);
        for window in self.window.iter_mut().chain(&mut self.settings) {
            window.set_occluded(true);
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            let now = Instant::now();
            for window in self.window.iter_mut().chain(&mut self.settings) {
                if window.next_frame.is_some_and(|deadline| deadline <= now) {
                    window.next_frame = None;
                    window.request_redraw();
                }
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let next = self
            .window
            .iter()
            .chain(&self.settings)
            .filter_map(|window| window.next_frame)
            .min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self
            .window
            .iter_mut()
            .chain(&mut self.settings)
            .find(|window| window.native().id() == id)
        else {
            return;
        };
        let mut action = None;
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                action = Some(WindowAction::Close)
            }
            WindowEvent::Occluded(hidden) => window.set_occluded(hidden),
            WindowEvent::Resized(size) if size.width == 0 || size.height == 0 => {
                window.suspend();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window.request_redraw()
            }
            WindowEvent::CursorMoved { position, .. } => {
                if window.pointer_moved(Some(position)) {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if window.pointer_moved(None) {
                    window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                action = window.pointer_button(state == ElementState::Pressed);
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() => {
                action = window.keyboard(&event, self.modifiers);
            }
            WindowEvent::Ime(event) => {
                if window.ime(event) {
                    window.request_redraw();
                }
            }
            WindowEvent::Focused(false) => {
                self.modifiers = ModifiersState::empty();
                window.cancel_press();
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = window.draw() {
                    self.fail(event_loop, error);
                    return;
                }
            }
            _ => {}
        }
        let prefs = window.preferences();
        match action {
            Some(WindowAction::Close) if prefs.is_some() => self.settings = None,
            Some(WindowAction::Close) => event_loop.exit(),
            Some(WindowAction::Minimize) => window.native().set_minimized(true),
            Some(WindowAction::ToggleMaximize) => {
                window
                    .native()
                    .set_maximized(!window.native().is_maximized());
            }
            Some(WindowAction::Drag) => {
                let _ = window.native().drag_window();
            }
            Some(WindowAction::OpenSettings) => {
                if let Err(error) = self.open_settings(event_loop) {
                    eprintln!("Could not open settings: {error}");
                }
            }
            None => {}
        }
        if let Some(prefs) = prefs
            && prefs != self.preferences
            && let Err(error) = self.change_preferences(prefs)
        {
            self.fail(event_loop, error);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.settings.take();
        self.window.take();
    }
}
