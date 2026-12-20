#[macro_use]
mod cross;

#[cfg(target_os = "android")]
mod android;
mod client;
mod composer;
mod crash;
mod helpers;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(any(target_os = "android", target_os = "ios"))]
mod phone;
mod types;

uniffi::setup_scaffolding!();
