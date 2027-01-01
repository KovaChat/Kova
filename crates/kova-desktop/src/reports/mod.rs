#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(not(target_family = "wasm"))]
mod run;
mod system;
#[cfg(any(target_os = "windows", test))]
mod windows;

use std::{io, path::PathBuf};

use kova_core::{Client, set_crash_reports};
use kova_platform::fs;

#[cfg(target_os = "linux")]
use linux::ending;
#[cfg(target_os = "macos")]
use macos::ending;
#[cfg(not(target_family = "wasm"))]
use run::{Run, file_name, native, remember_run};
pub use system::set_gpu;
#[cfg(target_os = "windows")]
use windows::ending;

const LAST_RUN: &str = "last-run";

pub fn allow(allowed: bool) {
    set_crash_reports(allowed);
    #[cfg(target_family = "wasm")]
    kova_platform::page::keep_crashes(allowed);
    let Ok(path) = last_run() else {
        return;
    };
    if allowed && !cfg!(debug_assertions) {
        system::describe();
    } else {
        let _ = fs::remove_file(path);
    }
}

#[cfg(target_family = "wasm")]
pub fn send_waiting(client: &Client, allowed: bool) {
    if let Some(crash) = kova_platform::page::take_crash() {
        kova_core::report_crash(&kova_core::Crash {
            kind: format!("browser crash {}", crash.kind),
            message: crash.message,
            frames: crash.frames,
        });
    }
    if !cfg!(debug_assertions) && allowed {
        client.report_sender().send();
    }
}

#[cfg(not(target_family = "wasm"))]
pub fn send_waiting(client: &Client, allowed: bool) {
    if cfg!(debug_assertions) || !allowed {
        return;
    }
    let sender = client.report_sender();
    std::thread::spawn(move || {
        if let Some(crash) = remember_run().ok().flatten().and_then(|run| ending(&run)) {
            kova_core::report_crash(&crash);
        }
        sender.send();
    });
}

fn last_run() -> io::Result<PathBuf> {
    kova_core::data_directory()
        .map(|directory| directory.join(LAST_RUN))
        .map_err(io::Error::other)
}
