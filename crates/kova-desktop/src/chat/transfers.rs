use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, BorrowAppContext, Context, Pixels, Point, SharedString, Window, div,
    prelude::*,
};
use kova_core::{Transfer, TransferCommand};

use crate::{
    avatar::Avatar,
    icons, people,
    settings::Settings,
    theme,
    transfers::{self, Person, Transfers},
    ui::{ButtonKind, button},
};

use super::{
    ChatView,
    invites::Page,
    menu::{Entry, Item, MenuAction},
    navigation::RailPlace,
    timeline::{self, Above, Cards, Row, Start},
};

const PADDING: f32 = 20.0;
const BAR_PADDING: f32 = 18.0;
const THIS_DEVICE: &str = "This device";
const OTHER_DEVICE: &str = "Your other device";

impl ChatView {
    pub fn transfer(&self, command: TransferCommand) {
        self.client.transfer(command);
    }

    pub fn transfers_changed(&mut self, cx: &mut Context<Self>) {
        let shape = cx.global::<Transfers>().shape();
        if shape != self.transfers_shape {
            self.transfers_shape = shape;
            self.offers = self
                .rooms
                .iter()
                .filter(|room| {
                    let user_id = room.direct_user.as_deref();
                    user_id.is_some_and(|user_id| cx.global::<Transfers>().waits(user_id))
                })
                .map(|room| room.id.clone())
                .collect();
            self.rebuild_navigation();
            if let Some(room) = self
                .open_room
                .as_ref()
                .filter(|room| self.offers.contains(&room.id))
            {
                let room_id = room.id.clone();
                self.call
                    .update(cx, |call, cx| call.show_chat(&room_id, cx));
            }
            self.cards_end_albums(cx);
            self.list_state.remeasure();
        }
        cx.notify();
    }

    pub(super) fn cards<'a>(&'a self, cx: &'a App) -> Option<Cards<'a>> {
        let user_id = self.open_room.as_ref()?.direct_user.as_deref()?;
        let transfers = cx.global::<Transfers>();
        transfers.with(user_id).next()?;
        Some(Cards {
            transfers,
            own_id: &self.user_id,
            user_id,
            zone: &self.zone,
            reached_start: self.reached_start,
        })
    }

    pub(super) fn transfers_after(&self, index: usize, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let found = self.cards(cx).map(|cards| {
            let above = timeline::above(&self.rows[index..], 1, None);
            let found = cards.after(&self.rows, index);
            cards.starts(above, found)
        });
        self.render_transfers(found.unwrap_or_default(), cx)
    }

    pub(super) fn all_transfers(&self, user_id: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let transfers = cx.global::<Transfers>();
        let cards = Cards {
            transfers,
            own_id: &self.user_id,
            user_id,
            zone: &self.zone,
            reached_start: true,
        };
        let found = cards.starts(Above::Nothing, transfers.with(user_id));
        self.render_transfers(found, cx)
    }

    pub(super) fn cards_end_albums(&mut self, cx: &App) {
        let parts = self.cards(cx).map(|cards| cards.album_parts(&self.rows));
        for row in &mut self.rows {
            if let Row::Message(row) = row {
                row.album = row.sent_album;
            }
        }
        for (index, part) in parts.into_iter().flatten() {
            if let Some(Row::Message(row)) = self.rows.get_mut(index) {
                row.album = part;
            }
        }
    }

    fn render_transfers(
        &self,
        found: Vec<(Transfer, Start)>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let clock_24h = cx.global::<Settings>().clock_24h;
        found
            .iter()
            .map(|(transfer, start)| {
                let (own, other) = self.people_of(transfer, cx);
                let sender = if transfer.incoming { &other } else { &own };
                let time = timeline::time_label(transfer.at_ms, &self.zone, clock_24h);
                transfers::render(transfer, sender, &other.name, time, *start, cx)
            })
            .collect()
    }

    fn people_of(&self, transfer: &Transfer, cx: &Context<Self>) -> (Person, Person) {
        let to_self = transfers::is_own(&transfer.user_id, cx);
        let person = |name: SharedString, avatar: Avatar, user_id: &str| Person {
            name,
            avatar,
            color: theme::sender_color(user_id),
        };
        let own_name = if to_self {
            THIS_DEVICE.into()
        } else {
            self.display_name.clone()
        };
        let own = person(own_name, self.profile.clone(), &self.user_id);
        let other = if to_self {
            person(OTHER_DEVICE.into(), self.profile.clone(), &self.user_id)
        } else {
            let user_id = &transfer.user_id;
            let room = self
                .rooms
                .iter()
                .find(|room| room.direct_user.as_ref() == Some(user_id));
            let known = room.map_or_else(
                || people::local_part(user_id),
                |room| SharedString::from(room.name.clone()),
            );
            let picture = room.and_then(|room| room.avatar.clone());
            person(
                people::name(user_id, known, cx),
                Avatar::new(user_id, picture),
                user_id,
            )
        };
        (own, other)
    }

    pub fn show_devices(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switch_place(RailPlace::Direct, false, window, cx);
        self.close_room();
        self.show_page(Some(Page::Devices));
        cx.notify();
    }

    pub fn send_to_devices(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if let Some(user_id) = people::own_id(cx) {
            self.send_directly(user_id, paths.to_vec(), cx);
        }
    }

    pub(super) fn render_devices(&self, cx: &mut Context<Self>) -> AnyElement {
        let own_id: Arc<str> = people::own_id(cx).unwrap_or_default();
        let rows = self.all_transfers(&own_id, cx);
        if rows.is_empty() {
            return self.render_no_transfers(cx);
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("my-devices")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .justify_end()
                    .pb(px(PADDING))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .px(px(PADDING))
                    .py(px(BAR_PADDING))
                    .child(
                        button("send-to-devices", "Send a file", ButtonKind::Primary).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.pick_to_send(own_id.clone(), cx);
                            }),
                        ),
                    ),
            )
            .into_any_element()
    }

    pub fn open_transfer_menu(
        &mut self,
        id: Arc<str>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = Item::new(
            icons::DELETE,
            "Remove from this device",
            MenuAction::ForgetTransfer(id),
        );
        self.open_menu(position, vec![Entry::Item(item)], window, cx);
    }

    pub(super) fn forget_transfer(&mut self, id: Arc<str>, cx: &mut Context<Self>) {
        cx.update_global::<Transfers, _>(|transfers, _| transfers.forget(&id));
        self.transfer(TransferCommand::Forget(id));
    }

    pub(super) fn room_transfers(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let user_id = self
            .open_room
            .as_ref()
            .and_then(|room| room.direct_user.clone());
        match user_id {
            Some(user_id) => self.all_transfers(&user_id, cx),
            None => Vec::new(),
        }
    }
}
