use std::sync::Arc;

use matrix_sdk::{
    Client,
    media::MediaFormat,
    ruma::api::client::{account::register, session::get_login_types::v3::LoginType},
};

use crate::one_line;
use crate::{Error, MediaRef, avatar, device_login, login, media, qr_login};

#[derive(Clone, Debug)]
pub struct LoginProvider {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub brand: Option<Arc<str>>,
    pub icon: Option<MediaRef>,
}

#[derive(Clone, Debug)]
pub struct LoginMethods {
    pub homeserver: Arc<str>,
    pub password: bool,
    pub oauth: bool,
    pub device_code: bool,
    pub qr_code: bool,
    pub sso_preferred: bool,
    pub registration: bool,
    pub providers: Vec<LoginProvider>,
}

pub(crate) async fn discover(homeserver: &str) -> Result<LoginMethods, Error> {
    let client = login::builder()
        .server_name_or_homeserver_url(homeserver)
        .build()
        .await
        .map_err(|error| Error::matrix("reach the homeserver")(&error))?;
    let oauth = client.oauth().server_metadata().await.ok();
    let flows = match client.matrix_auth().get_login_types().await {
        Ok(response) => response.flows,
        Err(_) if oauth.is_some() => Vec::new(),
        Err(error) => return Err(Error::matrix("reach the homeserver")(&error)),
    };
    let mut methods = LoginMethods {
        homeserver: homeserver.into(),
        password: false,
        oauth: oauth.is_some(),
        device_code: oauth.as_ref().is_some_and(device_login::is_offered),
        qr_code: qr_login::is_offered(&client).await,
        sso_preferred: false,
        registration: oauth.is_none() && registration_open(&client).await,
        providers: Vec::new(),
    };
    for flow in flows {
        match flow {
            LoginType::Password(_) => methods.password = true,
            LoginType::Sso(sso) => {
                methods.sso_preferred = sso.oauth_aware_preferred;
                methods
                    .providers
                    .extend(
                        sso.identity_providers
                            .into_iter()
                            .map(|provider| LoginProvider {
                                id: provider.id.as_str().into(),
                                name: one_line(&provider.name).into(),
                                brand: provider.brand.map(|brand| brand.as_str().into()),
                                icon: avatar::media_ref(provider.icon.as_deref()),
                            }),
                    );
            }
            _ => {}
        }
    }
    Ok(methods)
}

async fn registration_open(client: &Client) -> bool {
    client
        .send(register::v3::Request::new())
        .await
        .is_err_and(|error| error.as_uiaa_response().is_some())
}

pub(crate) async fn icon(homeserver: &str, icon: &MediaRef) -> Option<Vec<u8>> {
    let client = login::bare_client(homeserver).await.ok()?;
    media::fetch(&client, icon, MediaFormat::File).await.ok()
}
