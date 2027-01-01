use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use kova_platform::time::Instant;
use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    ruma::{DeviceId, OwnedDeviceId},
};
use tokio::{
    sync::mpsc::{self, UnboundedReceiver, UnboundedSender},
    sync::oneshot,
};

use super::{ACTION, ANSWER_TYPE, ASK_TYPE, Answer, Ask, COMPUTERS_TYPE, Listed};
use crate::{account_data, awake, calls::random_id, device_messages};

const PATIENCE: Duration = Duration::from_secs(2);
const REMEMBERED: Duration = Duration::from_secs(10);

static WANTED: AtomicBool = AtomicBool::new(true);

pub(crate) fn set(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

#[derive(Clone)]
pub(crate) struct Computers {
    questions: UnboundedSender<oneshot::Sender<bool>>,
    _handler: Arc<EventHandlerDropGuard>,
}

impl Computers {
    pub fn start(client: &Client) -> Self {
        let (questions, asked) = mpsc::unbounded_channel();
        let (answers, answered) = mpsc::unbounded_channel();
        let handler = device_messages::watch_own(client, ANSWER_TYPE, move |_, answer: Answer| {
            let _ = answers.send(answer);
        });
        kova_platform::task::spawn(run(client.clone(), asked, answered));
        Self {
            questions,
            _handler: Arc::new(handler),
        }
    }

    pub async fn are_in_use(&self) -> bool {
        if awake::is_awake() || !WANTED.load(Ordering::Relaxed) {
            return false;
        }
        let (answer, answered) = oneshot::channel();
        let _ = self.questions.send(answer);
        answered.await.unwrap_or(false)
    }
}

async fn run(
    client: Client,
    mut questions: UnboundedReceiver<oneshot::Sender<bool>>,
    mut answers: UnboundedReceiver<Answer>,
) {
    let mut last: Option<(Instant, bool)> = None;
    while let Some(question) = questions.recv().await {
        let remembered = last.filter(|(at, _)| at.elapsed() < REMEMBERED);
        let active = match remembered {
            Some((_, active)) => active,
            None => kova_platform::time::timeout(PATIENCE, ask(&client, &mut answers))
                .await
                .unwrap_or(false),
        };
        if remembered.is_none() {
            last = Some((Instant::now(), active));
        }
        let _ = question.send(active);
    }
}

async fn ask(client: &Client, answers: &mut UnboundedReceiver<Answer>) -> bool {
    let listed: Listed = account_data::read(client, COMPUTERS_TYPE)
        .await
        .and_then(|content| serde_json::from_value(content).ok())
        .unwrap_or_default();
    let devices: Vec<OwnedDeviceId> = listed
        .devices
        .keys()
        .map(|id| OwnedDeviceId::from(id.as_str()))
        .collect();
    let ask = Ask { id: random_id() };
    let targets: Vec<&DeviceId> = devices.iter().map(|id| &**id).collect();
    let mut waiting = device_messages::send_own(client, ASK_TYPE, &targets, &ask, ACTION)
        .await
        .unwrap_or(0);
    while waiting > 0 {
        match answers.recv().await {
            Some(answer) if answer.id != ask.id => {}
            Some(answer) if answer.active => return true,
            Some(_) => waiting -= 1,
            None => return false,
        }
    }
    false
}
