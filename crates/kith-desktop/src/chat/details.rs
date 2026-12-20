use crate::zoom::px;
use gpui::{AnyElement, ClipboardItem, Context, SharedString, div, prelude::*, rgb};
use kith_core::{MessageCommand, MessageEvent, MessageId};

use crate::{
    theme,
    ui::{ButtonKind, button},
};

use super::{ChatView, dialog};

const GAP: f32 = 8.0;
const SOURCE_HEIGHT: f32 = 360.0;

pub struct Details {
    id: MessageId,
    source: Option<SharedString>,
}

impl ChatView {
    pub fn show_source(&mut self, id: MessageId, cx: &mut Context<Self>) {
        self.details = Some(Details {
            id: id.clone(),
            source: None,
        });
        self.client.message(MessageCommand::LoadSource(id));
        cx.notify();
    }

    pub fn message_event(&mut self, event: MessageEvent, cx: &mut Context<Self>) {
        match event {
            MessageEvent::Edits { id, revisions } => self.edits_loaded(&id, &revisions, cx),
            MessageEvent::EditsFailed(id) => self.edits_failed(&id, cx),
            MessageEvent::Source { id, json } => {
                if let Some(details) = self.details.as_mut().filter(|details| details.id == id) {
                    details.source = Some(json.into());
                    cx.notify();
                }
            }
        }
    }

    pub fn render_details(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let source = self.details.as_ref()?.source.clone()?;
        let copied = source.clone();
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .child(
                div()
                    .id("details")
                    .flex()
                    .flex_col()
                    .max_h(px(SOURCE_HEIGHT))
                    .overflow_y_scroll()
                    .p(px(GAP))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::FIELD))
                    .font_family(theme::CODE_FONT)
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .child(div().w_full().whitespace_normal().child(source)),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .child(button("details-copy", "Copy", ButtonKind::Plain).on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()))
                        },
                    ))
                    .child(
                        button("details-close", "Close", ButtonKind::Plain).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.close_dialogs(cx);
                            },
                        )),
                    ),
            )
            .into_any_element();
        Some(dialog::render(
            "Message source",
            body,
            "The event as your homeserver sent it, after decryption.".into(),
            cx,
        ))
    }
}
