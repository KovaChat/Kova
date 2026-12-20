use crate::zoom::px;
use gpui::{AnyElement, Context, Window, div, prelude::*, rgb};
use kova_core::RoomCommand;

use crate::{icons, server_features, theme};

use super::{
    super::ChatView,
    form,
    panel::{ServerPanel, panel},
    shell::CONTENT_WIDTH,
};

const GAP: f32 = 8.0;
const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING: f32 = 12.0;

impl ServerPanel {
    pub fn render_policy_server(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let Some(server) = &self.policy_server else {
            return form::help("Loading the policy server.");
        };
        let may_edit = self.rights(view).allow(|rights| rights.set_policy_server);
        let may_add = may_edit && server.is_none() && server_features::get(cx).policy_servers;
        let current = match server {
            None => form::help("This room has no policy server."),
            Some(server) => div()
                .flex()
                .items_center()
                .h(px(ROW_HEIGHT))
                .px(px(ROW_PADDING))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(server.to_string()),
                )
                .when(may_edit, |this| {
                    this.child(form::icon_button(
                        "remove-policy-server",
                        icons::CLOSE,
                        "Remove",
                        true,
                        Box::new(|this, _, _| {
                            if let Some(room_id) = panel(this).map(|panel| panel.room_id.clone()) {
                                this.client.room(RoomCommand::SetPolicyServer {
                                    room_id,
                                    server: None,
                                });
                            }
                        }),
                        cx,
                    ))
                })
                .into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .w(px(CONTENT_WIDTH))
            .max_w_full()
            .child(current)
            .when(may_add, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.new_policy_server.clone()),
                        )
                        .child(form::button(
                            "set-policy-server",
                            "Use",
                            false,
                            true,
                            Box::new(|this, window, cx| this.set_policy_server(window, cx)),
                            cx,
                        )),
                )
                .child(form::help(
                    "An account of that server has to be in this room first.",
                ))
            })
            .into_any_element()
    }
}

impl ChatView {
    pub(super) fn set_policy_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((room_id, input)) =
            panel(self).map(|panel| (panel.room_id.clone(), panel.new_policy_server.clone()))
        else {
            return;
        };
        let server = input.read(cx).text().trim().to_owned();
        if server.is_empty() {
            return;
        }
        self.client.room(RoomCommand::SetPolicyServer {
            room_id,
            server: Some(server),
        });
        input.update(cx, |input, cx| input.clear(window, cx));
    }
}
