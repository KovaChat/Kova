use std::sync::Arc;

use crate::{MediaDetails, MembershipChange, MessageId, UploadSource};

use super::{Client, command::Command};

impl Client {
    pub fn room(&self, command: crate::RoomCommand) {
        self.command(Command::Room(command));
    }

    pub fn open_room(&self, room_id: Arc<str>) {
        self.command(Command::OpenRoom(room_id));
    }

    pub fn open_at(&self, room_id: Arc<str>, event_id: Arc<str>) {
        self.command(Command::OpenAt { room_id, event_id });
    }

    pub fn load_newer(&self) {
        self.command(Command::LoadNewer);
    }

    pub fn load_older(&self) {
        self.command(Command::LoadOlder);
    }

    pub fn close_room(&self) {
        self.command(Command::CloseRoom);
    }

    pub fn set_reading(&self, reading: crate::Reading) {
        self.command(Command::Read(reading));
    }

    pub fn save_draft(&self, room_id: Arc<str>, thread_id: Option<Arc<str>>, draft: crate::Draft) {
        self.command(Command::SaveDraft {
            room_id,
            thread_id,
            draft,
        });
    }

    pub fn load_members(&self, room_id: Arc<str>) {
        self.command(Command::LoadMembers(room_id));
    }

    pub fn typing(&self, typing: bool) {
        self.command(Command::Typing(typing));
    }

    pub fn load_channels(&self, space_id: Arc<str>) {
        self.command(Command::LoadChannels(space_id));
    }

    pub fn change_membership(&self, change: MembershipChange) {
        self.command(Command::Membership(change));
    }

    pub fn send(&self, body: String, reply_to: Option<MessageId>, mentions: Vec<crate::Mention>) {
        self.command(Command::Send {
            body,
            reply_to,
            mentions,
        });
    }

    pub fn send_emote(&self, body: String) {
        self.command(Command::SendEmote(body));
    }

    pub fn send_sticker(&self, sticker: crate::Sticker) {
        self.command(Command::SendSticker(sticker));
    }

    pub fn edit(&self, id: MessageId, body: String, mentions: Vec<crate::Mention>) {
        self.command(Command::Edit { id, body, mentions });
    }

    pub fn message(&self, command: crate::MessageCommand) {
        self.command(Command::Message(command));
    }

    pub fn redact(&self, id: MessageId, reason: Option<String>) {
        self.command(Command::Redact { id, reason });
    }

    pub fn poll(&self, command: crate::PollCommand) {
        self.command(Command::Poll(command));
    }

    pub fn forward(&self, id: MessageId, room_id: Arc<str>) {
        self.command(Command::Forward { id, room_id });
    }

    pub fn pin(&self, id: MessageId, pinned: bool) {
        self.command(Command::Pin { id, pinned });
    }

    pub fn show_pins(&self, show: bool) {
        self.command(Command::ShowPins(show));
    }

    pub fn react(&self, id: MessageId, emoji: crate::Emoji) {
        self.command(Command::React { id, emoji });
    }

    pub fn upload(
        &self,
        source: UploadSource,
        personal_data: Option<crate::PersonalDataChoice>,
        caption: Option<String>,
        mentions: Vec<crate::Mention>,
        details: Option<MediaDetails>,
    ) {
        self.command(Command::Upload {
            source,
            personal_data,
            caption,
            mentions,
            details,
        });
    }

    pub fn upload_files(
        &self,
        files: Vec<crate::PickedFile>,
        personal_data: Option<crate::PersonalDataChoice>,
    ) {
        self.command(Command::UploadFiles {
            files,
            personal_data,
        });
    }

    pub fn thread(&self, command: crate::ThreadCommand) {
        self.command(Command::Thread(command));
    }

    pub fn server(&self, command: crate::ServerCommand) {
        self.command(Command::Server(command));
    }
}
