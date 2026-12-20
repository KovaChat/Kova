use crate::zoom::px;
use gpui::{
    AnyElement, Context, MouseButton, Pixels, Point, SharedString, Stateful, anchored, deferred,
    div, point, prelude::*,
};
use kith_core::{ManagedPack, PackEdit, PackRef, PackUsage};

use crate::{
    icons::{self, Icon},
    theme,
    ui::{divider, menu_row, menu_rows, popover, radio_row, section_label},
};

use super::{Confirm, EmojiManager, packs::pack_name};

const WIDTH: f32 = 240.0;
const LIST_HEIGHT: f32 = 280.0;
const WINDOW_MARGIN: f32 = 8.0;
const LABEL_INSET: f32 = 8.0;
const BELOW_POINTER: f32 = 8.0;
const USAGES: [(PackUsage, &str); 3] = [
    (PackUsage::Emoticon, "Emoji"),
    (PackUsage::Sticker, "Stickers"),
    (PackUsage::Both, "Emoji and stickers"),
];

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Menu {
    Pack,
    Copy,
    Move,
}

impl EmojiManager {
    pub(super) fn open_menu(
        &mut self,
        menu: Menu,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.menu = Some((menu, position + point(px(0.0), px(BELOW_POINTER))));
        cx.notify();
    }

    pub(super) fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (menu, position) = self.menu?;
        let rows = match menu {
            Menu::Pack => self.pack_rows(self.current()?, cx),
            Menu::Copy => self.target_rows(true, cx),
            Menu::Move => self.target_rows(false, cx),
        };
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(
                        popover("emoji-manager-menu")
                            .w(px(WIDTH))
                            .max_h(px(LIST_HEIGHT))
                            .overflow_y_scroll()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                this.menu = None;
                                cx.notify();
                            }))
                            .child(menu_rows().children(rows)),
                    ),
            )
            .into_any_element(),
        )
    }

    fn pack_rows(&self, pack: &ManagedPack, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = pack.name.as_deref().unwrap_or_default().to_owned();
        let usage = pack.usage;
        let mut rows = vec![
            row("emoji-menu-rename", icons::EDIT, "Rename", false)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.menu = None;
                    this.start_naming(&name, window, cx);
                }))
                .into_any_element(),
            row("emoji-menu-picture", icons::IMAGE, "Change picture", false)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.menu = None;
                    this.choose_picture(cx);
                }))
                .into_any_element(),
            row(
                "emoji-menu-folder",
                icons::FOLDER_PLUS,
                "Add a folder of images",
                false,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.menu = None;
                this.choose_files(true, cx);
            }))
            .into_any_element(),
            divider().into_any_element(),
            section_label()
                .px(px(LABEL_INSET))
                .child("Use as")
                .into_any_element(),
        ];
        rows.extend(USAGES.iter().enumerate().map(|(index, (choice, label))| {
            radio_row(("emoji-usage", index), *label, *choice == usage)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.menu = None;
                    this.edit(vec![PackEdit::SetUsage(*choice)], cx);
                }))
                .into_any_element()
        }));
        if matches!(pack.pack, PackRef::Room { .. }) {
            rows.push(divider().into_any_element());
            rows.push(
                row("emoji-menu-delete", icons::DELETE, "Delete pack", true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        this.confirm = Some(Confirm::Pack);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        rows
    }

    fn target_rows(&self, keep: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.targets()
            .iter()
            .enumerate()
            .map(|(index, pack)| {
                let target = pack.pack.clone();
                menu_row(("emoji-target", index), false, theme::TEXT_SECONDARY)
                    .child(super::packs::pack_avatar(pack, super::LIST_AVATAR, cx))
                    .child(div().flex_1().min_w_0().truncate().child(pack_name(pack)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        this.transfer(target.clone(), keep, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }
}

fn row(
    id: &'static str,
    icon: Icon,
    label: impl Into<SharedString>,
    danger: bool,
) -> Stateful<gpui::Div> {
    let color = if danger {
        theme::ERROR
    } else {
        theme::TEXT_SECONDARY
    };
    menu_row(id, false, color)
        .child(icon)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}
