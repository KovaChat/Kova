use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*, rgb};
use kith_core::{Error, ExploreCommand, MembershipChange, Network};

use crate::{
    errors,
    input::{Submitted, TextInput},
    theme,
    ui::choice,
};

use super::super::{ChatView, server::form};

const GAP: f32 = 8.0;
const FIELD_WIDTH: f32 = 200.0;

#[derive(Default)]
pub struct Networks {
    list: Vec<Network>,
    chosen: Option<usize>,
    rooms: bool,
    fields: Vec<(Arc<str>, Entity<TextInput>)>,
    id: u64,
    found: Option<Result<Vec<Arc<str>>, SharedString>>,
}

impl Networks {
    pub fn loaded(&mut self, list: Vec<Network>) {
        self.list = list;
    }

    pub fn directory(&self) -> Option<Arc<str>> {
        self.list.get(self.chosen?)?.directory_id.clone()
    }
}

impl ChatView {
    fn pick_network(
        &mut self,
        chosen: Option<usize>,
        rooms: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let networks = &mut explore.networks;
        networks.chosen = chosen;
        networks.rooms = rooms;
        networks.found = None;
        networks.fields = chosen
            .and_then(|index| networks.list.get(index))
            .map(|network| {
                let fields = if rooms {
                    &network.room_fields
                } else {
                    &network.person_fields
                };
                fields
                    .iter()
                    .map(|field| {
                        let hint = if field.placeholder.is_empty() {
                            field.key.to_string()
                        } else {
                            format!("{}, like {}", field.key, field.placeholder)
                        };
                        let input = cx.new(|cx| TextInput::new(hint, false, cx));
                        if let Some((_, value)) =
                            network.preset.iter().find(|(key, _)| *key == field.key)
                        {
                            input.update(cx, |input, cx| input.set_text(value, window, cx));
                        }
                        cx.subscribe(&input, |this, _, _: &Submitted, cx| {
                            this.find_on_network(cx)
                        })
                        .detach();
                        (field.key.clone(), input)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.explore_search(cx);
    }

    fn find_on_network(&mut self, cx: &mut Context<Self>) {
        let Some(explore) = self.explore.as_mut() else {
            return;
        };
        let networks = &mut explore.networks;
        let Some(network) = networks.chosen.and_then(|index| networks.list.get(index)) else {
            return;
        };
        networks.id += 1;
        networks.found = None;
        let fields = networks
            .fields
            .iter()
            .map(|(key, input)| (key.clone(), input.read(cx).text().trim().to_owned()))
            .filter(|(_, value)| !value.is_empty())
            .collect();
        self.client.explore(ExploreCommand::FindOnNetwork {
            id: networks.id,
            protocol: network.protocol.clone(),
            rooms: networks.rooms,
            fields,
        });
        cx.notify();
    }

    pub fn found_on_network(&mut self, id: u64, found: Result<Vec<Arc<str>>, Error>) {
        if let Some(networks) = self
            .explore
            .as_mut()
            .map(|explore| &mut explore.networks)
            .filter(|networks| networks.id == id)
        {
            networks.found = Some(found.map_err(|error| errors::sentence(&error)));
        }
    }

    pub fn render_networks(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let networks = &self.explore.as_ref()?.networks;
        if networks.list.is_empty() {
            return None;
        }
        let pick = |index: Option<usize>, name: SharedString, cx: &mut Context<Self>| {
            choice(
                ("network", index.map_or(0, |index| index + 1)),
                name,
                networks.chosen == index,
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.pick_network(index, true, window, cx)),
            )
        };
        let names = std::iter::once(pick(None, "Matrix".into(), cx))
            .chain(
                networks
                    .list
                    .iter()
                    .enumerate()
                    .map(|(index, network)| pick(Some(index), network.name.clone().into(), cx)),
            )
            .collect::<Vec<_>>();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(GAP / 2.0))
                        .child(
                            div()
                                .pr(px(GAP / 2.0))
                                .text_size(px(theme::LABEL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child("Network"),
                        )
                        .children(names),
                )
                .when(networks.chosen.is_some(), |this| {
                    this.child(self.render_network_search(networks, cx))
                })
                .into_any_element(),
        )
    }

    fn render_network_search(&self, networks: &Networks, cx: &mut Context<Self>) -> AnyElement {
        let chosen = networks.chosen;
        let kind =
            [(true, "Find a room"), (false, "Find a person")].map(|(rooms, label)| {
                choice(label, label, networks.rooms == rooms).on_click(cx.listener(
                    move |this, _, window, cx| this.pick_network(chosen, rooms, window, cx),
                ))
            });
        let found = match &networks.found {
            None => None,
            Some(Err(problem)) => Some(form::error(Some(problem)).into_iter().collect()),
            Some(Ok(found)) if found.is_empty() => {
                Some(vec![form::help("Nobody and nothing found there.")])
            }
            Some(Ok(found)) => Some(
                found
                    .iter()
                    .enumerate()
                    .map(|(index, address)| {
                        let target = address.clone();
                        div()
                            .flex()
                            .items_center()
                            .gap(px(GAP))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(address.to_string()),
                            )
                            .child(form::button(
                                ("open-found", index),
                                if address.starts_with('@') {
                                    "Message"
                                } else {
                                    "Open"
                                },
                                false,
                                true,
                                Box::new(move |this, window, cx| {
                                    if target.starts_with('@') {
                                        this.client.change_membership(
                                            MembershipChange::StartDirect(target.to_string()),
                                        );
                                        this.explore = None;
                                    } else {
                                        this.open_card(target.clone(), window, cx);
                                    }
                                }),
                                cx,
                            ))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>(),
            ),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(GAP))
                    .children(kind)
                    .children(
                        networks
                            .fields
                            .iter()
                            .map(|(_, input)| div().w(px(FIELD_WIDTH)).child(input.clone())),
                    )
                    .child(form::button(
                        "find-on-network",
                        "Find",
                        false,
                        !networks.fields.is_empty(),
                        Box::new(|this, _, cx| this.find_on_network(cx)),
                        cx,
                    )),
            )
            .children(found.into_iter().flatten())
            .into_any_element()
    }
}
