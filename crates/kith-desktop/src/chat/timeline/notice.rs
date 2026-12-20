use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};
use jiff::tz::TimeZone;
use kith_core::{NicknameMap, Notice, RoleChange, StateChange, Verb};

use crate::{
    chat::ChatView,
    icons::{self, Icon},
    theme,
};

use super::{ROW_PADDING_X, format_time, time_format};

const ICON_COLUMN: f32 = 36.0;
const ICON_GAP: f32 = 12.0;
const LINE_PADDING_Y: f32 = 2.0;
const TEXT_GAP: f32 = 8.0;

pub struct NoticeRow {
    notice: Notice,
    icon: Icon,
    pub(super) text: SharedString,
    timestamp_ms: u64,
    time: SharedString,
    pub(super) member: Option<Member>,
    pub(super) run: Run,
}

pub(super) struct Member {
    pub(super) name: SharedString,
    pub(super) verb: Verb,
}

pub(super) enum Run {
    Single,
    Head {
        summary: SharedString,
        expanded: bool,
    },
    Member {
        shown: bool,
    },
}

impl NoticeRow {
    pub fn timestamp_ms(&self) -> u64 {
        self.timestamp_ms
    }

    pub fn new(notice: Notice, zone: &TimeZone, clock_24h: bool, nicknames: &NicknameMap) -> Self {
        let mut row = Self {
            icon: icons::SETTINGS,
            text: SharedString::default(),
            timestamp_ms: notice.timestamp_ms,
            time: format_time(notice.timestamp_ms, time_format(clock_24h), zone),
            member: None,
            run: Run::Single,
            notice,
        };
        row.refresh_names(nicknames, &|_| None);
        row
    }

    pub fn names_roles(&self) -> bool {
        matches!(&self.notice.change, StateChange::Roles(changes) if !changes.is_empty())
    }

    pub fn refresh_names(
        &mut self,
        nicknames: &NicknameMap,
        member: &dyn Fn(&str) -> Option<Arc<str>>,
    ) -> bool {
        let name = |user_id: &str, name: &Arc<str>| nicknames.get(user_id).unwrap_or(name).clone();
        let named = Notice {
            sender_name: name(&self.notice.sender_id, &self.notice.sender_name),
            subject_name: name(&self.notice.subject_id, &self.notice.subject_name),
            change: match &self.notice.change {
                StateChange::Roles(changes) => StateChange::Roles(
                    changes
                        .iter()
                        .map(|change| RoleChange {
                            user_id: nicknames
                                .get(&change.user_id)
                                .cloned()
                                .or_else(|| member(&change.user_id))
                                .unwrap_or_else(|| change.user_id.clone()),
                            ..change.clone()
                        })
                        .collect(),
                ),
                change => change.clone(),
            },
            ..self.notice.clone()
        };
        let text = named.sentence();
        let changed = self.text != text;
        self.icon = icon(&named.change);
        self.text = text.into();
        self.member = named.change.verb().map(|verb| Member {
            name: named.subject_name.into(),
            verb,
        });
        changed
    }

    pub fn refresh_time(&mut self, zone: &TimeZone, clock_24h: bool) {
        self.time = format_time(self.timestamp_ms, time_format(clock_24h), zone);
    }

    pub(super) fn expanded(&self) -> bool {
        matches!(
            self.run,
            Run::Head { expanded: true, .. } | Run::Member { shown: true }
        )
    }

    pub(super) fn visible(&self) -> bool {
        !matches!(self.run, Run::Member { shown: false })
    }
}

fn icon(change: &StateChange) -> Icon {
    match change {
        StateChange::Joined => icons::LOG_IN,
        StateChange::Left => icons::LOG_OUT,
        StateChange::Invited | StateChange::AskedToJoin => icons::ACCOUNT_PLUS,
        StateChange::Kicked | StateChange::StoppedAsking | StateChange::RequestDeclined => {
            icons::ACCOUNT_REMOVE
        }
        StateChange::Banned | StateChange::Unbanned => icons::BAN,
        StateChange::Renamed { .. } | StateChange::AvatarChanged => icons::ACCOUNT_EDIT,
        StateChange::RoomName(_) | StateChange::Topic(_) => icons::EDIT,
        StateChange::RoomAvatar => icons::IMAGE,
        StateChange::Encrypted => icons::LOCK,
        StateChange::Pinned | StateChange::PinsChanged => icons::PIN,
        StateChange::Unpinned => icons::PIN_OFF,
        _ => icons::SETTINGS,
    }
}

pub fn render(row: &NoticeRow, index: usize, cx: &mut Context<ChatView>) -> AnyElement {
    match &row.run {
        Run::Member { shown: false } => div().into_any_element(),
        Run::Single | Run::Member { shown: true } => line(row.icon, row.text.clone(), row)
            .when(matches!(row.run, Run::Member { .. }), |this| {
                this.pl(px(ROW_PADDING_X + ICON_COLUMN + ICON_GAP))
            })
            .into_any_element(),
        Run::Head { summary, expanded } => {
            let head = line(icons::MEMBERS, summary.clone(), row)
                .id(("notice-run", index))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SURFACE)))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_run(index, cx)))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::DIM))
                        .child(if *expanded {
                            icons::CHEVRON_UP
                        } else {
                            icons::CHEVRON_DOWN
                        }),
                );
            if !*expanded {
                return head.into_any_element();
            }
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(head)
                .child(
                    line(row.icon, row.text.clone(), row)
                        .pl(px(ROW_PADDING_X + ICON_COLUMN + ICON_GAP)),
                )
                .into_any_element()
        }
    }
}

fn line(icon: Icon, text: SharedString, row: &NoticeRow) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(ICON_GAP))
        .w_full()
        .px(px(ROW_PADDING_X))
        .py(px(LINE_PADDING_Y))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(
            div()
                .flex_none()
                .flex()
                .justify_center()
                .w(px(ICON_COLUMN))
                .child(icon),
        )
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(TEXT_GAP))
                .min_w_0()
                .child(div().min_w_0().truncate().child(text))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::DIM))
                        .child(row.time.clone()),
                ),
        )
}
