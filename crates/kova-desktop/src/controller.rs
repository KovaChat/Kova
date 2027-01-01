use std::{rc::Rc, sync::Arc};

use crate::zoom::px;
use gpui::{
    App, AsyncApp, Context, Entity, Subscription, Task, TitlebarOptions, WeakEntity, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowOptions,
    prelude::*, size,
};
use kova_core::{Chime, Client, Event, Handled, ListKind, ProfileCommand, TransferStage};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::{
    APP_ID, TITLE, block_lists,
    call::incoming,
    emoji, files, media_previews,
    notifications::{self, Announced, Notifier, Post},
    people, placement, profile, reports,
    root::{Root, title_bar::CloseWindow},
    settings::Settings,
    snapshot::Snapshot,
    transfers::{self, Transfers},
    tray::Tray,
    updates,
};

const MIN_WIDTH: f32 = 480.0;
const MIN_HEIGHT: f32 = 320.0;
#[cfg(target_os = "linux")]
const SWAY_SOCKET: &str = "SWAYSOCK";
#[cfg(target_os = "linux")]
const SWAYMSG: &str = "swaymsg";

struct Target {
    room_id: Arc<str>,
    thread_id: Option<Arc<str>>,
}

pub struct Controller {
    client: Rc<Client>,
    window: Option<WindowHandle<Root>>,
    opening: bool,
    bounds: Option<WindowBounds>,
    target: Option<Target>,
    snapshot: Snapshot,
    notifier: Notifier,
    announced: Announced,
    tray: Tray,
    launches: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl Controller {
    pub fn start(
        client: Rc<Client>,
        events: UnboundedReceiver<Event>,
        launches: UnboundedReceiver<()>,
        cx: &mut App,
    ) -> Entity<Self> {
        let events = client.watch_for_freezes(events);
        let controller = cx.new(|cx| Self::new(client, cx));
        cx.spawn({
            let controller = controller.clone();
            async move |cx| forward_events(controller, events, cx).await
        })
        .detach();
        let showing = cx.spawn({
            let controller = controller.downgrade();
            async move |cx| show_on_launch(controller, launches, cx).await
        });
        controller.update(cx, |this, _| this.launches = Some(showing));
        controller
    }

    fn new(client: Rc<Client>, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let closed = cx.on_window_closed(move |cx, _| {
            let _ = this.update(cx, Self::window_closed);
        });
        let quit = cx.on_app_quit(|this, cx| {
            this.launches = None;
            this.leave_window(cx);
            this.client.shutdown();
            async {}
        });
        Self {
            notifier: Notifier::new(cx),
            announced: Announced::default(),
            tray: Tray::new(cx),
            client,
            window: None,
            opening: false,
            bounds: None,
            target: None,
            snapshot: Snapshot::default(),
            launches: None,
            _subscriptions: [closed, quit],
        }
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        let shown = self.window.is_some_and(|window| {
            window
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        });
        if !shown {
            self.open_window(cx);
            return;
        }
        cx.activate(true);
        #[cfg(target_os = "linux")]
        focus_with_sway();
    }

    pub fn open_room(
        &mut self,
        room_id: Arc<str>,
        thread_id: Option<Arc<str>>,
        cx: &mut Context<Self>,
    ) {
        if let Some(window) = self.window {
            let _ = window.update(cx, |root, window, cx| {
                root.open_room(room_id, thread_id, window, cx)
            });
        } else {
            self.target = Some(Target { room_id, thread_id });
        }
        self.show(cx);
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn notification_clicked(&mut self, room_id: Arc<str>, cx: &mut Context<Self>) {
        let thread_id = self.notifier.take_thread(&room_id);
        self.open_room(room_id, thread_id, cx);
    }

    fn open_window(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.opening, true) {
            return;
        }
        let bounds = placement::bounds(self.bounds, cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            titlebar: Some(TitlebarOptions {
                title: Some(TITLE.into()),
                appears_transparent: true,
                ..Default::default()
            }),
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            window_background: WindowBackgroundAppearance::Opaque,
            app_id: Some(APP_ID.into()),
            ..Default::default()
        };
        let controller = cx.entity();
        let opened = cx.open_window(options, move |window, cx| {
            reports::set_gpu(window);
            #[cfg(target_family = "wasm")]
            crate::web::watch_drags(window, cx);
            let closing = controller.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                before_closing(&closing, window, cx);
                true
            });
            let handle = window.window_handle().downcast::<Root>();
            let (client, events, target) = controller.update(cx, |this, _| {
                this.window = handle;
                if this.snapshot.in_call() {
                    this.client.show_video(true);
                }
                (
                    this.client.clone(),
                    this.snapshot.replay(),
                    this.target.take().filter(|target| {
                        notifications::PAGES.contains(&&*target.room_id)
                            || this.snapshot.has_room(&target.room_id)
                    }),
                )
            });
            let root = cx.new(|cx| {
                let mut root = Root::new(client, window, cx);
                for event in events {
                    root.handle(event, window, cx);
                }
                if let Some(target) = target {
                    root.open_room(target.room_id, target.thread_id, window, cx);
                }
                root
            });
            let closing = controller.downgrade();
            let title_bar = root.read(cx).title_bar.clone();
            window
                .subscribe(&title_bar, cx, move |_, _: &CloseWindow, window, cx| {
                    before_closing(&closing, window, cx);
                    window.remove_window();
                })
                .detach();
            root
        });
        cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                this.opening = false;
                #[cfg(target_os = "windows")]
                darken_title_bar();
                if let Err(error) = opened {
                    eprintln!("failed to open the window: {error:#}");
                    this.window = None;
                    cx.quit();
                }
            });
        })
        .detach();
        cx.activate(true);
    }

    fn remember(&mut self, root: &Entity<Root>, cx: &mut App) {
        self.target = root.update(cx, |root, cx| {
            root.leave(cx);
            let room_id = root.open_room_id(cx)?;
            Some(Target {
                room_id,
                thread_id: None,
            })
        });
    }

    fn leave_window(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.window
            && let Ok(root) = window.entity(cx)
        {
            self.remember(&root, cx);
        }
    }

    fn window_closed(&mut self, cx: &mut Context<Self>) {
        self.window = None;
        self.client.close_room();
        if self.snapshot.in_call() {
            self.client.show_video(false);
        }
        emoji::release(cx);
        profile::release(cx);
    }

    fn handle(&mut self, event: Event, cx: &mut Context<Self>) {
        if self.snapshot.apply(&event) {
            self.client.list_broken(ListKind::Rooms);
        }
        updates::set_in_call(self.snapshot.in_call(), cx);
        match event {
            Event::BrowserLogin(url) | Event::OpenLink(url) => cx.open_url(&url),
            Event::Notification {
                direct,
                room_id,
                sender_id,
                sender_name,
                room_name,
                body,
                avatar,
                thread_id,
                quiet: _,
                invite,
            } => {
                if !self.is_silent(&room_id, cx) && block_lists::person(&sender_id, cx).is_none() {
                    let title = people::notification_title(
                        &sender_id,
                        &sender_name,
                        &room_name,
                        direct,
                        cx,
                    );
                    let settings = cx.global::<Settings>();
                    let (sound, wanted) = if invite {
                        (Chime::Invite, settings.invite_sounds)
                    } else {
                        (Chime::Message, settings.message_sounds)
                    };
                    if wanted && settings.plays_notification_sounds() {
                        sound.play();
                    }
                    let room_id = if invite {
                        notifications::INVITES.into()
                    } else {
                        self.announced.add(room_id.clone());
                        room_id
                    };
                    self.notifier.post(
                        Post {
                            room_id,
                            thread_id,
                            title,
                            body,
                            avatar,
                        },
                        cx,
                    );
                    self.withdraw_read(cx);
                }
            }
            Event::IncomingCall(Some(call)) if !call.silent && !self.is_active(cx) => {
                self.notifier.post(
                    Post {
                        room_id: call.room_id.clone(),
                        thread_id: None,
                        title: incoming::caller(&call, cx),
                        body: incoming::label(&call).into(),
                        avatar: None,
                    },
                    cx,
                );
                self.forward(Event::IncomingCall(Some(call)), cx);
            }
            Event::Missed(rooms) => {
                if cx.global::<Settings>().notifications && !self.is_active(cx) {
                    self.notifier.post(notifications::missed(&rooms), cx);
                }
            }
            Event::ServerFeatures(features) => crate::server_features::set(features, cx),
            Event::MediaPreviews(settings) => media_previews::set(settings, cx),
            Event::NotificationRules(rules) => {
                notifications::set(rules, cx);
                self.update_attention(cx);
            }
            Event::Transfer(transfer) => {
                if let Some(title) = transfers::offer(&transfer, cx)
                    && cx.global::<Settings>().notifications
                    && !self.is_active(cx)
                {
                    let room_id = self.snapshot.direct_room(&transfer.user_id);
                    self.notifier
                        .post(notifications::offered(title, room_id), cx);
                }
                if let TransferStage::Finished { path } = &transfer.stage {
                    files::saved(path, cx);
                }
                cx.default_global::<Transfers>().apply(transfer);
            }
            Event::Transfers(history) => cx.set_global(Transfers::new(history)),
            Event::Nicknames(nicknames) => {
                people::set(nicknames, cx);
                cx.refresh_windows();
            }
            Event::Policies(policies) => {
                block_lists::set(policies, cx);
                cx.refresh_windows();
            }
            Event::IgnoredUsers(users) => {
                people::set_ignored(users, cx);
                cx.refresh_windows();
            }
            Event::Emoji(event) if self.window.is_none() => emoji::handle(event, None, cx),
            Event::Profiles(event) if self.window.is_none() => profile::handle(event, None, cx),
            event => {
                if let Event::LoggedIn { user_id } = &event {
                    #[cfg(target_family = "wasm")]
                    kova_platform::page::ask_to_notify();
                    cx.set_global(Transfers::default());
                    profile::reset(user_id.clone(), cx);
                }
                let rooms_changed = matches!(
                    event,
                    Event::Rooms(_)
                        | Event::ThreadMentions(_)
                        | Event::LoggedIn { .. }
                        | Event::LoggedOut
                );
                self.forward(event, cx);
                if rooms_changed {
                    self.withdraw_read(cx);
                    self.update_attention(cx);
                }
            }
        }
    }

    fn forward(&self, event: Event, cx: &mut App) {
        if let Some(window) = self.window {
            let _ = window.update(cx, |root, window, cx| root.handle(event, window, cx));
        }
    }

    fn is_active(&self, cx: &mut App) -> bool {
        self.window.is_some_and(|window| {
            window
                .update(cx, |_, window, _| window.is_window_active())
                .unwrap_or(false)
        })
    }

    fn withdraw_read(&mut self, cx: &App) {
        let snapshot = &self.snapshot;
        for room_id in self
            .announced
            .take_read(|room_id| snapshot.is_unread(room_id))
        {
            self.notifier.withdraw(room_id, cx);
        }
    }

    fn update_attention(&mut self, cx: &App) {
        let rules = notifications::rules(cx);
        self.tray
            .set_attention(self.snapshot.needs_attention(&rules));
    }

    fn is_silent(&self, room_id: &str, cx: &mut App) -> bool {
        !cx.global::<Settings>().notifications
            || self.window.is_some_and(|window| {
                window
                    .update(cx, |root, window, cx| {
                        window.is_window_active()
                            && root.open_room_id(cx).as_deref() == Some(room_id)
                    })
                    .unwrap_or(false)
            })
    }
}

async fn forward_events(
    controller: Entity<Controller>,
    (mut events, handled): (UnboundedReceiver<Event>, Handled),
    cx: &mut AsyncApp,
) {
    while let Some(event) = events.recv().await {
        controller.update(cx, |controller, cx| controller.handle(event, cx));
        handled.one_more();
    }
}

async fn show_on_launch(
    controller: WeakEntity<Controller>,
    mut launches: UnboundedReceiver<()>,
    cx: &mut AsyncApp,
) {
    while launches.recv().await.is_some() {
        if controller.update(cx, Controller::show).is_err() {
            return;
        }
    }
}

fn before_closing(controller: &WeakEntity<Controller>, window: &mut Window, cx: &mut App) {
    let root = window.root::<Root>().flatten();
    let bounds = window.window_bounds();
    let _ = controller.update(cx, |this, cx| {
        this.bounds = Some(bounds);
        this.client.profile(ProfileCommand::PausePresence(true));
        if let Some(root) = root {
            this.remember(&root, cx);
        }
    });
}

#[cfg(target_os = "windows")]
fn darken_title_bar() {
    let _ = winsafe::EnumThreadWindows(winsafe::GetCurrentThreadId(), |window| {
        let _ = window.DwmSetWindowAttribute(winsafe::DwmAttr::UseImmersiveDarkMode(true));
        true
    });
}

#[cfg(target_os = "linux")]
fn focus_with_sway() {
    if std::env::var_os(SWAY_SOCKET).is_some() {
        let criteria = format!("[pid={}] focus", std::process::id());
        std::thread::spawn(move || {
            let _ = std::process::Command::new(SWAYMSG)
                .arg(criteria)
                .stdout(std::process::Stdio::null())
                .status();
        });
    }
}
