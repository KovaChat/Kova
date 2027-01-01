use livekit::webrtc::{
    prelude::{BoxVideoFrame, I420Buffer, VideoBuffer, VideoFormatType, VideoRotation},
    video_frame::native::VideoFrameBufferExt,
    video_stream::native::NativeVideoStream,
};

use super::{VideoFeed, fit};
use crate::calls::rotation::turned;

const PIXEL_FORMAT: VideoFormatType = if cfg!(any(target_os = "android", target_os = "ios")) {
    VideoFormatType::ABGR
} else {
    VideoFormatType::ARGB
};

pub(super) fn draw(
    _: &NativeVideoStream,
    frame: &BoxVideoFrame,
    display: (u32, u32),
    feed: &VideoFeed,
) {
    let buffer = fitted(frame.buffer.to_i420(), frame.rotation, display);
    let (width, height) = (buffer.width(), buffer.height());
    feed.publish(width, height, |pixels, stride| {
        buffer.to_argb(PIXEL_FORMAT, pixels, stride, width as i32, height as i32);
    });
}

fn fitted(mut buffer: I420Buffer, rotation: VideoRotation, display: (u32, u32)) -> I420Buffer {
    let source = (buffer.width(), buffer.height());
    let sideways = matches!(
        rotation,
        VideoRotation::VideoRotation90 | VideoRotation::VideoRotation270
    );
    let display = if sideways {
        (display.1, display.0)
    } else {
        display
    };
    let size = fit(source, display);
    if size != source {
        buffer = buffer.scale(size.0 as i32, size.1 as i32);
    }
    turned(buffer, rotation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_output_is_bgra_in_memory() {
        let mut buffer = I420Buffer::new(2, 2);
        let (y, u, v) = buffer.data_mut();
        y.fill(81);
        u.fill(90);
        v.fill(240);
        let mut bgra = [0u8; 16];
        buffer.to_argb(VideoFormatType::ARGB, &mut bgra, 8, 2, 2);
        assert!(bgra[2] > 200, "red sits in the third byte: {bgra:?}");
        assert!(bgra[0] < 60, "blue sits in the first byte: {bgra:?}");
        assert_eq!(bgra[3], 255);
    }

    #[test]
    fn sideways_frames_stand_up_and_fit_the_tile() {
        let sideways = VideoRotation::VideoRotation90;
        let shown = fitted(I420Buffer::new(1280, 720), sideways, (360, 640));
        assert_eq!((shown.width(), shown.height()), (360, 640));
        let upright = VideoRotation::VideoRotation0;
        let shown = fitted(I420Buffer::new(1280, 720), upright, (640, 360));
        assert_eq!((shown.width(), shown.height()), (640, 360));
    }
}
