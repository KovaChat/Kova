use crate::zoom::px;
use gpui::{AnyElement, Context, ExternalPaths, div, list, prelude::*, rgb};

use crate::{skeleton, theme};

use super::super::{ChatView, timeline};

const BOTTOM: f32 = 6.0;

impl ChatView {
    pub fn render_thread(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(thread) = &self.thread else {
            return div().into_any_element();
        };
        let empty = thread.rows.is_empty();
        let replies = list(
            thread.list_state.clone(),
            cx.processor(|this, index: usize, window, cx| {
                let Some(thread) = &this.thread else {
                    return div().into_any_element();
                };
                timeline::render_grown(&thread.growing, index, window, cx, |cx| {
                    timeline::render_thread_row(&thread.rows, this, index, cx)
                })
            }),
        )
        .flex_1()
        .pb(px(BOTTOM));
        let composer = self.render_pane_composer(true, cx);
        div()
            .id("thread-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .bg(rgb(theme::BACKGROUND))
            .on_drop(
                cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    this.drop_files_in(true, paths, cx)
                }),
            )
            .child(if empty {
                skeleton::messages()
            } else {
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(replies)
                    .child(self.autoscroll.listen())
                    .into_any_element()
            })
            .child(composer)
            .into_any_element()
    }
}
