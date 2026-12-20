use livekit::prelude::TrackSource;

use crate::{
    Error, Event,
    calls::handoff::{Departure, Move, PATIENCE},
};

use super::{Live, Timer};

impl Live {
    pub(super) async fn start_moving(&mut self) {
        let room = &self.joined.room;
        let client = room.client();
        let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
            return;
        };
        let moving = Move::new(&self.memberships, user_id.as_str(), device_id.as_str());
        let asked = moving.ask(&client, room.room_id().as_str()).await;
        self.moving = Some(moving);
        match asked {
            Ok(()) => {
                self.schedule(PATIENCE, Timer::StopMoving);
                self.copy_moved_sound();
                self.follow_move().await;
            }
            Err(error) => self.stop_moving(Some(error)).await,
        }
    }

    pub(super) fn is_departure(&self, departure: &Departure) -> bool {
        self.memberships
            .iter()
            .filter(|member| self.joined.announcement.is_own(member))
            .any(|member| departure.is_for(&self.state.room_id, member))
    }

    pub(super) fn choose_sound(&mut self, muted: bool, deafened: bool) {
        if let Some(moving) = &mut self.moving {
            moving.choose(muted, deafened);
        }
    }

    pub(super) fn copy_moved_sound(&mut self) {
        if self.moving.is_none() {
            return;
        }
        let remotes = self.remotes();
        let Some(moving) = &mut self.moving else {
            return;
        };
        let sound = moving.identities().find_map(|identity| {
            let remote = remotes.iter().find(|remote| remote.identity == identity)?;
            let (_, muted) = remote
                .tracks
                .iter()
                .find(|(source, _)| *source == TrackSource::Microphone)?;
            Some((*muted, remote.deafened))
        });
        if let Some((muted, deafened)) = sound {
            moving.follow(muted && !deafened, deafened);
        }
    }

    pub(super) async fn follow_move(&mut self) {
        if self
            .moving
            .as_ref()
            .is_some_and(|moving| moving.is_over(&self.memberships))
        {
            self.stop_moving(None).await;
        }
    }

    pub(super) async fn stop_moving(&mut self, failed: Option<Error>) {
        let Some(moving) = self.moving.take() else {
            return;
        };
        self.state.moving = false;
        if let Some(error) = failed {
            let _ = self.events.send(Event::Failed(error));
        } else {
            self.state.muted = moving.muted || !self.joined.audio.has_input();
            self.state.deafened = moving.deafened;
            self.apply_volumes();
            self.apply_microphone();
            self.tell_deafened(Vec::new()).await;
        }
        self.emit();
    }
}
