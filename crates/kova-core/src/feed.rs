use std::sync::{Arc, Mutex, PoisonError};

use kova_platform::task::JoinHandle;
use tokio::sync::mpsc::UnboundedSender;

use crate::Event;

// A task that sends the changes of one list. An abort doesn't stop a task at once,
// so the gate makes sure that nothing comes after its list was closed.
pub(crate) struct Feed {
    task: JoinHandle<()>,
    gate: Gate,
}

#[derive(Clone)]
pub(crate) struct Gate {
    open: Arc<Mutex<bool>>,
    events: UnboundedSender<Event>,
}

impl Feed {
    pub fn spawn<F>(events: &UnboundedSender<Event>, work: impl FnOnce(Gate) -> F) -> Self
    where
        F: Future<Output = ()> + matrix_sdk::SendOutsideWasm + 'static,
    {
        let gate = Gate {
            open: Arc::new(Mutex::new(true)),
            events: events.clone(),
        };
        Self {
            task: kova_platform::task::spawn(work(gate.clone())),
            gate,
        }
    }

    pub fn gate(&self) -> Gate {
        self.gate.clone()
    }
}

impl Gate {
    pub fn send(&self, event: Event) -> bool {
        let open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        *open && self.events.send(event).is_ok()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        *self
            .gate
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = false;
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;

    use super::*;

    #[tokio::test]
    async fn nothing_comes_from_a_closed_list() {
        let (events, mut sent) = mpsc::unbounded_channel();
        let (opened, gate) = tokio::sync::oneshot::channel();
        let feed = Feed::spawn(&events, |gate| async move {
            gate.send(Event::RoomsLoaded);
            let _ = opened.send(gate);
        });
        let late = gate.await.unwrap();
        drop(feed);
        assert!(!late.send(Event::RoomsLoaded));
        assert!(sent.recv().await.is_some() && sent.try_recv().is_err());
    }
}
