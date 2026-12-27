use std::time::Instant;

use ui::SearchInput;
use winit::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Ime, KeyEvent},
    keyboard::{Key, ModifiersState, NamedKey},
    window::CursorIcon,
};

use super::PlayerWindow;

impl PlayerWindow {
    pub(crate) fn keyboard(&mut self, event: &KeyEvent, modifiers: ModifiersState) -> bool {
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
            _ if modifiers.control_key() || modifiers.super_key() => return false,
            _ => match event.text.as_deref() {
                Some(text) => SearchInput::Text(text),
                None => return false,
            },
        };
        self.ui.search_input(input, Instant::now())
    }

    pub(crate) fn ime(&mut self, event: Ime) -> bool {
        let input = match &event {
            Ime::Commit(text) => SearchInput::Text(text),
            Ime::Preedit(text, cursor) => {
                SearchInput::Preedit(text, cursor.map(|(start, _)| start))
            }
            Ime::Disabled => SearchInput::Preedit("", None),
            Ime::Enabled => return false,
        };
        self.ui.search_input(input, Instant::now())
    }

    pub(super) fn sync_input(&mut self) {
        let cursor = match self.resize_edge {
            Some(edge) => CursorIcon::from(edge),
            None if self.ui.over_text() => CursorIcon::Text,
            None => CursorIcon::Default,
        };
        if self.cursor != cursor {
            self.native().set_cursor(cursor);
            self.cursor = cursor;
        }
        let caret = self.ui.search_caret();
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
