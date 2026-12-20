use std::time::Duration;

use matrix_sdk::{Room, notification_settings::RoomNotificationMode};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::{Legacy, Ringing, is_direct_call, signal::Signal};
use crate::{
    Event,
    calls::{members::memberships, membership::SLOT_ID},
    clock::now_ms,
};

const NOTIFICATION: &str = "org.matrix.msc4075.rtc.notification";
const STABLE_NOTIFICATION: &str = "m.rtc.notification";
const DECLINE: &str = "org.matrix.msc4310.rtc.decline";
const STABLE_DECLINE: &str = "m.rtc.decline";
const RING: &str = "ring";
const LIFETIME_MS: u64 = 90_000;
const MAX_LIFETIME_MS: u64 = 120_000;
const MAX_AHEAD_MS: u64 = 20_000;

#[derive(Deserialize)]
pub(super) struct Notification {
    pub event_id: String,
    pub sender: String,
    pub origin_server_ts: u64,
    content: Content,
}

#[derive(Deserialize)]
struct Content {
    notification_type: String,
    sender_ts: u64,
    lifetime: u64,
    #[serde(default, rename = "m.mentions")]
    mentions: Mentions,
    #[serde(default, rename = "m.call.intent")]
    intent: String,
}

#[derive(Default, Deserialize)]
struct Mentions {
    #[serde(default)]
    user_ids: Vec<String>,
    #[serde(default)]
    room: bool,
}

impl Notification {
    pub fn parse(event_type: &str, event: &str) -> Option<Self> {
        if ![NOTIFICATION, STABLE_NOTIFICATION].contains(&event_type) {
            return None;
        }
        serde_json::from_str(event).ok()
    }

    pub fn rings(&self, own_id: &str) -> bool {
        let mentions = &self.content.mentions;
        self.sender != own_id
            && self.content.notification_type == RING
            && (mentions.room || mentions.user_ids.iter().any(|user_id| user_id == own_id))
    }

    pub fn left_ms(&self, now_ms: u64) -> u64 {
        let content = &self.content;
        let ahead = content.sender_ts.saturating_sub(self.origin_server_ts) > MAX_AHEAD_MS;
        let sent = if ahead {
            self.origin_server_ts
        } else {
            content.sender_ts
        };
        sent.saturating_add(content.lifetime)
            .saturating_sub(now_ms)
            .min(MAX_LIFETIME_MS)
    }

    pub fn has_video(&self) -> bool {
        self.content.intent.contains("video")
    }
}

pub(super) struct Rang {
    event_id: String,
    declined: UnboundedSender<()>,
    switched: Option<UnboundedSender<()>>,
}

#[derive(Deserialize)]
pub(super) struct Declined {
    sender: String,
    content: DeclinedContent,
}

#[derive(Deserialize)]
struct DeclinedContent {
    #[serde(rename = "m.relates_to")]
    relates_to: Reference,
}

#[derive(Deserialize)]
struct Reference {
    event_id: String,
}

impl Declined {
    pub fn parse(event_type: &str, event: &str) -> Option<Self> {
        if ![DECLINE, STABLE_DECLINE].contains(&event_type) {
            return None;
        }
        serde_json::from_str(event).ok()
    }
}

async fn send_ring(room: &Room, membership: &str) -> matrix_sdk::Result<String> {
    let content = json!({
        "slot_id": SLOT_ID,
        "m.mentions": { "user_ids": [], "room": true },
        "notification_type": RING,
        "m.relates_to": reference(membership),
        "m.call.intent": "audio",
        "sender_ts": now_ms(),
        "lifetime": LIFETIME_MS,
        "msc4354_sticky_key": SLOT_ID,
    });
    let sent = room
        .send_raw(NOTIFICATION, content)
        .with_sticky_duration(Duration::from_millis(LIFETIME_MS + MAX_AHEAD_MS))
        .await?;
    Ok(sent.response.event_id.to_string())
}

pub(super) async fn decline(room: &Room, notification: &str) -> matrix_sdk::Result<()> {
    let content = json!({ "m.relates_to": reference(notification) });
    room.send_raw(DECLINE, content).await.map(drop)
}

fn reference(event_id: &str) -> Value {
    json!({ "rel_type": "m.reference", "event_id": event_id })
}

impl Legacy {
    pub async fn ring_room(&self, room: &Room, membership: &str) -> UnboundedReceiver<()> {
        let (declined, declines) = mpsc::unbounded_channel();
        if is_direct_call(room)
            && let Ok(event_id) = send_ring(room, membership).await
        {
            self.lock().rang = Some(Rang {
                event_id,
                declined,
                switched: None,
            });
        }
        declines
    }

    // Reports when the other person answers the ringing with a direct call, because they can't
    // join this one. `call` then continues with theirs. Call it once after `ring_room`.
    pub fn switches(&self) -> UnboundedReceiver<()> {
        let (switched, switches) = mpsc::unbounded_channel();
        if let Some(rang) = &mut self.lock().rang {
            rang.switched = Some(switched);
        }
        switches
    }

    // Tells if we still wait in the call that this invite answers, or nothing if it isn't ours.
    pub(super) fn takes_over(&self, room: &Room, event_id: &str, invite: &Signal) -> Option<bool> {
        let mut state = self.lock();
        let switched = state
            .rang
            .as_ref()
            .filter(|rang| rang.event_id == event_id)?
            .switched
            .as_ref()?;
        let waits = switched.send(()).is_ok();
        if waits {
            state.takeover = Some((room.room_id().to_owned(), Box::new(invite.clone())));
        }
        Some(waits)
    }

    pub(super) fn declined(&self, room: &Room, declined: &Declined) {
        let event_id = &declined.content.relates_to.event_id;
        if room.own_user_id() == declined.sender.as_str() {
            return self.stop_ringing(event_id);
        }
        let mut state = self.lock();
        if let Some(rang) = state.rang.take_if(|rang| rang.event_id == *event_id) {
            let _ = rang.declined.send(());
        }
    }

    pub(super) async fn is_silent(&self, room: &Room) -> bool {
        self.own_status.do_not_disturb()
            || room.notification_mode().await == Some(RoomNotificationMode::Mute)
    }

    pub(super) async fn stop_when_over(self, room: Room, id: String) {
        let own = room.client().device_id().map(ToString::to_string);
        let own_id = room.client().user_id().map(ToString::to_string);
        let mut info = room.subscribe_info();
        loop {
            let members = memberships(&room).await;
            let answered = members.iter().any(|member| {
                Some(&member.user_id) == own_id.as_ref() && Some(&member.device_id) != own.as_ref()
            });
            if members.is_empty() || answered {
                return self.stop_ringing(&id);
            }
            if info.next().await.is_none() {
                return;
            }
        }
    }

    pub(super) fn stop_ringing(&self, id: &str) {
        let mut state = self.lock();
        if state.ringing.as_ref().map(Ringing::id) == Some(id) {
            state.ringing = None;
            let _ = self.events.send(Event::IncomingCall(None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(kind: &str, sender_ts: u64) -> Notification {
        let event = json!({
            "event_id": "$ring",
            "sender": "@bob:localhost",
            "origin_server_ts": 1_000_000,
            "content": {
                "notification_type": kind,
                "sender_ts": sender_ts,
                "lifetime": 30_000,
                "m.mentions": { "user_ids": ["@me:localhost"] },
            },
        });
        Notification::parse(NOTIFICATION, &event.to_string()).unwrap()
    }

    #[test]
    fn only_rings_that_mention_me_ring() {
        assert!(notification(RING, 1_000_000).rings("@me:localhost"));
        assert!(!notification("notification", 1_000_000).rings("@me:localhost"));
        assert!(!notification(RING, 1_000_000).rings("@eve:localhost"));
        assert!(!notification(RING, 1_000_000).rings("@bob:localhost"));
        assert!(Notification::parse("m.call.invite", "{}").is_none());
    }

    #[test]
    fn a_sender_clock_far_ahead_does_not_stretch_the_ringing() {
        assert_eq!(notification(RING, 1_000_000).left_ms(1_010_000), 20_000);
        assert_eq!(notification(RING, 1_500_000).left_ms(1_010_000), 20_000);
        assert_eq!(notification(RING, 1_000_000).left_ms(1_030_000), 0);
    }
}
