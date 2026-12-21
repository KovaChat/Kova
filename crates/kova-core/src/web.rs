use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::OnceLock,
    time::Duration,
};

use matrix_sdk::reqwest::{
    Client, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};

const HTTPS: &str = "https";
const MAX_REDIRECTS: usize = 5;
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const READ_PATIENCE: Duration = Duration::from_secs(30);
const AGENT: &str = concat!("Kova/", env!("CARGO_PKG_VERSION"));
const LOCAL_NAMES: [&str; 5] = ["localhost", "local", "internal", "lan", "home.arpa"];

static CLIENT: OnceLock<Option<Client>> = OnceLock::new();

pub(crate) fn client() -> Option<&'static Client> {
    CLIENT.get_or_init(build).as_ref()
}

fn build() -> Option<Client> {
    Client::builder()
        .user_agent(AGENT)
        .https_only(true)
        .connect_timeout(CONNECT_PATIENCE)
        .read_timeout(READ_PATIENCE)
        .dns_resolver(PublicAddresses)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || !is_public(attempt.url()) {
                attempt.error(io::Error::other("this redirect is not allowed"))
            } else {
                attempt.follow()
            }
        }))
        .build()
        .ok()
}

pub(crate) fn public_url(url: &str) -> Option<Url> {
    Url::parse(url).ok().filter(is_public)
}

fn is_public(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let plain = url.scheme() == HTTPS && url.username().is_empty() && url.password().is_none();
    let address = host.trim_start_matches('[').trim_end_matches(']').parse();
    plain
        && match address {
            Ok(address) => is_public_address(address),
            Err(_) => is_public_name(host.trim_end_matches('.')),
        }
}

fn is_public_name(host: &str) -> bool {
    host.contains('.')
        && !LOCAL_NAMES.iter().any(|name| {
            host.strip_suffix(name)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
}

fn is_public_address(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    let reserved = matches!(
        (first, second, third),
        (0 | 240.., ..) | (100, 64..=127, _) | (192, 0, 0) | (192, 88, 99) | (198, 18 | 19, _)
    );
    !(reserved
        || address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_multicast()
        || address.is_documentation())
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let segments = address.segments();
    let embedded = || {
        let [.., high, low] = segments;
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    match segments {
        [0, 0, 0, 0, 0, 0xffff, ..] | [0x64, 0xff9b, 0, 0, 0, 0, ..] => is_public_v4(embedded()),
        [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] => false,
        [first, ..] => first & 0xe000 == 0x2000,
    }
}

struct PublicAddresses;

impl Resolve for PublicAddresses {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public_address(address.ip()))
                .collect();
            if found.is_empty() {
                return Err(io::Error::other("this name has no public address").into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_https_addresses_are_allowed() {
        for url in [
            "https://example.org/a.mp4",
            "https://1.1.1.1/a.mp4",
            "https://[2606:4700::1111]/a",
            "https://[64:ff9b::101:101]/a",
        ] {
            assert!(public_url(url).is_some(), "{url}");
        }
        for url in [
            "http://example.org/a.mp4",
            "file:///etc/passwd",
            "https://user@example.org/",
            "https://localhost/",
            "https://router/",
            "https://nas.local/",
            "https://nas.local./",
            "https://home.arpa/",
            "https://127.0.0.1/",
            "https://2130706433/",
            "https://0x7f.1/",
            "https://10.0.0.1/",
            "https://100.64.0.1/",
            "https://169.254.169.254/latest",
            "https://192.168.1.1/",
            "https://[::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[::127.0.0.1]/",
            "https://[64:ff9b::a00:1]/",
            "https://[2002:7f00:1::]/",
            "https://[fd00::1]/",
            "https://[fe80::1]/",
            "https:///x",
            "nonsense",
        ] {
            assert!(public_url(url).is_none(), "{url}");
        }
    }

    #[tokio::test]
    async fn names_of_this_device_are_not_resolved() {
        let name = "localhost".parse().unwrap();
        assert!(PublicAddresses.resolve(name).await.is_err());
    }
}
