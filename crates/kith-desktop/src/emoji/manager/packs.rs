use crate::zoom::px;
use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, prelude::*, rgb};
use kith_core::{EmojiCommand, ManagedPack, PackEdit, PackRef};

use crate::{
    emoji::{EmojiStore, render_image},
    icons, theme,
    ui::{ButtonKind, icon_button, menu_row, radio_row, switch, tooltip},
};

use super::{Confirm, EmojiManager, GAP, LIST_AVATAR, PADDING, View, button, menu::Menu};

const LIST_WIDTH: f32 = 200.0;
const HEADER_AVATAR: f32 = 48.0;
const ROW_PADDING: f32 = 6.0;

impl EmojiManager {
    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let can_create = self
            .library
            .as_ref()
            .is_some_and(|library| !library.rooms.is_empty());
        let rows: Vec<AnyElement> = self
            .library_packs()
            .iter()
            .enumerate()
            .map(|(index, pack)| self.render_list_row(index, pack, cx))
            .collect();
        div()
            .w(px(LIST_WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("emoji-pack-rows")
                    .min_h_0()
                    .overflow_y_scroll()
                    .py(px(GAP / 2.0))
                    .children(rows),
            )
            .when(can_create, |this| {
                let open = matches!(self.view, View::Create);
                this.child(
                    menu_row("emoji-new-pack", open, theme::TEXT_SECONDARY)
                        .child(icons::ADD)
                        .child("New pack")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.view = View::Create;
                            this.create_room = 0;
                            this.status = None;
                            this.start_naming("", window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    fn render_list_row(
        &self,
        index: usize,
        pack: &ManagedPack,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = Some(&pack.pack) == self.pack.as_ref() && !matches!(self.view, View::Create);
        let target = pack.pack.clone();
        div()
            .id(("emoji-pack", index))
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(GAP))
            .py(px(ROW_PADDING))
            .rounded(px(theme::RADIUS))
            .when(selected, |this| this.bg(rgb(theme::SELECTED)))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::FIELD)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.view = View::Grid;
                this.status = None;
                this.show_pack(Some(target.clone()));
                cx.notify();
            }))
            .child(pack_avatar(pack, LIST_AVATAR, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(if selected {
                                theme::TEXT_BRIGHT
                            } else {
                                theme::TEXT_SECONDARY
                            }))
                            .child(pack_name(pack)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(self.list_detail(pack)),
                    ),
            )
            .when(!pack.editable, |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::DIM))
                        .child(icons::LOCK),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_pack(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(pack) = self.current() else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::MUTED))
                .child("No emoji packs here yet.")
                .into_any_element();
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.render_header(pack, cx))
            .child(self.render_toolbar(pack, cx))
            .child(self.render_grid(pack, cx))
            .children(self.render_editor(pack, cx))
            .into_any_element()
    }

    fn list_detail(&self, pack: &ManagedPack) -> SharedString {
        let count = pack.entries.len();
        match &pack.room_name {
            Some(room) if self.scope.is_none() => format!("{count} in {room}").into(),
            _ => format!("{count} emoji").into(),
        }
    }

    fn render_header(&self, pack: &ManagedPack, cx: &mut Context<Self>) -> AnyElement {
        if self.confirm == Some(Confirm::Pack) {
            return self.render_delete_question(cx);
        }
        let editable = pack.editable;
        let avatar = div()
            .id("emoji-pack-avatar")
            .flex_none()
            .child(pack_avatar(pack, HEADER_AVATAR, cx))
            .when(editable, |this| {
                this.cursor_pointer()
                    .tooltip(tooltip("Change picture"))
                    .on_click(cx.listener(|this, _, _, cx| this.choose_picture(cx)))
            });
        let header = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(PADDING))
            .p(px(PADDING))
            .child(avatar);
        if self.renaming {
            return header
                .child(div().flex_1().min_w_0().child(self.name.clone()))
                .child(button(
                    "emoji-name-cancel",
                    "Cancel",
                    ButtonKind::Quiet,
                    true,
                    cx,
                    |this, _, cx| {
                        this.renaming = false;
                        cx.notify();
                    },
                ))
                .child(button(
                    "emoji-name-save",
                    "Save",
                    ButtonKind::Primary,
                    true,
                    cx,
                    |this, _, cx| this.submit_name(cx),
                ))
                .into_any_element();
        }
        let subtitle: SharedString = match (&pack.pack, &pack.room_name) {
            (PackRef::Personal, _) => "Only you, in every room".into(),
            (_, Some(room)) => format!("For everyone in {room}").into(),
            _ => SharedString::default(),
        };
        let everywhere = matches!(pack.pack, PackRef::Room { .. })
            .then(|| render_everywhere(pack.pack.clone(), pack.enabled_globally));
        header
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::TITLE_TEXT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT_BRIGHT))
                            .child(pack_name(pack)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(subtitle),
                    ),
            )
            .children(everywhere)
            .when(editable, |this| {
                this.child(button(
                    "emoji-add-images",
                    "Add images",
                    ButtonKind::Primary,
                    true,
                    cx,
                    |this, _, cx| this.choose_files(false, cx),
                ))
                .child(
                    icon_button("emoji-pack-more", icons::MORE, "More").on_click(cx.listener(
                        |this, event: &ClickEvent, _, cx| {
                            this.open_menu(Menu::Pack, event.position(), cx)
                        },
                    )),
                )
            })
            .into_any_element()
    }

    fn render_delete_question(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(GAP))
            .p(px(PADDING))
            .min_h(px(HEADER_AVATAR + 2.0 * PADDING))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .child("Delete this pack and all its emoji for everyone?")
                    .child(
                        div()
                            .text_size(px(theme::SMALL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child("This can't be undone."),
                    ),
            )
            .child(button(
                "emoji-pack-delete-no",
                "Cancel",
                ButtonKind::Quiet,
                true,
                cx,
                |this, _, cx| {
                    this.confirm = None;
                    cx.notify();
                },
            ))
            .child(button(
                "emoji-pack-delete-yes",
                "Delete",
                ButtonKind::Danger,
                true,
                cx,
                |this, _, cx| this.edit(vec![PackEdit::Delete], cx),
            ))
            .into_any_element()
    }

    pub(super) fn render_create(&self, cx: &mut Context<Self>) -> AnyElement {
        let rooms = self
            .library
            .as_ref()
            .map(|library| library.rooms.as_slice())
            .unwrap_or_default();
        let chosen = self.create_room;
        let choices: Vec<AnyElement> = rooms
            .iter()
            .enumerate()
            .map(|(index, room)| {
                radio_row(
                    ("emoji-create-room", index),
                    room.name.clone(),
                    index == chosen,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.create_room = index;
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect();
        let ready = !self.name.read(cx).text().trim().is_empty() && !self.waiting;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(PADDING))
            .p(px(PADDING))
            .child(
                div()
                    .text_size(px(theme::TITLE_TEXT_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT_BRIGHT))
                    .child("New pack"),
            )
            .child(self.name.clone())
            .child(
                div()
                    .whitespace_normal()
                    .text_color(rgb(theme::MUTED))
                    .child("Who can use it? Everyone in the room or space you pick."),
            )
            .child(
                div()
                    .id("emoji-create-rooms")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(choices),
            )
            .child(
                div()
                    .flex()
                    .gap(px(GAP))
                    .justify_end()
                    .child(button(
                        "emoji-create-cancel",
                        "Cancel",
                        ButtonKind::Quiet,
                        true,
                        cx,
                        |this, _, cx| {
                            this.view = View::Grid;
                            this.renaming = false;
                            cx.notify();
                        },
                    ))
                    .child(button(
                        "emoji-create",
                        "Create",
                        ButtonKind::Primary,
                        ready,
                        cx,
                        |this, _, cx| this.create(cx),
                    )),
            )
            .into_any_element()
    }
}

pub fn pack_name(pack: &ManagedPack) -> SharedString {
    match (&pack.name, &pack.pack, &pack.room_name) {
        (Some(name), _, _) => name.clone().into(),
        (None, PackRef::Personal, _) => "Your emoji".into(),
        (None, _, Some(room)) => room.clone().into(),
        (None, _, None) => "Emoji pack".into(),
    }
}

fn render_everywhere(pack: PackRef, enabled: bool) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child("Use in every room")
        .child(
            switch("emoji-pack-everywhere", enabled).on_click(move |_, _, cx| {
                cx.global::<EmojiStore>().command(EmojiCommand::EnablePack {
                    pack: pack.clone(),
                    on: !enabled,
                });
            }),
        )
        .into_any_element()
}

pub(super) fn pack_avatar(
    pack: &ManagedPack,
    size: f32,
    cx: &mut Context<EmojiManager>,
) -> AnyElement {
    let first = || pack.entries.first()?.emoji.media.as_ref();
    match pack.avatar.as_ref().or_else(first) {
        Some(avatar) => render_image(avatar, size, cx),
        None => div()
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(theme::RADIUS))
            .bg(rgb(theme::SELECTED))
            .text_color(rgb(theme::MUTED))
            .child(icons::PACKAGE)
            .into_any_element(),
    }
}
