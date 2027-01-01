use livekit::webrtc::video_stream::native::NativeVideoStream;

use super::{BYTES_PER_PIXEL, VideoFeed, fit};

pub(super) fn draw(
    stream: &NativeVideoStream,
    size: &(u32, u32),
    display: (u32, u32),
    feed: &VideoFeed,
) {
    let (width, height) = fit(*size, display);
    feed.publish(width, height, |pixels, _| {
        stream.draw(width, height, pixels);
        for pixel in pixels.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
            pixel.swap(0, 2);
        }
    });
}
