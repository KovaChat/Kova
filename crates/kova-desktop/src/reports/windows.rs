use super::{file_name, native};

const MODULE: usize = 3;
const CODE: usize = 6;
const OFFSET: usize = 7;
const PROGRAM: &str = "AppPath=";

#[cfg(target_os = "windows")]
pub(super) fn ending(run: &super::Run) -> Option<kova_core::Crash> {
    const FOLDERS: [&str; 2] = ["ReportArchive", "ReportQueue"];
    const NAME: &str = "AppCrash_kova.exe";
    let program = std::env::current_exe().ok()?.to_string_lossy().into_owned();
    let started = std::time::UNIX_EPOCH + std::time::Duration::from_secs(run.started);
    let shared = std::env::var_os("ProgramData").map(std::path::PathBuf::from);
    [dirs::data_local_dir(), shared]
        .into_iter()
        .flatten()
        .flat_map(|base| FOLDERS.map(|folder| base.join("Microsoft/Windows/WER").join(folder)))
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(NAME))
        .map(|entry| entry.path().join("Report.wer"))
        .filter(|path| {
            let modified = std::fs::metadata(path).and_then(|file| file.modified());
            modified.is_ok_and(|modified| modified >= started)
        })
        .filter_map(|path| std::fs::read(path).ok())
        .find_map(|bytes| crash(&bytes, &program))
}

fn crash(bytes: &[u8], program: &str) -> Option<kova_core::Crash> {
    let (pairs, _) = bytes.as_chunks::<2>();
    let letters: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let text = String::from_utf16_lossy(&letters);
    let path = text.lines().find_map(|line| line.strip_prefix(PROGRAM))?;
    if !path.trim().eq_ignore_ascii_case(program) {
        return None;
    }
    let value = |index: usize| {
        let name = format!("Sig[{index}].Value=");
        text.lines().find_map(|line| line.strip_prefix(&*name))
    };
    let module = file_name(value(MODULE)?.trim());
    let offset = value(OFFSET)?.trim();
    Some(native(
        value(CODE)?.trim(),
        vec![format!("n/a ({module} + 0x{offset})")],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = r"C:\Users\kay\kova.exe";

    fn report() -> Vec<u8> {
        let text = format!(
            "\u{feff}Version=1\r\nSig[0].Value=kova.exe\r\nSig[3].Value=nvwgf2umx.dll\r\nSig[6].Value=c0000005\r\nSig[7].Value=0001a2\r\nAppPath={PATH}\r\n"
        );
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn a_windows_report_names_the_library_that_crashed() {
        let crash = crash(&report(), PATH).unwrap();
        assert_eq!(crash.kind, "native crash c0000005");
        assert_eq!(crash.frames, ["n/a (nvwgf2umx.dll + 0x0001a2)"]);
    }

    #[test]
    fn reports_of_another_kova_are_skipped() {
        assert!(crash(&report(), r"C:\dev\kova.exe").is_none());
    }
}
