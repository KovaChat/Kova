use gpui::{App, Global};
use kova_core::ServerFeatures;

struct Known(ServerFeatures);

impl Global for Known {}

pub fn set(features: ServerFeatures, cx: &mut App) {
    cx.set_global(Known(features));
    cx.refresh_windows();
}

pub fn get(cx: &App) -> ServerFeatures {
    cx.try_global::<Known>()
        .map(|known| known.0)
        .unwrap_or_default()
}
