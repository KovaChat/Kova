use js_sys::Uint8Array;
use wasm_bindgen::{JsCast, closure::Closure};

use super::RtcError;
use crate::{js, object::Object};

type OnMessage = Box<dyn FnMut(DataBuffer)>;

#[derive(Clone, Debug, Default)]
pub struct DataChannelInit {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataChannelState {
    Connecting,
    Open,
    Closing,
    Closed,
}

impl DataChannelState {
    fn from_name(name: &str) -> Self {
        match name {
            "connecting" => Self::Connecting,
            "open" => Self::Open,
            "closing" => Self::Closing,
            _ => Self::Closed,
        }
    }
}

pub struct DataBuffer<'a> {
    pub data: &'a [u8],
    pub binary: bool,
}

#[derive(Clone, Debug)]
pub struct DataChannel(pub(crate) Object);

impl DataChannel {
    pub fn state(&self) -> DataChannelState {
        DataChannelState::from_name(&js::channel_state(self.0.id()))
    }

    pub fn send(&self, data: &[u8], binary: bool) -> Result<(), RtcError> {
        js::send_on(self.0.id(), data, binary).map_err(RtcError::from)
    }

    pub fn on_message(&self, listener: Option<OnMessage>) {
        let listener = listener.map(|mut listener| {
            Closure::<dyn FnMut(Uint8Array, bool)>::new(move |data: Uint8Array, binary| {
                listener(DataBuffer {
                    data: &data.to_vec(),
                    binary,
                });
            })
            .into_js_value()
            .unchecked_into()
        });
        js::on_channel(self.0.id(), "message", listener);
    }

    pub fn on_state_change(&self, listener: Option<Box<dyn FnMut(DataChannelState)>>) {
        let listener = listener.map(|mut listener| {
            Closure::<dyn FnMut(String)>::new(move |state: String| {
                listener(DataChannelState::from_name(&state));
            })
            .into_js_value()
            .unchecked_into()
        });
        js::on_channel(self.0.id(), "state", listener);
    }
}
