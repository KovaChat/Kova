mod audio;
mod commands;
mod events;
mod finding;
mod keys;
mod listening;
mod moving;
mod roster;
mod sounds;

use kova_platform::clock::Instant;
use std::{sync::Arc, time::Duration};

use futures_util::future;
use matrix_sdk::Room;
use rustc_hash::{FxHashMap, FxHashSet};
use tokio::sync::{
    broadcast::error::RecvError,
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    oneshot,
};

use crate::{
    Event,
    soundboard::{Files, Limits},
};

use super::{
    Arrival, Call, CallCommand,
    audio::CallAudio,
    deafened::Deafened,
    encryption::CallEncryption,
    handoff::{self, Move},
    join::{Joined, join},
    legacy::{self, Legacy, NOT_MUTED},
    live_video::{Camera, CameraChoice, RemoteVideo},
    local_video::CaptureEnded,
    members::{announced, members_by_identity, memberships_of},
    membership::Membership,
    sharing::Sharing,
    state::{CallConnection, CallState, LiveMember, MediaEncryption},
};

use finding::{OVER, find_server, own_identity};
use keys::next_key;
use listening::Listening;
use sounds::Loaded;

const UNKNOWN_NAME: &str = "Someone";
const KEY_RETRIES: u8 = 5;

enum Timer {
    UseKey(u8),
    RetryKeys,
    RefreshMembership,
    StopMoving,
    MemberExpired,
    ListenAgain(String),
    SoundOver(String),
    PreviewOver(u32),
}

pub(super) struct Live {
    pub joined: Joined,
    listening: Listening,
    own: String,
    other_names: FxHashMap<String, String>,
    next_expiry: Option<Instant>,
    pub state: CallState,
    sent: Option<CallState>,
    pub members: FxHashMap<String, LiveMember>,
    memberships: Vec<Membership>,
    known_leave: Option<String>,
    moving: Option<Move>,
    limits: Limits,
    files: Files,
    sounding: FxHashMap<String, Arc<str>>,
    preview: u32,
    loaded: UnboundedSender<Loaded>,
    speaking: FxHashSet<String>,
    deafened: Deafened,
    encryption_states: FxHashMap<String, MediaEncryption>,
    pub videos: Vec<RemoteVideo>,
    pub watched: FxHashSet<String>,
    pub camera: Option<Camera>,
    pub camera_choice: CameraChoice,
    pub screen: Option<Sharing>,
    pub captures_ended: UnboundedSender<CaptureEnded>,
    pub show_video: bool,
    pub unknown_name: Arc<str>,
    pub events: UnboundedSender<Event>,
    timers: UnboundedSender<Timer>,
    key_retries: u8,
}

pub(crate) async fn run(
    room: Room,
    arrival: Arrival,
    previous: Option<Call>,
    legacy: Legacy,
    mut commands: UnboundedReceiver<CallCommand>,
    mut leave: oneshot::Receiver<()>,
    events: UnboundedSender<Event>,
) {
    if let Some(previous) = previous {
        previous.finish().await;
    }
    let quiet = arrival.is_quiet();
    let state = CallState {
        muted: quiet,
        deafened: quiet,
        moving: arrival == Arrival::Moving,
        ..CallState::connecting(room.room_id().as_str().into())
    };
    let _ = events.send(Event::Call(Some(state.clone())));
    let direct = !quiet && legacy::is_direct_call(&room);
    let found = tokio::select! {
        biased;
        _ = &mut leave => {
            let _ = events.send(Event::Call(None));
            return;
        }
        found = find_server(&room, arrival, direct) => found,
    };
    let (lost, mut lost_devices) = mpsc::unbounded_channel();
    let joined = match found {
        Ok((servers, access)) => {
            let audio = CallAudio::new(lost);
            join(room.clone(), servers, access, audio, quiet, &mut leave).await
        }
        Err(error) => Err(error),
    };
    let (mut joined, mut room_events, warning) = match joined {
        Ok(Some(joined)) => joined,
        Ok(None) => {
            let _ = events.send(Event::Call(None));
            return;
        }
        Err(error) if direct && error.reason() != Some(OVER) => {
            return legacy.call(room, NOT_MUTED, commands, leave).await;
        }
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            let _ = events.send(Event::Call(None));
            return;
        }
    };
    legacy.joined(room.room_id().as_str());
    if let Some(warning) = warning {
        let _ = events.send(Event::Failed(warning));
    }
    let mut keys = joined.keys.take();
    let known_leave = joined.known_leave.take();
    let mut info = room.subscribe_info();
    let mut sticky = room.sticky_events().subscribe();
    let (captures_ended, mut ended) = mpsc::unbounded_channel();
    let (loaded, mut sounds) = mpsc::unbounded_channel();
    let (timers, mut timer_events) = mpsc::unbounded_channel();
    let (updates, mut heard) = mpsc::unbounded_channel();
    let members = announced(&room).await;
    let memberships = memberships_of(&members);
    let listening = Listening::new(
        joined.servers.clone(),
        joined.access.transport.clone(),
        joined.access.url.clone(),
        joined.encryption.as_ref().map(CallEncryption::options),
        updates,
    );
    let mut live = Live {
        state: CallState {
            connection: CallConnection::Connected,
            connected_at: Some(Instant::now()),
            sounds: may_send_sounds(&joined),
            muted: quiet || !joined.audio.has_input(),
            ..state
        },
        joined,
        sent: None,
        listening,
        own: own_identity(&room),
        other_names: FxHashMap::default(),
        next_expiry: None,
        members: members_by_identity(&room, &memberships).await,
        memberships,
        known_leave,
        moving: None,
        limits: Limits::default(),
        files: Files::default(),
        sounding: FxHashMap::default(),
        preview: 0,
        loaded,
        speaking: FxHashSet::default(),
        deafened: Deafened::default(),
        encryption_states: FxHashMap::default(),
        videos: Vec::new(),
        watched: FxHashSet::default(),
        camera: None,
        camera_choice: CameraChoice::default(),
        screen: None,
        captures_ended,
        show_video: true,
        unknown_name: UNKNOWN_NAME.into(),
        events,
        timers,
        key_retries: KEY_RETRIES,
    };
    let mut switched = false;
    until_left(
        async {
            live.schedule_refresh();
            live.refresh_members().await;
            live.distribute_keys().await;
            let mut declines = live.ring(&legacy).await;
            let mut switches = legacy.switches();
            if arrival == Arrival::Moving {
                live.start_moving().await;
            }
            live.emit();
            loop {
                tokio::select! {
                    event = room_events.recv() => match event {
                        Some(event) => {
                            if !live.handle(event).await {
                                break;
                            }
                        }
                        None => break,
                    },
                    command = commands.recv() => match command {
                        Some(CallCommand::Leave) | None => break,
                        Some(CallCommand::MovedAway(departure)) => {
                            if live.is_departure(&departure) {
                                break;
                            }
                        }
                        Some(command) => live.apply(command).await,
                    },
                    Some(_) = info.next() => live.refresh_members().await,
                    Ok(_) | Err(RecvError::Lagged(_)) = sticky.recv() => {
                        live.refresh_members().await
                    }
                    Some((kind, error)) = ended.recv() => live.capture_ended(kind, error).await,
                    Some((sender, event)) = next_key(&mut keys) => live.receive_key(&sender, event),
                    Some(sound) = sounds.recv() => live.sound_loaded(sound),
                    Some(timer) = timer_events.recv() => live.timer(timer).await,
                    Some(direction) = lost_devices.recv() => live.reopen(direction).await,
                    Some(()) = declines.recv(), if live.is_alone() => {
                        live.declined().await;
                        break;
                    }
                    Some(()) = switches.recv(), if live.is_alone() => {
                        switched = true;
                        break;
                    }
                    Some((address, update)) = heard.recv() => live.heard(address, update).await,
                }
            }
        },
        &mut leave,
    )
    .await;
    let sound = (live.state.muted, live.state.deafened);
    if switched {
        live.close(heard).await;
        legacy.call(room, sound, commands, leave).await;
    } else {
        let _ = live.events.send(Event::Call(None));
        live.close(heard).await;
    }
}

fn may_send_sounds(joined: &Joined) -> bool {
    joined
        .livekit
        .local_participant()
        .permission()
        .is_some_and(|permission| permission.can_publish_data)
}

pub(super) async fn until_left(work: impl Future<Output = ()>, leave: impl Future) {
    tokio::select! {
        biased;
        _ = leave => {}
        _ = work => {}
    }
}

impl Live {
    fn schedule(&self, delay: Duration, timer: Timer) {
        let timers = self.timers.clone();
        kova_platform::task::spawn(async move {
            kova_platform::time::sleep(delay).await;
            let _ = timers.send(timer);
        });
    }

    async fn timer(&mut self, timer: Timer) {
        match timer {
            Timer::UseKey(index) => {
                if let Some(encryption) = &mut self.joined.encryption {
                    encryption.use_key(&self.joined.livekit, index);
                    self.emit();
                }
            }
            Timer::RetryKeys => self.distribute_keys().await,
            Timer::PreviewOver(preview) => self.preview_over(preview),
            Timer::SoundOver(identity) => self.sound_over(identity),
            Timer::MemberExpired => {
                self.next_expiry = None;
                self.refresh_members().await;
            }
            Timer::ListenAgain(address) => self.listen_again(&address),
            Timer::StopMoving => self.stop_moving(Some(handoff::stayed())).await,
            Timer::RefreshMembership => {
                self.announce_again().await;
                self.schedule_refresh();
            }
        }
    }

    async fn close(mut self, heard: UnboundedReceiver<(String, listening::Update)>) {
        self.videos.clear();
        if let Some(camera) = &self.camera {
            camera.video.captured.end();
            camera.preview.feed.close();
        }
        if let Some(sharing) = &self.screen {
            sharing.end_capture();
        }
        let livekit = &self.joined.livekit;
        let (camera, screen) = (self.camera.take(), self.screen.take());
        future::join(
            async {
                if let Some(camera) = camera {
                    camera.video.stop(livekit).await;
                }
            },
            async {
                if let Some(sharing) = screen {
                    sharing.stop(livekit).await;
                }
            },
        )
        .await;
        let (_, left) = future::join(self.listening.close(heard), self.joined.leave()).await;
        if let Err(error) = left {
            let _ = self.events.send(Event::Failed(error));
        }
    }
}
