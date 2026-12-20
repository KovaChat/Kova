use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kith_core::RoomCommand;

use crate::{
    icons, theme,
    ui::{self, ButtonKind},
};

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

fn local_part(text: &str) -> String {
    let text = text.trim().trim_start_matches('#');
    text.split(':').next().unwrap_or(text).trim().to_owned()
}

impl ServerPanel {
    pub fn render_addresses(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let Some(addresses) = &self.addresses else {
            return form::help("Loading the addresses.");
        };
        let may_edit = self.rights(view).allow(|rights| rights.set_addresses);
        let known: Vec<(Arc<str>, bool)> = addresses
            .main
            .iter()
            .map(|address| (address.clone(), true))
            .chain(
                addresses
                    .other
                    .iter()
                    .filter(|address| addresses.main.as_ref() != Some(address))
                    .map(|address| (address.clone(), false)),
            )
            .collect();
        div()
            .id("addresses-content")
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
                    .child(if known.is_empty() {
                        form::help("No address yet. Without one, people join by invite or link.")
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(theme::CARD_GAP))
                            .children(known.into_iter().enumerate().map(
                                |(index, (address, main))| {
                                    self.render_address(index, address, main, may_edit, cx)
                                },
                            ))
                            .into_any_element()
                    })
                    .when(may_edit, |this| {
                        this.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(GAP))
                                .child(div().flex_1().min_w_0().child(self.new_address.clone()))
                                .child(form::button(
                                    "add-address",
                                    "Add address",
                                    false,
                                    true,
                                    Box::new(|this, window, cx| this.add_address(window, cx)),
                                    cx,
                                )),
                        )
                    })
                    .child(if may_edit {
                        form::toggle(
                            "listed",
                            "Show in the room directory of your homeserver",
                            addresses.listed,
                            true,
                            |this| {
                                if let Some(panel) = panel(this)
                                    && let Some(addresses) = &panel.addresses
                                {
                                    let command = RoomCommand::SetListed {
                                        room_id: panel.room_id.clone(),
                                        listed: !addresses.listed,
                                    };
                                    this.client.room(command);
                                }
                            },
                            cx,
                        )
                    } else {
                        form::fixed(
                            "Room directory of your homeserver",
                            if addresses.listed {
                                "Listed"
                            } else {
                                "Not listed"
                            },
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_address(
        &self,
        index: usize,
        address: Arc<str>,
        main: bool,
        may_edit: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let room_id = self.room_id.clone();
        let (make_main, remove) = (address.clone(), address.clone());
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING))
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(address.to_string()),
            )
            .when(main, |this| {
                this.child(
                    div()
                        .text_size(px(theme::LABEL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child("Main address"),
                )
            })
            .when(may_edit && !main, |this| {
                let room_id = room_id.clone();
                this.child(
                    ui::button(("main-address", index), "Make main", ButtonKind::Quiet).on_click(
                        cx.listener(move |this, _, _, _| {
                            this.client.room(RoomCommand::SetMainAddress {
                                room_id: room_id.clone(),
                                address: Some(make_main.clone()),
                            })
                        }),
                    ),
                )
            })
            .when(may_edit, |this| {
                this.child(form::icon_button(
                    ("remove-address", index),
                    icons::CLOSE,
                    "Remove this address",
                    true,
                    Box::new(move |this, _, _| {
                        this.client.room(RoomCommand::RemoveAddress {
                            room_id: room_id.clone(),
                            address: remove.clone(),
                        })
                    }),
                    cx,
                ))
            })
            .into_any_element()
    }
}

impl ChatView {
    pub(super) fn add_address(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(panel) = panel(self) else {
            return;
        };
        let input = panel.new_address.clone();
        let name = local_part(input.read(cx).text());
        if name.is_empty() {
            return;
        }
        let room_id = panel.room_id.clone();
        input.update(cx, |input, cx| input.clear(window, cx));
        self.client.room(RoomCommand::AddAddress { room_id, name });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_typed_with_or_without_the_homeserver() {
        assert_eq!(local_part("general"), "general");
        assert_eq!(local_part(" #general:localhost "), "general");
        assert_eq!(local_part("#"), "");
    }
}
