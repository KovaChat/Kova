use kova_platform::clock::Instant;
use std::{sync::Arc, time::Duration};

use matrix_sdk::{
    Client,
    authentication::{
        SessionTokens,
        oauth::{
            ClientId, OAuthSession, UserSession,
            registration::{ApplicationType, ClientMetadata, Localized, OAuthGrantType},
        },
    },
    reqwest::{self, Url},
    ruma::{
        DeviceId, OwnedDeviceId,
        api::client::discovery::get_authorization_server_metadata::v1::{
            AuthorizationServerMetadata, GrantType,
        },
        serde::Raw,
    },
};
use serde::Deserialize;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, browser::CLIENT_URI, error::LOGIN_ACTION, login::CLIENT_NAME};

const NOT_OFFERED: &str = "This homeserver can't log in with a code.";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
const API_SCOPE: &str = "urn:matrix:client:api:*";
const DEVICE_SCOPE: &str = "urn:matrix:client:device:";
const WHOAMI: &str = "_matrix/client/v3/account/whoami";
const DEFAULT_INTERVAL: u64 = 5;
const SLOW_DOWN: &str = "slow_down";
const PENDING: &str = "authorization_pending";

#[derive(Deserialize)]
struct Authorization {
    device_code: String,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: Option<String>,
    expires_in: u64,
    #[serde(default)]
    interval: Option<u64>,
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct Registered {
    client_id: ClientId,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
}

pub(crate) fn is_offered(metadata: &AuthorizationServerMetadata) -> bool {
    metadata.device_authorization_endpoint.is_some()
        && metadata
            .grant_types_supported
            .contains(&GrantType::from(GRANT))
}

pub(crate) async fn run(client: &Client, events: &UnboundedSender<Event>) -> Result<(), Error> {
    let oauth = client.oauth();
    let metadata = oauth
        .server_metadata()
        .await
        .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))?;
    let endpoint = metadata
        .device_authorization_endpoint
        .clone()
        .ok_or(Error::Refused {
            action: LOGIN_ACTION,
            reason: NOT_OFFERED,
        })?;
    let mut details = ClientMetadata::new(
        ApplicationType::Native,
        vec![OAuthGrantType::DeviceCode],
        Localized::new(Url::parse(CLIENT_URI).expect("client uri is a url"), []),
    );
    details.client_name = Some(Localized::new(CLIENT_NAME.to_owned(), []));
    let details = Raw::new(&details).expect("client metadata serializes");
    let registration = metadata
        .registration_endpoint
        .clone()
        .ok_or(Error::Refused {
            action: LOGIN_ACTION,
            reason: NOT_OFFERED,
        })?;
    let http = client.http_client().raw();
    let Registered { client_id } = read(
        http.post(registration)
            .header("Content-Type", "application/json")
            .body(details.json().get().to_owned())
            .send()
            .await,
    )
    .await?;
    let device_id = DeviceId::new();
    let scope = format!("{API_SCOPE} {DEVICE_SCOPE}{device_id}");
    let authorization: Authorization = read(
        form(
            http.post(endpoint),
            &[("client_id", &client_id), ("scope", &scope)],
        )
        .send()
        .await,
    )
    .await?;
    let _ = events.send(Event::DeviceLogin {
        code: authorization.user_code.as_str().into(),
        url: authorization.verification_uri.as_str().into(),
        full_url: authorization
            .verification_uri_complete
            .as_deref()
            .map(Arc::from),
    });
    let tokens = poll(http, metadata.token_endpoint, &client_id, &authorization).await?;
    activate(client, client_id, device_id, tokens).await
}

async fn poll(
    http: &reqwest::Client,
    endpoint: Url,
    client_id: &ClientId,
    authorization: &Authorization,
) -> Result<Tokens, Error> {
    let deadline = Instant::now() + Duration::from_secs(authorization.expires_in);
    let mut wait = Duration::from_secs(authorization.interval.unwrap_or(DEFAULT_INTERVAL));
    while Instant::now() < deadline {
        kova_platform::time::sleep(wait).await;
        let request = form(
            http.post(endpoint.clone()),
            &[
                ("grant_type", GRANT),
                ("device_code", &authorization.device_code),
                ("client_id", client_id),
            ],
        );
        let Ok(response) = request.send().await else {
            continue;
        };
        if response.status().is_success() {
            return read(Ok(response)).await;
        }
        let refusal = response
            .text()
            .await
            .ok()
            .and_then(|body| serde_json::from_str::<Refusal>(&body).ok());
        match refusal.as_ref().map(|refusal| refusal.error.as_str()) {
            Some(PENDING) => {}
            Some(SLOW_DOWN) => wait += Duration::from_secs(DEFAULT_INTERVAL),
            _ => {
                return Err(Error::Refused {
                    action: LOGIN_ACTION,
                    reason: "The login was declined.",
                });
            }
        }
    }
    Err(Error::Refused {
        action: LOGIN_ACTION,
        reason: "The code is too old. Try again.",
    })
}

async fn activate(
    client: &Client,
    client_id: ClientId,
    device_id: OwnedDeviceId,
    tokens: Tokens,
) -> Result<(), Error> {
    let owner: Owner = read(
        client
            .http_client()
            .raw()
            .get(format!("{}{WHOAMI}", client.homeserver()))
            .bearer_auth(&tokens.access_token)
            .send()
            .await,
    )
    .await?;
    let session = OAuthSession {
        client_id,
        user: UserSession {
            meta: matrix_sdk::SessionMeta {
                user_id: owner.user_id,
                device_id,
            },
            tokens: SessionTokens {
                access_token: tokens.access_token,
                refresh_token: tokens.refresh_token,
            },
        },
    };
    client
        .restore_session(session)
        .await
        .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))
}

#[derive(Deserialize)]
struct Owner {
    user_id: matrix_sdk::ruma::OwnedUserId,
}

async fn read<T: for<'de> Deserialize<'de>>(
    response: Result<reqwest::Response, reqwest::Error>,
) -> Result<T, Error> {
    let body = async { response?.error_for_status()?.text().await }
        .await
        .map_err(|error: reqwest::Error| Error::matrix(LOGIN_ACTION)(&error))?;
    serde_json::from_str(&body).map_err(|error| Error::matrix(LOGIN_ACTION)(&error))
}

fn form(request: reqwest::RequestBuilder, fields: &[(&str, &str)]) -> reqwest::RequestBuilder {
    let mut query = Url::parse("form:/").expect("form base is a url");
    query.query_pairs_mut().extend_pairs(fields);
    request
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(query.query().unwrap_or_default().to_owned())
}
