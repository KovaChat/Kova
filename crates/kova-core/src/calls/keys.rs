use kova_platform::clock::Instant;
use std::time::Duration;

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_PAD_INDIFFERENT},
};
use rustc_hash::FxHashSet;
use serde::Deserialize;
use serde_json::{Value, json};

use super::membership::{Membership, member_id};

pub(crate) const KEY_EVENT_TYPE: &str = "io.element.call.encryption_keys";
pub(crate) const STICKY_KEY_EVENT_TYPE: &str = "m.rtc.encryption_key";
const ROTATION_GRACE: Duration = Duration::from_secs(10);
pub(crate) const KEY_RING_SIZE: u8 = 255;
const KEY_LENGTH: usize = 32;

pub(crate) struct OutboundKey {
    pub index: u8,
    pub key: [u8; KEY_LENGTH],
    created: Instant,
    shared_with: FxHashSet<Membership>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Rollout {
    pub targets: Vec<Membership>,
    pub rotated: bool,
}

impl OutboundKey {
    pub fn new(index: u8, now: Instant) -> Result<Self, getrandom::Error> {
        let mut key = [0; KEY_LENGTH];
        getrandom::fill(&mut key)?;
        Ok(Self {
            index,
            key,
            created: now,
            shared_with: FxHashSet::default(),
        })
    }

    pub fn plan(
        &mut self,
        others: &[Membership],
        now: Instant,
    ) -> Result<Rollout, getrandom::Error> {
        let left = self
            .shared_with
            .iter()
            .any(|shared| !others.contains(shared));
        let joined = others
            .iter()
            .any(|member| !self.shared_with.contains(member));
        let rotated = left || joined && now.duration_since(self.created) >= ROTATION_GRACE;
        if rotated {
            *self = Self::new(next_index(self.index), now)?;
        }
        let targets = others
            .iter()
            .filter(|member| !self.shared_with.contains(*member))
            .cloned()
            .collect();
        Ok(Rollout { targets, rotated })
    }

    pub fn shared(&mut self, members: impl IntoIterator<Item = Membership>) {
        self.shared_with.extend(members);
    }

    pub fn sticky_content(&self, room_id: &str, own: &Membership) -> Value {
        json!({
            "room_id": room_id,
            "member_id": own.member_id,
            "media_key": { "index": self.index, "key": STANDARD.encode(self.key) },
            "member": { "claimed_device_id": own.device_id },
        })
    }

    pub fn content(&self, room_id: &str, own: &Membership) -> Value {
        let media_key = json!({ "index": self.index, "key": STANDARD.encode(self.key) });
        json!({
            "room_id": room_id,
            "member_id": own.member_id,
            "media_key": media_key,
            "keys": media_key,
            "member": { "claimed_device_id": own.device_id, "id": own.member_id },
        })
    }
}

fn next_index(index: u8) -> u8 {
    (index + 1) % KEY_RING_SIZE
}

#[derive(Deserialize)]
pub(crate) struct KeyEvent {
    #[serde(rename = "type")]
    event_type: String,
    content: KeyContent,
}

#[derive(Deserialize)]
struct KeyContent {
    room_id: String,
    member_id: Option<String>,
    media_key: Option<WireKey>,
    keys: Option<WireKey>,
    member: KeyMember,
}

#[derive(Deserialize)]
struct WireKey {
    index: u8,
    key: String,
}

#[derive(Deserialize)]
struct KeyMember {
    claimed_device_id: String,
    id: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReceivedKey {
    pub device_id: String,
    pub member_id: String,
    pub index: u8,
    pub key: Vec<u8>,
}

impl KeyEvent {
    pub fn into_key(self, sender: &str, room_id: &str) -> Option<ReceivedKey> {
        let content = self.content;
        if ![KEY_EVENT_TYPE, STICKY_KEY_EVENT_TYPE].contains(&self.event_type.as_str())
            || content.room_id != room_id
        {
            return None;
        }
        let wire = content.media_key.or(content.keys)?;
        let key = STANDARD_PAD_INDIFFERENT
            .decode(wire.key)
            .ok()
            .filter(|key| !key.is_empty())?;
        let member_id = content
            .member_id
            .or(content.member.id)
            .unwrap_or_else(|| member_id(sender, &content.member.claimed_device_id));
        Some(ReceivedKey {
            device_id: content.member.claimed_device_id,
            member_id,
            index: wire.index,
            key,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, since: u64) -> Membership {
        Membership {
            user_id: "@bob:localhost".into(),
            device_id: name.into(),
            member_id: member_id("@bob:localhost", name),
            since,
            sticky: false,
        }
    }

    #[test]
    fn joiners_get_the_current_key_and_leavers_rotate_it() {
        let now = Instant::now();
        let mut outbound = OutboundKey::new(0, now).unwrap();
        let first = outbound.key;
        let (a, b) = (device("A", 1), device("B", 2));
        let rollout = outbound.plan(std::slice::from_ref(&a), now).unwrap();
        assert_eq!(
            rollout,
            Rollout {
                targets: vec![a.clone()],
                rotated: false
            }
        );
        outbound.shared(rollout.targets);
        let rollout = outbound.plan(&[a.clone(), b.clone()], now).unwrap();
        assert_eq!(rollout.targets, vec![b.clone()]);
        assert!(!rollout.rotated);
        assert_eq!((outbound.index, outbound.key), (0, first));
        outbound.shared(rollout.targets);
        let rollout = outbound.plan(std::slice::from_ref(&b), now).unwrap();
        assert!(rollout.rotated);
        assert_eq!(rollout.targets, vec![b.clone()]);
        assert_eq!(outbound.index, 1);
        assert_ne!(outbound.key, first);
        outbound.shared(rollout.targets);
        let rejoined = device("B", 3);
        let rollout = outbound.plan(std::slice::from_ref(&rejoined), now).unwrap();
        assert!(rollout.rotated);
        assert_eq!(outbound.index, 2);
        assert_eq!(rollout.targets, vec![rejoined]);
    }

    #[test]
    fn a_join_rotates_a_key_older_than_the_grace_period() {
        let now = Instant::now();
        let mut outbound = OutboundKey::new(0, now).unwrap();
        let a = device("A", 1);
        outbound.shared([a.clone()]);
        let others = [a, device("B", 2)];
        let later = now + ROTATION_GRACE;
        let rollout = outbound.plan(&others, later).unwrap();
        assert!(rollout.rotated);
        assert_eq!(rollout.targets, others);
        outbound.shared(rollout.targets);
        assert!(
            !outbound
                .plan(&others, later + ROTATION_GRACE)
                .unwrap()
                .rotated
        );
    }

    #[test]
    fn key_index_wraps_inside_the_key_ring() {
        assert_eq!(next_index(0), 1);
        assert_eq!(next_index(KEY_RING_SIZE - 1), 0);
    }

    #[test]
    fn sent_keys_parse_back_like_element_call_reads_them() {
        let outbound = OutboundKey::new(7, Instant::now()).unwrap();
        let own = device("A", 1);
        let content = outbound.content("!room:localhost", &own);
        assert_eq!(content["media_key"], content["keys"]);
        assert_eq!(content["member"]["claimed_device_id"], "A");
        assert_eq!(content["member_id"], "@bob:localhost:A");
        let event: KeyEvent = serde_json::from_value(json!({
            "type": KEY_EVENT_TYPE,
            "sender": "@bob:localhost",
            "content": content,
        }))
        .unwrap();
        let received = event.into_key("@bob:localhost", "!room:localhost").unwrap();
        assert_eq!(
            received,
            ReceivedKey {
                device_id: "A".into(),
                member_id: "@bob:localhost:A".into(),
                index: 7,
                key: outbound.key.to_vec(),
            }
        );
    }

    #[test]
    fn old_key_events_and_other_rooms_are_handled() {
        let legacy = json!({
            "type": KEY_EVENT_TYPE,
            "content": {
                "room_id": "!room:localhost",
                "keys": { "index": 3, "key": "AAEC" },
                "member": { "claimed_device_id": "DEV" },
            },
        });
        let event: KeyEvent = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(
            event.into_key("@carol:localhost", "!room:localhost"),
            Some(ReceivedKey {
                device_id: "DEV".into(),
                member_id: "@carol:localhost:DEV".into(),
                index: 3,
                key: vec![0, 1, 2],
            })
        );
        let event: KeyEvent = serde_json::from_value(legacy).unwrap();
        assert_eq!(event.into_key("@carol:localhost", "!other:localhost"), None);
        let empty: KeyEvent = serde_json::from_value(json!({
            "type": KEY_EVENT_TYPE,
            "content": {
                "room_id": "!room:localhost",
                "media_key": { "index": 0, "key": "" },
                "member": { "claimed_device_id": "DEV" },
            },
        }))
        .unwrap();
        assert_eq!(empty.into_key("@carol:localhost", "!room:localhost"), None);
    }
}
