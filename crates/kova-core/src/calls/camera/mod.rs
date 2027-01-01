#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
mod desktop;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) mod phone;
#[cfg(any(target_os = "android", target_os = "ios", test))]
mod range;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
use livekit::webrtc::{native::yuv_helper, prelude::I420Buffer};

#[cfg(not(any(target_os = "android", target_os = "ios", target_family = "wasm")))]
pub(crate) use desktop::{cameras, run, watch};
#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) use phone::{run, watch};
#[cfg(target_family = "wasm")]
pub(crate) use web::{run, watch};

#[cfg(not(target_family = "wasm"))]
fn nv12_to_i420(raw: &[u8], width: u32, height: u32) -> I420Buffer {
    let (luma, chroma) = raw.split_at(width as usize * height as usize);
    let mut buffer = I420Buffer::new(width, height);
    let (stride_y, stride_u, stride_v) = buffer.strides();
    let (y, u, v) = buffer.data_mut();
    yuv_helper::nv12_to_i420(
        luma,
        width,
        chroma,
        width,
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
