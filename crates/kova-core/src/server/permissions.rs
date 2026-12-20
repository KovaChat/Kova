use matrix_sdk::ruma::{
    Int,
    events::{
        MessageLikeEventType, StateEventType, TimelineEventType,
        room::power_levels::RoomPowerLevels,
    },
};

use super::CALL_MEMBER_EVENT;

const SETTINGS_EVENTS: [&str; 7] = [
    "m.room.name",
    "m.room.topic",
    "m.room.avatar",
    "m.room.join_rules",
    "m.room.history_visibility",
    "m.room.canonical_alias",
    "m.room.encryption",
];

const MESSAGE_EVENT: &str = "m.room.message";

pub(super) struct LevelKey {
    pub group: Option<&'static str>,
    pub name: &'static str,
    pub level: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    SendMessages,
    MentionEveryone,
    PinMessages,
    RedactOthers,
    Invite,
    Kick,
    Ban,
    ChangeSettings,
    ManageChannels,
    ManageRoles,
    JoinCalls,
}

impl Permission {
    pub const ALL: [Self; 11] = [
        Self::SendMessages,
        Self::MentionEveryone,
        Self::PinMessages,
        Self::RedactOthers,
        Self::Invite,
        Self::Kick,
        Self::Ban,
        Self::ChangeSettings,
        Self::ManageChannels,
        Self::ManageRoles,
        Self::JoinCalls,
    ];

    pub(crate) fn read(self, levels: &RoomPowerLevels) -> i64 {
        let level = match self {
            Self::SendMessages => levels.for_message(MessageLikeEventType::RoomMessage),
            Self::MentionEveryone => levels.notifications.room,
            Self::PinMessages => levels.for_state(StateEventType::RoomPinnedEvents),
            Self::RedactOthers => levels.redact,
            Self::Invite => levels.invite,
            Self::Kick => levels.kick,
            Self::Ban => levels.ban,
            Self::ChangeSettings => levels.for_state(StateEventType::RoomName),
            Self::ManageChannels => levels.for_state(StateEventType::SpaceChild),
            Self::ManageRoles => levels.for_state(StateEventType::RoomPowerLevels),
            Self::JoinCalls => levels.for_state(CALL_MEMBER_EVENT.into()),
        };
        level.into()
    }

    pub(super) fn applies_to(self, is_space: bool) -> bool {
        match self {
            Self::ManageChannels => is_space,
            Self::SendMessages
            | Self::MentionEveryone
            | Self::PinMessages
            | Self::RedactOthers
            | Self::JoinCalls => !is_space,
            _ => true,
        }
    }

    pub(super) fn keys(self, levels: &RoomPowerLevels) -> Vec<LevelKey> {
        let top = |name, level: Int| {
            vec![LevelKey {
                group: None,
                name,
                level: level.into(),
            }]
        };
        let event = |name: &'static str| LevelKey {
            group: Some("events"),
            name,
            level: levels
                .events
                .get(&TimelineEventType::from(name))
                .copied()
                .unwrap_or(levels.state_default)
                .into(),
        };
        match self {
            Self::SendMessages => {
                let mut keys = top("events_default", levels.events_default);
                if levels
                    .events
                    .contains_key(&TimelineEventType::from(MESSAGE_EVENT))
                {
                    keys.push(event(MESSAGE_EVENT));
                }
                keys
            }
            Self::MentionEveryone => vec![LevelKey {
                group: Some("notifications"),
                name: "room",
                level: levels.notifications.room.into(),
            }],
            Self::RedactOthers => top("redact", levels.redact),
            Self::Invite => top("invite", levels.invite),
            Self::Kick => top("kick", levels.kick),
            Self::Ban => top("ban", levels.ban),
            Self::PinMessages => vec![event("m.room.pinned_events")],
            Self::ChangeSettings => SETTINGS_EVENTS.map(event).into(),
            Self::ManageChannels => vec![event("m.space.child")],
            Self::ManageRoles => vec![event("m.room.power_levels")],
            Self::JoinCalls => vec![event(CALL_MEMBER_EVENT)],
        }
    }
}
