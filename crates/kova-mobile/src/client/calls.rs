use std::collections::HashMap;

use crate::{cross::IntoCore, types::*};

use super::Client;

#[uniffi::export]
impl Client {
    pub fn join_call(&self, room_id: String) {
        self.0.join_call(room_id.into_core());
    }

    pub fn join_call_beside(&self, room_id: String) {
        self.0.join_call_beside(room_id.into_core());
    }

    pub fn move_call(&self, room_id: String) {
        self.0.move_call(room_id.into_core());
    }

    pub fn sounds(&self, command: SoundCommand) {
        self.0.sounds(command.into_core());
    }

    pub fn play_sound(&self, sound: Sound) {
        self.0.play_sound(sound.into_core());
    }

    pub fn answer_call(&self) {
        self.0.answer_call();
    }

    pub fn decline_call(&self) {
        self.0.decline_call();
    }

    pub fn leave_call(&self) {
        self.0.leave_call();
    }

    pub fn set_muted(&self, muted: bool) {
        self.0.set_muted(muted.into_core());
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.0.set_deafened(deafened.into_core());
    }

    pub fn set_camera(&self, on: bool) {
        self.0.set_camera(on.into_core());
    }

    pub fn set_screen_share(&self, settings: Option<ShareSettings>) {
        self.0.set_screen_share(settings.into_core());
    }

    pub fn set_call_devices(&self, choice: DeviceChoice) {
        self.0.set_call_devices(choice.into_core());
    }

    pub fn set_person_volumes(&self, people: HashMap<String, PersonVolume>) {
        let people = people
            .into_iter()
            .map(|(user_id, volume)| (user_id.into(), volume.into_core()))
            .collect();
        self.0.set_person_volumes(people);
    }

    pub fn watch_stream(&self, device: String, watch: bool) {
        self.0.watch_stream(device.into_core(), watch.into_core());
    }

    pub fn show_video(&self, show: bool) {
        self.0.show_video(show.into_core());
    }
}
