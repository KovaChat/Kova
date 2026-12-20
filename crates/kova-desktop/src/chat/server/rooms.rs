use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, rgb};
use kova_core::{Channel, ChannelKind};

use crate::{icons, theme, ui::icon_button};

use super::{super::ChatView, ServerAction, form, panel::ServerPanel, shell::CONTENT_WIDTH};

const ROW_HEIGHT: f32 = 40.0;
const ROW_PADDING: f32 = 10.0;
const GAP: f32 = 8.0;
const MARK_WIDTH: f32 = 16.0;
const CATEGORY_TOP: f32 = 12.0;
const LEVEL_INDENT: f32 = 16.0;
const DEEPEST_INDENT: u8 = 3;

impl ServerPanel {
    pub fn render_rooms(&self, view: &ChatView, cx: &mut Context<ChatView>) -> AnyElement {
        let manage = view.may_manage(&self.room_id);
        let create = |id: &'static str, label: &'static str, kind: ChannelKind| {
            let space_id = self.room_id.clone();
            (id, label, kind, space_id)
        };
        let buttons = [
            create("rooms-create", "Create room", ChannelKind::Room),
            create(
                "rooms-create-category",
                "Create category",
                ChannelKind::Category,
            ),
        ]
        .map(|(id, label, kind, space_id)| {
            form::button(
                id,
                label,
                false,
                true,
                Box::new(move |this, window, cx| {
                    this.server_action(
                        ServerAction::CreateChannel {
                            space_id: space_id.clone(),
                            kind,
                            parent: None,
                        },
                        window,
                        cx,
                    )
                }),
                cx,
            )
        });
        let rows: Vec<AnyElement> = view
            .channels
            .iter()
            .enumerate()
            .map(|(index, channel)| self.render_room(index, channel, view, cx))
            .collect();
        let empty = rows.is_empty();
        div()
            .id("rooms-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(CONTENT_WIDTH))
                    .max_w_full()
                    .pb(px(ROW_HEIGHT))
                    .when(manage, |this| {
                        this.child(
                            div()
                                .flex()
                                .gap(px(GAP))
                                .pb(px(CATEGORY_TOP))
                                .children(buttons),
                        )
                    })
                    .when(empty, |this| this.child(form::help("No rooms here yet.")))
                    .children(rows),
            )
            .into_any_element()
    }

    fn render_room(
        &self,
        index: usize,
        channel: &Channel,
        view: &ChatView,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let manage = view.may_arrange(&channel.id);
        let member = view.is_member(&channel.id);
        let category = channel.kind == ChannelKind::Category;
        let action = |action: fn(Arc<str>, Arc<str>) -> ServerAction| {
            let (space_id, room_id) = (self.room_id.clone(), channel.id.clone());
            cx.listener(
                move |this: &mut ChatView, _: &gpui::ClickEvent, window, cx| {
                    this.server_action(action(space_id.clone(), room_id.clone()), window, cx)
                },
            )
        };
        let up = action(|space_id, room_id| ServerAction::MoveChannel {
            space_id,
            room_id,
            up: true,
        });
        let down = action(|space_id, room_id| ServerAction::MoveChannel {
            space_id,
            room_id,
            up: false,
        });
        let edit = action(|_, room_id| ServerAction::ChannelSettings { room_id });
        let delete = action(|space_id, room_id| ServerAction::DeleteChannel { space_id, room_id });
        div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .h(px(ROW_HEIGHT))
            .pl(px(ROW_PADDING
                + f32::from(channel.depth.min(DEEPEST_INDENT))
                    * LEVEL_INDENT))
            .pr(px(ROW_PADDING))
            .when(category, |this| this.mt(px(CATEGORY_TOP)))
            .rounded(px(theme::RADIUS))
            .hover(|style| style.bg(rgb(theme::SURFACE)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_center()
                    .w(px(MARK_WIDTH))
                    .text_color(rgb(theme::MUTED))
                    .map(|this| match (category, channel.is_voice) {
                        (true, _) => this.child(icons::CHEVRON_DOWN),
                        (false, true) => this.child(icons::VOLUME),
                        (false, false) => this.child("#"),
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(category, |this| {
                        this.font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_SECONDARY))
                    })
                    .child(SharedString::from(channel.name.clone())),
            )
            .when(manage, |this| {
                this.child(
                    icon_button(("room-up", index), icons::CHEVRON_UP, "Move up").on_click(up),
                )
                .child(
                    icon_button(("room-down", index), icons::CHEVRON_DOWN, "Move down")
                        .on_click(down),
                )
            })
            .when(member, |this| {
                this.child(
                    icon_button(("room-edit", index), icons::SETTINGS, "Settings").on_click(edit),
                )
            })
            .when(manage, |this| {
                this.child(
                    icon_button(
                        ("room-remove", index),
                        icons::DELETE,
                        "Remove from the space",
                    )
                    .on_click(delete),
                )
            })
            .into_any_element()
    }
}
