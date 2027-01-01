mod rules;

use std::{sync::Arc, time::Duration};

use futures_util::{Stream, StreamExt};
use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room, RoomState,
    event_handler::EventHandlerDropGuard,
    ruma::{
        OwnedRoomId, RoomId,
        api::client::room::create_room::v3::{Request, RoomPreset},
        events::{AnySyncStateEvent, StateEventType, TimelineEventType},
        serde::Raw,
    },
};
use matrix_sdk_ui::sync_service::State;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::one_line::{line, room_name};
use crate::{Error, Event, account_data, room_state, working};

pub use rules::{Policies, PolicyKind, PolicyList, PolicyRule};

const LISTS_EVENT: &str = "dev.kova.policy_lists";
const ACTION: &str = "change the block lists";
const BAN: &str = "m.ban";
const LEGACY_BAN: &str = "org.matrix.mjolnir.ban";
const SETTLE_TIME: Duration = Duration::from_secs(2);
const REMEMBERED_KEY: &[u8] = b"dev.kova.policies";
const LIST_TYPES: [&str; 2] = ["m.room.name", "m.room.power_levels"];
const RULE_TYPES: [(&str, PolicyKind); 9] = [
    ("m.policy.rule.user", PolicyKind::User),
    ("m.policy.rule.room", PolicyKind::Room),
    ("m.policy.rule.server", PolicyKind::Homeserver),
    ("m.room.rule.user", PolicyKind::User),
    ("m.room.rule.room", PolicyKind::Room),
    ("m.room.rule.server", PolicyKind::Homeserver),
    ("org.matrix.mjolnir.rule.user", PolicyKind::User),
    ("org.matrix.mjolnir.rule.room", PolicyKind::Room),
    ("org.matrix.mjolnir.rule.server", PolicyKind::Homeserver),
];

#[derive(Debug)]
pub enum PolicyCommand {
    Create {
        name: String,
    },
    Subscribe(Arc<str>),
    Unsubscribe(Arc<str>),
    AddRule {
        list_id: Arc<str>,
        kind: PolicyKind,
        entity: String,
        reason: String,
    },
    RemoveRule(PolicyRule),
}

enum Message {
    Command(PolicyCommand),
    Changed(OwnedRoomId),
    Lists(Value),
}

pub(crate) struct PolicyLists {
    inbox: UnboundedSender<Message>,
    task: JoinHandle<()>,
    _handlers: [EventHandlerDropGuard; 2],
}

impl PolicyLists {
    pub fn start(
        client: &Client,
        states: impl Stream<Item = State> + matrix_sdk::SendOutsideWasm + Unpin + 'static,
        events: UnboundedSender<Event>,
    ) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let (changed, lists) = (inbox.clone(), inbox.clone());
        let rules = client.add_event_handler(move |event: Raw<AnySyncStateEvent>, room: Room| {
            let kind = event.get_field::<&str>("type").ok().flatten();
            if kind.is_some_and(|kind| {
                LIST_TYPES.contains(&kind) || RULE_TYPES.iter().any(|(known, _)| *known == kind)
            }) {
                let _ = changed.send(Message::Changed(room.room_id().to_owned()));
            }
            async {}
        });
        Self {
            _handlers: [
                client.event_handler_drop_guard(rules),
                account_data::watch(client, LISTS_EVENT, move |content| {
                    let _ = lists.send(Message::Lists(content));
                }),
            ],
            task: kova_platform::task::spawn(run(client.clone(), states, receiver, events)),
            inbox,
        }
    }

    pub fn handle(&self, command: PolicyCommand) {
        let _ = self.inbox.send(Message::Command(command));
    }
}

impl Drop for PolicyLists {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(
    client: Client,
    mut states: impl Stream<Item = State> + Unpin,
    mut inbox: UnboundedReceiver<Message>,
    events: UnboundedSender<Event>,
) {
    let mut sent = remembered(&client).await;
    let mut rooms = match account_data::read(&client, LISTS_EVENT).await {
        Some(content) => parse_lists(content),
        None => sent
            .lists
            .iter()
            .filter_map(|list| RoomId::parse(&*list.room_id).ok())
            .collect(),
    };
    if sent != Policies::default()
        && events
            .send(Event::Policies(Arc::new(sent.clone())))
            .is_err()
    {
        return;
    }
    let mut working = None;
    loop {
        let (policies, complete) = load(&client, &rooms, &sent).await;
        if policies != sent {
            sent = policies.clone();
            remember(&client, &sent).await;
            if events.send(Event::Policies(Arc::new(policies))).is_err() {
                return;
            }
        }
        drop(working.take());
        loop {
            let message = tokio::select! {
                message = inbox.recv() => message,
                Some(state) = states.next(), if !complete => {
                    if matches!(state, State::Running) {
                        break;
                    }
                    continue;
                }
            };
            let reload = match message {
                Some(Message::Lists(content)) => {
                    let lists = parse_lists(content);
                    let changed = lists != rooms;
                    rooms = lists;
                    changed
                }
                Some(Message::Changed(room_id)) => {
                    let watched = rooms.contains(&room_id);
                    if watched {
                        kova_platform::time::sleep(SETTLE_TIME).await;
                    }
                    watched
                }
                Some(Message::Command(command)) => {
                    working = working::start(&command, &events);
                    if let Err(error) = apply(&client, &mut rooms, command).await {
                        let _ = events.send(Event::Failed(error));
                    }
                    true
                }
                None => return,
            };
            if reload {
                break;
            }
        }
    }
}

async fn remembered(client: &Client) -> Policies {
    client
        .state_store()
        .get_custom_value(REMEMBERED_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

async fn remember(client: &Client, policies: &Policies) {
    if let Ok(bytes) = serde_json::to_vec(policies) {
        let _ = client
            .state_store()
            .set_custom_value(REMEMBERED_KEY, bytes)
            .await;
    }
}

fn parse_lists(content: Value) -> Vec<OwnedRoomId> {
    #[derive(Default, Deserialize)]
    struct Lists {
        #[serde(default)]
        rooms: Vec<OwnedRoomId>,
    }
    serde_json::from_value::<Lists>(content)
        .unwrap_or_default()
        .rooms
}

async fn apply(
    client: &Client,
    rooms: &mut Vec<OwnedRoomId>,
    command: PolicyCommand,
) -> Result<(), Error> {
    let failed = |error: matrix_sdk::Error| Error::matrix(ACTION)(&error);
    match command {
        PolicyCommand::Create { name } => {
            let mut request = Request::new();
            request.name = Some(name);
            request.preset = Some(RoomPreset::PrivateChat);
            request.creation_content = Some(
                Raw::new(&json!({ "type": "m.policy" }))
                    .expect("json values serialize")
                    .cast_unchecked(),
            );
            let room = client.create_room(request).await.map_err(failed)?;
            rooms.push(room.room_id().to_owned());
            save(client, rooms).await
        }
        PolicyCommand::Subscribe(room_id) => {
            let room_id = parse(&room_id)?;
            if !rooms.contains(&room_id) {
                rooms.push(room_id);
                save(client, rooms).await?;
            }
            Ok(())
        }
        PolicyCommand::Unsubscribe(room_id) => {
            let room_id = parse(&room_id)?;
            rooms.retain(|room| *room != room_id);
            save(client, rooms).await
        }
        PolicyCommand::AddRule {
            list_id,
            kind,
            entity,
            reason,
        } => {
            let entity = entity.trim();
            let content = json!({
                "entity": entity,
                "reason": reason.trim(),
                "recommendation": BAN,
            });
            list_room(client, &list_id)?
                .send_state_event_raw(stable_type(kind), &format!("rule:{entity}"), content)
                .await
                .map(drop)
                .map_err(failed)
        }
        PolicyCommand::RemoveRule(rule) => {
            let room = list_room(client, &rule.list_id)?;
            for (event_type, kind) in RULE_TYPES {
                if kind != rule.kind {
                    continue;
                }
                let present = has_rule(client, room.room_id(), event_type, &rule).await;
                if present {
                    room.send_state_event_raw(event_type, &rule.key, json!({}))
                        .await
                        .map_err(failed)?;
                }
            }
            Ok(())
        }
    }
}

async fn has_rule(client: &Client, room_id: &RoomId, event_type: &str, rule: &PolicyRule) -> bool {
    let events = room_state::events_of_types(client, room_id, &[event_type])
        .await
        .unwrap_or_default();
    events
        .iter()
        .filter_map(|event| parse_rule(&rule.list_id, event))
        .any(|known| known == *rule)
}

fn parse(room_id: &str) -> Result<OwnedRoomId, Error> {
    RoomId::parse(room_id).map_err(|error| Error::matrix(ACTION)(&error))
}

fn list_room(client: &Client, room_id: &str) -> Result<Room, Error> {
    client
        .get_room(&parse(room_id)?)
        .ok_or_else(|| Error::text(ACTION, format!("{room_id} is not a known room")))
}

fn stable_type(kind: PolicyKind) -> &'static str {
    RULE_TYPES
        .iter()
        .find(|(_, known)| *known == kind)
        .map(|(event_type, _)| *event_type)
        .expect("every kind has a type")
}

async fn save(client: &Client, rooms: &[OwnedRoomId]) -> Result<(), Error> {
    account_data::write(client, LISTS_EVENT, &json!({ "rooms": rooms }), ACTION).await
}

async fn load(client: &Client, rooms: &[OwnedRoomId], known: &Policies) -> (Policies, bool) {
    let mut policies = Policies::default();
    let mut complete = true;
    let types = RULE_TYPES.map(|(event_type, _)| event_type);
    for room_id in rooms {
        let list_id: Arc<str> = room_id.as_str().into();
        let Some(room) = client.get_room(room_id) else {
            complete = false;
            policies.keep_list(&list_id, known);
            continue;
        };
        if room.state() != RoomState::Joined {
            continue;
        }
        policies.lists.push(PolicyList {
            name: room_name(&room),
            can_edit: room.power_levels().await.is_ok_and(|levels| {
                levels.user_can_send_state(
                    room.own_user_id(),
                    StateEventType::from(stable_type(PolicyKind::User)),
                )
            }),
            room_id: list_id.clone(),
        });
        match room_state::events_of_types(client, room_id, &types).await {
            Ok(events) => policies.rules.extend(
                events
                    .iter()
                    .filter_map(|event| parse_rule(&list_id, event)),
            ),
            Err(_) => {
                complete = false;
                policies.keep_rules_of(&list_id, known);
            }
        }
    }
    policies
        .rules
        .sort_by(|a, b| (&a.entity, &a.key).cmp(&(&b.entity, &b.key)));
    (policies, complete)
}

fn parse_rule(list_id: &Arc<str>, event: &Raw<AnySyncStateEvent>) -> Option<PolicyRule> {
    #[derive(Deserialize)]
    struct Content {
        entity: String,
        recommendation: String,
        #[serde(default)]
        reason: String,
    }
    let event_type: TimelineEventType = event.get_field("type").ok()??;
    let (_, kind) = RULE_TYPES
        .iter()
        .find(|(known, _)| *known == event_type.to_string())?;
    let content: Content = event.get_field("content").ok()??;
    if content.recommendation != BAN && content.recommendation != LEGACY_BAN {
        return None;
    }
    Some(PolicyRule {
        list_id: list_id.clone(),
        key: event.get_field::<String>("state_key").ok()??.into(),
        kind: *kind,
        entity: content.entity.into(),
        reason: line(&content.reason),
    })
}
