use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    Anchor, AnyElement, Context, EventEmitter, Pixels, Point, SharedString, anchored, deferred,
    div, prelude::*, rgb,
};
use kith_core::{CallElsewhere, CallMember};

use crate::{
    avatar::Avatar,
    icons::{self, Icon},
    people, theme,
    ui::{ButtonKind, button, popover},
};

use super::CallView;

const WIDTH: f32 = 320.0;
const PADDING: f32 = 14.0;
const GAP: f32 = 10.0;
const ROW_PADDING: f32 = 10.0;
const AVATAR_SIZE: f32 = 24.0;
const ICON_SIZE: f32 = 20.0;
const MOST_FACES: usize = 6;
const WINDOW_MARGIN: f32 = 8.0;
const LAYER: usize = 2;

pub struct Joining {
    room_id: Arc<str>,
    name: SharedString,
    members: Vec<CallMember>,
    position: Point<Pixels>,
}

pub struct Elsewhere {
    pub call: CallElsewhere,
    pub room_name: SharedString,
}

pub struct ToggleSounds;

impl EventEmitter<ToggleSounds> for CallView {}

#[derive(Clone, Copy)]
enum Way {
    Move,
    Beside,
}

impl CallView {
    pub fn set_elsewhere(&mut self, elsewhere: Option<Elsewhere>, cx: &mut Context<Self>) {
        if elsewhere.is_none() {
            self.joining = None;
        }
        self.elsewhere = elsewhere;
        cx.notify();
    }

    pub fn join(
        &mut self,
        room_id: Arc<str>,
        name: SharedString,
        members: Vec<CallMember>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let there = self
            .elsewhere
            .as_ref()
            .is_some_and(|elsewhere| elsewhere.call.room_id == room_id);
        if there && !self.connected_to(&room_id) {
            self.joining = Some(Joining {
                room_id,
                name,
                members,
                position,
            });
        } else {
            self.enter(name);
            self.client.join_call(room_id);
        }
        cx.notify();
    }

    fn enter(&mut self, name: SharedString) {
        self.room_name = name;
        self.stage_open = true;
    }

    fn join_as(&mut self, way: Way, cx: &mut Context<Self>) {
        if let Some(Joining { room_id, name, .. }) = self.joining.take() {
            self.enter(name);
            match way {
                Way::Move => self.client.move_call(room_id),
                Way::Beside => self.client.join_call_beside(room_id),
            }
        }
        cx.notify();
    }

    fn move_here(&mut self, cx: &mut Context<Self>) {
        if let Some(Elsewhere { call, room_name }) = &self.elsewhere {
            let (room_id, name) = (call.room_id.clone(), room_name.clone());
            self.enter(name);
            self.client.move_call(room_id);
            cx.notify();
        }
    }

    pub(super) fn render_elsewhere(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Elsewhere { call, room_name } = self.elsewhere.as_ref()?;
        let room_id = call.room_id.clone();
        Some(
            super::panel::strip()
                .child(
                    super::panel::strip_text(
                        room_name.clone(),
                        format!("On {}", call.device).into_any_element(),
                    )
                    .id("call-elsewhere")
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(super::ShowCall(room_id.clone()));
                    })),
                )
                .child(
                    button("move-call-here", "Move here", ButtonKind::Plain)
                        .on_click(cx.listener(|this, _, _, cx| this.move_here(cx))),
                )
                .into_any_element(),
        )
    }

    pub(super) fn render_joining(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let joining = self.joining.as_ref()?;
        let device = self
            .elsewhere
            .as_ref()
            .map_or("the other device".into(), |elsewhere| {
                elsewhere.call.device.to_string()
            });
        let faces = joining.members.iter().take(MOST_FACES).map(|member| {
            let avatar = Avatar::new(&member.user_id, member.avatar.clone());
            self.avatars.render(&avatar, AVATAR_SIZE)
        });
        let names: Vec<String> = joining
            .members
            .iter()
            .map(|member| people::name(&member.user_id, &member.name, cx).to_string())
            .collect();
        let card = popover("join-call")
            .w(px(WIDTH))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.joining = None;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .p(px(PADDING))
                    .pb(px(GAP))
                    .child(div().flex().gap(px(GAP / 2.0)).children(faces))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::LABEL_TEXT_SIZE))
                            .text_color(rgb(theme::TEXT_SECONDARY))
                            .child(names.join(", ")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .p(px(GAP / 2.0))
                    .pt_0()
                    .child(way(
                        "join-move",
                        icons::PHONE,
                        "Move here",
                        format!("The call moves over from {device}.").into(),
                        Way::Move,
                        cx,
                    ))
                    .child(way(
                        "join-beside",
                        icons::ADD,
                        "Use both",
                        "This device starts with microphone and sound off.".into(),
                        Way::Beside,
                        cx,
                    )),
            );
        Some(
            deferred(
                anchored()
                    .position(joining.position)
                    .anchor(Anchor::TopRight)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(card),
            )
            .with_priority(LAYER)
            .into_any_element(),
        )
    }
}

fn way(
    id: &'static str,
    icon: Icon,
    title: &'static str,
    detail: SharedString,
    way: Way,
    cx: &mut Context<CallView>,
) -> AnyElement {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(PADDING))
        .p(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .on_click(cx.listener(move |this, _, _, cx| this.join_as(way, cx)))
        .child(
            div()
                .flex_none()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(icon.size(ICON_SIZE)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_color(rgb(theme::TEXT_BRIGHT)).child(title))
                .child(
                    div()
                        .whitespace_normal()
                        .text_size(px(theme::LABEL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(detail),
                ),
        )
        .into_any_element()
}
