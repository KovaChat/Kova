use matrix_sdk::{Client, ruma::OwnedRoomId};
use serde_json::{Value, json};

use crate::{
    Error, account_data,
    emoji::{object_entry, shortcode_from_file_name, unique_shortcode},
    media, room_state,
};

use super::{
    SoundPlace,
    draft::Upload,
    packs::{ENABLED_TYPES, ROOM_TYPES, WRITTEN, WRITTEN_EVENT, emoji},
};

const ADD_ACTION: &str = "add the sound";
const EDIT_ACTION: &str = "change the sound";
const REMOVE_ACTION: &str = "remove the sound";
const ENABLE_ACTION: &str = "change where the sounds are offered";
const MAX_NAME_CHARS: usize = 20;

pub(super) async fn add(
    client: &Client,
    place: &SoundPlace,
    upload: Upload,
    name: &str,
    symbol: Option<&str>,
) -> Result<(), Error> {
    let stored = media::store(client, &upload.kind, upload.bytes, ADD_ACTION).await?;
    let mut sound = json!({
        "url": stored.url.to_string(),
        "info": {
            "mimetype": upload.kind.essence_str(),
            "size": stored.size,
            "duration": upload.duration_ms,
        },
    });
    describe(&mut sound, name, symbol);
    let base = shortcode_from_file_name(name);
    change(client, place, ADD_ACTION, move |content| {
        insert(content, &base, sound);
    })
    .await
}

fn describe(sound: &mut Value, name: &str, symbol: Option<&str>) {
    let Some(sound) = sound.as_object_mut() else {
        return;
    };
    for (key, value) in [
        ("body", Some(name.trim()).filter(|name| !name.is_empty())),
        ("emoji", symbol.and_then(emoji).as_deref()),
    ] {
        match value {
            Some(value) => sound.insert(key.to_owned(), value.into()),
            None => sound.remove(key),
        };
    }
}

fn insert(content: &mut Value, base: &str, sound: Value) {
    let sounds = object_entry(content, "sounds");
    let base: String = base.chars().take(MAX_NAME_CHARS).collect();
    let shortcode = unique_shortcode(&base, |code| sounds.get(code).is_some());
    sounds[shortcode] = sound;
}

pub(super) async fn edit(
    client: &Client,
    place: &SoundPlace,
    shortcode: &str,
    name: &str,
    symbol: Option<&str>,
) -> Result<(), Error> {
    change(client, place, EDIT_ACTION, |content| {
        if let Some(sound) = object_entry(content, "sounds").get_mut(shortcode) {
            describe(sound, name, symbol);
        }
    })
    .await
}

pub(super) async fn remove(
    client: &Client,
    place: &SoundPlace,
    shortcode: &str,
) -> Result<(), Error> {
    change(client, place, REMOVE_ACTION, |content| {
        if let Some(sounds) = object_entry(content, "sounds").as_object_mut() {
            sounds.remove(shortcode);
        }
    })
    .await
}

pub(super) async fn set_everywhere(
    client: &Client,
    place: &SoundPlace,
    on: bool,
) -> Result<(), Error> {
    let kinds = &ENABLED_TYPES[WRITTEN..];
    let (room_id, key) = (&place.pack_room_id, &place.state_key);
    account_data::enable_pack(client, kinds, room_id, key, on, ENABLE_ACTION).await
}

async fn change(
    client: &Client,
    place: &SoundPlace,
    action: &'static str,
    edit: impl FnOnce(&mut Value),
) -> Result<(), Error> {
    let parsed = OwnedRoomId::try_from(&*place.pack_room_id)
        .map_err(|error| Error::matrix(action)(&error))?;
    let room = client
        .get_room(&parsed)
        .ok_or_else(|| Error::text(action, "this room is not known"))?;
    let mut content = None;
    for kind in ROOM_TYPES {
        if content.is_none() {
            content = room_state::event_content_at(client, &parsed, kind.into(), &place.state_key)
                .await
                .map_err(|error| Error::matrix(action)(&error))?;
        }
    }
    let mut content = content.unwrap_or_else(|| json!({}));
    edit(&mut content);
    room.send_state_event_raw(WRITTEN_EVENT, &place.state_key, content)
        .await
        .map(drop)
        .map_err(|error| Error::matrix(action)(&error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_sound_keeps_what_is_already_in_the_pack() {
        let mut content = json!({
            "sounds": { "horn": { "url": "mxc://a/1", "later": true } },
            "pack": { "attribution": "Kay" },
        });
        insert(&mut content, "horn", json!({ "url": "mxc://a/2" }));
        assert_eq!(content["sounds"]["horn"]["later"], true);
        assert_eq!(content["sounds"]["horn_2"]["url"], "mxc://a/2");
        assert_eq!(content["pack"]["attribution"], "Kay");
    }

    #[test]
    fn a_new_name_and_emoji_leave_the_rest_of_the_sound() {
        let mut sound = json!({ "url": "mxc://a/1", "body": "Horn", "emoji": "📯", "later": 1 });
        describe(&mut sound, " Air horn ", None);
        assert_eq!(
            sound,
            json!({ "url": "mxc://a/1", "body": "Air horn", "later": 1 })
        );
        describe(&mut sound, "Air horn", Some("mxc://a/party"));
        assert_eq!(sound["emoji"], "mxc://a/party");
    }
}
