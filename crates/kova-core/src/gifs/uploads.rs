use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use matrix_sdk::{
    Room,
    ruma::{
        OwnedTransactionId,
        events::room::{
            MediaSource,
            message::{ImageMessageEventContent, MessageType, RoomMessageEventContent},
        },
    },
    send_queue::RoomSendQueueUpdate,
};
use rustc_hash::FxHashMap;
use tokio::sync::broadcast::{Receiver, error::RecvError};

const SEND_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Default)]
pub(super) struct Uploads(Arc<Mutex<FxHashMap<Arc<str>, ImageMessageEventContent>>>);

impl Uploads {
    pub fn get(&self, src: &str) -> Option<ImageMessageEventContent> {
        self.0
            .lock()
            .expect("uploads lock is not poisoned")
            .get(src)
            .cloned()
    }

    pub fn remember(
        &self,
        room: Room,
        updates: Receiver<RoomSendQueueUpdate>,
        transaction_id: OwnedTransactionId,
        src: Arc<str>,
    ) {
        let uploads = self.clone();
        kova_platform::task::spawn(async move {
            let content = sent_image(&room, updates, transaction_id);
            if let Ok(Some(content)) = kova_platform::time::timeout(SEND_TIMEOUT, content).await {
                uploads
                    .0
                    .lock()
                    .expect("uploads lock is not poisoned")
                    .insert(src, content);
            }
        });
    }
}

async fn sent_image(
    room: &Room,
    mut updates: Receiver<RoomSendQueueUpdate>,
    transaction_id: OwnedTransactionId,
) -> Option<ImageMessageEventContent> {
    let event_id = loop {
        match updates.recv().await {
            Ok(RoomSendQueueUpdate::SentEvent {
                transaction_id: sent,
                event_id,
                ..
            }) if sent == transaction_id => break event_id,
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    };
    let event = room.load_or_fetch_event(&event_id, None).await.ok()?;
    let content: RoomMessageEventContent = event.raw().get_field("content").ok()??;
    match content.msgtype {
        MessageType::Image(image) if matches!(image.source, MediaSource::Plain(_)) => Some(image),
        _ => None,
    }
}
