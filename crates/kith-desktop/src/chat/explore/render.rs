use crate::zoom::px;
use gpui::{AnyElement, Context, FontWeight, SharedString, div, list, prelude::*, rgb};

use crate::{
    icons::{self, Icon},
    theme,
    ui::{ButtonKind, button, switch, tooltip},
};

use super::{ChatView, Explore, ExploreRow, Status};

const PADDING: f32 = 16.0;
const GAP: f32 = 8.0;
const CONTENT_WIDTH: f32 = 760.0;
const SERVER_WIDTH: f32 = 260.0;
const AVATAR_SIZE: f32 = 40.0;
const ROW_PADDING: f32 = 10.0;
const TOPIC_LINES: usize = 2;
const BUTTON_PADDING_X: f32 = 10.0;
const CATEGORY_PADDING_TOP: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Results,
    Preview,
}

impl ChatView {
    pub fn render_explore(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let explore = self.explore.as_ref()?;
        let body = match &explore.preview {
            Some(preview) => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(GAP))
                .child(self.render_preview_header(explore, cx))
                .when(!preview.rows.is_empty(), |this| {
                    this.child(
                        list(
                            preview.list.clone(),
                            cx.processor(|this, index, _, cx| {
                                render_entry(this, Source::Preview, index, cx)
                            }),
                        )
                        .flex_1(),
                    )
                })
                .children(status_line(
                    &preview.status,
                    preview.rows.is_empty(),
                    "This space has no rooms you can see.",
                ))
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(GAP))
                .child(render_controls(explore, cx))
                .children(self.render_networks(cx))
                .when(!explore.rows.is_empty(), |this| {
                    this.child(
                        list(
                            explore.list.clone(),
                            cx.processor(|this, index, _, cx| {
                                render_entry(this, Source::Results, index, cx)
                            }),
                        )
                        .flex_1(),
                    )
                })
                .children(status_line(
                    &explore.status,
                    explore.rows.is_empty() && explore.networks.directory().is_none(),
                    "No public rooms or spaces match.",
                ))
                .into_any_element(),
        };
        Some(
            div()
                .id("explore")
                .track_focus(&explore.focus)
                .flex()
                .justify_center()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .h_full()
                        .w(px(CONTENT_WIDTH))
                        .max_w_full()
                        .gap(px(GAP))
                        .pt(px(PADDING))
                        .px(px(PADDING))
                        .child(body),
                )
                .into_any_element(),
        )
    }

    fn render_preview_header(&self, explore: &Explore, cx: &mut Context<Self>) -> AnyElement {
        let preview = explore.preview.as_ref().expect("preview is open");
        let space = &preview.space;
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .pb(px(GAP))
            .child(
                div()
                    .id("explore-back")
                    .flex()
                    .items_center()
                    .gap(px(GAP / 2.0))
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .cursor_pointer()
                    .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
                    .on_click(cx.listener(|this, _, window, cx| this.close_preview(window, cx)))
                    .child(icons::CHEVRON_LEFT)
                    .child("All results"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ROW_PADDING))
                    .px(px(ROW_PADDING))
                    .child(self.avatars.render(&space.avatar, AVATAR_SIZE))
                    .child(row_text(space))
                    .child(self.join_control(space, "explore-join-space", "Join space", cx)),
            )
            .into_any_element()
    }

    fn join_control(
        &self,
        row: &ExploreRow,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if row.joined {
            return state_label(icons::CHECK, "Joined");
        }
        if self.joining().contains(&row.address) {
            return state_label(icons::CLOCK, "Joining");
        }
        let address = row.address.clone();
        button(id.into(), label, ButtonKind::Plain)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.explore_join(address.clone(), cx);
            }))
            .into_any_element()
    }
}

fn render_controls(explore: &Explore, cx: &mut Context<ChatView>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(div().flex_1().min_w_0().child(explore.query.clone()))
        .child(
            div()
                .flex_none()
                .w(px(SERVER_WIDTH))
                .child(explore.server.clone()),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(GAP))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child("Spaces only")
                .child(
                    switch("explore-spaces-only", explore.spaces_only)
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_spaces_only(cx))),
                ),
        )
        .into_any_element()
}

fn render_entry(
    view: &mut ChatView,
    source: Source,
    index: usize,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let Some(explore) = view.explore.as_ref() else {
        return div().into_any_element();
    };
    let rows = match (source, &explore.preview) {
        (Source::Preview, Some(preview)) => &preview.rows,
        (Source::Results, _) => &explore.rows,
        (Source::Preview, None) => return div().into_any_element(),
    };
    let Some(row) = rows.get(index) else {
        return div().into_any_element();
    };
    if source == Source::Preview && row.is_space {
        return div()
            .pt(px(CATEGORY_PADDING_TOP))
            .pb(px(GAP / 2.0))
            .text_size(px(theme::LABEL_TEXT_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::TEXT_SECONDARY))
            .child(row.name.clone())
            .into_any_element();
    }
    let opens_preview = source == Source::Results && row.is_space;
    let label = if row.is_space { "Join space" } else { "Join" };
    let control = view.join_control(row, ("explore-join", index), label, cx);
    div()
        .id(("explore-row", index))
        .w_full()
        .flex()
        .items_center()
        .gap(px(ROW_PADDING))
        .p(px(ROW_PADDING))
        .rounded(px(theme::RADIUS))
        .when(opens_preview, |this| {
            this.cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SURFACE)))
                .tooltip(tooltip("See the rooms of this space"))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.preview_space(index, window, cx)),
                )
        })
        .child(view.avatars.render(&row.avatar, AVATAR_SIZE))
        .child(row_text(row))
        .when(opens_preview, |this| {
            this.child(
                div()
                    .flex_none()
                    .text_color(rgb(theme::DIM))
                    .child(icons::CHEVRON_RIGHT),
            )
        })
        .child(control)
        .into_any_element()
}

fn row_text(row: &ExploreRow) -> AnyElement {
    let kind: SharedString = if row.is_space {
        format!("Space, {}", row.members).into()
    } else {
        row.members.clone()
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(GAP / 4.0))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(GAP))
                .child(
                    div()
                        .flex_none()
                        .max_w_2_3()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_BRIGHT))
                        .child(row.name.clone()),
                )
                .children(row.alias.clone().map(|alias| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme::SMALL_TEXT_SIZE))
                        .pb(theme::lift(theme::SMALL_TEXT_SIZE))
                        .text_color(rgb(theme::MUTED))
                        .child(alias)
                })),
        )
        .children(row.topic.clone().map(|topic| {
            div()
                .whitespace_normal()
                .line_clamp(TOPIC_LINES)
                .text_ellipsis()
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(topic)
        }))
        .child(
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(kind),
        )
        .into_any_element()
}

fn state_label(icon: Icon, label: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP / 2.0))
        .px(px(BUTTON_PADDING_X))
        .text_color(rgb(theme::DIM))
        .child(icon)
        .child(label)
        .into_any_element()
}

fn status_line(status: &Status, empty: bool, empty_text: &'static str) -> Option<AnyElement> {
    let (text, color): (SharedString, u32) = match status {
        Status::Loading => ("Loading".into(), theme::MUTED),
        Status::Failed(message) => (message.clone(), theme::ERROR),
        Status::Ready if empty => (empty_text.into(), theme::MUTED),
        Status::Ready => return None,
    };
    Some(
        div()
            .w_full()
            .whitespace_normal()
            .text_color(rgb(color))
            .child(text)
            .into_any_element(),
    )
}
