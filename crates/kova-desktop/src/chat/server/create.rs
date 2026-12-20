use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, Context, Entity, ObjectFit, SharedString, Subscription, Window, div, prelude::*,
    rgb,
};
use kova_core::{Access, ChannelKind, RoomSettings, ServerCommand};

use crate::{
    emoji::EmojiStore,
    icons,
    input::{Submitted, TextInput},
    theme,
    ui::{picture as picture_in, tooltip},
};

use super::{
    super::{ChatView, page::Form},
    ServerDialog, Status,
    create_advanced::Advanced,
    form, text_input,
};

const PICTURE_SIZE: f32 = 56.0;
const PICTURE_ICON_SIZE: f32 = 20.0;
const PICTURE_GAP: f32 = 12.0;

struct ChannelTarget {
    space_id: Arc<str>,
    kind: ChannelKind,
    parent: Option<Arc<str>>,
}

enum Target {
    Space,
    Room,
    Channel(ChannelTarget),
}

pub struct CreateDialog {
    target: Target,
    name: Entity<TextInput>,
    topic: Entity<TextInput>,
    pub avatar: Option<PathBuf>,
    public: bool,
    encrypted: bool,
    voice: bool,
    encryption_chosen: bool,
    pub advanced: Advanced,
    pub status: Status,
    _subscriptions: [Subscription; 3],
}

impl CreateDialog {
    pub fn server(window: &mut Window, cx: &mut Context<ChatView>) -> ServerDialog {
        Self::build(Target::Space, "Space name", window, cx)
    }

    pub fn room(window: &mut Window, cx: &mut Context<ChatView>) -> ServerDialog {
        Self::build(Target::Room, "Room name", window, cx)
    }

    pub fn channel(
        space_id: Arc<str>,
        kind: ChannelKind,
        parent: Option<Arc<str>>,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) -> ServerDialog {
        let placeholder = match kind {
            ChannelKind::Room => "new-room",
            ChannelKind::Category => "Category name",
        };
        let target = ChannelTarget {
            space_id,
            kind,
            parent,
        };
        Self::build(Target::Channel(target), placeholder, window, cx)
    }

    fn build(
        target: Target,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<ChatView>,
    ) -> ServerDialog {
        let name = text_input(placeholder, true, window, cx);
        let topic = text_input("What this room is about", false, window, cx);
        let [named, described] = [&name, &topic].map(|input| {
            cx.subscribe_in(input, window, |this, _, _: &Submitted, _, cx| {
                this.submit_create(cx)
            })
        });
        let observer = cx.observe(&name, |_, _, cx| cx.notify());
        ServerDialog::Create(Box::new(Self {
            target,
            name,
            topic,
            avatar: None,
            public: false,
            encrypted: true,
            voice: false,
            encryption_chosen: false,
            advanced: Advanced::new(window, cx),
            status: Status::idle(),
            _subscriptions: [named, described, observer],
        }))
    }

    pub fn creates(&self) -> Option<ChannelKind> {
        match &self.target {
            Target::Space => None,
            Target::Room => Some(ChannelKind::Room),
            Target::Channel(target) => Some(target.kind),
        }
    }

    pub fn space_id(&self) -> Option<&Arc<str>> {
        self.channel_target().map(|target| &target.space_id)
    }

    fn channel_target(&self) -> Option<&ChannelTarget> {
        match &self.target {
            Target::Channel(target) => Some(target),
            Target::Space | Target::Room => None,
        }
    }

    pub fn space_loaded(&mut self, space_id: &str, settings: &RoomSettings) {
        if self.space_id().is_none_or(|target| **target != *space_id) {
            return;
        }
        if !self.encryption_chosen {
            self.encrypted = settings.access != Access::Public;
        }
    }

    pub fn render(&self, view: &ChatView, cx: &mut Context<ChatView>) -> Form {
        let denied = self.channel_target().is_some_and(|target| {
            !view.may_manage(target.parent.as_ref().unwrap_or(&target.space_id))
        });
        let ready = !self.status.busy && !denied && !self.name.read(cx).text().trim().is_empty();
        let (title, hint): (SharedString, &'static str) = match &self.target {
            Target::Space => (
                "Create a space".into(),
                "A space groups rooms together. It starts with a general room.",
            ),
            Target::Room => (
                "Create a room".into(),
                "Only people you invite can join. Encryption can be turned on later, but never turned off.",
            ),
            Target::Channel(target) if target.kind == ChannelKind::Category => (
                format!("Create a category in {}", view.room_title(&target.space_id)).into(),
                "Categories group rooms in the sidebar.",
            ),
            Target::Channel(target) => (
                format!("Create a room in {}", view.room_title(&target.space_id)).into(),
                "Encryption can be turned on later, but never turned off.",
            ),
        };
        let mut children = vec![
            denied.then(|| {
                form::notice(
                    icons::ALERT_CIRCLE,
                    "You need a higher role to add rooms to this space. Ask an admin or moderator.",
                    theme::ERROR,
                )
            }),
            Some(match self.creates() {
                None => picture_and_name(self.avatar.as_ref(), &self.name, cx),
                Some(_) => form::field("Name", &self.name),
            }),
        ];
        match self.creates() {
            None => {
                children.push(Some(form::toggle(
                    "server-access",
                    "Public, anyone can join",
                    self.public,
                    !self.status.busy,
                    |this| {
                        if let Some(dialog) = create_dialog(this) {
                            dialog.public = !dialog.public;
                        }
                    },
                    cx,
                )));
            }
            Some(ChannelKind::Room) => {
                children.push(Some(form::field("Topic", &self.topic)));
                children.push(Some(form::toggle(
                    "channel-voice",
                    "Voice room",
                    self.voice,
                    !self.status.busy,
                    |this| {
                        if let Some(dialog) = create_dialog(this) {
                            dialog.voice = !dialog.voice;
                        }
                    },
                    cx,
                )));
                children.push(Some(form::toggle(
                    "channel-encrypted",
                    "Encrypt messages",
                    self.encrypted,
                    !self.status.busy,
                    |this| {
                        if let Some(dialog) = create_dialog(this) {
                            dialog.encrypted = !dialog.encrypted;
                            dialog.encryption_chosen = true;
                        }
                    },
                    cx,
                )));
            }
            Some(ChannelKind::Category) => {}
        }
        if self.creates() == Some(ChannelKind::Room) {
            children.push(Some(self.advanced.render(!self.status.busy, cx)));
        }
        children.push(form::error(self.status.error.as_ref()));
        children.push(Some(form::actions(vec![
            form::cancel("create-cancel", "Cancel", cx),
            form::button(
                "create-submit",
                if self.status.busy {
                    "Creating"
                } else {
                    "Create"
                },
                true,
                ready,
                Box::new(|this, _, cx| this.submit_create(cx)),
                cx,
            ),
        ])));
        Form {
            title,
            hint: hint.into(),
            body: form::body(children),
        }
    }
}

fn picture_and_name(
    path: Option<&PathBuf>,
    name: &Entity<TextInput>,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let picture = path.and_then(|path| {
        let path = Arc::from(path.to_string_lossy());
        cx.global::<EmojiStore>().file_image(&path)
    });
    let tile = div()
        .id("pick-avatar")
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(PICTURE_SIZE))
        .rounded(px(theme::PANEL_RADIUS))
        .overflow_hidden()
        .bg(rgb(theme::FIELD))
        .text_size(px(PICTURE_ICON_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::SELECTED)))
        .tooltip(tooltip("Choose a picture"))
        .on_click(cx.listener(|this, _, _, cx| this.pick_avatar(cx)))
        .map(|this| match picture {
            Some(image) => {
                this.child(picture_in(image, ObjectFit::Cover).rounded(px(theme::PANEL_RADIUS)))
            }
            None => this.child(icons::IMAGE_PLUS),
        });
    div()
        .flex()
        .items_center()
        .gap(px(PICTURE_GAP))
        .child(tile)
        .child(div().flex_1().min_w_0().child(name.clone()))
        .into_any_element()
}

pub(super) fn create_dialog(view: &mut ChatView) -> Option<&mut CreateDialog> {
    match &mut view.server.dialog {
        Some(ServerDialog::Create(dialog)) => Some(dialog),
        _ => None,
    }
}

impl ChatView {
    fn submit_create(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = create_dialog(self) else {
            return;
        };
        let name = dialog.name.read(cx).text().trim().to_string();
        if name.is_empty() || dialog.status.busy {
            return;
        }
        let creators = match dialog.advanced.creators(cx) {
            Ok(creators) => creators,
            Err(problem) => {
                dialog.status.error = Some(problem);
                cx.notify();
                return;
            }
        };
        let command = match &dialog.target {
            Target::Space => ServerCommand::CreateServer {
                name,
                avatar: dialog.avatar.clone(),
                public: dialog.public,
            },
            Target::Room => ServerCommand::CreateRoom {
                name,
                topic: dialog.topic.read(cx).text().to_string(),
                encrypted: dialog.encrypted,
                voice: dialog.voice,
                version: dialog.advanced.version(),
                creators,
            },
            Target::Channel(target) => ServerCommand::CreateChannel {
                space_id: target.space_id.clone(),
                parent: target.parent.clone(),
                name,
                topic: dialog.topic.read(cx).text().to_string(),
                kind: target.kind,
                encrypted: dialog.encrypted,
                voice: dialog.voice,
                version: dialog.advanced.version(),
                creators,
            },
        };
        self.send_server(command);
        cx.notify();
    }
}
