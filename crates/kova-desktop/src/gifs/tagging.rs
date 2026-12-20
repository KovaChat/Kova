use std::sync::Arc;

use crate::zoom::px;
use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable, MouseButton, Pixels, Point, SharedString,
    Subscription, Window, anchored, deferred, div, prelude::*, rgb,
};
use kova_core::{Gif, GifCommand};

use crate::{
    icons,
    input::{Submitted, TextInput},
    theme,
    ui::{check_box, divider, menu_row, popover, section_label},
};

use super::GifBrowser;

const WIDTH: f32 = 260.0;
const LIST_HEIGHT: f32 = 240.0;
const PADDING: f32 = 8.0;
const GAP: f32 = 4.0;
const WINDOW_MARGIN: f32 = 8.0;
const ROW_PADDING_Y: f32 = 4.0;

pub struct Tagging {
    position: Point<Pixels>,
    targets: Vec<Gif>,
    input: Entity<TextInput>,
    _subscriptions: [Subscription; 2],
}

pub struct TagEditor {
    pub tag: Option<Arc<str>>,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl GifBrowser {
    pub(super) fn open_tagging(
        &mut self,
        targets: Vec<Gif>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let input = cx.new(|cx| TextInput::new("Find or create a tag", false, cx));
        let submit = cx.subscribe_in(&input, window, |this, _, _: &Submitted, window, cx| {
            this.submit_tagging(window, cx)
        });
        let changed = cx.observe(&input, |_, _, cx| cx.notify());
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        self.tag_editor = None;
        self.tagging = Some(Tagging {
            position,
            targets,
            input,
            _subscriptions: [submit, changed],
        });
        cx.notify();
    }

    pub(super) fn tag_from_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(gif) = self.items.get(index).cloned() else {
            return;
        };
        self.focused = Some(index);
        let targets = match &self.selection {
            Some(selection) if selection.contains_key(&gif.url) => {
                selection.values().cloned().collect()
            }
            _ => vec![gif],
        };
        self.open_tagging(targets, position, window, cx);
    }

    pub(super) fn edit_tag(
        &mut self,
        tag: Option<Arc<str>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placeholder = if tag.is_some() { "Tag name" } else { "New tag" };
        let input = cx.new(|cx| TextInput::new(placeholder, false, cx));
        if let Some(tag) = &tag {
            input.update(cx, |input, cx| input.set_text(tag, window, cx));
        }
        let subscription = cx.subscribe_in(&input, window, |this, _, _: &Submitted, window, cx| {
            this.submit_tag_editor(window, cx)
        });
        let focus = input.focus_handle(cx);
        window.focus(&focus, cx);
        self.armed_delete = None;
        self.tagging = None;
        self.tag_editor = Some(TagEditor {
            tag,
            input,
            _subscription: subscription,
        });
        cx.notify();
    }

    pub(super) fn render_tag_editor(&self) -> AnyElement {
        div()
            .py(px(ROW_PADDING_Y))
            .children(self.tag_editor.as_ref().map(|editor| editor.input.clone()))
            .into_any_element()
    }

    pub(super) fn render_tagging(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tagging = self.tagging.as_ref()?;
        let filter = tagging.input.read(cx).text().trim().to_lowercase();
        let title: SharedString = match tagging.targets.len() {
            1 => "Tags".into(),
            count => format!("Tags of {count} GIFs").into(),
        };
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, tag) in self.library.tags.iter().enumerate() {
            if !filter.is_empty() && !tag.to_lowercase().contains(&filter) {
                continue;
            }
            let tagged = tagging
                .targets
                .iter()
                .filter(|gif| self.library.tags_of(&gif.url).contains(&(index as u16)))
                .count();
            let all = tagged == tagging.targets.len();
            rows.push(
                menu_row(("gif-tagging", index), false, theme::TEXT_SECONDARY)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_target_tag(index);
                        cx.notify();
                    }))
                    .child(check_box(all))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(tag.clone())),
                    )
                    .when(tagged > 0 && !all, |row| {
                        row.child(
                            div()
                                .text_size(px(theme::SMALL_TEXT_SIZE))
                                .text_color(rgb(theme::MUTED))
                                .child("Some"),
                        )
                    })
                    .into_any_element(),
            );
        }
        if !filter.is_empty() && self.library.find_tag(&filter).is_none() {
            rows.push(
                menu_row("gif-tagging-create", false, theme::TEXT)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.submit_tagging(window, cx)
                    }))
                    .child(SharedString::from(format!(
                        "Create \"{}\"",
                        tagging.input.read(cx).text().trim()
                    )))
                    .into_any_element(),
            );
        }
        let favorite = tagging
            .targets
            .iter()
            .all(|gif| self.library.favorite(&gif.url).is_some());
        let (icon, label) = if favorite {
            (icons::STAR, "Remove from favorites")
        } else {
            (icons::STAR_OUTLINE, "Add to favorites")
        };
        let star = menu_row("gif-menu-favorite", false, theme::TEXT_SECONDARY)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if let Some(tagging) = this.tagging.take() {
                    this.client.gifs(GifCommand::SetFavorite {
                        gifs: tagging.targets,
                        favorite: !favorite,
                    });
                }
                this.focus_search(window, cx);
                cx.notify();
            }))
            .child(icon)
            .child(label);
        let menu = popover("gif-tagging")
            .w(px(WIDTH))
            .p(px(PADDING))
            .gap(px(GAP))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.tagging = None;
                this.focus_search(window, cx);
                cx.notify();
            }))
            .child(star)
            .child(divider())
            .child(section_label().px(px(PADDING)).child(title))
            .child(tagging.input.clone())
            .child(
                div()
                    .id("gif-tagging-list")
                    .flex()
                    .flex_col()
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows),
            );
        Some(
            deferred(
                anchored()
                    .position(tagging.position)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(menu),
            )
            .into_any_element(),
        )
    }

    fn submit_tagging(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tagging) = &self.tagging else {
            return;
        };
        let name = tagging.input.read(cx).text().trim().to_string();
        if name.is_empty() {
            return;
        }
        match self.library.find_tag(&name) {
            Some(tag) => self.toggle_target_tag(usize::from(tag)),
            None => self.client.gifs(GifCommand::CreateTag {
                name,
                gifs: tagging.targets.clone(),
            }),
        }
        if let Some(tagging) = &self.tagging {
            tagging
                .input
                .update(cx, |input, cx| input.clear(window, cx));
        }
    }

    fn toggle_target_tag(&mut self, index: usize) {
        let (Some(tagging), Some(tag)) = (&self.tagging, self.library.tags.get(index)) else {
            return;
        };
        let everywhere = tagging
            .targets
            .iter()
            .all(|gif| self.library.tags_of(&gif.url).contains(&(index as u16)));
        self.client.gifs(GifCommand::SetTag {
            tag: tag.clone(),
            gifs: tagging.targets.clone(),
            enabled: !everywhere,
        });
    }

    fn submit_tag_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.tag_editor.take() else {
            return;
        };
        let name = editor.input.read(cx).text().trim().to_string();
        if !name.is_empty() {
            match editor.tag {
                Some(tag) => {
                    if self.active_tag.as_ref() == Some(&tag) {
                        self.active_tag = Some(name.as_str().into());
                    }
                    self.client.gifs(GifCommand::RenameTag { tag, name });
                }
                None => self.client.gifs(GifCommand::CreateTag {
                    name,
                    gifs: Vec::new(),
                }),
            }
        }
        self.focus_search(window, cx);
        cx.notify();
    }
}
