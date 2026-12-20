mod index;

use std::{ops::Range, sync::Arc, time::Duration};

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, Focusable, FontWeight, KeyBinding, MouseButton,
    ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window, actions, div, prelude::*,
    rgb, uniform_list,
};
use kova_core::{Person, RoomSummary, SpaceSummary};
use rustc_hash::FxHashSet;

use crate::{icons, input::TextInput, motion, people, theme};

use index::Entry;

pub use index::{Kind, score};

const CONTEXT: &str = "Switcher";
const MAX_RECENT: usize = 16;
const SEARCH_DELAY: Duration = Duration::from_millis(350);
const MIN_TERM: usize = 2;
const FIRST_SEARCH: u64 = 1 << 32;
const WIDTH: f32 = 520.0;
const TOP_OFFSET: f32 = 96.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 32.0;
const VISIBLE_ROWS: usize = 10;
const ICON_WIDTH: f32 = 16.0;
const BADGE_GAP: f32 = 2.0;
const PLACEHOLDER: &str = "Where would you like to go?";
const HINT: &str = "Start with # for rooms, @ for people or * for spaces.";
const FORWARD_PLACEHOLDER: &str = "Forward to which room?";
const FORWARD_HINT: &str = "Pick a room or a direct message. Enter sends it there.";

actions!(switcher, [SelectPrevious, SelectNext, Choose, Close]);

pub fn bind_keys(cx: &mut App) {
    let input = format!("{CONTEXT} > TextInput");
    let input = Some(input.as_str());
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, input),
        KeyBinding::new("down", SelectNext, input),
        KeyBinding::new("ctrl-p", SelectPrevious, input),
        KeyBinding::new("ctrl-n", SelectNext, input),
        KeyBinding::new("enter", Choose, input),
        KeyBinding::new("escape", Close, Some(CONTEXT)),
    ]);
}

pub enum SwitcherEvent {
    SearchPeople { id: u64, term: String },
    Picked { kind: Kind, id: Arc<str> },
    Closed,
}

pub struct Switcher {
    open: bool,
    forwarding: bool,
    input: Entity<TextInput>,
    query: String,
    entries: Vec<Entry>,
    room_count: usize,
    results: Vec<usize>,
    selected: usize,
    current: Option<Arc<str>>,
    recent: Vec<Arc<str>>,
    people: Vec<Person>,
    direct_users: FxHashSet<Arc<str>>,
    search: u64,
    searching: Option<Task<()>>,
    scroll: UniformListScrollHandle,
    _input: Subscription,
}

impl EventEmitter<SwitcherEvent> for Switcher {}

impl Switcher {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new(PLACEHOLDER, false, cx));
        let subscription = cx.observe(&input, |this, input, cx| {
            if input.read(cx).text() != this.query {
                this.query = input.read(cx).text().to_owned();
                this.refilter(cx);
                this.search_people(cx);
            }
        });
        Self {
            open: false,
            forwarding: false,
            input,
            query: String::new(),
            entries: Vec::new(),
            room_count: 0,
            results: Vec::new(),
            selected: 0,
            current: None,
            recent: Vec::new(),
            people: Vec::new(),
            direct_users: FxHashSet::default(),
            search: FIRST_SEARCH,
            searching: None,
            scroll: UniformListScrollHandle::new(),
            _input: subscription,
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(
        &mut self,
        rooms: &[RoomSummary],
        spaces: &[SpaceSummary],
        current: Option<Arc<str>>,
        forwarding: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let nicknames = people::map(cx);
        self.entries = index::rooms(rooms, spaces, &nicknames, &crate::notifications::rules(cx));
        if forwarding {
            self.entries.retain(|entry| entry.kind != Kind::Server);
        }
        self.room_count = self.entries.len();
        self.direct_users = index::direct_users(rooms);
        if !forwarding {
            self.entries
                .extend(index::people(&self.people, &self.direct_users, &nicknames));
        }
        self.current = current;
        self.open = true;
        self.forwarding = forwarding;
        self.query.clear();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(
                if forwarding {
                    FORWARD_PLACEHOLDER
                } else {
                    PLACEHOLDER
                },
                cx,
            );
            input.clear(window, cx)
        });
        self.refilter(cx);
        let focus = self.input.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        self.searching = None;
        self.entries = Vec::new();
        self.results = Vec::new();
        self.direct_users = FxHashSet::default();
        cx.emit(SwitcherEvent::Closed);
        cx.notify();
    }

    pub fn people_loaded(&mut self, people: Vec<Person>, cx: &mut Context<Self>) {
        self.people = people;
        if !self.open {
            return;
        }
        self.refresh_people(cx);
    }

    fn refresh_people(&mut self, cx: &mut Context<Self>) {
        let chosen = self
            .results
            .get(self.selected)
            .filter(|_| self.selected > 0)
            .map(|index| self.entries[*index].id.clone());
        self.entries.truncate(self.room_count);
        self.entries.extend(index::people(
            &self.people,
            &self.direct_users,
            &people::map(cx),
        ));
        self.refilter(cx);
        self.selected = self
            .results
            .iter()
            .position(|index| Some(&self.entries[*index].id) == chosen.as_ref())
            .unwrap_or(0);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
    }

    fn search_people(&mut self, cx: &mut Context<Self>) {
        self.search += 1;
        self.searching = index::people_term(&self.query)
            .filter(|term| !self.forwarding && term.chars().count() >= MIN_TERM)
            .map(|term| {
                let id = self.search;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(SEARCH_DELAY).await;
                    let _ = this.update(cx, |_, cx| {
                        cx.emit(SwitcherEvent::SearchPeople { id, term })
                    });
                })
            });
    }

    pub fn people_found(&mut self, id: u64, people: &[Person], own: &str, cx: &mut Context<Self>) {
        if !self.open || id != self.search {
            return;
        }
        let known: FxHashSet<Arc<str>> = self
            .people
            .iter()
            .map(|person| person.user_id.clone())
            .collect();
        let before = self.people.len();
        self.people.extend(
            people
                .iter()
                .filter(|person| *person.user_id != *own && !known.contains(&person.user_id))
                .cloned(),
        );
        if self.people.len() > before {
            self.refresh_people(cx);
        }
    }

    pub fn recent(&self) -> &[Arc<str>] {
        &self.recent
    }

    pub fn remember(&mut self, earlier: Vec<Arc<str>>) {
        for room_id in earlier {
            if !self.recent.contains(&room_id) {
                self.recent.push(room_id);
            }
        }
        self.recent.truncate(MAX_RECENT);
    }

    pub fn visited(&mut self, room_id: Arc<str>) {
        self.recent.retain(|id| *id != room_id);
        self.recent.insert(0, room_id);
        self.recent.truncate(MAX_RECENT);
    }

    fn refilter(&mut self, cx: &mut Context<Self>) {
        self.results = index::search(
            &self.entries,
            &self.query,
            self.current.as_deref(),
            &self.recent,
        );
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        if self.results.is_empty() {
            return;
        }
        let count = self.results.len() as isize;
        self.selected = (self.selected as isize + step).rem_euclid(count) as usize;
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn choose(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(entry) = self
            .results
            .get(position)
            .and_then(|index| self.entries.get(*index))
        else {
            return;
        };
        let (kind, id) = (entry.kind, entry.id.clone());
        self.close(cx);
        cx.emit(SwitcherEvent::Picked { kind, id });
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|position| {
                let entry = self.entries.get(*self.results.get(position)?)?;
                Some(render_row(entry, position, position == self.selected, cx))
            })
            .collect()
    }
}

impl Render for Switcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let shown = self.results.len().min(VISIBLE_ROWS);
        let results = if self.results.is_empty() {
            div()
                .py(px(GAP))
                .text_color(rgb(theme::MUTED))
                .child("Nothing matches. Try another name.")
                .into_any_element()
        } else {
            uniform_list(
                "switcher-results",
                self.results.len(),
                cx.processor(|this, range: Range<usize>, _, cx| this.render_rows(range, cx)),
            )
            .track_scroll(&self.scroll)
            .w_full()
            .h(px(shown as f32 * ROW_HEIGHT))
            .into_any_element()
        };
        let layer = div()
            .id("switcher")
            .occlude()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &Choose, _, cx| this.choose(this.selected, cx)))
            .on_action(cx.listener(|this, _: &Close, _, cx| this.close(cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close(cx)),
            )
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(TOP_OFFSET))
            .child(
                div()
                    .id("switcher-panel")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .w(px(WIDTH))
                    .max_w_full()
                    .p(px(PADDING))
                    .bg(rgb(theme::SURFACE))
                    .border_1()
                    .border_color(rgb(theme::POPOVER_LINE))
                    .rounded(px(theme::PANEL_RADIUS))
                    .child(self.input.clone())
                    .child(
                        div()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(if self.forwarding { FORWARD_HINT } else { HINT }),
                    )
                    .child(results),
            );
        motion::appear(layer, "switcher-appears", cx)
    }
}

fn render_row(
    entry: &Entry,
    position: usize,
    selected: bool,
    cx: &mut Context<Switcher>,
) -> AnyElement {
    let icon = match entry.kind {
        Kind::Channel => icons::CHANNEL,
        Kind::Direct | Kind::Person => icons::MENTION,
        Kind::Server => icons::GRID,
    };
    div()
        .id(("switcher-row", position))
        .w_full()
        .flex()
        .items_center()
        .gap(px(GAP))
        .h(px(ROW_HEIGHT))
        .px(px(GAP))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .when(selected, |this| this.bg(rgb(theme::SELECTED)))
        .when(!selected, |this| {
            this.hover(|style| style.bg(rgb(theme::FIELD)))
        })
        .on_click(cx.listener(move |this, _, _, cx| this.choose(position, cx)))
        .child(
            div()
                .flex_none()
                .w(px(ICON_WIDTH))
                .text_color(rgb(theme::DIM))
                .child(icon),
        )
        .child(
            div()
                .flex_none()
                .max_w_1_2()
                .truncate()
                .text_color(rgb(if selected {
                    theme::TEXT_BRIGHT
                } else {
                    theme::TEXT
                }))
                .child(entry.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(entry.detail.clone()),
        )
        .children(badge(entry))
        .into_any_element()
}

fn badge(entry: &Entry) -> Option<AnyElement> {
    if entry.count.is_empty() {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(BADGE_GAP))
            .text_color(rgb(theme::TEXT_BRIGHT))
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .when(entry.mentions, |this| this.child(icons::MENTION))
            .child(entry.count.clone())
            .into_any_element(),
    )
}
