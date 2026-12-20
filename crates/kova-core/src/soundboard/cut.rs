use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use ropus::{Application, Bitrate, Channels, Encoder, Signal};

use crate::calls::{CHANNELS, SAMPLE_RATE};

const FRAME: usize = SAMPLE_RATE as usize / 50;
const BITRATE: u32 = 128_000;
const MAX_PACKET_BYTES: usize = 4000;
const FADE_FRAMES: usize = SAMPLE_RATE as usize / 200;
const SERIAL: u32 = 1;
const VENDOR: &[u8] = b"Kova";

pub fn range(samples: &[i16], start_ms: u64, end_ms: u64) -> &[i16] {
    let frames = samples.len() / CHANNELS;
    let at = |ms: u64| {
        let frame = ms.saturating_mul(u64::from(SAMPLE_RATE)) / 1000;
        usize::try_from(frame).unwrap_or(usize::MAX).min(frames)
    };
    let (start, end) = (at(start_ms), at(end_ms));
    &samples[start * CHANNELS..end.max(start) * CHANNELS]
}

pub fn faded(samples: &[i16]) -> Vec<i16> {
    let frames = samples.len() / CHANNELS;
    let fade = FADE_FRAMES.min(frames / 2);
    samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let frame = index / CHANNELS;
            let edge = frame.min(frames - 1 - frame);
            if edge < fade {
                (i32::from(*sample) * edge as i32 / fade as i32) as i16
            } else {
                *sample
            }
        })
        .collect()
}

pub fn peaks(samples: &[i16], count: usize) -> Vec<f32> {
    let size = samples.len().div_ceil(count).max(1);
    samples
        .chunks(size)
        .map(|chunk| {
            let loudest = chunk.iter().map(|sample| sample.unsigned_abs()).max();
            f32::from(loudest.unwrap_or(0)) / f32::from(i16::MAX)
        })
        .map(|peak| peak.min(1.0))
        .collect()
}

pub fn encode(samples: &[i16]) -> Option<Vec<u8>> {
    let mut encoder = Encoder::builder(SAMPLE_RATE, Channels::Stereo, Application::Audio)
        .bitrate(Bitrate::try_bits(BITRATE).ok()?)
        .signal(Signal::Music)
        .build()
        .ok()?;
    let skipped = encoder.lookahead() as usize;
    let total = skipped + samples.len() / CHANNELS;
    let mut writer = PacketWriter::new(Vec::new());
    let page = PacketWriteEndInfo::EndPage;
    writer
        .write_packet(head(skipped as u16), SERIAL, page, 0)
        .ok()?;
    writer.write_packet(tags(), SERIAL, page, 0).ok()?;
    let count = total.div_ceil(FRAME);
    let mut chunks = samples.chunks(FRAME * CHANNELS);
    for index in 1..=count {
        let mut frame = [0; FRAME * CHANNELS];
        if let Some(chunk) = chunks.next() {
            frame[..chunk.len()].copy_from_slice(chunk);
        }
        let mut packet = vec![0; MAX_PACKET_BYTES];
        let length = encoder.encode(&frame, &mut packet).ok()?;
        packet.truncate(length);
        let end = if index == count {
            PacketWriteEndInfo::EndStream
        } else {
            PacketWriteEndInfo::NormalPacket
        };
        let position = (index * FRAME).min(total) as u64;
        writer.write_packet(packet, SERIAL, end, position).ok()?;
    }
    Some(writer.into_inner())
}

fn head(skipped: u16) -> Vec<u8> {
    let mut head = b"OpusHead\x01".to_vec();
    head.push(CHANNELS as u8);
    head.extend(skipped.to_le_bytes());
    head.extend(SAMPLE_RATE.to_le_bytes());
    head.extend([0, 0, 0]);
    head
}

fn tags() -> Vec<u8> {
    let mut tags = b"OpusTags".to_vec();
    tags.extend((VENDOR.len() as u32).to_le_bytes());
    tags.extend(VENDOR);
    tags.extend(0u32.to_le_bytes());
    tags
}

#[cfg(test)]
mod tests {
    use super::{super::decode::decode, *};

    fn tone(frames: usize) -> Vec<i16> {
        (0..frames)
            .flat_map(|frame| {
                let angle = frame as f32 * 440.0 * std::f32::consts::TAU / SAMPLE_RATE as f32;
                [(angle.sin() * 12_000.0) as i16; CHANNELS]
            })
            .collect()
    }

    #[test]
    fn a_cut_holds_only_the_chosen_part() {
        let samples: Vec<i16> = (0..SAMPLE_RATE as i32 / 10)
            .flat_map(|frame| [frame as i16; CHANNELS])
            .collect();
        let cut = range(&samples, 10, 20);
        assert_eq!(cut.len(), SAMPLE_RATE as usize / 100 * CHANNELS);
        assert_eq!(cut[0], 480);
        assert!(range(&samples, 500, 900).is_empty());
        assert!(range(&samples, 20, 10).is_empty());
        assert_eq!(range(&samples, 0, u64::MAX).len(), samples.len());
    }

    #[test]
    fn an_encoded_sound_plays_back_at_the_same_length_and_pitch() {
        let samples = tone(SAMPLE_RATE as usize / 2);
        let file = encode(&samples).unwrap();
        assert!(file.len() < 20_000);
        let heard = decode(file, 15).unwrap();
        let (sent, got) = (samples.len() / CHANNELS, heard.len() / CHANNELS);
        assert!(got.abs_diff(sent) <= FRAME, "{got} frames");
        let crossings = heard
            .chunks(CHANNELS)
            .map(|frame| frame[0])
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|pair| pair[0] < 0 && pair[1] >= 0)
            .count();
        assert!((215..=225).contains(&crossings), "{crossings}");
    }

    #[test]
    fn peaks_follow_the_loudest_part() {
        let mut samples = vec![0; 100];
        samples[60] = i16::MIN;
        let peaks = peaks(&samples, 10);
        assert_eq!(peaks.len(), 10);
        assert_eq!(peaks[6], 1.0);
        assert!(peaks[..6].iter().all(|peak| *peak == 0.0));
    }
}
