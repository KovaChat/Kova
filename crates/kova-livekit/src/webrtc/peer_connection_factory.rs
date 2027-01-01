use serde::Serialize;

use super::{
    RtcError, audio_source::native::NativeAudioSource, audio_track::RtcAudioTrack,
    peer_connection::PeerConnection, video_source::native::NativeVideoSource,
    video_track::RtcVideoTrack,
};
use crate::{js, object::Object};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    pub username: String,
    #[serde(rename = "credential")]
    pub password: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IceTransportsType {
    Relay,
    #[default]
    All,
}

/// Browsers gather once, until they are asked to start again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContinualGatheringPolicy {
    #[default]
    GatherOnce,
}

#[derive(Clone, Debug, Default, Serialize)]
#[non_exhaustive]
pub struct RtcConfiguration {
    #[serde(rename = "iceServers")]
    pub ice_servers: Vec<IceServer>,
    #[serde(rename = "iceTransportPolicy")]
    pub ice_transport_type: IceTransportsType,
    #[serde(skip)]
    pub continual_gathering_policy: ContinualGatheringPolicy,
}

impl RtcConfiguration {
    pub(super) fn json(&self) -> Result<String, RtcError> {
        serde_json::to_string(self).map_err(RtcError::text)
    }
}

#[derive(Clone, Debug, Default)]
pub struct PeerConnectionFactory(());

impl PeerConnectionFactory {
    pub fn create_peer_connection(
        &self,
        configuration: RtcConfiguration,
    ) -> Result<PeerConnection, RtcError> {
        let id = js::create_peer(&configuration.json()?)?;
        Ok(PeerConnection(Object::new(id)))
    }
}

pub mod native {
    use super::{
        NativeAudioSource, NativeVideoSource, PeerConnectionFactory, RtcAudioTrack, RtcVideoTrack,
    };

    pub trait PeerConnectionFactoryExt {
        fn create_audio_track(&self, name: &str, source: NativeAudioSource) -> RtcAudioTrack;
        fn create_video_track(&self, name: &str, source: NativeVideoSource) -> RtcVideoTrack;
    }

    impl PeerConnectionFactoryExt for PeerConnectionFactory {
        fn create_audio_track(&self, _: &str, source: NativeAudioSource) -> RtcAudioTrack {
            RtcAudioTrack(source.0)
        }

        fn create_video_track(&self, _: &str, source: NativeVideoSource) -> RtcVideoTrack {
            RtcVideoTrack(source.0)
        }
    }
}
