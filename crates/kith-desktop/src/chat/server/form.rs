use crate::zoom::px;
use gpui::{
    AnyElement, Context, Div, ElementId, Entity, SharedString, Stateful, Window, div, prelude::*,
    rgb,
};

use crate::{
    icons::Icon,
    input::TextInput,
    theme,
    ui::{self, ButtonKind},
};

use super::super::ChatView;

const GAP: f32 = 4.0;
const FIELD_GAP: f32 = 6.0;
const DISABLED_OPACITY: f32 = 0.45;

pub type Handler = Box<dyn Fn(&mut ChatView, &mut Window, &mut Context<ChatView>)>;

pub fn label(text: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(text.into())
        .into_any_element()
}

pub fn help(text: impl Into<SharedString>) -> AnyElement {
    div()
        .w_full()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(text.into())
        .into_any_element()
}

pub fn error(text: Option<&SharedString>) -> Option<AnyElement> {
    text.map(|text| {
        div()
            .w_full()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::ERROR))
            .child(text.clone())
            .into_any_element()
    })
}

pub fn notice(icon: Icon, text: impl Into<SharedString>, color: u32) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(GAP * 2.0))
        .text_color(rgb(color))
        .child(div().flex_none().child(icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .child(text.into()),
        )
        .into_any_element()
}

pub fn field(title: &'static str, input: &Entity<TextInput>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(FIELD_GAP))
        .child(label(title))
        .child(input.clone())
        .into_any_element()
}

pub fn fixed(title: impl Into<SharedString>, text: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(FIELD_GAP))
        .child(label(title))
        .child(
            div()
                .w_full()
                .whitespace_normal()
                .text_color(rgb(theme::TEXT))
                .child(text.into()),
        )
        .into_any_element()
}

pub fn choices<T: Copy + PartialEq + 'static, L: Clone + Into<SharedString>>(
    id: impl Into<ElementId>,
    title: &'static str,
    options: &[(T, L)],
    selected: T,
    enabled: bool,
    pick: fn(&mut ChatView, T),
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let buttons = options.iter().enumerate().map(|(index, (value, text))| {
        let value = *value;
        let chosen = value == selected;
        ui::choice(("option", index), text.clone(), chosen)
            .when(!enabled, |this| {
                this.opacity(DISABLED_OPACITY).cursor_default()
            })
            .when(enabled && !chosen, |this| {
                this.on_click(cx.listener(move |this, _, _, cx| {
                    pick(this, value);
                    cx.notify();
                }))
            })
    });
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(GAP))
        .when(!title.is_empty(), |this| this.child(label(title)))
        .child(div().flex().flex_wrap().gap(px(GAP)).children(buttons))
        .into_any_element()
}

pub fn toggle(
    id: impl Into<ElementId>,
    text: &'static str,
    on: bool,
    enabled: bool,
    flip: fn(&mut ChatView),
    cx: &mut Context<ChatView>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(GAP * 4.0))
        .text_color(rgb(if enabled { theme::TEXT } else { theme::MUTED }))
        .child(div().flex_1().min_w_0().child(text))
        .child(
            ui::switch(id, on)
                .when(!enabled, |this| {
                    this.opacity(DISABLED_OPACITY).cursor_default()
                })
                .when(enabled, |this| {
                    this.on_click(cx.listener(move |this, _, _, cx| {
                        flip(this);
                        cx.notify();
                    }))
                }),
        )
        .into_any_element()
}

pub fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    primary: bool,
    enabled: bool,
    handler: Handler,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let kind = if primary {
        ButtonKind::Primary
    } else {
        ButtonKind::Plain
    };
    enable(ui::button(id, text, kind), enabled, handler, cx).into_any_element()
}

pub fn cancel(id: &'static str, text: &'static str, cx: &mut Context<ChatView>) -> AnyElement {
    ui::button(id, text, ButtonKind::Quiet)
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_dialogs(cx);
        }))
        .into_any_element()
}

pub fn enable(
    button: Stateful<Div>,
    enabled: bool,
    handler: Handler,
    cx: &mut Context<ChatView>,
) -> Stateful<Div> {
    if !enabled {
        return button.opacity(DISABLED_OPACITY).cursor_default();
    }
    button.on_click(cx.listener(move |this, _, window, cx| {
        handler(this, window, cx);
        cx.notify();
    }))
}

pub fn actions(buttons: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .justify_end()
        .gap(px(GAP * 2.0))
        .children(buttons)
        .into_any_element()
}

pub fn body(children: Vec<Option<AnyElement>>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(GAP * 3.0))
        .children(children.into_iter().flatten())
        .into_any_element()
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon: Icon,
    hint: impl Into<SharedString>,
    enabled: bool,
    handler: Handler,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let hint: SharedString = hint.into();
    enable(ui::icon_button(id, icon, hint), enabled, handler, cx).into_any_element()
}
