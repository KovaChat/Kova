use std::path::PathBuf;

use gpui::{App, Task};
use js_sys::{Array, Uint8Array};
use kova_core::{MediaDetails, VideoThumbnail};
use kova_platform::fs;
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};

const THUMBNAIL_WIDTH: u32 = 800;
const THUMBNAIL_HEIGHT: u32 = 600;
const JPEG_QUALITY: f32 = 0.8;

#[wasm_bindgen(module = "/src/multimedia/web/media.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn probe(
        bytes: Uint8Array,
        width: u32,
        height: u32,
        quality: f32,
    ) -> Result<JsValue, JsValue>;
}

pub fn probe_video(path: PathBuf, cx: &App) -> Task<Option<MediaDetails>> {
    cx.spawn(async move |_| {
        let bytes = Uint8Array::from(fs::read(path).ok()?.as_slice());
        let seen = probe(bytes, THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT, JPEG_QUALITY);
        let seen: Array = seen.await.ok()?.dyn_into().ok()?;
        let number = |index| seen.get(index).as_f64();
        Some(MediaDetails::Video {
            width: number(0)? as u32,
            height: number(1)? as u32,
            duration_ms: number(2)? as u64,
            thumbnail: Some(VideoThumbnail {
                width: number(3)? as u32,
                height: number(4)? as u32,
                jpeg: seen.get(5).dyn_into::<Uint8Array>().ok()?.to_vec(),
            }),
        })
    })
}
