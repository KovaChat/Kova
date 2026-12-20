use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        OwnedRoomAliasId, RoomAliasId,
        api::client::room::{Visibility, aliases},
        events::{StateEventType, room::canonical_alias::RoomCanonicalAliasEventContent},
    },
};

use crate::{
    Error, room_state,
    server::{joined_room, power_levels},
};

const LOAD_ACTION: &str = "load the addresses";
const ADD_ACTION: &str = "add the address";
const REMOVE_ACTION: &str = "remove the address";
const MAIN_ACTION: &str = "change the main address";
const LIST_ACTION: &str = "change the room directory";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Addresses {
    pub main: Option<Arc<str>>,
    pub other: Vec<Arc<str>>,
    pub listed: bool,
    pub can_edit: bool,
}

pub(super) async fn load(client: &Client, room_id: &str) -> Result<Addresses, Error> {
    let room = joined_room(client, room_id, LOAD_ACTION)?;
    let local = client
        .send(aliases::v3::Request::new(room.room_id().to_owned()))
        .await
        .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?
        .aliases;
    let (main, mut other) = published(client, &room, LOAD_ACTION).await?;
    for alias in local {
        if !other.contains(&alias) {
            other.push(alias);
        }
    }
    other.retain(|alias| Some(alias) != main.as_ref());
    let levels = power_levels(&room, LOAD_ACTION).await?;
    let own = client.user_id().expect("session is logged in");
    Ok(Addresses {
        main: main.map(|alias| alias.as_str().into()),
        other: other.iter().map(|alias| alias.as_str().into()).collect(),
        listed: room
            .privacy_settings()
            .get_room_visibility()
            .await
            .is_ok_and(|visibility| visibility == Visibility::Public),
        can_edit: levels.user_can_send_state(own, StateEventType::RoomCanonicalAlias),
    })
}

pub(super) async fn add(client: &Client, room_id: &str, name: &str) -> Result<(), Error> {
    let room = joined_room(client, room_id, ADD_ACTION)?;
    let server = client
        .user_id()
        .expect("session is logged in")
        .server_name();
    let alias = full_alias(name, server.as_str()).ok_or(Error::Refused {
        action: ADD_ACTION,
        reason: "Use letters, numbers and dashes, without spaces.",
    })?;
    client
        .create_room_alias(&alias, room.room_id())
        .await
        .map_err(|error| Error::matrix(ADD_ACTION)(&error))?;
    let (main, other) = published(client, &room, ADD_ACTION).await?;
    if main.is_none() {
        publish(&room, Some(alias), other).await?;
    }
    Ok(())
}

pub(super) async fn remove(client: &Client, room_id: &str, address: &str) -> Result<(), Error> {
    let room = joined_room(client, room_id, REMOVE_ACTION)?;
    let alias =
        RoomAliasId::parse(address).map_err(|error| Error::matrix(REMOVE_ACTION)(&error))?;
    let (main, mut other) = published(client, &room, REMOVE_ACTION).await?;
    let listed = main.as_ref() == Some(&alias) || other.contains(&alias);
    if listed {
        other.retain(|known| *known != alias);
        publish(&room, main.filter(|main| *main != alias), other).await?;
    }
    client
        .remove_room_alias(&alias)
        .await
        .map_err(|error| Error::matrix(REMOVE_ACTION)(&error))
}

pub(super) async fn set_main(
    client: &Client,
    room_id: &str,
    address: Option<&str>,
) -> Result<(), Error> {
    let room = joined_room(client, room_id, MAIN_ACTION)?;
    let main = address
        .map(RoomAliasId::parse)
        .transpose()
        .map_err(|error| Error::matrix(MAIN_ACTION)(&error))?;
    let (previous, mut other) = published(client, &room, MAIN_ACTION).await?;
    other.extend(previous);
    other.retain(|alias| Some(alias) != main.as_ref());
    publish(&room, main, other).await
}

pub(super) async fn set_visibility(
    client: &Client,
    room_id: &str,
    visibility: Visibility,
) -> Result<(), Error> {
    joined_room(client, room_id, LIST_ACTION)?
        .privacy_settings()
        .update_room_visibility(visibility)
        .await
        .map_err(|error| Error::matrix(LIST_ACTION)(&error))
}

async fn published(
    client: &Client,
    room: &matrix_sdk::Room,
    action: &'static str,
) -> Result<(Option<OwnedRoomAliasId>, Vec<OwnedRoomAliasId>), Error> {
    let content: Option<RoomCanonicalAliasEventContent> =
        room_state::event_content(client, room.room_id(), StateEventType::RoomCanonicalAlias)
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    Ok(content
        .map(|content| (content.alias, content.alt_aliases))
        .unwrap_or_default())
}

async fn publish(
    room: &matrix_sdk::Room,
    main: Option<OwnedRoomAliasId>,
    other: Vec<OwnedRoomAliasId>,
) -> Result<(), Error> {
    room.privacy_settings()
        .update_canonical_alias(main, other)
        .await
        .map_err(|error| Error::matrix(MAIN_ACTION)(&error))
}

fn full_alias(name: &str, server: &str) -> Option<OwnedRoomAliasId> {
    let name = name.trim().trim_start_matches('#');
    let local = name.split(':').next().unwrap_or_default();
    if local.is_empty() || local.contains(char::is_whitespace) {
        return None;
    }
    RoomAliasId::parse(format!("#{local}:{server}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_become_full_addresses_on_the_own_homeserver() {
        let alias = |name| full_alias(name, "x.org").map(|alias| alias.to_string());
        assert_eq!(alias(" general "), Some("#general:x.org".into()));
        assert_eq!(alias("#general:other.org"), Some("#general:x.org".into()));
        assert_eq!(alias("two words"), None);
        assert_eq!(alias("#"), None);
    }
}
