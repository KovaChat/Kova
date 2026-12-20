use std::time::Duration;

use matrix_sdk::{Client, event_handler::EventHandlerDropGuard, ruma::OwnedDeviceId};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::UnboundedSender;

use super::membership::Membership;
use crate::{Error, device_messages, engine::Signal};

pub(super) const ACTION: &str = "move the call here";
pub(super) const PATIENCE: Duration = Duration::from_secs(10);
const LEAVE_TYPE: &str = "dev.kova.call.leave";
const STAYED: &str =
    "Your other device did not leave. Leave the call there, then turn on your sound here.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    Alone,
    Answering,
    Beside,
    Moving,
}

impl Arrival {
    pub fn is_quiet(self) -> bool {
        matches!(self, Self::Beside | Self::Moving)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Departure {
    pub room_id: String,
    member_id: String,
    since: u64,
}

impl Departure {
    fn of(room_id: &str, membership: &Membership) -> Self {
        Self {
            room_id: room_id.to_owned(),
            member_id: membership.member_id.clone(),
            since: membership.since,
        }
    }

    pub fn is_for(&self, room_id: &str, membership: &Membership) -> bool {
        *self == Self::of(room_id, membership)
    }
}

pub(super) struct Move {
    from: Vec<Membership>,
    pub muted: bool,
    pub deafened: bool,
    chosen: bool,
}

impl Move {
    pub fn new(memberships: &[Membership], user_id: &str, device_id: &str) -> Self {
        Self {
            from: memberships
                .iter()
                .filter(|member| member.user_id == user_id && member.device_id != device_id)
                .cloned()
                .collect(),
            muted: false,
            deafened: false,
            chosen: false,
        }
    }

    pub fn is_over(&self, memberships: &[Membership]) -> bool {
        !self.from.iter().any(|left| memberships.contains(left))
    }

    pub fn identities(&self) -> impl Iterator<Item = String> {
        self.from.iter().map(Membership::identity)
    }

    pub fn follow(&mut self, muted: bool, deafened: bool) {
        if !self.chosen {
            self.muted = muted;
            self.deafened = deafened;
        }
    }

    pub fn choose(&mut self, muted: bool, deafened: bool) {
        self.chosen = true;
        self.muted = muted;
        self.deafened = deafened;
    }

    pub async fn ask(&self, client: &Client, room_id: &str) -> Result<(), Error> {
        for membership in &self.from {
            let device_id = OwnedDeviceId::from(membership.device_id.as_str());
            let reached = device_messages::send_own(
                client,
                LEAVE_TYPE,
                &[&*device_id],
                &Departure::of(room_id, membership),
                ACTION,
            )
            .await?;
            if reached == 0 {
                return Err(stayed());
            }
        }
        Ok(())
    }
}

pub(super) fn stayed() -> Error {
    Error::Refused {
        action: ACTION,
        reason: STAYED,
    }
}

pub(crate) fn watch(client: &Client, signals: UnboundedSender<Signal>) -> EventHandlerDropGuard {
    device_messages::watch_own(client, LEAVE_TYPE, move |_, departure: Departure| {
        let _ = signals.send(Signal::CallMoved(departure));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: &str = "!room:localhost";

    fn membership(user: &str, device: &str, since: u64) -> Membership {
        Membership {
            user_id: user.into(),
            device_id: device.into(),
            member_id: format!("{user}:{device}"),
            since,
            sticky: false,
        }
    }

    #[test]
    fn a_move_waits_for_every_other_device_of_the_same_person() {
        let here = membership("@me", "PHONE", 3);
        let there = membership("@me", "DESKTOP", 1);
        let other = membership("@bob", "BOB", 2);
        let all = [here.clone(), there.clone(), other.clone()];
        let moving = Move::new(&all, "@me", "PHONE");
        assert!(!moving.is_over(&all));
        assert!(moving.is_over(&[here, other]));
    }

    #[test]
    fn an_old_request_does_not_end_a_later_call() {
        let earlier = Departure::of(ROOM, &membership("@me", "DESKTOP", 1));
        assert!(earlier.is_for(ROOM, &membership("@me", "DESKTOP", 1)));
        assert!(!earlier.is_for(ROOM, &membership("@me", "DESKTOP", 9)));
        assert!(!earlier.is_for("!other:localhost", &membership("@me", "DESKTOP", 1)));
    }

    #[test]
    fn the_new_device_takes_over_the_microphone_unless_changed_here() {
        let mut moving = Move::new(&[], "@me", "PHONE");
        moving.follow(true, false);
        assert!(moving.muted);
        moving.choose(false, false);
        moving.follow(true, true);
        assert!(!moving.muted && !moving.deafened);
    }
}
