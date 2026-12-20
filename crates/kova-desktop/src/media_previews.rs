use std::sync::Arc;

use gpui::{App, Global};
use kova_core::{MediaPreviewSettings, MediaPreviews, RoomMediaPreviews};

pub const CHOICES: [(MediaPreviews, &str); 3] = [
    (MediaPreviews::Everywhere, "In all rooms"),
    (MediaPreviews::PrivateRooms, "Only in private rooms"),
    (MediaPreviews::Never, "Never"),
];
pub const ROOM_CHOICES: [(RoomMediaPreviews, &str); 3] = [
    (RoomMediaPreviews::LikeOthers, "Like my other rooms"),
    (RoomMediaPreviews::Show, "Show"),
    (RoomMediaPreviews::Hide, "Don't show"),
];

pub struct Known(Arc<MediaPreviewSettings>);

impl Global for Known {}

pub fn set(settings: Arc<MediaPreviewSettings>, cx: &mut App) {
    cx.set_global(Known(settings));
}

pub fn media(cx: &App) -> MediaPreviews {
    cx.try_global::<Known>()
        .map(|known| known.0.media)
        .unwrap_or_default()
}

pub fn invite_pictures(cx: &App) -> bool {
    cx.try_global::<Known>()
        .is_none_or(|known| known.0.invite_pictures)
}

pub fn room(room_id: &str, cx: &App) -> RoomMediaPreviews {
    cx.try_global::<Known>()
        .and_then(|known| known.0.rooms.get(room_id).copied())
        .unwrap_or_default()
}
