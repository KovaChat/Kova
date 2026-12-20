use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, rgb};
use kith_core::{Emoji, Mention, SlashCommand, mention_query, suggest_people, suggest_rooms};

use crate::{
    avatar::{Avatar, Avatars},
    emoji::Completion,
    icons, people, theme,
};

use super::ChatView;

const USER_SIGIL: char = '@';
const AVATAR_SIZE: f32 = 20.0;

pub enum Suggestion {
    Emoji(Emoji),
    Mention(MentionItem),
    Command(&'static SlashCommand),
}

pub struct MentionItem {
    pub mention: Mention,
    label: SharedString,
    detail: SharedString,
    avatar: Option<Avatar>,
}

impl MentionItem {
    fn new(item: kith_core::Suggestion) -> Self {
        Self {
            mention: item.mention,
            label: item.label.into(),
            detail: item.detail.into(),
            avatar: item.id.map(|id| Avatar::new(&id, item.avatar)),
        }
    }
}

#[derive(Default)]
pub struct MentionState {
    drafted: Vec<Mention>,
    requested: Option<Arc<str>>,
}

impl ChatView {
    pub fn mention_completion(
        &mut self,
        text: &str,
        cursor: usize,
        cx: &mut Context<Self>,
    ) -> Option<Completion<Suggestion>> {
        let (range, sigil, query) = mention_query(text, cursor)?;
        let query = query.to_lowercase();
        let items = if sigil == USER_SIGIL {
            self.request_members();
            self.search_crowd(&query, cx);
            let nicknames = people::map(cx);
            suggest_people(
                &query,
                self.roster.members().chain(self.crowd.suggestions()),
                &self.user_id,
                &nicknames,
                self.may_here(|rights| rights.mention_room),
            )
        } else {
            let current = self.open_room.as_ref().map(|room| &*room.id);
            suggest_rooms(&query, &self.rooms, &self.spaces, current)
        };
        (!items.is_empty()).then(|| Completion {
            range,
            items: items
                .into_iter()
                .map(|item| Suggestion::Mention(MentionItem::new(item)))
                .collect(),
            selected: 0,
        })
    }

    fn request_members(&mut self) {
        let Some(room) = &self.open_room else {
            return;
        };
        if self.roster.is_empty() && self.mention.requested.as_ref() != Some(&room.id) {
            self.mention.requested = Some(room.id.clone());
            self.client.load_members(room.id.clone());
        }
    }

    pub fn insert_mention(
        &mut self,
        mention: Mention,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = format!("{} ", mention.text());
        self.composer
            .update(cx, |composer, cx| composer.insert(&text, window, cx));
        self.draft_mention(mention);
    }

    pub fn draft_mention(&mut self, mention: Mention) {
        if !self.mention.drafted.contains(&mention) {
            self.mention.drafted.push(mention);
        }
    }

    pub fn take_mentions(&mut self) -> Vec<Mention> {
        std::mem::take(&mut self.mention.drafted)
    }

    pub fn clear_mentions(&mut self) {
        self.mention.drafted.clear();
    }

    pub fn display_name(&self, user_id: &str) -> Option<Arc<str>> {
        self.roster
            .members()
            .chain(self.crowd.suggestions())
            .find(|member| &*member.user_id == user_id)
            .map(|member| member.name.clone())
    }
}

pub fn render_mention(item: &MentionItem, avatars: &Avatars) -> [AnyElement; 3] {
    let icon = match &item.avatar {
        Some(avatar) => avatars.render(avatar, AVATAR_SIZE),
        None => div()
            .flex_none()
            .w(px(AVATAR_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(icons::MENTION)
            .into_any_element(),
    };
    [
        icon,
        div()
            .flex_none()
            .max_w_1_2()
            .truncate()
            .text_color(rgb(theme::TEXT))
            .child(item.label.clone())
            .into_any_element(),
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(item.detail.clone())
            .into_any_element(),
    ]
}
