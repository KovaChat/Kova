use std::{collections::hash_map::Entry, ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, FontWeight, Image, ImageSource, ObjectFit, SharedString, div,
    prelude::*, rgb,
};
use kith_core::{Embed, GifCommand, LinkPreview, MediaRef, PreviewLink};

use crate::{
    settings::Settings,
    theme,
    ui::{ButtonKind, button},
};

use super::{
    ChatView, media,
    media_cache::{self, MediaState},
    timeline::{MessageRow, Row},
};

const CARD_WIDTH: f32 = 420.0;
const CARD_PADDING: f32 = 10.0;
const CARD_GAP: f32 = 4.0;
const DESCRIPTION_LINES: usize = 3;
const SPACING: f32 = 4.0;

pub enum EmbedState {
    Loading,
    Ready(Box<Ready>),
    Missing,
}

pub struct Ready {
    url: SharedString,
    site: Option<SharedString>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    image: Option<Arc<Image>>,
    media: Option<MediaRef>,
    image_url: Option<Arc<str>>,
    link: Arc<str>,
    size: Option<(u32, u32)>,
    media_only: bool,
}

impl EmbedState {
    pub fn release(self, cx: &mut App) {
        if let Self::Ready(ready) = self
            && let Some(image) = ready.image
        {
            media_cache::release(ImageSource::Image(image), cx);
        }
    }
}

impl ChatView {
    pub fn request_embeds(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        if !cx.global::<Settings>().link_previews {
            return;
        }
        for index in range {
            let Some(Row::Message(message)) = self.row_at(index) else {
                continue;
            };
            let Some(link) = message.link.clone() else {
                continue;
            };
            if !self.embeds.contains_key(&link) {
                self.embeds.insert(link.clone(), EmbedState::Loading);
                self.client.gifs(GifCommand::LoadEmbed(link));
            }
        }
    }

    pub fn embed_loaded(
        &mut self,
        link: PreviewLink,
        embed: Option<Embed>,
        cx: &mut Context<Self>,
    ) {
        let Some(embed) = embed else {
            let encrypted = self.open_room.as_ref().is_some_and(|room| room.encrypted);
            if !encrypted || cx.global::<Settings>().encrypted_link_previews {
                self.client.preview_link(link);
            } else {
                self.embeds.insert(link, EmbedState::Missing);
            }
            return;
        };
        self.embed_ready(link, Some(ready(embed)), cx);
    }

    pub fn link_previewed(
        &mut self,
        link: PreviewLink,
        preview: Option<Arc<LinkPreview>>,
        cx: &mut Context<Self>,
    ) {
        if !self.embeds.contains_key(&link) {
            return;
        }
        let card = preview
            .filter(|preview| preview.title.is_some() || preview.image.is_some())
            .map(|preview| preview_card(&link.url, &preview));
        if let Some(media) = card.as_ref().and_then(|card| card.media.clone())
            && !media.hidden
            && let Entry::Vacant(entry) = self.media.entries.entry((media.key.clone(), true))
        {
            entry.insert(MediaState::Loading);
            self.client.load_media(media, true);
        }
        self.embed_ready(link, card, cx);
    }

    fn embed_ready(&mut self, link: PreviewLink, card: Option<Ready>, cx: &mut Context<Self>) {
        let state = match card {
            Some(card) => EmbedState::Ready(Box::new(card)),
            None => EmbedState::Missing,
        };
        self.embeds.insert(link, state);
        self.list_state.remeasure();
        cx.notify();
    }
}

fn preview_card(url: &Arc<str>, preview: &LinkPreview) -> Ready {
    Ready {
        url: url.clone().into(),
        site: preview.site.clone().map(Into::into),
        title: preview.title.clone().map(Into::into),
        description: preview.description.clone().map(Into::into),
        image: None,
        media: preview.image.clone(),
        image_url: None,
        link: url.clone(),
        size: preview.width.zip(preview.height),
        media_only: false,
    }
}

fn ready(embed: Embed) -> Ready {
    let image = embed.image.and_then(|bytes| {
        media_cache::image_format(&bytes)
            .map(|format| Arc::new(Image::from_bytes(format, bytes.to_vec())))
    });
    Ready {
        link: embed.url.clone(),
        url: embed.url.into(),
        site: embed.site.map(Into::into),
        title: embed.title.map(Into::into),
        description: embed.description.map(Into::into),
        size: (embed.width > 0 && embed.height > 0).then_some((embed.width, embed.height)),
        media_only: embed.media_only && image.is_some(),
        image_url: embed.image_url,
        image,
        media: None,
    }
}

fn state<'a>(view: &'a ChatView, row: &MessageRow) -> Option<&'a Ready> {
    match view.embeds.get(row.link.as_ref()?)? {
        EmbedState::Ready(ready) => Some(ready),
        EmbedState::Loading | EmbedState::Missing => None,
    }
}

pub fn hides_text(view: &ChatView, row: &MessageRow) -> bool {
    state(view, row).is_some_and(|ready| ready.media_only && row.plain.trim() == ready.url.as_ref())
}

pub fn render(
    view: &ChatView,
    row: &MessageRow,
    index: usize,
    cx: &mut Context<ChatView>,
) -> Option<AnyElement> {
    if !cx.global::<Settings>().link_previews {
        return None;
    }
    let ready = state(view, row)?;
    let animate = cx.global::<Settings>().animate_gifs;
    let star = ready
        .image_url
        .clone()
        .filter(|_| ready.media_only)
        .map(|src| {
            let link = ready.link.clone();
            let favorited = view.gifs.read(cx).is_favorite(&link);
            let (width, height) = ready.size.unwrap_or_default();
            let gif = kith_core::Gif {
                url: link,
                src,
                width,
                height,
                klipy_slug: None,
                unavailable: false,
                encrypted: None,
            };
            let gifs = view.gifs.clone();
            media::favorite_star(favorited, false, move |cx| {
                gifs.update(cx, |gifs, _| gifs.set_favorite(gif.clone(), !favorited))
            })
        });
    let source = match (&ready.image, &ready.media) {
        (Some(image), _) => Some(ImageSource::Image(image.clone())),
        (None, Some(media)) if !media.hidden => view.media.best(&media.key),
        _ => None,
    };
    let image = source.map(|image| {
        let (width, height) = media::fit(ready.size, media::max_width(index));
        let picture = crate::ui::picture(image, ObjectFit::Contain).rounded(px(theme::RADIUS));
        let url = ready.url.clone();
        div()
            .id("embed-image")
            .group(media::GIF_GROUP)
            .relative()
            .flex_none()
            .overflow_hidden()
            .max_w_full()
            .w(px(width))
            .h(px(height))
            .mt(px(SPACING))
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.open_url(&url))
            .child(if animate {
                picture.id("embed-animation").into_any_element()
            } else {
                picture.into_any_element()
            })
            .children(star)
    });
    if ready.media_only {
        return image.map(IntoElement::into_any_element);
    }
    let url = ready.url.clone();
    let hides_picture = ready.media.as_ref().is_some_and(|media| media.hidden);
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_GAP))
            .mt(px(SPACING))
            .max_w(px(CARD_WIDTH))
            .p(px(CARD_PADDING))
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .when_some(ready.site.clone(), |this, site| {
                this.child(
                    div()
                        .truncate()
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(site),
                )
            })
            .when_some(ready.title.clone(), |this, title| {
                this.child(
                    div()
                        .id("embed-title")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .cursor_pointer()
                        .hover(|style| style.underline())
                        .on_click(move |_, _, cx| cx.open_url(&url))
                        .child(title),
                )
            })
            .when_some(ready.description.clone(), |this, description| {
                this.child(
                    div()
                        .w_full()
                        .line_clamp(DESCRIPTION_LINES)
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(description),
                )
            })
            .children(image)
            .when(hides_picture, |this| {
                this.child(show_picture(row, index, cx))
            })
            .into_any_element(),
    )
}

fn show_picture(row: &MessageRow, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
    let id = row.id.clone();
    div()
        .flex()
        .child(
            button(
                ("show-link-picture", index),
                "Show picture",
                ButtonKind::Plain,
            )
            .tab_index(0)
            .focus_visible(|style| style.underline())
            .on_click(cx.listener(move |this, _, _, _| this.show_media(id.clone(), true))),
        )
        .into_any_element()
}
