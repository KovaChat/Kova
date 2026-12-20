use std::time::Duration;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use matrix_sdk::{
    Client, Room,
    reqwest::{self, redirect::Policy},
    ruma::{
        ServerName,
        api::client::{account::request_openid_token, rtc::transports},
    },
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::{
    membership::{SLOT_ID, member_id},
    transport::{Transport, is_address, is_open},
};
use crate::Error;

const ACTION: &str = "join the call";
const TOKEN_PATH: &str = "sfu/get";
const LARGEST_ANSWER: usize = 64 * 1024;
const SERVICE_PATIENCE: Duration = Duration::from_secs(10);
const TOKEN_PATIENCE: Duration = Duration::from_secs(15);
const NO_ANSWER: &str = "The call server doesn't answer. Try again later.";
const NO_SERVER: &str = "Your homeserver has no call server. Its admin can add one.";
const NOT_LET_IN: &str = "The call server doesn't let people from your homeserver in.";
const CANT_SPEAK: &str = "The call server doesn't let people from your homeserver speak.";

pub(crate) struct Access {
    pub transport: Transport,
    pub url: String,
    pub jwt: String,
    pub identity: String,
    pub may_speak: bool,
}

#[derive(Clone)]
pub(crate) struct CallServers {
    room: Room,
    user_id: String,
    device_id: String,
    own: Option<Transport>,
}

#[derive(Deserialize)]
struct ServiceAnswer {
    url: String,
    jwt: String,
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    #[serde(default)]
    video: Grants,
}

#[derive(Default, Deserialize)]
struct Grants {
    #[serde(default, rename = "canPublish")]
    can_publish: Option<bool>,
}

impl CallServers {
    pub async fn find(room: &Room) -> Result<Self, Error> {
        let client = room.client();
        let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
            return Err(Error::text(ACTION, "the session has no device"));
        };
        // The SDK only knows the older endpoint and the well-known file.
        let offered = match client.send(transports::v1::Request::new()).await {
            Ok(response) => response.transports,
            Err(_) => client
                .discover_rtc_transports()
                .await
                .map_err(|error| Error::matrix(ACTION)(&error))?
                .unwrap_or_default(),
        };
        let offered = serde_json::to_value(offered).unwrap_or_default();
        Ok(Self {
            own: Transport::published(&offered, user_id.as_str()),
            user_id: user_id.to_string(),
            device_id: device_id.to_string(),
            room: room.clone(),
        })
    }

    // The server of the oldest member comes first, so that everybody meets on as few servers as
    // possible. In a direct message only a server where we also hear the other person counts.
    pub async fn choose(&self, members: &[Transport], direct: bool) -> Result<Access, Error> {
        let mut refused = None;
        let mut tried: Vec<&Transport> = Vec::new();
        let rest = members.iter().skip(1);
        for transport in members.iter().take(1).chain(&self.own).chain(rest) {
            if tried.contains(&transport) {
                continue;
            }
            tried.push(transport);
            match self.access(transport).await {
                Ok(access) if access.may_speak => return Ok(access),
                Ok(_) => refused = refused.or(Some(refusal(CANT_SPEAK))),
                Err(error) if direct && tried.len() == 1 => return Err(error),
                Err(error) => refused = refused.or(Some(error)),
            }
        }
        Err(refused.unwrap_or_else(|| refusal(NO_SERVER)))
    }

    pub async fn access(&self, transport: &Transport) -> Result<Access, Error> {
        if !transport
            .addresses()
            .all(|address| self.is_allowed(address))
        {
            return Err(refusal(NOT_LET_IN));
        }
        let token = timeout(TOKEN_PATIENCE, self.token(transport)).await;
        let (url, jwt) = token.unwrap_or_else(|_| Err(refusal(NO_ANSWER)))?;
        let Some(claims) = claims(&jwt) else {
            return Err(Error::text(
                ACTION,
                "the call server gave an unreadable token",
            ));
        };
        Ok(Access {
            transport: transport.clone(),
            url,
            jwt,
            identity: claims.sub,
            may_speak: claims.video.can_publish.unwrap_or(true),
        })
    }

    async fn token(&self, transport: &Transport) -> Result<(String, String), Error> {
        match (&transport.url, &transport.service_url) {
            (Some(url), service) => match (self.homeserver_token(transport, url).await, service) {
                (Ok(jwt), _) => Ok((url.clone(), jwt)),
                (Err(_), Some(service)) => self.service_token(service).await,
                (Err(error), None) => Err(error),
            },
            (None, Some(service)) => self.service_token(service).await,
            (None, None) => Err(refusal(NO_SERVER)),
        }
    }

    fn member(&self) -> String {
        member_id(&self.user_id, &self.device_id)
    }

    fn is_own(&self, transport: &Transport) -> bool {
        self.user_id
            .split_once(':')
            .is_some_and(|(_, home)| home == transport.server_name)
    }

    // Addresses from other people must not lead into the local network.
    fn is_allowed(&self, address: &str) -> bool {
        let own = self.own.as_ref().is_some_and(|own| own.names(address));
        own || is_local(&self.room.client()) || is_open(address)
    }

    async fn homeserver_token(&self, transport: &Transport, url: &str) -> Result<String, Error> {
        let own = self.is_own(transport);
        let server_name = match own {
            true => None,
            false => ServerName::parse(&transport.server_name).ok(),
        };
        self.room
            .client()
            .rtc_livekit_get_token(
                url.to_owned(),
                self.room.room_id().to_owned(),
                SLOT_ID.to_owned(),
                self.member(),
                server_name,
            )
            .await
            .map(|response| response.jwt)
            .map_err(|error| match own {
                true => Error::matrix(ACTION)(&error),
                false => refusal(NOT_LET_IN),
            })
    }

    async fn service_token(&self, service: &str) -> Result<(String, String), Error> {
        let client = self.room.client();
        let user_id = client.user_id().expect("session is logged in").to_owned();
        let proof = client
            .send(request_openid_token::v3::Request::new(user_id))
            .await
            .map_err(|error| Error::matrix(ACTION)(&error))?;
        let proof = json!({
            "access_token": proof.access_token,
            "token_type": "Bearer",
            "matrix_server_name": proof.matrix_server_name,
            "expires_in": proof.expires_in.as_secs(),
        });
        let request = json!({
            "room": self.room.room_id(),
            "openid_token": proof,
            "device_id": self.device_id,
        });
        let answer = ask(service, &request)
            .await
            .filter(|answer| is_address(&answer.url, ["wss", "ws"]))
            .ok_or_else(|| refusal(NOT_LET_IN))?;
        let own = self.own.as_ref().is_some_and(|own| own.names(service));
        if !own && !self.is_allowed(&answer.url) {
            return Err(refusal(NOT_LET_IN));
        }
        Ok((answer.url, answer.jwt))
    }
}

async fn ask(service: &str, body: &Value) -> Option<ServiceAnswer> {
    let http = reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(SERVICE_PATIENCE)
        .build()
        .ok()?;
    let mut response = http
        .post(format!("{}/{TOKEN_PATH}", service.trim_end_matches('/')))
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > LARGEST_ANSWER {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok()
}

fn claims(jwt: &str) -> Option<Claims> {
    let payload = jwt.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()
}

fn refusal(reason: &'static str) -> Error {
    Error::Refused {
        action: ACTION,
        reason,
    }
}

fn is_local(client: &Client) -> bool {
    client.homeserver().scheme() == "http"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_says_who_we_are_and_if_we_may_speak() {
        let token = |claims: Value| format!("e30.{}.x", URL_SAFE_NO_PAD.encode(claims.to_string()));
        let read = claims(&token(
            json!({ "sub": "me", "video": { "canPublish": false } }),
        ))
        .unwrap();
        assert_eq!(read.sub, "me");
        assert_eq!(read.video.can_publish, Some(false));
        assert!(claims(&token(json!({ "sub": "me" }))).is_some());
        assert!(claims("nonsense").is_none());
    }
}
