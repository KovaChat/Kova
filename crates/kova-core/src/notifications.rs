mod invites;

use std::{collections::VecDeque, sync::Arc, time::Duration};

use futures_util::future;
use matrix_sdk::{
    Client, Room,
    deserialized_responses::RawAnySyncOrStrippedTimelineEvent,
    ruma::{
        MilliSecondsSinceUnixEpoch, OwnedEventId, OwnedMxcUri, UserId,
        api::client::state::get_state_event_for_key,
        events::{
            AnySyncMessageLikeEvent, AnySyncTimelineEvent, StateEventType, SyncMessageLikeEvent,
            room::{
                encrypted::OriginalSyncRoomEncryptedEvent,
                member::RoomMemberEventContent,
                message::{MessageType, Relation},
            },
        },
        push::Action,
        serde::Raw,
    },
    serde_helpers::extract_thread_root,
    sync::Notification,
};
use tokio::sync::{Mutex, mpsc::UnboundedSender};

#[cfg(feature = "mobile")]
use crate::quiet::Computers;
use crate::{
    Event, avatar,
    gallery::is_gallery,
    one_line::{member_name, name_or, room_name},
    profile::OwnStatus,
    rich_text::without_small_marks,
    thread_mentions::ThreadMentions,
    timeline_item::VERIFICATION_REQUEST,
};

type Seen = Arc<Mutex<VecDeque<OwnedEventId>>>;

const AVATAR_SIZE: u32 = 96;
const DECRYPT_ATTEMPTS: u32 = 5;
const DECRYPT_RETRY: Duration = Duration::from_secs(1);
const ENCRYPTED_TYPE: &str = "m.room.encrypted";
pub(crate) const ENCRYPTED_BODY: &str = "Sent an encrypted message";
const REMEMBERED_EVENTS: usize = 512;

#[derive(Clone)]
pub(crate) struct Notifier {
    status: OwnStatus,
    mentions: ThreadMentions,
    seen: Seen,
    started: MilliSecondsSinceUnixEpoch,
    events: UnboundedSender<Event>,
    #[cfg(feature = "mobile")]
    computers: Computers,
}

pub(crate) async fn register(client: &Client, notifier: Notifier) {
    let late = notifier.clone();
    client.add_event_handler(
        move |raw: Raw<OriginalSyncRoomEncryptedEvent>, room: Room, client: Client| {
            let notifier = late.clone();
            async move {
                let raw = raw.cast_unchecked();
                if notifier.is_new(&raw) {
                    kova_platform::task::spawn(notifier.post_late(client, room, raw));
                }
            }
        },
    );
    client
        .register_notification_handler(
            move |notification: Notification, room: Room, client: Client| {
                let notifier = notifier.clone();
                async move {
                    let RawAnySyncOrStrippedTimelineEvent::Sync(raw) = notification.event else {
                        if notifies(&notification.actions) {
                            kova_platform::task::spawn(invites::post(notifier, client, room));
                        }
                        return;
                    };
                    if notifies(&notification.actions)
                        && notifier.is_new(&raw)
                        && notifier.remember(&raw).await
                    {
                        kova_platform::task::spawn(notifier.post(
                            client,
                            room,
                            raw,
                            notification.actions,
                        ));
                    }
                }
            },
        )
        .await;
}

impl Notifier {
    pub fn new(
        #[cfg(feature = "mobile")] client: &Client,
        status: OwnStatus,
        mentions: ThreadMentions,
        events: UnboundedSender<Event>,
    ) -> Self {
        Self {
            status,
            mentions,
            seen: Arc::new(Mutex::new(VecDeque::with_capacity(REMEMBERED_EVENTS))),
            started: MilliSecondsSinceUnixEpoch::now(),
            events,
            #[cfg(feature = "mobile")]
            computers: Computers::start(client),
        }
    }

    #[cfg(feature = "mobile")]
    async fn is_quiet(&self) -> bool {
        self.computers.are_in_use().await
    }

    #[cfg(not(feature = "mobile"))]
    async fn is_quiet(&self) -> bool {
        false
    }

    #[cfg(feature = "mobile")]
    pub async fn post_once(
        self,
        client: Client,
        room: Room,
        raw: Raw<AnySyncTimelineEvent>,
        actions: Vec<Action>,
    ) {
        if notifies(&actions) && self.remember(&raw).await {
            self.post(client, room, raw, actions).await;
        }
    }

    fn is_new(&self, raw: &Raw<AnySyncTimelineEvent>) -> bool {
        let sent = raw.get_field::<MilliSecondsSinceUnixEpoch>("origin_server_ts");
        matches!(sent, Ok(Some(sent)) if sent >= self.started)
    }

    async fn remember(&self, raw: &Raw<AnySyncTimelineEvent>) -> bool {
        match raw.get_field::<OwnedEventId>("event_id") {
            Ok(Some(event_id)) => {
                remember(&mut *self.seen.lock().await, event_id, REMEMBERED_EVENTS)
            }
            _ => false,
        }
    }

    async fn post_late(self, client: Client, room: Room, raw: Raw<AnySyncTimelineEvent>) {
        if let Some((decrypted, actions)) = decrypt(&room, &raw).await
            && notifies(&actions)
            && self.remember(&raw).await
        {
            self.post(client, room, decrypted, actions).await;
        }
    }

    async fn post(
        self,
        client: Client,
        room: Room,
        raw: Raw<AnySyncTimelineEvent>,
        actions: Vec<Action>,
    ) {
        let (event, actions) = if is_encrypted(&raw) {
            match decrypt(&room, &raw).await {
                Some((raw, actions)) => (raw.deserialize().ok(), actions),
                None => (None, actions),
            }
        } else {
            (raw.deserialize().ok(), actions)
        };
        if !notifies(&actions) {
            return;
        }
        let (sender, body) = match &event {
            Some(AnySyncTimelineEvent::MessageLike(event)) => match body(event) {
                Some(body) => (event.sender().to_owned(), body),
                None => return,
            },
            Some(AnySyncTimelineEvent::State(_)) => return,
            None => match raw.get_field("sender").ok().flatten() {
                Some(sender) if is_encrypted(&raw) => (sender, ENCRYPTED_BODY.into()),
                _ => return,
            },
        };
        if client.user_id() == Some(&*sender) {
            return;
        }
        let root = extract_thread_root(&raw);
        let thread_id = root.as_ref().map(|root| Arc::from(root.as_str()));
        if actions.iter().any(Action::is_highlight)
            && let Some(root) = root
            && let Ok(Some(event_id)) = raw.get_field("event_id")
            && let Ok(Some(sent)) = raw.get_field("origin_server_ts")
        {
            let room_id = room.room_id().to_owned();
            self.mentions.add(room_id, root, event_id, sent);
        }
        if self.status.do_not_disturb() {
            return;
        }
        let (quiet, (sender_name, sender_avatar)) =
            future::join(self.is_quiet(), sender_profile(&room, &sender)).await;
        let direct = room.is_direct().await.unwrap_or(false);
        let picture = room.avatar_url().filter(|_| !direct).or(sender_avatar);
        let _ = self.events.send(Event::Notification {
            direct,
            room_id: room.room_id().as_str().into(),
            sender_id: sender.as_str().into(),
            sender_name,
            room_name: room_name(&room),
            body,
            avatar: load_avatar(&client, picture).await,
            thread_id,
            quiet,
            invite: false,
        });
    }
}

#[cfg(feature = "mobile")]
pub(crate) async fn readable(
    room: &Room,
    event: matrix_sdk::deserialized_responses::TimelineEvent,
) -> (Raw<AnySyncTimelineEvent>, Vec<Action>) {
    let actions = event.push_actions().map(<[Action]>::to_vec);
    let raw = event.into_raw();
    let decrypted = if is_encrypted(&raw) {
        decrypt(room, &raw).await
    } else {
        None
    };
    decrypted.unwrap_or((raw, actions.unwrap_or_default()))
}

fn remember<T: PartialEq>(seen: &mut VecDeque<T>, id: T, capacity: usize) -> bool {
    if seen.contains(&id) {
        return false;
    }
    if seen.len() == capacity {
        seen.pop_front();
    }
    seen.push_back(id);
    true
}

async fn sender_profile(room: &Room, sender: &UserId) -> (Arc<str>, Option<OwnedMxcUri>) {
    if let Ok(Some(member)) = room.get_member_no_sync(sender).await {
        let avatar = member.avatar_url().map(ToOwned::to_owned);
        return (member_name(&member), avatar);
    }
    let request = get_state_event_for_key::v3::Request::new(
        room.room_id().to_owned(),
        StateEventType::RoomMember,
        sender.to_string(),
    );
    let content = room.client().send(request).await.ok().and_then(|response| {
        serde_json::from_str::<RoomMemberEventContent>(response.event_or_content.get()).ok()
    });
    let (name, avatar) = content.map_or((None, None), |c| (c.displayname, c.avatar_url));
    (name_or(&name.unwrap_or_default(), sender.as_str()), avatar)
}

fn notifies(actions: &[Action]) -> bool {
    actions.iter().any(Action::should_notify)
}

pub(crate) fn is_encrypted(raw: &Raw<AnySyncTimelineEvent>) -> bool {
    raw.get_field::<&str>("type").ok().flatten() == Some(ENCRYPTED_TYPE)
}

async fn decrypt(
    room: &Room,
    raw: &Raw<AnySyncTimelineEvent>,
) -> Option<(Raw<AnySyncTimelineEvent>, Vec<Action>)> {
    let encrypted: &Raw<OriginalSyncRoomEncryptedEvent> = raw.cast_ref_unchecked();
    let context = room.push_context().await.ok().flatten();
    for attempt in 0..DECRYPT_ATTEMPTS {
        if attempt > 0 {
            kova_platform::time::sleep(DECRYPT_RETRY).await;
        }
        if let Ok(event) = room.decrypt_event(encrypted, context.as_ref()).await
            && !event.kind.is_utd()
        {
            let actions = event.push_actions().map(<[Action]>::to_vec);
            return Some((event.into_raw(), actions.unwrap_or_default()));
        }
    }
    None
}

pub(crate) fn text(event: &AnySyncTimelineEvent) -> Option<Arc<str>> {
    match event {
        AnySyncTimelineEvent::MessageLike(event) => body(event),
        AnySyncTimelineEvent::State(_) => None,
    }
}

fn body(event: &AnySyncMessageLikeEvent) -> Option<Arc<str>> {
    match event {
        AnySyncMessageLikeEvent::RoomMessage(SyncMessageLikeEvent::Original(message)) => {
            if matches!(message.content.relates_to, Some(Relation::Replacement(_))) {
                return None;
            }
            Some(words(&message.content.msgtype))
        }
        AnySyncMessageLikeEvent::Sticker(SyncMessageLikeEvent::Original(_)) => {
            Some("Sent a sticker".into())
        }
        _ => None,
    }
}

fn words(message: &MessageType) -> Arc<str> {
    match message {
        MessageType::Image(_) => "Sent an image".into(),
        MessageType::Video(_) => "Sent a video".into(),
        MessageType::Audio(_) => "Sent an audio file".into(),
        MessageType::File(_) => "Sent a file".into(),
        MessageType::VerificationRequest(_) => VERIFICATION_REQUEST.into(),
        other if is_gallery(other) && other.body().trim().is_empty() => "Sent an album".into(),
        other => without_small_marks(other.body()).into(),
    }
}

pub(crate) fn edited(raw: &Raw<AnySyncTimelineEvent>) -> Option<(OwnedEventId, Arc<str>)> {
    let AnySyncTimelineEvent::MessageLike(AnySyncMessageLikeEvent::RoomMessage(
        SyncMessageLikeEvent::Original(message),
    )) = raw.deserialize().ok()?
    else {
        return None;
    };
    match message.content.relates_to? {
        Relation::Replacement(edit) => Some((edit.event_id, words(&edit.new_content.msgtype))),
        _ => None,
    }
}

async fn load_avatar(
    client: &Client,
    picture: Option<OwnedMxcUri>,
) -> Option<(Arc<str>, Arc<[u8]>)> {
    let media = avatar::media_ref(picture.as_deref())?;
    let bytes = avatar::thumbnail(client, &media, AVATAR_SIZE)
        .await
        .ok()
        .flatten()?;
    Some((media.key, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_notify_once_while_they_are_remembered() {
        let mut seen = VecDeque::new();
        assert!(remember(&mut seen, 1, 2));
        assert!(!remember(&mut seen, 1, 2));
        assert!(remember(&mut seen, 2, 2));
        assert!(remember(&mut seen, 3, 2));
        assert!(remember(&mut seen, 1, 2));
        assert_eq!(seen, [3, 1]);
    }
}
