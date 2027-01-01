use std::sync::Arc;

use livekit::Room as LiveKitRoom;
use tokio::sync::mpsc::UnboundedSender;

use super::{
    local_video::{CaptureEnded, LocalVideo, VideoKind, screen_options},
    screen::{self, ScreenParams},
    screen_audio::ScreenAudio,
    share::{ScreenShare, ShareAudio, ShareSettings},
    video::{ShownVideo, VideoFeed, VideoOwner},
};
use crate::{Error, Event};

const SCREEN_PREVIEW: &str = "screen-preview";

pub(crate) struct Sharing {
    video: LocalVideo,
    audio: Option<ScreenAudio>,
    params: Arc<ScreenParams>,
    owner: VideoOwner,
    pub preview: ShownVideo,
    pub state: ScreenShare,
}

impl Sharing {
    pub async fn start(
        livekit: &LiveKitRoom,
        settings: ShareSettings,
        owner: VideoOwner,
        paused: bool,
        ended: UnboundedSender<CaptureEnded>,
        events: &UnboundedSender<Event>,
    ) -> Result<Self, Error> {
        let params = Arc::new(ScreenParams::default());
        params.apply(&settings);
        let source = settings.source.clone();
        let capture_params = params.clone();
        let video = LocalVideo::start(
            livekit,
            VideoKind::Screen,
            ended,
            screen_options(&settings),
            move |capture| screen::run(capture, source, capture_params),
        )
        .await?;
        let audio = match settings.audio {
            ShareAudio::Off => None,
            target => match ScreenAudio::start(livekit, target).await {
                Ok(audio) => Some(audio),
                Err(error) => {
                    let _ = events.send(Event::Failed(error));
                    None
                }
            },
        };
        let preview = ShownVideo::start(
            video.captured.preview_stream(),
            VideoFeed::new(SCREEN_PREVIEW.into(), owner.clone(), true, true),
            !paused,
            |_, _| {},
        );
        Ok(Self {
            video,
            audio,
            params,
            owner,
            preview,
            state: ScreenShare {
                source: screen::source_name(&settings),
                settings,
            },
        })
    }

    pub async fn update(
        mut self,
        livekit: &LiveKitRoom,
        settings: ShareSettings,
        paused: bool,
        ended: UnboundedSender<CaptureEnded>,
        events: &UnboundedSender<Event>,
    ) -> Option<Self> {
        let current = &self.state.settings;
        if current.needs_restart(&settings) {
            let owner = self.owner.clone();
            self.stop(livekit).await;
            return match Self::start(livekit, settings, owner, paused, ended, events).await {
                Ok(sharing) => Some(sharing),
                Err(error) => {
                    let _ = events.send(Event::Failed(error));
                    None
                }
            };
        }
        let encoding_changed = current.resolution != settings.resolution
            || current.frame_rate != settings.frame_rate
            || current.hardware_encoding != settings.hardware_encoding;
        self.params.apply(&settings);
        #[cfg(target_family = "wasm")]
        {
            let (height, frame_rate) = self.params.size();
            let source = &self.video.captured.source;
            if let Err(error) = source.resize_screen(height, frame_rate).await {
                let error = Error::text("change the screen share", error);
                let _ = events.send(Event::Failed(error));
            }
        }
        if encoding_changed
            && let Err(error) = self
                .video
                .republish(livekit, screen_options(&settings))
                .await
        {
            let _ = events.send(Event::Failed(error));
        }
        self.state.settings = settings;
        Some(self)
    }

    pub fn is_running(&self) -> bool {
        self.video.captured.is_running()
    }

    pub fn end_capture(&self) {
        self.preview.feed.close();
        self.video.captured.end();
        if let Some(audio) = &self.audio {
            audio.end_capture();
        }
    }

    pub async fn stop(self, livekit: &LiveKitRoom) {
        self.end_capture();
        self.video.stop(livekit).await;
        if let Some(audio) = self.audio {
            audio.stop(livekit).await;
        }
    }
}
