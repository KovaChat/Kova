use std::time::Duration;

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        sync::{self, ConnectionExt, CreateAlarmAux, Int64, TESTTYPE, VALUETYPE},
    },
};

use super::{IDLE_AFTER, Levels, set, set_all};

const IDLE_COUNTER: &[u8] = b"IDLETIME";
const SYNC_VERSION: (u8, u8) = (3, 1);

pub fn run(levels: &Levels) -> Option<()> {
    let (connection, _) = x11rb::connect(None).ok()?;
    connection
        .sync_initialize(SYNC_VERSION.0, SYNC_VERSION.1)
        .ok()?
        .reply()
        .ok()?;
    let counters = connection
        .sync_list_system_counters()
        .ok()?
        .reply()
        .ok()?
        .counters;
    let idle = counters
        .into_iter()
        .find(|counter| counter.name == IDLE_COUNTER)?;
    let mut alarms = Vec::new();
    for (level, after) in levels.iter().zip(IDLE_AFTER) {
        for (test, is_idle) in [
            (TESTTYPE::POSITIVE_TRANSITION, true),
            (TESTTYPE::NEGATIVE_TRANSITION, false),
        ] {
            alarms.push((
                alarm(&connection, idle.counter, test, after)?,
                level,
                is_idle,
            ));
        }
    }
    set_all(levels, false);
    loop {
        if let Event::SyncAlarmNotify(notify) = connection.wait_for_event().ok()? {
            for (_, level, is_idle) in alarms.iter().filter(|(id, ..)| *id == notify.alarm) {
                set(level, *is_idle);
            }
        }
    }
}

fn alarm(
    connection: &impl Connection,
    counter: sync::Counter,
    test: TESTTYPE,
    after: Duration,
) -> Option<sync::Alarm> {
    let id = connection.generate_id().ok()?;
    let settings = CreateAlarmAux::new()
        .counter(counter)
        .value_type(VALUETYPE::ABSOLUTE)
        .value(Int64 {
            hi: 0,
            lo: after.as_millis() as u32,
        })
        .test_type(test)
        .delta(Int64 { hi: 0, lo: 0 })
        .events(1);
    connection
        .sync_create_alarm(id, &settings)
        .ok()?
        .check()
        .ok()?;
    Some(id)
}
