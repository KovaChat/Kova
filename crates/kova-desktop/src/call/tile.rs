use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, App, Div, Entity, MouseButton, SharedString, Stateful, canvas, div, prelude::*,
    relative, rgb,
};
use kova_core::{CallParticipant, MediaRef, VideoFeed};

use crate::{
    avatar::{Avatar, Avatars},
    icons,
    multimedia::Picture,
    people, theme,
    ui::{ButtonKind, SliderTrack, button, tooltip, volume_slider},
};

use super::{
    sidebar::{Voice, silenced_icon, state_icons},
    volumes,
};

const GAP: f32 = 4.0;
const LABEL_PADDING: f32 = 6.0;
const SPEAKING_BORDER: f32 = 2.0;
const LARGE_AVATAR: f32 = 64.0;
const SMALL_AVATAR: f32 = 32.0;
const LARGE_AVATAR_MIN_HEIGHT: f32 = 160.0;
const LIVE_LABEL: &str = "LIVE";
const GROUP: &str = "call-tile";
const VOLUME_WIDTH: f32 = 96.0;
const VOLUME_HEIGHT: f32 = 28.0;
const VOLUME_ICON: f32 = 18.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub key: SharedString,
    pub device: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub voice: Option<Voice>,
    pub feed: Option<VideoFeed>,
    pub screen: bool,
    pub sound: Option<Arc<str>>,
}

pub fn tiles(participants: &[CallParticipant], videos: &[VideoFeed]) -> Vec<Tile> {
    let people = participants.iter().map(|participant| Tile {
        key: format!("device:{}", participant.device).into(),
        device: participant.device.clone(),
        user_id: participant.user_id.clone(),
        name: participant.name.clone(),
        avatar: participant.avatar.clone(),
        voice: Some(Voice::SILENT.merge(participant)),
        feed: videos
            .iter()
            .find(|feed| !feed.screen && feed.device == participant.device)
            .cloned(),
        screen: false,
        sound: participant.sound.clone(),
    });
    let screens = videos.iter().filter(|feed| feed.screen).map(|feed| {
        let sharer = participants
            .iter()
            .find(|participant| participant.device == feed.device);
        Tile {
            key: format!("screen:{}", feed.device).into(),
            device: feed.device.clone(),
            user_id: feed.user_id.clone(),
            name: feed.name.clone(),
            avatar: sharer.and_then(|participant| participant.avatar.clone()),
            voice: None,
            feed: Some(feed.clone()),
            screen: true,
            sound: None,
        }
    });
    let offered = participants
        .iter()
        .filter(|participant| {
            let device = &participant.device;
            participant.screen_share
                && !participant.own
                && !videos
                    .iter()
                    .any(|feed| feed.screen && feed.device == *device)
        })
        .map(|participant| Tile {
            key: format!("screen:{}", participant.device).into(),
            device: participant.device.clone(),
            user_id: participant.user_id.clone(),
            name: participant.name.clone(),
            avatar: participant.avatar.clone(),
            voice: None,
            feed: None,
            screen: true,
            sound: None,
        });
    people.chain(screens).chain(offered).collect()
}

impl Tile {
    pub fn is_offered(&self) -> bool {
        self.screen && self.feed.is_none()
    }
}

pub fn frame(tile: &Tile) -> Stateful<Div> {
    let speaking = tile.voice.is_some_and(|voice| voice.speaking);
    div()
        .id(tile.key.clone())
        .group(GROUP)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .cursor_pointer()
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .border(px(SPEAKING_BORDER))
        .border_color(rgb(if speaking {
            theme::LIVE
        } else {
            theme::SURFACE
        }))
}

pub fn content(
    tile: &Tile,
    picture: Option<Entity<Picture>>,
    height: f32,
    avatars: &Avatars,
    cx: &App,
) -> Vec<AnyElement> {
    let mut children = Vec::new();
    match picture {
        Some(picture) => {
            children.push(div().absolute().inset_0().child(picture).into_any_element())
        }
        None if tile.is_offered() => {}
        None => {
            let size = if height >= LARGE_AVATAR_MIN_HEIGHT {
                LARGE_AVATAR
            } else {
                SMALL_AVATAR
            };
            let person = Avatar::new(&tile.user_id, tile.avatar.clone());
            children.push(avatars.render(&person, size));
        }
    }
    if tile.screen {
        children.push(
            div()
                .absolute()
                .top(px(GAP))
                .left(px(GAP))
                .px(px(LABEL_PADDING))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::BACKGROUND))
                .text_color(rgb(theme::LIVE))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(LIVE_LABEL)
                .into_any_element(),
        );
    }
    children.extend(tile.sound.as_deref().map(sound_label));
    children.push(label(tile, cx).into_any_element());
    children
}

pub fn watch_button(watch: impl Fn(&mut App) + 'static) -> AnyElement {
    div()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            button("watch-stream", "Watch stream", ButtonKind::Primary).on_click(
                move |_, _, cx| {
                    cx.stop_propagation();
                    watch(cx);
                },
            ),
        )
        .into_any_element()
}

pub fn stop_button(stop: impl Fn(&mut App) + 'static) -> AnyElement {
    div()
        .absolute()
        .top(px(GAP))
        .right(px(GAP))
        .invisible()
        .group_hover(GROUP, |style| style.visible())
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            button("stop-watching", "Stop watching", ButtonKind::Plain).on_click(
                move |_, _, cx| {
                    cx.stop_propagation();
                    stop(cx);
                },
            ),
        )
        .into_any_element()
}

pub fn stream_volume(tile: &Tile, track: &SliderTrack, cx: &App) -> AnyElement {
    let volume = volumes::of(&tile.user_id, cx).stream;
    let silent = volume == 0;
    let (toggled, changed) = (tile.user_id.clone(), tile.user_id.clone());
    div()
        .id("stream-volume")
        .absolute()
        .right(px(GAP))
        .bottom(px(GAP))
        .flex()
        .items_center()
        .gap(px(LABEL_PADDING))
        .h(px(VOLUME_HEIGHT))
        .px(px(LABEL_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::BACKGROUND))
        .cursor_default()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| cx.stop_propagation())
        .when(!silent && !track.is_dragging(), |this| {
            this.invisible().group_hover(GROUP, |style| style.visible())
        })
        .child(
            div()
                .id("mute-stream")
                .flex_none()
                .cursor_pointer()
                .text_color(rgb(if silent {
                    theme::ERROR
                } else {
                    theme::TEXT_SECONDARY
                }))
                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                .tooltip(tooltip(if silent {
                    "Unmute the stream"
                } else {
                    "Mute the stream"
                }))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    volumes::toggle_stream(&toggled, cx);
                })
                .child(
                    if silent {
                        icons::VOLUME_OFF
                    } else {
                        icons::VOLUME
                    }
                    .size(VOLUME_ICON),
                ),
        )
        .child(div().w(px(VOLUME_WIDTH)).child(volume_slider(
            "stream-slider",
            volume,
            track,
            move |volume, cx| volumes::set_stream(&changed, volume, cx),
            volumes::save,
        )))
        .into_any_element()
}

fn sound_label(sound: &str) -> AnyElement {
    div()
        .absolute()
        .top(px(GAP))
        .right(px(GAP))
        .max_w(relative(0.5))
        .flex()
        .items_center()
        .gap(px(LABEL_PADDING))
        .px(px(LABEL_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::BACKGROUND))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT))
        .child(div().flex_none().child(icons::MUSIC))
        .child(div().min_w_0().truncate().child(sound.to_owned()))
        .into_any_element()
}

fn label(tile: &Tile, cx: &App) -> impl IntoElement {
    div()
        .absolute()
        .left(px(GAP))
        .bottom(px(GAP))
        .max_w(relative(0.9))
        .flex()
        .items_center()
        .gap(px(LABEL_PADDING))
        .px(px(LABEL_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::BACKGROUND))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT))
        .when(tile.screen, |this| {
            this.child(
                div()
                    .flex_none()
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(icons::SCREEN_SHARE),
            )
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(people::name(&tile.user_id, &tile.name, cx)),
        )
        .when(volumes::of(&tile.user_id, cx).muted, |this| {
            this.child(silenced_icon())
        })
        .children(tile.voice.map(state_icons))
}

pub fn size_probe(feed: VideoFeed) -> AnyElement {
    canvas(
        move |bounds, window, _| {
            let scale = window.scale_factor();
            feed.set_display_size(
                (f32::from(bounds.size.width) * scale) as u32,
                (f32::from(bounds.size.height) * scale) as u32,
            );
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset(px(SPEAKING_BORDER))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use kova_core::MediaEncryption;

    use super::*;

    fn participant(device: &str, user_id: &str, own: bool, camera: bool) -> CallParticipant {
        CallParticipant {
            device: device.into(),
            user_id: user_id.into(),
            name: user_id.into(),
            avatar: None,
            speaking: false,
            muted: false,
            deafened: false,
            camera,
            screen_share: false,
            encryption: MediaEncryption::Off,
            key_index: None,
            own,
            sound: None,
        }
    }

    #[test]
    fn a_stream_is_offered_until_it_is_watched() {
        let sharing = |own| CallParticipant {
            screen_share: true,
            ..participant("laptop", "@bob:localhost", own, false)
        };
        let tiles = |own| super::tiles(&[sharing(own)], &[]);
        let offered: Vec<bool> = tiles(false).iter().map(Tile::is_offered).collect();
        assert_eq!(offered, [false, true]);
        assert_eq!(tiles(true).len(), 1);
    }

    #[test]
    fn every_device_gets_its_own_tile() {
        let participants = [
            participant("laptop", "@bob:localhost", true, true),
            participant("phone", "@bob:localhost", false, false),
            participant("other", "@alice:localhost", false, false),
        ];
        let tiles = tiles(&participants, &[]);
        let keys: Vec<&str> = tiles.iter().map(|tile| tile.key.as_ref()).collect();
        assert_eq!(keys, vec!["device:laptop", "device:phone", "device:other"]);
        assert!(tiles.iter().all(|tile| tile.feed.is_none() && !tile.screen));
    }
}
