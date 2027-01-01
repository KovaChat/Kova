use std::path::Path;

use js_sys::{Function, Uint8Array};
use kova_platform::fs;
use wasm_bindgen::{JsCast, closure::Closure, prelude::wasm_bindgen};

use crate::multimedia::updates::{Updates, VideoFrame};

const MIN_FRAME_SIDE: u32 = 2;
const BYTES_PER_PIXEL: usize = 4;

#[wasm_bindgen(module = "/src/multimedia/web/media.js")]
extern "C" {
    type Player;
    #[wasm_bindgen(constructor)]
    fn new(
        bytes: &[u8],
        width: u32,
        height: u32,
        position_ms: f64,
        shown: &Function,
        over: &Function,
    ) -> Player;
    #[wasm_bindgen(method, js_name = setPlaying)]
    fn set_playing(this: &Player, playing: bool);
    #[wasm_bindgen(method, js_name = setMuted)]
    fn set_muted(this: &Player, muted: bool);
    #[wasm_bindgen(method, js_name = setVolume)]
    fn set_volume(this: &Player, volume: f32);
    #[wasm_bindgen(method, js_name = setSize)]
    fn set_size(this: &Player, width: u32, height: u32);
    #[wasm_bindgen(method)]
    fn seek(this: &Player, position_ms: f64);
    #[wasm_bindgen(method)]
    fn position(this: &Player) -> Option<f64>;
    #[wasm_bindgen(method)]
    fn duration(this: &Player) -> Option<f64>;
    #[wasm_bindgen(method)]
    fn close(this: &Player);
}

pub struct Playback {
    player: Player,
    updates: Updates,
    _shown: Closure<dyn Fn(u32, u32, Uint8Array, Option<f64>)>,
    _over: Closure<dyn Fn(bool)>,
}

impl Playback {
    pub fn start(path: &Path, max_size: (u32, u32), position_ms: u64) -> Option<Self> {
        let bytes = fs::read(path).ok()?;
        let updates = Updates::default();
        let frames = updates.clone();
        let shown = Closure::<dyn Fn(u32, u32, Uint8Array, Option<f64>)>::new(
            move |width, height, pixels: Uint8Array, position: Option<f64>| {
                let mut bgra = pixels.to_vec();
                for pixel in bgra.as_chunks_mut::<BYTES_PER_PIXEL>().0 {
                    pixel.swap(0, 2);
                }
                frames.publish(|update| {
                    update.frame = Some(VideoFrame {
                        width,
                        height,
                        bgra,
                        position_ms: position.map(|position| position as u64),
                    });
                });
            },
        );
        let ends = updates.clone();
        let over = Closure::<dyn Fn(bool)>::new(move |failed| {
            ends.publish(|update| {
                update.failed = failed;
                update.ended = !failed;
            });
        });
        let (width, height) = at_least_visible(max_size);
        let player = Player::new(
            &bytes,
            width,
            height,
            position_ms as f64,
            shown.as_ref().unchecked_ref(),
            over.as_ref().unchecked_ref(),
        );
        Some(Self {
            player,
            updates,
            _shown: shown,
            _over: over,
        })
    }

    pub fn updates(&self) -> Updates {
        self.updates.clone()
    }

    pub fn set_playing(&self, playing: bool) {
        self.player.set_playing(playing);
        self.updates.publish(|_| ());
    }

    pub fn position_ms(&self) -> Option<u64> {
        self.player.position().map(|position| position as u64)
    }

    pub fn seek(&self, position_ms: u64) {
        self.player.seek(position_ms as f64);
    }

    pub fn set_muted(&self, muted: bool) {
        self.player.set_muted(muted);
    }

    pub fn set_volume(&self, level: f32) {
        self.player.set_volume(level.clamp(0.0, 1.0).powi(3));
    }

    pub fn set_max_size(&self, max_size: (u32, u32)) {
        let (width, height) = at_least_visible(max_size);
        self.player.set_size(width, height);
    }

    pub fn duration_ms(&self) -> Option<u64> {
        self.player.duration().map(|duration| duration as u64)
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.player.close();
    }
}

fn at_least_visible((width, height): (u32, u32)) -> (u32, u32) {
    (width.max(MIN_FRAME_SIDE), height.max(MIN_FRAME_SIDE))
}
