use std::sync::Arc;

use matrix_sdk::{
    Client,
    config::RequestConfig,
    ruma::{
        OwnedMxcUri, RoomId, RoomOrAliasId, ServerName, UInt, UserId,
        api::client::directory::get_public_rooms_filtered,
        directory::{Filter, PublicRoomsChunk, RoomNetwork, RoomTypeFilter},
        room::RoomType,
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::one_line::name_or;
use crate::{
    Error, Event, MediaRef, Network, Person, avatar, ignored, media_previews, networks, one_line,
    spaces, working,
};

const PEOPLE_LIMIT: u64 = 30;
const PEOPLE_ACTION: &str = "search for people";
const DISPLAY_NAME: &str = "displayname";
const AVATAR_URL: &str = "avatar_url";
const PAGE_SIZE: u32 = 30;
const DIRECTORY_RETRIES: usize = 1;
const DIRECTORY_ACTION: &str = "load the room directory";
const NAME_ACTION: &str = "load the space name";

#[derive(Clone, Debug)]
pub struct PublicRoom {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub alias: Option<Arc<str>>,
    pub topic: Arc<str>,
    pub members: u64,
    pub avatar: Option<MediaRef>,
    pub is_space: bool,
}

#[derive(Clone, Debug, Default)]
pub struct DirectoryQuery {
    pub server: Option<Arc<str>>,
    pub search: Arc<str>,
    pub spaces_only: bool,
    pub since: Option<Arc<str>>,
    pub network: Option<Arc<str>>,
}

#[derive(Clone, Debug)]
pub struct DirectoryPage {
    pub rooms: Vec<PublicRoom>,
    pub next: Option<Arc<str>>,
}

#[derive(Debug)]
pub enum ExploreCommand {
    Search {
        id: u64,
        query: DirectoryQuery,
    },
    People {
        id: u64,
        term: String,
    },
    LoadIgnored,
    LoadNetworks,
    FindOnNetwork {
        id: u64,
        protocol: Arc<str>,
        rooms: bool,
        fields: Vec<(Arc<str>, String)>,
    },
    Preview(Arc<str>),
    SpaceName {
        id: Arc<str>,
        via: Vec<Arc<str>>,
    },
}

#[derive(Debug)]
pub enum ExploreEvent {
    Page {
        id: u64,
        page: Result<DirectoryPage, Error>,
    },
    Ignored(Vec<Person>),
    Networks(Result<Vec<Network>, Error>),
    FoundOnNetwork {
        id: u64,
        found: Result<Vec<Arc<str>>, Error>,
    },
    People {
        id: u64,
        people: Result<Vec<Person>, Error>,
    },
    Preview {
        space_id: Arc<str>,
        rooms: Result<Vec<PublicRoom>, Error>,
    },
    SpaceName {
        space_id: Arc<str>,
        name: Option<Arc<str>>,
    },
}

pub(crate) fn spawn(
    client: Client,
    spaces: Arc<SpaceService>,
    command: ExploreCommand,
    events: UnboundedSender<Event>,
) {
    let working = working::start(&command, &events);
    kova_platform::task::spawn(async move {
        let _working = working;
        let event = match command {
            ExploreCommand::Search { id, query } => ExploreEvent::Page {
                id,
                page: search(&client, &query).await,
            },
            ExploreCommand::People { id, term } => ExploreEvent::People {
                id,
                people: people(&client, term.trim()).await,
            },
            ExploreCommand::LoadIgnored => {
                ExploreEvent::Ignored(ignored::load_people(&client).await)
            }
            ExploreCommand::LoadNetworks => ExploreEvent::Networks(networks::load(&client).await),
            ExploreCommand::FindOnNetwork {
                id,
                protocol,
                rooms,
                fields,
            } => ExploreEvent::FoundOnNetwork {
                id,
                found: if rooms {
                    networks::find_rooms(&client, &protocol, &fields).await
                } else {
                    networks::find_people(&client, &protocol, &fields).await
                },
            },
            ExploreCommand::Preview(space_id) => {
                let rooms = match RoomId::parse(&*space_id) {
                    Ok(parsed) => spaces::preview(&spaces, parsed).await,
                    Err(error) => Err(Error::matrix("preview the space")(&error)),
                };
                ExploreEvent::Preview { space_id, rooms }
            }
            ExploreCommand::SpaceName { id, via } => ExploreEvent::SpaceName {
                name: space_name(&client, &id, &via).await.ok(),
                space_id: id,
            },
        };
        let _ = events.send(Event::Explore(event));
    });
}

async fn people(client: &Client, term: &str) -> Result<Vec<Person>, Error> {
    let mut found: Vec<Person> = client
        .search_users(term, PEOPLE_LIMIT)
        .await
        .map_err(|error| Error::matrix(PEOPLE_ACTION)(&error))?
        .results
        .into_iter()
        .map(|user| Person {
            name: name_or(
                user.display_name.as_deref().unwrap_or_default(),
                user.user_id.as_str(),
            ),
            avatar: avatar::media_ref(user.avatar_url.as_deref()),
            user_id: user.user_id.as_str().into(),
        })
        .collect();
    if let Ok(exact) = UserId::parse(term)
        && !found
            .iter()
            .any(|person| *person.user_id == *exact.as_str())
        && let Ok(profile) = client.account().fetch_user_profile_of(&exact).await
    {
        let text = |key| profile.get(key).and_then(Value::as_str);
        found.insert(
            0,
            Person {
                name: name_or(text(DISPLAY_NAME).unwrap_or_default(), exact.as_str()),
                avatar: text(AVATAR_URL)
                    .and_then(|uri| avatar::media_ref(Some(&OwnedMxcUri::from(uri)))),
                user_id: exact.as_str().into(),
            },
        );
    }
    Ok(found)
}

async fn search(client: &Client, query: &DirectoryQuery) -> Result<DirectoryPage, Error> {
    let failed = Error::matrix(DIRECTORY_ACTION);
    let server = match query.server.as_deref().map(str::trim) {
        Some(name) if !name.is_empty() => {
            Some(ServerName::parse(name).map_err(|_| Error::Refused {
                action: DIRECTORY_ACTION,
                reason: "That is not a homeserver name. Try one like matrix.org.",
            })?)
        }
        _ => None,
    };
    let mut filter = Filter::new();
    let search = query.search.trim();
    filter.generic_search_term = (!search.is_empty()).then(|| search.to_string());
    if query.spaces_only {
        filter.room_types = vec![RoomTypeFilter::Space];
    }
    let mut request = get_public_rooms_filtered::v3::Request::new();
    request.server = server;
    request.limit = Some(UInt::from(PAGE_SIZE));
    request.since = query.since.as_deref().map(str::to_string);
    request.filter = filter;
    if let Some(network) = &query.network {
        request.room_network = RoomNetwork::ThirdParty(network.to_string());
    }
    let response = client
        .send(request)
        .with_request_config(RequestConfig::default().retry_limit(DIRECTORY_RETRIES))
        .await
        .map_err(|error| failed(&error))?;
    Ok(DirectoryPage {
        rooms: response.chunk.into_iter().map(public_room).collect(),
        next: response.next_batch.map(Arc::from),
    })
}

fn public_room(chunk: PublicRoomsChunk) -> PublicRoom {
    let alias = chunk.canonical_alias.map(|alias| Arc::from(alias.as_str()));
    let name = chunk
        .name
        .map(|name| one_line(&name))
        .filter(|name| !name.is_empty())
        .map(Arc::from)
        .or_else(|| alias.clone())
        .unwrap_or_else(|| Arc::from(chunk.room_id.as_str()));
    PublicRoom {
        id: chunk.room_id.as_str().into(),
        name,
        alias,
        topic: one_line(&chunk.topic.unwrap_or_default()).into(),
        members: chunk.num_joined_members.into(),
        avatar: avatar::media_ref(chunk.avatar_url.as_deref())
            .filter(|_| media_previews::shows_picture_of(Some(chunk.join_rule.as_str()))),
        is_space: chunk.room_type == Some(RoomType::Space),
    }
}

async fn space_name(client: &Client, space_id: &str, via: &[Arc<str>]) -> Result<Arc<str>, Error> {
    let parsed =
        RoomOrAliasId::parse(space_id).map_err(|error| Error::matrix(NAME_ACTION)(&error))?;
    let via = via
        .iter()
        .filter_map(|server| ServerName::parse(&**server).ok())
        .collect();
    let preview = client
        .get_room_preview(&parsed, via)
        .await
        .map_err(|error| Error::matrix(NAME_ACTION)(&error))?;
    preview
        .name
        .filter(|name| !name.trim().is_empty())
        .or_else(|| preview.canonical_alias.map(|alias| alias.to_string()))
        .map(Arc::from)
        .ok_or_else(|| Error::text(NAME_ACTION, format!("{space_id} has no name")))
}
