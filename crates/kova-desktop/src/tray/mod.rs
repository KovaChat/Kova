#[cfg(not(target_family = "wasm"))]
mod icon;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod menu;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(target_os = "linux")]
pub use linux::Tray;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use native::Tray;
#[cfg(target_family = "wasm")]
pub use web::Tray;

#[cfg(not(target_family = "wasm"))]
const OPEN_LABEL: &str = "Open Kova";
#[cfg(not(target_family = "wasm"))]
const EXIT_LABEL: &str = "Exit Kova";
