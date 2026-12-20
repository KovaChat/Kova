mod chime;
mod controls;
mod elsewhere;
pub mod incoming;
mod layout;
mod moving;
mod panel;
mod share;
mod sidebar;
mod soundboard;
mod stage;
mod tile;
pub mod volumes;

use std::{rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, EventEmitter, KeyBinding, MouseButton,
    MouseDownEvent, Pixels, Point, SharedString, Stateful, actions, div, point, prelude::*, rgb,
};
use kith_core::{CallState, Client, IncomingCall, RoomSummary};

use crate::{
    avatar::Avatars,
    icons::{self, Icon},
    motion::{Glide, PANEL_SLIDES},
    settings::Settings,
    theme,
    ui::tooltip,
};
use chime::Asked;
use stage::CallStage;

pub use elsewhere::{Elsewhere, ToggleSounds};
pub use sidebar::{MEMBER_ROW_HEIGHT, PARTICIPANT_AVATAR_SIZE, member_row};
pub use soundboard::{OpenPackMenu, OpenSoundMenu, PickSoundEmoji, SoundboardView};
pub use volumes::SavedVolumes;

const BUTTON_SIZE: f32 = 28.0;
const CHAT_PANEL_WIDTH: f32 = 380.0;
const ICON_SIZE: f32 = 18.0;
const GAP: f32 = 4.0;
const BELOW_BUTTON: (f32, f32) = (14.0, 22.0);
const MUTE_SHORTCUT: &str = "Ctrl+Shift+M";
const DEAFEN_SHORTCUT: &str = "Ctrl+Shift+D";

actions!(
    call,
    [
        ToggleMute,
        ToggleDeafen,
        ToggleCamera,
        ToggleScreenShare,
        LeaveCall,
        CloseShareDialog
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-m", ToggleMute, None),
        KeyBinding::new("ctrl-shift-d", ToggleDeafen, None),
        KeyBinding::new("ctrl-shift-c", ToggleCamera, None),
        KeyBinding::new("ctrl-shift-s", ToggleScreenShare, None),
        KeyBinding::new("ctrl-shift-h", LeaveCall, None),
        KeyBinding::new("escape", CloseShareDialog, Some(crate::root::CONTEXT)),
    ]);
    stage::bind_keys(cx);
}

pub struct ShowCall(pub Arc<str>);

pub struct Stage {
    pub view: Entity<CallStage>,
    pub chat: Glide,
    pub fullscreen: bool,
}

pub struct CallView {
    client: Rc<Client>,
    state: Option<CallState>,
    room_name: SharedString,
    stage: Entity<CallStage>,
    stage_open: bool,
    chat_open: bool,
    chat_width: Glide,
    open_room: Option<Arc<str>>,
    video_shown: bool,
    share: Option<share::ShareDraft>,
    avatars: Rc<Avatars>,
    elsewhere: Option<Elsewhere>,
    joining: Option<elsewhere::Joining>,
    incoming: Option<IncomingCall>,
    pub soundboard: Entity<SoundboardView>,
    sounds_open: bool,
    clock: Option<Entity<panel::CallClock>>,
    muted: bool,
    deafened: bool,
    asked: Asked,
}

impl EventEmitter<ShowCall> for CallView {}

pub struct OpenVoiceMenu {
    pub user_id: Arc<str>,
    pub name: SharedString,
    pub position: Point<Pixels>,
}

impl EventEmitter<OpenVoiceMenu> for CallView {}

impl CallView {
    pub fn new(client: Rc<Client>, avatars: Rc<Avatars>, cx: &mut Context<Self>) -> Self {
        let call = cx.weak_entity();
        let soundboard = cx.new(|_| SoundboardView::new(client.clone()));
        let stage = cx.new(|cx| CallStage::new(call, avatars.clone(), cx));
        cx.subscribe(&stage, |_, _, _: &stage::FullscreenChanged, cx| cx.notify())
            .detach();
        Self {
            client,
            state: None,
            room_name: SharedString::default(),
            stage,
            stage_open: true,
            chat_open: false,
            chat_width: Glide::resting(0.0),
            open_room: None,
            video_shown: true,
            share: None,
            soundboard,
            avatars,
            elsewhere: None,
            joining: None,
            incoming: None,
            sounds_open: false,
            clock: None,
            muted: false,
            deafened: false,
            asked: Asked::default(),
        }
    }

    pub fn apply(
        &mut self,
        state: Option<CallState>,
        room_name: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if let Some(room_name) = room_name {
            self.room_name = room_name;
        }
        let new_call = match (&self.state, &state) {
            (Some(old), Some(new)) => old.room_id != new.room_id,
            (None, Some(_)) => true,
            _ => false,
        };
        self.stage
            .update(cx, |stage, cx| stage.sync(state.as_ref(), cx));
        self.soundboard
            .update(cx, |board, cx| board.sync(state.as_ref(), cx));
        if new_call {
            self.clock = None;
        }
        match &state {
            None => {
                self.share = None;
                self.chat_open = false;
                self.chat_width = Glide::resting(0.0);
                self.clock = None;
            }
            Some(state) => {
                if self.clock.is_none()
                    && let Some(connected_at) = state.connected_at
                {
                    self.clock = Some(cx.new(|cx| panel::CallClock::new(connected_at, cx)));
                }
                if new_call {
                    self.restore_audio(state);
                }
            }
        }
        if new_call || state.is_none() {
            self.asked = Asked::default();
        }
        self.state = state;
        self.sound_choice(cx);
        if new_call {
            self.video_shown = true;
        }
        self.sync_video();
        cx.notify();
    }

    pub fn shares_sound(&self, user_id: &str) -> Option<bool> {
        let devices = self
            .state
            .iter()
            .flat_map(|state| &state.participants)
            .filter(|participant| !participant.own && &*participant.user_id == user_id);
        devices
            .map(|participant| participant.screen_share)
            .reduce(|one, other| one || other)
    }

    pub fn set_incoming(&mut self, incoming: Option<IncomingCall>, cx: &mut Context<Self>) {
        self.incoming = incoming;
        cx.notify();
    }

    pub fn set_sounds_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.sounds_open != open {
            self.sounds_open = open;
            self.stage.update(cx, |stage, cx| {
                stage.set_sounds_open(open, cx);
            });
            cx.notify();
        }
    }

    pub fn toggle_sounds(&mut self, cx: &mut Context<Self>) {
        cx.emit(ToggleSounds);
    }

    pub fn has_sounds(&self) -> bool {
        self.state.as_ref().is_some_and(|state| state.sounds)
    }

    pub fn offered_stream(&self, user_id: &str) -> Option<(Arc<str>, bool)> {
        let state = self.state.as_ref()?;
        let sharer = state.participants.iter().find(|participant| {
            !participant.own && participant.screen_share && &*participant.user_id == user_id
        })?;
        let watched = state
            .videos
            .iter()
            .any(|feed| feed.screen && feed.device == sharer.device);
        Some((sharer.device.clone(), watched))
    }

    pub fn watch_stream(&self, device: Arc<str>, watch: bool) {
        self.client.watch_stream(device, watch);
    }

    pub fn leave(&mut self) {
        self.client.leave_call();
    }

    pub fn room_opened(&mut self, room_id: Arc<str>, cx: &mut Context<Self>) {
        self.open_room = Some(room_id);
        self.stage_open = true;
        self.sync_video();
        cx.notify();
    }

    fn restore_audio(&self, state: &CallState) {
        if self.deafened && !state.deafened {
            self.client.set_deafened(true);
        } else if self.muted && !state.muted {
            self.client.set_muted(true);
        }
    }

    pub fn is_muted(&self) -> bool {
        let (muted, deafened) = self.audio();
        muted || deafened
    }

    fn sound_choice(&mut self, cx: &App) {
        let (muted, deafened) = self.audio();
        let chime = self.asked.answer(muted, deafened);
        if let Some(chime) = chime.filter(|_| cx.global::<Settings>().mute_sounds) {
            chime.play();
        }
    }

    fn audio(&self) -> (bool, bool) {
        self.state
            .as_ref()
            .map_or((self.muted, self.deafened), |state| {
                (state.muted, state.deafened)
            })
    }

    pub fn is_deafened(&self) -> bool {
        self.audio().1
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.audio().0;
        self.asked.muted = Some(self.muted);
        if self.state.is_some() {
            self.client.set_muted(self.muted);
        } else {
            self.sound_choice(cx);
        }
        cx.notify();
    }

    pub fn toggle_deafen(&mut self, cx: &mut Context<Self>) {
        self.deafened = !self.audio().1;
        self.asked.deafened = Some(self.deafened);
        if self.state.is_some() {
            self.client.set_deafened(self.deafened);
        } else {
            self.sound_choice(cx);
        }
        cx.notify();
    }

    pub fn toggle_screen_share(&mut self, cx: &mut Context<Self>) {
        match &self.state {
            Some(state) if state.screen_share.is_some() => self.stop_share(cx),
            Some(_) => self.open_share(cx),
            None => {}
        }
    }

    pub fn toggle_camera(&mut self) {
        if let Some(state) = &self.state {
            self.client.set_camera(!state.camera);
        }
    }

    fn toggle_stage(&mut self, cx: &mut Context<Self>) {
        self.stage_open = !self.stage_open;
        self.sync_video();
        cx.notify();
    }

    pub fn show_chat(&mut self, room_id: &str, cx: &mut Context<Self>) {
        if self.connected_to(room_id) && !self.chat_open {
            self.toggle_chat(cx);
        }
    }

    fn toggle_chat(&mut self, cx: &mut Context<Self>) {
        self.chat_open = !self.chat_open;
        let width = if self.chat_open {
            CHAT_PANEL_WIDTH
        } else {
            0.0
        };
        self.chat_width.aim(width, PANEL_SLIDES, cx);
        cx.notify();
    }

    fn show_call(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = &self.state {
            self.stage_open = true;
            cx.emit(ShowCall(state.room_id.clone()));
            self.sync_video();
            cx.notify();
        }
    }

    fn sync_video(&mut self) {
        let Some(state) = &self.state else {
            return;
        };
        let visible = self.stage_open && self.open_room.as_ref() == Some(&state.room_id);
        if visible != self.video_shown {
            self.video_shown = visible;
            self.client.show_video(visible);
        }
    }

    fn in_room(&self, room_id: &str) -> Option<&CallState> {
        self.state
            .as_ref()
            .filter(|state| &*state.room_id == room_id)
    }

    pub fn connected_to(&self, room_id: &str) -> bool {
        self.in_room(room_id).is_some()
    }

    pub fn stage(&self, room_id: &str, cx: &App) -> Option<Stage> {
        self.in_room(room_id).filter(|_| self.stage_open)?;
        Some(Stage {
            view: self.stage.clone(),
            chat: self.chat_width,
            fullscreen: self.stage.read(cx).is_fullscreen(),
        })
    }

    pub fn voice(&self, room_id: &str, user_id: &str) -> Option<sidebar::Voice> {
        let state = self.in_room(room_id)?;
        let mut devices = state
            .participants
            .iter()
            .filter(|participant| &*participant.user_id == user_id)
            .peekable();
        devices.peek()?;
        Some(devices.fold(sidebar::Voice::SILENT, sidebar::Voice::merge))
    }
}

pub fn render_stage(stage: &Stage, chat: Option<(AnyElement, AnyElement)>) -> AnyElement {
    let Some((timeline, composer)) = chat else {
        return div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(stage.view.clone())
            .into_any_element();
    };
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .child(div().flex_1().min_w_0().h_full().child(stage.view.clone()))
        .child(
            div()
                .flex_none()
                .w(px(stage.chat.value()))
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .w(px(CHAT_PANEL_WIDTH))
                        .h_full()
                        .child(timeline)
                        .child(composer),
                ),
        )
        .into_any_element()
}

pub fn render_fullscreen(stage: Stage) -> AnyElement {
    div()
        .id("call-fullscreen-stage")
        .absolute()
        .inset_0()
        .occlude()
        .child(stage.view)
        .into_any_element()
}

pub fn header_actions(
    call: &Entity<CallView>,
    room: &RoomSummary,
    room_name: &SharedString,
    may_join: bool,
    cx: &App,
) -> AnyElement {
    let view = call.read(cx);
    if view.in_room(&room.id).is_none() {
        if !may_join {
            let count = room.call_members.len();
            return div()
                .when(count > 0, |this| this.child(voice_count(count)))
                .into_any_element();
        }
        let call = call.clone();
        let room_id = room.id.clone();
        let room_name = room_name.clone();
        let members = room.call_members.clone();
        let count = room.call_members.len();
        let label: SharedString = match count {
            0 => "Join voice".into(),
            1 => "Join voice, 1 person is in the call".into(),
            _ => format!("Join voice, {count} people are in the call").into(),
        };
        return div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP))
            .when(count > 0, |this| this.child(voice_count(count)))
            .child(
                square(
                    "join-voice",
                    icons::PHONE,
                    if count > 0 {
                        theme::LIVE
                    } else {
                        theme::TEXT_SECONDARY
                    },
                    label,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        call.update(cx, |call, cx| {
                            call.join(
                                room_id.clone(),
                                room_name.clone(),
                                members.clone(),
                                event.position + point(px(BELOW_BUTTON.0), px(BELOW_BUTTON.1)),
                                cx,
                            )
                        })
                    },
                ),
            )
            .into_any_element();
    }
    let (stage_open, chat_open) = (view.stage_open, view.chat_open);
    let toggle_stage = call.clone();
    let toggle_chat = call.clone();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .child(voice_count(room.call_members.len().max(1)))
        .child(
            square(
                "toggle-call-view",
                icons::GRID,
                if stage_open {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT_SECONDARY
                },
                if stage_open {
                    "Close call view"
                } else {
                    "Call view"
                },
            )
            .on_click(move |_, _, cx| toggle_stage.update(cx, |call, cx| call.toggle_stage(cx))),
        )
        .when(stage_open, |this| {
            this.child(
                square(
                    "toggle-call-chat",
                    icons::MESSAGE,
                    if chat_open {
                        theme::TEXT_BRIGHT
                    } else {
                        theme::TEXT_SECONDARY
                    },
                    if chat_open { "Hide chat" } else { "Show chat" },
                )
                .on_click(move |_, _, cx| toggle_chat.update(cx, |call, cx| call.toggle_chat(cx))),
            )
        })
        .into_any_element()
}

fn voice_count(count: usize) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::LIVE))
        .child(icons::VOLUME)
        .child(SharedString::from(count.to_string()))
}

fn square(
    id: impl Into<ElementId>,
    icon: Icon,
    color: u32,
    label: impl Into<SharedString> + 'static,
) -> Stateful<Div> {
    button(id, icon, color, label, BUTTON_SIZE, ICON_SIZE)
}

fn button(
    id: impl Into<ElementId>,
    icon: Icon,
    color: u32,
    label: impl Into<SharedString> + 'static,
    size: f32,
    icon_size: f32,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(theme::RADIUS))
        .text_size(px(icon_size))
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::FIELD)))
        .tooltip(tooltip(label))
        .child(icon)
}

fn shortcut_label(action: &str, shortcut: &str) -> SharedString {
    format!("{action} ({shortcut})").into()
}
