use std::{iter, time::Duration};

use livekit::{Room as LiveKitRoom, RoomEvent, e2ee::E2eeOptions, prelude::ParticipantIdentity};
use rustc_hash::{FxHashMap, FxHashSet};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, error::SendError};

use crate::{
    Error, Event,
    calls::{
        join::connect,
        membership::{Announced, Membership},
        servers::CallServers,
        transport::Transport,
    },
};

use super::{Live, Timer};

const ACTION: &str = "hear everyone in the call";
const MOST_SERVERS: usize = 8;
const TRIES: u8 = 4;
const RETRY_DELAY: Duration = Duration::from_secs(10);

pub(super) enum Update {
    Connected(LiveKitRoom),
    Failed(Error),
    Event(Box<RoomEvent>),
}

// Several members can describe the same server, and one of them can be wrong.
struct Link {
    address: String,
    ways: Vec<Transport>,
    tries: u8,
    livekit: Option<LiveKitRoom>,
    speaking: FxHashSet<String>,
}

// Connections to the call servers that other members speak on. Here we only listen.
pub(super) struct Listening {
    servers: CallServers,
    main: Transport,
    main_url: String,
    encryption: Option<E2eeOptions>,
    links: Vec<Link>,
    updates: UnboundedSender<(String, Update)>,
}

fn other_servers(members: &[Announced], main: &Transport) -> Vec<(String, Vec<Transport>)> {
    let mut servers: Vec<(String, Vec<Transport>)> = Vec::new();
    for transport in members
        .iter()
        .filter_map(|member| member.transport.as_ref())
    {
        let Some(address) = transport
            .address()
            .filter(|_| transport.address() != main.address())
        else {
            continue;
        };
        let full = servers.len() >= MOST_SERVERS;
        match servers.iter_mut().find(|(known, _)| known == address) {
            Some((_, ways)) if ways.contains(transport) => {}
            Some((_, ways)) => ways.push(transport.clone()),
            None if !full => {
                servers.push((address.to_owned(), vec![transport.clone()]));
            }
            None => {}
        }
    }
    servers
}

async fn listen(
    servers: CallServers,
    address: String,
    ways: Vec<Transport>,
    main_url: String,
    encryption: Option<E2eeOptions>,
    updates: UnboundedSender<(String, Update)>,
) {
    let mut failed = None;
    let mut connected = None;
    for way in &ways {
        let found = match servers.access(way).await {
            Ok(access) if access.url == main_url => return,
            Ok(access) => connect(&access, encryption.clone()).await,
            Err(error) => Err(error),
        };
        match found {
            Ok(found) => {
                connected = Some(found);
                break;
            }
            Err(error) => failed = failed.or(Some(error)),
        }
    }
    let Some((livekit, mut events)) = connected else {
        if let Some(error) = failed {
            let _ = updates.send((address, Update::Failed(error)));
        }
        return;
    };
    let connected = updates.send((address.clone(), Update::Connected(livekit)));
    if let Err(SendError((_, Update::Connected(livekit)))) = connected {
        let _ = livekit.close().await;
        return;
    }
    while let Some(event) = events.recv().await {
        if updates
            .send((address.clone(), Update::Event(Box::new(event))))
            .is_err()
        {
            return;
        }
    }
}

impl Listening {
    pub fn new(
        servers: CallServers,
        main: Transport,
        main_url: String,
        encryption: Option<E2eeOptions>,
        updates: UnboundedSender<(String, Update)>,
    ) -> Self {
        Self {
            servers,
            main,
            main_url,
            encryption,
            links: Vec::new(),
            updates,
        }
    }

    pub fn rooms(&self) -> impl Iterator<Item = &LiveKitRoom> {
        self.links.iter().filter_map(|link| link.livekit.as_ref())
    }

    pub fn speaking(&self) -> impl Iterator<Item = &String> {
        self.links.iter().flat_map(|link| &link.speaking)
    }

    fn start(&self, address: &str, ways: &[Transport]) {
        kova_platform::task::spawn(listen(
            self.servers.clone(),
            address.to_owned(),
            ways.to_vec(),
            self.main_url.clone(),
            self.encryption.clone(),
            self.updates.clone(),
        ));
    }

    fn link(&mut self, address: &str) -> Option<&mut Link> {
        self.links.iter_mut().find(|link| link.address == address)
    }

    // Returns the connections that nobody speaks on anymore.
    fn follow(&mut self, members: &[Announced]) -> Vec<LiveKitRoom> {
        let wanted = other_servers(members, &self.main);
        let mut left = Vec::new();
        self.links.retain_mut(|link| {
            let keeps = wanted.iter().any(|(address, _)| *address == link.address);
            if !keeps {
                left.extend(link.livekit.take());
            }
            keeps
        });
        for (address, ways) in wanted {
            if let Some(link) = self.link(&address) {
                link.ways = ways;
                continue;
            }
            self.start(&address, &ways);
            self.links.push(Link {
                address,
                ways,
                tries: 1,
                livekit: None,
                speaking: FxHashSet::default(),
            });
        }
        left
    }

    fn try_again(&self, address: &str) {
        let mut links = self.links.iter();
        if let Some(link) = links.find(|link| link.address == address)
            && link.livekit.is_none()
        {
            self.start(address, &link.ways);
        }
    }

    pub async fn close(self, mut updates: UnboundedReceiver<(String, Update)>) {
        updates.close();
        let mut rooms: Vec<LiveKitRoom> = self
            .links
            .into_iter()
            .filter_map(|link| link.livekit)
            .collect();
        while let Some((_, update)) = updates.recv().await {
            if let Update::Connected(livekit) = update {
                rooms.push(livekit);
            }
        }
        futures_util::future::join_all(rooms.iter().map(LiveKitRoom::close)).await;
    }
}

impl Live {
    pub(super) fn rooms(&self) -> impl Iterator<Item = &LiveKitRoom> {
        iter::once(&self.joined.livekit).chain(self.listening.rooms())
    }

    // The same person can have another name on each call server.
    pub(crate) fn known(&self, identity: &ParticipantIdentity) -> String {
        self.other_names
            .get(identity.as_str())
            .unwrap_or(&identity.0)
            .clone()
    }

    pub(super) fn follow_servers(&mut self, members: &[Announced]) {
        self.other_names = other_names(members.iter().map(|member| &member.membership));
        for livekit in self.listening.follow(members) {
            self.forget(&livekit);
            kova_platform::task::spawn(async move { livekit.close().await });
        }
    }

    pub(super) async fn heard(&mut self, address: String, update: Update) {
        let Some(link) = self.listening.link(&address) else {
            if let Update::Connected(livekit) = update {
                let _ = livekit.close().await;
            }
            return;
        };
        match update {
            Update::Connected(livekit) => {
                link.livekit = Some(livekit);
                self.apply_volumes();
                self.emit();
            }
            Update::Failed(error) => {
                let tries = link.tries;
                link.tries = link.tries.saturating_add(1);
                if tries == 1 {
                    let _ = self.events.send(Event::Failed(cant_hear(&error)));
                }
                if tries < TRIES {
                    self.schedule(RETRY_DELAY, Timer::ListenAgain(address));
                }
            }
            Update::Event(event) if matches!(*event, RoomEvent::Disconnected { .. }) => {
                link.tries = 1;
                link.speaking.clear();
                if let Some(livekit) = link.livekit.take() {
                    self.forget(&livekit);
                    self.emit();
                }
                self.schedule(RETRY_DELAY, Timer::ListenAgain(address));
            }
            Update::Event(event) => self.hear(address, *event).await,
        }
    }

    pub(super) fn listen_again(&self, address: &str) {
        self.listening.try_again(address);
    }

    async fn hear(&mut self, address: String, event: RoomEvent) {
        match event {
            RoomEvent::ActiveSpeakersChanged { speakers } => {
                let own = self.joined.livekit.local_participant().identity();
                let speaking = speakers
                    .iter()
                    .filter(|speaker| speaker.identity() != own)
                    .map(|speaker| self.known(&speaker.identity()))
                    .collect();
                if let Some(link) = self.listening.link(&address) {
                    link.speaking = speaking;
                }
                self.emit();
            }
            RoomEvent::ConnectionStateChanged(_)
            | RoomEvent::ParticipantActive(_)
            | RoomEvent::Reconnected
            | RoomEvent::LocalTrackPublished { .. } => {}
            event => {
                self.handle(event).await;
            }
        }
    }

    fn forget(&mut self, livekit: &LiveKitRoom) {
        for participant in livekit.remote_participants().values() {
            for sid in participant.track_publications().keys() {
                self.joined.audio.stop_playing(sid.as_str());
                self.remove_video(sid);
            }
        }
    }
}

pub(super) fn other_names<'a>(
    members: impl Iterator<Item = &'a Membership>,
) -> FxHashMap<String, String> {
    members
        .map(|member| (member.clear_identity(), member.identity()))
        .collect()
}

fn cant_hear(error: &Error) -> Error {
    const UNREACHABLE: &str = "One of the call servers can't be reached.";
    Error::Refused {
        action: ACTION,
        reason: error.reason().unwrap_or(UNREACHABLE),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn transport(url: &str) -> Transport {
        let list = json!([{ "type": "livekit", "url": url }]);
        Transport::published(&list, "@bob:localhost").unwrap()
    }

    fn member(transport: Option<Transport>) -> Announced {
        Announced {
            membership: Membership {
                user_id: "@bob:localhost".into(),
                device_id: "DEV".into(),
                member_id: "member".into(),
                since: 0,
                sticky: false,
            },
            transport,
            expires_ms: None,
        }
    }

    #[test]
    fn every_other_call_server_is_heard_once() {
        let main = transport("wss://main");
        let urls = ["wss://one", "wss://main", "wss://two", "wss://one"];
        let mut members: Vec<Announced> = urls.map(|url| member(Some(transport(url)))).into();
        members.push(member(None));
        let server = |url: &str| (url.to_owned(), vec![transport(url)]);
        assert_eq!(
            other_servers(&members, &main),
            [server("wss://one"), server("wss://two")]
        );
        let many: Vec<Announced> = (0..20)
            .map(|index| member(Some(transport(&format!("wss://{index}")))))
            .collect();
        assert_eq!(other_servers(&many, &main).len(), MOST_SERVERS);
    }

    #[test]
    fn a_wrong_description_of_a_server_does_not_hide_the_right_one() {
        let right = transport("wss://one");
        let wrong = Transport {
            server_name: "wrong.example".into(),
            ..right.clone()
        };
        let members = [wrong.clone(), right.clone()].map(|transport| member(Some(transport)));
        assert_eq!(
            other_servers(&members, &transport("wss://main")),
            [("wss://one".to_owned(), vec![wrong, right])]
        );
    }
}
