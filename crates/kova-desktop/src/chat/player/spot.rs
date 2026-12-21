use std::{cell::Cell, rc::Rc};

use gpui::{Context, Window};
use kova_core::{MediaRef, MessageId};

use crate::chat::{
    ChatView,
    thread::THREAD_ROWS,
    timeline::{Content, MessageRow, Row},
};

use super::Player;

const FIRST_EMBED: usize = 1 << 16;
const PARTS: usize = 2;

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

    pub fn embed(self, place: usize, sound: bool) -> Self {
        self.item(FIRST_EMBED + place * PARTS + usize::from(sound))
    }

    fn is_embed(&self) -> bool {
        self.item >= FIRST_EMBED
    }

    fn is_in(&self, message: &MessageRow) -> bool {
        match self.item.checked_sub(FIRST_EMBED) {
            Some(part) => part / PARTS < message.links.len(),
            None => media_key(&message.content, self.item).is_some(),
        }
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
    pub fn active_embed(&self, spot: &Spot) -> Option<Rc<Cell<bool>>> {
        self.active_player(spot).map(|player| player.seen.clone())
    }

    pub fn stop_unseen_embed(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(player) = self
            .player
            .as_ref()
            .filter(|player| player.spot.is_embed() && !player.fullscreen)
        else {
            return;
        };
        player.seen.set(false);
        let seen = player.seen.clone();
        cx.on_next_frame(window, move |this, _, cx| {
            let same = |player: &Player| Rc::ptr_eq(&player.seen, &seen) && !player.fullscreen;
            if !seen.get() && this.player.as_ref().is_some_and(same) {
                this.stop_player();
                cx.notify();
            }
        });
    }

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
            if !player.spot.is_in(message) {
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
