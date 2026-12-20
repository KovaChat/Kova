use std::time::Duration;

use kova_core::phone;

const SAMPLE_BYTES: usize = 2;

#[derive(uniffi::Record)]
pub struct PictureSize {
    pub width: u32,
    pub height: u32,
}

#[uniffi::export]
pub fn recorded(samples: Vec<u8>, latency_ms: u32) {
    let mut chunk = [0; phone::RECORDED_SAMPLES];
    for (sample, bytes) in chunk.iter_mut().zip(samples.as_chunks::<SAMPLE_BYTES>().0) {
        *sample = i16::from_le_bytes(*bytes);
    }
    phone::recorded(&chunk, Duration::from_millis(latency_ms.into()));
}

#[uniffi::export]
pub fn screen_sound(samples: Vec<u8>) {
    phone::screen_sound(samples);
}

#[uniffi::export]
pub fn next_sound(latency_ms: u32) -> Vec<u8> {
    phone::next_sound(Duration::from_millis(latency_ms.into()))
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

#[uniffi::export]
pub async fn next_picture(feed_id: String, width: u32, height: u32) -> Option<PictureSize> {
    let (width, height) = phone::next_picture(&feed_id, (width, height)).await?;
    Some(PictureSize { width, height })
}
