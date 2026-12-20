use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use libpulse_binding::{
    callbacks::ListResult,
    context::{self, Context, introspect::SinkInputInfo},
    def::BufferAttr,
    mainloop::standard::{IterateResult, Mainloop},
    operation::{self, Operation},
    proplist::properties,
    sample::{Format, Spec},
    stream::{self, PeekResult, Stream},
};
use tokio::sync::oneshot;

use super::{
    ACTION, AudioApp, CHANNELS, Chunker, NativeAudioSource, SAMPLE_RATE, ShareAudio, TRACK_NAME,
    system,
};
use crate::Error;
use crate::one_line;

const CLIENT_NAME: &str = "Kova screen audio";
const FRAGMENT_BYTES: u32 = 3840;

pub(super) fn failed(error: &dyn std::fmt::Display) -> Error {
    Error::text(ACTION, error)
}

pub(super) fn connect() -> Result<(Mainloop, Context), Error> {
    let mut mainloop = Mainloop::new().ok_or_else(|| failed(&"no PulseAudio main loop"))?;
    let mut context =
        Context::new(&mainloop, CLIENT_NAME).ok_or_else(|| failed(&"no PulseAudio context"))?;
    context
        .connect(None, context::FlagSet::NOFLAGS, None)
        .map_err(|error| failed(&error))?;
    loop {
        iterate(&mut mainloop)?;
        match context.get_state() {
            context::State::Ready => return Ok((mainloop, context)),
            context::State::Failed | context::State::Terminated => {
                return Err(failed(&"could not reach the sound server"));
            }
            _ => {}
        }
    }
}

fn iterate(mainloop: &mut Mainloop) -> Result<(), Error> {
    match mainloop.iterate(true) {
        IterateResult::Success(_) => Ok(()),
        IterateResult::Quit(_) => Err(failed(&"the sound server main loop quit")),
        IterateResult::Err(error) => Err(failed(&error)),
    }
}

fn wait<T: ?Sized>(mainloop: &mut Mainloop, operation: Operation<T>) -> Result<(), Error> {
    while operation.get_state() == operation::State::Running {
        iterate(mainloop)?;
    }
    Ok(())
}

pub(super) fn apps() -> Vec<AudioApp> {
    let Ok((mut mainloop, context)) = connect() else {
        return Vec::new();
    };
    let apps = Rc::new(RefCell::new(Vec::new()));
    let found = apps.clone();
    let operation = context
        .introspect()
        .get_sink_input_info_list(move |result| {
            if let ListResult::Item(info) = result
                && !is_own(info)
            {
                found.borrow_mut().push(AudioApp {
                    serial: info.index,
                    name: one_line(&app_name(info)).into(),
                });
            }
        });
    if wait(&mut mainloop, operation).is_err() {
        return Vec::new();
    }
    apps.take()
}

pub(super) fn is_own(info: &SinkInputInfo) -> bool {
    info.proplist
        .get_str(properties::APPLICATION_PROCESS_ID)
        .is_some_and(|process| process == std::process::id().to_string())
}

fn app_name(info: &SinkInputInfo) -> String {
    info.proplist
        .get_str(properties::APPLICATION_NAME)
        .or_else(|| info.name.as_ref().map(|name| name.to_string()))
        .unwrap_or_default()
}

pub(super) fn run(
    target: ShareAudio,
    source: NativeAudioSource,
    running: Arc<AtomicBool>,
    ready: oneshot::Sender<Result<(), Error>>,
) {
    let chunker = Chunker::new(source);
    let app = match target {
        ShareAudio::App(app) => app,
        ShareAudio::System => return system::run(chunker, &running, ready),
        ShareAudio::Off => {
            let _ = ready.send(Err(failed(&"no audio source was chosen")));
            return;
        }
    };
    match open(app) {
        Ok(opened) => {
            let _ = ready.send(Ok(()));
            record(opened, chunker, &running);
        }
        Err(error) => {
            let _ = ready.send(Err(error));
        }
    }
}

fn record(
    (mut mainloop, mut context, mut stream): (Mainloop, Context, Stream),
    mut chunker: Chunker,
    running: &AtomicBool,
) {
    while running.load(Ordering::Acquire) && iterate(&mut mainloop).is_ok() {
        drain(&mut stream, |bytes| chunker.push(bytes));
    }
    let _ = stream.disconnect();
    context.disconnect();
}

pub(super) fn drain(stream: &mut Stream, mut take: impl FnMut(&[u8])) {
    loop {
        match stream.peek() {
            Ok(PeekResult::Data(bytes)) => take(bytes),
            Ok(PeekResult::Hole(_)) => {}
            Ok(PeekResult::Empty) | Err(_) => return,
        }
        if stream.discard().is_err() {
            return;
        }
    }
}

fn open(app: u32) -> Result<(Mainloop, Context, Stream), Error> {
    let (mut mainloop, mut context) = connect()?;
    let stream = monitor(&mut context, app)?;
    loop {
        iterate(&mut mainloop)?;
        match stream.get_state() {
            stream::State::Ready => return Ok((mainloop, context, stream)),
            stream::State::Failed | stream::State::Terminated => {
                return Err(failed(&"the audio stream could not start"));
            }
            _ => {}
        }
    }
}

pub(super) fn monitor(context: &mut Context, app: u32) -> Result<Stream, Error> {
    let spec = Spec {
        format: Format::S16le,
        rate: SAMPLE_RATE,
        channels: CHANNELS as u8,
    };
    let mut stream = Stream::new(context, TRACK_NAME, &spec, None)
        .ok_or_else(|| failed(&"could not create the audio stream"))?;
    stream
        .set_monitor_stream(app)
        .map_err(|error| failed(&error))?;
    let attributes = BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: FRAGMENT_BYTES,
    };
    stream
        .connect_record(None, Some(&attributes), stream::FlagSet::ADJUST_LATENCY)
        .map_err(|error| failed(&error))?;
    Ok(stream)
}
