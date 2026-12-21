mod auth;
mod locked;
mod qr;
mod unlock;
mod view;

use std::{rc::Rc, sync::Arc};

use gpui::{
    Context, Entity, FocusHandle, Focusable, Image, KeyBinding, SharedString, Subscription, Window,
    actions, prelude::*,
};
use kova_core::{Client, LoginMethods};
use rustc_hash::FxHashMap;

use crate::{
    chat::image_format,
    input::{Submitted, TextInput},
};

pub use auth::{Answered, AuthDialog};
pub use locked::{LockedView, support_lines};
pub use qr::{QrClosed, QrDialog};
pub use unlock::UnlockView;

const CONTEXT: &str = "Login";
const SUGGESTED_HOMESERVER: &str = "unredacted.org";
const SUGGESTED_HOMESERVER_RULES: [(&str, &str); 3] = [
    (
        "Rules",
        "https://unredacted.org/services/si/matrix/#:~:text=Chat%20service%20rules",
    ),
    (
        "Terms of service",
        "https://unredacted.org/terms-of-service/",
    ),
    ("Privacy policy", "https://unredacted.org/privacy-policy/"),
];
const PASSWORDS_DIFFER: &str = "The two passwords are not the same.";
const RESET_DONE: &str = "Your password is changed. Log in with the new one.";

actions!(login, [FocusNext, FocusPrevious, CancelAuth]);

pub fn bind_keys(cx: &mut gpui::App) {
    cx.bind_keys([
        KeyBinding::new("escape", CancelAuth, Some(auth::AUTH_CONTEXT)),
        KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(CONTEXT)),
    ]);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Welcome,
    LogIn,
    Register,
    Reset,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    No,
    Waiting,
    Browser,
}

struct DeviceCode {
    code: SharedString,
    url: SharedString,
    full_url: Option<Arc<str>>,
}

struct Ended {
    user_id: Arc<str>,
    again: bool,
}

pub struct LoginView {
    client: Rc<Client>,
    page: Page,
    focus: FocusHandle,
    homeserver: Entity<TextInput>,
    user: Entity<TextInput>,
    password: Entity<TextInput>,
    repeat: Entity<TextInput>,
    email: Entity<TextInput>,
    log_out_devices: bool,
    methods: Option<LoginMethods>,
    ended: Option<Ended>,
    notice: Option<SharedString>,
    error: Option<SharedString>,
    busy: Busy,
    code: Option<DeviceCode>,
    with_password: bool,
    icons: FxHashMap<Arc<str>, Arc<Image>>,
    _subscriptions: [Subscription; 5],
}

impl LoginView {
    pub fn new(client: Rc<Client>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut input = |placeholder: &'static str, masked: bool| {
            let input = cx.new(|cx| TextInput::new(placeholder, masked, cx));
            let subscription = cx.subscribe_in(
                &input,
                window,
                |this: &mut Self, _, _: &Submitted, window, cx| this.submit(window, cx),
            );
            (input, subscription)
        };
        let (homeserver, on_homeserver) = input("matrix.org", false);
        let (user, on_user) = input("Like alice", false);
        let (password, on_password) = input("Your password", true);
        let (repeat, on_repeat) = input("The same password again", true);
        let (email, on_email) = input("The email address of your account", false);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            client,
            page: Page::Welcome,
            focus,
            homeserver,
            user,
            password,
            repeat,
            email,
            log_out_devices: true,
            methods: None,
            ended: None,
            notice: None,
            error: None,
            busy: Busy::No,
            code: None,
            with_password: false,
            icons: FxHashMap::default(),
            _subscriptions: [on_homeserver, on_user, on_password, on_repeat, on_email],
        }
    }

    pub fn session_ended(
        client: Rc<Client>,
        user_id: Arc<str>,
        again: bool,
        homeserver: Option<Arc<str>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::new(client, window, cx);
        view.page = Page::LogIn;
        view.focus_first(window, cx);
        if again && let Some(homeserver) = homeserver {
            view.busy = Busy::Waiting;
            view.client.discover_login(homeserver.to_string());
        } else if !again {
            view.notice = Some(
                format!("You are logged out of {user_id}. The homeserver ended this session.")
                    .into(),
            );
        }
        view.ended = Some(Ended { user_id, again });
        view
    }

    pub fn failed(&mut self, error: SharedString, cx: &mut Context<Self>) {
        self.error = Some(error);
        self.busy = Busy::No;
        self.code = None;
        cx.notify();
    }

    pub fn password_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = Some(RESET_DONE.into());
        self.show(Page::LogIn, window, cx);
    }

    pub fn discovered(
        &mut self,
        methods: LoginMethods,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.page == Page::Welcome {
            return;
        }
        for provider in &methods.providers {
            if let Some(icon) = &provider.icon
                && !self.icons.contains_key(&icon.key)
            {
                self.client
                    .load_login_icon(methods.homeserver.to_string(), icon.clone());
            }
        }
        self.with_password = !methods.sso_preferred;
        self.busy = Busy::No;
        if self.page == Page::Register && !takes_new_accounts(&methods) {
            self.page = Page::LogIn;
            self.error = Some(
                format!(
                    "{} takes no new accounts right now. Try another homeserver.",
                    methods.homeserver
                )
                .into(),
            );
        }
        self.methods = Some(methods);
        self.focus_first(window, cx);
        cx.notify();
    }

    pub fn icon_loaded(&mut self, key: Arc<str>, bytes: &[u8], cx: &mut Context<Self>) {
        if let Some(format) = image_format(bytes) {
            self.icons
                .insert(key, Arc::new(Image::from_bytes(format, bytes.to_vec())));
            cx.notify();
        }
    }

    pub fn device_code(
        &mut self,
        code: Arc<str>,
        url: Arc<str>,
        full_url: Option<Arc<str>>,
        cx: &mut Context<Self>,
    ) {
        self.code = Some(DeviceCode {
            code: code.into(),
            url: url.into(),
            full_url,
        });
        cx.notify();
    }

    pub fn cancelled(&mut self, cx: &mut Context<Self>) {
        self.busy = Busy::No;
        cx.notify();
    }

    fn submit_qr_code(&mut self, cx: &mut Context<Self>) {
        let Some(methods) = self.methods.as_ref().filter(|_| self.busy == Busy::No) else {
            return;
        };
        self.client
            .login_with_qr_code(methods.homeserver.to_string());
        self.error = None;
        self.busy = Busy::Waiting;
        cx.notify();
    }

    fn submit_code(&mut self, cx: &mut Context<Self>) {
        let Some(methods) = self.methods.as_ref().filter(|_| self.busy == Busy::No) else {
            return;
        };
        self.client.login_with_code(methods.homeserver.to_string());
        self.error = None;
        self.busy = Busy::Waiting;
        cx.notify();
    }

    pub fn ended_notice(&self) -> Option<SharedString> {
        self.ended
            .as_ref()
            .filter(|ended| !ended.again && self.methods.is_none())
            .and_then(|_| self.notice.clone())
    }

    fn logs_in_again(&self) -> bool {
        self.ended.as_ref().is_some_and(|ended| ended.again)
    }

    pub fn creates_account(&self) -> bool {
        self.page == Page::Register
    }

    fn know_matrix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy == Busy::No {
            self.show(Page::LogIn, window, cx);
        }
    }

    fn welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.change_homeserver(window, cx);
        self.show(Page::Welcome, window, cx);
    }

    fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == Page::Welcome {
            return window.focus(&self.focus, cx);
        }
        let input = match (self.page, &self.methods) {
            (_, None) => &self.homeserver,
            (Page::Reset, _) => &self.email,
            _ if self.logs_in_again() => &self.password,
            _ => &self.user,
        };
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
    }

    fn show(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.error = None;
        self.busy = Busy::No;
        for input in [&self.password, &self.repeat] {
            input.update(cx, |input, cx| input.clear(window, cx));
        }
        self.focus_first(window, cx);
        cx.notify();
    }

    fn change_homeserver(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel();
        self.methods = None;
        self.ended = None;
        self.notice = None;
        self.show(Page::LogIn, window, cx);
    }

    fn cancel(&mut self) {
        self.code = None;
        if self.busy != Busy::No {
            self.client.cancel_login();
            self.busy = Busy::No;
        }
    }

    fn submit_browser(&mut self, provider: Option<String>, cx: &mut Context<Self>) {
        let Some(methods) = self.methods.as_ref().filter(|_| self.busy == Busy::No) else {
            return;
        };
        let homeserver = methods.homeserver.to_string();
        match (self.logs_in_again(), self.page, provider) {
            (true, _, Some(provider)) => self.client.login_again_sso(provider),
            (true, _, None) => self.client.login_again_oauth(),
            (false, Page::Register, Some(provider)) => {
                self.client.register_sso(homeserver, provider)
            }
            (false, _, Some(provider)) => self.client.login_sso(homeserver, provider),
            (false, Page::Register, None) => self.client.register_oauth(homeserver),
            (false, _, None) => self.client.login_oauth(homeserver),
        }
        self.error = None;
        self.busy = Busy::Browser;
        cx.notify();
    }

    fn submit(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy != Busy::No {
            return;
        }
        self.notice = None;
        self.error = match &self.methods {
            None => self.discover(cx),
            Some(methods) => {
                let homeserver = methods.homeserver.to_string();
                match self.page {
                    Page::Welcome => Ok(()),
                    Page::LogIn => self.log_in(homeserver, cx),
                    Page::Register => self.register(homeserver, cx),
                    Page::Reset => self.reset(homeserver, cx),
                }
            }
        }
        .err()
        .map(SharedString::from);
        if self.error.is_none() {
            self.busy = Busy::Waiting;
        }
        cx.notify();
    }

    fn register_at_suggested(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy != Busy::No {
            return;
        }
        self.homeserver.update(cx, |input, cx| {
            input.set_text(SUGGESTED_HOMESERVER, window, cx);
        });
        self.page = Page::Register;
        self.submit(window, cx);
    }

    fn discover(&self, cx: &Context<Self>) -> Result<(), &'static str> {
        let homeserver = self.homeserver.read(cx).text().trim().to_owned();
        if homeserver.is_empty() {
            return Err("Fill in the homeserver.");
        }
        self.client.discover_login(homeserver);
        Ok(())
    }

    fn log_in(&self, homeserver: String, cx: &Context<Self>) -> Result<(), &'static str> {
        let password = self.password.read(cx).text().to_owned();
        if self.logs_in_again() {
            if password.is_empty() {
                return Err("Fill in the password.");
            }
            self.client.login_again(password);
            return Ok(());
        }
        let user = self.user.read(cx).text().trim().to_owned();
        if user.is_empty() || password.is_empty() {
            return Err("Fill in the username or email address, and the password.");
        }
        self.client.login(homeserver, user, password);
        Ok(())
    }

    fn new_password(&self, cx: &Context<Self>) -> Result<String, &'static str> {
        let password = self.password.read(cx).text().to_owned();
        if password.is_empty() {
            return Err("Fill in a password.");
        }
        if password != self.repeat.read(cx).text() {
            return Err(PASSWORDS_DIFFER);
        }
        Ok(password)
    }

    fn register(&self, homeserver: String, cx: &Context<Self>) -> Result<(), &'static str> {
        let user = self.user.read(cx).text().trim().to_owned();
        if user.is_empty() {
            return Err("Pick a username.");
        }
        let password = self.new_password(cx)?;
        self.client.register(homeserver, user, password);
        Ok(())
    }

    fn reset(&self, homeserver: String, cx: &Context<Self>) -> Result<(), &'static str> {
        let email = self.email.read(cx).text().trim().to_owned();
        if email.is_empty() {
            return Err("Fill in the email address.");
        }
        let password = self.new_password(cx)?;
        self.client
            .reset_password(homeserver, email, password, self.log_out_devices);
        Ok(())
    }
}

fn takes_new_accounts(methods: &LoginMethods) -> bool {
    methods.registration || methods.oauth
}
