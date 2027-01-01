#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
mod desktop;
#[cfg(target_family = "wasm")]
mod web;

use std::sync::{Arc, Mutex};

use super::audio::settings::{self, DEFAULT_VOLUME};

#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
pub(crate) use desktop::{chosen, find, list, low_latency};
#[cfg(target_family = "wasm")]
pub(crate) use web::{chosen, list};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaDevice {
    pub id: Arc<str>,
    pub name: Arc<str>,
}

#[derive(Clone, Debug, Default)]
pub struct MediaDevices {
    pub microphones: Vec<MediaDevice>,
    pub speakers: Vec<MediaDevice>,
    pub cameras: Vec<MediaDevice>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraResolution {
    P480,
    #[default]
    P720,
    P1080,
}

impl CameraResolution {
    pub const ALL: [Self; 3] = [Self::P480, Self::P720, Self::P1080];

    pub fn height(self) -> u32 {
        self.size().1
    }

    pub fn from_height(height: u32) -> Self {
        Self::ALL
            .into_iter()
            .find(|resolution| resolution.height() == height)
            .unwrap_or_default()
    }

    pub(crate) fn size(self) -> (u32, u32) {
        match self {
            Self::P480 => (640, 480),
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceChoice {
    pub microphone: Option<Arc<str>>,
    pub speaker: Option<Arc<str>>,
    pub camera: Option<Arc<str>>,
    pub camera_resolution: CameraResolution,
    pub input_volume: u32,
    pub output_volume: u32,
    pub noise_suppression: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Input,
    Output,
}

static CHOICE: Mutex<DeviceChoice> = Mutex::new(DeviceChoice {
    microphone: None,
    speaker: None,
    camera: None,
    camera_resolution: CameraResolution::P720,
    input_volume: DEFAULT_VOLUME,
    output_volume: DEFAULT_VOLUME,
    noise_suppression: true,
});

pub(crate) fn choice() -> DeviceChoice {
    CHOICE.lock().expect("device choice lock").clone()
}

pub(crate) fn choose(choice: DeviceChoice) {
    settings::store(&choice);
    *CHOICE.lock().expect("device choice lock") = choice;
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) async fn list() -> Result<MediaDevices, crate::Error> {
    Ok(MediaDevices::default())
}
