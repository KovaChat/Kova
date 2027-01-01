mod calls;
mod commands;

use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    media::MediaRetentionPolicy,
    ruma::{OwnedRoomId, RoomId, api::client::session::logout_all},
};
use matrix_sdk_ui::{
    room_list_service::RoomListService, spaces::SpaceService, sync_service::SyncService,
};
#[cfg(feature = "mobile")]
use tokio::sync::oneshot;
use tokio::{sync::Notify, sync::mpsc::UnboundedSender};

use crate::{
    Error, Event, GifCommand, ListKind, admin,
    auth::Authorizer,
    awake::{self, watch_awake},
    bridges::Bridges,
    calls::{Call, Legacy, may_be_sticky, watch_moves},
    downloads::Downloads,
    drafts::{self, Drafts},
    emoji::Emojis,
    encryption,
    engine::Signal,
    gifs::Gifs,
    identity::Identity,
    ignored,
    inbox::{self, Inbox},
    link_preview::LinkPreviews,
    media_previews::PreviewsTask,
    members::SyncedMembers,
    nicknames::Nicknames,
    notification_settings::Notifications,
    notifications::{self, Notifier},
    own_account::OwnAccount,
    policy::PolicyLists,
    profile::{OwnStatus, PresenceWatcher, Profiles, StatusTask},
    rooms,
    search::Search,
    secrets::{self, SecretKind},
    security::{self, CameraScan, Verifier},
    server::MemberPages,
    server_features,
    soundboard::Sounds,
    spaces,
    storage::{AccountRecord, AccountStorage},
    sync::{self, Reachable},
    thread_mentions::ThreadMentions,
    timeline::OpenRoom,
    transfers::Transfers,
};

const LOG_OUT_ACTION: &str = "log out";
const KLIPY_ACCOUNT: &str = "klipy";

pub(crate) struct Session {
    client: Client,
    auth: Authorizer,
    account_id: String,
    signals: UnboundedSender<Signal>,
    sync: Arc<SyncService>,
    room_list: Arc<RoomListService>,
    reachable: Reachable,
    spaces: Arc<SpaceService>,
    tasks: [JoinHandle<()>; 10],
    open_room: Option<OpenRoom>,
    rooms_again: Arc<Notify>,
    inbox: Option<Inbox>,
    previews: PreviewsTask,
    bridges: Bridges,
    call: Option<Call>,
    legacy: Legacy,
    _legacy_handler: EventHandlerDropGuard,
    _moves: EventHandlerDropGuard,
    #[cfg(not(feature = "mobile"))]
    _answers: crate::quiet::Answers,
    drafts: Drafts,
    gifs: Gifs,
    emojis: Emojis,
    sounds: Sounds,
    transfers: Transfers,
    profiles: Profiles,
    _status: StatusTask,
    nicknames: Nicknames,
    notifications: Notifications,
    synced_members: SyncedMembers,
    search: Option<Search>,
    downloads: Downloads,
    link_previews: LinkPreviews,
    policies: PolicyLists,
    camera: Arc<CameraScan>,
    identity: Identity,
    thread_mentions: ThreadMentions,
    #[cfg(feature = "mobile")]
    pushes: crate::push::Pushes,
    watched: Vec<OwnedRoomId>,
    verifier: Verifier,
    member_pages: MemberPages,
}

impl Session {
    pub async fn start(
        storage: &AccountStorage,
        client: Client,
        auth: Authorizer,
        events: &UnboundedSender<Event>,
        signals: UnboundedSender<Signal>,
    ) -> Result<Self, Error> {
        let user_id = client
            .user_id()
            .map(|id| Arc::from(id.as_str()))
            .expect("session is logged in");
        let _ = events.send(Event::LoggedIn { user_id });
        let own = OwnAccount {
            client: client.clone(),
            account_id: storage.id().to_owned(),
            signals: signals.clone(),
            events: events.clone(),
        };
        kova_platform::task::spawn(own.clone().announce());
        let _ = client
            .media()
            .set_media_retention_policy(MediaRetentionPolicy::default())
            .await;
        // The server sends sticky events again only to a new connection, and the SDK forgets them
        // on a restart. Who is in a call would be missing from it.
        let resumes = !may_be_sticky(&client).await;
        let sync = Arc::new(
            SyncService::builder(client.clone())
                .with_offline_mode()
                .with_share_pos(resumes)
                .build()
                .await
                .map_err(|error| Error::matrix("start syncing")(&error))?,
        );
        let room_list = sync.room_list_service();
        let reachable = Reachable::watch(&room_list);
        let previews = PreviewsTask::start(&client, reachable.clone(), events.clone()).await;
        let spaces = Arc::new(SpaceService::new(client.clone()).await);
        let own_status = OwnStatus::default();
        let thread_mentions = ThreadMentions::start(&client, events.clone());
        let notifier = Notifier::new(
            #[cfg(feature = "mobile")]
            &client,
            own_status.clone(),
            thread_mentions.clone(),
            events.clone(),
        );
        #[cfg(not(feature = "mobile"))]
        let answers = crate::quiet::Answers::start(&client, own_status.clone());
        notifications::register(&client, notifier.clone()).await;
        let verifier = Verifier::new(events.clone(), signals.clone());
        security::register(&client, &verifier);
        let mut awake = watch_awake();
        let starts = *awake.borrow_and_update();
        let rooms_again = Arc::new(Notify::new());
        let tasks = [
            kova_platform::task::spawn(rooms::forward(
                room_list.clone(),
                reachable.clone(),
                rooms_again.clone(),
                events.clone(),
            )),
            kova_platform::task::spawn(spaces::forward(spaces.clone(), events.clone())),
            kova_platform::task::spawn(encryption::forward(client.clone(), events.clone())),
            kova_platform::task::spawn(sync::supervise(
                client.clone(),
                sync.clone(),
                sync.state(),
                events.clone(),
            )),
            kova_platform::task::spawn(awake::follow(sync.clone(), awake)),
            kova_platform::task::spawn(sync::keep_sending(client.clone())),
            kova_platform::task::spawn(server_features::announce(
                client.clone(),
                reachable.clone(),
                events.clone(),
            )),
            kova_platform::task::spawn(admin::announce(
                client.clone(),
                reachable.clone(),
                events.clone(),
            )),
            kova_platform::task::spawn(ignored::forward(client.clone(), events.clone())),
            kova_platform::task::spawn(sync::watch_session(
                client.clone(),
                storage.clone(),
                signals.clone(),
            )),
        ];
        if starts {
            sync.start().await;
        }
        kova_platform::task::spawn(inbox::send_missed(
            client.clone(),
            thread_mentions.clone(),
            events.clone(),
        ));
        let presence = PresenceWatcher::new(events.clone());
        let profiles = Profiles::start(own, spaces.clone(), own_status.clone(), presence.clone());
        let status = StatusTask::start(&client, &own_status, presence, events.clone());
        let drafts = Drafts::start(&client, events.clone());
        let gifs = Gifs::start(&client, events.clone());
        let emojis = Emojis::start(&client, spaces.clone(), events.clone());
        let sounds = Sounds::new(
            client.clone(),
            spaces.clone(),
            events.clone(),
            signals.clone(),
        );
        let policies = PolicyLists::start(&client, sync.state(), events.clone());
        let nicknames = Nicknames::start(&client, events.clone());
        let (legacy, legacy_handler) = Legacy::start(&client, own_status.clone(), events.clone());
        let moves = watch_moves(&client, signals.clone());
        let notifications = Notifications::start(&client, spaces.clone(), events.clone());
        if let Some(key) = secrets::load(SecretKind::KlipyKey, KLIPY_ACCOUNT).await {
            gifs.handle(GifCommand::SetKlipyKey(Some(key)), None);
        }
        let bridges = Bridges::start(&client, signals.clone(), events.clone());
        let identity = Identity::new(client.clone(), auth.clone());
        Ok(Self {
            auth,
            account_id: storage.id().to_owned(),
            signals,
            drafts,
            gifs,
            emojis,
            sounds,
            transfers: Transfers::start(&client, events.clone()),
            profiles,
            _status: status,
            nicknames,
            notifications,
            client,
            #[cfg(feature = "mobile")]
            pushes: crate::push::Pushes::new(notifier, sync.clone()),
            sync,
            room_list,
            reachable,
            spaces,
            tasks,
            open_room: None,
            rooms_again,
            inbox: None,
            previews,
            bridges,
            call: None,
            legacy,
            _legacy_handler: legacy_handler,
            _moves: moves,
            #[cfg(not(feature = "mobile"))]
            _answers: answers,
            synced_members: SyncedMembers::default(),
            search: None,
            downloads: Downloads::default(),
            link_previews: LinkPreviews::default(),
            policies,
            camera: Arc::default(),
            watched: Vec::new(),
            verifier,
            member_pages: MemberPages::default(),
            thread_mentions,
            identity,
        })
    }

    pub async fn open(
        &mut self,
        room_id: Arc<str>,
        event_id: Option<Arc<str>>,
        events: &UnboundedSender<Event>,
    ) -> Result<(), Error> {
        if self
            .open_room
            .as_ref()
            .is_some_and(|open| open.room_id == room_id && open.event_id == event_id)
        {
            self.send_again(ListKind::Messages, events);
            let _ = events.send(Event::HistoryLoaded {
                room_id,
                reached_start: false,
            });
            return Ok(());
        }
        self.open_room = None;
        let parsed =
            RoomId::parse(&*room_id).map_err(|error| Error::matrix("open the room")(&error))?;
        let room = self.client.get_room(&parsed).ok_or_else(|| {
            Error::text("open the room", format!("{room_id} is not a known room"))
        })?;
        self.subscribe(Some(&room_id)).await;
        drafts::load(room.clone(), room_id.clone(), None, events);
        let open = OpenRoom::open(
            &room,
            room_id,
            event_id,
            self.emojis.loader(),
            self.synced_members.clone(),
            events,
        )
        .await?;
        self.open_room = Some(open);
        Ok(())
    }

    #[cfg(feature = "mobile")]
    pub async fn reconnect(&self) {
        self.sync.stop().await;
        self.sync.start().await;
    }

    #[cfg(feature = "mobile")]
    pub fn pushed(&self, room_id: String, event_id: &str, done: oneshot::Sender<bool>) {
        let client = self.client.clone();
        self.pushes
            .receive(client, self.legacy.clone(), room_id, event_id, done);
    }

    pub fn send_again(&self, list: ListKind, events: &UnboundedSender<Event>) {
        if list == ListKind::Rooms {
            self.rooms_again.notify_one();
        } else if let Some(open) = &self.open_room {
            open.send_again(list, events);
        }
    }

    pub async fn close(&mut self) {
        self.open_room = None;
        self.search = None;
        self.subscribe(self.open_id()).await;
    }

    pub fn load_older(&self) {
        if let Some(open) = &self.open_room {
            open.load_older();
        }
    }

    pub fn current_room(&self) -> Option<&OpenRoom> {
        self.open_room.as_ref()
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn user_id(&self) -> Arc<str> {
        self.client
            .user_id()
            .map(|id| Arc::from(id.as_str()))
            .expect("session is logged in")
    }

    pub fn account_record(&self, id: &str) -> AccountRecord {
        AccountRecord {
            id: id.to_string(),
            user_id: self
                .client
                .user_id()
                .map(ToString::to_string)
                .unwrap_or_default(),
            homeserver: self.client.homeserver().to_string(),
            name: None,
            avatar: None,
        }
    }

    pub async fn shutdown(mut self) {
        if let Some(call) = self.call.take() {
            call.finish().await;
        }
        self.drafts.finish().await;
        self.sync.stop().await;
        inbox::remember_online(&self.client).await;
    }

    pub async fn logout(mut self, storage: &AccountStorage, everywhere: bool) -> Result<(), Error> {
        if let Some(call) = self.call.take() {
            call.finish().await;
        }
        self.drafts.finish().await;
        self.sync.stop().await;
        let result = if everywhere {
            self.client
                .send(logout_all::v3::Request::new())
                .await
                .map(drop)
                .map_err(|error| Error::matrix(LOG_OUT_ACTION)(&error))
        } else {
            self.client
                .logout()
                .await
                .map_err(|error| Error::matrix(LOG_OUT_ACTION)(&error))
        };
        drop(self);
        storage.clear().await?;
        result
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.camera.stop();
        for task in &self.tasks {
            task.abort();
        }
    }
}
