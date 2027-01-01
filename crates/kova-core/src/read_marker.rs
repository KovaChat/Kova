use std::sync::Arc;

use matrix_sdk::{
    Room,
    ruma::events::{
        fully_read::FullyReadEventContent,
        receipt::{ReceiptThread, ReceiptType},
    },
};
use tokio::sync::{mpsc::UnboundedSender, oneshot};

use crate::Event;

pub(crate) async fn send_unread_start(
    room: &Room,
    room_id: Arc<str>,
    known: oneshot::Sender<u64>,
    events: &UnboundedSender<Event>,
) {
    if room.num_unread_messages() == 0 {
        return;
    }
    let mut read = Vec::with_capacity(2);
    let mut marker = None;
    if let Ok(Some(raw)) = room.account_data_static::<FullyReadEventContent>().await
        && let Ok(event) = raw.deserialize()
    {
        marker = Some(Arc::from(event.content.event_id.as_str()));
        read.push(event.content.event_id);
    }
    if let Ok(Some((event_id, _))) = room
        .load_user_receipt(
            ReceiptType::Read,
            &ReceiptThread::Unthreaded,
            room.own_user_id(),
        )
        .await
    {
        read.push(event_id);
    }
    let room = room.clone();
    let events = events.clone();
    kova_platform::task::spawn(async move {
        let mut read_until_ms = None;
        for event_id in read {
            if let Ok(event) = room.load_or_fetch_event(&event_id, None).await
                && let Some(timestamp) = event.timestamp()
            {
                read_until_ms = read_until_ms.max(Some(u64::from(timestamp.get())));
            }
        }
        let read_until_ms = read_until_ms.unwrap_or_default();
        let _ = known.send(read_until_ms);
        let _ = events.send(Event::UnreadStart {
            room_id,
            read_until_ms,
            event_id: marker,
        });
    });
}
