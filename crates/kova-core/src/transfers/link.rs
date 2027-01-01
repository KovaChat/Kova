use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use livekit::webrtc::{
    data_channel::{DataBuffer, DataChannel, DataChannelInit, DataChannelState},
    ice_candidate::IceCandidate,
    peer_connection::{
        AnswerOptions, IceGatheringState, OfferOptions, PeerConnection, PeerConnectionState,
    },
    peer_connection_factory::{
        ContinualGatheringPolicy, IceTransportsType, PeerConnectionFactory, RtcConfiguration,
    },
    session_description::{SdpType, SessionDescription},
};
use tokio::sync::{
    mpsc::{self, UnboundedReceiver, UnboundedSender},
    watch,
};

use super::{
    flow::{Packet, Pipe, Problem, Queue},
    signal::Description,
};
use crate::calls::{Note, Relays};

const LABEL: &str = "file";
const ONLY_MID: &str = "0";
const ONLY_LINE: i32 = 0;
const MOST_CANDIDATES: usize = 64;
const GATHERING: Duration = Duration::from_secs(8);
const CONNECTING: Duration = Duration::from_secs(30);

pub(super) struct Link {
    connection: PeerConnection,
    _factory: PeerConnectionFactory,
    gathered: watch::Receiver<bool>,
    candidates: UnboundedReceiver<String>,
    lost: Arc<AtomicBool>,
    incoming: UnboundedSender<Packet>,
    queue: Queue,
    opened: UnboundedSender<DataChannel>,
    channels: UnboundedReceiver<DataChannel>,
    packets: UnboundedReceiver<Packet>,
}

impl Link {
    pub fn new(relays: &Relays) -> Result<Self, Problem> {
        if !relays.can_hide() {
            return Err(Problem::NoRelay);
        }
        let mut configuration = RtcConfiguration::default();
        configuration.ice_servers = relays.servers().to_vec();
        if relays.hides() {
            configuration.ice_transport_type = IceTransportsType::Relay;
        }
        Self::with(configuration)
    }

    fn with(mut configuration: RtcConfiguration) -> Result<Self, Problem> {
        configuration.continual_gathering_policy = ContinualGatheringPolicy::GatherOnce;
        let factory = PeerConnectionFactory::default();
        let connection = factory
            .create_peer_connection(configuration)
            .map_err(|_| Problem::NoConnection)?;
        let (done, gathered) = watch::channel(false);
        connection.on_ice_gathering_state_change(Some(Box::new(move |state| {
            if state == IceGatheringState::Complete {
                done.send_replace(true);
            }
        })));
        let (found, candidates) = mpsc::unbounded_channel();
        connection.on_ice_candidate(Some(Box::new(move |candidate| {
            let _ = found.send(candidate.candidate());
        })));
        let (incoming, packets) = mpsc::unbounded_channel();
        let lost = Arc::new(AtomicBool::new(false));
        let (flag, ended) = (lost.clone(), incoming.clone());
        connection.on_connection_state_change(Some(Box::new(move |state| {
            if matches!(
                state,
                PeerConnectionState::Failed | PeerConnectionState::Closed
            ) {
                flag.store(true, Ordering::Release);
                let _ = ended.send(Packet::Closed);
            }
        })));
        let (opened, channels) = mpsc::unbounded_channel();
        Ok(Self {
            connection,
            _factory: factory,
            gathered,
            candidates,
            lost,
            incoming,
            queue: Queue::default(),
            opened,
            channels,
            packets,
        })
    }

    pub async fn call(&mut self) -> Result<Description, Problem> {
        let channel = self
            .connection
            .create_data_channel(LABEL, DataChannelInit::default())
            .map_err(|_| Problem::NoConnection)?;
        follow(
            &channel,
            self.incoming.clone(),
            self.queue.clone(),
            self.opened.clone(),
        );
        let offer = self
            .connection
            .create_offer(OfferOptions::default())
            .await
            .map_err(|_| Problem::NoConnection)?;
        self.describe(offer).await
    }

    pub async fn answer(&mut self, description: &Description) -> Result<Description, Problem> {
        let (incoming, queue, opened) = (
            self.incoming.clone(),
            self.queue.clone(),
            self.opened.clone(),
        );
        self.connection
            .on_data_channel(Some(Box::new(move |channel| {
                follow(&channel, incoming.clone(), queue.clone(), opened.clone());
            })));
        self.accept(description, SdpType::Offer).await?;
        let answer = self
            .connection
            .create_answer(AnswerOptions::default())
            .await
            .map_err(|_| Problem::NoConnection)?;
        self.describe(answer).await
    }

    pub async fn accept(&self, description: &Description, kind: SdpType) -> Result<(), Problem> {
        let parsed =
            SessionDescription::parse(&description.sdp, kind).map_err(|_| Problem::NoConnection)?;
        self.connection
            .set_remote_description(parsed)
            .await
            .map_err(|_| Problem::NoConnection)?;
        for candidate in description.candidates.iter().take(MOST_CANDIDATES) {
            if let Ok(candidate) = IceCandidate::parse(ONLY_MID, ONLY_LINE, candidate) {
                let _ = self.connection.add_ice_candidate(candidate).await;
            }
        }
        Ok(())
    }

    async fn describe(&mut self, description: SessionDescription) -> Result<Description, Problem> {
        let sdp = description.to_string();
        self.connection
            .set_local_description(description)
            .await
            .map_err(|_| Problem::NoConnection)?;
        let _ = kova_platform::time::timeout(GATHERING, self.gathered.wait_for(|done| *done)).await;
        let mut candidates = Vec::new();
        while let Ok(candidate) = self.candidates.try_recv() {
            candidates.push(candidate);
        }
        Ok(Description {
            sdp,
            candidates,
            relay: Note::default(),
        })
    }

    pub async fn open(&mut self) -> Result<Pipe, Problem> {
        let channel = kova_platform::time::timeout(CONNECTING, self.channels.recv())
            .await
            .ok()
            .flatten()
            .filter(|_| !self.lost.load(Ordering::Acquire))
            .ok_or(Problem::NoConnection)?;
        let packets = std::mem::replace(&mut self.packets, mpsc::unbounded_channel().1);
        Ok(Pipe::new(
            move |data, binary| channel.send(data, binary).is_ok(),
            packets,
            self.queue.clone(),
        ))
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.connection.close();
    }
}

fn follow(
    channel: &DataChannel,
    incoming: UnboundedSender<Packet>,
    queue: Queue,
    opened: UnboundedSender<DataChannel>,
) {
    let packets = incoming.clone();
    channel.on_message(Some(Box::new(move |DataBuffer { data, binary }| {
        let _ = packets.send(queue.packet(data, binary));
    })));
    let open = channel.clone();
    let mut announced = false;
    let mut announce = move |state| match state {
        DataChannelState::Open if !std::mem::replace(&mut announced, true) => {
            let _ = opened.send(open.clone());
        }
        DataChannelState::Closed => {
            let _ = incoming.send(Packet::Closed);
        }
        _ => {}
    };
    announce(channel.state());
    channel.on_state_change(Some(Box::new(announce)));
}

#[cfg(test)]
mod tests {
    use super::{super::flow, *};
    use crate::personal_data::Outgoing;

    #[tokio::test]
    async fn a_hidden_address_without_an_own_relay_never_shows() {
        assert!(matches!(
            Link::new(&Relays::new(Vec::new(), true, true)),
            Err(Problem::NoRelay)
        ));
        let mut configuration = RtcConfiguration::default();
        configuration.ice_transport_type = IceTransportsType::Relay;
        let offer = Link::with(configuration).unwrap().call().await.unwrap();
        assert!(offer.candidates.is_empty() && !offer.sdp.contains("a=candidate"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_file_crosses_a_real_connection() {
        let folder = std::env::temp_dir().join(format!("kova-link-{}", std::process::id()));
        kova_platform::fs::create_dir_all(&folder).unwrap();
        let (from, part, to) = (folder.join("a"), folder.join("b.part"), folder.join("b"));
        let bytes = vec![7; 20 * 1024 * 1024];
        kova_platform::fs::write(&from, &bytes).unwrap();
        let size = bytes.len() as u64;
        let mut sender = Link::with(RtcConfiguration::default()).unwrap();
        let mut receiver = Link::with(RtcConfiguration::default()).unwrap();
        let offer = sender.call().await.unwrap();
        let answer = receiver.answer(&offer).await.unwrap();
        sender.accept(&answer, SdpType::Answer).await.unwrap();
        let outgoing = Outgoing::new(from, "send", None).await.unwrap();
        let sending = async {
            let pipe = sender.open().await?;
            let sent = flow::send(pipe, &outgoing, |_| {}).await;
            drop(sender);
            sent
        };
        let receiving = async {
            let pipe = receiver.open().await?;
            flow::receive(pipe, &part, &to, size, |_| {}).await
        };
        let (sent, received) = tokio::join!(sending, receiving);
        assert_eq!((sent, received), (Ok(()), Ok(())));
        assert!(kova_platform::fs::read(&to).unwrap() == bytes);
        kova_platform::fs::remove_dir_all(folder).unwrap();
    }
}
