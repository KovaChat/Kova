use livekit::{
    ConnectionState, RoomEvent,
    prelude::{RemoteTrack, TrackSource},
};

use crate::{Error, Event, calls::CallConnection};

use super::Live;

const STAY: &str = "stay in the call";
const LOST: &str =
    "The connection to the call server was lost. Join again when you are back online.";

impl Live {
    pub(super) async fn handle(&mut self, event: RoomEvent) -> bool {
        self.deafened.follow(&event);
        match event {
            RoomEvent::ParticipantActive(participant) => {
                if self.state.deafened {
                    self.tell_deafened(vec![participant.identity()]).await;
                }
                return true;
            }
            RoomEvent::Reconnected => {
                self.tell_deafened(Vec::new()).await;
                return true;
            }
            RoomEvent::LocalTrackRepublished { publication, .. }
                if publication.source() == TrackSource::Microphone =>
            {
                self.joined.microphone = publication;
                self.apply_microphone();
                return true;
            }
            RoomEvent::ParticipantConnected(participant) => {
                if !self
                    .members
                    .contains_key(&self.known(&participant.identity()))
                {
                    self.refresh_members().await;
                }
            }
            RoomEvent::ParticipantDisconnected(_)
            | RoomEvent::TrackMuted { .. }
            | RoomEvent::TrackUnmuted { .. }
            | RoomEvent::TrackPublished { .. }
            | RoomEvent::TrackUnpublished { .. } => {}
            RoomEvent::DataReceived {
                payload,
                topic,
                participant,
                ..
            } => self.sound_received(topic.as_deref(), &payload, participant.as_ref()),
            RoomEvent::ActiveSpeakersChanged { speakers } => {
                self.speaking = speakers
                    .iter()
                    .map(|speaker| self.known(&speaker.identity()))
                    .collect();
            }
            RoomEvent::E2eeStateChanged { participant, state } => {
                let identity = self.known(&participant.identity());
                self.encryption_states.insert(identity, state.into());
            }
            RoomEvent::LocalTrackPublished { .. } => {
                if let Some(encryption) = &self.joined.encryption {
                    encryption.apply(&self.joined.livekit);
                }
                return true;
            }
            RoomEvent::TrackSubscribed {
                track,
                publication,
                participant,
            } => match track {
                RemoteTrack::Audio(track) => {
                    let gain = self.gain(&participant.identity(), publication.source());
                    publication.set_enabled(!self.state.deafened && gain > 0.0);
                    let id = track.sid().as_str().into();
                    self.joined.audio.play(id, track.rtc_track(), gain);
                }
                RemoteTrack::Video(track) => self.add_video(track, publication, &participant),
            },
            RoomEvent::TrackUnsubscribed {
                track, publication, ..
            } => match track {
                RemoteTrack::Audio(track) => self.joined.audio.stop_playing(track.sid().as_str()),
                RemoteTrack::Video(_) => self.remove_video(&publication.sid()),
            },
            RoomEvent::ConnectionStateChanged(state) => {
                self.state.connection = match state {
                    ConnectionState::Connected => CallConnection::Connected,
                    ConnectionState::Reconnecting => CallConnection::Reconnecting,
                    ConnectionState::Disconnected => return self.lost(),
                }
            }
            RoomEvent::Disconnected { .. } => return self.lost(),
            _ => return true,
        }
        self.emit();
        true
    }

    fn lost(&self) -> bool {
        let _ = self.events.send(Event::Failed(Error::Refused {
            action: STAY,
            reason: LOST,
        }));
        false
    }
}
