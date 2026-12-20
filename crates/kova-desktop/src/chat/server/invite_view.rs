use std::ops::Range;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb, uniform_list};

use crate::{avatar::Avatars, icons, theme, ui::check_box, ui::tooltip};

use super::invite::{InviteDialog, Outcome};
use super::{
    super::{ChatView, page::Form},
    ServerAction, ServerDialog, form,
};

const ROW_HEIGHT: f32 = 40.0;
const VISIBLE_ROWS: usize = 7;
const AVATAR_SIZE: f32 = 24.0;
const CHIP_AVATAR_SIZE: f32 = 16.0;
const GAP: f32 = 8.0;
const CHIP_NAME_WIDTH: f32 = 160.0;

fn render_rows(
    view: &mut ChatView,
    range: Range<usize>,
    cx: &mut Context<ChatView>,
) -> Vec<AnyElement> {
    let Some(ServerDialog::Invite(dialog)) = &view.server.dialog else {
        return Vec::new();
    };
    let denied = !view.may_invite_to(&dialog.room_id);
    range
        .filter_map(|position| {
            let person = dialog.row(position)?;
            let blocked = dialog.blocked(&person.user_id);
            let selected = dialog.is_selected(&person.user_id);
            let outcome = dialog.outcomes.get(&person.user_id);
            let raw = dialog.raw.is_some() && position == 0;
            let enabled = blocked.is_none() && !denied;
            let (state, state_color): (SharedString, u32) = match (outcome, blocked) {
                (Some(Outcome::Failed(_)), _) => ("Failed".into(), theme::ERROR),
                (Some(Outcome::Invited), _) => ("Invited".into(), theme::TEXT_SECONDARY),
                (None, Some(state)) => (state.into(), theme::MUTED),
                (None, None) if raw => ("New".into(), theme::MUTED),
                (None, None) if person.direct => ("Direct message".into(), theme::DIM),
                (None, None) => (SharedString::default(), theme::DIM),
            };
            Some(
                div()
                    .id(("invite-row", position))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .h(px(ROW_HEIGHT))
                    .px(px(GAP))
                    .rounded(px(theme::RADIUS))
                    .when(selected, |this| this.bg(rgb(theme::SELECTED)))
                    .when(enabled, |this| {
                        this.cursor_pointer()
                            .hover(|style| style.bg(rgb(theme::FIELD)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(ServerDialog::Invite(dialog)) = &mut this.server.dialog
                                {
                                    dialog.toggle(position);
                                }
                                cx.notify();
                            }))
                    })
                    .child(check_box(selected).when(!enabled, |this| this.invisible()))
                    .child(view.avatars.render(&person.avatar, AVATAR_SIZE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_color(rgb(if enabled {
                                        theme::TEXT
                                    } else {
                                        theme::MUTED
                                    }))
                                    .child(person.name.clone()),
                            )
                            .when(!raw, |this| {
                                this.child(
                                    div()
                                        .truncate()
                                        .text_size(px(theme::SMALL_TEXT_SIZE))
                                        .text_color(rgb(theme::MUTED))
                                        .child(SharedString::from(person.user_id.clone())),
                                )
                            }),
                    )
                    .when(!state.is_empty(), |this| {
                        this.child(
                            div()
                                .flex_none()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(state_color))
                                .child(state),
                        )
                    })
                    .into_any_element(),
            )
        })
        .collect()
}

impl InviteDialog {
    pub fn render(&self, view: &ChatView, cx: &mut Context<ChatView>) -> Form {
        let avatars = &view.avatars;
        let denied = !view.may_invite_to(&self.room_id);
        let what = if self.is_space { "space" } else { "room" };
        let count = self.row_count();
        let list: AnyElement = if count == 0 {
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(px(ROW_HEIGHT * 2.0))
                .px(px(GAP))
                .text_color(rgb(theme::MUTED))
                .child(div().w_full().whitespace_normal().child(self.empty_text()))
                .into_any_element()
        } else {
            uniform_list(
                "invite-people",
                count,
                cx.processor(|this, range: Range<usize>, _, cx| render_rows(this, range, cx)),
            )
            .track_scroll(&self.scroll)
            .w_full()
            .h(px(count.min(VISIBLE_ROWS) as f32 * ROW_HEIGHT))
            .into_any_element()
        };
        let summary = self.summary();
        let invite_label: SharedString = match (self.status.busy, self.selected.len()) {
            (true, _) => "Inviting".into(),
            (false, 0 | 1) => "Invite".into(),
            (false, count) => format!("Invite {count}").into(),
        };
        let body = form::body(vec![
            denied.then(|| {
                form::notice(
                    icons::ALERT_CIRCLE,
                    format!("You need a higher role to invite people to this {what}. Ask an admin or moderator."),
                    theme::ERROR,
                )
            }),
            self.render_history(view, cx),
            Some(self.input.clone().into_any_element()),
            (!self.selected.is_empty()).then(|| self.render_selected(avatars, cx)),
            (!self.is_contact()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP / 2.0))
                    .child(form::label(self.list_label()))
                    .child(
                        div()
                            .rounded(px(theme::RADIUS))
                            .bg(rgb(theme::FIELD))
                            .when(denied, |this| this.opacity(0.5))
                            .child(list),
                    )
                    .into_any_element()
            }),
            self.render_contact(cx),
            summary,
            form::error(self.status.error.as_ref()),
            Some(form::actions(vec![
                form::cancel("invite-cancel", "Close", cx),
                form::button(
                    "invite-submit",
                    invite_label,
                    true,
                    self.ready() && !denied,
                    Box::new(|this, _, cx| this.submit_invite(cx)),
                    cx,
                ),
            ])),
        ]);
        let hint = if self.is_space {
            "Invites to a space also cover its invite-only rooms. Press Enter to pick the first match."
        } else {
            "Press Enter to pick the first match, or type a full user ID like @name:example.org."
        };
        Form {
            title: format!("Invite people to {}", self.title).into(),
            hint: hint.into(),
            body,
        }
    }

    fn render_history(&self, view: &ChatView, cx: &mut Context<ChatView>) -> Option<AnyElement> {
        view.rooms
            .iter()
            .find(|room| room.id == self.room_id)
            .filter(|room| room.encrypted && room.newcomers_read_history)?;
        let may_change = view
            .rights_in(&self.room_id)
            .allow(|rights| rights.set_history);
        let room_id = self.room_id.clone();
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .child(div().flex_1().min_w_0().child(form::help(
                    "People you invite can also read older messages of this room.",
                )))
                .when(may_change, |this| {
                    this.child(form::button(
                        "invite-history",
                        "Change",
                        false,
                        true,
                        Box::new(move |this, window, cx| {
                            let room_id = room_id.clone();
                            this.server_action(
                                ServerAction::ChannelSettings { room_id },
                                window,
                                cx,
                            )
                        }),
                        cx,
                    ))
                })
                .into_any_element(),
        )
    }

    fn list_label(&self) -> String {
        if !self.query.trim().is_empty() {
            return match (self.results.len(), self.raw.is_some()) {
                (0, true) => "Invite someone new by user ID".into(),
                (1, _) => "1 match".into(),
                (count, _) => format!("{count} matches"),
            };
        }
        match (self.direct_count, self.candidates.len()) {
            (_, 0) => "Suggestions".into(),
            (0, all) => format!("People you share rooms with ({all})"),
            (direct, all) if direct == all => {
                format!("People you have direct messages with ({all})")
            }
            (_, all) => format!("Direct messages, then people you share rooms with ({all})"),
        }
    }

    fn empty_text(&self) -> SharedString {
        if !self.query.trim().is_empty() {
            format!(
                "No one matches \"{}\". Type a full user ID like @name:example.org to invite someone new.",
                self.query.trim()
            )
            .into()
        } else if !self.people_loaded {
            "Loading people you know".into()
        } else {
            "No suggestions yet. Type a full user ID like @name:example.org.".into()
        }
    }

    fn summary(&self) -> Option<AnyElement> {
        let invited = self
            .outcomes
            .values()
            .filter(|outcome| matches!(outcome, Outcome::Invited))
            .count();
        let failed: Vec<String> = self
            .outcomes
            .iter()
            .filter_map(|(user_id, outcome)| match outcome {
                Outcome::Failed(reason) => Some(format!("{user_id}: {reason}")),
                Outcome::Invited => None,
            })
            .collect();
        if invited == 0 && failed.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(GAP / 2.0))
                .when(invited > 0, |this| {
                    this.child(form::notice(
                        icons::CHECK,
                        match invited {
                            1 => "Invited 1 person.".to_string(),
                            count => format!("Invited {count} people."),
                        },
                        theme::TEXT_SECONDARY,
                    ))
                })
                .children(
                    failed
                        .into_iter()
                        .map(|line| form::notice(icons::ALERT_CIRCLE, line, theme::ERROR)),
                )
                .into_any_element(),
        )
    }

    fn render_selected(&self, avatars: &Avatars, cx: &mut Context<ChatView>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(GAP / 2.0))
            .children(self.selected.iter().enumerate().map(|(index, person)| {
                let user_id = person.user_id.clone();
                div()
                    .id(("invite-chip", index))
                    .flex()
                    .items_center()
                    .gap(px(GAP / 2.0))
                    .pr(px(GAP / 2.0))
                    .bg(rgb(theme::SELECTED))
                    .rounded(px(theme::RADIUS))
                    .text_color(rgb(theme::TEXT))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                    .tooltip(tooltip(format!("Remove {}", person.user_id)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ServerDialog::Invite(dialog)) = &mut this.server.dialog {
                            dialog.selected.retain(|person| person.user_id != user_id);
                        }
                        cx.notify();
                    }))
                    .child(avatars.render(&person.avatar, CHIP_AVATAR_SIZE))
                    .child(
                        div()
                            .max_w(px(CHIP_NAME_WIDTH))
                            .truncate()
                            .child(person.name.clone()),
                    )
                    .child(div().text_color(rgb(theme::MUTED)).child(icons::CLOSE))
            }))
            .into_any_element()
    }
}
