use std::time::Duration;

use matrix_sdk::{
    Client, Room,
    ruma::{OwnedRoomId, UInt, api::client::push::get_notifications, push::Action},
};
use rustc_hash::FxHashMap;

const MISSED_LIMIT: u32 = 500;
const MISSED_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    messages: u64,
    mentions: u64,
}

pub(crate) type Missed = FxHashMap<OwnedRoomId, Counts>;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Unread {
    pub messages: u32,
    pub mentions: u32,
    pub estimate: bool,
}

pub(crate) fn is_unknown(room: &Room) -> bool {
    room.num_unread_messages() > 0
        && room.read_receipts().latest_active.is_none()
        && !room.encryption_state().is_encrypted()
}

pub(crate) async fn load_missed(client: &Client) -> Missed {
    let mut request = get_notifications::v3::Request::new();
    request.limit = Some(UInt::from(MISSED_LIMIT));
    let mut missed = Missed::default();
    let Ok(Ok(response)) = kova_platform::time::timeout(MISSED_TIMEOUT, client.send(request)).await
    else {
        return missed;
    };
    for notification in response.notifications.iter().filter(|entry| !entry.read) {
        let counts = missed.entry(notification.room_id.clone()).or_default();
        counts.messages += 1;
        if notification.actions.iter().any(Action::is_highlight) {
            counts.mentions += 1;
        }
    }
    for (room_id, counts) in &mut missed {
        let seen = client
            .get_room(room_id)
            .map_or(0, |room| room.num_unread_messages());
        counts.messages = counts.messages.saturating_sub(seen.max(1));
    }
    missed
}

impl Unread {
    pub fn of(room: &Room, missed: Option<&Missed>) -> Self {
        let local = Counts {
            messages: room.num_unread_messages(),
            mentions: room.num_unread_mentions(),
        };
        if room.read_receipts().latest_active.is_some() {
            return Self::new(local, false);
        }
        if room.encryption_state().is_encrypted() {
            return Self::new(local, local.messages > 0);
        }
        let reported = room.unread_notification_counts();
        let server = Counts {
            messages: reported.notification_count,
            mentions: reported.highlight_count,
        };
        let missed = missed.and_then(|missed| missed.get(room.room_id()));
        Self::merge(local, server, missed.copied())
    }

    fn merge(local: Counts, server: Counts, missed: Option<Counts>) -> Self {
        let older = missed.unwrap_or_default();
        let merged = Counts {
            messages: server.messages.max(local.messages + older.messages),
            mentions: server.mentions.max(local.mentions).max(older.mentions),
        };
        let confirmed = missed.is_some() || server.messages >= local.messages;
        Self::new(merged, !confirmed)
    }

    fn new(counts: Counts, estimate: bool) -> Self {
        Self {
            messages: u32::try_from(counts.messages).unwrap_or(u32::MAX),
            mentions: u32::try_from(counts.mentions).unwrap_or(u32::MAX),
            estimate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(messages: u64, mentions: u64) -> Counts {
        Counts { messages, mentions }
    }

    #[test]
    fn the_server_fills_in_what_this_device_has_not_seen() {
        let none = Counts::default();
        let merged = |local, server, missed| {
            let unread = Unread::merge(local, server, missed);
            (unread.messages, unread.mentions, unread.estimate)
        };
        assert_eq!(
            merged(counts(1, 0), none, Some(counts(11, 2))),
            (12, 2, false)
        );
        assert_eq!(
            merged(counts(3, 0), none, Some(counts(11, 2))),
            (14, 2, false)
        );
        assert_eq!(merged(counts(1, 0), counts(7, 1), None), (7, 1, false));
        assert_eq!(merged(counts(1, 0), none, None), (1, 0, true));
        assert_eq!(merged(none, none, None), (0, 0, false));
    }
}
