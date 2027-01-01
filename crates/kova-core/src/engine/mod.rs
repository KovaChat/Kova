mod accounts;
mod pending;

use std::sync::Arc;

use matrix_sdk::{Client, ruma::OwnedRoomId};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{
    Error, Event,
    auth::Authorizer,
    calls::{CallCommand, Departure},
    client::Command,
    downloads, login, login_methods,
    own_account::OwnPicture,
    privacy,
    qr_login::QrLogin,
    session::Session,
    storage::{AccountList, AccountStorage, Storage},
};

use accounts::unlock;
use pending::PendingLogin;

pub(crate) enum Signal {
    CallMoved(Departure),
    Reopen,
    PreviewSound(Option<Vec<i16>>),
    WatchRoom(OwnedRoomId),
    UnwatchRoom(OwnedRoomId),
    LoggedIn {
        account: AccountStorage,
        client: Client,
    },
    LoginFailed(Error),
    OwnProfile {
        account_id: String,
        name: Option<Arc<str>>,
        picture: Option<OwnPicture>,
    },
    SessionEnded {
        account_id: String,
        soft: bool,
    },
}

struct Engine {
    storage: Storage,
    accounts: AccountList,
    session: Option<Session>,
    pending: Option<PendingLogin>,
    auth: Authorizer,
    qr: QrLogin,
    events: UnboundedSender<Event>,
    signals: UnboundedSender<Signal>,
}

pub(crate) async fn run(
    storage: Storage,
    mut commands: UnboundedReceiver<Command>,
    events: UnboundedSender<Event>,
) {
    if !unlock(&storage, &mut commands, &events).await {
        return;
    }
    let accounts = match storage.accounts().await {
        Ok(accounts) => accounts,
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            AccountList::default()
        }
    };
    downloads::clear_open();
    let (signals, mut signal_receiver) = mpsc::unbounded_channel();
    let mut engine = Engine {
        storage,
        accounts,
        session: None,
        pending: None,
        auth: Authorizer::new(events.clone()),
        qr: QrLogin::default(),
        events,
        signals,
    };
    engine.restore().await;
    engine.send_accounts();
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(command) => engine.command(command).await,
                None => return,
            },
            Some(signal) = signal_receiver.recv() => engine.signal(signal).await,
        }
    }
}

impl Engine {
    async fn signal(&mut self, signal: Signal) {
        match signal {
            Signal::CallMoved(departure) => {
                if let Some(open) = &mut self.session {
                    open.call_command(CallCommand::MovedAway(departure));
                }
            }
            Signal::PreviewSound(samples) => {
                if let Some(open) = &mut self.session {
                    open.call_command(CallCommand::PreviewSound(samples));
                }
            }
            Signal::WatchRoom(room_id) => {
                if let Some(open) = &mut self.session {
                    open.watch_room(room_id).await;
                }
            }
            Signal::UnwatchRoom(room_id) => {
                if let Some(open) = &mut self.session {
                    open.unwatch_room(&room_id).await;
                }
            }
            Signal::Reopen => {
                self.close_session().await;
                self.restore().await;
                if let Some(open) = &self.session {
                    open.security(crate::SecurityCommand::LoadDevices);
                }
            }
            Signal::LoggedIn { account, client } => {
                self.pending = None;
                self.close_session().await;
                match self.start(&account, client).await {
                    Ok(started) => {
                        let record = started.account_record(account.id());
                        for replaced in self.accounts.add(record) {
                            let _ = self.storage.account(&replaced).clear().await;
                        }
                        self.save_accounts();
                        self.session = Some(started);
                    }
                    Err(error) => {
                        if !self.accounts.contains(account.id()) {
                            let _ = account.clear().await;
                        }
                        self.send(Event::LoginFailed(error));
                        self.restore().await;
                    }
                }
            }
            Signal::LoginFailed(error) => {
                if let Some(pending) = self.pending.take()
                    && pending.new
                {
                    let _ = pending.account.clear().await;
                }
                self.send(Event::LoginFailed(error));
            }
            Signal::OwnProfile {
                account_id,
                name,
                picture,
            } => self.own_profile(&account_id, name, picture),
            Signal::SessionEnded { account_id, soft } => {
                if self.accounts.active.as_deref() != Some(&*account_id) {
                    return;
                }
                let Some(ended) = self.session.take() else {
                    return;
                };
                let user_id = ended.user_id();
                ended.shutdown().await;
                if !soft {
                    if let Err(error) = self.storage.account(&account_id).clear().await {
                        self.send(Event::Failed(error));
                    }
                    self.accounts.remove(&account_id);
                    self.save_accounts();
                }
                self.send(Event::SessionEnded {
                    user_id,
                    can_log_in_again: soft,
                });
                if !soft {
                    self.restore().await;
                }
            }
        }
    }

    fn send(&self, event: Event) {
        let _ = self.events.send(event);
    }

    async fn command(&mut self, command: Command) {
        let events = self.events.clone();
        match (command, &mut self.session) {
            (Command::Login { homeserver, method }, _) => self.login(homeserver, method).await,
            (Command::LoginAgain(method), _) => self.login_again(method).await,
            (Command::CancelLogin, _) => self.cancel_login().await,
            (Command::QrLogin(command), open) => {
                let client = open.as_ref().map(|open| open.client());
                self.qr.handle(client, command, &events);
            }
            (
                Command::ResetPassword {
                    homeserver,
                    email,
                    new_password,
                    log_out_devices,
                },
                _,
            ) => {
                let auth = self.auth.clone();
                kova_platform::task::spawn(async move {
                    let result = login::reset_password(
                        &homeserver,
                        email,
                        new_password,
                        log_out_devices,
                        &auth,
                    )
                    .await;
                    let _ = events.send(Event::PasswordReset(result));
                });
            }
            (Command::AnswerAuth { id, answer }, _) => self.auth.answer(id, answer),
            (Command::Account(command), Some(open)) => open.account(command, &events),
            (Command::Admin(command), Some(open)) => open.admin(command, &events),
            (Command::Identity(command), Some(open)) => open.identity(command, &events),
            (Command::LoadLoginIcon { homeserver, icon }, _) => {
                kova_platform::task::spawn(async move {
                    let bytes = login_methods::icon(&homeserver, &icon).await;
                    let _ = events.send(Event::LoginIcon {
                        key: icon.key,
                        bytes: bytes.map(Arc::from),
                    });
                });
            }
            (Command::Room(command), Some(open)) => open.room(command, &events),
            (Command::Discover(homeserver), _) => {
                kova_platform::task::spawn(async move {
                    let _ = events.send(match login_methods::discover(&homeserver).await {
                        Ok(methods) => Event::LoginMethods(methods),
                        Err(error) => Event::LoginFailed(error),
                    });
                });
            }
            (Command::UnlockStorage(_) | Command::ForgetLockedStorage, _) => {}
            (Command::ProtectStorage(password), _) => {
                if let Err(error) = self.storage.protect(&self.accounts, password).await {
                    self.send(Event::Failed(error));
                }
                self.send(Event::StorageProtection(self.storage.state().await));
            }
            (Command::LoadStorageProtection, _) => {
                self.send(Event::StorageProtection(self.storage.state().await));
            }
            (Command::SwitchAccount(id), session) => {
                if self.accounts.active.as_deref() == Some(&*id) && session.is_some() {
                    return;
                }
                self.close_session().await;
                self.accounts.active = Some(id.to_string());
                self.save_accounts();
                self.restore().await;
            }
            (
                Command::SetPrivacy {
                    read_receipts,
                    typing,
                },
                _,
            ) => privacy::set(read_receipts, typing),
            (Command::SetKlipyKey(key), Some(open)) => open.set_klipy_key(key, &events),
            (Command::Logout { everywhere }, _) => self.log_out(everywhere).await,
            (Command::OpenRoom(room_id), Some(open)) => {
                if let Err(error) = open.open(room_id, None, &events).await {
                    let _ = events.send(Event::Failed(error));
                }
            }
            (Command::OpenAt { room_id, event_id }, Some(open)) => {
                if let Err(error) = open.open(room_id.clone(), Some(event_id), &events).await {
                    let _ = events.send(Event::Failed(error));
                    if let Err(error) = open.open(room_id, None, &events).await {
                        let _ = events.send(Event::Failed(error));
                    }
                }
            }
            (Command::CloseRoom, Some(open)) => open.close().await,
            #[cfg(feature = "mobile")]
            (Command::Reconnect, Some(open)) => open.reconnect().await,
            #[cfg(feature = "mobile")]
            (Command::RegisterPush(token), Some(open)) => {
                crate::push::register(open.client().clone(), token, events);
            }
            #[cfg(feature = "mobile")]
            (
                Command::Pushed {
                    room_id,
                    event_id,
                    done,
                },
                open,
            ) => match open {
                Some(open) => open.pushed(room_id, &event_id, done),
                None => {
                    let _ = done.send(true);
                }
            },
            (Command::SetIgnored { user_id, ignored }, Some(open)) => {
                open.set_ignored(user_id, ignored, &events)
            }
            (
                Command::SaveDraft {
                    room_id,
                    thread_id,
                    draft,
                },
                Some(open),
            ) => open.save_draft(room_id, thread_id, draft).await,
            (Command::LoadChannels(space_id), Some(open)) => open.load_channels(space_id, &events),
            (Command::LoadMembers(room_id), Some(open)) => open.load_members(room_id, &events),
            (Command::Recover(key), Some(open)) => open.recover(key, &events),
            (Command::EnableRecovery, Some(open)) => open.enable_recovery(&events),
            (Command::Membership(change), Some(open)) => open.change_membership(change, &events),
            (Command::LoadOlder, Some(open)) => open.load_older(),
            (Command::JoinCall(room_id, arrival), Some(open)) => {
                open.join_call(room_id, arrival, &events).await
            }
            (Command::AnswerCall, Some(open)) => open.answer_call().await,
            (Command::DeclineCall, Some(open)) => open.decline_call(),
            (Command::Call(command), Some(open)) => open.call_command(command),
            (Command::Transfer(command), Some(open)) => open.transfer(command),
            (Command::Sounds(command), Some(open)) => open.sounds(command),
            (Command::LoadCallDevices, _) => {
                kova_platform::task::spawn(async move {
                    let _ = events.send(match crate::calls::list_devices().await {
                        Ok(devices) => Event::CallDevices(devices),
                        Err(error) => Event::Failed(error),
                    });
                });
            }
            (Command::SetCallDevices(choice), session) => {
                crate::calls::choose_devices(choice);
                if let Some(open) = session {
                    open.call_command(CallCommand::FollowDevices);
                }
            }
            (Command::SetPersonVolumes(people), session) => {
                crate::calls::store_volumes(people);
                if let Some(open) = session {
                    open.call_command(CallCommand::FollowVolumes);
                }
            }
            (Command::Gifs(command), Some(open)) => open.gifs(command),
            (Command::Emoji(command), Some(open)) => open.emoji(command),
            (Command::Server(command), Some(open)) => open.server(command, &events),
            (Command::Security(command), Some(open)) => open.security(command),
            (Command::Profile(command), Some(open)) => open.profile(command),
            (Command::SetNickname { user_id, nickname }, Some(open)) => {
                open.set_nickname(user_id, nickname)
            }
            (Command::LoadPeople, Some(open)) => open.load_people(&events),
            (Command::Notifications(command), Some(open)) => open.notifications(command),
            (Command::Search(request), Some(open)) => open.search(request, &events),
            (Command::SearchMore, Some(open)) => open.search_more(),
            (Command::Explore(command), Some(open)) => open.explore(command, &events),
            (Command::Shutdown(done), _) => {
                self.cancel_login().await;
                self.close_session().await;
                let _ = done.send(());
            }
            (Command::LoadMedia { media, thumbnail }, open) => match open {
                Some(open) => open.load_media(media, thumbnail, &events),
                None => self.send(Event::MediaLoaded {
                    key: media.key,
                    thumbnail,
                    bytes: None,
                }),
            },
            (Command::LoadAvatar { media, size }, open) => {
                let bytes = self
                    .accounts
                    .with_avatar(&media.key)
                    .and_then(|account| self.storage.account(&account.id).picture());
                match open {
                    Some(open) if bytes.is_none() => open.load_avatar(media, size, &events),
                    _ => self.send(Event::AvatarLoaded {
                        key: media.key,
                        size,
                        bytes: bytes.map(Arc::from),
                    }),
                }
            }
            (Command::Inbox(request), Some(open)) => open.load_inbox(request, &events),
            (Command::CloseInbox, Some(open)) => open.close_inbox(),
            (Command::ListBroken(list), Some(open)) => {
                list.report();
                open.send_again(list, &events);
            }
            (Command::Emails(command), Some(open)) => open.emails(command, &events),
            (Command::Bridges(command), Some(open)) => open.bridges(command),
            (Command::MediaPreviews(command), Some(open)) => open.media_previews(command, &events),
            (Command::Policy(command), Some(open)) => open.policy(command),
            (Command::PreviewLink(link), Some(open)) => open.preview_link(link, &events),
            (Command::Media(command), Some(open)) => open.media(command, &events),
            (command, Some(open)) => {
                if let Some(room) = open.current_room() {
                    match command {
                        Command::Send {
                            body,
                            reply_to,
                            mentions,
                        } => room.send(body, reply_to, mentions, &events),
                        Command::SendEmote(body) => room.send_emote(body, &events),
                        Command::SendSticker(sticker) => room.send_sticker(sticker, &events),
                        Command::Edit { id, body, mentions } => {
                            room.edit(id, body, mentions, &events)
                        }
                        Command::Redact { id, reason } => room.redact(id, reason, &events),
                        Command::Message(command) => room.message(command, &events),
                        Command::Forward { id, room_id } => room.forward(id, room_id, &events),
                        Command::Poll(command) => room.poll(command, &events),
                        Command::Pin { id, pinned } => room.pin(id, pinned, &events),
                        Command::ShowPins(show) => room.show_pins(show, &events),
                        Command::React { id, emoji } => room.react(id, emoji, &events),
                        Command::Upload {
                            source,
                            personal_data,
                            caption,
                            mentions,
                            details,
                        } => {
                            let file = crate::PickedFile { source, details };
                            room.upload(file, personal_data, caption, mentions, &events)
                        }
                        Command::UploadFiles {
                            files,
                            personal_data,
                        } => room.upload_files(files, personal_data, &events),
                        Command::LoadNewer => room.load_newer(&events),
                        Command::Read(reading) => room.set_reading(reading),
                        Command::Typing(typing) => room.typing(typing),
                        Command::Thread(command) => room.thread(command, &events),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}
