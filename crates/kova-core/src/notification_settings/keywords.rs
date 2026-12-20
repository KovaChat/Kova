use matrix_sdk::{
    Client,
    notification_settings::NotificationSettings,
    ruma::{
        api::client::push::set_pushrule_actions,
        push::{Action, HighlightTweakValue, PatternedPushRule, RuleKind, Tweak},
    },
};
use rustc_hash::FxHashSet;

// The SDK writes keyword rules without a highlight, so homeservers and other apps
// count the messages they match as plain ones.
pub(super) async fn mark(
    client: &Client,
    settings: &NotificationSettings,
    marked: &mut FxHashSet<String>,
) {
    let rules = settings.ruleset().await;
    let plain: Vec<&PatternedPushRule> =
        rules.content.iter().filter(|rule| is_plain(rule)).collect();
    marked.retain(|id| plain.iter().any(|rule| rule.rule_id == *id));
    for rule in plain {
        if !marked.insert(rule.rule_id.clone()) {
            continue;
        }
        let highlight = Action::SetTweak(Tweak::Highlight(HighlightTweakValue::Yes));
        let actions = rule.actions.iter().cloned().chain([highlight]).collect();
        let request = set_pushrule_actions::v3::Request::new(
            RuleKind::Content,
            rule.rule_id.clone(),
            actions,
        );
        let _ = client.send(request).await;
    }
}

fn is_plain(rule: &PatternedPushRule) -> bool {
    let highlights = |action: &Action| matches!(action, Action::SetTweak(Tweak::Highlight(_)));
    !rule.default
        && rule.enabled
        && rule.actions.iter().any(Action::should_notify)
        && !rule.actions.iter().any(highlights)
}
