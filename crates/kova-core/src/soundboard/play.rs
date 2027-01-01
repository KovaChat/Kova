use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use kova_platform::time::Instant;
use matrix_sdk::{Client, ruma::OwnedMxcUri};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};

use crate::{downloads, one_line::line};

use super::{
    MAX_BYTES, MAX_SOUND_SECONDS, Sound,
    decode::decode,
    packs::{emoji, is_media},
};

pub(crate) const TOPICS: [&str; 2] = ["moe.crafty.soundboard", "m.soundboard.play"];
const MAX_MESSAGE_BYTES: usize = 1024;
const SHORTEST_PAUSE: Duration = Duration::from_millis(400);
const MOST_AT_ONCE: usize = 3;
const REMEMBERED_FILES: usize = 16;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlayMessage {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shortcode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    emoji: Option<String>,
}

impl PlayMessage {
    pub fn new(sound: &Sound) -> Self {
        Self {
            url: sound.url.to_string(),
            shortcode: Some(sound.shortcode.to_string()),
            emoji: sound.emoji.as_deref().map(str::to_owned),
        }
    }

    pub fn parse(payload: &[u8]) -> Option<Self> {
        if payload.len() > MAX_MESSAGE_BYTES {
            return None;
        }
        serde_json::from_slice::<Self>(payload)
            .ok()
            .filter(|message| is_media(&message.url))
    }

    pub fn payload(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("play message serializes")
    }

    pub fn label(&self) -> Arc<str> {
        self.emoji
            .as_deref()
            .and_then(emoji)
            .or_else(|| self.shortcode.as_deref().and_then(line))
            .unwrap_or_else(|| "Sound".into())
    }
}

#[derive(Default)]
pub(crate) struct Limits(FxHashMap<String, Player>);

#[derive(Default)]
struct Player {
    last: Option<Instant>,
    running: usize,
}

impl Limits {
    pub fn start(&mut self, identity: &str, now: Instant) -> bool {
        let player = self.0.entry(identity.to_owned()).or_default();
        let too_soon = player
            .last
            .is_some_and(|last| now.duration_since(last) < SHORTEST_PAUSE);
        if too_soon || player.running >= MOST_AT_ONCE {
            return false;
        }
        player.last = Some(now);
        player.running += 1;
        true
    }

    pub fn end(&mut self, identity: &str) -> bool {
        let Some(player) = self.0.get_mut(identity) else {
            return true;
        };
        player.running = player.running.saturating_sub(1);
        player.running == 0
    }
}

type Remembered = VecDeque<(String, Arc<[u8]>)>;

#[derive(Clone, Default)]
pub(crate) struct Files(Arc<Mutex<Remembered>>);

impl Files {
    fn get(&self, url: &str) -> Option<Arc<[u8]>> {
        let files = self.0.lock().expect("sound files lock");
        let (_, bytes) = files.iter().find(|(known, _)| known == url)?;
        Some(bytes.clone())
    }

    fn keep(&self, url: String, bytes: Arc<[u8]>) {
        let mut files = self.0.lock().expect("sound files lock");
        if files.len() == REMEMBERED_FILES {
            files.pop_front();
        }
        files.push_back((url, bytes));
    }
}

pub(crate) async fn load(client: &Client, files: &Files, url: String) -> Option<Vec<i16>> {
    let bytes = match files.get(&url) {
        Some(bytes) => bytes,
        None => {
            let uri = OwnedMxcUri::from(url.as_str());
            let bytes: Arc<[u8]> = downloads::fetch_small(client, &uri, MAX_BYTES)
                .await?
                .into();
            files.keep(url, bytes.clone());
            bytes
        }
    };
    kova_platform::task::spawn_blocking(move || decode(bytes.to_vec(), MAX_SOUND_SECONDS))
        .await
        .ok()?
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_small_messages_with_a_media_address_are_played() {
        let message = PlayMessage::parse(br#"{"url":"mxc://a/b","shortcode":"horn","x":1}"#);
        assert_eq!(&*message.unwrap().label(), "horn");
        assert_eq!(PlayMessage::parse(br#"{"url":"https://a/b"}"#), None);
        let long = format!(
            r#"{{"url":"mxc://a/b","shortcode":"{}"}}"#,
            "a".repeat(1024)
        );
        assert_eq!(PlayMessage::parse(long.as_bytes()), None);
    }

    #[test]
    fn one_person_can_not_flood_the_call() {
        let mut limits = Limits::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert!(limits.start("eve", at(0)));
        assert!(!limits.start("eve", at(399)));
        assert!(limits.start("bob", at(399)));
        assert!(limits.start("eve", at(400)));
        assert!(limits.start("eve", at(800)));
        assert!(!limits.start("eve", at(1200)));
        assert!(!limits.end("eve"));
        assert!(limits.start("eve", at(1200)));
    }
}
