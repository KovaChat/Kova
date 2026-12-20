use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, BorrowAppContext, Context, Entity, Focusable, Subscription, Window, div,
    prelude::*, rgb,
};

use crate::{
    chat::ChatView,
    input::{Submitted, TextInput},
    people, theme,
    ui::{ButtonKind, button},
};

use super::ProfileStore;

const GAP: f32 = 8.0;

pub struct NicknameField {
    user_id: Arc<str>,
    input: Entity<TextInput>,
    existing: bool,
    _submit: Subscription,
}

pub fn edit(user_id: Arc<str>, window: &mut Window, cx: &mut Context<ChatView>) {
    let current = people::nickname(&user_id, cx).cloned();
    let input = cx.new(|cx| TextInput::new("Nickname", false, cx));
    if let Some(current) = &current {
        input.update(cx, |input, cx| input.set_text(current, window, cx));
    }
    let submit = cx.subscribe_in(&input, window, |_, _, _: &Submitted, window, cx| {
        save(window, cx)
    });
    let focus = input.focus_handle(cx);
    cx.update_global::<ProfileStore, _>(|store, _| {
        store.nickname = Some(NicknameField {
            existing: current.is_some(),
            user_id,
            input,
            _submit: submit,
        });
    });
    window.focus(&focus, cx);
    cx.notify();
}

pub fn close(window: &mut Window, cx: &mut Context<ChatView>) -> bool {
    let (open, focus) = cx.update_global::<ProfileStore, _>(|store, _| {
        (store.nickname.take().is_some(), store.focus.clone())
    });
    if open {
        window.focus(&focus, cx);
        cx.notify();
    }
    open
}

fn save(window: &mut Window, cx: &mut Context<ChatView>) {
    let store = cx.global::<ProfileStore>();
    if let Some(field) = &store.nickname {
        let nickname = field.input.read(cx).text().trim().to_owned();
        store.client.set_nickname(
            field.user_id.clone(),
            (!nickname.is_empty()).then_some(nickname),
        );
    }
    close(window, cx);
}

fn remove(window: &mut Window, cx: &mut Context<ChatView>) {
    let store = cx.global::<ProfileStore>();
    if let Some(field) = &store.nickname {
        store.client.set_nickname(field.user_id.clone(), None);
    }
    close(window, cx);
}

pub fn render(cx: &mut Context<ChatView>) -> Option<AnyElement> {
    let field = cx.global::<ProfileStore>().nickname.as_ref()?;
    let (input, existing) = (field.input.clone(), field.existing);
    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .pt(px(GAP))
            .child(input)
            .child(
                div()
                    .whitespace_normal()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child("Only you see it, on all your devices."),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(GAP))
                    .when(existing, |this| {
                        this.child(
                            button("nickname-remove", "Remove", ButtonKind::Plain)
                                .on_click(cx.listener(|_, _, window, cx| remove(window, cx))),
                        )
                    })
                    .child(
                        button("nickname-cancel", "Cancel", ButtonKind::Quiet).on_click(
                            cx.listener(|_, _, window, cx| {
                                close(window, cx);
                            }),
                        ),
                    )
                    .child(
                        button("nickname-save", "Save", ButtonKind::Primary)
                            .on_click(cx.listener(|_, _, window, cx| save(window, cx))),
                    ),
            )
            .into_any_element(),
    )
}
