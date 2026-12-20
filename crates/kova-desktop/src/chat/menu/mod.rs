mod actions;
mod category;
mod member;
mod message;
mod notifications;
mod previews;
mod room;
mod sound;
mod space;
mod voice;

use crate::zoom::px;
use gpui::{
    AnyElement, App, Context, KeyBinding, Pixels, Point, SharedString, Window, actions, anchored,
    deferred, div, prelude::*, rgb,
};
use kova_core::MessageId;

use crate::{
    emoji::{CopySource, EmojiStore, render_emoji},
    icons::{self, Icon},
    motion, theme,
    ui::{divider, menu_row, popover, tooltip},
};

use super::ChatView;

pub use actions::{Confirm, ConfirmAction, MenuAction};
pub use notifications::notification_entry;
use voice::VolumeEntry;

const CONTEXT: &str = "ContextMenu";
const WIDTH: f32 = 240.0;
const PADDING: f32 = 6.0;
const ICON_SIZE: f32 = 18.0;
const DISABLED_OPACITY: f32 = 0.45;
const WINDOW_MARGIN: f32 = 8.0;
const LAYER: usize = 2;
const REACTION_SIZE: f32 = 20.0;

actions!(menu, [SelectPrevious, SelectNext, Choose, Dismiss]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, Some(CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(CONTEXT)),
        KeyBinding::new("enter", Choose, Some(CONTEXT)),
        KeyBinding::new("escape", Dismiss, Some(CONTEXT)),
    ]);
}

pub enum Entry {
    Item(Item),
    Separator,
    Reactions(MessageId),
    Volume(VolumeEntry),
}

pub struct Item {
    icon: Icon,
    label: SharedString,
    action: MenuAction,
    danger: bool,
    enabled: bool,
    checked: bool,
}

impl Item {
    pub fn new(icon: Icon, label: impl Into<SharedString>, action: MenuAction) -> Self {
        Self {
            icon,
            label: label.into(),
            action,
            danger: false,
            enabled: true,
            checked: false,
        }
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

pub struct ContextMenu {
    position: Point<Pixels>,
    entries: Vec<Entry>,
    selected: Option<usize>,
}

fn without_loose_separators(entries: Vec<Entry>) -> Vec<Entry> {
    let mut kept: Vec<Entry> = Vec::with_capacity(entries.len());
    for entry in entries {
        let loose = matches!(entry, Entry::Separator)
            && kept
                .last()
                .is_none_or(|last| matches!(last, Entry::Separator));
        if !loose {
            kept.push(entry);
        }
    }
    if matches!(kept.last(), Some(Entry::Separator)) {
        kept.pop();
    }
    kept
}

fn is_choosable(entry: &Entry) -> bool {
    matches!(entry, Entry::Item(item) if item.enabled)
}

fn step(entries: &[Entry], selected: Option<usize>, forward: bool) -> Option<usize> {
    let count = entries.len();
    let start = selected.unwrap_or(if forward { count - 1 } else { 0 });
    (1..=count)
        .map(|offset| {
            if forward {
                (start + offset) % count
            } else {
                (start + count - offset % count) % count
            }
        })
        .find(|index| is_choosable(&entries[*index]))
}

impl ChatView {
    pub fn point_at(&mut self, source: CopySource) {
        self.pointed = Some(source);
    }

    pub fn open_menu(
        &mut self,
        position: Point<Pixels>,
        entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entries = without_loose_separators(entries);
        if entries.is_empty() {
            return;
        }
        self.menu = Some(ContextMenu {
            position,
            entries,
            selected: None,
        });
        self.refocus_composer = false;
        window.prevent_default();
        window.focus(&self.menu_focus, cx);
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            self.refocus_composer = true;
            cx.notify();
        }
    }

    fn select(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.menu
            && !menu.entries.is_empty()
        {
            menu.selected = step(&menu.entries, menu.selected, forward);
            cx.notify();
        }
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut menu) = self.menu.take() else {
            return;
        };
        cx.notify();
        if index < menu.entries.len()
            && let Entry::Item(item) = menu.entries.swap_remove(index)
            && item.enabled
        {
            self.run_menu_action(item.action, window, cx);
        }
        self.refocus_composer = self.menu.is_none() && self.menu_focus.is_focused(window);
    }

    pub fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let rows: Vec<AnyElement> = menu
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| render_entry(entry, index, menu.selected == Some(index), cx))
            .collect();
        let panel = popover("context-menu")
            .track_focus(&self.menu_focus)
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.select(false, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select(true, cx)))
            .on_action(cx.listener(|this, _: &Choose, window, cx| {
                if let Some(index) = this.menu.as_ref().and_then(|menu| menu.selected) {
                    this.choose(index, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.close_menu(cx)))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .w(px(WIDTH))
            .max_h(self.window_height() - px(2.0 * WINDOW_MARGIN))
            .overflow_y_scroll()
            .p(px(PADDING))
            .children(rows);
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(motion::appear(panel, "menu-appears", cx)),
            )
            .with_priority(LAYER)
            .into_any_element(),
        )
    }
}

fn render_entry(
    entry: &Entry,
    index: usize,
    selected: bool,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    match entry {
        Entry::Separator => divider().into_any_element(),
        Entry::Volume(volume) => volume.render(index, cx),
        Entry::Reactions(id) => {
            let more = id.clone();
            let quick = cx.global::<EmojiStore>().settings().quick_reactions.clone();
            let buttons: Vec<AnyElement> = quick
                .into_iter()
                .enumerate()
                .map(|(button, emoji)| {
                    let id = id.clone();
                    let label = emoji
                        .shortcode
                        .as_ref()
                        .map_or_else(|| emoji.key.to_string(), |code| format!(":{code}:"));
                    div()
                        .id(("menu-reaction", button))
                        .flex()
                        .flex_1()
                        .justify_center()
                        .py(px(PADDING))
                        .rounded(px(theme::RADIUS))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme::SELECTED)))
                        .tooltip(tooltip(label))
                        .child(render_emoji(&emoji, REACTION_SIZE, cx))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.close_menu(cx);
                            this.run_menu_action(
                                MenuAction::React(id.clone(), emoji.clone()),
                                window,
                                cx,
                            );
                        }))
                        .into_any_element()
                })
                .collect();
            div()
                .flex()
                .pb(px(PADDING))
                .children(buttons)
                .child(
                    div()
                        .id("menu-reaction-more")
                        .flex()
                        .flex_1()
                        .justify_center()
                        .py(px(PADDING))
                        .cursor_pointer()
                        .text_color(rgb(theme::TEXT_SECONDARY))
                        .hover(|style| style.bg(rgb(theme::FIELD)))
                        .tooltip(tooltip("More reactions"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let position = this.menu.as_ref().map(|menu| menu.position);
                            this.close_menu(cx);
                            if let Some(position) = position {
                                this.open_reaction_picker_for(more.clone(), position, window, cx);
                            }
                        }))
                        .child(icons::EMOJI),
                )
                .into_any_element()
        }
        Entry::Item(item) => {
            let color = if item.danger {
                theme::ERROR
            } else {
                theme::TEXT_SECONDARY
            };
            menu_row(("menu-item", index), selected && item.enabled, color)
                .when(!item.enabled, |this| {
                    this.opacity(DISABLED_OPACITY).cursor_default()
                })
                .when(item.enabled, |this| {
                    this.on_click(
                        cx.listener(move |this, _, window, cx| this.choose(index, window, cx)),
                    )
                })
                .child(item.icon.size(ICON_SIZE))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(item.label.clone()),
                )
                .when(item.checked, |this| this.child(icons::CHECK))
                .into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(enabled: bool) -> Entry {
        Entry::Item(Item::new(icons::CLOSE, "", MenuAction::LeaveVoice).enabled(enabled))
    }

    #[test]
    fn hidden_entries_leave_no_loose_separators() {
        let entries = vec![
            Entry::Separator,
            item(true),
            Entry::Separator,
            Entry::Separator,
            item(true),
            Entry::Separator,
        ];
        let kept = without_loose_separators(entries);
        assert_eq!(kept.len(), 3);
        assert!(matches!(kept[1], Entry::Separator));
    }

    #[test]
    fn keyboard_selection_skips_separators_and_disabled_items_and_wraps() {
        let entries = [item(true), Entry::Separator, item(false), item(true)];
        assert_eq!(step(&entries, None, true), Some(0));
        assert_eq!(step(&entries, Some(0), true), Some(3));
        assert_eq!(step(&entries, Some(3), true), Some(0));
        assert_eq!(step(&entries, None, false), Some(3));
        assert_eq!(step(&entries, Some(3), false), Some(0));
        assert_eq!(step(&[Entry::Separator], None, true), None);
    }
}
