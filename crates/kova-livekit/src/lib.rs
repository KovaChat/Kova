//! The part of the `livekit` crate that Kova uses, for browsers. The crate itself has no browser
//! side yet, so this one has the same names and hands the work to the LiveKit client for
//! JavaScript and to the WebRTC of the browser.
#![cfg(target_family = "wasm")]

mod js;
mod object;
mod participant;
mod room;
pub mod sound;
pub mod track;
pub mod webrtc;

pub mod e2ee;
pub mod options;

pub use room::{
    ConnectionState, DataPacket, DisconnectReason, Room, RoomError, RoomEvent, RoomOptions,
};

pub mod prelude {
    pub use crate::{
        participant::{
            LocalParticipant, LocalTrackPublication, Participant, ParticipantIdentity,
            RemoteParticipant, RemoteTrackPublication, TrackPublication,
        },
        track::{
            LocalAudioTrack, LocalTrack, LocalVideoTrack, RemoteAudioTrack, RemoteTrack,
            RemoteVideoTrack, TrackKind, TrackSid, TrackSource,
        },
    };
}
