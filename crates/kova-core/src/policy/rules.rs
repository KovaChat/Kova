use std::sync::Arc;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyKind {
    User,
    Room,
    Homeserver,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRule {
    pub list_id: Arc<str>,
    pub key: Arc<str>,
    pub kind: PolicyKind,
    pub entity: Arc<str>,
    pub reason: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyList {
    pub room_id: Arc<str>,
    pub name: Arc<str>,
    pub can_edit: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policies {
    pub lists: Vec<PolicyList>,
    pub rules: Vec<PolicyRule>,
}

impl Policies {
    pub(crate) fn keep_list(&mut self, list_id: &str, known: &Self) {
        self.lists.extend(
            known
                .lists
                .iter()
                .filter(|list| &*list.room_id == list_id)
                .cloned(),
        );
        self.keep_rules_of(list_id, known);
    }

    pub(crate) fn keep_rules_of(&mut self, list_id: &str, known: &Self) {
        self.rules.extend(
            known
                .rules
                .iter()
                .filter(|rule| &*rule.list_id == list_id)
                .cloned(),
        );
    }

    pub fn blocked_user(&self, user_id: &str) -> Option<&PolicyRule> {
        self.find(PolicyKind::User, user_id)
            .or_else(|| self.blocked_server_of(user_id))
    }

    pub fn blocked_room(&self, room_id: &str) -> Option<&PolicyRule> {
        self.find(PolicyKind::Room, room_id)
            .or_else(|| self.blocked_server_of(room_id))
    }

    pub fn describe(&self, rule: &PolicyRule) -> String {
        let list = self
            .lists
            .iter()
            .find(|list| list.room_id == rule.list_id)
            .map_or(&*rule.list_id, |list| &*list.name);
        match rule.reason.as_deref().filter(|reason| !reason.is_empty()) {
            Some(reason) => format!("Hidden by the block list {list}: {reason}"),
            None => format!("Hidden by the block list {list}"),
        }
    }

    fn blocked_server_of(&self, id: &str) -> Option<&PolicyRule> {
        self.find(PolicyKind::Homeserver, id.split_once(':')?.1)
    }

    fn find(&self, kind: PolicyKind, entity: &str) -> Option<&PolicyRule> {
        self.rules
            .iter()
            .find(|rule| rule.kind == kind && glob_matches(&rule.entity, entity))
    }
}

fn glob_matches(pattern: &str, text: &str) -> bool {
    let (pattern, text) = (pattern.as_bytes(), text.as_bytes());
    let (mut at, mut index) = (0, 0);
    let mut retry: Option<(usize, usize)> = None;
    while index < text.len() {
        match pattern.get(at) {
            Some(b'*') => {
                retry = Some((at + 1, index));
                at += 1;
            }
            Some(byte) if *byte == b'?' || *byte == text[index] => {
                at += 1;
                index += 1;
            }
            _ => {
                let Some((star, matched)) = retry else {
                    return false;
                };
                retry = Some((star, matched + 1));
                at = star;
                index = matched + 1;
            }
        }
    }
    pattern[at..].iter().all(|byte| *byte == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(kind: PolicyKind, entity: &str) -> PolicyRule {
        PolicyRule {
            list_id: "!list:x.org".into(),
            key: "rule".into(),
            kind,
            entity: entity.into(),
            reason: None,
        }
    }

    #[test]
    fn globs_match_like_a_shell() {
        assert!(glob_matches("*", ""));
        assert!(glob_matches("@spam*:x.org", "@spammer7:x.org"));
        assert!(glob_matches("*.evil.org", "a.b.evil.org"));
        assert!(glob_matches("@b?b:*", "@bob:x.org"));
        assert!(!glob_matches("@spam*:x.org", "@spammer:y.org"));
        assert!(!glob_matches("", "a"));
    }

    #[test]
    fn people_are_blocked_by_name_or_by_their_homeserver() {
        let policies = Policies {
            lists: Vec::new(),
            rules: vec![
                rule(PolicyKind::User, "@troll:x.org"),
                rule(PolicyKind::Homeserver, "*.evil.org"),
            ],
        };
        assert!(policies.blocked_user("@troll:x.org").is_some());
        assert!(policies.blocked_user("@bob:chat.evil.org").is_some());
        assert!(policies.blocked_room("!r:chat.evil.org").is_some());
        assert!(policies.blocked_user("@bob:x.org").is_none());
    }

    #[test]
    fn rules_survive_when_a_list_cannot_be_loaded() {
        let other = PolicyRule {
            list_id: "!other:x.org".into(),
            ..rule(PolicyKind::User, "@b:x.org")
        };
        let known = Policies {
            lists: Vec::new(),
            rules: vec![rule(PolicyKind::User, "@a:x.org"), other],
        };
        let mut loaded = Policies::default();
        loaded.keep_rules_of("!list:x.org", &known);
        assert!(loaded.blocked_user("@a:x.org").is_some());
        assert!(loaded.blocked_user("@b:x.org").is_none());
    }

    #[test]
    fn a_hidden_person_names_the_list_and_the_reason() {
        let rule = PolicyRule {
            list_id: "!list:x.org".into(),
            key: "rule".into(),
            kind: PolicyKind::User,
            entity: "@troll:x.org".into(),
            reason: Some("spam".into()),
        };
        let mut policies = Policies {
            lists: vec![PolicyList {
                room_id: "!list:x.org".into(),
                name: "Trolls".into(),
                can_edit: false,
            }],
            rules: vec![rule.clone()],
        };
        assert_eq!(
            policies.describe(&rule),
            "Hidden by the block list Trolls: spam"
        );
        policies.lists.clear();
        let silent = PolicyRule {
            reason: None,
            ..rule
        };
        assert_eq!(
            policies.describe(&silent),
            "Hidden by the block list !list:x.org"
        );
    }
}
