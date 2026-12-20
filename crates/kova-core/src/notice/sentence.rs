use super::{Notice, StateChange};
use crate::{Access, History, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Verb {
    pub one: &'static str,
    pub many: &'static str,
}

const fn verb(one: &'static str, many: &'static str) -> Option<Verb> {
    Some(Verb { one, many })
}

impl Notice {
    pub fn sentence(&self) -> String {
        let sender = &self.sender_name;
        let subject = &self.subject_name;
        match &self.change {
            StateChange::Joined => format!("{subject} joined"),
            StateChange::Left => format!("{subject} left"),
            StateChange::Invited => format!("{sender} invited {subject}"),
            StateChange::Kicked => format!("{sender} removed {subject}"),
            StateChange::Banned => format!("{sender} banned {subject}"),
            StateChange::Unbanned => format!("{sender} unbanned {subject}"),
            StateChange::Renamed { from, to } => match (from, to) {
                (Some(from), Some(to)) => format!("{from} changed their name to {to}"),
                (None, Some(to)) => format!("{} set their name to {to}", self.subject_id),
                (Some(from), None) => format!("{from} removed their name"),
                (None, None) => format!("{subject} changed their name"),
            },
            StateChange::AvatarChanged => format!("{subject} changed their picture"),
            StateChange::RoomName(name) => format!("{sender} renamed the room to {name}"),
            StateChange::Topic(topic) if topic.is_empty() => format!("{sender} removed the topic"),
            StateChange::Topic(topic) => format!("{sender} changed the topic to {topic}"),
            StateChange::RoomAvatar => format!("{sender} changed the room picture"),
            StateChange::Encrypted => format!("{sender} turned on end-to-end encryption"),
            StateChange::Pinned => format!("{sender} pinned a message"),
            StateChange::Unpinned => format!("{sender} unpinned a message"),
            StateChange::PinsChanged => format!("{sender} changed the pinned messages"),
            StateChange::AskedToJoin => format!("{subject} asked to join"),
            StateChange::StoppedAsking => format!("{subject} no longer asks to join"),
            StateChange::RequestDeclined => format!("{sender} declined the request of {subject}"),
            change => room_notice(sender, change),
        }
    }
}

impl StateChange {
    pub fn verb(&self) -> Option<Verb> {
        match self {
            Self::Joined => verb("joined", "joined"),
            Self::Left => verb("left", "left"),
            Self::Invited => verb("was invited", "were invited"),
            Self::Kicked => verb("was removed", "were removed"),
            Self::Banned => verb("was banned", "were banned"),
            Self::Unbanned => verb("was unbanned", "were unbanned"),
            Self::Renamed { .. } => verb("changed their name", "changed their names"),
            Self::AvatarChanged => verb("changed their picture", "changed their pictures"),
            Self::AskedToJoin => verb("asked to join", "asked to join"),
            Self::StoppedAsking => verb("no longer asks to join", "no longer ask to join"),
            Self::RequestDeclined => verb("was declined", "were declined"),
            _ => None,
        }
    }
}

fn room_notice(sender: &str, change: &StateChange) -> String {
    match change {
        StateChange::Created => format!("{sender} created this room"),
        StateChange::Roles(changes) if changes.is_empty() => {
            format!("{sender} changed the permissions")
        }
        StateChange::Roles(changes) => {
            let people: Vec<String> = changes
                .iter()
                .map(|change| {
                    let role = match Role::for_level(change.level) {
                        Role::Admin => "Admin".into(),
                        Role::Moderator => "Moderator".into(),
                        Role::Member => "Member".into(),
                        Role::Custom(level) => format!("level {level}"),
                    };
                    format!("{} to {role}", change.user_id)
                })
                .collect();
            format!("{sender} changed the role of {}", people.join(", "))
        }
        StateChange::WhoCanJoin(access) => format!(
            "{sender} changed who can join to {}",
            match access {
                Access::Public => "anyone",
                Access::InviteOnly => "invited people",
                Access::ServerMembers => "members of a space",
                Access::Knock => "people who ask first",
                Access::KnockOrServerMembers => "members of a space and people who ask first",
            }
        ),
        StateChange::History(history) => format!(
            "{sender} made the history visible to {}",
            match history {
                History::Anyone => "anyone",
                History::Members => "all members",
                History::SinceInvited => "members since they were invited",
                History::SinceJoined => "members since they joined",
            }
        ),
        StateChange::Address(Some(address)) => {
            format!("{sender} set the room address to {address}")
        }
        StateChange::Address(None) => format!("{sender} removed the room address"),
        StateChange::Guests(true) => format!("{sender} let guests join"),
        StateChange::Guests(false) => format!("{sender} stopped guests from joining"),
        StateChange::ServerAccess => format!("{sender} changed the allowed homeservers"),
        StateChange::Replaced => format!("{sender} replaced this room with a new one"),
        _ => format!("{sender} changed the room"),
    }
}
