use kova_platform::clock::Instant;
use std::sync::Arc;

use livekit::{prelude::TrackSource, webrtc::native::frame_cryptor::EncryptionState};
use rustc_hash::{FxHashMap, FxHashSet};

use super::{share::ScreenShare, video::VideoFeed};
use crate::MediaRef;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallMember {
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LiveMember {
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallConnection {
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaEncryption {
    #[default]
    Off,
    Waiting,
    Working,
    Failed,
}

impl From<EncryptionState> for MediaEncryption {
    fn from(state: EncryptionState) -> Self {
        match state {
            EncryptionState::New | EncryptionState::MissingKey => Self::Waiting,
            EncryptionState::Ok | EncryptionState::KeyRatcheted => Self::Working,
            EncryptionState::EncryptionFailed
            | EncryptionState::DecryptionFailed
            | EncryptionState::InternalError => Self::Failed,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallParticipant {
    pub device: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
    pub camera: bool,
    pub screen_share: bool,
    pub encryption: MediaEncryption,
    pub key_index: Option<u8>,
    pub own: bool,
    pub sound: Option<Arc<str>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CallState {
    pub room_id: Arc<str>,
    pub connection: CallConnection,
    pub connected_at: Option<Instant>,
    pub muted: bool,
    pub deafened: bool,
    pub moving: bool,
    pub sounds: bool,
    pub camera: bool,
    pub screen_share: Option<ScreenShare>,
    pub key_index: Option<u8>,
    pub participants: Vec<CallParticipant>,
    pub videos: Vec<VideoFeed>,
}

impl CallState {
    pub(crate) fn connecting(room_id: Arc<str>) -> Self {
        Self {
            room_id,
            connection: CallConnection::Connecting,
            connected_at: None,
            muted: false,
            deafened: false,
            moving: false,
            sounds: false,
            camera: false,
            screen_share: None,
            key_index: None,
            participants: Vec::new(),
            videos: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Media {
    pub muted: bool,
    pub camera: bool,
    pub screen_share: bool,
}

impl Media {
    pub fn of(tracks: impl Iterator<Item = (TrackSource, bool)>) -> Self {
        let mut media = Self {
            muted: true,
            camera: false,
            screen_share: false,
        };
        for (source, muted) in tracks {
            match source {
                TrackSource::Microphone => media.muted = muted,
                TrackSource::Camera => media.camera |= !muted,
                TrackSource::Screenshare => media.screen_share |= !muted,
                _ => {}
            }
        }
        media
    }
}

pub(crate) struct LiveParticipant<'a> {
    pub identity: &'a str,
    pub media: Media,
    pub deafened: bool,
    pub encryption: MediaEncryption,
    pub key_index: Option<u8>,
    pub own: bool,
    pub sound: Option<Arc<str>>,
}

pub(crate) fn participants<'a>(
    live: impl Iterator<Item = LiveParticipant<'a>>,
    members: &FxHashMap<String, LiveMember>,
    speaking: &FxHashSet<String>,
    unknown_name: &Arc<str>,
) -> Vec<CallParticipant> {
    let mut participants: Vec<CallParticipant> = live
        .map(|participant| {
            let member = members.get(participant.identity);
            CallParticipant {
                device: participant.identity.into(),
                user_id: member.map_or_else(|| participant.identity.into(), |m| m.user_id.clone()),
                name: member.map_or_else(|| unknown_name.clone(), |m| m.name.clone()),
                avatar: member.and_then(|m| m.avatar.clone()),
                speaking: speaking.contains(participant.identity),
                muted: participant.media.muted,
                deafened: participant.deafened,
                camera: participant.media.camera,
                screen_share: participant.media.screen_share,
                encryption: participant.encryption,
                key_index: participant.key_index,
                own: participant.own,
                sound: participant.sound,
            }
        })
        .collect();
    participants.sort_by(|a, b| b.own.cmp(&a.own).then_with(|| a.name.cmp(&b.name)));
    participants
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live_participant(identity: &str, muted: bool, own: bool) -> LiveParticipant<'_> {
        LiveParticipant {
            identity,
            media: Media {
                muted,
                camera: false,
                screen_share: false,
            },
            deafened: false,
            encryption: MediaEncryption::Off,
            key_index: None,
            own,
            sound: None,
        }
    }

    #[test]
    fn media_follows_published_tracks_and_their_mute_state() {
        assert_eq!(
            Media::of(std::iter::empty()),
            Media {
                muted: true,
                camera: false,
                screen_share: false
            }
        );
        let media = Media::of(
            [
                (TrackSource::Microphone, false),
                (TrackSource::Camera, true),
                (TrackSource::Screenshare, false),
                (TrackSource::ScreenshareAudio, false),
            ]
            .into_iter(),
        );
        assert_eq!(
            media,
            Media {
                muted: false,
                camera: false,
                screen_share: true
            }
        );
    }

    #[test]
    fn frame_cryptor_states_map_to_media_encryption() {
        assert_eq!(
            MediaEncryption::from(EncryptionState::MissingKey),
            MediaEncryption::Waiting
        );
        assert_eq!(
            MediaEncryption::from(EncryptionState::KeyRatcheted),
            MediaEncryption::Working
        );
        assert_eq!(
            MediaEncryption::from(EncryptionState::DecryptionFailed),
            MediaEncryption::Failed
        );
    }

    #[test]
    fn participants_map_identities_to_members_and_put_self_first() {
        let members: FxHashMap<String, LiveMember> = [
            (
                "hash-bob".to_owned(),
                LiveMember {
                    user_id: "@bob:localhost".into(),
                    name: "Bob".into(),
                    avatar: None,
                },
            ),
            (
                "hash-alice".to_owned(),
                LiveMember {
                    user_id: "@alice:localhost".into(),
                    name: "Alice".into(),
                    avatar: None,
                },
            ),
        ]
        .into_iter()
        .collect();
        let speaking: FxHashSet<String> = ["hash-alice".to_owned()].into_iter().collect();
        let unknown: Arc<str> = "Someone".into();
        let live = [
            live_participant("hash-alice", false, false),
            live_participant("stranger", true, false),
            live_participant("hash-bob", true, true),
        ];
        let result = participants(live.into_iter(), &members, &speaking, &unknown);
        let names: Vec<&str> = result.iter().map(|p| &*p.name).collect();
        assert_eq!(names, vec!["Bob", "Alice", "Someone"]);
        assert!(result[1].speaking);
        assert!(!result[0].speaking);
        assert!(result[0].muted);
        assert_eq!(&*result[2].user_id, "stranger");
    }
}
