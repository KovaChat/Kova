use std::{collections::HashMap, fmt};

use js_sys::Uint8Array;
use serde::Deserialize;

use crate::{
    js,
    object::Object,
    options::TrackPublishOptions,
    room::{DataPacket, RoomError},
    track::{LocalTrack, TrackKind, TrackSid, TrackSource, VideoQuality},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParticipantIdentity(pub String);

impl ParticipantIdentity {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ParticipantIdentity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What a publication is does not change, and is still known after it is gone.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Published {
    pub sid: TrackSid,
    pub kind: TrackKind,
    pub source: TrackSource,
    pub simulcasted: bool,
}

#[derive(Clone, Debug)]
pub struct Participant {
    pub(crate) room: Object,
    pub(crate) identity: ParticipantIdentity,
}

pub type RemoteParticipant = Participant;

impl Participant {
    pub fn identity(&self) -> ParticipantIdentity {
        self.identity.clone()
    }

    pub fn is_encrypted(&self) -> bool {
        js::is_encrypted(self.room.id(), self.identity.as_str())
    }

    pub fn track_publications(&self) -> HashMap<TrackSid, TrackPublication> {
        let found = js::publications(self.room.id(), self.identity.as_str());
        serde_json::from_str::<Vec<Published>>(&found)
            .unwrap_or_default()
            .into_iter()
            .map(|published| (published.sid.clone(), self.publication(published)))
            .collect()
    }

    pub(crate) fn publication(&self, published: Published) -> TrackPublication {
        TrackPublication {
            participant: self.clone(),
            published,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TrackPublication {
    participant: Participant,
    published: Published,
}

pub type RemoteTrackPublication = TrackPublication;
pub type LocalTrackPublication = TrackPublication;

impl TrackPublication {
    pub fn sid(&self) -> TrackSid {
        self.published.sid.clone()
    }

    pub fn kind(&self) -> TrackKind {
        self.published.kind
    }

    pub fn source(&self) -> TrackSource {
        self.published.source
    }

    pub fn simulcasted(&self) -> bool {
        self.published.simulcasted
    }

    pub fn is_muted(&self) -> bool {
        let (room, identity) = self.place();
        js::is_muted(room, identity, self.published.sid.as_str())
    }

    pub fn set_enabled(&self, enabled: bool) {
        let (room, identity) = self.place();
        js::set_enabled(room, identity, self.published.sid.as_str(), enabled);
    }

    pub fn set_video_quality(&self, quality: VideoQuality) {
        let (room, identity) = self.place();
        js::set_quality(room, identity, self.published.sid.as_str(), quality as u32);
    }

    pub fn mute(&self) {
        js::set_muted(self.place().0, self.published.sid.as_str(), true);
    }

    pub fn unmute(&self) {
        js::set_muted(self.place().0, self.published.sid.as_str(), false);
    }

    fn place(&self) -> (u32, &str) {
        (
            self.participant.room.id(),
            self.participant.identity.as_str(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Permission {
    pub can_publish_data: bool,
}

#[derive(Clone, Debug)]
pub struct LocalParticipant(pub(crate) Participant);

impl LocalParticipant {
    pub fn identity(&self) -> ParticipantIdentity {
        self.0.identity()
    }

    pub fn permission(&self) -> Option<Permission> {
        js::can_publish_data(self.0.room.id())
            .map(|can_publish_data| Permission { can_publish_data })
    }

    pub async fn publish_data(&self, packet: DataPacket) -> Result<(), RoomError> {
        js::publish_data(
            self.0.room.id(),
            Uint8Array::from(&*packet.payload),
            packet.topic,
            packet.reliable,
            packet
                .destination_identities
                .into_iter()
                .map(|identity| identity.0)
                .collect(),
        )
        .await
        .map(drop)
        .map_err(RoomError::from)
    }

    pub async fn publish_track(
        &self,
        track: LocalTrack,
        options: TrackPublishOptions,
    ) -> Result<LocalTrackPublication, RoomError> {
        let (name, source, muted) = match track {
            LocalTrack::Audio(track) => (track.name, track.source, track.muted.get()),
            LocalTrack::Video(track) => (track.name, track.source, false),
        };
        let options = serde_json::to_string(&options).map_err(RoomError::text)?;
        let published = js::publish_track(self.0.room.id(), source.id(), name, muted, options)
            .await?
            .as_string()
            .unwrap_or_default();
        let published = serde_json::from_str(&published).map_err(RoomError::text)?;
        Ok(self.0.publication(published))
    }

    pub async fn unpublish_track(&self, sid: &TrackSid) -> Result<(), RoomError> {
        js::unpublish_track(self.0.room.id(), sid.as_str().to_owned())
            .await
            .map(drop)
            .map_err(RoomError::from)
    }
}
