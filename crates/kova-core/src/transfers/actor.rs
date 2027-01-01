use std::{path::PathBuf, sync::Arc, time::Duration};

use kova_platform::task::AbortHandle;
use matrix_sdk::{
    Client,
    ruma::{OwnedDeviceId, OwnedUserId, UserId},
};
use rustc_hash::FxHashMap;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use super::{
    ACTION, Transfer, TransferCommand, TransferStage, hides_address,
    history::History,
    run::{NO_RELAY, Place, Run, part_path},
    signal::{EVENT_TYPE, Signal, Step, safe_name},
};
use crate::{
    Error, Event, PersonalDataChoice,
    calls::{Note, Relays, ice_servers, offers_relay, random_id},
    clock::now_ms,
    device_messages::{self, Sender},
    personal_data::Outgoing,
};

const LIFETIME: Duration = Duration::from_secs(120);
const CLOCK_DIFFERENCE: Duration = Duration::from_secs(600);
const MOST_OFFERS: usize = 5;
const NO_DEVICE: &str =
    "There is no verified device to send it to. Verify one first, or send the file in a chat.";
const NO_FILE: &str = "Pick a file, not a folder.";

pub(super) enum Message {
    Command(TransferCommand),
    Signal(Sender, Signal),
    Stage(String, TransferStage),
    Expired(String),
}

struct Entry {
    transfer: Transfer,
    place: Place,
    devices: Vec<OwnedDeviceId>,
    relay: Note,
    peer: Option<Sender>,
    steps: Option<UnboundedSender<Step>>,
    running: Option<AbortHandle>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        if let Some(running) = &self.running {
            running.abort();
        }
    }
}

pub(super) struct Actor {
    client: Client,
    events: UnboundedSender<Event>,
    inbox: UnboundedSender<Message>,
    entries: FxHashMap<String, Entry>,
    history: History,
}

impl Actor {
    pub fn new(
        client: Client,
        events: UnboundedSender<Event>,
        inbox: UnboundedSender<Message>,
    ) -> Self {
        Self {
            client,
            events,
            inbox,
            entries: FxHashMap::default(),
            history: History::default(),
        }
    }

    pub async fn run(mut self, mut receiver: UnboundedReceiver<Message>) {
        self.history = History::load(&self.client).await;
        let _ = self.events.send(Event::Transfers(self.history.transfers()));
        while let Some(message) = receiver.recv().await {
            match message {
                Message::Command(TransferCommand::Send {
                    user_id,
                    path,
                    personal_data,
                }) => {
                    self.offer(&user_id, path, personal_data).await;
                }
                Message::Command(TransferCommand::Accept { id, path }) => self.accept(&id, path),
                Message::Command(TransferCommand::End(id)) => {
                    self.tell_end(&id).await;
                    self.end(&id, TransferStage::Cancelled).await;
                }
                Message::Command(TransferCommand::Forget(id)) => {
                    if self.history.forget(&id) {
                        self.remember().await;
                    }
                }
                Message::Command(TransferCommand::CheckRelay) => {
                    let (client, events) = (self.client.clone(), self.events.clone());
                    kova_platform::task::spawn(async move {
                        if let Some(offered) = offers_relay(&client).await {
                            let _ = events.send(Event::Relay(offered));
                        }
                    });
                }
                Message::Signal(sender, signal) => self.signal(sender, signal).await,
                Message::Stage(id, stage @ TransferStage::Running { .. }) => self.show(&id, stage),
                Message::Stage(id, stage) => self.end(&id, stage).await,
                Message::Expired(id) => {
                    if self
                        .entries
                        .get(&id)
                        .is_some_and(|entry| entry.peer.is_none())
                    {
                        self.tell_end(&id).await;
                        self.end(&id, TransferStage::Expired).await;
                    }
                }
            }
        }
    }

    async fn offer(&mut self, user_id: &str, path: PathBuf, choice: Option<PersonalDataChoice>) {
        let name = path
            .file_name()
            .map(|name| safe_name(&name.to_string_lossy()))
            .unwrap_or_default();
        let mut transfer = Transfer {
            id: random_id().into(),
            user_id: user_id.into(),
            name: name.into(),
            size: 0,
            incoming: false,
            at_ms: now_ms(),
            stage: TransferStage::Offered,
        };
        match self.send_offer(&mut transfer, path, choice).await {
            Ok((outgoing, devices)) => {
                self.add(transfer, Place::From(outgoing), devices, Note::default());
            }
            Err(error) => {
                transfer.stage = TransferStage::Failed(error.sentence().into());
                if self.history.add(&transfer) {
                    self.remember().await;
                }
                let _ = self.events.send(Event::Transfer(transfer));
            }
        }
    }

    async fn send_offer(
        &self,
        transfer: &mut Transfer,
        path: PathBuf,
        choice: Option<PersonalDataChoice>,
    ) -> Result<(Outgoing, Vec<OwnedDeviceId>), Error> {
        let refused = |reason| Error::Refused {
            action: ACTION,
            reason,
        };
        let user_id =
            UserId::parse(&*transfer.user_id).map_err(|error| Error::matrix(ACTION)(&error))?;
        let file = kova_platform::async_fs::metadata(&path)
            .await
            .map_err(Error::Storage)?;
        if !file.is_file() {
            return Err(refused(NO_FILE));
        }
        let outgoing = Outgoing::new(path, ACTION, choice).await?;
        transfer.size = outgoing.size();
        let relays = Relays::new(ice_servers(&self.client).await, true, hides_address());
        if !relays.can_hide() {
            return Err(refused(NO_RELAY));
        }
        let signal = Signal {
            id: transfer.id.to_string(),
            step: Step::Offer {
                name: transfer.name.to_string(),
                size: transfer.size,
                sent_ms: now_ms(),
                relay: relays.note(&Note::default()),
            },
        };
        let devices = device_messages::signed_devices(&self.client, &user_id, ACTION).await?;
        let (client, to) = (&self.client, devices.clone());
        let reached =
            device_messages::send(client, EVENT_TYPE, &user_id, to, &signal, ACTION).await?;
        if reached == 0 {
            return Err(refused(NO_DEVICE));
        }
        Ok((outgoing, devices))
    }

    fn add(&mut self, transfer: Transfer, place: Place, devices: Vec<OwnedDeviceId>, relay: Note) {
        let _ = self.events.send(Event::Transfer(transfer.clone()));
        let id = transfer.id.to_string();
        let (inbox, expired) = (self.inbox.clone(), id.clone());
        kova_platform::task::spawn(async move {
            kova_platform::time::sleep(LIFETIME).await;
            let _ = inbox.send(Message::Expired(expired));
        });
        self.entries.insert(
            id,
            Entry {
                transfer,
                place,
                devices,
                relay,
                peer: None,
                steps: None,
                running: None,
            },
        );
    }

    fn accept(&mut self, id: &str, path: PathBuf) {
        let Some(entry) = self
            .entries
            .get_mut(id)
            .filter(|entry| entry.transfer.incoming && entry.peer.is_none())
        else {
            return;
        };
        entry.place = Place::To(path);
        let peer = Sender {
            user_id: OwnedUserId::try_from(&*entry.transfer.user_id)
                .expect("the offer came from this user"),
            device_id: entry.devices[0].clone(),
        };
        self.start(id, peer);
    }

    fn start(&mut self, id: &str, peer: Sender) {
        let Some(entry) = self.entries.get_mut(id) else {
            return;
        };
        let (steps, receiver) = mpsc::unbounded_channel();
        let run = Run {
            client: self.client.clone(),
            id: id.to_owned(),
            peer: peer.clone(),
            place: entry.place.clone(),
            size: entry.transfer.size,
            relay: entry.relay.clone(),
            steps: receiver,
            inbox: self.inbox.clone(),
        };
        entry.peer = Some(peer);
        entry.steps = Some(steps);
        entry.running = Some(kova_platform::task::spawn(run.start()).abort_handle());
        self.show(id, TransferStage::Connecting);
    }

    async fn signal(&mut self, sender: Sender, Signal { id, step }: Signal) {
        if let Step::Offer {
            name,
            size,
            sent_ms,
            relay,
        } = step
        {
            self.offered(sender, id, (&name, size, sent_ms), relay)
                .await;
            return;
        }
        let Some(entry) = self.entries.get(&id) else {
            return;
        };
        let known =
            *entry.transfer.user_id == *sender.user_id && entry.devices.contains(&sender.device_id);
        let is_peer = entry.peer.as_ref() == Some(&sender);
        match step {
            Step::Accept { relay } if known && !entry.transfer.incoming && entry.peer.is_none() => {
                self.tell_others(&id, &sender).await;
                if let Some(entry) = self.entries.get_mut(&id) {
                    entry.relay = relay;
                }
                self.start(&id, sender);
            }
            Step::End if is_peer || known && entry.peer.is_none() => {
                let stage = if entry.transfer.incoming || is_peer {
                    TransferStage::Cancelled
                } else {
                    self.tell_others(&id, &sender).await;
                    TransferStage::Declined
                };
                self.end(&id, stage).await;
            }
            Step::Call(_) | Step::Answer(_) if is_peer => {
                if let Some(steps) = &entry.steps {
                    let _ = steps.send(step);
                }
            }
            _ => {}
        }
    }

    async fn offered(
        &mut self,
        sender: Sender,
        id: String,
        (name, size, sent_ms): (&str, u64, u64),
        relay: Note,
    ) {
        let waiting = self
            .entries
            .values()
            .filter(|entry| entry.transfer.incoming && *entry.transfer.user_id == *sender.user_id)
            .count();
        let oldest = u64::try_from((LIFETIME + CLOCK_DIFFERENCE).as_millis()).unwrap_or(u64::MAX);
        if self.entries.contains_key(&id)
            || waiting >= MOST_OFFERS
            || now_ms().saturating_sub(sent_ms) > oldest
            || !self.may_offer(&sender.user_id).await
        {
            return;
        }
        let transfer = Transfer {
            id: id.into(),
            user_id: sender.user_id.as_str().into(),
            name: safe_name(name).into(),
            size,
            incoming: true,
            at_ms: now_ms(),
            stage: TransferStage::Offered,
        };
        self.add(
            transfer,
            Place::To(PathBuf::new()),
            vec![sender.device_id],
            relay,
        );
    }

    async fn may_offer(&self, user_id: &UserId) -> bool {
        if self.client.user_id() == Some(user_id) {
            return true;
        }
        !self.client.is_user_ignored(user_id).await && self.client.get_dm_room(user_id).is_some()
    }

    fn show(&mut self, id: &str, stage: TransferStage) {
        if let Some(entry) = self.entries.get_mut(id) {
            entry.transfer.stage = stage;
            let _ = self.events.send(Event::Transfer(entry.transfer.clone()));
        }
    }

    async fn end(&mut self, id: &str, stage: TransferStage) {
        let finished = matches!(stage, TransferStage::Finished { .. });
        self.show(id, stage);
        let Some(entry) = self.entries.remove(id) else {
            return;
        };
        let (incoming, started) = (entry.transfer.incoming, entry.peer.is_some());
        if let Place::To(path) = &entry.place
            && started
            && !finished
        {
            let _ = kova_platform::async_fs::remove_file(part_path(path)).await;
        }
        let worth_remembering = match entry.transfer.stage {
            TransferStage::Cancelled => started,
            TransferStage::Expired => !incoming,
            _ => true,
        };
        if worth_remembering && self.history.add(&entry.transfer) {
            self.remember().await;
        }
    }

    async fn remember(&self) {
        if let Err(error) = self.history.save(&self.client).await {
            let _ = self.events.send(Event::Failed(error));
        }
    }

    async fn tell_end(&self, id: &str) {
        if let Some(entry) = self.entries.get(id) {
            let devices = match &entry.peer {
                Some(peer) => vec![peer.device_id.clone()],
                None => entry.devices.clone(),
            };
            self.send_end(id, &entry.transfer.user_id, devices).await;
        }
    }

    async fn tell_others(&self, id: &str, peer: &Sender) {
        if let Some(entry) = self.entries.get(id) {
            let mut devices = entry.devices.clone();
            devices.retain(|device_id| *device_id != peer.device_id);
            self.send_end(id, &entry.transfer.user_id, devices).await;
        }
    }

    async fn send_end(&self, id: &str, user_id: &Arc<str>, devices: Vec<OwnedDeviceId>) {
        let signal = Signal {
            id: id.to_owned(),
            step: Step::End,
        };
        if let Ok(user_id) = UserId::parse(&**user_id) {
            let _ =
                device_messages::send(&self.client, EVENT_TYPE, &user_id, devices, &signal, ACTION)
                    .await;
        }
    }
}
