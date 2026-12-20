use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use libpulse_binding::{
    callbacks::ListResult,
    context::{Context, subscribe::InterestMaskSet},
    mainloop::standard::Mainloop,
    stream::Stream,
    time::MicroSeconds,
};
use tokio::sync::oneshot;

use super::{
    Chunker,
    capture::{connect, drain, failed, is_own, monitor},
};
use crate::{
    Error,
    calls::audio::{CHUNK_SAMPLES, CHUNKS_PER_SECOND, mixer::Mixer},
};

const WAKE_INTERVAL: MicroSeconds = MicroSeconds(50_000);
const CHUNK_TIME: Duration = Duration::from_millis(1000 / CHUNKS_PER_SECOND as u64);
const MAX_LAG: Duration = Duration::from_millis(200);

type Apps = Rc<RefCell<Option<BTreeSet<u32>>>>;

struct System {
    context: Context,
    mixer: Mixer<u32>,
    streams: Vec<(u32, Stream)>,
    changed: Rc<Cell<bool>>,
    apps: Apps,
}

pub(super) fn run(
    mut chunker: Chunker,
    running: &AtomicBool,
    ready: oneshot::Sender<Result<(), Error>>,
) {
    let (mut mainloop, context) = match connect() {
        Ok(connected) => connected,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let _ = ready.send(Ok(()));
    let mut system = System::new(context);
    let mut next = Instant::now();
    while running.load(Ordering::Acquire) && wake(&mut mainloop).is_ok() {
        system.follow_apps();
        system.read();
        let now = Instant::now();
        if now.duration_since(next) > MAX_LAG {
            next = now;
        }
        while next <= now {
            next += CHUNK_TIME;
            system.send(&mut chunker);
        }
    }
    system.stop();
}

fn wake(mainloop: &mut Mainloop) -> Result<(), Error> {
    mainloop
        .prepare(Some(WAKE_INTERVAL))
        .and_then(|_| mainloop.poll())
        .and_then(|_| mainloop.dispatch())
        .map(drop)
        .map_err(|error| failed(&error))
}

impl System {
    fn new(mut context: Context) -> Self {
        let changed = Rc::new(Cell::new(true));
        let notify = changed.clone();
        context.set_subscribe_callback(Some(Box::new(move |_, _, _| notify.set(true))));
        context.subscribe(InterestMaskSet::SINK_INPUT, |_| {});
        Self {
            context,
            mixer: Mixer::default(),
            streams: Vec::new(),
            changed,
            apps: Apps::default(),
        }
    }

    fn follow_apps(&mut self) {
        if self.changed.replace(false) {
            self.list_apps();
        }
        let Some(apps) = self.apps.take() else {
            return;
        };
        let mixer = &self.mixer;
        self.streams.retain_mut(|(app, stream)| {
            let playing = apps.contains(app);
            if !playing {
                let _ = stream.disconnect();
                mixer.remove(app);
            }
            playing
        });
        for app in apps {
            if self.streams.iter().all(|(known, _)| *known != app)
                && let Ok(stream) = monitor(&mut self.context, app)
            {
                self.mixer.add(app);
                self.streams.push((app, stream));
            }
        }
    }

    fn list_apps(&self) {
        let apps = self.apps.clone();
        let mut found = BTreeSet::new();
        self.context
            .introspect()
            .get_sink_input_info_list(move |result| match result {
                ListResult::Item(info) => {
                    if !is_own(info) {
                        found.insert(info.index);
                    }
                }
                ListResult::End => *apps.borrow_mut() = Some(std::mem::take(&mut found)),
                ListResult::Error => {}
            });
    }

    fn read(&mut self) {
        for (app, stream) in &mut self.streams {
            let mixer = &self.mixer;
            drain(stream, |bytes| {
                let samples: Vec<i16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|sample| i16::from_le_bytes(*sample))
                    .collect();
                mixer.push(app, &samples);
            });
        }
    }

    fn send(&self, chunker: &mut Chunker) {
        let mut mixed = [0.0; CHUNK_SAMPLES];
        if self.mixer.mix(&mut mixed) {
            chunker.push_samples(mixed.iter().map(|sample| *sample as i16));
        }
    }

    fn stop(mut self) {
        for (_, stream) in &mut self.streams {
            let _ = stream.disconnect();
        }
        self.context.disconnect();
    }
}
