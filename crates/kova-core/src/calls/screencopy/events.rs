use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum, delegate_noop,
    globals::GlobalListContents,
    protocol::{
        wl_buffer::WlBuffer,
        wl_output::{self, WlOutput},
        wl_registry::{self, WlRegistry},
        wl_shm::WlShm,
        wl_shm_pool::WlShmPool,
    },
};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1::{self, Flags, ZwlrScreencopyFrameV1},
    zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
};

use super::Layout;
use crate::calls::share::ShareSource;
use crate::one_line::name_or;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Waiting,
    Described,
    Ready,
    Failed,
}

struct Output {
    id: u32,
    proxy: WlOutput,
    name: String,
    description: String,
}

#[derive(Default)]
pub(super) struct State {
    pub phase: Phase,
    pub layout: Option<Layout>,
    pub inverted: bool,
    pub shm: Option<WlShm>,
    outputs: Vec<Output>,
}

impl State {
    pub fn add_output(&mut self, id: u32, proxy: WlOutput) {
        self.outputs.push(Output {
            id,
            proxy,
            name: String::new(),
            description: String::new(),
        });
    }

    pub fn output(&self, id: u64) -> Option<WlOutput> {
        self.outputs
            .iter()
            .find(|output| u64::from(output.id) == id)
            .map(|output| output.proxy.clone())
    }

    pub fn into_sources(self) -> Vec<ShareSource> {
        self.outputs
            .into_iter()
            .map(|output| ShareSource {
                id: output.id.into(),
                title: name_or(&output.description, &output.name),
                window: false,
            })
            .collect()
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = state.outputs.iter_mut().find(|output| output.id == *id) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => output.name = name,
            wl_output::Event::Description { description } => output.description = description,
            _ => {}
        }
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_screencopy_frame_v1::Event;

        match event {
            Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => {
                state.layout = Some(Layout {
                    format,
                    width,
                    height,
                    stride,
                });
            }
            Event::BufferDone => state.phase = Phase::Described,
            Event::Flags {
                flags: WEnum::Value(flags),
            } => state.inverted = flags.contains(Flags::YInvert),
            Event::Ready { .. } => state.phase = Phase::Ready,
            Event::Failed => state.phase = Phase::Failed,
            _ => {}
        }
    }
}

delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: ignore ZwlrScreencopyManagerV1);
