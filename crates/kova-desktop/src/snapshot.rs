use std::sync::Arc;

use kova_core::{
    AccountInfo, AdminEvent, Applied, CallElsewhere, CallState, Connection, Event, GifEvent,
    GifLibrary, IncomingCall, ListChange, ListFollower, MediaRef, NotificationRules, Presence,
    ProfileEvent, ProfileSupport, RecoveryStatus, RoomSummary, SecurityEvent, SpaceSummary,
    Verification, VerificationStage,
};
use rustc_hash::FxHashMap;

#[derive(Default)]
enum Login {
    #[default]
    Restoring,
    Locked,
    Required,
    Done(Arc<str>),
    Ended(Arc<str>),
}

#[derive(Default)]
pub struct Snapshot {
    login: Login,
    accounts: Vec<AccountInfo>,
    active: Option<Arc<str>>,
    session: Session,
}

#[derive(Default)]
struct Session {
    connection: Option<Connection>,
    admin: bool,
    rooms: Vec<RoomSummary>,
    rooms_follow: ListFollower,
    rooms_loaded: bool,
    spaces: Option<Vec<SpaceSummary>>,
    profile: Option<(Option<Arc<str>>, Option<MediaRef>)>,
    support: Option<ProfileSupport>,
    status: Option<(Presence, Option<Arc<str>>)>,
    recovery: Option<RecoveryStatus>,
    gifs: Option<Arc<GifLibrary>>,
    call: Option<CallState>,
    elsewhere: Option<CallElsewhere>,
    incoming: Option<IncomingCall>,
    thread_mentions: Arc<FxHashMap<Arc<str>, u32>>,
    verification: Option<Verification>,
}

impl Snapshot {
    // Says if its copy of the room list broke and needs the whole list.
    pub fn apply(&mut self, event: &Event) -> bool {
        let mut broken = false;
        match event {
            Event::Accounts { accounts, active } => {
                self.accounts = accounts.clone();
                self.active = active.clone();
            }
            Event::StorageLocked { .. } => self.login = Login::Locked,
            Event::LoginRequired | Event::LoggedOut => {
                self.login = Login::Required;
                self.session = Session::default();
            }
            Event::SessionEnded { user_id, .. } => {
                self.login = Login::Ended(user_id.clone());
                self.session = Session::default();
            }
            Event::Connection(connection) => self.session.connection = Some(*connection),
            Event::Admin(AdminEvent::Status(admin)) => self.session.admin = *admin,
            Event::LoggedIn { user_id } => {
                self.login = Login::Done(user_id.clone());
                self.session = Session::default();
            }
            Event::RoomsLoaded => self.session.rooms_loaded = true,
            Event::Rooms(changes) => {
                for change in changes {
                    let applied = self
                        .session
                        .rooms_follow
                        .apply(change.clone(), &mut self.session.rooms);
                    broken |= applied == Applied::Broken;
                }
            }
            Event::ThreadMentions(mentions) => self.session.thread_mentions = mentions.clone(),
            Event::Spaces(spaces) => self.session.spaces = Some(spaces.clone()),
            Event::Profile { name, avatar } => {
                self.session.profile = Some((name.clone(), avatar.clone()))
            }
            Event::Profiles(ProfileEvent::Support(support)) => {
                self.session.support = Some(*support)
            }
            Event::Profiles(ProfileEvent::OwnStatus { presence, status }) => {
                self.session.status = Some((*presence, status.clone()))
            }
            Event::Recovery(status) => self.session.recovery = Some(*status),
            Event::Gifs(GifEvent::Library(library)) => self.session.gifs = Some(library.clone()),
            Event::Call(call) => self.session.call = call.clone(),
            Event::CallElsewhere(elsewhere) => self.session.elsewhere = elsewhere.clone(),
            Event::IncomingCall(call) => self.session.incoming = call.clone(),
            Event::Security(SecurityEvent::Verification(verification)) => {
                self.session.verification = match verification.stage {
                    VerificationStage::Done | VerificationStage::Cancelled(_) => None,
                    _ => Some(verification.clone()),
                }
            }
            _ => {}
        }
        broken
    }

    pub fn replay(&self) -> Vec<Event> {
        let mut events = vec![Event::Accounts {
            accounts: self.accounts.clone(),
            active: self.active.clone(),
        }];
        let user_id = match &self.login {
            Login::Restoring => return events,
            Login::Locked => {
                events.push(Event::StorageLocked {
                    wrong_password: false,
                });
                return events;
            }
            Login::Required => {
                events.push(Event::LoginRequired);
                return events;
            }
            Login::Ended(user_id) => {
                events.push(Event::SessionEnded {
                    user_id: user_id.clone(),
                    can_log_in_again: true,
                });
                return events;
            }
            Login::Done(user_id) => user_id.clone(),
        };
        events.push(Event::LoggedIn { user_id });
        let session = &self.session;
        events.extend(session.connection.map(Event::Connection));
        events.push(Event::Admin(AdminEvent::Status(session.admin)));
        events.extend(
            session
                .profile
                .clone()
                .map(|(name, avatar)| Event::Profile { name, avatar }),
        );
        events.extend(
            session
                .support
                .map(|support| Event::Profiles(ProfileEvent::Support(support))),
        );
        events.extend(session.status.clone().map(|(presence, status)| {
            Event::Profiles(ProfileEvent::OwnStatus { presence, status })
        }));
        events.push(Event::Rooms(vec![ListChange::Reset(session.rooms.clone())]));
        events.extend(session.rooms_loaded.then_some(Event::RoomsLoaded));
        events.push(Event::ThreadMentions(session.thread_mentions.clone()));
        events.extend(session.spaces.clone().map(Event::Spaces));
        events.extend(session.recovery.map(Event::Recovery));
        events.extend(
            session
                .gifs
                .clone()
                .map(|library| Event::Gifs(GifEvent::Library(library))),
        );
        events.extend(session.call.clone().map(|call| Event::Call(Some(call))));
        events.push(Event::CallElsewhere(session.elsewhere.clone()));
        events.extend(
            session
                .incoming
                .clone()
                .map(|call| Event::IncomingCall(Some(call))),
        );
        events.extend(
            session
                .verification
                .clone()
                .map(|verification| Event::Security(SecurityEvent::Verification(verification))),
        );
        events
    }

    pub fn in_call(&self) -> bool {
        self.session.call.is_some()
    }

    pub fn direct_room(&self, user_id: &str) -> Option<Arc<str>> {
        let rooms = &self.session.rooms;
        let room = rooms
            .iter()
            .find(|room| room.direct_user.as_deref() == Some(user_id))?;
        Some(room.id.clone())
    }

    pub fn has_room(&self, room_id: &str) -> bool {
        self.session
            .rooms
            .iter()
            .any(|room| &*room.id == room_id && !room.invited)
    }

    pub fn is_unread(&self, room_id: &str) -> bool {
        self.session
            .rooms
            .iter()
            .any(|room| &*room.id == room_id && (room.unread_messages > 0 || room.marked_unread))
    }

    pub fn needs_attention(&self, rules: &NotificationRules) -> bool {
        self.session.rooms.iter().any(|room| {
            room.invited
                || (room.unread_mentions > 0
                    || self
                        .session
                        .thread_mentions
                        .get(&room.id)
                        .is_some_and(|count| *count > 0)
                    || room.is_direct && room.unread_messages > 0)
                    && !rules.is_muted(&room.id)
        })
    }
}

#[cfg(test)]
mod tests {
    use kova_core::NotificationMode;

    use super::*;

    fn room(id: &str, is_direct: bool, unread_messages: u32) -> RoomSummary {
        RoomSummary {
            id: id.into(),
            name: id.into(),
            is_direct,
            is_space: false,
            is_voice: false,
            encrypted: false,
            newcomers_read_history: false,
            unread_messages,
            unread_mentions: 0,
            invited: false,
            invited_by: None,
            knocked: false,
            address: None,
            unread_is_estimate: false,
            marked_unread: false,
            place: kova_core::RoomPlace::Normal,
            replaced_by: None,
            replaces: None,
            server_notices: false,
            avatar: None,
            call_members: Vec::new(),
            direct_user: None,
            topic: Arc::default(),
            joined_members: 0,
            parent_space: None,
            rights: None,
        }
    }

    fn logged_in(rooms: Vec<RoomSummary>) -> Snapshot {
        let mut snapshot = Snapshot::default();
        snapshot.apply(&Event::LoggedIn {
            user_id: "@a:localhost".into(),
        });
        snapshot.apply(&Event::Rooms(vec![ListChange::Reset(rooms)]));
        snapshot
    }

    #[test]
    fn mentions_direct_messages_and_invites_need_attention() {
        let rules = NotificationRules::default();
        let attention = |room: RoomSummary, rules: &NotificationRules| {
            logged_in(vec![room]).needs_attention(rules)
        };
        assert!(!attention(room("dm", true, 0), &rules));
        assert!(attention(room("dm", true, 2), &rules));
        assert!(!attention(room("group", false, 5), &rules));
        let mut mentioned = room("group", false, 5);
        mentioned.unread_mentions = 1;
        assert!(attention(mentioned, &rules));
        let mut invite = room("invite", false, 0);
        invite.invited = true;
        assert!(attention(invite, &rules));
        let mut muted = rules;
        muted.rooms.insert("dm".into(), NotificationMode::Mute);
        assert!(!attention(room("dm", true, 2), &muted));
    }

    #[test]
    fn a_replay_holds_the_latest_rooms_and_nothing_of_the_last_account() {
        let mut snapshot = logged_in(vec![room("a", false, 0), room("b", false, 0)]);
        snapshot.apply(&Event::Rooms(vec![ListChange::Remove { index: 0 }]));
        let rooms = |snapshot: &Snapshot| {
            snapshot.replay().into_iter().find_map(|event| match event {
                Event::Rooms(changes) => {
                    let mut rooms = Vec::new();
                    for change in changes {
                        ListFollower::default().apply(change, &mut rooms);
                    }
                    Some(rooms.into_iter().map(|room| room.id).collect::<Vec<_>>())
                }
                _ => None,
            })
        };
        assert_eq!(rooms(&snapshot), Some(vec!["b".into()]));
        snapshot.apply(&Event::LoggedIn {
            user_id: "@b:localhost".into(),
        });
        assert_eq!(rooms(&snapshot), Some(Vec::new()));
        snapshot.apply(&Event::LoggedOut);
        assert_eq!(rooms(&snapshot), None);
    }
}
