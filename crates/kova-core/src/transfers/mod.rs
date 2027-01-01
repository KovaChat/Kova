mod actor;
mod flow;
mod history;
mod link;
mod run;
mod signal;

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use kova_platform::task::JoinHandle;
use matrix_sdk::{Client, event_handler::EventHandlerDropGuard};
use tokio::sync::mpsc::{self, UnboundedSender};

use crate::{Event, PersonalDataChoice, device_messages};
use actor::{Actor, Message};
use signal::{EVENT_TYPE, Signal};

const ACTION: &str = "send the file directly";

static HIDES_ADDRESS: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub id: Arc<str>,
    pub user_id: Arc<str>,
    pub name: Arc<str>,
    pub size: u64,
    pub incoming: bool,
    pub at_ms: u64,
    pub stage: TransferStage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferStage {
    Offered,
    Connecting,
    Running { done: u64 },
    Finished { path: PathBuf },
    Declined,
    Cancelled,
    Expired,
    Failed(Arc<str>),
}

#[derive(Debug)]
pub enum TransferCommand {
    Send {
        user_id: Arc<str>,
        path: PathBuf,
        personal_data: Option<PersonalDataChoice>,
    },
    Accept {
        id: Arc<str>,
        path: PathBuf,
    },
    End(Arc<str>),
    Forget(Arc<str>),
    CheckRelay,
}

pub(crate) fn set_hides_address(hides: bool) {
    HIDES_ADDRESS.store(hides, Ordering::Relaxed);
}

fn hides_address() -> bool {
    HIDES_ADDRESS.load(Ordering::Relaxed)
}

pub(crate) struct Transfers {
    inbox: UnboundedSender<Message>,
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Transfers {
    pub fn start(client: &Client, events: UnboundedSender<Event>) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let signals = inbox.clone();
        let handler = device_messages::watch(client, EVENT_TYPE, move |sender, signal: Signal| {
            let _ = signals.send(Message::Signal(sender, signal));
        });
        let actor = Actor::new(client.clone(), events, inbox.clone());
        Self {
            inbox,
            task: kova_platform::task::spawn(actor.run(receiver)),
            _handler: handler,
        }
    }

    pub fn handle(&self, command: TransferCommand) {
        let _ = self.inbox.send(Message::Command(command));
    }
}

impl Drop for Transfers {
    fn drop(&mut self) {
        self.task.abort();
    }
}
