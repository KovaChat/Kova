mod playback;
mod probe;
mod recorder;

pub use playback::Playback;
pub use probe::probe_video;
pub use recorder::Recorder;

pub fn engine() -> String {
    "The browser".into()
}
