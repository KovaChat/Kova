use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::transport::{LIVEKIT_TYPE, Transport};

pub(crate) const MEMBER_EVENT_TYPE: &str = "org.matrix.msc3401.call.member";
pub(crate) const SLOT_ID: &str = "m.call#ROOM";
const APPLICATION: &str = "m.call";
pub(crate) const STICKY_MEMBER_EVENT_TYPE: &str = "m.rtc.member";
pub(crate) const STATE_EXPIRES_MS: u64 = 14_400_000;

#[derive(Deserialize)]
pub(crate) struct MemberEvent {
    sender: String,
    #[serde(default)]
    origin_server_ts: u64,
    content: MemberContent,
}

#[derive(Deserialize)]
struct MemberContent {
    created_ts: Option<u64>,
    expires: Option<u64>,
    application: Option<String>,
    device_id: Option<String>,
    #[serde(rename = "membershipID")]
    membership_id: Option<String>,
    #[serde(default)]
    foci_preferred: Value,
}

#[derive(Deserialize)]
pub(crate) struct StickyMemberEvent {
    sender: String,
    #[serde(default)]
    origin_server_ts: u64,
    content: StickyContent,
}

#[derive(Deserialize)]
struct StickyContent {
    slot_id: String,
    member: StickyMember,
    #[serde(default)]
    transports: Value,
}

#[derive(Deserialize)]
struct StickyMember {
    id: String,
    user_id: Option<String>,
    device_id: Option<String>,
    membership: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Membership {
    pub user_id: String,
    pub device_id: String,
    pub member_id: String,
    pub since: u64,
    pub sticky: bool,
}

// A membership as it was announced, with what may change while somebody stays in the call.
pub(crate) struct Announced {
    pub membership: Membership,
    pub transport: Option<Transport>,
    pub expires_ms: Option<u64>,
}

impl Membership {
    pub fn identity(&self) -> String {
        livekit_identity(&self.user_id, &self.member_id)
    }

    // Older call servers name people like this instead.
    pub fn clear_identity(&self) -> String {
        member_id(&self.user_id, &self.device_id)
    }
}

pub(crate) fn member_id(user_id: &str, device_id: &str) -> String {
    format!("{user_id}:{device_id}")
}

pub(crate) fn state_key(user_id: &str, device_id: &str) -> String {
    format!("_{user_id}_{device_id}_{APPLICATION}")
}

pub(crate) fn join_content(
    device_id: &str,
    member_id: &str,
    transport: &Transport,
    user_id: &str,
    created_ms: u64,
    expires_ms: u64,
) -> Value {
    json!({
        "application": APPLICATION,
        "call_id": "",
        "scope": "m.room",
        "device_id": device_id,
        "membershipID": member_id,
        "created_ts": created_ms,
        "expires": expires_ms,
        "m.call.intent": "audio",
        "focus_active": { "type": "livekit", "focus_selection": "multi_sfu" },
        "foci_preferred": [transport.old_content(user_id)],
    })
}

pub(crate) fn leave_content() -> Value {
    json!({})
}

pub(crate) fn sticky_join_content(
    user_id: &str,
    device_id: &str,
    member_id: &str,
    transport: &Transport,
) -> Value {
    json!({
        "slot_id": SLOT_ID,
        "application": { "type": APPLICATION, "m.call.id": "", "intent": "audio" },
        "member": {
            "user_id": user_id,
            "device_id": device_id,
            "id": member_id,
            "membership": "join",
        },
        "transports": {
            "published": [transport.new_content(user_id)],
            "can_subscribe": [LIVEKIT_TYPE],
        },
        "msc4354_sticky_key": member_id,
    })
}

pub(crate) fn sticky_leave_content(member_id: &str) -> Value {
    json!({
        "slot_id": SLOT_ID,
        "member": { "id": member_id, "membership": "leave" },
        "msc4354_sticky_key": member_id,
    })
}

pub(crate) fn livekit_identity(user_id: &str, member_id: &str) -> String {
    hash_strings(&[user_id, member_id])
}

impl MemberEvent {
    pub fn into_announced(self, now_ms: u64) -> Option<Announced> {
        let content = self.content;
        let since = content.created_ts.unwrap_or(self.origin_server_ts);
        let expires_ms = since.saturating_add(content.expires.unwrap_or(STATE_EXPIRES_MS));
        if content.application.as_deref() != Some(APPLICATION) || expires_ms <= now_ms {
            return None;
        }
        let device_id = content.device_id?;
        let member_id = content
            .membership_id
            .unwrap_or_else(|| member_id(&self.sender, &device_id));
        Some(Announced {
            transport: Transport::published(&content.foci_preferred, &self.sender),
            expires_ms: Some(expires_ms),
            membership: Membership {
                user_id: self.sender,
                device_id,
                member_id,
                since,
                sticky: false,
            },
        })
    }
}

impl StickyMemberEvent {
    pub fn into_announced(self) -> Option<Announced> {
        let StickyContent {
            slot_id,
            member,
            transports,
        } = self.content;
        if slot_id != SLOT_ID
            || member.membership != "join"
            || member.user_id.as_ref() != Some(&self.sender)
        {
            return None;
        }
        Some(Announced {
            transport: Transport::published(&transports["published"], &self.sender),
            expires_ms: None,
            membership: Membership {
                user_id: self.sender,
                device_id: member.device_id?,
                member_id: member.id,
                since: self.origin_server_ts,
                sticky: true,
            },
        })
    }
}

fn hash_strings(parts: &[&str]) -> String {
    let json = serde_json::to_vec(parts).expect("string slices serialize");
    STANDARD_NO_PAD.encode(Sha256::digest(json))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transport(url: &str) -> Transport {
        let list = json!([{ "type": "livekit", "url": url }]);
        Transport::published(&list, "@bob:localhost").unwrap()
    }

    fn joined(event: MemberEvent, now_ms: u64) -> Option<Membership> {
        Some(event.into_announced(now_ms)?.membership)
    }

    #[test]
    fn hash_matches_the_room_name_test_vector_of_msc4195() {
        assert_eq!(
            hash_strings(&["!roomid:example.com", "slot1234"]),
            "O8437W3+jmzMVjoIP3tNwbm+XxHQk2iKpOA7aqw3qSc"
        );
    }

    #[test]
    fn identity_matches_the_msc4195_test_vector() {
        assert_eq!(
            livekit_identity("@alice:example.com", "memberABC"),
            "M3VnsLXrkbxIDINXO64u8PZzFyD9ZYFiQULR2dshWYs"
        );
    }

    #[test]
    fn state_key_follows_element_call() {
        assert_eq!(
            state_key("@bob:localhost", "ABCDEF"),
            "_@bob:localhost_ABCDEF_m.call"
        );
    }

    #[test]
    fn join_content_is_an_element_call_session_membership() {
        let content = join_content(
            "ABCDEF",
            "@bob:localhost:ABCDEF",
            &transport("ws://localhost:7880"),
            "@bob:localhost",
            5,
            STATE_EXPIRES_MS,
        );
        assert_eq!(content["application"], "m.call");
        assert_eq!(content["call_id"], "");
        assert_eq!(content["membershipID"], "@bob:localhost:ABCDEF");
        assert_eq!(content["focus_active"]["focus_selection"], "multi_sfu");
        assert_eq!(content["foci_preferred"][0]["type"], "livekit");
        assert_eq!(content["foci_preferred"][0]["url"], "ws://localhost:7880");
    }

    #[test]
    fn membership_falls_back_to_user_and_device() {
        let event: MemberEvent = serde_json::from_value(json!({
            "sender": "@bob:localhost",
            "origin_server_ts": 5,
            "content": { "application": "m.call", "device_id": "DEV" },
        }))
        .unwrap();
        let membership = joined(event, 6).unwrap();
        assert_eq!(membership.since, 5);
        assert_eq!(
            membership.identity(),
            livekit_identity("@bob:localhost", "@bob:localhost:DEV")
        );
        let left: MemberEvent = serde_json::from_value(json!({
            "sender": "@bob:localhost",
            "content": {},
        }))
        .unwrap();
        assert_eq!(joined(left, 6), None);
    }

    #[test]
    fn expired_memberships_are_gone_and_refreshed_ones_keep_their_start() {
        let event = |expires: u64| -> MemberEvent {
            serde_json::from_value(json!({
                "sender": "@bob:localhost",
                "origin_server_ts": 900,
                "content": {
                    "application": "m.call",
                    "device_id": "DEV",
                    "created_ts": 100,
                    "expires": expires,
                },
            }))
            .unwrap()
        };
        assert_eq!(joined(event(800), 900), None);
        assert_eq!(joined(event(801), 900).unwrap().since, 100);
    }

    #[test]
    fn sticky_memberships_round_trip_and_name_only_their_sender() {
        let own = transport("ws://localhost");
        let content = sticky_join_content("@bob:localhost", "DEV", "member", &own);
        let event = |sender: &str, content: &Value| -> StickyMemberEvent {
            serde_json::from_value(json!({
                "sender": sender,
                "origin_server_ts": 7,
                "content": content,
            }))
            .unwrap()
        };
        let announced = event("@bob:localhost", &content).into_announced().unwrap();
        assert_eq!(announced.transport, Some(own));
        let membership = announced.membership;
        assert_eq!(membership.device_id, "DEV");
        assert_eq!(
            membership.identity(),
            livekit_identity("@bob:localhost", "member")
        );
        assert!(membership.sticky);
        assert!(event("@eve:localhost", &content).into_announced().is_none());
        let left = sticky_leave_content("member");
        assert!(event("@bob:localhost", &left).into_announced().is_none());
    }
}
