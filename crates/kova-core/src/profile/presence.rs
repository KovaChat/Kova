use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use kova_platform::time::Instant;
use matrix_sdk::{
    Client, HttpError,
    config::RequestConfig,
    ruma::{
        UserId,
        api::client::{
            filter::{Filter, FilterDefinition, RoomFilter},
            presence::get_presence,
            sync::sync_events::v3,
        },
        presence::PresenceState,
    },
};
use rustc_hash::{FxHashMap, FxHashSet};
use tokio::{sync::mpsc::UnboundedSender, sync::watch};

use crate::one_line::line;
use crate::{Event, clock, error};

use super::{Presence, PresenceInfo, ProfileEvent, send, status::BUSY_STATE};

const POLL_TIMEOUT: Duration = Duration::from_secs(50);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_secs(5);
const STATE_INTERVAL: Duration = Duration::from_secs(11);
const MINUTE_MS: u64 = 60_000;

#[derive(Default)]
struct People {
    known: FxHashMap<Arc<str>, PresenceInfo>,
    watched: FxHashSet<Arc<str>>,
    loaded: bool,
}

#[derive(Clone)]
pub(crate) struct PresenceWatcher {
    people: Arc<Mutex<People>>,
    paused: Arc<watch::Sender<bool>>,
    events: UnboundedSender<Event>,
}

impl PresenceWatcher {
    pub fn new(events: UnboundedSender<Event>) -> Self {
        Self {
            people: Arc::default(),
            paused: Arc::default(),
            events,
        }
    }

    pub fn pause(&self, paused: bool) {
        self.paused.send_if_modified(|current| {
            let changed = *current != paused;
            *current = paused;
            changed
        });
    }

    pub fn pauses(&self) -> watch::Receiver<bool> {
        self.paused.subscribe()
    }

    pub fn watch(&self, users: Vec<Arc<str>>) {
        let mut people = self.lock();
        people.watched = users.into_iter().collect();
        if people.loaded {
            self.send_watched(&people);
        }
    }

    pub async fn load_one(&self, client: &Client, user_id: &Arc<str>) {
        let known = self.lock().known.get(user_id).cloned();
        let info = match (known, UserId::parse(&**user_id)) {
            (Some(known), _) => known,
            (None, Ok(user)) => match fetch(client, &user).await {
                Some(info) => info,
                None => return,
            },
            (None, Err(_)) => return,
        };
        self.send(vec![(user_id.clone(), info)]);
    }

    pub fn received(&self, changes: Vec<(Arc<str>, PresenceInfo)>) {
        let mut people = self.lock();
        let first = !std::mem::replace(&mut people.loaded, true);
        let mut shown = Vec::new();
        for (user, info) in changes {
            if people.known.get(&user) == Some(&info) {
                continue;
            }
            if people.watched.contains(&user) {
                shown.push((user.clone(), info.clone()));
            }
            if info == PresenceInfo::default() {
                people.known.remove(&user);
            } else {
                people.known.insert(user, info);
            }
        }
        if first {
            self.send_watched(&people);
        } else {
            self.send(shown);
        }
    }

    fn send_watched(&self, people: &People) {
        let shown = people.watched.iter().map(|user| {
            let info = people.known.get(user).cloned().unwrap_or_default();
            (user.clone(), info)
        });
        self.send(shown.collect());
    }

    fn send(&self, changes: Vec<(Arc<str>, PresenceInfo)>) {
        if !changes.is_empty() {
            send(&self.events, ProfileEvent::Presence(changes));
        }
    }

    fn lock(&self) -> MutexGuard<'_, People> {
        self.people.lock().expect("presence lock is not poisoned")
    }
}

#[derive(Default)]
pub struct Poll {
    latest: Option<String>,
    seen: Option<String>,
    next: Option<Instant>,
    sent: Option<PresenceState>,
    sent_at: Option<Instant>,
}

impl Poll {
    pub async fn run(
        &mut self,
        client: &Client,
        state: &PresenceState,
        paused: bool,
    ) -> Result<Vec<(Arc<str>, PresenceInfo)>, HttpError> {
        if let Some(next) = self.next {
            kova_platform::time::sleep_until(next).await;
        }
        if self.sent.as_ref() != Some(state)
            && let Some(sent_at) = self.sent_at
        {
            kova_platform::time::sleep_until(sent_at + STATE_INTERVAL).await;
        }
        self.next = Some(Instant::now() + POLL_INTERVAL);
        self.sent = Some(state.clone());
        self.sent_at = Some(Instant::now());
        let mut request = v3::Request::new();
        request.filter = Some(v3::Filter::FilterDefinition(filter(paused)));
        request.since = if paused { &self.latest } else { &self.seen }.clone();
        request.timeout = Some(POLL_TIMEOUT);
        request.set_presence = match state.as_str() {
            BUSY_STATE => PresenceState::Online,
            _ => state.clone(),
        };
        let config = RequestConfig::new()
            .timeout(POLL_TIMEOUT + ANSWER_TIMEOUT)
            .disable_retry();
        let response = client.send(request).with_request_config(config).await?;
        if response.to_device.events.is_empty() {
            if !paused {
                self.seen = Some(response.next_batch.clone());
            }
            self.latest = Some(response.next_batch);
        }
        let now = clock::now_ms();
        Ok(response
            .presence
            .events
            .iter()
            .filter_map(|event| {
                let event = event.deserialize().ok()?;
                let content = event.content;
                let ago = content
                    .last_active_ago
                    .map(|ago| Duration::from_millis(ago.into()));
                let info = info(&content.presence, ago, content.status_msg, now);
                Some((event.sender.as_str().into(), info))
            })
            .collect())
    }

    pub fn state_changed(&mut self) {
        self.sent = None;
        self.sent_at = Some(Instant::now());
    }

    pub fn wait(&mut self, delay: Duration) {
        self.next = Some(Instant::now() + delay);
    }
}

fn filter(paused: bool) -> FilterDefinition {
    let mut presence = if paused {
        Filter::ignore_all()
    } else {
        Filter::default()
    };
    presence.not_types = vec![format!("dev.kova.{}", clock::now_ms())];
    let mut filter = FilterDefinition::default();
    filter.presence = presence;
    filter.account_data = Filter::ignore_all();
    filter.room = RoomFilter::ignore_all();
    filter
}

async fn fetch(client: &Client, user: &UserId) -> Option<PresenceInfo> {
    let response = client
        .send(get_presence::v3::Request::new(user.to_owned()))
        .await
        .ok()?;
    Some(info(
        &response.presence,
        response.last_active_ago,
        response.status_msg,
        clock::now_ms(),
    ))
}

fn info(
    state: &PresenceState,
    last_active_ago: Option<Duration>,
    status: Option<String>,
    now_ms: u64,
) -> PresenceInfo {
    PresenceInfo {
        presence: from_state(state),
        last_active_ms: last_active_ago.map(|ago| {
            let at = now_ms.saturating_sub(u64::try_from(ago.as_millis()).unwrap_or(u64::MAX));
            at / MINUTE_MS * MINUTE_MS
        }),
        status: status.as_deref().and_then(line),
    }
}

fn from_state(state: &PresenceState) -> Presence {
    match state {
        PresenceState::Online => Presence::Online,
        PresenceState::Unavailable => Presence::Idle,
        state if state.as_str() == BUSY_STATE => Presence::DoNotDisturb,
        _ => Presence::Offline,
    }
}

pub async fn enabled(client: &Client) -> Option<bool> {
    let user = client.user_id()?;
    match client
        .send(get_presence::v3::Request::new(user.to_owned()))
        .await
    {
        Ok(response) => {
            Some(response.presence != PresenceState::Offline || response.last_active_ago.is_some())
        }
        Err(error) if error::is_unreachable(&error) || error::is_server_fault(&error) => None,
        Err(_) => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_states_map_to_discord_states_and_round_to_the_minute() {
        let now = 10 * MINUTE_MS + 30_000;
        let online = info(
            &PresenceState::Online,
            Some(Duration::from_secs(20)),
            Some(" busy ".into()),
            now,
        );
        assert_eq!(online.presence, Presence::Online);
        assert_eq!(online.last_active_ms, Some(10 * MINUTE_MS));
        assert_eq!(online.status.as_deref(), Some("busy"));
        let idle = info(&PresenceState::Unavailable, None, Some("  ".into()), now);
        assert_eq!(idle.presence, Presence::Idle);
        assert_eq!(idle.status, None);
        assert_eq!(
            info(&PresenceState::Offline, None, None, now).presence,
            Presence::Offline
        );
        assert_eq!(
            from_state(&PresenceState::from(BUSY_STATE)),
            Presence::DoNotDisturb
        );
    }
}
