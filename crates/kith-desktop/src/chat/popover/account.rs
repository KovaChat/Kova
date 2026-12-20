use crate::zoom::px;
use gpui::{AnyElement, Context, div, prelude::*, relative, rgb};
use kith_core::AccountInfo;

use crate::{
    avatar::Avatar,
    icons, people,
    settings::AddAccount,
    theme,
    ui::{menu_row, menu_rows, popover},
};

use super::{super::ChatView, note_text, swallow_clicks};

const LEFT: f32 = 376.0;
const BOTTOM: f32 = 88.0;
const WIDTH: f32 = 256.0;
const LIST_HEIGHT: f32 = 176.0;
const ROW_HEIGHT: f32 = 40.0;
const AVATAR_SIZE: f32 = 24.0;
const ROW_GAP: f32 = 10.0;
const ID_SIZE: f32 = 11.0;
const ADD_ICON_SIZE: f32 = 18.0;

impl ChatView {
    pub(super) fn render_account_flyout(&self, cx: &mut Context<Self>) -> AnyElement {
        let accounts = people::accounts(cx);
        let rows: Vec<AnyElement> = accounts
            .list
            .iter()
            .enumerate()
            .map(|(index, account)| {
                let active = accounts.active.as_deref() == Some(&*account.id);
                self.render_account(index, account, active, cx)
            })
            .collect();
        swallow_clicks(popover("account-flyout"))
            .absolute()
            .left(px(LEFT))
            .bottom(px(BOTTOM))
            .w(px(WIDTH))
            .child(
                menu_rows()
                    .id("account-list")
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(
                menu_rows()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .child(
                        menu_row("add-account", false, theme::TEXT_SECONDARY)
                            .gap(px(ROW_GAP))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .justify_center()
                                    .w(px(AVATAR_SIZE))
                                    .child(icons::ADD.size(ADD_ICON_SIZE)),
                            )
                            .child("Add account")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_popover(cx);
                                window.dispatch_action(Box::new(AddAccount), cx)
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_account(
        &self,
        index: usize,
        account: &AccountInfo,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = if active {
            self.display_name.clone()
        } else {
            people::account_name(account)
        };
        let avatar = if active {
            self.avatars.render(&self.profile, AVATAR_SIZE)
        } else {
            self.avatars.render(
                &Avatar::new(&account.user_id, account.avatar.clone()),
                AVATAR_SIZE,
            )
        };
        let id = account.id.clone();
        menu_row(("account", index), false, theme::TEXT_SECONDARY)
            .h(px(ROW_HEIGHT))
            .gap(px(ROW_GAP))
            .child(avatar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .line_height(relative(1.25))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::LABEL_TEXT_SIZE))
                            .when(active, |this| this.text_color(rgb(theme::TEXT_BRIGHT)))
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(ID_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(account.user_id.to_string()),
                    ),
            )
            .when(active, |this| this.child(note_text("Current")))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.close_popover(cx);
                if !active {
                    this.client.switch_account(id.clone());
                }
            }))
            .into_any_element()
    }
}
