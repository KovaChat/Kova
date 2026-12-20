use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use livekit::webrtc::audio_source::native::NativeAudioSource;
use screencapturekit::prelude::{
    CMSampleBuffer, CMTime, SCContentFilter, SCError, SCRunningApplication, SCShareableContent,
    SCStream, SCStreamConfiguration, SCStreamOutputType,
};
use tokio::sync::oneshot;

use super::{ACTION, AudioApp, CHANNELS, Chunker, SAMPLE_RATE, ShareAudio};
use crate::Error;

const CHECK_INTERVAL: Duration = Duration::from_millis(200);
const PICTURE_SIZE: u32 = 2;
const PICTURE_INTERVAL: CMTime = CMTime::new(1, 1);
const SAMPLE_BYTES: usize = size_of::<f32>();

pub(super) fn run(
    target: ShareAudio,
    source: NativeAudioSource,
    running: Arc<AtomicBool>,
    ready: oneshot::Sender<Result<(), Error>>,
) {
    match open(target, source) {
        Ok(stream) => {
            let _ = ready.send(Ok(()));
            while running.load(Ordering::Acquire) {
                thread::sleep(CHECK_INTERVAL);
            }
            let _ = stream.stop_capture();
        }
        Err(error) => {
            let _ = ready.send(Err(Error::matrix(ACTION)(&error)));
        }
    }
}

fn open(target: ShareAudio, source: NativeAudioSource) -> Result<SCStream, SCError> {
    let content = SCShareableContent::get()?;
    let displays = content.displays();
    let display = displays
        .first()
        .ok_or_else(|| SCError::NoShareableContent("no display".into()))?;
    let applications = content.applications();
    let filter = SCContentFilter::create().with_display(display);
    let filter = match target {
        ShareAudio::App(process) => {
            let chosen: Vec<&SCRunningApplication> = applications
                .iter()
                .filter(|application| application.process_id() as u32 == process)
                .collect();
            filter.with_including_applications(&chosen, &[])
        }
        ShareAudio::System | ShareAudio::Off => filter.with_excluding_windows(&[]),
    }
    .build()?;
    let configuration = SCStreamConfiguration::new()
        .with_width(PICTURE_SIZE)
        .with_height(PICTURE_SIZE)
        .with_minimum_frame_interval(&PICTURE_INTERVAL)
        .with_captures_audio(true)
        .with_excludes_current_process_audio(true)
        .with_sample_rate(SAMPLE_RATE as i32)
        .with_channel_count(CHANNELS as i32);
    let chunker = Mutex::new(Chunker::new(source));
    let mut stream = SCStream::new(&filter, &configuration)?;
    stream.add_output_handler(
        move |buffer: CMSampleBuffer, _: SCStreamOutputType| {
            if let Ok(buffers) = buffer.audio_buffer_list()
                && let (Some(left), Some(right)) = (buffers.get(0), buffers.get(1))
            {
                chunker
                    .lock()
                    .expect("audio chunker lock")
                    .push_samples(interleaved(left.data(), right.data()));
            }
        },
        SCStreamOutputType::Audio,
    )?;
    stream.start_capture()?;
    Ok(stream)
}

fn interleaved(left: &[u8], right: &[u8]) -> impl Iterator<Item = i16> {
    samples(left)
        .zip(samples(right))
        .flat_map(|(left, right)| [left, right])
}

fn samples(plane: &[u8]) -> impl Iterator<Item = i16> {
    plane
        .as_chunks::<SAMPLE_BYTES>()
        .0
        .iter()
        .map(|sample| (f32::from_ne_bytes(*sample) * f32::from(i16::MAX)) as i16)
}

pub(super) fn apps() -> Vec<AudioApp> {
    SCShareableContent::get()
        .map(|content| content.applications())
        .unwrap_or_default()
        .iter()
        .map(|application| AudioApp {
            serial: application.process_id() as u32,
            name: application.application_name().into(),
        })
        .filter(|app| app.serial != std::process::id() && !app.name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_planes_become_one_stereo_stream() {
        let plane = |samples: [f32; 2]| samples.map(f32::to_ne_bytes).concat();
        let stereo: Vec<i16> = interleaved(&plane([0.0, 1.0]), &plane([-1.0, 2.0])).collect();
        assert_eq!(stereo, [0, -i16::MAX, i16::MAX, i16::MAX]);
    }
}
