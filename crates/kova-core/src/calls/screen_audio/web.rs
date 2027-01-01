use livekit::webrtc::audio_source::native::NativeAudioSource;

use super::ACTION;
use crate::{Error, calls::ShareAudio};

const NO_SOUND: &str =
    "The browser shares no sound of that. Share a tab, and turn on its sound in the dialog.";

pub(crate) struct SoundCapture {
    pub source: NativeAudioSource,
}

impl SoundCapture {
    pub(crate) async fn start(_: ShareAudio) -> Result<Self, Error> {
        let source = NativeAudioSource::new();
        match source.open_screen_sound().await {
            Ok(true) => Ok(Self { source }),
            Ok(false) => Err(Error::Refused {
                action: ACTION,
                reason: NO_SOUND,
            }),
            Err(error) => Err(Error::text(ACTION, error)),
        }
    }

    pub(super) fn end(&self) {
        self.source.stop();
    }
}

impl Drop for SoundCapture {
    fn drop(&mut self) {
        self.end();
    }
}
