use std::time::Duration;

use kova_platform::time::timeout;
use matrix_sdk::{
    Client, Room,
    event_handler::EventHandlerDropGuard,
    ruma::{
        OwnedEventId, OwnedRoomId, UserId,
        api::client::room::create_room,
        assign,
        events::{
            AnySyncMessageLikeEvent, SyncMessageLikeEvent,
            room::message::{Relation, RoomMessageEventContent},
        },
    },
};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{Error, engine::Signal, privacy};

pub(super) const ACTION: &str = "talk to the bridge";
pub(super) const ANSWER_TIME: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_secs(2);
const NO_ANSWER: &str = "The bridge doesn't answer right now. Try again later.";

pub(super) enum Said {
    Message(Box<RoomMessageEventContent>),
    Deleted,
}

struct Heard {
    room_id: OwnedRoomId,
    event_id: OwnedEventId,
    said: Option<Said>,
}

pub(super) struct Chat {
    room: Room,
    heard: UnboundedReceiver<Heard>,
    last: Option<OwnedEventId>,
    signals: UnboundedSender<Signal>,
    _handler: EventHandlerDropGuard,
}

impl Chat {
    pub async fn open(
        client: &Client,
        bot: &UserId,
        signals: UnboundedSender<Signal>,
    ) -> Result<Self, Error> {
        let (sender, heard) = mpsc::unbounded_channel();
        let (own, other) = (client.user_id().map(ToOwned::to_owned), bot.to_owned());
        let handler =
            client.add_event_handler(move |event: AnySyncMessageLikeEvent, room: Room| {
                let from_bot = event.sender() == other;
                if from_bot || own.as_deref() == Some(event.sender()) {
                    let _ = sender.send(Heard {
                        room_id: room.room_id().to_owned(),
                        event_id: event.event_id().to_owned(),
                        said: from_bot.then(|| said(event)).flatten(),
                    });
                }
                async {}
            });
        let handler = client.event_handler_drop_guard(handler);
        let known = client.get_dm_room(bot);
        let is_new = known.is_none();
        let room = match known {
            Some(room) => room,
            None => create(client, bot).await?,
        };
        let _ = signals.send(Signal::WatchRoom(room.room_id().to_owned()));
        let mut chat = Self {
            room,
            heard,
            last: None,
            signals,
            _handler: handler,
        };
        if is_new {
            chat.answer().await?;
            chat.settle().await;
        }
        Ok(chat)
    }

    pub async fn ask(&mut self, command: &str) -> Result<(), Error> {
        let sent = self.say(command).await?;
        let echoed = async {
            while let Some(heard) = self.heard.recv().await {
                if heard.event_id == sent {
                    return;
                }
            }
        };
        timeout(ANSWER_TIME, echoed).await.map_err(|_| no_answer())
    }

    pub async fn say(&self, text: &str) -> Result<OwnedEventId, Error> {
        self.room
            .send(RoomMessageEventContent::text_plain(text))
            .await
            .map(|sent| sent.response.event_id)
            .map_err(|error| Error::matrix(ACTION)(&error))
    }

    pub async fn next(&mut self) -> Said {
        while let Some(heard) = self.heard.recv().await {
            if heard.room_id == self.room.room_id()
                && let Some(said) = heard.said
            {
                self.last = Some(heard.event_id);
                return said;
            }
        }
        std::future::pending().await
    }

    pub async fn answer(&mut self) -> Result<Box<RoomMessageEventContent>, Error> {
        let message = async {
            loop {
                if let Said::Message(message) = self.next().await {
                    return message;
                }
            }
        };
        timeout(ANSWER_TIME, message).await.map_err(|_| no_answer())
    }

    pub async fn settle(&mut self) {
        while timeout(PAUSE, self.next()).await.is_ok() {}
    }

    pub async fn mark_read(&mut self) {
        if let Some(event_id) = self.last.take() {
            let receipts = privacy::receipts(event_id);
            let _ = self.room.send_multiple_receipts(receipts).await;
        }
    }

    pub async fn forget(&self, sent: &[OwnedEventId]) {
        for event_id in sent {
            let _ = self.room.redact(event_id, None, None).await;
        }
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        let room_id = self.room.room_id().to_owned();
        let _ = self.signals.send(Signal::UnwatchRoom(room_id));
    }
}

fn said(event: AnySyncMessageLikeEvent) -> Option<Said> {
    match event {
        AnySyncMessageLikeEvent::RoomRedaction(_) => Some(Said::Deleted),
        AnySyncMessageLikeEvent::RoomMessage(SyncMessageLikeEvent::Original(message)) => {
            let mut content = message.content;
            if let Some(Relation::Replacement(edit)) = &content.relates_to {
                content.msgtype = edit.new_content.msgtype.clone();
            }
            Some(Said::Message(Box::new(RoomMessageEventContent::new(
                content.msgtype,
            ))))
        }
        _ => None,
    }
}

async fn create(client: &Client, bot: &UserId) -> Result<Room, Error> {
    let request = assign!(create_room::v3::Request::new(), {
        invite: vec![bot.to_owned()],
        is_direct: true,
        preset: Some(create_room::v3::RoomPreset::TrustedPrivateChat),
    });
    client
        .create_room(request)
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))
}

pub(super) fn no_answer() -> Error {
    Error::Refused {
        action: ACTION,
        reason: NO_ANSWER,
    }
}
