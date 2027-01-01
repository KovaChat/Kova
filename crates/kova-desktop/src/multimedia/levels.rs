const SAMPLE_RATE: u64 = 48_000;
const LEVEL_WINDOW_SAMPLES: usize = 4_800;
const WAVEFORM_POINTS: usize = 64;
const FULL_SCALE: f32 = 32_768.0;
const BYTES_PER_SAMPLE: usize = 2;
const MILLIS_PER_SECOND: u64 = 1000;
pub const MAX_LENGTH_MS: u64 = 30 * 60 * MILLIS_PER_SECOND;

#[derive(Default)]
pub(super) struct Recording {
    levels: Vec<f32>,
    window_peak: f32,
    window_samples: usize,
    samples: u64,
}

pub struct VoiceClip {
    pub ogg: Vec<u8>,
    pub duration_ms: u64,
    pub waveform: Vec<f32>,
}

impl Recording {
    pub fn duration_ms(&self) -> u64 {
        self.samples * MILLIS_PER_SECOND / SAMPLE_RATE
    }

    pub fn measure(&mut self, bytes: &[u8]) {
        for sample in bytes.as_chunks::<BYTES_PER_SAMPLE>().0 {
            let value = f32::from(i16::from_le_bytes(*sample)).abs() / FULL_SCALE;
            self.window_peak = self.window_peak.max(value);
            self.window_samples += 1;
            self.samples += 1;
            if self.window_samples == LEVEL_WINDOW_SAMPLES {
                self.levels.push(self.window_peak);
                self.window_peak = 0.0;
                self.window_samples = 0;
            }
        }
    }

    /// The message, unless nothing was heard.
    pub fn clip(&self, ogg: Vec<u8>) -> Option<VoiceClip> {
        (self.samples > 0 && !ogg.is_empty()).then(|| VoiceClip {
            duration_ms: self.duration_ms(),
            waveform: waveform(&self.levels, WAVEFORM_POINTS),
            ogg,
        })
    }
}

fn waveform(levels: &[f32], points: usize) -> Vec<f32> {
    if levels.is_empty() {
        return Vec::new();
    }
    let buckets: Vec<f32> = (0..points.min(levels.len()))
        .map(|bucket| {
            let start = bucket * levels.len() / points.min(levels.len());
            let end = ((bucket + 1) * levels.len() / points.min(levels.len())).max(start + 1);
            levels[start..end].iter().copied().fold(0.0, f32::max)
        })
        .collect();
    let loudest = buckets.iter().copied().fold(0.0, f32::max);
    if loudest <= 0.0 {
        return buckets;
    }
    buckets.into_iter().map(|level| level / loudest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waveform_keeps_bucket_peaks_and_normalizes_to_the_loudest() {
        assert_eq!(waveform(&[0.1, 0.2, 0.4, 0.2], 2), vec![0.5, 1.0]);
        assert_eq!(waveform(&[0.2, 0.1], 8), vec![1.0, 0.5]);
        assert!(waveform(&[], 8).is_empty());
    }

    #[test]
    fn levels_take_the_peak_of_each_window() {
        let mut recording = Recording::default();
        let loud = i16::MAX.to_le_bytes();
        let bytes: Vec<u8> = (0..LEVEL_WINDOW_SAMPLES)
            .flat_map(|index| if index == 7 { loud } else { [0, 0] })
            .collect();
        recording.measure(&bytes);
        assert_eq!(recording.levels.len(), 1);
        assert!(recording.levels[0] > 0.99);
        assert_eq!(recording.samples, LEVEL_WINDOW_SAMPLES as u64);
    }
}
