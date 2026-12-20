use std::sync::Arc;

use super::MediaVisibility;
use crate::{GalleryItem, Image, Message, MessageBody, RichText, Video};

pub(super) fn has_own_picture(body: &MessageBody) -> bool {
    match body {
        MessageBody::Image(_) | MessageBody::Video(_) => true,
        MessageBody::Gallery(gallery) => gallery
            .items
            .iter()
            .any(|item| matches!(item, GalleryItem::Image(_) | GalleryItem::Video(_))),
        _ => false,
    }
}

pub(super) fn conceal(message: &mut Message) {
    let mut found = message.link.is_some();
    match &mut message.body {
        MessageBody::Text { rich, .. } => found |= conceal_text(rich),
        MessageBody::Image(image) => {
            conceal_image(image);
            found = true;
            image.caption.as_mut().map(conceal_text);
        }
        MessageBody::Video(video) => {
            conceal_video(video);
            found = true;
            video.caption.as_mut().map(conceal_text);
        }
        MessageBody::Audio(audio) => {
            found |= audio.caption.as_mut().is_some_and(conceal_text);
        }
        MessageBody::File(file) => {
            found |= file.caption.as_mut().is_some_and(conceal_text);
        }
        MessageBody::Gallery(gallery) => {
            for item in &mut gallery.items {
                match item {
                    GalleryItem::Image(image) => conceal_image(image),
                    GalleryItem::Video(video) => conceal_video(video),
                    GalleryItem::Audio(_) | GalleryItem::File(_) => continue,
                }
                found = true;
            }
            found |= gallery.caption.as_mut().is_some_and(conceal_text);
        }
        MessageBody::Poll(_)
        | MessageBody::Location { .. }
        | MessageBody::Undecryptable(_)
        | MessageBody::Redacted(_)
        | MessageBody::Unsupported => {}
    }
    for reaction in message.reactions.iter_mut().filter(|found| !found.mine) {
        if let Some(media) = &mut reaction.media {
            media.hidden = true;
            found = true;
        }
    }
    if let Some(link) = &mut message.link {
        link.pictures = false;
    }
    if found {
        message.media = MediaVisibility::Hidden;
    }
}

fn conceal_image(image: &mut Image) {
    image.media.hidden = true;
    image.blurhash = None;
}

fn conceal_video(video: &mut Video) {
    video.media.hidden = true;
    video.poster = None;
    video.blurhash = None;
}

fn conceal_text(rich: &mut Arc<RichText>) -> bool {
    let mut spans = rich.blocks.iter().flat_map(|block| &block.spans);
    if !spans.any(|span| span.emoticon.is_some()) {
        return false;
    }
    for block in &mut Arc::make_mut(rich).blocks {
        for span in &mut block.spans {
            span.emoticon = None;
        }
    }
    true
}
