use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, FontWeight, SharedString, Subscription, Window, div, prelude::*,
    rgb,
};
use kith_core::{Error, JoinMode, MembershipChange, RoomCommand, RoomPreview, RoomRelation};

use crate::{
    avatar::Avatar,
    errors,
    input::{Submitted, TextInput},
    skeleton, theme,
    ui::{ButtonKind, button},
};

use super::{ChatView, page::Form};

const GAP: f32 = 8.0;
const AVATAR_SIZE: f32 = 44.0;
const BANNER_PADDING: f32 = 20.0;
const AVATAR_GAP: f32 = 12.0;

pub struct RoomCard {
    address: Arc<str>,
    preview: Option<Result<Box<RoomPreview>, SharedString>>,
    reason: Entity<TextInput>,
    _subscription: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Open,
    Join,
    Ask,
    Withdraw,
    Closed(&'static str),
}

impl Step {
    fn for_room(preview: &RoomPreview) -> Self {
        match (preview.relation, preview.join) {
            (RoomRelation::Joined, _) => Self::Open,
            (RoomRelation::Knocked, _) => Self::Withdraw,
            (RoomRelation::Banned, _) => Self::Closed("You are banned from here."),
            (RoomRelation::Invited, _) => Self::Join,
            (_, JoinMode::Open | JoinMode::SpaceMembers | JoinMode::Unknown) => Self::Join,
            (_, JoinMode::Knock | JoinMode::SpaceMembersOrKnock) => Self::Ask,
            (_, JoinMode::Invite) => Self::Closed("You need an invite to join."),
        }
    }
}

impl ChatView {
    pub fn open_card(&mut self, address: Arc<str>, window: &mut Window, cx: &mut Context<Self>) {
        if self.explore.is_none() {
            self.leave_pages();
        }
        self.refocus_composer = false;
        window.focus(&self.idle_focus, cx);
        let reason = cx.new(|cx| TextInput::new("Say who you are, if you want to", false, cx));
        let subscription =
            cx.subscribe_in(&reason, window, |this, _, _: &Submitted, window, cx| {
                this.accept_card(window, cx)
            });
        self.card = Some(RoomCard {
            address: address.clone(),
            preview: None,
            reason,
            _subscription: subscription,
        });
        self.client.room(RoomCommand::Preview(address.to_string()));
        cx.notify();
    }

    pub fn room_previewed(
        &mut self,
        address: &str,
        preview: Result<Box<RoomPreview>, Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Ok(preview) = &preview
            && self.joining.iter().any(|joining| &**joining == address)
        {
            self.joining_previews
                .insert(address.into(), preview.clone());
        }
        let Some(card) = self.card.as_mut().filter(|card| &*card.address == address) else {
            return;
        };
        if let Ok(preview) = &preview
            && Step::for_room(preview) == Step::Ask
        {
            let focus = gpui::Focusable::focus_handle(card.reason.read(cx), cx);
            window.focus(&focus, cx);
        }
        card.preview = Some(preview.map_err(|error| errors::sentence(&error)));
        cx.notify();
    }

    fn accept_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = &self.card else {
            return;
        };
        let Some(Ok(preview)) = &card.preview else {
            return;
        };
        let (room_id, address) = (preview.id.clone(), card.address.clone());
        let invited = preview.relation == RoomRelation::Invited;
        let reason = card.reason.read(cx).text().trim().to_owned();
        let step = Step::for_room(preview);
        let shown = preview.clone();
        if matches!(step, Step::Closed(_)) {
            return;
        }
        self.close_page(cx);
        match step {
            Step::Open => self.open_joined(room_id, window, cx),
            Step::Join if invited => {
                self.pending_open = Some(room_id.clone());
                self.client
                    .change_membership(MembershipChange::Join(room_id));
            }
            Step::Join => {
                self.joining_previews.insert(address.clone(), shown);
                self.join_in_background(address, cx);
            }
            Step::Ask => self.client.change_membership(MembershipChange::Knock {
                address: address.to_string(),
                reason: Some(reason).filter(|reason| !reason.is_empty()),
            }),
            Step::Withdraw => self
                .client
                .change_membership(MembershipChange::Leave(room_id)),
            Step::Closed(_) => {}
        }
    }

    pub fn render_card(&self, cx: &mut Context<Self>) -> Option<Form> {
        let card = self.card.as_ref()?;
        let (title, content, step) = match &card.preview {
            None => (
                SharedString::from("Looking for the room"),
                skeleton::spinner(cx).into_any_element(),
                None,
            ),
            Some(Err(error)) => (
                SharedString::from("Couldn't find this room"),
                div()
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(error.clone())
                    .into_any_element(),
                None,
            ),
            Some(Ok(preview)) => (
                if preview.is_space { "Space" } else { "Room" }.into(),
                self.render_preview(preview),
                Some(Step::for_room(preview)),
            ),
        };
        let accept = match step {
            Some(Step::Open) => Some(("Open", ButtonKind::Primary)),
            Some(Step::Join) => Some(("Join", ButtonKind::Primary)),
            Some(Step::Ask) => Some(("Ask to join", ButtonKind::Primary)),
            Some(Step::Withdraw) => Some(("Withdraw request", ButtonKind::Danger)),
            Some(Step::Closed(_)) | None => None,
        };
        let inside = match &card.preview {
            Some(Ok(preview))
                if preview.can_peek && step != Some(Step::Open) && self.peek.is_none() =>
            {
                Some(preview.id.clone())
            }
            _ => None,
        };
        let note = match step {
            Some(Step::Closed(reason)) => Some(reason),
            Some(Step::Withdraw) => Some("You asked to join. An admin or moderator answers it."),
            Some(Step::Ask) => Some("An admin or moderator has to let you in."),
            _ => None,
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(GAP * 2.0))
            .child(content)
            .children(note.map(|note| div().text_color(rgb(theme::TEXT_SECONDARY)).child(note)))
            .when(step == Some(Step::Ask), |this| {
                this.child(card.reason.clone())
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .children(inside.map(|room_id| {
                        button("card-peek", "Look inside", ButtonKind::Plain).on_click(
                            cx.listener(move |this, _, _, cx| this.open_peek(room_id.clone(), cx)),
                        )
                    }))
                    .children(accept.map(|(label, kind)| {
                        button("card-accept", label, kind).on_click(
                            cx.listener(|this, _, window, cx| this.accept_card(window, cx)),
                        )
                    })),
            )
            .children(self.render_peek(cx))
            .into_any_element();
        Some(Form {
            title,
            hint: SharedString::default(),
            body,
        })
    }

    pub fn render_replaced(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let room = self.open_room.as_ref()?;
        room.replaced_by.as_ref()?;
        let room_id = room.id.clone();
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(GAP))
                .px(px(BANNER_PADDING))
                .py(px(GAP))
                .bg(rgb(theme::FIELD))
                .child(
                    div().flex_1().min_w_0().child(
                        "This room has been replaced. The conversation goes on in the new one.",
                    ),
                )
                .child(
                    button("follow-upgrade", "Go to the new room", ButtonKind::Primary).on_click(
                        cx.listener(move |this, _, _, _| {
                            this.client
                                .change_membership(MembershipChange::FollowUpgrade(room_id.clone()))
                        }),
                    ),
                )
                .into_any_element(),
        )
    }

    fn render_preview(&self, preview: &RoomPreview) -> AnyElement {
        let avatar = if preview.is_space {
            Avatar::space(&preview.name, preview.avatar.clone())
        } else {
            Avatar::new(&preview.id, preview.avatar.clone())
        };
        let members = match preview.members {
            1 => "1 member".to_owned(),
            members => format!("{members} members"),
        };
        let facts = match &preview.address {
            Some(address) => format!("{address}, {members}"),
            None => members,
        };
        div()
            .flex()
            .flex_col()
            .gap(px(AVATAR_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(AVATAR_GAP))
                    .child(self.avatars.render(&avatar, AVATAR_SIZE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_BRIGHT))
                                    .child(preview.name.to_string()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(theme::LABEL_TEXT_SIZE))
                                    .text_color(rgb(theme::MUTED))
                                    .child(facts),
                            ),
                    ),
            )
            .when(!preview.topic.is_empty(), |this| {
                this.child(
                    div()
                        .w_full()
                        .whitespace_normal()
                        .child(preview.topic.to_string()),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_step_follows_the_relation_and_the_join_rule() {
        let step = |relation, join| {
            Step::for_room(&RoomPreview {
                id: "!room:localhost".into(),
                address: None,
                name: "room".into(),
                topic: "".into(),
                avatar: None,
                members: 1,
                is_space: false,
                is_voice: false,
                can_peek: false,
                join,
                relation,
            })
        };
        assert!(step(RoomRelation::Joined, JoinMode::Invite) == Step::Open);
        assert!(step(RoomRelation::Invited, JoinMode::Invite) == Step::Join);
        assert!(step(RoomRelation::Unknown, JoinMode::Open) == Step::Join);
        assert!(step(RoomRelation::Left, JoinMode::Knock) == Step::Ask);
        assert!(step(RoomRelation::Knocked, JoinMode::Knock) == Step::Withdraw);
        assert!(matches!(
            step(RoomRelation::Unknown, JoinMode::Invite),
            Step::Closed(_)
        ));
        assert!(matches!(
            step(RoomRelation::Banned, JoinMode::Open),
            Step::Closed(_)
        ));
    }
}
