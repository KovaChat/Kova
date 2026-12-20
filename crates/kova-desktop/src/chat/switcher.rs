use gpui::{App, Context, Entity, SharedString, Window, prelude::*};
use kova_core::{ExploreCommand, MembershipChange, MessageId, Person, RoomSummary};

use crate::switcher::{Kind, Switcher, SwitcherEvent};

use super::{ChatView, rights::Rights};

pub fn create(window: &mut Window, cx: &mut Context<ChatView>) -> Entity<Switcher> {
    let switcher = cx.new(Switcher::new);
    cx.subscribe_in(&switcher, window, |this, _, event, window, cx| {
        this.switcher_event(event, window, cx)
    })
    .detach();
    switcher
}

impl ChatView {
    pub fn toggle_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.read(cx).is_open() {
            self.switcher.update(cx, |switcher, cx| switcher.close(cx));
            return;
        }
        crate::profile::close(cx);
        self.client.load_people();
        self.forwarding = None;
        let current = self.open_room.as_ref().map(|room| room.id.clone());
        let rooms = &super::spaces::with_threads(&self.rooms, &self.thread_mentions);
        let spaces = &self.spaces;
        self.switcher.update(cx, |switcher, cx| {
            switcher.open(rooms, spaces, current, false, window, cx)
        });
    }

    pub fn open_forward(&mut self, id: MessageId, window: &mut Window, cx: &mut Context<Self>) {
        crate::profile::close(cx);
        self.forwarding = Some(id);
        let rooms: Vec<RoomSummary> = self
            .rooms
            .iter()
            .filter(|room| Rights::of(room).allow(|rights| rights.send_messages))
            .cloned()
            .collect();
        let spaces = &self.spaces;
        self.switcher.update(cx, |switcher, cx| {
            switcher.open(&rooms, spaces, None, true, window, cx)
        });
    }

    pub fn forwarded(&self, room_id: &str, cx: &App) -> SharedString {
        match self.rooms.iter().find(|room| &*room.id == room_id) {
            Some(room) => format!(
                "Forwarded to {}.",
                crate::people::room_name(room.direct_user.as_deref(), &room.name, cx)
            )
            .into(),
            None => "Forwarded.".into(),
        }
    }

    pub fn people_loaded(&mut self, people: Vec<Person>, cx: &mut Context<Self>) {
        self.invite_people_loaded(&people, cx);
        self.switcher
            .update(cx, |switcher, cx| switcher.people_loaded(people, cx));
    }

    fn switcher_event(
        &mut self,
        event: &SwitcherEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let SwitcherEvent::SearchPeople { id, term } = event {
            self.client.explore(ExploreCommand::People {
                id: *id,
                term: term.clone(),
            });
            return;
        }
        if let SwitcherEvent::Picked { kind, id } = event
            && let Some(message) = self.forwarding.take()
        {
            if matches!(kind, Kind::Channel | Kind::Direct) {
                self.forward(message, id.clone());
            }
        } else if let SwitcherEvent::Picked { kind, id } = event {
            match kind {
                Kind::Channel | Kind::Direct => self.open_anywhere(id.clone(), window, cx),
                Kind::Server => self.select_space(id.clone(), window, cx),
                Kind::Person => self
                    .client
                    .change_membership(MembershipChange::StartDirect(id.to_string())),
            }
        }
        self.refocus_composer = true;
        cx.notify();
    }
}
