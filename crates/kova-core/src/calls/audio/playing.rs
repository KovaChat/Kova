use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use cpal::{
    StreamConfig,
    traits::{DeviceTrait, StreamTrait},
};

use super::{
    CHANNELS, SAMPLE_RATE, settings,
    sounds::{VOLUME, samples},
};
use crate::calls::devices::{self, Direction};

const OUTPUT_DELAY: Duration = Duration::from_millis(300);
const LONGEST_CHIME: Duration = Duration::from_secs(4);
const FADE: Duration = Duration::from_millis(30);

// A sound that ends when this is dropped.
pub(super) struct Playing {
    _playing: mpsc::Sender<()>,
}

impl Playing {
    pub fn once(bytes: &'static [u8]) -> Self {
        let (playing, replaced) = mpsc::channel();
        thread::spawn(move || {
            let sound = samples(bytes);
            let seconds = (sound.len() / CHANNELS) as f64 / f64::from(SAMPLE_RATE);
            let length = (Duration::from_secs_f64(seconds) + OUTPUT_DELAY).min(LONGEST_CHIME);
            let fades = Arc::new(AtomicBool::new(false));
            if let Ok(_stream) = play(sound, false, fades.clone()) {
                let _ = replaced.recv_timeout(length);
                fades.store(true, Ordering::Relaxed);
                thread::sleep(FADE + OUTPUT_DELAY);
            }
        });
        Self { _playing: playing }
    }

    pub fn again_and_again(bytes: &'static [u8]) -> Self {
        let (playing, stopped) = mpsc::channel();
        thread::spawn(move || {
            if let Ok(_stream) = play(samples(bytes), true, Arc::default()) {
                let _ = stopped.recv();
            }
        });
        Self { _playing: playing }
    }
}

fn play(
    sound: Vec<i16>,
    repeats: bool,
    fades: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error> {
    let device = devices::find(
        Direction::Output,
        devices::chosen(Direction::Output).as_deref(),
    )
    .ok_or(cpal::ErrorKind::DeviceNotAvailable)?;
    let config: StreamConfig = device.default_output_config()?.into();
    let channels = usize::from(config.channels);
    let step = f64::from(SAMPLE_RATE) / f64::from(config.sample_rate);
    let length = (sound.len() / CHANNELS) as f64;
    let mut position = 0.0;
    let mut level = 1.0;
    let fall = 1.0 / (FADE.as_secs_f32() * config.sample_rate as f32);
    let stream = device.build_output_stream(
        config,
        move |samples: &mut [f32], _| {
            let gain = VOLUME * settings::output_gain();
            let fades = fades.load(Ordering::Relaxed);
            for frame in samples.chunks_mut(channels) {
                if position >= length {
                    frame.fill(0.0);
                    continue;
                }
                if fades {
                    level = f32::max(level - fall, 0.0);
                }
                let heard = frame_at(&sound, position);
                for (channel, sample) in frame.iter_mut().enumerate() {
                    *sample = heard[channel % CHANNELS] * gain * level;
                }
                position += step;
                if repeats {
                    position %= length;
                }
            }
        },
        |_| {},
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn frame_at(sound: &[i16], position: f64) -> [f32; CHANNELS] {
    let (frames, _) = sound.as_chunks::<CHANNELS>();
    let before = frames[position as usize % frames.len()];
    let after = frames[(position as usize + 1) % frames.len()];
    let share = position.fract() as f32;
    std::array::from_fn(|channel| {
        let (from, to) = (f32::from(before[channel]), f32::from(after[channel]));
        (from + (to - from) * share) / f32::from(i16::MAX)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_between_two_frames_mixes_them_and_wraps_around() {
        let sound = [0, i16::MAX, i16::MAX, 0];
        assert_eq!(frame_at(&sound, 0.5), [0.5, 0.5]);
        assert_eq!(frame_at(&sound, 1.5), [0.5, 0.5]);
        assert_eq!(frame_at(&sound, 1.0), [1.0, 0.0]);
    }
}
