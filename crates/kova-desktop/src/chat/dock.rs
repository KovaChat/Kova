use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, Div, Entity, Focusable, KeyBinding, SharedString, Window, actions,
    div, prelude::*, rgb,
};

use crate::{
    icons::{self, Icon},
    input::TextInput,
    theme,
    ui::tooltip,
};

use super::{CONTEXT, ChatView, location::Location, poll::Poll};

const GAP: f32 = 6.0;
const FIELD_GAP: f32 = 8.0;
pub const LABEL_HEIGHT: f32 = 30.0;
const LABEL_PADDING: f32 = 12.0;

actions!(form, [NextField, PreviousField]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextField, Some(CONTEXT)),
        KeyBinding::new("shift-tab", PreviousField, Some(CONTEXT)),
    ]);
}

pub enum Dock {
    Poll(Poll),
    Location(Location),
}

impl Dock {
    fn inputs(&self) -> Vec<&Entity<TextInput>> {
        match self {
            Self::Poll(poll) => poll.inputs().collect(),
            Self::Location(location) => location.inputs().into(),
        }
    }
}

impl ChatView {
    pub fn is_typing_in_dock(&self, window: &Window, cx: &App) -> bool {
        self.dock.as_ref().is_some_and(|dock| {
            dock.inputs()
                .iter()
                .any(|input| input.focus_handle(cx).is_focused(window))
        })
    }

    pub fn close_dock(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.dock.take().is_some();
        if open {
            self.refocus_composer = true;
            cx.notify();
        }
        open
    }

    pub fn render_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (icon, label, body) = match self.dock.as_ref()? {
            Dock::Poll(poll) => (icons::POLL, poll.title(), poll.render(cx)),
            Dock::Location(location) => {
                (icons::MAP_MARKER, "Share a location", location.render(cx))
            }
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(FIELD_GAP))
                .pb(px(FIELD_GAP))
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .child(label_row(
                    "close-dock",
                    icon,
                    label,
                    |this, _, cx| {
                        this.close_dock(cx);
                    },
                    cx,
                ))
                .child(body)
                .into_any_element(),
        )
    }
}

pub fn label_row(
    id: &'static str,
    icon: Icon,
    label: impl Into<SharedString>,
    close: fn(&mut ChatView, &mut Window, &mut Context<ChatView>),
    cx: &mut Context<ChatView>,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP))
        .h(px(LABEL_HEIGHT))
        .px(px(LABEL_PADDING))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .child(icon)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .child(
            div()
                .id(id)
                .flex_none()
                .cursor_pointer()
                .text_color(rgb(theme::MUTED))
                .hover(|style| style.text_color(rgb(theme::TEXT)))
                .tooltip(tooltip("Cancel (Esc)"))
                .on_click(cx.listener(move |this, _, window, cx| close(this, window, cx)))
                .child(icons::CLOSE),
        )
}
