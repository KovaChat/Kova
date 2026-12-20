use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, App, BorrowAppContext, Context, Entity, Pixels, Point, SharedString, Window, div,
    prelude::*, rgb,
};
use kith_core::{
    MessageId, SUGGESTION_LIMIT, finished_shortcode, mention_query, search_emoji, shortcode_query,
};

use crate::{
    call::SoundboardView,
    emoji::{Completion, EmojiStore, Picked, PickedSticker, insert_text, render_emoji},
    input::TextInput,
    people, theme,
};

use super::{
    ChatView, commands,
    mention::{Suggestion, render_mention},
    timeline::Row,
};

const MAX_NAMES: usize = 5;
const MXC_PREFIX: &str = "mxc://";
const ROW_HEIGHT: f32 = 28.0;
const LIST_PADDING: f32 = 6.0;
const ROW_PADDING: f32 = 8.0;
const EMOJI_SIZE: f32 = 20.0;

#[derive(Default)]
pub enum PickerTarget {
    #[default]
    Composer,
    Reaction(MessageId),
    Sound,
}

impl ChatView {
    pub fn open_emoji_picker(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.open_room.is_none() || !self.may_write() {
            return;
        }
        self.picker_target = PickerTarget::Composer;
        self.refocus_composer = false;
        let stickers = self.may_here(|rights| rights.send_stickers);
        self.emoji_picker
            .update(cx, |picker, cx| picker.open(position, stickers, window, cx));
    }

    pub fn open_reaction_picker(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Row::Message(row)) = self.row_at(index) {
            let id = row.id.clone();
            self.open_reaction_picker_for(id, position, window, cx);
        }
    }

    pub fn open_reaction_picker_for(
        &mut self,
        id: MessageId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker_target = PickerTarget::Reaction(id);
        self.refocus_composer = false;
        self.emoji_picker
            .update(cx, |picker, cx| picker.open(position, false, window, cx));
    }

    pub fn picker_is_allowed(&self) -> bool {
        match self.picker_target {
            PickerTarget::Composer => self.may_write(),
            PickerTarget::Reaction(_) => self.may_here(|rights| rights.react),
            PickerTarget::Sound => true,
        }
    }

    pub fn soundboard(&self, cx: &App) -> Entity<SoundboardView> {
        self.call.read(cx).soundboard.clone()
    }

    pub fn open_sound_picker(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker_target = PickerTarget::Sound;
        self.refocus_composer = false;
        self.emoji_picker
            .update(cx, |picker, cx| picker.open(position, false, window, cx));
    }

    pub fn emoji_picked(&mut self, picked: &Picked, window: &mut Window, cx: &mut Context<Self>) {
        match &self.picker_target {
            PickerTarget::Reaction(id) => self.client.react(id.clone(), picked.emoji.clone()),
            PickerTarget::Sound => {
                let (board, emoji) = (self.soundboard(cx), picked.emoji.clone());
                board.update(cx, |board, cx| board.emoji_picked(Some(emoji), cx));
            }
            PickerTarget::Composer => {
                let text = insert_text(&picked.emoji);
                self.composer
                    .update(cx, |composer, cx| composer.insert(&text, window, cx));
            }
        }
    }

    pub fn sticker_picked(&mut self, picked: &PickedSticker) {
        if self.open_room.is_some() && self.may_here(|rights| rights.send_stickers) {
            self.send_sticker_to(picked.sticker.clone());
        }
    }

    pub fn picker_closed(&mut self, cx: &mut Context<Self>) {
        let for_sound = matches!(self.picker_target, PickerTarget::Sound);
        self.picker_target = PickerTarget::Composer;
        self.refocus_composer = !for_sound && crate::emoji::dialog(cx).is_none();
        cx.notify();
    }

    pub fn update_completion(
        &mut self,
        composer: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let tone = cx.global::<EmojiStore>().settings().skin_tone;
        let (text, cursor, restored) = {
            let composer = composer.read(cx);
            let text = composer.text().to_string();
            (text, composer.cursor(), composer.was_restored())
        };
        if !restored && let Some((range, emoji)) = finished_shortcode(&text, cursor, tone) {
            self.completion = None;
            composer.update(cx, |composer, cx| {
                composer.replace_range(range, emoji, window, cx)
            });
            return true;
        }
        self.complete_at(&text, cursor, cx);
        false
    }

    pub fn refresh_emoji(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.text().to_string(), composer.cursor())
        };
        if shortcode_query(&text, cursor).is_some() {
            self.complete_at(&text, cursor, cx);
        }
    }

    pub fn refresh_mentions(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.text().to_string(), composer.cursor())
        };
        if mention_query(&text, cursor).is_some() {
            self.complete_at(&text, cursor, cx);
        }
    }

    fn complete_at(&mut self, text: &str, cursor: usize, cx: &mut Context<Self>) {
        let had = self.completion.take().is_some();
        if let Some((range, query)) = shortcode_query(text, cursor) {
            cx.update_global::<EmojiStore, _>(|store, _| store.ensure_packs());
            let store = cx.global::<EmojiStore>();
            let settings = store.settings();
            let items = search_emoji(
                query,
                store.packs(),
                &settings.favorites,
                settings.skin_tone,
                SUGGESTION_LIMIT,
            );
            if !items.is_empty() {
                self.completion = Some(Completion {
                    range,
                    items: items.into_iter().map(Suggestion::Emoji).collect(),
                    selected: 0,
                });
            }
        } else {
            self.completion = self
                .command_completion(text, cursor)
                .or_else(|| self.mention_completion(text, cursor, cx));
        }
        if had || self.completion.is_some() {
            cx.notify();
        }
    }

    pub fn step_completion(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(completion) = &mut self.completion {
            completion.step(forward);
            cx.notify();
        }
    }

    pub fn dismiss_completion(&mut self, cx: &mut Context<Self>) {
        if self.completion.take().is_some() {
            cx.notify();
        }
    }

    pub fn accept_completion(
        &mut self,
        choice: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mut completion) = self.completion.take() else {
            return;
        };
        let index = choice.unwrap_or(completion.selected);
        if index >= completion.items.len() {
            return;
        }
        let text = match completion.items.swap_remove(index) {
            Suggestion::Emoji(emoji) => {
                let text = insert_text(&emoji);
                cx.global::<EmojiStore>()
                    .command(kith_core::EmojiCommand::Used(emoji));
                text
            }
            Suggestion::Mention(item) => {
                let text = format!("{} ", item.mention.text());
                self.draft_mention(item.mention);
                text
            }
            Suggestion::Command(command) => command.insert_text(),
        };
        self.composer.update(cx, |composer, cx| {
            composer.replace_range(completion.range.clone(), &text, window, cx)
        });
        self.completion = None;
        cx.notify();
    }

    pub fn render_completion(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let completion = self.completion.as_ref()?;
        Some(
            div()
                .flex()
                .flex_col()
                .mb(px(ROW_PADDING / 2.0))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::POPOVER_LINE))
                .rounded(px(theme::PANEL_RADIUS))
                .p(px(LIST_PADDING))
                .children(completion.items.iter().enumerate().map(|(index, item)| {
                    let row = div()
                        .id(("emoji-completion", index))
                        .flex()
                        .items_center()
                        .gap(px(ROW_PADDING))
                        .h(px(ROW_HEIGHT))
                        .px(px(ROW_PADDING))
                        .rounded(px(theme::RADIUS))
                        .cursor_pointer()
                        .when(index == completion.selected, |this| {
                            this.bg(rgb(theme::SELECTED))
                        })
                        .hover(|style| style.bg(rgb(theme::FIELD)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.accept_completion(Some(index), window, cx)
                        }));
                    match item {
                        Suggestion::Emoji(emoji) => {
                            let label: SharedString = emoji
                                .shortcode
                                .as_ref()
                                .map_or_else(|| emoji.key.to_string(), |code| format!(":{code}:"))
                                .into();
                            row.child(render_emoji(emoji, EMOJI_SIZE, cx))
                                .child(div().min_w_0().truncate().child(label))
                        }
                        Suggestion::Mention(item) => {
                            row.children(render_mention(item, &self.avatars))
                        }
                        Suggestion::Command(command) => {
                            row.children(commands::render_command(command))
                        }
                    }
                }))
                .into_any_element(),
        )
    }

    pub fn reaction_tooltip(&self, senders: &[Arc<str>], key: &str, cx: &App) -> SharedString {
        let names: Vec<SharedString> = senders
            .iter()
            .take(MAX_NAMES)
            .map(|user_id| {
                if **user_id == *self.user_id {
                    "You".into()
                } else {
                    let fallback = self
                        .member_name(user_id)
                        .unwrap_or_else(|| user_id.clone().into());
                    people::name(user_id, fallback, cx)
                }
            })
            .collect();
        let label = if key.starts_with(MXC_PREFIX) {
            cx.global::<EmojiStore>()
                .shortcode_of(key)
                .map_or_else(|| "a custom emoji".to_string(), |code| format!(":{code}:"))
        } else {
            key.to_string()
        };
        let others = senders.len().saturating_sub(MAX_NAMES);
        format!("{} reacted with {label}", join_names(&names, others)).into()
    }
}

fn join_names(names: &[SharedString], others: usize) -> String {
    let mut parts: Vec<String> = names.iter().map(ToString::to_string).collect();
    match others {
        0 => {}
        1 => parts.push("1 other".into()),
        _ => parts.push(format!("{others} others")),
    }
    match parts.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactor_names_join_like_a_sentence() {
        let names: Vec<SharedString> = vec!["alice".into(), "bob".into(), "carol".into()];
        assert_eq!(join_names(&names[..1], 0), "alice");
        assert_eq!(join_names(&names[..2], 0), "alice and bob");
        assert_eq!(join_names(&names, 0), "alice, bob and carol");
        assert_eq!(join_names(&names[..2], 1), "alice, bob and 1 other");
        assert_eq!(join_names(&names[..1], 4), "alice and 4 others");
    }
}
