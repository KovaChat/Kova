use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, MouseDownEvent, SharedString, Stateful, div, prelude::*, rgb,
};
use kith_core::{Emoji, Sound, SoundPack, SoundPlace};

use crate::{
    emoji::render_emoji,
    files, icons, theme,
    ui::{icon_button, section_label},
};

use super::{GAP, OpenPackMenu, OpenSoundMenu, SoundboardView};

const TILE_WIDTH: f32 = 77.0;
const TILE_HEIGHT: f32 = 76.0;
const TILE_PADDING: f32 = 6.0;
const EMOJI_SIZE: f32 = 30.0;
const PACK_GAP: f32 = 18.0;
const HINT: &str =
    "Add short sounds that everyone in the call can play. You can also drop an audio file here.";

impl SoundboardView {
    pub(super) fn render_board(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(board) = &self.loaded else {
            return quiet("Loading the sounds");
        };
        let new_place = self.new_place();
        let has_own = new_place.as_ref().is_some_and(|place| {
            board
                .packs
                .iter()
                .any(|pack| pack.room_id == place.pack_room_id && pack.can_edit)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(PACK_GAP))
            .when(self.deafened, |this| {
                this.child(quiet("Turn your sound on to play sounds."))
            })
            .when(board.packs.is_empty(), |this| {
                this.child(quiet(if new_place.is_some() {
                    HINT
                } else {
                    "This room has no sounds yet."
                }))
            })
            .children(
                board
                    .packs
                    .iter()
                    .enumerate()
                    .filter_map(|(index, pack)| self.render_pack(index, pack, cx)),
            )
            .children(
                new_place
                    .filter(|_| !has_own)
                    .map(|place| grid(vec![add_tile("add-first", place, cx)])),
            )
            .into_any_element()
    }

    fn render_pack(
        &self,
        index: usize,
        pack: &SoundPack,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let place = self.place(pack)?;
        let mut tiles: Vec<AnyElement> = pack
            .sounds
            .iter()
            .enumerate()
            .map(|(place, sound)| self.render_sound((index, place), sound, pack, cx))
            .collect();
        if pack.can_edit {
            tiles.push(add_tile(("add", index), place.clone(), cx));
        }
        let everywhere = pack.everywhere;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            section_label()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(SharedString::from(pack.name.clone())),
                        )
                        .child(
                            icon_button(("pack-menu", index), icons::MORE, "More").on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(OpenPackMenu {
                                        place: place.clone(),
                                        everywhere,
                                        position: event.position,
                                    });
                                }),
                            ),
                        ),
                )
                .child(grid(tiles))
                .into_any_element(),
        )
    }

    fn render_sound(
        &self,
        (pack_index, index): (usize, usize),
        sound: &Sound,
        pack: &SoundPack,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let playing = self.pressed.as_ref() == Some(&sound.url);
        let picture = match &sound.emoji {
            Some(key) => render_emoji(&Emoji::from_key(key, None), EMOJI_SIZE, cx),
            None => icons::MUSIC.size(EMOJI_SIZE).into_any_element(),
        };
        let (played, opened) = (sound.clone(), sound.clone());
        let (place, can_edit) = (self.place(pack), pack.can_edit);
        let id = SharedString::from(format!("sound:{pack_index}:{index}"));
        tile(id, picture, sound.name.clone().into())
            .when(playing, |this| this.bg(rgb(theme::SELECTED)))
            .when(self.deafened, |this| this.text_color(rgb(theme::DIM)))
            .when(!self.deafened, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::SELECTED)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.pressed = Some(played.url.clone());
                        this.client.play_sound(played.clone());
                        cx.notify();
                    }))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                    if let Some(place) = &place {
                        cx.emit(OpenSoundMenu {
                            sound: opened.clone(),
                            place: place.clone(),
                            can_edit,
                            position: event.position,
                        });
                    }
                }),
            )
            .into_any_element()
    }

    fn pick_file(&mut self, place: SoundPlace, cx: &mut Context<Self>) {
        files::pick_one("Open", cx, |this, path, cx| this.open_file(place, path, cx));
    }
}

fn quiet(text: &'static str) -> AnyElement {
    div()
        .whitespace_normal()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text)
        .into_any_element()
}

fn grid(tiles: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .gap(px(GAP))
        .children(tiles)
        .into_any_element()
}

fn tile(
    id: impl Into<gpui::ElementId>,
    picture: AnyElement,
    name: SharedString,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(TILE_PADDING))
        .w(px(TILE_WIDTH))
        .h(px(TILE_HEIGHT))
        .px(px(TILE_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(picture)
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .child(name),
        )
}

fn add_tile(
    id: impl Into<gpui::ElementId>,
    place: SoundPlace,
    cx: &mut Context<SoundboardView>,
) -> AnyElement {
    tile(
        id,
        icons::ADD.size(EMOJI_SIZE).into_any_element(),
        "Add".into(),
    )
    .text_color(rgb(theme::MUTED))
    .cursor_pointer()
    .hover(|style| {
        style
            .bg(rgb(theme::SELECTED))
            .text_color(rgb(theme::TEXT_BRIGHT))
    })
    .on_click(cx.listener(move |this, _, _, cx| this.pick_file(place.clone(), cx)))
    .into_any_element()
}
