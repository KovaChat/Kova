#[cfg(target_os = "linux")]
mod capture;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod capture;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod capture;
#[cfg(any(target_os = "android", target_os = "ios"))]
#[path = "phone.rs"]
pub(super) mod capture;
#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_os = "linux")]
mod system;
#[cfg(target_family = "wasm")]
mod web;

use livekit::{
    Room as LiveKitRoom,
    options::TrackPublishOptions,
    prelude::{LocalAudioTrack, LocalTrack, LocalTrackPublication, TrackSource},
    webrtc::audio_source::RtcAudioSource,
};

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use super::share::AudioApp;
use super::share::ShareAudio;
use crate::Error;

#[cfg(not(target_family = "wasm"))]
pub(crate) use native::SoundCapture;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use native::{CHANNELS, SAMPLE_RATE};
#[cfg(not(target_family = "wasm"))]
use native::{Chunker, NativeAudioSource};
#[cfg(target_family = "wasm")]
pub(crate) use web::SoundCapture;

const ACTION: &str = "share audio";
const TRACK_NAME: &str = "screen-audio";

pub(crate) struct ScreenAudio {
    publication: LocalTrackPublication,
    capture: SoundCapture,
}

impl ScreenAudio {
    pub(crate) async fn start(livekit: &LiveKitRoom, target: ShareAudio) -> Result<Self, Error> {
        let capture = SoundCapture::start(target).await?;
        let source = RtcAudioSource::Native(capture.source.clone());
        let track = LocalAudioTrack::create_audio_track(TRACK_NAME, source);
        let options = TrackPublishOptions {
            source: TrackSource::ScreenshareAudio,
            dtx: false,
            ..TrackPublishOptions::default()
        };
        livekit
            .local_participant()
            .publish_track(LocalTrack::Audio(track), options)
            .await
            .map(|publication| Self {
                publication,
                capture,
            })
            .map_err(|error| Error::matrix(ACTION)(&error))
    }

    pub(crate) fn end_capture(&self) {
        self.capture.end();
    }

    pub(crate) async fn stop(self, livekit: &LiveKitRoom) {
        self.end_capture();
        let _ = livekit
            .local_participant()
            .unpublish_track(&self.publication.sid())
            .await;
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) fn apps() -> Vec<AudioApp> {
    capture::apps()
}
