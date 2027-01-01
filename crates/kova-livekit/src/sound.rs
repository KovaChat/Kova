//! The sound of a call. The browser mixes it on its own thread, where a busy page can't make it
//! stutter.

use js_sys::Array;
use serde::Deserialize;
use wasm_bindgen::{JsCast, closure::Closure};

use crate::{
    RoomError, js,
    object::Object,
    webrtc::{audio_source::native::NativeAudioSource, audio_track::RtcAudioTrack},
};

pub struct Clip<'a> {
    pub samples: &'a [f32],
    pub rate: u32,
    pub channels: u32,
}

pub struct Mix(Object);

impl Mix {
    pub fn new(lost: impl Fn() + 'static) -> Self {
        let lost = Closure::<dyn Fn()>::new(lost);
        Self(Object::new(js::create_mix(
            lost.into_js_value().unchecked_into(),
        )))
    }

    pub async fn open_speaker(&self, device: Option<&str>) -> Result<(), RoomError> {
        js::open_speaker(self.0.id(), device.map(str::to_owned)).await?;
        Ok(())
    }

    pub async fn open_microphone(
        &self,
        source: &NativeAudioSource,
        device: Option<&str>,
        suppression: bool,
    ) -> Result<(), RoomError> {
        let device = device.map(str::to_owned);
        js::open_microphone(self.0.id(), source.0.id(), device, suppression).await?;
        Ok(())
    }

    pub fn close_microphone(&self) {
        js::close_microphone(self.0.id());
    }

    pub fn set_levels(&self, input: f32, output: f32) {
        js::set_levels(self.0.id(), input, output);
    }

    pub fn play(&self, id: &str, track: &RtcAudioTrack, gain: f32) {
        js::play_track(self.0.id(), id, track.0.id(), gain);
    }

    pub fn set_gain(&self, id: &str, gain: f32) {
        js::set_gain(self.0.id(), id, gain);
    }

    pub fn stop(&self, id: &str) {
        js::stop_track(self.0.id(), id);
    }

    pub fn play_clip(&self, id: &str, clip: &Clip, gain: f32) {
        js::play_clip(
            self.0.id(),
            id,
            clip.samples,
            clip.rate,
            clip.channels,
            gain,
        );
    }

    pub fn set_clip_gain(&self, id: &str, gain: f32) {
        js::set_clip_gain(self.0.id(), id, gain);
    }

    pub fn stop_clips(&self, id: &str) {
        js::stop_clips(self.0.id(), id);
    }
}

/// A sound outside of a call. It fades out when this is dropped.
pub struct Playing(#[expect(dead_code, reason = "keeps the sound alive")] Object);

impl Playing {
    pub fn start(device: Option<&str>, clip: &Clip, gain: f32, repeats: bool) -> Self {
        let device = device.map(str::to_owned);
        Self(Object::new(js::play_sound(
            device,
            clip.samples,
            clip.rate,
            clip.channels,
            gain,
            repeats,
        )))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum DeviceKind {
    #[serde(rename = "audioinput")]
    Microphone,
    #[serde(rename = "audiooutput")]
    Speaker,
    #[serde(rename = "videoinput")]
    Camera,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Device {
    pub kind: DeviceKind,
    pub id: String,
    pub name: String,
}

pub async fn devices() -> Result<Vec<Device>, RoomError> {
    let found = js::list_devices().await?.as_string().unwrap_or_default();
    serde_json::from_str(&found).map_err(RoomError::text)
}

pub(crate) fn size(value: &wasm_bindgen::JsValue) -> Option<(u32, u32)> {
    let size = value.dyn_ref::<Array>()?;
    let side = |index| size.get(index).as_f64().map(|side| side as u32);
    Some((side(0)?, side(1)?))
}
