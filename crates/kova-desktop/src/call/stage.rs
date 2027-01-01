use std::{cell::Cell, rc::Rc};

use crate::zoom::{px, unzoom};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, EntityId, EventEmitter, FocusHandle,
    KeyBinding, MouseButton, MouseDownEvent, SharedString, Task, WeakEntity, Window, actions,
    canvas, div, prelude::*, rgb,
};
use kova_core::{CallState, VideoFeed};

use crate::{avatar::Avatars, icons, multimedia::Picture, theme, ui::SliderTrack};

use super::{
    CallView, OpenVoiceMenu,
    controls::{Controls, controls},
    layout::{self, Grid},
    moving::Moving,
    square,
    tile::{self, Tile},
    volumes::Volumes,
};

const CONTEXT: &str = "CallStage";
const GAP: f32 = 8.0;
const STRIP_HEIGHT: f32 = 112.0;
const BAR_HEIGHT: f32 = 56.0;
const BAR_BUTTON_SIZE: f32 = 40.0;
const BAR_ICON_SIZE: f32 = 18.0;
const BAR_GAP: f32 = 8.0;
const DOUBLE_CLICK: usize = 2;

pub struct FullscreenChanged;

impl EventEmitter<FullscreenChanged> for CallStage {}

actions!(call_stage, [Unfocus]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Unfocus, Some(CONTEXT))]);
}

struct Feed {
    feed: VideoFeed,
    picture: Entity<Picture>,
    track: SliderTrack,
    _frames: Task<()>,
}

pub struct CallStage {
    call: WeakEntity<CallView>,
    avatars: Rc<Avatars>,
    feeds: Vec<Feed>,
    tiles: Vec<Tile>,
    focused: Option<SharedString>,
    pressed: Option<SharedString>,
    fullscreen: bool,
    focus_handle: FocusHandle,
    area: Rc<Cell<(f32, f32)>>,
    layout: Option<(usize, (f32, f32), Grid)>,
    moving: Moving,
    controls: Option<Controls>,
    sounds_open: bool,
}

impl CallStage {
    pub fn new(call: WeakEntity<CallView>, avatars: Rc<Avatars>, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Volumes>(|_, cx| cx.notify()).detach();
        Self {
            call,
            avatars,
            feeds: Vec::new(),
            tiles: Vec::new(),
            focused: None,
            pressed: None,
            fullscreen: false,
            focus_handle: cx.focus_handle(),
            area: Rc::default(),
            layout: None,
            moving: Moving::default(),
            controls: None,
            sounds_open: false,
        }
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn set_sounds_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.sounds_open = open;
        if let Some(controls) = &mut self.controls {
            controls.sounds_open = open;
        }
        cx.notify();
    }

    pub fn sync(&mut self, state: Option<&CallState>, cx: &mut Context<Self>) {
        let controls = state.map(|state| Controls::of(state, self.sounds_open));
        if controls != self.controls {
            self.controls = controls;
            cx.notify();
        }
        let (participants, videos) = state.map_or((&[][..], &[][..]), |state| {
            (&state.participants[..], &state.videos[..])
        });
        self.feeds.retain(|feed| videos.contains(&feed.feed));
        for feed in videos {
            if !self.feeds.iter().any(|known| &known.feed == feed) {
                let picture = cx.new(|cx| Picture::new(theme::PANEL_RADIUS, cx));
                self.feeds.push(Feed {
                    feed: feed.clone(),
                    picture: picture.clone(),
                    track: SliderTrack::default(),
                    _frames: pump(feed.clone(), picture, cx),
                });
            }
        }
        let tiles = tile::tiles(participants, videos);
        if tiles == self.tiles {
            return;
        }
        let new_screen = tiles
            .iter()
            .find(|tile| {
                tile.screen
                    && tile.feed.is_some()
                    && self.tiles.iter().all(|old| old.key != tile.key)
            })
            .map(|tile| tile.key.clone());
        let keys = |tiles: &[Tile]| -> Vec<SharedString> {
            tiles.iter().map(|tile| tile.key.clone()).collect()
        };
        let moved = keys(&tiles) != keys(&self.tiles);
        self.tiles = tiles;
        let focused_gone = self
            .focused
            .as_ref()
            .is_some_and(|key| self.tiles.iter().all(|tile| &tile.key != key));
        if focused_gone {
            self.focused = None;
            self.set_fullscreen(false, cx);
        }
        if self.focused.is_none() {
            self.focused = new_screen;
        }
        if moved {
            self.moving.start(cx);
        }
        cx.notify();
    }

    fn picture(&self, tile: &Tile, cx: &App) -> Option<Entity<Picture>> {
        let feed = tile.feed.as_ref()?;
        self.feeds
            .iter()
            .find(|known| &known.feed == feed)
            .map(|known| known.picture.clone())
            .filter(|picture| !picture.read(cx).is_empty())
    }

    fn set_fullscreen(&mut self, fullscreen: bool, cx: &mut Context<Self>) {
        if self.fullscreen != fullscreen {
            self.fullscreen = fullscreen;
            cx.emit(FullscreenChanged);
        }
    }

    fn click(
        &mut self,
        key: &SharedString,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if event.click_count() >= DOUBLE_CLICK {
            return;
        }
        self.pressed = (!self.fullscreen).then(|| key.clone());
        self.moving.finish();
        if self.fullscreen {
            self.set_fullscreen(false, cx);
        } else if self.focused.as_ref() == Some(key) {
            self.focused = None;
        } else {
            self.focused = Some(key.clone());
        }
        cx.notify();
    }

    fn watch(&mut self, tile: &Tile, watch: bool, cx: &mut Context<Self>) {
        let device = tile.device.clone();
        let _ = self
            .call
            .update(cx, |call, _| call.watch_stream(device, watch));
        if watch {
            self.focused = Some(tile.key.clone());
        } else if self.focused.as_ref() == Some(&tile.key) {
            self.focused = None;
            self.set_fullscreen(false, cx);
        }
        cx.notify();
    }

    fn watch_control(&self, tile: &Tile, cx: &mut Context<Self>) -> Option<AnyElement> {
        let stage = cx.weak_entity();
        let (offered, shown) = (tile.is_offered(), tile.clone());
        let change = move |cx: &mut App| {
            let _ = stage.update(cx, |stage, cx| stage.watch(&shown, offered, cx));
        };
        if offered {
            return Some(tile::watch_button(change));
        }
        tile.feed
            .as_ref()
            .filter(|feed| feed.screen && !feed.own)
            .map(|_| tile::stop_button(change))
    }

    fn enlarge_pressed(&mut self, cx: &mut Context<Self>) {
        if let Some(key) = self.pressed.take() {
            self.focused = Some(key);
            self.moving.finish();
            self.set_fullscreen(true, cx);
            cx.notify();
        }
    }

    fn unfocus(&mut self, cx: &mut Context<Self>) {
        let dialog_closed = self
            .call
            .update(cx, |call, cx| call.close_dialog(cx))
            .unwrap_or(false);
        if dialog_closed {
            return;
        }
        if !self.fullscreen && self.focused.is_none() {
            return cx.propagate();
        }
        self.moving.finish();
        if self.fullscreen {
            self.set_fullscreen(false, cx);
        } else {
            self.focused = None;
        }
        cx.notify();
    }

    fn grid(&mut self) -> Grid {
        let count = self.tiles.len();
        let area = self.area.get();
        match self.layout {
            Some((cached_count, cached_area, grid))
                if cached_count == count && cached_area == area =>
            {
                grid
            }
            _ => {
                let grid = layout::grid(count, area.0, area.1, GAP);
                self.layout = Some((count, area, grid));
                grid
            }
        }
    }

    fn slot(&self, tile: &Tile, (width, height): (f32, f32)) -> Div {
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .children(tile.feed.clone().map(tile::size_probe))
            .child(self.moving.slot(tile.key.clone()))
    }

    fn render_tile(&self, tile: &Tile, height: f32, cx: &mut Context<Self>) -> AnyElement {
        let key = tile.key.clone();
        let (user_id, name) = (tile.user_id.clone(), tile.name.clone());
        let stream = tile
            .feed
            .as_ref()
            .filter(|feed| feed.screen && !feed.own)
            .and_then(|feed| self.feeds.iter().find(|known| &known.feed == feed))
            .map(|known| tile::stream_volume(tile, &known.track, cx));
        tile::frame(tile)
            .size_full()
            .opacity(self.moving.opacity(&tile.key))
            .on_click(
                cx.listener(move |stage, event, window, cx| stage.click(&key, event, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |stage, event: &MouseDownEvent, _, cx| {
                    let menu = OpenVoiceMenu {
                        user_id: user_id.clone(),
                        name: name.clone().into(),
                        position: event.position,
                    };
                    let _ = stage.call.update(cx, |_, cx| cx.emit(menu));
                }),
            )
            .children(tile::content(
                tile,
                self.picture(tile, cx),
                height,
                &self.avatars,
                cx,
            ))
            .children(stream)
            .children(self.watch_control(tile, cx))
            .into_any_element()
    }

    fn area_probe(&self, stage: EntityId) -> AnyElement {
        let area = self.area.clone();
        canvas(
            move |bounds, _, cx| {
                let size = (unzoom(bounds.size.width), unzoom(bounds.size.height));
                if area.get() != size {
                    area.set(size);
                    cx.notify(stage);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element()
    }

    fn render_grid(&self, size: (f32, f32)) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .justify_center()
            .content_center()
            .gap(px(GAP))
            .children(self.tiles.iter().map(|tile| self.slot(tile, size)))
            .into_any_element()
    }

    fn render_focus(&self, key: &SharedString, main: (f32, f32), other: (f32, f32)) -> AnyElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(
                self.tiles
                    .iter()
                    .find(|tile| &tile.key == key)
                    .map(|tile| self.slot(tile, main)),
            )
            .when(self.others() > 0, |this| {
                this.child(
                    div()
                        .id("call-strip")
                        .flex()
                        .flex_none()
                        .justify_center()
                        .gap(px(GAP))
                        .h(px(STRIP_HEIGHT))
                        .overflow_x_scroll()
                        .children(
                            self.tiles
                                .iter()
                                .filter(|tile| &tile.key != key)
                                .map(|tile| self.slot(tile, other)),
                        ),
                )
            })
            .into_any_element()
    }

    fn others(&self) -> usize {
        if self.fullscreen {
            0
        } else {
            self.tiles.len() - 1
        }
    }

    fn render_tiles(&mut self, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let focused = self
            .focused
            .clone()
            .filter(|key| self.tiles.iter().any(|tile| &tile.key == key));
        let (slots, main, other) = match &focused {
            Some(key) => {
                let (width, height) = self.area.get();
                let focus = layout::focus(self.others(), height, STRIP_HEIGHT, GAP);
                let main = (width, focus.stage_height);
                let other = (focus.strip_tile_width, STRIP_HEIGHT);
                (self.render_focus(key, main, other), main, other)
            }
            None => {
                let grid = self.grid();
                let size = (grid.tile_width, grid.tile_height);
                (self.render_grid(size), size, size)
            }
        };
        let alone = focused.as_ref().filter(|_| self.fullscreen);
        let tiles = self
            .tiles
            .iter()
            .filter(|tile| alone.is_none_or(|key| &tile.key == key))
            .map(|tile| {
                let (_, height) = if focused.as_ref() == Some(&tile.key) {
                    main
                } else {
                    other
                };
                (tile.key.clone(), self.render_tile(tile, height, cx))
            })
            .collect();
        [slots, self.moving.draw(tiles)]
    }

    fn stage_bar(&self, state: Controls, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(BAR_GAP))
            .min_h(px(BAR_HEIGHT))
            .child(
                controls(&self.call, state, BAR_BUTTON_SIZE, BAR_ICON_SIZE)
                    .min_w_0()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(BAR_GAP)),
            )
            .when(self.focused.is_some(), |this| {
                this.child(
                    square(
                        "call-fullscreen",
                        icons::FULLSCREEN,
                        theme::TEXT_SECONDARY,
                        "Full screen",
                    )
                    .on_click(cx.listener(|stage, _, window, cx| {
                        window.focus(&stage.focus_handle, cx);
                        stage.set_fullscreen(true, cx);
                        cx.notify();
                    })),
                )
            })
    }
}

fn pump(feed: VideoFeed, picture: Entity<Picture>, cx: &mut Context<CallStage>) -> Task<()> {
    cx.spawn(async move |stage, cx| {
        while let Some(frame) = feed.next_frame().await {
            let first = picture.update(cx, |picture, cx| {
                let first = picture.is_empty();
                picture.show(frame.width, frame.height, frame.pixels, cx);
                first
            });
            if first && stage.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
        }
    })
}

impl Render for CallStage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.moving.is_moving() {
            window.request_animation_frame();
        }
        let tiles = self.render_tiles(cx);
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|stage, _: &Unfocus, _, cx| stage.unfocus(cx)))
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(theme::BACKGROUND))
            .child(
                div()
                    .id("call-tiles")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .m(px(GAP))
                    .on_click(cx.listener(|stage, event: &ClickEvent, _, cx| {
                        if event.click_count() >= DOUBLE_CLICK {
                            stage.enlarge_pressed(cx);
                        }
                    }))
                    .child(self.area_probe(cx.entity_id()))
                    .child(div().absolute().inset_0().children(tiles)),
            )
            .when(!self.fullscreen, |this| {
                this.children(self.controls.map(|state| self.stage_bar(state, cx)))
            })
    }
}
