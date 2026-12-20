use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use kova_core::{CameraResolution, MediaDevice, MediaDevices};

use crate::{
    theme,
    ui::{choice, radio},
};

use super::{
    Settings,
    controls::{Page, group, note, page, row},
    pages::toggle,
    view::SettingsView,
};

const ROW_PADDING_Y: f32 = 7.0;
const GAP: f32 = 12.0;

type Pick = fn(&mut Settings) -> &mut Option<String>;

impl SettingsView {
    pub fn set_media_devices(&mut self, devices: MediaDevices, cx: &mut Context<Self>) {
        self.devices = Some(devices);
        cx.notify();
    }

    pub(super) fn render_voice(&self, settings: &Settings, cx: &mut Context<Self>) -> Page {
        let Some(devices) = &self.devices else {
            return page(
                "Voice and video",
                "Pick the microphone, speakers and camera used in calls.",
                vec![group("Devices", vec![note("Looking for devices.")])],
            );
        };
        page(
            "Voice and video",
            "Pick the microphone, speakers and camera used in calls.",
            vec![
                self.device_group(
                    "Microphone",
                    &devices.microphones,
                    settings.call_microphone.as_deref(),
                    |settings| &mut settings.call_microphone,
                    None,
                    cx,
                ),
                group(
                    "Sound",
                    vec![toggle(
                        "noise-suppression",
                        "Noise suppression",
                        "Takes background noise out of your microphone in calls.",
                        settings.call_noise_suppression,
                        |settings| &mut settings.call_noise_suppression,
                        cx,
                    )],
                ),
                self.device_group(
                    "Speakers",
                    &devices.speakers,
                    settings.call_speaker.as_deref(),
                    |settings| &mut settings.call_speaker,
                    None,
                    cx,
                ),
                self.device_group(
                    "Camera",
                    &devices.cameras,
                    settings.call_camera.as_deref(),
                    |settings| &mut settings.call_camera,
                    None,
                    cx,
                ),
                group(
                    "Video quality",
                    vec![row(
                        "Camera resolution",
                        "Higher takes more bandwidth. The camera picks the closest size it has.",
                        div()
                            .flex()
                            .gap(px(GAP))
                            .children(CameraResolution::ALL.map(|resolution| {
                                let height = resolution.height();
                                choice(
                                    ("camera-resolution", height as usize),
                                    format!("{height}p"),
                                    height == settings.call_camera_height,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.update(
                                            |settings| settings.call_camera_height = height,
                                            cx,
                                        )
                                    },
                                ))
                            }))
                            .into_any_element(),
                    )],
                ),
            ],
        )
    }

    fn device_group(
        &self,
        title: &'static str,
        devices: &[MediaDevice],
        chosen: Option<&str>,
        pick: Pick,
        hint: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut rows = vec![device_row(
            title,
            0,
            "System default".into(),
            chosen.is_none(),
            None,
            pick,
            cx,
        )];
        rows.extend(devices.iter().enumerate().map(|(index, device)| {
            device_row(
                title,
                index + 1,
                device.name.as_ref().into(),
                chosen == Some(&*device.id),
                Some(device.id.clone()),
                pick,
                cx,
            )
        }));
        if devices.is_empty() {
            rows.push(note(format!("No {} found.", title.to_lowercase())));
        }
        if let Some(hint) = hint {
            rows.push(note(hint));
        }
        group(title, rows)
    }
}

fn device_row(
    group: &'static str,
    index: usize,
    name: SharedString,
    selected: bool,
    id: Option<Arc<str>>,
    pick: Pick,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    div()
        .id((group, index))
        .flex()
        .items_center()
        .gap(px(GAP))
        .py(px(ROW_PADDING_Y))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .on_click(cx.listener(move |this, _, _, cx| {
            let id = id.as_deref().map(str::to_owned);
            this.update(|settings| *pick(settings) = id, cx);
        }))
        .text_color(rgb(if selected {
            theme::TEXT_BRIGHT
        } else {
            theme::TEXT
        }))
        .child(radio(selected))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .into_any_element()
}
