use matrix_sdk::{
    Client,
    authentication::oauth::qrcode::{GrantLoginProgress, QRCodeGrantLoginError},
};
use tokio::sync::mpsc::UnboundedSender;

use super::{QrLogin, QrLoginEvent, has_new_channel, parse, scanned, send, watch};
use crate::{Error, Event};

const ACTION: &str = "log in the other device";

pub(super) async fn run(
    client: &Client,
    code: Option<Vec<u8>>,
    login: &QrLogin,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let oauth = client.oauth();
    let result = match code {
        Some(code) => {
            let code = parse(&code)?;
            let work = oauth.grant_login_with_qr_code().scan(&code);
            watch(work.subscribe_to_progress(), work.into_future(), |step| {
                report(step, login, events, |progress| scanned(&progress, events))
            })
            .await
        }
        None => {
            let mut work = oauth.grant_login_with_qr_code().generate();
            if has_new_channel(client).await {
                work.with_msc4388_support();
            }
            watch(work.subscribe_to_progress(), work.into_future(), |step| {
                report(step, login, events, |progress| {
                    login.generated(progress, events)
                })
            })
            .await
        }
    };
    result.map_err(explain)
}

fn report<Q>(
    step: GrantLoginProgress<Q>,
    login: &QrLogin,
    events: &UnboundedSender<Event>,
    establish: impl FnOnce(Q),
) {
    match step {
        GrantLoginProgress::EstablishingSecureChannel(progress) => establish(progress),
        GrantLoginProgress::WaitingForAuth {
            verification_uri,
            continuation_sender,
        } => login.approve(verification_uri.as_str(), continuation_sender, events),
        GrantLoginProgress::SyncingSecrets => send(events, QrLoginEvent::MovingKeys),
        GrantLoginProgress::Starting | GrantLoginProgress::Done => {}
    }
}

fn explain(error: QRCodeGrantLoginError) -> Error {
    match error {
        QRCodeGrantLoginError::MissingSecretsBackup(_) => Error::Refused {
            action: ACTION,
            reason: "Set up recovery and verify this device first. The other device gets its keys from here.",
        },
        error => Error::matrix(ACTION)(&error),
    }
}
