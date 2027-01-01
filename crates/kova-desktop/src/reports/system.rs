use gpui::Window;
use kova_core::set_system_details;

#[cfg(target_family = "wasm")]
pub(super) fn describe() {
    set_system_details([("browser".to_owned(), kova_platform::page::user_agent())]);
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn describe() {
    let system = os_info::get();
    let details = [
        ("os_version", system.version().to_string()),
        ("distribution", system.os_type().to_string()),
        #[cfg(target_os = "linux")]
        (
            "kernel",
            std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default(),
        ),
        #[cfg(target_os = "linux")]
        ("desktop", variable("XDG_CURRENT_DESKTOP")),
        #[cfg(target_os = "linux")]
        ("display", variable("XDG_SESSION_TYPE")),
    ];
    set_system_details(details.map(|(name, value)| (name.to_owned(), value)));
}

#[cfg(target_os = "linux")]
fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

pub fn set_gpu(window: &Window) {
    if let Some(gpu) = window.gpu_specs() {
        let driver = format!("{} {}", gpu.driver_name, gpu.driver_info);
        set_system_details([
            ("gpu".to_owned(), gpu.device_name),
            ("gpu_driver".to_owned(), driver),
        ]);
    }
}
