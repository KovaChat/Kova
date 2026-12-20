use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, rgb};
use kova_core::MutualRoom;

use crate::{
    avatar::{Avatar, Avatars},
    chat::ChatView,
    theme,
};

const AVATAR_SIZE: f32 = 20.0;
const LIST_HEIGHT: f32 = 160.0;
const ROW_HEIGHT: f32 = 28.0;
const GAP: f32 = 8.0;

pub fn render(rooms: &[MutualRoom], avatars: &Avatars, cx: &mut Context<ChatView>) -> AnyElement {
    let rows = rooms.iter().enumerate().map(|(index, room)| {
        let room_id = room.id.clone();
        div()
            .id(("shared-room", index))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(GAP))
            .h(px(ROW_HEIGHT))
            .px(px(GAP))
            .rounded(px(theme::RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::SELECTED)))
            .child(avatars.render(&Avatar::new(&room.id, room.avatar.clone()), AVATAR_SIZE))
            .child(div().min_w_0().truncate().child(room.name.to_string()))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close_profile(cx);
                this.open_anywhere(room_id.clone(), window, cx);
            }))
            .into_any_element()
    });
    list("shared-rooms", rows.collect())
}

pub fn render_names(id: &'static str, names: &[Arc<str>]) -> AnyElement {
    let rows = names.iter().map(|name| {
        div()
            .flex_none()
            .flex()
            .items_center()
            .h(px(ROW_HEIGHT))
            .px(px(GAP))
            .child(div().min_w_0().truncate().child(name.to_string()))
            .into_any_element()
    });
    list(id, rows.collect())
}

fn list(id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .id(id)
        .flex()
        .flex_col()
        .max_h(px(LIST_HEIGHT))
        .overflow_y_scroll()
        .children(rows)
        .into_any_element()
}
