use std::time::Duration;

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, FocusHandle, KeyBinding, SharedString, Task, Window, actions, div,
    prelude::*, rgb,
};
use kova_core::{MediaDetails, PickedFile, UploadSource};

use crate::{
    icons,
    multimedia::{MAX_LENGTH_MS, Recorder},
    settings::Settings,
    theme,
};

use super::{ChatView, player};

const TICK: Duration = Duration::from_secs(1);
const BUTTON_PADDING: f32 = 8.0;
const BAR_HEIGHT: f32 = 40.0;
const BAR_GAP: f32 = 8.0;
const FILE_NAME: &str = "Voice message.ogg";
const CONTEXT: &str = "VoiceRecording";
pub const START_FAILED: &str = "Couldn't start recording. Check your microphone.";
const FULL: &str = "The recording stopped at 30 minutes. Send or discard it.";
pub const SEND_FAILED: &str = "Couldn't save the recording. Try again.";

actions!(voice, [SendRecording, DiscardRecording]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", SendRecording, Some(CONTEXT)),
        KeyBinding::new("escape", DiscardRecording, Some(CONTEXT)),
    ]);
}

pub struct Recording {
    recorder: Option<Recorder>,
    focus: FocusHandle,
    elapsed: SharedString,
    _ticker: Task<()>,
}

impl ChatView {
    pub fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_room.is_none() || self.recording.is_some() || !self.may_write() {
            return;
        }
        self.composer_error = None;
        let microphone = cx.global::<Settings>().call_microphone.clone();
        let Some(recorder) = Recorder::start(microphone.as_deref()) else {
            self.composer_error = Some(START_FAILED.into());
            cx.notify();
            return;
        };
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let alive = this.update(cx, |this, cx| {
                    let Some(recording) = this.recording.as_mut() else {
                        return false;
                    };
                    let Some(recorder) = &recording.recorder else {
                        return false;
                    };
                    if recorder.failed() {
                        this.cancel_recording(cx);
                        this.composer_error = Some(START_FAILED.into());
                        return false;
                    }
                    let elapsed = recorder.elapsed_ms();
                    recording.elapsed = player::duration_label(Some(elapsed));
                    cx.notify();
                    let full = elapsed >= MAX_LENGTH_MS;
                    if full {
                        recorder.pause();
                        this.composer_error = Some(FULL.into());
                    }
                    !full
                });
                if !matches!(alive, Ok(true)) {
                    return;
                }
            }
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.recording = Some(Recording {
            recorder: Some(recorder),
            focus,
            elapsed: player::duration_label(Some(0)),
            _ticker: ticker,
        });
        cx.notify();
    }

    pub fn pause_recording(&self) {
        if let Some(recorder) = self
            .recording
            .as_ref()
            .and_then(|recording| recording.recorder.as_ref())
        {
            recorder.pause();
        }
    }

    pub fn cancel_recording(&mut self, cx: &mut Context<Self>) -> bool {
        if self.recording.take().is_none() {
            return false;
        }
        self.refocus_composer = true;
        cx.notify();
        true
    }

    pub fn send_recording(&mut self, cx: &mut Context<Self>) {
        let Some(recorder) = self
            .recording
            .take()
            .and_then(|mut recording| recording.recorder.take())
        else {
            return;
        };
        self.refocus_composer = true;
        let task = recorder.finish(cx);
        cx.spawn(async move |this, cx| {
            let clip = task.await;
            let _ = this.update(cx, |this, cx| {
                match clip {
                    Some(clip) => this.send_file(
                        PickedFile {
                            source: UploadSource::Data {
                                bytes: clip.ogg,
                                name: FILE_NAME.to_string(),
                            },
                            details: Some(MediaDetails::Voice {
                                duration_ms: clip.duration_ms,
                                waveform: clip.waveform,
                            }),
                        },
                        None,
                        None,
                    ),
                    None => this.composer_error = Some(SEND_FAILED.into()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn render_recording(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let recording = self.recording.as_ref()?;
        Some(
            div()
                .key_context(CONTEXT)
                .track_focus(&recording.focus)
                .on_action(cx.listener(|this, _: &SendRecording, _, cx| this.send_recording(cx)))
                .on_action(cx.listener(|this, _: &DiscardRecording, _, cx| {
                    this.cancel_recording(cx);
                }))
                .flex()
                .items_center()
                .gap(px(BAR_GAP))
                .h(px(BAR_HEIGHT))
                .px(px(BUTTON_PADDING))
                .rounded(px(theme::PANEL_RADIUS))
                .bg(rgb(theme::FIELD))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::ERROR))
                        .child(icons::LIVE),
                )
                .child(
                    div()
                        .flex_1()
                        .text_color(rgb(theme::TEXT))
                        .child("Recording"),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(recording.elapsed.clone()),
                )
                .child(
                    crate::ui::icon_button("voice-cancel", icons::DELETE, "Discard (Esc)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cancel_recording(cx);
                        })),
                )
                .child(
                    crate::ui::icon_button("voice-send", icons::SEND, "Send")
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .on_click(cx.listener(|this, _, _, cx| this.send_recording(cx))),
                )
                .into_any_element(),
        )
    }
}
