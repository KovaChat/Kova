use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use super::{CHANNELS, CHUNK_SAMPLES};

const TARGET_SAMPLES: usize = 4 * CHUNK_SAMPLES;
const MAX_SAMPLES: usize = 12 * CHUNK_SAMPLES;

struct Voice<Id> {
    id: Id,
    samples: VecDeque<i16>,
    playing: bool,
    gain: f32,
}

struct Clip<Id> {
    id: Id,
    samples: Vec<i16>,
    position: usize,
    gain: f32,
}

pub(in crate::calls) struct Mixer<Id> {
    clips: Mutex<Vec<Clip<Id>>>,
    voices: Mutex<Vec<Voice<Id>>>,
    silent: AtomicBool,
}

impl<Id> Default for Mixer<Id> {
    fn default() -> Self {
        Self {
            clips: Mutex::default(),
            voices: Mutex::default(),
            silent: AtomicBool::default(),
        }
    }
}

impl<Id: PartialEq> Mixer<Id> {
    pub fn add(&self, id: Id) {
        self.voices.lock().expect("mixer lock").push(Voice {
            id,
            samples: VecDeque::with_capacity(MAX_SAMPLES + CHUNK_SAMPLES),
            playing: false,
            gain: 1.0,
        });
    }

    pub fn set_gain(&self, id: &Id, gain: f32) {
        let mut voices = self.voices.lock().expect("mixer lock");
        if let Some(voice) = voices.iter_mut().find(|voice| &voice.id == id) {
            voice.gain = gain;
        }
    }

    pub fn add_clip(&self, id: Id, samples: Vec<i16>, gain: f32) {
        self.clips.lock().expect("clip lock").push(Clip {
            id,
            samples,
            position: 0,
            gain,
        });
    }

    pub fn remove_clips(&self, id: &Id) {
        self.clips
            .lock()
            .expect("clip lock")
            .retain(|clip| &clip.id != id);
    }

    pub fn set_clip_gain(&self, id: &Id, gain: f32) {
        let mut clips = self.clips.lock().expect("clip lock");
        for clip in clips.iter_mut().filter(|clip| &clip.id == id) {
            clip.gain = gain;
        }
    }

    pub fn remove(&self, id: &Id) {
        self.voices
            .lock()
            .expect("mixer lock")
            .retain(|voice| &voice.id != id);
    }

    pub fn set_silent(&self, silent: bool) {
        self.silent.store(silent, Ordering::Relaxed);
    }

    pub fn push(&self, id: &Id, samples: &[i16]) {
        if self.silent.load(Ordering::Relaxed) {
            return;
        }
        let mut voices = self.voices.lock().expect("mixer lock");
        if let Some(voice) = voices.iter_mut().find(|voice| &voice.id == id) {
            voice.push(samples);
        }
    }

    pub fn mix(&self, output: &mut [f32; CHUNK_SAMPLES]) -> bool {
        output.fill(0.0);
        let mut clips = self.clips.lock().expect("clip lock");
        let clips_heard = !clips.is_empty();
        clips.retain_mut(|clip| clip.add_to(output));
        drop(clips);
        let mut voices = self.voices.lock().expect("mixer lock");
        voices
            .iter_mut()
            .fold(clips_heard, |heard, voice| voice.add_to(output) | heard)
    }
}

impl<Id> Clip<Id> {
    fn add_to(&mut self, output: &mut [f32; CHUNK_SAMPLES]) -> bool {
        let left = &self.samples[self.position..];
        for (mixed, sample) in output.iter_mut().zip(left) {
            *mixed += f32::from(*sample) * self.gain;
        }
        self.position += left.len().min(CHUNK_SAMPLES);
        self.position < self.samples.len()
    }
}

impl<Id> Voice<Id> {
    fn push(&mut self, samples: &[i16]) {
        self.samples.extend(samples);
        if self.samples.len() > MAX_SAMPLES {
            let excess = self.samples.len() - TARGET_SAMPLES;
            self.samples.drain(..excess - excess % CHANNELS);
        }
    }

    fn add_to(&mut self, output: &mut [f32; CHUNK_SAMPLES]) -> bool {
        if !self.playing {
            self.playing = self.samples.len() >= TARGET_SAMPLES;
        }
        if !self.playing {
            return false;
        }
        self.playing = self.samples.len() >= CHUNK_SAMPLES;
        let available = self.samples.len().min(CHUNK_SAMPLES);
        for (mixed, sample) in output.iter_mut().zip(self.samples.drain(..available)) {
            *mixed += f32::from(sample) * self.gain;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_wait_for_a_buffer_then_add_up() {
        let mixer = Mixer::default();
        let (a, b) = ("a", "b");
        let mut output = [0.0; CHUNK_SAMPLES];
        mixer.add(a);
        mixer.add(b);
        mixer.push(&a, &[100; CHUNK_SAMPLES]);
        assert!(!mixer.mix(&mut output));
        mixer.push(&a, &[100; TARGET_SAMPLES]);
        mixer.push(&b, &[-30; TARGET_SAMPLES]);
        assert!(mixer.mix(&mut output));
        assert!(output.iter().all(|sample| *sample == 70.0));
        mixer.remove(&a);
        assert!(mixer.mix(&mut output));
        assert!(output.iter().all(|sample| *sample == -30.0));
        mixer.set_gain(&b, 0.5);
        assert!(mixer.mix(&mut output));
        assert!(output.iter().all(|sample| *sample == -15.0));
    }

    #[test]
    fn a_clip_plays_once_from_start_to_end() {
        let mixer = Mixer::default();
        let mut output = [0.0; CHUNK_SAMPLES];
        mixer.add_clip("a", vec![100; CHUNK_SAMPLES + 2], 0.5);
        assert!(mixer.mix(&mut output));
        assert!(output.iter().all(|sample| *sample == 50.0));
        mixer.set_clip_gain(&"a", 1.0);
        assert!(mixer.mix(&mut output));
        assert_eq!(output[..3], [100.0, 100.0, 0.0]);
        assert!(!mixer.mix(&mut output));
    }

    #[test]
    fn a_voice_that_falls_behind_skips_to_the_newest_sound() {
        let mixer = Mixer::default();
        let a = "a";
        mixer.add(a);
        mixer.push(&a, &[1; MAX_SAMPLES]);
        mixer.push(&a, &[2; TARGET_SAMPLES]);
        let mut output = [0.0; CHUNK_SAMPLES];
        for _ in 0..TARGET_SAMPLES / CHUNK_SAMPLES {
            assert!(mixer.mix(&mut output));
            assert!(output.iter().all(|sample| *sample == 2.0));
        }
        assert!(mixer.mix(&mut output));
        assert!(!mixer.mix(&mut output));
    }
}
