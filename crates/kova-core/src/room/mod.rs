mod addresses;
mod answer;
mod dates;
mod peek;
mod places;
mod policy_server;
pub(crate) mod preview;
mod report;
mod upgrade;

use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{
        EventId,
        api::client::{discovery::get_capabilities::v3::RoomVersionStability, room::Visibility},
        events::{StateEventType, room::server_acl::RoomServerAclEventContent},
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use tokio::sync::mpsc::UnboundedSender;

use crate::{Error, Event, room_state, server::joined_room, working};

pub use addresses::Addresses;
pub use peek::PeekPage;
pub use places::Places;
pub(crate) use preview::knock;
pub use preview::{JoinMode, RoomPreview, RoomRelation};
pub use report::ReportTarget;

const TAG_ACTION: &str = "sort the room";
const UNREAD_ACTION: &str = "mark the room as unread";
const ACL_ACTION: &str = "change the allowed homeservers";
const VERSIONS_ACTION: &str = "load the room versions";
const LINK_ACTION: &str = "make the link";
const FORGET_ACTION: &str = "forget the room";
const EVERY_SERVER: &str = "*";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPlace {
    Normal,
    Favourite,
    LowPriority,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerAccess {
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
    pub allow_ip_addresses: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomVersion {
    pub id: Arc<str>,
    pub stable: bool,
    pub extra_creators: bool,
}

#[derive(Debug)]
pub enum RoomCommand {
    LoadPlaces,
    SavePlaces(Places),
    SetPlace {
        room_id: Arc<str>,
        place: RoomPlace,
    },
    SetMarkedUnread {
        room_id: Arc<str>,
        unread: bool,
    },
    Answer {
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        body: String,
    },
    Forget(Arc<str>),
    Preview(String),
    Peek {
        room_id: Arc<str>,
        from: Option<Arc<str>>,
    },
    LoadVersions,
    Upgrade {
        room_id: Arc<str>,
        version: String,
    },
    LoadAddresses(Arc<str>),
    AddAddress {
        room_id: Arc<str>,
        name: String,
    },
    RemoveAddress {
        room_id: Arc<str>,
        address: Arc<str>,
    },
    SetMainAddress {
        room_id: Arc<str>,
        address: Option<Arc<str>>,
    },
    SetListed {
        room_id: Arc<str>,
        listed: bool,
    },
    LoadServerAccess(Arc<str>),
    SetServerAccess {
        room_id: Arc<str>,
        access: ServerAccess,
    },
    LoadPolicyServer(Arc<str>),
    SetPolicyServer {
        room_id: Arc<str>,
        server: Option<String>,
    },
    FindDate {
        room_id: Arc<str>,
        from_ms: u64,
        until_ms: u64,
    },
    MakeLink {
        room_id: Arc<str>,
        event_id: Option<Arc<str>>,
    },
    Report {
        target: ReportTarget,
        reason: String,
    },
}

#[derive(Debug)]
pub enum RoomEvent {
    Places(Places),
    Preview {
        address: Arc<str>,
        preview: Result<Box<RoomPreview>, Error>,
    },
    Peeked {
        room_id: Arc<str>,
        page: Result<PeekPage, Error>,
    },
    Versions {
        default: Arc<str>,
        available: Vec<RoomVersion>,
    },
    Upgraded {
        room_id: Arc<str>,
        replacement: Arc<str>,
    },
    Addresses {
        room_id: Arc<str>,
        addresses: Addresses,
    },
    ServerAccess {
        room_id: Arc<str>,
        access: ServerAccess,
    },
    PolicyServer {
        room_id: Arc<str>,
        server: Option<Arc<str>>,
    },
    DateFound {
        room_id: Arc<str>,
        found: Result<Option<Arc<str>>, Error>,
    },
    Link(Arc<str>),
    Reported,
    Failed(Error),
}

pub(crate) fn spawn(
    client: Client,
    spaces: Arc<SpaceService>,
    command: RoomCommand,
    events: UnboundedSender<Event>,
) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let event = match run(&client, &spaces, command).await {
            Ok(Some(event)) => event,
            Ok(None) => return,
            Err(error) => RoomEvent::Failed(error),
        };
        let _ = events.send(Event::Room(event));
    });
}

async fn run(
    client: &Client,
    spaces: &SpaceService,
    command: RoomCommand,
) -> Result<Option<RoomEvent>, Error> {
    Ok(match command {
        RoomCommand::LoadPlaces => Some(RoomEvent::Places(places::load(client).await)),
        RoomCommand::SavePlaces(places) => {
            places::save(client, &places).await;
            None
        }
        RoomCommand::SetPlace { room_id, place } => {
            set_place(client, &room_id, place).await?;
            None
        }
        RoomCommand::SetMarkedUnread { room_id, unread } => {
            joined_room(client, &room_id, UNREAD_ACTION)?
                .set_unread_flag(unread)
                .await
                .map_err(|error| Error::matrix(UNREAD_ACTION)(&error))?;
            None
        }
        RoomCommand::Answer {
            room_id,
            thread_id,
            body,
        } => {
            answer::send(client, &room_id, thread_id.as_deref(), body).await?;
            None
        }
        RoomCommand::Forget(room_id) => {
            joined_room(client, &room_id, FORGET_ACTION)?
                .forget()
                .await
                .map_err(|error| Error::matrix(FORGET_ACTION)(&error))?;
            None
        }
        RoomCommand::Preview(address) => Some(RoomEvent::Preview {
            preview: preview::load(client, &address).await.map(Box::new),
            address: address.into(),
        }),
        RoomCommand::Peek { room_id, from } => Some(RoomEvent::Peeked {
            page: peek::load(client, &room_id, from.as_deref()).await,
            room_id,
        }),
        RoomCommand::LoadVersions => Some(versions(client).await?),
        RoomCommand::Upgrade { room_id, version } => {
            let replacement = upgrade::run(client, spaces, &room_id, &version).await?;
            Some(RoomEvent::Upgraded {
                room_id,
                replacement,
            })
        }
        RoomCommand::LoadAddresses(room_id) => Some(send_addresses(client, room_id).await?),
        RoomCommand::AddAddress { room_id, name } => {
            addresses::add(client, &room_id, &name).await?;
            Some(send_addresses(client, room_id).await?)
        }
        RoomCommand::RemoveAddress { room_id, address } => {
            addresses::remove(client, &room_id, &address).await?;
            Some(send_addresses(client, room_id).await?)
        }
        RoomCommand::SetMainAddress { room_id, address } => {
            addresses::set_main(client, &room_id, address.as_deref()).await?;
            Some(send_addresses(client, room_id).await?)
        }
        RoomCommand::SetListed { room_id, listed } => {
            let visibility = if listed {
                Visibility::Public
            } else {
                Visibility::Private
            };
            addresses::set_visibility(client, &room_id, visibility).await?;
            Some(send_addresses(client, room_id).await?)
        }
        RoomCommand::LoadServerAccess(room_id) => Some(RoomEvent::ServerAccess {
            access: server_access(client, &room_id).await?,
            room_id,
        }),
        RoomCommand::SetServerAccess { room_id, access } => {
            let access = set_server_access(client, &room_id, access).await?;
            Some(RoomEvent::ServerAccess { room_id, access })
        }
        RoomCommand::LoadPolicyServer(room_id) => Some(RoomEvent::PolicyServer {
            server: policy_server::load(client, &room_id).await?,
            room_id,
        }),
        RoomCommand::SetPolicyServer { room_id, server } => {
            let server = policy_server::set(client, &room_id, server.as_deref()).await?;
            Some(RoomEvent::PolicyServer { room_id, server })
        }
        RoomCommand::FindDate {
            room_id,
            from_ms,
            until_ms,
        } => Some(RoomEvent::DateFound {
            found: dates::find(client, &room_id, from_ms, until_ms).await,
            room_id,
        }),
        RoomCommand::MakeLink { room_id, event_id } => Some(RoomEvent::Link(
            link(client, &room_id, event_id.as_deref()).await?,
        )),
        RoomCommand::Report { target, reason } => {
            report::send(client, target, reason).await?;
            Some(RoomEvent::Reported)
        }
    })
}

async fn versions(client: &Client) -> Result<RoomEvent, Error> {
    let versions = client
        .homeserver_capabilities()
        .room_versions()
        .await
        .map_err(|error| Error::matrix(VERSIONS_ACTION)(&error))?;
    Ok(RoomEvent::Versions {
        default: versions.default.as_str().into(),
        available: versions
            .available
            .iter()
            .map(|(id, stability)| RoomVersion {
                id: id.as_str().into(),
                stable: *stability == RoomVersionStability::Stable,
                extra_creators: id
                    .rules()
                    .is_some_and(|rules| rules.authorization.explicitly_privilege_room_creators),
            })
            .collect(),
    })
}

async fn link(client: &Client, room_id: &str, event_id: Option<&str>) -> Result<Arc<str>, Error> {
    let room = joined_room(client, room_id, LINK_ACTION)?;
    let link = match event_id {
        Some(event_id) => {
            let event_id =
                EventId::parse(event_id).map_err(|error| Error::matrix(LINK_ACTION)(&error))?;
            room.matrix_to_event_permalink(event_id).await
        }
        None => room.matrix_to_permalink().await,
    };
    link.map(|link| link.to_string().into())
        .map_err(|error| Error::matrix(LINK_ACTION)(&error))
}

async fn send_addresses(client: &Client, room_id: Arc<str>) -> Result<RoomEvent, Error> {
    Ok(RoomEvent::Addresses {
        addresses: addresses::load(client, &room_id).await?,
        room_id,
    })
}

async fn set_place(client: &Client, room_id: &str, place: RoomPlace) -> Result<(), Error> {
    let room = joined_room(client, room_id, TAG_ACTION)?;
    match place {
        RoomPlace::Favourite => room.set_is_favourite(true, None).await,
        RoomPlace::LowPriority => room.set_is_low_priority(true, None).await,
        RoomPlace::Normal if room.is_favourite() => room.set_is_favourite(false, None).await,
        RoomPlace::Normal if room.is_low_priority() => room.set_is_low_priority(false, None).await,
        RoomPlace::Normal => Ok(()),
    }
    .map_err(|error| Error::matrix(TAG_ACTION)(&error))
}

async fn server_access(client: &Client, room_id: &str) -> Result<ServerAccess, Error> {
    let room = joined_room(client, room_id, ACL_ACTION)?;
    let content: Option<RoomServerAclEventContent> =
        room_state::event_content(client, room.room_id(), StateEventType::RoomServerAcl)
            .await
            .map_err(|error| Error::matrix(ACL_ACTION)(&error))?;
    Ok(content.map_or_else(
        || ServerAccess {
            allowed: vec![EVERY_SERVER.to_owned()],
            denied: Vec::new(),
            allow_ip_addresses: true,
        },
        |content| ServerAccess {
            allowed: content.allow,
            denied: content.deny,
            allow_ip_addresses: content.allow_ip_literals,
        },
    ))
}

async fn set_server_access(
    client: &Client,
    room_id: &str,
    access: ServerAccess,
) -> Result<ServerAccess, Error> {
    let room = joined_room(client, room_id, ACL_ACTION)?;
    let access = ServerAccess {
        allowed: clean(access.allowed),
        denied: clean(access.denied),
        ..access
    };
    let content = RoomServerAclEventContent::new(
        access.allow_ip_addresses,
        access.allowed.clone(),
        access.denied.clone(),
    );
    let own = client
        .user_id()
        .expect("session is logged in")
        .server_name();
    if !content.is_allowed(own) {
        return Err(Error::Refused {
            action: ACL_ACTION,
            reason: "That would block your own homeserver.",
        });
    }
    room.send_state_event(content)
        .await
        .map(|_| access)
        .map_err(|error| Error::matrix(ACL_ACTION)(&error))
}

fn clean(servers: Vec<String>) -> Vec<String> {
    servers
        .into_iter()
        .map(|server| server.trim().to_lowercase())
        .filter(|server| !server.is_empty())
        .collect()
}
