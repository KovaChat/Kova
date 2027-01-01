#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod desktop;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) mod phone;
#[cfg(target_family = "wasm")]
mod web;

use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(target_family = "wasm")]
use super::share::ShareAudio;
use super::share::ShareSettings;

#[cfg(target_os = "linux")]
pub(crate) use desktop::{ToI420, scaled_i420};
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) use desktop::{options, run};
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) use phone::{options, run};
#[cfg(target_family = "wasm")]
pub(crate) use web::{options, run};

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
const MILLISECONDS_PER_SECOND: u32 = 1000;
const SOURCE_HEIGHT: u32 = 0;
const PORTAL_SOURCE: &str = "Picked in the system dialog";
const SCREEN_SOURCE: &str = "Screen";

#[derive(Default)]
pub(crate) struct ScreenParams {
    height: AtomicU32,
    frame_rate: AtomicU32,
    #[cfg(target_family = "wasm")]
    audio: std::sync::Mutex<ShareAudio>,
}

impl ScreenParams {
    pub fn apply(&self, settings: &ShareSettings) {
        self.height.store(
            settings.resolution.height().unwrap_or(SOURCE_HEIGHT),
            Ordering::Release,
        );
        self.frame_rate
            .store(settings.frame_rate.frames_per_second(), Ordering::Release);
        #[cfg(target_family = "wasm")]
        {
            *self.audio.lock().expect("share audio lock is not poisoned") = settings.audio;
        }
    }

    #[cfg(target_family = "wasm")]
    pub(super) fn size(&self) -> (u32, u32) {
        (
            self.height.load(Ordering::Acquire),
            self.frame_rate.load(Ordering::Acquire),
        )
    }

    #[cfg(target_family = "wasm")]
    fn audio(&self) -> ShareAudio {
        *self.audio.lock().expect("share audio lock is not poisoned")
    }

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(super) fn target_height(&self) -> Option<u32> {
        Some(self.height.load(Ordering::Acquire)).filter(|height| *height != SOURCE_HEIGHT)
    }

    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pub(super) fn interval(&self) -> std::time::Duration {
        let frame_rate = self.frame_rate.load(Ordering::Acquire).max(1);
        std::time::Duration::from_millis(u64::from(MILLISECONDS_PER_SECOND / frame_rate))
    }
}

pub(crate) fn uses_portal() -> bool {
    cfg!(target_family = "wasm")
        || cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub(crate) fn source_name(settings: &ShareSettings) -> std::sync::Arc<str> {
    match &settings.source {
        Some(source) => source.title.clone(),
        None if uses_portal() => PORTAL_SOURCE.into(),
        None => SCREEN_SOURCE.into(),
    }
}
