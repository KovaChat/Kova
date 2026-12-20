use std::{path::PathBuf, sync::Arc};

use gpui::{App, Context, Entity, SharedString, Window, prelude::*};
use kova_core::{
    Access, AvatarChange, History, MediaRef, RoomSettings, ServerCommand, SettingsUpdate,
};

use crate::{avatar::Avatar, input::TextInput};

use super::{
    super::{ChatView, rights::Rights},
    panel::{Change, panel},
    text_input,
};

pub struct Overview {
    pub(super) settings: Option<RoomSettings>,
    pub(super) name: Entity<TextInput>,
    pub(super) topic: Entity<TextInput>,
    pub avatar: AvatarChange,
    pub(super) uploaded: Option<PathBuf>,
    pub(super) access: Access,
    pub(super) allowed: Vec<Arc<str>>,
    pub(super) encrypted: bool,
    pub(super) history: History,
    pub(super) guests: bool,
}

impl Overview {
    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        let topic = cx.new(|cx| TextInput::multi_line("What is it about?", cx));
        Self {
            settings: None,
            name: text_input("Name", false, window, cx),
            topic,
            avatar: AvatarChange::Keep,
            uploaded: None,
            access: Access::InviteOnly,
            allowed: Vec::new(),
            encrypted: false,
            history: History::Members,
            guests: false,
        }
    }

    pub fn inputs(&self) -> [&Entity<TextInput>; 2] {
        [&self.name, &self.topic]
    }

    pub fn loaded(
        &mut self,
        settings: RoomSettings,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) {
        self.settings = Some(settings);
        self.reset(window, cx);
    }

    pub(super) fn reset(&mut self, window: &mut Window, cx: &mut Context<ChatView>) {
        let Some(settings) = &self.settings else {
            return;
        };
        self.name
            .update(cx, |input, cx| input.set_text(&settings.name, window, cx));
        self.topic
            .update(cx, |input, cx| input.set_text(&settings.topic, window, cx));
        self.avatar = AvatarChange::Keep;
        self.access = settings.access;
        self.allowed = settings.allowed_spaces.clone();
        self.encrypted = settings.encrypted;
        self.history = settings.history;
        self.guests = settings.guests;
    }

    pub fn update(&self, rights: Rights, cx: &App) -> Option<SettingsUpdate> {
        let saved = self.settings.as_ref()?;
        let typed = |input: &Entity<TextInput>| input.read(cx).text().trim().to_owned();
        let (access, allowed_spaces) = if rights.allow(|rights| rights.set_access) {
            (self.access, self.allowed.clone())
        } else {
            (saved.access, saved.allowed_spaces.clone())
        };
        Some(SettingsUpdate {
            name: if rights.allow(|rights| rights.set_name) {
                typed(&self.name)
            } else {
                saved.name.trim().to_owned()
            },
            topic: if rights.allow(|rights| rights.set_topic) {
                typed(&self.topic)
            } else {
                saved.topic.trim().to_owned()
            },
            avatar: if rights.allow(|rights| rights.set_avatar) {
                self.avatar.clone()
            } else {
                AvatarChange::Keep
            },
            access,
            allowed_spaces,
            encrypted: if rights.allow(|rights| rights.set_encryption) {
                self.encrypted
            } else {
                saved.encrypted
            },
            history: if rights.allow(|rights| rights.set_history) {
                self.history
            } else {
                saved.history
            },
            guests: (self.guests != saved.guests && rights.allow(|rights| rights.set_guests))
                .then_some(self.guests),
        })
    }

    pub fn saved(&mut self, rights: Rights, cx: &Context<ChatView>) {
        let Some(update) = self.update(rights, cx) else {
            return;
        };
        let Some(settings) = &mut self.settings else {
            return;
        };
        settings.name = update.name.into();
        settings.topic = update.topic.into();
        settings.access = update.access;
        settings.allowed_spaces = update.allowed_spaces;
        settings.encrypted = update.encrypted;
        settings.history = update.history;
        settings.guests = update.guests.unwrap_or(settings.guests);
        match update.avatar {
            AvatarChange::Keep => return,
            AvatarChange::Remove => {
                settings.avatar = None;
                self.uploaded = None;
            }
            AvatarChange::Set(path) => self.uploaded = Some(path),
        }
        self.avatar = AvatarChange::Keep;
    }

    pub fn repaired(&mut self) {
        if let Some(settings) = &mut self.settings {
            settings.weak_levels.clear();
        }
    }

    pub fn calls_allowed(&mut self) {
        if let Some(settings) = &mut self.settings {
            settings.closed_calls.clear();
        }
    }

    pub(super) fn by_space(&self) -> bool {
        matches!(
            self.access,
            Access::ServerMembers | Access::KnockOrServerMembers
        )
    }

    pub(super) fn changed(&self, rights: Rights, cx: &App) -> bool {
        let (Some(saved), Some(update)) = (&self.settings, self.update(rights, cx)) else {
            return false;
        };
        let by_space = matches!(
            update.access,
            Access::ServerMembers | Access::KnockOrServerMembers
        );
        update.name != saved.name.trim()
            || update.topic != saved.topic.trim()
            || !matches!(update.avatar, AvatarChange::Keep)
            || update.access != saved.access
            || by_space && update.allowed_spaces != saved.allowed_spaces
            || update.encrypted != saved.encrypted
            || update.history != saved.history
            || update.guests.is_some()
    }

    pub fn name(&self) -> Option<SharedString> {
        self.settings
            .as_ref()
            .map(|settings| settings.name.clone().into())
    }

    pub fn weak_rooms(&self) -> &[Arc<str>] {
        self.settings
            .as_ref()
            .map_or(&[], |settings| settings.weak_levels.as_slice())
    }

    pub fn rooms_without_calls(&self) -> &[Arc<str>] {
        self.settings
            .as_ref()
            .map_or(&[], |settings| settings.closed_calls.as_slice())
    }

    pub fn picture(&self, room_id: &str, is_space: bool) -> Option<Avatar> {
        let settings = self.settings.as_ref()?;
        Some(tile(
            room_id,
            &settings.name,
            is_space,
            settings.avatar.clone(),
        ))
    }
}

pub(super) fn tile(id: &str, name: &str, is_space: bool, media: Option<MediaRef>) -> Avatar {
    if is_space {
        Avatar::space(name, media)
    } else {
        Avatar::new(id, media)
    }
}

impl ChatView {
    pub(super) fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(room_id) = panel(self).map(|panel| panel.room_id.clone()) else {
            return;
        };
        let rights = self.rights_in(&room_id);
        let Some(update) = panel(self).and_then(|panel| panel.overview.update(rights, cx)) else {
            return;
        };
        let command = ServerCommand::SaveSettings { room_id, update };
        self.panel_change(Change::Settings, command);
    }
}
