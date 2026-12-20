use std::{path::PathBuf, sync::Arc};

use matrix_sdk::{
    Client, Room, RoomState,
    deserialized_responses::RawAnySyncOrStrippedState,
    ruma::{
        OwnedMxcUri, UserId,
        events::StateEventType,
        profile::{ProfileFieldName, ProfileFieldValue},
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, avatar, media, own_account::OwnAccount};

use super::{
    AvatarChange, OwnProfile, PictureSlot, Presence, ProfileCommand, ProfileEvent, ProfileSupport,
    fields, known_room, send, servers,
    status::{Choice, OwnStatus},
};

const MEMBER_EVENT: &str = "m.room.member";
const AVATAR_SIDE: u32 = 1024;
const BANNER_SIDE: u32 = 1800;

pub async fn send_own(
    client: Client,
    support: ProfileSupport,
    choice: Choice,
    events: UnboundedSender<Event>,
) {
    send(
        &events,
        match own(&client, support, choice).await {
            Ok(own) => ProfileEvent::Own(own),
            Err(error) => ProfileEvent::Failed(error),
        },
    );
}

async fn own(
    client: &Client,
    support: ProfileSupport,
    choice: Choice,
) -> Result<OwnProfile, Error> {
    let profile = client
        .account()
        .fetch_user_profile()
        .await
        .map_err(|error| Error::matrix("load your profile")(&error))?;
    let field = |key: &str| profile.get(key);
    let (presence, status) = if support.presence {
        (choice.presence(), choice.status())
    } else {
        (Presence::Offline, None)
    };
    Ok(OwnProfile {
        user_id: client
            .user_id()
            .map(|id| Arc::from(id.as_str()))
            .unwrap_or_default(),
        name: fields::text(field(fields::DISPLAY_NAME)),
        avatar: field(fields::AVATAR_URL)
            .and_then(Value::as_str)
            .and_then(|uri| avatar::media_ref(Some(&OwnedMxcUri::from(uri)))),
        time_zone: fields::text(field(fields::TIME_ZONE)),
        pronouns: fields::pronouns(
            field(fields::PRONOUNS_STABLE),
            field(fields::PRONOUNS_UNSTABLE),
        ),
        banner: fields::banner(field(fields::BANNER_STABLE), field(fields::BANNER_UNSTABLE)),
        presence,
        status,
    })
}

pub async fn apply(
    account: OwnAccount,
    spaces: Arc<SpaceService>,
    command: ProfileCommand,
    support: ProfileSupport,
    status: OwnStatus,
) {
    let (client, events) = (account.client.clone(), account.events.clone());
    let changes_footer = matches!(
        command,
        ProfileCommand::SetName(_)
            | ProfileCommand::SetAvatar(_)
            | ProfileCommand::SetCropped {
                slot: PictureSlot::Avatar,
                ..
            }
    );
    match run(&client, &spaces, &status, command).await {
        Ok(()) => {
            send(&events, ProfileEvent::Saved);
            if changes_footer {
                account.announce().await;
            }
            send_own(client, support, status.choice(), events).await;
        }
        Err(error) => send(&events, ProfileEvent::Failed(error)),
    }
}

async fn run(
    client: &Client,
    spaces: &SpaceService,
    own_status: &OwnStatus,
    command: ProfileCommand,
) -> Result<(), Error> {
    let account = client.account();
    let failed =
        |action: &'static str| move |error: matrix_sdk::Error| Error::matrix(action)(&error);
    match command {
        ProfileCommand::SetName(name) => {
            let name = name.trim();
            account
                .set_display_name((!name.is_empty()).then_some(name))
                .await
                .map_err(failed("change your name"))
        }
        ProfileCommand::SetAvatar(AvatarChange::Set(path)) => {
            let url = media::store_picture(client, &path).await?;
            account
                .set_avatar_url(Some(&url))
                .await
                .map_err(failed("change your picture"))
        }
        ProfileCommand::SetAvatar(AvatarChange::Remove) => account
            .set_avatar_url(None)
            .await
            .map_err(failed("remove your picture")),
        ProfileCommand::SetTimeZone(Some(zone)) => account
            .set_profile_field(ProfileFieldValue::TimeZone(zone))
            .await
            .map_err(failed("set your time zone")),
        ProfileCommand::SetTimeZone(None) => account
            .delete_profile_field(ProfileFieldName::TimeZone)
            .await
            .map_err(failed("remove your time zone")),
        ProfileCommand::SetPronouns(Some(pronouns)) => {
            let value = ProfileFieldValue::new(
                fields::PRONOUNS_UNSTABLE,
                fields::pronouns_value(pronouns.trim()),
            )
            .map_err(|error| Error::matrix("set your pronouns")(&error))?;
            account
                .set_profile_field(value)
                .await
                .map_err(failed("set your pronouns"))
        }
        ProfileCommand::SetPronouns(None) => account
            .delete_profile_field(fields::PRONOUNS_UNSTABLE.into())
            .await
            .map_err(failed("remove your pronouns")),
        ProfileCommand::SetBanner(Some(path)) => set_banner(client, path).await,
        ProfileCommand::SetCropped { slot, path, crop } => {
            let side = match slot {
                PictureSlot::Avatar => AVATAR_SIDE,
                PictureSlot::Banner => BANNER_SIDE,
            };
            let url = media::store_cropped(client, &path, crop, side).await?;
            match slot {
                PictureSlot::Avatar => account
                    .set_avatar_url(Some(&url))
                    .await
                    .map_err(failed("change your picture")),
                PictureSlot::Banner => save_banner(client, &url).await,
            }
        }
        ProfileCommand::SetBanner(None) => account
            .delete_profile_field(fields::BANNER_UNSTABLE.into())
            .await
            .map_err(failed("remove your banner")),
        ProfileCommand::SetPresence { presence, status } => {
            own_status.set(client, presence, status).await
        }
        ProfileCommand::SetServerProfile {
            space_id,
            name,
            avatar,
        } => server_profile(client, spaces, &space_id, name, avatar).await,
        ProfileCommand::SetAvatar(AvatarChange::Keep)
        | ProfileCommand::LoadCard { .. }
        | ProfileCommand::WatchPresence(_)
        | ProfileCommand::PausePresence(_)
        | ProfileCommand::LoadOwn => Ok(()),
    }
}

async fn set_banner(client: &Client, path: PathBuf) -> Result<(), Error> {
    let action = "set your banner";
    if media::mime_type(&path).type_() != mime::IMAGE {
        return Err(Error::Refused {
            action,
            reason: "That file isn't a picture. Choose one like a PNG or JPEG.",
        });
    }
    let url = media::store_picture(client, &path).await?;
    save_banner(client, &url).await
}

async fn save_banner(client: &Client, url: &OwnedMxcUri) -> Result<(), Error> {
    let action = "set your banner";
    let value = ProfileFieldValue::new(fields::BANNER_UNSTABLE, url.as_str().into())
        .map_err(|error| Error::matrix(action)(&error))?;
    client
        .account()
        .set_profile_field(value)
        .await
        .map_err(|error| Error::matrix(action)(&error))
}

async fn server_profile(
    client: &Client,
    spaces: &SpaceService,
    space_id: &Arc<str>,
    name: Option<String>,
    avatar: AvatarChange,
) -> Result<(), Error> {
    let action = "save your space profile";
    let own = client.user_id().expect("session is logged in");
    let rooms = servers::load(spaces)
        .await
        .into_iter()
        .find(|server| server.id == *space_id)
        .map_or_else(
            || vec![space_id.clone()],
            |server| server.rooms.into_iter().collect(),
        );
    let global = client.account().fetch_user_profile().await.ok();
    let global_field = |key: &str| {
        global
            .as_ref()
            .and_then(|profile| fields::text(profile.get(key)))
    };
    let display_name = name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .or_else(|| global_field(fields::DISPLAY_NAME).map(|name| name.to_string()));
    let avatar_url = match avatar {
        AvatarChange::Keep => None,
        AvatarChange::Set(path) => {
            Some(Some(media::store_picture(client, &path).await?.to_string()))
        }
        AvatarChange::Remove => Some(global_field(fields::AVATAR_URL).map(|url| url.to_string())),
    };
    for room in rooms.iter().filter_map(|id| known_room(client, id)) {
        if room.state() != RoomState::Joined {
            continue;
        }
        let mut content = own_member_content(&room, own)
            .await
            .unwrap_or_else(|| json!({ "membership": "join" }));
        set_or_remove(&mut content, fields::DISPLAY_NAME, display_name.as_deref());
        if let Some(url) = &avatar_url {
            set_or_remove(&mut content, fields::AVATAR_URL, url.as_deref());
        }
        room.send_state_event_raw(MEMBER_EVENT, own.as_str(), content)
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
    }
    Ok(())
}

async fn own_member_content(room: &Room, own: &UserId) -> Option<Value> {
    let raw = room
        .get_state_event(StateEventType::RoomMember, own.as_str())
        .await
        .ok()??;
    let RawAnySyncOrStrippedState::Sync(raw) = raw else {
        return None;
    };
    let event: Value = serde_json::from_str(raw.json().get()).ok()?;
    let content = event.get("content")?.clone();
    content.is_object().then_some(content)
}

fn set_or_remove(content: &mut Value, key: &str, value: Option<&str>) {
    let Some(object) = content.as_object_mut() else {
        return;
    };
    match value {
        Some(value) => {
            object.insert(key.to_owned(), Value::from(value));
        }
        None => {
            object.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_content_keeps_other_fields_while_changing_the_profile() {
        let mut content = json!({"membership": "join", "displayname": "Old", "reason": "hi"});
        set_or_remove(&mut content, fields::DISPLAY_NAME, Some("New"));
        set_or_remove(&mut content, fields::AVATAR_URL, None);
        assert_eq!(
            content,
            json!({"membership": "join", "displayname": "New", "reason": "hi"})
        );
    }
}
