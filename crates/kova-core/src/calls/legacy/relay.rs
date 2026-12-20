use std::fmt;

use livekit::webrtc::peer_connection_factory::IceServer;
use matrix_sdk::{
    Client, HttpError,
    ruma::api::{client::voip::get_turn_server_info, error::FromHttpResponseError},
};
use serde::{Deserialize, Serialize};

use crate::clock::now_ms;

const RELAY_SCHEMES: [&str; 2] = ["turn:", "turns:"];
const ADDRESS_SCHEME: &str = "stun:";
const MOST_URIS: usize = 8;
const LONGEST_URI: usize = 256;
const LONGEST_SECRET: usize = 512;
const LONGEST_LOAN_SECONDS: u64 = 25 * 60 * 60;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Login {
    uris: Vec<String>,
    username: String,
    password: String,
}

impl fmt::Debug for Login {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Login")
    }
}

impl Login {
    fn new(server: &IceServer, now_seconds: u64) -> Option<Self> {
        let left = expires_at(&server.username)?.checked_sub(now_seconds)?;
        if left == 0 || left > LONGEST_LOAN_SECONDS {
            return None;
        }
        Self {
            uris: server.urls.clone(),
            username: server.username.clone(),
            password: server.password.clone(),
        }
        .checked()
    }

    fn checked(mut self) -> Option<Self> {
        self.uris.retain(|uri| is_allowed(uri));
        self.uris.truncate(MOST_URIS);
        let fits = |secret: &str| !secret.is_empty() && secret.len() <= LONGEST_SECRET;
        let usable = has_relay(&self.uris) && fits(&self.username) && fits(&self.password);
        usable.then_some(self)
    }
}

// Servers with a shared secret name the second a login ends in front of the user name.
// A login without it could be a fixed password, which never leaves this device.
fn expires_at(username: &str) -> Option<u64> {
    let (seconds, _) = username.split_once(':').unwrap_or((username, ""));
    seconds.parse().ok()
}

fn is_allowed(uri: &str) -> bool {
    let known = RELAY_SCHEMES
        .iter()
        .chain([&ADDRESS_SCHEME])
        .find_map(|scheme| uri.strip_prefix(scheme));
    uri.len() <= LONGEST_URI
        && known.is_some_and(|server| {
            !server.is_empty()
                && server
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || ".-_:[]?=".contains(letter))
        })
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Note {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wanted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<Login>,
}

// Both sides of an encrypted call say if they need a relay. The one that has one lends its
// temporary login once the call is answered.
pub(crate) struct Relays {
    servers: Vec<IceServer>,
    encrypted: bool,
    hides: bool,
    borrowed: bool,
}

impl Relays {
    pub fn new(servers: Vec<IceServer>, encrypted: bool, hides: bool) -> Self {
        Self {
            servers,
            encrypted,
            hides,
            borrowed: false,
        }
    }

    pub fn servers(&self) -> &[IceServer] {
        &self.servers
    }

    pub fn any(&self) -> bool {
        offers_hiding(&self.servers)
    }

    pub fn hides(&self) -> bool {
        self.hides
    }

    pub fn can_hide(&self) -> bool {
        !self.hides || self.any()
    }

    // Whoever runs a lent relay sees the address, so it is no way to hide it.
    fn may_borrow(&self) -> bool {
        self.encrypted && !self.hides && !self.any()
    }

    pub fn note(&self, theirs: &Note) -> Note {
        let lends = self.encrypted && !self.borrowed && theirs.wanted;
        let now = now_ms() / 1000;
        Note {
            wanted: self.may_borrow(),
            login: self
                .servers
                .iter()
                .filter(|_| lends)
                .find_map(|server| Login::new(server, now)),
        }
    }

    pub fn borrow(&mut self, note: Note) -> bool {
        let Some(login) = note.login.filter(|_| self.may_borrow()) else {
            return false;
        };
        let Some(login) = login.checked() else {
            return false;
        };
        self.borrowed = true;
        self.servers.push(IceServer {
            urls: login.uris,
            username: login.username,
            password: login.password,
        });
        true
    }
}

pub(crate) async fn offers_relay(client: &Client) -> Option<bool> {
    let request = get_turn_server_info::v3::Request::new();
    match client.send(request).await {
        Ok(servers) => Some(has_relay(&servers.uris)),
        Err(HttpError::Api(error))
            if matches!(*error, FromHttpResponseError::Deserialization(_)) =>
        {
            Some(false)
        }
        Err(error) if error.as_client_api_error().is_some_and(is_unsupported) => Some(false),
        Err(_) => None,
    }
}

fn is_unsupported(error: &matrix_sdk::ruma::api::error::Error) -> bool {
    matches!(error.status_code.as_u16(), 400..=499) && error.status_code.as_u16() != 429
}

pub(crate) fn offers_hiding(servers: &[IceServer]) -> bool {
    servers.iter().any(|server| has_relay(&server.urls))
}

fn has_relay(urls: &[String]) -> bool {
    urls.iter()
        .any(|url| RELAY_SCHEMES.iter().any(|scheme| url.starts_with(scheme)))
}

pub(crate) async fn ice_servers(client: &Client) -> Vec<IceServer> {
    let request = get_turn_server_info::v3::Request::new();
    match client.send(request).await {
        Ok(servers) if !servers.uris.is_empty() => vec![IceServer {
            urls: servers.uris,
            username: servers.username,
            password: servers.password,
        }],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(username: String) -> IceServer {
        IceServer {
            urls: vec!["turn:relay.example.org?transport=udp".into()],
            username,
            password: "secret".into(),
        }
    }

    fn lasting(seconds: u64) -> Vec<IceServer> {
        vec![server(format!(
            "{}:@me:localhost",
            now_ms() / 1000 + seconds
        ))]
    }

    const WANTED: Note = Note {
        wanted: true,
        login: None,
    };

    #[test]
    fn only_turn_servers_count_as_a_relay() {
        let urls = |url: &str| [url.to_owned()];
        assert!(has_relay(&urls("turns:relay.example.org:5349")));
        assert!(!has_relay(&urls("stun:relay.example.org")));
        assert!(!has_relay(&[]));
    }

    #[test]
    fn only_a_temporary_login_is_lent_and_only_when_asked_in_an_encrypted_room() {
        let note =
            |servers, encrypted, theirs: &Note| Relays::new(servers, encrypted, false).note(theirs);
        let lent = note(lasting(3600), true, &WANTED);
        assert!(lent.login.is_some() && !lent.wanted);
        assert!(note(lasting(3600), true, &Note::default()).login.is_none());
        assert!(note(lasting(3600), false, &WANTED).login.is_none());
        assert!(note(lasting(0), true, &WANTED).login.is_none());
        assert!(note(lasting(90 * 24 * 3600), true, &WANTED).login.is_none());
        assert!(
            note(vec![server("kova".into())], true, &WANTED)
                .login
                .is_none()
        );
        assert!(!format!("{lent:?}").contains("secret"));
    }

    #[test]
    fn a_relay_is_borrowed_once_and_never_lent_on() {
        let note = Relays::new(lasting(3600), true, false).note(&WANTED);
        let mut relays = Relays::new(Vec::new(), true, false);
        assert!(relays.note(&Note::default()).wanted);
        assert!(relays.borrow(note.clone()) && relays.any());
        assert!(!relays.borrow(note.clone()));
        assert_eq!(relays.note(&WANTED), Note::default());
        assert!(!Relays::new(Vec::new(), false, false).borrow(note.clone()));
        assert!(!Relays::new(lasting(3600), true, false).borrow(note));
    }

    #[test]
    fn who_hides_the_address_only_uses_the_own_relay() {
        let note = Relays::new(lasting(3600), true, false).note(&WANTED);
        let mut without = Relays::new(Vec::new(), true, true);
        assert!(!without.can_hide());
        assert_eq!(without.note(&WANTED), Note::default());
        assert!(!without.borrow(note) && !without.any());
        let with = Relays::new(lasting(3600), true, true);
        assert!(with.can_hide() && with.note(&WANTED).login.is_some());
    }

    #[test]
    fn a_login_from_the_other_side_is_checked() {
        let login = |uris: &[&str], password: &str| Login {
            uris: uris.iter().map(|uri| (*uri).to_owned()).collect(),
            username: "1:a".into(),
            password: password.into(),
        };
        let mixed = login(
            &[
                "http://a",
                "turn:a b",
                "turn:",
                "stun:a",
                "turns:[::1]:5349",
            ],
            "p",
        );
        assert_eq!(
            mixed.checked().unwrap().uris,
            ["stun:a", "turns:[::1]:5349"]
        );
        let many = ["turn:a"; MOST_URIS + 1];
        assert_eq!(login(&many, "p").checked().unwrap().uris.len(), MOST_URIS);
        assert!(login(&["stun:a"], "p").checked().is_none());
        assert!(login(&["turn:a"], "").checked().is_none());
        assert!(
            login(&["turn:a"], &"p".repeat(LONGEST_SECRET + 1))
                .checked()
                .is_none()
        );
        let long = format!("turn:{}", "a".repeat(LONGEST_URI));
        assert!(login(&[&long], "p").checked().is_none());
    }
}
