use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        api::client::membership::get_member_events,
        events::room::member::{MembershipState, RoomMemberEvent},
    },
};

use crate::one_line::{line, name_or};
use crate::{Error, avatar, members};

use super::{Membership, ServerMember, joined_room, roles};

pub(crate) async fn load(
    client: &Client,
    room_id: &str,
    membership: Membership,
) -> Result<Vec<ServerMember>, Error> {
    let action = match membership {
        Membership::Joined => "load the members",
        Membership::Invited => "load the invites",
        Membership::Banned => "load the banned people",
        Membership::Knocking => "load the requests to join",
    };
    let room = joined_room(client, room_id, action)?;
    let levels = roles::power_levels(&room, action).await?;
    let mut request = get_member_events::v3::Request::new(room.room_id().to_owned());
    request.membership = Some(match membership {
        Membership::Joined => MembershipState::Join,
        Membership::Invited => MembershipState::Invite,
        Membership::Banned => MembershipState::Ban,
        Membership::Knocking => MembershipState::Knock,
    });
    let response = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    let mut people: Vec<ServerMember> = response
        .chunk
        .iter()
        .filter_map(|raw| match raw.deserialize().ok()? {
            RoomMemberEvent::Original(event) => Some(event),
            RoomMemberEvent::Redacted(_) => None,
        })
        .map(|event| {
            let user_id: Arc<str> = event.state_key.as_str().into();
            let changed_by: Arc<str> = event.sender.as_str().into();
            let content = match event.unsigned.prev_content {
                Some(previous) if event.content.displayname.is_none() => previous,
                _ => event.content.clone().into(),
            };
            ServerMember {
                name: name_or(content.displayname.as_deref().unwrap_or_default(), &user_id),
                avatar: avatar::media_ref(content.avatar_url.as_deref()),
                power_level: members::level(levels.for_user(&event.state_key)),
                membership,
                reason: event.content.reason.as_deref().and_then(line),
                changed_by: (changed_by != user_id).then_some(changed_by),
                user_id,
            }
        })
        .collect();
    people.sort_by_cached_key(|person| (person.name.to_lowercase(), person.user_id.clone()));
    Ok(people)
}
