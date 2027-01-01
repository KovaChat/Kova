mod actor;
mod keywords;
mod ledger;

use std::sync::Arc;

use kova_platform::task::JoinHandle;
use matrix_sdk::{
    Client, NotificationSettingsError,
    event_handler::EventHandlerDropGuard,
    notification_settings::{IsEncrypted, IsOneToOne, NotificationSettings, RoomNotificationMode},
    ruma::{
        RoomId,
        push::{PredefinedOverrideRuleId, RuleKind},
    },
};
use matrix_sdk_ui::spaces::SpaceService;
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::{self, UnboundedSender};

use crate::{Event, account_data};

const ACTION: &str = "change notification settings";
const LEGACY_ROOM_MENTION_RULE: &str = ".m.rule.roomnotif";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationMode {
    AllMessages,
    MentionsAndKeywords,
    Mute,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRules {
    pub rooms: FxHashMap<Arc<str>, NotificationMode>,
    pub direct_default: NotificationMode,
    pub group_default: NotificationMode,
    pub room_mentions: bool,
    pub keywords: Vec<Arc<str>>,
    pub spaces: FxHashMap<Arc<str>, NotificationMode>,
    pub muted_until: FxHashMap<Arc<str>, Option<u64>>,
}

impl Default for NotificationRules {
    fn default() -> Self {
        Self {
            rooms: FxHashMap::default(),
            direct_default: NotificationMode::AllMessages,
            group_default: NotificationMode::AllMessages,
            room_mentions: true,
            keywords: Vec::new(),
            spaces: FxHashMap::default(),
            muted_until: FxHashMap::default(),
        }
    }
}

impl NotificationRules {
    pub fn room_mode(&self, room_id: &str) -> Option<NotificationMode> {
        self.rooms.get(room_id).copied()
    }

    pub fn is_muted(&self, room_id: &str) -> bool {
        self.room_mode(room_id) == Some(NotificationMode::Mute)
            || self.muted_until.contains_key(room_id)
    }
}

#[derive(Debug)]
pub enum NotificationCommand {
    SetRooms {
        room_ids: Vec<Arc<str>>,
        mode: Option<NotificationMode>,
    },
    SetSpace {
        space_id: Arc<str>,
        mode: Option<NotificationMode>,
    },
    Mute {
        id: Arc<str>,
        until_ms: Option<u64>,
    },
    Unmute(Arc<str>),
    SetDefault {
        direct: bool,
        mode: NotificationMode,
    },
    SetRoomMentions(bool),
    AddKeyword(String),
    RemoveKeyword(Arc<str>),
}

pub(crate) struct Notifications {
    inbox: UnboundedSender<NotificationCommand>,
    task: JoinHandle<()>,
    _handler: EventHandlerDropGuard,
}

impl Notifications {
    pub fn start(
        client: &Client,
        spaces: Arc<SpaceService>,
        events: UnboundedSender<Event>,
    ) -> Self {
        let (inbox, receiver) = mpsc::unbounded_channel();
        let (changed, remote) = mpsc::unbounded_channel();
        Self {
            _handler: account_data::watch(client, actor::EVENT_TYPE, move |content| {
                let _ = changed.send(content);
            }),
            task: kova_platform::task::spawn(actor::run(
                client.clone(),
                spaces,
                receiver,
                remote,
                events,
            )),
            inbox,
        }
    }

    pub fn handle(&self, command: NotificationCommand) {
        let _ = self.inbox.send(command);
    }
}

impl Drop for Notifications {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn apply(
    settings: &NotificationSettings,
    command: NotificationCommand,
) -> Result<(), NotificationSettingsError> {
    match command {
        NotificationCommand::SetDefault { direct, mode } => {
            for encrypted in [IsEncrypted::Yes, IsEncrypted::No] {
                settings
                    .set_default_room_notification_mode(
                        encrypted,
                        IsOneToOne::from(direct),
                        to_sdk(mode),
                    )
                    .await?;
            }
        }
        NotificationCommand::SetRoomMentions(enabled) => {
            for rule in [
                PredefinedOverrideRuleId::IsRoomMention.as_str(),
                LEGACY_ROOM_MENTION_RULE,
            ] {
                match settings
                    .set_push_rule_enabled(RuleKind::Override, rule, enabled)
                    .await
                {
                    Ok(()) | Err(NotificationSettingsError::RuleNotFound(_)) => {}
                    Err(error) => return Err(error),
                }
            }
        }
        NotificationCommand::AddKeyword(keyword) => {
            let keyword = keyword.trim();
            if !keyword.is_empty() {
                settings.add_keyword(keyword.to_owned()).await?;
            }
        }
        NotificationCommand::RemoveKeyword(keyword) => settings.remove_keyword(&keyword).await?,
        NotificationCommand::SetRooms { .. }
        | NotificationCommand::SetSpace { .. }
        | NotificationCommand::Mute { .. }
        | NotificationCommand::Unmute(_) => {}
    }
    Ok(())
}

async fn set_mode(
    settings: &NotificationSettings,
    room_id: &str,
    mode: Option<NotificationMode>,
) -> Result<(), NotificationSettingsError> {
    let Ok(room_id) = <&RoomId>::try_from(room_id) else {
        return Ok(());
    };
    match mode {
        Some(mode) => {
            settings
                .set_room_notification_mode(room_id, to_sdk(mode))
                .await
        }
        None => settings.delete_user_defined_room_rules(room_id).await,
    }
}

async fn default_rules(settings: &NotificationSettings) -> NotificationRules {
    let mut rooms = FxHashMap::default();
    for room_id in settings.get_rooms_with_user_defined_rules(Some(true)).await {
        let Ok(id) = <&RoomId>::try_from(room_id.as_str()) else {
            continue;
        };
        if let Some(mode) = settings.get_user_defined_room_notification_mode(id).await {
            rooms.insert(Arc::from(room_id), from_sdk(mode));
        }
    }
    let default_for = |one_to_one| {
        settings.get_default_room_notification_mode(IsEncrypted::Yes, IsOneToOne::from(one_to_one))
    };
    NotificationRules {
        rooms,
        direct_default: from_sdk(default_for(true).await),
        group_default: from_sdk(default_for(false).await),
        room_mentions: settings
            .is_push_rule_enabled(RuleKind::Override, PredefinedOverrideRuleId::IsRoomMention)
            .await
            .unwrap_or(true),
        keywords: settings
            .enabled_keywords()
            .await
            .into_iter()
            .map(Arc::from)
            .collect(),
        ..NotificationRules::default()
    }
}

fn to_sdk(mode: NotificationMode) -> RoomNotificationMode {
    match mode {
        NotificationMode::AllMessages => RoomNotificationMode::AllMessages,
        NotificationMode::MentionsAndKeywords => RoomNotificationMode::MentionsAndKeywordsOnly,
        NotificationMode::Mute => RoomNotificationMode::Mute,
    }
}

fn from_sdk(mode: RoomNotificationMode) -> NotificationMode {
    match mode {
        RoomNotificationMode::AllMessages => NotificationMode::AllMessages,
        RoomNotificationMode::MentionsAndKeywordsOnly => NotificationMode::MentionsAndKeywords,
        RoomNotificationMode::Mute => NotificationMode::Mute,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_is_muted_by_its_own_mode_only() {
        let mut rules = NotificationRules::default();
        rules
            .rooms
            .insert("!muted:localhost".into(), NotificationMode::Mute);
        assert!(rules.is_muted("!muted:localhost"));
        assert!(!rules.is_muted("!group:localhost"));
    }
}
