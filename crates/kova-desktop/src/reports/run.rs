use std::{io, process};

use kova_core::Crash;
use kova_platform::{
    clock::{SystemTime, UNIX_EPOCH},
    fs,
};

use super::last_run;

pub(super) struct Run {
    pub pid: u32,
    pub started: u64,
}

impl Run {
    pub fn parse(text: &str) -> Option<Self> {
        let (pid, started) = text.trim().split_once(' ')?;
        Some(Self {
            pid: pid.parse().ok()?,
            started: started.parse().ok()?,
        })
    }
}

pub(super) fn remember_run() -> io::Result<Option<Run>> {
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

pub(super) fn native(reason: &str, frames: Vec<String>) -> Crash {
    Crash {
        kind: format!("native crash {reason}"),
        message: String::new(),
        frames,
    }
}

pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or_default()
}
