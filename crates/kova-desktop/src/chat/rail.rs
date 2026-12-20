use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, MouseButton, MouseDownEvent, SharedString, div, prelude::*, rgb,
};

use crate::{
    avatar::Avatar,
    icons::{self, Icon},
    theme,
    ui::tooltip,
};

use super::{
    ChatView,
    navigation::{RailItem, RailPlace},
};

pub const WIDTH: f32 = 56.0;
const TILE_SIZE: f32 = 40.0;
const TILE_MARGIN: f32 = 8.0;
const GAP: f32 = 6.0;
const HOME_GAP: f32 = 10.0;
const PADDING_Y: f32 = 10.0;
const DOT_SIZE: f32 = 6.0;
const ICON_SIZE: f32 = 20.0;
const COUNT_PADDING: f32 = 3.0;
const JOINING_OPACITY: f32 = 0.45;
const DIRECT_TAG: &str = "DM";
const ROOMS_TAG: &str = "#";

pub fn render(view: &ChatView, cx: &mut Context<ChatView>) -> impl IntoElement {
    div()
        .id("rail")
        .flex()
        .flex_col()
        .gap(px(GAP))
        .py(px(PADDING_Y))
        .w(px(WIDTH))
        .h_full()
        .flex_none()
        .overflow_y_scroll()
        .bg(rgb(theme::BACKGROUND))
        .children(
            view.navigation
                .rail
                .iter()
                .enumerate()
                .map(|(index, item)| render_item(view, index, item, cx)),
        )
        .children(view.joining().iter().enumerate().map(|(index, address)| {
            let preview = view.joining_preview(address);
            let name = preview.map_or(address, |preview| &preview.name);
            let tile = match preview {
                Some(preview) => {
                    let avatar = Avatar::space(&preview.name, preview.avatar.clone());
                    let radius = TILE_SIZE / 2.0;
                    div()
                        .flex_none()
                        .ml(px(TILE_MARGIN))
                        .opacity(JOINING_OPACITY)
                        .child(view.avatars.render_tile(&avatar, TILE_SIZE, radius, None))
                }
                None => icon_tile(icons::CLOCK).text_color(rgb(theme::DIM)),
            };
            tile.id(("joining", index)).tooltip(tooltip(format!(
                "Joining {name}. Large spaces on other homeservers can take a few minutes."
            )))
        }))
        .child(
            icon_tile(icons::ADD)
                .id("join")
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                .tooltip(tooltip("Create or join a space"))
                .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx))),
        )
        .child(
            icon_tile(icons::COMPASS)
                .id("explore")
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                .tooltip(tooltip("Explore public rooms and spaces"))
                .on_click(cx.listener(|this, _, window, cx| this.open_explore(window, cx))),
        )
}

fn icon_tile(icon: Icon) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .ml(px(TILE_MARGIN))
        .size(px(TILE_SIZE))
        .text_size(px(ICON_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(icon)
}

fn render_item(
    view: &ChatView,
    index: usize,
    item: &RailItem,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let selected = view.place == item.place;
    let place = item.place.clone();
    let last_home = item.place.space().is_none()
        && view
            .navigation
            .rail
            .get(index + 1)
            .is_none_or(|next| next.place != RailPlace::Rooms);
    let radius = if selected {
        theme::RADIUS
    } else {
        TILE_SIZE / 2.0
    };
    let tile = div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TILE_SIZE))
        .rounded(px(radius))
        .bg(rgb(if selected {
            theme::SELECTED
        } else {
            theme::FIELD
        }))
        .text_color(rgb(if selected || item.unread {
            theme::TEXT_BRIGHT
        } else {
            theme::MUTED
        }));
    let tile = match &item.avatar {
        Some(avatar) => tile.child(view.avatars.render_tile(
            avatar,
            TILE_SIZE,
            radius,
            selected.then_some(theme::SELECTED),
        )),
        None => tile
            .text_size(px(theme::TEXT_SIZE))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(if item.place == RailPlace::Rooms {
                ROOMS_TAG
            } else {
                DIRECT_TAG
            }),
    };
    div()
        .id(("space", index))
        .relative()
        .flex()
        .flex_none()
        .w_full()
        .pl(px(TILE_MARGIN))
        .when(last_home, |this| this.mb(px(HOME_GAP)))
        .cursor_pointer()
        .tooltip(tooltip(item.name.clone()))
        .when_some(item.place.space().cloned(), |this, space_id| {
            super::server::draggable_server(this, space_id, item.name.clone(), cx)
        })
        .on_click(
            cx.listener(move |this, _, window, cx| this.select_place(place.clone(), window, cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.open_space_menu(index, event.position, window, cx)
            }),
        )
        .child(tile)
        .when(item.unread && item.mentions == 0 && !selected, |this| {
            this.child(
                corner()
                    .size(px(DOT_SIZE))
                    .rounded_full()
                    .bg(rgb(theme::TEXT_BRIGHT)),
            )
        })
        .when(item.mentions > 0, |this| {
            this.child(
                corner()
                    .px(px(COUNT_PADDING))
                    .rounded(px(theme::RADIUS))
                    .bg(rgb(theme::BACKGROUND))
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .line_height(px(theme::TEXT_SIZE))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child(SharedString::from(item.mentions.to_string())),
            )
        })
        .into_any_element()
}

fn corner() -> Div {
    div().absolute().bottom_0().right(px(GAP))
}
