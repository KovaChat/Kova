#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;
mod system;
#[cfg(any(target_os = "windows", test))]
mod windows;

use std::{
    fs, io,
    path::PathBuf,
    process,
    time::{SystemTime, UNIX_EPOCH},
};

use kova_core::{Client, Crash, report_crash, set_crash_reports};

#[cfg(target_os = "linux")]
use linux::ending;
#[cfg(target_os = "macos")]
use macos::ending;
pub use system::set_gpu;
#[cfg(target_os = "windows")]
use windows::ending;

const LAST_RUN: &str = "last-run";

struct Run {
    pid: u32,
    started: u64,
}

impl Run {
    fn parse(text: &str) -> Option<Self> {
        let (pid, started) = text.trim().split_once(' ')?;
        Some(Self {
            pid: pid.parse().ok()?,
            started: started.parse().ok()?,
        })
    }
}

pub fn allow(allowed: bool) {
    set_crash_reports(allowed);
    let Ok(path) = last_run() else {
        return;
    };
    if allowed && !cfg!(debug_assertions) {
        system::describe();
    } else {
        let _ = fs::remove_file(path);
    }
}

pub fn send_waiting(client: &Client, allowed: bool) {
    if cfg!(debug_assertions) || !allowed {
        return;
    }
    let sender = client.report_sender();
    std::thread::spawn(move || {
        if let Some(crash) = remember_run().ok().flatten().and_then(|run| ending(&run)) {
            report_crash(&crash);
        }
        sender.send();
    });
}

fn last_run() -> io::Result<PathBuf> {
    kova_core::data_directory()
        .map(|directory| directory.join(LAST_RUN))
        .map_err(io::Error::other)
}

fn remember_run() -> io::Result<Option<Run>> {
    let path = last_run()?;
    let before = fs::read_to_string(&path)
        .ok()
        .and_then(|text| Run::parse(&text))
        .filter(|run| run.pid != process::id());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    fs::write(path, format!("{} {}", process::id(), now.as_secs()))?;
    Ok(before)
}

fn native(reason: &str, frames: Vec<String>) -> Crash {
    Crash {
        kind: format!("native crash {reason}"),
        message: String::new(),
        frames,
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or_default()
}
