use std::sync::Arc;

use futures_util::StreamExt;
use matrix_sdk::{Client, Room, RoomMemberships, ruma::UserId};
use matrix_sdk_base::{StateStore, crypto::CollectStrategy};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, one_line::member_name};

const EVERY_DEVICE_KEY: &[u8] = b"dev.kova.send_to_every_device";
const SAVE_ACTION: &str = "save the setting";
const CHECKED_MEMBERS: u64 = 50;

pub(crate) async fn strategy<S: StateStore>(store: &S) -> CollectStrategy {
    match store.get_custom_value(EVERY_DEVICE_KEY).await {
        Ok(Some(_)) => CollectStrategy::AllDevices,
        _ => CollectStrategy::IdentityBasedStrategy,
    }
}

pub(crate) async fn verified_only(client: &Client) -> bool {
    !matches!(
        client
            .state_store()
            .get_custom_value(EVERY_DEVICE_KEY)
            .await,
        Ok(Some(_))
    )
}

pub(crate) async fn set_verified_only(client: &Client, on: bool) -> Result<(), Error> {
    let store = client.state_store();
    let saved = if on {
        store.remove_custom_value(EVERY_DEVICE_KEY).await
    } else {
        store.set_custom_value(EVERY_DEVICE_KEY, vec![1]).await
    };
    saved
        .map(drop)
        .map_err(|error| Error::matrix(SAVE_ACTION)(&error))
}

pub(crate) async fn forward_excluded(
    room: Room,
    room_id: Arc<str>,
    events: UnboundedSender<Event>,
) {
    let client = room.client();
    if !verified_only(&client).await {
        return;
    }
    let Ok(changes) = client.encryption().devices_stream().await else {
        return;
    };
    let mut changes = std::pin::pin!(changes);
    let mut sent = Vec::new();
    loop {
        let users = excluded(&room).await;
        if users != sent {
            sent.clone_from(&users);
            let room_id = room_id.clone();
            if events.send(Event::Excluded { room_id, users }).is_err() {
                return;
            }
        }
        if changes.next().await.is_none() {
            return;
        }
    }
}

async fn excluded(room: &Room) -> Vec<(Arc<str>, Arc<str>)> {
    if !room.encryption_state().is_encrypted() || room.active_members_count() > CHECKED_MEMBERS {
        return Vec::new();
    }
    let Ok(members) = room.members_no_sync(RoomMemberships::ACTIVE).await else {
        return Vec::new();
    };
    let client = room.client();
    let mut users = Vec::new();
    for member in members {
        if member.user_id() != room.own_user_id() && has_unverified(&client, member.user_id()).await
        {
            users.push((member.user_id().as_str().into(), member_name(&member)));
        }
    }
    users
}

async fn has_unverified(client: &Client, user_id: &UserId) -> bool {
    client
        .encryption()
        .get_user_devices(user_id)
        .await
        .is_ok_and(|devices| {
            devices
                .devices()
                .any(|device| !device.is_deleted() && !device.is_cross_signed_by_owner())
        })
}

pub fn excluded_sentence(names: &[&str]) -> Option<String> {
    Some(match names {
        [] => return None,
        [one] => {
            format!("{one} has a device that can't read your messages, because it is not verified.")
        }
        [one, two] => format!(
            "{one} and {two} have devices that can't read your messages, because they are not verified."
        ),
        [one, others @ ..] => format!(
            "{one} and {} others have devices that can't read your messages, because they are not verified.",
            others.len()
        ),
    })
}

#[cfg(test)]
mod tests {
    use matrix_sdk_base::store::MemoryStore;

    use super::*;

    #[tokio::test]
    async fn only_verified_devices_get_messages_until_it_is_turned_off() {
        let store = MemoryStore::new();
        assert_eq!(
            strategy(&store).await,
            CollectStrategy::IdentityBasedStrategy
        );
        store
            .set_custom_value(EVERY_DEVICE_KEY, vec![1])
            .await
            .unwrap();
        assert_eq!(strategy(&store).await, CollectStrategy::AllDevices);
    }

    #[test]
    fn excluded_people_are_named_up_to_two() {
        assert_eq!(excluded_sentence(&[]), None);
        let starts = |names: &[&str], start| excluded_sentence(names).unwrap().starts_with(start);
        assert!(starts(&["Anna"], "Anna has a device"));
        assert!(starts(&["Anna", "Ben"], "Anna and Ben have devices"));
        assert!(starts(&["Anna", "Ben", "Cleo"], "Anna and 2 others have"));
    }
}
