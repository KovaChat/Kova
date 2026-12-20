use std::{collections::VecDeque, sync::Arc};

use matrix_sdk::Client;
use rustc_hash::FxHashMap;

const KEY: &[u8] = b"dev.kova.media_choices";
const MOST: usize = 5000;

#[derive(Default)]
pub(super) struct Choices {
    order: VecDeque<Arc<str>>,
    shown: FxHashMap<Arc<str>, bool>,
}

impl Choices {
    pub async fn load(client: &Client) -> Self {
        let saved = client.state_store().get_custom_value(KEY).await;
        let saved: Vec<(String, bool)> = saved
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let mut choices = Self::default();
        for (event_id, show) in saved {
            choices.set(&event_id, show);
        }
        choices
    }

    pub async fn save(client: &Client, bytes: Vec<u8>) {
        let _ = client.state_store().set_custom_value(KEY, bytes).await;
    }

    pub fn get(&self, event_id: &str) -> Option<bool> {
        self.shown.get(event_id).copied()
    }

    pub fn set(&mut self, event_id: &str, show: bool) {
        let event_id: Arc<str> = event_id.into();
        if self.shown.insert(event_id.clone(), show).is_some() {
            return;
        }
        self.order.push_back(event_id);
        if self.order.len() > MOST
            && let Some(oldest) = self.order.pop_front()
        {
            self.shown.remove(&oldest);
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let saved: Vec<(&str, bool)> = self
            .order
            .iter()
            .filter_map(|event_id| Some((&**event_id, self.get(event_id)?)))
            .collect();
        serde_json::to_vec(&saved).expect("choices serialize")
    }
}
