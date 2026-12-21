use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        OwnedRoomId, OwnedUserId, RoomId, UInt, UserId,
        api::{
            Direction,
            client::{filter::RoomEventFilter, message::get_message_events},
        },
        events::{
            AnyMessageLikeEvent, AnyStateEvent, AnyTimelineEvent, MessageLikeEvent, StateEvent,
            room::message::Relation,
        },
        serde::Raw,
    },
};
use matrix_sdk_ui::timeline::TimelineEventItemId;
use rustc_hash::FxHashMap;

use crate::one_line::name_or;
use crate::{
    Error, MediaRef, MediaVisibility, Message, MessageId, SendState, avatar,
    media_previews::Curtain, timeline_item,
};

const ACTION: &str = "look into the room";
const PAGE_SIZE: u32 = 40;

#[derive(Clone, Debug)]
pub struct PeekPage {
    pub messages: Vec<Message>,
    pub older: Option<Arc<str>>,
}

pub(super) async fn load(
    client: &Client,
    room_id: &str,
    from: Option<&str>,
) -> Result<PeekPage, Error> {
    let room_id: OwnedRoomId =
        RoomId::parse(room_id).map_err(|error| Error::matrix(ACTION)(&error))?;
    let known_id = room_id.clone();
    let mut request = get_message_events::v3::Request::new(room_id, Direction::Backward);
    request.from = from.map(str::to_owned);
    request.limit = UInt::from(PAGE_SIZE);
    request.filter = RoomEventFilter::with_lazy_loading();
    let response = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?;
    let mut people: FxHashMap<OwnedUserId, (Option<String>, Option<MediaRef>)> =
        FxHashMap::default();
    for event in response
        .state
        .iter()
        .filter_map(|raw| raw.deserialize().ok())
    {
        if let AnyStateEvent::RoomMember(StateEvent::Original(member)) = event {
            people.insert(
                member.state_key,
                (
                    member.content.displayname,
                    avatar::media_ref(member.content.avatar_url.as_deref()),
                ),
            );
        }
    }
    let own = client.user_id().expect("session is logged in");
    let curtain = Curtain::for_stranger(own.to_owned(), client.get_room(&known_id));
    let messages = response
        .chunk
        .iter()
        .rev()
        .filter_map(|raw| {
            let mut message = message(raw, &people, own)?;
            curtain.draw(&mut message);
            if message.media == MediaVisibility::Hidden {
                message.sender_avatar = None;
            }
            Some(message)
        })
        .collect();
    Ok(PeekPage {
        messages,
        older: response.end.map(Arc::from),
    })
}

fn message(
    raw: &Raw<AnyTimelineEvent>,
    people: &FxHashMap<OwnedUserId, (Option<String>, Option<MediaRef>)>,
    own: &UserId,
) -> Option<Message> {
    let event = raw.deserialize().ok()?;
    let AnyTimelineEvent::MessageLike(AnyMessageLikeEvent::RoomMessage(
        MessageLikeEvent::Original(event),
    )) = &event
    else {
        return None;
    };
    if matches!(event.content.relates_to, Some(Relation::Replacement(_))) {
        return None;
    }
    let (name, avatar) = people.get(&event.sender).cloned().unwrap_or_default();
    let sender_id: Arc<str> = event.sender.as_str().into();
    let body = timeline_item::body(&event.content.msgtype, event.content.body());
    Some(Message {
        id: MessageId(TimelineEventItemId::EventId(event.event_id.clone())),
        sender_name: name_or(name.as_deref().unwrap_or_default(), &sender_id),
        sender_id,
        sender_avatar: avatar,
        timestamp_ms: event.origin_server_ts.get().into(),
        links: timeline_item::preview_links(&body, Some(raw)),
        body,
        edited: false,
        own: event.sender == own,
        mentions_me: false,
        state: SendState::Sent,
        failure: None,
        upload_percent: None,
        warning: None,
        editable: false,
        notice: false,
        forwarded: None,
        reply: None,
        reactions: Vec::new(),
        thread: None,
        read_by: Vec::new(),
        media: MediaVisibility::None,
        album: None,
        album_mark: None,
    })
}
