use std::{collections::HashMap, error::Error, fmt, sync::Arc};

use js_sys::Uint8Array;
use serde::Deserialize;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};

use crate::{
    e2ee::{E2eeManager, E2eeOptions},
    js,
    object::Object,
    participant::{
        LocalParticipant, LocalTrackPublication, Participant, ParticipantIdentity, Published,
        RemoteParticipant, RemoteTrackPublication,
    },
    track::{RemoteAudioTrack, RemoteTrack, RemoteVideoTrack, TrackKind},
    webrtc::native::frame_cryptor::EncryptionState,
};

#[derive(Debug)]
pub struct RoomError(String);

impl RoomError {
    pub(crate) fn text(error: impl fmt::Display) -> Self {
        Self(error.to_string())
    }
}

impl From<JsValue> for RoomError {
    fn from(error: JsValue) -> Self {
        Self(js::described(error))
    }
}

impl fmt::Display for RoomError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for RoomError {}

#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct RoomOptions {
    pub dynacast: bool,
    pub encryption: Option<E2eeOptions>,
}

#[derive(Clone, Debug, Default)]
pub struct DataPacket {
    pub payload: Vec<u8>,
    pub topic: Option<String>,
    pub reliable: bool,
    pub destination_identities: Vec<ParticipantIdentity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connected,
    Reconnecting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisconnectReason;

#[derive(Debug)]
#[non_exhaustive]
pub enum RoomEvent {
    ParticipantConnected(RemoteParticipant),
    ParticipantActive(RemoteParticipant),
    ParticipantDisconnected(RemoteParticipant),
    LocalTrackPublished {
        publication: LocalTrackPublication,
    },
    LocalTrackRepublished {
        publication: LocalTrackPublication,
    },
    TrackSubscribed {
        track: RemoteTrack,
        publication: RemoteTrackPublication,
        participant: RemoteParticipant,
    },
    TrackUnsubscribed {
        track: RemoteTrack,
        publication: RemoteTrackPublication,
        participant: RemoteParticipant,
    },
    TrackPublished {
        participant: RemoteParticipant,
    },
    TrackUnpublished {
        participant: RemoteParticipant,
    },
    TrackMuted {
        participant: Participant,
    },
    TrackUnmuted {
        participant: Participant,
    },
    ActiveSpeakersChanged {
        speakers: Vec<Participant>,
    },
    DataReceived {
        payload: Arc<Vec<u8>>,
        topic: Option<String>,
        participant: Option<RemoteParticipant>,
    },
    E2eeStateChanged {
        participant: Participant,
        state: EncryptionState,
    },
    ConnectionStateChanged(ConnectionState),
    Disconnected {
        reason: DisconnectReason,
    },
    Reconnected,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Told {
    Joined {
        identity: String,
    },
    Active {
        identity: String,
    },
    Left {
        identity: String,
    },
    LocalPublished {
        publication: Published,
    },
    LocalRepublished {
        publication: Published,
    },
    Subscribed {
        identity: String,
        publication: Published,
        track: u32,
    },
    Unsubscribed {
        identity: String,
        publication: Published,
        track: u32,
    },
    Published {
        identity: String,
    },
    Unpublished {
        identity: String,
    },
    Muted {
        identity: String,
    },
    Unmuted {
        identity: String,
    },
    Speakers {
        identities: Vec<String>,
    },
    Data {
        identity: Option<String>,
        topic: Option<String>,
    },
    Encryption {
        identity: String,
        state: EncryptionState,
    },
    Connected,
    Reconnecting,
    Reconnected,
    Disconnected,
}

#[derive(Clone, Debug)]
pub struct Room {
    room: Object,
    keys: Option<Object>,
}

impl Room {
    pub async fn connect(
        url: &str,
        token: &str,
        options: RoomOptions,
    ) -> Result<(Self, UnboundedReceiver<RoomEvent>), RoomError> {
        let keys = options.encryption.map(|options| options.key_provider.0);
        let (told, mut waiting) = mpsc::unbounded_channel::<(String, Option<Vec<u8>>)>();
        let listener = Closure::<dyn FnMut(String, Option<Uint8Array>)>::new(
            move |event, payload: Option<Uint8Array>| {
                let _ = told.send((event, payload.map(|payload| payload.to_vec())));
            },
        );
        let connected = js::connect_room(
            url.to_owned(),
            token.to_owned(),
            options.dynacast,
            keys.as_ref().map(Object::id),
            listener.into_js_value().unchecked_into(),
        )
        .await?;
        let id = connected.as_f64().unwrap_or_default() as u32;
        let room = Object::new(id);
        let (events, receiver) = mpsc::unbounded_channel();
        let known = room.clone();
        kova_platform::task::spawn(async move {
            while let Some((event, payload)) = waiting.recv().await {
                if let Ok(event) = serde_json::from_str(&event)
                    && !tell(&known, event, payload, &events)
                {
                    return;
                }
            }
        });
        Ok((Self { room, keys }, receiver))
    }

    pub async fn close(&self) -> Result<(), RoomError> {
        js::close_room(self.room.id())
            .await
            .map(drop)
            .map_err(RoomError::from)
    }

    pub fn local_participant(&self) -> LocalParticipant {
        let identity = js::local_identity(self.room.id());
        LocalParticipant(participant(&self.room, identity))
    }

    pub fn remote_participants(&self) -> HashMap<ParticipantIdentity, RemoteParticipant> {
        js::remote_identities(self.room.id())
            .into_iter()
            .map(|identity| {
                let participant = participant(&self.room, identity);
                (participant.identity(), participant)
            })
            .collect()
    }

    pub fn e2ee_manager(&self) -> E2eeManager {
        E2eeManager { room: self.clone() }
    }

    pub(crate) fn keys(&self) -> Option<&Object> {
        self.keys.as_ref()
    }
}

fn participant(room: &Object, identity: String) -> Participant {
    Participant {
        room: room.clone(),
        identity: ParticipantIdentity(identity),
    }
}

fn remote_track(publication: &Published, track: u32) -> RemoteTrack {
    let track = Object::new(track);
    match publication.kind {
        TrackKind::Audio => RemoteTrack::Audio(RemoteAudioTrack {
            sid: publication.sid.clone(),
            track,
        }),
        TrackKind::Video => RemoteTrack::Video(RemoteVideoTrack { track }),
    }
}

fn tell(
    room: &Object,
    told: Told,
    payload: Option<Vec<u8>>,
    events: &UnboundedSender<RoomEvent>,
) -> bool {
    let who = |identity| participant(room, identity);
    let own = |published| who(js::local_identity(room.id())).publication(published);
    let event = match told {
        Told::Joined { identity } => RoomEvent::ParticipantConnected(who(identity)),
        Told::Active { identity } => RoomEvent::ParticipantActive(who(identity)),
        Told::Left { identity } => RoomEvent::ParticipantDisconnected(who(identity)),
        Told::LocalPublished { publication } => RoomEvent::LocalTrackPublished {
            publication: own(publication),
        },
        Told::LocalRepublished { publication } => RoomEvent::LocalTrackRepublished {
            publication: own(publication),
        },
        Told::Subscribed {
            identity,
            publication,
            track,
        } => {
            let participant = who(identity);
            RoomEvent::TrackSubscribed {
                track: remote_track(&publication, track),
                publication: participant.publication(publication),
                participant,
            }
        }
        Told::Unsubscribed {
            identity,
            publication,
            track,
        } => {
            let participant = who(identity);
            RoomEvent::TrackUnsubscribed {
                track: remote_track(&publication, track),
                publication: participant.publication(publication),
                participant,
            }
        }
        Told::Published { identity } => RoomEvent::TrackPublished {
            participant: who(identity),
        },
        Told::Unpublished { identity } => RoomEvent::TrackUnpublished {
            participant: who(identity),
        },
        Told::Muted { identity } => RoomEvent::TrackMuted {
            participant: who(identity),
        },
        Told::Unmuted { identity } => RoomEvent::TrackUnmuted {
            participant: who(identity),
        },
        Told::Speakers { identities } => RoomEvent::ActiveSpeakersChanged {
            speakers: identities.into_iter().map(who).collect(),
        },
        Told::Data { identity, topic } => RoomEvent::DataReceived {
            payload: Arc::new(payload.unwrap_or_default()),
            topic,
            participant: identity.map(who),
        },
        Told::Encryption { identity, state } => RoomEvent::E2eeStateChanged {
            participant: who(identity),
            state,
        },
        Told::Connected => RoomEvent::ConnectionStateChanged(ConnectionState::Connected),
        Told::Reconnecting => RoomEvent::ConnectionStateChanged(ConnectionState::Reconnecting),
        Told::Reconnected => {
            let state = RoomEvent::ConnectionStateChanged(ConnectionState::Connected);
            if events.send(state).is_err() {
                return false;
            }
            RoomEvent::Reconnected
        }
        Told::Disconnected => RoomEvent::Disconnected {
            reason: DisconnectReason,
        },
    };
    events.send(event).is_ok()
}
