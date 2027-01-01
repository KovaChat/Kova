use std::sync::Arc;

use kova_platform::task::spawn;

use super::ScreenParams;
use crate::calls::{AudioApp, ShareAudio, ShareOptions, ShareSource, local_video::Capture};

// A page can't name the apps that play something, only the picked one.
const PICKED_APP: u32 = 0;
const PICKED_APP_NAME: &str = "Only the window or tab you pick";

pub(crate) fn options() -> ShareOptions {
    ShareOptions {
        portal: true,
        audio_apps: vec![AudioApp {
            serial: PICKED_APP,
            name: PICKED_APP_NAME.into(),
        }],
        ..ShareOptions::default()
    }
}

pub(crate) fn run(capture: Capture, _: Option<ShareSource>, params: Arc<ScreenParams>) {
    spawn(async move {
        let source = capture.source();
        let (height, frame_rate) = params.size();
        let audio = params.audio();
        let sound = audio != ShareAudio::Off;
        let whole_system = audio == ShareAudio::System;
        match source
            .open_screen(height, frame_rate, sound, whole_system)
            .await
        {
            Ok(()) => source.ended().await,
            Err(error) => capture.failed(&error),
        }
    });
}
