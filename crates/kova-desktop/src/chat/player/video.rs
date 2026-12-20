use std::rc::Rc;

use crate::zoom::px;
use gpui::{AnyElement, Context, ObjectFit, SharedString, div, prelude::*, rgb};
use kova_core::MediaRef;

use crate::{
    chat::{ChatView, media, media_cache::MediaState, viewer},
    icons, theme,
    ui::{icon_button, picture},
};

use super::{Clip, Player, Spot, controls};

const GROUP: &str = "video";
const CAPTION_PADDING: f32 = 20.0;
const PLAY_BUTTON_SIZE: f32 = 48.0;
const PLAY_ICON_SIZE: f32 = 24.0;
const MIN_WIDTH: f32 = 320.0;
const MIN_HEIGHT: f32 = 120.0;
const BAR_HEIGHT: f32 = 32.0;
const BAR_GAP: f32 = 8.0;
const BAR_PADDING: f32 = 4.0;

pub struct VideoInfo {
    pub media: MediaRef,
    pub poster: Option<MediaRef>,
    pub size: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
    pub name: SharedString,
    pub idle: SharedString,
    pub file_size: SharedString,
}

impl VideoInfo {
    pub(super) fn clip(&self, spot: Spot) -> Clip {
        Clip {
            spot,
            media: self.media.clone(),
            size: self.size,
            duration_ms: self.duration_ms,
        }
    }
}

pub fn render_video(
    view: &ChatView,
    video: &Rc<VideoInfo>,
    spot: Spot,
    max_width: f32,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let player = view.active_player(&spot);
    let clip = video.clip(spot);
    let (width, height) = media::fit(video.size, max_width);
    let (width, height) = (width.max(MIN_WIDTH.min(max_width)), height.max(MIN_HEIGHT));
    let picture = player
        .filter(|player| !player.fullscreen && player.has_picture)
        .map(|player| player.picture.clone().into_any_element())
        .or_else(|| match view.media.get(&video.poster.as_ref()?.key, true) {
            Some(MediaState::Ready(source)) => Some(
                picture(source.clone(), ObjectFit::Contain)
                    .rounded(px(theme::RADIUS))
                    .into_any_element(),
            ),
            _ => None,
        });
    let overlay = match player {
        None => Some(play_icon()),
        Some(player) if player.failed => Some(
            div()
                .w_full()
                .px(px(BAR_PADDING))
                .text_center()
                .whitespace_normal()
                .text_color(rgb(theme::ERROR))
                .child("Couldn't play this video. Save it and try another app.")
                .into_any_element(),
        ),
        Some(player) if player.path.is_none() => Some(
            div()
                .text_color(rgb(theme::MUTED))
                .child(loading_label(&player.loading, &video.file_size))
                .into_any_element(),
        ),
        Some(player) if player.fullscreen => Some(
            div()
                .text_color(rgb(theme::MUTED))
                .child("Playing in full screen")
                .into_any_element(),
        ),
        Some(_) => None,
    };
    let toggled = clip.clone();
    let hide_bar = player.is_some_and(Player::is_active) && picture.is_some();
    div()
        .id("video")
        .group(GROUP)
        .relative()
        .flex_none()
        .max_w_full()
        .w(px(width))
        .h(px(height))
        .mt(px(4.0))
        .overflow_hidden()
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .cursor_pointer()
        .on_click(
            cx.listener(move |this, _, window, cx| this.toggle_playback(&toggled, window, cx)),
        )
        .children(picture.map(|picture| div().absolute().inset_0().child(picture)))
        .children(overlay.map(|overlay| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(overlay)
        }))
        .child(
            bar(view, player, video, clip, false, cx)
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .rounded_b(px(theme::RADIUS))
                .when(hide_bar, |bar| {
                    bar.invisible().group_hover(GROUP, |style| style.visible())
                }),
        )
        .into_any_element()
}

impl ChatView {
    pub fn render_player_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let player = self.player.as_ref().filter(|player| player.fullscreen)?;
        let video = player.overlay.clone()?;
        let clip = video.clip(player.spot.clone());
        let toggled = clip.clone();
        Some(
            div()
                .id("player-overlay")
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .bg(rgb(theme::BACKGROUND))
                .children(player.caption.as_ref().map(|caption| {
                    div()
                        .flex_none()
                        .px(px(CAPTION_PADDING))
                        .py(px(CAPTION_PADDING / 2.0))
                        .bg(rgb(theme::SURFACE))
                        .child(viewer::caption_text(caption))
                }))
                .child(
                    div()
                        .id("player-overlay-picture")
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.toggle_playback(&toggled, window, cx)
                        }))
                        .child(player.picture.clone()),
                )
                .child(bar(self, Some(player), &video, clip, true, cx))
                .into_any_element(),
        )
    }
}

fn bar(
    view: &ChatView,
    player: Option<&Player>,
    video: &Rc<VideoInfo>,
    clip: Clip,
    fullscreen: bool,
    cx: &mut Context<ChatView>,
) -> gpui::Stateful<gpui::Div> {
    let (fullscreen_icon, fullscreen_label) = if fullscreen {
        (icons::FULLSCREEN_EXIT, "Exit full screen (Esc)")
    } else {
        (icons::FULLSCREEN, "Full screen")
    };
    div()
        .id("video-controls")
        .h(px(BAR_HEIGHT))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(BAR_GAP))
        .px(px(BAR_PADDING))
        .bg(rgb(theme::SURFACE))
        .text_size(px(theme::TEXT_SIZE))
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(controls::play_button("video-play", player, clip, cx))
        .child(controls::time(player, &video.idle))
        .child(controls::seek_bar(player, cx))
        .child(controls::volume(view, player, cx))
        .when(player.is_some_and(|player| player.path.is_some()), |bar| {
            let video = video.clone();
            bar.child(
                icon_button("video-fullscreen", fullscreen_icon, fullscreen_label).on_click(
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.toggle_fullscreen(&video, window, cx);
                    }),
                ),
            )
        })
        .child(controls::download(&video.media, &video.name, cx))
}

fn play_icon() -> AnyElement {
    div()
        .size(px(PLAY_BUTTON_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::PANEL_RADIUS))
        .bg(rgb(theme::SURFACE))
        .text_size(px(PLAY_ICON_SIZE))
        .text_color(rgb(theme::TEXT))
        .group_hover(GROUP, |style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(icons::PLAY)
        .into_any_element()
}

fn loading_label(loading: &SharedString, file_size: &SharedString) -> SharedString {
    if !loading.is_empty() {
        loading.clone()
    } else if file_size.is_empty() {
        "Loading".into()
    } else {
        format!("Loading {file_size}").into()
    }
}
