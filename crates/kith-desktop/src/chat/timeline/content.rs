use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, App, Context, Div, SharedString, Stateful, div, prelude::*, rgb};
use kith_core::{MediaVisibility, MessageCommand, SendState};

use crate::{
    chat::{
        ChatView, hidden_media, media,
        player::{self, Spot},
        thread::THREAD_ROWS,
    },
    icons, people, theme,
    ui::tooltip,
};

use super::{
    Content, MessageRow, album, history, poll,
    rich::{self, Reader},
};

const GAP: f32 = 6.0;
const MAP_HINT: &str = "Opens openstreetmap.org in your browser, which then knows the place";
const CARD_TOP: f32 = 5.0;
const CARD_PADDING_X: f32 = 10.0;
const CARD_PADDING_Y: f32 = 6.0;
const CARD_WIDTH: f32 = 420.0;

pub(super) fn reader<'a>(
    view: &'a ChatView,
    row: &'a MessageRow,
    index: usize,
    cx: &Context<ChatView>,
) -> Reader<'a> {
    Reader {
        view: cx.entity().downgrade(),
        id: &row.id,
        row: index,
        revealed: view.revealed.get(&row.id),
        unfolded: view.unfolded.get(&row.id),
        cursor: view.selection.cursor(index),
    }
}

pub fn render(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    if let Content::Gallery(gallery) = &row.content {
        return album::render_gallery(view, row, gallery, index, cx);
    }
    let reader = reader(view, row, index, cx);
    let attachment = match &row.content {
        Content::Image { .. } | Content::Video(_) if row.media == MediaVisibility::Hidden => {
            hidden_media::render(row, index, cx).unwrap_or_else(|| div().into_any_element())
        }
        Content::Image {
            media,
            size,
            animated,
            ..
        } => media::render_image(
            view,
            media,
            *size,
            *animated,
            Spot::new(&row.id, index),
            media::max_width(index),
            cx,
        ),
        Content::Video(video) => player::render_video(
            view,
            video,
            Spot::new(&row.id, index),
            media::max_width(index),
            cx,
        ),
        Content::Audio(audio) => player::render_audio(view, audio, Spot::new(&row.id, index), cx),
        Content::File { media, name, size } => media::render_file(view, media, name, size, cx),
        Content::Rich(text) => rich::render(text, row.body_color, &reader, cx),
        Content::Poll(content) => poll::render(view, content, &row.id, row.own, cx),
        Content::Location { text, map } => render_location(text, map.clone()),
        Content::Deleted { by, reason } => render_deleted(view, row.own, by.as_ref(), reason, cx),
        Content::Gallery(_) => div().into_any_element(),
        Content::Notice(text) => div()
            .text_color(rgb(row.body_color))
            .child(text.clone())
            .into_any_element(),
    };
    match &row.caption {
        Some(caption) => div()
            .flex()
            .flex_col()
            .child(rich::render(caption, theme::TEXT, &reader, cx))
            .child(attachment)
            .into_any_element(),
        None => attachment,
    }
}

fn render_deleted(
    view: &ChatView,
    own: bool,
    by: Option<&Arc<str>>,
    reason: &Option<SharedString>,
    cx: &App,
) -> AnyElement {
    let moderator = by.map(|by| {
        let name = view.member_name(by).unwrap_or_else(|| by.clone().into());
        people::name(by, &name, cx)
    });
    div()
        .flex()
        .flex_wrap()
        .text_color(rgb(theme::MUTED))
        .child(match (&moderator, own) {
            (Some(_), _) => "Deleted by\u{a0}",
            (None, true) => "You deleted this message.",
            (None, false) => "Message deleted.",
        })
        .children(moderator)
        .when_some(reason.clone(), |this, reason| {
            this.child(div().w(px(GAP))).child(reason)
        })
        .into_any_element()
}

pub fn render_forwarded(row: &MessageRow) -> Option<Div> {
    let text = row.forwarded.clone()?;
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(icons::FORWARD)
            .child(div().min_w_0().truncate().child(text)),
    )
}

fn render_location(text: &SharedString, map: Option<SharedString>) -> AnyElement {
    div()
        .flex()
        .mt(px(CARD_TOP))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(CARD_PADDING_X))
                .max_w(px(CARD_WIDTH))
                .px(px(CARD_PADDING_X))
                .py(px(CARD_PADDING_Y))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::MAP_MARKER),
                )
                .child(div().min_w_0().whitespace_normal().child(text.clone()))
                .children(map.map(|url| {
                    action("open-map", "Open map")
                        .tooltip(tooltip(MAP_HINT))
                        .on_click(move |_, _, cx| cx.open_url(&url))
                })),
        )
        .into_any_element()
}

pub fn render_footer(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    let line = div()
        .flex()
        .flex_wrap()
        .gap(px(GAP * 1.5))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED));
    if row.state == SendState::Sent {
        return row.edited.then(|| {
            line.child(
                action(
                    ("edited", index),
                    history::label(view, &Spot::new(&row.id, index)),
                )
                .text_color(rgb(theme::MUTED))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_edits(index, cx))),
            )
            .into_any_element()
        });
    }
    let main = index < THREAD_ROWS;
    let failed = row.state == SendState::Failed;
    let note: SharedString = match (&row.problem, row.uploading) {
        (Some(problem), _) => problem.clone(),
        (None, Some(percent)) => format!("Uploading {percent}%").into(),
        _ => return None,
    };
    let (retry, cancel) = (row.id.clone(), row.id.clone());
    Some(
        line.child(
            div()
                .when(failed, |this| this.text_color(rgb(theme::ERROR)))
                .child(note),
        )
        .when(failed && view.may_write(), |this| {
            this.child(action(("retry", index), "Try again").on_click(cx.listener(
                move |this, _, _, _| this.client.message(MessageCommand::Retry(retry.clone())),
            )))
        })
        .when(main || failed, |this| {
            this.child(
                action(("cancel", index), if failed { "Delete" } else { "Cancel" }).on_click(
                    cx.listener(move |this, _, _, _| {
                        this.client.message(MessageCommand::Cancel(cancel.clone()))
                    }),
                ),
            )
        })
        .into_any_element(),
    )
}

pub(super) fn action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .text_color(rgb(theme::TEXT_SECONDARY))
        .underline()
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(label.into())
}
