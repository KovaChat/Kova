use std::{borrow::Cow, sync::Arc};

use matrix_sdk::ruma::{UserId, events::room::message::MessageType};
use matrix_sdk_ui::timeline::{
    MsgLikeKind, Profile, ThreadSummary as SdkThreadSummary, TimelineDetails, TimelineItemContent,
};

use crate::gallery::is_gallery;
use crate::one_line;
use crate::rich_text::without_small_marks;
use crate::timeline_item::{profile_avatar, profile_name};

use super::{ThreadPreview, ThreadSummary};

const IMAGE: &str = "Sent an image";
const VIDEO: &str = "Sent a video";
const AUDIO: &str = "Sent an audio file";
const ALBUM: &str = "Sent an album";
const FILE: &str = "Sent a file";
const LOCATION: &str = "Shared a location";
const STICKER: &str = "Sent a sticker";
const DELETED: &str = "Message deleted";
const ENCRYPTED: &str = "Encrypted message";
const OTHER: &str = "Message";
const CODE_FENCE: &str = "```";

pub(crate) fn convert(summary: &SdkThreadSummary) -> ThreadSummary {
    ThreadSummary {
        replies: summary.num_replies,
        latest: match &summary.latest_event {
            TimelineDetails::Ready(latest) => Some(preview(
                &latest.sender,
                &latest.sender_profile,
                Some(&latest.content),
                latest.timestamp.get().into(),
            )),
            _ => None,
        },
    }
}

pub(super) fn preview(
    sender: &UserId,
    profile: &TimelineDetails<Profile>,
    content: Option<&TimelineItemContent>,
    timestamp_ms: u64,
) -> ThreadPreview {
    let sender_id: Arc<str> = sender.as_str().into();
    ThreadPreview {
        sender_name: profile_name(profile).unwrap_or_else(|| sender_id.clone()),
        sender_avatar: profile_avatar(profile),
        sender_id,
        text: content.map_or_else(|| OTHER.into(), text),
        timestamp_ms,
    }
}

pub(crate) fn text(content: &TimelineItemContent) -> Arc<str> {
    let TimelineItemContent::MsgLike(content) = content else {
        return OTHER.into();
    };
    match &content.kind {
        MsgLikeKind::Message(message) => match message.msgtype() {
            MessageType::Image(_) => IMAGE.into(),
            MessageType::Video(_) => VIDEO.into(),
            MessageType::Audio(_) => AUDIO.into(),
            MessageType::File(_) => FILE.into(),
            MessageType::Location(_) => LOCATION.into(),
            other if is_gallery(other) && other.body().trim().is_empty() => ALBUM.into(),
            _ => one_line(&first_line(message.body())).into(),
        },
        MsgLikeKind::Sticker(_) => STICKER.into(),
        MsgLikeKind::Poll(poll) => one_line(&poll.results().question).into(),
        MsgLikeKind::Redacted => DELETED.into(),
        MsgLikeKind::UnableToDecrypt(_) => ENCRYPTED.into(),
        _ => OTHER.into(),
    }
}

fn first_line(body: &str) -> Cow<'_, str> {
    let line = body
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with(CODE_FENCE));
    without_small_marks(line.unwrap_or(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_show_the_first_line_with_text() {
        assert_eq!(first_line("\n  hello there \nsecond"), "hello there");
        assert_eq!(first_line(""), "");
        assert_eq!(first_line("-# by the way\nsecond"), "by the way");
        assert_eq!(first_line("```rust\nfn main() {}\n```"), "fn main() {}");
    }
}
