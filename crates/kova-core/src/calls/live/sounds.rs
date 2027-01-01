use std::time::Duration;

use kova_platform::time::Instant;
use livekit::{DataPacket, prelude::RemoteParticipant};

use crate::{
    Error, Event,
    calls::{
        audio::{CHANNELS, SAMPLE_RATE},
        volumes,
    },
    soundboard::{self, PlayMessage, Sound, SoundEvent, TOPICS},
};

use super::{Live, Timer};

const ACTION: &str = "play the sound";
const FULL: f32 = 1.0;
const PREVIEW: &str = "preview";

pub(super) struct Loaded {
    identity: String,
    samples: Option<Vec<i16>>,
}

fn clip_length(samples: &[i16]) -> Duration {
    let frames = samples.len() / CHANNELS;
    Duration::from_secs_f64(frames as f64 / f64::from(SAMPLE_RATE))
}

impl Live {
    pub(super) async fn play_sound(&mut self, sound: &Sound) {
        let identity = self.own.clone();
        if self.state.deafened || !self.state.sounds {
            return;
        }
        let message = PlayMessage::new(sound);
        if !self.limits.start(&identity, Instant::now()) {
            return;
        }
        let packet = DataPacket {
            payload: message.payload(),
            topic: Some(TOPICS[0].to_owned()),
            reliable: true,
            ..DataPacket::default()
        };
        let sent = self
            .joined
            .livekit
            .local_participant()
            .publish_data(packet)
            .await;
        if let Err(error) = sent {
            self.limits.end(&identity);
            let _ = self
                .events
                .send(Event::Failed(Error::matrix(ACTION)(&error)));
            return;
        }
        self.load_sound(identity, message);
    }

    pub(super) fn sound_received(
        &mut self,
        topic: Option<&str>,
        payload: &[u8],
        participant: Option<&RemoteParticipant>,
    ) {
        let (Some(topic), Some(participant)) = (topic, participant) else {
            return;
        };
        let private = self.joined.encryption.is_none() || participant.is_encrypted();
        let identity = self.known(&participant.identity());
        if !TOPICS.contains(&topic)
            || !private
            || !self.members.contains_key(&identity)
            || self.sound_gain(&identity) <= 0.0
        {
            return;
        }
        if let Some(message) = PlayMessage::parse(payload)
            && self.limits.start(&identity, Instant::now())
        {
            self.load_sound(identity, message);
        }
    }

    fn load_sound(&mut self, identity: String, message: PlayMessage) {
        self.sounding.insert(identity.clone(), message.label());
        let client = self.joined.room.client();
        let (files, loaded) = (self.files.clone(), self.loaded.clone());
        kova_platform::task::spawn(async move {
            let samples = soundboard::load(&client, &files, message.url).await;
            let _ = loaded.send(Loaded { identity, samples });
        });
    }

    pub(super) fn sound_loaded(&mut self, Loaded { identity, samples }: Loaded) {
        let Some(samples) = samples else {
            return self.sound_over(identity);
        };
        let length = clip_length(&samples);
        let gain = self.sound_gain(&identity);
        self.joined.audio.play_clip(&identity, samples, gain);
        self.schedule(length, Timer::SoundOver(identity));
        self.emit();
    }

    pub(super) fn sound_over(&mut self, identity: String) {
        if self.limits.end(&identity) {
            self.sounding.remove(&identity);
        }
        self.emit();
    }

    pub(super) fn apply_sound_volumes(&self) {
        for identity in self.sounding.keys() {
            let gain = self.sound_gain(identity);
            self.joined.audio.set_clip_gain(identity, gain);
        }
    }

    pub(super) fn preview_sound(&mut self, samples: Option<Vec<i16>>) {
        self.preview = self.preview.wrapping_add(1);
        self.joined.audio.stop_clips(PREVIEW);
        let samples = samples.filter(|samples| !samples.is_empty());
        self.tell_preview(samples.is_some());
        if let Some(samples) = samples {
            let length = clip_length(&samples);
            self.joined.audio.play_clip(PREVIEW, samples, FULL);
            self.schedule(length, Timer::PreviewOver(self.preview));
        }
    }

    pub(super) fn preview_over(&self, preview: u32) {
        if preview == self.preview {
            self.tell_preview(false);
        }
    }

    fn tell_preview(&self, playing: bool) {
        let event = SoundEvent::Previewing(playing);
        let _ = self.events.send(Event::Sounds(event));
    }

    fn sound_gain(&self, identity: &str) -> f32 {
        if self.state.deafened {
            return 0.0;
        }
        if identity == self.own {
            return FULL;
        }
        self.members.get(identity).map_or(0.0, |member| {
            volumes::gain(&member.user_id, volumes::Sound::Soundboard)
        })
    }
}
