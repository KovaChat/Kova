mod panel;
mod query;
mod request;

use std::{sync::Arc, time::Duration};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, Focusable, ListAlignment, ListState, SharedString, Window, div,
    prelude::*,
};
use kith_core::{Error, SearchPage};

use crate::{
    chat::ChatView,
    errors,
    input::{Submitted, TextInput},
    settings::Settings,
};
pub use panel::{ResultRow, marked};
use query::Query;
pub use request::day_start;

const PLACEHOLDER: &str = "Search";
const DEBOUNCE: Duration = Duration::from_millis(400);
const OVERDRAW: f32 = 400.0;
const LOAD_MORE_MARGIN: usize = 4;
const FIELD_WIDTH: f32 = 150.0;
const FIELD_HEIGHT: f32 = 26.0;
const FIELD_GAP: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Room,
    Space,
    All,
}

pub struct Search {
    input: Entity<TextInput>,
    text: String,
    scope: Scope,
    panel: Option<Panel>,
    typed: u64,
    next_id: u64,
}

struct Panel {
    id: u64,
    names_rooms: bool,
    words: Vec<String>,
    rows: Vec<ResultRow>,
    list: ListState,
    status: Status,
    more: bool,
}

pub enum Status {
    Loading,
    Ready,
    Failed(SharedString),
}

impl Search {
    pub fn is_open(&self) -> bool {
        self.panel.is_some()
    }

    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        let input = cx.new(|cx| TextInput::new(PLACEHOLDER, false, cx).compact());
        cx.subscribe_in(&input, window, |this, _, _: &Submitted, _, cx| {
            this.run_search(cx)
        })
        .detach();
        cx.observe(&input, |this, _, cx| this.search_typed(cx))
            .detach();
        Self {
            input,
            text: String::new(),
            scope: Scope::Room,
            panel: None,
            typed: 0,
            next_id: 0,
        }
    }
}

pub fn render_field(view: &ChatView) -> AnyElement {
    div()
        .flex_none()
        .w(px(FIELD_WIDTH))
        .h(px(FIELD_HEIGHT))
        .flex()
        .items_center()
        .ml(px(FIELD_GAP))
        .text_size(px(crate::theme::LABEL_TEXT_SIZE))
        .child(view.search.input.clone())
        .into_any_element()
}

impl ChatView {
    pub fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.search.input.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub fn search_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.search.input.focus_handle(cx).is_focused(window) {
            return false;
        }
        self.search
            .input
            .update(cx, |input, cx| input.clear(window, cx));
        self.close_search();
        self.refocus_composer = true;
        self.side_changed(cx);
        true
    }

    pub fn close_search(&mut self) -> bool {
        self.search.typed += 1;
        let open = self.search.panel.take().is_some();
        if open {
            self.client.stop_search();
        }
        open
    }

    fn hide_search(&mut self, cx: &mut Context<Self>) {
        self.close_search();
        self.side_changed(cx);
    }

    fn search_typed(&mut self, cx: &mut Context<Self>) {
        let text = self.search.input.read(cx).text();
        if text == self.search.text {
            return;
        }
        self.search.text = text.to_owned();
        self.search.typed += 1;
        if text.trim().is_empty() {
            self.hide_search(cx);
            return;
        }
        let typed = self.search.typed;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, cx| {
                if this.search.typed == typed {
                    this.run_search(cx);
                }
            });
        })
        .detach();
    }

    fn set_search_scope(&mut self, scope: Scope, cx: &mut Context<Self>) {
        if self.search.scope != scope {
            self.search.scope = scope;
            self.run_search(cx);
        }
    }

    fn run_search(&mut self, cx: &mut Context<Self>) {
        self.search.typed += 1;
        let query = Query::parse(&self.search.text);
        if query.is_empty() {
            self.hide_search(cx);
            return;
        }
        self.search.next_id += 1;
        let id = self.search.next_id;
        let request = self.search_request(&query, id, cx);
        let status = match request {
            Ok(request) => {
                self.client.search(request);
                Status::Loading
            }
            Err(message) => {
                self.client.stop_search();
                Status::Failed(message)
            }
        };
        self.close_thread(cx);
        self.close_thread_list();
        self.close_pins();
        let view = cx.weak_entity();
        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
        list.set_scroll_handler(move |event, _, cx| {
            let end = event.visible_range.end;
            let _ = view.update(cx, |view, _| view.search_scrolled(end));
        });
        self.search.panel = Some(Panel {
            id,
            names_rooms: !query.rooms.is_empty(),
            words: query.terms,
            rows: Vec::new(),
            list,
            status,
            more: false,
        });
        self.side_changed(cx);
    }

    fn keep_looking(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = &mut self.search.panel {
            panel.status = Status::Loading;
            self.client.search_more();
            cx.notify();
        }
    }

    fn search_scrolled(&mut self, visible_end: usize) {
        let Some(panel) = &mut self.search.panel else {
            return;
        };
        if panel.more
            && matches!(panel.status, Status::Ready)
            && visible_end + LOAD_MORE_MARGIN >= panel.rows.len()
        {
            panel.status = Status::Loading;
            self.client.search_more();
        }
    }

    pub fn search_page(
        &mut self,
        id: u64,
        page: Result<SearchPage, Error>,
        cx: &mut Context<Self>,
    ) {
        let clock_24h = cx.global::<Settings>().clock_24h;
        let Some(panel) = self.search.panel.as_mut().filter(|panel| panel.id == id) else {
            return;
        };
        let page = match page {
            Ok(page) => page,
            Err(error) => {
                panel.status = Status::Failed(
                    error
                        .reason()
                        .map_or_else(|| errors::sentence(&error), SharedString::from),
                );
                panel.more = false;
                cx.notify();
                return;
            }
        };
        for word in page.highlights {
            let word = word.to_lowercase();
            if !panel.words.contains(&word) {
                panel.words.push(word);
            }
        }
        let start = panel.rows.len();
        for hit in page.hits {
            let room = self.rooms.iter().find(|room| room.id == hit.room_id);
            let room_name = room.map_or_else(
                || SharedString::from(hit.room_id.clone()),
                |room| crate::people::room_name(room.direct_user.as_deref(), &room.name, cx),
            );
            panel.rows.push(ResultRow::new(
                hit,
                room_name,
                &self.zone,
                clock_24h,
                &panel.words,
            ));
        }
        if start == 0 {
            panel.list.reset(panel.rows.len());
        } else {
            panel.list.splice(start..start, panel.rows.len() - start);
        }
        panel.more = page.more;
        panel.status = Status::Ready;
        cx.notify();
    }

    pub fn open_result(
        &mut self,
        room_id: Arc<str>,
        event_id: Arc<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.is_open(&room_id) {
            self.open_anywhere(room_id, window, cx);
        }
        self.jump_to_event(event_id, cx);
    }
}
