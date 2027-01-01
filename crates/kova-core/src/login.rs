use matrix_sdk::{
    Client, ClientBuilder, ThreadingSupport,
    authentication::matrix::MatrixSession,
    config::StoreConfig,
    cross_process_lock::CrossProcessLockConfig,
    ruma::{
        api::client::{
            account::{change_password, register},
            session::login::v3::{LoginInfo, Password, Request, Token},
            uiaa::{AuthData, EmailUserIdentifier, MatrixUserIdentifier, UserIdentifier},
        },
        assign,
    },
};
use matrix_sdk_base::crypto::CollectStrategy;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Error, Event,
    auth::{Authorizer, EmailPurpose},
    browser, device_login, encryption,
    error::LOGIN_ACTION,
    qr_login::{self, QrLogin},
    send_order,
    storage::{AccountStorage, SavedSession, StoredSession, new_passphrase},
};

const REACH_ACTION: &str = "reach the homeserver";
const STORE_ACTION: &str = "open the local store";
const REGISTER_ACTION: &str = "create the account";
const RESET_ACTION: &str = "reset the password";
pub(crate) const CLIENT_NAME: &str = "Kova";
const SYSTEM: &str = if cfg!(target_os = "android") {
    "Android"
} else if cfg!(target_os = "ios") {
    "iOS"
} else if cfg!(target_os = "macos") {
    "macOS"
} else if cfg!(target_os = "windows") {
    "Windows"
} else if cfg!(target_family = "wasm") {
    "Web"
} else {
    "Linux"
};
const THREADING: ThreadingSupport = ThreadingSupport::Enabled {
    with_subscriptions: false,
};

pub(crate) enum LoginMethod {
    Password { user: String, password: String },
    OAuth { register: bool },
    Sso { provider: String, register: bool },
    DeviceCode,
    Qr { code: Option<Vec<u8>> },
    Register { user: String, password: String },
}

pub(crate) struct Login {
    pub storage: AccountStorage,
    pub auth: Authorizer,
    pub qr: QrLogin,
    pub events: UnboundedSender<Event>,
}

impl Login {
    pub async fn new_account(
        &self,
        homeserver: &str,
        method: LoginMethod,
    ) -> Result<Client, Error> {
        let scanned = match &method {
            LoginMethod::Qr { code: Some(code) } => Some(qr_login::homeserver(code)?),
            _ => None,
        };
        let homeserver = scanned.as_deref().unwrap_or(homeserver);
        self.storage.clear().await?;
        let passphrase = new_passphrase()?;
        let (store, strategy) = self.open_store(&passphrase).await?;
        let client = builder()
            .server_name_or_homeserver_url(homeserver)
            .store_config(store)
            .with_encryption_settings(encryption::settings())
            .with_room_key_recipient_strategy(strategy)
            .cross_process_store_config(CrossProcessLockConfig::SingleProcess)
            .with_threading_support(THREADING)
            .handle_refresh_tokens()
            .build()
            .await
            .map_err(|error| Error::matrix(REACH_ACTION)(&error))?;
        match method {
            LoginMethod::Password { user, password } => {
                let response = client
                    .matrix_auth()
                    .login_identifier(identifier(&user), &password)
                    .initial_device_display_name(&device_name())
                    .await
                    .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))?;
                if response.expires_in.is_some() {
                    return self.renewable(client, passphrase, password).await;
                }
            }
            LoginMethod::OAuth { register } => {
                browser::oauth(&client, None, register, &self.events).await?;
            }
            LoginMethod::DeviceCode => device_login::run(&client, &self.events).await?,
            LoginMethod::Qr { code } => {
                qr_login::join(&client, code, &self.qr, &self.events).await?;
            }
            LoginMethod::Sso { provider, register } => {
                let token = browser::sso(&client, &provider, register, &self.events).await?;
                client
                    .matrix_auth()
                    .login_token(&token)
                    .initial_device_display_name(&device_name())
                    .await
                    .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))?;
            }
            LoginMethod::Register { user, password } => {
                self.register(&client, user, password).await?;
            }
        }
        self.save(&client, passphrase).await?;
        Ok(client)
    }

    pub async fn again(&self, saved: SavedSession, method: LoginMethod) -> Result<Client, Error> {
        let StoredSession::Matrix(session) = &saved.session else {
            return self.oauth_again(saved).await;
        };
        let device_id = session.meta.device_id.clone();
        let client = bare_client(&saved.homeserver).await?;
        let login = match method {
            LoginMethod::Password { password, .. } | LoginMethod::Register { password, .. } => {
                let user = session.meta.user_id.to_string();
                LoginInfo::Password(Password::new(
                    UserIdentifier::Matrix(MatrixUserIdentifier::new(user)),
                    password,
                ))
            }
            LoginMethod::Sso { provider, .. } => LoginInfo::Token(Token::new(
                browser::sso(&client, &provider, false, &self.events).await?,
            )),
            LoginMethod::OAuth { .. } | LoginMethod::DeviceCode | LoginMethod::Qr { .. } => {
                return Err(Error::text(LOGIN_ACTION, "this account has another login"));
            }
        };
        let response = client
            .send(assign!(Request::new(login), { device_id: Some(device_id) }))
            .await
            .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))?;
        let renewed = MatrixSession::from(&response);
        if renewed.meta != session.meta {
            return Err(Error::Refused {
                action: LOGIN_ACTION,
                reason: "That is a different account.",
            });
        }
        let saved = SavedSession {
            session: StoredSession::Matrix(renewed),
            ..saved
        };
        self.storage.save(&saved).await?;
        self.restore(saved).await
    }

    async fn renewable(
        &self,
        client: Client,
        passphrase: String,
        password: String,
    ) -> Result<Client, Error> {
        let session = client
            .matrix_auth()
            .session()
            .ok_or_else(|| Error::text(LOGIN_ACTION, "the homeserver did not start a session"))?;
        let user = session.meta.user_id.to_string();
        let login = LoginInfo::Password(Password::new(
            UserIdentifier::Matrix(MatrixUserIdentifier::new(user)),
            password,
        ));
        let response = client
            .send(assign!(Request::new(login), {
                device_id: Some(session.meta.device_id.clone()),
                refresh_token: true,
            }))
            .await
            .map_err(|error| Error::matrix(LOGIN_ACTION)(&error))?;
        let saved = SavedSession {
            homeserver: client.homeserver().to_string(),
            passphrase,
            session: StoredSession::Matrix(MatrixSession::from(&response)),
        };
        drop(client);
        self.storage.save(&saved).await?;
        self.restore(saved).await
    }

    async fn oauth_again(&self, saved: SavedSession) -> Result<Client, Error> {
        let client = self.stored_client(&saved).await?;
        let device_id = match &saved.session {
            StoredSession::OAuth(session) => session.user.meta.device_id.clone(),
            StoredSession::Matrix(session) => session.meta.device_id.clone(),
        };
        browser::oauth(&client, Some(device_id), false, &self.events).await?;
        self.save(&client, saved.passphrase).await?;
        Ok(client)
    }

    pub async fn restore(&self, saved: SavedSession) -> Result<Client, Error> {
        let client = self.stored_client(&saved).await?;
        client
            .restore_session(matrix_sdk::AuthSession::from(saved.session))
            .await
            .map_err(|error| Error::matrix("restore the session")(&error))?;
        Ok(client)
    }

    async fn open_store(&self, passphrase: &str) -> Result<(StoreConfig, CollectStrategy), Error> {
        send_order::open(&self.storage.store_directory(), passphrase)
            .await
            .map_err(|error| Error::matrix(STORE_ACTION)(&error))
    }

    async fn stored_client(&self, saved: &SavedSession) -> Result<Client, Error> {
        let (store, strategy) = self.open_store(&saved.passphrase).await?;
        builder()
            .homeserver_url(&saved.homeserver)
            .store_config(store)
            .with_encryption_settings(encryption::settings())
            .with_room_key_recipient_strategy(strategy)
            .cross_process_store_config(CrossProcessLockConfig::SingleProcess)
            .with_threading_support(THREADING)
            .handle_refresh_tokens()
            .build()
            .await
            .map_err(|error| Error::matrix(STORE_ACTION)(&error))
    }

    async fn save(&self, client: &Client, passphrase: String) -> Result<(), Error> {
        let session = client
            .session()
            .and_then(StoredSession::from_auth)
            .ok_or_else(|| Error::text(LOGIN_ACTION, "the homeserver did not start a session"))?;
        self.storage
            .save(&SavedSession {
                homeserver: client.homeserver().to_string(),
                passphrase,
                session,
            })
            .await
    }

    async fn register(&self, client: &Client, user: String, password: String) -> Result<(), Error> {
        let auth = client.matrix_auth();
        self.auth
            .run(client, REGISTER_ACTION, None, |data| {
                let request = assign!(register::v3::Request::new(), {
                    username: Some(user.trim().to_lowercase()),
                    password: Some(password.clone()),
                    initial_device_display_name: Some(device_name()),
                    auth: data,
                });
                auth.register(request)
            })
            .await
            .map(drop)
    }
}

pub(crate) async fn reset_password(
    homeserver: &str,
    email: String,
    new_password: String,
    log_out_devices: bool,
    auth: &Authorizer,
) -> Result<(), Error> {
    let client = bare_client(homeserver).await?;
    let proof = auth
        .prove_email(
            &client,
            RESET_ACTION,
            EmailPurpose::ResetPassword,
            Some(email),
            None,
        )
        .await?;
    let mut request = change_password::v3::Request::new(new_password);
    request.logout_devices = log_out_devices;
    let mut data = serde_json::Map::new();
    data.insert("threepid_creds".into(), proof.credentials());
    request.auth = Some(
        AuthData::new("m.login.email.identity", None, data)
            .map_err(|error| Error::matrix(RESET_ACTION)(&error))?,
    );
    match client.send(request).await {
        Ok(_) => Ok(()),
        Err(error) if error.as_uiaa_response().is_some() => Err(Error::Refused {
            action: RESET_ACTION,
            reason: "The email is not confirmed yet. Open the link in it first.",
        }),
        Err(error) => Err(Error::matrix(RESET_ACTION)(&error)),
    }
}

fn identifier(user: &str) -> UserIdentifier {
    let user = user.trim();
    let is_email = user
        .split_once('@')
        .is_some_and(|(name, domain)| !name.is_empty() && domain.contains('.'));
    if is_email {
        UserIdentifier::Email(EmailUserIdentifier::new(user.to_owned()))
    } else {
        UserIdentifier::Matrix(MatrixUserIdentifier::new(user.to_owned()))
    }
}

pub(crate) async fn bare_client(homeserver: &str) -> Result<Client, Error> {
    builder()
        .server_name_or_homeserver_url(homeserver)
        .build()
        .await
        .map_err(|error| Error::matrix(REACH_ACTION)(&error))
}

pub(crate) fn builder() -> ClientBuilder {
    let builder = Client::builder();
    #[cfg(not(target_family = "wasm"))]
    let builder = builder.user_agent(format!(
        "{CLIENT_NAME}/{} ({SYSTEM}; {SYSTEM})",
        env!("CARGO_PKG_VERSION")
    ));
    builder
}

pub(crate) fn device_name() -> String {
    format!("{CLIENT_NAME} on {SYSTEM}")
}
