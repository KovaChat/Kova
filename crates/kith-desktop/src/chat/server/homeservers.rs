use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kith_core::{RoomCommand, ServerAccess};

use crate::{icons, theme};

use super::{
    super::ChatView,
    form,
    panel::{ServerPanel, panel},
    shell::CONTENT_WIDTH,
};

const GAP: f32 = 8.0;
const GROUP_GAP: f32 = 20.0;
const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING: f32 = 12.0;
pub(super) const EVERYONE: &str = "*";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum List {
    Denied,
    Allowed,
}

impl List {
    fn of(self, access: &mut ServerAccess) -> &mut Vec<String> {
        match self {
            Self::Denied => &mut access.denied,
            Self::Allowed => &mut access.allowed,
        }
    }
}

fn add(access: &mut ServerAccess, list: List, server: &str, own: &str) -> bool {
    let server = server.trim().to_lowercase();
    if server.is_empty() || server.contains([' ', '/', '@', '#']) {
        return false;
    }
    let servers = list.of(access);
    if list == List::Allowed && servers.iter().any(|known| known == EVERYONE) {
        *servers = vec![own.to_owned()];
    }
    if !servers.contains(&server) {
        servers.push(server);
    }
    true
}

fn remove(access: &mut ServerAccess, list: List, index: usize) {
    let servers = list.of(access);
    if index < servers.len() {
        servers.remove(index);
    }
    if access.allowed.is_empty() {
        access.allowed.push(EVERYONE.to_owned());
    }
}

impl ServerPanel {
    pub fn render_homeservers(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let Some(access) = &self.server_access else {
            return form::help("Loading the list.");
        };
        let may_edit = self.rights(view).allow(|rights| rights.set_server_access);
        let everyone = access.allowed.iter().any(|server| server == EVERYONE);
        let list = |list: List, servers: &[String], cx: &mut Context<ChatView>| {
            div().flex().flex_col().gap(px(theme::CARD_GAP)).children(
                servers.iter().enumerate().map(|(index, server)| {
                    div()
                        .flex()
                        .items_center()
                        .h(px(ROW_HEIGHT))
                        .px(px(ROW_PADDING))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::FIELD))
                        .child(div().flex_1().min_w_0().truncate().child(server.clone()))
                        .when(may_edit, |this| {
                            this.child(form::icon_button(
                                (
                                    if list == List::Denied {
                                        "unblock"
                                    } else {
                                        "disallow"
                                    },
                                    index,
                                ),
                                icons::CLOSE,
                                "Remove",
                                true,
                                Box::new(move |this, _, _| {
                                    this.change_servers(|access| {
                                        remove(access, list, index);
                                        true
                                    });
                                }),
                                cx,
                            ))
                        })
                }),
            )
        };
        let denied = list(List::Denied, &access.denied, cx);
        let allowed = (!everyone).then(|| list(List::Allowed, &access.allowed, cx));
        div()
            .id("homeservers-content")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GROUP_GAP))
                    .w(px(CONTENT_WIDTH))
                    .max_w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(GAP))
                            .child(form::label("Blocked homeservers"))
                            .child(denied)
                            .when(access.denied.is_empty(), |this| {
                                this.child(form::help("No homeserver is blocked."))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(GAP))
                            .child(form::label("Allowed homeservers"))
                            .child(match allowed {
                                Some(allowed) => allowed.into_any_element(),
                                None => form::help("Every homeserver that is not blocked."),
                            }),
                    )
                    .when(may_edit, |this| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .child(div().flex_1().min_w_0().child(self.new_server.clone()))
                                .child(form::button(
                                    "block-server",
                                    "Block",
                                    false,
                                    true,
                                    Box::new(|this, window, cx| {
                                        this.add_server(List::Denied, window, cx)
                                    }),
                                    cx,
                                ))
                                .child(form::button(
                                    "allow-server",
                                    "Allow only",
                                    false,
                                    true,
                                    Box::new(|this, window, cx| {
                                        this.add_server(List::Allowed, window, cx)
                                    }),
                                    cx,
                                )),
                        )
                    })
                    .child(if may_edit {
                        form::toggle(
                            "allow-ip-servers",
                            "Allow homeservers that only have an IP address",
                            access.allow_ip_addresses,
                            true,
                            |this| {
                                this.change_servers(|access| {
                                    access.allow_ip_addresses = !access.allow_ip_addresses;
                                    true
                                });
                            },
                            cx,
                        )
                    } else {
                        form::fixed(
                            "Homeservers that only have an IP address",
                            if access.allow_ip_addresses {
                                "Allowed"
                            } else {
                                "Not allowed"
                            },
                        )
                    }),
            )
            .into_any_element()
    }
}

impl ChatView {
    fn change_servers(&mut self, change: impl FnOnce(&mut ServerAccess) -> bool) -> bool {
        let Some(panel) = panel(self) else {
            return false;
        };
        let Some(mut access) = panel.server_access.clone() else {
            return false;
        };
        if !change(&mut access) {
            return false;
        }
        let room_id = panel.room_id.clone();
        self.client
            .room(RoomCommand::SetServerAccess { room_id, access });
        true
    }

    fn add_server(&mut self, list: List, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(input) = panel(self).map(|panel| panel.new_server.clone()) else {
            return;
        };
        let server = input.read(cx).text().to_owned();
        let own = self
            .user_id
            .split_once(':')
            .map_or("", |(_, own)| own)
            .to_owned();
        if self.change_servers(|access| add(access, list, &server, &own)) {
            input.update(cx, |input, cx| input.clear(window, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowing_one_server_keeps_your_own_and_removing_all_brings_everyone_back() {
        let mut access = ServerAccess {
            allowed: vec![EVERYONE.into()],
            denied: Vec::new(),
            allow_ip_addresses: false,
        };
        assert!(add(&mut access, List::Allowed, " Matrix.org ", "localhost"));
        assert_eq!(access.allowed, ["localhost", "matrix.org"]);
        assert!(!add(&mut access, List::Denied, "@bob:evil", "localhost"));
        assert!(add(&mut access, List::Denied, "*.evil.org", "localhost"));
        remove(&mut access, List::Allowed, 1);
        remove(&mut access, List::Allowed, 0);
        assert_eq!(access.allowed, [EVERYONE]);
        assert_eq!(access.denied, ["*.evil.org"]);
    }
}
