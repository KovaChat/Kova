use matrix_sdk::{Room, ruma::OwnedUserId};
use matrix_sdk_ui::timeline::TimelineItem as SdkTimelineItem;
use tokio::sync::broadcast;

use super::{
    Change, MediaVisibility, Previews,
    conceal::{conceal, has_own_picture},
    current,
};
use crate::{Message, TimelineItem, timeline_item};

#[derive(Clone)]
pub(crate) struct Curtain {
    own_user: OwnedUserId,
    room: Option<Room>,
    previews: Option<Previews>,
}

impl Curtain {
    pub async fn new(room: &Room) -> Self {
        let previews = current();
        if let Some(previews) = &previews {
            previews.prepare(room).await;
        }
        Self {
            own_user: room.own_user_id().to_owned(),
            room: Some(room.clone()),
            previews,
        }
    }

    pub fn for_stranger(own_user: OwnedUserId, room: Option<Room>) -> Self {
        Self {
            own_user,
            room,
            previews: current(),
        }
    }

    pub fn changes(&self) -> Option<broadcast::Receiver<Change>> {
        self.previews.as_ref().map(Previews::changes)
    }

    pub fn item(&self, item: &SdkTimelineItem) -> TimelineItem {
        let mut item = timeline_item::convert(item, &self.own_user);
        if let TimelineItem::Message(message) = &mut item {
            self.draw(message);
        }
        item
    }

    pub fn draw(&self, message: &mut Message) {
        let chosen = message.id.event_id().and_then(|event_id| {
            let previews = self.previews.as_ref()?;
            previews.choice(event_id)
        });
        let shown = chosen.unwrap_or_else(|| message.own || self.shows());
        if !shown {
            conceal(message);
        } else if chosen.is_some() || has_own_picture(&message.body) {
            message.media = MediaVisibility::Shown;
        }
    }

    fn shows(&self) -> bool {
        let rule = self.room.as_ref().and_then(|room| room.join_rule());
        let room_id = self.room.as_ref().map(|room| room.room_id());
        self.previews.as_ref().is_some_and(|previews| {
            previews.shows(room_id, rule.as_ref().map(|rule| rule.as_str()))
        })
    }
}
