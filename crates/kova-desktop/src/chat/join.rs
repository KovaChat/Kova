use std::{sync::Arc, time::Duration};

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, SharedString, Stateful, Subscription,
    Window, div, prelude::*, rgb,
};
use kova_core::{ExploreCommand, MembershipChange, Person, Places, RoomCommand, RoomPreview};

use crate::{
    avatar::Avatar,
    icons::{self, Icon},
    input::{Submitted, TextInput},
    people, theme,
    ui::menu_row,
};

use super::{
    ChatView,
    dialog::{self, Status},
    page::Form,
    server::ServerAction,
};

const GAP: f32 = 10.0;
const OPTION_ICON_SIZE: f32 = 20.0;
const OPTION_PADDING: f32 = 12.0;
const PERSON_AVATAR: f32 = 24.0;
const SHOWN_PEOPLE: usize = 6;
const MIN_TERM: usize = 2;
const DEBOUNCE: Duration = Duration::from_millis(400);
const JOIN_LOOKUPS: u64 = 1 << 32;

pub struct JoinDialog {
    input: Entity<TextInput>,
    status: Status,
    lookup: u64,
    people: Vec<Person>,
    _subscriptions: [Subscription; 2],
}

const LINK_PREFIXES: [&str; 3] = ["https://matrix.to/", "matrix.to/", "matrix:"];

pub fn change_for(address: &str) -> Option<MembershipChange> {
    let address = address.trim();
    if address.starts_with('@') {
        Some(MembershipChange::StartDirect(address.to_string()))
    } else if address.starts_with('#')
        || address.starts_with('!')
        || LINK_PREFIXES
            .iter()
            .any(|prefix| address.starts_with(prefix))
    {
        Some(MembershipChange::JoinAddress(address.to_string()))
    } else {
        None
    }
}

impl ChatView {
    pub fn open_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_pages();
        self.refocus_composer = false;
        let input =
            cx.new(|cx| TextInput::new("#room:example.org, or the name of a person", false, cx));
        let subscriptions = [
            cx.subscribe_in(&input, window, |this, input, _: &Submitted, window, cx| {
                let address = input.read(cx).text().to_string();
                this.submit_join(&address, window, cx);
            }),
            cx.observe(&input, |this, _, cx| this.find_people(cx)),
        ];
        let focus = gpui::Focusable::focus_handle(input.read(cx), cx);
        window.focus(&focus, cx);
        self.join_dialog = Some(JoinDialog {
            input,
            status: Status::Idle,
            lookup: 0,
            people: Vec::new(),
            _subscriptions: subscriptions,
        });
        cx.notify();
    }

    fn submit_join(&mut self, address: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.join_dialog.as_mut() else {
            return;
        };
        if matches!(dialog.status, Status::Working(_)) {
            return;
        }
        let address = address.trim();
        let found = dialog.people.first().map(|person| person.user_id.clone());
        let address = match (&found, change_for(address)) {
            (Some(user_id), None) => user_id,
            _ => address,
        };
        let Some(change) = change_for(address) else {
            dialog.status = Status::Failed(
                "Nobody was found. Enter a room address like #matrix:matrix.org, a matrix.to link, or a person like @name:matrix.org."
                    .into(),
            );
            cx.notify();
            return;
        };
        if address.starts_with('@') {
            dialog.status =
                Status::Working(format!("Opening a conversation with {address}").into());
            self.pending_open = None;
        } else {
            self.join_dialog = None;
            self.open_card(address.into(), window, cx);
            return;
        }
        self.client.change_membership(change);
        cx.notify();
    }

    fn find_people(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.join_dialog.as_mut() else {
            return;
        };
        let term = dialog.input.read(cx).text().trim().to_owned();
        dialog.lookup += 1;
        let id = JOIN_LOOKUPS + dialog.lookup;
        if term.chars().count() < MIN_TERM
            || matches!(change_for(&term), Some(MembershipChange::JoinAddress(_)))
        {
            dialog.people.clear();
            cx.notify();
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let _ = this.update(cx, |this, _| {
                if this.join_lookup() == Some(id) {
                    this.client.explore(ExploreCommand::People { id, term });
                }
            });
        })
        .detach();
    }

    fn join_lookup(&self) -> Option<u64> {
        self.join_dialog
            .as_ref()
            .map(|dialog| JOIN_LOOKUPS + dialog.lookup)
    }

    pub fn new_message_people(&mut self, id: u64, people: &[Person], cx: &mut Context<Self>) {
        if self.join_lookup() != Some(id) {
            return;
        }
        if let Some(dialog) = self.join_dialog.as_mut() {
            dialog.people = people
                .iter()
                .filter(|person| *person.user_id != *self.user_id)
                .take(SHOWN_PEOPLE)
                .cloned()
                .collect();
            cx.notify();
        }
    }

    fn render_found_people(&self, people: &[Person], cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .children(people.iter().enumerate().map(|(index, person)| {
                let user_id = person.user_id.clone();
                menu_row(("found-person", index), false, theme::TEXT)
                    .child(self.avatars.render(
                        &Avatar::new(&person.user_id, person.avatar.clone()),
                        PERSON_AVATAR,
                    ))
                    .child(div().min_w_0().truncate().child(people::name(
                        &person.user_id,
                        person.name.clone(),
                        cx,
                    )))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(SharedString::from(person.user_id.clone())),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.submit_join(&user_id, window, cx)
                    }))
            }))
            .into_any_element()
    }

    pub fn join_in_background(&mut self, address: Arc<str>, cx: &mut Context<Self>) {
        cx.notify();
        if self.joining.contains(&address) {
            return;
        }
        self.client
            .change_membership(MembershipChange::JoinAddress(address.to_string()));
        self.joining.push(address);
        self.save_places(cx);
    }

    pub fn save_places(&self, cx: &App) {
        self.client.room(RoomCommand::SavePlaces(Places {
            recent: self.switcher.read(cx).recent().to_vec(),
            joining: self.joining.clone(),
        }));
    }

    pub fn restore_places(&mut self, places: Places, cx: &mut Context<Self>) {
        self.switcher
            .update(cx, |switcher, _| switcher.remember(places.recent));
        for address in places.joining {
            self.join_in_background(address, cx);
        }
    }

    pub fn joining(&self) -> &[Arc<str>] {
        &self.joining
    }

    pub fn joining_preview(&self, address: &str) -> Option<&RoomPreview> {
        self.joining_previews.get(address).map(|preview| &**preview)
    }

    fn stop_joining(&mut self, address: &str) -> Option<Box<RoomPreview>> {
        self.joining.retain(|pending| &**pending != address);
        self.joining_previews.remove(address)
    }

    pub fn join_finished(
        &mut self,
        address: &Arc<str>,
        room_id: &Arc<str>,
        cx: &mut Context<Self>,
    ) -> Option<SharedString> {
        let preview = self.stop_joining(address);
        self.save_places(cx);
        cx.notify();
        if self.explore.is_some() {
            return None;
        }
        let name = self
            .rooms
            .iter()
            .find(|room| &room.id == room_id)
            .map(|room| room.name.clone())
            .or_else(|| preview.map(|preview| preview.name.clone()))
            .unwrap_or_else(|| address.clone());
        Some(format!("Joined {name}").into())
    }

    pub fn join_dropped(&mut self, address: &Arc<str>, cx: &mut Context<Self>) {
        self.stop_joining(address);
        self.save_places(cx);
        cx.notify();
    }

    pub fn join_cancelled(&mut self, cx: &mut Context<Self>) {
        self.pending_open = None;
        if let Some(dialog) = self.join_dialog.as_mut() {
            dialog.status = Status::Idle;
        }
        cx.notify();
    }

    pub fn join_failed(
        &mut self,
        message: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(dialog) = self.join_dialog.as_mut() else {
            if let Some(room_id) = self.pending_open.take() {
                self.open_card(room_id, window, cx);
            }
            return false;
        };
        dialog.status = Status::Failed(message);
        cx.notify();
        true
    }

    pub fn render_join(&self, cx: &mut Context<Self>) -> Option<Form> {
        let dialog = self.join_dialog.as_ref()?;
        let create = option(
            "create-server-option",
            icons::ADD,
            "Create a space",
            "Your own group of rooms, with roles and invites.",
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.join_dialog = None;
            this.server_action(ServerAction::CreateServer, window, cx);
        }));
        let create_room = option(
            "create-room-option",
            icons::CHANNEL,
            "Create a room",
            "A private room for the people you invite, without a space.",
        )
        .on_click(cx.listener(|this, _, window, cx| {
            this.join_dialog = None;
            this.server_action(ServerAction::CreateRoom, window, cx);
        }));
        let explore = option(
            "explore-option",
            icons::COMPASS,
            "Explore public spaces",
            "Browse public rooms and spaces on your homeserver or another one.",
        )
        .on_click(cx.listener(|this, _, window, cx| this.open_explore(window, cx)));
        let join = div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .text_color(rgb(theme::MUTED))
                    .child("Or join a space or room, or message someone"),
            )
            .child(dialog::with_status(
                dialog.input.clone().into_any_element(),
                &dialog.status,
            ))
            .when(!dialog.people.is_empty(), |this| {
                this.child(self.render_found_people(&dialog.people, cx))
            });
        Some(Form {
            title: "Add a space, room or person".into(),
            hint: SharedString::default(),
            body: div()
                .flex()
                .flex_col()
                .gap(px(GAP * 1.5))
                .child(create)
                .child(create_room)
                .child(explore)
                .child(join)
                .into_any_element(),
        })
    }
}

fn option(
    id: &'static str,
    icon: Icon,
    title: &'static str,
    description: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(GAP))
        .p(px(OPTION_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .child(
            div()
                .flex_none()
                .w(px(OPTION_ICON_SIZE))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(icon.size(OPTION_ICON_SIZE)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .child(title),
                )
                .child(
                    div()
                        .whitespace_normal()
                        .text_color(rgb(theme::MUTED))
                        .child(description),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_pick_join_or_direct_message() {
        assert!(
            matches!(change_for(" @bob:localhost "), Some(MembershipChange::StartDirect(user)) if user == "@bob:localhost")
        );
        assert!(matches!(
            change_for("#general:localhost"),
            Some(MembershipChange::JoinAddress(_))
        ));
        assert!(matches!(
            change_for("!abc:localhost"),
            Some(MembershipChange::JoinAddress(_))
        ));
        assert!(matches!(
            change_for("https://matrix.to/#/#matrix:matrix.org"),
            Some(MembershipChange::JoinAddress(_))
        ));
        assert!(change_for("general").is_none());
    }
}
