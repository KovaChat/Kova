use std::sync::Arc;

use livekit::{
    prelude::{
        ParticipantIdentity, RemoteParticipant, RemoteTrackPublication, RemoteVideoTrack, TrackSid,
        TrackSource,
    },
    track::VideoQuality,
    webrtc::video_stream::native::NativeVideoStream,
};

use super::{
    camera,
    devices::{self, CameraResolution},
    live::Live,
    local_video::{LocalVideo, VideoKind, camera_options},
    share::ShareSettings,
    sharing::Sharing,
    video::{ShownVideo, VideoFeed, VideoOwner},
};
use crate::{Error, Event};

const CAMERA_PREVIEW: &str = "camera-preview";
const LOW_QUALITY_PIXELS: u64 = 640 * 360;
const MEDIUM_QUALITY_PIXELS: u64 = 1280 * 720;

pub(crate) type CameraChoice = (Option<Arc<str>>, CameraResolution);

pub(crate) struct RemoteVideo {
    sid: TrackSid,
    pub publication: RemoteTrackPublication,
    pub shown: ShownVideo,
}

pub(crate) struct Camera {
    pub video: LocalVideo,
    pub preview: ShownVideo,
}

fn camera_choice() -> CameraChoice {
    let choice = devices::choice();
    (choice.camera, choice.camera_resolution)
}

impl Live {
    pub(super) async fn follow_camera(&mut self) {
        if self.camera.is_some() && self.camera_choice != camera_choice() {
            self.set_camera(false).await;
            self.set_camera(true).await;
        }
    }

    pub(super) async fn set_camera(&mut self, on: bool) {
        match (on, self.camera.take()) {
            (true, None) => {
                self.camera_choice = camera_choice();
                let started = LocalVideo::start(
                    &self.joined.livekit,
                    VideoKind::Camera,
                    self.captures_ended.clone(),
                    camera_options(),
                    camera::run,
                )
                .await;
                match started {
                    Ok(video) => {
                        let preview = ShownVideo::start(
                            video.captured.preview_stream(),
                            VideoFeed::new(CAMERA_PREVIEW.into(), self.own_member(), false, true),
                            self.show_video,
                            |_, _| {},
                        );
                        self.camera = Some(Camera { video, preview });
                    }
                    Err(error) => {
                        let _ = self.events.send(Event::Failed(error));
                    }
                }
            }
            (false, Some(camera)) => camera.video.stop(&self.joined.livekit).await,
            (_, camera) => self.camera = camera,
        }
        self.state.camera = self.camera.is_some();
    }

    pub(super) async fn set_screen_share(&mut self, settings: Option<ShareSettings>) {
        let owner = self.own_member();
        let livekit = &self.joined.livekit;
        let ended = self.captures_ended.clone();
        let paused = !self.show_video;
        self.screen = match (settings, self.screen.take()) {
            (Some(settings), None) => {
                match Sharing::start(livekit, settings, owner, paused, ended, &self.events).await {
                    Ok(sharing) => Some(sharing),
                    Err(error) => {
                        let _ = self.events.send(Event::Failed(error));
                        None
                    }
                }
            }
            (Some(settings), Some(sharing)) => {
                sharing
                    .update(livekit, settings, paused, ended, &self.events)
                    .await
            }
            (None, Some(sharing)) => {
                sharing.stop(livekit).await;
                None
            }
            (None, None) => None,
        };
        self.state.screen_share = self.screen.as_ref().map(|sharing| sharing.state.clone());
    }

    pub(super) async fn capture_ended(&mut self, kind: VideoKind, error: Option<Error>) {
        if let Some(error) = error {
            let _ = self.events.send(Event::Failed(error));
        }
        let stopped = match kind {
            VideoKind::Camera => self
                .camera
                .as_ref()
                .is_some_and(|camera| !camera.video.captured.is_running()),
            VideoKind::Screen => self
                .screen
                .as_ref()
                .is_some_and(|sharing| !sharing.is_running()),
        };
        if !stopped {
            return;
        }
        match kind {
            VideoKind::Camera => self.set_camera(false).await,
            VideoKind::Screen => self.set_screen_share(None).await,
        }
        self.emit();
    }

    pub(super) fn add_video(
        &mut self,
        track: RemoteVideoTrack,
        publication: RemoteTrackPublication,
        participant: &RemoteParticipant,
    ) {
        let feed = VideoFeed::new(
            publication.sid().as_str().into(),
            self.member(&participant.identity()),
            publication.source() == TrackSource::Screenshare,
            false,
        );
        let stream = NativeVideoStream::new(track.rtc_track());
        let requested = publication.clone();
        let shown = ShownVideo::start(stream, feed, true, move |width, height| {
            if requested.simulcasted() {
                requested.set_video_quality(quality(width, height));
            }
        });
        self.videos.push(RemoteVideo {
            sid: publication.sid(),
            publication,
            shown,
        });
        self.apply_videos();
    }

    pub(super) fn is_watched(&self, video: &RemoteVideo) -> bool {
        let feed = &video.shown.feed;
        !feed.screen || self.watched.contains(&*feed.device)
    }

    pub(super) fn apply_videos(&self) {
        for video in &self.videos {
            video
                .publication
                .set_enabled(self.show_video && self.is_watched(video));
        }
    }

    pub(super) fn remove_video(&mut self, sid: &TrackSid) {
        self.videos.retain(|video| &video.sid != sid);
    }

    fn own_member(&self) -> VideoOwner {
        self.member(&self.joined.livekit.local_participant().identity())
    }

    pub(super) fn member(&self, identity: &ParticipantIdentity) -> VideoOwner {
        let identity = self.known(identity);
        let member = self.members.get(&identity);
        let device: Arc<str> = identity.into();
        VideoOwner {
            user_id: member.map_or_else(|| device.clone(), |member| member.user_id.clone()),
            name: member.map_or_else(|| self.unknown_name.clone(), |member| member.name.clone()),
            device,
        }
    }
}

fn quality(width: u32, height: u32) -> VideoQuality {
    match u64::from(width) * u64::from(height) {
        pixels if pixels <= LOW_QUALITY_PIXELS => VideoQuality::Low,
        pixels if pixels <= MEDIUM_QUALITY_PIXELS => VideoQuality::Medium,
        _ => VideoQuality::High,
    }
}
