use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use livekit::{
    Room as LiveKitRoom,
    options::{TrackPublishOptions, VideoCodec, VideoEncoderBackend, VideoEncoding, VideoPreset},
    prelude::{LocalTrack, LocalTrackPublication, LocalVideoTrack, TrackSource},
    webrtc::{
        prelude::{I420Buffer, RtcVideoSource, VideoFrame, VideoResolution, VideoRotation},
        video_source::native::NativeVideoSource,
        video_stream::native::NativeVideoStream,
    },
};
use tokio::sync::mpsc::UnboundedSender;

use super::{devices, share::ShareSettings};
use crate::Error;

const SCREEN_RESOLUTION: VideoResolution = VideoResolution {
    width: 1920,
    height: 1080,
};

const SMALL_SCREEN: VideoPreset = VideoPreset::new(640, 360, 400_000, 15.0);
const SHRUNK_SIZE: u32 = 32;
const SHRUNK_FRAMES: usize = 4;
const SHRUNK_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum VideoKind {
    Camera,
    Screen,
}

impl VideoKind {
    fn name(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Screen => "screen",
        }
    }

    fn action(self) -> &'static str {
        match self {
            Self::Camera => "turn on the camera",
            Self::Screen => "share the screen",
        }
    }
}

pub(crate) struct Capture {
    source: NativeVideoSource,
    pub running: Arc<AtomicBool>,
    shrunk: Arc<AtomicBool>,
    error: Option<Error>,
    kind: VideoKind,
    ended: UnboundedSender<CaptureEnded>,
}

pub(crate) type CaptureEnded = (VideoKind, Option<Error>);

impl Capture {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn failed(&mut self, message: &dyn std::fmt::Display) {
        self.running.store(false, Ordering::Release);
        self.error = Some(Error::text(self.kind.action(), message));
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn send(&self, buffer: I420Buffer) {
        self.send_frame(&VideoFrame::new(VideoRotation::VideoRotation0, buffer));
    }

    pub fn send_frame(&self, frame: &VideoFrame<I420Buffer>) {
        if !self.shrunk.load(Ordering::Acquire) {
            self.source.capture_frame(frame);
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        let _ = self.ended.send((self.kind, self.error.take()));
    }
}

pub(crate) struct Captured {
    pub source: NativeVideoSource,
    pub name: &'static str,
    running: Arc<AtomicBool>,
    shrunk: Arc<AtomicBool>,
}

impl Captured {
    pub fn start(
        kind: VideoKind,
        ended: UnboundedSender<CaptureEnded>,
        run: impl FnOnce(Capture) + Send + 'static,
    ) -> Result<Self, Error> {
        let resolution = match kind {
            VideoKind::Camera => {
                let (width, height) = devices::choice().camera_resolution.size();
                VideoResolution { width, height }
            }
            VideoKind::Screen => SCREEN_RESOLUTION,
        };
        let source = NativeVideoSource::new(resolution, kind == VideoKind::Screen);
        let running = Arc::new(AtomicBool::new(true));
        let shrunk = Arc::<AtomicBool>::default();
        let capture = Capture {
            source: source.clone(),
            running: running.clone(),
            shrunk: shrunk.clone(),
            error: None,
            kind,
            ended,
        };
        thread::Builder::new()
            .name(kind.name().into())
            .spawn(move || run(capture))
            .map_err(|error| Error::matrix(kind.action())(&error))?;
        Ok(Self {
            source,
            name: kind.name(),
            running,
            shrunk,
        })
    }

    pub fn preview_stream(&self) -> NativeVideoStream {
        let track = LocalVideoTrack::create_video_track(
            self.name,
            RtcVideoSource::Native(self.source.clone()),
        );
        NativeVideoStream::new(track.rtc_track())
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    pub fn end(&self) {
        self.running.store(false, Ordering::Release);
    }

    pub async fn shrink_encoder(&self) {
        self.shrunk.store(true, Ordering::Release);
        let black = I420Buffer::new_black(SHRUNK_SIZE, SHRUNK_SIZE);
        let frame = VideoFrame::new(VideoRotation::VideoRotation0, black);
        for _ in 0..SHRUNK_FRAMES {
            self.source.capture_frame(&frame);
            tokio::time::sleep(SHRUNK_INTERVAL).await;
        }
    }
}

pub(crate) struct LocalVideo {
    publication: LocalTrackPublication,
    pub captured: Captured,
}

impl LocalVideo {
    pub(crate) async fn start(
        livekit: &LiveKitRoom,
        kind: VideoKind,
        ended: UnboundedSender<CaptureEnded>,
        options: TrackPublishOptions,
        run: impl FnOnce(Capture) + Send + 'static,
    ) -> Result<Self, Error> {
        let captured = Captured::start(kind, ended, run)?;
        match publish(livekit, &captured, options).await {
            Ok(publication) => Ok(Self {
                publication,
                captured,
            }),
            Err(error) => {
                captured.end();
                Err(Error::matrix(kind.action())(&error))
            }
        }
    }

    pub(crate) async fn republish(
        &mut self,
        livekit: &LiveKitRoom,
        options: TrackPublishOptions,
    ) -> Result<(), Error> {
        self.unpublish(livekit).await;
        let published = publish(livekit, &self.captured, options).await;
        self.captured.shrunk.store(false, Ordering::Release);
        self.publication =
            published.map_err(|error| Error::matrix("change the screen share")(&error))?;
        Ok(())
    }

    pub(crate) async fn stop(self, livekit: &LiveKitRoom) {
        self.captured.end();
        self.unpublish(livekit).await;
    }

    async fn unpublish(&self, livekit: &LiveKitRoom) {
        self.captured.shrink_encoder().await;
        let _ = livekit
            .local_participant()
            .unpublish_track(&self.publication.sid())
            .await;
    }
}

async fn publish(
    livekit: &LiveKitRoom,
    captured: &Captured,
    options: TrackPublishOptions,
) -> Result<LocalTrackPublication, livekit::RoomError> {
    let source = RtcVideoSource::Native(captured.source.clone());
    let track = LocalVideoTrack::create_video_track(captured.name, source);
    livekit
        .local_participant()
        .publish_track(LocalTrack::Video(track), options)
        .await
}

pub(crate) fn camera_options() -> TrackPublishOptions {
    TrackPublishOptions {
        source: TrackSource::Camera,
        ..TrackPublishOptions::default()
    }
}

pub(crate) fn screen_options(settings: &ShareSettings) -> TrackPublishOptions {
    let frame_rate = settings.frame_rate.frames_per_second();
    TrackPublishOptions {
        source: TrackSource::Screenshare,
        video_codec: if settings.hardware_encoding {
            VideoCodec::H264
        } else {
            VideoCodec::VP8
        },
        video_encoder: if settings.hardware_encoding {
            VideoEncoderBackend::Hardware
        } else {
            VideoEncoderBackend::Software
        },
        video_encoding: Some(VideoEncoding {
            max_bitrate: settings.bitrate(),
            max_framerate: f64::from(frame_rate),
        }),
        simulcast_layers: Some(vec![SMALL_SCREEN]),
        ..TrackPublishOptions::default()
    }
}
