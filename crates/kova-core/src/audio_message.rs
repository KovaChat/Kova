use std::{path::Path, sync::Arc};

use matrix_sdk::ruma::events::room::message::{AudioMessageEventContent, FileMessageEventContent};

use crate::{
    Audio, MediaRef, media,
    timeline_item::{caption, file_name, milliseconds},
};

const VOICE_SENT_AS_FILE: &str = "voice-message.m4a";

pub(crate) fn from_audio(content: &AudioMessageEventContent) -> Audio {
    let info = content.info.as_deref();
    let details = content.audio.as_ref();
    Audio {
        media: MediaRef::new(&content.source),
        name: file_name(content.filename.as_deref(), &content.body),
        size: info.and_then(|info| info.size).map(u64::from),
        duration_ms: details
            .map(|details| details.duration)
            .or_else(|| info.and_then(|info| info.duration))
            .map(milliseconds),
        waveform: details
            .filter(|details| !details.waveform.is_empty())
            .map(|details| {
                details
                    .waveform
                    .iter()
                    .map(|amplitude| u16::try_from(u64::from(amplitude.get())).unwrap_or(u16::MAX))
                    .collect()
            }),
        voice: content.voice.is_some(),
        caption: caption(content.caption(), content.formatted_caption()),
    }
}

// Some clients send audio as a plain file, Kova for iOS did so before 1.0.0-rc.3.
pub(crate) fn from_file(content: &FileMessageEventContent) -> Option<Audio> {
    let info = content.info.as_deref();
    let name: Arc<str> = file_name(content.filename.as_deref(), &content.body);
    let sent_type = info
        .and_then(|info| info.mimetype.as_deref())
        .and_then(|sent| sent.parse::<mime::Mime>().ok())
        .filter(|sent| *sent != mime::APPLICATION_OCTET_STREAM);
    let mime_type = sent_type.unwrap_or_else(|| media::mime_type(Path::new(&*name)));
    (mime_type.type_() == mime::AUDIO).then(|| Audio {
        media: MediaRef::new(&content.source),
        size: info.and_then(|info| info.size).map(u64::from),
        duration_ms: None,
        waveform: None,
        voice: &*name == VOICE_SENT_AS_FILE,
        caption: caption(content.caption(), content.formatted_caption()),
        name,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn audio(name: &str, mime_type: &str) -> Option<Audio> {
        let content = json!({
            "body": name,
            "url": "mxc://x.org/a",
            "info": { "mimetype": mime_type, "size": 7 },
        });
        from_file(&serde_json::from_value(content).unwrap())
    }

    #[test]
    fn files_with_sound_play_like_audio() {
        let voice = audio("voice-message.m4a", "application/octet-stream").unwrap();
        assert!(voice.voice);
        assert_eq!(voice.size, Some(7));
        assert!(!audio("song.MP3", "").unwrap().voice);
        assert!(audio("track", "audio/flac").is_some());
        assert!(audio("song.mp3", "application/zip").is_none());
        assert!(audio("notes.txt", "application/octet-stream").is_none());
    }
}
