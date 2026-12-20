mod crowd;
mod pages;
mod panel;
mod rows;

use std::sync::Arc;

use gpui::{Context, Entity, Pixels, Point, SharedString, Window, prelude::*};
use kova_core::{Member, MemberListing, Roles, ServerCommand};
use rustc_hash::FxHashMap;

use crate::{
    avatar::Avatar,
    input::TextInput,
    people,
    profile::{self, CardRequest, ProfileStore},
};

use super::{ChatView, side::SideView};

pub use crowd::Crowd;
pub use pages::MemberPages;
pub use rows::Person;
use rows::{Row, arrange};

const SEARCH_PLACEHOLDER: &str = "Find a member";

pub struct Roster {
    people: Vec<Person>,
    index: FxHashMap<Arc<str>, usize>,
    rows: Vec<Row>,
    stale: bool,
    loaded: bool,
    presence_revision: u64,
    roles: Option<Roles>,
    roles_asked: bool,
    query: String,
    search: Entity<TextInput>,
}

impl Roster {
    pub fn new(cx: &mut Context<ChatView>) -> Self {
        let search = cx.new(|cx| TextInput::new(SEARCH_PLACEHOLDER, false, cx).compact());
        cx.observe(&search, |this, search, cx| {
            let query = search.read(cx).text().trim().to_lowercase();
            if query != this.roster.query {
                this.search_crowd_pages(&query, cx);
                this.roster.query = query;
                this.roster.stale = true;
                cx.notify();
            }
        })
        .detach();
        Self {
            people: Vec::new(),
            index: FxHashMap::default(),
            rows: Vec::new(),
            stale: false,
            loaded: false,
            presence_revision: 0,
            roles: None,
            roles_asked: false,
            query: String::new(),
            search,
        }
    }

    pub fn members(&self) -> impl Iterator<Item = &Member> {
        self.people.iter().map(|person| &person.member)
    }

    pub fn is_empty(&self) -> bool {
        self.people.is_empty()
    }

    pub fn clear(&mut self) {
        self.people.clear();
        self.index.clear();
        self.rows.clear();
        self.stale = false;
        self.loaded = false;
        self.roles = None;
        self.roles_asked = false;
    }

    pub fn roles_loaded(&mut self, roles: Roles) {
        self.roles = Some(roles);
        self.stale = true;
    }

    fn find(&self, user_id: &str) -> Option<&Person> {
        self.people.get(*self.index.get(user_id)?)
    }
}

impl ChatView {
    pub fn members_loaded(
        &mut self,
        room_id: &str,
        listing: MemberListing,
        cx: &mut Context<Self>,
    ) {
        if !self.is_open(room_id) {
            return;
        }
        self.crowd.update(&listing);
        self.roster.people = listing.members.into_iter().map(Person::new).collect();
        self.roster.index = self
            .roster
            .members()
            .enumerate()
            .map(|(index, member)| (member.user_id.clone(), index))
            .collect();
        self.roster.loaded = true;
        self.roster.stale = true;
        self.refresh_role_names(0..self.rows.len(), cx);
        self.watch_presence(cx);
        self.refresh_mentions(cx);
        cx.notify();
    }

    fn refresh_member_rows(&mut self, cx: &mut Context<Self>) {
        let store = cx.global::<ProfileStore>();
        if !self.roster.stale && self.roster.presence_revision == store.revision() {
            return;
        }
        let nicknamed = pages::nicknamed(&self.roster.query, &people::map(cx));
        self.roster.rows = arrange(
            &self.roster.people,
            store.presence_map(),
            self.roster.roles.as_ref(),
            &self.roster.query,
            &nicknamed,
        );
        self.roster.presence_revision = store.revision();
        self.roster.stale = false;
    }

    pub fn reload_members(&mut self) {
        if let Some(room) = &self.open_room {
            self.client.load_members(room.id.clone());
            self.roster.roles_asked = false;
        }
    }

    fn ask_for_roles(&mut self) {
        let Some(room) = self.open_room.as_ref().filter(|_| !self.roster.roles_asked) else {
            return;
        };
        self.client.server(ServerCommand::LoadRoles {
            room_id: room.id.clone(),
            server_id: self.place.space().cloned(),
        });
        self.roster.roles_asked = true;
    }

    pub fn presence_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    pub fn watch_presence(&self, cx: &mut Context<Self>) {
        let direct = self
            .rooms
            .iter()
            .filter(|_| self.place.space().is_none())
            .chain(&self.open_room)
            .filter_map(|room| room.direct_user.clone());
        let shown = self.side_view() == Some(SideView::Members);
        let members = self
            .roster
            .members()
            .filter(|_| shown)
            .map(|member| member.user_id.clone());
        let others = self.crowd.shown().map(|row| row.user().clone());
        profile::watch_presence(direct.chain(members).chain(others).collect(), cx);
    }

    pub fn open_profile(
        &mut self,
        user_id: Arc<str>,
        seed: Option<(SharedString, Avatar)>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seed = seed.or_else(|| {
            self.find_member(&user_id)
                .map(|person| (person.name.clone(), person.avatar.clone()))
        });
        let (name, avatar) =
            seed.unwrap_or_else(|| (user_id.clone().into(), Avatar::new(&user_id, None)));
        self.menu = None;
        self.refocus_composer = false;
        let request = CardRequest {
            user_id,
            name,
            avatar,
            room_id: self.open_room.as_ref().map(|room| room.id.clone()),
            server_id: self.place.space().cloned(),
            position,
        };
        profile::open_card(request, window, cx);
        cx.notify();
    }

    pub fn close_profile(&mut self, cx: &mut Context<Self>) {
        if profile::close(cx) {
            self.refocus_composer = true;
            cx.notify();
        }
    }

    pub fn find_member(&self, user_id: &str) -> Option<&Person> {
        self.roster.find(user_id)
    }

    pub fn load_members(&mut self, room_id: Arc<str>) {
        self.roster.clear();
        self.crowd = Crowd::default();
        self.client.load_members(room_id);
    }
}
