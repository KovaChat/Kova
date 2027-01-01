use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, ClipboardItem, Context, SharedString, div, prelude::*, rgb};
use kova_core::SecurityCommand;

use crate::{
    theme,
    ui::{self, ButtonKind},
};

use super::view::{Section, SettingsView};

const PADDING: f32 = 8.0;
const FIELD_PADDING: f32 = 12.0;
const KEEP: &str =
    "You need this key to read encrypted messages on a new device. Keep it somewhere safe.";
const NO_KEY: &str = concat!(
    "There is no recovery key in your ",
    keyring!(),
    " for this account."
);

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum KeyPlace {
    #[default]
    Actions,
    MessageKeys,
    Advanced,
}

#[derive(Default)]
pub(super) struct ShownKey {
    key: Option<SharedString>,
    place: KeyPlace,
    waiting: bool,
}

impl ShownKey {
    pub fn is_open(&self, place: KeyPlace) -> bool {
        self.key.is_some() && self.place == place
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting
    }
}

impl SettingsView {
    pub fn recovery_key(&mut self, key: Arc<str>, cx: &mut Context<Self>) {
        if self.section != Section::Encryption {
            self.select(Section::Encryption, cx);
        }
        self.shown_key.key = Some(key.into());
        self.shown_key.waiting = false;
        cx.notify();
    }

    pub fn saved_key(&mut self, key: Option<Arc<str>>, cx: &mut Context<Self>) {
        match key {
            Some(key) => self.recovery_key(key, cx),
            None => self.status = Some(NO_KEY.into()),
        }
        cx.notify();
    }

    pub fn security_failed(&mut self, cx: &mut Context<Self>) {
        self.shown_key.waiting = false;
        cx.notify();
    }

    pub(super) fn show_key_at(&mut self, place: KeyPlace) {
        self.shown_key = ShownKey {
            place,
            ..ShownKey::default()
        };
    }

    pub(super) fn make_key(
        &mut self,
        place: KeyPlace,
        command: SecurityCommand,
        cx: &mut Context<Self>,
    ) {
        if !self.shown_key.waiting {
            self.show_key_at(place);
            self.shown_key.waiting = true;
            self.client.security(command);
            cx.notify();
        }
    }

    pub(super) fn render_key(&self, place: KeyPlace, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = self
            .shown_key
            .key
            .clone()
            .filter(|_| self.shown_key.place == place)?;
        let copied = key.clone();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(PADDING))
                .pb(px(PADDING))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(PADDING))
                        .p(px(PADDING))
                        .pl(px(FIELD_PADDING))
                        .rounded(px(theme::RADIUS))
                        .bg(rgb(theme::FIELD))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .font_family(theme::CODE_FONT)
                                .text_color(rgb(theme::TEXT_BRIGHT))
                                .child(key),
                        )
                        .child(ui::button("copy-key", "Copy", ButtonKind::Plain).on_click(
                            move |_, _, cx| {
                                let key = ClipboardItem::new_string(copied.to_string());
                                cx.write_to_clipboard(key);
                            },
                        ))
                        .child(ui::button("hide-key", "Hide", ButtonKind::Quiet).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.shown_key.key = None;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .whitespace_normal()
                        .text_size(px(theme::LABEL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(KEEP),
                )
                .into_any_element(),
        )
    }
}
