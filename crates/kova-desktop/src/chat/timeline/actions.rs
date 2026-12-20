use crate::zoom::px;
use gpui::{AnyElement, Context, MouseButton, MouseDownEvent, div, prelude::*, rgb};

use crate::{
    chat::{ChatView, thread::THREAD_ROWS},
    emoji::CopySource,
    emoji::render_image,
    icons, theme,
    ui::{icon_button, tooltip},
};

use super::{
    MessageRow, ROW_PADDING_X,
    message::{GROUP, STATUS_WIDTH},
    row::ReactionChip,
};

const CHIP_LABEL_WIDTH: f32 = 160.0;
const CHIP_GAP: f32 = 5.0;
const CHIP_PADDING: f32 = 7.0;
const CHIP_HEIGHT: f32 = 22.0;
const CHIP_EMOJI_SIZE: f32 = 16.0;
const TOOLBAR_OFFSET: f32 = 14.0;
const TOOLBAR_PADDING: f32 = 2.0;

pub fn render_reactions(
    view: &ChatView,
    reactions: &[ReactionChip],
    index: usize,
    cx: &mut Context<ChatView>,
) -> impl IntoElement {
    let (may_add, may_remove) = (
        view.may_here(|rights| rights.react),
        view.may_here(|rights| rights.redact_own),
    );
    div()
        .flex()
        .flex_wrap()
        .gap(px(CHIP_GAP))
        .pt(px(CHIP_GAP))
        .children(reactions.iter().enumerate().map(|(chip, reaction)| {
            let emoji = reaction.emoji.clone();
            let view = cx.entity().downgrade();
            let (senders, key) = (reaction.senders.clone(), reaction.emoji.key.clone());
            div()
                .id(("reaction", chip))
                .flex()
                .items_center()
                .gap(px(CHIP_GAP))
                .h(px(CHIP_HEIGHT))
                .px(px(CHIP_PADDING))
                .rounded(px(theme::RADIUS))
                .bg(rgb(if reaction.mine {
                    theme::ACCENT_FIELD
                } else {
                    theme::FIELD
                }))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(if reaction.mine {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_SECONDARY
                }))
                .when(if reaction.mine { may_remove } else { may_add }, |this| {
                    this.cursor_pointer()
                        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                        .on_click(
                            cx.listener(move |this, _, _, _| this.react(index, emoji.clone())),
                        )
                })
                .tooltip(move |window, cx| {
                    let text = view
                        .upgrade()
                        .map(|view| view.read(cx).reaction_tooltip(&senders, &key, cx))
                        .unwrap_or_default();
                    tooltip(text)(window, cx)
                })
                .when(
                    reaction
                        .emoji
                        .media
                        .as_ref()
                        .is_some_and(|media| !media.hidden),
                    |this| {
                        let pointed = CopySource::emoji(reaction.emoji.clone());
                        this.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _, _, _| this.pointed = Some(pointed.clone())),
                        )
                    },
                )
                .child(match &reaction.emoji.media {
                    Some(media) if media.hidden => div().child(icons::IMAGE).into_any_element(),
                    Some(media) => render_image(media, CHIP_EMOJI_SIZE, cx),
                    None => div()
                        .max_w(px(CHIP_LABEL_WIDTH))
                        .truncate()
                        .when(
                            theme::emoji_runs(&reaction.label).next().is_some(),
                            |this| this.font_family(theme::EMOJI_FONT.unwrap_or(theme::TEXT_FONT)),
                        )
                        .child(reaction.label.clone())
                        .into_any_element(),
                })
                .child(reaction.count.clone())
        }))
}

pub fn render_toolbar(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> impl IntoElement {
    let mut buttons: Vec<AnyElement> = Vec::new();
    if !row.deleted && view.may_here(|rights| rights.react) {
        buttons.push(
            icon_button("react", icons::EMOJI, "Add reaction")
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_reaction_picker(index, event.position, window, cx)
                    }),
                )
                .into_any_element(),
        );
    }
    if !row.deleted && view.may_write() {
        buttons.push(
            icon_button("reply", icons::REPLY, "Reply")
                .on_click(
                    cx.listener(move |this, _, window, cx| this.start_reply(index, window, cx)),
                )
                .into_any_element(),
        );
    }
    if index < THREAD_ROWS && row.id.event_id().is_some() && view.may_open_thread(row) {
        let label = if row.thread.is_some() {
            "Open thread"
        } else {
            "Create thread"
        };
        buttons.push(
            icon_button("thread", icons::THREAD, label)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.open_thread_at(index, window, cx)),
                )
                .into_any_element(),
        );
    }
    if view.may_edit(row) {
        buttons.push(
            icon_button("edit", icons::EDIT, "Edit")
                .on_click(
                    cx.listener(move |this, _, window, cx| this.start_edit(index, window, cx)),
                )
                .into_any_element(),
        );
    }
    if !row.deleted && view.may_delete(row) {
        buttons.push(
            icon_button("delete", icons::DELETE, "Delete")
                .text_color(rgb(theme::ERROR))
                .on_click(cx.listener(move |this, _, window, cx| this.delete(index, window, cx)))
                .into_any_element(),
        );
    }
    buttons.push(
        icon_button("more", icons::MORE, "More")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_message_menu(index, event.position, window, cx)
                }),
            )
            .into_any_element(),
    );
    div()
        .absolute()
        .top(px(-TOOLBAR_OFFSET))
        .right(px(ROW_PADDING_X + STATUS_WIDTH + TOOLBAR_PADDING * 2.0))
        .flex()
        .p(px(TOOLBAR_PADDING))
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::POPOVER_LINE))
        .invisible()
        .group_hover(GROUP, |style| style.visible())
        .children(buttons)
}
