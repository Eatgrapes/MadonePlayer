mod line;

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use ferraqua_icons::icons;
use skia_safe::{Canvas, Contains, FontMgr, Point, Rect, TextBlob, font_style::Weight};
use unicode_segmentation::UnicodeSegmentation;

use super::{Y, capsule};
use crate::{
    Language, Target,
    drawing::{Palette, Symbol, font, localized_font},
    i18n::Label,
    motion::Motion,
};
use line::Line;

const BLINK: Duration = Duration::from_millis(530);
const TEXT_INSET: f32 = 37.0;

pub enum SearchInput<'a> {
    Text(&'a str),
    Preedit(&'a str, Option<usize>),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    SelectAll,
    Escape,
    Enter,
}

pub(crate) struct Search {
    pub bounds: Rect,
    icon: Symbol,
    clear: Symbol,
    placeholder: Option<TextBlob>,
    line: Line,
    query: String,
    caret: usize,
    anchor: usize,
    preedit: String,
    ime_caret: Option<usize>,
    reveal: Motion,
    focus: Motion,
    hover: Motion,
    blink: Option<Instant>,
    caret_visible: bool,
}

impl Search {
    pub fn new(manager: FontMgr, language: Language) -> Result<Self, &'static str> {
        let mut font = font(&manager, Weight::NORMAL, 13.0)?;
        font.set_linear_metrics(true);
        Ok(Self {
            bounds: Rect::default(),
            icon: Symbol::new(icons::SEARCH, 17.0),
            clear: Symbol::new(icons::XMARK_CIRCLE_FILL, 16.0),
            placeholder: Self::placeholder(&manager, language)?,
            line: Line::new(manager, font),
            query: String::new(),
            caret: 0,
            anchor: 0,
            preedit: String::new(),
            ime_caret: None,
            reveal: Motion::default(),
            focus: Motion::default(),
            hover: Motion::default(),
            blink: None,
            caret_visible: false,
        })
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    fn placeholder(
        manager: &FontMgr,
        language: Language,
    ) -> Result<Option<TextBlob>, &'static str> {
        let font = localized_font(manager, language, Weight::NORMAL, 13.0)?;
        Ok(TextBlob::from_str(language.text(Label::Search), &font))
    }

    pub fn set_language(
        &mut self,
        manager: &FontMgr,
        language: Language,
    ) -> Result<(), &'static str> {
        self.placeholder = Self::placeholder(manager, language)?;
        Ok(())
    }

    pub fn set_active(&mut self, active: bool, now: Instant) {
        if active {
            self.reveal.to(1.0, now, 0.26);
            self.focus.to(1.0, now, 0.16);
            self.reset_blink(now);
        } else {
            self.reveal.to(0.0, now, 0.18);
            self.blur(now);
        }
    }

    pub fn layout(&mut self, bounds: Rect, now: Instant) -> bool {
        let changed = self.bounds != bounds || self.reveal.active();
        self.bounds = bounds;
        self.reveal.advance(now);
        changed
    }

    // Keep the full frame for damage tracking, including the last frame of a dismissal.
    fn field(&self) -> Rect {
        let inset = self.bounds.width() * 0.10 * (1.0 - self.reveal.value);
        self.bounds.with_inset((inset, 0.0))
    }

    pub fn focused(&self) -> bool {
        self.focus.target > 0.0
    }

    pub fn needs_redraw(&self) -> bool {
        self.reveal.active() || self.focused() || self.focus.active() || self.hover.active()
    }

    pub fn next_redraw(&self) -> Option<Instant> {
        self.blink
    }

    fn show_clear(&self) -> bool {
        self.focused() && !self.query.is_empty() && self.preedit.is_empty()
    }

    pub fn hit_test(&self, point: Point) -> Option<Target> {
        let field = self.field();
        if self.reveal.target == 0.0 || self.reveal.value == 0.0 || !field.contains(point) {
            None
        } else if self.show_clear() && point.x >= field.right - 30.0 {
            Some(Target::ClearSearch)
        } else {
            Some(Target::Search)
        }
    }

    pub fn hover(&mut self, target: Option<Target>, now: Instant) {
        let over = matches!(target, Some(Target::Search | Target::ClearSearch));
        self.hover.to(if over { 1.0 } else { 0.0 }, now, 0.13);
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn reset_blink(&mut self, now: Instant) {
        let composing = !self.preedit.is_empty();
        self.caret_visible = self.focused()
            && if composing {
                self.ime_caret.is_some()
            } else {
                self.caret == self.anchor
            };
        self.blink = (self.caret_visible && !composing).then_some(now + BLINK);
    }

    pub fn blur(&mut self, now: Instant) {
        self.focus.to(0.0, now, 0.16);
        self.blink = None;
        self.caret_visible = false;
        self.anchor = self.caret;
        if !self.preedit.is_empty() {
            self.preedit.clear();
            self.line.set(&self.query);
        }
    }

    pub fn point(&mut self, x: f32, extend: bool, now: Instant) {
        if !self.preedit.is_empty() {
            return;
        }
        self.caret = self.line.nearest(x - self.origin());
        if !extend {
            self.anchor = self.caret;
        }
        self.focus.to(1.0, now, 0.16);
        self.reset_blink(now);
    }

    fn replace(&mut self, range: Range<usize>, text: &str) {
        self.caret = range.start + text.len();
        self.anchor = self.caret;
        self.query.replace_range(range, text);
        self.preedit.clear();
        self.line.set(&self.query);
    }

    pub fn clear(&mut self, now: Instant) {
        self.replace(0..self.query.len(), "");
        self.reset_blink(now);
    }

    pub fn input(&mut self, input: SearchInput<'_>, now: Instant) -> bool {
        use SearchInput::*;
        if !self.focused() {
            return false;
        }
        let selection = self.selection();
        let previous = || {
            self.query[..self.caret]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        let next = || {
            self.caret
                + self.query[self.caret..]
                    .graphemes(true)
                    .next()
                    .map_or(0, str::len)
        };
        match input {
            Preedit(text, caret) => {
                self.preedit.clear();
                self.preedit.push_str(text);
                self.ime_caret = caret;
                if text.is_empty() {
                    self.line.set(&self.query);
                } else {
                    let mut display = self.query.clone();
                    display.replace_range(selection, text);
                    self.line.set(&display);
                }
            }
            Text(text) if !text.is_empty() && !text.contains(char::is_control) => {
                self.replace(selection, text);
            }
            _ if !self.preedit.is_empty() => return false,
            Backspace | Delete if !selection.is_empty() => self.replace(selection, ""),
            Backspace => self.replace(previous()..self.caret, ""),
            Delete => self.replace(self.caret..next(), ""),
            SelectAll => {
                self.anchor = 0;
                self.caret = self.query.len();
            }
            Left | Right | Home | End => {
                self.caret = match input {
                    Home => 0,
                    End => self.query.len(),
                    Left if selection.is_empty() => previous(),
                    Left => selection.start,
                    _ if selection.is_empty() => next(),
                    _ => selection.end,
                };
                self.anchor = self.caret;
            }
            Escape if !self.query.is_empty() => self.clear(now),
            Escape | Enter => {
                self.blur(now);
                return true;
            }
            Text(_) => return false,
        }
        self.reset_blink(now);
        true
    }

    fn text_bounds(&self) -> Rect {
        let field = self.field();
        let right = if self.show_clear() { 31.0 } else { 14.0 };
        Rect::new(
            field.left + TEXT_INSET,
            Y - 11.0,
            field.right - right,
            Y + 11.0,
        )
    }

    fn caret_offset(&self) -> f32 {
        let byte = if self.preedit.is_empty() {
            self.caret
        } else {
            self.selection().start + self.ime_caret.unwrap_or(self.preedit.len())
        };
        self.line.x(byte)
    }

    fn origin(&self) -> f32 {
        let bounds = self.text_bounds();
        if self.focused() {
            bounds.left.min(bounds.right - self.caret_offset() - 2.0)
        } else {
            bounds.left
        }
    }

    pub fn caret_position(&self) -> Option<(f32, f32)> {
        self.focused()
            .then(|| (self.origin() + self.caret_offset(), Y - 8.0))
    }

    pub fn draw(&mut self, canvas: &Canvas, palette: Palette, now: Instant) -> bool {
        let mut moving = self.reveal.active();
        moving |= self.focus.advance(now);
        moving |= self.hover.advance(now);
        if self.blink.is_some_and(|deadline| now >= deadline) {
            self.caret_visible = !self.caret_visible;
            self.blink = Some(now + BLINK);
        }
        if self.reveal.value == 0.0 || self.bounds.is_empty() {
            return moving;
        }
        let field = self.field();
        let ink = |alpha| palette.ink(alpha * self.reveal.value);
        let emphasis = self.focus.value.max(self.hover.value * 0.32);
        capsule(canvas, field, emphasis, self.reveal.value, palette);
        self.icon.draw(
            canvas,
            Point::new(field.left + 20.0, Y),
            &ink(0.86 + 0.14 * emphasis),
        );
        if self.show_clear() {
            self.clear
                .draw(canvas, Point::new(field.right - 18.0, Y), &ink(0.58));
        }
        let scale = canvas.local_to_device_as_3x3().scale_x();
        let snap = |v: f32| (v * scale).round() / scale;
        let origin = snap(self.origin());
        let baseline = snap(Y + 4.5);
        let save = canvas.save();
        canvas.clip_rect(self.text_bounds(), None, false);
        let range = self.selection();
        let start = origin + self.line.x(range.start);
        if !self.preedit.is_empty() {
            let end = origin + self.line.x(range.start + self.preedit.len());
            canvas.draw_rect(
                Rect::new(start, Y + 7.0, end, Y + 7.0 + 1.0 / scale),
                &ink(0.8),
            );
        } else if !range.is_empty() {
            let end = origin + self.line.x(range.end);
            canvas.draw_rect(
                Rect::new(start, Y - 9.0, end, Y + 9.0),
                &palette.tint(0.36 * self.reveal.value),
            );
        }
        if let Some(text) = &self.line.blob {
            canvas.draw_text_blob(text, (origin, baseline), &ink(0.93));
        } else if let Some(text) = &self.placeholder {
            canvas.draw_text_blob(text, (origin, baseline), &ink(0.51));
        }
        if self.caret_visible {
            let x = snap(origin + self.caret_offset());
            canvas.draw_rect(
                Rect::from_xywh(x, Y - 8.0, 1.5, 16.0),
                &palette.tint(self.reveal.value),
            );
        }
        canvas.restore_to_count(save);
        moving
    }
}
