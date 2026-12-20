use std::net::IpAddr;

use matrix_sdk::{
    reqwest::Url,
    ruma::{ServerName, UserId},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::legacy::is_public;

pub(crate) const LIVEKIT_TYPE: &str = "m.livekit";
const LEGACY_LIVEKIT_TYPE: &str = "livekit";
const LONGEST_ADDRESS: usize = 512;

// A LiveKit server, and who gives out the tokens for it: a homeserver for `url`, a separate
// service for `service_url`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Transport {
    pub url: Option<String>,
    pub service_url: Option<String>,
    pub server_name: String,
}

#[derive(Deserialize)]
struct Published {
    #[serde(rename = "type")]
    kind: String,
    url: Option<String>,
    livekit_service_url: Option<String>,
    server_name: Option<String>,
}

impl Transport {
    pub fn published(list: &Value, sender: &str) -> Option<Self> {
        let home = UserId::parse(sender).ok()?.server_name().to_string();
        let found: Vec<(bool, Self)> = list
            .as_array()?
            .iter()
            .filter_map(|entry| Published::deserialize(entry).ok())
            .filter(|entry| [LIVEKIT_TYPE, LEGACY_LIVEKIT_TYPE].contains(&entry.kind.as_str()))
            .filter_map(|entry| {
                let server_name = match entry.server_name {
                    Some(name) => ServerName::parse(name).ok()?.to_string(),
                    None => home.clone(),
                };
                let transport = Self {
                    url: entry.url.filter(|url| is_address(url, ["wss", "ws"])),
                    service_url: entry
                        .livekit_service_url
                        .filter(|url| is_address(url, ["https", "http"])),
                    server_name,
                };
                let usable = transport.url.is_some() || transport.service_url.is_some();
                usable.then_some((entry.kind == LIVEKIT_TYPE, transport))
            })
            .collect();
        let (_, first) = found.iter().find(|(new, _)| *new).or(found.first())?;
        let service_url = found
            .iter()
            .filter(|(_, other)| other.url == first.url && other.server_name == first.server_name)
            .find_map(|(_, other)| other.service_url.clone());
        Some(Self {
            service_url,
            ..first.clone()
        })
    }

    pub fn content(&self, kind: &str, sender: &str) -> Value {
        let mut content = json!({ "type": kind });
        if let Some(url) = &self.url {
            content["url"] = url.as_str().into();
            if UserId::parse(sender).is_ok_and(|id| id.server_name().as_str() != self.server_name) {
                content["server_name"] = self.server_name.as_str().into();
            }
        }
        if let Some(url) = &self.service_url {
            content["livekit_service_url"] = url.as_str().into();
        }
        content
    }

    pub fn old_content(&self, sender: &str) -> Value {
        self.content(LEGACY_LIVEKIT_TYPE, sender)
    }

    pub fn new_content(&self, sender: &str) -> Value {
        self.content(LIVEKIT_TYPE, sender)
    }

    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        [&self.url, &self.service_url]
            .into_iter()
            .flatten()
            .map(String::as_str)
    }

    pub fn names(&self, address: &str) -> bool {
        self.addresses().any(|known| known == address)
    }

    // Who says where a server is can be wrong about the rest, so the address alone names it.
    pub fn address(&self) -> Option<&str> {
        self.addresses().next()
    }
}

pub(crate) fn is_address(address: &str, schemes: [&str; 2]) -> bool {
    address.len() <= LONGEST_ADDRESS
        && Url::parse(address).is_ok_and(|url| {
            schemes.contains(&url.scheme())
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

pub(crate) fn is_open(address: &str) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.trim_matches(['[', ']']);
    let reachable = match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) => is_public(address),
        Ok(IpAddr::V6(address)) => match address.to_ipv4_mapped() {
            Some(address) => is_public(address),
            None => {
                !(address.is_loopback()
                    || address.is_unspecified()
                    || address.is_unique_local()
                    || address.is_unicast_link_local()
                    || address.is_multicast())
            }
        },
        Err(_) => host != "localhost" && !host.ends_with(".localhost"),
    };
    reachable && ["wss", "https"].contains(&url.scheme())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOB: &str = "@bob:b.example";

    fn published(list: Value) -> Option<Transport> {
        Transport::published(&list, BOB)
    }

    #[test]
    fn a_published_server_is_read_back_the_same() {
        let own = Transport {
            url: Some("wss://sfu.b.example".into()),
            service_url: Some("https://jwt.b.example".into()),
            server_name: "b.example".into(),
        };
        let foreign = Transport {
            server_name: "a.example".into(),
            ..own.clone()
        };
        for transport in [own, foreign] {
            for content in [transport.old_content(BOB), transport.new_content(BOB)] {
                assert_eq!(published(json!([content])), Some(transport.clone()));
            }
        }
    }

    #[test]
    fn the_new_entry_wins_and_keeps_the_service_of_the_old_one() {
        let url = "wss://sfu.b.example";
        let found = published(json!([
            { "type": "other" },
            "broken",
            { "type": "livekit", "url": url, "livekit_service_url": "https://jwt.b.example" },
            { "type": "m.livekit", "url": url },
        ]))
        .unwrap();
        assert_eq!(found.url.as_deref(), Some(url));
        assert_eq!(found.service_url.as_deref(), Some("https://jwt.b.example"));
    }

    #[test]
    fn broken_addresses_are_no_servers() {
        for url in ["https://sfu", "wss://me:secret@sfu", "file:///etc", "wss:"] {
            assert_eq!(published(json!([{ "type": "livekit", "url": url }])), None);
        }
        let long = format!("wss://sfu/{}", "a".repeat(LONGEST_ADDRESS));
        assert_eq!(published(json!([{ "type": "livekit", "url": long }])), None);
        assert_eq!(published(json!("wss://sfu")), None);
    }

    #[test]
    fn foreign_addresses_stay_out_of_the_local_network() {
        for address in [
            "wss://sfu.example",
            "https://9.9.9.9/",
            "wss://[2620:fe::9]",
        ] {
            assert!(is_open(address), "{address}");
        }
        for address in [
            "ws://sfu.example",
            "wss://localhost",
            "wss://127.0.0.1",
            "wss://192.168.1.4:7880",
            "https://[::1]",
            "https://[fd00::1]",
            "https://[::ffff:10.0.0.1]",
            "https://2130706433/",
        ] {
            assert!(!is_open(address), "{address}");
        }
    }
}
