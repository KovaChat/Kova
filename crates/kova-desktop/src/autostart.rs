use std::io;
use std::{env, path::PathBuf};

use crate::BACKGROUND_FLAG;

#[cfg(target_os = "windows")]
pub use platform::forget_this_copy;
pub use platform::{is_enabled, set};

fn executable() -> io::Result<PathBuf> {
    env::var_os("APPIMAGE").map_or_else(env::current_exe, |path| Ok(path.into()))
}

#[cfg(unix)]
fn write_or_remove(path: Option<PathBuf>, contents: Option<String>) -> io::Result<()> {
    let path = path.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let Some(contents) = contents else {
        return std::fs::remove_file(path);
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)
}

#[cfg(any(target_os = "linux", test))]
fn desktop_entry(executable: &str) -> String {
    let mut quoted = String::with_capacity(executable.len());
    for character in executable.chars() {
        match character {
            '"' | '`' | '$' => quoted.extend(["\\\\", character.encode_utf8(&mut [0; 4])]),
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Kova\nExec=\"{quoted}\" {BACKGROUND_FLAG}\nIcon=kova\nTerminal=false\n"
    )
}

#[cfg(any(target_os = "macos", test))]
fn launch_agent(executable: &str) -> String {
    let executable = executable
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>dev.alessiodam.kova</string>
    <key>ProgramArguments</key>
    <array>
        <string>{executable}</string>
        <string>{BACKGROUND_FLAG}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    fn path() -> Option<PathBuf> {
        Some(dirs::config_dir()?.join("autostart").join("kova.desktop"))
    }

    pub fn is_enabled() -> bool {
        path().is_some_and(|path| path.exists())
    }

    pub fn set(enabled: bool) -> io::Result<()> {
        let entry = enabled
            .then(|| executable().map(|path| desktop_entry(&path.to_string_lossy())))
            .transpose()?;
        write_or_remove(path(), entry)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    fn path() -> Option<PathBuf> {
        Some(
            dirs::home_dir()?
                .join("Library/LaunchAgents")
                .join("dev.alessiodam.kova.plist"),
        )
    }

    pub fn is_enabled() -> bool {
        path().is_some_and(|path| path.exists())
    }

    pub fn set(enabled: bool) -> io::Result<()> {
        let agent = enabled
            .then(|| executable().map(|path| launch_agent(&path.to_string_lossy())))
            .transpose()?;
        write_or_remove(path(), agent)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows_registry::CURRENT_USER;

    use super::*;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "Kova";

    pub fn is_enabled() -> bool {
        CURRENT_USER
            .open(RUN_KEY)
            .and_then(|key| key.get_string(VALUE))
            .is_ok()
    }

    pub fn set(enabled: bool) -> io::Result<()> {
        let key = CURRENT_USER.create(RUN_KEY)?;
        if enabled {
            let command = format!("\"{}\" {BACKGROUND_FLAG}", executable()?.display());
            key.set_string(VALUE, command)?;
        } else {
            key.remove_value(VALUE)?;
        }
        Ok(())
    }

    pub fn forget_this_copy() {
        let starts_this_copy = CURRENT_USER
            .open(RUN_KEY)
            .and_then(|key| key.get_string(VALUE))
            .is_ok_and(|command| {
                executable().is_ok_and(|path| command.contains(&*path.to_string_lossy()))
            });
        if starts_this_copy {
            let _ = set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entries_escape_special_characters_twice() {
        let entry = desktop_entry(r#"/opt/my $app\100%"#);
        assert!(entry.contains(r#"Exec="/opt/my \\$app\\\\100%%" --background"#));
    }

    #[test]
    fn launch_agents_escape_markup() {
        assert!(launch_agent("/A & B/kova").contains("<string>/A &amp; B/kova</string>"));
    }
}
