use std::sync::Arc;

use matrix_sdk::ruma::{OwnedRoomId, RoomId};
use rustc_hash::FxHashSet;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    Event,
    calls::{Arrival, Call, CallCommand},
};

use super::Session;

impl Session {
    pub async fn join_call(
        &mut self,
        room_id: Arc<str>,
        arrival: Arrival,
        events: &UnboundedSender<Event>,
    ) {
        if self.legacy.rings_in(&room_id) {
            return self.answer_call().await;
        }
        self.call = Call::join(
            &self.client,
            room_id,
            arrival,
            self.call.take(),
            &self.legacy,
            events,
        );
        self.subscribe(self.open_id()).await;
    }

    pub async fn answer_call(&mut self) {
        self.call = self.legacy.answer(self.call.take());
        self.subscribe(self.open_id()).await;
    }

    pub fn decline_call(&self) {
        self.legacy.decline();
    }

    pub fn sounds(&self, command: crate::SoundCommand) {
        self.sounds.handle(command);
    }

    pub fn call_command(&mut self, command: CallCommand) {
        self.call = self.call.take().map(|call| call.command(command));
    }

    pub(super) fn open_id(&self) -> Option<&str> {
        self.open_room.as_ref().map(|open| &*open.room_id)
    }

    pub async fn verification_started(&mut self, room_id: OwnedRoomId) {
        self.verifying.push(room_id);
        self.subscribe(self.open_id()).await;
    }

    pub async fn verification_ended(&mut self, room_id: &RoomId) {
        if let Some(index) = self.verifying.iter().position(|id| id == room_id) {
            self.verifying.swap_remove(index);
        }
        self.subscribe(self.open_id()).await;
    }

    pub(super) async fn subscribe(&self, open: Option<&str>) {
        let call = self.call.as_ref().map(Call::room_id);
        let rooms: FxHashSet<OwnedRoomId> = open
            .into_iter()
            .chain(call)
            .filter_map(|room_id| RoomId::parse(room_id).ok())
            .chain(self.verifying.iter().cloned())
            .collect();
        let rooms: Vec<&RoomId> = rooms.iter().map(|room_id| &**room_id).collect();
        self.room_list.set_room_subscriptions(&rooms).await;
    }
}
