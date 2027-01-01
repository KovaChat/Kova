mod chat;
mod connected;
mod directory;
mod invites;
mod login;
mod replies;

use std::sync::Arc;

use matrix_sdk::{
    Client,
    ruma::{OwnedUserId, UserId},
};
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::{Error, Event, QrImage, engine::Signal, working};

use chat::Chat;
use directory::Service;
use invites::Invites;
use login::Ended;

const LIST: &str = "list-logins";
const PING: &str = "ping";
const LOG_OUT: &str = "logout";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    pub network: Arc<str>,
    pub name: Arc<str>,
    pub warning: Option<Arc<str>>,
    pub methods: Vec<BridgeMethod>,
    pub state: BridgeState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BridgeMethod {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeState {
    Checking,
    Disconnected,
    Connected(Vec<BridgeLogin>),
    NoAnswer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeLogin {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub works: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeChoice {
    pub value: Arc<str>,
    pub label: Arc<str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeStep {
    Working,
    Scan {
        image: QrImage,
        hint: Arc<str>,
    },
    ShowCode {
        code: Arc<str>,
        hint: Arc<str>,
    },
    Ask {
        title: Arc<str>,
        hint: Arc<str>,
        choices: Vec<BridgeChoice>,
        secret: bool,
    },
    Connected,
    Failed(Arc<str>),
}

#[derive(Debug)]
pub enum BridgeCommand {
    Load,
    Connect {
        network: Arc<str>,
        method: String,
    },
    Answer(String),
    Cancel,
    Disconnect {
        network: Arc<str>,
        login_id: Arc<str>,
    },
}

#[derive(Debug)]
pub enum BridgeEvent {
    Bridges(Vec<Bridge>),
    State {
        network: Arc<str>,
        state: BridgeState,
    },
    Step {
        network: Arc<str>,
        step: BridgeStep,
    },
    Failed(Error),
}

pub fn has_bridges(user_id: &str) -> bool {
    <&UserId>::try_from(user_id).is_ok_and(|user| !directory::bots(user.server_name()).is_empty())
}

#[derive(Clone)]
struct Line {
    client: Client,
    signals: UnboundedSender<Signal>,
    events: UnboundedSender<Event>,
    network: Arc<str>,
    bot: OwnedUserId,
}

pub(crate) struct Bridges {
    client: Client,
    signals: UnboundedSender<Signal>,
    events: UnboundedSender<Event>,
    bots: Vec<(&'static Service, OwnedUserId)>,
    answers: Option<UnboundedSender<String>>,
    _invites: Option<Invites>,
}

impl Bridges {
    pub fn start(
        client: &Client,
        signals: UnboundedSender<Signal>,
        events: UnboundedSender<Event>,
    ) -> Self {
        Self {
            bots: client
                .user_id()
                .map(|user| directory::bots(user.server_name()))
                .unwrap_or_default(),
            _invites: Invites::follow(client),
            client: client.clone(),
            signals,
            events,
            answers: None,
        }
    }

    pub fn handle(&mut self, command: BridgeCommand) {
        let working = working::start(&command, &self.events);
        match command {
            BridgeCommand::Load => self.load(),
            BridgeCommand::Connect { network, method } => {
                if let Some((service, line)) = self.line(&network) {
                    let (sender, answers) = mpsc::unbounded_channel();
                    self.answers = Some(sender);
                    kova_platform::task::spawn(line.connect(service, method, answers));
                }
            }
            BridgeCommand::Answer(answer) => {
                if let Some(answers) = &self.answers {
                    let _ = answers.send(answer);
                }
            }
            BridgeCommand::Cancel => self.answers = None,
            BridgeCommand::Disconnect { network, login_id } => {
                if let Some((_, line)) = self.line(&network) {
                    kova_platform::task::spawn(async move {
                        let _working = working;
                        line.disconnect(&login_id).await;
                    });
                }
            }
        }
    }

    fn line(&self, network: &str) -> Option<(&'static Service, Line)> {
        let (service, bot) = self
            .bots
            .iter()
            .find(|(service, _)| service.id == network)?;
        let line = Line {
            client: self.client.clone(),
            signals: self.signals.clone(),
            events: self.events.clone(),
            network: network.into(),
            bot: bot.clone(),
        };
        Some((service, line))
    }

    fn load(&self) {
        let mut bridges = Vec::with_capacity(self.bots.len());
        for (service, bot) in &self.bots {
            let known = self.client.get_dm_room(bot).is_some();
            if known && let Some((_, line)) = self.line(service.id) {
                kova_platform::task::spawn(async move { line.check().await });
            }
            bridges.push(Bridge {
                network: service.id.into(),
                name: service.name.into(),
                warning: service.warning.map(Arc::from),
                methods: service.methods.to_vec(),
                state: if known {
                    BridgeState::Checking
                } else {
                    BridgeState::Disconnected
                },
            });
        }
        let _ = self
            .events
            .send(Event::Bridges(BridgeEvent::Bridges(bridges)));
    }
}

impl Line {
    fn emit(&self, event: BridgeEvent) {
        let _ = self.events.send(Event::Bridges(event));
    }

    fn show(&self, step: BridgeStep) {
        self.emit(BridgeEvent::Step {
            network: self.network.clone(),
            step,
        });
    }

    async fn open(&self) -> Result<Chat, Error> {
        Chat::open(&self.client, &self.bot, self.signals.clone()).await
    }

    async fn connect(
        self,
        service: &'static Service,
        method: String,
        mut answers: UnboundedReceiver<String>,
    ) {
        self.show(BridgeStep::Working);
        let ended = async {
            let mut chat = self.open().await?;
            let show = |step| self.show(step);
            let ended = login::run(&mut chat, service, &method, &mut answers, show).await;
            chat.mark_read().await;
            ended
        }
        .await;
        match ended {
            Ok(Ended::Connected) => {
                connected::set(&self.client, &self.network, true).await;
                self.show(BridgeStep::Connected);
                self.check().await;
                invites::join_waiting(&self.client, &self.bot).await;
            }
            Ok(Ended::Cancelled) => {}
            Ok(Ended::Refused(reason)) => self.show(BridgeStep::Failed(reason)),
            Err(error) => self.show(BridgeStep::Failed(error.sentence().into())),
        }
    }

    async fn disconnect(&self, login_id: &str) {
        let done = async {
            let mut chat = self.open().await?;
            chat.ask(format!("{LOG_OUT} {login_id}").trim()).await?;
            chat.answer().await?;
            chat.mark_read().await;
            Ok::<_, Error>(())
        }
        .await;
        match done {
            Ok(()) => self.check().await,
            Err(error) => self.emit(BridgeEvent::Failed(error)),
        }
    }

    async fn check(&self) {
        let state = self.logins().await.unwrap_or(BridgeState::NoAnswer);
        if state == BridgeState::Disconnected {
            connected::set(&self.client, &self.network, false).await;
        }
        self.emit(BridgeEvent::State {
            network: self.network.clone(),
            state,
        });
    }

    async fn logins(&self) -> Result<BridgeState, Error> {
        let mut chat = self.open().await?;
        chat.ask(LIST).await?;
        let mut answer = chat.answer().await?;
        if replies::knows_no_such_command(&answer) {
            chat.ask(PING).await?;
            answer = chat.answer().await?;
        }
        chat.mark_read().await;
        Ok(replies::read_logins(&answer))
    }
}
