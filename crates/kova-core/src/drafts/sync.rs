use std::{sync::Arc, time::Duration};

use kova_platform::{
    task::JoinHandle,
    time::{Instant, sleep_until},
};
use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    ruma::{events::AnyGlobalAccountDataEvent, serde::Raw},
};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    sync::oneshot,
};

use crate::{
    Draft, Event,
    awake::watch_awake,
    clock,
    vault::{self, Vault},
};

use super::entries::{Entries, Place};

const VAULT_PREFIX: &str = "dev.kova.drafts.encrypted.";
const SYNC_ACTION: &str = "sync your drafts";
const UPLOAD_DELAY: Duration = Duration::from_secs(2);
const RETRY_DELAY: Duration = Duration::from_secs(30);
const LAST_UPLOAD: Duration = Duration::from_millis(1500);

enum Message {
    Remote(u8),
    Finish(oneshot::Sender<()>),
}

struct Write {
    place: Place,
    draft: Draft,
}

pub(crate) struct Drafts {
    client: Client,
    events: UnboundedSender<Event>,
    writes: UnboundedSender<Write>,
    inbox: UnboundedSender<Message>,
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Drafts {
    pub fn start(client: &Client, events: UnboundedSender<Event>) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let (writes, written) = mpsc::unbounded_channel();
        let updates = inbox.clone();
        let handler = client.add_event_handler(move |event: Raw<AnyGlobalAccountDataEvent>| {
            if let Ok(Some(event_type)) = event.get_field::<String>("type")
                && let Some(bucket) = vault::bucket_of_type(VAULT_PREFIX, &event_type)
            {
                let _ = updates.send(Message::Remote(bucket));
            }
            async {}
        });
        Self {
            inbox,
            writes,
            task: kova_platform::task::spawn(run(
                client.clone(),
                receiver,
                written,
                events.clone(),
            )),
            _handler: client.event_handler_drop_guard(handler),
            client: client.clone(),
            events,
        }
    }

    pub async fn save(&self, room_id: Arc<str>, thread_id: Option<Arc<str>>, draft: Draft) {
        let place = Place {
            room: room_id.to_string(),
            thread: thread_id.map(|id| id.to_string()),
        };
        keep(&self.client, &place, draft.clone(), &self.events).await;
        let _ = self.writes.send(Write { place, draft });
    }

    pub async fn finish(&self) {
        let (done, finished) = oneshot::channel();
        let _ = self.inbox.send(Message::Finish(done));
        let _ = kova_platform::time::timeout(LAST_UPLOAD, finished).await;
    }
}

impl Drop for Drafts {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Sync {
    client: Client,
    events: UnboundedSender<Event>,
    writes: UnboundedReceiver<Write>,
    entries: Entries,
    vault: Vault,
    pulled: bool,
    upload_at: Option<Instant>,
}

async fn run(
    client: Client,
    mut inbox: UnboundedReceiver<Message>,
    writes: UnboundedReceiver<Write>,
    events: UnboundedSender<Event>,
) {
    let mut sync = Sync {
        entries: Entries::load(&client).await,
        vault: Vault::new(VAULT_PREFIX, SYNC_ACTION),
        client,
        events,
        writes,
        pulled: false,
        upload_at: Some(Instant::now()),
    };
    let mut awakes = watch_awake();
    loop {
        let upload_at = sync.upload_at;
        tokio::select! {
            biased;
            Some(write) = sync.writes.recv() => sync.write(write).await,
            message = inbox.recv() => match message {
                Some(message) => sync.receive(message).await,
                None => return,
            },
            Ok(()) = awakes.changed() => {
                if sync.upload_at.is_some() || !sync.pulled {
                    sync.upload().await;
                }
            }
            () = sleep_until(upload_at.unwrap_or_else(Instant::now)), if upload_at.is_some() => {
                sync.upload().await;
            }
        }
    }
}

impl Sync {
    async fn receive(&mut self, message: Message) {
        match message {
            Message::Remote(bucket) => {
                if let Some(pulled) = Vault::pull(&self.client, VAULT_PREFIX, vec![bucket]).await
                    && self.vault.received(&mut self.entries, pulled)
                {
                    self.show_received().await;
                }
            }
            Message::Finish(done) => {
                self.catch_up().await;
                if self.upload_at.is_some() {
                    self.upload().await;
                }
                let _ = done.send(());
            }
        }
    }

    async fn write(&mut self, Write { place, draft }: Write) {
        if self.entries.write(place, &draft, clock::now_ms()) {
            self.remember().await;
            self.upload_at = Some(Instant::now() + UPLOAD_DELAY);
        }
    }

    async fn catch_up(&mut self) {
        while let Ok(write) = self.writes.try_recv() {
            self.write(write).await;
        }
    }

    async fn upload(&mut self) {
        self.upload_at = None;
        if !self.pulled {
            let Some(pulled) = Vault::pull(&self.client, VAULT_PREFIX, vault::all()).await else {
                return;
            };
            self.pulled = true;
            self.vault.received(&mut self.entries, pulled);
        }
        if self
            .vault
            .push(&self.client, &mut self.entries)
            .await
            .is_err()
        {
            self.upload_at = Some(Instant::now() + RETRY_DELAY);
        }
        self.show_received().await;
    }

    async fn show_received(&mut self) {
        self.catch_up().await;
        self.remember().await;
        for (place, draft) in self.entries.take_received() {
            keep(&self.client, &place, draft.clone(), &self.events).await;
            let _ = self.events.send(Event::Draft {
                room_id: place.room.into(),
                thread_id: place.thread.map(Arc::from),
                draft,
            });
        }
    }

    async fn remember(&self) {
        if let Err(error) = self.entries.save(&self.client).await {
            let _ = self.events.send(Event::Failed(error));
        }
    }
}

async fn keep(client: &Client, place: &Place, draft: Draft, events: &UnboundedSender<Event>) {
    super::save(client, &place.room, place.thread.as_deref(), draft, events).await;
}
