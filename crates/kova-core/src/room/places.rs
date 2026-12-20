use std::sync::Arc;

use matrix_sdk::Client;
use serde::{Deserialize, Serialize};

const PLACES_KEY: &[u8] = b"dev.kova.places";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places {
    pub recent: Vec<Arc<str>>,
    pub joining: Vec<Arc<str>>,
}

pub(super) async fn load(client: &Client) -> Places {
    client
        .state_store()
        .get_custom_value(PLACES_KEY)
        .await
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(super) async fn save(client: &Client, places: &Places) {
    if let Ok(bytes) = serde_json::to_vec(places) {
        let _ = client
            .state_store()
            .set_custom_value(PLACES_KEY, bytes)
            .await;
    }
}
