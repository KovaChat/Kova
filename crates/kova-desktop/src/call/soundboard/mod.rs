mod board;
mod cut;
mod editor;
mod waveform;

use std::{path::PathBuf, rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, EventEmitter, ExternalPaths, Pixels, Point, SharedString, Window, div,
    prelude::*,
};
use kova_core::{
    CallState, Client, Emoji, Sound, SoundCommand, SoundEvent, SoundPack, SoundPlace, Soundboard,
};

use editor::Editor;

const PADDING: f32 = 14.0;
const GAP: f32 = 8.0;
const DEFAULT_PACK: &str = "";

pub struct OpenSoundMenu {
    pub sound: Sound,
    pub place: SoundPlace,
    pub can_edit: bool,
    pub position: Point<Pixels>,
}

pub struct OpenPackMenu {
    pub place: SoundPlace,
    pub everywhere: bool,
    pub position: Point<Pixels>,
}

pub struct PickSoundEmoji(pub Point<Pixels>);

pub struct SoundboardView {
    client: Rc<Client>,
    room_id: Option<Arc<str>>,
    loaded: Option<Soundboard>,
    editor: Option<Editor>,
    pressed: Option<Arc<str>>,
    deafened: bool,
}

impl EventEmitter<OpenSoundMenu> for SoundboardView {}
impl EventEmitter<OpenPackMenu> for SoundboardView {}
impl EventEmitter<PickSoundEmoji> for SoundboardView {}

impl SoundboardView {
    pub fn new(client: Rc<Client>) -> Self {
        Self {
            client,
            room_id: None,
            loaded: None,
            editor: None,
            pressed: None,
            deafened: false,
        }
    }

    pub fn sync(&mut self, state: Option<&CallState>, cx: &mut Context<Self>) {
        let room_id = state.map(|state| state.room_id.clone());
        if room_id != self.room_id {
            self.close_editor(cx);
            self.loaded = None;
            self.room_id = room_id;
        }
        let deafened = state.is_some_and(|state| state.deafened);
        let playing = state.is_some_and(|state| {
            let own = state.participants.iter().find(|person| person.own);
            own.is_some_and(|own| own.sound.is_some())
        });
        let pressed = self.pressed.clone().filter(|_| playing);
        if deafened != self.deafened || pressed != self.pressed {
            self.deafened = deafened;
            self.pressed = pressed;
            cx.notify();
        }
    }

    pub fn load(&self) {
        if let Some(room_id) = &self.room_id {
            self.client.sounds(SoundCommand::Load(room_id.clone()));
        }
    }

    pub fn handle(&mut self, event: SoundEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            SoundEvent::Board(board) if Some(&board.room_id) == self.room_id.as_ref() => {
                self.loaded = Some(board);
            }
            SoundEvent::Board(_) => return,
            SoundEvent::Opened(draft) => self.opened(draft, window, cx),
            SoundEvent::Previewing(playing) => self.previewing(playing),
            SoundEvent::Saved(done) => self.saved(done, cx),
        }
        cx.notify();
    }

    pub fn editor_title(&self) -> Option<&'static str> {
        self.editor.as_ref().map(Editor::title)
    }

    pub fn emoji_picked(&mut self, emoji: Option<Emoji>, cx: &mut Context<Self>) {
        if let Some(editor) = &mut self.editor {
            editor.emoji = emoji;
            cx.notify();
        }
    }

    pub fn preview(&self, sound: Sound) {
        self.client.sounds(SoundCommand::PreviewSound(sound));
    }

    pub fn remove(&self, place: SoundPlace, shortcode: Arc<str>) {
        self.client
            .sounds(SoundCommand::Remove { place, shortcode });
    }

    pub fn set_everywhere(&self, place: SoundPlace, on: bool) {
        self.client
            .sounds(SoundCommand::SetEverywhere { place, on });
    }

    fn place(&self, pack: &SoundPack) -> Option<SoundPlace> {
        Some(SoundPlace {
            room_id: self.room_id.clone()?,
            pack_room_id: pack.room_id.clone(),
            state_key: pack.state_key.clone(),
        })
    }

    fn new_place(&self) -> Option<SoundPlace> {
        let room_id = self.room_id.clone()?;
        let board = self.loaded.as_ref()?;
        let own = board
            .packs
            .iter()
            .find(|pack| pack.room_id == room_id && pack.can_edit);
        match own {
            Some(pack) => self.place(pack),
            None => board.can_add.then(|| SoundPlace {
                pack_room_id: room_id.clone(),
                state_key: DEFAULT_PACK.into(),
                room_id,
            }),
        }
    }

    fn drop_file(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        if let (Some(place), Some(path)) = (self.new_place(), paths.paths().first()) {
            self.open_file(place, PathBuf::from(path), cx);
        }
    }
}

impl Render for SoundboardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body: AnyElement = if self.editor.is_some() {
            self.render_editor(window, cx)
        } else {
            self.render_board(cx)
        };
        div()
            .id("soundboard")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .p(px(PADDING))
            .gap(px(GAP))
            .overflow_y_scroll()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.drop_file(paths, cx)))
            .child(body)
    }
}

fn seconds(duration_ms: u64) -> SharedString {
    format!("{:.1} s", duration_ms as f64 / 1000.0).into()
}
