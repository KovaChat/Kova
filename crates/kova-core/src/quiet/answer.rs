use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

use matrix_sdk::{Client, event_handler::EventHandlerDropGuard};

use super::{ACTION, ANSWER_TYPE, ASK_TYPE, Answer, Ask, COMPUTERS_TYPE, Computer, Listed};
use crate::{account_data, device_messages, idle::watch_paused, profile::OwnStatus};

static NOTIFIES: AtomicBool = AtomicBool::new(true);

pub(crate) fn set(notifies: bool) {
    NOTIFIES.store(notifies, Ordering::Relaxed);
}

pub(crate) struct Answers {
    _handler: EventHandlerDropGuard,
}

impl Answers {
    pub fn start(client: &Client, status: OwnStatus) -> Self {
        kova_platform::task::spawn(list_this_computer(client.clone()));
        let paused = watch_paused();
        let answering = client.clone();
        let handler = device_messages::watch_own(client, ASK_TYPE, move |device_id, ask: Ask| {
            let active =
                !*paused.borrow() && !status.do_not_disturb() && NOTIFIES.load(Ordering::Relaxed);
            let client = answering.clone();
            kova_platform::task::spawn(async move {
                let answer = Answer { id: ask.id, active };
                let _ = device_messages::send_own(
                    &client,
                    ANSWER_TYPE,
                    &[&*device_id],
                    &answer,
                    ACTION,
                )
                .await;
            });
        });
        Self { _handler: handler }
    }
}

async fn list_this_computer(client: Client) {
    let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
        return;
    };
    let Ok(devices) = client.encryption().get_user_devices(user_id).await else {
        return;
    };
    let listed: Listed = account_data::read(&client, COMPUTERS_TYPE)
        .await
        .and_then(|content| serde_json::from_value(content).ok())
        .unwrap_or_default();
    let exists = |id: &str| devices.devices().any(|device| device.device_id() == id);
    let Some(next) = with_computer(listed, device_id.as_str(), exists) else {
        return;
    };
    let content = serde_json::to_value(next).expect("device list serializes");
    let _ = account_data::write(&client, COMPUTERS_TYPE, &content, ACTION).await;
}

fn with_computer(listed: Listed, own: &str, exists: impl Fn(&str) -> bool) -> Option<Listed> {
    if listed.devices.contains_key(own) {
        return None;
    }
    let devices: BTreeMap<String, Computer> = listed
        .devices
        .into_iter()
        .filter(|(id, _)| exists(id))
        .chain([(own.to_owned(), Computer {})])
        .collect();
    Some(Listed { devices })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_computer_is_listed_once_and_old_ones_are_dropped() {
        let first = with_computer(Listed::default(), "OLD", |_| true).unwrap();
        let second = with_computer(first, "NEW", |id| id != "OLD").unwrap();
        assert_eq!(second.devices.keys().collect::<Vec<_>>(), ["NEW"]);
        assert_eq!(with_computer(second, "NEW", |_| true), None);
    }
}
