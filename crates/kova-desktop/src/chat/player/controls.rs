use std::{cell::Cell, rc::Rc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, MouseButton, MouseDownEvent, SharedString, Stateful, canvas, div,
    prelude::*, rgb,
};
use kova_core::MediaRef;

use crate::{
    chat::ChatView,
    icons, theme,
    ui::{icon_button, tooltip},
};

use super::{Clip, Player};

const TRACK_HEIGHT: f32 = 4.0;
const TRACK_HIT_HEIGHT: f32 = 16.0;
const VOLUME_WIDTH: f32 = 56.0;

pub fn play_button(
    id: &'static str,
    player: Option<&Player>,
    clip: Clip,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    let (icon, label) = match player {
        Some(player) if player.ended => (icons::REPLAY, "Replay"),
        Some(player) if player.is_active() => (icons::PAUSE, "Pause"),
        _ => (icons::PLAY, "Play"),
    };
    icon_button(id, icon, label).on_click(cx.listener(move |this, _, window, cx| {
        cx.stop_propagation();
        this.toggle_playback(&clip, window, cx);
    }))
}

pub fn seek_area(
    id: &'static str,
    player: Option<&Player>,
    content: impl IntoElement,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let area = div()
        .id(id)
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .child(content);
    let Some(player) = player else {
        return area.into_any_element();
    };
    area.cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.seek_player(f32::from(event.position.x), cx);
            }),
        )
        .child(measure(player.seek_track.clone()))
        .into_any_element()
}

pub fn seek_bar(player: Option<&Player>, cx: &mut Context<ChatView>) -> AnyElement {
    let progress = player.map_or(0.0, Player::progress);
    seek_area(
        "player-seek",
        player,
        div()
            .h(px(TRACK_HIT_HEIGHT))
            .flex_1()
            .flex()
            .items_center()
            .child(track(progress)),
        cx,
    )
}

pub fn volume(view: &ChatView, player: Option<&Player>, cx: &mut Context<ChatView>) -> AnyElement {
    let muted = view.volume.muted;
    let level = if muted { 0.0 } else { view.volume.level };
    let mute = icon_button(
        "player-mute",
        if muted {
            icons::VOLUME_OFF
        } else {
            icons::VOLUME
        },
        if muted { "Unmute" } else { "Mute" },
    )
    .when(muted, |button| button.text_color(rgb(theme::ERROR)))
    .on_click(cx.listener(|this, _, _, cx| {
        cx.stop_propagation();
        this.toggle_mute(cx);
    }));
    let slider = player.map(|player| {
        div()
            .id("player-volume")
            .relative()
            .flex_none()
            .w(px(VOLUME_WIDTH))
            .h(px(TRACK_HIT_HEIGHT))
            .flex()
            .items_center()
            .cursor_pointer()
            .tooltip(tooltip("Volume"))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.set_volume_at(f32::from(event.position.x), cx);
                }),
            )
            .child(measure(player.volume_track.clone()))
            .child(track(level))
    });
    div()
        .flex()
        .flex_none()
        .items_center()
        .child(mute)
        .children(slider)
        .into_any_element()
}

pub fn download(media: &MediaRef, name: &SharedString, cx: &mut Context<ChatView>) -> AnyElement {
    let (media, name) = (media.clone(), name.clone());
    icon_button("player-save", icons::DOWNLOAD, "Download")
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.save(media.clone(), name.clone(), cx);
        }))
        .into_any_element()
}

pub fn time(player: Option<&Player>, idle: &SharedString) -> AnyElement {
    div()
        .flex_none()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(match player {
            Some(player) if !player.failed => player.time.clone(),
            _ => idle.clone(),
        })
        .into_any_element()
}

pub fn problem(text: &'static str) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .whitespace_normal()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::ERROR))
        .child(text)
        .into_any_element()
}

fn track(fraction: f32) -> Div {
    div()
        .w_full()
        .h(px(TRACK_HEIGHT))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SELECTED))
        .child(
            div()
                .h_full()
                .w(gpui::relative(fraction))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::TEXT_SECONDARY)),
        )
}

fn measure(bounds: Rc<Cell<(f32, f32)>>) -> impl IntoElement {
    canvas(
        move |area, _, _| bounds.set((f32::from(area.origin.x), f32::from(area.size.width))),
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}
