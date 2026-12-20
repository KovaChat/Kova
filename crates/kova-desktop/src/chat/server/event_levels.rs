use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, Window, div, prelude::*, rgb};
use kova_core::{EventLevels, LevelSlot, ServerCommand};

use crate::{icons, input::TextInput, theme};

use super::{
    super::ChatView,
    form,
    panel::{Change, ServerPanel, panel},
    text_input,
};

const GAP: f32 = 8.0;
const GROUP_GAP: f32 = 20.0;
const ROW_HEIGHT: f32 = 38.0;
const ROW_PADDING: f32 = 12.0;
const LEVEL_WIDTH: f32 = 80.0;
const KNOWN: [(&str, &str); 14] = [
    ("m.room.name", "Name"),
    ("m.room.topic", "Topic"),
    ("m.room.avatar", "Image"),
    ("m.room.canonical_alias", "Main address"),
    ("m.room.join_rules", "Who can join"),
    ("m.room.history_visibility", "Who can read old messages"),
    ("m.room.power_levels", "Roles and permissions"),
    ("m.room.encryption", "Encryption"),
    ("m.room.server_acl", "Blocked homeservers"),
    ("m.room.tombstone", "Upgrades"),
    ("m.room.pinned_events", "Pinned messages"),
    ("m.space.child", "Rooms of the space"),
    ("m.reaction", "Reactions"),
    ("m.room.redaction", "Deleting messages"),
];

const DEFAULTS: usize = 3;

struct Entry {
    title: String,
    event_type: Option<String>,
    slot: LevelSlot,
    level: i64,
}

pub struct LevelsPage {
    levels: Option<EventLevels>,
    editing: Option<LevelSlot>,
    level: Entity<TextInput>,
    event_type: Entity<TextInput>,
    new_level: Entity<TextInput>,
}

fn title(event_type: &str) -> Option<&'static str> {
    KNOWN
        .iter()
        .find(|(known, _)| *known == event_type)
        .map(|(_, title)| *title)
}

fn change(levels: &mut EventLevels, slot: &LevelSlot, level: Option<i64>) {
    let default = match slot {
        LevelSlot::Messages => &mut levels.messages,
        LevelSlot::State => &mut levels.state,
        LevelSlot::Members => &mut levels.members,
        LevelSlot::Event(event_type) => {
            levels.events.retain(|(known, _)| known != event_type);
            levels
                .events
                .extend(level.map(|level| (event_type.clone(), level)));
            return;
        }
    };
    if let Some(level) = level {
        *default = level;
    }
}

impl LevelsPage {
    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        Self {
            levels: None,
            editing: None,
            level: text_input("Level", false, window, cx),
            event_type: text_input("Event type, like m.room.topic", false, window, cx),
            new_level: text_input("Level", false, window, cx),
        }
    }

    pub fn applied(&mut self, slot: &LevelSlot, level: Option<i64>) {
        self.editing = None;
        if let Some(levels) = &mut self.levels {
            change(levels, slot, level);
        }
    }

    pub fn loaded(&mut self, levels: EventLevels) {
        self.levels = Some(levels);
        self.editing = None;
    }
}

impl ServerPanel {
    pub fn render_event_levels(&self, cx: &mut Context<ChatView>) -> AnyElement {
        let Some(levels) = &self.levels_page.levels else {
            return form::help("Loading the levels.");
        };
        let editable = levels.can_edit;
        let own_level = levels.own_level;
        let defaults = [
            (
                "Messages of any other type",
                LevelSlot::Messages,
                levels.messages,
            ),
            ("Settings of any other type", LevelSlot::State, levels.state),
            ("New members start with", LevelSlot::Members, levels.members),
        ]
        .map(|(title, slot, level)| Entry {
            title: title.to_owned(),
            event_type: None,
            slot,
            level,
        });
        let events = levels.events.iter().map(|(event_type, level)| {
            let name = title(event_type);
            Entry {
                title: name.map_or_else(|| event_type.to_string(), str::to_owned),
                event_type: name.map(|_| event_type.to_string()),
                slot: LevelSlot::Event(event_type.clone()),
                level: *level,
            }
        });
        let mut rows: Vec<AnyElement> = defaults
            .into_iter()
            .chain(events)
            .enumerate()
            .map(|(index, entry)| {
                let editable = editable && entry.level <= own_level;
                self.render_level(index, entry, editable, cx)
            })
            .collect();
        let events = rows.split_off(DEFAULTS);
        let group = |title: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(theme::CARD_GAP))
                .child(div().pb(px(GAP)).child(form::label(title)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(GROUP_GAP))
            .child(form::help(
                "The level a person needs to send each kind of event. The switches of the roles cover the usual ones, so change these only when you know what they do.",
            ))
            .child(group("Everything else").children(rows))
            .child(group("Single event types").children(events))
            .when(editable, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(div().flex_1().min_w_0().child(self.levels_page.event_type.clone()))
                        .child(
                            div()
                                .w(px(LEVEL_WIDTH))
                                .child(self.levels_page.new_level.clone()),
                        )
                        .child(form::button(
                            "add-event-level",
                            "Add",
                            false,
                            true,
                            Box::new(|this, window, cx| this.add_event_level(window, cx)),
                            cx,
                        )),
                )
            })
            .into_any_element()
    }

    fn render_level(
        &self,
        index: usize,
        entry: Entry,
        editable: bool,
        cx: &mut Context<ChatView>,
    ) -> AnyElement {
        let Entry {
            title,
            event_type,
            slot,
            level,
        } = entry;
        let editing = self.levels_page.editing.as_ref() == Some(&slot);
        let removable = matches!(slot, LevelSlot::Event(_));
        let (edit, remove) = (slot.clone(), slot.clone());
        let row = div()
            .flex()
            .items_center()
            .gap(px(GAP))
            .min_h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING))
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::FIELD))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(GAP))
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(title))
                    .children(event_type.map(|event_type| {
                        div()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .pb(theme::lift(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(event_type)
                    })),
            );
        if !editable {
            return row.child(level.to_string()).into_any_element();
        }
        let ready = !self.status.busy;
        if editing {
            return row
                .child(
                    div()
                        .w(px(LEVEL_WIDTH))
                        .child(self.levels_page.level.clone()),
                )
                .child(form::button(
                    "save-event-level",
                    "Save",
                    false,
                    ready,
                    Box::new(move |this, _, cx| this.save_event_level(slot.clone(), cx)),
                    cx,
                ))
                .into_any_element();
        }
        row.child(form::button(
            ("event-level", index),
            level.to_string(),
            false,
            ready,
            Box::new(move |this, window, cx| {
                this.edit_event_level(edit.clone(), level, window, cx)
            }),
            cx,
        ))
        .when(removable, |this| {
            this.child(form::icon_button(
                ("default-level", index),
                icons::CLOSE,
                "Use the default",
                ready,
                Box::new(move |this, _, _| this.set_event_level(remove.clone(), None)),
                cx,
            ))
        })
        .into_any_element()
    }
}

impl ChatView {
    fn edit_event_level(
        &mut self,
        slot: LevelSlot,
        level: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(panel) = panel(self) {
            panel.levels_page.editing = Some(slot);
            panel.levels_page.level.update(cx, |input, cx| {
                input.set_text(&level.to_string(), window, cx)
            });
        }
    }

    fn save_event_level(&mut self, slot: LevelSlot, cx: &mut Context<Self>) {
        let Some(panel) = panel(self) else {
            return;
        };
        match panel.levels_page.level.read(cx).text().trim().parse() {
            Ok(level) => self.set_event_level(slot, Some(level)),
            Err(_) => panel.status.error = Some("The level must be a whole number.".into()),
        }
    }

    fn add_event_level(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = panel(self) else {
            return;
        };
        let page = &panel.levels_page;
        let event_type: Arc<str> = page.event_type.read(cx).text().trim().into();
        let level = page.new_level.read(cx).text().trim().parse();
        match level {
            Ok(level) if !event_type.is_empty() => {
                for input in [page.event_type.clone(), page.new_level.clone()] {
                    input.update(cx, |input, cx| input.clear(window, cx));
                }
                self.set_event_level(LevelSlot::Event(event_type), Some(level))
            }
            _ => {
                panel.status.error = Some("Fill in an event type and a whole number.".into());
            }
        }
    }

    fn set_event_level(&mut self, slot: LevelSlot, level: Option<i64>) {
        let Some(panel) = panel(self) else {
            return;
        };
        let command = ServerCommand::SetEventLevel {
            room_id: panel.room_id.clone(),
            slot: slot.clone(),
            level,
        };
        self.panel_change(Change::EventLevel { slot, level }, command);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_update_add_and_remove_levels() {
        let mut levels = EventLevels {
            events: vec![("m.room.name".into(), 50)],
            messages: 0,
            state: 50,
            members: 0,
            own_level: 100,
            can_edit: true,
        };
        let topic = LevelSlot::Event("m.room.topic".into());
        change(&mut levels, &LevelSlot::State, Some(75));
        change(&mut levels, &topic, Some(60));
        change(&mut levels, &LevelSlot::Event("m.room.name".into()), None);
        assert_eq!(levels.state, 75);
        assert_eq!(levels.events, [("m.room.topic".into(), 60)]);
    }
}
