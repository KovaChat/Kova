use std::sync::Arc;

use serde::Deserialize;

use crate::rich_text::without_small_marks;

use super::{SearchHitKind, SearchRequest};

const REPLACE: &str = "m.replace";
const LINK_PREFIXES: [&str; 2] = ["http://", "https://"];

#[derive(Deserialize)]
pub(super) struct RawMessage {
    pub event_id: String,
    pub sender: String,
    pub origin_server_ts: u64,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default)]
    pub content: Content,
}

#[derive(Default, Deserialize)]
pub(super) struct Content {
    #[serde(default)]
    msgtype: String,
    #[serde(default)]
    body: String,
    #[serde(rename = "m.relates_to")]
    relates_to: Option<Relation>,
    #[serde(rename = "m.new_content")]
    new_content: Option<Body>,
}

#[derive(Deserialize)]
pub(super) struct Body {
    #[serde(default)]
    msgtype: String,
    #[serde(default)]
    body: String,
}

#[derive(Deserialize)]
struct Relation {
    rel_type: Option<String>,
    event_id: Option<String>,
}

pub(super) struct Found {
    pub room_id: Arc<str>,
    pub event_id: Arc<str>,
    pub sender_id: Arc<str>,
    pub timestamp_ms: u64,
    pub text: Arc<str>,
    pub kind: SearchHitKind,
}

impl RawMessage {
    pub fn replaces(&self) -> Option<&str> {
        let relation = self.content.relates_to.as_ref()?;
        (relation.rel_type.as_deref() == Some(REPLACE))
            .then_some(relation.event_id.as_deref())
            .flatten()
    }

    pub fn replacement(&self) -> Option<&Body> {
        self.replaces()?;
        self.content.new_content.as_ref()
    }

    pub fn into_replacement(self) -> Option<Body> {
        self.content.new_content
    }

    pub fn found(
        &self,
        room_id: &Arc<str>,
        edited: Option<&Body>,
        request: &SearchRequest,
        check_terms: bool,
    ) -> Option<Found> {
        let (event_id, own) = match (self.replaces(), self.replacement()) {
            (Some(original), Some(replacement)) => {
                (original, (&replacement.msgtype, &replacement.body))
            }
            _ => (
                self.event_id.as_str(),
                (&self.content.msgtype, &self.content.body),
            ),
        };
        let (msgtype, body) = edited.map_or(own, |edit| (&edit.msgtype, &edit.body));
        let kind = kind(msgtype)?;
        accepts(
            request,
            kind,
            body,
            &self.sender,
            self.origin_server_ts,
            check_terms,
        )
        .then(|| Found {
            room_id: room_id.clone(),
            event_id: event_id.into(),
            sender_id: self.sender.as_str().into(),
            timestamp_ms: self.origin_server_ts,
            text: without_small_marks(body).into(),
            kind,
        })
    }
}

fn kind(msgtype: &str) -> Option<SearchHitKind> {
    match msgtype {
        "m.text" | "m.notice" | "m.emote" => Some(SearchHitKind::Text),
        "m.image" => Some(SearchHitKind::Image),
        "m.file" | "m.video" | "m.audio" => Some(SearchHitKind::File),
        _ => None,
    }
}

fn accepts(
    request: &SearchRequest,
    kind: SearchHitKind,
    body: &str,
    sender: &str,
    timestamp_ms: u64,
    check_terms: bool,
) -> bool {
    if !request.senders.is_empty() && !request.senders.iter().any(|id| &**id == sender) {
        return false;
    }
    if (request.has_image && kind != SearchHitKind::Image)
        || (request.has_file && kind != SearchHitKind::File)
        || request
            .before_ms
            .is_some_and(|before| timestamp_ms >= before)
        || request.after_ms.is_some_and(|after| timestamp_ms < after)
    {
        return false;
    }
    let lower = body.to_lowercase();
    if request.has_link && !LINK_PREFIXES.iter().any(|prefix| lower.contains(prefix)) {
        return false;
    }
    !check_terms
        || request
            .terms
            .iter()
            .all(|term| lower.contains(term.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(json: &str) -> RawMessage {
        serde_json::from_str(json).unwrap()
    }

    fn request(terms: &[&str]) -> SearchRequest {
        SearchRequest {
            terms: terms.iter().map(|term| term.to_string()).collect(),
            ..SearchRequest::default()
        }
    }

    #[test]
    fn filters_apply_to_type_sender_time_and_words() {
        let room: Arc<str> = "!room:localhost".into();
        let text = message(
            r#"{"event_id":"$a","sender":"@bob:localhost","origin_server_ts":100,
            "content":{"msgtype":"m.text","body":"Lunch at https://example.org"}}"#,
        );
        let image = message(
            r#"{"event_id":"$b","sender":"@alice:localhost","origin_server_ts":200,
            "content":{"msgtype":"m.image","body":"cat.png"}}"#,
        );
        assert!(
            text.found(&room, None, &request(&["lunch"]), true)
                .is_some()
        );
        assert!(
            text.found(&room, None, &request(&["dinner"]), true)
                .is_none()
        );
        assert!(
            text.found(&room, None, &request(&["dinner"]), false)
                .is_some()
        );
        let has_link = SearchRequest {
            has_link: true,
            ..request(&[])
        };
        assert!(text.found(&room, None, &has_link, true).is_some());
        assert!(image.found(&room, None, &has_link, true).is_none());
        let has_image = SearchRequest {
            has_image: true,
            senders: vec!["@alice:localhost".into()],
            before_ms: Some(201),
            after_ms: Some(150),
            ..request(&[])
        };
        assert!(image.found(&room, None, &has_image, true).is_some());
        assert!(text.found(&room, None, &has_image, true).is_none());
        let too_late = SearchRequest {
            before_ms: Some(200),
            ..has_image
        };
        assert!(image.found(&room, None, &too_late, true).is_none());
    }

    #[test]
    fn edits_point_at_the_original_with_the_new_text() {
        let room: Arc<str> = "!room:localhost".into();
        let edit = message(
            r#"{"event_id":"$edit","sender":"@bob:localhost","origin_server_ts":300,
            "content":{"msgtype":"m.text","body":"* fixed",
            "m.new_content":{"msgtype":"m.text","body":"fixed"},
            "m.relates_to":{"rel_type":"m.replace","event_id":"$original"}}}"#,
        );
        assert_eq!(edit.replaces(), Some("$original"));
        let found = edit.found(&room, None, &request(&["fixed"]), true).unwrap();
        assert_eq!(&*found.event_id, "$original");
        assert_eq!(&*found.text, "fixed");
        let original = message(
            r#"{"event_id":"$original","sender":"@bob:localhost","origin_server_ts":250,
            "content":{"msgtype":"m.text","body":"fxied"}}"#,
        );
        let edited = edit.replacement();
        assert!(
            original
                .found(&room, edited, &request(&["fixed"]), true)
                .is_some()
        );
        assert!(
            original
                .found(&room, edited, &request(&["fxied"]), true)
                .is_none()
        );
    }
}
