mod card;
mod edit;
mod fields;
mod presence;
mod servers;
mod status;

use std::{path::PathBuf, pin::pin, sync::Arc};

use matrix_sdk::{Client, Room, ruma::RoomId};
use matrix_sdk_ui::spaces::SpaceService;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{Error, Event, MediaRef, own_account::OwnAccount, working};

pub(crate) use presence::PresenceWatcher;
pub(crate) use status::{OwnStatus, StatusTask};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presence {
    Online,
    Idle,
    DoNotDisturb,
    #[default]
    Offline,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceInfo {
    pub presence: Presence,
    pub last_active_ms: Option<u64>,
    pub status: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProfileSupport {
    pub display_name: bool,
    pub avatar: bool,
    pub time_zone: bool,
    pub pronouns: bool,
    pub banner: bool,
    pub presence: bool,
}

#[derive(Clone, Debug, Default)]
pub struct UserCard {
    pub user_id: Arc<str>,
    pub name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
    pub room_name: Option<Arc<str>>,
    pub room_avatar: Option<MediaRef>,
    pub time_zone: Option<Arc<str>>,
    pub pronouns: Option<Arc<str>>,
    pub banner: Option<MediaRef>,
    pub power_level: Option<i64>,
    pub custom_role: Option<Arc<str>>,
    pub member_since_ms: Option<u64>,
    pub mutual_servers: Vec<Arc<str>>,
    pub mutual_direct: Vec<Arc<str>>,
    pub mutual_rooms: Option<Vec<MutualRoom>>,
}

#[derive(Clone, Debug)]
pub struct MutualRoom {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
}

#[derive(Clone, Debug, Default)]
pub struct OwnProfile {
    pub user_id: Arc<str>,
    pub name: Option<Arc<str>>,
    pub avatar: Option<MediaRef>,
    pub time_zone: Option<Arc<str>>,
    pub pronouns: Option<Arc<str>>,
    pub banner: Option<MediaRef>,
    pub presence: Presence,
    pub status: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
pub enum AvatarChange {
    Keep,
    Set(PathBuf),
    Remove,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureSlot {
    Avatar,
    Banner,
}

#[derive(Debug)]
pub enum ProfileCommand {
    LoadCard {
        user_id: Arc<str>,
        room_id: Option<Arc<str>>,
        server_id: Option<Arc<str>>,
    },
    WatchPresence(Vec<Arc<str>>),
    PausePresence(bool),
    LoadOwn,
    SetName(String),
    SetAvatar(AvatarChange),
    SetTimeZone(Option<String>),
    SetPronouns(Option<String>),
    SetBanner(Option<PathBuf>),
    SetCropped {
        slot: PictureSlot,
        path: PathBuf,
        crop: Crop,
    },
    SetPresence {
        presence: Presence,
        status: Option<String>,
    },
    SetServerProfile {
        space_id: Arc<str>,
        name: Option<String>,
        avatar: AvatarChange,
    },
}

#[derive(Debug)]
pub enum ProfileEvent {
    Support(ProfileSupport),
    Card(Box<UserCard>),
    Presence(Vec<(Arc<str>, PresenceInfo)>),
    Own(OwnProfile),
    OwnStatus {
        presence: Presence,
        status: Option<Arc<str>>,
    },
    Saved,
    Failed(Error),
}

pub(crate) struct Profiles {
    commands: UnboundedSender<ProfileCommand>,
}

impl Profiles {
    pub fn start(
        own: OwnAccount,
        spaces: Arc<SpaceService>,
        status: OwnStatus,
        watcher: PresenceWatcher,
    ) -> Self {
        let (commands, receiver) = mpsc::unbounded_channel();
        kova_platform::task::spawn(run(own, spaces, status, watcher, receiver));
        Self { commands }
    }

    pub fn handle(&self, command: ProfileCommand) {
        let _ = self.commands.send(command);
    }
}

fn known_room(client: &Client, id: &str) -> Option<Room> {
    client.get_room(&RoomId::parse(id).ok()?)
}

fn send(events: &UnboundedSender<Event>, event: ProfileEvent) {
    let _ = events.send(Event::Profiles(event));
}

async fn run(
    account: OwnAccount,
    spaces: Arc<SpaceService>,
    status: OwnStatus,
    watcher: PresenceWatcher,
    mut commands: UnboundedReceiver<ProfileCommand>,
) {
    let (client, events) = (account.client.clone(), account.events.clone());
    let mut support: Option<ProfileSupport> = None;
    let mut detecting = pin!(announce_support(&client, &status, &events));
    loop {
        let command = tokio::select! {
            detected = &mut detecting, if support.is_none() => {
                support = Some(detected);
                continue;
            }
            command = commands.recv() => command,
        };
        let Some(command) = command else {
            return;
        };
        match command {
            ProfileCommand::WatchPresence(users) => {
                watcher.watch(users);
                continue;
            }
            ProfileCommand::PausePresence(paused) => {
                watcher.pause(paused);
                continue;
            }
            _ => {}
        }
        let support = match support {
            Some(known) => known,
            None => *support.insert((&mut detecting).await),
        };
        match command {
            ProfileCommand::LoadCard {
                user_id,
                room_id,
                server_id,
            } => {
                if support.presence {
                    let (client, watcher) = (client.clone(), watcher.clone());
                    let user_id = user_id.clone();
                    kova_platform::task::spawn(
                        async move { watcher.load_one(&client, &user_id).await },
                    );
                }
                let (client, spaces, events) = (client.clone(), spaces.clone(), events.clone());
                kova_platform::task::spawn(async move {
                    let request = card::Request {
                        user_id,
                        room_id,
                        server_id,
                    };
                    let event = match card::load(&client, &spaces, request).await {
                        Ok(card) => ProfileEvent::Card(Box::new(card)),
                        Err(error) => ProfileEvent::Failed(error),
                    };
                    send(&events, event);
                });
            }
            ProfileCommand::LoadOwn => {
                kova_platform::task::spawn(edit::send_own(
                    client.clone(),
                    support,
                    status.choice(),
                    events.clone(),
                ));
            }
            command => {
                let working = working::start(&command, &events);
                let applied = edit::apply(
                    account.clone(),
                    spaces.clone(),
                    command,
                    support,
                    status.clone(),
                );
                kova_platform::task::spawn(async move {
                    let _working = working;
                    applied.await;
                });
            }
        }
    }
}

async fn announce_support(
    client: &Client,
    status: &OwnStatus,
    events: &UnboundedSender<Event>,
) -> ProfileSupport {
    let support = detect(client, status).await;
    send(events, ProfileEvent::Support(support));
    support
}

async fn detect(client: &Client, status: &OwnStatus) -> ProfileSupport {
    let capabilities = client.homeserver_capabilities();
    let fields = capabilities.extended_profile_fields().await.ok();
    let can_set = |name: &str| {
        fields
            .as_ref()
            .is_some_and(|fields| fields.can_set_field(&name.into()))
    };
    ProfileSupport {
        display_name: capabilities.can_change_displayname().await.unwrap_or(true),
        avatar: capabilities.can_change_avatar().await.unwrap_or(true),
        time_zone: can_set(fields::TIME_ZONE),
        pronouns: can_set(fields::PRONOUNS_UNSTABLE),
        banner: can_set(fields::BANNER_UNSTABLE),
        presence: status.is_supported().await,
    }
}
