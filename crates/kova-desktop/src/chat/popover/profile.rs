use crate::zoom::px;
use gpui::{
    AnyElement, ClipboardItem, Context, Entity, Focusable, MouseButton, SharedString, Subscription,
    Window, div, prelude::*, rgb,
};
use kova_core::{Presence, ProfileCommand};

use crate::{
    icons,
    input::{Submitted, TextInput},
    profile::{
        PRESENCES, PresenceLine, ProfileStore,
        card::{self, CardView},
        status_dot,
    },
    settings::EditProfile,
    theme,
    ui::{icon_button, menu_row, menu_rows, popover},
};

use super::{
    super::{
        ChatView,
        menu::{Confirm, ConfirmAction},
    },
    Popover, SMALL_ROW_HEIGHT, closes_flyout, flyout_row, note_text, swallow_clicks,
};

const LEFT: f32 = 64.0;
const EDIT_INSET: f32 = 8.0;
const BOTTOM: f32 = 60.0;
const PADDING: f32 = 14.0;
const HEADER_GAP: f32 = 12.0;
const DOT_SIZE: f32 = 8.0;
const ROW_GAP: f32 = 10.0;
const HINT_PADDING: f32 = 6.0;
const LABEL_PADDING: f32 = 8.0;
const RECOVERY_HINT: &str = "Set up recovery first if you have not, or you may lose access to your encrypted messages on this device.";

pub struct ProfilePopover {
    pub flyout: bool,
    status: Entity<TextInput>,
    saved: SharedString,
    _subscription: Subscription,
}

impl ProfilePopover {
    pub fn save_status(&self, view: &ChatView, cx: &mut Context<ChatView>) {
        let text = self.status.read(cx).text().trim().to_owned();
        if text != self.saved.as_ref() {
            view.set_presence(current(cx), Some(text).filter(|text| !text.is_empty()));
        }
    }
}

fn current(cx: &Context<ChatView>) -> Presence {
    cx.global::<ProfileStore>()
        .own_status()
        .map_or(Presence::Online, |line| line.presence)
}

impl ChatView {
    pub fn toggle_profile_popover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_popover(cx) {
            return;
        }
        crate::profile::load_own(cx);
        let saved = cx
            .global::<ProfileStore>()
            .own_status()
            .and_then(|line| line.status.clone())
            .unwrap_or_default();
        let status = cx.new(|cx| TextInput::new("Set a status", false, cx).compact());
        status.update(cx, |input, cx| input.set_text(&saved, window, cx));
        let subscription = cx.subscribe(&status, |this, _, _: &Submitted, cx| {
            this.close_popover(cx);
        });
        self.popover = Some(Popover::Profile(ProfilePopover {
            flyout: false,
            status,
            saved,
            _subscription: subscription,
        }));
        window.focus(&self.idle_focus, cx);
        cx.notify();
    }

    fn set_presence(&self, presence: Presence, status: Option<String>) {
        self.client
            .profile(ProfileCommand::SetPresence { presence, status });
    }

    fn pick_presence(&mut self, presence: Presence, cx: &mut Context<Self>) {
        let Some(Popover::Profile(popover)) = &mut self.popover else {
            return;
        };
        let text: SharedString = popover.status.read(cx).text().trim().to_owned().into();
        popover.saved = text.clone();
        self.set_presence(
            presence,
            Some(text.to_string()).filter(|text| !text.is_empty()),
        );
    }

    fn clear_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Popover::Profile(popover)) = &mut self.popover else {
            return;
        };
        popover.saved = SharedString::default();
        popover
            .status
            .update(cx, |input, cx| input.clear(window, cx));
        self.set_presence(current(cx), None);
    }

    pub(super) fn render_profile_popover(
        &self,
        profile: &ProfilePopover,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let name = self.display_name.clone();
        let accounts = crate::people::accounts(cx).list.len();
        let panel = swallow_clicks(popover("profile-popover"))
            .absolute()
            .left(px(LEFT))
            .bottom(px(BOTTOM))
            .w(px(card::WIDTH))
            .child(self.render_profile_head(cx))
            .child(self.render_status_field(profile, window, cx))
            .child(self.render_presences(cx))
            .child(
                menu_rows()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .child(flyout_row(
                        "switch-account",
                        "Switch account",
                        accounts.to_string().into(),
                        profile.flyout,
                        cx,
                    )),
            )
            .child(
                menu_rows()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .child(closes_flyout(
                        menu_row("sign-out", false, theme::ERROR)
                            .h(px(SMALL_ROW_HEIGHT))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .child(format!("Log out of {name}")),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_popover(cx);
                                this.confirm = Some(Confirm {
                                    title: format!("Log out of {name}?").into(),
                                    hint: RECOVERY_HINT,
                                    button: "Log out",
                                    action: ConfirmAction::SignOut,
                                });
                            })),
                        cx,
                    )),
            );
        let mut panels = vec![panel.into_any_element()];
        if profile.flyout {
            panels.push(self.render_account_flyout(cx));
        }
        panels
    }

    fn render_profile_head(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let store = cx.global::<ProfileStore>();
        let view = match store.own() {
            Some(own) => CardView::own(own),
            None => CardView::placeholder(
                &self.user_id,
                self.display_name.clone(),
                self.profile.clone(),
            ),
        };
        let banner = view.banner.as_ref().and_then(|media| store.banner(media));
        let presence = store.own_status().map(|line| PresenceLine {
            status: None,
            ..line.clone()
        });
        let copy = view.user_id.to_string();
        let id_row = card::copyable_id(&view.user_id, false).on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
        });
        card::body(
            &view,
            id_row,
            None,
            presence.as_ref(),
            &self.avatars,
            banner,
            None,
        )
        .w_full()
        .child(
            icon_button("edit-profile", icons::EDIT, "Edit profile")
                .absolute()
                .top(px(EDIT_INSET))
                .right(px(EDIT_INSET))
                .bg(rgb(theme::SELECTED))
                .tab_index(0)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.close_popover(cx);
                    this.refocus_composer = false;
                    window.dispatch_action(Box::new(EditProfile), cx)
                })),
        )
    }

    fn render_status_field(
        &self,
        profile: &ProfilePopover,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = profile.status.focus_handle(cx).is_focused(window);
        let empty = profile.status.read(cx).text().is_empty();
        div().px(px(PADDING)).pb(px(HEADER_GAP)).child(
            div()
                .flex()
                .items_center()
                .h(px(34.0))
                .px(px(2.0))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .child(div().flex_1().min_w_0().child(profile.status.clone()))
                .when(!empty || focused, |this| {
                    this.child(
                        note_text(if empty { "Enter to save" } else { "Clear" })
                            .id("clear-status")
                            .px(px(HINT_PADDING))
                            .when(!empty, |this| {
                                this.cursor_pointer()
                                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.clear_status(window, cx)
                                        }),
                                    )
                            }),
                    )
                }),
        )
    }

    fn render_presences(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = current(cx);
        let rows = PRESENCES.map(|(id, presence, label, hint)| {
            closes_flyout(
                menu_row(id, presence == current, theme::TEXT_SECONDARY)
                    .h(px(SMALL_ROW_HEIGHT))
                    .gap(px(ROW_GAP))
                    .child(status_dot(presence, DOT_SIZE))
                    .child(div().flex_1().child(label))
                    .child(note_text(hint))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_presence(presence, cx))),
                cx,
            )
        });
        menu_rows()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .child(note_text("Status").px(px(LABEL_PADDING)).py(px(4.0)))
            .children(rows)
    }
}
