use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, Pixels, SharedString, div, prelude::*, rgb,
};
use kith_core::{MAX_VOLUME, MediaDevice, MediaDevices};

use crate::{
    settings::{Settings, VoiceSettings},
    theme,
    ui::{SliderTrack, menu_row, menu_rows, popover, slider, switch},
};

use super::{
    super::ChatView, Popover, SMALL_ROW_HEIGHT, drags_volume, note_text, plain_row, swallow_clicks,
};

const LEFT: f32 = 64.0;
const BOTTOM: f32 = 60.0;
const WIDTH: f32 = 300.0;
const LIST_HEIGHT: f32 = 216.0;
const LABEL_PADDING_X: f32 = 8.0;
const LABEL_PADDING_Y: f32 = 4.0;
const VOLUME_PADDING: f32 = 14.0;
const VOLUME_GAP: f32 = 4.0;
const DEFAULT_DEVICE: &str = "System default";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AudioSide {
    Input,
    Output,
}

pub struct AudioPopover {
    pub side: AudioSide,
    devices: Option<MediaDevices>,
    track: SliderTrack,
    dragged: Option<u32>,
}

impl AudioSide {
    fn volume(self, settings: &mut Settings) -> &mut u32 {
        match self {
            Self::Input => &mut settings.call_input_volume,
            Self::Output => &mut settings.call_output_volume,
        }
    }

    fn device(self, settings: &mut Settings) -> &mut Option<String> {
        match self {
            Self::Input => &mut settings.call_microphone,
            Self::Output => &mut settings.call_speaker,
        }
    }

    fn devices(self, devices: &MediaDevices) -> &[MediaDevice] {
        match self {
            Self::Input => &devices.microphones,
            Self::Output => &devices.speakers,
        }
    }
}

impl ChatView {
    pub fn toggle_audio_popover(&mut self, side: AudioSide, cx: &mut Context<Self>) {
        if self.close_popover(cx) {
            return;
        }
        self.client.load_call_devices();
        self.popover = Some(Popover::Audio(AudioPopover {
            side,
            devices: None,
            track: SliderTrack::default(),
            dragged: None,
        }));
        cx.notify();
    }

    pub fn audio_popover(&self) -> Option<AudioSide> {
        match &self.popover {
            Some(Popover::Audio(audio)) => Some(audio.side),
            _ => None,
        }
    }

    pub fn call_devices_loaded(&mut self, devices: MediaDevices, cx: &mut Context<Self>) {
        if let Some(Popover::Audio(audio)) = &mut self.popover {
            audio.devices = Some(devices);
            cx.notify();
        }
    }

    fn change_audio(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.change_settings(change, cx);
        self.client
            .set_call_devices(cx.global::<Settings>().device_choice());
        cx.notify();
    }

    fn drag_volume(&mut self, position: Pixels, cx: &mut Context<Self>) {
        let Some(Popover::Audio(audio)) = &mut self.popover else {
            return;
        };
        let volume = (audio.track.fraction(position) * MAX_VOLUME as f32).round() as u32;
        if audio.dragged == Some(volume) {
            return;
        }
        audio.dragged = Some(volume);
        let mut settings = cx.global::<Settings>().clone();
        *audio.side.volume(&mut settings) = volume;
        self.client.set_call_devices(settings.device_choice());
        cx.notify();
    }

    pub(super) fn continue_volume_drag(&mut self, position: Pixels, cx: &mut Context<Self>) {
        if matches!(&self.popover, Some(Popover::Audio(audio)) if audio.dragged.is_some()) {
            self.drag_volume(position, cx);
        }
    }

    pub(super) fn end_volume_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(Popover::Audio(audio)) = &mut self.popover
            && let Some(volume) = audio.dragged.take()
        {
            let side = audio.side;
            self.change_audio(|settings| *side.volume(settings) = volume, cx);
        }
    }

    pub(super) fn render_audio_popover(
        &self,
        audio: &AudioPopover,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let side = audio.side;
        let mut settings = cx.global::<Settings>().clone();
        let volume = audio.dragged.unwrap_or(*side.volume(&mut settings));
        let (devices_label, volume_label) = match side {
            AudioSide::Input => ("Input device", "Input volume"),
            AudioSide::Output => ("Output device", "Output volume"),
        };
        let suppress = settings.call_noise_suppression;
        let panel = drags_volume(swallow_clicks(popover("audio-popover")), cx)
            .absolute()
            .left(px(LEFT))
            .bottom(px(BOTTOM))
            .w(px(WIDTH))
            .child(
                menu_rows()
                    .child(
                        note_text(devices_label)
                            .px(px(LABEL_PADDING_X))
                            .py(px(LABEL_PADDING_Y)),
                    )
                    .child(render_devices(
                        audio,
                        side.device(&mut settings).as_deref(),
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(VOLUME_GAP))
                    .px(px(VOLUME_PADDING))
                    .pt(px(LABEL_PADDING_Y))
                    .pb(px(VOLUME_PADDING))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(note_text(volume_label))
                            .child(note_text(format!("{volume}%"))),
                    )
                    .child(
                        slider(
                            "audio-volume",
                            volume as f32 / MAX_VOLUME as f32,
                            &audio.track,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.drag_volume(event.position.x, cx)
                            }),
                        ),
                    ),
            )
            .child(
                menu_rows()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .when(side == AudioSide::Input, |this| {
                        this.child(
                            menu_row("noise-suppression", false, theme::TEXT)
                                .child(div().flex_1().child("Noise suppression"))
                                .child(switch("noise-suppression-switch", suppress))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.change_audio(
                                        |settings| settings.call_noise_suppression = !suppress,
                                        cx,
                                    )
                                })),
                        )
                    })
                    .child(
                        plain_row(
                            "voice-settings",
                            "Voice settings",
                            SharedString::default(),
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_popover(cx);
                            this.refocus_composer = false;
                            window.dispatch_action(Box::new(VoiceSettings), cx)
                        })),
                    ),
            );
        vec![panel.into_any_element()]
    }
}

fn render_devices(
    audio: &AudioPopover,
    chosen: Option<&str>,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let side = audio.side;
    let Some(devices) = &audio.devices else {
        return note_text("Looking for devices")
            .px(px(LABEL_PADDING_X))
            .py(px(LABEL_PADDING_Y))
            .into_any_element();
    };
    let devices = side.devices(devices);
    let known = devices.iter().any(|device| chosen == Some(&*device.id));
    let row = |index: usize, name: SharedString, id: Option<Arc<str>>, selected: bool| {
        menu_row(("audio-device", index), selected, theme::TEXT_SECONDARY)
            .h(px(SMALL_ROW_HEIGHT))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .when(selected, |this| this.child(note_text("In use")))
            .on_click(cx.listener(move |this, _, _, cx| {
                let id = id.as_deref().map(str::to_owned);
                this.change_audio(|settings| *side.device(settings) = id, cx)
            }))
    };
    let mut rows: Vec<_> = devices
        .iter()
        .enumerate()
        .map(|(index, device)| {
            row(
                index,
                device.name.as_ref().to_owned().into(),
                Some(device.id.clone()),
                chosen == Some(&*device.id),
            )
        })
        .collect();
    rows.push(row(devices.len(), DEFAULT_DEVICE.into(), None, !known));
    div()
        .id("audio-devices")
        .max_h(px(LIST_HEIGHT))
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}
