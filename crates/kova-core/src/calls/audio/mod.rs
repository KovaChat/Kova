#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
mod desktop;
#[cfg(not(target_family = "wasm"))]
mod microphone;
#[cfg(not(target_family = "wasm"))]
pub(super) mod mixer;
#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) mod phone;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[cfg_attr(target_family = "wasm", path = "playing_web.rs")]
mod playing;
#[cfg(not(target_family = "wasm"))]
mod processor;
pub(super) mod settings;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod sounds;
#[cfg(not(target_family = "wasm"))]
mod speaker;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
pub(crate) use native::CallAudio;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) use phone::Ringtone;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(super) use sounds::Ringtone;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use sounds::{Chime, set_rings};
#[cfg(target_family = "wasm")]
pub(crate) use web::CallAudio;

pub(crate) const SAMPLE_RATE: u32 = 48_000;
pub(crate) const CHANNELS: usize = 2;
#[cfg(not(target_family = "wasm"))]
pub(super) const CHUNKS_PER_SECOND: u32 = 100;
#[cfg(not(target_family = "wasm"))]
pub const CHUNK_FRAMES: usize = (SAMPLE_RATE / CHUNKS_PER_SECOND) as usize;
#[cfg(not(target_family = "wasm"))]
pub(super) const CHUNK_SAMPLES: usize = CHUNK_FRAMES * CHANNELS;
