use std::sync::Arc;

use gpui::{Context, Entity, SharedString, Subscription, Window, prelude::*};
use kova_core::{
    Addresses, Client, CustomRole, Error, LevelSlot, Membership, Moderation, NicknameMap,
    Permission, Roles, RoomCommand, RoomSettings, ServerAccess, ServerCommand, ServerMember,
    SpaceChange,
};

use crate::{
    chat::reason::Ask,
    emoji::EmojiManager,
    errors,
    input::{Submitted, TextInput},
};

use super::{
    super::{ChatView, rights::Rights},
    ServerDialog, Status,
    directory::Directory,
    event_levels::LevelsPage,
    overview::Overview,
    roles::RolesPage,
    space_wide::SpaceWide,
    text_input,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Overview,
    Roles,
    Members,
    Rooms,
    Bans,
    Invites,
    Emoji,
    Addresses,
    Homeservers,
    PolicyServer,
}

pub enum Change {
    Settings,
    Repair,
    AllowCalls,
    Level {
        user_id: Arc<str>,
        level: i64,
    },
    Permission {
        permission: Permission,
        level: i64,
    },
    Moderate {
        user_id: Arc<str>,
        moderation: Moderation,
        reason: Option<Arc<str>>,
    },
    CustomRoles(Vec<CustomRole>),
    EventLevel {
        slot: LevelSlot,
        level: Option<i64>,
    },
}

pub struct ServerPanel {
    pub room_id: Arc<str>,
    pub server_id: Option<Arc<str>>,
    pub title: SharedString,
    pub section: Section,
    pub nav_open: bool,
    pub overview: Overview,
    pub roles: Option<Roles>,
    pub directory: Directory,
    pub role_page: RolesPage,
    pub space_wide: SpaceWide,
    pub levels_page: LevelsPage,
    pub addresses: Option<Addresses>,
    pub new_address: Entity<TextInput>,
    pub server_access: Option<ServerAccess>,
    pub new_server: Entity<TextInput>,
    pub policy_server: Option<Option<Arc<str>>>,
    pub new_policy_server: Entity<TextInput>,
    pending: Option<Change>,
    pub status: Status,
    pub emoji: Entity<EmojiManager>,
    _subscriptions: Vec<Subscription>,
}

pub fn panel(view: &mut ChatView) -> Option<&mut ServerPanel> {
    match &mut view.server.dialog {
        Some(ServerDialog::Panel(panel)) => Some(panel),
        _ => None,
    }
}

impl ServerPanel {
    pub fn open(
        room_id: Arc<str>,
        server_id: Option<Arc<str>>,
        title: SharedString,
        section: Section,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) -> ServerDialog {
        let directory = Directory::new(window, cx);
        let overview = Overview::new(window, cx);
        let role_page = RolesPage::new(window, cx);
        let subscriptions = [overview.inputs(), role_page.inputs()]
            .concat()
            .into_iter()
            .map(|input| cx.observe(input, |_, _, cx| cx.notify()))
            .collect::<Vec<_>>();
        let new_address = text_input("general", false, window, cx);
        let new_server = text_input("example.org or *.example.org", false, window, cx);
        let new_policy_server = text_input("example.org", false, window, cx);
        let policy_submitted = cx.subscribe_in(
            &new_policy_server,
            window,
            |this, _, _: &Submitted, window, cx| this.set_policy_server(window, cx),
        );
        let submitted = cx.subscribe_in(
            &new_address,
            window,
            |this, _, _: &Submitted, window, cx| this.add_address(window, cx),
        );
        let emoji = cx.new(|cx| EmojiManager::new(Some(room_id.clone()), cx));
        ServerDialog::Panel(Box::new(Self {
            addresses: None,
            new_address,
            server_access: None,
            new_server,
            policy_server: None,
            new_policy_server,
            emoji,
            room_id,
            server_id,
            title,
            section,
            nav_open: true,
            overview,
            roles: None,
            directory,
            role_page,
            space_wide: SpaceWide::default(),
            levels_page: LevelsPage::new(window, cx),
            pending: None,
            status: Status::idle(),
            _subscriptions: subscriptions
                .into_iter()
                .chain([submitted, policy_submitted])
                .collect(),
        }))
    }

    pub fn settings_loaded(
        &mut self,
        settings: RoomSettings,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) {
        self.title = settings.name.clone().into();
        self.overview.loaded(settings, window, cx);
    }

    pub fn members_loaded(
        &mut self,
        members: Vec<ServerMember>,
        first: bool,
        done: bool,
        nicknames: &NicknameMap,
    ) {
        self.directory.append(members, first, done, nicknames);
    }

    pub fn page_loaded(
        &mut self,
        id: u64,
        total: usize,
        members: Vec<ServerMember>,
        nicknames: &NicknameMap,
    ) {
        self.directory.page_loaded(id, total, members, nicknames);
    }

    pub fn crowd(&mut self, joined: usize, nicknames: &NicknameMap, client: &Client) {
        self.directory
            .crowd(&self.room_id, joined, nicknames, client);
    }

    pub fn roles_loaded(&mut self, roles: Roles) {
        self.roles = Some(roles);
        self.directory.refilter();
    }

    pub fn invited(&mut self, results: Vec<(Arc<str>, Option<Error>)>) {
        self.status = Status::idle();
        for (user_id, error) in results {
            match error {
                None => self.directory.accepted(&user_id),
                Some(error) => self.status.error = Some(errors::sentence(&error)),
            }
        }
    }

    pub fn applied(&mut self, rights: Rights, cx: &mut Context<ChatView>) {
        self.status = Status::idle();
        let Some(change) = self.pending.take() else {
            return;
        };
        match change {
            Change::Settings => {
                self.overview.saved(rights, cx);
                if let Some(name) = self.overview.name() {
                    self.title = name;
                }
            }
            Change::Repair => self.overview.repaired(),
            Change::AllowCalls => self.overview.calls_allowed(),
            Change::Level { user_id, level } => self.directory.set_level(&user_id, level),
            Change::Moderate {
                user_id,
                moderation,
                reason,
            } => self.directory.moderated(&user_id, moderation, reason),
            Change::Permission { permission, level } => {
                let entry = self.roles.as_mut().and_then(|roles| {
                    roles
                        .permissions
                        .iter_mut()
                        .find(|(known, _)| *known == permission)
                });
                if let Some(entry) = entry {
                    entry.1 = level;
                }
            }
            Change::EventLevel { slot, level } => self.levels_page.applied(&slot, level),
            Change::CustomRoles(custom) => {
                if let Some(roles) = &mut self.roles {
                    roles.custom = custom;
                }
            }
        }
        self.directory.refilter();
    }

    pub fn is_space(&self) -> bool {
        self.server_id.as_deref() == Some(&*self.room_id)
    }
}

impl ChatView {
    pub(super) fn panel_change(&mut self, change: Change, command: ServerCommand) {
        let Some(panel) = panel(self) else {
            return;
        };
        if panel.status.busy {
            return;
        }
        panel.pending = Some(change);
        panel.status = Status {
            error: None,
            busy: true,
        };
        self.client.server(command);
    }

    pub(super) fn set_member_level(&mut self, user_id: Arc<str>, level: i64) {
        let Some(panel) = panel(self) else {
            return;
        };
        if panel.is_space() {
            self.ask_space_change(SpaceChange::Person { user_id, level });
            return;
        }
        let room_id = panel.room_id.clone();
        self.panel_change(
            Change::Level {
                user_id: user_id.clone(),
                level,
            },
            ServerCommand::SetLevel {
                room_id,
                user_id,
                level,
            },
        );
    }

    pub(super) fn show_section(&mut self, section: Section) {
        let Some(panel) = panel(self) else {
            return;
        };
        panel.section = section;
        panel.nav_open = false;
        panel.directory.close_menu();
        let room_id = panel.room_id.clone();
        match section {
            Section::Addresses => self
                .client
                .room(RoomCommand::LoadAddresses(room_id.clone())),
            Section::Homeservers => self
                .client
                .room(RoomCommand::LoadServerAccess(room_id.clone())),
            Section::PolicyServer => self
                .client
                .room(RoomCommand::LoadPolicyServer(room_id.clone())),
            _ => {}
        }
        let memberships: &[Membership] = match section {
            Section::Invites => &[Membership::Invited, Membership::Knocking],
            Section::Bans => &[Membership::Banned],
            _ => &[],
        };
        for membership in memberships {
            self.client.server(ServerCommand::LoadPeople {
                room_id: room_id.clone(),
                membership: *membership,
            });
        }
    }

    pub(super) fn let_in(&mut self, user_id: Arc<str>) {
        let Some(panel) = panel(self) else {
            return;
        };
        panel.status.busy = true;
        let room_id = panel.room_id.clone();
        self.client.server(ServerCommand::Invite {
            room_id,
            user_ids: vec![user_id],
        });
    }

    pub(super) fn ask_in_panel(
        &mut self,
        user_id: Arc<str>,
        name: SharedString,
        moderation: Moderation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(room_id) = panel(self).map(|panel| panel.room_id.clone()) {
            self.ask_reason(
                Ask::Moderate {
                    room_id,
                    user_id,
                    name,
                    moderation,
                },
                window,
                cx,
            );
        }
    }

    pub(super) fn moderate(&mut self, user_id: Arc<str>, moderation: Moderation) {
        if let Some(room_id) = panel(self).map(|panel| panel.room_id.clone()) {
            self.moderate_in_panel(&room_id, &user_id, moderation, &None);
        }
    }

    pub fn moderate_in_panel(
        &mut self,
        room_id: &Arc<str>,
        user_id: &Arc<str>,
        moderation: Moderation,
        reason: &Option<String>,
    ) -> bool {
        if panel(self).is_none_or(|panel| panel.room_id != *room_id) {
            return false;
        }
        self.panel_change(
            Change::Moderate {
                user_id: user_id.clone(),
                moderation,
                reason: reason.as_deref().map(Into::into),
            },
            ServerCommand::Moderate {
                room_id: room_id.clone(),
                user_id: user_id.clone(),
                moderation,
                reason: reason.clone(),
            },
        );
        true
    }

    pub(super) fn set_permission(&mut self, permission: Permission, level: i64) {
        let Some(panel) = panel(self) else {
            return;
        };
        if panel.is_space() {
            self.ask_space_change(SpaceChange::Permission { permission, level });
            return;
        }
        let command = ServerCommand::SetPermission {
            room_id: panel.room_id.clone(),
            permission,
            level,
        };
        self.panel_change(Change::Permission { permission, level }, command);
    }

    pub(super) fn save_custom_roles(&mut self, custom: Vec<CustomRole>) {
        let Some(panel) = panel(self) else {
            return;
        };
        let server_id = panel
            .server_id
            .clone()
            .unwrap_or_else(|| panel.room_id.clone());
        let command = ServerCommand::SaveCustomRoles {
            server_id,
            roles: custom.clone(),
        };
        self.panel_change(Change::CustomRoles(custom), command);
    }
}
