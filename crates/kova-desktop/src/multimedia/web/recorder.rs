use std::{cell::RefCell, rc::Rc};

use gpui::{App, Task};
use js_sys::{Function, Uint8Array};
use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};

use crate::multimedia::levels::{Recording, VoiceClip};

const BITRATE: u32 = 32_000;
const SAMPLES_PER_MILLISECOND: f64 = 48.0;
const MICROSECONDS_PER_MILLISECOND: f64 = 1000.0;
const STREAM: u32 = 1;
// Opus in Ogg, RFC 7845: version 1, one channel, 312 samples before the sound, 48 kHz.
const HEAD: &[u8] = b"OpusHead\x01\x01\x38\x01\x80\xbb\x00\x00\x00\x00\x00";
const TAGS: &[u8] = b"OpusTags\x04\x00\x00\x00Kova\x00\x00\x00\x00";

#[wasm_bindgen(module = "/src/multimedia/web/media.js")]
extern "C" {
    type Voice;
    #[wasm_bindgen(constructor)]
    fn new(
        device: Option<&str>,
        bitrate: u32,
        heard: &Function,
        packed: &Function,
        failed: &Function,
    ) -> Voice;
    #[wasm_bindgen(method)]
    fn pause(this: &Voice);
    #[wasm_bindgen(method, catch)]
    async fn finish(this: &Voice) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(method)]
    fn close(this: &Voice);
}

#[derive(Default)]
struct Recorded {
    levels: Recording,
    head: Option<Vec<u8>>,
    packets: Vec<(Vec<u8>, u64)>,
    failed: bool,
}

pub struct Recorder {
    voice: Voice,
    recorded: Rc<RefCell<Recorded>>,
    _heard: Closure<dyn Fn(Uint8Array)>,
    _packed: Closure<dyn Fn(Uint8Array, f64, Option<Uint8Array>)>,
    _failed: Closure<dyn Fn(String)>,
}

impl Recorder {
    pub fn start(microphone: Option<&str>) -> Option<Self> {
        let recorded = Rc::<RefCell<Recorded>>::default();
        let levels = recorded.clone();
        let heard = Closure::<dyn Fn(Uint8Array)>::new(move |samples: Uint8Array| {
            levels.borrow_mut().levels.measure(&samples.to_vec());
        });
        let packets = recorded.clone();
        let packed = Closure::<dyn Fn(Uint8Array, f64, Option<Uint8Array>)>::new(
            move |packet: Uint8Array, microseconds: f64, head: Option<Uint8Array>| {
                let samples = microseconds / MICROSECONDS_PER_MILLISECOND * SAMPLES_PER_MILLISECOND;
                let mut recorded = packets.borrow_mut();
                recorded
                    .packets
                    .push((packet.to_vec(), samples.round() as u64));
                if let Some(head) = head {
                    recorded.head = Some(head.to_vec());
                }
            },
        );
        let problem = recorded.clone();
        let failed = Closure::<dyn Fn(String)>::new(move |reason| {
            log::warn!("the recording stopped: {reason}");
            problem.borrow_mut().failed = true;
        });
        let voice = Voice::new(
            microphone,
            BITRATE,
            heard.as_ref().unchecked_ref(),
            packed.as_ref().unchecked_ref(),
            failed.as_ref().unchecked_ref(),
        );
        Some(Self {
            voice,
            recorded,
            _heard: heard,
            _packed: packed,
            _failed: failed,
        })
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.recorded.borrow().levels.duration_ms()
    }

    pub fn pause(&self) {
        self.voice.pause();
    }

    /// Says whether the microphone stopped working.
    pub fn failed(&self) -> bool {
        self.recorded.borrow().failed
    }

    pub fn finish(self, cx: &App) -> Task<Option<VoiceClip>> {
        cx.spawn(async move |_| {
            self.voice.finish().await.ok()?;
            let recorded = self.recorded.take();
            let ogg = in_ogg(recorded.head.as_deref(), recorded.packets).ok()?;
            recorded.levels.clip(ogg)
        })
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.voice.close();
    }
}

fn in_ogg(head: Option<&[u8]>, packets: Vec<(Vec<u8>, u64)>) -> std::io::Result<Vec<u8>> {
    let head = head
        .filter(|head| head.starts_with(b"OpusHead"))
        .unwrap_or(HEAD);
    let mut ogg = Vec::new();
    let mut writer = PacketWriter::new(&mut ogg);
    writer.write_packet(head.to_vec(), STREAM, PacketWriteEndInfo::EndPage, 0)?;
    writer.write_packet(TAGS, STREAM, PacketWriteEndInfo::EndPage, 0)?;
    let last = packets.len().saturating_sub(1);
    let mut played = 0;
    for (index, (packet, samples)) in packets.into_iter().enumerate() {
        played += samples;
        let end = if index == last {
            PacketWriteEndInfo::EndStream
        } else {
            PacketWriteEndInfo::NormalPacket
        };
        writer.write_packet(packet, STREAM, end, played)?;
    }
    Ok(ogg)
}
