use std::{
    panic::Location,
    path::{Path, PathBuf},
    time::Duration,
};

use livekit::webrtc::session_description::SdpType;
use matrix_sdk::Client;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::{
    ACTION, TransferStage,
    actor::Message,
    flow::{self, Problem},
    hides_address,
    link::Link,
    signal::{EVENT_TYPE, Signal, Step},
};
use crate::{
    calls::{Note, Relays, ice_servers},
    device_messages::{self, Sender},
    personal_data::Outgoing,
    reports::report,
};

const DESCRIBING: Duration = Duration::from_secs(30);
pub(super) const NO_RELAY: &str = "Your homeserver has no relay, so Kova can't hide your IP address for this file. Turn off \"Hide my IP address\" for direct files in Settings, Privacy, or send the file in the chat.";
const PART_SUFFIX: &str = ".part";

#[derive(Clone)]
pub(super) enum Place {
    From(Outgoing),
    To(PathBuf),
}

pub(super) struct Run {
    pub client: Client,
    pub id: String,
    pub peer: Sender,
    pub place: Place,
    pub size: u64,
    pub relay: Note,
    pub steps: UnboundedReceiver<Step>,
    pub inbox: UnboundedSender<Message>,
}

impl Run {
    pub async fn start(mut self) {
        let result = match self.place.clone() {
            Place::From(file) => self.send(&file).await.map(|()| file.path().to_owned()),
            Place::To(path) => self.receive(&path).await.map(|()| path),
        };
        let stage = match result {
            Ok(path) => TransferStage::Finished { path },
            Err(problem) => {
                self.signal(Step::End).await;
                report(
                    "send a file directly",
                    format!("{problem:?}"),
                    sentence(problem),
                    Location::caller(),
                );
                TransferStage::Failed(sentence(problem).into())
            }
        };
        let _ = self.inbox.send(Message::Stage(self.id, stage));
    }

    async fn send(&mut self, file: &Outgoing) -> Result<(), Problem> {
        let mut relays = self.relays().await;
        relays.borrow(self.relay.clone());
        let mut link = Link::new(&relays)?;
        let mut offer = link.call().await?;
        offer.relay = relays.note(&self.relay);
        self.signal(Step::Call(offer)).await;
        let Step::Answer(answer) = self.step().await? else {
            return Err(Problem::NoConnection);
        };
        link.accept(&answer, SdpType::Answer).await?;
        let pipe = link.open().await?;
        flow::send(pipe, file, self.progress()).await
    }

    async fn receive(&mut self, path: &Path) -> Result<(), Problem> {
        let mut relays = self.relays().await;
        if !relays.can_hide() {
            return Err(Problem::NoRelay);
        }
        let relay = relays.note(&self.relay);
        self.signal(Step::Accept { relay }).await;
        let Step::Call(offer) = self.step().await? else {
            return Err(Problem::NoConnection);
        };
        relays.borrow(offer.relay.clone());
        let mut link = Link::new(&relays)?;
        let answer = link.answer(&offer).await?;
        self.signal(Step::Answer(answer)).await;
        let pipe = link.open().await?;
        let part = part_path(path);
        flow::receive(pipe, &part, path, self.size, self.progress()).await
    }

    async fn relays(&self) -> Relays {
        Relays::new(ice_servers(&self.client).await, true, hides_address())
    }

    async fn step(&mut self) -> Result<Step, Problem> {
        kova_platform::time::timeout(DESCRIBING, self.steps.recv())
            .await
            .ok()
            .flatten()
            .ok_or(Problem::NoConnection)
    }

    fn progress(&self) -> impl Fn(u64) + Send + use<> {
        let (inbox, id) = (self.inbox.clone(), self.id.clone());
        move |done| {
            let _ = inbox.send(Message::Stage(id.clone(), TransferStage::Running { done }));
        }
    }

    async fn signal(&self, step: Step) {
        let signal = Signal {
            id: self.id.clone(),
            step,
        };
        let devices = vec![self.peer.device_id.clone()];
        let _ = device_messages::send(
            &self.client,
            EVENT_TYPE,
            &self.peer.user_id,
            devices,
            &signal,
            ACTION,
        )
        .await;
    }
}

pub(super) fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(PART_SUFFIX);
    path.with_file_name(name)
}

fn sentence(problem: Problem) -> &'static str {
    match problem {
        Problem::NoConnection => {
            "Couldn't connect the two devices. Send the file in the chat instead."
        }
        Problem::NoRelay => NO_RELAY,
        Problem::Lost => "The connection was lost. Send the file again.",
        Problem::Damaged => "The file arrived damaged and was deleted. Send it again.",
        Problem::CantRead => "Couldn't read the file.",
        Problem::CantWrite => "Couldn't save the file. Check your disk space.",
        Problem::Changed => "The file changed after it was offered. Send it again.",
    }
}
