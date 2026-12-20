use crate::zoom::px;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, rgb};

use crate::{icons, theme, ui::icon_button};

use super::{ChatView, header, server::ServerDialog};

const WIDTH: f32 = 520.0;
const PADDING: f32 = 20.0;
const TOP: f32 = 32.0;
const GAP: f32 = 16.0;

pub struct Form {
    pub title: SharedString,
    pub hint: SharedString,
    pub body: AnyElement,
}

impl ChatView {
    pub fn has_page(&self) -> bool {
        self.card.is_some()
            || self.server.has_page()
            || self.join_dialog.is_some()
            || self.explore.is_some()
    }

    pub fn page_hides_side(&self) -> bool {
        let invites = self.card.is_none()
            && self.server.has_page()
            && matches!(self.server.dialog, Some(ServerDialog::Invite(_)));
        self.has_page() && !invites
    }

    pub fn leave_pages(&mut self) -> bool {
        let open = self.has_page();
        if self.server.has_page() {
            self.server.dialog = None;
        }
        self.card = None;
        self.peek = None;
        self.join_dialog = None;
        self.explore = None;
        self.refocus_composer |= open;
        open
    }

    pub fn close_page(&mut self, cx: &mut Context<Self>) -> bool {
        let open = if self.card.take().is_some() {
            self.peek = None;
            true
        } else if self.server.has_page() {
            self.server.close()
        } else {
            self.join_dialog.take().is_some() || self.close_explore(cx)
        };
        if open {
            self.refocus_composer = true;
            cx.notify();
        }
        open
    }

    pub fn render_page(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self
            .render_card(cx)
            .or_else(|| {
                self.server
                    .has_page()
                    .then(|| self.render_server_form(cx))
                    .flatten()
            })
            .or_else(|| self.render_join(cx));
        let (title, body) = match form {
            Some(form) => (form.title.clone(), render_form(form)),
            None => ("Explore".into(), self.render_explore(cx)?),
        };
        Some(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .h_full()
                .children(self.render_verification_banner(cx))
                .child(
                    header::bar(self, cx)
                        .child(header::title(title))
                        .child(div().flex_1())
                        .child(
                            icon_button("page-close", icons::CLOSE, "Close (Esc)").on_click(
                                cx.listener(|this, _, _, cx| {
                                    if this.card.is_none() {
                                        this.leave_pages();
                                    }
                                    this.close_page(cx);
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(body)
                .into_any_element(),
        )
    }
}

fn render_form(form: Form) -> AnyElement {
    div()
        .id("page")
        .flex()
        .flex_col()
        .items_center()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(PADDING))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(GAP))
                .w(px(WIDTH))
                .max_w_full()
                .py(px(TOP))
                .when(!form.hint.is_empty(), |this| {
                    this.child(
                        div()
                            .w_full()
                            .whitespace_normal()
                            .text_color(rgb(theme::MUTED))
                            .child(form.hint),
                    )
                })
                .child(form.body),
        )
        .into_any_element()
}
