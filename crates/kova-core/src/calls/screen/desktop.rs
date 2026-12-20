use std::{
    sync::{Arc, atomic::Ordering},
    thread,
};

use livekit::webrtc::{
    desktop_capturer::{
        CaptureError, DesktopCaptureSourceType, DesktopCapturer, DesktopCapturerOptions,
        DesktopFrame,
    },
    native::yuv_helper,
    prelude::I420Buffer,
};

use crate::one_line::name_or;

use super::{
    super::{
        local_video::Capture,
        share::{ShareOptions, ShareSource, scaled_size},
    },
    SCREEN_SOURCE, ScreenParams, uses_portal,
};

const WINDOW_SOURCE: &str = "Window";

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn any_source() -> DesktopCaptureSourceType {
    if cfg!(target_os = "macos") || uses_portal() {
        DesktopCaptureSourceType::Generic
    } else {
        DesktopCaptureSourceType::Screen
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn any_source() -> DesktopCaptureSourceType {
    DesktopCaptureSourceType::Screen
}

pub(crate) fn options() -> ShareOptions {
    let portal = uses_portal();
    let mut sources = Vec::new();
    if !portal {
        for (kind, window) in [
            (DesktopCaptureSourceType::Screen, false),
            (DesktopCaptureSourceType::Window, true),
        ] {
            if let Some(capturer) = DesktopCapturer::new(DesktopCapturerOptions::new(kind)) {
                let found = capturer.get_source_list();
                let several = found.len() > 1;
                sources.extend(
                    found
                        .into_iter()
                        .enumerate()
                        .map(|(index, source)| ShareSource {
                            id: source.id(),
                            title: name_or(&source.title(), &unnamed(window, several, index)),
                            window,
                        }),
                );
            }
        }
    }
    #[cfg(target_os = "linux")]
    if portal {
        sources = super::super::screencopy::outputs();
    }
    ShareOptions {
        portal,
        sources,
        audio_apps: super::super::screen_audio::apps(),
    }
}

fn unnamed(window: bool, several: bool, index: usize) -> String {
    if window {
        WINDOW_SOURCE.into()
    } else if several {
        format!("{SCREEN_SOURCE} {}", index + 1)
    } else {
        SCREEN_SOURCE.into()
    }
}

pub(crate) fn run(mut capture: Capture, source: Option<ShareSource>, params: Arc<ScreenParams>) {
    #[cfg(target_os = "linux")]
    if uses_portal()
        && let Some(source) = &source
    {
        return super::super::screencopy::run(capture, source, &params);
    }
    let kind = match &source {
        Some(source) if source.window => DesktopCaptureSourceType::Window,
        Some(_) => DesktopCaptureSourceType::Screen,
        None => any_source(),
    };
    let mut options = DesktopCapturerOptions::new(kind);
    options.set_include_cursor(true);
    let Some(mut capturer) = DesktopCapturer::new(options) else {
        return capture.failed(&"screen capture is not available");
    };
    let chosen = match source {
        Some(source) => {
            let found = capturer
                .get_source_list()
                .into_iter()
                .find(|candidate| candidate.id() == source.id);
            if found.is_none() {
                return capture.failed(&"the chosen screen or window is gone");
            }
            found
        }
        None if cfg!(target_os = "windows") => capturer.get_source_list().into_iter().next(),
        None => None,
    };
    let running = capture.running.clone();
    let frame_params = params.clone();
    capturer.start_capture(chosen, move |result| match result {
        Ok(frame) => {
            if let Some(buffer) = convert(&frame, frame_params.target_height()) {
                capture.send(buffer);
            }
        }
        Err(CaptureError::Permanent) => capture.failed(&"the screen share was stopped"),
        Err(CaptureError::Temporary) => {}
    });
    while running.load(Ordering::Acquire) {
        capturer.capture_frame();
        thread::sleep(params.interval());
    }
}

fn convert(frame: &DesktopFrame, target_height: Option<u32>) -> Option<I420Buffer> {
    let (width, height) = (frame.width(), frame.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(scaled_i420(
        yuv_helper::argb_to_i420,
        frame.data(),
        frame.stride(),
        width,
        height,
        target_height,
    ))
}

pub(crate) type ToI420 = fn(&[u8], u32, &mut [u8], u32, &mut [u8], u32, &mut [u8], u32, i32, i32);

pub(crate) fn scaled_i420(
    to_i420: ToI420,
    pixels: &[u8],
    stride: u32,
    width: i32,
    height: i32,
    target_height: Option<u32>,
) -> I420Buffer {
    let mut buffer = I420Buffer::new(width as u32, height as u32);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    to_i420(
        pixels, stride, y, stride_y, u, stride_u, v, stride_v, width, height,
    );
    let (scaled_width, scaled_height) = scaled_size(width as u32, height as u32, target_height);
    if (scaled_width, scaled_height) == (width as u32, height as u32) {
        return buffer;
    }
    buffer.scale(scaled_width as i32, scaled_height as i32)
}
