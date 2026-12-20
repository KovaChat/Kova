use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use matrix_sdk::{
    Client, Room, RoomState,
    ruma::{
        OwnedMxcUri, OwnedRoomId, RoomId,
        events::{AnySyncStateEvent, StateEventType},
        serde::Raw,
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashMap;
use serde::Deserialize;

use crate::one_line::{line, name_or};
use crate::{Error, MediaRef, account_data, avatar, room_state};

use super::{Emoji, ExistingImage, PackRef, PackUsage, Sticker, StickerPack};

pub(crate) const WRITTEN_EVENT: &str = "m.room.image_pack";
pub(super) const ROOM_TYPES: [&str; 2] = [WRITTEN_EVENT, "im.ponies.room_emotes"];
pub(super) const USER_TYPES: [&str; 2] = ["im.ponies.user_emotes", "m.image_pack"];
pub(super) const ENABLED_TYPES: [&str; 2] = ["m.image_pack.rooms", "im.ponies.emote_rooms"];
const PERSONAL_ID: &str = "personal";
pub(super) const STICKER_USAGE: &str = "sticker";
pub(super) const EMOTICON_USAGE: &str = "emoticon";

#[derive(Clone, Debug)]
pub struct EmojiPack {
    pub id: Arc<str>,
    pub name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
    pub emoji: Vec<Emoji>,
    pub pack: PackRef,
}

#[derive(Clone, Debug, Default)]
pub struct RoomPacks {
    pub packs: Vec<EmojiPack>,
    pub stickers: Vec<StickerPack>,
}

#[derive(Clone, Default, Deserialize)]
pub(super) struct PackContent {
    #[serde(default)]
    pub images: BTreeMap<String, PackImage>,
    #[serde(default)]
    pub pack: PackMeta,
}

#[derive(Clone, Deserialize)]
pub(super) struct PackImage {
    pub url: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    usage: Vec<String>,
    #[serde(default)]
    info: Option<PackImageInfo>,
}

impl PackImage {
    pub fn existing(&self, pack_usage: &[String]) -> ExistingImage {
        let usage = if self.usage.is_empty() {
            pack_usage
        } else {
            &self.usage
        };
        let info = self.info.as_ref();
        ExistingImage {
            url: self.url.as_str().into(),
            usage: PackUsage::from_usage(usage),
            body: self.body.as_deref().map(Arc::from),
            width: info.and_then(|info| info.w),
            height: info.and_then(|info| info.h),
            mimetype: info.and_then(|info| info.mimetype.as_deref().map(Arc::from)),
        }
    }
}

#[derive(Clone, Deserialize)]
struct PackImageInfo {
    w: Option<u32>,
    h: Option<u32>,
    mimetype: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
pub(super) struct PackMeta {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub usage: Vec<String>,
}

pub(super) struct StatePack {
    pub state_key: String,
    pub content: PackContent,
}

#[derive(Clone)]
pub(crate) struct PackLoader {
    client: Client,
    spaces: Arc<SpaceService>,
    states: Arc<Mutex<FxHashMap<OwnedRoomId, Arc<[StatePack]>>>>,
}

impl PackLoader {
    pub fn new(client: Client, spaces: Arc<SpaceService>) -> Self {
        Self {
            client,
            spaces,
            states: Arc::default(),
        }
    }

    pub(super) fn client(&self) -> &Client {
        &self.client
    }

    pub(super) async fn every_state(
        &self,
    ) -> Result<FxHashMap<OwnedRoomId, Arc<[StatePack]>>, Error> {
        let rooms = room_state::events_by_room(&self.client, None, &ROOM_TYPES)
            .await
            .map_err(|error| Error::matrix("load the emoji packs")(&error))?;
        let found: FxHashMap<OwnedRoomId, Arc<[StatePack]>> = rooms
            .into_iter()
            .map(|(room_id, events)| (room_id, state_packs(&events)))
            .filter(|(_, states)| !states.is_empty())
            .collect();
        self.states
            .lock()
            .expect("pack cache lock is never poisoned")
            .extend(
                found
                    .iter()
                    .map(|(room_id, states)| (room_id.clone(), states.clone())),
            );
        Ok(found)
    }

    pub fn forget(&self, room_id: &RoomId) {
        self.states
            .lock()
            .expect("pack cache lock is never poisoned")
            .remove(room_id);
    }

    pub async fn room_packs(&self, room_id: &RoomId) -> Result<RoomPacks, Error> {
        let action = "load the emoji packs";
        let room = self
            .client
            .get_room(room_id)
            .ok_or_else(|| Error::text(action, format!("{room_id} is not a known room")))?;
        let mut result = RoomPacks::default();
        if let Some(content) = read_typed::<PackContent>(&self.client, &USER_TYPES).await {
            push_unique(&mut result, personal_pack(&content));
        }
        let enabled = account_data::enabled_packs(&self.client, &ENABLED_TYPES).await;
        for (enabled_id, keys) in &enabled {
            let Some(enabled_room) = OwnedRoomId::try_from(enabled_id.as_str())
                .ok()
                .and_then(|id| self.client.get_room(&id))
                .filter(|room| room.state() == RoomState::Joined)
            else {
                continue;
            };
            let states = self.states(&enabled_room).await?;
            for state in states
                .iter()
                .filter(|state| keys.contains(&state.state_key))
            {
                push_unique(&mut result, room_pack(&enabled_room, state));
            }
        }
        let mut rooms = vec![room];
        for space_id in self.spaces.joined_ancestors_of(room_id).await {
            if let Some(space) = self.client.get_room(&space_id) {
                rooms.push(space);
            }
        }
        for room in rooms {
            let states = self.states(&room).await?;
            for state in states.iter() {
                push_unique(&mut result, room_pack(&room, state));
            }
        }
        result.packs.retain(|pack| !pack.emoji.is_empty());
        result.stickers.retain(|pack| !pack.stickers.is_empty());
        Ok(result)
    }

    pub(super) async fn states(&self, room: &Room) -> Result<Arc<[StatePack]>, Error> {
        if let Some(states) = self
            .states
            .lock()
            .expect("pack cache lock is never poisoned")
            .get(room.room_id())
        {
            return Ok(states.clone());
        }
        let events = room_state::events_of_types(&self.client, room.room_id(), &ROOM_TYPES)
            .await
            .map_err(|error| Error::matrix("load the emoji packs")(&error))?;
        let states = state_packs(&events);
        self.states
            .lock()
            .expect("pack cache lock is never poisoned")
            .insert(room.room_id().to_owned(), states.clone());
        Ok(states)
    }
}

fn state_packs(events: &[Raw<AnySyncStateEvent>]) -> Arc<[StatePack]> {
    let mut states: Vec<(usize, StatePack)> = events
        .iter()
        .filter_map(|raw| {
            let kind = raw.get_field::<String>("type").ok()??;
            let preference = ROOM_TYPES.iter().position(|known| *known == kind)?;
            let state_key = raw.get_field::<String>("state_key").ok()??;
            let content = raw.get_field::<PackContent>("content").ok()??;
            Some((preference, StatePack { state_key, content }))
        })
        .collect();
    states.sort_by(|(left_kind, left), (right_kind, right)| {
        (&left.state_key, left_kind).cmp(&(&right.state_key, right_kind))
    });
    states.dedup_by(|(_, left), (_, right)| left.state_key == right.state_key);
    states.into_iter().map(|(_, state)| state).collect()
}

pub(super) async fn read_typed<T: for<'de> Deserialize<'de>>(
    client: &Client,
    kinds: &[&str],
) -> Option<T> {
    for kind in kinds {
        if let Some(value) = account_data::read(client, kind).await
            && let Ok(content) = serde_json::from_value(value)
        {
            return Some(content);
        }
    }
    None
}

pub(super) async fn can_edit(room: &Room) -> bool {
    let Some(own) = room.client().user_id().map(ToOwned::to_owned) else {
        return false;
    };
    room.power_levels_or_default()
        .await
        .user_can_send_state(&own, StateEventType::from(WRITTEN_EVENT))
}

type Packs = (EmojiPack, StickerPack);

fn push_unique(result: &mut RoomPacks, (emoji, stickers): Packs) {
    if !result.packs.iter().any(|existing| existing.id == emoji.id) {
        result.packs.push(emoji);
    }
    if !result
        .stickers
        .iter()
        .any(|existing| existing.id == stickers.id)
    {
        result.stickers.push(stickers);
    }
}

fn personal_pack(content: &PackContent) -> Packs {
    split(
        PERSONAL_ID.into(),
        content.pack.display_name.as_deref().and_then(line),
        mxc_media(content.pack.avatar_url.as_deref()),
        PackRef::Personal,
        content,
    )
}

pub(super) fn room_name(room: &Room) -> String {
    match line(&room.name().unwrap_or_default()) {
        Some(name) => name.to_string(),
        None => crate::one_line::room_name(room).to_string(),
    }
}

fn room_pack(room: &Room, state: &StatePack) -> Packs {
    let meta = &state.content.pack;
    split(
        format!("{}/{}", room.room_id(), state.state_key).into(),
        Some(name_or(
            meta.display_name.as_deref().unwrap_or_default(),
            &room_name(room),
        )),
        mxc_media(meta.avatar_url.as_deref())
            .or_else(|| avatar::media_ref(room.avatar_url().as_deref())),
        PackRef::Room {
            room_id: room.room_id().as_str().into(),
            state_key: state.state_key.as_str().into(),
        },
        &state.content,
    )
}

fn split(
    id: Arc<str>,
    name: Option<Arc<str>>,
    avatar: Option<MediaRef>,
    pack: PackRef,
    content: &PackContent,
) -> Packs {
    let images = || {
        content
            .images
            .iter()
            .filter(|(_, image)| OwnedMxcUri::from(image.url.as_str()).is_valid())
    };
    let emoji = if is_emoticon_usage(&content.pack.usage) {
        images()
            .filter(|(_, image)| is_emoticon_usage(&image.usage))
            .map(|(code, image)| Emoji::from_key(&image.url, Some(code)))
            .collect()
    } else {
        Vec::new()
    };
    let stickers = if is_sticker_usage(&content.pack.usage) {
        images()
            .filter(|(_, image)| is_sticker_usage(&image.usage))
            .map(|(code, image)| sticker(code, image))
            .collect()
    } else {
        Vec::new()
    };
    (
        EmojiPack {
            id: id.clone(),
            name: name.clone(),
            avatar: avatar.clone(),
            emoji,
            pack,
        },
        StickerPack {
            id,
            name,
            avatar,
            stickers,
        },
    )
}

fn sticker(code: &str, image: &PackImage) -> Sticker {
    let info = image.info.as_ref();
    Sticker {
        emoji: Emoji::from_key(&image.url, Some(code)),
        body: image.body.as_deref().unwrap_or(code).into(),
        width: info.and_then(|info| info.w),
        height: info.and_then(|info| info.h),
        mimetype: info
            .and_then(|info| info.mimetype.as_deref())
            .map(Arc::from),
    }
}

fn is_emoticon_usage(usage: &[String]) -> bool {
    usage.is_empty()
        || usage.iter().any(|usage| usage == EMOTICON_USAGE)
        || !usage.iter().any(|usage| usage == STICKER_USAGE)
}

fn is_sticker_usage(usage: &[String]) -> bool {
    usage.is_empty() || usage.iter().any(|usage| usage == STICKER_USAGE)
}

pub(super) fn mxc_media(url: Option<&str>) -> Option<MediaRef> {
    let uri = OwnedMxcUri::from(url?);
    uri.is_valid()
        .then(|| avatar::media_ref(Some(&uri)))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(emoji: impl Iterator<Item = Emoji>) -> Vec<String> {
        emoji
            .filter_map(|emoji| emoji.shortcode.as_deref().map(str::to_string))
            .collect()
    }

    #[test]
    fn copies_take_the_use_of_their_pack_when_they_name_none() {
        let image = |value| serde_json::from_value::<PackImage>(value).unwrap();
        let sticker_pack = ["sticker".to_string()];
        let plain = image(serde_json::json!({ "url": "mxc://localhost/a", "info": { "w": 8 } }));
        assert_eq!(plain.existing(&[]).usage, PackUsage::Both);
        assert_eq!(plain.existing(&sticker_pack).usage, PackUsage::Sticker);
        assert_eq!(plain.existing(&[]).width, Some(8));
        let named = image(serde_json::json!({ "url": "mxc://localhost/a", "usage": ["emoticon"] }));
        assert_eq!(named.existing(&sticker_pack).usage, PackUsage::Emoticon);
    }

    #[test]
    fn packs_split_images_into_emoticons_and_stickers_by_usage() {
        let content: PackContent = serde_json::from_value(serde_json::json!({
            "images": {
                "blob": { "url": "mxc://localhost/blob" },
                "sticker": {
                    "url": "mxc://localhost/sticker",
                    "usage": ["sticker"],
                    "body": "A sticker",
                    "info": { "w": 256, "h": 128, "mimetype": "image/gif" }
                },
                "both": { "url": "mxc://localhost/both", "usage": ["sticker", "emoticon"] },
                "broken": { "url": "https://example.org/x.png" }
            },
            "pack": { "display_name": "Blobs" }
        }))
        .unwrap();
        let (emoji, stickers) = personal_pack(&content);
        assert_eq!(codes(emoji.emoji.into_iter()), vec!["blob", "both"]);
        assert_eq!(emoji.name.as_deref(), Some("Blobs"));
        assert_eq!(
            codes(
                stickers
                    .stickers
                    .iter()
                    .map(|sticker| sticker.emoji.clone())
            ),
            vec!["blob", "both", "sticker"]
        );
        let sticker = &stickers.stickers[2];
        assert_eq!(&*sticker.body, "A sticker");
        assert_eq!((sticker.width, sticker.height), (Some(256), Some(128)));
        assert_eq!(sticker.mimetype.as_deref(), Some("image/gif"));
        assert_eq!(&*stickers.stickers[0].body, "blob");
        let only_stickers: PackContent = serde_json::from_value(serde_json::json!({
            "images": { "a": { "url": "mxc://localhost/a" } },
            "pack": { "usage": ["sticker"] }
        }))
        .unwrap();
        let (emoji, stickers) = personal_pack(&only_stickers);
        assert!(emoji.emoji.is_empty());
        assert_eq!(stickers.stickers.len(), 1);
    }
}
