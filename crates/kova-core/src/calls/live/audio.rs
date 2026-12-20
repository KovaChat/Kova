use livekit::prelude::{ParticipantIdentity, TrackKind, TrackSource};

use crate::{
    Error, Event,
    calls::{
        devices::Direction,
        volumes::{self, Sound},
    },
};

use super::Live;

impl Live {
    pub(super) fn gain(&self, identity: &ParticipantIdentity, source: TrackSource) -> f32 {
        let sound = match source {
            TrackSource::ScreenshareAudio if !self.watched.contains(&self.known(identity)) => {
                return 0.0;
            }
            TrackSource::ScreenshareAudio => Sound::Stream,
            _ => Sound::Voice,
        };
        volumes::gain(&self.member(identity).user_id, sound)
    }

    pub(super) fn apply_volumes(&self) {
        self.apply_sound_volumes();
        for participant in self
            .rooms()
            .flat_map(|livekit| livekit.remote_participants().into_values())
        {
            for (sid, publication) in participant.track_publications() {
                if publication.kind() == TrackKind::Audio {
                    let gain = self.gain(&participant.identity(), publication.source());
                    self.joined.audio.set_gain(sid.as_str(), gain);
                    publication.set_enabled(!self.state.deafened && gain > 0.0);
                }
            }
        }
    }

    pub(super) fn apply_microphone(&self) {
        let muted = self.state.muted || self.state.deafened;
        self.joined.audio.set_muted(muted);
        if muted {
            self.joined.microphone.mute();
        } else {
            self.joined.microphone.unmute();
        }
    }

    pub(super) async fn reopen(&mut self, direction: Direction) {
        let opened = self.joined.audio.open(direction).await;
        self.audio_changed(opened);
    }

    pub(super) fn audio_changed(&mut self, opened: Result<(), Error>) {
        if let Err(error) = opened {
            let _ = self.events.send(Event::Failed(error));
        }
        self.state.muted |= !self.joined.audio.has_input();
        self.apply_microphone();
        self.emit();
    }
}
