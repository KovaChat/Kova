use serde::Deserialize;

use super::{file_name, native};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    pid: u32,
    exception: Exception,
    faulting_thread: usize,
    threads: Vec<Thread>,
    used_images: Vec<Image>,
}

#[derive(Deserialize)]
struct Exception {
    #[serde(rename = "type")]
    name: String,
    signal: Option<String>,
}

#[derive(Deserialize)]
struct Thread {
    frames: Vec<Frame>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Frame {
    image_offset: u64,
    image_index: usize,
    symbol: Option<String>,
}

#[derive(Deserialize)]
struct Image {
    name: Option<String>,
}

#[cfg(target_os = "macos")]
pub(super) fn ending(run: &super::Run) -> Option<kova_core::Crash> {
    const FOLDER: &str = "Library/Logs/DiagnosticReports";
    let started = std::time::UNIX_EPOCH + std::time::Duration::from_secs(run.started);
    std::fs::read_dir(dirs::home_dir()?.join(FOLDER))
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".ips"))
        .filter(|entry| {
            let modified = entry.metadata().and_then(|file| file.modified());
            modified.is_ok_and(|modified| modified >= started)
        })
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .find_map(|text| crash(&text, run.pid))
}

fn crash(text: &str, pid: u32) -> Option<kova_core::Crash> {
    let (_, report) = text.split_once('\n')?;
    let report: Report = serde_json::from_str(report).ok()?;
    if report.pid != pid {
        return None;
    }
    let frames = report.threads.get(report.faulting_thread)?.frames.iter();
    let frames = frames.map(|frame| {
        let image = report.used_images.get(frame.image_index);
        let library = image.and_then(|image| image.name.as_deref()).unwrap_or("?");
        let function = frame.symbol.as_deref().unwrap_or("n/a");
        let (library, offset) = (file_name(library), frame.image_offset);
        format!("{function} ({library} + {offset:#x})")
    });
    let signal = report.exception.signal.unwrap_or(report.exception.name);
    Some(native(&signal, frames.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = r#"{"app_name":"kova"}
{"pid":12,"userID":501,"exception":{"type":"EXC_BAD_ACCESS","signal":"SIGSEGV"},"faultingThread":1,
"threads":[{"frames":[]},{"frames":[{"imageOffset":16,"imageIndex":0,"symbol":"decode"},{"imageOffset":32,"imageIndex":1}]}],
"usedImages":[{"name":"kova","path":"/Users/kay/kova"},{}]}"#;

    #[test]
    fn a_mac_report_becomes_functions_of_the_crashed_thread() {
        let crash = crash(TEXT, 12).unwrap();
        assert_eq!(crash.kind, "native crash SIGSEGV");
        assert_eq!(crash.frames, ["decode (kova + 0x10)", "n/a (? + 0x20)"]);
    }

    #[test]
    fn reports_of_other_programs_are_skipped() {
        assert!(crash(TEXT, 13).is_none());
    }
}
