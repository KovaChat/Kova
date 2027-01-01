use std::sync::{Arc, Mutex};

use matrix_sdk::{
    Client,
    reqwest::{self, Url},
    ruma::{
        OwnedClientSecret, OwnedSessionId, RoomId, SessionId,
        api::client::{
            account::{IdentityServerInfo, bind_3pid, unbind_3pid},
            membership::{Invite3pid, Invite3pidInit, invite_user},
        },
        thirdparty::Medium,
    },
};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Contact, ContactKind, Error, Event, Policy, account_data,
    auth::{Authorizer, WRONG_CODE, policies},
    working,
};

const CONSENT_EVENT: &str = "dev.kova.identity_server";
const SERVER_EVENT: &str = "m.identity_server";
const TERMS_EVENT: &str = "m.accepted_terms";
const API: &str = "_matrix/identity/v2";
const CONNECT_ACTION: &str = "use the identity server";
const INVITE_ACTION: &str = "send the invite";
const SHORTEST_PHONE: usize = 7;
const LONGEST_PHONE: usize = 15;
const BIND_ACTION: &str = "change who can find you";
const NO_SERVER: &str = "Enter an identity server and accept its terms first.";
const NOT_A_SERVER: &str = "That is not an identity server.";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdentityServer {
    pub address: Option<Arc<str>>,
    pub policies: Vec<Policy>,
    pub accepted: bool,
}

#[derive(Debug)]
pub enum IdentityCommand {
    Load,
    Enter(String),
    Accept,
    Disconnect,
    InviteEmail { room_id: Arc<str>, email: String },
    InvitePhone { room_id: Arc<str>, phone: String },
    Publish(Contact),
    PublishPhone { contact: Contact, country: String },
    Unpublish(Contact),
}

#[derive(Debug)]
pub enum IdentityEvent {
    Server(IdentityServer),
    EmailInvited { room_id: Arc<str>, email: Arc<str> },
    PhoneInvited { room_id: Arc<str>, phone: Arc<str> },
    Published(Contact),
    Unpublished(Contact),
    Failed(Error),
}

#[derive(Default)]
struct State {
    server: IdentityServer,
    token: Option<String>,
}

#[derive(Clone)]
pub(crate) struct Identity {
    client: Client,
    auth: Authorizer,
    state: Arc<Mutex<State>>,
}

impl Identity {
    pub fn new(client: Client, auth: Authorizer) -> Self {
        Self {
            client,
            auth,
            state: Arc::default(),
        }
    }

    pub fn handle(&self, command: IdentityCommand, events: &UnboundedSender<Event>) {
        let (identity, events) = (self.clone(), events.clone());
        let working = working::start(&command, &events);
        kova_platform::task::spawn(async move {
            let _working = working;
            let event = match identity.run(command).await {
                Ok(event) => event,
                Err(error) => IdentityEvent::Failed(error),
            };
            let _ = events.send(Event::Identity(event));
        });
    }

    async fn run(&self, command: IdentityCommand) -> Result<IdentityEvent, Error> {
        match command {
            IdentityCommand::Load => {
                self.restore().await;
                Ok(IdentityEvent::Server(self.server()))
            }
            IdentityCommand::Enter(address) => self.enter(&address).await,
            IdentityCommand::Accept => self.accept().await,
            IdentityCommand::Disconnect => {
                account_data::write(&self.client, CONSENT_EVENT, &json!({}), CONNECT_ACTION)
                    .await?;
                let none = json!({ "base_url": null });
                account_data::write(&self.client, SERVER_EVENT, &none, CONNECT_ACTION).await?;
                *self.lock() = State::default();
                Ok(IdentityEvent::Server(IdentityServer::default()))
            }
            IdentityCommand::InviteEmail { room_id, email } => {
                let email = email.trim();
                self.invite(&room_id, Medium::Email, email.to_owned())
                    .await?;
                Ok(IdentityEvent::EmailInvited {
                    email: email.into(),
                    room_id,
                })
            }
            IdentityCommand::InvitePhone { room_id, phone } => {
                let number = phone_number(&phone).ok_or(Error::Refused {
                    action: INVITE_ACTION,
                    reason: "Enter the whole number with its country code, like +32 470 12 34 56.",
                })?;
                self.invite(&room_id, Medium::Msisdn, number.clone())
                    .await?;
                Ok(IdentityEvent::PhoneInvited {
                    phone: format!("+{number}").into(),
                    room_id,
                })
            }
            IdentityCommand::Publish(contact) => self.publish_email(contact).await,
            IdentityCommand::PublishPhone { contact, country } => {
                self.publish_phone(contact, &country).await
            }
            IdentityCommand::Unpublish(contact) => {
                let server = self.credentials(BIND_ACTION).await?;
                let mut request =
                    unbind_3pid::v3::Request::new(medium(&contact), contact.address.to_string());
                request.id_server = Some(server.id_server);
                self.client
                    .send(request)
                    .await
                    .map_err(|error| Error::matrix(BIND_ACTION)(&error))?;
                Ok(IdentityEvent::Unpublished(contact))
            }
        }
    }

    async fn restore(&self) {
        if self.lock().server.address.is_some() {
            return;
        }
        let saved = account_data::read(&self.client, CONSENT_EVENT).await;
        let address = saved.and_then(|saved| Some(Arc::from(saved.get("base_url")?.as_str()?)));
        if address.is_some() {
            self.lock().server = IdentityServer {
                address,
                policies: Vec::new(),
                accepted: true,
            };
        }
    }

    async fn enter(&self, address: &str) -> Result<IdentityEvent, Error> {
        let refused = || Error::Refused {
            action: CONNECT_ACTION,
            reason: NOT_A_SERVER,
        };
        let base = parse_address(address).ok_or_else(refused)?;
        self.http()
            .get(format!("{base}{API}"))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|_| refused())?;
        let terms = match self.http().get(format!("{base}{API}/terms")).send().await {
            Ok(response) if response.status().is_success() => {
                let body = response.text().await.unwrap_or_default();
                serde_json::from_str::<Value>(&body).ok()
            }
            _ => None,
        };
        let server = IdentityServer {
            address: Some(base.as_str().into()),
            policies: policies(terms.as_ref()),
            accepted: false,
        };
        *self.lock() = State {
            server: server.clone(),
            token: None,
        };
        Ok(IdentityEvent::Server(server))
    }

    async fn accept(&self) -> Result<IdentityEvent, Error> {
        let server = self.server();
        let Some(address) = server.address.clone() else {
            return Err(Error::Refused {
                action: CONNECT_ACTION,
                reason: NO_SERVER,
            });
        };
        let token = self.register(&address, CONNECT_ACTION).await?;
        let urls: Vec<&str> = server.policies.iter().map(|policy| &*policy.url).collect();
        if !urls.is_empty() {
            let accepted = json!({ "user_accepts": urls });
            self.post(&address, "terms", Some(&token), &accepted, CONNECT_ACTION)
                .await?;
            let mut known = account_data::read(&self.client, TERMS_EVENT)
                .await
                .and_then(|known| {
                    serde_json::from_value::<Vec<String>>(known.get("accepted")?.clone()).ok()
                })
                .unwrap_or_default();
            for url in urls {
                if !known.iter().any(|known| known == url) {
                    known.push(url.to_owned());
                }
            }
            let terms = json!({ "accepted": known });
            account_data::write(&self.client, TERMS_EVENT, &terms, CONNECT_ACTION).await?;
        }
        let choice = json!({ "base_url": &*address });
        account_data::write(&self.client, CONSENT_EVENT, &choice, CONNECT_ACTION).await?;
        account_data::write(&self.client, SERVER_EVENT, &choice, CONNECT_ACTION).await?;
        let mut state = self.lock();
        state.server.accepted = true;
        state.token = Some(token);
        Ok(IdentityEvent::Server(state.server.clone()))
    }

    async fn invite(&self, room_id: &str, medium: Medium, address: String) -> Result<(), Error> {
        let server = self.credentials(INVITE_ACTION).await?;
        let room = RoomId::parse(room_id).map_err(|error| Error::matrix(INVITE_ACTION)(&error))?;
        let recipient =
            invite_user::v3::InvitationRecipient::ThirdPartyId(Invite3pid::from(Invite3pidInit {
                id_server: server.id_server,
                id_access_token: server.id_access_token,
                medium,
                address,
            }));
        self.client
            .send(invite_user::v3::Request::new(room, recipient))
            .await
            .map(drop)
            .map_err(|error| Error::matrix(INVITE_ACTION)(&error))
    }

    async fn publish_email(&self, contact: Contact) -> Result<IdentityEvent, Error> {
        let server = self.credentials(BIND_ACTION).await?;
        let address = self.server().address.unwrap_or_default();
        let secret: OwnedClientSecret = matrix_sdk::ruma::ClientSecret::new();
        let sent = self
            .post(
                &address,
                "validate/email/requestToken",
                Some(&server.id_access_token),
                &json!({
                    "client_secret": secret,
                    "email": &*contact.address,
                    "send_attempt": 1,
                }),
                BIND_ACTION,
            )
            .await?;
        let session = session(&sent)?;
        self.auth
            .confirm_email(BIND_ACTION, contact.address.clone())
            .await?;
        self.bind(contact, server, secret, session).await
    }

    async fn publish_phone(&self, contact: Contact, country: &str) -> Result<IdentityEvent, Error> {
        let country = country_code(country).ok_or(Error::Refused {
            action: BIND_ACTION,
            reason: "Enter the two letter code of the country, like BE.",
        })?;
        let server = self.credentials(BIND_ACTION).await?;
        let address = self.server().address.unwrap_or_default();
        let secret: OwnedClientSecret = matrix_sdk::ruma::ClientSecret::new();
        let number: Arc<str> = format!("+{}", contact.address.trim_start_matches('+')).into();
        let sent = self
            .post(
                &address,
                "validate/msisdn/requestToken",
                Some(&server.id_access_token),
                &json!({
                    "client_secret": secret,
                    "country": country,
                    "phone_number": &*number,
                    "send_attempt": 1,
                }),
                BIND_ACTION,
            )
            .await?;
        let session = session(&sent)?;
        let code = self.auth.ask_code(BIND_ACTION, number).await?;
        let checked = self
            .post(
                &address,
                "validate/msisdn/submitToken",
                Some(&server.id_access_token),
                &json!({
                    "sid": session,
                    "client_secret": secret,
                    "token": code.trim(),
                }),
                BIND_ACTION,
            )
            .await?;
        if checked.get("success") != Some(&Value::Bool(true)) {
            return Err(Error::Refused {
                action: BIND_ACTION,
                reason: WRONG_CODE,
            });
        }
        self.bind(contact, server, secret, session).await
    }

    async fn bind(
        &self,
        contact: Contact,
        server: IdentityServerInfo,
        secret: OwnedClientSecret,
        session: OwnedSessionId,
    ) -> Result<IdentityEvent, Error> {
        self.client
            .send(bind_3pid::v3::Request::new(secret, server, session))
            .await
            .map_err(|error| Error::matrix(BIND_ACTION)(&error))?;
        Ok(IdentityEvent::Published(contact))
    }

    async fn credentials(&self, action: &'static str) -> Result<IdentityServerInfo, Error> {
        self.restore().await;
        let server = self.server();
        let Some(address) = server.address.filter(|_| server.accepted) else {
            return Err(Error::Refused {
                action,
                reason: NO_SERVER,
            });
        };
        let known = self.lock().token.clone();
        let token = match known {
            Some(token) => token,
            None => {
                let token = self.register(&address, action).await?;
                self.lock().token = Some(token.clone());
                token
            }
        };
        let host = Url::parse(&address)
            .ok()
            .and_then(|url| {
                let host = url.host_str()?.to_owned();
                Some(match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host,
                })
            })
            .ok_or_else(|| Error::text(action, NOT_A_SERVER))?;
        Ok(IdentityServerInfo::new(host, token))
    }

    async fn register(&self, address: &str, action: &'static str) -> Result<String, Error> {
        let proof = self
            .client
            .account()
            .request_openid_token()
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
        let body = json!({
            "access_token": proof.access_token,
            "token_type": proof.token_type,
            "matrix_server_name": proof.matrix_server_name,
            "expires_in": proof.expires_in.as_secs(),
        });
        let registered = self
            .post(address, "account/register", None, &body, action)
            .await?;
        registered
            .get("token")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| Error::text(action, "the identity server sent no token"))
    }

    async fn post(
        &self,
        address: &str,
        path: &str,
        token: Option<&str>,
        body: &Value,
        action: &'static str,
    ) -> Result<Value, Error> {
        let mut request = self
            .http()
            .post(format!("{address}{API}/{path}"))
            .header("Content-Type", "application/json")
            .body(body.to_string());
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| Error::matrix(action)(&error))?;
        let status = response.status();
        let answer = response
            .text()
            .await
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(answer);
        }
        let reason = answer.get("error").and_then(Value::as_str);
        Err(Error::text(
            action,
            reason.unwrap_or("the identity server refused it"),
        ))
    }

    fn http(&self) -> &reqwest::Client {
        self.client.http_client().raw()
    }

    fn server(&self) -> IdentityServer {
        self.lock().server.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("identity lock is not poisoned")
    }
}

fn session(sent: &Value) -> Result<OwnedSessionId, Error> {
    sent.get("sid")
        .and_then(Value::as_str)
        .and_then(|sid| SessionId::parse(sid).ok())
        .ok_or_else(|| Error::text(BIND_ACTION, "the identity server sent no session"))
}

fn country_code(text: &str) -> Option<String> {
    let code = text.trim().to_uppercase();
    (code.len() == 2 && code.bytes().all(|letter| letter.is_ascii_uppercase())).then_some(code)
}

fn medium(contact: &Contact) -> Medium {
    match contact.kind {
        ContactKind::Email => Medium::Email,
        ContactKind::Phone => Medium::Msisdn,
    }
}

fn parse_address(address: &str) -> Option<Url> {
    let address = address.trim();
    let full = if address.contains("://") {
        address.to_owned()
    } else {
        format!("https://{address}")
    };
    let mut url = Url::parse(&full).ok()?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    if url.scheme() != "https" && !local {
        return None;
    }
    url.host_str()?;
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    Some(url)
}

pub fn phone_number(text: &str) -> Option<String> {
    let text = text.trim();
    let number = text.strip_prefix('+').or_else(|| text.strip_prefix("00"))?;
    if !number
        .chars()
        .all(|letter| letter.is_ascii_digit() || " -./()".contains(letter))
    {
        return None;
    }
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    (SHORTEST_PHONE..=LONGEST_PHONE)
        .contains(&digits.len())
        .then_some(digits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_numbers_need_their_country_code() {
        assert_eq!(
            phone_number(" +32 470 12.34-56 ").as_deref(),
            Some("32470123456")
        );
        assert_eq!(
            phone_number("0032470123456").as_deref(),
            Some("32470123456")
        );
        for text in [
            "0470123456",
            "+32",
            "+32 call me",
            "+1234567890123456",
            "bob",
        ] {
            assert_eq!(phone_number(text), None, "{text}");
        }
    }

    #[test]
    fn country_codes_have_two_letters() {
        assert_eq!(country_code(" be ").as_deref(), Some("BE"));
        assert_eq!(country_code("BEL"), None);
        assert_eq!(country_code("32"), None);
        assert_eq!(country_code(""), None);
    }

    #[test]
    fn identity_servers_are_reached_over_https_only() {
        let parsed = |address| parse_address(address).map(|url| url.to_string());
        assert_eq!(
            parsed(" id.example.org "),
            Some("https://id.example.org/".into())
        );
        assert_eq!(
            parsed("https://id.example.org/path?x=1"),
            Some("https://id.example.org/".into())
        );
        assert_eq!(parsed("http://id.example.org"), None);
        assert_eq!(
            parsed("http://localhost:8090"),
            Some("http://localhost:8090/".into())
        );
        assert_eq!(parsed(""), None);
    }
}
