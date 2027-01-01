use crate::zoom::px;
use gpui::{AnyElement, App, ClipboardItem, Context, Empty, SharedString, Window, div, prelude::*};

use super::{
    controls::{Page, button, group, page, row},
    view::SettingsView,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(super) const SOURCE: &str = "https://github.com/KovaChat/Kova";
pub(super) const NEW_BUG: &str = "https://github.com/KovaChat/Kova/issues/new?template=bug.yml";
const UNKNOWN: &str = "Unknown";
const BUTTON_GAP: f32 = 8.0;

type Fact = (&'static str, SharedString);

pub(super) fn facts(window: &Window, cx: &App) -> Vec<Fact> {
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut facts = vec![
        ("Version", format!("{VERSION}, {build} build").into()),
        ("Commit", kova_core::COMMIT.into()),
        (
            "System",
            format!("{}, {}", system(), std::env::consts::ARCH).into(),
        ),
    ];
    if cfg!(target_os = "linux") {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| UNKNOWN.into());
        let session = cx.compositor_name();
        facts.push(("Desktop", format!("{desktop}, {session}").into()));
    }
    let graphics = window.gpu_specs().map_or_else(
        || UNKNOWN.into(),
        |gpu| {
            [gpu.device_name, gpu.driver_name, gpu.driver_info]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        },
    );
    facts.push(("Graphics", graphics.into()));
    facts.push(("Scale", format!("{}", window.scale_factor()).into()));
    facts.push(("Video playback", crate::multimedia::engine().into()));
    facts
}

#[cfg(target_os = "linux")]
fn system() -> String {
    let release = kova_platform::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release_name(&release).unwrap_or("Linux");
    match kova_platform::fs::read_to_string("/proc/sys/kernel/osrelease") {
        Ok(kernel) => format!("{name}, kernel {}", kernel.trim()),
        Err(_) => name.to_owned(),
    }
}

#[cfg(any(target_os = "linux", test))]
fn release_name(release: &str) -> Option<&str> {
    release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|name| name.trim_matches(['"', '\'']))
}

#[cfg(target_os = "windows")]
fn system() -> String {
    let Ok(key) =
        windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
    else {
        return "Windows".into();
    };
    let text = |name: &str| key.get_string(name).unwrap_or_default();
    let update = key.get_u32("UBR").unwrap_or_default();
    format!(
        "Windows {}, build {}.{update}",
        text("DisplayVersion"),
        text("CurrentBuildNumber")
    )
}

#[cfg(target_family = "wasm")]
fn system() -> String {
    kova_platform::page::user_agent()
}

#[cfg(target_os = "macos")]
fn system() -> String {
    let version = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .unwrap_or_default();
    format!("macOS {}", version.trim())
}

fn report(facts: &[Fact]) -> String {
    facts
        .iter()
        .map(|(label, value)| format!("{label}: {value}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl SettingsView {
    fn all_facts(&self) -> Vec<Fact> {
        let homeserver = match &self.account {
            None => "Asking your homeserver".into(),
            Some(details) => details
                .server_software
                .clone()
                .map_or_else(|| UNKNOWN.into(), SharedString::from),
        };
        let mut facts = self.facts.clone();
        facts.push(("Homeserver", homeserver));
        facts
    }

    pub(super) fn render_about(&self, cx: &mut Context<Self>) -> Page {
        let rows = self
            .all_facts()
            .into_iter()
            .map(|(label, value)| row(label, value, Empty.into_any_element()))
            .collect();
        page(
            "About",
            "What a bug report needs to know about your Kova.",
            vec![self.render_about_buttons(cx), group("This Kova", rows)],
        )
    }

    fn render_about_buttons(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .gap(px(BUTTON_GAP))
            .pb(px(BUTTON_GAP * 2.0))
            .child(button(
                "copy-about",
                "Copy all",
                true,
                Box::new(|this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(report(&this.all_facts())));
                    this.status = Some("Copied. Paste it into your bug report.".into());
                    cx.notify();
                }),
                cx,
            ))
            .child(button(
                "report-bug",
                "Report a bug",
                false,
                Box::new(|_, _, _, cx| cx.open_url(NEW_BUG)),
                cx,
            ))
            .child(button(
                "source-code",
                "Source code",
                false,
                Box::new(|_, _, _, cx| cx.open_url(SOURCE)),
                cx,
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_name_loses_its_quotes() {
        let release = "NAME=\"Arch\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(release_name(release), Some("Arch Linux"));
        assert_eq!(release_name("ID=arch"), None);
    }

    #[test]
    fn a_report_has_one_fact_per_line() {
        let facts = [("Version", "1.0.0".into()), ("Commit", "abc".into())];
        assert_eq!(report(&facts), "Version: 1.0.0\nCommit: abc");
    }
}
