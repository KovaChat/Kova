use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Window, div, prelude::*, rgb};
use kith_core::{EmojiCommand, RoomRights, RoomSummary, ServerCommand};

use crate::{emoji::EmojiStore, theme};

use super::{
    ChatView,
    server::{ServerDialog, server_panel},
    timeline::{Content, MessageRow},
};

const READ_ONLY: &str = "You don't have permission to send messages in this room.";
const PADDING: f32 = 12.0;

pub type Right = fn(&RoomRights) -> bool;

// Unknown rights allow everything: the homeserver refuses what isn't allowed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rights(Option<RoomRights>);

impl Rights {
    pub fn of(room: &RoomSummary) -> Self {
        Self(room.rights)
    }

    pub fn allow(self, right: Right) -> bool {
        self.0.as_ref().is_none_or(right)
    }
}

impl ChatView {
    pub fn rights_in(&self, room_id: &str) -> Rights {
        self.rooms
            .iter()
            .find(|room| *room.id == *room_id)
            .map_or(Rights::default(), Rights::of)
    }

    pub fn may_here(&self, right: Right) -> bool {
        self.open_room
            .as_ref()
            .is_none_or(|room| Rights::of(room).allow(right))
    }

    pub fn may_write(&self) -> bool {
        self.may_here(|rights| rights.send_messages)
    }

    pub fn may_edit(&self, row: &MessageRow) -> bool {
        row.can_edit()
            && self.may_here(match row.content {
                Content::Poll(_) => |rights| rights.send_polls,
                _ => |rights| rights.send_messages,
            })
    }

    pub fn may_delete(&self, row: &MessageRow) -> bool {
        let unsent = row.id.event_id().is_none();
        unsent
            || self.may_here(if row.own {
                |rights| rights.redact_own
            } else {
                |rights| rights.redact_others
            })
    }

    pub fn may_open_thread(&self, row: &MessageRow) -> bool {
        row.thread.is_some() || !row.deleted && self.may_write()
    }

    pub fn is_member(&self, room_id: &str) -> bool {
        self.rooms
            .iter()
            .any(|room| *room.id == *room_id && !room.invited && !room.knocked)
    }

    pub fn may_arrange(&self, room_id: &str) -> bool {
        let parent = self
            .channels
            .iter()
            .find(|channel| *channel.id == *room_id)
            .map(|channel| &channel.parent)
            .or(self.place.space());
        parent.is_some_and(|parent| self.may_manage(parent))
    }

    pub fn deletable_from(&self, room_id: &str) -> Option<Arc<str>> {
        self.arranged_space(room_id)
            .filter(|_| self.channels.iter().any(|channel| *channel.id == *room_id))
    }

    pub fn arranged_space(&self, room_id: &str) -> Option<Arc<str>> {
        self.place
            .space()
            .filter(|_| self.may_arrange(room_id))
            .cloned()
    }

    pub fn may_manage(&self, space_id: &str) -> bool {
        self.rights_in(space_id).allow(|rights| rights.manage_rooms)
    }

    pub(super) fn watched_rights(&self) -> Vec<(Arc<str>, Rights)> {
        let open = self.open_room.as_ref().map(|room| &room.id);
        let panel = self.server.panel_room();
        open.into_iter()
            .chain(panel)
            .map(|id| (id.clone(), self.rights_in(id)))
            .collect()
    }

    pub(super) fn rights_followed(
        &mut self,
        before: Vec<(Arc<str>, Rights)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (room_id, rights) in before {
            if rights == self.rights_in(&room_id) {
                continue;
            }
            self.close_menu(cx);
            if self.is_open(&room_id) {
                self.open_rights_changed(window, cx);
            }
            self.panel_rights_changed(&room_id, cx);
        }
    }

    fn open_rights_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reload_members();
        self.list_state.remeasure();
        if let Some(thread) = &self.thread {
            thread.list_state.remeasure();
        }
        if !self.may_write() {
            self.add_menu = false;
            self.pause_recording();
            if self.gifs.read(cx).is_open() {
                self.gifs.update(cx, |gifs, cx| gifs.close(window, cx));
            }
        } else if self.idle_focus.is_focused(window) {
            self.refocus_composer = true;
        }
        if !self.picker_is_allowed() {
            self.emoji_picker
                .update(cx, |picker, cx| picker.close(window, cx));
        }
    }

    fn panel_rights_changed(&mut self, room_id: &Arc<str>, cx: &mut Context<Self>) {
        let Some(ServerDialog::Panel(panel)) = &self.server.dialog else {
            return;
        };
        if panel.room_id != *room_id {
            return;
        }
        self.client.server(ServerCommand::LoadRoles {
            room_id: room_id.clone(),
            server_id: panel.server_id.clone(),
        });
        self.client
            .server(ServerCommand::LoadEventLevels(room_id.clone()));
        cx.global::<EmojiStore>()
            .command(EmojiCommand::LoadLibrary(Some(room_id.clone())));
        let section = panel.section;
        if !self.shows_section(section, cx)
            && let Some(panel) = server_panel(self)
        {
            panel.show_first();
        }
    }

    pub(super) fn render_read_only(&self) -> AnyElement {
        div()
            .flex()
            .items_center()
            .min_h(px(super::composer_bar::HEIGHT))
            .px(px(PADDING))
            .rounded(px(theme::PANEL_RADIUS))
            .bg(rgb(theme::SURFACE))
            .text_color(rgb(theme::MUTED))
            .child(div().min_w_0().whitespace_normal().child(READ_ONLY))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_rights_allow_and_known_ones_decide() {
        assert!(Rights(None).allow(|rights| rights.send_messages));
        let mut rights = RoomRights::default();
        assert!(!Rights(Some(rights)).allow(|rights| rights.send_messages));
        rights.send_messages = true;
        assert!(Rights(Some(rights)).allow(|rights| rights.send_messages));
        assert!(!Rights(Some(rights)).allow(|rights| rights.pin));
    }
}
