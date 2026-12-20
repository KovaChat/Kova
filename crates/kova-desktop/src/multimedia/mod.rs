mod picture;
mod playback;
mod probe;
mod recorder;

use std::sync::OnceLock;

pub use picture::Picture;
pub use playback::{Playback, Update};
pub use probe::probe_video;
pub use recorder::{MAX_LENGTH_MS, Recorder};

#[cfg(target_os = "macos")]
const BUNDLED_PLUGINS: &str = "../Frameworks/gstreamer";

static READY: OnceLock<bool> = OnceLock::new();

fn init() -> Option<()> {
    READY
        .get_or_init(|| {
            let ready = gstreamer::init().is_ok();
            #[cfg(target_os = "macos")]
            if ready
                && let Ok(executable) = std::env::current_exe()
                && let Some(directory) = executable.parent()
            {
                gstreamer::Registry::get().scan_path(directory.join(BUNDLED_PLUGINS));
            }
            ready
        })
        .then_some(())
}
