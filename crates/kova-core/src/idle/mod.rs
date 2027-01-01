#[cfg(any(target_os = "windows", target_os = "macos"))]
mod input;
#[cfg(target_os = "linux")]
mod mutter;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

use std::sync::OnceLock;
#[cfg(not(feature = "mobile"))]
use std::time::Duration;

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use tokio::runtime::Handle;
use tokio::sync::watch::{self, Receiver, Sender};

#[cfg(not(feature = "mobile"))]
const PAUSED: usize = 0;
const AWAY: usize = 1;
const WITHOUT_A_MONITOR: [bool; 2] = [true, false];
#[cfg(not(feature = "mobile"))]
const IDLE_AFTER: [Duration; 2] = [Duration::from_mins(2), Duration::from_mins(10)];

type Levels = [Sender<bool>; 2];

static LEVELS: OnceLock<Levels> = OnceLock::new();

#[cfg(not(feature = "mobile"))]
pub(crate) fn watch_paused() -> Receiver<bool> {
    levels()[PAUSED].subscribe()
}

pub(crate) fn watch_away() -> Receiver<bool> {
    levels()[AWAY].subscribe()
}

fn levels() -> &'static Levels {
    LEVELS.get_or_init(|| {
        let levels = WITHOUT_A_MONITOR.map(|idle| watch::channel(idle).0);
        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        std::thread::spawn({
            let levels = levels.clone();
            let runtime = Handle::current();
            move || {
                run(&levels, &runtime);
                for (level, idle) in levels.iter().zip(WITHOUT_A_MONITOR) {
                    set(level, idle);
                }
            }
        });
        #[cfg(target_family = "wasm")]
        for (level, after) in levels.iter().zip(IDLE_AFTER) {
            let level = level.clone();
            kova_platform::page::watch_idle(after, move |idle| {
                level.send_replace(idle);
            });
        }
        levels
    })
}

#[cfg(target_os = "linux")]
fn run(levels: &Levels, runtime: &Handle) {
    match wayland_client::Connection::connect_to_env() {
        Ok(connection) => {
            if wayland::run(&connection, levels.clone()).is_err() {
                let _ = runtime.block_on(mutter::run(levels));
            }
        }
        Err(_) => {
            let _ = x11::run(levels);
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn run(levels: &Levels, _: &Handle) {
    input::run(levels);
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
fn set(level: &Sender<bool>, idle: bool) {
    level.send_if_modified(|current| std::mem::replace(current, idle) != idle);
}

#[cfg(target_os = "linux")]
fn set_all(levels: &Levels, idle: bool) {
    for level in levels {
        set(level, idle);
    }
}
