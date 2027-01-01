#[cfg(not(target_family = "wasm"))]
mod native;

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::OnceLock,
};

use futures_util::{Stream, StreamExt};
use matrix_sdk::reqwest::{self, Client, Response, Url};
#[cfg(not(target_family = "wasm"))]
use native::build;

const HTTPS: &str = "https";
const LOCAL_NAMES: [&str; 5] = ["localhost", "local", "internal", "lan", "home.arpa"];

static CLIENT: OnceLock<Option<Client>> = OnceLock::new();

pub(crate) fn client() -> Option<&'static Client> {
    CLIENT.get_or_init(build).as_ref()
}

// The browser keeps pages away from the local network, and follows redirects itself.
#[cfg(target_family = "wasm")]
fn build() -> Option<Client> {
    Some(Client::new())
}

// The whole body, or nothing when it is larger than allowed.
pub(crate) async fn read_up_to(response: Response, limit: usize) -> Option<Vec<u8>> {
    let mut chunks = std::pin::pin!(chunks(response));
    let mut bytes = Vec::new();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.ok()?;
        if bytes.len() + chunk.as_ref().len() > limit {
            return None;
        }
        bytes.extend_from_slice(chunk.as_ref());
    }
    Some(bytes)
}

pub(crate) fn chunks(
    response: Response,
) -> impl Stream<Item = Result<impl AsRef<[u8]>, reqwest::Error>> {
    response.bytes_stream()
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
}
