use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use kova_core::{MediaPreviewCommand, MediaVisibility, MessageId};

use crate::{
    icons, theme,
    ui::{ButtonKind, button},
};

use super::{
    ChatView, media,
    timeline::{Content, MessageRow},
};

const GAP: f32 = 6.0;
const PADDING: f32 = 10.0;
const TOP: f32 = 4.0;
const MIN_WIDTH: f32 = 180.0;
const MIN_HEIGHT: f32 = 110.0;

struct Words {
    kind: &'static str,
    show: &'static str,
    hide: &'static str,
}

fn words(row: &MessageRow) -> Words {
    let (kind, show, hide) = match &row.content {
        Content::Image { sticker: true, .. } => ("Sticker", "Show sticker", "Hide sticker"),
        Content::Image { .. } => ("Picture", "Show picture", "Hide picture"),
        Content::Video(_) => ("Video", "Show video", "Hide video"),
        _ => ("Pictures", "Show pictures", "Hide pictures"),
    };
    Words { kind, show, hide }
}

pub fn menu_label(row: &MessageRow) -> Option<(bool, &'static str)> {
    let words = words(row);
    match row.media {
        MediaVisibility::None => None,
        MediaVisibility::Shown => Some((false, words.hide)),
        MediaVisibility::Hidden => Some((true, words.show)),
    }
}

impl ChatView {
    pub fn show_media(&self, id: MessageId, show: bool) {
        self.client
            .media_previews(MediaPreviewCommand::Show { id, show });
    }
}

pub fn render(row: &MessageRow, index: usize, cx: &mut Context<ChatView>) -> Option<AnyElement> {
    if row.media != MediaVisibility::Hidden {
        return None;
    }
    let (icon, size, name, file_size) = match &row.content {
        Content::Image {
            size,
            name,
            file_size,
            ..
        } => (icons::IMAGE, *size, name.clone(), file_size.clone()),
        Content::Video(video) => (
            icons::VIDEO,
            video.size,
            video.name.clone(),
            video.file_size.clone(),
        ),
        _ => return None,
    };
    let words = words(row);
    let max_width = media::max_width(index);
    let (width, height) = media::fit(size, max_width);
    let details: Vec<SharedString> = [name, file_size]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    let id = row.id.clone();
    Some(
        div()
            .id("hidden-media")
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(GAP))
            .max_w_full()
            .w(px(width.max(MIN_WIDTH.min(max_width))))
            .h(px(height.max(MIN_HEIGHT)))
            .mt(px(TOP))
            .p(px(PADDING))
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .text_color(rgb(theme::MUTED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .child(icon)
                    .child(words.kind),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .child(SharedString::from(details.join(", "))),
            )
            .child(
                button(("show-media", index), words.show, ButtonKind::Plain)
                    .tab_index(0)
                    .focus_visible(|style| style.underline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.show_media(id.clone(), true);
                    })),
            )
            .into_any_element(),
    )
}
