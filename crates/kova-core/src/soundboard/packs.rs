use std::{collections::BTreeMap, sync::Arc};

use matrix_sdk::{
    Client, Room, RoomState,
    ruma::{MxcUri, OwnedRoomId, RoomId, events::StateEventType},
};
use matrix_sdk_ui::spaces::SpaceService;
use serde::Deserialize;

use crate::{
    Error,
    account_data::enabled_packs,
    one_line::{line, name_or, room_name},
    room_state,
};

use super::{LOAD_ACTION, Sound, SoundPack};

pub(super) const ROOM_TYPES: [&str; 2] = ["m.room.soundboard", "moe.crafty.room_soundboard"];
pub(super) const ENABLED_TYPES: [&str; 2] = ["m.soundboard.rooms", "moe.crafty.soundboard_rooms"];
pub(super) const WRITTEN: usize = 1;
pub(crate) const WRITTEN_EVENT: &str = ROOM_TYPES[WRITTEN];
const MAX_SHORTCODE_BYTES: usize = 100;

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    sounds: BTreeMap<String, Entry>,
    #[serde(default)]
    pack: Meta,
}

#[derive(Default, Deserialize)]
struct Meta {
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    url: String,
    body: Option<String>,
    emoji: Option<String>,
}

pub(super) async fn load(
    client: &Client,
    spaces: &SpaceService,
    room_id: &str,
) -> Result<Vec<SoundPack>, Error> {
    let room_id = RoomId::parse(room_id).map_err(|error| Error::matrix(LOAD_ACTION)(&error))?;
    let enabled = enabled_packs(client, &ENABLED_TYPES).await;
    let mut packs: Vec<SoundPack> = Vec::new();
    for (enabled_id, keys) in &enabled {
        if let Ok(enabled_id) = OwnedRoomId::try_from(enabled_id.as_str()) {
            let found = room_packs(client, &enabled_id, &enabled).await?;
            packs.extend(
                found
                    .into_iter()
                    .filter(|pack| keys.contains(&pack.state_key.to_string())),
            );
        }
    }
    let mut rooms = vec![room_id.clone()];
    rooms.extend(spaces.joined_ancestors_of(&room_id).await);
    for room_id in rooms {
        for pack in room_packs(client, &room_id, &enabled).await? {
            let known = packs
                .iter()
                .any(|known| known.room_id == pack.room_id && known.state_key == pack.state_key);
            if !known {
                packs.push(pack);
            }
        }
    }
    Ok(packs)
}

async fn room_packs(
    client: &Client,
    room_id: &RoomId,
    enabled: &BTreeMap<String, Vec<String>>,
) -> Result<Vec<SoundPack>, Error> {
    let Some(room) = client
        .get_room(room_id)
        .filter(|room| room.state() == RoomState::Joined)
    else {
        return Ok(Vec::new());
    };
    let events = room_state::events_of_types(client, room_id, &ROOM_TYPES)
        .await
        .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?;
    let mut states: Vec<(String, usize, Content)> = events
        .iter()
        .filter_map(|event| {
            let kind = event.get_field::<String>("type").ok()??;
            let preference = ROOM_TYPES.iter().position(|known| *known == kind)?;
            let state_key = event.get_field::<String>("state_key").ok()??;
            let content = event.get_field::<Content>("content").ok()??;
            Some((state_key, preference, content))
        })
        .collect();
    states.sort_by(|(left, left_kind, _), (right, right_kind, _)| {
        (left, left_kind).cmp(&(right, right_kind))
    });
    states.dedup_by(|(later, ..), (first, ..)| later == first);
    let can_edit = can_edit(&room).await;
    let everywhere = enabled.get(room_id.as_str());
    Ok(states
        .into_iter()
        .map(|(state_key, _, content)| SoundPack {
            room_id: room_id.as_str().into(),
            name: name_or(
                content.pack.display_name.as_deref().unwrap_or_default(),
                &room_name(&room),
            ),
            can_edit,
            everywhere: everywhere.is_some_and(|keys| keys.contains(&state_key)),
            state_key: state_key.into(),
            sounds: sounds(content.sounds),
        })
        .filter(|pack| !pack.sounds.is_empty())
        .collect())
}

fn sounds(entries: BTreeMap<String, Entry>) -> Vec<Sound> {
    entries
        .into_iter()
        .filter(|(shortcode, entry)| shortcode.len() <= MAX_SHORTCODE_BYTES && is_media(&entry.url))
        .map(|(shortcode, entry)| Sound {
            name: entry
                .body
                .as_deref()
                .and_then(line)
                .unwrap_or_else(|| name_or(&shortcode, "Sound")),
            shortcode: shortcode.into(),
            url: entry.url.into(),
            emoji: entry.emoji.as_deref().and_then(emoji),
        })
        .collect()
}

pub(super) fn is_media(url: &str) -> bool {
    <&MxcUri>::from(url).validate().is_ok()
}

pub(super) fn emoji(text: &str) -> Option<Arc<str>> {
    match emojis::get(text) {
        Some(emoji) => Some(emoji.as_str().into()),
        None => is_media(text).then(|| text.into()),
    }
}

pub(super) async fn can_edit(room: &Room) -> bool {
    let Some(own_id) = room.client().user_id().map(ToOwned::to_owned) else {
        return false;
    };
    room.power_levels_or_default()
        .await
        .user_can_send_state(&own_id, StateEventType::from(WRITTEN_EVENT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_without_a_media_address_are_left_out() {
        let content: Content = serde_json::from_value(serde_json::json!({
            "sounds": {
                "horn": { "url": "mxc://example.org/horn", "body": "Air horn", "emoji": "📯" },
                "link": { "url": "https://example.org/horn.ogg" },
                "plain": { "url": "mxc://example.org/plain", "emoji": "mxc://example.org/x" },
                "words": { "url": "mxc://example.org/words", "emoji": "not an emoji" },
            },
        }))
        .unwrap();
        let sounds = sounds(content.sounds);
        let names: Vec<_> = sounds.iter().map(|sound| &*sound.name).collect();
        assert_eq!(names, ["Air horn", "plain", "words"]);
        assert_eq!(sounds[0].emoji.as_deref(), Some("📯"));
        assert_eq!(sounds[1].emoji.as_deref(), Some("mxc://example.org/x"));
        assert_eq!(sounds[2].emoji, None);
    }
}
