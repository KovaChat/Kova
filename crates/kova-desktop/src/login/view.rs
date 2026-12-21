use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, Image, SharedString, Stateful, Window, div, img,
    prelude::*, rgb,
};
use kova_core::LoginMethods;

use crate::{
    icons,
    input::TextInput,
    logo, theme,
    ui::{ButtonKind, button, switch},
};

use super::{
    Busy, CONTEXT, DeviceCode, FocusNext, FocusPrevious, LoginView, Page, SUGGESTED_HOMESERVER,
    SUGGESTED_HOMESERVER_RULES, takes_new_accounts,
};

const WIDTH: f32 = 380.0;
const SECTION_GAP: f32 = 32.0;
const GAP: f32 = 16.0;
const LABEL_GAP: f32 = 6.0;
const TITLE_GAP: f32 = 4.0;
const WORDMARK_HEIGHT: f32 = 44.0;
const WORDMARK_INSET: f32 = 8.0;
const PROVIDER_ICON_SIZE: f32 = 16.0;
const CODE_SIZE: f32 = 32.0;
const BUSY_OPACITY: f32 = 0.45;

impl LoginView {
    fn title(&self) -> (SharedString, SharedString) {
        match (self.page, &self.methods, &self.ended) {
            (_, _, Some(ended)) if ended.again => (
                "Log in again".into(),
                format!(
                    "Your session as {} has ended. Your messages and encryption keys are still on this device.",
                    ended.user_id
                )
                .into(),
            ),
            _ if self.code.is_some() => (
                "Log in with a code".into(),
                "Enter this code on a phone or computer where you are logged in to your account.".into(),
            ),
            (Page::Welcome, _, _) => (
                "Welcome to Kova".into(),
                "Kova is a chat app for Matrix, an open network that no single company owns.".into(),
            ),
            (Page::Register, None, _) => ("Create an account".into(), on_suggested()),
            (Page::Register, Some(methods), _) if &*methods.homeserver == SUGGESTED_HOMESERVER => {
                ("Create an account".into(), on_suggested())
            }
            (_, None, _) => (
                "Log in to Matrix".into(),
                "Your homeserver is where your account lives, like matrix.org. Kova asks it how you can log in.".into(),
            ),
            (Page::LogIn, Some(methods), _) => ("Log in".into(), on_server(methods)),
            (Page::Register, Some(methods), _) => ("Create an account".into(), on_server(methods)),
            (Page::Reset, Some(_), _) => (
                "Set a new password".into(),
                "Your homeserver sends a link to the email address of your account. Open it, then come back here.".into(),
            ),
        }
    }

    fn render_form(&self, cx: &mut Context<Self>) -> Div {
        let form = div().flex().flex_col().gap(px(GAP));
        if let Some(code) = &self.code {
            return form.child(render_code(code));
        }
        if self.page == Page::Welcome {
            return self.render_welcome(cx);
        }
        let Some(methods) = &self.methods else {
            if self.page == Page::Register {
                return form.child(self.submit_button("Try again", cx));
            }
            if self.logs_in_again() {
                return form.child(self.submit_button("Asking your homeserver", cx));
            }
            return form
                .child(field("Homeserver", &self.homeserver))
                .child(self.submit_button("Continue", cx));
        };
        match self.page {
            Page::Welcome => form,
            Page::LogIn => self.render_log_in(form, methods, cx),
            Page::Register if methods.oauth => form.child(self.browser_button(
                "register-browser",
                "Create an account in your browser".into(),
                None,
                None,
                cx,
            )),
            Page::Register => self
                .render_providers(form, "Sign up with", methods, cx)
                .child(field("Username", &self.user))
                .child(field("Password", &self.password))
                .child(field("Password again", &self.repeat))
                .when(&*methods.homeserver == SUGGESTED_HOMESERVER, |this| {
                    this.child(render_rules())
                })
                .child(self.submit_button("Create account", cx)),
            Page::Reset => form
                .child(field("Email", &self.email))
                .child(field("New password", &self.password))
                .child(field("New password again", &self.repeat))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .child(div().flex_1().child("Log out all other devices"))
                        .child(switch("log-out-devices", self.log_out_devices).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.log_out_devices = !this.log_out_devices;
                                cx.notify();
                            }),
                        )),
                )
                .child(self.submit_button("Send the link", cx)),
        }
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                start(
                    "new-to-matrix",
                    "I'm new to Matrix",
                    "Create a free account. It takes a minute.",
                )
                .on_click(
                    cx.listener(|this, _, window, cx| this.register_at_suggested(window, cx)),
                ),
            )
            .child(
                start(
                    "know-matrix",
                    "I already know Matrix",
                    "Log in, or pick a homeserver yourself.",
                )
                .on_click(cx.listener(|this, _, window, cx| this.know_matrix(window, cx))),
            )
    }

    fn render_log_in(&self, form: Div, methods: &LoginMethods, cx: &mut Context<Self>) -> Div {
        let mut form = form;
        if methods.oauth {
            form = form.child(self.browser_button(
                "oauth",
                "Continue in your browser".into(),
                None,
                None,
                cx,
            ));
        } else {
            form = self.render_providers(form, "Continue with", methods, cx);
        }
        if methods.qr_code && !self.logs_in_again() {
            form = form.child(
                button("log-in-qr", "Log in with a QR code", ButtonKind::Plain)
                    .w_full()
                    .when(self.busy != Busy::No, |this| {
                        this.opacity(BUSY_OPACITY).cursor_default()
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.submit_qr_code(cx))),
            );
        }
        if methods.device_code && !self.logs_in_again() {
            form = form.child(
                button("log-in-code", "Log in with a code", ButtonKind::Plain)
                    .w_full()
                    .when(self.busy != Busy::No, |this| {
                        this.opacity(BUSY_OPACITY).cursor_default()
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.submit_code(cx))),
            );
        }
        if methods.password && self.with_password {
            form = form
                .when(!self.logs_in_again(), |this| {
                    this.child(field("Username or email address", &self.user))
                })
                .child(field("Password", &self.password))
                .child(self.submit_button("Log in", cx));
        }
        if !methods.password && !methods.oauth && methods.providers.is_empty() {
            form = form.child(
                div()
                    .whitespace_normal()
                    .text_color(rgb(theme::ERROR))
                    .child("This homeserver has no login method Kova can use."),
            );
        }
        form
    }

    fn render_providers(
        &self,
        form: Div,
        verb: &'static str,
        methods: &LoginMethods,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut form = form;
        for provider in &methods.providers {
            let icon = provider
                .icon
                .as_ref()
                .and_then(|icon| self.icons.get(&icon.key))
                .cloned();
            form = form.child(self.browser_button(
                format!("sso-{}", provider.id),
                format!("{verb} {}", provider.name).into(),
                Some(provider.id.to_string()),
                icon,
                cx,
            ));
        }
        form
    }

    fn render_links(&self, cx: &mut Context<Self>) -> Div {
        let mut links = div().flex().flex_wrap().gap(px(GAP));
        if self.busy == Busy::Browser || self.code.is_some() {
            return links.child(link("cancel-browser", "Cancel").on_click(cx.listener(
                |this, _, _, cx| {
                    this.cancel();
                    cx.notify();
                },
            )));
        }
        let Some(methods) = &self.methods else {
            if self.logs_in_again() {
                links = links.child(link("other-account", "Use another account").on_click(
                    cx.listener(|this, _, window, cx| this.change_homeserver(window, cx)),
                ));
            } else if self.page != Page::Welcome {
                links = links.child(
                    link("to-welcome", "Back")
                        .on_click(cx.listener(|this, _, window, cx| this.welcome(window, cx))),
                );
            }
            return links;
        };
        let again = self.logs_in_again();
        let mut add = |id: &'static str, label: &'static str, page: Page| {
            links = std::mem::replace(&mut links, div()).child(link(id, label).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.notice = None;
                    this.show(page, window, cx)
                }),
            ));
        };
        match self.page {
            Page::Welcome => {}
            Page::LogIn => {
                if !again && takes_new_accounts(methods) {
                    add("to-register", "Create an account", Page::Register);
                }
                if methods.password && !self.with_password {
                    links = std::mem::replace(&mut links, div()).child(
                        link("with-password", "Log in with a password").on_click(cx.listener(
                            |this, _, _, cx| {
                                this.with_password = true;
                                cx.notify();
                            },
                        )),
                    );
                } else if methods.password && !methods.oauth && !again {
                    add("to-reset", "Forgot password?", Page::Reset);
                }
            }
            Page::Register | Page::Reset => add("to-log-in", "Back to log in", Page::LogIn),
        }
        links.child(
            link(
                "change-homeserver",
                if again {
                    "Use another account"
                } else {
                    "Change homeserver"
                },
            )
            .on_click(cx.listener(|this, _, window, cx| this.change_homeserver(window, cx))),
        )
    }

    fn submit_button(&self, label: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let busy = self.busy != Busy::No;
        let label = if self.busy == Busy::Waiting {
            "One moment"
        } else {
            label
        };
        button("log-in-submit", label, ButtonKind::Primary)
            .w_full()
            .when(busy, |this| this.opacity(BUSY_OPACITY).cursor_default())
            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
            .into_any_element()
    }

    fn browser_button(
        &self,
        id: impl Into<SharedString>,
        label: SharedString,
        provider: Option<String>,
        icon: Option<Arc<Image>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let waiting = self.busy == Busy::Browser;
        let kind = if self
            .methods
            .as_ref()
            .is_some_and(|methods| methods.password && self.with_password)
        {
            ButtonKind::Plain
        } else {
            ButtonKind::Primary
        };
        let label = if waiting {
            "Finish in your browser".into()
        } else {
            label
        };
        button(id.into(), SharedString::default(), kind)
            .w_full()
            .gap(px(LABEL_GAP))
            .children(icon.map(|icon| img(icon).flex_none().size(px(PROVIDER_ICON_SIZE))))
            .child(label)
            .when(waiting, |this| this.opacity(BUSY_OPACITY).cursor_default())
            .on_click(cx.listener(move |this, _, _, cx| this.submit_browser(provider.clone(), cx)))
            .into_any_element()
    }
}

fn render_code(code: &DeviceCode) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .child(
            div()
                .flex()
                .justify_center()
                .py(px(GAP))
                .rounded(px(theme::RADIUS))
                .bg(rgb(theme::FIELD))
                .font_family(theme::CODE_FONT)
                .text_size(px(CODE_SIZE))
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(code.code.clone()),
        )
        .child(
            div()
                .whitespace_normal()
                .child(format!("Open {} on any device.", code.url)),
        )
        .children(code.full_url.clone().map(|url| {
            button("open-code", "Open it on this computer", ButtonKind::Plain)
                .w_full()
                .on_click(move |_, _, cx| cx.open_url(&url))
        }))
}

fn render_rules() -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(LABEL_GAP))
        .child(
            div()
                .whitespace_normal()
                .text_color(rgb(theme::MUTED))
                .child(format!(
                    "{SUGGESTED_HOMESERVER} has its own rules. Read them before you create an account."
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(GAP))
                .children(SUGGESTED_HOMESERVER_RULES.map(|(label, url)| {
                    link(label, label).on_click(move |_, _, cx| cx.open_url(url))
                })),
        )
}

fn on_suggested() -> SharedString {
    format!(
        "Your account lives on {SUGGESTED_HOMESERVER}, a free homeserver. You can talk to everyone on Matrix with it."
    )
    .into()
}

fn start(id: &'static str, title: &'static str, hint: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .flex()
        .flex_col()
        .gap(px(TITLE_GAP))
        .p(px(GAP))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::FIELD))
        .border_1()
        .border_color(rgb(theme::FIELD))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .focus_visible(|style| style.border_color(rgb(theme::TEXT_BRIGHT)))
        .child(
            div()
                .text_size(px(theme::TITLE_TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .child(title),
        )
        .child(
            div()
                .whitespace_normal()
                .text_color(rgb(theme::MUTED))
                .child(hint),
        )
}

fn on_server(methods: &LoginMethods) -> SharedString {
    format!("On {}", methods.homeserver).into()
}

fn field(title: &'static str, input: &Entity<TextInput>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(LABEL_GAP))
        .child(
            div()
                .text_size(px(theme::LABEL_TEXT_SIZE))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(title),
        )
        .child(input.clone())
}

fn link(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .underline()
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
        .child(label)
}

impl Render for LoginView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, hint) = self.title();
        div()
            .id("login")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &FocusNext, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrevious, window, cx| window.focus_prev(cx)))
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .w(px(WIDTH))
                    .max_w_full()
                    .child(
                        div()
                            .pb(px(SECTION_GAP - GAP))
                            .ml(px(-WORDMARK_INSET))
                            .child(logo::wordmark(WORDMARK_HEIGHT)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(TITLE_GAP))
                            .child(
                                div()
                                    .text_size(px(theme::PAGE_TITLE_TEXT_SIZE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT_BRIGHT))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .whitespace_normal()
                                    .text_color(rgb(theme::MUTED))
                                    .child(hint),
                            ),
                    )
                    .children(self.notice.clone().map(|notice| {
                        div()
                            .whitespace_normal()
                            .p(px(GAP * 0.75))
                            .rounded(px(theme::RADIUS))
                            .bg(rgb(theme::FIELD))
                            .child(notice)
                    }))
                    .child(self.render_form(cx))
                    .children(self.error.clone().map(|error| {
                        div()
                            .flex()
                            .gap(px(LABEL_GAP))
                            .text_color(rgb(theme::ERROR))
                            .child(icons::ALERT_CIRCLE)
                            .child(div().flex_1().min_w_0().whitespace_normal().child(error))
                    }))
                    .child(self.render_links(cx)),
            )
    }
}
