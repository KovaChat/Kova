use std::sync::Arc;

use futures_util::{StreamExt, stream};
use matrix_sdk::{
    Client, Room, RoomMemberships,
    ruma::{
        OwnedUserId, RoomId, RoomVersionId,
        api::client::{membership::invite_user, room::upgrade_room},
        events::space::child::SpaceChildEventContent,
        room::JoinRule,
    },
};
use matrix_sdk_ui::spaces::SpaceService;

use crate::{
    Error,
    server::{children, joined_room},
};

const ACTION: &str = "upgrade the room";
const INVITE_CONCURRENCY: usize = 2;

pub(super) async fn run(
    client: &Client,
    spaces: &SpaceService,
    room_id: &str,
    version: &str,
) -> Result<Arc<str>, Error> {
    let room = joined_room(client, room_id, ACTION)?;
    let version =
        RoomVersionId::try_from(version).map_err(|error| Error::matrix(ACTION)(&error))?;
    let parents = spaces.joined_parent_ids_of_child(room.room_id()).await;
    let members = if room.join_rule() == Some(JoinRule::Invite) {
        other_members(&room).await
    } else {
        Vec::new()
    };
    let mut request = upgrade_room::v3::Request::new(room.room_id().to_owned(), version);
    let own = client.user_id().expect("session is logged in");
    request.additional_creators = room
        .creators()
        .unwrap_or_default()
        .into_iter()
        .filter(|creator| creator != own)
        .collect();
    let replacement = client
        .send(request)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?
        .replacement_room;
    for parent in parents.iter().filter_map(|id| client.get_room(id)) {
        let _ = replace_child(client, &parent, &room, &replacement).await;
    }
    stream::iter(members)
        .for_each_concurrent(INVITE_CONCURRENCY, |user| {
            let request = invite_user::v3::Request::new(
                replacement.clone(),
                invite_user::v3::InvitationRecipient::UserId(invite_user::v3::InviteUserId::new(
                    user,
                )),
            );
            async move {
                let _ = client.send(request).await;
            }
        })
        .await;
    Ok(replacement.as_str().into())
}

async fn other_members(room: &Room) -> Vec<OwnedUserId> {
    room.members(RoomMemberships::JOIN | RoomMemberships::INVITE)
        .await
        .unwrap_or_default()
        .iter()
        .map(|member| member.user_id().to_owned())
        .filter(|user| user != room.own_user_id())
        .collect()
}

async fn replace_child(
    client: &Client,
    parent: &Room,
    old: &Room,
    replacement: &RoomId,
) -> Result<(), Error> {
    let failed = |error: matrix_sdk::Error| Error::matrix(ACTION)(&error);
    let Some(child) = children(client, parent)
        .await?
        .into_iter()
        .find(|child| child.id == old.room_id())
    else {
        return Ok(());
    };
    parent
        .send_state_event_for_key(replacement, child.content)
        .await
        .map_err(failed)?;
    parent
        .send_state_event_for_key(old.room_id(), SpaceChildEventContent::new(Vec::new()))
        .await
        .map(drop)
        .map_err(failed)
}
