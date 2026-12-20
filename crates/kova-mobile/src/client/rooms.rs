use crate::{cross::IntoCore, types::*};

use super::Client;

#[uniffi::export]
impl Client {
    pub fn room(&self, command: RoomCommand) {
        self.0.room(command.into_core());
    }

    pub fn open_room(&self, room_id: String) {
        self.0.open_room(room_id.into_core());
    }

    pub fn open_at(&self, room_id: String, event_id: String) {
        self.0.open_at(room_id.into_core(), event_id.into_core());
    }

    pub fn load_newer(&self) {
        self.0.load_newer();
    }

    pub fn load_older(&self) {
        self.0.load_older();
    }

    pub fn close_room(&self) {
        self.0.close_room();
    }

    pub fn set_reading(&self, reading: Reading) {
        self.0.set_reading(reading.into_core());
    }

    pub fn save_draft(&self, room_id: String, thread_id: Option<String>, draft: Draft) {
        self.0.save_draft(
            room_id.into_core(),
            thread_id.into_core(),
            draft.into_core(),
        );
    }

    pub fn load_members(&self, room_id: String) {
        self.0.load_members(room_id.into_core());
    }

    pub fn typing(&self, typing: bool) {
        self.0.typing(typing.into_core());
    }

    pub fn load_channels(&self, space_id: String) {
        self.0.load_channels(space_id.into_core());
    }

    pub fn change_membership(&self, change: MembershipChange) {
        self.0.change_membership(change.into_core());
    }

    pub fn send(&self, body: String, reply_to: Option<MessageId>, mentions: Vec<Mention>) {
        self.0
            .send(body.into_core(), reply_to.into_core(), mentions.into_core());
    }

    pub fn send_emote(&self, body: String) {
        self.0.send_emote(body.into_core());
    }

    pub fn send_sticker(&self, sticker: Sticker) {
        self.0.send_sticker(sticker.into_core());
    }

    pub fn edit(&self, id: MessageId, body: String, mentions: Vec<Mention>) {
        self.0
            .edit(id.into_core(), body.into_core(), mentions.into_core());
    }

    pub fn message(&self, command: MessageCommand) {
        self.0.message(command.into_core());
    }

    pub fn redact(&self, id: MessageId, reason: Option<String>) {
        self.0.redact(id.into_core(), reason.into_core());
    }

    pub fn poll(&self, command: PollCommand) {
        self.0.poll(command.into_core());
    }

    pub fn forward(&self, id: MessageId, room_id: String) {
        self.0.forward(id.into_core(), room_id.into_core());
    }

    pub fn pin(&self, id: MessageId, pinned: bool) {
        self.0.pin(id.into_core(), pinned.into_core());
    }

    pub fn show_pins(&self, show: bool) {
        self.0.show_pins(show.into_core());
    }

    pub fn react(&self, id: MessageId, emoji: Emoji) {
        self.0.react(id.into_core(), emoji.into_core());
    }

    pub fn upload(
        &self,
        source: UploadSource,
        personal_data: Option<PersonalDataChoice>,
        caption: Option<String>,
        mentions: Vec<Mention>,
        details: Option<MediaDetails>,
    ) {
        self.0.upload(
            source.into_core(),
            personal_data.into_core(),
            caption.into_core(),
            mentions.into_core(),
            details.into_core(),
        );
    }

    pub fn upload_files(&self, files: Vec<PickedFile>, personal_data: Option<PersonalDataChoice>) {
        self.0
            .upload_files(files.into_core(), personal_data.into_core());
    }

    pub fn thread(&self, command: ThreadCommand) {
        self.0.thread(command.into_core());
    }

    pub fn server(&self, command: ServerCommand) {
        self.0.server(command.into_core());
    }
}
