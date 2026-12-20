use serde::Deserialize;

use super::{file_name, native};

const FRAME_START: char = '#';
const STACK_START: &str = "Stack trace of thread";

#[derive(Deserialize)]
struct Dump {
    #[serde(rename = "COREDUMP_SIGNAL_NAME", default)]
    signal: String,
    #[serde(rename = "MESSAGE", default)]
    message: String,
}

#[cfg(target_os = "linux")]
pub(super) fn ending(run: &super::Run) -> Option<kova_core::Crash> {
    const DUMPED: &str = "MESSAGE_ID=fc2e22bc6ee647b6b90729ab34a250b1";
    let since = format!("--since=@{}", run.started);
    let pid = format!("COREDUMP_PID={}", run.pid);
    let fields = "--output-fields=MESSAGE,COREDUMP_SIGNAL_NAME";
    let dump = journal(&[DUMPED, &pid, &since, "--output=json", fields, "--lines=1"])?;
    if let Some(crash) = crash(&dump) {
        return Some(crash);
    }
    let killed = format!("--grep=Killed process {} ", run.pid);
    let kernel = journal(&["--dmesg", &since, "--output=cat", &killed, "--lines=1"])?;
    (!kernel.trim().is_empty()).then(|| kova_core::Crash {
        kind: "killed for memory".into(),
        message: String::new(),
        frames: Vec::new(),
    })
}

#[cfg(target_os = "linux")]
fn journal(arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new("journalctl")
        .args(["--quiet", "--no-pager"])
        .args(arguments)
        .output()
        .ok()?;
    String::from_utf8(output.stdout).ok()
}

fn crash(line: &str) -> Option<kova_core::Crash> {
    let dump: Dump = serde_json::from_str(line.lines().next()?).ok()?;
    let frames = dump
        .message
        .lines()
        .skip_while(|line| !line.starts_with(STACK_START))
        .skip(1)
        .map_while(|line| line.trim().strip_prefix(FRAME_START))
        .filter_map(frame)
        .collect();
    Some(native(&dump.signal, frames))
}

fn frame(line: &str) -> Option<String> {
    let mut parts = line.split_whitespace().skip(2);
    let function = parts.next()?;
    let (library, offset) = line.rsplit_once(" + ")?;
    let library = file_name(library.rsplit_once('(')?.1);
    Some(format!("{function} ({library} + {}", offset.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_core_dump_becomes_functions_of_the_crashed_thread() {
        let line = r##"{"COREDUMP_SIGNAL_NAME":"SIGSEGV","MESSAGE":"Process 12 (kova) of user 1000 dumped core.\n\nModule /home/kay/kova without build-id.\nStack trace of thread 12:\n#0  0x00007f n/a (/home/kay/libwebrtc.so + 0x12)\n#1  0x00008f raise (libc.so.6 + 0x34)\n\nStack trace of thread 13:\n#0  0x00009f poll (libc.so.6 + 0x56)"}"##;
        let crash = crash(line).unwrap();
        assert_eq!(crash.kind, "native crash SIGSEGV");
        assert_eq!(
            crash.frames,
            ["n/a (libwebrtc.so + 0x12)", "raise (libc.so.6 + 0x34)"]
        );
    }

    #[test]
    fn no_dump_is_no_crash() {
        assert!(crash("").is_none());
    }
}
