use std::sync::Arc;

use gpui::{Context, Entity, SharedString, Subscription, UniformListScrollHandle, Window};
use kova_core::{
    Client, Error, IdentityCommand, Membership, NicknameMap, Person, RoomSummary, ServerCommand,
    ServerMember,
};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    avatar::Avatar,
    errors,
    input::{Submitted, TextInput},
};

use super::{
    super::ChatView,
    ServerDialog, Status,
    lookup::Lookup,
    suggestions::{Candidate, candidates, filter, raw_user_id},
    text_input,
};

pub(super) enum Outcome {
    Invited,
    Failed(SharedString),
}

pub struct InviteDialog {
    pub room_id: Arc<str>,
    pub(super) title: SharedString,
    pub(super) is_space: bool,
    pub(super) input: Entity<TextInput>,
    pub query: String,
    pub candidates: Vec<Candidate>,
    pub(super) direct_count: usize,
    pub(super) people_loaded: bool,
    pub(super) results: Vec<usize>,
    pub(super) raw: Option<Candidate>,
    pub(super) selected: Vec<Candidate>,
    memberships: FxHashMap<Arc<str>, Membership>,
    checked: FxHashSet<Arc<str>>,
    pub(super) outcomes: FxHashMap<Arc<str>, Outcome>,
    pub(super) scroll: UniformListScrollHandle,
    pub status: Status,
    pub lookup: Lookup,
    _subscriptions: [Subscription; 2],
}

impl InviteDialog {
    pub fn open(
        room_id: Arc<str>,
        title: SharedString,
        is_space: bool,
        view: &ChatView,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) -> ServerDialog {
        let input = text_input("Search by name or user ID", true, window, cx);
        let submit = cx.subscribe_in(&input, window, |this, _, _: &Submitted, window, cx| {
            this.invite_enter(window, cx)
        });
        let observer = cx.observe(&input, |this, input, cx| {
            if let Some(ServerDialog::Invite(dialog)) = &mut this.server.dialog {
                let text = input.read(cx).text();
                if text != dialog.query {
                    dialog.query = text.to_string();
                    dialog.refilter();
                    dialog.check(&this.client);
                    this.look_up_people(cx);
                    cx.notify();
                }
            }
        });
        let (candidates, direct_count) =
            candidates(&view.rooms, &[], &crate::people::map(cx), &view.user_id);
        let mut dialog = Self {
            room_id,
            title,
            is_space,
            input,
            query: String::new(),
            candidates,
            direct_count,
            people_loaded: false,
            results: Vec::new(),
            raw: None,
            selected: Vec::new(),
            memberships: FxHashMap::default(),
            checked: FxHashSet::default(),
            outcomes: FxHashMap::default(),
            scroll: UniformListScrollHandle::new(),
            status: Status::idle(),
            lookup: Lookup::default(),
            _subscriptions: [submit, observer],
        };
        dialog.refilter();
        dialog.check(&view.client);
        view.client.identity(IdentityCommand::Load);
        ServerDialog::Invite(Box::new(dialog))
    }

    pub fn check(&mut self, client: &Client) {
        let users: Vec<Arc<str>> = self
            .candidates
            .iter()
            .chain(&self.raw)
            .map(|person| &person.user_id)
            .filter(|user_id| self.checked.insert((*user_id).clone()))
            .cloned()
            .collect();
        if !users.is_empty() {
            client.server(ServerCommand::CheckMembers {
                room_id: self.room_id.clone(),
                users,
            });
        }
    }

    pub fn members_checked(&mut self, members: &[ServerMember]) {
        self.memberships.extend(
            members
                .iter()
                .map(|member| (member.user_id.clone(), member.membership)),
        );
    }

    pub fn people_loaded(
        &mut self,
        view_rooms: &[RoomSummary],
        people: &[Person],
        own: &str,
        nicknames: &NicknameMap,
    ) {
        let (candidates, direct_count) = candidates(view_rooms, people, nicknames, own);
        self.candidates = candidates;
        self.direct_count = direct_count;
        self.people_loaded = true;
        self.refilter();
    }

    pub fn invited(&mut self, results: Vec<(Arc<str>, Option<Error>)>) {
        self.status = Status::idle();
        for (user_id, error) in results {
            let outcome = match error {
                None => {
                    self.memberships
                        .insert(user_id.clone(), Membership::Invited);
                    self.selected.retain(|person| person.user_id != user_id);
                    Outcome::Invited
                }
                Some(error) => Outcome::Failed(errors::sentence(&error)),
            };
            self.outcomes.insert(user_id, outcome);
        }
    }

    pub fn refilter(&mut self) {
        self.results = filter(&self.candidates, &self.query);
        self.raw = raw_user_id(&self.query, &self.candidates).map(|user_id| Candidate {
            avatar: Avatar::new(&user_id, None),
            name: user_id.clone().into(),
            keys: Vec::new(),
            direct: false,
            user_id,
        });
        self.scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
    }

    pub(super) fn blocked(&self, user_id: &str) -> Option<&'static str> {
        match self.memberships.get(user_id)? {
            Membership::Joined => Some("Member"),
            Membership::Invited => Some("Invited"),
            Membership::Banned => Some("Banned"),
            Membership::Knocking => Some("Asked to join"),
        }
    }

    pub(super) fn is_selected(&self, user_id: &str) -> bool {
        self.selected
            .iter()
            .any(|person| &*person.user_id == user_id)
    }

    pub(super) fn row_count(&self) -> usize {
        self.results.len() + usize::from(self.raw.is_some())
    }

    pub(super) fn row(&self, position: usize) -> Option<&Candidate> {
        if let Some(raw) = &self.raw {
            if position == 0 {
                return Some(raw);
            }
            return self.candidates.get(*self.results.get(position - 1)?);
        }
        self.candidates.get(*self.results.get(position)?)
    }

    pub(super) fn toggle(&mut self, position: usize) {
        if self.status.busy {
            return;
        }
        let Some(person) = self.row(position) else {
            return;
        };
        if self.blocked(&person.user_id).is_some() {
            return;
        }
        let user_id = person.user_id.clone();
        if self.is_selected(&user_id) {
            self.selected.retain(|person| person.user_id != user_id);
            return;
        }
        let copy = Candidate {
            user_id: person.user_id.clone(),
            name: person.name.clone(),
            direct: person.direct,
            avatar: person.avatar.clone(),
            keys: Vec::new(),
        };
        self.outcomes.remove(&user_id);
        self.selected.push(copy);
    }

    pub(super) fn ready(&self) -> bool {
        !self.status.busy && !self.selected.is_empty()
    }
}

impl ChatView {
    fn invite_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ServerDialog::Invite(dialog)) = &mut self.server.dialog else {
            return;
        };
        if dialog.query.trim().is_empty() {
            self.submit_invite(cx);
            return;
        }
        let first = (0..dialog.row_count()).find(|position| {
            dialog
                .row(*position)
                .is_some_and(|person| dialog.blocked(&person.user_id).is_none())
        });
        if let Some(position) = first {
            dialog.toggle(position);
            dialog.input.update(cx, |input, cx| input.clear(window, cx));
        }
        cx.notify();
    }

    pub(super) fn may_invite_to(&self, room_id: &str) -> bool {
        self.rights_in(room_id).allow(|rights| rights.invite)
    }

    pub fn submit_invite(&mut self, cx: &mut Context<Self>) {
        let Some(ServerDialog::Invite(dialog)) = &self.server.dialog else {
            return;
        };
        let room_id = dialog.room_id.clone();
        if !dialog.ready() || !self.may_invite_to(&room_id) {
            return;
        }
        let Some(ServerDialog::Invite(dialog)) = &self.server.dialog else {
            return;
        };
        let command = ServerCommand::Invite {
            room_id: dialog.room_id.clone(),
            user_ids: dialog
                .selected
                .iter()
                .map(|person| person.user_id.clone())
                .collect(),
        };
        self.send_server(command);
        cx.notify();
    }

    pub fn invite_people_loaded(&mut self, people: &[Person], cx: &mut Context<Self>) {
        let nicknames = crate::people::map(cx);
        let own = self.user_id.clone();
        if let Some(ServerDialog::Invite(dialog)) = &mut self.server.dialog {
            dialog.people_loaded(&self.rooms, people, &own, &nicknames);
            dialog.check(&self.client);
            cx.notify();
        }
    }
}
