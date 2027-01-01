use kova_platform::clock::Instant;
use std::ops::Range;

use gpui::{
    Bounds, ClipboardItem, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window,
    point,
};

use super::{
    TextInput,
    history::{Change, History, Snapshot},
    text::normalize_newlines,
};

impl TextInput {
    pub(super) fn replace_selection(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.record(Change::Single, text);
        self.replace(None, text, window, cx);
    }

    pub(super) fn replace(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = normalize_newlines(text, self.multi_line);
        let range = self.target_range(range_utf16.as_ref());
        self.splice_content(&range, &text);
        let cursor = range.start + text.len();
        self.selected_range = cursor..cursor;
        self.selection_reversed = false;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn record(&mut self, change: Change, text: &str) {
        self.restored = false;
        if self.masked {
            return;
        }
        let now = Instant::now();
        if self.marked_range.is_some() {
            self.history.keep_group(now);
        } else {
            self.history.record(self.snapshot(), change, text, now);
        }
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot {
            content: self.content.clone(),
            selected_range: self.selected_range.clone(),
            selection_reversed: self.selection_reversed,
        }
    }

    pub(super) fn restore(
        &mut self,
        step: Option<Snapshot>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(step) = step else {
            return;
        };
        self.content = step.content;
        self.selected_range = step.selected_range;
        self.selection_reversed = step.selection_reversed;
        self.scroll_to_cursor = true;
        self.vertical_goal = None;
        self.restored = true;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub(super) fn forget_history(&mut self) {
        self.history = History::default();
        self.restored = false;
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for character in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += character.len_utf16();
            utf8_offset += character.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        self.content[..offset].encode_utf16().count()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn target_range(&self, range_utf16: Option<&Range<usize>>) -> Range<usize> {
        range_utf16
            .map(|range| self.range_from_utf16(range))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone())
    }

    fn splice_content(&mut self, range: &Range<usize>, text: &str) {
        self.scroll_to_cursor = true;
        self.vertical_goal = None;
        let mut content = String::with_capacity(self.content.len() - range.len() + text.len());
        content.push_str(&self.content[..range.start]);
        content.push_str(text);
        content.push_str(&self.content[range.end..]);
        self.content = content.into();
    }
}

impl EntityInputHandler for TextInput {
    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_item(item, window, cx);
    }

    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.record(Change::Typing, text);
        self.replace(range_utf16, text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        text: &str,
        selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.record(Change::Typing, text);
        let text = normalize_newlines(text, self.multi_line);
        let range = self.target_range(range_utf16.as_ref());
        self.splice_content(&range, &text);
        self.marked_range = (!text.is_empty()).then(|| range.start..range.start + text.len());
        let start_utf16 = self.offset_to_utf16(range.start);
        let length_utf16 = text.encode_utf16().count();
        self.selected_range = selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(start_utf16 + selected.start.min(length_utf16)
                        ..start_utf16 + selected.end.min(length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + text.len()..range.start + text.len());
        self.selection_reversed = false;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        let origin = bounds.origin - self.scroll_offset;
        let start = layout.position(self.display_offset(range.start));
        let end = layout.position(self.display_offset(range.end));
        let end_x = if end.y == start.y { end.x } else { start.x };
        Some(Bounds::from_corners(
            origin + start,
            origin + point(end_x, start.y + layout.line_height()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        if !self.last_bounds?.contains(&position) {
            return None;
        }
        Some(self.offset_to_utf16(self.index_for_mouse_position(position)))
    }
}
