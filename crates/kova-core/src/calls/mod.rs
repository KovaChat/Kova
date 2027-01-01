mod announce;
mod audio;
mod camera;
mod deafened;
mod devices;
mod elsewhere;
mod encryption;
mod handoff;
mod join;
mod keys;
mod legacy;
mod live;
mod live_video;
mod local_video;
#[cfg(any(target_os = "android", target_os = "ios", test))]
mod mailbox;
mod members;
mod membership;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub mod phone;
#[cfg(not(target_family = "wasm"))]
mod rotation;
mod screen;
mod screen_audio;
#[cfg(target_os = "linux")]
mod screencopy;
mod servers;
mod share;
mod sharing;
mod state;
mod transport;
mod video;
mod volumes;

use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, Room,
    ruma::{RoomId, room::RoomType},
};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    sync::oneshot,
};

use crate::{Error, Event};

pub(crate) use announce::may_be_sticky;
pub use audio::settings::{DEFAULT_VOLUME, MAX_VOLUME};
pub(crate) use audio::{CHANNELS, SAMPLE_RATE};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub use audio::{Chime, set_rings};
pub(crate) use camera::watch as watch_camera;
pub use devices::{CameraResolution, DeviceChoice, MediaDevice, MediaDevices};
pub(crate) use devices::{choose as choose_devices, list as list_devices};
pub use elsewhere::CallElsewhere;
pub(crate) use elsewhere::find as find_elsewhere;
pub(crate) use handoff::{Arrival, Departure, watch as watch_moves};
pub use legacy::IncomingCall;
pub(crate) use legacy::{Legacy, is_direct_call};
pub(crate) use legacy::{Note, Relays, ice_servers, offers_relay, random_id, set_hides_address};
pub(crate) use members::{Expiries, members_by_room};
pub(crate) use membership::STICKY_MEMBER_EVENT_TYPE;
pub use share::{
    AudioApp, BITRATE_720P, BITRATE_1080P, BITRATE_1440P, BITRATE_SOURCE, ScreenShare, ShareAudio,
    ShareFrameRate, ShareOptions, ShareResolution, ShareSettings, ShareSource,
};
pub use state::{CallConnection, CallMember, CallParticipant, CallState, MediaEncryption};
pub use video::{VideoFeed, VideoFrame};
pub use volumes::PersonVolume;
pub(crate) use volumes::store as store_volumes;

pub(crate) const VOICE_ROOM_TYPE: &str = "org.matrix.msc3417.call";

pub(crate) fn is_voice(room_type: Option<&RoomType>) -> bool {
    room_type.is_some_and(|room_type| room_type.as_str() == VOICE_ROOM_TYPE)
}

pub(crate) enum CallCommand {
    Leave,
    MovedAway(Departure),
    PlaySound(crate::Sound),
    PreviewSound(Option<Vec<i16>>),
    SetMuted(bool),
    SetDeafened(bool),
    SetCamera(bool),
    SetScreenShare(Option<ShareSettings>),
    LoadShareOptions,
    ShowVideo(bool),
    FollowDevices,
    FollowVolumes,
    WatchStream { device: Arc<str>, watch: bool },
}

pub(crate) struct Call {
    room_id: Arc<str>,
    commands: UnboundedSender<CallCommand>,
    leave: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl Call {
    pub fn join(
        client: &Client,
        room_id: Arc<str>,
        arrival: Arrival,
        current: Option<Call>,
        legacy: &Legacy,
        events: &UnboundedSender<Event>,
    ) -> Option<Self> {
        if let Some(call) = &current
            && call.room_id == room_id
            && call.is_active()
        {
            return current;
        }
        match RoomId::parse(&*room_id)
            .ok()
            .and_then(|id| client.get_room(&id))
        {
            Some(room) => Some(Self::start(room, arrival, current, legacy.clone(), events)),
            None => {
                let _ = events.send(Event::Failed(Error::text(
                    "join the call",
                    format!("{room_id} is not a known room"),
                )));
                current
            }
        }
    }

    pub fn room_id(&self) -> &str {
        &self.room_id
    }

    pub fn command(mut self, command: CallCommand) -> Self {
        match command {
            CallCommand::Leave => self.leave(),
            command => {
                let _ = self.commands.send(command);
            }
        }
        self
    }

    fn start(
        room: Room,
        arrival: Arrival,
        previous: Option<Call>,
        legacy: Legacy,
        events: &UnboundedSender<Event>,
    ) -> Self {
        let room_id = room.room_id().as_str().into();
        let events = events.clone();
        Self::spawn(room_id, |commands, left| {
            live::run(room, arrival, previous, legacy, commands, left, events)
        })
    }

    fn spawn<F>(
        room_id: Arc<str>,
        run: impl FnOnce(UnboundedReceiver<CallCommand>, oneshot::Receiver<()>) -> F,
    ) -> Self
    where
        F: Future<Output = ()> + matrix_sdk::SendOutsideWasm + 'static,
    {
        let (commands, receiver) = mpsc::unbounded_channel();
        let (leave, left) = oneshot::channel();
        let task = kova_platform::task::spawn(run(receiver, left));
        Self {
            room_id,
            commands,
            leave: Some(leave),
            task,
        }
    }

    pub fn is_active(&self) -> bool {
        self.leave.is_some() && !self.task.is_finished()
    }

    fn leave(&mut self) {
        if let Some(leave) = self.leave.take() {
            let _ = leave.send(());
        }
    }

    pub async fn finish(mut self) {
        self.leave();
        let _ = self.task.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn leave_interrupts_a_busy_call_and_waits_for_its_teardown() {
        let (commands, _receiver) = mpsc::unbounded_channel();
        let (leave, left) = oneshot::channel();
        let (torn_down, teardown) = oneshot::channel();
        let task = kova_platform::task::spawn(async move {
            live::until_left(std::future::pending(), left).await;
            let _ = torn_down.send(());
        });
        let call = Call {
            room_id: "!room:localhost".into(),
            commands,
            leave: Some(leave),
            task,
        };
        let call = call.command(CallCommand::SetMuted(true));
        assert!(call.is_active());
        let call = call.command(CallCommand::Leave);
        assert!(!call.is_active());
        call.finish().await;
        assert!(teardown.await.is_ok());
    }

    #[tokio::test]
    async fn a_dropped_call_still_tears_down() {
        let (leave, left) = oneshot::channel::<()>();
        let work = kova_platform::task::spawn(live::until_left(std::future::pending(), left));
        drop(leave);
        assert!(work.await.is_ok());
    }
}
