use std::sync::Arc;

use livekit::webrtc::{
    native::yuv_helper,
    prelude::{I420Buffer, VideoFrame, VideoRotation},
};

use super::ScreenParams;
use crate::calls::{
    local_video::Capture,
    mailbox::Mailbox,
    share::{ShareOptions, ShareSource},
};

const BYTES_PER_PIXEL: u32 = 4;

static FRAMES: Mailbox = Mailbox::new();

pub fn screen_frame(width: u32, height: u32, fill_rgba: impl FnOnce(&mut [u8])) {
    let length = width as usize * height as usize * BYTES_PER_PIXEL as usize;
    FRAMES.put((width, height), 0, length, fill_rgba);
}

pub(crate) fn options() -> ShareOptions {
    ShareOptions::default()
}

pub(crate) fn run(capture: Capture, _: Option<ShareSource>, _: Arc<ScreenParams>) {
    FRAMES.each_frame(&capture.running, true, |frame| {
        let buffer = rgba_to_i420(&frame.pixels, frame.width, frame.height);
        capture.send_frame(&VideoFrame::new(VideoRotation::VideoRotation0, buffer));
    });
}

fn rgba_to_i420(pixels: &[u8], width: u32, height: u32) -> I420Buffer {
    let mut buffer = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    yuv_helper::abgr_to_i420(
        pixels,
        width * BYTES_PER_PIXEL,
        y,
        stride_y,
        u,
        stride_u,
        v,
        stride_v,
        width as i32,
        height as i32,
    );
    buffer
}
