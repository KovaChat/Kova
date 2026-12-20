mod networks;
mod render;

use std::{sync::Arc, time::Duration};

use crate::zoom::px;
use gpui::{
    Context, Entity, FocusHandle, Focusable, ListAlignment, ListState, SharedString, Window,
    prelude::*,
};
use kith_core::{DirectoryPage, DirectoryQuery, Error, ExploreCommand, ExploreEvent, PublicRoom};
use rustc_hash::FxHashSet;

use crate::{
    avatar::Avatar,
    input::{Submitted, TextInput},
};

use super::ChatView;
use networks::Networks;

const DEBOUNCE: Duration = Duration::from_millis(400);
const OVERDRAW: f32 = 400.0;
const LOAD_MORE_MARGIN: usize = 6;
const MATRIX_TO: &str = "https://matrix.to/#/";

pub struct Explore {
    query: Entity<TextInput>,
    server: Entity<TextInput>,
    spaces_only: bool,
    typed: u64,
    id: u64,
    request: DirectoryQuery,
    rows: Vec<ExploreRow>,
    list: ListState,
    status: Status,
    next: Option<Arc<str>>,
    preview: Option<Preview>,
    focus: FocusHandle,
    networks: Networks,
}

struct Preview {
    space: ExploreRow,
    rows: Vec<ExploreRow>,
    list: ListState,
    status: Status,
}

enum Status {
    Loading,
    Ready,
    Failed(SharedString),
}

struct ExploreRow {
    id: Arc<str>,
    name: SharedString,
    alias: Option<SharedString>,
    topic: Option<SharedString>,
    members: SharedString,
    avatar: Avatar,
    address: Arc<str>,
    is_space: bool,
    joined: bool,
}

impl ExploreRow {
    fn new(room: PublicRoom, server: Option<&str>, joined: &FxHashSet<&str>) -> Self {
        let members = match room.members {
            1 => "1 member".to_string(),
            count => format!("{count} members"),
        };
        Self {
            address: join_address(&room, server),
            joined: joined.contains(&*room.id),
            avatar: if room.is_space {
                Avatar::space(&room.name, room.avatar.clone())
            } else {
                Avatar::new(&room.id, room.avatar.clone())
            },
            name: room.name.into(),
            alias: room.alias.map(SharedString::from),
            topic: (!room.topic.trim().is_empty()).then(|| room.topic.trim().to_string().into()),
            members: members.into(),
            is_space: room.is_space,
            id: room.id,
        }
    }
}

fn join_address(room: &PublicRoom, server: Option<&str>) -> Arc<str> {
    match (&room.alias, server) {
        (Some(alias), _) => alias.clone(),
        (None, None) => room.id.clone(),
        (None, Some(server)) => space_address(&room.id, &[server.into()]),
    }
}

pub fn space_address(id: &Arc<str>, via: &[Arc<str>]) -> Arc<str> {
    if via.is_empty() {
        return id.clone();
    }
    let servers: Vec<String> = via.iter().map(|server| format!("via={server}")).collect();
    format!("{MATRIX_TO}{id}?{}", servers.join("&")).into()
}

fn failure(error: &Error, server: Option<&str>) -> SharedString {
    match (error.reason(), server) {
        (Some(reason), None) => reason.into(),
        (_, Some(server)) => {
            format!("Couldn't load rooms from {server}. Check the name and try again.").into()
        }
        (None, None) => "Couldn't load the room directory. Try again in a moment.".into(),
    }
}

impl ChatView {
    pub fn open_explore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_pages();
        self.refocus_composer = false;
        let query = cx.new(|cx| TextInput::new("Search rooms and spaces", false, cx));
        let server = cx.new(|cx| TextInput::new("Homeserver, like matrix.org", false, cx));
        for input in [&query, &server] {
            cx.subscribe_in(input, window, |this, _, _: &Submitted, _, cx| {
                this.explore_search(cx)
            })
            .detach();
        }
        cx.observe(&query, |this, _, cx| this.explore_typed(cx))
            .detach();
        let focus = query.focus_handle(cx);
        window.focus(&focus, cx);
        let view = cx.weak_entity();
        let list = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
        list.set_scroll_handler(move |event, _, cx| {
            let end = event.visible_range.end;
            let _ = view.update(cx, |view, _| view.explore_scrolled(end));
        });
        self.explore = Some(Explore {
            query,
            server,
            spaces_only: false,
            typed: 0,
            id: 0,
            request: DirectoryQuery::default(),
            rows: Vec::new(),
            list,
            status: Status::Loading,
            next: None,
            preview: None,
            focus: cx.focus_handle(),
            networks: Networks::default(),
        });
        self.client.explore(ExploreCommand::LoadNetworks);
        self.explore_search(cx);
    }

    pub fn close_explore(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(explore) = self.explore.as_mut() else {
            return false;
        };
        if explore.preview.take().is_none() {
            self.explore = None;
            self.refocus_composer = true;
        }
        cx.notify();
        true
    }

    fn explore_typed(&mut self, cx: &mut Context<Self>) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        if *explore.request.search == *explore.query.read(cx).text().trim() {
            return;
        }
        explore.typed += 1;
        let typed = explore.typed;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, cx| {
                if this
                    .explore
                    .as_ref()
                    .is_some_and(|explore| explore.typed == typed)
                {
                    this.explore_search(cx);
                }
            });
        })
        .detach();
    }

    fn explore_search(&mut self, cx: &mut Context<Self>) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let server = explore.server.read(cx).text().trim();
        explore.request = DirectoryQuery {
            network: explore.networks.directory(),
            server: (!server.is_empty()).then(|| server.into()),
            search: explore.query.read(cx).text().trim().into(),
            spaces_only: explore.spaces_only,
            since: None,
        };
        explore.typed += 1;
        explore.id += 1;
        explore.rows.clear();
        explore.list.reset(0);
        explore.next = None;
        explore.status = Status::Loading;
        explore.preview = None;
        self.client.explore(ExploreCommand::Search {
            id: explore.id,
            query: explore.request.clone(),
        });
        cx.notify();
    }

    fn toggle_spaces_only(&mut self, cx: &mut Context<Self>) {
        if let Some(explore) = self.explore.as_mut() {
            explore.spaces_only = !explore.spaces_only;
            self.explore_search(cx);
        }
    }

    fn explore_scrolled(&mut self, visible_end: usize) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        if !matches!(explore.status, Status::Ready)
            || visible_end + LOAD_MORE_MARGIN < explore.rows.len()
        {
            return;
        }
        let Some(since) = explore.next.take() else {
            return;
        };
        explore.status = Status::Loading;
        explore.id += 1;
        let mut query = explore.request.clone();
        query.since = Some(since);
        self.client.explore(ExploreCommand::Search {
            id: explore.id,
            query,
        });
    }

    fn close_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(explore) = self.explore.as_mut() {
            explore.preview = None;
            let focus = explore.query.focus_handle(cx);
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn preview_space(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let Some(row) = explore.rows.get(index) else {
            return;
        };
        let space = ExploreRow {
            id: row.id.clone(),
            name: row.name.clone(),
            alias: row.alias.clone(),
            topic: row.topic.clone(),
            members: row.members.clone(),
            avatar: row.avatar.clone(),
            address: row.address.clone(),
            is_space: true,
            joined: row.joined,
        };
        self.client
            .explore(ExploreCommand::Preview(space.id.clone()));
        explore.preview = Some(Preview {
            space,
            rows: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            status: Status::Loading,
        });
        window.focus(&explore.focus, cx);
        cx.notify();
    }

    fn explore_join(&mut self, address: Arc<str>, cx: &mut Context<Self>) {
        self.join_in_background(address, cx);
    }

    pub fn explore_event(&mut self, event: ExploreEvent, cx: &mut Context<Self>) {
        match event {
            ExploreEvent::SpaceName { space_id, name } => {
                self.space_names.insert(space_id, name);
                self.rebuild_navigation();
            }
            ExploreEvent::Page { id, page } => self.explore_page(id, page),
            ExploreEvent::Preview { space_id, rooms } => self.preview_loaded(&space_id, rooms),
            ExploreEvent::People { id, people } => {
                if let Ok(people) = people {
                    self.new_message_people(id, &people, cx);
                    let own = self.user_id.clone();
                    self.switcher.update(cx, |switcher, cx| {
                        switcher.people_found(id, &people, &own, cx)
                    });
                    self.people_found(id, people, cx);
                }
            }
            ExploreEvent::Networks(networks) => {
                if let (Some(explore), Ok(networks)) = (self.explore.as_mut(), networks) {
                    explore.networks.loaded(networks);
                }
            }
            ExploreEvent::FoundOnNetwork { id, found } => self.found_on_network(id, found),
            ExploreEvent::Ignored(_) => {}
        }
        cx.notify();
    }

    fn explore_page(&mut self, id: u64, page: Result<DirectoryPage, Error>) {
        let joined = joined_ids(&self.rooms);
        let Some(explore) = self.explore.as_mut().filter(|explore| explore.id == id) else {
            return;
        };
        let server = explore.request.server.clone();
        match page {
            Ok(page) => {
                let start = explore.rows.len();
                explore.rows.extend(
                    page.rooms
                        .into_iter()
                        .map(|room| ExploreRow::new(room, server.as_deref(), &joined)),
                );
                explore
                    .list
                    .splice(start..start, explore.rows.len() - start);
                explore.next = page.next;
                explore.status = Status::Ready;
            }
            Err(error) => explore.status = Status::Failed(failure(&error, server.as_deref())),
        }
    }

    fn preview_loaded(&mut self, space_id: &str, rooms: Result<Vec<PublicRoom>, Error>) {
        let joined = joined_ids(&self.rooms);
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let server = explore.request.server.clone();
        let Some(preview) = explore
            .preview
            .as_mut()
            .filter(|preview| &*preview.space.id == space_id)
        else {
            return;
        };
        match rooms {
            Ok(rooms) => {
                preview.rows = rooms
                    .into_iter()
                    .filter(|room| *room.id != *space_id)
                    .map(|room| ExploreRow::new(room, server.as_deref(), &joined))
                    .collect();
                preview.list.reset(preview.rows.len());
                preview.status = Status::Ready;
            }
            Err(error) => preview.status = Status::Failed(failure(&error, server.as_deref())),
        }
    }

    pub fn explore_rooms_changed(&mut self) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let joined = joined_ids(&self.rooms);
        let previews = explore
            .preview
            .iter_mut()
            .flat_map(|preview| std::iter::once(&mut preview.space).chain(preview.rows.iter_mut()));
        for row in explore.rows.iter_mut().chain(previews) {
            row.joined = joined.contains(&*row.id);
        }
    }
}

fn joined_ids(rooms: &[kith_core::RoomSummary]) -> FxHashSet<&str> {
    rooms
        .iter()
        .filter(|room| !room.invited)
        .map(|room| &*room.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(alias: Option<&str>) -> PublicRoom {
        PublicRoom {
            id: "!abc:example.org".into(),
            name: "Room".into(),
            alias: alias.map(Arc::from),
            topic: Arc::default(),
            members: 0,
            avatar: None,
            is_space: false,
        }
    }

    #[test]
    fn rooms_join_by_alias_then_by_id_through_the_browsed_homeserver() {
        assert_eq!(
            &*join_address(&room(Some("#general:example.org")), Some("matrix.org")),
            "#general:example.org"
        );
        assert_eq!(&*join_address(&room(None), None), "!abc:example.org");
        assert_eq!(
            &*join_address(&room(None), Some("matrix.org")),
            "https://matrix.to/#/!abc:example.org?via=matrix.org"
        );
    }
}
