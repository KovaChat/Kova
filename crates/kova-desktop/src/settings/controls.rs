use crate::zoom::px;
use gpui::{
    AnyElement, ClickEvent, Context, ElementId, SharedString, Window, div, prelude::*, rgb,
};

use crate::{
    icons::Icon,
    theme,
    ui::{self, ButtonKind, section_label},
};

use super::SettingsView;

const STATUS_ICON_SIZE: f32 = 18.0;
const ROW_GAP: f32 = 16.0;
const ROW_PADDING: f32 = 9.0;
const GROUP_GAP: f32 = 24.0;
const TITLE_GAP: f32 = 2.0;

type Handler = Box<dyn Fn(&mut SettingsView, &ClickEvent, &mut Window, &mut Context<SettingsView>)>;

pub struct Page {
    pub title: &'static str,
    pub description: &'static str,
    pub wide: bool,
    pub content: Vec<AnyElement>,
}

pub fn page(title: &'static str, description: &'static str, content: Vec<AnyElement>) -> Page {
    Page {
        title,
        description,
        wide: false,
        content,
    }
}

pub fn group(title: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    titled(title, block(rows))
}

pub fn titled(title: &'static str, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .pb(px(GROUP_GAP))
        .child(section_label().pb(px(TITLE_GAP)).child(title))
        .child(content)
        .into_any_element()
}

pub fn block(rows: Vec<AnyElement>) -> AnyElement {
    div().flex().flex_col().children(rows).into_any_element()
}

pub fn note(text: impl Into<SharedString>) -> AnyElement {
    div()
        .py(px(ROW_PADDING))
        .whitespace_normal()
        .text_color(rgb(theme::MUTED))
        .child(text.into())
        .into_any_element()
}

pub fn row(
    label: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: AnyElement,
) -> AnyElement {
    let description = description.into();
    div()
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .py(px(ROW_PADDING))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .child(label.into()),
                )
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .whitespace_normal()
                            .text_size(px(theme::LABEL_TEXT_SIZE))
                            .text_color(rgb(theme::MUTED))
                            .child(description),
                    )
                }),
        )
        .child(div().flex_none().child(control))
        .into_any_element()
}

pub fn status(
    icon: Icon,
    label: &'static str,
    value: impl Into<SharedString>,
    good: bool,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(ROW_PADDING))
        .py(px(ROW_PADDING))
        .child(
            div()
                .flex_none()
                .text_color(rgb(if good {
                    theme::TEXT_SECONDARY
                } else {
                    theme::ERROR
                }))
                .child(icon.size(STATUS_ICON_SIZE)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(theme::TEXT))
                .child(label),
        )
        .child(
            div()
                .flex_none()
                .text_color(rgb(if good {
                    theme::TEXT_SECONDARY
                } else {
                    theme::ERROR
                }))
                .child(value.into()),
        )
        .into_any_element()
}

pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    toggle: impl Fn(&mut SettingsView, &mut Context<SettingsView>) + 'static,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    ui::switch(id, on)
        .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx)))
        .into_any_element()
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    handler: Handler,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let kind = if primary {
        ButtonKind::Primary
    } else {
        ButtonKind::Plain
    };
    ui::button(id, label, kind)
        .on_click(cx.listener(move |this, event, window, cx| handler(this, event, window, cx)))
        .into_any_element()
}

pub fn danger_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    handler: Handler,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    ui::button(id, label, ButtonKind::Danger)
        .on_click(cx.listener(move |this, event, window, cx| handler(this, event, window, cx)))
        .into_any_element()
}
