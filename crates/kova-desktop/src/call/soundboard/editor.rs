use kova_platform::clock::Instant;
use std::{path::PathBuf, rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, MouseButton, MouseDownEvent, SharedString,
    Subscription, Window, div, prelude::*, rgb,
};
use kova_core::{Emoji, Sound, SoundCommand, SoundDraft, SoundPlace, UploadSource};

use crate::{
    emoji::render_emoji,
    icons,
    input::{Submitted, TextInput},
    skeleton, theme,
    ui::{ButtonKind, button, icon_button, tooltip},
};

use super::{
    GAP, PickSoundEmoji, SoundboardView,
    cut::{Cut, Grip},
    seconds,
    waveform::{self, Area, Waveform},
};

const SECTION_GAP: f32 = 16.0;
const FIELD_HEIGHT: f32 = 40.0;
const FIELD_PADDING: f32 = 10.0;
const EMOJI_SIZE: f32 = 22.0;
const PLAY_SIZE: f32 = 18.0;

enum Stage {
    Loading,
    New {
        peaks: Rc<[f32]>,
        cut: Cut,
        area: Area,
        overview: Area,
        moving: bool,
        grip: Option<Grip>,
        handles: [FocusHandle; 2],
    },
    Existing(Sound),
}

pub struct Editor {
    place: SoundPlace,
    stage: Stage,
    name: Entity<TextInput>,
    pub emoji: Option<Emoji>,
    saving: bool,
    playing: Option<Instant>,
    _submitted: Subscription,
}

impl Editor {
    fn new(place: SoundPlace, stage: Stage, cx: &mut Context<SoundboardView>) -> Self {
        let name = cx.new(|cx| TextInput::new("Name", false, cx));
        Self {
            place,
            stage,
            _submitted: cx.subscribe(&name, |this, _, _: &Submitted, cx| this.save(cx)),
            name,
            emoji: None,
            saving: false,
            playing: None,
        }
    }

    pub fn title(&self) -> &'static str {
        match self.stage {
            Stage::Existing(_) => "Edit sound",
            Stage::Loading | Stage::New { .. } => "New sound",
        }
    }

    fn cut(&mut self) -> Option<(&mut Cut, &mut Option<Grip>)> {
        match &mut self.stage {
            Stage::New { cut, grip, .. } => Some((cut, grip)),
            Stage::Loading | Stage::Existing(_) => None,
        }
    }
}

impl SoundboardView {
    pub(super) fn open_file(&mut self, place: SoundPlace, path: PathBuf, cx: &mut Context<Self>) {
        self.close_editor(cx);
        self.editor = Some(Editor::new(place, Stage::Loading, cx));
        self.client
            .sounds(SoundCommand::Open(UploadSource::Path(path)));
        cx.notify();
    }

    pub fn edit(
        &mut self,
        place: SoundPlace,
        sound: Sound,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_editor(cx);
        let (name, emoji) = (sound.name.clone(), sound.emoji.clone());
        let mut editor = Editor::new(place, Stage::Existing(sound), cx);
        editor.emoji = emoji.map(|key| Emoji::from_key(&key, None));
        fill_name(&editor, &name, window, cx);
        self.editor = Some(editor);
        cx.notify();
    }

    pub(super) fn opened(
        &mut self,
        draft: Option<SoundDraft>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self
            .editor
            .as_mut()
            .filter(|editor| matches!(editor.stage, Stage::Loading))
        else {
            return;
        };
        let Some(draft) = draft else {
            self.editor = None;
            return;
        };
        editor.stage = Stage::New {
            peaks: draft.peaks.into(),
            cut: Cut::new(draft.duration_ms),
            area: Area::default(),
            overview: Area::default(),
            moving: false,
            grip: None,
            handles: [cx.focus_handle(), cx.focus_handle()],
        };
        fill_name(editor, &draft.name, window, cx);
    }

    pub fn close_editor(&mut self, cx: &mut Context<Self>) {
        if self.editor.take().is_some() {
            self.client.sounds(SoundCommand::StopPreview);
            self.client.sounds(SoundCommand::Close);
            cx.notify();
        }
    }

    pub(super) fn previewing(&mut self, playing: bool) {
        if let Some(editor) = &mut self.editor {
            editor.playing = playing.then(Instant::now);
        }
    }

    pub(super) fn saved(&mut self, done: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut().filter(|editor| editor.saving) else {
            return;
        };
        editor.saving = false;
        if done {
            self.close_editor(cx);
        }
    }

    pub(super) fn grab(&mut self, grip: Grip, at_ms: u64, cx: &mut Context<Self>) {
        if let Some((_, held)) = self.editor.as_mut().and_then(Editor::cut) {
            *held = Some(grip);
            self.drag(grip, at_ms, cx);
        }
    }

    pub(super) fn drag(&mut self, grip: Grip, at_ms: u64, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let Some((cut, _)) = editor.cut() else {
            return;
        };
        let before = *cut;
        cut.drag(grip, at_ms);
        if *cut != before {
            if editor.playing.take().is_some() {
                self.client.sounds(SoundCommand::StopPreview);
            }
            cx.notify();
        }
    }

    pub(super) fn show_part(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if let Stage::New { cut, moving, .. } = &mut editor.stage {
            cut.show(fraction);
            *moving = true;
        }
        if editor.playing.take().is_some() {
            self.client.sounds(SoundCommand::StopPreview);
        }
        cx.notify();
    }

    pub(super) fn drop_grip(&mut self, cx: &mut Context<Self>) {
        if let Some(Editor {
            stage: Stage::New { moving, .. },
            ..
        }) = &mut self.editor
            && std::mem::take(moving)
        {
            cx.notify();
        }
        if let Some((_, held)) = self.editor.as_mut().and_then(Editor::cut)
            && held.take().is_some()
        {
            cx.notify();
        }
    }

    pub(super) fn nudge(&mut self, grip: Grip, step: u64, later: bool, cx: &mut Context<Self>) {
        let Some((cut, _)) = self.editor.as_mut().and_then(Editor::cut) else {
            return;
        };
        let at = match grip {
            Grip::End => cut.end_ms,
            Grip::Start | Grip::Part { .. } => cut.start_ms,
        };
        let to = if later {
            at + step
        } else {
            at.saturating_sub(step)
        };
        self.drag(grip, to, cx);
    }

    fn toggle_preview(&mut self) {
        let Some(editor) = &self.editor else {
            return;
        };
        self.client.sounds(match &editor.stage {
            _ if editor.playing.is_some() => SoundCommand::StopPreview,
            Stage::Loading => return,
            Stage::New { cut, .. } => SoundCommand::Preview {
                start_ms: cut.start_ms,
                end_ms: cut.end_ms,
            },
            Stage::Existing(sound) => SoundCommand::PreviewSound(sound.clone()),
        });
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut().filter(|editor| !editor.saving) else {
            return;
        };
        let name = editor.name.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let emoji = editor.emoji.as_ref().map(|emoji| emoji.key.to_string());
        let place = editor.place.clone();
        match &editor.stage {
            Stage::Loading => {}
            Stage::New { cut, .. } => {
                editor.saving = true;
                self.client.sounds(SoundCommand::Save {
                    place,
                    name,
                    emoji,
                    start_ms: cut.start_ms,
                    end_ms: cut.end_ms,
                });
                cx.notify();
            }
            Stage::Existing(sound) => {
                let shortcode: Arc<str> = sound.shortcode.clone();
                editor.saving = true;
                self.client.sounds(SoundCommand::Edit {
                    place,
                    shortcode,
                    name,
                    emoji,
                });
                cx.notify();
            }
        }
    }

    pub(super) fn render_editor(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.editor else {
            return div().into_any_element();
        };
        let mut overview = None;
        let (waveform, length) = match &editor.stage {
            Stage::Loading => {
                return div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(skeleton::spinner(cx))
                    .into_any_element();
            }
            Stage::Existing(_) => (None, None),
            Stage::New {
                peaks,
                cut,
                area,
                overview: overview_area,
                moving,
                grip,
                handles,
            } => {
                overview = cut
                    .is_zoomed()
                    .then(|| waveform::render_overview(peaks, *cut, overview_area, *moving, cx));
                let duration = cut.duration_ms();
                let playhead = editor.playing.map(|started| {
                    window.request_animation_frame();
                    (started.elapsed().as_secs_f32() * 1000.0 / duration.max(1) as f32).min(1.0)
                });
                let waveform = Waveform {
                    peaks,
                    cut: *cut,
                    area,
                    grip: *grip,
                    playhead,
                    handles,
                };
                (
                    Some(waveform::render(waveform, cx)),
                    Some(seconds(duration)),
                )
            }
        };
        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(overview)
                    .children(waveform)
                    .child(render_preview(editor.playing.is_some(), length, cx)),
            )
            .child(render_name(editor, cx))
            .child(
                div().flex().justify_end().child(
                    button(
                        "save-sound",
                        if editor.saving { "Saving" } else { "Save" },
                        ButtonKind::Primary,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                ),
            )
            .into_any_element()
    }
}

fn fill_name(editor: &Editor, name: &str, window: &mut Window, cx: &mut Context<SoundboardView>) {
    editor
        .name
        .update(cx, |input, cx| input.set_text(name, window, cx));
    let focus = gpui::Focusable::focus_handle(&editor.name, cx);
    window.focus(&focus, cx);
}

fn render_preview(
    playing: bool,
    length: Option<SharedString>,
    cx: &mut Context<SoundboardView>,
) -> AnyElement {
    let (icon, label) = if playing {
        (icons::PAUSE, "Stop")
    } else {
        (icons::PLAY, "Play")
    };
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(
            icon_button("preview-sound", icon, label)
                .text_size(px(PLAY_SIZE))
                .on_click(cx.listener(|this, _, _, _| this.toggle_preview())),
        )
        .child(div().flex_1().min_w_0().child("Only you hear this."))
        .children(length.map(|length| div().text_color(rgb(theme::TEXT_SECONDARY)).child(length)))
        .into_any_element()
}

fn render_name(editor: &Editor, cx: &mut Context<SoundboardView>) -> AnyElement {
    let chosen = editor.emoji.is_some();
    let picture = match &editor.emoji {
        Some(emoji) => render_emoji(emoji, EMOJI_SIZE, cx),
        None => icons::EMOJI.size(EMOJI_SIZE).into_any_element(),
    };
    div()
        .flex()
        .gap(px(GAP))
        .child(
            div()
                .id("sound-emoji")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(FIELD_HEIGHT))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SELECTED)))
                .tooltip(tooltip(if chosen {
                    "Change the emoji"
                } else {
                    "Choose an emoji"
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        cx.emit(PickSoundEmoji(event.position));
                    }),
                )
                .child(picture),
        )
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .h(px(FIELD_HEIGHT))
                .px(px(FIELD_PADDING))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(div().flex_1().min_w_0().child(editor.name.clone())),
        )
        .when(chosen, |this| {
            this.child(
                icon_button("remove-emoji", icons::CLOSE, "Remove the emoji")
                    .h(px(FIELD_HEIGHT))
                    .on_click(cx.listener(|this, _, _, cx| this.emoji_picked(None, cx))),
            )
        })
        .into_any_element()
}
