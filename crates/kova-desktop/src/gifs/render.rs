use crate::zoom::{px, unzoom};
use gpui::{App, Context, KeyBinding, Window, actions, canvas, div, point, prelude::*, rgb};

use crate::{theme, ui::choice};

use super::{
    CHAT_CONTEXT, CONTEXT, GifBrowser, SEARCH_CONTEXT, VIEWS, View, header::attribution,
    layout::Direction,
};

const HEIGHT: f32 = 440.0;
const MAX_SHARE: f32 = 0.55;
const WIDE: f32 = 640.0;
const VIEW_GAP: f32 = 8.0;
const VIEW_PADDING: f32 = 12.0;

actions!(
    gifs,
    [
        ToggleGifs,
        CloseGifs,
        NextView,
        PreviousView,
        MoveUp,
        MoveDown,
        MoveLeft,
        MoveRight,
        SendGif,
        SendGifKeepOpen,
        InsertGif,
        ToggleFavorite,
        TagGif
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-g", ToggleGifs, Some(CHAT_CONTEXT)),
        KeyBinding::new("escape", CloseGifs, Some(CONTEXT)),
        KeyBinding::new("tab", NextView, Some(CONTEXT)),
        KeyBinding::new("shift-tab", PreviousView, Some(CONTEXT)),
        KeyBinding::new("ctrl-s", ToggleFavorite, Some(CONTEXT)),
        KeyBinding::new(crate::shortcuts::TAG_GIF.keys, TagGif, Some(CONTEXT)),
    ]);
    let search = format!("{SEARCH_CONTEXT} > TextInput");
    for context in [CONTEXT, search.as_str()] {
        cx.bind_keys([
            KeyBinding::new("up", MoveUp, Some(context)),
            KeyBinding::new("down", MoveDown, Some(context)),
            KeyBinding::new("left", MoveLeft, Some(context)),
            KeyBinding::new("right", MoveRight, Some(context)),
            KeyBinding::new("enter", SendGif, Some(context)),
            KeyBinding::new("ctrl-enter", SendGifKeepOpen, Some(context)),
            KeyBinding::new("shift-enter", InsertGif, Some(context)),
        ]);
    }
}

impl GifBrowser {
    fn render_views(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(px(VIEW_GAP))
            .p(px(VIEW_PADDING))
            .children(VIEWS.map(|view| {
                choice(view.label(), view.label(), self.view == view).on_click(
                    cx.listener(move |this, _, window, cx| this.set_view(view, window, cx)),
                )
            }))
            .child(
                choice("gif-tags-shown", "Tags", self.tags_shown).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.tags_shown = !this.tags_shown;
                        cx.notify();
                    },
                )),
            )
    }
}

impl Render for GifBrowser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let compact = self.width < WIDE;
        let height = HEIGHT.min(unzoom(window.viewport_size().height) * MAX_SHARE);
        let entity = cx.entity().downgrade();
        let known = self.width;
        let probe = canvas(
            move |bounds, _, cx| {
                let width = unzoom(bounds.size.width);
                if width != known {
                    cx.defer(move |cx| {
                        let _ = entity.update(cx, |this, cx| {
                            this.width = width;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let sidebar = (!compact || self.tags_shown).then(|| self.render_sidebar(compact, cx));
        let header = self.render_header(cx);
        let chips = self.render_chips(cx);
        let tagging = self.render_tagging(cx);
        let (beside, instead) = if compact {
            (None, sidebar)
        } else {
            (sidebar, None)
        };
        let content = match instead {
            Some(sidebar) => div().flex_1().min_h_0().child(sidebar).into_any_element(),
            None => self.render_grid(window, cx),
        };
        div()
            .id("gif-browser")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseGifs, window, cx| this.escape(window, cx)))
            .on_action(cx.listener(|this, _: &NextView, window, cx| this.step_view(1, window, cx)))
            .on_action(cx.listener(|this, _: &PreviousView, window, cx| {
                this.step_view(VIEWS.len() - 1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.step(Direction::Up, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.step(Direction::Down, cx)))
            .on_action(cx.listener(|this, _: &MoveLeft, _, cx| this.step(Direction::Left, cx)))
            .on_action(cx.listener(|this, _: &MoveRight, _, cx| this.step(Direction::Right, cx)))
            .on_action(cx.listener(|this, _: &SendGif, window, cx| {
                this.activate_focused(false, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SendGifKeepOpen, window, cx| {
                this.activate_focused(false, true, window, cx)
            }))
            .on_action(cx.listener(|this, _: &InsertGif, window, cx| {
                this.activate_focused(true, false, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleFavorite, _, cx| {
                if let Some(gif) = this
                    .focused
                    .and_then(|index| this.items.get(index))
                    .cloned()
                {
                    this.toggle_favorite(gif);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &TagGif, window, cx| {
                if let Some(gif) = this
                    .focused
                    .and_then(|index| this.items.get(index))
                    .cloned()
                {
                    let size = window.viewport_size();
                    let middle = point(size.width / 2.0, size.height / 2.0);
                    this.open_tagging(vec![gif], middle, window, cx);
                }
            }))
            .occlude()
            .relative()
            .flex()
            .flex_none()
            .h(px(height))
            .mb(px(VIEW_PADDING))
            .border_y_1()
            .border_color(rgb(theme::LINE))
            .child(probe)
            .children(beside)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(header)
                    .when(compact, |this| this.child(self.render_views(cx)))
                    .children(chips)
                    .children(self.render_status())
                    .child(content)
                    .when(self.view == View::Klipy, |this| this.child(attribution()))
                    .children(tagging),
            )
            .into_any_element()
    }
}
