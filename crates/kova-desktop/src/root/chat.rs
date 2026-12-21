use gpui::{Context, SharedString, Window};
use kova_core::{Error, Event, GifEvent, SecurityCommand};

use crate::{call::Elsewhere, chat::ChatView, errors};

use super::{Root, Screen};

enum Notice {
    Info(SharedString),
    Error(SharedString),
    Failed(Error),
}

impl Root {
    pub(super) fn chat_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::RecoveryKey(key) if self.settings.is_some() => {
                self.with_settings(cx, |settings, cx| settings.recovery_key(key, cx));
                return;
            }
            _ => {}
        }
        match &event {
            Event::AvatarLoaded { key, size, bytes } => {
                crate::profile::avatar_loaded(key, *size, bytes.as_deref(), window, cx);
            }
            Event::MediaLoaded {
                key,
                thumbnail: true,
                bytes,
            } => crate::profile::banner_loaded(key, bytes.clone(), cx),
            Event::Gifs(event) => {
                self.with_settings(cx, |settings, cx| settings.gif_event(event, cx));
            }
            Event::Relay(offered) => {
                let offered = *offered;
                self.with_settings(cx, |settings, cx| {
                    settings.relay = Some(offered);
                    cx.notify();
                });
            }
            Event::Recovered(error) => {
                let status: Option<SharedString> = error.as_ref().map(|error| {
                    let problem = errors::sentence(error);
                    format!("That key didn't work. Check it and try again. ({problem})").into()
                });
                if status.is_none() {
                    self.client.security(SecurityCommand::LoadDevices);
                }
                self.with_settings(cx, |settings, cx| {
                    settings.status = status;
                    cx.notify();
                });
            }
            Event::Recovery(status) => {
                let status = *status;
                self.with_settings(cx, |settings, cx| settings.set_recovery(status, cx));
            }
            Event::CallDevices(devices) => {
                let devices = devices.clone();
                self.with_settings(cx, |settings, cx| settings.set_media_devices(devices, cx));
            }
            _ => {}
        }
        let Screen::Chat(chat) = &self.screen else {
            return;
        };
        match chat.update(cx, |chat, cx| apply(chat, event, window, cx)) {
            Some(Notice::Info(message)) => self.toasts.info(message, cx),
            Some(Notice::Error(message)) => self.toasts.error(message, cx),
            Some(Notice::Failed(error)) => self.failed(&error, cx),
            None => {}
        }
    }
}

fn apply(
    chat: &mut ChatView,
    event: Event,
    window: &mut Window,
    cx: &mut Context<ChatView>,
) -> Option<Notice> {
    match event {
        Event::Members { room_id, listing } => chat.members_loaded(&room_id, listing, cx),
        Event::AvatarLoaded { key, size, bytes } => {
            chat.avatar_loaded(key, size, bytes, window, cx)
        }
        Event::Profile { name, avatar } => chat.profile_loaded(name, avatar, cx),
        Event::Recovery(status) => chat.recovery_changed(status, window, cx),
        Event::RecoveryKey(key) => chat.recovery_key(key, cx),
        Event::Recovered(error) => chat.recovered(error.map(|error| errors::sentence(&error)), cx),
        Event::Typing { room_id, users } => chat.typing_changed(&room_id, users, cx),
        Event::Excluded { room_id, users } => chat.excluded_changed(&room_id, users, cx),
        Event::Thread(event) => chat.thread_event(event, cx),
        Event::Message(event) => chat.message_event(event, cx),
        Event::Media(event) => return chat.media_event(event, cx).map(Notice::Info),
        Event::RoomsLoaded => chat.rooms_loaded(cx),
        Event::Rooms(changes) => chat.apply_rooms(changes, window, cx),
        Event::Forwarded { room_id } => {
            return Some(Notice::Info(chat.forwarded(&room_id, cx)));
        }
        Event::Draft {
            room_id,
            thread_id,
            draft,
        } => chat.draft_loaded(&room_id, thread_id.as_deref(), draft, window, cx),
        Event::Spaces(spaces) => {
            chat.apply_spaces(spaces, cx);
            chat.select_pending_space(window, cx);
        }
        Event::Server(event) => {
            return chat.server_event(event, window, cx).map(Notice::Failed);
        }
        Event::Channels { space_id, channels } => {
            chat.apply_channels(&space_id, channels, window, cx)
        }
        Event::Joined {
            room_id,
            address: Some(address),
        } => return chat.join_finished(&address, &room_id, cx).map(Notice::Info),
        Event::Joined { room_id, .. } => chat.joined(room_id, window, cx),
        Event::MembershipFailed {
            error,
            address: Some(address),
        } => {
            chat.join_dropped(&address, cx);
            if error.is_cancelled() {
                return None;
            }
            return Some(Notice::Error(match error.reason() {
                Some(reason) => format!("Couldn't join {address}. {reason}").into(),
                None => format!("Couldn't join {address}: {error}").into(),
            }));
        }
        Event::MembershipFailed { error, .. } if error.is_cancelled() => chat.join_cancelled(cx),
        Event::MembershipFailed { error, .. } => {
            let message = errors::sentence(&error);
            if !chat.join_failed(message.clone(), window, cx) {
                return Some(Notice::Error(message));
            }
        }
        Event::Timeline { room_id, changes } => chat.apply_timeline(&room_id, changes, cx),
        Event::MediaLoaded {
            key,
            thumbnail,
            bytes,
        } => chat.media_loaded(key, thumbnail, bytes, cx),
        Event::HistoryLoaded {
            room_id,
            reached_start,
        } => chat.history_loaded(&room_id, reached_start, cx),
        Event::UnreadStart {
            room_id,
            read_until_ms,
            ..
        } => {
            chat.unread_start(&room_id, read_until_ms);
            cx.notify();
        }
        Event::Pins {
            room_id, event_ids, ..
        } => {
            chat.pins_changed(&room_id, event_ids);
            cx.notify();
        }
        Event::PinnedTimeline { room_id, changes } => chat.pinned_timeline(&room_id, changes, cx),
        Event::Call(state) => {
            let call = chat.call.clone();
            let name = state
                .as_ref()
                .filter(|state| !call.read(cx).connected_to(&state.room_id))
                .and_then(|state| chat.room_name(&state.room_id, cx));
            let ended = state.is_none();
            call.update(cx, |call, cx| call.apply(state, name, cx));
            if ended {
                chat.call_ended(cx);
            }
        }
        Event::CallDevices(devices) => chat.call_devices_loaded(devices, cx),
        Event::CallElsewhere(elsewhere) => {
            let elsewhere = elsewhere.map(|call| Elsewhere {
                room_name: chat.room_name(&call.room_id, cx).unwrap_or_default(),
                call,
            });
            let call = chat.call.clone();
            call.update(cx, |call, cx| call.set_elsewhere(elsewhere, cx));
        }
        Event::Sounds(event) => {
            let board = chat.soundboard(cx);
            board.update(cx, |board, cx| board.handle(event, window, cx));
        }
        Event::ShareOptions(options) => chat
            .call
            .clone()
            .update(cx, |call, cx| call.share_options_loaded(options, cx)),
        Event::Gifs(GifEvent::Embed { link, embed }) => chat.embed_loaded(link, embed, cx),
        Event::Gifs(event) => chat
            .gifs
            .clone()
            .update(cx, |gifs, cx| gifs.handle(event, window, cx)),
        Event::LinkPreview { link, preview } => chat.link_previewed(link, preview, cx),
        Event::People(people) => chat.people_loaded(people, cx),
        Event::Explore(event) => chat.explore_event(event, cx),
        Event::ThreadMentions(mentions) => chat.thread_mentions_changed(mentions, cx),
        Event::Search { id, page } => chat.search_page(id, page, cx),
        Event::Room(event) => chat.room_event(event, window, cx),
        Event::TimelineFocus { room_id, event_id } => chat.timeline_focused(&room_id, event_id, cx),
        Event::NewerLoaded {
            room_id,
            reached_end,
        } => chat.newer_loaded(&room_id, reached_end),
        Event::Inbox { id, page } => chat.inbox_loaded(id, page, cx),
        Event::InboxChanged { id, changes } => chat.inbox_changed(id, changes, cx),
        Event::Missed(_)
        | Event::Policies(_)
        | Event::Admin(_)
        | Event::Identity(_)
        | Event::LoginIcon { .. }
        | Event::DeviceLogin { .. }
        | Event::Accounts { .. }
        | Event::SessionEnded { .. }
        | Event::LoginRequired
        | Event::StorageLocked { .. }
        | Event::StorageProtection(_)
        | Event::LoggedOut
        | Event::LoggedIn { .. }
        | Event::LoginMethods(_)
        | Event::LoginFailed(_)
        | Event::PasswordReset(_)
        | Event::Auth(_)
        | Event::Connection(_)
        | Event::Account(_)
        | Event::Security(_)
        | Event::QrLogin(_)
        | Event::IncomingCall(_)
        | Event::CallDeclined { .. }
        | Event::Transfers(_)
        | Event::Relay(_)
        | Event::Working(_)
        | Event::Transfer(_)
        | Event::Emoji(_)
        | Event::Profiles(_)
        | Event::Failed(_)
        | Event::BrowserLogin(_)
        | Event::OpenLink(_)
        | Event::Notification { .. }
        | Event::MediaPreviews(_)
        | Event::ServerFeatures(_)
        | Event::Emails(_)
        | Event::Bridges(_)
        | Event::NotificationRules(_)
        | Event::Nicknames(_)
        | Event::IgnoredUsers(_) => {}
    }
    None
}
