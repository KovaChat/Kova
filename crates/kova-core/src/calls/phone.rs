use std::sync::{Mutex, MutexGuard};

use super::video::{VideoFeed, VideoFrame};

pub use super::{
    audio::{
        CHUNK_FRAMES as RECORDED_SAMPLES,
        phone::{next_sound, recorded},
    },
    camera::phone::camera_frame,
    screen::phone::screen_frame,
    screen_audio::capture::screen_sound,
};

struct Offered {
    feed: VideoFeed,
    picture: Option<VideoFrame>,
}

static OFFERED: Mutex<Vec<Offered>> = Mutex::new(Vec::new());

fn offered() -> MutexGuard<'static, Vec<Offered>> {
    OFFERED.lock().expect("video lock")
}

pub(super) fn offer(feed: VideoFeed) {
    offered().push(Offered {
        feed,
        picture: None,
    });
}

pub(super) fn withdraw(feed: &VideoFeed) {
    offered().retain(|offered| &offered.feed != feed);
}

pub async fn next_picture(feed_id: &str, display: (u32, u32)) -> Option<(u32, u32)> {
    let feed = {
        let offered = offered();
        let newest = offered
            .iter()
            .rfind(|offered| &*offered.feed.id == feed_id)?;
        newest.feed.clone()
    };
    feed.set_display_size(display.0, display.1);
    let picture = feed.next_frame().await?;
    let size = (picture.width, picture.height);
    let before = offered()
        .iter_mut()
        .find(|offered| offered.feed == feed)?
        .picture
        .replace(picture);
    if let Some(before) = before {
        feed.recycle(before.pixels);
    }
    Some(size)
}

pub fn with_picture<T>(feed_id: &str, read: impl FnOnce(&VideoFrame) -> T) -> Option<T> {
    let offered = offered();
    let newest = offered
        .iter()
        .rfind(|offered| &*offered.feed.id == feed_id)?;
    newest.picture.as_ref().map(read)
}
