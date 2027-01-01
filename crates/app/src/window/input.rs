use std::time::Instant;

use ui::{SearchInput, WindowAction};
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Ime, KeyEvent},
    keyboard::{Key, ModifiersState, NamedKey},
    window::CursorIcon,
};

use super::{AppWindow, View};

impl AppWindow {
    pub(crate) fn keyboard(
        &mut self,
        event: &KeyEvent,
        modifiers: ModifiersState,
    ) -> Option<WindowAction> {
        let ui = match &mut self.view {
            View::Player(ui) => ui,
            View::Settings(ui) => {
                if event.logical_key == Key::Named(NamedKey::Escape) {
                    if !ui.dismiss_menu(Instant::now()) {
                        return Some(WindowAction::Close);
                    }
                    self.request_redraw();
                }
                return None;
            }
        };
        let input = match event.logical_key.as_ref() {
            Key::Named(NamedKey::Backspace) => SearchInput::Backspace,
            Key::Named(NamedKey::Delete) => SearchInput::Delete,
            Key::Named(NamedKey::ArrowLeft) => SearchInput::Left,
            Key::Named(NamedKey::ArrowRight) => SearchInput::Right,
            Key::Named(NamedKey::Home) => SearchInput::Home,
            Key::Named(NamedKey::End) => SearchInput::End,
            Key::Named(NamedKey::Escape) => SearchInput::Escape,
            Key::Named(NamedKey::Enter) => SearchInput::Enter,
            Key::Character("a" | "A") if modifiers.control_key() => SearchInput::SelectAll,
            _ if modifiers.control_key() || modifiers.super_key() => return None,
            _ => SearchInput::Text(event.text.as_deref()?),
        };
        if ui.search_input(input, Instant::now()) {
            self.request_redraw();
        }
        None
    }

    pub(crate) fn ime(&mut self, event: Ime) -> bool {
        let View::Player(ui) = &mut self.view else {
            return false;
        };
        let input = match &event {
            Ime::Commit(text) => SearchInput::Text(text),
            Ime::Preedit(text, cursor) => {
                SearchInput::Preedit(text, cursor.map(|(start, _)| start))
            }
            Ime::Disabled => SearchInput::Preedit("", None),
            Ime::Enabled => return false,
        };
        ui.search_input(input, Instant::now())
    }

    pub(super) fn sync_input(&mut self) {
        let (over_text, caret) = match &self.view {
            View::Player(ui) => (ui.over_text(), ui.search_caret()),
            View::Settings(_) => (false, None),
        };
        let cursor = match self.resize_edge {
            Some(edge) => CursorIcon::from(edge),
            None if over_text => CursorIcon::Text,
            None => CursorIcon::Default,
        };
        if self.cursor != cursor {
            self.native().set_cursor(cursor);
            self.cursor = cursor;
        }
        if self.ime_position != caret {
            if self.ime_position.is_some() != caret.is_some() {
                self.native().set_ime_allowed(caret.is_some());
            }
            if let Some((x, y)) = caret {
                self.native()
                    .set_ime_cursor_area(LogicalPosition::new(x, y), LogicalSize::new(1.0, 16.0));
            }
            self.ime_position = caret;
        }
    }
}
