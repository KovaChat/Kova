use std::fmt;

use serde::Deserialize;

use crate::{
    object::Object,
    webrtc::{
        audio_source::RtcAudioSource, audio_track::RtcAudioTrack, video_source::RtcVideoSource,
        video_track::RtcVideoTrack,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
pub struct TrackSid(pub(crate) String);

impl TrackSid {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TrackSid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackKind {
    Audio,
    Video,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum TrackSource {
    #[serde(rename = "camera")]
    Camera,
    #[serde(rename = "microphone")]
    Microphone,
    #[serde(rename = "screen_share")]
    Screenshare,
    #[serde(rename = "screen_share_audio")]
    ScreenshareAudio,
    #[serde(other)]
    Unknown,
}

impl TrackSource {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Microphone => "microphone",
            Self::Screenshare => "screen_share",
            Self::ScreenshareAudio => "screen_share_audio",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoQuality {
    Low,
    Medium,
    High,
}

#[derive(Clone, Debug)]
pub struct RemoteAudioTrack {
    pub(crate) sid: TrackSid,
    pub(crate) track: Object,
}

impl RemoteAudioTrack {
    pub fn sid(&self) -> TrackSid {
        self.sid.clone()
    }

    pub fn rtc_track(&self) -> RtcAudioTrack {
        RtcAudioTrack(self.track.clone())
    }
}

#[derive(Clone, Debug)]
pub struct RemoteVideoTrack {
    pub(crate) track: Object,
}

impl RemoteVideoTrack {
    pub fn rtc_track(&self) -> RtcVideoTrack {
        RtcVideoTrack(self.track.clone())
    }
}

#[derive(Clone, Debug)]
pub enum RemoteTrack {
    Audio(RemoteAudioTrack),
    Video(RemoteVideoTrack),
}

pub struct LocalAudioTrack {
    pub(crate) name: String,
    pub(crate) source: Object,
    pub(crate) muted: std::cell::Cell<bool>,
}

impl LocalAudioTrack {
    pub fn create_audio_track(name: &str, RtcAudioSource::Native(source): RtcAudioSource) -> Self {
        Self {
            name: name.to_owned(),
            source: source.0,
            muted: false.into(),
        }
    }

    pub fn mute(&self) {
        self.muted.set(true);
    }
}

pub struct LocalVideoTrack {
    pub(crate) name: String,
    pub(crate) source: Object,
}

impl LocalVideoTrack {
    pub fn create_video_track(name: &str, RtcVideoSource::Native(source): RtcVideoSource) -> Self {
        Self {
            name: name.to_owned(),
            source: source.0,
        }
    }

    pub fn rtc_track(&self) -> RtcVideoTrack {
        RtcVideoTrack(self.source.clone())
    }
}

pub enum LocalTrack {
    Audio(LocalAudioTrack),
    Video(LocalVideoTrack),
}
