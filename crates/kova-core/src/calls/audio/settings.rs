use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::super::devices::DeviceChoice;

pub(in crate::calls) const PERCENT: f32 = 100.0;
pub const DEFAULT_VOLUME: u32 = 100;
pub const MAX_VOLUME: u32 = 200;

static INPUT_VOLUME: AtomicU32 = AtomicU32::new(DEFAULT_VOLUME);
static OUTPUT_VOLUME: AtomicU32 = AtomicU32::new(DEFAULT_VOLUME);
static NOISE_SUPPRESSION: AtomicBool = AtomicBool::new(true);

pub(crate) fn store(choice: &DeviceChoice) {
    INPUT_VOLUME.store(choice.input_volume.min(MAX_VOLUME), Ordering::Relaxed);
    OUTPUT_VOLUME.store(choice.output_volume.min(MAX_VOLUME), Ordering::Relaxed);
    NOISE_SUPPRESSION.store(choice.noise_suppression, Ordering::Relaxed);
}

pub(super) fn input_gain() -> f32 {
    INPUT_VOLUME.load(Ordering::Relaxed) as f32 / PERCENT
}

pub(super) fn output_gain() -> f32 {
    OUTPUT_VOLUME.load(Ordering::Relaxed) as f32 / PERCENT
}

pub(super) fn noise_suppression() -> bool {
    NOISE_SUPPRESSION.load(Ordering::Relaxed)
}
