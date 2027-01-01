use js_sys::Function;
use wasm_bindgen::{JsCast, closure::Closure};

use super::{
    RtcError,
    audio_track::RtcAudioTrack,
    data_channel::{DataChannel, DataChannelInit},
    ice_candidate::IceCandidate,
    media_stream::MediaStream,
    media_stream_track::MediaStreamTrack,
    peer_connection_factory::RtcConfiguration,
    rtp_sender::RtpSender,
    session_description::{SdpType, SessionDescription},
    video_track::RtcVideoTrack,
};
use crate::{js, object::Object};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerConnectionState {
    New,
    Connecting,
    Connected,
    Disconnected,
    Failed,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IceGatheringState {
    New,
    Gathering,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalingState {
    Stable,
    HaveLocalOffer,
    HaveLocalPrAnswer,
    HaveRemoteOffer,
    HaveRemotePrAnswer,
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct OfferOptions {
    pub ice_restart: bool,
    pub offer_to_receive_audio: Option<bool>,
    pub offer_to_receive_video: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct AnswerOptions {}

#[derive(Clone, Debug)]
pub struct TrackEvent {
    pub streams: Vec<MediaStream>,
    pub track: MediaStreamTrack,
}

#[derive(Clone, Debug)]
pub struct PeerConnection(pub(crate) Object);

fn state_listener<S: 'static>(
    listener: Option<Box<dyn FnMut(S)>>,
    read: fn(&str) -> S,
) -> Option<Function> {
    listener.map(|mut listener| {
        Closure::<dyn FnMut(String)>::new(move |state: String| listener(read(&state)))
            .into_js_value()
            .unchecked_into()
    })
}

impl PeerConnection {
    fn id(&self) -> u32 {
        self.0.id()
    }

    pub fn set_configuration(&self, configuration: RtcConfiguration) -> Result<(), RtcError> {
        js::configure_peer(self.id(), &configuration.json()?).map_err(RtcError::from)
    }

    pub fn on_ice_candidate(&self, listener: Option<Box<dyn FnMut(IceCandidate)>>) {
        let listener = listener.map(|mut listener| {
            Closure::<dyn FnMut(String, String, i32)>::new(move |candidate, mid, line| {
                listener(IceCandidate {
                    mid,
                    line,
                    candidate,
                });
            })
            .into_js_value()
            .unchecked_into()
        });
        js::on_peer(self.id(), "candidate", listener);
    }

    pub fn on_track(&self, listener: Option<Box<dyn FnMut(TrackEvent)>>) {
        let listener = listener.map(|mut listener| {
            Closure::<dyn FnMut(String, u32, String)>::new(move |kind: String, track, stream| {
                let track = Object::new(track);
                listener(TrackEvent {
                    streams: vec![MediaStream(stream)],
                    track: if kind == "audio" {
                        MediaStreamTrack::Audio(RtcAudioTrack(track))
                    } else {
                        MediaStreamTrack::Video(RtcVideoTrack(track))
                    },
                });
            })
            .into_js_value()
            .unchecked_into()
        });
        js::on_peer(self.id(), "track", listener);
    }

    pub fn on_connection_state_change(
        &self,
        listener: Option<Box<dyn FnMut(PeerConnectionState)>>,
    ) {
        let listener = state_listener(listener, |name| match name {
            "new" => PeerConnectionState::New,
            "connecting" => PeerConnectionState::Connecting,
            "connected" => PeerConnectionState::Connected,
            "disconnected" => PeerConnectionState::Disconnected,
            "failed" => PeerConnectionState::Failed,
            _ => PeerConnectionState::Closed,
        });
        js::on_peer(self.id(), "connection", listener);
    }

    pub fn on_ice_gathering_state_change(
        &self,
        listener: Option<Box<dyn FnMut(IceGatheringState)>>,
    ) {
        let listener = state_listener(listener, |name| match name {
            "new" => IceGatheringState::New,
            "gathering" => IceGatheringState::Gathering,
            _ => IceGatheringState::Complete,
        });
        js::on_peer(self.id(), "gathering", listener);
    }

    pub fn on_data_channel(&self, listener: Option<Box<dyn FnMut(DataChannel)>>) {
        let listener = listener.map(|mut listener| {
            Closure::<dyn FnMut(u32)>::new(move |channel| {
                listener(DataChannel(Object::new(channel)));
            })
            .into_js_value()
            .unchecked_into()
        });
        js::on_peer(self.id(), "channel", listener);
    }

    pub fn signaling_state(&self) -> SignalingState {
        match js::signaling_state(self.id()).as_str() {
            "stable" => SignalingState::Stable,
            "have-local-offer" => SignalingState::HaveLocalOffer,
            "have-local-pranswer" => SignalingState::HaveLocalPrAnswer,
            "have-remote-offer" => SignalingState::HaveRemoteOffer,
            "have-remote-pranswer" => SignalingState::HaveRemotePrAnswer,
            _ => SignalingState::Closed,
        }
    }

    pub fn add_track(
        &self,
        track: MediaStreamTrack,
        streams: &[&str],
    ) -> Result<RtpSender, RtcError> {
        let (MediaStreamTrack::Audio(RtcAudioTrack(source))
        | MediaStreamTrack::Video(RtcVideoTrack(source))) = track;
        let stream = streams.first().copied().unwrap_or_default();
        let sender = js::add_source(self.id(), source.id(), stream)?;
        Ok(RtpSender(Object::new(sender)))
    }

    pub fn remove_track(&self, sender: RtpSender) -> Result<(), RtcError> {
        js::remove_sender(self.id(), sender.0.id()).map_err(RtcError::from)
    }

    pub async fn create_offer(
        &self,
        options: OfferOptions,
    ) -> Result<SessionDescription, RtcError> {
        self.create(SdpType::Offer, options.ice_restart).await
    }

    pub async fn create_answer(&self, _: AnswerOptions) -> Result<SessionDescription, RtcError> {
        self.create(SdpType::Answer, false).await
    }

    async fn create(&self, kind: SdpType, restart: bool) -> Result<SessionDescription, RtcError> {
        let sdp = js::create_description(self.id(), kind.name().to_owned(), restart)
            .await?
            .as_string()
            .unwrap_or_default();
        Ok(SessionDescription {
            kind,
            shown: js::with_own_names(self.id(), &sdp),
            sdp,
        })
    }

    pub async fn set_local_description(
        &self,
        description: SessionDescription,
    ) -> Result<(), RtcError> {
        self.describe(true, description).await
    }

    pub async fn set_remote_description(
        &self,
        description: SessionDescription,
    ) -> Result<(), RtcError> {
        self.describe(false, description).await
    }

    async fn describe(&self, local: bool, description: SessionDescription) -> Result<(), RtcError> {
        let kind = description.kind.name().to_owned();
        js::set_description(self.id(), local, kind, description.sdp).await?;
        Ok(())
    }

    pub async fn add_ice_candidate(&self, candidate: IceCandidate) -> Result<(), RtcError> {
        js::add_candidate(
            self.id(),
            candidate.mid,
            candidate.line,
            candidate.candidate,
        )
        .await?;
        Ok(())
    }

    pub fn create_data_channel(
        &self,
        label: &str,
        _: DataChannelInit,
    ) -> Result<DataChannel, RtcError> {
        let channel = js::create_channel(self.id(), label)?;
        Ok(DataChannel(Object::new(channel)))
    }

    pub fn close(&self) {
        js::close_peer(self.id());
    }
}
