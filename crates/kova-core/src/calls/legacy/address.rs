use std::net::Ipv4Addr;

use matrix_sdk::{Client, ruma::api::client::device::get_device};

const REFLEXIVE_PREFERENCE: u64 = 100 << 24;
const LOWER_PRIORITY: u64 = (1 << 24) - 1;

// The own homeserver sees the public address, so no other server has to be asked for it.
pub(super) async fn public_address(client: &Client) -> Option<Ipv4Addr> {
    let device_id = client.device_id()?.to_owned();
    let request = get_device::v3::Request::new(device_id);
    let seen = client.send(request).await.ok()?.device.last_seen_ip?;
    let seen = seen.trim_start_matches("::ffff:").parse().ok()?;
    is_public(seen).then_some(seen)
}

pub(crate) fn is_public(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    let carrier = first == 100 && (64..128).contains(&second);
    !(address.is_private()
        || carrier
        || address.is_loopback()
        || address.is_link_local()
        || address.is_unspecified()
        || address.is_broadcast()
        || address.is_multicast()
        || address.is_documentation())
}

// Most routers keep the port, so the same port on the public address often works. It also tells
// the relay of the other side which address to let through.
pub(super) fn behind_router(candidate: &str, public: Ipv4Addr) -> Option<String> {
    let mut fields: Vec<&str> = candidate.split_whitespace().collect();
    let [
        foundation,
        component,
        protocol,
        priority,
        address,
        port,
        "typ",
        "host",
        ..,
    ] = fields[..]
    else {
        return None;
    };
    let local: Ipv4Addr = address.parse().ok()?;
    if !protocol.eq_ignore_ascii_case("udp") || is_public(local) || local.is_loopback() {
        return None;
    }
    let foundation = format!("{foundation}9");
    let lower = REFLEXIVE_PREFERENCE | (priority.parse::<u64>().ok()? & LOWER_PRIORITY);
    let (priority, public) = (lower.to_string(), public.to_string());
    fields.splice(
        ..8,
        [
            &foundation,
            component,
            "udp",
            &priority,
            &public,
            port,
            "typ",
            "srflx",
            "raddr",
            address,
            "rport",
            port,
        ],
    );
    Some(fields.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_candidate_is_offered_on_the_public_address_too() {
        let public = Ipv4Addr::new(93, 184, 216, 34);
        let local =
            "candidate:12 1 udp 2122260223 192.168.1.5 40000 typ host generation 0 ufrag ab";
        assert_eq!(
            behind_router(local, public).unwrap(),
            "candidate:129 1 udp 1686052607 93.184.216.34 40000 typ srflx raddr 192.168.1.5 rport 40000 generation 0 ufrag ab"
        );
        for other in [
            local.replace("udp", "tcp"),
            local.replace("192.168.1.5", "93.184.216.34"),
            local.replace("192.168.1.5", "127.0.0.1"),
            local.replace("192.168.1.5", "fe80::1"),
            local.replace("host", "relay"),
            String::new(),
        ] {
            assert_eq!(behind_router(&other, public), None, "{other}");
        }
        assert!(!is_public(Ipv4Addr::new(100, 80, 0, 1)) && is_public(public));
    }
}
