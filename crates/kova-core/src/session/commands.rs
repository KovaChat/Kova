use std::{sync::Arc, time::Duration};

use matrix_sdk::Client;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    AccountCommand, Error, Event, GifCommand, MediaRef, RoomEvent, account,
    auth::CANCELLED,
    avatar, emails,
    emoji::EmojiCommand,
    encryption,
    engine::Signal,
    ignored,
    inbox::Inbox,
    media, members,
    membership::{self, MembershipChange},
    notification_settings::NotificationCommand,
    people,
    profile::ProfileCommand,
    room::preview,
    search::{Search, SearchRequest},
    secrets::{self, SecretKind},
    security::{self, SecurityCommand, SecurityEvent},
    spaces,
    working::{Labelled, Unfinished, Working},
};

use super::{KLIPY_ACCOUNT, Session};

const MEMBERSHIP_ACTION: &str = "finish that";
const NO_ANSWER: &str = "the homeserver takes too long to answer, try again later";
const FIRST_EVENTS_WAIT: Duration = Duration::from_secs(30);

async fn introduce(
    client: &Client,
    address: &str,
    events: &UnboundedSender<Event>,
) -> Option<Arc<str>> {
    let preview = preview::load(client, address).await.ok()?;
    let name = preview.name.clone();
    let _ = events.send(Event::Room(RoomEvent::Preview {
        address: address.into(),
        preview: Ok(Box::new(preview)),
    }));
    Some(name)
}

impl Session {
    pub fn set_ignored(&self, user_id: Arc<str>, ignored: bool, events: &UnboundedSender<Event>) {
        ignored::set(&self.client, user_id, ignored, events);
    }

    pub async fn save_draft(
        &self,
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        draft: crate::Draft,
    ) {
        self.drafts.save(room_id, thread_id, draft).await;
    }

    pub fn load_channels(&self, space_id: Arc<str>, events: &UnboundedSender<Event>) {
        kova_platform::task::spawn(spaces::send_channels(
            self.client.clone(),
            self.spaces.clone(),
            space_id,
            events.clone(),
        ));
    }

    pub fn recover(&self, key: String, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let events = events.clone();
        let working = Working::start("Unlocking your messages", &events);
        kova_platform::task::spawn(async move {
            let _working = working;
            let result = encryption::recover(&client, &key).await.err();
            let _ = events.send(Event::Recovered(result));
        });
    }

    pub fn enable_recovery(&self, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let events = events.clone();
        let working = Working::start("Making a recovery key", &events);
        kova_platform::task::spawn(async move {
            let _working = working;
            let _ = events.send(match encryption::enable(&client).await {
                Ok(key) => Event::RecoveryKey(key),
                Err(error) => Event::Failed(error),
            });
        });
    }

    pub fn load_members(&self, room_id: Arc<str>, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let synced = self.synced_members.clone();
        let events = events.clone();
        kova_platform::task::spawn(async move {
            if let Err(error) = members::load(&client, room_id, &synced, &events).await {
                let _ = events.send(Event::Failed(error));
            }
        });
    }

    pub fn load_avatar(&self, media: MediaRef, size: u32, events: &UnboundedSender<Event>) {
        avatar::load(
            self.client.clone(),
            media,
            size,
            self.reachable.clone(),
            events.clone(),
        );
    }

    pub fn load_media(&self, media: MediaRef, thumbnail: bool, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let events = events.clone();
        kova_platform::task::spawn(async move {
            let bytes = media::load(&client, &media, thumbnail)
                .await
                .ok()
                .map(Arc::from);
            let _ = events.send(Event::MediaLoaded {
                key: media.key,
                thumbnail,
                bytes,
            });
        });
    }

    pub fn load_inbox(&mut self, request: crate::InboxRequest, events: &UnboundedSender<Event>) {
        if let Some(open) = &self.inbox
            && open.continues(&request)
        {
            return;
        }
        let (client, states) = (self.client.clone(), self.sync.state());
        self.inbox = Some(Inbox::open(client, states, request, events.clone()));
    }

    pub fn media_previews(
        &self,
        command: crate::MediaPreviewCommand,
        events: &UnboundedSender<Event>,
    ) {
        let (previews, events) = (self.previews.previews.clone(), events.clone());
        kova_platform::task::spawn(async move {
            if let Err(error) = previews.run(command).await {
                let _ = events.send(Event::Failed(error));
            }
        });
    }

    pub fn emails(&self, command: crate::EmailCommand, events: &UnboundedSender<Event>) {
        emails::spawn(self.client.clone(), command, events.clone());
    }

    pub fn bridges(&mut self, command: crate::BridgeCommand) {
        self.bridges.handle(command);
    }

    pub fn close_inbox(&mut self) {
        self.inbox = None;
    }

    pub fn policy(&self, command: crate::PolicyCommand) {
        self.policies.handle(command);
    }

    pub fn transfer(&self, command: crate::TransferCommand) {
        self.transfers.handle(command);
    }

    pub fn preview_link(&self, link: crate::PreviewLink, events: &UnboundedSender<Event>) {
        self.link_previews.load(&self.client, link, events);
    }

    pub fn media(&self, command: crate::MediaCommand, events: &UnboundedSender<Event>) {
        self.downloads.handle(&self.client, command, events);
    }

    pub fn change_membership(&self, change: MembershipChange, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let events = events.clone();
        let mentions = self.thread_mentions.clone();
        let address = match &change {
            MembershipChange::JoinAddress(address) => Some(Arc::from(address.as_str())),
            _ => None,
        };
        let signals = self.signals.clone();
        let label = change.label();
        kova_platform::task::spawn(async move {
            let direct_invite = membership::direct_invite(&client, &change).await;
            let joined = change.joins().map(ToOwned::to_owned);
            let work = membership::apply(&client, &mentions, change);
            let finished = match (label, joined) {
                (Some(label), Some(joined)) => {
                    let name = introduce(&client, &joined, &events);
                    Working::named_later(label, name, &events, work).await
                }
                (Some(label), None) => Working::limited(label, &events, work).await,
                (None, _) => Ok(work.await),
            };
            let applied = match finished {
                Ok(applied) => applied,
                Err(Unfinished::Cancelled) => Err(Error::Refused {
                    action: MEMBERSHIP_ACTION,
                    reason: CANCELLED,
                }),
                Err(Unfinished::TooLong) => Err(Error::text(MEMBERSHIP_ACTION, NO_ANSWER)),
            };
            match applied {
                Ok(Some(room_id)) => {
                    let _ = events.send(Event::Joined { room_id, address });
                    if let Some(room_id) = direct_invite {
                        let _ = signals.send(Signal::WatchRoom(room_id.clone()));
                        kova_platform::time::sleep(FIRST_EVENTS_WAIT).await;
                        let _ = signals.send(Signal::UnwatchRoom(room_id));
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = events.send(Event::MembershipFailed { error, address });
                }
            }
        });
    }

    pub fn set_klipy_key(&self, key: Option<String>, events: &UnboundedSender<Event>) {
        let applied = key.clone();
        let events = events.clone();
        kova_platform::task::spawn(async move {
            let saved = match key.as_deref().map(str::trim).filter(|key| !key.is_empty()) {
                Some(key) => secrets::store(SecretKind::KlipyKey, KLIPY_ACCOUNT, key).await,
                None => {
                    secrets::delete(SecretKind::KlipyKey, KLIPY_ACCOUNT).await;
                    true
                }
            };
            if !saved {
                let _ = events.send(Event::Failed(Error::text(
                    "save the Klipy key",
                    "the system keyring is not available",
                )));
            }
        });
        self.gifs.handle(GifCommand::SetKlipyKey(applied), None);
    }

    pub fn gifs(&self, command: GifCommand) {
        let room_id = self.open_room.as_ref().map(|room| room.room_id.clone());
        self.gifs.handle(command, room_id);
    }

    pub fn emoji(&self, command: EmojiCommand) {
        self.emojis.handle(command);
    }

    pub fn server(&self, command: crate::ServerCommand, events: &UnboundedSender<Event>) {
        crate::server::spawn(
            self.client.clone(),
            self.spaces.clone(),
            self.member_pages.clone(),
            command,
            events.clone(),
        );
    }

    pub fn profile(&self, command: ProfileCommand) {
        self.profiles.handle(command);
    }

    pub fn notifications(&self, command: NotificationCommand) {
        self.notifications.handle(command);
    }

    pub fn search(&mut self, request: Option<SearchRequest>, events: &UnboundedSender<Event>) {
        self.search =
            request.map(|request| Search::start(self.client.clone(), request, events.clone()));
    }

    pub fn explore(&self, command: crate::ExploreCommand, events: &UnboundedSender<Event>) {
        crate::explore::spawn(
            self.client.clone(),
            self.spaces.clone(),
            command,
            events.clone(),
        );
    }

    pub fn search_more(&self) {
        if let Some(search) = &self.search {
            search.more();
        }
    }

    pub fn set_nickname(&self, user_id: Arc<str>, nickname: Option<String>) {
        self.nicknames.set(user_id, nickname);
    }

    pub fn load_people(&self, events: &UnboundedSender<Event>) {
        let client = self.client.clone();
        let events = events.clone();
        kova_platform::task::spawn(async move {
            let _ = events.send(Event::People(people::load(&client).await));
        });
    }

    pub fn security(&self, command: SecurityCommand) {
        let in_call = self.call.as_ref().is_some_and(|call| call.is_active());
        if in_call && matches!(command, SecurityCommand::SetVerifiedOnly(_)) {
            let error = Error::Refused {
                action: "change this during a call",
                reason: "Leave the call first.",
            };
            let failed = Event::Security(SecurityEvent::Failed(error));
            let _ = self.verifier.events.send(failed);
            return;
        }
        security::spawn(
            self.client.clone(),
            self.auth.clone(),
            self.camera.clone(),
            command,
            self.verifier.clone(),
        );
    }

    pub fn admin(&self, command: crate::AdminCommand, events: &UnboundedSender<Event>) {
        crate::admin::spawn(self.client.clone(), command, events.clone());
    }

    pub fn identity(&self, command: crate::IdentityCommand, events: &UnboundedSender<Event>) {
        self.identity.handle(command, events);
    }

    pub fn room(&self, command: crate::RoomCommand, events: &UnboundedSender<Event>) {
        crate::room::spawn(
            self.client.clone(),
            self.spaces.clone(),
            command,
            events.clone(),
        );
    }

    pub fn account(&self, command: AccountCommand, events: &UnboundedSender<Event>) {
        account::spawn(
            self.client.clone(),
            self.account_id.clone(),
            self.auth.clone(),
            command,
            events.clone(),
            self.signals.clone(),
        );
    }
}
