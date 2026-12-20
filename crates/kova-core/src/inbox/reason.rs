use std::sync::Arc;

use matrix_sdk::ruma::{
    OwnedEventId, UserId,
    events::{AnySyncTimelineEvent, Mentions},
    push::{FlattenedJson, PredefinedOverrideRuleId, PushConditionRoomCtx, Ruleset},
    serde::Raw,
};
use serde::Deserialize;

const REPLACEMENT: &str = "m.replace";
const BODY: &str = "content.body";
const LEGACY_ROOM_RULE: &str = ".m.rule.roomnotif";
const LEGACY_NAME_RULE: &str = ".m.rule.contains_display_name";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InboxReason {
    Mention,
    RoomMention,
    Keyword(Arc<str>),
    Reply,
    Direct,
    Message,
}

#[derive(Default, Deserialize)]
struct Content {
    #[serde(default, rename = "m.mentions")]
    mentions: Option<Mentions>,
    #[serde(default, rename = "m.relates_to")]
    relation: Option<Relation>,
}

#[derive(Deserialize)]
struct Relation {
    #[serde(default)]
    rel_type: Option<String>,
    #[serde(default)]
    is_falling_back: bool,
    #[serde(rename = "m.in_reply_to")]
    reply: Option<InReplyTo>,
}

#[derive(Deserialize)]
struct InReplyTo {
    event_id: OwnedEventId,
}

fn content(event: &Raw<AnySyncTimelineEvent>) -> Content {
    event
        .get_field("content")
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub(super) fn is_edit(event: &Raw<AnySyncTimelineEvent>) -> bool {
    let relation = content(event).relation;
    relation.is_some_and(|relation| relation.rel_type.as_deref() == Some(REPLACEMENT))
}

pub(super) fn replied(event: &Raw<AnySyncTimelineEvent>, own: &UserId) -> Option<OwnedEventId> {
    let content = content(event);
    content
        .mentions
        .filter(|mentions| mentions.user_ids.contains(own))?;
    let relation = content.relation.filter(|found| !found.is_falling_back)?;
    Some(relation.reply?.event_id)
}

pub(super) async fn mention(
    event: &Raw<AnySyncTimelineEvent>,
    rules: &Ruleset,
    context: &PushConditionRoomCtx,
) -> Option<InboxReason> {
    let own = &context.user_id;
    if content(event)
        .mentions
        .is_some_and(|mentions| mentions.user_ids.contains(own))
    {
        return Some(InboxReason::Mention);
    }
    let flat = FlattenedJson::from_raw(event);
    for rule in &rules.override_ {
        let reason = match rule.rule_id.as_str() {
            LEGACY_NAME_RULE => InboxReason::Mention,
            LEGACY_ROOM_RULE => InboxReason::RoomMention,
            id if id == PredefinedOverrideRuleId::IsRoomMention.as_str() => {
                InboxReason::RoomMention
            }
            _ => continue,
        };
        if rule.applies(&flat, context).await {
            return Some(reason);
        }
    }
    rules
        .content
        .iter()
        .find(|rule| rule.applies_to(BODY, &flat, context))
        .map(|rule| {
            if rule.default {
                InboxReason::Mention
            } else {
                InboxReason::Keyword(rule.pattern.as_str().into())
            }
        })
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::{
        UInt, owned_room_id, owned_user_id,
        push::{Action, NewPatternedPushRule, NewPushRule},
    };
    use serde_json::{Value, json};

    use super::*;

    async fn reason(content: Value) -> Option<InboxReason> {
        let own = owned_user_id!("@ale:x.org");
        let mut rules = Ruleset::server_default(&own);
        let keyword = NewPatternedPushRule::new(
            "alessio".to_owned(),
            "alessio".to_owned(),
            vec![Action::Notify],
        );
        rules
            .insert(NewPushRule::Content(keyword), None, None)
            .unwrap();
        let context = PushConditionRoomCtx::new(
            owned_room_id!("!a:x.org"),
            UInt::from(5u32),
            own,
            "Ale".to_owned(),
        );
        let event = json!({
            "type": "m.room.message",
            "sender": "@bob:x.org",
            "content": content,
        });
        mention(
            &Raw::from_json_string(event.to_string()).unwrap(),
            &rules,
            &context,
        )
        .await
    }

    #[tokio::test]
    async fn a_keyword_counts_as_a_mention_even_without_a_highlight() {
        let text = |body: &str| json!({"msgtype": "m.text", "body": body, "m.mentions": {}});
        assert_eq!(
            reason(text("I saw Alessio today")).await,
            Some(InboxReason::Keyword("alessio".into()))
        );
        assert_eq!(reason(text("the alessios are here")).await, None);
        assert_eq!(reason(text("Ale, look")).await, None);
        let mentioned = json!({
            "msgtype": "m.text",
            "body": "alessio?",
            "m.mentions": {"user_ids": ["@ale:x.org"]},
        });
        assert_eq!(reason(mentioned).await, Some(InboxReason::Mention));
    }
}
