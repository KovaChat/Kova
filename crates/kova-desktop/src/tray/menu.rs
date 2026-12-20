use std::collections::HashMap;

use tokio::sync::mpsc::UnboundedSender;
use zbus::{Variant, fdo, interface};

use super::{EXIT_LABEL, OPEN_LABEL, linux::Message};

pub const PATH: &str = "/MenuBar";
const PROTOCOL_VERSION: u32 = 3;
const REVISION: u32 = 1;
const ROOT: i32 = 0;
const OPEN: i32 = 1;
const EXIT: i32 = 2;
const ITEMS: [(i32, &str); 2] = [(OPEN, OPEN_LABEL), (EXIT, EXIT_LABEL)];
const CLICKED: &str = "clicked";

type Properties = HashMap<&'static str, Variant<'static>>;
type Layout = (i32, Properties, Vec<Variant<'static>>);

pub struct Menu {
    messages: UnboundedSender<Message>,
}

impl Menu {
    pub fn new(messages: UnboundedSender<Message>) -> Self {
        Self { messages }
    }

    fn click(&self, id: i32, kind: &str) -> bool {
        if kind == CLICKED {
            let _ = match id {
                OPEN => self.messages.send(Message::Open),
                EXIT => self.messages.send(Message::Exit),
                _ => Ok(()),
            };
        }
        properties(id).is_some()
    }
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        PROTOCOL_VERSION
    }

    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> fdo::Result<(u32, Layout)> {
        let properties = properties(parent_id).ok_or_else(|| unknown(parent_id))?;
        let children = if parent_id == ROOT && recursion_depth != 0 {
            ITEMS.iter().map(|(id, label)| child(*id, label)).collect()
        } else {
            Vec::new()
        };
        Ok((REVISION, (parent_id, properties, children)))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() {
            vec![ROOT, OPEN, EXIT]
        } else {
            ids
        };
        ids.into_iter()
            .filter_map(|id| Some((id, properties(id)?)))
            .collect()
    }

    fn get_property(&self, id: i32, name: &str) -> fdo::Result<Variant<'static>> {
        properties(id)
            .and_then(|mut properties| properties.remove(name))
            .ok_or_else(|| unknown(id))
    }

    fn event(&self, id: i32, kind: &str, _data: Variant<'_>, _timestamp: u32) {
        self.click(id, kind);
    }

    fn event_group(&self, events: Vec<(i32, String, Variant<'_>, u32)>) -> Vec<i32> {
        events
            .into_iter()
            .filter(|(id, kind, _, _)| !self.click(*id, kind))
            .map(|(id, ..)| id)
            .collect()
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        let unknown = ids
            .into_iter()
            .filter(|id| properties(*id).is_none())
            .collect();
        (Vec::new(), unknown)
    }
}

fn properties(id: i32) -> Option<Properties> {
    if id == ROOT {
        return Some(HashMap::from([(
            "children-display",
            Variant::from("submenu"),
        )]));
    }
    let (_, label) = ITEMS.iter().find(|(item, _)| *item == id)?;
    Some(labelled(label))
}

fn labelled(label: &'static str) -> Properties {
    HashMap::from([("label", Variant::from(label))])
}

fn child(id: i32, label: &'static str) -> Variant<'static> {
    Variant::from(zbus::Structure::from((
        id,
        labelled(label),
        Vec::<Variant<'static>>::new(),
    )))
}

fn unknown(id: i32) -> fdo::Error {
    fdo::Error::InvalidArgs(format!("unknown menu item {id}"))
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;

    use super::*;

    #[test]
    fn clicks_open_and_exit_and_other_events_do_nothing() {
        let (sender, mut messages) = mpsc::unbounded_channel();
        let menu = Menu::new(sender);
        assert!(menu.click(OPEN, CLICKED));
        assert!(menu.click(EXIT, "hovered"));
        assert!(menu.click(EXIT, CLICKED));
        assert!(!menu.click(9, CLICKED));
        assert!(matches!(messages.try_recv(), Ok(Message::Open)));
        assert!(matches!(messages.try_recv(), Ok(Message::Exit)));
        assert!(messages.try_recv().is_err());
    }

    #[test]
    fn the_layout_lists_open_before_exit() {
        let (sender, _messages) = mpsc::unbounded_channel();
        let (_, (id, _, children)) = Menu::new(sender).get_layout(ROOT, -1, Vec::new()).unwrap();
        assert_eq!(id, ROOT);
        assert_eq!(children, [child(OPEN, OPEN_LABEL), child(EXIT, EXIT_LABEL)]);
    }
}
