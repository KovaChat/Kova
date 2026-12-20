use crate::zoom::{px, unzoom};
use gpui::{Context, Window, point};
use kith_core::Gif;

use super::{ChosenGif, GifBrowser, VIEWS, View, grid, layout::Direction, random_index};

impl GifBrowser {
    pub(super) fn set_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.view = view;
        self.armed_clear = false;
        self.search.update(cx, |search, cx| {
            search.set_placeholder(view.placeholder(), cx)
        });
        self.refilter(true, cx);
        if view == View::Klipy {
            self.klipy_activate(cx);
        }
        self.focus_search(window, cx);
    }

    pub(super) fn step_view(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        let current = VIEWS
            .iter()
            .position(|view| *view == self.view)
            .unwrap_or(0);
        self.set_view(VIEWS[(current + step) % VIEWS.len()], window, cx);
    }

    pub(super) fn step(&mut self, direction: Direction, cx: &mut Context<Self>) {
        if self.items.is_empty() {
            return;
        }
        let next = match self.focused {
            Some(index) if index < self.items.len() => self.layout.neighbour(index, direction),
            _ => 0,
        };
        self.focused = Some(next);
        self.scroll_to(next);
        cx.notify();
    }

    pub(super) fn activate(
        &mut self,
        index: usize,
        shift: bool,
        control: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(gif) = self.items.get(index).cloned() else {
            return;
        };
        self.focused = Some(index);
        if let Some(selection) = &mut self.selection {
            if selection.remove(&gif.url).is_none() {
                selection.insert(gif.url.clone(), gif);
            }
            cx.notify();
        } else if shift {
            let link = format!("{} ", gif.url);
            self.composer
                .update(cx, |composer, cx| composer.insert(&link, window, cx));
            self.close(window, cx);
        } else {
            self.send(gif, control, window, cx);
        }
    }

    pub(super) fn activate_focused(
        &mut self,
        shift: bool,
        control: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.focused.unwrap_or(0);
        self.activate(index, shift, control, window, cx);
    }

    pub(super) fn send(
        &mut self,
        gif: Gif,
        keep_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let query = if self.view == View::Klipy {
            self.query.trim().to_string()
        } else {
            String::new()
        };
        cx.emit(ChosenGif { gif, query });
        if keep_open {
            self.status = None;
            cx.notify();
        } else {
            self.close(window, cx);
        }
    }

    pub(super) fn send_random(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = random_index(self.items.len()) {
            let gif = self.items[index].clone();
            self.send(gif, false, window, cx);
        }
    }

    pub(super) fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tagging.take().is_some()
            || self.tag_editor.take().is_some()
            || std::mem::take(&mut self.tags_shown)
        {
            self.focus_search(window, cx);
            cx.notify();
        } else if self.selection.take().is_some() {
            cx.notify();
        } else {
            self.close(window, cx);
        }
    }

    pub(super) fn scroll_to(&self, index: usize) {
        let Some(rect) = self.layout.rects.get(index) else {
            return;
        };
        let offset = self.scroll.offset();
        let top = -unzoom(offset.y);
        let height = self.viewport.1;
        let start = rect.y;
        let end = rect.y + rect.height + 2.0 * grid::PADDING;
        let next = if start < top {
            start
        } else if end > top + height {
            end - height
        } else {
            return;
        };
        self.scroll.set_offset(point(offset.x, px(-next)));
    }
}
