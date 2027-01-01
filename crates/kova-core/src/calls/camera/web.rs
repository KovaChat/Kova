use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use kova_platform::task::{JoinHandle, spawn};
use livekit::{
    RoomError,
    webrtc::{
        prelude::{RtcVideoSource, VideoResolution},
        video_source::native::NativeVideoSource,
        video_stream::native::NativeVideoStream,
    },
};

use crate::calls::{
    devices::{self, CameraResolution},
    local_video::{Capture, VideoKind, track_of},
    share::scaled_size,
};

const BYTES_PER_PIXEL: usize = 4;
const RED: u32 = 77;
const GREEN: u32 = 150;
const BLUE: u32 = 29;

pub(crate) fn run(capture: Capture) {
    spawn(async move {
        let choice = devices::choice();
        let size = choice.camera_resolution.size();
        let source = capture.source();
        match source.open_camera(choice.camera.as_deref(), size).await {
            Ok(()) => source.ended().await,
            Err(error) => capture.failed(&error),
        }
    });
}

pub(crate) fn watch(
    running: Arc<AtomicBool>,
    mut frame: impl FnMut(u32, u32, usize, &[u8]) -> bool + 'static,
) -> JoinHandle<Result<(), RoomError>> {
    spawn(async move {
        let choice = devices::choice();
        let (width, height) = CameraResolution::P480.size();
        let source = NativeVideoSource::new(VideoResolution { width, height }, false);
        source
            .open_camera(choice.camera.as_deref(), (width, height))
            .await?;
        let track = track_of(VideoKind::Camera, RtcVideoSource::Native(source.clone()));
        let mut stream = NativeVideoStream::new(track);
        let mut pixels = Vec::new();
        while let Some(size) = stream.next().await {
            if !running.load(Ordering::Acquire) {
                break;
            }
            let (width, height) = scaled_size(size.0, size.1, Some(height));
            pixels.resize(width as usize * height as usize * BYTES_PER_PIXEL, 0);
            stream.draw(width, height, &mut pixels);
            if !frame(width, height, width as usize, &luma(&pixels)) {
                break;
            }
        }
        source.stop();
        Ok(())
    })
}

fn luma(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<BYTES_PER_PIXEL>()
        .0
        .iter()
        .map(|[red, green, blue, _]| {
            let weighted =
                u32::from(*red) * RED + u32::from(*green) * GREEN + u32::from(*blue) * BLUE;
            (weighted >> 8) as u8
        })
        .collect()
}
