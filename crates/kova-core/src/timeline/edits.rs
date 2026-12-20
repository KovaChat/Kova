use matrix_sdk::ruma::{
    events::{
        Mentions,
        room::message::{FormattedBody, MessageType},
    },
    html::{HtmlSanitizerMode, RemoveReplyFallback},
};
use matrix_sdk_ui::timeline::{EventTimelineItem, Timeline, TimelineEventItemId};

use crate::{Mention, MessageBody, MessageId, RichText, timeline_item};

pub(super) struct Edit<'a> {
    pub typed: &'a str,
    pub drafted: &'a [Mention],
    pub body: &'a str,
    pub formatted: Option<&'a FormattedBody>,
    pub mentions: &'a Mentions,
}

impl Edit<'_> {
    pub fn changes(&self, original: &MessageType, mentions: Option<&Mentions>) -> bool {
        let offered = offered_text(original);
        let typed = self.typed.trim();
        let adds_mention = self
            .drafted
            .iter()
            .any(|mention| typed.contains(&mention.text()));
        if !adds_mention && offered.trim() == typed {
            return false;
        }
        let known = match original {
            MessageType::Text(text) => Some((&*text.body, text.formatted.as_ref())),
            _ => caption(original),
        };
        let Some((body, formatted)) = known else {
            return true;
        };
        let same_text = match (formatted, self.formatted) {
            (Some(old), Some(new)) => html(old) == html(new),
            (None, None) => body.trim() == self.body.trim(),
            _ => false,
        };
        let none = Mentions::new();
        let mentioned = mentions.unwrap_or(&none);
        !same_text
            || self.mentions.room != mentioned.room
            || self.mentions.user_ids != mentioned.user_ids
    }
}

pub(super) fn is_media(message: &MessageType) -> bool {
    matches!(
        message,
        MessageType::Image(_)
            | MessageType::Video(_)
            | MessageType::Audio(_)
            | MessageType::File(_)
    )
}

pub(crate) async fn find(timeline: &Timeline, id: &MessageId) -> Option<EventTimelineItem> {
    let items = timeline.items().await;
    items
        .iter()
        .rev()
        .filter_map(|item| item.as_event())
        .find(|event| match &id.0 {
            TimelineEventItemId::EventId(event_id) => event.event_id() == Some(event_id),
            TimelineEventItemId::TransactionId(transaction_id) => {
                event.transaction_id() == Some(transaction_id)
            }
        })
        .cloned()
}

fn offered_text(message: &MessageType) -> String {
    let caption = match timeline_item::body(message, message.body()) {
        MessageBody::Text { plain, .. } => return plain.to_string(),
        MessageBody::Image(image) => image.caption,
        MessageBody::Video(video) => video.caption,
        MessageBody::Audio(audio) => audio.caption,
        MessageBody::File(file) => file.caption,
        _ => None,
    };
    caption.map_or_else(String::new, |caption| shown_text(&caption))
}

fn shown_text(rich: &RichText) -> String {
    let lines: Vec<String> = rich
        .blocks
        .iter()
        .map(|block| block.spans.iter().map(|span| &*span.text).collect())
        .collect();
    lines.join("\n")
}

fn caption(message: &MessageType) -> Option<(&str, Option<&FormattedBody>)> {
    let (caption, formatted) = match message {
        MessageType::Image(content) => (content.caption(), content.formatted_caption()),
        MessageType::Video(content) => (content.caption(), content.formatted_caption()),
        MessageType::Audio(content) => (content.caption(), content.formatted_caption()),
        MessageType::File(content) => (content.caption(), content.formatted_caption()),
        _ => return None,
    };
    Some((caption.unwrap_or_default(), formatted))
}

fn html(formatted: &FormattedBody) -> String {
    let mut formatted = formatted.clone();
    formatted.sanitize_html(HtmlSanitizerMode::Compat, RemoveReplyFallback::No);
    formatted.body
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{
        events::room::message::{
            EmoteMessageEventContent, ImageMessageEventContent, TextMessageEventContent,
        },
        owned_mxc_uri, owned_user_id,
    };

    use super::*;
    use crate::{emoji, mentions};

    fn changes(
        original: &MessageType,
        mentioned: Option<&Mentions>,
        typed: &str,
        drafted: &[Mention],
    ) -> bool {
        let (plain, marked) = emoji::mark_emoticons(typed, &[]);
        let linked = mentions::link(plain, marked, drafted, |room| {
            mentions::room_link(room, None)
        });
        let MessageType::Text(text) = emoji::message(linked.plain, linked.marked) else {
            panic!("messages are composed as text");
        };
        Edit {
            typed,
            drafted,
            body: &text.body,
            formatted: text.formatted.as_ref(),
            mentions: &linked.mentions,
        }
        .changes(original, mentioned)
    }

    #[test]
    fn only_edits_that_change_the_text_the_look_or_the_mentions_count() {
        let plain = MessageType::text_plain("hello ");
        assert!(!changes(&plain, None, "hello", &[]));
        assert!(changes(&plain, None, "Hello", &[]));
        assert!(changes(&plain, None, "*hello*", &[]));

        let marked = MessageType::text_markdown("a *b*");
        assert!(!changes(&marked, None, "a *b*", &[]));
        assert!(!changes(&marked, None, "a _b_", &[]));
        assert!(changes(&marked, None, "a **b**", &[]));
        assert!(changes(&marked, None, "a b", &[]));

        let foreign = MessageType::Text(TextMessageEventContent::html("red", "<u>red</u>"));
        assert!(!changes(&foreign, None, "red", &[]));
        assert!(changes(&foreign, None, "blue", &[]));

        let hidden = emoji::message("a ||b||".into(), None);
        assert!(!changes(&hidden, None, "a ||b||", &[]));
        assert!(changes(&hidden, None, "a ||c||", &[]));

        let emote = MessageType::Emote(EmoteMessageEventContent::plain("waves"));
        assert!(!changes(&emote, None, "waves", &[]));
    }

    #[test]
    fn a_mention_counts_only_when_it_is_new() {
        let alice = [Mention::User {
            user_id: "@alice:localhost".into(),
            name: "Alice".into(),
        }];
        let mentioned = Mentions::with_user_ids([owned_user_id!("@alice:localhost")]);
        let linked = mentions::link("hi @Alice".into(), None, &alice, |_| String::new());
        let with = emoji::message(linked.plain, linked.marked);
        assert!(!changes(&with, Some(&mentioned), "hi Alice", &[]));
        assert!(!changes(&with, Some(&mentioned), "hi @Alice", &alice));
        let without = MessageType::text_plain("hi @Alice");
        assert!(changes(&without, None, "hi @Alice", &alice));
        assert!(!changes(&without, None, "hi @Alice", &[]));
    }

    #[test]
    fn captions_are_compared_and_removing_one_counts() {
        let source = owned_mxc_uri!("mxc://localhost/a");
        let bare = MessageType::Image(ImageMessageEventContent::plain("a.png".into(), source));
        assert!(!changes(&bare, None, "", &[]));
        assert!(changes(&bare, None, "new", &[]));
        let MessageType::Image(mut image) = bare else {
            unreachable!();
        };
        image.filename = Some(std::mem::replace(&mut image.body, "a **cat**".into()));
        image.formatted = FormattedBody::markdown("a **cat**");
        let captioned = MessageType::Image(image);
        assert!(!changes(&captioned, None, "a cat", &[]));
        assert!(!changes(&captioned, None, "a **cat**", &[]));
        assert!(changes(&captioned, None, "a dog", &[]));
        assert!(changes(&captioned, None, "", &[]));
    }
}
