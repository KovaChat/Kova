use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*};
use kith_core::{RoomCommand, RoomVersion};

use crate::{
    input::TextInput,
    ui::{self, ButtonKind},
};

use super::{super::ChatView, create::create_dialog, form, text_input};

const GAP: f32 = 12.0;

pub struct Advanced {
    open: bool,
    default: Option<Arc<str>>,
    versions: Vec<RoomVersion>,
    chosen: Option<usize>,
    creators: Entity<TextInput>,
}

fn parse_creators(text: &str) -> Result<Vec<Arc<str>>, SharedString> {
    text.split([',', ' '])
        .map(str::trim)
        .filter(|user| !user.is_empty())
        .map(
            |user| match user.strip_prefix('@').and_then(|rest| rest.split_once(':')) {
                Some((name, server)) if !name.is_empty() && !server.is_empty() => Ok(user.into()),
                _ => Err(format!("{user} is not a Matrix ID like @name:example.org.").into()),
            },
        )
        .collect()
}

impl Advanced {
    pub fn new(window: &mut Window, cx: &mut Context<ChatView>) -> Self {
        Self {
            open: false,
            default: None,
            versions: Vec::new(),
            chosen: None,
            creators: text_input("@name:example.org, @other:example.org", false, window, cx),
        }
    }

    pub fn loaded(&mut self, default: Arc<str>, available: Vec<RoomVersion>) {
        self.versions = available
            .into_iter()
            .filter(|version| version.stable)
            .collect();
        self.versions
            .sort_by_key(|version| version.id.parse::<u32>().unwrap_or(u32::MAX));
        self.chosen = self
            .versions
            .iter()
            .position(|version| version.id == default);
        self.default = Some(default);
    }

    fn picked(&self) -> Option<&RoomVersion> {
        self.versions.get(self.chosen?)
    }

    pub fn version(&self) -> Option<Arc<str>> {
        let picked = &self.picked()?.id;
        (self.default.as_ref() != Some(picked)).then(|| picked.clone())
    }

    pub fn creators(&self, cx: &Context<ChatView>) -> Result<Vec<Arc<str>>, SharedString> {
        if !self.picked().is_some_and(|version| version.extra_creators) {
            return Ok(Vec::new());
        }
        parse_creators(self.creators.read(cx).text())
    }

    pub fn render(&self, enabled: bool, cx: &mut Context<ChatView>) -> AnyElement {
        if !self.open {
            return div()
                .flex()
                .child(
                    ui::button("create-advanced", "Advanced", ButtonKind::Quiet)
                        .px_0()
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(dialog) = create_dialog(this) {
                                dialog.advanced.open = true;
                                this.client.room(RoomCommand::LoadVersions);
                            }
                            cx.notify();
                        })),
                )
                .into_any_element();
        }
        let versions: Vec<(usize, SharedString)> = self
            .versions
            .iter()
            .enumerate()
            .map(|(index, version)| (index, version.id.clone().into()))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(form::choices(
                "room-version",
                "Room version",
                &versions,
                self.chosen.unwrap_or(usize::MAX),
                enabled,
                |this, index| {
                    if let Some(dialog) = create_dialog(this) {
                        dialog.advanced.chosen = Some(index);
                    }
                },
                cx,
            ))
            .when(
                self.picked().is_some_and(|version| version.extra_creators),
                |this| {
                    this.child(form::field("Other creators", &self.creators))
                        .child(form::help(
                            "They get the same rank as you, above every admin, and nobody can take it away.",
                        ))
                },
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creators_are_matrix_ids_split_by_commas_or_spaces() {
        let names = |text| {
            parse_creators(text).map(|users| {
                users
                    .iter()
                    .map(|user| user.to_string())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(names("").unwrap().len(), 0);
        assert_eq!(names("@a:x, @b:y @c:z").unwrap(), ["@a:x", "@b:y", "@c:z"]);
        assert!(names("@a:x, bob").is_err());
    }
}
