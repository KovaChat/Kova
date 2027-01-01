mod category;
mod create;
mod directory;
mod edit;
mod event_levels;
mod levels;
mod order;
mod people;
mod permissions;
mod roles;
mod settings;
mod space_roles;
mod structure;

use std::{path::PathBuf, sync::Arc};

use matrix_sdk::{Client, Room, ruma::RoomId};
use matrix_sdk_ui::spaces::SpaceService;
use tokio::sync::mpsc::UnboundedSender;

use crate::{ChannelKind, Error, Event, working};

pub(crate) use directory::MemberPages;
pub use directory::{Membership, ServerMember};
pub use event_levels::{EventLevels, LevelSlot};
pub use permissions::Permission;
pub use roles::{CustomRole, Moderation, Role, Roles};
pub(crate) use roles::{ROLES_EVENT, custom_roles, power_levels};
pub use settings::{Access, History, RoomSettings, SettingsUpdate};
pub use space_roles::{LeftOut, LeftOutReason, SpaceChange, SpacePermission, SpaceReport};
pub(crate) use structure::{children, server_rooms};

const CALL_MEMBER_EVENT: &str = "org.matrix.msc3401.call.member";

#[derive(Clone, Debug)]
pub enum Place {
    Up,
    Down,
    At(Arc<str>),
    Into(Arc<str>),
}

#[derive(Debug)]
pub enum ServerCommand {
    CreateServer {
        name: String,
        avatar: Option<PathBuf>,
        public: bool,
    },
    CreateRoom {
        name: String,
        topic: String,
        encrypted: bool,
        voice: bool,
        version: Option<Arc<str>>,
        creators: Vec<Arc<str>>,
    },
    CreateChannel {
        space_id: Arc<str>,
        parent: Option<Arc<str>>,
        name: String,
        topic: String,
        kind: ChannelKind,
        encrypted: bool,
        voice: bool,
        version: Option<Arc<str>>,
        creators: Vec<Arc<str>>,
    },
    LoadEventLevels(Arc<str>),
    SetEventLevel {
        room_id: Arc<str>,
        slot: LevelSlot,
        level: Option<i64>,
    },
    LoadSettings(Arc<str>),
    SetTopic {
        room_id: Arc<str>,
        topic: String,
    },
    SaveSettings {
        room_id: Arc<str>,
        update: SettingsUpdate,
    },
    Invite {
        room_id: Arc<str>,
        user_ids: Vec<Arc<str>>,
    },
    MoveChannel {
        space_id: Arc<str>,
        room_id: Arc<str>,
        place: Place,
    },
    MoveServer {
        space_id: Arc<str>,
        place: Place,
    },
    RepairLevels(Vec<Arc<str>>),
    AllowCalls(Vec<Arc<str>>),
    LoadRoles {
        room_id: Arc<str>,
        server_id: Option<Arc<str>>,
    },
    LoadSpaceRoles(Arc<str>),
    ApplyToSpace {
        space_id: Arc<str>,
        change: SpaceChange,
    },
    LoadMemberList(Arc<str>),
    FindMembers {
        id: u64,
        room_id: Arc<str>,
        search: String,
        also: Vec<Arc<str>>,
        offset: usize,
        limit: usize,
    },
    CheckMembers {
        room_id: Arc<str>,
        users: Vec<Arc<str>>,
    },
    LoadPeople {
        room_id: Arc<str>,
        membership: Membership,
    },
    SaveCustomRoles {
        server_id: Arc<str>,
        roles: Vec<CustomRole>,
    },
    SetLevel {
        room_id: Arc<str>,
        user_id: Arc<str>,
        level: i64,
    },
    SetPermission {
        room_id: Arc<str>,
        permission: Permission,
        level: i64,
    },
    Moderate {
        room_id: Arc<str>,
        user_id: Arc<str>,
        moderation: Moderation,
        reason: Option<String>,
    },
    DeleteChannel {
        space_id: Arc<str>,
        room_id: Arc<str>,
        leave: bool,
    },
    LeaveServer {
        space_id: Arc<str>,
        leave_channels: bool,
    },
}

#[derive(Debug)]
pub enum ServerEvent {
    Done {
        created: Option<Arc<str>>,
    },
    Failed(Error),
    Settings {
        room_id: Arc<str>,
        settings: RoomSettings,
    },
    EventLevels {
        room_id: Arc<str>,
        levels: EventLevels,
    },
    Roles {
        room_id: Arc<str>,
        roles: Roles,
    },
    SpaceRoles {
        space_id: Arc<str>,
        permissions: Vec<SpacePermission>,
    },
    SpaceApplied {
        space_id: Arc<str>,
        report: SpaceReport,
    },
    Members {
        room_id: Arc<str>,
        members: Vec<ServerMember>,
        joined: usize,
        first: bool,
        done: bool,
    },
    MemberPage {
        id: u64,
        room_id: Arc<str>,
        total: usize,
        members: Vec<ServerMember>,
    },
    Checked {
        room_id: Arc<str>,
        members: Vec<ServerMember>,
    },
    People {
        room_id: Arc<str>,
        membership: Membership,
        people: Vec<ServerMember>,
    },
    Invited {
        room_id: Arc<str>,
        results: Vec<(Arc<str>, Option<Error>)>,
    },
}

pub(crate) fn spawn(
    client: Client,
    spaces: Arc<SpaceService>,
    pages: MemberPages,
    command: ServerCommand,
    events: UnboundedSender<Event>,
) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let result = match command {
            ServerCommand::LoadMemberList(room_id) => directory::stream(&client, room_id, &events)
                .await
                .map(|()| None),
            ServerCommand::FindMembers {
                id,
                room_id,
                search,
                also,
                offset,
                limit,
            } => {
                let query = directory::Query {
                    id,
                    room_id,
                    search,
                    also,
                    offset,
                    limit,
                };
                pages.load(&client, query).await.map(Some)
            }
            command => run(&client, &spaces, command).await.map(Some),
        };
        let event = match result {
            Ok(event) => event,
            Err(error) => Some(ServerEvent::Failed(error)),
        };
        if let Some(event) = event {
            let _ = events.send(Event::Server(event));
        }
    });
}

async fn run(
    client: &Client,
    spaces: &SpaceService,
    command: ServerCommand,
) -> Result<ServerEvent, Error> {
    let done = |created| ServerEvent::Done { created };
    match command {
        ServerCommand::CreateServer {
            name,
            avatar,
            public,
        } => create::server(client, name, avatar.as_deref(), public)
            .await
            .map(|id| done(Some(id))),
        ServerCommand::CreateRoom {
            name,
            topic,
            encrypted,
            voice,
            version,
            creators,
        } => {
            let new = create::NewChannel {
                name,
                topic,
                kind: ChannelKind::Room,
                encrypted,
                voice,
                version,
                creators,
                public: None,
            };
            create::room(client, new).await.map(|id| done(Some(id)))
        }
        ServerCommand::CreateChannel {
            space_id,
            parent,
            name,
            topic,
            kind,
            encrypted,
            voice,
            version,
            creators,
        } => {
            let new = create::NewChannel {
                name,
                topic,
                kind,
                encrypted,
                voice,
                version,
                creators,
                public: None,
            };
            create::channel(client, &space_id, parent.as_deref(), new)
                .await
                .map(|id| done(Some(id)))
        }
        ServerCommand::LoadEventLevels(room_id) => event_levels::load(client, &room_id)
            .await
            .map(|levels| ServerEvent::EventLevels { room_id, levels }),
        ServerCommand::SetEventLevel {
            room_id,
            slot,
            level,
        } => event_levels::set(client, &room_id, &slot, level)
            .await
            .map(|()| done(None)),
        ServerCommand::LoadSettings(room_id) => settings::load(client, &room_id)
            .await
            .map(|settings| ServerEvent::Settings { room_id, settings }),
        ServerCommand::SetTopic { room_id, topic } => settings::set_topic(client, &room_id, &topic)
            .await
            .map(|()| done(None)),
        ServerCommand::SaveSettings { room_id, update } => {
            settings::save(client, spaces, &room_id, update)
                .await
                .map(|()| done(None))
        }
        ServerCommand::Invite { room_id, user_ids } => {
            let mut results = Vec::with_capacity(user_ids.len());
            for user_id in user_ids {
                let error = settings::invite(client, &room_id, &user_id).await.err();
                results.push((user_id, error));
            }
            Ok(ServerEvent::Invited { room_id, results })
        }
        ServerCommand::MoveChannel {
            space_id,
            room_id,
            place,
        } => structure::move_channel(client, &space_id, &room_id, &place)
            .await
            .map(|()| done(None)),
        ServerCommand::MoveServer { space_id, place } => {
            structure::move_server(client, spaces, &space_id, &place)
                .await
                .map(|()| done(None))
        }
        ServerCommand::RepairLevels(room_ids) => {
            levels::repair(client, &room_ids).await.map(|()| done(None))
        }
        ServerCommand::AllowCalls(room_ids) => levels::allow_calls(client, &room_ids)
            .await
            .map(|()| done(None)),
        ServerCommand::LoadRoles { room_id, server_id } => {
            roles::load(client, &room_id, server_id.as_deref())
                .await
                .map(|roles| ServerEvent::Roles { room_id, roles })
        }
        ServerCommand::LoadSpaceRoles(space_id) => space_roles::load(client, spaces, &space_id)
            .await
            .map(|permissions| ServerEvent::SpaceRoles {
                space_id,
                permissions,
            }),
        ServerCommand::ApplyToSpace { space_id, change } => {
            space_roles::apply(client, spaces, &space_id, change)
                .await
                .map(|report| ServerEvent::SpaceApplied { space_id, report })
        }
        ServerCommand::LoadMemberList(_) | ServerCommand::FindMembers { .. } => Ok(done(None)),
        ServerCommand::CheckMembers { room_id, users } => {
            directory::check(client, room_id, users).await
        }
        ServerCommand::LoadPeople {
            room_id,
            membership,
        } => people::load(client, &room_id, membership)
            .await
            .map(|people| ServerEvent::People {
                room_id,
                membership,
                people,
            }),
        ServerCommand::SaveCustomRoles { server_id, roles } => {
            roles::save_custom(client, &server_id, roles)
                .await
                .map(|()| done(None))
        }
        ServerCommand::SetLevel {
            room_id,
            user_id,
            level,
        } => roles::set_level(client, &room_id, &user_id, level)
            .await
            .map(|()| done(None)),
        ServerCommand::SetPermission {
            room_id,
            permission,
            level,
        } => roles::set_permission(client, &room_id, permission, level)
            .await
            .map(|()| done(None)),
        ServerCommand::Moderate {
            room_id,
            user_id,
            moderation,
            reason,
        } => roles::moderate(client, &room_id, &user_id, moderation, reason.as_deref())
            .await
            .map(|()| done(None)),
        ServerCommand::DeleteChannel {
            space_id,
            room_id,
            leave,
        } => structure::remove_channel(client, spaces, &space_id, &room_id, leave)
            .await
            .map(|()| done(None)),
        ServerCommand::LeaveServer {
            space_id,
            leave_channels,
        } => structure::leave_server(spaces, &space_id, leave_channels)
            .await
            .map(|()| done(None)),
    }
}

pub(crate) fn joined_room(
    client: &Client,
    room_id: &str,
    action: &'static str,
) -> Result<Room, Error> {
    let parsed = RoomId::parse(room_id).map_err(|error| Error::matrix(action)(&error))?;
    client
        .get_room(&parsed)
        .ok_or_else(|| Error::text(action, format!("{room_id} is not a known room")))
}
