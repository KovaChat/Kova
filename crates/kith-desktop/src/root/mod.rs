mod chat;
mod consent;
mod events;
mod look;
pub mod title_bar;

use std::{rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Font, FontFallbacks, SharedString, Subscription,
    Window, div, font, prelude::*, relative, rgb,
};
use kith_core::{AuthPrompt, Client, Connection, IncomingCall, QrLoginEvent};

use crate::{
    call::{
        self, CallView, CloseShareDialog, LeaveCall, ToggleCamera, ToggleDeafen, ToggleMute,
        ToggleScreenShare,
    },
    chat::ChatView,
    icons,
    login::{Answered, AuthDialog, LockedView, LoginView, QrClosed, QrDialog, UnlockView},
    logo,
    motion::{self, Wheel},
    settings::{
        AddAccount, EditProfile, GifSettings, OpenSettings, ResetZoom, Section, Settings,
        SettingsEvent, SettingsView, VoiceSettings, ZoomIn, ZoomOut,
    },
    skeleton, theme,
    toast::{HasToasts, Toasts},
};
use title_bar::{CancelWork, TitleBar};

const BANNER_PADDING: f32 = 8.0;
const LOADING_GAP: f32 = 16.0;
const LOADING_MARK_SIZE: f32 = 64.0;
pub const CONTEXT: &str = "Root";

impl Root {
    fn with_call(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut CallView, &mut Context<CallView>),
    ) {
        if let Screen::Chat(chat) = &self.screen {
            let call = chat.read(cx).call.clone();
            call.update(cx, change);
        }
    }
}

enum Screen {
    Loading,
    Unlock(Entity<UnlockView>),
    Login(Entity<LoginView>),
    Chat(Entity<ChatView>),
}

pub struct Root {
    client: Rc<Client>,
    pub title_bar: Entity<TitleBar>,
    screen: Screen,
    toasts: Toasts,
    incoming: Option<IncomingCall>,
    settings: Option<Entity<SettingsView>>,
    previous_chat: Option<Entity<ChatView>>,
    auth: Option<(Entity<AuthDialog>, Subscription)>,
    qr: Option<(Entity<QrDialog>, Subscription)>,
    choosing_look: bool,
    profile_editor: Option<(
        Entity<crate::profile::ProfileEditor>,
        Subscription,
        Option<FocusHandle>,
    )>,
    locked: Option<Entity<LockedView>>,
    emoji_dialog: bool,
    focus_handle: FocusHandle,
    wheel: Wheel,
    _focus_lost: Subscription,
    font_fallbacks: Option<FontFallbacks>,
    _settings_subscription: Option<Subscription>,
}

impl Root {
    pub fn new(client: Rc<Client>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Toasts::show_reports(cx);
        cx.observe_global::<crate::emoji::EmojiStore>(|this, cx| {
            let open = crate::emoji::dialog(cx).is_some();
            if this.emoji_dialog != open
                && this.settings.is_none()
                && let Screen::Chat(chat) = &this.screen
            {
                chat.update(cx, |chat, cx| chat.emoji_dialog_changed(open, cx));
            }
            this.emoji_dialog = open;
        })
        .detach();
        let title_bar = cx.new(|_| TitleBar::default());
        cx.subscribe(&title_bar, |this, _, _: &CancelWork, _| {
            this.client.cancel_work()
        })
        .detach();
        let focus_handle = cx.focus_handle();
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            let focus = match (&this.settings, &this.screen) {
                (Some(settings), _) => settings.focus_handle(cx),
                (None, Screen::Chat(chat)) => {
                    chat.update(cx, |chat, cx| chat.return_to_composer(cx));
                    chat.focus_handle(cx)
                }
                _ => this.focus_handle.clone(),
            };
            window.focus(&focus, cx);
        });
        Self {
            emoji_dialog: false,
            focus_handle,
            wheel: Wheel::new(),
            _focus_lost: focus_lost,
            client,
            title_bar,
            screen: Screen::Loading,
            toasts: Toasts::default(),
            incoming: None,
            settings: None,
            previous_chat: None,
            auth: None,
            qr: None,
            profile_editor: None,
            choosing_look: false,
            locked: None,
            font_fallbacks: theme::font_fallbacks(),
            _settings_subscription: None,
        }
    }

    pub fn open_room(
        &mut self,
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Screen::Chat(chat) = &self.screen {
            chat.update(cx, |chat, cx| {
                if &*room_id == crate::notifications::DEVICES {
                    chat.show_devices(window, cx);
                    return;
                }
                if &*room_id == crate::notifications::INBOX {
                    chat.show_missed(window, cx);
                    return;
                }
                if &*room_id == crate::notifications::INVITES {
                    chat.show_invite_page(window, cx);
                    return;
                }
                chat.open_anywhere(room_id, window, cx);
                if let Some(thread_id) = thread_id {
                    chat.open_thread(thread_id, window, cx);
                }
            });
        }
    }

    pub fn answer_call(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.client.answer_call();
        if let Some(call) = &self.incoming {
            self.open_room(call.room_id.clone(), None, window, cx);
        }
    }

    fn shows_rooms(&self, cx: &App) -> bool {
        match &self.screen {
            Screen::Chat(chat) => {
                self.settings.is_none() && self.locked.is_none() && chat.read(cx).shows_rooms()
            }
            _ => false,
        }
    }

    pub fn decline_call(&self) {
        self.client.decline_call();
    }

    pub fn open_room_id(&self, cx: &App) -> Option<Arc<str>> {
        match &self.screen {
            Screen::Chat(chat) => chat.read(cx).open_room_id(),
            _ => None,
        }
    }

    pub fn leave(&self, cx: &mut Context<Self>) {
        if let Screen::Chat(chat) = &self.screen {
            chat.update(cx, |chat, cx| {
                chat.store_draft(cx);
                chat.stop_player();
            });
        }
    }

    fn open_settings(
        &mut self,
        section: Option<Section>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.is_some() {
            return;
        }
        let client = self.client.clone();
        let view = cx.new(|cx| SettingsView::new(client, window, cx));
        if let Some(section) = section {
            view.update(cx, |settings, cx| settings.select(section, cx));
        }
        self._settings_subscription =
            Some(
                cx.subscribe_in(&view, window, |this, _, event, window, cx| match event {
                    SettingsEvent::Close => this.close_settings(cx),
                    SettingsEvent::AddAccount => {
                        this.close_settings(cx);
                        this.add_account(window, cx);
                    }
                }),
            );
        if let Screen::Chat(chat) = &self.screen {
            let status = chat.read(cx).recovery();
            view.update(cx, |settings, cx| settings.set_recovery(status, cx));
        }
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        self.settings = Some(view);
        cx.notify();
    }

    fn edit_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.profile_editor.is_some() {
            return;
        }
        let previous = window.focused(cx);
        let editor = crate::profile::open_editor(window, cx);
        let subscription = cx.subscribe_in(
            &editor,
            window,
            |this, _, _: &crate::profile::EditorClosed, window, cx| {
                this.close_profile_editor(window, cx)
            },
        );
        self.profile_editor = Some((editor, subscription, previous));
        cx.notify();
    }

    fn close_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, previous)) = self.profile_editor.take() {
            crate::profile::close_editor(cx);
            match previous {
                Some(previous) => window.focus(&previous, cx),
                None => window.focus(&self.focus_handle, cx),
            }
            cx.notify();
        }
    }

    fn zoom(&mut self, change: fn(u16) -> u16, cx: &mut Context<Self>) {
        if let Err(error) = crate::settings::zoom(change, cx) {
            self.toasts
                .error(format!("Couldn't save settings: {error}"), cx);
        }
        cx.notify();
    }

    fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings = None;
        self._settings_subscription = None;
        cx.notify();
    }

    fn release_chats(&mut self, cx: &mut Context<Self>) {
        let current = match &self.screen {
            Screen::Chat(chat) => Some(chat.clone()),
            _ => None,
        };
        for chat in current.into_iter().chain(self.previous_chat.take()) {
            chat.update(cx, |chat, cx| chat.release_pictures(cx));
        }
    }

    fn leave_account(&mut self, cx: &mut Context<Self>) {
        self.release_chats(cx);
        crate::people::set_homeserver_admin(false, cx);
        self.locked = None;
        self.auth = None;
        self.incoming = None;
        self.profile_editor = None;
        self.close_settings(cx);
    }

    fn ended_notice(&self, cx: &Context<Self>) -> Option<SharedString> {
        match &self.screen {
            Screen::Login(login) => login.read(cx).ended_notice(),
            _ => None,
        }
    }

    fn add_account(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::Chat(chat) = &self.screen {
            self.previous_chat = Some(chat.clone());
        }
        let client = self.client.clone();
        self.screen = Screen::Login(cx.new(|cx| LoginView::new(client, window, cx)));
        cx.notify();
    }

    fn ask_auth(&mut self, prompt: AuthPrompt, window: &mut Window, cx: &mut Context<Self>) {
        let client = self.client.clone();
        let dialog = cx.new(|cx| AuthDialog::new(client, prompt, window, cx));
        let subscription = cx.subscribe(&dialog, |this, _, _: &Answered, cx| {
            this.auth = None;
            cx.notify();
        });
        self.auth = Some((dialog, subscription));
    }

    fn qr_login_event(&mut self, event: QrLoginEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((dialog, _)) = &self.qr {
            return dialog.update(cx, |dialog, cx| dialog.handle(event, window, cx));
        }
        let client = self.client.clone();
        let joins = matches!(self.screen, Screen::Login(_));
        let dialog = cx.new(|cx| QrDialog::new(client, joins, event, window, cx));
        let subscription = cx.subscribe(&dialog, |this, _, _: &QrClosed, cx| {
            this.qr = None;
            this.with_login(cx, |login, cx| login.cancelled(cx));
            cx.notify();
        });
        self.qr = Some((dialog, subscription));
    }

    fn connection_changed(&mut self, connection: Connection, cx: &mut Context<Self>) {
        self.locked = match (connection, self.locked.take()) {
            (Connection::Locked, Some(view)) => Some(view),
            (Connection::Locked, None) => {
                let client = self.client.clone();
                Some(cx.new(|_| LockedView::new(client)))
            }
            _ => None,
        };
        if let Screen::Chat(chat) = &self.screen {
            chat.update(cx, |chat, cx| chat.connection_changed(connection, cx));
        }
    }

    fn cancel_add_account(&mut self, cx: &mut Context<Self>) {
        self.client.cancel_login();
        if let Some(chat) = self.previous_chat.take() {
            self.screen = Screen::Chat(chat);
            cx.notify();
        }
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = cx.global::<Settings>();
        let (font_family, text_size) = (settings.font_family.clone(), settings.text_size);
        let screen = match &self.screen {
            Screen::Chat(_) if let Some(locked) = &self.locked => locked.clone().into_any_element(),
            Screen::Loading => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(LOADING_GAP))
                .text_color(rgb(theme::MUTED))
                .child(logo::mark(LOADING_MARK_SIZE))
                .child(skeleton::spinner(cx))
                .child("Opening your account")
                .into_any_element(),
            Screen::Unlock(unlock) => unlock.clone().into_any_element(),
            Screen::Login(login) => login.clone().into_any_element(),
            Screen::Chat(chat) => chat.clone().into_any_element(),
        };
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(div().size_full().child(screen))
            .when(self.previous_chat.is_some(), |this| {
                this.child(
                    div()
                        .id("cancel-add-account")
                        .absolute()
                        .top(px(BANNER_PADDING * 2.0))
                        .left(px(BANNER_PADDING * 2.0))
                        .flex()
                        .items_center()
                        .gap(px(BANNER_PADDING))
                        .px(px(BANNER_PADDING))
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .cursor_pointer()
                        .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_add_account(cx)))
                        .child(icons::CHEVRON_LEFT)
                        .child("Back to your account"),
                )
            })
            .children(self.settings.clone().map(|settings| {
                motion::appear(
                    div().absolute().inset_0().child(settings),
                    "settings-appear",
                    cx,
                )
            }))
            .children(crate::emoji::menu(cx))
            .children(crate::emoji::dialog(cx))
            .children(self.auth.as_ref().map(|(dialog, _)| dialog.clone()))
            .children(self.qr.as_ref().map(|(dialog, _)| dialog.clone()))
            .children(
                self.profile_editor
                    .as_ref()
                    .map(|(editor, _, _)| editor.clone()),
            )
            .children(
                self.incoming
                    .as_ref()
                    .filter(|_| !self.shows_rooms(cx))
                    .map(|call| call::incoming::render(call, cx)),
            )
            .children(self.render_consent(cx))
            .children(self.render_look(cx))
            .children(self.toasts.render(cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .child(crate::ui::track_presses())
            .child(self.wheel.listen())
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.open_settings(None, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &EditProfile, window, cx| this.edit_profile(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
                this.zoom(|zoom| zoom.saturating_add(crate::zoom::STEP), cx)
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
                this.zoom(|zoom| zoom.saturating_sub(crate::zoom::STEP), cx)
            }))
            .on_action(
                cx.listener(|this, _: &ResetZoom, _, cx| this.zoom(|_| crate::zoom::DEFAULT, cx)),
            )
            .on_action(cx.listener(|this, _: &VoiceSettings, window, cx| {
                this.open_settings(Some(Section::Voice), window, cx)
            }))
            .on_action(cx.listener(|this, _: &GifSettings, window, cx| {
                this.open_settings(Some(Section::Gifs), window, cx)
            }))
            .on_action(cx.listener(|this, _: &AddAccount, window, cx| this.add_account(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleMute, _, cx| {
                this.with_call(cx, |call, cx| call.toggle_mute(cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleDeafen, _, cx| {
                this.with_call(cx, |call, cx| call.toggle_deafen(cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleCamera, _, cx| {
                this.with_call(cx, |call, _| call.toggle_camera())
            }))
            .on_action(cx.listener(|this, _: &ToggleScreenShare, _, cx| {
                this.with_call(cx, CallView::toggle_screen_share)
            }))
            .on_action(
                cx.listener(|this, _: &LeaveCall, _, cx| {
                    this.with_call(cx, |call, _| call.leave())
                }),
            )
            .on_action(cx.listener(|this, _: &CloseShareDialog, _, cx| {
                this.with_call(cx, |call, cx| {
                    call.close_dialog(cx);
                })
            }))
            .bg(rgb(theme::BACKGROUND))
            .text_color(rgb(theme::TEXT))
            .font(Font {
                fallbacks: self.font_fallbacks.clone(),
                ..font(font_family)
            })
            .text_size(px(text_size))
            .line_height(relative(theme::LINE_HEIGHT))
            .child(self.title_bar.clone())
            .child(body)
            .children(title_bar::resize_edges(window))
    }
}

impl HasToasts for Root {
    fn toasts(&mut self) -> &mut Toasts {
        &mut self.toasts
    }
}
