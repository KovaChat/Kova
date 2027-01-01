use kova_platform::clock::Instant;
use std::{sync::Arc, time::Duration};

use gpui::{Context, Entity, SharedString, Window};
use kova_core::{
    CommandAction, Composed, Emoji, Mention, MessageId, PersonalDataChoice, expand_shortcodes,
    parse_command,
};

use crate::{emoji::EmojiStore, input::TextInput, people};

use super::{
    ChatView,
    bar::MESSAGE_WAIT,
    reason::Ask,
    timeline::{Content, Row, last_own_message},
};

const TYPING_REFRESH: Duration = Duration::from_secs(4);

pub enum Compose {
    New,
    Reply {
        id: MessageId,
        label: Option<SharedString>,
    },
    Edit {
        id: MessageId,
    },
}

impl ChatView {
    pub fn emoji_dialog_changed(&mut self, open: bool, cx: &mut Context<Self>) {
        if open {
            self.emoji_picker
                .update(cx, |picker, cx| picker.dismiss(cx));
        }
        self.refocus_composer = !open;
        cx.notify();
    }

    pub fn return_to_composer(&mut self, cx: &mut Context<Self>) {
        self.refocus_composer = true;
        cx.notify();
    }

    pub fn is_target(&self, id: &MessageId) -> bool {
        match &self.compose {
            Compose::Reply { id: target, .. } | Compose::Edit { id: target } => target == id,
            Compose::New => false,
        }
    }

    pub fn react(&mut self, index: usize, emoji: Emoji) {
        if let Some(Row::Message(row)) = self.row_at(index) {
            self.client.react(row.id.clone(), emoji);
        }
    }

    pub fn delete(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Row::Message(row)) = self.row_at(index) {
            self.ask_reason(Ask::Delete(row.id.clone()), window, cx);
        }
    }

    pub fn start_reply(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.may_write() {
            return;
        }
        self.activate_pane_of(index, cx);
        let Some(Row::Message(row)) = self.row_at(index) else {
            return;
        };
        self.compose = Compose::Reply {
            id: row.id.clone(),
            label: self.reply_label(&row.id, cx),
        };
        self.focus_composer(window, cx);
        cx.notify();
    }

    pub fn start_edit(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.activate_pane_of(index, cx);
        let Some(Row::Message(row)) = self.row_at(index) else {
            return;
        };
        if !self.may_edit(row) {
            return;
        }
        let (id, text) = (row.id.clone(), row.plain.clone());
        if let Content::Poll(poll) = &row.content {
            let (question, answers) = (poll.question(), poll.answers());
            self.edit_poll(id, &question, &answers, window, cx);
            return;
        }
        self.begin_edit(id, &text, window, cx);
    }

    pub fn edit_last(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.may_write() || !self.composer.read(cx).text().is_empty() {
            return false;
        }
        let Some(row) = last_own_message(self.active_rows()) else {
            return false;
        };
        let (id, text) = (row.id.clone(), row.plain.clone());
        self.begin_edit(id, &text, window, cx);
        true
    }

    pub fn composer_changed(
        &mut self,
        composer: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composer_error.take().is_some() {
            cx.notify();
        }
        if self.open_room.is_none() || self.update_completion(composer, window, cx) {
            return;
        }
        let empty = composer.read(cx).text().is_empty();
        if empty {
            if !composer.read(cx).has_history() {
                self.clear_mentions();
            }
            self.store_draft(cx);
        }
        if self.is_restored_draft(composer.read(cx).text()) {
            return;
        }
        if !empty {
            self.schedule_draft(cx);
        }
        match (empty, self.typing_sent) {
            (false, None) => self.send_typing(true),
            (false, Some(sent)) if sent.elapsed() >= TYPING_REFRESH => self.send_typing(true),
            (true, Some(_)) => self.send_typing(false),
            _ => {}
        }
    }

    pub fn typing_changed(
        &mut self,
        room_id: &str,
        users: Vec<(Arc<str>, Arc<str>)>,
        cx: &mut Context<Self>,
    ) {
        if self
            .open_room
            .as_ref()
            .is_some_and(|room| &*room.id == room_id)
        {
            self.typing = users
                .into_iter()
                .map(|(user_id, name)| people::nickname(&user_id, cx).cloned().unwrap_or(name))
                .collect();
            cx.notify();
        }
    }

    pub fn excluded_changed(
        &mut self,
        room_id: &str,
        users: Vec<(Arc<str>, Arc<str>)>,
        cx: &mut Context<Self>,
    ) {
        if self.is_open(room_id) {
            let names: Vec<&str> = users
                .iter()
                .map(|(user_id, name)| &**people::nickname(user_id, cx).unwrap_or(name))
                .collect();
            self.excluded = kova_core::excluded_sentence(&names).map(Into::into);
            cx.notify();
        }
    }

    fn send_typing(&mut self, typing: bool) {
        self.typing_sent = typing.then(Instant::now);
        self.client.typing(typing);
    }

    pub fn mention_user(
        &mut self,
        user_id: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.may_write() {
            return;
        }
        let mention = Mention::User {
            user_id: user_id.into(),
            name: self.display_name(user_id).unwrap_or_else(|| name.into()),
        };
        self.insert_mention(mention, window, cx);
        self.focus_composer(window, cx);
    }

    pub fn cancel_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.compose, Compose::Edit { .. }) {
            self.release_bar(Duration::ZERO, cx);
            self.composer
                .update(cx, |composer, cx| composer.clear(window, cx));
        }
        self.compose = Compose::New;
        self.schedule_draft(cx);
        cx.notify();
    }

    pub fn send_files(
        &mut self,
        composer: &Entity<TextInput>,
        choice: Option<PersonalDataChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let body = composer.read(cx).text().trim().to_string();
        let tone = cx.global::<EmojiStore>().settings().skin_tone;
        let body = expand_shortcodes(&body, tone).unwrap_or(body);
        let mut files = self.take_pending();
        if files.len() == 1 && matches!(self.compose, Compose::New) {
            self.send_file(files.remove(0), choice, Some(body));
        } else {
            if !body.is_empty() {
                let mentions = self.take_mentions();
                match std::mem::replace(&mut self.compose, Compose::New) {
                    Compose::Reply { id, .. } => self.send_text(body, Some(id), mentions),
                    _ => self.send_text(body, None, mentions),
                }
            }
            self.send_files_together(files, choice);
        }
        self.compose = Compose::New;
        self.release_bar(MESSAGE_WAIT, cx);
        self.completion = None;
        composer.update(cx, |composer, cx| composer.clear(window, cx));
        self.send_typing(false);
        cx.notify();
    }

    pub fn send(
        &mut self,
        composer: &Entity<TextInput>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.may_write() {
            return;
        }
        if self.recording.is_some() {
            self.send_recording(cx);
            return;
        }
        let body = composer.read(cx).text().trim().to_string();
        let sends_files = !self.pending.is_empty() && !matches!(self.compose, Compose::Edit { .. });
        if self.open_room.is_none() || (body.is_empty() && !sends_files) {
            return;
        }
        if sends_files {
            self.send_after_probe = self.is_probing();
            if self.send_after_probe {
                return;
            }
            if let Some(choice) = self.personal_choice(composer, cx) {
                self.send_files(composer, choice, window, cx);
            }
            return;
        }
        self.completion = None;
        let tone = cx.global::<EmojiStore>().settings().skin_tone;
        let body = expand_shortcodes(&body, tone).unwrap_or(body);
        let body = match (&self.compose, parse_command(&body)) {
            (Compose::Edit { .. }, _) => body,
            (_, Composed::Message(message)) => message.to_string(),
            (_, Composed::Invalid(hint)) => {
                self.command_failed(hint, cx);
                return;
            }
            (_, Composed::Command(_)) if !self.may_run(&body) => {
                self.command_failed("You don't have permission to do that in this room.", cx);
                return;
            }
            (_, Composed::Command(CommandAction::Poll(question))) => {
                self.compose = Compose::New;
                composer.update(cx, |composer, cx| composer.clear(window, cx));
                self.send_typing(false);
                self.open_poll(&question, window, cx);
                return;
            }
            (_, Composed::Command(action)) => {
                if self.run_command(action, window, cx) {
                    self.compose = Compose::New;
                    self.clear_mentions();
                    composer.update(cx, |composer, cx| composer.clear(window, cx));
                    self.send_typing(false);
                    cx.notify();
                }
                return;
            }
        };
        let mentions = self.take_mentions();
        let wait = match self.compose {
            Compose::Edit { .. } => Duration::ZERO,
            Compose::New | Compose::Reply { .. } => MESSAGE_WAIT,
        };
        self.release_bar(wait, cx);
        match std::mem::replace(&mut self.compose, Compose::New) {
            Compose::New => self.send_text(body, None, mentions),
            Compose::Reply { id, .. } => self.send_text(body, Some(id), mentions),
            Compose::Edit { id } => self.client.edit(id, body, mentions),
        }
        composer.update(cx, |composer, cx| composer.clear(window, cx));
        self.send_typing(false);
        cx.notify();
    }

    fn begin_edit(
        &mut self,
        id: MessageId,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compose = Compose::Edit { id };
        self.composer
            .update(cx, |composer, cx| composer.set_text(text, window, cx));
        self.focus_composer(window, cx);
        cx.notify();
    }

    fn focus_composer(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = gpui::Focusable::focus_handle(self.composer.read(cx), cx);
        window.focus(&focus, cx);
    }
}
