use kith_core::{MediaRef, MessageId};

use crate::chat::{
    ChatView,
    thread::THREAD_ROWS,
    timeline::{Content, Row},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    message: MessageId,
    in_thread: bool,
    item: usize,
}

#[derive(Clone)]
pub struct Clip {
    pub spot: Spot,
    pub media: MediaRef,
    pub size: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
}

impl Spot {
    pub fn new(message: &MessageId, index: usize) -> Self {
        Self {
            message: message.clone(),
            in_thread: index >= THREAD_ROWS,
            item: 0,
        }
    }

    pub fn item(mut self, item: usize) -> Self {
        self.item = item;
        self
    }

    pub fn message(&self) -> &MessageId {
        &self.message
    }

    pub fn in_thread(&self) -> bool {
        self.in_thread
    }

    pub fn part(&self) -> usize {
        self.item
    }
}

fn media_key(content: &Content, item: usize) -> Option<&str> {
    match content {
        Content::Gallery(gallery) => gallery.media_key(item),
        Content::Video(video) => Some(&video.media.key),
        Content::Audio(audio) => Some(&audio.media.key),
        _ => None,
    }
}

impl ChatView {
    pub fn player_follows_rows(&mut self, in_thread: bool) {
        let Some(player) = self
            .player
            .as_mut()
            .filter(|player| player.spot.in_thread == in_thread)
        else {
            return;
        };
        let rows = if in_thread {
            self.thread.as_ref().map_or(&[][..], |thread| &thread.rows)
        } else {
            &self.rows
        };
        let messages = || {
            rows.iter().rev().filter_map(|row| match row {
                Row::Message(message) => Some(message),
                _ => None,
            })
        };
        if let Some(message) = messages().find(|message| message.id == player.spot.message) {
            if media_key(&message.content, player.spot.item).is_none() {
                self.stop_player();
            }
        } else if player.spot.message.event_id().is_none()
            && let Some(sent) = messages().find(|message| {
                message.own && media_key(&message.content, player.spot.item) == Some(&*player.key)
            })
        {
            player.spot.message = sent.id.clone();
        }
    }
}
