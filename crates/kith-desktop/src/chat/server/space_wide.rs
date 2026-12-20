use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use kith_core::{
    LeftOut, LeftOutReason, Permission, ServerCommand, SpaceChange, SpacePermission, SpaceReport,
};

use crate::{
    errors, theme,
    ui::{ButtonKind, button},
};

use super::{
    super::{ChatView, dialog},
    Status, form,
    panel::{ServerPanel, panel},
    shell::CONTENT_WIDTH,
};

const GAP: f32 = 8.0;
const PADDING_X: f32 = 16.0;
const PADDING_Y: f32 = 10.0;
const BOTTOM: f32 = 20.0;

#[derive(Default)]
pub struct SpaceWide {
    permissions: Vec<SpacePermission>,
    asking: Option<SpaceChange>,
    report: Option<Outcome>,
}

struct Outcome {
    summary: SharedString,
    left_out: Vec<SharedString>,
}

pub enum Spread {
    Same(i64),
    Mixed { highest: i64 },
}

impl Spread {
    pub fn allows(&self, level: i64) -> bool {
        match self {
            Self::Same(needed) => level >= *needed,
            Self::Mixed { highest } => level >= *highest,
        }
    }

    pub fn highest(&self) -> i64 {
        match self {
            Self::Same(level) | Self::Mixed { highest: level } => *level,
        }
    }

    pub fn is_mixed(&self) -> bool {
        matches!(self, Self::Mixed { .. })
    }
}

impl SpaceWide {
    pub fn loaded(&mut self, permissions: Vec<SpacePermission>) {
        self.permissions = permissions;
    }

    pub fn spreads(&self) -> Vec<(Permission, Spread)> {
        self.permissions
            .iter()
            .filter_map(|entry| {
                let highest = entry.levels.iter().map(|(level, _)| *level).max();
                let spread = match (entry.level, highest) {
                    (Some(level), _) => Spread::Same(level),
                    (None, Some(highest)) => Spread::Mixed { highest },
                    (None, None) => return None,
                };
                Some((entry.permission, spread))
            })
            .collect()
    }

    fn rooms(&self, permission: Permission) -> usize {
        self.permissions
            .iter()
            .find(|entry| entry.permission == permission)
            .map_or(0, |entry| entry.levels.iter().map(|(_, rooms)| rooms).sum())
    }

    fn applied(&mut self, report: SpaceReport) {
        if let Some(now) = report.now
            && let Some(entry) = self
                .permissions
                .iter_mut()
                .find(|entry| entry.permission == now.permission)
        {
            *entry = now;
        }
        self.report = Some(Outcome {
            summary: summary(report.changed, report.left_out.len()),
            left_out: report.left_out.iter().map(left_out).collect(),
        });
    }
}

fn rooms_label(count: usize) -> String {
    if count == 1 {
        "1 room".to_owned()
    } else {
        format!("{count} rooms")
    }
}

fn summary(changed: usize, left_out: usize) -> SharedString {
    match (changed, left_out) {
        (0, 0) => "Nothing had to change.".into(),
        (changed, 0) => format!("Changed in {}.", rooms_label(changed)).into(),
        (changed, left_out) => {
            format!("Changed in {}, {left_out} left out.", rooms_label(changed)).into()
        }
    }
}

fn left_out(entry: &LeftOut) -> SharedString {
    let reason = match &entry.reason {
        LeftOutReason::NoPermission => "you can't change roles there".to_owned(),
        LeftOutReason::LevelAboveYours => "it needs a higher role than yours".to_owned(),
        LeftOutReason::TargetOutranksYou => "they have the same role as you or higher".to_owned(),
        LeftOutReason::YourOwnLevel => "your own role is never changed this way".to_owned(),
        LeftOutReason::AlsoInSpace(space) => format!("it is also part of {space}"),
        LeftOutReason::Failed(error) => errors::sentence(error).to_string(),
    };
    format!("{}: {reason}", entry.name).into()
}

impl ServerPanel {
    pub fn render_space_report(&self, cx: &mut Context<ChatView>) -> Option<AnyElement> {
        let report = self.space_wide.report.as_ref()?;
        Some(
            div()
                .flex()
                .flex_none()
                .items_start()
                .gap(px(PADDING_X))
                .max_w(px(CONTENT_WIDTH))
                .mr(px(BOTTOM))
                .mb(px(BOTTOM))
                .px(px(PADDING_X))
                .py(px(PADDING_Y))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(report.summary.clone())
                        .children(report.left_out.iter().cloned().map(form::help)),
                )
                .child(
                    button("close-report", "Close", ButtonKind::Quiet).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Some(panel) = panel(this) {
                                panel.space_wide.report = None;
                            }
                            cx.notify();
                        },
                    )),
                )
                .into_any_element(),
        )
    }

    pub fn render_space_question(
        &self,
        view: &ChatView,
        cx: &mut Context<ChatView>,
    ) -> Option<AnyElement> {
        let rooms = match self.space_wide.asking.as_ref()? {
            SpaceChange::Permission { permission, .. } => self.space_wide.rooms(*permission),
            SpaceChange::Person { .. } => view.joined_rooms_here() + 1,
        };
        let body = div()
            .flex()
            .justify_end()
            .gap(px(GAP))
            .child(
                button("space-change-cancel", "Cancel", ButtonKind::Quiet).on_click(cx.listener(
                    |this, _, _, cx| {
                        if let Some(panel) = panel(this) {
                            panel.space_wide.asking = None;
                        }
                        cx.notify();
                    },
                )),
            )
            .child(
                button("space-change-accept", "Change", ButtonKind::Primary).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.apply_space_change();
                        cx.notify();
                    },
                )),
            )
            .into_any_element();
        Some(dialog::render(
            format!("Change this in {}?", rooms_label(rooms)),
            body,
            "It applies to the space and the rooms in it. Rooms where you can't change roles are left out.".into(),
            cx,
        ))
    }
}

impl ChatView {
    fn joined_rooms_here(&self) -> usize {
        self.channels
            .iter()
            .filter(|channel| self.rooms.iter().any(|room| room.id == channel.id))
            .count()
    }

    pub(super) fn ask_space_change(&mut self, change: SpaceChange) {
        if let Some(panel) = panel(self)
            && !panel.status.busy
        {
            panel.space_wide.report = None;
            panel.space_wide.asking = Some(change);
        }
    }

    pub fn close_space_question(&mut self) -> bool {
        panel(self).is_some_and(|panel| panel.space_wide.asking.take().is_some())
    }

    fn apply_space_change(&mut self) {
        let Some(panel) = panel(self) else {
            return;
        };
        let Some(change) = panel.space_wide.asking.take() else {
            return;
        };
        panel.status = Status {
            error: None,
            busy: true,
        };
        let space_id: Arc<str> = panel.room_id.clone();
        self.client
            .server(ServerCommand::ApplyToSpace { space_id, change });
    }

    pub(super) fn space_applied(&mut self, space_id: &str, report: SpaceReport) {
        let Some(panel) = panel(self).filter(|panel| *panel.room_id == *space_id) else {
            return;
        };
        panel.status = Status::idle();
        let in_space = report
            .left_out
            .iter()
            .all(|entry| *entry.room_id != *space_id);
        if in_space && let SpaceChange::Person { user_id, level } = &report.change {
            panel.directory.set_level(user_id, *level);
            panel.directory.refilter();
        }
        panel.space_wide.applied(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_counts_rooms_and_what_was_left_out() {
        assert_eq!(summary(1, 0).as_ref(), "Changed in 1 room.");
        assert_eq!(summary(12, 2).as_ref(), "Changed in 12 rooms, 2 left out.");
        assert_eq!(summary(0, 0).as_ref(), "Nothing had to change.");
    }

    #[test]
    fn mixed_rooms_allow_a_role_only_when_all_of_them_do() {
        let spread = Spread::Mixed { highest: 50 };
        assert!(!spread.allows(25));
        assert!(spread.allows(50));
        assert!(Spread::Same(0).allows(0));
    }
}
