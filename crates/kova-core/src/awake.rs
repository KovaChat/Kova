use std::sync::OnceLock;

use matrix_sdk_ui::sync_service::SyncService;
use tokio::sync::watch::{self, Receiver, Sender};

static AWAKE: OnceLock<Sender<bool>> = OnceLock::new();

fn sender() -> &'static Sender<bool> {
    AWAKE.get_or_init(|| watch::channel(true).0)
}

pub(crate) fn watch_awake() -> Receiver<bool> {
    sender().subscribe()
}

#[cfg(feature = "mobile")]
pub(crate) fn is_awake() -> bool {
    *sender().borrow()
}

pub(crate) async fn wait() {
    let _ = watch_awake().wait_for(|awake| *awake).await;
}

#[cfg(feature = "mobile")]
pub(crate) fn set(awake: bool) {
    sender().send_if_modified(|current| std::mem::replace(current, awake) != awake);
}

pub(crate) async fn follow(sync: std::sync::Arc<SyncService>, mut awake: Receiver<bool>) {
    while awake.changed().await.is_ok() {
        if *awake.borrow_and_update() {
            sync.start().await;
        } else {
            sync.stop().await;
        }
    }
}
