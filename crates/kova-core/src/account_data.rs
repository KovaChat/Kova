use std::collections::BTreeMap;

use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    ruma::{
        events::{AnyGlobalAccountDataEvent, GlobalAccountDataEventType},
        serde::Raw,
    },
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Error, emoji::object_entry};

pub(crate) async fn read(client: &Client, kind: &str) -> Option<Value> {
    let account = client.account();
    let kind = GlobalAccountDataEventType::from(kind);
    let raw = match account.account_data_raw(kind.clone()).await.ok().flatten() {
        Some(raw) => raw,
        None => account.fetch_account_data(kind).await.ok().flatten()?,
    };
    raw.deserialize_as_unchecked().ok()
}

pub(crate) async fn write(
    client: &Client,
    kind: &str,
    content: &Value,
    action: &'static str,
) -> Result<(), Error> {
    let raw = Raw::new(content).map_err(|error| Error::matrix(action)(&error))?;
    client
        .account()
        .set_account_data_raw(kind.into(), raw.cast_unchecked())
        .await
        .map(drop)
        .map_err(|error| Error::matrix(action)(&error))
}

pub(crate) fn watch(
    client: &Client,
    kind: &'static str,
    changed: impl Fn(Value)
    + Clone
    + matrix_sdk::SendOutsideWasm
    + matrix_sdk::SyncOutsideWasm
    + 'static,
) -> EventHandlerDropGuard {
    let handler = client.add_event_handler(move |event: Raw<AnyGlobalAccountDataEvent>| {
        if event.get_field::<String>("type").ok().flatten().as_deref() == Some(kind)
            && let Ok(Some(content)) = event.get_field::<Value>("content")
        {
            changed(content);
        }
        async {}
    });
    client.event_handler_drop_guard(handler)
}

pub(crate) async fn fetch(
    client: &Client,
    kind: &str,
    action: &'static str,
) -> Result<Value, Error> {
    let raw = client
        .account()
        .fetch_account_data(kind.into())
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(raw
        .and_then(|raw| raw.deserialize_as_unchecked::<Value>().ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({})))
}

pub(crate) async fn enabled_packs(
    client: &Client,
    kinds: &[&str],
) -> BTreeMap<String, Vec<String>> {
    #[derive(Deserialize)]
    struct Enabled {
        #[serde(default)]
        rooms: BTreeMap<String, BTreeMap<String, Value>>,
    }
    let mut rooms: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for kind in kinds {
        let enabled = read(client, kind)
            .await
            .and_then(|content| serde_json::from_value::<Enabled>(content).ok());
        for (room_id, keys) in enabled.into_iter().flat_map(|enabled| enabled.rooms) {
            let entry = rooms.entry(room_id).or_default();
            for key in keys.into_keys() {
                if !entry.contains(&key) {
                    entry.push(key);
                }
            }
        }
    }
    rooms
}

pub(crate) async fn enable_pack(
    client: &Client,
    kinds: &[&str],
    room_id: &str,
    state_key: &str,
    on: bool,
    action: &'static str,
) -> Result<(), Error> {
    for kind in kinds {
        let mut content = fetch(client, kind, action).await?;
        let rooms = object_entry(&mut content, "rooms");
        let keys = object_entry(rooms, room_id);
        let keys = keys.as_object_mut().expect("entry is an object");
        if on {
            keys.insert(state_key.to_string(), json!({}));
        } else {
            keys.remove(state_key);
        }
        if keys.is_empty() {
            rooms
                .as_object_mut()
                .expect("entry is an object")
                .remove(room_id);
        }
        write(client, kind, &content, action).await?;
    }
    Ok(())
}
