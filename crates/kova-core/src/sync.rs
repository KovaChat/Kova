use kova_platform::clock::Instant;
use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::{Stream, StreamExt};
use matrix_sdk::{
    Client, SessionChange, config::RequestConfig, ruma::api::client::account::whoami,
};
use matrix_sdk_ui::{
    room_list_service::{self, RoomListService},
    sync_service::{State, SyncService},
};
use tokio::sync::{broadcast::error::RecvError, mpsc::UnboundedSender, watch};

use crate::{
    Event, awake,
    engine::Signal,
    error,
    storage::{AccountStorage, StoredSession},
};

const FIRST_RETRY: Duration = Duration::from_secs(5);
const MAX_RETRY: Duration = Duration::from_secs(300);
const LOCKED_RETRY: Duration = Duration::from_secs(60);
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Online,
    Offline,
    Failing,
    Locked,
}

#[derive(Clone)]
pub(crate) struct Reachable(watch::Receiver<bool>);

impl Reachable {
    pub fn watch(service: &RoomListService) -> Self {
        let is_running = |state| state == room_list_service::State::Running;
        let mut states = service.state();
        let (sender, receiver) = watch::channel(is_running(states.next_now()));
        kova_platform::task::spawn(async move {
            while let Some(state) = states.next().await {
                if sender.send(is_running(state)).is_err() {
                    return;
                }
            }
        });
        Self(receiver)
    }

    pub async fn wait(&mut self) -> Option<()> {
        self.0.wait_for(|running| *running).await.ok().map(drop)
    }
}

pub(crate) async fn supervise(
    client: Client,
    sync: Arc<SyncService>,
    states: impl Stream<Item = State>,
    events: UnboundedSender<Event>,
) {
    let mut states = pin!(states);
    let mut sent = None;
    let mut retry = FIRST_RETRY;
    let mut started = Instant::now();
    while let Some(state) = states.next().await {
        let connection = match &state {
            State::Running => {
                client.send_queue().set_enabled(true).await;
                started = Instant::now();
                Connection::Online
            }
            State::Offline => probe(&client).await,
            State::Error(_) => Connection::Failing,
            State::Idle | State::Terminated => continue,
        };
        if sent.replace(connection) != Some(connection)
            && events.send(Event::Connection(connection)).is_err()
        {
            return;
        }
        match connection {
            Connection::Online | Connection::Offline => {}
            Connection::Locked => {
                sync.stop().await;
                while probe(&client).await != Connection::Failing {
                    kova_platform::time::sleep(LOCKED_RETRY).await;
                }
                awake::wait().await;
                sync.start().await;
            }
            Connection::Failing => {
                sync.stop().await;
                if started.elapsed() > MAX_RETRY {
                    retry = FIRST_RETRY;
                }
                kova_platform::time::sleep(retry).await;
                retry = (retry * 2).min(MAX_RETRY);
                awake::wait().await;
                sync.start().await;
            }
        }
    }
}

pub(crate) async fn keep_sending(client: Client) {
    let queue = client.send_queue();
    queue.enable_upload_progress(true);
    queue.set_enabled(true).await;
    let mut errors = queue.subscribe_errors();
    let mut retry = FIRST_RETRY;
    let mut failed_at = Instant::now();
    loop {
        match errors.recv().await {
            Ok(error) if error.is_recoverable => {}
            Ok(_) | Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return,
        }
        retry = if failed_at.elapsed() > MAX_RETRY {
            FIRST_RETRY
        } else {
            (retry * 2).min(MAX_RETRY)
        };
        failed_at = Instant::now();
        kova_platform::time::sleep(retry).await;
        queue.set_enabled(true).await;
    }
}

async fn probe(client: &Client) -> Connection {
    let request = client
        .send(whoami::v3::Request::new())
        .with_request_config(RequestConfig::short_retry().timeout(PROBE_TIMEOUT));
    match request.await {
        Err(error) if error::is_locked(&error) => Connection::Locked,
        Err(error) if error::is_unreachable(&error) => Connection::Offline,
        _ => Connection::Failing,
    }
}

pub(crate) async fn watch_session(
    client: Client,
    storage: AccountStorage,
    signals: UnboundedSender<Signal>,
) {
    let mut changes = client.subscribe_to_session_changes();
    loop {
        match changes.recv().await {
            Ok(SessionChange::TokensRefreshed) => {
                let Some(session) = client.session().and_then(StoredSession::from_auth) else {
                    continue;
                };
                if let Ok(Some(mut saved)) = storage.load().await {
                    saved.session = session;
                    let _ = storage.save(&saved).await;
                }
            }
            Ok(SessionChange::UnknownToken(data)) => {
                let _ = signals.send(Signal::SessionEnded {
                    account_id: storage.id().to_owned(),
                    soft: data.soft_logout,
                });
                return;
            }
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return,
        }
    }
}
