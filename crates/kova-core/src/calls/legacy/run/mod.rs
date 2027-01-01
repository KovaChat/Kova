mod negotiation;

use kova_platform::clock::Instant;
use std::net::Ipv4Addr;

use kova_platform::time::{self, Duration, sleep};
use livekit::webrtc::{media_stream_track::MediaStreamTrack, peer_connection::PeerConnectionState};
use matrix_sdk::Room;
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    sync::oneshot,
};

use crate::{
    Error, Event,
    calls::{
        CallCommand, CallConnection, CallParticipant, CallState, MediaEncryption,
        audio::CallAudio,
        live::until_left,
        local_video::CaptureEnded,
        screen,
        state::LiveMember,
        volumes::{self, Sound},
    },
};

use super::{
    address::behind_router,
    notify::decline,
    peer::{Peer, PeerEvent},
    relay::Relays,
    signal::{Candidate, INVITE_LIFETIME_MS, Party, Signal, Streams},
    video::{RemoteVideo, SentSound, SentVideo},
};

pub(super) use negotiation::Start;

const ACTION: &str = "join the call";
const NO_RELAY: &str = "Your homeserver has no relay, so Kova can't hide your IP address in this call. Turn off \"Hide my IP address\" for calls in Settings, Privacy to call anyway.";
const NO_WAY: &str = "The two devices couldn't connect. Try another network, or ask the admin of your homeserver to set up a relay (TURN).";
const NO_CONNECTION: &str = "The two devices couldn't connect. Try again, or use another network.";
pub(super) const ICE_FAILED: &str = "ice_failed";
const CANDIDATE_DELAY: Duration = Duration::from_millis(300);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) fn random_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system has random bytes");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) struct LegacyCall {
    room: Room,
    party: Party,
    remote_party: Option<Option<String>>,
    calling: bool,
    ended: bool,
    remote_ended: bool,
    offering: bool,
    offer_again: bool,
    restarts: bool,
    relays: Relays,
    public_address: Option<Ipv4Addr>,
    pub audio: CallAudio,
    pub peer: Peer,
    pub state: CallState,
    sent: Option<CallState>,
    pub own: LiveMember,
    pub other: LiveMember,
    pub other_muted: bool,
    batch: Vec<Candidate>,
    pub remote_streams: Streams,
    pub remote_videos: Vec<RemoteVideo>,
    pub watching: bool,
    pub camera: Option<SentVideo>,
    pub screen: Option<SentVideo>,
    pub screen_sound: Option<SentSound>,
    pub show_video: bool,
    pub captures_ended: UnboundedSender<CaptureEnded>,
    flush: UnboundedSender<()>,
    pub events: UnboundedSender<Event>,
}

pub(super) struct Opening {
    pub party: Party,
    pub start: Start,
    pub sound: (bool, bool),
}

pub(super) async fn run(
    room: Room,
    Opening {
        party,
        start,
        sound,
    }: Opening,
    mut signals: UnboundedReceiver<Signal>,
    commands: &mut UnboundedReceiver<CallCommand>,
    leave: &mut oneshot::Receiver<()>,
    events: &UnboundedSender<Event>,
) {
    let (lost, mut lost_devices) = mpsc::unbounded_channel();
    let (flush, mut flushes) = mpsc::unbounded_channel();
    let (captures_ended, mut ended) = mpsc::unbounded_channel();
    let _ = events.send(Event::Call(Some(CallState::connecting(
        room.room_id().as_str().into(),
    ))));
    let opened = LegacyCall::open(
        room.clone(),
        party.clone(),
        sound,
        CallAudio::new(lost),
        flush,
        captures_ended,
        events,
    )
    .await;
    let (mut call, mut peer_events) = match opened {
        Ok(opened) => opened,
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            let _ = events.send(Event::Call(None));
            give_up(&room, &party, &start).await;
            return;
        }
    };
    until_left(
        async {
            if let Err(error) = call.begin(start).await {
                let _ = events.send(Event::Failed(error));
                return;
            }
            call.emit();
            let deadline = sleep(match call.remote_party {
                Some(_) => CONNECT_TIMEOUT,
                None => Duration::from_millis(INVITE_LIFETIME_MS),
            });
            tokio::pin!(deadline);
            while !call.ended && !call.remote_ended {
                tokio::select! {
                    Some(event) = peer_events.recv() => call.peer_event(event),
                    Some(signal) = signals.recv() => {
                        let unanswered = call.remote_party.is_none();
                        call.receive(signal).await;
                        if unanswered && call.remote_party.is_some() {
                            deadline.as_mut().reset(time::Instant::now() + CONNECT_TIMEOUT);
                        }
                    }
                    Some(command) = commands.recv() => call.apply(command).await,
                    Some((kind, error)) = ended.recv() => call.capture_ended(kind, error).await,
                    Some(()) = flushes.recv() => call.send_candidates().await,
                    Some(direction) = lost_devices.recv() => {
                        let opened = call.audio.open(direction).await;
                        call.audio_changed(opened);
                    }
                    () = &mut deadline, if call.state.connected_at.is_none() => {
                        if call.remote_party.is_some() {
                            call.connection_failed();
                        }
                        break;
                    }
                    else => break,
                }
            }
        },
        leave,
    )
    .await;
    call.finish().await;
}

// The other side learns that the call is over, but not why.
async fn give_up(room: &Room, party: &Party, start: &Start) {
    match start {
        Start::Answer(_) => {
            let (event_type, content) = party.hangup(ICE_FAILED);
            let _ = room.send_raw(event_type, content).await;
        }
        Start::Invite {
            instead_of: Some(event_id),
        } => {
            let _ = decline(room, event_id).await;
        }
        Start::Invite { instead_of: None } => {}
    }
}

impl LegacyCall {
    fn peer_event(&mut self, event: PeerEvent) {
        match event {
            PeerEvent::Candidate(candidate) => {
                let first = self.batch.is_empty();
                let public = self.public_address.and_then(|public| {
                    Some(Candidate {
                        candidate: behind_router(&candidate.candidate, public)?,
                        ..candidate.clone()
                    })
                });
                self.batch.push(candidate);
                self.batch.extend(public);
                if first {
                    let flush = self.flush.clone();
                    kova_platform::task::spawn(async move {
                        sleep(CANDIDATE_DELAY).await;
                        let _ = flush.send(());
                    });
                }
            }
            PeerEvent::Track { track, stream } => match track {
                MediaStreamTrack::Audio(track) => {
                    let id = voice_id(&stream);
                    self.audio.stop_playing(&id);
                    let gain = self.gain(&stream);
                    self.audio.play(id.into(), track, gain);
                }
                MediaStreamTrack::Video(track) => self.add_remote_video(stream, track),
            },
            PeerEvent::State(state) => {
                match state {
                    PeerConnectionState::Connected => {
                        self.state.connection = CallConnection::Connected;
                        self.state.connected_at.get_or_insert_with(Instant::now);
                    }
                    PeerConnectionState::Disconnected => {
                        self.state.connection = CallConnection::Reconnecting;
                    }
                    PeerConnectionState::Failed => self.connection_failed(),
                    _ => {}
                }
                self.emit();
            }
        }
    }

    pub(super) fn connection_failed(&mut self) {
        self.ended = true;
        let _ = self.events.send(Event::Failed(Error::Refused {
            action: ACTION,
            reason: if self.relays.any() {
                NO_CONNECTION
            } else {
                NO_WAY
            },
        }));
    }

    async fn apply(&mut self, command: CallCommand) {
        match command {
            CallCommand::SetMuted(muted) => {
                self.state.muted = muted || !self.audio.has_input();
            }
            CallCommand::SetDeafened(deafened) => {
                self.state.deafened = deafened;
                self.audio.set_deafened(deafened);
            }
            CallCommand::FollowDevices => {
                let opened = self.audio.follow_choice().await;
                self.audio_changed(opened);
            }
            CallCommand::FollowVolumes => {
                self.apply_volumes();
                return;
            }
            CallCommand::WatchStream { watch, .. } => {
                self.watching = watch;
                self.apply_volumes();
            }
            CallCommand::ShowVideo(show) => {
                self.show_videos(show);
                return;
            }
            CallCommand::SetCamera(on) => self.set_camera(on).await,
            CallCommand::SetScreenShare(settings) => self.set_screen(settings).await,
            CallCommand::LoadShareOptions => {
                let events = self.events.clone();
                kova_platform::task::spawn_blocking(move || {
                    let _ = events.send(Event::ShareOptions(screen::options()));
                });
            }
            CallCommand::Leave
            | CallCommand::MovedAway(_)
            | CallCommand::PlaySound(_)
            | CallCommand::PreviewSound(_) => {}
        }
        let muted = self.state.muted || self.state.deafened;
        if self.audio.set_muted(muted) && self.remote_party.is_some() {
            let changed = self.party.changed(&self.streams());
            self.report(changed).await;
        }
        self.emit();
    }

    fn gain(&self, stream: &str) -> f32 {
        let sound = match self.is_shared_screen(stream) {
            true if !self.watching => return 0.0,
            true => Sound::Stream,
            false => Sound::Voice,
        };
        volumes::gain(&self.other.user_id, sound)
    }

    pub(super) fn apply_volumes(&self) {
        for stream in self.remote_streams.keys() {
            self.audio.set_gain(&voice_id(stream), self.gain(stream));
        }
    }

    fn audio_changed(&mut self, opened: Result<(), Error>) {
        if let Err(error) = opened {
            let _ = self.events.send(Event::Failed(error));
        }
        self.state.muted |= !self.audio.has_input();
        self.emit();
    }

    pub(super) fn emit(&mut self) {
        let muted = self.state.muted || self.state.deafened;
        self.state.participants = [
            CallParticipant {
                camera: self.camera.is_some(),
                screen_share: self.screen.is_some(),
                ..participant(&self.own, (muted, self.state.deafened), true)
            },
            CallParticipant {
                camera: self.other_films(),
                screen_share: self.other_shares(),
                ..participant(&self.other, (self.other_muted, false), false)
            },
        ]
        .into();
        self.state.videos = self.shown_videos();
        if self.sent.as_ref() != Some(&self.state) {
            self.sent = Some(self.state.clone());
            let _ = self.events.send(Event::Call(self.sent.clone()));
        }
    }

    async fn finish(mut self) {
        let _ = self.events.send(Event::Call(None));
        self.remote_videos.clear();
        (self.camera, self.screen, self.screen_sound) = (None, None, None);
        self.peer.close();
        if !self.remote_ended {
            let reason = if self.ended {
                ICE_FAILED
            } else if self.calling && self.remote_party.is_none() {
                "invite_timeout"
            } else {
                "user_hangup"
            };
            let hangup = self.party.hangup(reason);
            self.report(hangup).await;
        }
    }
}

pub(super) fn voice_id(stream: &str) -> String {
    format!("voice:{stream}")
}

fn participant(member: &LiveMember, (muted, deafened): (bool, bool), own: bool) -> CallParticipant {
    CallParticipant {
        device: member.user_id.clone(),
        user_id: member.user_id.clone(),
        name: member.name.clone(),
        avatar: member.avatar.clone(),
        speaking: false,
        muted,
        deafened,
        camera: false,
        screen_share: false,
        encryption: MediaEncryption::Off,
        key_index: None,
        own,
        sound: None,
    }
}
