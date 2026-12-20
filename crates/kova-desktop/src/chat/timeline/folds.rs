use gpui::{Context, ListOffset, ListState, Pixels, Window};
use kova_core::MessageId;

use crate::chat::{ChatView, thread::THREAD_ROWS};

use super::history::grow_upward;

impl ChatView {
    pub fn toggle_code(
        &mut self,
        row: usize,
        id: MessageId,
        block: usize,
        hidden: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (list, index) = match (row.checked_sub(THREAD_ROWS), &self.thread) {
            (Some(index), Some(thread)) => (thread.list_state.clone(), index),
            (Some(_), None) => return,
            (None, _) => (self.list_state.clone(), row),
        };
        let unfolded = self.unfolded.entry(id).or_default();
        if !unfolded.remove(&block) {
            unfolded.insert(block);
        }
        hold_place(&list);
        grow_upward(&list, index, -hidden);
        if row < THREAD_ROWS {
            cx.on_next_frame(window, move |_, window, cx| {
                cx.on_next_frame(window, move |this, _, cx| {
                    this.marks.scrolled_up = !list.is_following_tail();
                    cx.notify();
                });
            });
        }
        cx.notify();
    }
}

fn hold_place(list: &ListState) {
    let Some(last) = list.item_count().checked_sub(1) else {
        return;
    };
    if list.logical_scroll_top().item_ix > last {
        list.scroll_to(ListOffset::default());
        list.scroll_to_reveal_item(last);
    }
}
