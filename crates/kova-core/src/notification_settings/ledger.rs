use std::{
    collections::{BTreeMap, btree_map::Entry},
    sync::Arc,
};

use serde::{Deserialize, Serialize};

use super::NotificationMode;

pub(super) type ModeChange = (Arc<str>, Option<NotificationMode>);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Mute {
    #[serde(default)]
    pub until_ms: Option<u64>,
    #[serde(default)]
    restore: BTreeMap<String, Option<NotificationMode>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Ledger {
    #[serde(default)]
    pub mutes: BTreeMap<String, Mute>,
    #[serde(default)]
    pub spaces: BTreeMap<String, NotificationMode>,
}

impl Ledger {
    pub fn mute(
        &mut self,
        target: &str,
        until_ms: Option<u64>,
        rooms: Vec<ModeChange>,
    ) -> Vec<ModeChange> {
        let mute = self.mutes.entry(target.to_owned()).or_default();
        mute.until_ms = until_ms;
        rooms
            .into_iter()
            .filter_map(|(room, mode)| match mute.restore.entry(room.to_string()) {
                Entry::Occupied(_) => None,
                Entry::Vacant(entry) => {
                    entry.insert(mode);
                    Some((room, Some(NotificationMode::Mute)))
                }
            })
            .collect()
    }

    pub fn rooms(&self, target: &str) -> Vec<Arc<str>> {
        self.mutes.get(target).map_or_else(Vec::new, |mute| {
            mute.restore
                .keys()
                .map(|room| Arc::from(room.as_str()))
                .collect()
        })
    }

    pub fn unmute(
        &mut self,
        target: &str,
        current: impl Fn(&str) -> Option<NotificationMode>,
    ) -> Vec<ModeChange> {
        let Some(ended) = self.mutes.remove(target) else {
            return Vec::new();
        };
        let mut changes = Vec::new();
        for (room, mode) in ended.restore {
            if let Some(covering) = self
                .mutes
                .values_mut()
                .find_map(|mute| mute.restore.get_mut(&room))
            {
                *covering = mode;
            } else if current(&room) == Some(NotificationMode::Mute) {
                changes.push((Arc::from(room), mode));
            }
        }
        changes
    }

    pub fn forget_rooms(&mut self, rooms: &[Arc<str>]) {
        for room in rooms {
            self.mutes.remove(&**room);
            for mute in self.mutes.values_mut() {
                mute.restore.remove(&**room);
            }
        }
    }

    pub fn next_expiry(&self) -> Option<u64> {
        self.mutes.values().filter_map(|mute| mute.until_ms).min()
    }

    pub fn expired(&self, now_ms: u64) -> Vec<String> {
        self.mutes
            .iter()
            .filter(|(_, mute)| mute.until_ms.is_some_and(|until| until <= now_ms))
            .map(|(target, _)| target.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Option<NotificationMode> = Some(NotificationMode::AllMessages);
    const MUTE: Option<NotificationMode> = Some(NotificationMode::Mute);

    fn muted(_: &str) -> Option<NotificationMode> {
        MUTE
    }

    #[test]
    fn ending_a_mute_restores_what_each_room_had_before() {
        let mut ledger = Ledger::default();
        let rooms = vec![("!a".into(), ALL), ("!b".into(), None)];
        assert_eq!(
            ledger.mute("!space", Some(10), rooms),
            [("!a".into(), MUTE), ("!b".into(), MUTE)]
        );
        assert_eq!(ledger.next_expiry(), Some(10));
        assert!(ledger.expired(9).is_empty());
        assert_eq!(ledger.expired(10), ["!space"]);
        assert_eq!(
            ledger.unmute("!space", muted),
            [("!a".into(), ALL), ("!b".into(), None)]
        );
        assert_eq!(ledger, Ledger::default());
    }

    #[test]
    fn a_room_stays_muted_while_its_space_is_muted() {
        let mut ledger = Ledger::default();
        ledger.mute("!a", Some(5), vec![("!a".into(), ALL)]);
        ledger.mute("!space", None, vec![("!a".into(), MUTE)]);
        assert!(ledger.unmute("!a", muted).is_empty());
        assert_eq!(ledger.unmute("!space", muted), [("!a".into(), ALL)]);
    }

    #[test]
    fn rooms_changed_by_hand_are_left_alone() {
        let mut ledger = Ledger::default();
        ledger.mute("!a", None, vec![("!a".into(), None)]);
        assert!(ledger.unmute("!a", |_| ALL).is_empty());
        ledger.mute("!space", None, vec![("!a".into(), None)]);
        ledger.forget_rooms(&["!a".into()]);
        assert!(ledger.unmute("!space", muted).is_empty());
    }

    #[test]
    fn muting_again_moves_the_expiry_and_keeps_the_first_mode() {
        let mut ledger = Ledger::default();
        ledger.mute("!a", Some(5), vec![("!a".into(), ALL)]);
        assert!(
            ledger
                .mute("!a", None, vec![("!a".into(), MUTE)])
                .is_empty()
        );
        assert_eq!(ledger.next_expiry(), None);
        assert_eq!(ledger.unmute("!a", muted), [("!a".into(), ALL)]);
    }
}
