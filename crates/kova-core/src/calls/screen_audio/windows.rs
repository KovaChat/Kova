use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use livekit::webrtc::audio_source::native::NativeAudioSource;
use tokio::sync::oneshot;
use wasapi::{
    AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WasapiError, WaveFormat,
    initialize_mta,
};

use super::{ACTION, AudioApp, CHANNELS, Chunker, SAMPLE_RATE, ShareAudio};
use crate::Error;
use crate::one_line;

const SAMPLE_BITS: usize = 16;
const WAIT_MS: u32 = 200;

pub(super) fn run(
    target: ShareAudio,
    source: NativeAudioSource,
    running: Arc<AtomicBool>,
    ready: oneshot::Sender<Result<(), Error>>,
) {
    let chunker = Chunker::new(source);
    let client = match target {
        ShareAudio::App(process) => open(process, true),
        ShareAudio::System | ShareAudio::Off => open(std::process::id(), false),
    };
    match client {
        Ok(client) => {
            let _ = ready.send(Ok(()));
            let _ = record(client, chunker, &running);
        }
        Err(error) => {
            let _ = ready.send(Err(Error::matrix(ACTION)(&error)));
        }
    }
}

fn open(process: u32, include: bool) -> Result<AudioClient, WasapiError> {
    let _ = initialize_mta().ok();
    let format = WaveFormat::new(
        SAMPLE_BITS,
        SAMPLE_BITS,
        SampleType::Int,
        SAMPLE_RATE as usize,
        CHANNELS as usize,
        None,
    );
    let mut client = AudioClient::new_application_loopback_client(process, include)?;
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 0,
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    Ok(client)
}

fn record(
    client: AudioClient,
    mut chunker: Chunker,
    running: &AtomicBool,
) -> Result<(), WasapiError> {
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    let mut samples = VecDeque::new();
    client.start_stream()?;
    while running.load(Ordering::Acquire) {
        while capture.get_next_packet_size()?.unwrap_or(0) > 0 {
            capture.read_from_device_to_deque(&mut samples)?;
        }
        chunker.push(samples.make_contiguous());
        samples.clear();
        let _ = event.wait_for_event(WAIT_MS);
    }
    client.stop_stream()
}

pub(super) fn apps() -> Vec<AudioApp> {
    let _ = initialize_mta().ok();
    sessions().unwrap_or_default()
}

fn sessions() -> Result<Vec<AudioApp>, WasapiError> {
    let sessions = DeviceEnumerator::new()?
        .get_default_device(Direction::Render)?
        .get_iaudiosessionmanager()?
        .get_audiosessionenumerator()?;
    let mut apps: Vec<AudioApp> = Vec::new();
    for index in 0..sessions.get_count()? {
        let session = sessions.get_session(index)?;
        let process = session.get_process_id()?;
        let name = session
            .get_session_identifier()
            .ok()
            .and_then(|identifier| program(&identifier).map(str::to_owned));
        if let Some(name) = name
            && process != std::process::id()
            && apps.iter().all(|app| app.serial != process)
        {
            apps.push(AudioApp {
                serial: process,
                name: one_line(&name).into(),
            });
        }
    }
    Ok(apps)
}

fn program(identifier: &str) -> Option<&str> {
    let path = identifier.split('|').nth(1)?.split("%b").next()?;
    let file = path.rsplit('\\').next()?;
    Some(file.strip_suffix(".exe").unwrap_or(file)).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_identifiers_name_their_program() {
        let identifier = r"{0.0.0.00000000}.{id}|\Device\HarddiskVolume3\Apps\firefox.exe%b{0000}";
        assert_eq!(program(identifier), Some("firefox"));
        assert_eq!(program("{0.0.0.00000000}.{id}|#%b{0000}"), Some("#"));
        assert_eq!(program("nothing"), None);
    }
}
