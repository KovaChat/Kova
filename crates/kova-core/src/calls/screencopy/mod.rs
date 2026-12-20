mod events;
mod pixels;

use std::{
    fs::{self, File, OpenOptions},
    io,
    os::{fd::AsFd, unix::fs::FileExt},
    sync::{Arc, atomic::Ordering},
    thread,
    time::Instant,
};

use livekit::webrtc::prelude::{I420Buffer, VideoFrame, VideoRotation};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::{
    Connection, EventQueue, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_buffer::WlBuffer, wl_output::WlOutput, wl_shm, wl_shm::WlShm},
};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;

use super::{
    local_video::Capture,
    screen::{ScreenParams, scaled_i420},
    share::ShareSource,
};

use events::{Phase, State};
use pixels::readable;

const RESEND_AFTER: Timespec = Timespec {
    tv_sec: 1,
    tv_nsec: 0,
};
const SHARED_FILE: &str = "kova-screen";

#[derive(Clone, Copy, PartialEq, Eq)]
struct Layout {
    format: wl_shm::Format,
    width: u32,
    height: u32,
    stride: u32,
}

impl Layout {
    fn size(self) -> usize {
        self.stride as usize * self.height as usize
    }
}

struct Shared {
    layout: Layout,
    file: File,
    buffer: WlBuffer,
    bytes: Vec<u8>,
    expanded: Vec<u8>,
}

pub(super) fn outputs() -> Vec<ShareSource> {
    connect()
        .map(|(_, _, state, _)| state.into_sources())
        .unwrap_or_default()
}

pub(super) fn run(mut capture: Capture, source: &ShareSource, params: &Arc<ScreenParams>) {
    if let Err(error) = record(&capture, source, params) {
        capture.failed(&error);
    }
}

type Connected = (
    Connection,
    EventQueue<State>,
    State,
    ZwlrScreencopyManagerV1,
);

fn connect() -> io::Result<Connected> {
    let connection = Connection::connect_to_env().map_err(io::Error::other)?;
    let (globals, mut queue) =
        registry_queue_init::<State>(&connection).map_err(io::Error::other)?;
    let handle = queue.handle();
    let manager: ZwlrScreencopyManagerV1 =
        globals.bind(&handle, 3..=3, ()).map_err(io::Error::other)?;
    let mut state = State::default();
    for global in globals.contents().clone_list() {
        if global.interface == "wl_output" && global.version >= 4 {
            let output: WlOutput = globals
                .registry()
                .bind(global.name, 4, &handle, global.name);
            state.add_output(global.name, output);
        }
    }
    state.shm = globals.bind::<WlShm, _, _>(&handle, 1..=1, ()).ok();
    queue.roundtrip(&mut state).map_err(io::Error::other)?;
    Ok((connection, queue, state, manager))
}

fn record(capture: &Capture, source: &ShareSource, params: &ScreenParams) -> io::Result<()> {
    let (_connection, mut queue, mut state, manager) = connect()?;
    let handle = queue.handle();
    let output = state
        .output(source.id)
        .ok_or_else(|| io::Error::other("the screen is no longer connected"))?;
    let mut shared: Option<Shared> = None;
    let mut last: Option<VideoFrame<I420Buffer>> = None;
    while capture.running.load(Ordering::Acquire) {
        let started = Instant::now();
        state.phase = Phase::Waiting;
        state.layout = None;
        let frame = manager.capture_output(1, &output, &handle, ());
        loop {
            match state.phase {
                Phase::Waiting => {}
                Phase::Described => {
                    let layout = state
                        .layout
                        .ok_or_else(|| io::Error::other("the screen offers no shared memory"))?;
                    if shared.as_ref().is_none_or(|shared| shared.layout != layout) {
                        shared = Some(Shared::new(&state, layout, &handle)?);
                    }
                    let buffer = &shared.as_ref().expect("the buffer was just made").buffer;
                    if last.is_some() {
                        frame.copy_with_damage(buffer);
                    } else {
                        frame.copy(buffer);
                    }
                    state.phase = Phase::Waiting;
                }
                Phase::Ready | Phase::Failed => break,
            }
            if !dispatch(&mut queue, &mut state)? {
                if !capture.running.load(Ordering::Acquire) {
                    break;
                }
                if let Some(last) = &last {
                    capture.send_frame(last);
                }
            }
        }
        if state.phase == Phase::Failed {
            return Err(io::Error::other("the screen can no longer be captured"));
        }
        if state.phase == Phase::Ready
            && let Some(shared) = &mut shared
        {
            let buffer = shared.read(state.inverted, params.target_height())?;
            let frame = VideoFrame::new(VideoRotation::VideoRotation0, buffer);
            capture.send_frame(&frame);
            last = Some(frame);
        }
        frame.destroy();
        thread::sleep(params.interval().saturating_sub(started.elapsed()));
    }
    Ok(())
}

fn dispatch(queue: &mut EventQueue<State>, state: &mut State) -> io::Result<bool> {
    if queue.dispatch_pending(state).map_err(io::Error::other)? > 0 {
        return Ok(true);
    }
    queue.flush().map_err(io::Error::other)?;
    let Some(guard) = queue.prepare_read() else {
        return Ok(true);
    };
    let ready = {
        let descriptor = guard.connection_fd();
        let mut descriptors = [PollFd::new(&descriptor, PollFlags::IN)];
        poll(&mut descriptors, Some(&RESEND_AFTER))?
    };
    if ready == 0 {
        return Ok(false);
    }
    guard.read().map_err(io::Error::other)?;
    queue.dispatch_pending(state).map_err(io::Error::other)?;
    Ok(true)
}

impl Shared {
    fn new(state: &State, layout: Layout, handle: &QueueHandle<State>) -> io::Result<Self> {
        let shm = state
            .shm
            .as_ref()
            .ok_or_else(|| io::Error::other("the compositor has no shared memory"))?;
        let file = shared_file(layout.size())?;
        let pool = shm.create_pool(file.as_fd(), layout.size() as i32, handle, ());
        let buffer = pool.create_buffer(
            0,
            layout.width as i32,
            layout.height as i32,
            layout.stride as i32,
            layout.format,
            handle,
            (),
        );
        pool.destroy();
        Ok(Self {
            layout,
            file,
            buffer,
            bytes: vec![0; layout.size()],
            expanded: Vec::new(),
        })
    }

    fn read(&mut self, inverted: bool, target_height: Option<u32>) -> io::Result<I420Buffer> {
        let layout = self.layout;
        if inverted {
            let mut offset = layout.size() as u64;
            for row in self.bytes.chunks_exact_mut(layout.stride as usize) {
                offset -= u64::from(layout.stride);
                self.file.read_exact_at(row, offset)?;
            }
        } else {
            self.file.read_exact_at(&mut self.bytes, 0)?;
        }
        let pixels = readable(layout, &mut self.bytes, &mut self.expanded)?;
        Ok(scaled_i420(
            pixels.to_i420,
            pixels.bytes,
            pixels.stride,
            layout.width as i32,
            layout.height as i32,
            target_height,
        ))
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

fn shared_file(size: usize) -> io::Result<File> {
    let directory = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
    let path = directory.join(format!(
        "{SHARED_FILE}-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)?;
    fs::remove_file(&path)?;
    file.set_len(size as u64)?;
    Ok(file)
}
