mod editing;
mod element;
mod handler;
mod history;
mod layout;
mod text;

use std::{ops::Range, path::PathBuf};

use crate::zoom::px;
use gpui::{
    App, Bounds, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, Image, KeyBinding,
    MouseButton, Pixels, Point, SharedString, Window, actions, div, prelude::*, rgb,
};

use crate::theme;
use editing::Motion;
use element::TextElement;
use history::{Change, History};
use layout::TextLayout;
pub use text::word_at;
use text::{MASK, masked_offset, unmasked_offset};

const CONTEXT: &str = "TextInput";
const PADDING: f32 = 8.0;
const COMPACT_PADDING: f32 = 3.0;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        Home,
        End,
        DocumentStart,
        DocumentEnd,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectHome,
        SelectEnd,
        SelectDocumentStart,
        SelectDocumentEnd,
        SelectAll,
        Paste,
        Cut,
        CutOrDelete,
        Copy,
        Undo,
        Redo,
        Submit,
        Newline
    ]
);

pub struct Submitted;

pub enum PastedFile {
    Image(Image),
    Path(PathBuf),
}

pub struct PastedFiles(pub Vec<PastedFile>);

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    masked: bool,
    multi_line: bool,
    compact: bool,
    accepts_files: bool,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<TextLayout>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_offset: Point<Pixels>,
    scroll_to_cursor: bool,
    vertical_goal: Option<Pixels>,
    is_selecting: bool,
    history: History,
    restored: bool,
}

pub fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, context),
        KeyBinding::new("delete", Delete, context),
        KeyBinding::new("shift-backspace", Backspace, context),
        KeyBinding::new("ctrl-backspace", DeleteWordLeft, context),
        KeyBinding::new("ctrl-shift-backspace", DeleteWordLeft, context),
        KeyBinding::new("ctrl-delete", DeleteWordRight, context),
        KeyBinding::new("ctrl-shift-delete", DeleteWordRight, context),
        KeyBinding::new("left", Left, context),
        KeyBinding::new("right", Right, context),
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("ctrl-left", WordLeft, context),
        KeyBinding::new("ctrl-right", WordRight, context),
        KeyBinding::new("home", Home, context),
        KeyBinding::new("end", End, context),
        KeyBinding::new("ctrl-home", DocumentStart, context),
        KeyBinding::new("ctrl-end", DocumentEnd, context),
        KeyBinding::new("shift-left", SelectLeft, context),
        KeyBinding::new("shift-right", SelectRight, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, context),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, context),
        KeyBinding::new("shift-home", SelectHome, context),
        KeyBinding::new("shift-end", SelectEnd, context),
        KeyBinding::new("ctrl-shift-home", SelectDocumentStart, context),
        KeyBinding::new("ctrl-shift-end", SelectDocumentEnd, context),
        KeyBinding::new("ctrl-a", SelectAll, context),
        KeyBinding::new("ctrl-x", Cut, context),
        KeyBinding::new("ctrl-c", Copy, context),
        KeyBinding::new("ctrl-z", Undo, context),
        KeyBinding::new("ctrl-shift-z", Redo, context),
        KeyBinding::new("ctrl-y", Redo, context),
        KeyBinding::new("enter", Submit, context),
        KeyBinding::new("shift-enter", Newline, context),
    ]);
    // A page only learns what is pasted when the browser handles the keys.
    if !cfg!(target_family = "wasm") {
        cx.bind_keys([KeyBinding::new("ctrl-v", Paste, context)]);
    }
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("shift-delete", Delete, context),
            KeyBinding::new("cmd-z", Undo, context),
            KeyBinding::new("cmd-shift-z", Redo, context),
        ]);
    } else {
        cx.bind_keys([KeyBinding::new("shift-delete", CutOrDelete, context)]);
    }
}

impl TextInput {
    pub fn height(&self) -> Pixels {
        let text = self
            .last_bounds
            .map_or(Pixels::ZERO, |bounds| bounds.size.height);
        text + self.padding_y() * 2.0
    }

    fn padding_y(&self) -> Pixels {
        px(if self.compact {
            COMPACT_PADDING
        } else {
            PADDING
        })
    }

    pub fn new(placeholder: impl Into<SharedString>, masked: bool, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            masked,
            multi_line: false,
            compact: false,
            accepts_files: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_offset: Point::default(),
            scroll_to_cursor: false,
            vertical_goal: None,
            is_selecting: false,
            history: History::default(),
            restored: false,
        }
    }

    pub fn multi_line(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            multi_line: true,
            accepts_files: true,
            ..Self::new(placeholder, false, cx)
        }
    }

    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn clear(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.content = SharedString::default();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.scroll_offset = Point::default();
        self.forget_history();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_selection(text, window, cx);
    }

    pub fn cursor(&self) -> usize {
        self.cursor_offset()
    }

    pub fn replace_range(
        &mut self,
        range: Range<usize>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked_range = None;
        self.record(Change::Single, text);
        self.selected_range = range;
        self.replace(None, text, window, cx);
    }

    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        self.selected_range = 0..self.content.len();
        self.replace_selection(text, window, cx);
        self.forget_history();
    }

    pub fn has_history(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn was_restored(&self) -> bool {
        self.restored
    }

    fn display_text(&self) -> SharedString {
        if self.masked {
            MASK.repeat(self.content.chars().count()).into()
        } else {
            self.content.clone()
        }
    }

    fn display_offset(&self, offset: usize) -> usize {
        if self.masked {
            masked_offset(&self.content, offset)
        } else {
            offset
        }
    }

    fn content_offset(&self, display_offset: usize) -> usize {
        if self.masked {
            unmasked_offset(&self.content, display_offset)
        } else {
            display_offset
        }
    }
}

impl EventEmitter<Submitted> for TextInput {}

impl EventEmitter<PastedFiles> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(Self::erasing::<Backspace>(Motion::Left, cx))
            .on_action(Self::erasing::<Delete>(Motion::Right, cx))
            .on_action(Self::erasing::<DeleteWordLeft>(Motion::WordLeft, cx))
            .on_action(Self::erasing::<DeleteWordRight>(Motion::WordRight, cx))
            .on_action(Self::moving::<Left>(Motion::Left, false, cx))
            .on_action(Self::moving::<Right>(Motion::Right, false, cx))
            .on_action(Self::moving::<Up>(Motion::Up, false, cx))
            .on_action(Self::moving::<Down>(Motion::Down, false, cx))
            .on_action(Self::moving::<WordLeft>(Motion::WordLeft, false, cx))
            .on_action(Self::moving::<WordRight>(Motion::WordRight, false, cx))
            .on_action(Self::moving::<Home>(Motion::RowStart, false, cx))
            .on_action(Self::moving::<End>(Motion::RowEnd, false, cx))
            .on_action(Self::moving::<DocumentStart>(Motion::Start, false, cx))
            .on_action(Self::moving::<DocumentEnd>(Motion::End, false, cx))
            .on_action(Self::moving::<SelectLeft>(Motion::Left, true, cx))
            .on_action(Self::moving::<SelectRight>(Motion::Right, true, cx))
            .on_action(Self::moving::<SelectUp>(Motion::Up, true, cx))
            .on_action(Self::moving::<SelectDown>(Motion::Down, true, cx))
            .on_action(Self::moving::<SelectWordLeft>(Motion::WordLeft, true, cx))
            .on_action(Self::moving::<SelectWordRight>(Motion::WordRight, true, cx))
            .on_action(Self::moving::<SelectHome>(Motion::RowStart, true, cx))
            .on_action(Self::moving::<SelectEnd>(Motion::RowEnd, true, cx))
            .on_action(Self::moving::<SelectDocumentStart>(Motion::Start, true, cx))
            .on_action(Self::moving::<SelectDocumentEnd>(Motion::End, true, cx))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::cut_or_delete))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::submit))
            .on_action(cx.listener(Self::newline))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll(cx.listener(Self::on_scroll))
            .w_full()
            .px(px(PADDING))
            .py(self.padding_y())
            .overflow_hidden()
            .bg(rgb(theme::FIELD))
            .rounded(px(theme::RADIUS))
            .text_color(rgb(theme::TEXT))
            .child(TextElement::new(cx.entity()))
    }
}
