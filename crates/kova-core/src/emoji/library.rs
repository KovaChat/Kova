use std::sync::Arc;

use matrix_sdk::{Room, ruma::RoomId};

use crate::one_line::line;
use crate::{Error, MediaRef, account_data::enabled_packs};

use super::{
    Emoji, ExistingImage,
    packs::{
        ENABLED_TYPES, PackContent, PackLoader, StatePack, USER_TYPES, can_edit, mxc_media,
        read_typed, room_name,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PackRef {
    Personal,
    Room {
        room_id: Arc<str>,
        state_key: Arc<str>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PackUsage {
    Emoticon,
    Sticker,
    #[default]
    Both,
}

impl PackUsage {
    pub(super) fn from_usage(usage: &[String]) -> Self {
        let has = |name: &str| usage.iter().any(|usage| usage == name);
        match (has("emoticon"), has("sticker")) {
            (true, false) => Self::Emoticon,
            (false, true) => Self::Sticker,
            _ => Self::Both,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PackEntry {
    pub shortcode: Arc<str>,
    pub emoji: Emoji,
    pub image: ExistingImage,
}

#[derive(Clone, Debug)]
pub struct ManagedPack {
    pub pack: PackRef,
    pub name: Option<Arc<str>>,
    pub room_name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
    pub usage: PackUsage,
    pub entries: Arc<[PackEntry]>,
    pub editable: bool,
    pub enabled_globally: bool,
}

#[derive(Clone, Debug)]
pub struct PackRoom {
    pub room_id: Arc<str>,
    pub name: Arc<str>,
}

#[derive(Clone, Debug, Default)]
pub struct PackLibrary {
    pub packs: Vec<ManagedPack>,
    pub rooms: Vec<PackRoom>,
    pub partial: bool,
}

impl PackLibrary {
    pub fn with_personal(&self, newer: &Self) -> Self {
        let mut library = self.clone();
        library.packs.retain(|pack| pack.pack != PackRef::Personal);
        library.packs.splice(0..0, newer.packs.iter().cloned());
        library
    }
}

pub(super) async fn personal(loader: &PackLoader) -> PackLibrary {
    let content = read_typed::<PackContent>(loader.client(), &USER_TYPES)
        .await
        .unwrap_or_default();
    PackLibrary {
        packs: vec![managed(PackRef::Personal, &content, None, true, false)],
        rooms: Vec::new(),
        partial: true,
    }
}

pub(super) async fn load(
    loader: &PackLoader,
    scope: Option<&RoomId>,
) -> Result<PackLibrary, Error> {
    let client = loader.client();
    let enabled = enabled_packs(client, &ENABLED_TYPES).await;
    let mut library = PackLibrary::default();
    let mut rooms: Vec<(Room, Arc<[StatePack]>)> = Vec::new();
    match scope {
        Some(room_id) => {
            if let Some(room) = client.get_room(room_id) {
                let states = loader.states(&room).await?;
                rooms.push((room, states));
            }
        }
        None => {
            library.packs = personal(loader).await.packs;
            let mut found = loader.every_state().await?;
            for room in client.joined_rooms() {
                let states = found.remove(room.room_id()).unwrap_or_default();
                if room.is_space() || !states.is_empty() || !room.is_direct().await.unwrap_or(false)
                {
                    rooms.push((room, states));
                }
            }
        }
    }
    let mut room_packs = Vec::new();
    for (room, states) in rooms {
        let editable = can_edit(&room).await;
        let name: Arc<str> = room_name(&room).into();
        let room_id: Arc<str> = room.room_id().as_str().into();
        if editable {
            library.rooms.push(PackRoom {
                room_id: room_id.clone(),
                name: name.clone(),
            });
        }
        for state in states.iter().filter(|state| !is_deleted(state)) {
            let globally = enabled
                .get(&*room_id)
                .is_some_and(|keys| keys.contains(&state.state_key));
            let pack = PackRef::Room {
                room_id: room_id.clone(),
                state_key: state.state_key.as_str().into(),
            };
            let mut pack = managed(pack, &state.content, Some(name.clone()), editable, globally);
            pack.avatar = pack
                .avatar
                .or_else(|| crate::avatar::media_ref(room.avatar_url().as_deref()));
            room_packs.push(pack);
        }
    }
    room_packs
        .sort_by(|left, right| (&left.room_name, &left.name).cmp(&(&right.room_name, &right.name)));
    library.packs.extend(room_packs);
    library
        .rooms
        .sort_by(|left, right| left.name.cmp(&right.name));
    Ok(library)
}

pub(super) fn is_deleted(state: &StatePack) -> bool {
    let content = &state.content;
    content.images.is_empty()
        && content.pack.display_name.is_none()
        && content.pack.avatar_url.is_none()
}

fn managed(
    pack: PackRef,
    content: &PackContent,
    room_name: Option<Arc<str>>,
    editable: bool,
    enabled_globally: bool,
) -> ManagedPack {
    let entries: Arc<[PackEntry]> = content
        .images
        .iter()
        .map(|(code, image)| PackEntry {
            shortcode: code.as_str().into(),
            emoji: Emoji::from_key(&image.url, Some(code)),
            image: image.existing(&content.pack.usage),
        })
        .collect();
    ManagedPack {
        pack,
        name: content.pack.display_name.as_deref().and_then(line),
        room_name,
        avatar: mxc_media(content.pack.avatar_url.as_deref()),
        usage: PackUsage::from_usage(&content.pack.usage),
        entries,
        editable,
        enabled_globally,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_lists_map_to_one_choice() {
        let usage =
            |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
        assert_eq!(PackUsage::from_usage(&[]), PackUsage::Both);
        assert_eq!(
            PackUsage::from_usage(&usage(&["emoticon"])),
            PackUsage::Emoticon
        );
        assert_eq!(
            PackUsage::from_usage(&usage(&["sticker"])),
            PackUsage::Sticker
        );
        assert_eq!(
            PackUsage::from_usage(&usage(&["sticker", "emoticon"])),
            PackUsage::Both
        );
    }

    #[test]
    fn emptied_packs_count_as_deleted() {
        let state = |content: serde_json::Value| StatePack {
            state_key: String::new(),
            content: serde_json::from_value(content).unwrap(),
        };
        assert!(is_deleted(&state(serde_json::json!({}))));
        assert!(!is_deleted(&state(
            serde_json::json!({ "pack": { "display_name": "New" } })
        )));
        assert!(!is_deleted(&state(serde_json::json!({
            "images": { "a": { "url": "mxc://localhost/a" } }
        }))));
    }
}
