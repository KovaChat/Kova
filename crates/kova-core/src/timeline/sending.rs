use std::{future::Future, sync::Arc};

use matrix_sdk::{
    room::edit::EditedContent,
    ruma::{
        OwnedRoomId,
        events::{
            Mentions,
            room::message::{
                EmoteMessageEventContent, MessageType, RoomMessageEventContent,
                RoomMessageEventContentWithoutRelation,
            },
        },
    },
};
use matrix_sdk_ui::timeline::{Timeline, TimelineEventItemId};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Emoji, Error, Event, Mention, MessageId, PersonalDataChoice, PickedFile, Sticker,
    albums::{self, AlbumMark},
    emoji::{self, PackLoader, stickers},
    media, mentions, threads,
};

use super::{
    OpenRoom, SEND_ACTION, UPLOAD_ACTION,
    edits::{self, Edit},
    event_id, report,
};

const SHORTCODE_FIELDS: [&str; 2] = ["shortcode", "com.beeper.reaction.shortcode"];

pub(crate) async fn send_message(
    timeline: Arc<Timeline>,
    packs: PackLoader,
    body: String,
    reply_to: Option<MessageId>,
    mentions: Vec<Mention>,
) -> Result<(), matrix_sdk_ui::timeline::Error> {
    let (message, mentions) = compose(&timeline, &packs, &body, &mentions).await;
    match reply_to.and_then(event_id) {
        Some(event_id) => timeline
            .send_reply(
                RoomMessageEventContentWithoutRelation::new(message).add_mentions(mentions),
                event_id,
            )
            .await
            .map(drop),
        None => timeline
            .send(
                RoomMessageEventContent::new(message)
                    .add_mentions(mentions)
                    .into(),
            )
            .await
            .map(drop),
    }
}

async fn compose(
    timeline: &Timeline,
    packs: &PackLoader,
    body: &str,
    mentions: &[Mention],
) -> (MessageType, Mentions) {
    let loaded = if emoji::has_custom_candidates(body) {
        packs.room_packs(timeline.room().room_id()).await.ok()
    } else {
        None
    };
    let (plain, marked) =
        emoji::mark_emoticons(body, loaded.as_ref().map_or(&[], |loaded| &loaded.packs));
    let client = timeline.room().client();
    let via = client.user_id().map(|user| user.server_name().to_owned());
    let linked = mentions::link(plain, marked, mentions, |room_id| {
        let alias = OwnedRoomId::try_from(room_id)
            .ok()
            .and_then(|room_id| client.get_room(&room_id))
            .and_then(|room| room.canonical_alias());
        match alias {
            Some(alias) => mentions::room_link(alias.as_str(), None),
            None => mentions::room_link(room_id, via.as_ref().map(|via| via.as_str())),
        }
    });
    (emoji::message(linked.plain, linked.marked), linked.mentions)
}

fn emote(message: MessageType) -> MessageType {
    let MessageType::Text(text) = message else {
        return message;
    };
    MessageType::Emote(match text.formatted {
        Some(formatted) => EmoteMessageEventContent::html(text.body, formatted.body),
        None => EmoteMessageEventContent::plain(text.body),
    })
}

pub(crate) async fn upload(
    timeline: Arc<Timeline>,
    packs: PackLoader,
    file: PickedFile,
    choice: Option<PersonalDataChoice>,
    caption: Option<String>,
    mentions: Vec<Mention>,
    mark: Option<AlbumMark>,
) -> Result<(), Error> {
    let caption = match caption.filter(|caption| !caption.trim().is_empty()) {
        Some(caption) => match compose(&timeline, &packs, &caption, &mentions).await {
            (MessageType::Text(text), mentions) => Some((text, mentions)),
            _ => None,
        },
        None => None,
    };
    media::upload(&timeline, file, choice, caption, mark).await
}

fn reaction_extra(emoji: &Emoji) -> Option<serde_json::Map<String, serde_json::Value>> {
    let shortcode = emoji
        .shortcode
        .as_deref()
        .filter(|_| emoji.media.is_some())?;
    let value = serde_json::Value::from(format!(":{shortcode}:"));
    Some(
        SHORTCODE_FIELDS
            .iter()
            .map(|field| (field.to_string(), value.clone()))
            .collect(),
    )
}

impl OpenRoom {
    pub fn send(
        &self,
        body: String,
        reply_to: Option<MessageId>,
        mentions: Vec<Mention>,
        events: &UnboundedSender<Event>,
    ) {
        let packs = self.packs.clone();
        self.queue(SEND_ACTION, events, move |timeline| {
            send_message(timeline, packs, body, reply_to, mentions)
        });
    }

    pub fn send_emote(&self, body: String, events: &UnboundedSender<Event>) {
        let packs = self.packs.clone();
        self.queue(SEND_ACTION, events, move |timeline| async move {
            let (message, mentions) = compose(&timeline, &packs, &body, &[]).await;
            timeline
                .send(
                    RoomMessageEventContent::new(emote(message))
                        .add_mentions(mentions)
                        .into(),
                )
                .await
                .map(drop)
        });
    }

    pub fn send_sticker(&self, sticker: Sticker, events: &UnboundedSender<Event>) {
        self.queue("send the sticker", events, move |timeline| async move {
            timeline
                .send(stickers::content(&sticker).into())
                .await
                .map(drop)
        });
    }

    pub fn edit(
        &self,
        id: MessageId,
        body: String,
        drafted: Vec<Mention>,
        events: &UnboundedSender<Event>,
    ) {
        let packs = self.packs.clone();
        let thread = self.threads.timeline();
        self.spawn("edit the message", events, move |timeline| async move {
            let timeline = threads::owner(timeline, thread, &id).await;
            let (message, mentions) = compose(&timeline, &packs, &body, &drafted).await;
            let MessageType::Text(text) = message else {
                return Ok(());
            };
            let item = edits::find(&timeline, &id).await;
            let original = item.as_ref().and_then(|item| item.content().as_message());
            let edit = Edit {
                typed: &body,
                drafted: &drafted,
                body: &text.body,
                formatted: text.formatted.as_ref(),
                mentions: &mentions,
            };
            if original
                .is_some_and(|original| !edit.changes(original.msgtype(), original.mentions()))
            {
                return Ok(());
            }
            let content = if original.is_some_and(|original| edits::is_media(original.msgtype())) {
                EditedContent::MediaCaption {
                    caption: Some(text.body).filter(|caption| !caption.trim().is_empty()),
                    formatted_caption: text.formatted,
                    mentions: Some(mentions),
                }
            } else {
                EditedContent::RoomMessage(
                    RoomMessageEventContentWithoutRelation::new(MessageType::Text(text))
                        .add_mentions(mentions),
                )
            };
            timeline.edit(&id.0, content).await
        });
    }

    pub fn upload(
        &self,
        file: PickedFile,
        choice: Option<PersonalDataChoice>,
        caption: Option<String>,
        mentions: Vec<Mention>,
        events: &UnboundedSender<Event>,
    ) {
        let packs = self.packs.clone();
        self.queue(UPLOAD_ACTION, events, move |timeline| {
            upload(timeline, packs, file, choice, caption, mentions, None)
        });
    }

    pub fn upload_files(
        &self,
        files: Vec<PickedFile>,
        choice: Option<PersonalDataChoice>,
        events: &UnboundedSender<Event>,
    ) {
        let marks = albums::marks(&files);
        for (file, mark) in files.into_iter().zip(marks) {
            let packs = self.packs.clone();
            self.queue(UPLOAD_ACTION, events, move |timeline| {
                upload(timeline, packs, file, choice, None, Vec::new(), mark)
            });
        }
    }

    pub fn forward(&self, id: MessageId, target: Arc<str>, events: &UnboundedSender<Event>) {
        let thread = self.threads.timeline();
        let sender = events.clone();
        self.spawn("forward the message", events, move |timeline| async move {
            let timeline = threads::owner(timeline, thread, &id).await;
            crate::forward::forward(timeline, id, target, sender).await
        });
    }

    pub fn poll(&self, command: crate::PollCommand, events: &UnboundedSender<Event>) {
        let thread = self.threads.timeline();
        self.spawn("update the poll", events, move |timeline| async move {
            let timeline = match command.message() {
                Some(id) => threads::owner(timeline, thread, id).await,
                None => timeline,
            };
            crate::polls::send(&timeline, command).await
        });
    }

    pub fn react(&self, id: MessageId, emoji: Emoji, events: &UnboundedSender<Event>) {
        let thread = self.threads.timeline();
        self.spawn("react to the message", events, move |timeline| async move {
            let timeline = threads::owner(timeline, thread, &id).await;
            if let TimelineEventItemId::EventId(event_id) = &id.0
                && timeline
                    .item_by_event_id(event_id)
                    .await
                    .is_some_and(|item| item.content().is_redacted())
            {
                return Ok(());
            }
            timeline
                .toggle_reaction_with_extra_content(&id.0, &emoji.key, reaction_extra(&emoji))
                .await
                .map(drop)
        });
    }

    pub fn redact(&self, id: MessageId, reason: Option<String>, events: &UnboundedSender<Event>) {
        let thread = self.threads.timeline();
        self.spawn("delete the message", events, move |timeline| async move {
            let timeline = threads::owner(timeline, thread, &id).await;
            timeline.redact(&id.0, reason.as_deref()).await
        });
    }

    fn queue<F, E>(
        &self,
        action: &'static str,
        events: &UnboundedSender<Event>,
        work: impl FnOnce(Arc<Timeline>) -> F,
    ) where
        F: Future<Output = Result<(), E>> + matrix_sdk::SendOutsideWasm + 'static,
        E: std::error::Error + 'static,
    {
        self.outbox
            .push(report(work(self.timeline.clone()), action, events.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_reactions_carry_their_shortcode_in_both_fields() {
        let custom = Emoji::from_key("mxc://localhost/blob", Some("blob"));
        let extra = reaction_extra(&custom).unwrap();
        for field in SHORTCODE_FIELDS {
            assert_eq!(extra[field], ":blob:");
        }
        assert!(reaction_extra(&Emoji::from_key("\u{1f44d}", None)).is_none());
    }
}
