use std::sync::Arc;

use livekit::webrtc::{
    rtp_sender::RtpSender, video_stream::native::NativeVideoStream, video_track::RtcVideoTrack,
};

use super::{
    run::{LegacyCall, voice_id},
    signal::{SCREEN_SHARE, SCREEN_STREAM_ID, STREAM_ID, StreamInfo, Streams, USER_MEDIA},
};
use crate::{
    Error, Event,
    calls::{
        ScreenShare, ShareAudio, ShareSettings, VideoFeed, camera,
        local_video::{Captured, VideoKind},
        screen::{self, ScreenParams},
        screen_audio::SoundCapture,
        video::{ShownVideo, VideoOwner},
    },
};

const CAMERA_PREVIEW: &str = "camera-preview";
const SCREEN_PREVIEW: &str = "screen-preview";
const SOUND_TRACK: &str = "screen-audio";

pub(super) struct RemoteVideo {
    stream: String,
    shown: ShownVideo,
}

pub(super) struct SentSound {
    _capture: SoundCapture,
    sender: RtpSender,
}

pub(super) struct SentVideo {
    captured: Captured,
    sender: RtpSender,
    preview: ShownVideo,
}

impl Drop for SentVideo {
    fn drop(&mut self) {
        self.captured.end();
    }
}

impl LegacyCall {
    pub(super) fn streams(&self) -> Streams {
        let mut streams = Streams::from([(
            STREAM_ID.to_owned(),
            StreamInfo {
                purpose: USER_MEDIA.into(),
                audio_muted: self.state.muted || self.state.deafened,
                video_muted: self.camera.is_none(),
            },
        )]);
        if self.screen.is_some() {
            let info = StreamInfo {
                purpose: SCREEN_SHARE.into(),
                audio_muted: self.screen_sound.is_none(),
                video_muted: false,
            };
            streams.insert(SCREEN_STREAM_ID.to_owned(), info);
        }
        streams
    }

    pub(super) fn remote_streams_changed(&mut self, streams: Streams) {
        self.other_muted = streams
            .values()
            .any(|stream| stream.purpose == USER_MEDIA && stream.audio_muted);
        self.remote_videos
            .retain(|video| streams.contains_key(&video.stream));
        for gone in self.remote_streams.keys() {
            if !streams.contains_key(gone) {
                self.audio.stop_playing(&voice_id(gone));
            }
        }
        self.remote_streams = streams;
        self.watching &= self.other_shares();
        self.apply_volumes();
        self.emit();
    }

    pub(super) fn add_remote_video(&mut self, stream: String, track: RtcVideoTrack) {
        let screen = self.is_shared_screen(&stream);
        let owner = VideoOwner {
            device: self.other.user_id.clone(),
            user_id: self.other.user_id.clone(),
            name: self.other.name.clone(),
        };
        let feed = VideoFeed::new(format!("video:{stream}").into(), owner, screen, false);
        let frames = NativeVideoStream::new(track);
        let shown = ShownVideo::start(frames, feed, self.show_video, |_, _| {});
        self.remote_videos.retain(|video| video.stream != stream);
        self.remote_videos.push(RemoteVideo { stream, shown });
        self.emit();
    }

    pub(super) fn is_shared_screen(&self, stream: &str) -> bool {
        self.remote_streams
            .get(stream)
            .is_some_and(|info| info.purpose == SCREEN_SHARE)
    }

    pub(super) fn other_shares(&self) -> bool {
        self.remote_streams
            .values()
            .any(|info| info.purpose == SCREEN_SHARE && !info.video_muted)
    }

    pub(super) fn other_films(&self) -> bool {
        self.remote_streams
            .values()
            .any(|info| info.purpose == USER_MEDIA && !info.video_muted)
    }

    pub(super) fn shown_videos(&self) -> Vec<VideoFeed> {
        let sent = self.camera.iter().chain(&self.screen);
        let received = self.remote_videos.iter().filter(|video| {
            let sends = self
                .remote_streams
                .get(&video.stream)
                .is_none_or(|info| !info.video_muted);
            sends && (self.watching || !self.is_shared_screen(&video.stream))
        });
        sent.map(|video| video.preview.feed.clone())
            .chain(received.map(|video| video.shown.feed.clone()))
            .collect()
    }

    pub(super) fn show_videos(&mut self, show: bool) {
        self.show_video = show;
        for feed in self.shown_videos() {
            feed.set_paused(!show);
        }
    }

    pub(super) async fn set_camera(&mut self, on: bool) {
        if on == self.camera.is_some() {
            return;
        }
        self.camera = if on {
            self.send_video(VideoKind::Camera, CAMERA_PREVIEW, STREAM_ID, camera::run)
        } else {
            self.stop_video(VideoKind::Camera).await;
            None
        };
        self.state.camera = self.camera.is_some();
        self.renegotiate().await;
    }

    pub(super) async fn set_screen(&mut self, settings: Option<ShareSettings>) {
        if settings
            == self
                .state
                .screen_share
                .as_ref()
                .map(|share| share.settings.clone())
        {
            return;
        }
        self.stop_video(VideoKind::Screen).await;
        self.state.screen_share = None;
        if let Some(settings) = settings {
            let params = Arc::new(ScreenParams::default());
            params.apply(&settings);
            let source = settings.source.clone();
            self.screen = self.send_video(
                VideoKind::Screen,
                SCREEN_PREVIEW,
                SCREEN_STREAM_ID,
                move |capture| screen::run(capture, source, params),
            );
            if self.screen.is_some() && settings.audio != ShareAudio::Off {
                match self.send_sound(settings.audio).await {
                    Ok(sound) => self.screen_sound = Some(sound),
                    Err(error) => {
                        let _ = self.events.send(Event::Failed(error));
                    }
                }
            }
            self.state.screen_share = self.screen.is_some().then(|| ScreenShare {
                source: screen::source_name(&settings),
                settings,
            });
        }
        self.renegotiate().await;
    }

    pub(super) async fn capture_ended(&mut self, kind: VideoKind, error: Option<Error>) {
        if let Some(error) = error {
            let _ = self.events.send(Event::Failed(error));
        }
        let sent = match kind {
            VideoKind::Camera => &self.camera,
            VideoKind::Screen => &self.screen,
        };
        if sent
            .as_ref()
            .is_none_or(|video| video.captured.is_running())
        {
            return;
        }
        match kind {
            VideoKind::Camera => self.set_camera(false).await,
            VideoKind::Screen => self.set_screen(None).await,
        }
        self.emit();
    }

    fn send_video(
        &self,
        kind: VideoKind,
        preview: &str,
        stream: &str,
        run: impl FnOnce(crate::calls::local_video::Capture) + Send + 'static,
    ) -> Option<SentVideo> {
        let sent = Captured::start(kind, self.captures_ended.clone(), run).and_then(|captured| {
            let sender = self
                .peer
                .add_video(captured.name, stream, captured.source.clone())?;
            Ok((captured, sender))
        });
        let (captured, sender) = match sent {
            Ok(sent) => sent,
            Err(error) => {
                let _ = self.events.send(Event::Failed(error));
                return None;
            }
        };
        let owner = VideoOwner {
            device: self.own.user_id.clone(),
            user_id: self.own.user_id.clone(),
            name: self.own.name.clone(),
        };
        let feed = VideoFeed::new(preview.into(), owner, kind == VideoKind::Screen, true);
        let frames = captured.preview_stream();
        Some(SentVideo {
            preview: ShownVideo::start(frames, feed, self.show_video, |_, _| {}),
            captured,
            sender,
        })
    }

    async fn send_sound(&self, target: ShareAudio) -> Result<SentSound, Error> {
        let capture = SoundCapture::start(target).await?;
        let source = capture.source.clone();
        let sender = self.peer.add_audio(SOUND_TRACK, SCREEN_STREAM_ID, source)?;
        Ok(SentSound {
            _capture: capture,
            sender,
        })
    }

    async fn stop_video(&mut self, kind: VideoKind) {
        if kind == VideoKind::Screen
            && let Some(sound) = self.screen_sound.take()
            && let Err(error) = self.peer.remove(sound.sender)
        {
            let _ = self.events.send(Event::Failed(error));
        }
        let sent = match kind {
            VideoKind::Camera => self.camera.take(),
            VideoKind::Screen => self.screen.take(),
        };
        let Some(sent) = sent else {
            return;
        };
        sent.captured.end();
        sent.captured.shrink_encoder().await;
        if let Err(error) = self.peer.remove(sent.sender.clone()) {
            let _ = self.events.send(Event::Failed(error));
        }
    }
}
