use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{Client, event_handler::EventHandlerDropGuard};
use rustc_hash::FxHashMap;
use serde_json::{Map, Value};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{Event, account_data};

const EVENT_TYPE: &str = "dev.kova.nicknames";
const REMEMBERED_WRITES: usize = 8;
const MAX_CHARACTERS: usize = 64;

pub type NicknameMap = FxHashMap<Arc<str>, Arc<str>>;

enum Message {
    Set {
        user_id: Arc<str>,
        nickname: Option<String>,
    },
    Remote(Value),
}

pub(crate) struct Nicknames {
    inbox: UnboundedSender<Message>,
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Nicknames {
    pub fn start(client: &Client, events: UnboundedSender<Event>) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let handler = {
            let inbox = inbox.clone();
            account_data::watch(client, EVENT_TYPE, move |content| {
                let _ = inbox.send(Message::Remote(content));
            })
        };
        let _ = events.send(Event::Nicknames(Arc::default()));
        Self {
            task: kova_platform::task::spawn(run(client.clone(), receiver, events)),
            _handler: handler,
            inbox,
        }
    }

    pub fn set(&self, user_id: Arc<str>, nickname: Option<String>) {
        let _ = self.inbox.send(Message::Set { user_id, nickname });
    }
}

impl Drop for Nicknames {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Default)]
struct State {
    nicknames: NicknameMap,
    written: Vec<Value>,
}

impl State {
    fn set(&mut self, user_id: Arc<str>, nickname: Option<&str>) -> Option<Value> {
        let cleaned = nickname.map(clean).filter(|nickname| !nickname.is_empty());
        let changed = match cleaned {
            Some(nickname) => {
                if self.nicknames.get(&user_id).map(|old| &**old) == Some(nickname.as_str()) {
                    false
                } else {
                    self.nicknames.insert(user_id, nickname.into());
                    true
                }
            }
            None => self.nicknames.remove(&user_id).is_some(),
        };
        if !changed {
            return None;
        }
        let value = to_value(&self.nicknames);
        if self.written.len() == REMEMBERED_WRITES {
            self.written.remove(0);
        }
        self.written.push(value.clone());
        Some(value)
    }

    fn remote(&mut self, content: Value) -> bool {
        if self.written.contains(&content) {
            return false;
        }
        let remote = parse(content);
        if remote == self.nicknames {
            return false;
        }
        self.nicknames = remote;
        true
    }
}

async fn run(
    client: Client,
    mut inbox: UnboundedReceiver<Message>,
    events: UnboundedSender<Event>,
) {
    let mut state = State {
        nicknames: account_data::read(&client, EVENT_TYPE)
            .await
            .map(parse)
            .unwrap_or_default(),
        written: Vec::new(),
    };
    if !state.nicknames.is_empty() {
        send(&events, &state.nicknames);
    }
    while let Some(message) = inbox.recv().await {
        match message {
            Message::Set { user_id, nickname } => {
                let Some(value) = state.set(user_id, nickname.as_deref()) else {
                    continue;
                };
                send(&events, &state.nicknames);
                if let Err(error) =
                    account_data::write(&client, EVENT_TYPE, &value, "save the nickname").await
                {
                    let _ = events.send(Event::Failed(error));
                }
            }
            Message::Remote(content) => {
                if state.remote(content) {
                    send(&events, &state.nicknames);
                }
            }
        }
    }
}

fn send(events: &UnboundedSender<Event>, nicknames: &NicknameMap) {
    let _ = events.send(Event::Nicknames(Arc::new(nicknames.clone())));
}

fn clean(nickname: &str) -> String {
    nickname
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_CHARACTERS)
        .collect()
}

fn parse(content: Value) -> NicknameMap {
    let Value::Object(entries) = content else {
        return NicknameMap::default();
    };
    entries
        .into_iter()
        .filter(|(user_id, _)| user_id.starts_with('@'))
        .filter_map(|(user_id, nickname)| {
            let nickname = clean(nickname.as_str()?);
            (!nickname.is_empty()).then(|| (Arc::from(user_id), Arc::from(nickname)))
        })
        .collect()
}

fn to_value(nicknames: &NicknameMap) -> Value {
    Value::Object(
        nicknames
            .iter()
            .map(|(user_id, nickname)| (user_id.to_string(), Value::from(&**nickname)))
            .collect::<Map<String, Value>>(),
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn setting_and_clearing_nicknames_writes_only_changes() {
        let mut state = State::default();
        let written = state.set("@bob:localhost".into(), Some("  Bobby   B "));
        assert_eq!(written, Some(json!({ "@bob:localhost": "Bobby B" })));
        assert_eq!(state.set("@bob:localhost".into(), Some("Bobby B")), None);
        assert_eq!(state.set("@carol:localhost".into(), None), None);
        assert_eq!(
            state.set("@bob:localhost".into(), Some("   ")),
            Some(json!({}))
        );
        assert!(state.nicknames.is_empty());
        let long = "x".repeat(MAX_CHARACTERS * 2);
        state.set("@bob:localhost".into(), Some(&long));
        assert_eq!(
            state.nicknames["@bob:localhost"].chars().count(),
            MAX_CHARACTERS
        );
    }

    #[test]
    fn remote_updates_replace_the_map_and_skip_own_echoes() {
        let mut state = State::default();
        let first = state.set("@bob:localhost".into(), Some("Bob")).unwrap();
        state.set("@bob:localhost".into(), Some("Robert"));
        assert!(!state.remote(first));
        assert_eq!(&*state.nicknames["@bob:localhost"], "Robert");
        let remote = json!({
            "@alice:localhost": "Al",
            "@bob:localhost": 5,
            "not a user": "x",
            "@empty:localhost": "  "
        });
        assert!(state.remote(remote.clone()));
        assert_eq!(state.nicknames.len(), 1);
        assert_eq!(&*state.nicknames["@alice:localhost"], "Al");
        assert!(!state.remote(remote));
        assert!(state.remote(json!(["junk"])));
        assert!(state.nicknames.is_empty());
    }
}
