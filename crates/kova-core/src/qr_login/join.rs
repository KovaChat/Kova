use matrix_sdk::{
    Client,
    authentication::oauth::{
        qrcode::{LoginProgress, Msc4108IntentData, QrCodeIntentData},
        registration::{ApplicationType, ClientMetadata, Localized, OAuthGrantType},
    },
    reqwest::Url,
    ruma::serde::Raw,
};
use tokio::sync::mpsc::UnboundedSender;

use super::{
    QrLogin, QrLoginEvent, has_new_channel, not_a_login_code, parse, scanned, send, watch,
};
use crate::{Error, Event, browser::CLIENT_URI, error::LOGIN_ACTION, login::CLIENT_NAME};

pub(crate) fn homeserver(code: &[u8]) -> Result<String, Error> {
    match parse(code)?.intent_data() {
        QrCodeIntentData::Msc4108 {
            data: Msc4108IntentData::Reciprocate { server_name },
            ..
        } => Ok(server_name.clone()),
        QrCodeIntentData::Msc4388 { base_url, .. } => Ok(base_url.to_string()),
        _ => Err(not_a_login_code()),
    }
}

pub(crate) async fn run(
    client: &Client,
    code: Option<Vec<u8>>,
    login: &QrLogin,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let mut metadata = ClientMetadata::new(
        ApplicationType::Native,
        vec![OAuthGrantType::DeviceCode],
        Localized::new(Url::parse(CLIENT_URI).expect("client uri is a url"), []),
    );
    metadata.client_name = Some(Localized::new(CLIENT_NAME.to_owned(), []));
    let registration = Raw::new(&metadata)
        .expect("client metadata serializes")
        .into();
    let oauth = client.oauth();
    let result = match code {
        Some(code) => {
            let code = parse(&code)?;
            let work = oauth.login_with_qr_code(Some(&registration)).scan(&code);
            watch(work.subscribe_to_progress(), work.into_future(), |step| {
                report(step, events, |progress| scanned(&progress, events))
            })
            .await
        }
        None => {
            let mut work = oauth.login_with_qr_code(Some(&registration)).generate();
            if has_new_channel(client).await {
                work.with_msc4388_support();
            }
            watch(work.subscribe_to_progress(), work.into_future(), |step| {
                report(step, events, |progress| login.generated(progress, events))
            })
            .await
        }
    };
    result.map_err(|error| Error::matrix(LOGIN_ACTION)(&error))
}

fn report<Q>(step: LoginProgress<Q>, events: &UnboundedSender<Event>, establish: impl FnOnce(Q)) {
    match step {
        LoginProgress::EstablishingSecureChannel(progress) => establish(progress),
        LoginProgress::WaitingForToken { user_code } => {
            send(events, QrLoginEvent::UserCode(user_code.into()))
        }
        LoginProgress::SyncingSecrets => send(events, QrLoginEvent::MovingKeys),
        LoginProgress::Starting | LoginProgress::Done => {}
    }
}
