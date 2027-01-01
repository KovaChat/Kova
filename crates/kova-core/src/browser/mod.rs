#[cfg(not(any(feature = "mobile", target_family = "wasm")))]
#[path = "loopback.rs"]
mod listener;
#[cfg(feature = "mobile")]
#[path = "app_link.rs"]
mod listener;
#[cfg(target_family = "wasm")]
#[path = "web.rs"]
mod listener;
#[cfg(any(target_family = "wasm", test))]
mod page_client;

use std::time::Duration;

#[cfg(not(target_family = "wasm"))]
use matrix_sdk::authentication::oauth::registration::ApplicationType;
use matrix_sdk::{
    Client,
    authentication::oauth::registration::{ClientMetadata, Localized, OAuthGrantType},
    reqwest::Url,
    ruma::{
        OwnedDeviceId, api::client::discovery::get_authorization_server_metadata::v1::Prompt,
        serde::Raw,
    },
};
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, error::LOGIN_ACTION, login::CLIENT_NAME, storage::new_passphrase};

use listener::Return;
#[cfg(feature = "mobile")]
pub(crate) use listener::returned;
#[cfg(target_family = "wasm")]
use page_client::PageClient;

pub(crate) const CLIENT_URI: &str = "https://github.com/KovaChat/Kova";
const REGISTER_PARAMETER: &str = "&action=register";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);
const TOO_LONG: Error = Error::Refused {
    action: LOGIN_ACTION,
    reason: "The browser login took too long. Try again.",
};
const LOGIN_TOKEN: &str = "loginToken";
const STATE: &str = "state";

pub(crate) async fn oauth(
    client: &Client,
    device_id: Option<OwnedDeviceId>,
    register: bool,
    events: &UnboundedSender<Event>,
) -> Result<(), Error> {
    let browser = Return::prepare().await?;
    let registered = Url::parse(&Return::registered()).expect("redirect is a url");
    let project = Url::parse(CLIENT_URI).expect("client uri is a url");
    #[cfg(target_family = "wasm")]
    let PageClient {
        application,
        client_uri,
        redirect: registered,
    } = page_client::identity(registered, project);
    #[cfg(not(target_family = "wasm"))]
    let (application, client_uri) = (ApplicationType::Native, project);
    let mut metadata = ClientMetadata::new(
        application,
        vec![OAuthGrantType::AuthorizationCode {
            redirect_uris: vec![registered],
        }],
        Localized::new(client_uri, []),
    );
    metadata.client_name = Some(Localized::new(CLIENT_NAME.to_owned(), []));
    let registration = Raw::new(&metadata).expect("client metadata serializes");
    let oauth = client.oauth();
    let mut request = oauth.login(
        browser.redirect(),
        device_id,
        Some(registration.into()),
        None,
    );
    if register {
        request = request.prompt(vec![Prompt::Create]);
    }
    let request = request
        .build()
        .await
        .map_err(|error| Error::matrix("start the browser login")(&error))?;
    let waiting = browser.wait(request.state.secret());
    let _ = events.send(Event::BrowserLogin(request.url.to_string().into()));
    let url = waiting.await?;
    oauth
        .finish_login(url.into())
        .await
        .map_err(|error| Error::matrix("log in")(&error))
}

pub(crate) async fn sso(
    client: &Client,
    provider: &str,
    register: bool,
    events: &UnboundedSender<Event>,
) -> Result<String, Error> {
    let browser = Return::prepare().await?;
    let state = new_passphrase()?;
    let mut redirect = browser.redirect();
    redirect.query_pairs_mut().append_pair(STATE, &state);
    let mut url = client
        .matrix_auth()
        .get_sso_login_url(redirect.as_str(), Some(provider))
        .await
        .map_err(|error| Error::matrix("start the browser login")(&error))?;
    if register {
        url.push_str(REGISTER_PARAMETER);
    }
    let waiting = browser.wait(&state);
    let _ = events.send(Event::BrowserLogin(url.into()));
    let url = waiting.await?;
    url.query_pairs()
        .find(|(name, _)| name == LOGIN_TOKEN)
        .map(|(_, token)| token.into_owned())
        .ok_or_else(|| Error::text(LOGIN_ACTION, "the homeserver sent no login token"))
}

fn belongs_to(url: &Url, state: &str) -> bool {
    url.query_pairs()
        .any(|(name, value)| name == STATE && value == state)
}
