mod address;
mod notify;
mod peer;
mod relay;
mod run;
mod signal;
mod video;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use matrix_sdk::{
    Client, Room,
    deserialized_responses::EncryptionInfo,
    event_handler::EventHandlerDropGuard,
    ruma::{OwnedRoomId, UserId, events::AnySyncMessageLikeEvent, serde::Raw},
};
use tokio::sync::{
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    oneshot::{self, error::TryRecvError},
};

use super::{
    Arrival, Call, CallCommand,
    audio::Ringtone,
    members::{live_member, memberships},
};
use crate::{Error, Event, MediaRef, clock::now_ms, profile::OwnStatus};
pub(crate) use address::is_public;
use notify::{Declined, Notification, Rang};
pub(crate) use peer::set_hides_address;
pub(crate) use relay::{Note, Relays, ice_servers, offers_relay};
pub(crate) use run::random_id;
use run::{Opening, Start, run};
use signal::{Body, EVENT_PREFIX, Party, Signal};

const DECLINE: &str = "decline the call";
const YIELDING_PREFIX: &str = "kova";
const ONE_TO_ONE_MEMBERS: u64 = 2;
pub(super) const NOT_MUTED: Sound = (false, false);

// Muted and deafened.
pub(super) type Sound = (bool, bool);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncomingCall {
    pub room_id: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub avatar: Option<MediaRef>,
    pub video: bool,
    pub silent: bool,
}

enum Caller {
    Legacy(Box<Signal>),
    Rtc(String),
}

struct Ringing {
    room: Room,
    caller: Caller,
    sent_ms: u64,
    ringtone: Option<Ringtone>,
}

impl Ringing {
    fn id(&self) -> &str {
        match &self.caller {
            Caller::Legacy(invite) => &invite.call_id,
            Caller::Rtc(event_id) => event_id,
        }
    }
}

struct Active {
    room_id: String,
    call_id: String,
    calling: bool,
    signals: UnboundedSender<Signal>,
}

#[derive(Default)]
struct State {
    ringing: Option<Ringing>,
    settled: Option<(OwnedRoomId, u64)>,
    active: Option<Active>,
    takeover: Option<(OwnedRoomId, Box<Signal>)>,
    rang: Option<Rang>,
    answered: Option<(OwnedRoomId, String)>,
}

#[derive(Clone)]
pub(crate) struct Legacy {
    state: Arc<Mutex<State>>,
    own_status: OwnStatus,
    events: UnboundedSender<Event>,
}

fn is_direct(room: &Room) -> bool {
    room.direct_targets_length() > 0
}

pub(crate) fn is_direct_call(room: &Room) -> bool {
    is_direct(room)
        && room.joined_members_count() <= ONE_TO_ONE_MEMBERS
        && room.active_members_count() == ONE_TO_ONE_MEMBERS
}

impl Legacy {
    pub fn start(
        client: &Client,
        own_status: OwnStatus,
        events: UnboundedSender<Event>,
    ) -> (Self, EventHandlerDropGuard) {
        let legacy = Self {
            state: Arc::default(),
            own_status,
            events,
        };
        let handler = legacy.clone();
        let handle = client.add_event_handler(
            move |event: Raw<AnySyncMessageLikeEvent>,
                  room: Room,
                  encryption: Option<EncryptionInfo>| {
                let legacy = handler.clone();
                async move { legacy.event(event, room, encryption.is_some()).await }
            },
        );
        (legacy, client.event_handler_drop_guard(handle))
    }

    pub async fn event(&self, event: Raw<AnySyncMessageLikeEvent>, room: Room, encrypted: bool) {
        let json = event.json().get();
        let Ok(Some(event_type)) = event.get_field::<&str>("type") else {
            return;
        };
        if let Some(notification) = Notification::parse(event_type, json) {
            self.notified(room, notification).await;
        } else if let Some(declined) = Declined::parse(event_type, json) {
            self.declined(&room, &declined);
        } else if event_type.starts_with(EVENT_PREFIX)
            && let Some(signal) = Signal::parse(json, encrypted)
        {
            self.receive(room, signal).await;
        }
    }

    async fn receive(&self, room: Room, signal: Signal) {
        let client = room.client();
        let own = client.user_id().is_some_and(|id| id == &*signal.sender);
        if matches!(signal.body, Body::Invite { .. }) {
            if !own {
                self.ring(room, signal).await;
            }
            return;
        }
        let mut state = self.lock();
        let ringing = state
            .ringing
            .as_ref()
            .is_some_and(|ringing| ringing.id() == signal.call_id);
        if ringing && ends_ringing(&signal.body, own) {
            state.ringing = None;
            let _ = self.events.send(Event::IncomingCall(None));
        } else if !own
            && let Some(active) = &state.active
            && active.call_id == signal.call_id
        {
            let _ = active.signals.send(signal);
        }
    }

    async fn ring(&self, room: Room, invite: Signal) {
        let client = room.client();
        let own_id = client.user_id().map(UserId::as_str);
        let Body::Invite {
            invitee,
            lifetime_ms,
            ..
        } = &invite.body
        else {
            return;
        };
        let for_someone_else = invitee.is_some() && invitee.as_deref() != own_id;
        if for_someone_else || !invite.is_live(now_ms()) || !is_direct_call(&room) {
            return;
        }
        let Ok(user_id) = UserId::parse(&invite.sender) else {
            return;
        };
        if let Some(event_id) = &invite.instead_of
            && let Some(waits) = self.takes_over(&room, event_id, &invite)
        {
            if !waits {
                self.reject(&room, &invite).await;
            }
            return;
        }
        let keeps_own = {
            let state = self.lock();
            state
                .active
                .as_ref()
                .filter(|active| active.calling && active.room_id == room.room_id().as_str())
                .map(|active| active.call_id < invite.call_id)
        };
        if keeps_own == Some(true) {
            return;
        }
        let left = (invite.sent_ms.saturating_add(*lifetime_ms)).saturating_sub(now_ms());
        if keeps_own == Some(false) {
            let mut state = self.lock();
            if let Some(active) = &state.active {
                let _ = active.signals.send(Signal {
                    call_id: active.call_id.clone(),
                    body: Body::Hangup(None),
                    ..invite.clone()
                });
            }
            state.takeover = Some((room.room_id().to_owned(), Box::new(invite)));
            return;
        }
        let video = invite.has_video();
        let sent_ms = invite.sent_ms;
        let caller = Caller::Legacy(Box::new(invite));
        self.start_ringing(
            Ringing {
                room,
                caller,
                sent_ms,
                ringtone: None,
            },
            &user_id,
            video,
            left,
        )
        .await;
    }

    async fn notified(&self, room: Room, notification: Notification) {
        let client = room.client();
        let Some(own_id) = client.user_id() else {
            return;
        };
        let left = notification.left_ms(now_ms());
        let in_call = memberships(&room)
            .await
            .iter()
            .any(|member| member.user_id == own_id.as_str());
        if left == 0 || in_call || !is_direct(&room) || !notification.rings(own_id.as_str()) {
            return;
        }
        let Ok(user_id) = UserId::parse(&notification.sender) else {
            return;
        };
        let video = notification.has_video();
        let id = notification.event_id;
        let ringing = Ringing {
            room: room.clone(),
            caller: Caller::Rtc(id.clone()),
            sent_ms: notification.origin_server_ts,
            ringtone: None,
        };
        self.start_ringing(ringing, &user_id, video, left).await;
        let over = self.clone().stop_when_over(room, id);
        kova_platform::task::spawn(kova_platform::time::timeout(
            Duration::from_millis(left),
            over,
        ));
    }

    async fn start_ringing(
        &self,
        mut ringing: Ringing,
        caller: &UserId,
        video: bool,
        left_ms: u64,
    ) {
        let member = live_member(&ringing.room, caller).await;
        let silent = self.is_silent(&ringing.room).await;
        let incoming = IncomingCall {
            room_id: ringing.room.room_id().as_str().into(),
            user_id: member.user_id,
            name: member.name,
            avatar: member.avatar,
            video,
            silent,
        };
        let id = ringing.id().to_owned();
        {
            let mut state = self.lock();
            if let (Some(known), Caller::Legacy(again)) = (&mut state.ringing, &ringing.caller)
                && let Caller::Legacy(invite) = &mut known.caller
                && invite.call_id == again.call_id
                && invite.sender == again.sender
            {
                invite.relay.wanted |= again.relay.wanted;
            }
            let heard = state
                .ringing
                .as_ref()
                .map(|known| (known.room.room_id(), known.sent_ms))
                .into_iter()
                .chain(
                    state
                        .settled
                        .as_ref()
                        .map(|(room_id, sent_ms)| (&**room_id, *sent_ms)),
                )
                .any(|(room_id, sent_ms)| {
                    room_id == ringing.room.room_id() && ringing.sent_ms <= sent_ms
                });
            if heard {
                return;
            }
            ringing.ringtone = (!silent).then(Ringtone::start);
            state.ringing = Some(ringing);
            let _ = self.events.send(Event::IncomingCall(Some(incoming)));
        }
        let legacy = self.clone();
        kova_platform::task::spawn(async move {
            kova_platform::time::sleep(Duration::from_millis(left_ms)).await;
            legacy.stop_ringing(&id);
        });
    }

    pub fn rings_in(&self, room_id: &str) -> bool {
        self.lock()
            .ringing
            .as_ref()
            .is_some_and(|ringing| ringing.room.room_id().as_str() == room_id)
    }

    pub(super) fn joined(&self, room_id: &str) {
        if self.rings_in(room_id) {
            self.settle();
        }
    }

    fn settle(&self) -> Option<Ringing> {
        let mut state = self.lock();
        let ringing = state.ringing.take()?;
        state.settled = Some((ringing.room.room_id().to_owned(), ringing.sent_ms));
        let _ = self.events.send(Event::IncomingCall(None));
        Some(ringing)
    }

    pub fn answer(&self, previous: Option<Call>) -> Option<Call> {
        let Some(Ringing { room, caller, .. }) = self.settle() else {
            return previous;
        };
        let invite = match caller {
            Caller::Legacy(invite) => invite,
            Caller::Rtc(event_id) => {
                self.lock().answered = Some((room.room_id().to_owned(), event_id));
                return Some(Call::start(
                    room,
                    Arrival::Answering,
                    previous,
                    self.clone(),
                    &self.events,
                ));
            }
        };
        let legacy = self.clone();
        let room_id = room.room_id().as_str().into();
        Some(Call::spawn(room_id, |mut commands, mut left| async move {
            if let Some(previous) = previous {
                previous.finish().await;
            }
            legacy
                .converse(&room, Some(invite), NOT_MUTED, &mut commands, &mut left)
                .await;
        }))
    }

    pub fn decline(&self) {
        let Some(Ringing { room, caller, .. }) = self.settle() else {
            return;
        };
        let legacy = self.clone();
        kova_platform::task::spawn(async move {
            match caller {
                Caller::Legacy(invite) => legacy.reject(&room, &invite).await,
                Caller::Rtc(event_id) => {
                    let declined = notify::decline(&room, &event_id).await;
                    legacy.report(declined);
                }
            }
        });
    }

    pub(super) async fn call(
        &self,
        room: Room,
        sound: Sound,
        mut commands: UnboundedReceiver<CallCommand>,
        mut left: oneshot::Receiver<()>,
    ) {
        let rings = self.rings_in(room.room_id().as_str());
        let ringing = rings.then(|| self.settle()).flatten();
        let invite = match ringing.map(|ringing| ringing.caller) {
            Some(Caller::Legacy(invite)) => Some(invite),
            Some(Caller::Rtc(event_id)) => {
                self.lock().answered = Some((room.room_id().to_owned(), event_id));
                None
            }
            None => self.takeover(&room),
        };
        self.converse(&room, invite, sound, &mut commands, &mut left)
            .await;
        let takeover = self.takeover(&room);
        if takeover.is_some() && matches!(left.try_recv(), Err(TryRecvError::Empty)) {
            self.converse(&room, takeover, sound, &mut commands, &mut left)
                .await;
        }
    }

    async fn converse(
        &self,
        room: &Room,
        invite: Option<Box<Signal>>,
        sound: Sound,
        commands: &mut UnboundedReceiver<CallCommand>,
        left: &mut oneshot::Receiver<()>,
    ) {
        let call_id = match &invite {
            Some(invite) => invite.call_id.clone(),
            None => format!("{YIELDING_PREFIX}{}", run::random_id()),
        };
        let party = Party::new(call_id);
        let signals = self.activate(room, &party, invite.is_none());
        let instead_of = self.lock().answered.take();
        let instead_of = instead_of
            .filter(|(room_id, _)| room_id == room.room_id())
            .map(|(_, event_id)| event_id);
        let start = invite.map_or(Start::Invite { instead_of }, Start::Answer);
        run(
            room.clone(),
            Opening {
                party,
                start,
                sound,
            },
            signals,
            commands,
            left,
            &self.events,
        )
        .await;
        self.lock().active = None;
    }

    fn takeover(&self, room: &Room) -> Option<Box<Signal>> {
        let (room_id, invite) = self.lock().takeover.take()?;
        (room_id == room.room_id()).then_some(invite)
    }

    async fn reject(&self, room: &Room, invite: &Signal) {
        let (event_type, content) = Party::new(invite.call_id.clone()).reject();
        self.report(room.send_raw(event_type, content).await.map(drop));
    }

    fn report(&self, sent: matrix_sdk::Result<()>) {
        if let Err(error) = sent {
            let _ = self
                .events
                .send(Event::Failed(Error::matrix(DECLINE)(&error)));
        }
    }

    fn activate(&self, room: &Room, party: &Party, calling: bool) -> UnboundedReceiver<Signal> {
        let (signals, receiver) = mpsc::unbounded_channel();
        self.lock().active = Some(Active {
            room_id: room.room_id().to_string(),
            call_id: party.call_id.clone(),
            calling,
            signals,
        });
        receiver
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("legacy call lock")
    }
}

fn ends_ringing(body: &Body, own: bool) -> bool {
    match body {
        Body::Hangup(_) => true,
        Body::Answer(_) | Body::Reject => own,
        Body::SelectAnswer(_) => !own,
        _ => false,
    }
}
