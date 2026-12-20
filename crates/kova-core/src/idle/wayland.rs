use std::io;

use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_seat::WlSeat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

use super::{IDLE_AFTER, Levels, set, set_all};

struct State {
    levels: Levels,
}

pub fn run(connection: &Connection, levels: Levels) -> io::Result<()> {
    let (globals, mut queue) =
        registry_queue_init::<State>(connection).map_err(io::Error::other)?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).map_err(io::Error::other)?;
    let notifier: ExtIdleNotifierV1 = globals.bind(&handle, 1..=1, ()).map_err(io::Error::other)?;
    for (level, after) in IDLE_AFTER.iter().enumerate() {
        notifier.get_idle_notification(after.as_millis() as u32, &seat, &handle, level);
    }
    set_all(&levels, false);
    let mut state = State { levels };
    loop {
        queue
            .blocking_dispatch(&mut state)
            .map_err(io::Error::other)?;
    }
}

impl Dispatch<ExtIdleNotificationV1, usize> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: Event,
        level: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::Idled => set(&state.levels[*level], true),
            Event::Resumed => set(&state.levels[*level], false),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ExtIdleNotifierV1);
