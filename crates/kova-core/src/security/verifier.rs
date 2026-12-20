use std::sync::{Arc, Mutex};

use matrix_sdk::{
    Client, Room,
    event_handler::EventHandlerDropGuard,
    ruma::{
        OwnedRoomId, TransactionId,
        api::client::to_device::send_event_to_device,
        events::{AnySyncMessageLikeEvent, ToDeviceEventType},
        serde::Raw,
        to_device::DeviceIdOrAllDevices,
    },
};
use rustc_hash::FxHashSet;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Event, engine::Signal};

const VERIFICATION_PREFIX: &str = "m.key.verification.";

#[derive(Clone)]
pub(crate) struct Verifier {
    pub events: UnboundedSender<Event>,
    signals: UnboundedSender<Signal>,
    seen: Arc<Mutex<FxHashSet<String>>>,
}

impl Verifier {
    pub fn reopen(&self) {
        let _ = self.signals.send(Signal::Reopen);
    }

    pub fn new(events: UnboundedSender<Event>, signals: UnboundedSender<Signal>) -> Self {
        Self {
            events,
            signals,
            seen: Arc::default(),
        }
    }

    pub fn is_new(&self, flow_id: &str) -> bool {
        self.seen
            .lock()
            .expect("seen verifications lock is not poisoned")
            .insert(flow_id.to_owned())
    }

    pub(super) fn watch(&self, room: &Room) -> RoomVerification {
        let room_id = room.room_id().to_owned();
        let _ = self
            .signals
            .send(Signal::VerificationStarted(room_id.clone()));
        let client = room.client();
        let handler = client.add_room_event_handler(
            &room_id,
            |event: AnySyncMessageLikeEvent, client: Client| async move {
                if client.user_id() != Some(event.sender())
                    && event
                        .event_type()
                        .to_string()
                        .starts_with(VERIFICATION_PREFIX)
                {
                    send_queued_replies(&client).await;
                }
            },
        );
        RoomVerification {
            room_id,
            signals: self.signals.clone(),
            _handler: client.event_handler_drop_guard(handler),
        }
    }
}

pub(super) struct RoomVerification {
    room_id: OwnedRoomId,
    signals: UnboundedSender<Signal>,
    _handler: EventHandlerDropGuard,
}

impl Drop for RoomVerification {
    fn drop(&mut self) {
        let ended = Signal::VerificationEnded(self.room_id.clone());
        let _ = self.signals.send(ended);
    }
}

async fn send_queued_replies(client: &Client) {
    let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
        return;
    };
    let wake_encryption_sync = Raw::from_json_string("{}".to_owned()).expect("valid json");
    let devices = [(
        DeviceIdOrAllDevices::DeviceId(device_id.to_owned()),
        wake_encryption_sync,
    )];
    let request = send_event_to_device::v3::Request::new_raw(
        ToDeviceEventType::Dummy,
        TransactionId::new(),
        [(user_id.to_owned(), devices.into())].into(),
    );
    let _ = client.send(request).await;
}
