use std::time::Duration;

use kova_platform::{task::JoinHandle, time::timeout};
use livekit::{
    Room as LiveKitRoom, RoomEvent, RoomOptions,
    e2ee::E2eeOptions,
    options::TrackPublishOptions,
    prelude::{LocalAudioTrack, LocalTrack, LocalTrackPublication, TrackSource},
    webrtc::audio_source::RtcAudioSource,
};
use matrix_sdk::{Room, ruma::api::client::delayed_events::update_delayed_event::UpdateAction};
use tokio::{sync::mpsc::UnboundedReceiver, sync::oneshot};

use super::{
    announce::Announcement,
    audio::CallAudio,
    devices::Direction,
    encryption::{CallEncryption, IncomingKeys},
    membership::{Membership, SLOT_ID, member_id},
    servers::{Access, CallServers},
};
use crate::Error;

const ACTION: &str = "join the call";
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(5);
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const MICROPHONE_TRACK: &str = "microphone";
const NO_CONNECTION: &str =
    "The call server can't be reached. Check your connection and try again.";

pub(crate) struct Joined {
    pub room: Room,
    pub livekit: LiveKitRoom,
    pub servers: CallServers,
    pub access: Access,
    pub audio: CallAudio,
    pub microphone: LocalTrackPublication,
    pub encryption: Option<CallEncryption>,
    pub keys: Option<IncomingKeys>,
    pub announcement: Announcement,
    pub membership: String,
    pub known_leave: Option<String>,
    keepalive: Option<JoinHandle<()>>,
}

pub(crate) type Started = (Joined, UnboundedReceiver<RoomEvent>, Option<Error>);

// Returns nothing when the person leaves before the connection stands.
pub(crate) async fn join(
    room: Room,
    servers: CallServers,
    access: Access,
    mut audio: CallAudio,
    quiet: bool,
    left: &mut oneshot::Receiver<()>,
) -> Result<Option<Started>, Error> {
    let client = room.client();
    let (Some(user_id), Some(device_id)) = (client.user_id(), client.device_id()) else {
        return Err(failure("the session has no device"));
    };
    let encryption = room
        .latest_encryption_state()
        .await
        .map_err(|error| Error::matrix(ACTION)(&error))?;
    let member = member_id(user_id.as_str(), device_id.as_str());
    let (encryption, keys) = if encryption.is_encrypted() {
        let own = Membership {
            user_id: user_id.to_string(),
            device_id: device_id.to_string(),
            member_id: member.clone(),
            since: 0,
            sticky: false,
        };
        let (encryption, keys) = CallEncryption::start(&room, own, access.identity.clone())?;
        (Some(encryption), Some(keys))
    } else {
        (None, None)
    };
    let mut announcement = Announcement::new(
        room.clone(),
        device_id.to_string(),
        member.clone(),
        access.transport.clone(),
    )
    .await?;
    let delay_id = announcement.schedule_leave().await;
    let known_leave = announcement.latest_leave().await;
    let membership = announcement.join().await?;
    let options = encryption.as_ref().map(CallEncryption::options);
    let connected = tokio::select! {
        biased;
        _ = left => Ok(None),
        connected = connect(&access, options) => connected.map(Some),
    };
    let (livekit, events) = match connected {
        Ok(Some(connected)) => connected,
        ended => {
            let _ = announcement.leave().await;
            return ended.map(|_| None);
        }
    };
    let mut warning = None;
    for direction in [Direction::Output, Direction::Input] {
        warning = audio.open(direction).await.err().or(warning);
    }
    let microphone = match publish_microphone(&livekit, &audio, quiet).await {
        Ok(microphone) => microphone,
        Err(error) => {
            let _ = livekit.close().await;
            let _ = announcement.leave().await;
            return Err(error);
        }
    };
    let keepalive = match delay_id {
        Some(delay_id) => guard_leave(&room, &access, member, delay_id).await,
        None => None,
    };
    Ok(Some((
        Joined {
            room,
            livekit,
            servers,
            access,
            audio,
            microphone,
            encryption,
            keys,
            announcement,
            membership,
            known_leave,
            keepalive,
        },
        events,
        warning,
    )))
}

impl Joined {
    pub(crate) async fn leave(self) -> Result<(), Error> {
        if let Some(keepalive) = &self.keepalive {
            keepalive.abort();
        }
        let _ = self.livekit.close().await;
        drop(self.audio);
        self.announcement.leave().await
    }
}

// The call server may watch the connection and announce the end of it. Otherwise the app has to
// hold back the announcement all the time.
async fn guard_leave(
    room: &Room,
    access: &Access,
    member: String,
    delay_id: String,
) -> Option<JoinHandle<()>> {
    let client = room.client();
    let delegated = client
        .rtc_livekit_delegate_delayed_leave(
            access.url.clone(),
            room.room_id().to_owned(),
            SLOT_ID.to_owned(),
            member,
            delay_id.clone(),
        )
        .await;
    delegated
        .is_err()
        .then(|| kova_platform::task::spawn(keep_alive(client, delay_id)))
}

pub(crate) async fn connect(
    access: &Access,
    encryption: Option<E2eeOptions>,
) -> Result<(LiveKitRoom, UnboundedReceiver<RoomEvent>), Error> {
    let mut options = RoomOptions::default();
    options.dynacast = true;
    options.encryption = encryption;
    let connecting = LiveKitRoom::connect(&access.url, &access.jwt, options);
    match timeout(CONNECT_PATIENCE, connecting).await {
        Ok(Ok(connected)) => Ok(connected),
        _ => Err(Error::Refused {
            action: ACTION,
            reason: NO_CONNECTION,
        }),
    }
}

async fn publish_microphone(
    livekit: &LiveKitRoom,
    audio: &CallAudio,
    quiet: bool,
) -> Result<LocalTrackPublication, Error> {
    let track = LocalAudioTrack::create_audio_track(
        MICROPHONE_TRACK,
        RtcAudioSource::Native(audio.source()),
    );
    if quiet || !audio.has_input() {
        audio.set_muted(true);
        track.mute();
    }
    let options = TrackPublishOptions {
        source: TrackSource::Microphone,
        ..TrackPublishOptions::default()
    };
    livekit
        .local_participant()
        .publish_track(LocalTrack::Audio(track), options)
        .await
        .map_err(|error| Error::matrix("publish the microphone")(&error))
}

async fn keep_alive(client: matrix_sdk::Client, delay_id: String) {
    let mut interval = kova_platform::time::interval(KEEPALIVE_INTERVAL);
    loop {
        interval.tick().await;
        if client
            .update_delayed_event(delay_id.clone(), UpdateAction::Restart, None)
            .await
            .is_err()
        {
            return;
        }
    }
}

#[track_caller]
fn failure(message: &str) -> Error {
    Error::text(ACTION, message)
}
