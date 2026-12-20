use matrix_sdk::{
    Client, HttpError,
    ruma::{
        OwnedRoomId, RoomId, UInt,
        api::{
            client::{
                filter::{FilterDefinition, RoomEventFilter},
                state::get_state_event_for_key,
                sync::sync_events::v3::{Filter, Request, State},
            },
            error::ErrorKind,
        },
        events::{AnySyncStateEvent, StateEventType},
        presence::PresenceState,
        serde::Raw,
    },
};
use serde::de::DeserializeOwned;

use crate::clock;

pub(crate) type StateEvents = Vec<Raw<AnySyncStateEvent>>;

pub(crate) async fn events_of_types(
    client: &Client,
    room_id: &RoomId,
    types: &[&str],
) -> Result<StateEvents, HttpError> {
    let rooms = events_by_room(client, Some(room_id), types).await?;
    Ok(rooms
        .into_iter()
        .filter(|(id, _)| id == room_id)
        .flat_map(|(_, events)| events)
        .collect())
}

pub(crate) async fn events_by_room(
    client: &Client,
    only: Option<&RoomId>,
    types: &[&str],
) -> Result<Vec<(OwnedRoomId, StateEvents)>, HttpError> {
    let mut filter = FilterDefinition::ignore_all();
    filter.room.rooms = only.map(|room_id| vec![OwnedRoomId::from(room_id)]);
    filter.room.account_data = RoomEventFilter::ignore_all();
    filter.room.ephemeral = RoomEventFilter::ignore_all();
    filter.room.state = RoomEventFilter::default();
    filter.room.state.types = Some(types.iter().map(ToString::to_string).collect());
    filter.room.timeline.limit = Some(UInt::MIN);
    let unique_so_servers_answer_fresh = clock::now_ms().to_string();
    filter.presence.not_types = vec![unique_so_servers_answer_fresh];
    let mut request = Request::new();
    request.filter = Some(Filter::FilterDefinition(filter));
    request.set_presence = PresenceState::Offline;
    let response = client.send(request).await?;
    Ok(response
        .rooms
        .join
        .into_iter()
        .map(|(id, room)| match room.state {
            State::Before(state) | State::After(state) => (id, state.events),
            _ => (id, Vec::new()),
        })
        .collect())
}

pub(crate) async fn event_content<T: DeserializeOwned>(
    client: &Client,
    room_id: &RoomId,
    event_type: StateEventType,
) -> Result<Option<T>, HttpError> {
    event_content_at(client, room_id, event_type, "").await
}

pub(crate) async fn event_content_at<T: DeserializeOwned>(
    client: &Client,
    room_id: &RoomId,
    event_type: StateEventType,
    state_key: &str,
) -> Result<Option<T>, HttpError> {
    let request = get_state_event_for_key::v3::Request::new(
        room_id.to_owned(),
        event_type,
        state_key.to_owned(),
    );
    match client.send(request).await {
        Ok(response) => Ok(serde_json::from_str(response.event_or_content.get()).ok()),
        Err(error) if matches!(error.client_api_error_kind(), Some(ErrorKind::NotFound)) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
