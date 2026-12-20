use std::sync::Arc;

use gpui::{Context, SharedString};
use jiff::{civil::Date, tz::TimeZone};
use kova_core::SearchRequest;

use crate::chat::ChatView;

use super::{Scope, query::Query};

const NO_ROOM: &str = "Open a room to search it.";

impl ChatView {
    pub(super) fn search_request(
        &self,
        query: &Query,
        id: u64,
        cx: &Context<Self>,
    ) -> Result<SearchRequest, SharedString> {
        let rooms = if query.rooms.is_empty() {
            self.scope_rooms()?
        } else {
            query
                .rooms
                .iter()
                .map(|name| self.room_named(name, cx))
                .collect::<Result<_, _>>()?
        };
        Ok(SearchRequest {
            id,
            terms: query.terms.clone(),
            rooms,
            senders: query
                .from
                .iter()
                .map(|name| self.user_named(name))
                .collect(),
            has_image: query.has_image,
            has_file: query.has_file,
            has_link: query.has_link,
            before_ms: query.before.and_then(|date| day_start(date, &self.zone)),
            after_ms: query
                .after
                .and_then(|date| date.tomorrow().ok())
                .and_then(|date| day_start(date, &self.zone)),
        })
    }

    fn scope_rooms(&self) -> Result<Vec<Arc<str>>, SharedString> {
        let joined = self
            .rooms
            .iter()
            .filter(|room| !room.is_space && !room.invited);
        let space = self
            .place
            .space()
            .and_then(|selected| self.spaces.iter().find(|space| &space.id == selected));
        match (self.search.scope, space) {
            (Scope::Room, _) => self
                .open_room
                .as_ref()
                .map(|room| vec![room.id.clone()])
                .ok_or_else(|| NO_ROOM.into()),
            (Scope::Space, Some(space)) => Ok(joined
                .filter(|room| space.rooms.contains(&room.id))
                .map(|room| room.id.clone())
                .collect()),
            (Scope::Space | Scope::All, _) => Ok(joined.map(|room| room.id.clone()).collect()),
        }
    }

    fn room_named(&self, name: &str, cx: &Context<Self>) -> Result<Arc<str>, SharedString> {
        self.rooms
            .iter()
            .filter(|room| !room.is_space && !room.invited)
            .find(|room| {
                room.name.eq_ignore_ascii_case(name)
                    || crate::people::room_name(room.direct_user.as_deref(), &room.name, cx)
                        .eq_ignore_ascii_case(name)
            })
            .map(|room| room.id.clone())
            .ok_or_else(|| format!("There is no room called {name}.").into())
    }

    fn user_named(&self, name: &str) -> Arc<str> {
        if name.contains(':') {
            return format!("@{name}").into();
        }
        let localpart = |user_id: &str| {
            user_id
                .trim_start_matches('@')
                .split(':')
                .next()
                .is_some_and(|local| local.eq_ignore_ascii_case(name))
        };
        if let Some(member) = self
            .roster
            .members()
            .find(|member| localpart(&member.user_id) || member.name.eq_ignore_ascii_case(name))
        {
            return member.user_id.clone();
        }
        let server = self
            .user_id
            .split_once(':')
            .map_or("", |(_, server)| server);
        format!("@{name}:{server}").into()
    }
}

pub fn day_start(date: Date, zone: &TimeZone) -> Option<u64> {
    let millisecond = date
        .to_zoned_datetime(zone.clone())
        .ok()?
        .timestamp()
        .as_millisecond();
    u64::try_from(millisecond).ok()
}
