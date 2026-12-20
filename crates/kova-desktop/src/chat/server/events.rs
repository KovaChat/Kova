use std::sync::Arc;

use gpui::{Context, Window};
use kova_core::{ChannelKind, Error, RoomEvent, ServerEvent};

use crate::people;

use super::{super::ChatView, ServerDialog, panel};

impl ChatView {
    pub fn server_event(
        &mut self,
        event: ServerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Error> {
        cx.notify();
        match event {
            ServerEvent::Settings { room_id, settings } => {
                match &mut self.server.dialog {
                    Some(ServerDialog::Panel(panel)) if panel.room_id == room_id => {
                        panel.settings_loaded(settings, window, cx)
                    }
                    Some(ServerDialog::Create(dialog)) => dialog.space_loaded(&room_id, &settings),
                    _ => {}
                }
                None
            }
            ServerEvent::Roles { room_id, roles } => {
                if self.is_open(&room_id) {
                    self.roster.roles_loaded(roles.clone());
                }
                if let Some(ServerDialog::Panel(panel)) = &mut self.server.dialog
                    && panel.room_id == room_id
                {
                    panel.roles_loaded(roles);
                }
                None
            }
            ServerEvent::Members {
                room_id,
                members,
                joined,
                first,
                done,
            } => {
                match &mut self.server.dialog {
                    Some(ServerDialog::Panel(panel)) if panel.room_id == room_id => {
                        let nicknames = people::map(cx);
                        panel.members_loaded(members, first, done, &nicknames);
                        if done {
                            panel.crowd(joined, &nicknames, &self.client);
                        }
                    }
                    _ => {}
                }
                None
            }
            ServerEvent::MemberPage {
                id,
                room_id,
                total,
                members,
            } => {
                self.member_page(id, &room_id, total, members, cx);
                None
            }
            ServerEvent::Checked { room_id, members } => {
                match &mut self.server.dialog {
                    Some(ServerDialog::Invite(dialog)) if dialog.room_id == room_id => {
                        dialog.members_checked(&members)
                    }
                    _ => self.people_checked(&room_id, members, cx),
                }
                None
            }
            ServerEvent::Invited { room_id, results } => match &mut self.server.dialog {
                Some(ServerDialog::Invite(dialog)) if dialog.room_id == room_id => {
                    dialog.invited(results);
                    None
                }
                Some(ServerDialog::Panel(panel)) if panel.room_id == room_id => {
                    panel.invited(results);
                    None
                }
                _ => results.into_iter().find_map(|(_, error)| error),
            },
            ServerEvent::EventLevels { room_id, levels } => {
                if let Some(panel) = panel::panel(self).filter(|panel| panel.room_id == room_id) {
                    panel.levels_page.loaded(levels);
                }
                None
            }
            ServerEvent::People {
                room_id,
                membership,
                people,
            } => {
                if let Some(ServerDialog::Panel(panel)) = &mut self.server.dialog
                    && panel.room_id == room_id
                {
                    panel
                        .directory
                        .replace(membership, people, &people::map(cx));
                }
                None
            }
            ServerEvent::SpaceRoles {
                space_id,
                permissions,
            } => {
                if let Some(ServerDialog::Panel(panel)) = &mut self.server.dialog
                    && panel.room_id == space_id
                {
                    panel.space_wide.loaded(permissions);
                }
                None
            }
            ServerEvent::SpaceApplied { space_id, report } => {
                self.space_applied(&space_id, report);
                None
            }
            ServerEvent::Failed(error) => {
                self.return_sorted(window, cx);
                match &mut self.server.dialog {
                    Some(dialog) => {
                        let status = dialog.status();
                        status.busy = false;
                        status.error = Some(crate::errors::sentence(&error));
                        None
                    }
                    None => Some(error),
                }
            }
            ServerEvent::Done { created } => {
                self.server_done(created, window, cx);
                None
            }
        }
    }

    pub fn room_event(&mut self, event: RoomEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        match event {
            RoomEvent::Places(places) => self.restore_places(places, cx),
            RoomEvent::Preview { address, preview } => {
                self.room_previewed(&address, preview, window, cx)
            }
            RoomEvent::Upgraded { replacement, .. } => {
                self.server.behind.clear();
                self.server.dialog = None;
                self.joined(replacement, window, cx);
            }
            RoomEvent::Addresses { room_id, addresses } => {
                if let Some(panel) = panel::panel(self).filter(|panel| panel.room_id == room_id) {
                    panel.addresses = Some(addresses);
                }
            }
            RoomEvent::ServerAccess { room_id, access } => {
                if let Some(panel) = panel::panel(self).filter(|panel| panel.room_id == room_id) {
                    panel.server_access = Some(access);
                }
            }
            RoomEvent::PolicyServer { room_id, server } => {
                if let Some(panel) = panel::panel(self).filter(|panel| panel.room_id == room_id) {
                    panel.policy_server = Some(server);
                }
            }
            RoomEvent::DateFound { room_id, found } => self.date_found(room_id, found, window, cx),
            RoomEvent::Peeked { room_id, page } => self.peeked(&room_id, page, cx),
            RoomEvent::Versions { default, available } => {
                if let Some(ServerDialog::Create(dialog)) = &mut self.server.dialog {
                    dialog.advanced.loaded(default, available);
                }
            }
            RoomEvent::Link(_) | RoomEvent::Reported | RoomEvent::Failed(_) => {}
        }
    }

    fn server_done(
        &mut self,
        created: Option<Arc<str>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(space) = self.place.space().cloned() {
            self.client.load_channels(space);
        }
        let rights = self
            .server
            .panel_room()
            .map(|room_id| self.rights_in(room_id))
            .unwrap_or_default();
        if let Some(ServerDialog::Panel(panel)) = &mut self.server.dialog {
            panel.applied(rights, cx);
            return;
        }
        let created_in = match &self.server.dialog {
            Some(ServerDialog::Create(dialog)) => dialog.space_id().cloned(),
            _ => None,
        };
        let creating = match &self.server.dialog {
            Some(ServerDialog::Create(dialog)) => Some(dialog.creates()),
            Some(ServerDialog::Confirm(dialog)) if dialog.leaves() => {
                self.server.behind.clear();
                None
            }
            _ => None,
        };
        if self
            .server
            .dialog
            .as_mut()
            .is_some_and(|dialog| dialog.status().busy)
        {
            self.server.close();
            self.refocus_composer = self.server.dialog.is_none();
        }
        match (created, creating) {
            (Some(space_id), Some(None)) => {
                self.server.pending_space = Some(space_id);
                self.select_pending_space(window, cx);
            }
            (Some(room_id), Some(Some(ChannelKind::Room))) => {
                self.server.created_in = created_in.map(|space_id| (room_id.clone(), space_id));
                self.joined(room_id, window, cx)
            }
            _ => {}
        }
    }
}
