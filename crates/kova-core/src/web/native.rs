use std::{io, net::SocketAddr, time::Duration};

use matrix_sdk::reqwest::{
    Client,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};

use super::{is_public, is_public_address};

const MAX_REDIRECTS: usize = 5;
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const READ_PATIENCE: Duration = Duration::from_secs(30);
const AGENT: &str = concat!("Kova/", env!("CARGO_PKG_VERSION"));

pub(super) fn build() -> Option<Client> {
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

    #[tokio::test]
    async fn names_of_this_device_are_not_resolved() {
        let name = "localhost".parse().unwrap();
        assert!(PublicAddresses.resolve(name).await.is_err());
    }
}
