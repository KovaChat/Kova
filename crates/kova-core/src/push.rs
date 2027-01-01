use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use matrix_sdk::{
    Client,
    ruma::{
        EventId, OwnedEventId, OwnedRoomId, RoomId,
        api::client::push::{PusherIds, PusherInit, PusherKind},
        push::{HttpPusherData, PushFormat},
    },
};
use matrix_sdk_ui::sync_service::SyncService;
use tokio::sync::{mpsc::UnboundedSender, oneshot};

use crate::{
    Error, Event, awake,
    calls::Legacy,
    login::{CLIENT_NAME, device_name},
    notifications::{self, Notifier},
};

const GATEWAY: &str = "https://kova-push.alessiodam.dev/_matrix/push/v1/notify";
const APP_ID: &str = "dev.alessiodam.kova.android";
const LANGUAGE: &str = "en";
const LONGEST_LOOK: Duration = Duration::from_secs(15);
const LONGEST_RING: Duration = Duration::from_secs(90);

pub(crate) struct Pushes {
    notifier: Notifier,
    sync: Arc<SyncService>,
    running: Arc<AtomicUsize>,
}

impl Pushes {
    pub fn new(notifier: Notifier, sync: Arc<SyncService>) -> Self {
        Self {
            notifier,
            sync,
            running: Arc::default(),
        }
    }

    pub fn receive(
        &self,
        client: Client,
        legacy: Legacy,
        room_id: String,
        event_id: &str,
        done: oneshot::Sender<bool>,
    ) {
        let (Ok(room), Ok(event)) = (RoomId::parse(&room_id), EventId::parse(event_id)) else {
            let _ = done.send(true);
            return;
        };
        let notifier = self.notifier.clone();
        let sync = self.sync.clone();
        let running = self.running.clone();
        running.fetch_add(1, Ordering::AcqRel);
        kova_platform::task::spawn(async move {
            if !awake::is_awake() {
                sync.start().await;
            }
            let look = look(client, notifier, &legacy, room, event);
            let found = kova_platform::time::timeout(LONGEST_LOOK, look).await;
            let _ = done.send(found.unwrap_or(false));
            if legacy.rings_in(&room_id) {
                kova_platform::time::sleep(LONGEST_RING).await;
            }
            if running.fetch_sub(1, Ordering::AcqRel) == 1 && !awake::is_awake() {
                sync.stop().await;
            }
        });
    }
}

async fn look(
    client: Client,
    notifier: Notifier,
    legacy: &Legacy,
    room_id: OwnedRoomId,
    event_id: OwnedEventId,
) -> bool {
    let room = client.await_room_remote_echo(&room_id).await;
    let Ok(event) = room.event(&event_id, None).await else {
        return false;
    };
    let encrypted = event.encryption_info().is_some() || notifications::is_encrypted(event.raw());
    let (raw, actions) = notifications::readable(&room, event).await;
    legacy
        .event(raw.clone().cast_unchecked(), room.clone(), encrypted)
        .await;
    notifier.post_once(client, room, raw, actions).await;
    true
}

pub(crate) fn register(client: Client, token: String, events: UnboundedSender<Event>) {
    let mut gateway = HttpPusherData::new(GATEWAY.into());
    gateway.format = Some(PushFormat::EventIdOnly);
    let pusher = PusherInit {
        ids: PusherIds::new(token, APP_ID.into()),
        kind: PusherKind::Http(gateway),
        app_display_name: CLIENT_NAME.into(),
        device_display_name: device_name(),
        profile_tag: None,
        lang: LANGUAGE.into(),
    };
    kova_platform::task::spawn(async move {
        if let Err(error) = client.pusher().set(pusher.into(), false).await {
            let error = Error::matrix("turn on push notifications")(&error);
            let _ = events.send(Event::Failed(error));
        }
    });
}
