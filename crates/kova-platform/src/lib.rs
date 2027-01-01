//! What the operating system offers the app, and what a browser offers in its place. Both sides
//! have the same names, so the code above does not know where it runs.

#[cfg_attr(target_family = "wasm", path = "web/mod.rs")]
#[cfg_attr(not(target_family = "wasm"), path = "native.rs")]
mod system;

pub use system::*;
