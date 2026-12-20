use crate::zoom::px;
use gpui::{
    AnyElement, App, BorrowAppContext, FocusHandle, KeyBinding, MouseButton, Pixels, Point, Window,
    actions, anchored, deferred, div, prelude::*,
};
use kova_core::EmojiCommand;

use crate::{
    icons::{self, Icon},
    theme,
    ui::{menu_row, popover},
};

use super::{CopySource, EmojiStore, copy};

const CONTEXT: &str = "EmojiMenu";
const WIDTH: f32 = 200.0;
const PADDING: f32 = 6.0;
const WINDOW_MARGIN: f32 = 8.0;
const LAYER: usize = 3;

actions!(emoji_menu, [CloseEmojiMenu]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseEmojiMenu, Some(CONTEXT))]);
}

pub struct EmojiMenu {
    source: CopySource,
    favorite: bool,
    position: Point<Pixels>,
    focus: FocusHandle,
    came_from: Option<FocusHandle>,
}

impl EmojiMenu {
    pub fn came_from(self) -> Option<FocusHandle> {
        self.came_from
    }
}

pub fn open(
    source: CopySource,
    favorite: bool,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let focus = cx.focus_handle();
    let came_from = window.focused(cx);
    window.focus(&focus, cx);
    window.prevent_default();
    cx.update_global::<EmojiStore, _>(|store, _| {
        store.menu = Some(EmojiMenu {
            source,
            favorite,
            position,
            focus,
            came_from,
        })
    });
    window.refresh();
}

fn close(window: &mut Window, cx: &mut App) {
    let menu = cx.update_global::<EmojiStore, _>(|store, _| store.menu.take());
    if let Some(menu) = menu
        && menu.focus.is_focused(window)
        && let Some(before) = menu.came_from
    {
        window.focus(&before, cx);
    }
    window.refresh();
}

pub fn render(cx: &App) -> Option<AnyElement> {
    let store = cx.global::<EmojiStore>();
    let menu = store.menu.as_ref()?;
    let row = |id: &'static str, icon: Icon, label: &'static str| {
        menu_row(id, false, theme::TEXT_SECONDARY)
            .child(icon)
            .child(div().flex_1().min_w_0().child(label))
    };
    let copied = menu.source.clone();
    let custom = menu.source.emoji.media.is_some();
    let favorite = menu.favorite.then(|| {
        let emoji = menu.source.emoji.clone();
        let on = !store.settings().is_favorite(&emoji);
        let (icon, label) = if on {
            (icons::STAR_OUTLINE, "Add to favorites")
        } else {
            (icons::STAR, "Remove from favorites")
        };
        row("emoji-menu-favorite", icon, label).on_click(move |_, window, cx| {
            let emoji = emoji.clone();
            cx.global::<EmojiStore>()
                .command(EmojiCommand::SetFavorite { emoji, on });
            close(window, cx);
        })
    });
    let panel = popover("emoji-menu")
        .w(px(WIDTH))
        .p(px(PADDING))
        .track_focus(&menu.focus)
        .key_context(CONTEXT)
        .on_action(|_: &CloseEmojiMenu, window, cx| close(window, cx))
        .on_mouse_down_out(|_, window, cx| close(window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(favorite)
        .when(custom, |this| {
            this.child(
                row("emoji-menu-copy", icons::IMAGE_PLUS, "Copy to pack")
                    .on_click(move |_, window, cx| copy::open(copied.clone(), window, cx)),
            )
        });
    Some(
        deferred(
            anchored()
                .position(menu.position)
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(panel),
        )
        .with_priority(LAYER)
        .into_any_element(),
    )
}
