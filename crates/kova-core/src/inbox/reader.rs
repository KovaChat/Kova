use std::sync::Arc;

use futures_util::future;
use matrix_sdk::{
    Client, Room, RoomState,
    deserialized_responses::TimelineEvent,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedEventId, OwnedMxcUri, OwnedRoomId, OwnedUserId, UInt,
        UserId,
        api::client::push::get_notifications::v3::{Notification, Request, Response},
        events::{AnySyncTimelineEvent, room::encrypted::OriginalSyncRoomEncryptedEvent},
        push::{Action, PushConditionRoomCtx, Ruleset},
        serde::Raw,
    },
    serde_helpers::extract_thread_root,
};
use rustc_hash::FxHashMap;

use super::{InboxEntry, InboxReason, reason};
use crate::{
    Error, MediaRef, avatar, notifications,
    one_line::{member_name, name_or, room_name},
    revisions,
};

const ACTION: &str = "load your notifications";
const ENCRYPTED_TYPE: &str = "m.room.encrypted";

type People = FxHashMap<OwnedUserId, (Arc<str>, Option<MediaRef>)>;

pub(super) struct Message {
    pub room: Room,
    pub event_id: OwnedEventId,
    pub raw: Raw<AnySyncTimelineEvent>,
    pub actions: Vec<Action>,
    pub sent_ms: u64,
    pub read: bool,
}

impl Message {
    pub fn notified(client: &Client, notification: Notification) -> Option<Self> {
        Some(Self {
            room: client
                .get_room(&notification.room_id)
                .filter(|room| room.state() == RoomState::Joined)?,
            event_id: notification.event.get_field("event_id").ok()??,
            raw: notification.event,
            actions: notification.actions,
            sent_ms: notification.ts.get().into(),
            read: notification.read,
        })
    }

    pub fn synced(room: &Room, event: &TimelineEvent) -> Option<Self> {
        let raw = event.raw().clone();
        let sent: MilliSecondsSinceUnixEpoch = raw.get_field("origin_server_ts").ok()??;
        Some(Self {
            room: room.clone(),
            event_id: event.event_id()?.to_owned(),
            actions: event.push_actions().unwrap_or_default().to_vec(),
            raw,
            sent_ms: sent.min(MilliSecondsSinceUnixEpoch::now()).get().into(),
            read: false,
        })
    }

    pub fn is_encrypted(&self) -> bool {
        self.raw.get_field::<&str>("type").ok().flatten() == Some(ENCRYPTED_TYPE)
    }

    pub fn notifies(&self) -> bool {
        self.actions.iter().any(Action::should_notify)
    }

    pub async fn unlock(&mut self) -> Option<TimelineEvent> {
        let context = self.room.push_context().await.ok().flatten();
        let encrypted: &Raw<OriginalSyncRoomEncryptedEvent> = self.raw.cast_ref_unchecked();
        let event = self
            .room
            .decrypt_event(encrypted, context.as_ref())
            .await
            .ok()
            .filter(|event| !event.kind.is_utd())?;
        self.actions = event.push_actions().unwrap_or_default().to_vec();
        self.raw = event.raw().clone();
        Some(event)
    }
}

#[derive(Clone)]
struct Place {
    direct: bool,
    context: Option<PushConditionRoomCtx>,
}

pub(super) struct Reader {
    mentions_only: bool,
    rules: Ruleset,
    people: People,
    places: FxHashMap<OwnedRoomId, Place>,
}

struct Found {
    entry: InboxEntry,
    room: Room,
    event_id: OwnedEventId,
    replied: Option<OwnedEventId>,
}

pub(super) async fn fetch(
    client: &Client,
    from: Option<String>,
    limit: u32,
) -> Result<Response, Error> {
    let mut query = Request::new();
    query.limit = Some(UInt::from(limit));
    query.from = from;
    client
        .send(query)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))
}

impl Reader {
    pub async fn new(client: &Client, mentions_only: bool) -> Self {
        Self {
            mentions_only,
            rules: client.account().push_rules().await.unwrap_or_default(),
            people: People::default(),
            places: FxHashMap::default(),
        }
    }

    pub async fn read(&mut self, messages: &[Message]) -> Vec<InboxEntry> {
        let mut found = Vec::new();
        for message in messages {
            found.extend(self.find(message).await);
        }
        future::join_all(found.into_iter().map(finished)).await
    }

    async fn find(&mut self, message: &Message) -> Option<Found> {
        let room = &message.room;
        let event = (!message.is_encrypted()).then_some(&message.raw);
        let sender: OwnedUserId = message.raw.get_field("sender").ok()??;
        if sender == room.own_user_id() {
            return None;
        }
        let place = self.place(room).await;
        let mention = match (event, &place.context) {
            (Some(event), Some(context)) => reason::mention(event, &self.rules, context).await,
            _ => None,
        };
        let highlighted = message.actions.iter().any(Action::is_highlight);
        if self.mentions_only && mention.is_none() && !highlighted {
            return None;
        }
        let text = match event {
            Some(event) => notifications::text(&event.deserialize().ok()?)?,
            None if reason::is_edit(&message.raw) => return None,
            None => notifications::ENCRYPTED_BODY.into(),
        };
        let (name, avatar) = person(room, &sender, &mut self.people).await;
        Some(Found {
            entry: InboxEntry {
                room_id: room.room_id().as_str().into(),
                room_name: room_name(room),
                event_id: message.event_id.as_str().into(),
                thread_id: extract_thread_root(&message.raw).map(|root| root.as_str().into()),
                sender_id: sender.as_str().into(),
                sender_name: name,
                sender_avatar: avatar,
                text,
                timestamp_ms: message.sent_ms,
                reason: mention.unwrap_or(if place.direct {
                    InboxReason::Direct
                } else {
                    InboxReason::Message
                }),
                read: message.read,
            },
            room: room.clone(),
            event_id: message.event_id.clone(),
            replied: event.and_then(|event| reason::replied(event, room.own_user_id())),
        })
    }

    async fn place(&mut self, room: &Room) -> Place {
        if let Some(known) = self.places.get(room.room_id()) {
            return known.clone();
        }
        let place = Place {
            direct: room.is_direct().await.unwrap_or(false),
            context: room.push_condition_room_ctx().await.ok().flatten(),
        };
        self.places.insert(room.room_id().to_owned(), place.clone());
        place
    }
}

async fn finished(found: Found) -> InboxEntry {
    let mut entry = found.entry;
    if let Some(replied) = found.replied
        && let Ok(event) = found.room.load_or_fetch_event(&replied, None).await
        && event.sender().as_deref() == Some(found.room.own_user_id())
    {
        entry.reason = InboxReason::Reply;
    }
    if let Some(edit) = revisions::cached_edit(&found.room, &found.event_id).await
        && let Some((_, text)) = notifications::edited(edit.raw())
    {
        entry.text = text;
    }
    entry
}

pub(super) async fn edited(room: &Room, edit: &TimelineEvent) -> Option<(OwnedEventId, Arc<str>)> {
    let (target, text) = notifications::edited(edit.raw())?;
    let original = room.load_or_fetch_event(&target, None).await.ok()?;
    revisions::replaces(&original, edit).then_some((target, text))
}

async fn person(room: &Room, user: &UserId, people: &mut People) -> (Arc<str>, Option<MediaRef>) {
    if let Ok(Some(member)) = room.get_member_no_sync(user).await {
        return (member_name(&member), avatar::media_ref(member.avatar_url()));
    }
    if let Some(known) = people.get(user) {
        return known.clone();
    }
    let profile = room
        .client()
        .account()
        .fetch_user_profile_of(user)
        .await
        .ok();
    let text = |key: &str| {
        profile
            .as_ref()
            .and_then(|profile| profile.get(key)?.as_str().map(str::to_owned))
    };
    let name = name_or(&text("displayname").unwrap_or_default(), user.as_str());
    let avatar = text("avatar_url").map(OwnedMxcUri::from);
    let person = (name, avatar::media_ref(avatar.as_deref()));
    people.insert(user.to_owned(), person.clone());
    person
}
