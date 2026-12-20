use std::sync::Arc;

use matrix_sdk::{Client, ruma::events::recent_emoji::RecentEmojiEventContent};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::{Event, account_data};

use super::{Emoji, EmojiEvent, send, unicode::SKIN_TONES};

pub const MAX_QUICK_REACTIONS: usize = 8;
pub(super) const EVENT_TYPE: &str = "dev.kova.emoji";
const RECENT_TYPE: &str = "m.recent_emoji";
const MAX_RECENT: usize = 36;
const MAX_FAVORITES: usize = 256;
const REMEMBERED_WRITES: usize = 8;
const DEFAULT_QUICK_REACTIONS: [&str; 4] =
    ["\u{1f44d}", "\u{2764}\u{fe0f}", "\u{1f602}", "\u{1f440}"];

#[derive(Clone, Debug, PartialEq)]
pub struct EmojiSettings {
    pub favorites: Vec<Emoji>,
    pub recent: Vec<Emoji>,
    pub quick_reactions: Vec<Emoji>,
    pub skin_tone: u8,
}

impl Default for EmojiSettings {
    fn default() -> Self {
        Self {
            favorites: Vec::new(),
            recent: Vec::new(),
            quick_reactions: DEFAULT_QUICK_REACTIONS
                .iter()
                .map(|key| Emoji::from_key(key, None))
                .collect(),
            skin_tone: 0,
        }
    }
}

impl EmojiSettings {
    pub fn is_favorite(&self, emoji: &Emoji) -> bool {
        self.favorites.contains(emoji)
    }

    pub(super) fn record_use(&mut self, emoji: Emoji) {
        self.recent.retain(|recent| *recent != emoji);
        self.recent.insert(0, emoji);
        self.recent.truncate(MAX_RECENT);
    }

    fn add_recent(&mut self, shared: &RecentEmojiEventContent) {
        for used in &shared.recent_emoji {
            let emoji = Emoji::from_key(&used.emoji, None);
            if self.recent.len() < MAX_RECENT && !self.recent.contains(&emoji) {
                self.recent.push(emoji);
            }
        }
    }

    pub(super) fn set_favorite(&mut self, emoji: Emoji, on: bool) {
        self.favorites.retain(|favorite| *favorite != emoji);
        if on {
            self.favorites.push(emoji);
            self.favorites.truncate(MAX_FAVORITES);
        }
    }

    pub(super) fn set_quick_reactions(&mut self, reactions: Vec<Emoji>) {
        self.quick_reactions.clear();
        for reaction in reactions {
            if !self.quick_reactions.contains(&reaction) {
                self.quick_reactions.push(reaction);
            }
        }
        self.quick_reactions.truncate(MAX_QUICK_REACTIONS);
    }

    pub(super) fn set_skin_tone(&mut self, tone: u8) {
        self.skin_tone = tone.min(SKIN_TONES - 1);
    }

    fn same_as(&self, other: &Self) -> bool {
        let shortcodes = |emoji: &[Emoji]| -> Vec<Option<Arc<str>>> {
            emoji.iter().map(|emoji| emoji.shortcode.clone()).collect()
        };
        self == other && shortcodes(&self.favorites) == shortcodes(&other.favorites)
    }

    pub(super) fn from_value(value: serde_json::Value) -> Self {
        let stored: Stored = serde_json::from_value(value).unwrap_or_default();
        let mut settings = Self {
            favorites: restore(stored.favorites),
            recent: restore(stored.recent),
            ..Self::default()
        };
        if let Some(quick) = stored.quick_reactions {
            settings.set_quick_reactions(restore(quick));
        }
        settings.set_skin_tone(stored.skin_tone);
        settings
    }

    pub(super) fn to_value(&self) -> serde_json::Value {
        serde_json::to_value(Stored {
            favorites: store(&self.favorites),
            recent: store(&self.recent),
            quick_reactions: Some(store(&self.quick_reactions)),
            skin_tone: self.skin_tone,
        })
        .unwrap_or_default()
    }
}

pub(super) enum Message {
    Used(Emoji),
    Local(Box<dyn FnOnce(&mut EmojiSettings) + Send>),
    Remote(serde_json::Value),
}

pub(super) async fn run(
    client: Client,
    mut inbox: UnboundedReceiver<Message>,
    events: UnboundedSender<Event>,
) {
    let mut settings = account_data::read(&client, EVENT_TYPE)
        .await
        .map(EmojiSettings::from_value)
        .unwrap_or_default();
    settings.add_recent(&shared_recent(&client).await);
    send(&events, EmojiEvent::Settings(Arc::new(settings.clone())));
    let mut written: Vec<serde_json::Value> = Vec::new();
    while let Some(message) = inbox.recv().await {
        match message {
            Message::Used(emoji) => share_use(&client, &emoji).await,
            Message::Local(change) => {
                let before = settings.clone();
                change(&mut settings);
                if settings.same_as(&before) {
                    continue;
                }
                send(&events, EmojiEvent::Settings(Arc::new(settings.clone())));
                let value = settings.to_value();
                if written.len() == REMEMBERED_WRITES {
                    written.remove(0);
                }
                written.push(value.clone());
                if let Err(error) =
                    account_data::write(&client, EVENT_TYPE, &value, "save your emoji").await
                {
                    let _ = events.send(Event::Failed(error));
                }
            }
            Message::Remote(content) => {
                if written.contains(&content) {
                    continue;
                }
                let remote = EmojiSettings::from_value(content);
                if !remote.same_as(&settings) {
                    settings = remote;
                    send(&events, EmojiEvent::Settings(Arc::new(settings.clone())));
                }
            }
        }
    }
}

async fn shared_recent(client: &Client) -> RecentEmojiEventContent {
    account_data::read(client, RECENT_TYPE)
        .await
        .and_then(|content| serde_json::from_value(content).ok())
        .unwrap_or_else(|| RecentEmojiEventContent::new(Vec::new()))
}

async fn share_use(client: &Client, emoji: &Emoji) {
    if emoji.media.is_some() {
        return;
    }
    let mut shared = shared_recent(client).await;
    shared.increment_emoji_total(&emoji.key);
    if let Ok(content) = serde_json::to_value(shared) {
        let _ = account_data::write(client, RECENT_TYPE, &content, "save your recent emoji").await;
    }
}

#[derive(Default, Deserialize, Serialize)]
struct Stored {
    #[serde(default)]
    favorites: Vec<StoredEmoji>,
    #[serde(default)]
    recent: Vec<StoredEmoji>,
    #[serde(default)]
    quick_reactions: Option<Vec<StoredEmoji>>,
    #[serde(default)]
    skin_tone: u8,
}

#[derive(Deserialize, Serialize)]
struct StoredEmoji {
    key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shortcode: Option<String>,
}

fn restore(stored: Vec<StoredEmoji>) -> Vec<Emoji> {
    stored
        .into_iter()
        .filter(|emoji| !emoji.key.is_empty())
        .map(|emoji| Emoji::from_key(&emoji.key, emoji.shortcode.as_deref()))
        .collect()
}

fn store(emoji: &[Emoji]) -> Vec<StoredEmoji> {
    emoji
        .iter()
        .map(|emoji| StoredEmoji {
            key: emoji.key.to_string(),
            shortcode: emoji
                .media
                .is_some()
                .then(|| emoji.shortcode.as_deref().map(str::to_string))
                .flatten(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unicode(key: &str) -> Emoji {
        Emoji::from_key(key, None)
    }

    #[test]
    fn recent_emoji_move_to_the_front_without_duplicates() {
        let mut settings = EmojiSettings::default();
        for key in ["a", "b", "a"] {
            settings.record_use(unicode(key));
        }
        let keys: Vec<&str> = settings.recent.iter().map(|emoji| &*emoji.key).collect();
        assert_eq!(keys, vec!["a", "b"]);
        for index in 0..MAX_RECENT + 5 {
            settings.record_use(unicode(&index.to_string()));
        }
        assert_eq!(settings.recent.len(), MAX_RECENT);
        assert_eq!(&*settings.recent[0].key, (MAX_RECENT + 4).to_string());
    }

    #[test]
    fn quick_reactions_are_unique_and_capped() {
        let mut settings = EmojiSettings::default();
        assert_eq!(
            settings.quick_reactions.len(),
            DEFAULT_QUICK_REACTIONS.len()
        );
        let many = (0..20)
            .map(|index| unicode(&(index % 10).to_string()))
            .collect();
        settings.set_quick_reactions(many);
        assert_eq!(settings.quick_reactions.len(), MAX_QUICK_REACTIONS);
        assert_eq!(&*settings.quick_reactions[1].key, "1");
    }

    #[test]
    fn settings_round_trip_through_account_data() {
        let mut settings = EmojiSettings::default();
        let custom = Emoji::from_key("mxc://localhost/blob", Some("blob"));
        settings.set_favorite(custom.clone(), true);
        settings.set_favorite(unicode("\u{1f62d}"), true);
        settings.set_favorite(unicode("\u{1f62d}"), false);
        settings.record_use(custom);
        settings.set_skin_tone(9);
        settings.set_quick_reactions(vec![unicode("\u{1f44d}")]);
        let restored = EmojiSettings::from_value(settings.to_value());
        assert_eq!(restored, settings);
        assert_eq!(restored.skin_tone, SKIN_TONES - 1);
        assert_eq!(restored.favorites[0].shortcode.as_deref(), Some("blob"));
        assert!(restored.favorites[0].media.is_some());
        let empty = EmojiSettings::from_value(serde_json::json!({ "junk": 1 }));
        assert_eq!(empty, EmojiSettings::default());
    }
}
