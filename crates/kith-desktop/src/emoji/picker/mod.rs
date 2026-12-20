mod grid;
mod header;
mod stickers;

use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    Anchor, App, BorrowAppContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    KeyBinding, ListAlignment, ListOffset, ListState, MouseButton, Pixels, Point, ScrollStrategy,
    SharedString, Subscription, UniformListScrollHandle, Window, actions, anchored, deferred, div,
    prelude::*,
};
use kith_core::{Emoji, EmojiCategory, EmojiCommand, MediaRef, Sticker, search_emoji};

use crate::{
    icons::{self, Icon},
    input::TextInput,
    motion,
    ui::popover,
};

use super::{CopySource, EmojiStore};

const CONTEXT: &str = "EmojiPicker";
const SEARCH_CONTEXT: &str = "EmojiPickerSearch";
const COLUMNS: usize = 9;
const CELL: f32 = 36.0;
const PADDING: f32 = 8.0;
const WIDTH: f32 = COLUMNS as f32 * CELL + 3.0 * PADDING;
const HEIGHT: f32 = 440.0;
const SEARCH_LIMIT: usize = 90;
const LAYER: usize = 3;
const WINDOW_MARGIN: f32 = 8.0;
const STICKER_COLUMNS: usize = 4;
const STICKER_CELL: f32 = COLUMNS as f32 * CELL / STICKER_COLUMNS as f32;
const STICKER_OVERDRAW: f32 = 200.0;

actions!(emoji_picker, [ClosePicker, PickFirst]);

pub fn bind_keys(cx: &mut App) {
    let search = format!("{SEARCH_CONTEXT} > TextInput");
    cx.bind_keys([
        KeyBinding::new("escape", ClosePicker, Some(CONTEXT)),
        KeyBinding::new("enter", PickFirst, Some(search.as_str())),
    ]);
}

pub struct Picked {
    pub emoji: Emoji,
}

pub struct PickedSticker {
    pub sticker: Sticker,
}

pub struct PickerClosed;

enum SectionIcon {
    Icon(Icon),
    Pack(Option<MediaRef>),
}

struct Section {
    icon: SectionIcon,
    label: SharedString,
    emoji: Arc<[Emoji]>,
}

#[derive(Clone, Copy)]
enum Row {
    Header(usize),
    Cells { section: usize, start: usize },
}

pub struct EmojiPicker {
    focus_handle: FocusHandle,
    search: Entity<TextInput>,
    query: SharedString,
    open: bool,
    position: Point<Pixels>,
    tone: Option<u8>,
    categories: Vec<Arc<[Emoji]>>,
    sections: Vec<Section>,
    rows: Vec<Row>,
    section_rows: Vec<usize>,
    built: Option<u64>,
    hovered: Option<Emoji>,
    choosing_tone: bool,
    scroll: UniformListScrollHandle,
    allow_stickers: bool,
    stickers: bool,
    sticker_list: ListState,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<Picked> for EmojiPicker {}

impl EventEmitter<PickedSticker> for EmojiPicker {}

impl EventEmitter<PickerClosed> for EmojiPicker {}

impl Focusable for EmojiPicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EmojiPicker {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new("Search emoji", false, cx));
        let search_subscription = cx.observe(&search, |this, search, cx| {
            if search.read(cx).text() != this.query.as_ref() {
                this.query = search.read(cx).text().to_string().into();
                this.built = None;
                this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
        });
        let store_subscription = cx.observe_global::<EmojiStore>(|this, cx| {
            if this.open {
                cx.notify();
            }
        });
        Self {
            focus_handle: cx.focus_handle(),
            search,
            query: SharedString::default(),
            open: false,
            position: Point::default(),
            tone: None,
            categories: Vec::new(),
            sections: Vec::new(),
            rows: Vec::new(),
            section_rows: Vec::new(),
            built: None,
            hovered: None,
            choosing_tone: false,
            scroll: UniformListScrollHandle::new(),
            allow_stickers: false,
            stickers: false,
            sticker_list: ListState::new(0, ListAlignment::Top, px(STICKER_OVERDRAW)),
            _subscriptions: [search_subscription, store_subscription],
        }
    }

    pub fn open(
        &mut self,
        position: Point<Pixels>,
        allow_stickers: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open = true;
        self.position = position;
        self.search
            .update(cx, |search, cx| search.clear(window, cx));
        self.allow_stickers = allow_stickers;
        self.stickers &= allow_stickers;
        self.choosing_tone = false;
        self.hovered = None;
        self.built = None;
        cx.update_global::<EmojiStore, _>(|store, _| store.ensure_packs());
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        let focus = self.search.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.open) {
            cx.emit(PickerClosed);
            cx.notify();
        }
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.search
            .update(cx, |search, cx| search.clear(window, cx));
        self.query = SharedString::default();
        self.sections.clear();
        self.rows.clear();
        self.section_rows.clear();
        self.built = None;
        cx.emit(PickerClosed);
        cx.notify();
    }

    fn pick(&mut self, emoji: Emoji, keep_open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.stickers {
            let Some(sticker) = cx.global::<EmojiStore>().sticker(&emoji.key).cloned() else {
                return;
            };
            cx.emit(PickedSticker { sticker });
        } else {
            cx.global::<EmojiStore>()
                .command(EmojiCommand::Used(emoji.clone()));
            cx.emit(Picked { emoji });
        }
        if !keep_open {
            self.close(window, cx);
        }
    }

    fn source(&self, emoji: &Emoji, cx: &App) -> CopySource {
        cx.global::<EmojiStore>()
            .sticker(&emoji.key)
            .filter(|_| self.stickers)
            .map_or_else(|| CopySource::emoji(emoji.clone()), CopySource::sticker)
    }

    fn toggle_favorite(&self, emoji: Emoji, cx: &App) {
        if self.stickers {
            return;
        }
        let store = cx.global::<EmojiStore>();
        let on = !store.settings().is_favorite(&emoji);
        store.command(EmojiCommand::SetFavorite { emoji, on });
    }

    fn manage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        super::open_manager(window, cx);
    }

    fn copy_to_pack(&mut self, emoji: Emoji, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.source(&emoji, cx);
        self.close(window, cx);
        super::copy::open(source, window, cx);
    }

    fn pick_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(emoji) = self
            .sections
            .first()
            .and_then(|section| section.emoji.first())
            .cloned()
        {
            self.pick(emoji, false, window, cx);
        }
    }

    fn rebuild(&mut self, cx: &App) {
        let store = cx.global::<EmojiStore>();
        if self.built == Some(store.revision()) {
            return;
        }
        let settings = store.settings();
        if self.tone != Some(settings.skin_tone) {
            self.tone = Some(settings.skin_tone);
            self.categories = EmojiCategory::ALL
                .iter()
                .map(|category| category.emoji(settings.skin_tone).into())
                .collect();
        }
        self.sections.clear();
        if self.stickers {
            self.sticker_sections(cx);
        } else if !self.query.trim().is_empty() {
            let found = search_emoji(
                &self.query,
                store.packs(),
                &settings.favorites,
                settings.skin_tone,
                SEARCH_LIMIT,
            );
            if !found.is_empty() {
                self.sections.push(Section {
                    icon: SectionIcon::Icon(icons::SEARCH),
                    label: "Results".into(),
                    emoji: found.into(),
                });
            }
        } else {
            let mut push = |icon, label: SharedString, emoji: Arc<[Emoji]>| {
                if !emoji.is_empty() {
                    self.sections.push(Section { icon, label, emoji });
                }
            };
            push(
                SectionIcon::Icon(icons::STAR),
                "Favorites".into(),
                settings.favorites.as_slice().into(),
            );
            push(
                SectionIcon::Icon(icons::CLOCK),
                "Recently used".into(),
                settings.recent.as_slice().into(),
            );
            for pack in store.packs() {
                push(
                    SectionIcon::Pack(pack.avatar.clone()),
                    pack.name
                        .clone()
                        .map_or_else(|| "Your emoji".into(), Into::into),
                    pack.emoji.as_slice().into(),
                );
            }
            for (category, emoji) in EmojiCategory::ALL.iter().zip(&self.categories) {
                let (icon, label) = category_style(*category);
                push(SectionIcon::Icon(icon), label.into(), emoji.clone());
            }
        }
        self.rows.clear();
        self.section_rows.clear();
        let columns = self.columns();
        for (index, section) in self.sections.iter().enumerate() {
            self.section_rows.push(self.rows.len());
            self.rows.push(Row::Header(index));
            for start in (0..section.emoji.len()).step_by(columns) {
                self.rows.push(Row::Cells {
                    section: index,
                    start,
                });
            }
        }
        if self.stickers {
            self.sticker_list.reset(self.rows.len());
        }
        self.built = Some(store.revision());
    }

    fn columns(&self) -> usize {
        if self.stickers {
            STICKER_COLUMNS
        } else {
            COLUMNS
        }
    }

    fn cell_size(&self) -> f32 {
        if self.stickers { STICKER_CELL } else { CELL }
    }

    fn scroll_to_row(&mut self, row: usize) {
        if self.stickers {
            self.sticker_list.scroll_to(ListOffset {
                item_ix: row,
                offset_in_item: px(0.0),
            });
        } else {
            self.scroll.scroll_to_item(row, ScrollStrategy::Top);
        }
    }
}

fn category_style(category: EmojiCategory) -> (Icon, &'static str) {
    match category {
        EmojiCategory::Smileys => (icons::EMOJI, "Smileys and emotion"),
        EmojiCategory::People => (icons::ACCOUNT, "People and body"),
        EmojiCategory::Nature => (icons::PAW, "Animals and nature"),
        EmojiCategory::Food => (icons::FOOD, "Food and drink"),
        EmojiCategory::Travel => (icons::CAR, "Travel and places"),
        EmojiCategory::Activities => (icons::SOCCER, "Activities"),
        EmojiCategory::Objects => (icons::LIGHTBULB, "Objects"),
        EmojiCategory::Symbols => (icons::HEART, "Symbols"),
        EmojiCategory::Flags => (icons::FLAG, "Flags"),
    }
}

impl Render for EmojiPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        self.rebuild(cx);
        let header = self.render_header(cx);
        let body = self.render_grid(cx);
        let panel = popover("emoji-picker")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &ClosePicker, window, cx| this.close(window, cx)))
            .on_action(cx.listener(|this, _: &PickFirst, window, cx| this.pick_first(window, cx)))
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                if !cx.global::<EmojiStore>().has_menu() {
                    this.close(window, cx)
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .w(px(WIDTH))
            .h(px(HEIGHT).min(window.viewport_size().height - px(2.0 * WINDOW_MARGIN)))
            .child(header)
            .child(body);
        deferred(
            anchored()
                .position(self.position)
                .anchor(Anchor::BottomRight)
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(motion::appear(panel, "emoji-picker-appears", cx)),
        )
        .with_priority(LAYER)
        .into_any_element()
    }
}
