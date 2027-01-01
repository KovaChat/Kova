use std::{pin::pin, sync::Arc, time::Duration};

use futures_util::StreamExt;
use matrix_sdk::{
    Client, NotificationSettingsError, RoomState, notification_settings::NotificationSettings,
    ruma::RoomId,
};
use matrix_sdk_ui::{
    eyeball_im::Vector,
    spaces::{SpaceFilter, SpaceService},
};
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;
use tokio::sync::{
    broadcast::error::RecvError,
    mpsc::{UnboundedReceiver, UnboundedSender},
};

use crate::{Error, Event, account_data, clock, working};

use super::{
    ACTION, NotificationCommand, NotificationMode, NotificationRules, apply, default_rules,
    from_sdk, keywords,
    ledger::{Ledger, ModeChange},
    set_mode,
};

pub(super) const EVENT_TYPE: &str = "dev.kova.notifications";
const EXPIRY_RETRY_MS: u64 = 60_000;

type SpaceRooms = FxHashMap<Arc<str>, Vec<Arc<str>>>;

struct Actor {
    client: Client,
    settings: NotificationSettings,
    ledger: Ledger,
    spaces: SpaceRooms,
    events: UnboundedSender<Event>,
}

pub(super) async fn run(
    client: Client,
    spaces: Arc<SpaceService>,
    mut inbox: UnboundedReceiver<NotificationCommand>,
    mut remote: UnboundedReceiver<Value>,
    events: UnboundedSender<Event>,
) {
    let settings = client.notification_settings().await;
    let mut changes = settings.subscribe_to_changes();
    let (mut filters, space_changes) = spaces.subscribe_to_space_filters().await;
    let mut space_changes = pin!(space_changes);
    let mut actor = Actor {
        ledger: account_data::read(&client, EVENT_TYPE)
            .await
            .map(parse)
            .unwrap_or_default(),
        client,
        settings,
        spaces: space_rooms(&filters),
        events,
    };
    let mut marked = FxHashSet::default();
    let mut sent = None;
    let mut retry_at = 0;
    loop {
        keywords::mark(&actor.client, &actor.settings, &mut marked).await;
        let rules = actor.snapshot().await;
        if sent.as_ref() != Some(&rules) {
            sent = Some(rules.clone());
            let event = Event::NotificationRules(Arc::new(rules));
            if actor.events.send(event).is_err() {
                return;
            }
        }
        let expiry = async {
            match actor.ledger.next_expiry() {
                Some(expiry) => {
                    let wait = expiry.max(retry_at).saturating_sub(clock::now_ms());
                    kova_platform::time::sleep(Duration::from_millis(wait)).await
                }
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            command = inbox.recv() => match command {
                Some(command) => actor.command(command).await,
                None => return,
            },
            change = changes.recv() => {
                if matches!(change, Err(RecvError::Closed)) {
                    return;
                }
            }
            Some(content) = remote.recv() => actor.ledger = parse(content),
            Some(diffs) = space_changes.next() => {
                for diff in diffs {
                    diff.apply(&mut filters);
                }
                actor.spaces = space_rooms(&filters);
                actor.cover_new_rooms().await;
            }
            () = expiry => {
                retry_at = clock::now_ms() + EXPIRY_RETRY_MS;
                for target in actor.ledger.expired(clock::now_ms()) {
                    actor.unmute(&target).await;
                }
            }
        }
    }
}

fn space_rooms(filters: &Vector<SpaceFilter>) -> SpaceRooms {
    filters
        .iter()
        .map(|filter| {
            let rooms = filter.descendants.iter().map(|id| Arc::from(id.as_str()));
            (
                Arc::from(filter.space_room.room_id.as_str()),
                rooms.collect(),
            )
        })
        .collect()
}

fn parse(content: Value) -> Ledger {
    serde_json::from_value(content).unwrap_or_default()
}

impl Actor {
    async fn command(&mut self, command: NotificationCommand) {
        let _working = working::start(&command, &self.events);
        let result = match command {
            NotificationCommand::Mute { id, until_ms } => self.mute(id, until_ms).await,
            NotificationCommand::Unmute(id) => {
                self.unmute(&id).await;
                Ok(())
            }
            NotificationCommand::SetSpace { space_id, mode } => {
                self.set_space(space_id, mode).await
            }
            NotificationCommand::SetRooms { room_ids, mode } => {
                self.set_rooms(&room_ids, mode).await
            }
            command => apply(&self.settings, command)
                .await
                .map_err(|error| Error::matrix(ACTION)(&error)),
        };
        if let Err(error) = result {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    async fn mute(&mut self, id: Arc<str>, until_ms: Option<u64>) -> Result<(), Error> {
        let mut rooms = Vec::new();
        for room in self.covered(&id) {
            let mode = self.mode(&room).await;
            rooms.push((room, mode));
        }
        let changes = self.ledger.mute(&id, until_ms, rooms);
        self.save().await?;
        self.set_modes(changes).await
    }

    async fn unmute(&mut self, id: &str) {
        let mut modes = FxHashMap::default();
        for room in self.ledger.rooms(id) {
            let mode = self.mode(&room).await;
            modes.insert(room, mode);
        }
        let previous = self.ledger.clone();
        let changes = self
            .ledger
            .unmute(id, |room| modes.get(room).copied().flatten());
        let mut result = self.set_modes(changes).await;
        if result.is_ok() {
            result = self.save().await;
        } else {
            self.ledger = previous;
        }
        if let Err(error) = result {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    async fn set_space(
        &mut self,
        space_id: Arc<str>,
        mode: Option<NotificationMode>,
    ) -> Result<(), Error> {
        match mode {
            Some(mode) => self.ledger.spaces.insert(space_id.to_string(), mode),
            None => self.ledger.spaces.remove(&*space_id),
        };
        self.ledger.forget_rooms(std::slice::from_ref(&space_id));
        let rooms = self.covered(&space_id);
        self.set_rooms(&rooms, mode).await
    }

    async fn set_rooms(
        &mut self,
        rooms: &[Arc<str>],
        mode: Option<NotificationMode>,
    ) -> Result<(), Error> {
        self.ledger.forget_rooms(rooms);
        self.save().await?;
        let changes = rooms
            .iter()
            .map(|room| (room.clone(), mode.or_else(|| self.space_mode(room))))
            .collect();
        self.set_modes(changes).await
    }

    async fn cover_new_rooms(&mut self) {
        let ledger = &self.ledger;
        let targets: Vec<Arc<str>> = self
            .spaces
            .keys()
            .filter(|id| ledger.spaces.contains_key(&***id) || ledger.mutes.contains_key(&***id))
            .cloned()
            .collect();
        let mut result = Ok(());
        for space in targets {
            let mut uncovered = Vec::new();
            for room in self.covered(&space) {
                if self.mode(&room).await.is_none() {
                    uncovered.push((room.clone(), self.space_mode(&room)));
                }
            }
            if uncovered.is_empty() {
                continue;
            }
            let muted = self.ledger.mutes.get(&*space).map(|mute| mute.until_ms);
            let changes = match muted {
                Some(until_ms) => self.ledger.mute(&space, until_ms, uncovered),
                None => uncovered,
            };
            if muted.is_some() && !changes.is_empty() {
                result = result.and(self.save().await);
            }
            result = result.and(self.set_modes(changes).await);
        }
        if let Err(error) = result {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    fn covered(&self, id: &Arc<str>) -> Vec<Arc<str>> {
        let Some(rooms) = self.spaces.get(id) else {
            return vec![id.clone()];
        };
        rooms
            .iter()
            .filter(|room| {
                <&RoomId>::try_from(&***room)
                    .ok()
                    .and_then(|room| self.client.get_room(room))
                    .is_some_and(|room| room.state() == RoomState::Joined && !room.is_space())
            })
            .cloned()
            .collect()
    }

    fn space_mode(&self, room: &Arc<str>) -> Option<NotificationMode> {
        self.ledger
            .spaces
            .iter()
            .find(|(space, _)| {
                self.spaces
                    .get(&***space)
                    .is_some_and(|rooms| rooms.contains(room))
            })
            .map(|(_, mode)| *mode)
    }

    async fn mode(&self, room: &str) -> Option<NotificationMode> {
        let room = <&RoomId>::try_from(room).ok()?;
        self.settings
            .get_user_defined_room_notification_mode(room)
            .await
            .map(from_sdk)
    }

    async fn set_modes(&self, changes: Vec<ModeChange>) -> Result<(), Error> {
        for (room, mode) in changes {
            if self.mode(&room).await != mode {
                set_mode(&self.settings, &room, mode)
                    .await
                    .map_err(|error: NotificationSettingsError| Error::matrix(ACTION)(&error))?;
            }
        }
        Ok(())
    }

    async fn save(&self) -> Result<(), Error> {
        let content =
            serde_json::to_value(&self.ledger).map_err(|error| Error::matrix(ACTION)(&error))?;
        account_data::write(&self.client, EVENT_TYPE, &content, ACTION).await
    }

    async fn snapshot(&self) -> NotificationRules {
        let mut rules = default_rules(&self.settings).await;
        rules.muted_until = self
            .ledger
            .mutes
            .iter()
            .map(|(id, mute)| (Arc::from(id.as_str()), mute.until_ms))
            .collect();
        rules.spaces = self
            .ledger
            .spaces
            .iter()
            .map(|(id, mode)| (Arc::from(id.as_str()), *mode))
            .collect();
        rules
    }
}
