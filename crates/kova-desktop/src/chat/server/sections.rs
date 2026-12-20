use gpui::App;
use kova_core::{EmojiCommand, RoomCommand};

use crate::{emoji::EmojiStore, server_features};

use super::{
    super::{ChatView, rights::Rights},
    homeservers::EVERYONE,
    panel::{Section, ServerPanel},
};

impl ServerPanel {
    pub(super) fn rights(&self, view: &ChatView) -> Rights {
        view.rights_in(&self.room_id)
    }

    pub fn show_first(&mut self) {
        self.section = Section::Overview;
        self.directory.close_menu();
    }

    fn has_addresses(&self) -> bool {
        self.addresses.as_ref().is_some_and(|addresses| {
            addresses.main.is_some() || !addresses.other.is_empty() || addresses.listed
        })
    }

    fn limits_homeservers(&self) -> bool {
        self.server_access.as_ref().is_some_and(|access| {
            !access.denied.is_empty() || access.allowed.iter().all(|server| server != EVERYONE)
        })
    }
}

impl ChatView {
    pub fn shows_section(&self, section: Section, cx: &App) -> bool {
        let Some(panel) = self.server.panel() else {
            return false;
        };
        let rights = panel.rights(self);
        match section {
            Section::Overview | Section::Roles | Section::Members | Section::Rooms => true,
            Section::Invites => rights.allow(|rights| rights.invite || rights.kick),
            Section::Bans => rights.allow(|rights| rights.ban),
            Section::Addresses => {
                rights.allow(|rights| rights.set_addresses) || panel.has_addresses()
            }
            Section::Homeservers => {
                rights.allow(|rights| rights.set_server_access) || panel.limits_homeservers()
            }
            Section::PolicyServer => {
                let editable = !panel.is_space()
                    && rights.allow(|rights| rights.set_policy_server)
                    && server_features::get(cx).policy_servers;
                editable || matches!(panel.policy_server, Some(Some(_)))
            }
            Section::Emoji => {
                rights.allow(|rights| rights.edit_emoji)
                    || cx
                        .global::<EmojiStore>()
                        .library(&Some(panel.room_id.clone()))
                        .is_some_and(|library| !library.packs.is_empty())
            }
        }
    }

    pub(super) fn load_readable_sections(&self, room_id: &std::sync::Arc<str>, cx: &App) {
        let rights = self.rights_in(room_id);
        self.client
            .room(RoomCommand::LoadPolicyServer(room_id.clone()));
        if !rights.allow(|rights| rights.set_addresses) {
            self.client
                .room(RoomCommand::LoadAddresses(room_id.clone()));
        }
        if !rights.allow(|rights| rights.set_server_access) {
            self.client
                .room(RoomCommand::LoadServerAccess(room_id.clone()));
        }
        if !rights.allow(|rights| rights.edit_emoji) {
            cx.global::<EmojiStore>()
                .command(EmojiCommand::LoadLibrary(Some(room_id.clone())));
        }
    }
}
