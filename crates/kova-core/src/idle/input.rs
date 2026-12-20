use std::{thread, time::Duration};

use super::{IDLE_AFTER, Levels, set};

const RETURN_CHECK: Duration = Duration::from_secs(5);

pub fn run(levels: &Levels) {
    while let Some(idle) = since_last_input() {
        let mut wait = None;
        for (level, after) in levels.iter().zip(IDLE_AFTER) {
            set(level, idle >= after);
            wait = wait.or(after.checked_sub(idle));
        }
        thread::sleep(wait.unwrap_or_default().max(RETURN_CHECK));
    }
}

#[cfg(target_os = "windows")]
fn since_last_input() -> Option<Duration> {
    let last = winsafe::GetLastInputInfo().ok()?.dwTime;
    let now = winsafe::GetTickCount64() as u32;
    Some(Duration::from_millis(now.wrapping_sub(last).into()))
}

#[cfg(target_os = "macos")]
fn since_last_input() -> Option<Duration> {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

    const ANY_INPUT: CGEventType = CGEventType(u32::MAX);

    let seconds = CGEventSource::seconds_since_last_event_type(
        CGEventSourceStateID::CombinedSessionState,
        ANY_INPUT,
    );
    Duration::try_from_secs_f64(seconds).ok()
}
