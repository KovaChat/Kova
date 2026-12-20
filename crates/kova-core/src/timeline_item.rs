use std::{sync::Arc, time::Duration};

use matrix_sdk::ruma::{
    EventId, UInt, UserId,
    events::{
        Mentions, MessageLikeEventType,
        room::{
            MediaSource,
            message::{FormattedBody, MessageType},
        },
        sticker::StickerEventContent,
    },
};
use matrix_sdk_ui::timeline::{
    EventTimelineItem, InReplyToDetails, Message as SdkMessage, MsgLikeKind, Profile,
    TimelineDetails, TimelineItem as SdkTimelineItem, TimelineItemContent, VirtualTimelineItem,
};

use crate::one_line::{line, name_or, one_line};
use crate::{
    Audio, Block, BlockKind, Emoji, File, Gallery, Image, MediaRef, MediaVisibility, Message,
    MessageBody, MessageId, PreviewLink, Reaction, Reply, RichText, Span, SpanStyle, TimelineItem,
    Video, albums::AlbumMark, audio_message, avatar, first_link, forward, gallery, message_state,
    notice, parse_link, rich_text, threads,
};

const UNNAMED_FILE: &str = "file";
pub(crate) const VERIFICATION_REQUEST: &str = "Sent a verification request.";

pub(crate) fn convert(item: &SdkTimelineItem, own_user: &UserId) -> TimelineItem {
    if let Some(VirtualTimelineItem::DateDivider(timestamp)) = item.as_virtual() {
        return TimelineItem::DayDivider {
            timestamp_ms: timestamp.get().into(),
        };
    }
    let Some(event) = item.as_event() else {
        return TimelineItem::Hidden;
    };
    let content = match event.content() {
        TimelineItemContent::MsgLike(content) => Some(content),
        TimelineItemContent::FailedToParseMessageLike {
            event_type: MessageLikeEventType::RoomMessage | MessageLikeEventType::Sticker,
            ..
        } => None,
        _ => {
            let sender_name = profile_name(event.sender_profile())
                .unwrap_or_else(|| Arc::from(event.sender().as_str()));
            return notice::convert(event, sender_name).map_or(TimelineItem::Hidden, |notice| {
                TimelineItem::Notice(Box::new(notice))
            });
        }
    };
    let kind = content.map(|content| &content.kind);
    let (body, edited, mentioned, emote) = match kind {
        Some(MsgLikeKind::Message(message)) => (
            text_body(event, message),
            message.is_edited(),
            mentions_user(message.mentions(), own_user),
            matches!(message.msgtype(), MessageType::Emote(_)),
        ),
        Some(MsgLikeKind::UnableToDecrypt(encrypted)) => (
            MessageBody::Undecryptable(message_state::undecryptable(encrypted)),
            false,
            false,
            false,
        ),
        Some(MsgLikeKind::Redacted) => (
            MessageBody::Redacted(message_state::deletion(event)),
            false,
            false,
            false,
        ),
        Some(MsgLikeKind::Sticker(sticker)) => {
            (sticker_body(sticker.content()), false, false, false)
        }
        Some(MsgLikeKind::Poll(poll)) => (
            MessageBody::Poll(crate::polls::convert(poll, own_user)),
            poll.is_edit(),
            false,
            false,
        ),
        _ => (MessageBody::Unsupported, false, false, false),
    };
    let sender_id: Arc<str> = event.sender().as_str().into();
    let sender_name = profile_name(event.sender_profile()).unwrap_or_else(|| sender_id.clone());
    let body = match body {
        MessageBody::Text { plain, rich } if emote => MessageBody::Text {
            plain,
            rich: Arc::new(emote_text(&rich, &sender_name)),
        },
        body => body,
    };
    let link = preview_link(&body);
    let album_mark = match body {
        MessageBody::Image(_) | MessageBody::Video(_) => AlbumMark::of(event),
        _ => None,
    };
    let (state, failure) = message_state::send_state(event);
    TimelineItem::Message(Box::new(Message {
        id: MessageId(event.identifier()),
        sender_id,
        sender_name,
        sender_avatar: profile_avatar(event.sender_profile()),
        timestamp_ms: event.timestamp().get().into(),
        body,
        edited,
        own: event.is_own(),
        mentions_me: !event.is_own() && (mentioned || event.is_highlighted()),
        state,
        failure,
        upload_percent: message_state::upload_progress(event),
        warning: message_state::warning(event),
        editable: event.is_editable(),
        notice: matches!(
            kind,
            Some(MsgLikeKind::Message(message)) if matches!(message.msgtype(), MessageType::Notice(_))
        ),
        forwarded: forward::note(event),
        reply: content
            .and_then(|content| content.in_reply_to.as_ref())
            .map(reply),
        reactions: if matches!(kind, Some(MsgLikeKind::Redacted)) {
            Vec::new()
        } else {
            reactions(event, own_user)
        },
        thread: content
            .and_then(|content| content.thread_summary.as_ref())
            .map(threads::summary),
        read_by: event
            .read_receipts()
            .keys()
            .filter(|reader| *reader != own_user)
            .map(|reader| Arc::from(reader.as_str()))
            .collect(),
        link,
        media: MediaVisibility::None,
        album: None,
        album_mark,
    }))
}

pub(crate) fn preview_link(body: &MessageBody) -> Option<PreviewLink> {
    let words = match body {
        MessageBody::Text { plain, .. } => plain.to_string(),
        MessageBody::Image(Image { caption, .. })
        | MessageBody::Video(Video { caption, .. })
        | MessageBody::Audio(Audio { caption, .. })
        | MessageBody::File(File { caption, .. })
        | MessageBody::Gallery(Gallery { caption, .. }) => words(caption.as_ref()?),
        _ => return None,
    };
    let url = first_link(&words).filter(|url| parse_link(url).is_none())?;
    Some(PreviewLink {
        url: url.into(),
        pictures: true,
    })
}

fn words(rich: &RichText) -> String {
    let spans = rich.blocks.iter().flat_map(|block| {
        let spans = block.spans.iter().map(|span| &*span.text);
        spans.chain(["\n"])
    });
    spans.collect()
}

fn emote_text(rich: &RichText, sender_name: &str) -> RichText {
    let mut emote = rich.clone();
    for span in emote
        .blocks
        .iter_mut()
        .flat_map(|block| block.spans.iter_mut())
    {
        span.style.italic = true;
    }
    let prefix = Span {
        text: format!("* {sender_name} ").into(),
        style: SpanStyle {
            italic: true,
            ..SpanStyle::default()
        },
        link: None,
        emoticon: None,
    };
    match emote.blocks.first_mut() {
        Some(block) if block.kind == BlockKind::Paragraph => block.spans.insert(0, prefix),
        _ => emote.blocks.insert(
            0,
            Block {
                spans: vec![prefix],
                ..Block::default()
            },
        ),
    }
    emote
}

pub(crate) fn lacks_original(item: &SdkTimelineItem) -> Option<(&EventId, &EventId)> {
    let event = item.as_event()?;
    let TimelineItemContent::MsgLike(content) = event.content() else {
        return None;
    };
    let original = content.in_reply_to.as_ref()?;
    matches!(original.event, TimelineDetails::Unavailable)
        .then(|| Some((event.event_id()?, &*original.event_id)))
        .flatten()
}

fn text_body(event: &EventTimelineItem, message: &SdkMessage) -> MessageBody {
    let (message_type, plain) = (message.msgtype(), message.body());
    let formatted = match message_type {
        MessageType::Text(content) => content.formatted.as_ref(),
        MessageType::Notice(content) => content.formatted.as_ref(),
        MessageType::Emote(content) => content.formatted.as_ref(),
        _ => None,
    };
    let Some(html) = formatted
        .and_then(|formatted| rich_text::unsanitized(&formatted.body, plain, event.latest_json()))
    else {
        return body(message_type, plain);
    };
    text(plain, Some(&FormattedBody::html(html)))
}

pub(crate) fn body(message_type: &MessageType, plain: &str) -> MessageBody {
    if let Some(gallery) = gallery::body(message_type, plain) {
        return gallery;
    }
    let formatted = match message_type {
        MessageType::Image(content) => {
            let info = content.info.as_deref();
            return MessageBody::Image(Image {
                media: MediaRef::new(&content.source),
                name: file_name(content.filename.as_deref(), &content.body),
                width: info.and_then(|info| info.width).and_then(to_u32),
                height: info.and_then(|info| info.height).and_then(to_u32),
                size: info.and_then(|info| info.size).map(u64::from),
                animated: info.is_some_and(|info| {
                    info.is_animated == Some(true) || info.mimetype.as_deref() == Some("image/gif")
                }),
                blurhash: info.and_then(|info| info.blurhash.as_deref().map(Arc::from)),
                caption: caption(content.caption(), content.formatted_caption()),
                sticker: false,
            });
        }
        MessageType::File(content) => {
            if let Some(audio) = audio_message::from_file(content) {
                return MessageBody::Audio(audio);
            }
            return MessageBody::File(File {
                media: MediaRef::new(&content.source),
                name: file_name(content.filename.as_deref(), &content.body),
                size: content
                    .info
                    .as_deref()
                    .and_then(|info| info.size)
                    .map(u64::from),
                caption: caption(content.caption(), content.formatted_caption()),
            });
        }
        MessageType::Video(content) => {
            let info = content.info.as_deref();
            return MessageBody::Video(Video {
                media: MediaRef::new(&content.source),
                poster: info
                    .and_then(|info| info.thumbnail_source.as_ref())
                    .map(MediaRef::new),
                name: file_name(content.filename.as_deref(), &content.body),
                width: info.and_then(|info| info.width).and_then(to_u32),
                height: info.and_then(|info| info.height).and_then(to_u32),
                size: info.and_then(|info| info.size).map(u64::from),
                duration_ms: info.and_then(|info| info.duration).map(milliseconds),
                blurhash: info.and_then(|info| info.blurhash.as_deref().map(Arc::from)),
                caption: caption(content.caption(), content.formatted_caption()),
            });
        }
        MessageType::Audio(content) => {
            return MessageBody::Audio(audio_message::from_audio(content));
        }
        MessageType::Location(content) => {
            return MessageBody::Location {
                place: message_state::place(message_type),
                text: content.body.as_str().into(),
            };
        }
        MessageType::Text(content) => content.formatted.as_ref(),
        MessageType::Notice(content) => content.formatted.as_ref(),
        MessageType::Emote(content) => content.formatted.as_ref(),
        _ => None,
    };
    let plain = match message_type {
        MessageType::VerificationRequest(_) => VERIFICATION_REQUEST,
        _ => plain,
    };
    text(plain, formatted)
}

fn text(plain: &str, formatted: Option<&FormattedBody>) -> MessageBody {
    let rich = rich_text::formatted(plain, formatted);
    let source = rich_text::show_spoilers(plain, &rich);
    MessageBody::Text {
        plain: source.as_deref().unwrap_or(plain).into(),
        rich: Arc::new(rich),
    }
}

fn sticker_body(content: &StickerEventContent) -> MessageBody {
    let info = &content.info;
    MessageBody::Image(Image {
        media: MediaRef::new(&MediaSource::from(content.source.clone())),
        name: one_line(&content.body).into(),
        width: info.width.and_then(to_u32),
        height: info.height.and_then(to_u32),
        size: info.size.map(u64::from),
        animated: info.is_animated != Some(false)
            && matches!(
                info.mimetype.as_deref(),
                Some("image/gif" | "image/webp") | None
            ),
        blurhash: info.blurhash.as_deref().map(Arc::from),
        caption: None,
        sticker: true,
    })
}

pub(crate) fn file_name(name: Option<&str>, body: &str) -> Arc<str> {
    name_or(name.unwrap_or(body), UNNAMED_FILE)
}

pub(crate) fn caption(
    plain: Option<&str>,
    formatted: Option<&FormattedBody>,
) -> Option<Arc<RichText>> {
    let plain = plain?;
    Some(Arc::new(rich_text::formatted(plain, formatted)))
}

pub(crate) fn milliseconds(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn to_u32(value: UInt) -> Option<u32> {
    u32::try_from(u64::from(value)).ok()
}

pub(crate) fn profile_name(profile: &TimelineDetails<Profile>) -> Option<Arc<str>> {
    match profile {
        TimelineDetails::Ready(profile) => profile.display_name.as_deref().and_then(line),
        _ => None,
    }
}

pub(crate) fn profile_avatar(profile: &TimelineDetails<Profile>) -> Option<MediaRef> {
    match profile {
        TimelineDetails::Ready(profile) => avatar::media_ref(profile.avatar_url.as_deref()),
        _ => None,
    }
}

fn mentions_user(mentions: Option<&Mentions>, own_user: &UserId) -> bool {
    mentions.is_some_and(|mentions| mentions.room || mentions.user_ids.contains(own_user))
}

fn reply(details: &InReplyToDetails) -> Reply {
    match &details.event {
        TimelineDetails::Ready(embedded) => Reply {
            event_id: details.event_id.as_str().into(),
            sender_id: Some(embedded.sender.as_str().into()),
            sender_name: Some(
                profile_name(&embedded.sender_profile)
                    .unwrap_or_else(|| embedded.sender.as_str().into()),
            ),
            text: Some(threads::content_text(&embedded.content)),
        },
        _ => Reply {
            event_id: details.event_id.as_str().into(),
            sender_id: None,
            sender_name: None,
            text: None,
        },
    }
}

fn reactions(event: &EventTimelineItem, own_user: &UserId) -> Vec<Reaction> {
    event
        .reactions()
        .iter()
        .map(|(key, senders)| Reaction {
            key: key.as_str().into(),
            count: u32::try_from(senders.len()).unwrap_or(u32::MAX),
            mine: senders.contains_key(own_user),
            media: Emoji::custom_media(key),
            senders: senders
                .keys()
                .map(|sender| Arc::from(sender.as_str()))
                .collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::user_id;

    use super::*;

    #[test]
    fn mentions_match_the_own_user_or_the_whole_room() {
        let own = user_id!("@alice:localhost");
        let other = user_id!("@bob:localhost").to_owned();
        assert!(mentions_user(
            Some(&Mentions::with_user_ids([own.to_owned()])),
            own
        ));
        assert!(mentions_user(Some(&Mentions::with_room_mention()), own));
        assert!(!mentions_user(Some(&Mentions::with_user_ids([other])), own));
        assert!(!mentions_user(None, own));
    }

    #[test]
    fn emotes_start_with_the_sender_and_read_in_italics() {
        let rich = rich_text::plain("waves");
        let emote = emote_text(&rich, "alice");
        let spans = &emote.blocks[0].spans;
        let text: String = spans.iter().map(|span| &*span.text).collect();
        assert_eq!(text, "* alice waves");
        assert!(spans.iter().all(|span| span.style.italic));
    }
}
