mod accounts;
mod calls;
mod command;
#[cfg(feature = "mobile")]
mod phone;
mod rooms;

#[cfg(not(target_family = "wasm"))]
use std::time::Duration;
use std::{path::PathBuf, sync::Arc};

use kova_platform::runtime::{self, Runtime};
use tokio::sync::{
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    oneshot,
};

use crate::{
    Error, Event, GifCommand, MediaRef, NewVersion, UpdateChannel, engine, new_version,
    reports::{Handled, ReportSender, watch_for_freezes},
    storage::Storage,
};

pub(crate) use command::Command;

const WORKER_THREADS: usize = 2;
/// The Matrix SDK drops the parsed HTML of a message level by level, and one message can hold more
/// levels than the usual 2 MB take.
const STACK_BYTES: usize = 8 * 1024 * 1024;
#[cfg(not(target_family = "wasm"))]
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

pub struct Client {
    runtime: Runtime,
    commands: UnboundedSender<Command>,
}

impl Client {
    pub fn start() -> Result<(Self, UnboundedReceiver<Event>), Error> {
        Self::open().inspect_err(|error| crate::report_error("start", error))
    }

    fn open() -> Result<(Self, UnboundedReceiver<Event>), Error> {
        #[cfg(not(target_family = "wasm"))]
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let storage = Storage::new()?;
        let runtime =
            runtime::start("matrix", WORKER_THREADS, STACK_BYTES).map_err(Error::Runtime)?;
        let (commands, command_receiver) = mpsc::unbounded_channel();
        let (events, event_receiver) = mpsc::unbounded_channel();
        runtime.spawn(engine::run(storage, command_receiver, events));
        Ok((Self { runtime, commands }, event_receiver))
    }

    pub fn newer_version(
        &self,
        channel: UpdateChannel,
    ) -> impl Future<Output = Result<Option<NewVersion>, Error>> + matrix_sdk::SendOutsideWasm + use<>
    {
        let (found, answer) = oneshot::channel();
        self.runtime.spawn(async move {
            let result = new_version::find(channel).await;
            let _ = found.send(result.map_err(|error| Error::matrix("look for updates")(&error)));
        });
        async move { answer.await.unwrap_or(Ok(None)) }
    }

    pub fn watch_for_freezes(
        &self,
        events: UnboundedReceiver<Event>,
    ) -> (UnboundedReceiver<Event>, Handled) {
        let (forwarded, handled, watching) = watch_for_freezes(events);
        self.runtime.spawn(watching);
        (forwarded, handled)
    }

    pub fn cancel_work(&self) {
        crate::working::cancel_shown();
    }

    pub fn send_crash_reports(&self) {
        self.report_sender().send();
    }

    pub fn report_sender(&self) -> ReportSender {
        ReportSender(self.runtime.handle().clone())
    }

    pub fn set_klipy_key(&self, key: Option<String>) {
        self.command(Command::SetKlipyKey(key));
    }

    pub fn set_privacy(&self, read_receipts: bool, typing: bool) {
        self.command(Command::SetPrivacy {
            read_receipts,
            typing,
        });
    }

    #[cfg(not(feature = "mobile"))]
    pub fn set_shows_notifications(&self, shows: bool) {
        crate::quiet::set_computer_notifies(shows);
    }

    pub fn set_ignored(&self, user_id: Arc<str>, ignored: bool) {
        self.command(Command::SetIgnored { user_id, ignored });
    }

    pub fn load_media(&self, media: MediaRef, thumbnail: bool) {
        self.command(Command::LoadMedia { media, thumbnail });
    }

    pub fn load_avatar(&self, media: MediaRef, size: u32) {
        self.command(Command::LoadAvatar { media, size });
    }

    pub fn media(&self, command: crate::MediaCommand) {
        self.command(Command::Media(command));
    }

    pub fn transfer(&self, command: crate::TransferCommand) {
        self.command(Command::Transfer(command));
    }

    pub fn set_hides_address(&self, in_calls: bool, in_files: bool) {
        crate::calls::set_hides_address(in_calls);
        crate::transfers::set_hides_address(in_files);
    }

    pub fn load_inbox(&self, request: crate::InboxRequest) {
        self.command(Command::Inbox(request));
    }

    pub fn media_previews(&self, command: crate::MediaPreviewCommand) {
        self.command(Command::MediaPreviews(command));
    }

    pub fn emails(&self, command: crate::EmailCommand) {
        self.command(Command::Emails(command));
    }

    pub fn bridges(&self, command: crate::BridgeCommand) {
        self.command(Command::Bridges(command));
    }

    // For a copy of a list that a change didn't fit. The whole list comes again.
    pub fn list_broken(&self, list: crate::ListKind) {
        self.command(Command::ListBroken(list));
    }

    pub fn close_inbox(&self) {
        self.command(Command::CloseInbox);
    }

    pub fn policy(&self, command: crate::PolicyCommand) {
        self.command(Command::Policy(command));
    }

    pub fn preview_link(&self, link: crate::PreviewLink) {
        self.command(Command::PreviewLink(link));
    }

    pub fn save_media(&self, media: MediaRef, path: PathBuf) {
        self.media(crate::MediaCommand::Save { media, path });
    }

    pub fn emoji(&self, command: crate::EmojiCommand) {
        self.command(Command::Emoji(command));
    }

    pub fn gifs(&self, command: GifCommand) {
        self.command(Command::Gifs(command));
    }

    pub fn profile(&self, command: crate::ProfileCommand) {
        self.command(Command::Profile(command));
    }

    pub fn set_nickname(&self, user_id: Arc<str>, nickname: Option<String>) {
        self.command(Command::SetNickname { user_id, nickname });
    }

    pub fn load_people(&self) {
        self.command(Command::LoadPeople);
    }

    pub fn notifications(&self, command: crate::NotificationCommand) {
        self.command(Command::Notifications(command));
    }

    pub fn search(&self, request: crate::SearchRequest) {
        self.command(Command::Search(Some(request)));
    }

    pub fn search_more(&self) {
        self.command(Command::SearchMore);
    }

    pub fn explore(&self, command: crate::ExploreCommand) {
        self.command(Command::Explore(command));
    }

    pub fn stop_search(&self) {
        self.command(Command::Search(None));
    }

    pub fn shutdown(&self) {
        let (done, finished) = oneshot::channel();
        self.command(Command::Shutdown(done));
        // A page can't wait while it closes.
        #[cfg(target_family = "wasm")]
        drop(finished);
        #[cfg(not(target_family = "wasm"))]
        let _ = self
            .runtime
            .block_on(async { kova_platform::time::timeout(SHUTDOWN_TIMEOUT, finished).await });
    }

    fn command(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}
