mod freeze;
mod handled;
mod system;

use kova_platform::{fs, runtime::Handle};
use std::{
    backtrace::Backtrace,
    io,
    panic::PanicHookInfo,
    path::{Path, PathBuf},
    sync::LazyLock,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use matrix_sdk::reqwest;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::{UpdateChannel, calls::random_id, clock::now_ms, folders::data_directory};

const SERVER: &str = "https://kova-glitches.alessiodam.dev";
const REPORTS_CRASHES: bool = !cfg!(debug_assertions);
const PROJECT: &str = "1";
const KEY: &str = "25cd5243a32d451fb41bceb4a353e038";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const FOLDER: &str = "crashes";
const MOST_REPORTS: usize = 20;
const MOST_FRAMES: usize = 60;
const LONGEST_TEXT: usize = 200;
const LONGEST_REQUEST: Duration = Duration::from_secs(20);
const KNOWN_MESSAGES: [&str; 3] = [
    "called `Result::unwrap()` on an `Err` value",
    "index out of bounds",
    "range end index",
];
const OWN_FRAMES: [&str; 3] = ["std::", "core::panicking", "kova_core::crash"];

pub use freeze::{Handled, watch_for_freezes};
pub use handled::report_error;
pub(crate) use handled::{report, variants};
pub use system::set_system_details;

static ALLOWED: AtomicBool = AtomicBool::new(false);
static SENDING: LazyLock<Mutex<()>> = LazyLock::new(Mutex::default);

pub struct Crash {
    pub kind: String,
    pub message: String,
    pub frames: Vec<String>,
}

#[derive(Clone, Copy)]
enum Level {
    Fatal,
    Error,
}

pub fn watch_for_crashes() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        if ALLOWED.load(Ordering::Relaxed) {
            let frames = frames(&Backtrace::force_capture().to_string());
            let crash = Crash {
                kind: place(info),
                message: message(info),
                frames,
            };
            let _ = keep(&crash, Level::Fatal);
        }
    }));
}

pub fn set_crash_reports(allowed: bool) {
    ALLOWED.store(allowed && REPORTS_CRASHES, Ordering::Relaxed);
    if !allowed && let Some(folder) = folder() {
        let _ = fs::remove_dir_all(folder);
    }
}

pub struct ReportSender(pub(crate) Handle);

impl ReportSender {
    pub fn send(&self) {
        self.0.spawn(send_reports());
    }
}

pub fn report_crash(crash: &Crash) {
    if ALLOWED.load(Ordering::Relaxed) {
        let _ = keep(crash, Level::Fatal);
    } else if !REPORTS_CRASHES {
        eprintln!(
            "{} {}\n{}",
            crash.kind,
            crash.message,
            crash.frames.join("\n")
        );
    }
}

pub(crate) async fn send_reports() {
    if !ALLOWED.load(Ordering::Relaxed) {
        return;
    }
    let _one_at_a_time = SENDING.lock().await;
    let client = reqwest::Client::new();
    for path in waiting() {
        let Ok(report) = kova_platform::async_fs::read(&path).await else {
            continue;
        };
        if !ALLOWED.load(Ordering::Relaxed) || send(&client, report).await.is_err() {
            return;
        }
        let _ = kova_platform::async_fs::remove_file(path).await;
    }
}

async fn send(client: &reqwest::Client, report: Vec<u8>) -> Result<(), reqwest::Error> {
    let response = client
        .post(format!("{SERVER}/api/{PROJECT}/envelope/"))
        .header("Content-Type", "application/x-sentry-envelope")
        .header(
            "X-Sentry-Auth",
            format!("Sentry sentry_version=7, sentry_client=kova/1, sentry_key={KEY}"),
        )
        .timeout(LONGEST_REQUEST)
        .body(report)
        .send()
        .await?;
    if response.status().is_server_error() || response.status().as_u16() == 429 {
        response.error_for_status()?;
    }
    Ok(())
}

fn folder() -> Option<PathBuf> {
    Some(data_directory().ok()?.join(FOLDER))
}

fn waiting() -> Vec<PathBuf> {
    let entries = folder().and_then(|folder| fs::read_dir(folder).ok());
    let mut paths: Vec<PathBuf> = entries
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    paths.sort();
    paths
}

async fn report_now(crash: Crash, level: Level) {
    let kept = kova_platform::task::spawn_blocking(move || keep(&crash, level)).await;
    if matches!(kept, Ok(Ok(()))) {
        send_reports().await;
    }
}

fn keep(crash: &Crash, level: Level) -> io::Result<()> {
    if waiting().len() >= MOST_REPORTS {
        return Ok(());
    }
    let folder = folder().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(&folder)?;
    let (id, now) = (random_id(), now_ms());
    let name = format!("{now}-{id}");
    fs::write(folder.join(name), envelope(crash, level, &id, now))
}

fn envelope(crash: &Crash, level: Level, id: &str, now: u64) -> String {
    let frames: Vec<Value> = crash
        .frames
        .iter()
        .take(MOST_FRAMES)
        .rev()
        .map(|frame| json!({ "function": short(frame) }))
        .collect();
    let event = json!({
        "event_id": id,
        "timestamp": now / 1000,
        "platform": "native",
        "level": match level {
            Level::Fatal => "fatal",
            Level::Error => "error",
        },
        "release": format!("kova@{VERSION}"),
        "environment": channel(UpdateChannel::default()),
        "tags": system::tags(),
        "exception": { "values": [{
            "type": short(&crash.kind),
            "value": short(&crash.message),
            "stacktrace": { "frames": frames },
        }] },
    });
    format!(
        "{}\n{}\n{event}\n",
        json!({ "event_id": id }),
        json!({ "type": "event" })
    )
}

fn channel(channel: UpdateChannel) -> &'static str {
    match channel {
        UpdateChannel::Stable => "stable",
        UpdateChannel::ReleaseCandidate => "rc",
        UpdateChannel::Dev => "dev",
    }
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

fn message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    payload.downcast_ref::<&'static str>().map_or_else(
        || without_details(payload.downcast_ref::<String>().map_or("", String::as_str)),
        |fixed| (*fixed).to_owned(),
    )
}

fn without_details(text: &str) -> String {
    KNOWN_MESSAGES
        .into_iter()
        .find(|known| text.starts_with(known))
        .unwrap_or("details left out")
        .to_owned()
}

fn place(info: &PanicHookInfo<'_>) -> String {
    info.location().map_or_else(
        || "panic".to_owned(),
        |location| format!("{}:{}", public_path(location.file()), location.line()),
    )
}

fn public_path(path: &str) -> String {
    let path = path.replace('\\', "/");
    for start in ["/registry/src/", "/git/checkouts/"] {
        if let Some((_, rest)) = path.split_once(start) {
            return rest
                .split_once('/')
                .map_or(rest, |(_, file)| file)
                .to_owned();
        }
    }
    match path.find("crates/").or_else(|| path.find("library/")) {
        Some(start) => path[start..].to_owned(),
        None => Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

fn frames(backtrace: &str) -> Vec<String> {
    backtrace
        .lines()
        .filter_map(|line| line.trim_start().split_once(": "))
        .filter(|(number, _)| number.bytes().all(|byte| byte.is_ascii_digit()))
        .map(|(_, function)| function.trim().to_owned())
        .filter(|function| !function.contains('/') && function != "<unknown>")
        .filter(|function| !OWN_FRAMES.iter().any(|own| function.starts_with(own)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_builds_never_report_crashes() {
        set_crash_reports(true);
        assert_eq!(ALLOWED.load(Ordering::Relaxed), !cfg!(debug_assertions));
    }

    #[test]
    fn a_report_never_holds_what_was_filled_into_a_message() {
        assert_eq!(
            without_details("index out of bounds: the len is 3"),
            "index out of bounds"
        );
        assert_eq!(
            without_details("called `Result::unwrap()` on an `Err` value: \"@kay:example.org\""),
            "called `Result::unwrap()` on an `Err` value"
        );
        assert_eq!(
            without_details("@kay:example.org is gone"),
            "details left out"
        );
        assert_eq!(without_details("Kitchen is gone"), "details left out");
    }

    #[test]
    fn paths_lose_the_folders_of_whoever_built_kova() {
        let path = "/home/kay/.cargo/registry/src/index-1/gpui-0.3.0/src/app.rs";
        assert_eq!(public_path(path), "gpui-0.3.0/src/app.rs");
        assert_eq!(
            public_path(r"C:\Users\kay\kova\crates\kova-core\src\a.rs"),
            "crates/kova-core/src/a.rs"
        );
        assert_eq!(public_path("/home/kay/secret/main.rs"), "main.rs");
    }

    #[test]
    fn frames_keep_functions_and_drop_files() {
        let backtrace = "   0: std::backtrace::capture\n             at /home/kay/a.rs:1:2\n   1: kova_core::rooms::load\n   2: <unknown>\n";
        assert_eq!(frames(backtrace), ["kova_core::rooms::load"]);
    }

    #[test]
    fn an_envelope_has_three_json_lines() {
        let crash = Crash {
            kind: "a.rs:1".into(),
            message: "x".repeat(LONGEST_TEXT * 2),
            frames: vec!["inner".into(), "outer".into()],
        };
        let text = envelope(&crash, Level::Fatal, "ab", 5000);
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        let value = &lines[2]["exception"]["values"][0];
        assert_eq!(value["stacktrace"]["frames"][1]["function"], "inner");
        assert_eq!(value["value"].as_str().unwrap().len(), LONGEST_TEXT);
        assert_eq!(lines[2]["environment"], channel(UpdateChannel::default()));
        assert!(lines[2].get("user").is_none() && lines[2].get("server_name").is_none());
    }
}
