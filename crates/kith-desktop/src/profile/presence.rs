use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Div, SharedString, div, prelude::*, rgb};
use jiff::Timestamp;
use kith_core::{Presence, PresenceInfo};
use rustc_hash::FxHashMap;

use crate::theme;

use super::time;

const DOT_RATIO: f32 = 3.0;
const MIN_DOT: f32 = 11.0;
const MAX_DOT: f32 = 16.0;
const DOT_OFFSET: f32 = 2.0;
pub const PRESENCES: [(&str, Presence, &str, &str); 4] = [
    ("status-online", Presence::Online, "Online", ""),
    ("status-idle", Presence::Idle, "Idle", "After 10 min"),
    (
        "status-busy",
        Presence::DoNotDisturb,
        "Do not disturb",
        "Mutes alerts",
    ),
    (
        "status-invisible",
        Presence::Offline,
        "Invisible",
        "Appear offline",
    ),
];

#[derive(Clone)]
pub struct PresenceLine {
    pub presence: Presence,
    pub label: SharedString,
    pub status: Option<SharedString>,
}

impl PresenceLine {
    pub fn own(presence: Presence, status: Option<Arc<str>>) -> Self {
        let label = match presence {
            Presence::Online => "Online",
            Presence::Idle => "Idle",
            Presence::DoNotDisturb => "Do not disturb",
            Presence::Offline => "Invisible",
        };
        Self {
            presence,
            label: label.into(),
            status: status.map(SharedString::from),
        }
    }

    pub fn new(info: &PresenceInfo, now: Timestamp) -> Self {
        Self {
            presence: info.presence,
            label: label(info, now),
            status: info.status.clone().map(SharedString::from),
        }
    }
}

pub fn color(presence: Presence) -> Option<u32> {
    match presence {
        Presence::Online => Some(theme::LIVE),
        Presence::Idle => Some(theme::IDLE),
        Presence::DoNotDisturb => Some(theme::ERROR),
        Presence::Offline => None,
    }
}

pub fn status_dot(presence: Presence, size: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .map(|this| match color(presence) {
            Some(color) => this.bg(rgb(color)),
            None => this.border_1().border_color(rgb(theme::MUTED)),
        })
}

pub fn with_dot(
    avatar: AnyElement,
    size: f32,
    presence: Option<Presence>,
    ring: u32,
) -> AnyElement {
    let Some(color) = presence.and_then(color) else {
        return avatar;
    };
    let dot = (size / DOT_RATIO).clamp(MIN_DOT, MAX_DOT);
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(avatar)
        .child(
            div()
                .absolute()
                .right(px(-DOT_OFFSET))
                .bottom(px(-DOT_OFFSET))
                .size(px(dot))
                .rounded_full()
                .bg(rgb(color))
                .border_2()
                .border_color(rgb(ring)),
        )
        .into_any_element()
}

fn label(info: &PresenceInfo, now: Timestamp) -> SharedString {
    match (info.presence, info.last_active_ms) {
        (Presence::Online, _) => "Online".into(),
        (Presence::Idle, _) => "Idle".into(),
        (Presence::DoNotDisturb, _) => "Do not disturb".into(),
        (Presence::Offline, Some(last_active)) => {
            format!("Offline, last active {}", time::ago(last_active, now)).into()
        }
        (Presence::Offline, None) => "Offline".into(),
    }
}

pub fn is_online(presence: &FxHashMap<Arc<str>, PresenceInfo>, user_id: &str) -> bool {
    presence
        .get(user_id)
        .is_some_and(|info| info.presence != Presence::Offline)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(presence: Presence, last_active_ms: Option<u64>) -> PresenceInfo {
        PresenceInfo {
            presence,
            last_active_ms,
            status: None,
        }
    }

    #[test]
    fn offline_people_show_when_they_were_last_active() {
        let now = Timestamp::from_millisecond(3_600_000).unwrap();
        assert_eq!(
            label(&info(Presence::Offline, Some(0)), now).as_ref(),
            "Offline, last active 1 hour ago"
        );
        assert_eq!(label(&info(Presence::Idle, Some(0)), now).as_ref(), "Idle");
        assert_eq!(color(Presence::Offline), None);
        assert_eq!(color(Presence::Online), Some(theme::LIVE));
    }
}
