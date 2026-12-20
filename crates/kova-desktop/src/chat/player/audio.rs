use std::{rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use kova_core::MediaRef;

use crate::{chat::ChatView, icons, theme};

use super::{Clip, Player, Spot, controls};

const CARD_WIDTH: f32 = 400.0;
const VOICE_WIDTH: f32 = 320.0;
const VOICE_HEIGHT: f32 = 40.0;
const PADDING: f32 = 8.0;
const GAP: f32 = 8.0;
const BAR_WIDTH: f32 = 3.0;
const BAR_GAP: f32 = 2.0;
const BAR_MIN_HEIGHT: f32 = 2.0;
const BAR_MAX_HEIGHT: f32 = 24.0;
const VOICE_BARS: usize = 40;
const MAX_AMPLITUDE: f32 = 1024.0;

pub struct AudioInfo {
    pub media: MediaRef,
    pub name: SharedString,
    pub file_size: SharedString,
    pub duration_ms: Option<u64>,
    pub idle: SharedString,
    pub bars: Option<Arc<[f32]>>,
    pub voice: bool,
}

const AUDIO_FAILED: &str = "Couldn't play this file. Try again, or download it.";
const VOICE_FAILED: &str = "Couldn't play this voice message. Try again.";

pub fn render_audio(
    view: &ChatView,
    audio: &Rc<AudioInfo>,
    spot: Spot,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let player = view.active_player(&spot);
    let clip = Clip {
        spot,
        media: audio.media.clone(),
        size: None,
        duration_ms: audio.duration_ms,
    };
    if audio.voice {
        return render_voice(player, audio, clip, cx);
    }
    div()
        .id("audio")
        .flex()
        .flex_col()
        .gap(px(GAP / 2.0))
        .mt(px(4.0))
        .w(px(CARD_WIDTH))
        .max_w_full()
        .p(px(PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme::TITLE_TEXT_SIZE))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .child(icons::MUSIC),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_color(rgb(theme::TEXT))
                                .child(audio.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child(audio.file_size.clone()),
                        ),
                )
                .child(controls::download(&audio.media, &audio.name, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(controls::play_button("audio-play", player, clip, cx))
                .map(|this| match player {
                    Some(player) if player.failed => this.child(controls::problem(AUDIO_FAILED)),
                    _ => this
                        .child(controls::time(player, &audio.idle))
                        .child(controls::seek_bar(player, cx))
                        .child(controls::volume(view, player, cx)),
                }),
        )
        .into_any_element()
}

fn render_voice(
    player: Option<&Player>,
    audio: &Rc<AudioInfo>,
    clip: Clip,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let failed = player.is_some_and(|player| player.failed);
    let progress = player.map_or(0.0, Player::progress);
    let waveform = audio.bars.as_ref().map(|bars| {
        let played = (progress * bars.len() as f32).ceil() as usize;
        div()
            .h(px(BAR_MAX_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .gap(px(BAR_GAP))
            .children(bars.iter().enumerate().map(|(index, level)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(BAR_WIDTH))
                    .h(px((level * BAR_MAX_HEIGHT).max(BAR_MIN_HEIGHT)))
                    .bg(rgb(if index < played && player.is_some() {
                        theme::TEXT
                    } else {
                        theme::DIM
                    }))
            }))
    });
    div()
        .id("voice")
        .flex()
        .items_center()
        .gap(px(GAP))
        .mt(px(4.0))
        .w(px(VOICE_WIDTH))
        .max_w_full()
        .h(px(VOICE_HEIGHT))
        .px(px(PADDING / 2.0))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .child(controls::play_button("voice-play", player, clip, cx))
        .child(match waveform {
            _ if failed => controls::problem(VOICE_FAILED),
            Some(waveform) => controls::seek_area("voice-seek", player, waveform, cx),
            None => controls::seek_bar(player, cx),
        })
        .child(
            div()
                .flex_none()
                .pr(px(PADDING / 2.0))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(match player {
                    Some(player) if player.path.is_some() && !player.ended => {
                        super::duration_label(Some(player.position_ms))
                    }
                    _ => audio.idle.clone(),
                }),
        )
        .into_any_element()
}

pub fn voice_bars(waveform: &[u16]) -> Arc<[f32]> {
    let count = VOICE_BARS.min(waveform.len());
    (0..count)
        .map(|bar| {
            let start = bar * waveform.len() / count;
            let end = ((bar + 1) * waveform.len() / count).max(start + 1);
            let peak = waveform[start..end].iter().copied().max().unwrap_or(0);
            (f32::from(peak) / MAX_AMPLITUDE).clamp(0.0, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_bars_keep_peaks_and_scale_to_one() {
        let waveform: Vec<u16> = (0..80)
            .map(|index| if index == 3 { 1024 } else { 512 })
            .collect();
        let bars = voice_bars(&waveform);
        assert_eq!(bars.len(), VOICE_BARS);
        assert_eq!(bars[1], 1.0);
        assert_eq!(bars[0], 0.5);
        assert_eq!(voice_bars(&[256, 2048]).as_ref(), &[0.25, 1.0]);
        assert!(voice_bars(&[]).is_empty());
    }
}
