use std::collections::BTreeSet;

use matrix_sdk::Client;

const KEY: &[u8] = b"dev.kova.connected_networks";

pub(super) async fn read(client: &Client) -> BTreeSet<String> {
    let saved = client.state_store().get_custom_value(KEY).await;
    saved
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) async fn set(client: &Client, network: &str, on: bool) {
    let mut networks = read(client).await;
    let changed = if on {
        networks.insert(network.to_owned())
    } else {
        networks.remove(network)
    };
    if changed && let Ok(bytes) = serde_json::to_vec(&networks) {
        let _ = client.state_store().set_custom_value(KEY, bytes).await;
    }
}
