use std::{path::PathBuf, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, AppContext, BorrowAppContext, Context, Entity, Focusable, FontWeight, Pixels,
    Point, SharedString, Subscription, Window, div, prelude::*, rgb,
};
use kith_core::{AvatarChange, ProfileCommand, one_line};

use crate::{
    chat::ChatView,
    files,
    input::{Submitted, TextInput},
    theme,
    ui::{ButtonKind, button},
};

use super::{ProfileStore, overlay::beside};

const WIDTH: f32 = 360.0;
const GAP: f32 = 10.0;
const PADDING: f32 = 16.0;

enum Picture {
    Keep,
    Set(PathBuf),
    Global,
}

pub struct SpaceProfile {
    space_id: Arc<str>,
    position: Point<Pixels>,
    title: SharedString,
    name: Entity<TextInput>,
    picture: Picture,
    pub busy: bool,
    _submit: Subscription,
}

pub fn open(
    space_id: Arc<str>,
    space_name: SharedString,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut Context<ChatView>,
) {
    let name = cx.new(|cx| TextInput::new("Nickname", false, cx));
    let focus = name.read(cx).focus_handle(cx);
    let submit = cx.subscribe(&name, |_, _, _: &Submitted, cx| save(cx));
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.card = None;
        store.nickname = None;
        store.status = None;
        store.server = Some(SpaceProfile {
            space_id,
            position,
            title: format!("Your profile in {space_name}").into(),
            name,
            picture: Picture::Keep,
            busy: false,
            _submit: submit,
        });
    });
    window.focus(&focus, cx);
}

fn pick_picture(cx: &mut Context<ChatView>) {
    files::pick_one("Choose", cx, |_, path, cx| {
        cx.update_global::<ProfileStore, _>(|store, _| {
            if let Some(dialog) = &mut store.server {
                dialog.picture = Picture::Set(path);
            }
        });
        cx.notify();
    });
}

fn set_global_picture(cx: &mut Context<ChatView>) {
    cx.update_global::<ProfileStore, _>(|store, _| {
        if let Some(dialog) = &mut store.server {
            dialog.picture = Picture::Global;
        }
    });
    cx.notify();
}

fn save(cx: &mut Context<ChatView>) {
    let name = cx
        .global::<ProfileStore>()
        .server
        .as_ref()
        .map(|dialog| dialog.name.read(cx).text().trim().to_owned());
    cx.update_global::<ProfileStore, _>(|store, _| {
        let Some(dialog) = store.server.as_mut().filter(|dialog| !dialog.busy) else {
            return;
        };
        let avatar = match std::mem::replace(&mut dialog.picture, Picture::Keep) {
            Picture::Keep => AvatarChange::Keep,
            Picture::Set(path) => AvatarChange::Set(path),
            Picture::Global => AvatarChange::Remove,
        };
        dialog.busy = true;
        store.status = Some("Saving...".into());
        store.client.profile(ProfileCommand::SetServerProfile {
            space_id: dialog.space_id.clone(),
            name: name.filter(|name| !name.is_empty()),
            avatar,
        });
    });
    cx.notify();
}

pub fn render(cx: &mut Context<ChatView>) -> Option<AnyElement> {
    let store = cx.global::<ProfileStore>();
    let dialog = store.server.as_ref()?;
    let picture: SharedString = match &dialog.picture {
        Picture::Keep => "Keeps your current picture in this space.".into(),
        Picture::Set(path) => format!(
            "New picture: {}",
            one_line(&path.file_name().unwrap_or_default().to_string_lossy())
        )
        .into(),
        Picture::Global => "Uses your global picture.".into(),
    };
    let (position, title, name, busy, status) = (
        dialog.position,
        dialog.title.clone(),
        dialog.name.clone(),
        dialog.busy,
        store.status.clone(),
    );
    let content = div()
        .flex()
        .flex_col()
        .gap(px(GAP))
        .w(px(WIDTH))
        .p(px(PADDING))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .truncate()
                .child(title),
        )
        .child(
            div()
                .whitespace_normal()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child("Used in this space and its rooms. Leave the nickname empty to use your global name. Changing your global name later replaces it."),
        )
        .child(name)
        .child(
            div()
                .flex()
                .gap(px(GAP))
                .child(
                    button("server-picture", "Change picture", ButtonKind::Plain)
                        .on_click(cx.listener(|_, _, _, cx| pick_picture(cx))),
                )
                .child(
                    button("server-picture-global", "Use global picture", ButtonKind::Plain)
                        .on_click(cx.listener(|_, _, _, cx| set_global_picture(cx))),
                ),
        )
        .child(
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(picture),
        )
        .children(status.map(|status| {
            div()
                .whitespace_normal()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(status)
        }))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(GAP))
                .child(
                    button("server-profile-cancel", "Cancel", ButtonKind::Quiet)
                        .on_click(cx.listener(|this, _, _, cx| this.close_profile(cx))),
                )
                .when(!busy, |this| {
                    this.child(
                        button("server-profile-save", "Save", ButtonKind::Primary)
                            .on_click(cx.listener(|_, _, _, cx| save(cx))),
                    )
                }),
        );
    Some(beside("server-profile", position, content, cx))
}
