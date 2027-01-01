use gpui::{
    Action, App, ClipboardEntry, ClipboardItem, Context, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollEvent, Window,
};

use super::{
    Copy, Cut, CutOrDelete, Newline, Paste, PastedFile, PastedFiles, Redo, SelectAll, Submit,
    Submitted, TextInput, Undo,
    history::Change,
    layout::TextLayout,
    text::{next_grapheme, next_word_end, previous_grapheme, previous_word_start},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    RowStart,
    RowEnd,
    Start,
    End,
}

impl TextInput {
    pub(super) fn moving<A: Action>(
        motion: Motion,
        select: bool,
        cx: &mut Context<Self>,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |input, _: &A, window, cx| input.move_cursor(motion, select, window, cx))
    }

    pub(super) fn erasing<A: Action>(
        motion: Motion,
        cx: &mut Context<Self>,
    ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
        cx.listener(move |input, _: &A, window, cx| input.erase(motion, window, cx))
    }

    fn move_cursor(
        &mut self,
        motion: Motion,
        select: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let collapse = !select && !self.selected_range.is_empty();
        let goal = match motion {
            Motion::Up | Motion::Down => self.vertical_goal.or_else(|| self.cursor_x()),
            _ => None,
        };
        let target = match motion {
            Motion::Left if collapse => self.selected_range.start,
            Motion::Right if collapse => self.selected_range.end,
            Motion::Up | Motion::Down => {
                let x = goal.unwrap_or_default();
                let down = motion == Motion::Down;
                let fallback = if down { self.content.len() } else { 0 };
                self.on_layout(fallback, |layout, offset| layout.vertical(offset, x, down))
            }
            _ => self.target(motion),
        };
        if select {
            self.select_to(target, window, cx);
        } else {
            self.move_to(target, window, cx);
        }
        self.vertical_goal = goal;
    }

    fn erase(&mut self, motion: Motion, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            self.replace_selection("", window, cx);
            return;
        }
        let cursor = self.cursor_offset();
        let target = self.target(motion);
        if target == cursor {
            return;
        }
        let change = match motion {
            Motion::Left | Motion::Right => Change::Erasing,
            _ => Change::Single,
        };
        self.record(change, "");
        self.selected_range = target.min(cursor)..target.max(cursor);
        self.replace(None, "", window, cx);
    }

    fn target(&self, motion: Motion) -> usize {
        let cursor = self.cursor_offset();
        let text: &str = &self.content;
        match motion {
            Motion::Left => previous_grapheme(text, cursor),
            Motion::Right => next_grapheme(text, cursor),
            Motion::WordLeft if !self.masked => previous_word_start(text, cursor),
            Motion::WordRight if !self.masked => next_word_end(text, cursor),
            Motion::RowStart => self.on_layout(0, |layout, offset| layout.row_start(offset)),
            Motion::RowEnd => self.on_layout(text.len(), |layout, offset| layout.row_end(offset)),
            Motion::Up | Motion::WordLeft | Motion::Start => 0,
            Motion::Down | Motion::WordRight | Motion::End => text.len(),
        }
    }

    fn on_layout(&self, fallback: usize, find: impl FnOnce(&TextLayout, usize) -> usize) -> usize {
        match self.last_layout.as_ref() {
            Some(layout) if !self.content.is_empty() => {
                self.content_offset(find(layout, self.display_offset(self.cursor_offset())))
            }
            _ => fallback,
        }
    }

    fn cursor_x(&self) -> Option<Pixels> {
        let layout = self.last_layout.as_ref()?;
        Some(layout.position(self.display_offset(self.cursor_offset())).x)
    }

    pub(super) fn select_all(
        &mut self,
        _: &SelectAll,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx);
    }

    pub(super) fn submit(&mut self, _: &Submit, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Submitted);
    }

    pub(super) fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multi_line {
            self.record(Change::Typing, "\n");
            self.replace(None, "\n", window, cx);
        }
    }

    pub(super) fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.is_none() {
            let step = self.history.undo(self.snapshot());
            self.restore(step, window, cx);
        }
    }

    pub(super) fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.marked_range.is_none() {
            let step = self.history.redo(self.snapshot());
            self.restore(step, window, cx);
        }
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            self.paste_item(item, window, cx);
        }
    }

    pub(super) fn paste_item(
        &mut self,
        item: ClipboardItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.accepts_files {
            let files: Vec<PastedFile> = item
                .entries()
                .iter()
                .flat_map(|entry| match entry {
                    ClipboardEntry::Image(image) => vec![PastedFile::Image(image.clone())],
                    ClipboardEntry::ExternalPaths(paths) => paths
                        .paths()
                        .iter()
                        .cloned()
                        .map(PastedFile::Path)
                        .collect(),
                    ClipboardEntry::String(text) => linked_files(text.text()),
                })
                .collect();
            if !files.is_empty() {
                cx.emit(PastedFiles(files));
                return;
            }
        }
        if let Some(text) = item.text() {
            self.replace_selection(&text, window, cx);
        }
    }

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        } else {
            cx.propagate();
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_selection("", window, cx);
        }
    }

    pub(super) fn cut_or_delete(
        &mut self,
        _: &CutOrDelete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.masked || self.selected_range.is_empty() {
            self.erase(Motion::Right, window, cx);
        } else {
            self.cut(&Cut, window, cx);
        }
    }

    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        let offset = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(offset, window, cx);
        } else {
            self.move_to(offset, window, cx);
        }
    }

    pub(super) fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    pub(super) fn on_scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.multi_line {
            self.scroll_offset.y -= event.delta.pixel_delta(window.line_height()).y;
            cx.notify();
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        self.cursor_moved(window, cx);
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        self.cursor_moved(window, cx);
    }

    fn cursor_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.history.end_group();
        self.scroll_to_cursor = true;
        self.vertical_goal = None;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    pub(super) fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(layout)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        if self.content.is_empty() {
            return 0;
        }
        self.content_offset(layout.offset_at(position - bounds.origin + self.scroll_offset))
    }
}

// A browser never says where a file is.
#[cfg(target_family = "wasm")]
fn linked_files(_: &str) -> Vec<PastedFile> {
    Vec::new()
}

#[cfg(not(target_family = "wasm"))]
fn linked_files(text: &str) -> Vec<PastedFile> {
    text.lines()
        .map(|line| {
            let (path, _) = gstreamer::glib::filename_from_uri(line.trim()).ok()?;
            kova_platform::fs::is_file(&path).then_some(PastedFile::Path(path))
        })
        .collect::<Option<_>>()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_made_of_links_to_files_pastes_as_files() {
        let directory = std::env::temp_dir().join(format!("kova paste {}", std::process::id()));
        kova_platform::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("a b.mp4");
        kova_platform::fs::write(&file, b"x").unwrap();
        let link = gstreamer::glib::filename_to_uri(&file, None).unwrap();
        assert!(link.contains("a%20b.mp4"));
        let files = linked_files(&format!("{link}\n{link}\n"));
        assert_eq!(files.len(), 2);
        assert!(matches!(&files[0], PastedFile::Path(path) if path == &file));
        assert!(linked_files(&format!("look at {link}")).is_empty());
        assert!(linked_files(&format!("{link}\nhello")).is_empty());
        assert!(linked_files(&file.to_string_lossy()).is_empty());
        kova_platform::fs::remove_dir_all(directory).unwrap();
        assert!(linked_files(&link).is_empty());
    }
}
