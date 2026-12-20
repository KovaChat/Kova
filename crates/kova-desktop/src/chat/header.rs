use crate::zoom::px;
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, rgb};

use crate::{
    call, icons, people,
    profile::{self, ProfileStore},
    theme,
    ui::{icon_button, tooltip},
};

use super::{ChatView, invites::Page, navigation, side::SideView};

pub const HEIGHT: f32 = 48.0;
const PADDING: f32 = 20.0;
const GAP: f32 = 4.0;
const TITLE_GAP: f32 = 14.0;
const AVATAR_SIZE: f32 = 24.0;
const AVATAR_GAP: f32 = 10.0;

pub fn bar(view: &ChatView, cx: &mut Context<ChatView>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .h(px(HEIGHT))
        .overflow_hidden()
        .px(px(PADDING))
        .when(view.is_compact(), |this| {
            this.child(
                icon_button("header-rooms", icons::MENU, "Rooms")
                    .on_click(cx.listener(|this, _, _, cx| this.set_rooms_over(true, cx))),
            )
        })
}

pub fn render(view: &ChatView, cx: &mut Context<ChatView>) -> Div {
    let bar = bar(view, cx);
    let Some(room) = &view.open_room else {
        return match view.shown_page() {
            Some(Page::Invites) => bar.child(title("Invites".into())),
            Some(Page::Inbox) => view.render_inbox_header(bar, cx),
            Some(Page::Devices) => bar.child(title("My devices".into())),
            None => bar,
        };
    };
    let name = people::room_name(room.direct_user.as_deref(), &room.name, cx);
    let subtitle: SharedString = if room.topic.is_empty() {
        room.direct_user.clone().map(Into::into).unwrap_or_default()
    } else {
        room.topic.clone().into()
    };
    let pinned = view.pins.count();
    let side = view.side_view();
    let avatar = navigation::room_avatar(room).map(|avatar| {
        div()
            .flex_none()
            .mr(px(AVATAR_GAP - GAP))
            .child(profile::with_dot(
                view.avatars.render(&avatar, AVATAR_SIZE),
                AVATAR_SIZE,
                room.direct_user
                    .as_deref()
                    .and_then(|user| cx.global::<ProfileStore>().presence(user)),
                theme::BACKGROUND,
            ))
    });
    bar.children(avatar)
        .child(title(name.clone()))
        .child(
            div()
                .id("room-topic")
                .flex_1()
                .min_w_0()
                .ml(px(TITLE_GAP - GAP))
                .truncate()
                .text_size(px(theme::LABEL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .when(!view.is_compact(), |this| {
                    this.tooltip(tooltip(subtitle.clone())).child(subtitle)
                }),
        )
        .child(call::header_actions(
            &view.call,
            room,
            &name,
            view.may_here(|rights| rights.call),
            cx,
        ))
        .child(
            icon_button("header-threads", icons::THREAD, "Threads")
                .when(
                    matches!(side, Some(SideView::Threads | SideView::Thread)),
                    |this| closes(this, ChatView::toggle_thread_list, cx),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_thread_list(cx))),
        )
        .child(
            icon_button(
                "header-pins",
                icons::PIN,
                match pinned {
                    0 => "Pinned messages".to_string(),
                    count => format!("Pinned messages ({count})"),
                },
            )
            .when(side == Some(SideView::Pins), |this| {
                closes(this, ChatView::toggle_pins, cx)
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_pins(cx))),
        )
        .child(
            icon_button("header-members", icons::MEMBERS, "Members (Ctrl+U)")
                .when(side == Some(SideView::Members), |this| {
                    closes(this, ChatView::toggle_members, cx)
                })
                .on_click(cx.listener(|this, _, _, cx| this.toggle_members(cx))),
        )
        .child(super::search::render_field(view))
}

pub fn closes(
    button: gpui::Stateful<Div>,
    toggle: fn(&mut ChatView, &mut Context<ChatView>),
    cx: &mut Context<ChatView>,
) -> gpui::Stateful<Div> {
    button
        .bg(rgb(theme::SELECTED))
        .text_color(rgb(theme::TEXT_BRIGHT))
        .capture_any_mouse_down(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            toggle(this, cx);
        }))
}

pub fn title(text: SharedString) -> Div {
    div()
        .flex_none()
        .max_w_1_2()
        .truncate()
        .text_size(px(theme::TITLE_TEXT_SIZE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT_BRIGHT))
        .child(text)
}
