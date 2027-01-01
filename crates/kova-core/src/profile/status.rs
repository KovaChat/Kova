use std::{sync::Arc, time::Duration};

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client,
    event_handler::EventHandlerDropGuard,
    ruma::{api::FeatureFlag, presence::PresenceState},
};
use serde::{Deserialize, Serialize};
use tokio::{sync::mpsc::UnboundedSender, sync::watch};

use crate::one_line::line;
use crate::{Error, Event, account_data, awake::watch_awake, error, idle::watch_away};

use super::{
    Presence, ProfileEvent,
    presence::{self, Poll, PresenceWatcher},
    send,
};

const CHOICE_EVENT: &str = "dev.kova.presence";
const SET_ACTION: &str = "set your status";
const BUSY_FEATURE: &str = "org.matrix.msc3026.busy_presence";
pub(super) const BUSY_STATE: &str = "org.matrix.msc3026.busy";
const RETRY_DELAY: Duration = Duration::from_secs(5);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    #[serde(default)]
    presence: PresenceState,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    do_not_disturb: bool,
}

impl Choice {
    fn new(presence: Presence, status: Option<String>) -> Self {
        Self {
            presence: match presence {
                Presence::Online => PresenceState::Online,
                Presence::Idle | Presence::DoNotDisturb => PresenceState::Unavailable,
                Presence::Offline => PresenceState::Offline,
            },
            status: status
                .map(|status| status.trim().to_owned())
                .filter(|status| !status.is_empty()),
            do_not_disturb: presence == Presence::DoNotDisturb,
        }
    }

    pub fn presence(&self) -> Presence {
        match self.presence {
            _ if self.do_not_disturb => Presence::DoNotDisturb,
            PresenceState::Offline => Presence::Offline,
            PresenceState::Unavailable => Presence::Idle,
            _ => Presence::Online,
        }
    }

    fn shown_state(&self, busy_supported: bool, away: bool) -> PresenceState {
        match self.presence() {
            Presence::DoNotDisturb if busy_supported => PresenceState::from(BUSY_STATE),
            Presence::Online if away => PresenceState::Unavailable,
            _ => self.presence.clone(),
        }
    }

    pub fn status(&self) -> Option<Arc<str>> {
        self.status.as_deref().and_then(line)
    }
}

#[derive(Clone, Default)]
pub(crate) struct OwnStatus {
    choice: Arc<watch::Sender<Choice>>,
    supported: Arc<watch::Sender<Option<bool>>>,
}

impl OwnStatus {
    pub fn do_not_disturb(&self) -> bool {
        self.choice.borrow().do_not_disturb
    }

    pub fn choice(&self) -> Choice {
        self.choice.borrow().clone()
    }

    pub async fn is_supported(&self) -> bool {
        self.supported
            .subscribe()
            .wait_for(Option::is_some)
            .await
            .is_ok_and(|supported| *supported == Some(true))
    }

    pub async fn set(
        &self,
        client: &Client,
        presence: Presence,
        status: Option<String>,
    ) -> Result<(), Error> {
        let choice = Choice::new(presence, status);
        let content =
            serde_json::to_value(&choice).map_err(|error| Error::matrix(SET_ACTION)(&error))?;
        account_data::write(client, CHOICE_EVENT, &content, SET_ACTION).await?;
        self.replace(choice);
        Ok(())
    }

    fn replace(&self, choice: Choice) {
        self.choice.send_if_modified(|current| {
            let changed = *current != choice;
            *current = choice;
            changed
        });
    }
}

pub(crate) struct StatusTask {
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl StatusTask {
    pub fn start(
        client: &Client,
        own: &OwnStatus,
        watcher: PresenceWatcher,
        events: UnboundedSender<Event>,
    ) -> Self {
        let remote = own.clone();
        Self {
            _handler: account_data::watch(client, CHOICE_EVENT, move |content| {
                remote.replace(serde_json::from_value(content).unwrap_or_default());
            }),
            task: kova_platform::task::spawn(run(client.clone(), own.clone(), watcher, events)),
        }
    }
}

impl Drop for StatusTask {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(
    client: Client,
    own: OwnStatus,
    watcher: PresenceWatcher,
    events: UnboundedSender<Event>,
) {
    let own_user = client.user_id().expect("session is logged in").to_string();
    let mut pauses = watcher.pauses();
    let mut choices = own.choice.subscribe();
    let mut aways = watch_away();
    let mut awakes = watch_awake();
    if let Some(content) = account_data::read(&client, CHOICE_EVENT).await {
        own.replace(serde_json::from_value(content).unwrap_or_default());
    }
    let busy_supported = client
        .unstable_features()
        .await
        .is_ok_and(|features| features.contains(&FeatureFlag::from(BUSY_FEATURE)));
    let mut poll = Poll::default();
    let mut supported = None;
    let mut started = false;
    let mut delay = RETRY_DELAY;
    loop {
        let choice = choices.borrow_and_update().clone();
        send(
            &events,
            ProfileEvent::OwnStatus {
                presence: choice.presence(),
                status: choice.status(),
            },
        );
        let state = choice.shown_state(busy_supported, *aways.borrow());
        if *awakes.borrow() {
            let _ = client
                .set_presence(state, choice.status.clone(), true)
                .await;
        }
        if std::mem::replace(&mut started, true) {
            poll.state_changed();
        }
        loop {
            let awake = *awakes.borrow_and_update();
            let shown = choice.shown_state(busy_supported, *aways.borrow_and_update());
            let state = if awake { shown } else { PresenceState::Offline };
            let paused = *pauses.borrow_and_update();
            let silent =
                supported == Some(false) || !awake || (paused && state == PresenceState::Offline);
            let _ = client.set_presence(state.clone(), None, false).await;
            let result = tokio::select! {
                changed = choices.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    break;
                }
                Ok(()) = aways.changed() => continue,
                Ok(()) = pauses.changed() => continue,
                Ok(()) = awakes.changed() => continue,
                result = poll.run(&client, &state, paused), if !silent => result,
            };
            match result {
                Ok(changes) => {
                    delay = RETRY_DELAY;
                    if supported.is_none() {
                        let found = changes.iter().any(|(user, _)| **user == *own_user)
                            || presence::enabled(&client).await == Some(true);
                        own.supported.send_replace(Some(found));
                        if found || state != PresenceState::Offline {
                            supported = Some(found);
                        }
                    }
                    if !paused {
                        watcher.received(changes);
                    }
                }
                Err(error) => {
                    if supported.is_none() {
                        own.supported.send_replace(Some(false));
                    }
                    if !error::is_unreachable(&error) && !error::is_server_fault(&error) {
                        supported = Some(false);
                    }
                    poll.wait(delay);
                    delay = (delay * 2).min(MAX_RETRY_DELAY);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_online_user_turns_idle_when_away() {
        let shown = |presence, away| Choice::new(presence, None).shown_state(true, away);
        assert_eq!(shown(Presence::Online, true), PresenceState::Unavailable);
        assert_eq!(shown(Presence::Online, false), PresenceState::Online);
        assert_eq!(shown(Presence::Offline, true), PresenceState::Offline);
        assert_eq!(
            shown(Presence::DoNotDisturb, true),
            PresenceState::from(BUSY_STATE)
        );
    }

    #[test]
    fn do_not_disturb_survives_the_account_data_round_trip() {
        let choice = Choice::new(Presence::DoNotDisturb, Some(" busy ".into()));
        let read: Choice = serde_json::from_value(serde_json::to_value(&choice).unwrap()).unwrap();
        assert_eq!(read.presence(), Presence::DoNotDisturb);
        assert_eq!(read.status().as_deref(), Some("busy"));
        let older: Choice =
            serde_json::from_str(r#"{"presence":"unavailable","status":" "}"#).unwrap();
        assert_eq!(older.presence(), Presence::Idle);
        assert_eq!(older.status(), None);
        assert_eq!(Choice::default().presence(), Presence::Online);
    }
}
