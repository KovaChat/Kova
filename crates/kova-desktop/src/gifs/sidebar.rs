use std::sync::Arc;

use crate::zoom::px;
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, prelude::*, rgb};
use kova_core::GifCommand;

use crate::{
    icons,
    settings::{GifSettings, Settings},
    theme,
    ui::{icon_button, section_label, tooltip},
};

use super::{GifBrowser, VIEWS, View};

const WIDTH: f32 = 236.0;
const PADDING: f32 = 12.0;
const SECTION_GAP: f32 = 10.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_GAP: f32 = 4.0;
const ROW_HEIGHT: f32 = 30.0;
const ICON_GAP: f32 = 8.0;

fn row(id: impl Into<gpui::ElementId>, active: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(ICON_GAP))
        .px(px(ROW_PADDING_X))
        .flex_none()
        .h(px(ROW_HEIGHT))
        .rounded(px(theme::RADIUS))
        .cursor_pointer()
        .map(|row| {
            if active {
                row.bg(rgb(theme::SELECTED))
                    .text_color(rgb(theme::TEXT_BRIGHT))
            } else {
                row.text_color(rgb(theme::TEXT_SECONDARY))
                    .hover(|style| style.bg(rgb(theme::FIELD)))
            }
        })
}

fn count(value: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(rgb(theme::MUTED))
        .child(value.into())
}

fn title(text: &'static str) -> impl IntoElement {
    section_label().flex_1().px(px(ROW_PADDING_X)).child(text)
}

impl GifBrowser {
    pub(super) fn render_sidebar(&mut self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .p(px(PADDING))
            .gap(px(SECTION_GAP))
            .when(!compact, |this| {
                this.w(px(WIDTH))
                    .bg(rgb(theme::SURFACE))
                    .border_r_1()
                    .border_color(rgb(theme::LINE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .children(VIEWS.map(|view| self.view_row(view, cx))),
                    )
            })
            .child(self.render_tags(cx))
            .children(self.render_import_hint(cx))
            .into_any_element()
    }

    fn view_row(&self, view: View, cx: &mut Context<Self>) -> AnyElement {
        let total = match view {
            View::Favorites => Some(self.library.favorites().len()),
            View::Recent => Some(self.library.recent.len()),
            View::Klipy => None,
        };
        row(SharedString::from(view.label()), self.view == view)
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.set_view(view, window, cx)
                }),
            )
            .child(div().flex_1().child(view.label()))
            .children(total.map(|total| count(total.to_string())))
            .into_any_element()
    }

    fn render_tags(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let editing = self.tag_editor.as_ref().map(|editor| editor.tag.clone());
        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.library.tags.len() + 2);
        for (index, tag) in self.library.tags.iter().enumerate() {
            if editing.as_ref() == Some(&Some(tag.clone())) {
                rows.push(self.render_tag_editor());
                continue;
            }
            rows.push(self.tag_row(index, tag.clone(), cx));
        }
        if !self.library.tags.is_empty() {
            rows.push(
                row("gif-untagged", self.untagged)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.untagged = !this.untagged;
                        this.active_tag = None;
                        this.filter_favorites(window, cx);
                    }))
                    .child(div().flex_1().italic().child("Untagged"))
                    .child(count(self.tag_counts.1.to_string()))
                    .into_any_element(),
            );
        } else if editing.is_none() {
            rows.push(
                div()
                    .px(px(ROW_PADDING_X))
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::MUTED))
                    .child("Right-click a GIF to tag it.")
                    .into_any_element(),
            );
        }
        if editing == Some(None) {
            rows.push(self.render_tag_editor());
        }
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .pb(px(ROW_GAP))
                    .child(title("Tags"))
                    .child(icon_button("gif-new-tag", icons::ADD, "New tag").on_click(
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.edit_tag(None, window, cx)
                        }),
                    )),
            )
            .child(
                div()
                    .id("gif-tags")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows),
            )
            .into_any_element()
    }

    fn tag_row(&self, index: usize, tag: Arc<str>, cx: &mut Context<Self>) -> AnyElement {
        let active = self.active_tag.as_ref() == Some(&tag);
        let armed = self.armed_delete.as_ref() == Some(&tag);
        let total = self.tag_counts.0.get(index).copied().unwrap_or(0);
        let hidden = u16::try_from(index).is_ok_and(|tag| self.library.is_hidden(tag));
        let (filter, rename, delete, hide) = (tag.clone(), tag.clone(), tag.clone(), tag.clone());
        row(("gif-tag", index), active)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.untagged = false;
                this.active_tag = (!active).then(|| filter.clone());
                this.filter_favorites(window, cx);
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(tag)),
            )
            .child(if armed {
                div()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(rgb(theme::ERROR))
                    .child("Delete?")
                    .into_any_element()
            } else {
                count(total.to_string()).into_any_element()
            })
            .child(
                div()
                    .id(("gif-tag-hide", index))
                    .text_color(rgb(if hidden { theme::TEXT } else { theme::DIM }))
                    .hover(|style| style.text_color(rgb(theme::TEXT)))
                    .tooltip(tooltip(if hidden {
                        "Hidden until you pick this tag. Click to always show."
                    } else {
                        "Click to hide these GIFs until you pick this tag"
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.client.gifs(GifCommand::SetTagHidden {
                            tag: hide.clone(),
                            hidden: !hidden,
                        });
                    }))
                    .child(if hidden { icons::EYE_OFF } else { icons::EYE }),
            )
            .child(
                div()
                    .id(("gif-tag-rename", index))
                    .text_color(rgb(theme::DIM))
                    .hover(|style| style.text_color(rgb(theme::TEXT)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.edit_tag(Some(rename.clone()), window, cx);
                    }))
                    .child(icons::EDIT),
            )
            .child(
                div()
                    .id(("gif-tag-delete", index))
                    .text_color(rgb(if armed { theme::ERROR } else { theme::DIM }))
                    .hover(|style| style.text_color(rgb(theme::ERROR)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if this.armed_delete.as_ref() == Some(&delete) {
                            this.armed_delete = None;
                            this.client.gifs(GifCommand::DeleteTag(delete.clone()));
                        } else {
                            this.armed_delete = Some(delete.clone());
                        }
                        cx.notify();
                    }))
                    .child(icons::DELETE),
            )
            .into_any_element()
    }

    fn render_import_hint(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if cx.global::<Settings>().hide_gif_import || !self.library.favorites().is_empty() {
            return None;
        }
        Some(
            row("gif-import", false)
                .on_click(|_: &ClickEvent, window, cx| {
                    window.dispatch_action(Box::new(GifSettings), cx)
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child("Import from Discord"),
                )
                .child(
                    div()
                        .id("gif-import-hide")
                        .text_color(rgb(theme::DIM))
                        .hover(|style| style.text_color(rgb(theme::TEXT)))
                        .tooltip(tooltip("Hide. You find it in Settings, GIFs."))
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            let mut settings = cx.global::<Settings>().clone();
                            settings.hide_gif_import = true;
                            if let Err(error) = settings.save() {
                                crate::toast::report(
                                    format!("Couldn't save settings: {error}"),
                                    cx,
                                );
                            }
                            cx.set_global(settings);
                            cx.notify();
                        }))
                        .child(icons::CLOSE),
                )
                .into_any_element(),
        )
    }

    fn filter_favorites(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        if self.view == View::Klipy {
            self.set_view(View::Favorites, window, cx);
        } else {
            self.refilter(true, cx);
            self.focus_search(window, cx);
        }
    }
}
