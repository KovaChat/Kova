use std::sync::{Arc, atomic::AtomicBool};

use kova_platform::task::JoinHandle;

use livekit::webrtc::prelude::{VideoFrame, VideoRotation};

use super::{nv12_to_i420, range::limit_range};
use crate::calls::{local_video::Capture, mailbox::Mailbox};

static FRAMES: Mailbox = Mailbox::new();

pub fn camera_frame(width: u32, height: u32, degrees: u32, fill_nv12: impl FnOnce(&mut [u8])) {
    let length = width as usize * height as usize * 3 / 2;
    FRAMES.put((width, height), degrees, length, fill_nv12);
}

pub(crate) fn run(capture: Capture) {
    FRAMES.each_frame(&capture.running, false, |frame| {
        limit_range(
            &mut frame.pixels,
            frame.width as usize * frame.height as usize,
        );
        let buffer = nv12_to_i420(&frame.pixels, frame.width, frame.height);
        capture.send_frame(&VideoFrame::new(rotation(frame.degrees), buffer));
    });
}

pub(crate) fn watch(
    _: Arc<AtomicBool>,
    _: impl FnMut(u32, u32, usize, &[u8]) -> bool,
) -> JoinHandle<Result<(), &'static str>> {
    kova_platform::task::spawn(async { Err("the app scans codes itself on phones") })
}

fn rotation(degrees: u32) -> VideoRotation {
    match degrees % 360 {
        90 => VideoRotation::VideoRotation90,
        180 => VideoRotation::VideoRotation180,
        270 => VideoRotation::VideoRotation270,
        _ => VideoRotation::VideoRotation0,
    }
}
