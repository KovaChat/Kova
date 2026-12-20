use std::sync::Arc;

use matrix_sdk::ruma::OwnedDeviceId;
use matrix_sdk_ui::room_list_service::RoomListItem;

use super::{members::memberships, membership::Membership};
use crate::{Event, one_line::name_or};

const OWN_PREFIX: &str = "Kova on ";
const UNNAMED: &str = "another device";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallElsewhere {
    pub room_id: Arc<str>,
    pub device: Arc<str>,
}

pub(crate) async fn find(
    changed: &[&RoomListItem],
    known: &mut Option<CallElsewhere>,
) -> Option<Event> {
    let before = known.clone();
    for room in changed {
        let client = room.client();
        let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
            return None;
        };
        let memberships = memberships(room).await;
        if let Some(device) = other_device(&memberships, user_id.as_str(), device_id.as_str()) {
            let device = client
                .encryption()
                .get_device(user_id, &OwnedDeviceId::from(device))
                .await
                .ok()
                .flatten();
            let name = device.as_ref().and_then(|device| device.display_name());
            let name = name.map(|name| name.strip_prefix(OWN_PREFIX).unwrap_or(name));
            *known = Some(CallElsewhere {
                room_id: room.room_id().as_str().into(),
                device: name_or(name.unwrap_or_default(), UNNAMED),
            });
        } else if known
            .as_ref()
            .is_some_and(|known| *known.room_id == *room.room_id())
        {
            *known = None;
        }
    }
    (*known != before).then(|| Event::CallElsewhere(known.clone()))
}

fn other_device<'a>(
    memberships: &'a [Membership],
    user_id: &str,
    device_id: &str,
) -> Option<&'a str> {
    memberships
        .iter()
        .filter(|member| member.user_id == user_id && member.device_id != device_id)
        .max_by_key(|member| member.since)
        .map(|member| member.device_id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_that_joined_last_is_named() {
        let member = |user: &str, device: &str, since| Membership {
            user_id: user.into(),
            device_id: device.into(),
            member_id: device.into(),
            since,
            sticky: false,
        };
        let members = [
            member("@me", "HERE", 9),
            member("@me", "OLD", 1),
            member("@me", "PHONE", 5),
            member("@bob", "BOB", 7),
        ];
        assert_eq!(other_device(&members, "@me", "HERE"), Some("PHONE"));
        assert_eq!(other_device(&members[..1], "@me", "HERE"), None);
    }
}
