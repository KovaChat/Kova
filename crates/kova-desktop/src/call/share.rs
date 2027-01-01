use crate::zoom::px;
use gpui::{
    AnchoredPositionMode, AnyElement, Context, ElementId, FontWeight, SharedString, Window,
    anchored, deferred, div, point, prelude::*, rgb,
};
use kova_core::{
    ShareAudio, ShareFrameRate, ShareOptions, ShareResolution, ShareSettings, ShareSource,
};

use crate::{
    root::title_bar,
    settings::{self, Settings},
    theme, toast,
    ui::{ButtonKind, button, choice, menu_row, section_label, switch},
};

use super::CallView;

const WIDTH: f32 = 440.0;
const PADDING: f32 = 20.0;
const SECTION_GAP: f32 = 14.0;
const GAP: f32 = 6.0;
const ROW_HEIGHT: f32 = 30.0;
const SEGMENT_GAP: f32 = 4.0;
const SOURCE_LIST_HEIGHT: f32 = 168.0;
const PORTAL_NOTE: &str =
    "After you press Start sharing, pick a screen or window in the system dialog.";
const PORTAL_CHOICE: &str = "Window or screen, picked in the system dialog";
const LOADING: &str = "Looking for screens, windows and apps.";
const ALL_AUDIO: &str = "All audio except this call";
const HARDWARE_NOTE: &str = "Uses the GPU video encoder when one is available. On an NVIDIA card it applies after a restart.";

pub struct ShareDraft {
    settings: ShareSettings,
    options: Option<ShareOptions>,
}

impl CallView {
    pub fn open_share(&mut self, cx: &mut Context<Self>) {
        let settings = self
            .state
            .as_ref()
            .and_then(|state| state.screen_share.as_ref())
            .map(|live| live.settings.clone())
            .unwrap_or_else(|| ShareSettings {
                hardware_encoding: cx.global::<Settings>().hardware_encoding,
                ..ShareSettings::default()
            });
        self.share = Some(ShareDraft {
            settings,
            options: None,
        });
        self.client.load_share_options();
        cx.notify();
    }

    pub fn share_options_loaded(&mut self, options: ShareOptions, cx: &mut Context<Self>) {
        if let Some(draft) = &mut self.share {
            draft.options = Some(options);
            cx.notify();
        }
    }

    fn change_share(&mut self, change: impl FnOnce(&mut ShareSettings), cx: &mut Context<Self>) {
        if let Some(draft) = &mut self.share {
            change(&mut draft.settings);
            cx.notify();
        }
    }

    fn go_live(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.share.take() {
            let hardware_encoding = draft.settings.hardware_encoding;
            if cx.global::<Settings>().hardware_encoding != hardware_encoding
                && let Err(error) = settings::change(
                    |settings| settings.hardware_encoding = hardware_encoding,
                    cx,
                )
            {
                toast::report(error, cx);
            }
            self.client.set_screen_share(Some(draft.settings));
        }
        cx.notify();
    }

    pub fn close_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.share.take().is_some() | self.joining.take().is_some();
        cx.notify();
        open
    }

    pub(super) fn stop_share(&mut self, cx: &mut Context<Self>) {
        self.share = None;
        self.client.set_screen_share(None);
        cx.notify();
    }

    fn render_share(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let draft = self.share.as_ref()?;
        let live = self
            .state
            .as_ref()
            .is_some_and(|state| state.screen_share.is_some());
        let settings = &draft.settings;
        let options = draft.options.as_ref();
        let dialog = div()
            .id("share-dialog")
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .w(px(WIDTH))
            .p(px(PADDING))
            .rounded(px(theme::PANEL_RADIUS))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::POPOVER_LINE))
            .text_size(px(theme::TEXT_SIZE))
            .text_color(rgb(theme::TEXT))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(px(theme::TITLE_TEXT_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child(if live {
                        "Screen share settings"
                    } else {
                        "Share your screen"
                    }),
            )
            .child(section("Source", source_choices(settings, options, cx)))
            .child(section(
                "Quality",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(segments(ShareResolution::ALL.iter().map(|&resolution| {
                        segment(
                            ("resolution", resolution as usize),
                            resolution.label(),
                            settings.resolution == resolution,
                            cx,
                            move |settings| settings.resolution = resolution,
                        )
                    })))
                    .child(segments(ShareFrameRate::ALL.iter().map(|&frame_rate| {
                        segment(
                            ("frame-rate", frame_rate as usize),
                            format!("{} fps", frame_rate.frames_per_second()),
                            settings.frame_rate == frame_rate,
                            cx,
                            move |settings| settings.frame_rate = frame_rate,
                        )
                    })))
                    .into_any_element(),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .child(toggle(
                        "share-audio",
                        "Share audio",
                        settings.audio != ShareAudio::Off,
                        cx,
                        |settings| {
                            settings.audio = match settings.audio {
                                ShareAudio::Off => ShareAudio::System,
                                _ => ShareAudio::Off,
                            }
                        },
                    ))
                    .when(settings.audio != ShareAudio::Off, |this| {
                        this.children(audio_choices(settings, options, cx))
                    })
                    // A browser chooses its encoder itself.
                    .when(!cfg!(target_family = "wasm"), |this| {
                        this.child(toggle(
                            "hardware-encoding",
                            "Hardware encoding",
                            settings.hardware_encoding,
                            cx,
                            |settings| settings.hardware_encoding = !settings.hardware_encoding,
                        ))
                        .child(note(HARDWARE_NOTE))
                    }),
            )
            .child(actions(live, cx));
        Some(dialog.into_any_element())
    }

    pub(super) fn render_dialog(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.render_share(cx)?;
        let viewport = window.viewport_size();
        let top = title_bar::height(window);
        Some(
            deferred(
                anchored()
                    .position_mode(AnchoredPositionMode::Window)
                    .position(point(px(0.0), top))
                    .child(
                        div()
                            .id("call-dialog-backdrop")
                            .occlude()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(viewport.width)
                            .h(viewport.height - top)
                            .font_family(theme::TEXT_FONT)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_dialog(cx);
                            }))
                            .child(dialog),
                    ),
            )
            .into_any_element(),
        )
    }
}

fn actions(live: bool, cx: &mut Context<CallView>) -> impl IntoElement {
    let label = if live { "Apply" } else { "Start sharing" };
    div()
        .flex()
        .justify_end()
        .gap(px(GAP))
        .child(
            button("cancel-share", "Cancel", ButtonKind::Quiet).on_click(cx.listener(
                |this, _, _, cx| {
                    this.close_dialog(cx);
                },
            )),
        )
        .when(live, |this| {
            this.child(
                button("stop-share", "Stop sharing", ButtonKind::Danger)
                    .on_click(cx.listener(|this, _, _, cx| this.stop_share(cx))),
            )
        })
        .child(
            button("go-live", label, ButtonKind::Primary)
                .on_click(cx.listener(|this, _, _, cx| this.go_live(cx))),
        )
}

fn section(title: &'static str, body: AnyElement) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(section_label().child(title))
        .child(body)
}

fn note(text: &'static str) -> AnyElement {
    div()
        .w_full()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text)
        .into_any_element()
}

fn source_choices(
    settings: &ShareSettings,
    options: Option<&ShareOptions>,
    cx: &mut Context<CallView>,
) -> AnyElement {
    match options {
        None => note(LOADING),
        Some(options) if options.portal && options.sources.is_empty() => note(PORTAL_NOTE),
        Some(options) => div()
            .id("share-sources")
            .flex()
            .flex_col()
            .max_h(px(SOURCE_LIST_HEIGHT))
            .overflow_y_scroll()
            .child(option_row(
                "source-any",
                if options.portal {
                    PORTAL_CHOICE
                } else {
                    "Whole screen"
                },
                settings.source.is_none(),
                cx,
                |settings| settings.source = None,
            ))
            .children(options.sources.iter().map(|source: &ShareSource| {
                let chosen = source.clone();
                option_row(
                    ("source", source.id as usize),
                    source.title.clone(),
                    settings
                        .source
                        .as_ref()
                        .is_some_and(|current| current.id == source.id),
                    cx,
                    move |settings| settings.source = Some(chosen.clone()),
                )
            }))
            .into_any_element(),
    }
}

fn audio_choices(
    settings: &ShareSettings,
    options: Option<&ShareOptions>,
    cx: &mut Context<CallView>,
) -> Vec<AnyElement> {
    let mut choices = vec![option_row(
        "audio-all",
        ALL_AUDIO,
        settings.audio == ShareAudio::System,
        cx,
        |settings| settings.audio = ShareAudio::System,
    )];
    if let Some(options) = options {
        choices.extend(options.audio_apps.iter().map(|app| {
            let serial = app.serial;
            option_row(
                ("audio-app", serial as usize),
                app.name.clone(),
                settings.audio == ShareAudio::App(serial),
                cx,
                move |settings| settings.audio = ShareAudio::App(serial),
            )
        }));
    }
    choices
}

fn option_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &mut Context<CallView>,
    change: impl Fn(&mut ShareSettings) + 'static,
) -> AnyElement {
    menu_row(id, selected, theme::TEXT_SECONDARY)
        .h(px(ROW_HEIGHT))
        .on_click(cx.listener(move |this, _, _, cx| this.change_share(&change, cx)))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .into_any_element()
}

fn segments(items: impl Iterator<Item = AnyElement>) -> impl IntoElement {
    div().flex().gap(px(SEGMENT_GAP)).children(items)
}

fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    cx: &mut Context<CallView>,
    change: impl Fn(&mut ShareSettings) + 'static,
) -> AnyElement {
    choice(id, label, selected)
        .flex_1()
        .on_click(cx.listener(move |this, _, _, cx| this.change_share(&change, cx)))
        .into_any_element()
}

fn toggle(
    id: &'static str,
    label: &'static str,
    on: bool,
    cx: &mut Context<CallView>,
    change: impl Fn(&mut ShareSettings) + 'static,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            switch(id, on)
                .on_click(cx.listener(move |this, _, _, cx| this.change_share(&change, cx))),
        )
        .into_any_element()
}
