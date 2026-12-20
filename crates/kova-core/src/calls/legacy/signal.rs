use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{relay::Note, run::random_id};

const VERSION: &str = "1";
const METADATA: &str = "sdp_stream_metadata";
const RELAY: &str = "dev.kova.relay";
const INSTEAD_OF: &str = "dev.kova.instead_of";
pub(super) const USER_MEDIA: &str = "m.usermedia";
pub(super) const SCREEN_SHARE: &str = "m.screenshare";
pub(super) const SCREEN_STREAM_ID: &str = "kova-screen";
pub(super) const STREAM_ID: &str = "kova";
pub(super) const EVENT_PREFIX: &str = "m.call.";
pub(super) const INVITE_LIFETIME_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct Description {
    #[serde(rename = "type")]
    pub kind: String,
    pub sdp: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Candidate {
    pub candidate: String,
    #[serde(default)]
    pub sdp_mid: String,
    #[serde(default, rename = "sdpMLineIndex")]
    pub sdp_m_line_index: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Body {
    Invite {
        offer: Description,
        lifetime_ms: u64,
        invitee: Option<String>,
    },
    Candidates(Vec<Candidate>),
    Answer(Description),
    SelectAnswer(String),
    Negotiate(Description),
    Streams,
    Reject,
    Hangup(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Signal {
    pub sender: String,
    pub call_id: String,
    pub party_id: Option<String>,
    pub sent_ms: u64,
    pub(super) body: Body,
    pub(super) streams: Option<Streams>,
    pub(super) relay: Note,
    pub(super) instead_of: Option<String>,
}

pub(super) type Streams = BTreeMap<String, StreamInfo>;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct StreamInfo {
    pub purpose: String,
    #[serde(default)]
    pub audio_muted: bool,
    #[serde(default)]
    pub video_muted: bool,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    event_type: String,
    sender: String,
    #[serde(default)]
    origin_server_ts: u64,
    content: Content,
}

#[derive(Deserialize)]
struct Content {
    call_id: String,
    party_id: Option<String>,
    offer: Option<Description>,
    answer: Option<Description>,
    description: Option<Description>,
    lifetime: Option<u64>,
    invitee: Option<String>,
    candidates: Option<Vec<Candidate>>,
    selected_party_id: Option<String>,
    #[serde(alias = "org.matrix.msc3077.sdp_stream_metadata")]
    sdp_stream_metadata: Option<Streams>,
    #[serde(default, rename = "dev.kova.relay")]
    relay: Value,
    #[serde(rename = "dev.kova.instead_of")]
    instead_of: Option<String>,
    #[serde(default)]
    reason: Value,
}

impl Signal {
    // What Kova adds only counts when nobody on the way could have put it there.
    pub fn parse(event: &str, encrypted: bool) -> Option<Self> {
        let event: Event = serde_json::from_str(event).ok()?;
        let content = event.content;
        let body = match event.event_type.strip_prefix(EVENT_PREFIX)? {
            "invite" => Body::Invite {
                offer: content.offer?,
                lifetime_ms: content.lifetime.unwrap_or(INVITE_LIFETIME_MS),
                invitee: content.invitee,
            },
            "candidates" => Body::Candidates(content.candidates?),
            "answer" => Body::Answer(content.answer?),
            "select_answer" => Body::SelectAnswer(content.selected_party_id?),
            "negotiate" => Body::Negotiate(content.description?),
            "sdp_stream_metadata_changed" => Body::Streams,
            "reject" => Body::Reject,
            "hangup" => Body::Hangup(content.reason.as_str().map(str::to_owned)),
            _ => return None,
        };
        Some(Self {
            sender: event.sender,
            call_id: content.call_id,
            party_id: content.party_id,
            sent_ms: event.origin_server_ts,
            body,
            streams: content.sdp_stream_metadata,
            relay: if encrypted {
                serde_json::from_value(content.relay).unwrap_or_default()
            } else {
                Note::default()
            },
            instead_of: content.instead_of.filter(|_| encrypted),
        })
    }

    pub fn is_live(&self, now_ms: u64) -> bool {
        match self.body {
            Body::Invite { lifetime_ms, .. } => self.sent_ms.saturating_add(lifetime_ms) > now_ms,
            _ => true,
        }
    }

    pub fn has_video(&self) -> bool {
        matches!(&self.body, Body::Invite { offer, .. } if offer.sdp.contains("\nm=video"))
    }
}

#[derive(Clone, Debug)]
pub(super) struct Party {
    pub call_id: String,
    pub party_id: String,
}

impl Party {
    pub fn new(call_id: String) -> Self {
        Self {
            call_id,
            party_id: random_id(),
        }
    }

    pub fn invite(
        &self,
        offer: &Description,
        invitee: Option<&str>,
        streams: &Streams,
        relay: &Note,
        instead_of: Option<&str>,
    ) -> (&'static str, Value) {
        let mut content = json!({
            "offer": offer,
            "lifetime": INVITE_LIFETIME_MS,
            METADATA: streams,
        });
        add_note(&mut content, relay);
        if let Some(event_id) = instead_of {
            content[INSTEAD_OF] = event_id.into();
        }
        if let Some(invitee) = invitee {
            content["invitee"] = invitee.into();
        }
        self.event("m.call.invite", content)
    }

    pub fn answer(
        &self,
        answer: &Description,
        streams: &Streams,
        relay: &Note,
    ) -> (&'static str, Value) {
        let mut content = json!({ "answer": answer, METADATA: streams });
        add_note(&mut content, relay);
        self.event("m.call.answer", content)
    }

    pub fn candidates(&self, candidates: &[Candidate]) -> (&'static str, Value) {
        self.event("m.call.candidates", json!({ "candidates": candidates }))
    }

    pub fn select_answer(&self, party_id: &str, relay: &Note) -> (&'static str, Value) {
        let mut content = json!({ "selected_party_id": party_id });
        add_note(&mut content, relay);
        self.event("m.call.select_answer", content)
    }

    pub fn negotiate(&self, description: &Description, streams: &Streams) -> (&'static str, Value) {
        self.event(
            "m.call.negotiate",
            json!({
                "description": description,
                "lifetime": INVITE_LIFETIME_MS,
                METADATA: streams,
            }),
        )
    }

    pub fn changed(&self, streams: &Streams) -> (&'static str, Value) {
        self.event(
            "m.call.sdp_stream_metadata_changed",
            json!({ METADATA: streams }),
        )
    }

    pub fn reject(&self) -> (&'static str, Value) {
        self.event("m.call.reject", json!({}))
    }

    pub fn hangup(&self, reason: &str) -> (&'static str, Value) {
        self.event("m.call.hangup", json!({ "reason": reason }))
    }

    fn event(&self, event_type: &'static str, content: Value) -> (&'static str, Value) {
        let mut fields = match content {
            Value::Object(fields) => fields,
            _ => Map::new(),
        };
        fields.insert("call_id".into(), self.call_id.as_str().into());
        fields.insert("party_id".into(), self.party_id.as_str().into());
        fields.insert("version".into(), VERSION.into());
        (event_type, Value::Object(fields))
    }
}

fn add_note(content: &mut Value, relay: &Note) {
    if *relay != Note::default() {
        content[RELAY] = json!(relay);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party() -> Party {
        Party {
            call_id: "call".into(),
            party_id: "party".into(),
        }
    }

    const WANTED: Note = Note {
        wanted: true,
        login: None,
    };

    fn invite(offer: &Description) -> (&'static str, Value) {
        let invitee = Some("@eve:localhost");
        party().invite(offer, invitee, &Streams::new(), &WANTED, Some("$ring"))
    }

    fn received((event_type, content): (&str, Value)) -> Signal {
        let event = json!({
            "type": event_type,
            "sender": "@bob:localhost",
            "origin_server_ts": 1000,
            "content": content,
        });
        Signal::parse(&event.to_string(), true).unwrap()
    }

    #[test]
    fn sent_events_parse_back() {
        let description = Description {
            kind: "offer".into(),
            sdp: "v=0\r\nm=audio 9\r\nm=video 9\r\n".into(),
        };
        let invite = received(invite(&description));
        assert_eq!(invite.party_id.as_deref(), Some("party"));
        assert!(invite.has_video());
        assert!(invite.is_live(1000 + INVITE_LIFETIME_MS - 1));
        assert!(!invite.is_live(1000 + INVITE_LIFETIME_MS));
        let candidate = Candidate {
            candidate: "candidate:1".into(),
            sdp_mid: "0".into(),
            sdp_m_line_index: 1,
        };
        let (_, content) = party().candidates(std::slice::from_ref(&candidate));
        assert_eq!(content["candidates"][0]["sdpMLineIndex"], 1);
        assert_eq!(content["version"], "1");
        assert_eq!(
            received(party().candidates(std::slice::from_ref(&candidate))).body,
            Body::Candidates(vec![candidate])
        );
        assert_eq!(received(party().reject()).body, Body::Reject);
        let streams = Streams::from([(
            STREAM_ID.to_owned(),
            StreamInfo {
                purpose: USER_MEDIA.into(),
                audio_muted: true,
                video_muted: false,
            },
        )]);
        let changed = received(party().changed(&streams));
        assert_eq!(changed.body, Body::Streams);
        assert_eq!(changed.streams, Some(streams));
        assert_eq!(
            received(party().select_answer("other", &Note::default())).body,
            Body::SelectAnswer("other".into())
        );
    }

    #[test]
    fn what_kova_adds_is_ignored_without_encryption() {
        let description = Description {
            kind: "offer".into(),
            sdp: String::new(),
        };
        let (event_type, content) = invite(&description);
        let event = json!({ "type": event_type, "sender": "@bob:localhost", "content": content });
        let seen = |encrypted| Signal::parse(&event.to_string(), encrypted).unwrap();
        assert_eq!(
            (seen(true).relay, seen(true).instead_of),
            (WANTED, Some("$ring".into()))
        );
        assert_eq!(
            (seen(false).relay, seen(false).instead_of),
            (Note::default(), None)
        );
        let broken = event.to_string().replace("true", "[7]");
        assert_eq!(Signal::parse(&broken, true).unwrap().relay, Note::default());
    }

    #[test]
    fn version_zero_calls_have_no_party() {
        let event = json!({
            "type": "m.call.hangup",
            "sender": "@bob:localhost",
            "content": { "call_id": "old", "version": 0 },
        });
        let signal = Signal::parse(&event.to_string(), false).unwrap();
        assert_eq!((signal.party_id, signal.body), (None, Body::Hangup(None)));
        assert!(Signal::parse(&event.to_string().replace("hangup", "member"), false).is_none());
    }
}
