use std::sync::Arc;

use matrix_sdk::{
    Client, reqwest,
    ruma::{
        OwnedUserId, UserId,
        api::client::admin::{
            get_user_info, is_user_locked, is_user_suspended, lock_user, suspend_user,
        },
    },
};
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, sync::Reachable, working};

const STATUS_KEY: &[u8] = b"dev.kova.homeserver_admin";
const STATUS_ACTION: &str = "check the admin rights";
const SYNAPSE_USERS: [&str; 4] = ["_synapse", "admin", "v1", "users"];
const LOAD_ACTION: &str = "load the account";
const LOCK_ACTION: &str = "change the lock";
const SUSPEND_ACTION: &str = "change the suspension";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminConnection {
    pub device_id: Arc<str>,
    pub ip: Option<Arc<str>>,
    pub last_seen_ms: Option<u64>,
    pub user_agent: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdminUser {
    pub user_id: Arc<str>,
    pub locked: Option<bool>,
    pub suspended: Option<bool>,
    pub connections: Vec<AdminConnection>,
}

#[derive(Debug)]
pub enum AdminCommand {
    Load(Arc<str>),
    SetLocked { user_id: Arc<str>, locked: bool },
    SetSuspended { user_id: Arc<str>, suspended: bool },
}

#[derive(Debug)]
pub enum AdminEvent {
    Status(bool),
    User(AdminUser),
    Failed(Error),
}

pub(crate) fn spawn(client: Client, command: AdminCommand, events: UnboundedSender<Event>) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let event = match run(&client, command).await {
            Ok(user) => AdminEvent::User(user),
            Err(error) => AdminEvent::Failed(error),
        };
        let _ = events.send(Event::Admin(event));
    });
}

pub(crate) async fn announce(
    client: Client,
    mut reachable: Reachable,
    events: UnboundedSender<Event>,
) {
    let store = client.state_store();
    let known = store.get_custom_value(STATUS_KEY).await.ok().flatten();
    if known.is_some_and(|known| known == [1]) {
        let _ = events.send(Event::Admin(AdminEvent::Status(true)));
    }
    if reachable.wait().await.is_none() {
        return;
    }
    if let Ok(admin) = is_admin(&client).await {
        let _ = store.set_custom_value(STATUS_KEY, vec![admin.into()]).await;
        let _ = events.send(Event::Admin(AdminEvent::Status(admin)));
    }
}

async fn is_admin(client: &Client) -> Result<bool, Error> {
    let capabilities = client.homeserver_capabilities();
    let failed = |error: matrix_sdk::Error| Error::matrix(STATUS_ACTION)(&error);
    capabilities.refresh().await.map_err(failed)?;
    let moderation = capabilities.account_moderation().await.map_err(failed)?;
    if moderation.lock || moderation.suspend {
        return Ok(true);
    }
    is_synapse_admin(client).await
}

async fn is_synapse_admin(client: &Client) -> Result<bool, Error> {
    #[derive(Default, Deserialize)]
    struct Answer {
        #[serde(default)]
        admin: bool,
    }
    let own = client.user_id().expect("session is logged in");
    let mut url = client.homeserver();
    url.path_segments_mut()
        .map_err(|()| Error::text(STATUS_ACTION, "the homeserver address is no web address"))?
        .pop_if_empty()
        .extend(SYNAPSE_USERS)
        .extend([own.as_str(), "admin"]);
    let failed = |error: reqwest::Error| Error::matrix(STATUS_ACTION)(&error);
    let request = client.http_client().raw().get(url);
    let response = request
        .bearer_auth(client.access_token().unwrap_or_default())
        .send()
        .await
        .map_err(failed)?;
    if response.status().is_client_error() {
        return Ok(false);
    }
    let response = response.error_for_status().map_err(failed)?;
    let body = response.bytes().await.map_err(failed)?;
    let answer: Answer = serde_json::from_slice(&body).unwrap_or_default();
    Ok(answer.admin)
}

async fn run(client: &Client, command: AdminCommand) -> Result<AdminUser, Error> {
    match command {
        AdminCommand::Load(user_id) => load(client, parse(&user_id, LOAD_ACTION)?).await,
        AdminCommand::SetLocked { user_id, locked } => {
            let user = parse(&user_id, LOCK_ACTION)?;
            client
                .send(lock_user::v1::Request::new(user.clone(), locked))
                .await
                .map_err(|error| Error::matrix(LOCK_ACTION)(&error))?;
            load(client, user).await
        }
        AdminCommand::SetSuspended { user_id, suspended } => {
            let user = parse(&user_id, SUSPEND_ACTION)?;
            client
                .send(suspend_user::v1::Request::new(user.clone(), suspended))
                .await
                .map_err(|error| Error::matrix(SUSPEND_ACTION)(&error))?;
            load(client, user).await
        }
    }
}

fn parse(user_id: &str, action: &'static str) -> Result<OwnedUserId, Error> {
    UserId::parse(user_id).map_err(|error| Error::matrix(action)(&error))
}

async fn load(client: &Client, user: OwnedUserId) -> Result<AdminUser, Error> {
    let info = client
        .send(get_user_info::v3::Request::new(user.clone()))
        .await
        .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?;
    let locked = client
        .send(is_user_locked::v1::Request::new(user.clone()))
        .await;
    let suspended = client
        .send(is_user_suspended::v1::Request::new(user.clone()))
        .await;
    let mut connections: Vec<AdminConnection> = info
        .devices
        .into_iter()
        .flat_map(|(device_id, device)| {
            let device_id: Arc<str> = device_id.into();
            device
                .sessions
                .into_iter()
                .flat_map(|session| session.connections)
                .map(move |connection| AdminConnection {
                    device_id: device_id.clone(),
                    ip: connection.ip.map(Arc::from),
                    last_seen_ms: connection.last_seen.map(|seen| seen.get().into()),
                    user_agent: connection.user_agent.map(Arc::from),
                })
        })
        .collect();
    connections.sort_by_key(|connection| std::cmp::Reverse(connection.last_seen_ms));
    Ok(AdminUser {
        user_id: user.as_str().into(),
        locked: locked.ok().map(|response| response.locked),
        suspended: suspended.ok().map(|response| response.suspended),
        connections,
    })
}
