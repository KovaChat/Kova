#[cfg(target_os = "linux")]
mod dbus;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod system;
#[cfg(target_family = "wasm")]
mod web;

use std::sync::Arc;

use gpui::{App, Global};
use kova_core::{NotificationMode, NotificationRules};
use rustc_hash::FxHashMap;

use crate::icons::{self, Icon};

#[cfg(target_os = "linux")]
pub use dbus::Notifier;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use system::Notifier;
#[cfg(target_family = "wasm")]
pub use web::Notifier;

pub const INBOX: &str = "inbox";
pub const DEVICES: &str = "my-devices";
pub const INVITES: &str = "invites";
pub const PAGES: [&str; 3] = [INBOX, DEVICES, INVITES];

pub struct Post {
    pub room_id: Arc<str>,
    pub thread_id: Option<Arc<str>>,
    pub title: String,
    pub body: Arc<str>,
    pub avatar: Option<(Arc<str>, Arc<[u8]>)>,
}

#[derive(Default)]
pub struct Announced(FxHashMap<Arc<str>, bool>);

impl Announced {
    pub fn add(&mut self, room_id: Arc<str>) {
        self.0.entry(room_id).or_default();
    }

    pub fn take_read(&mut self, is_unread: impl Fn(&str) -> bool) -> Vec<Arc<str>> {
        let mut read = Vec::new();
        self.0.retain(|room_id, seen_unread| {
            let unread = is_unread(room_id);
            let done = *seen_unread && !unread;
            *seen_unread |= unread;
            if done {
                read.push(room_id.clone());
            }
            !done
        });
        read
    }
}

pub const MODES: [NotificationMode; 3] = [
    NotificationMode::AllMessages,
    NotificationMode::MentionsAndKeywords,
    NotificationMode::Mute,
];

#[derive(Default)]
pub struct Rules(Arc<NotificationRules>);

impl Global for Rules {}

pub fn set(rules: Arc<NotificationRules>, cx: &mut App) {
    cx.set_global(Rules(rules));
}

pub fn rules(cx: &App) -> Arc<NotificationRules> {
    cx.try_global::<Rules>()
        .map(|rules| rules.0.clone())
        .unwrap_or_default()
}

pub fn label(mode: NotificationMode) -> &'static str {
    match mode {
        NotificationMode::AllMessages => "All messages",
        NotificationMode::MentionsAndKeywords => "Mentions and keywords",
        NotificationMode::Mute => "Mute",
    }
}

pub fn icon(mode: Option<NotificationMode>) -> Icon {
    match mode {
        None => icons::BELL_OUTLINE,
        Some(NotificationMode::AllMessages) => icons::BELL_RING,
        Some(NotificationMode::MentionsAndKeywords) => icons::BELL_BADGE,
        Some(NotificationMode::Mute) => icons::BELL_OFF,
    }
}

pub fn shared_mode<'a>(
    rules: &NotificationRules,
    mut room_ids: impl Iterator<Item = &'a Arc<str>>,
) -> Option<Option<NotificationMode>> {
    let first = rules.room_mode(room_ids.next()?);
    room_ids
        .all(|room_id| rules.room_mode(room_id) == first)
        .then_some(first)
}

pub fn missed(rooms: &[(Arc<str>, u32)]) -> Post {
    let messages: u32 = rooms.iter().map(|(_, count)| count).sum();
    Post {
        room_id: INBOX.into(),
        thread_id: None,
        title: match messages {
            1 => "1 new message".into(),
            count => format!("{count} new messages"),
        },
        body: match rooms.len() {
            1 => "In one room while Kova was closed.".into(),
            count => format!("In {count} rooms while Kova was closed.").into(),
        },
        avatar: None,
    }
}

pub fn offered(title: String, room_id: Option<Arc<str>>) -> Post {
    Post {
        room_id: room_id.unwrap_or_else(|| DEVICES.into()),
        thread_id: None,
        title,
        body: "Open Kova to save or decline it.".into(),
        avatar: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_share_a_mode_only_when_every_room_has_it() {
        let mut rules = NotificationRules::default();
        let (a, b): (Arc<str>, Arc<str>) = ("!a:localhost".into(), "!b:localhost".into());
        assert_eq!(shared_mode(&rules, [&a, &b].into_iter()), Some(None));
        rules.rooms.insert(a.clone(), NotificationMode::Mute);
        assert_eq!(shared_mode(&rules, [&a, &b].into_iter()), None);
        rules.rooms.insert(b.clone(), NotificationMode::Mute);
        assert_eq!(
            shared_mode(&rules, [&a, &b].into_iter()),
            Some(Some(NotificationMode::Mute))
        );
        assert_eq!(shared_mode(&rules, [].into_iter()), None);
    }

    #[test]
    fn a_notification_goes_once_its_room_was_unread_and_is_read() {
        let mut announced = Announced::default();
        announced.add("!a:x.org".into());
        assert!(announced.take_read(|_| false).is_empty());
        assert!(announced.take_read(|_| true).is_empty());
        assert_eq!(announced.take_read(|_| false), ["!a:x.org".into()]);
        assert!(announced.take_read(|_| false).is_empty());
    }

    #[test]
    fn missed_messages_become_one_summary() {
        let one = missed(&[("!a:x.org".into(), 1)]);
        assert_eq!(one.title, "1 new message");
        assert_eq!(&*one.body, "In one room while Kova was closed.");
        let many = missed(&[("!a:x.org".into(), 5), ("!b:x.org".into(), 7)]);
        assert_eq!(many.title, "12 new messages");
        assert_eq!(&*many.body, "In 2 rooms while Kova was closed.");
    }
}
