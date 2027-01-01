use matrix_sdk::BoxFuture;
use tokio::sync::mpsc::{self, UnboundedSender};

#[derive(Clone)]
pub(crate) struct Outbox(UnboundedSender<BoxFuture<'static, ()>>);

impl Outbox {
    pub fn new() -> Self {
        let (sender, mut receiver) = mpsc::unbounded_channel::<BoxFuture<'static, ()>>();
        kova_platform::task::spawn(async move {
            while let Some(work) = receiver.recv().await {
                work.await;
            }
        });
        Self(sender)
    }

    pub fn push(&self, work: impl Future<Output = ()> + matrix_sdk::SendOutsideWasm + 'static) {
        let _ = self.0.send(Box::pin(work));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn slow_work_still_finishes_before_what_came_after_it() {
        let outbox = Outbox::new();
        let (done, mut finished) = mpsc::unbounded_channel();
        for (name, delay) in [("slow", 20), ("fast", 0)] {
            let done = done.clone();
            outbox.push(async move {
                kova_platform::time::sleep(Duration::from_millis(delay)).await;
                let _ = done.send(name);
            });
        }
        drop(outbox);
        assert_eq!(finished.recv().await, Some("slow"));
        assert_eq!(finished.recv().await, Some("fast"));
    }
}
