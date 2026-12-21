use std::sync::Arc;

use gpui::{AnyElement, Context, Focusable, SharedString, Window, prelude::*};
use kova_core::{Bridge, BridgeCommand, BridgeEvent, BridgeLogin, BridgeState};

use crate::errors;

use super::{
    bridge_login::{BridgeClosed, BridgeLoginDialog},
    controls::{Page, button, danger_button, group, note, page, row},
    view::SettingsView,
};

const NOT_CONNECTED: &str = "Not connected.";
const LOGIN_BROKEN: &str = "The connection is broken. Disconnect it and connect again.";

impl SettingsView {
    pub fn bridge_event(&mut self, event: BridgeEvent, cx: &mut Context<Self>) {
        match event {
            BridgeEvent::Bridges(bridges) => self.bridges = Some(bridges),
            BridgeEvent::State { network, state } => {
                let known = self.bridges.iter_mut().flatten();
                for bridge in known.filter(|bridge| bridge.network == network) {
                    bridge.state = state.clone();
                }
            }
            BridgeEvent::Step { network, step } => {
                if let Some((dialog, _)) = &self.bridge_login {
                    dialog.update(cx, |dialog, cx| dialog.show(&network, step, cx));
                }
            }
            BridgeEvent::Failed(error) => self.status = Some(errors::sentence(&error)),
        }
        cx.notify();
    }

    fn connect_bridge(&mut self, bridge: Bridge, window: &mut Window, cx: &mut Context<Self>) {
        let client = self.client.clone();
        let dialog = cx.new(|cx| BridgeLoginDialog::new(client, bridge, window, cx));
        let closed = cx.subscribe_in(&dialog, window, |this, _, _: &BridgeClosed, window, cx| {
            this.close_bridge_login(window, cx);
        });
        self.bridge_login = Some((dialog, closed));
        cx.notify();
    }

    pub(super) fn close_bridge_login(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let open = self.bridge_login.take().is_some();
        if open {
            self.client.bridges(BridgeCommand::Cancel);
            window.focus(&self.focus_handle(cx), cx);
            cx.notify();
        }
        open
    }

    pub(super) fn render_bridges(&self, cx: &mut Context<Self>) -> Page {
        let content = match &self.bridges {
            None => vec![note("Loading the apps you can connect")],
            Some(bridges) if bridges.is_empty() => vec![note(
                "Kova doesn't know a way to connect other apps on your homeserver. It works with an account on unredacted.org.",
            )],
            Some(bridges) => vec![
                note(
                    "Your homeserver makes the connection. Its admins could read what passes through it, also in encrypted rooms.",
                ),
                group(
                    "Apps",
                    bridges
                        .iter()
                        .flat_map(|bridge| self.bridge_rows(bridge, cx))
                        .collect(),
                ),
            ],
        };
        page(
            "Other chat apps",
            "Read and answer your chats from other apps in Kova.",
            content,
        )
    }

    fn bridge_rows(&self, bridge: &Bridge, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let hint = match &bridge.state {
            BridgeState::Connected(logins) => {
                return logins
                    .iter()
                    .enumerate()
                    .map(|(index, login)| login_row(bridge, index, login, cx))
                    .collect();
            }
            BridgeState::Checking => "Checking the connection.",
            BridgeState::Disconnected => NOT_CONNECTED,
            BridgeState::NoAnswer => "The bridge doesn't answer right now. Try again later.",
        };
        let chosen = bridge.clone();
        vec![row(
            bridge.name.to_string(),
            hint,
            button(
                SharedString::from(format!("connect-{}", bridge.network)),
                "Connect",
                false,
                Box::new(move |this, _, window, cx| {
                    this.connect_bridge(chosen.clone(), window, cx)
                }),
                cx,
            ),
        )]
    }
}

fn login_row(
    bridge: &Bridge,
    index: usize,
    login: &BridgeLogin,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let hint: SharedString = match (login.works, login.name.is_empty()) {
        (false, _) => LOGIN_BROKEN.into(),
        (true, true) => "Connected.".into(),
        (true, false) => format!("Connected as {}.", login.name).into(),
    };
    let (network, login_id): (Arc<str>, Arc<str>) = (bridge.network.clone(), login.id.clone());
    row(
        bridge.name.to_string(),
        hint,
        danger_button(
            SharedString::from(format!("disconnect-{network}-{index}")),
            "Disconnect",
            Box::new(move |this, _, _, _| {
                this.client.bridges(BridgeCommand::Disconnect {
                    network: network.clone(),
                    login_id: login_id.clone(),
                });
            }),
            cx,
        ),
    )
}
