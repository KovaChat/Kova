use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        api::{
            client::push::{
                EmailPusherData, Pusher, PusherIds, PusherInit, PusherKind,
                get_pushers::v3::Request,
            },
            error::ErrorKind,
        },
        thirdparty::Medium,
    },
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, login::CLIENT_NAME, working};

const LOAD_ACTION: &str = "load the email settings";
const ON_ACTION: &str = "turn on emails";
const OFF_ACTION: &str = "turn off emails";
const APP_ID: &str = "m.email";
const APP_NAME: &str = "Email notifications";
const LANGUAGE: &str = "en";
const NO_MAIL: &str = "Your homeserver can't send emails.";
const NOT_CONFIRMED: &str = "This address is not confirmed on your account.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmailAddress {
    pub address: Arc<str>,
    pub on: bool,
}

#[derive(Debug)]
pub enum EmailCommand {
    Load,
    Set { address: Arc<str>, on: bool },
}

#[derive(Debug)]
pub enum EmailEvent {
    Addresses(Vec<EmailAddress>),
    Failed(Error),
}

pub(crate) fn spawn(client: Client, command: EmailCommand, events: UnboundedSender<Event>) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let emit = |event| {
            let _ = events.send(Event::Emails(event));
        };
        if let EmailCommand::Set { address, on } = command
            && let Err(error) = set(&client, &address, on).await
        {
            emit(EmailEvent::Failed(error));
        }
        match load(&client).await {
            Ok(addresses) => emit(EmailEvent::Addresses(addresses)),
            Err(error) => emit(EmailEvent::Failed(error)),
        }
    });
}

async fn load(client: &Client) -> Result<Vec<EmailAddress>, Error> {
    let contacts = client
        .account()
        .get_3pids()
        .await
        .map_err(|error| Error::matrix(LOAD_ACTION)(&error))?;
    let pushers = pushers(client, LOAD_ACTION).await?;
    Ok(contacts
        .threepids
        .into_iter()
        .filter(|contact| contact.medium == Medium::Email)
        .map(|contact| EmailAddress {
            on: pushers
                .iter()
                .any(|pusher| sends_to(pusher, &contact.address)),
            address: contact.address.into(),
        })
        .collect())
}

async fn pushers(client: &Client, action: &'static str) -> Result<Vec<Pusher>, Error> {
    let response = client
        .send(Request::new())
        .await
        .map_err(|error| Error::matrix(action)(&error))?;
    Ok(response.pushers)
}

fn sends_to(pusher: &Pusher, address: &str) -> bool {
    matches!(pusher.kind, PusherKind::Email(_)) && pusher.ids.pushkey.eq_ignore_ascii_case(address)
}

async fn set(client: &Client, address: &str, on: bool) -> Result<(), Error> {
    if !on {
        for pusher in pushers(client, OFF_ACTION).await? {
            if sends_to(&pusher, address) {
                client
                    .pusher()
                    .delete(pusher.ids)
                    .await
                    .map_err(|error| Error::matrix(OFF_ACTION)(&error))?;
            }
        }
        return Ok(());
    }
    let pusher = PusherInit {
        ids: PusherIds::new(address.to_owned(), APP_ID.to_owned()),
        kind: PusherKind::Email(EmailPusherData::new()),
        app_display_name: APP_NAME.to_owned(),
        device_display_name: format!("{CLIENT_NAME}: {address}"),
        profile_tag: None,
        lang: LANGUAGE.to_owned(),
    };
    client
        .pusher()
        .set(pusher.into(), true)
        .await
        .map_err(|error| match error.client_api_error_kind() {
            Some(ErrorKind::ThreepidNotFound) => refused(NOT_CONFIRMED),
            Some(ErrorKind::InvalidParam | ErrorKind::Unrecognized) => refused(NO_MAIL),
            _ => Error::matrix(ON_ACTION)(&error),
        })
}

fn refused(reason: &'static str) -> Error {
    Error::Refused {
        action: ON_ACTION,
        reason,
    }
}
