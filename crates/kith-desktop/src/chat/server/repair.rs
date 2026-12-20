use crate::zoom::px;
use gpui::{Context, Div, div, prelude::*, rgb};
use kith_core::ServerCommand;

use crate::theme;

use super::{
    super::ChatView,
    form,
    panel::{Change, ServerPanel, panel},
    shell::CONTENT_WIDTH,
};

const GAP: f32 = 16.0;
const PADDING_X: f32 = 16.0;
const PADDING_Y: f32 = 10.0;
const BOTTOM: f32 = 20.0;

impl ServerPanel {
    pub fn render_repair(&self, cx: &mut Context<ChatView>) -> Option<Div> {
        let rooms = self.overview.weak_rooms().len();
        if rooms == 0 {
            return None;
        }
        let text = match rooms {
            1 if !self.is_space() => "Moderators can change roles and encryption here.".to_owned(),
            1 => "Moderators can change roles and encryption in 1 room.".to_owned(),
            rooms => format!("Moderators can change roles and encryption in {rooms} rooms."),
        };
        Some(notice(
            text,
            "Only admins should be able to do that.",
            form::button(
                "repair-levels",
                "Fix permissions",
                false,
                !self.status.busy,
                Box::new(|this, _, _| this.repair_levels()),
                cx,
            ),
        ))
    }

    pub fn render_allow_calls(&self, cx: &mut Context<ChatView>) -> Option<Div> {
        let rooms = self.overview.rooms_without_calls().len();
        if rooms == 0 {
            return None;
        }
        let text = match rooms {
            1 if !self.is_space() => "Members can't join calls here.".to_owned(),
            1 => "Members can't join calls in 1 room.".to_owned(),
            rooms => format!("Members can't join calls in {rooms} rooms."),
        };
        Some(notice(
            text,
            "On this homeserver an admin has to allow it.",
            form::button(
                "allow-calls",
                "Allow calls",
                false,
                !self.status.busy,
                Box::new(|this, _, _| this.allow_calls()),
                cx,
            ),
        ))
    }
}

fn notice(text: String, help: &'static str, button: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .max_w(px(CONTENT_WIDTH))
        .mr(px(BOTTOM))
        .mb(px(BOTTOM))
        .px(px(PADDING_X))
        .py(px(PADDING_Y))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .child(div().flex_1().min_w_0().child(text).child(form::help(help)))
        .child(button)
}

impl ChatView {
    fn repair_levels(&mut self) {
        if let Some(panel) = panel(self) {
            let rooms = panel.overview.weak_rooms().to_vec();
            self.panel_change(Change::Repair, ServerCommand::RepairLevels(rooms));
        }
    }

    fn allow_calls(&mut self) {
        if let Some(panel) = panel(self) {
            let rooms = panel.overview.rooms_without_calls().to_vec();
            self.panel_change(Change::AllowCalls, ServerCommand::AllowCalls(rooms));
        }
    }
}
