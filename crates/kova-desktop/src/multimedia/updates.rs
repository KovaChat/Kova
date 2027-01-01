use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::Notify;

pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub position_ms: Option<u64>,
}

#[derive(Default)]
pub struct Update {
    pub frame: Option<VideoFrame>,
    pub ended: bool,
    pub failed: bool,
}

#[derive(Default)]
struct Shared {
    update: Mutex<Update>,
    ready: Notify,
}

#[derive(Clone, Default)]
pub struct Updates(Arc<Shared>);

impl Updates {
    pub async fn next(&self) -> Update {
        self.0.ready.notified().await;
        std::mem::take(&mut *self.lock())
    }

    pub(super) fn publish(&self, change: impl FnOnce(&mut Update)) {
        change(&mut self.lock());
        self.0.ready.notify_one();
    }

    fn lock(&self) -> MutexGuard<'_, Update> {
        self.0
            .update
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
