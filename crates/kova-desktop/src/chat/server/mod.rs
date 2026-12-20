mod addresses;
mod arrange;
mod confirm;
mod create;
mod create_advanced;
mod directory;
mod drag;
mod event_levels;
mod events;
pub(super) mod form;
mod homeservers;
mod invite;
mod invite_view;
mod lookup;
mod members;
mod overview;
mod panel;
mod permissions;
mod policy_server;
mod repair;
mod role_people;
mod roles;
mod rooms;
mod sections;
mod settings;
mod shell;
mod sorting;
mod space_wide;
mod suggestions;

use std::sync::Arc;

use gpui::{AnyElement, Context, Entity, Focusable, SharedString, Window, div, prelude::*};
use kova_core::{AvatarChange, ChannelKind, Place, ServerCommand};

use crate::{files, input::TextInput};

use super::{ChatView, page::Form};

pub use directory::{MemberRow, group_digits, role_name};
pub use drag::{draggable_category, draggable_channel, draggable_server, sorted_list};
pub(super) use panel::panel as server_panel;
pub use sorting::Sorting;

#[derive(Clone, Debug)]
pub enum ServerAction {
    CreateServer,
    CreateRoom,
    CreateChannel {
        space_id: Arc<str>,
        kind: ChannelKind,
        parent: Option<Arc<str>>,
    },
    ServerSettings {
        space_id: Arc<str>,
    },
    ChannelSettings {
        room_id: Arc<str>,
    },
    Invite {
        room_id: Arc<str>,
    },
    MoveChannel {
        space_id: Arc<str>,
        room_id: Arc<str>,
        up: bool,
    },
    MoveToCategory {
        space_id: Arc<str>,
        room_id: Arc<str>,
        category: Arc<str>,
    },
    DeleteChannel {
        space_id: Arc<str>,
        room_id: Arc<str>,
    },
    LeaveServer {
        space_id: Arc<str>,
    },
}

pub enum ServerDialog {
    Create(Box<create::CreateDialog>),
    Panel(Box<panel::ServerPanel>),
    Invite(Box<invite::InviteDialog>),
    Confirm(confirm::ConfirmDialog),
}

#[derive(Default)]
pub struct ServerState {
    pub dialog: Option<ServerDialog>,
    behind: Vec<panel::ServerPanel>,
    created_in: Option<(Arc<str>, Arc<str>)>,
    pending_space: Option<Arc<str>>,
}

pub struct Status {
    pub error: Option<SharedString>,
    pub busy: bool,
}

impl Status {
    fn idle() -> Self {
        Self {
            error: None,
            busy: false,
        }
    }
}

impl ServerState {
    pub fn space_of_created(&self, room_id: &str) -> Option<Arc<str>> {
        self.created_in
            .as_ref()
            .filter(|(created, _)| **created == *room_id)
            .map(|(_, space_id)| space_id.clone())
    }

    pub fn has_page(&self) -> bool {
        self.behind.is_empty()
            && matches!(
                self.dialog,
                Some(ServerDialog::Create(_) | ServerDialog::Invite(_))
            )
    }

    pub fn covers_window(&self) -> bool {
        self.dialog.is_some() && !self.has_page()
    }

    pub fn close(&mut self) -> bool {
        let open = self.dialog.take().is_some();
        self.dialog = self
            .behind
            .pop()
            .map(|panel| ServerDialog::Panel(Box::new(panel)));
        open
    }

    pub fn open_panel(&mut self, room_id: &str) -> Option<&mut panel::ServerPanel> {
        match &mut self.dialog {
            Some(ServerDialog::Panel(panel)) if *panel.room_id == *room_id => Some(panel),
            _ => None,
        }
    }

    pub fn panel_room(&self) -> Option<&Arc<str>> {
        self.panel().map(|panel| &panel.room_id)
    }

    fn panel(&self) -> Option<&panel::ServerPanel> {
        match &self.dialog {
            Some(ServerDialog::Panel(panel)) => Some(panel),
            _ => self.behind.last(),
        }
    }
}

impl ServerDialog {
    fn status(&mut self) -> &mut Status {
        match self {
            Self::Create(dialog) => &mut dialog.status,
            Self::Panel(panel) => &mut panel.status,
            Self::Invite(dialog) => &mut dialog.status,
            Self::Confirm(dialog) => &mut dialog.status,
        }
    }
}

impl ChatView {
    pub fn server_action(
        &mut self,
        action: ServerAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dialog = match action {
            ServerAction::CreateServer => create::CreateDialog::server(window, cx),
            ServerAction::CreateRoom => create::CreateDialog::room(window, cx),
            ServerAction::CreateChannel {
                space_id,
                kind,
                parent,
            } => {
                self.client
                    .server(ServerCommand::LoadSettings(space_id.clone()));
                create::CreateDialog::channel(space_id, kind, parent, window, cx)
            }
            ServerAction::ServerSettings { space_id } => {
                self.select_space(space_id.clone(), window, cx);
                self.open_panel(space_id, panel::Section::Overview, window, cx)
            }
            ServerAction::ChannelSettings { room_id } => {
                self.open_panel(room_id, panel::Section::Overview, window, cx)
            }
            ServerAction::Invite { room_id } => {
                self.client.load_people();
                let is_space = self.spaces.iter().any(|space| space.id == room_id);
                let title = self.room_title(&room_id);
                invite::InviteDialog::open(room_id, title, is_space, self, window, cx)
            }
            ServerAction::DeleteChannel { space_id, room_id } => {
                confirm::ConfirmDialog::delete(space_id, room_id)
            }
            ServerAction::LeaveServer { space_id } => confirm::ConfirmDialog::leave(space_id),
            ServerAction::MoveChannel {
                space_id,
                room_id,
                up,
            } => {
                self.move_channel(space_id, room_id, place(up));
                return;
            }
            ServerAction::MoveToCategory {
                space_id,
                room_id,
                category,
            } => {
                self.move_channel(space_id, room_id, Place::Into(category));
                return;
            }
        };
        if let Some(ServerDialog::Panel(panel)) = self.server.dialog.replace(dialog) {
            self.server.behind.push(*panel);
        }
        if self.server.has_page() {
            self.card = None;
            self.peek = None;
            self.join_dialog = None;
        }
        self.refocus_composer = false;
        cx.notify();
    }

    fn open_panel(
        &mut self,
        room_id: Arc<str>,
        section: panel::Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ServerDialog {
        let server_id = if self.spaces.iter().any(|space| space.id == room_id) {
            Some(room_id.clone())
        } else {
            self.place.space().cloned()
        };
        let title = self.room_title(&room_id);
        self.client
            .server(ServerCommand::LoadSettings(room_id.clone()));
        self.client.server(ServerCommand::LoadRoles {
            room_id: room_id.clone(),
            server_id: server_id.clone(),
        });
        self.client
            .server(ServerCommand::LoadMemberList(room_id.clone()));
        if server_id.as_ref() == Some(&room_id) {
            self.client
                .server(ServerCommand::LoadSpaceRoles(room_id.clone()));
        }
        self.load_readable_sections(&room_id, cx);
        panel::ServerPanel::open(room_id, server_id, title, section, window, cx)
    }

    fn room_title(&self, room_id: &Arc<str>) -> SharedString {
        self.spaces
            .iter()
            .find(|space| space.id == *room_id)
            .map(|space| space.name.clone())
            .or_else(|| {
                self.rooms
                    .iter()
                    .find(|room| room.id == *room_id)
                    .map(|room| room.name.clone())
            })
            .or_else(|| {
                self.channels
                    .iter()
                    .find(|channel| channel.id == *room_id)
                    .map(|channel| channel.name.clone())
            })
            .unwrap_or_else(|| room_id.clone())
            .into()
    }

    pub fn move_channel(&mut self, space_id: Arc<str>, room_id: Arc<str>, place: Place) {
        self.client.server(ServerCommand::MoveChannel {
            space_id,
            room_id,
            place,
        });
    }

    pub fn move_server(&mut self, space_id: Arc<str>, place: Place) {
        self.client
            .server(ServerCommand::MoveServer { space_id, place });
    }

    pub fn select_pending_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.server.pending_space.clone() else {
            return;
        };
        if self.spaces.iter().any(|space| space.id == pending) {
            self.server.pending_space = None;
            self.select_space(pending, window, cx);
        }
    }

    fn send_server(&mut self, command: ServerCommand) {
        if let Some(dialog) = &mut self.server.dialog {
            *dialog.status() = Status {
                error: None,
                busy: true,
            };
        }
        self.client.server(command);
    }

    fn pick_avatar(&mut self, cx: &mut Context<Self>) {
        files::pick_one("Choose", cx, |this, path, cx| {
            match &mut this.server.dialog {
                Some(ServerDialog::Create(dialog)) => dialog.avatar = Some(path),
                Some(ServerDialog::Panel(panel)) => panel.overview.avatar = AvatarChange::Set(path),
                _ => {}
            }
            cx.notify();
        });
    }

    pub fn render_server_form(&self, cx: &mut Context<Self>) -> Option<Form> {
        match self.server.dialog.as_ref()? {
            ServerDialog::Create(dialog) => Some(dialog.render(self, cx)),
            ServerDialog::Invite(dialog) => Some(dialog.render(self, cx)),
            ServerDialog::Panel(_) | ServerDialog::Confirm(_) => None,
        }
    }

    pub fn render_server(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.server.covers_window() {
            return None;
        }
        let (panel, question) = match self.server.dialog.as_ref()? {
            ServerDialog::Panel(panel) => return Some(panel.render(self, None, cx)),
            ServerDialog::Confirm(dialog) => {
                (self.server.behind.last(), Some(dialog.render(self, cx)))
            }
            _ => (self.server.behind.last(), None),
        };
        let panel = panel.map(|panel| panel.render(self, self.render_server_form(cx), cx));
        Some(
            div()
                .absolute()
                .inset_0()
                .children(panel)
                .children(question)
                .into_any_element(),
        )
    }
}

fn place(up: bool) -> Place {
    if up { Place::Up } else { Place::Down }
}

fn text_input(
    placeholder: &'static str,
    focus: bool,
    window: &mut Window,
    cx: &mut Context<ChatView>,
) -> Entity<TextInput> {
    let input = cx.new(|cx| TextInput::new(placeholder, false, cx));
    if focus {
        let handle = input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }
    input
}
