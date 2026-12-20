use std::sync::atomic::{AtomicBool, Ordering};

use crate::zoom::px;
use gpui::{
    AnyView, App, Context, DispatchPhase, Div, ElementId, FontWeight, Global, MouseButton,
    MouseDownEvent, Pixels, Point, SharedString, Stateful, Window, canvas, div, prelude::*, rgb,
};
use kova_core::one_line;

use crate::{icons::Icon, theme};

const TOOLTIP_PADDING_X: f32 = 6.0;
const TOOLTIP_PADDING_Y: f32 = 3.0;
const TOOLTIP_MAX_WIDTH: f32 = 360.0;
const TOOLTIP_LINES: usize = 8;
const TOOLTIP_RESTING_DISTANCE: f32 = 4.0;
const PRIMARY_HOVER_OPACITY: f32 = 0.85;
const ICON_BUTTON_SIZE: f32 = 28.0;
const ICON_SIZE: f32 = 18.0;
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING: f32 = 14.0;

struct LastPress {
    position: Point<Pixels>,
    button: MouseButton,
}

impl Global for LastPress {}

pub fn track_presses() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    cx.set_global(LastPress {
                        position: event.position,
                        button: event.button,
                    });
                }
            })
        },
    )
    .absolute()
}

pub fn pressed_left(cx: &App) -> bool {
    cx.try_global::<LastPress>()
        .is_none_or(|press| press.button == MouseButton::Left)
}

fn rests_after_press(window: &Window, cx: &App) -> bool {
    cx.try_global::<LastPress>().is_some_and(|press| {
        (window.mouse_position() - press.position).magnitude() < f64::from(TOOLTIP_RESTING_DISTANCE)
    })
}

pub struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.0.is_empty() || rests_after_press(window, cx) {
            return div();
        }
        div()
            .px(px(TOOLTIP_PADDING_X))
            .py(px(TOOLTIP_PADDING_Y))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::POPOVER_LINE))
            .rounded(px(theme::RADIUS))
            .font_family(theme::TEXT_FONT)
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::TEXT))
            .max_w(px(TOOLTIP_MAX_WIDTH))
            .whitespace_normal()
            .line_clamp(TOOLTIP_LINES)
            .child(self.0.clone())
    }
}

static TOOLTIPS_SUPPRESSED: AtomicBool = AtomicBool::new(false);

pub fn suppress_tooltips(suppressed: bool) {
    TOOLTIPS_SUPPRESSED.store(suppressed, Ordering::Relaxed);
}

pub fn tooltip(
    text: impl Into<SharedString> + 'static,
) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| {
        let text = if TOOLTIPS_SUPPRESSED.load(Ordering::Relaxed) {
            SharedString::default()
        } else {
            one_line(&text).into()
        };
        cx.new(|_| Tooltip(text)).into()
    }
}

pub fn icon_button(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString> + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(ICON_BUTTON_SIZE))
        .min_w(px(ICON_BUTTON_SIZE))
        .rounded(px(theme::RADIUS))
        .text_size(px(ICON_SIZE))
        .text_color(rgb(theme::TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(rgb(theme::FIELD))
                .text_color(rgb(theme::TEXT_BRIGHT))
        })
        .tooltip(tooltip(label))
        .child(icon)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Plain,
    Quiet,
    Danger,
}

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
) -> Stateful<Div> {
    let (background, color) = match kind {
        ButtonKind::Primary => (Some(theme::ACCENT), theme::ON_ACCENT),
        ButtonKind::Plain => (Some(theme::SELECTED), theme::TEXT_BRIGHT),
        ButtonKind::Quiet => (None, theme::TEXT_SECONDARY),
        ButtonKind::Danger => (Some(theme::SELECTED), theme::ERROR),
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(BUTTON_HEIGHT))
        .px(px(BUTTON_PADDING))
        .rounded(px(theme::RADIUS))
        .when_some(background, |this, background| this.bg(rgb(background)))
        .when(kind == ButtonKind::Primary, |this| {
            this.font_weight(FontWeight::SEMIBOLD)
        })
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(move |style| match kind {
            ButtonKind::Primary => style.opacity(PRIMARY_HOVER_OPACITY),
            ButtonKind::Quiet => style.text_color(rgb(theme::TEXT_BRIGHT)),
            ButtonKind::Plain | ButtonKind::Danger => style.bg(rgb(theme::POPOVER_LINE)),
        })
        .child(label.into())
}
