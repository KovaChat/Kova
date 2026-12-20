use std::io::Cursor;

use opus_decoder::OpusDecoder;
use symphonia::core::{
    codecs::audio::{
        AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_OPUS,
    },
    errors::Error as DecodeError,
    formats::{FormatOptions, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    packet::Packet,
};

use crate::calls::{CHANNELS, SAMPLE_RATE};

const MAX_INPUT_CHANNELS: usize = 8;
const SAMPLE_RATES: std::ops::RangeInclusive<u32> = 8_000..=192_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplayable {
    Unknown,
    TooLong,
}

struct Decoded<'a> {
    rate: u32,
    channels: usize,
    samples: &'a [i16],
}

enum Decoder {
    Opus(Box<OpusDecoder>, Vec<i16>),
    Other(Box<dyn AudioDecoder>, Vec<i16>),
}

impl Decoder {
    fn new(parameters: &AudioCodecParameters) -> Option<Self> {
        if parameters.codec == CODEC_ID_OPUS {
            let decoder = OpusDecoder::new(SAMPLE_RATE, CHANNELS).ok()?;
            let room = decoder.max_frame_size_per_channel() * CHANNELS;
            return Some(Self::Opus(Box::new(decoder), vec![0; room]));
        }
        symphonia::default::get_codecs()
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())
            .ok()
            .map(|decoder| Self::Other(decoder, Vec::new()))
    }

    fn decode(&mut self, packet: &Packet) -> Result<Option<Decoded<'_>>, Unplayable> {
        match self {
            Self::Opus(decoder, samples) => match decoder.decode(&packet.data, samples, false) {
                Ok(frames) => Ok(Some(Decoded {
                    rate: SAMPLE_RATE,
                    channels: CHANNELS,
                    samples: &samples[..frames * CHANNELS],
                })),
                Err(_) => Ok(None),
            },
            Self::Other(decoder, samples) => match decoder.decode(packet) {
                Ok(audio) => {
                    let (rate, channels) = (audio.spec().rate(), audio.spec().channels().count());
                    samples.resize(audio.samples_interleaved(), 0);
                    audio.copy_to_slice_interleaved(&mut *samples);
                    Ok(Some(Decoded {
                        rate,
                        channels,
                        samples,
                    }))
                }
                Err(DecodeError::DecodeError(_)) => Ok(None),
                Err(_) => Err(Unplayable::Unknown),
            },
        }
    }
}

pub fn decode(bytes: Vec<u8>, longest_seconds: usize) -> Result<Vec<i16>, Unplayable> {
    let (mut rate, mut stereo) = (SAMPLE_RATE, Vec::new());
    stream(
        Box::new(Cursor::new(bytes)),
        longest_seconds,
        |known, frames| {
            rate = known;
            stereo.extend(frames);
            Ok(())
        },
    )?;
    let samples = resample(&stereo, rate);
    if samples.is_empty() {
        return Err(Unplayable::Unknown);
    }
    Ok(samples)
}

pub fn stream(
    source: Box<dyn MediaSource>,
    longest_seconds: usize,
    mut sink: impl FnMut(u32, &mut dyn Iterator<Item = i16>) -> Result<(), Unplayable>,
) -> Result<(), Unplayable> {
    let source = MediaSourceStream::new(source, Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &Hint::new(),
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| Unplayable::Unknown)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or(Unplayable::Unknown)?;
    let track_id = track.id;
    let mut decoder = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .and_then(Decoder::new)
        .ok_or(Unplayable::Unknown)?;
    let mut known_rate = None;
    let mut frames = 0;
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != track_id {
            continue;
        }
        let Some(Decoded {
            rate,
            channels,
            samples,
        }) = decoder.decode(&packet)?
        else {
            continue;
        };
        if !SAMPLE_RATES.contains(&rate)
            || !(1..=MAX_INPUT_CHANNELS).contains(&channels)
            || *known_rate.get_or_insert(rate) != rate
        {
            return Err(Unplayable::Unknown);
        }
        frames += samples.len() / channels;
        if frames > longest_seconds * rate as usize {
            return Err(Unplayable::TooLong);
        }
        let right = usize::from(channels > 1);
        sink(
            rate,
            &mut samples
                .chunks_exact(channels)
                .flat_map(|frame| [frame[0], frame[right]]),
        )?;
    }
    known_rate.map(drop).ok_or(Unplayable::Unknown)
}

fn resample(stereo: &[i16], rate: u32) -> Vec<i16> {
    if rate == SAMPLE_RATE {
        return stereo.to_vec();
    }
    let (frames, _) = stereo.as_chunks::<CHANNELS>();
    let count = frames.len() as u64 * u64::from(SAMPLE_RATE) / u64::from(rate);
    (0..count)
        .flat_map(|index| {
            let position = index as f64 * f64::from(rate) / f64::from(SAMPLE_RATE);
            let before = frames[position as usize];
            let after = frames.get(position as usize + 1).copied().unwrap_or(before);
            let share = position.fract();
            std::array::from_fn::<i16, CHANNELS, _>(|channel| {
                let (from, to) = (f64::from(before[channel]), f64::from(after[channel]));
                (from + (to - from) * share) as i16
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONGEST: usize = 15;

    fn wav(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data = (samples.len() * 2) as u32;
        let block = channels * 2;
        let mut file = b"RIFF".to_vec();
        file.extend((36 + data).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(channels.to_le_bytes());
        file.extend(rate.to_le_bytes());
        file.extend((rate * u32::from(block)).to_le_bytes());
        file.extend(block.to_le_bytes());
        file.extend(16u16.to_le_bytes());
        file.extend(b"data");
        file.extend(data.to_le_bytes());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }

    #[test]
    fn a_mono_file_at_another_rate_becomes_call_audio() {
        let samples = decode(wav(24_000, 1, &[1000; 2400]), LONGEST).unwrap();
        assert_eq!(samples.len(), SAMPLE_RATE as usize / 10 * CHANNELS);
        assert!(samples.iter().all(|sample| *sample == 1000));
    }

    #[test]
    fn long_and_broken_files_are_refused() {
        let long = vec![0; 8_000 * (LONGEST + 1)];
        assert_eq!(
            decode(wav(8_000, 1, &long), LONGEST),
            Err(Unplayable::TooLong)
        );
        assert_eq!(
            decode(b"not a sound".to_vec(), LONGEST),
            Err(Unplayable::Unknown)
        );
        assert_eq!(
            decode(wav(1, 1, &[0; 10]), LONGEST),
            Err(Unplayable::Unknown)
        );
    }
}
