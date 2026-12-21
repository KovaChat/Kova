use crate::{cross::IntoCore, types::*};

use super::Client;

#[uniffi::export]
impl Client {
    pub fn set_klipy_key(&self, key: Option<String>) {
        self.0.set_klipy_key(key.into_core());
    }

    pub fn set_privacy(&self, read_receipts: bool, typing: bool) {
        self.0
            .set_privacy(read_receipts.into_core(), typing.into_core());
    }

    pub fn set_shows_room_changes(&self, shows: bool) {
        kova_core::set_shows_room_changes(shows);
    }

    pub fn set_ignored(&self, user_id: String, ignored: bool) {
        self.0.set_ignored(user_id.into_core(), ignored.into_core());
    }

    pub fn load_media(&self, media: MediaRef, thumbnail: bool) {
        self.0.load_media(media.into_core(), thumbnail.into_core());
    }

    pub fn load_avatar(&self, media: MediaRef, size: u32) {
        self.0.load_avatar(media.into_core(), size.into_core());
    }

    pub fn media(&self, command: MediaCommand) {
        self.0.media(command.into_core());
    }

    pub fn transfer(&self, command: TransferCommand) {
        self.0.transfer(command.into_core());
    }

    pub fn cancel_work(&self) {
        self.0.cancel_work();
    }

    pub fn send_crash_reports(&self) {
        self.0.send_crash_reports();
    }

    pub fn set_hides_address(&self, in_calls: bool, in_files: bool) {
        self.0.set_hides_address(in_calls, in_files);
    }

    pub fn load_inbox(&self, request: InboxRequest) {
        self.0.load_inbox(request.into_core());
    }

    pub fn emails(&self, command: EmailCommand) {
        self.0.emails(command.into_core());
    }

    pub fn bridges(&self, command: BridgeCommand) {
        self.0.bridges(command.into_core());
    }

    pub fn list_broken(&self, list: ListKind) {
        self.0.list_broken(list.into_core());
    }

    pub fn media_previews(&self, command: MediaPreviewCommand) {
        self.0.media_previews(command.into_core());
    }

    pub fn close_inbox(&self) {
        self.0.close_inbox();
    }

    pub fn policy(&self, command: PolicyCommand) {
        self.0.policy(command.into_core());
    }

    pub fn preview_link(&self, link: PreviewLink) {
        self.0.preview_link(link.into_core());
    }

    pub fn emoji(&self, command: EmojiCommand) {
        self.0.emoji(command.into_core());
    }

    pub fn gifs(&self, command: GifCommand) {
        self.0.gifs(command.into_core());
    }

    pub fn profile(&self, command: ProfileCommand) {
        self.0.profile(command.into_core());
    }

    pub fn set_nickname(&self, user_id: String, nickname: Option<String>) {
        self.0
            .set_nickname(user_id.into_core(), nickname.into_core());
    }

    pub fn load_people(&self) {
        self.0.load_people();
    }

    pub fn notifications(&self, command: NotificationCommand) {
        self.0.notifications(command.into_core());
    }

    pub fn search(&self, request: SearchRequest) {
        self.0.search(request.into_core());
    }

    pub fn search_more(&self) {
        self.0.search_more();
    }

    pub fn explore(&self, command: ExploreCommand) {
        self.0.explore(command.into_core());
    }

    pub fn stop_search(&self) {
        self.0.stop_search();
    }
}
