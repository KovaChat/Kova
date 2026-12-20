use crate::zoom::px;
use gpui::{AnyElement, App, ClipboardItem, Pixels, TextLayout, div, prelude::*, relative, rgb};

use crate::{icons, theme, ui::icon_button};

use super::{
    RenderedBlock,
    render::{BLOCK_PADDING, CODE_TOP, CODE_WIDTH, Reader, draw_passage},
};

const GROUP: &str = "code";
const CODE_BOTTOM: f32 = 1.0;
const CODE_PADDING_X: f32 = 10.0;
const CODE_TEXT_SIZE: f32 = 12.5;
const CODE_LINE_HEIGHT: f32 = 1.5;
const FOLD_GAP: f32 = 4.0;
const SHOW_LESS: &str = "Show less";

pub fn render_code(
    block: &RenderedBlock,
    index: usize,
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> AnyElement {
    let open = reader
        .unfolded
        .is_some_and(|unfolded| unfolded.contains(&index));
    let shown = match &block.folded {
        Some(folded) if !open => &folded.passage,
        _ => &block.passage,
    };
    let (text, layout) = draw_passage(shown, ("block", index), emoticon_size, reader, cx);
    let code = block.passage.text.clone();
    let copy = icon_button(("copy-code", index), icons::COPY, "Copy code")
        .tab_index(0)
        .absolute()
        .bottom_0()
        .right_0()
        .bg(rgb(theme::SURFACE))
        .opacity(0.0)
        .group_hover(GROUP, |style| style.opacity(1.0))
        .focus_visible(|style| style.opacity(1.0).text_color(rgb(theme::TEXT_BRIGHT)))
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
        });
    let fold = block.folded.as_ref().map(|folded| {
        let (icon, label) = if open {
            (icons::CHEVRON_UP, SHOW_LESS.into())
        } else {
            (icons::CHEVRON_DOWN, folded.label.clone())
        };
        let (view, id, row, end) = (
            reader.view.clone(),
            reader.id.clone(),
            reader.row,
            folded.end,
        );
        let layout = layout.filter(|_| open);
        div()
            .id(("fold-code", index))
            .tab_index(0)
            .flex()
            .items_center()
            .gap(px(FOLD_GAP))
            .pt(px(FOLD_GAP))
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::TEXT_SECONDARY))
            .cursor_pointer()
            .hover(|style| style.text_color(rgb(theme::TEXT_BRIGHT)))
            .focus_visible(|style| style.text_color(rgb(theme::TEXT_BRIGHT)).underline())
            .on_click(move |_, window, cx| {
                let hidden = layout.as_ref().and_then(|layout| height_after(layout, end));
                let _ = view.update(cx, |view, cx| {
                    view.toggle_code(
                        row,
                        id.clone(),
                        index,
                        hidden.unwrap_or_default(),
                        window,
                        cx,
                    )
                });
            })
            .child(div().text_decoration_none().child(icon))
            .child(label)
    });
    div()
        .group(GROUP)
        .relative()
        .w_full()
        .max_w(px(CODE_WIDTH))
        .mt(px(CODE_TOP))
        .mb(px(CODE_BOTTOM))
        .px(px(CODE_PADDING_X))
        .py(px(BLOCK_PADDING))
        .rounded(px(theme::RADIUS))
        .bg(rgb(theme::SURFACE))
        .children(block.language.clone().map(|language| {
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(rgb(theme::MUTED))
                .child(language)
        }))
        .child(
            div()
                .font_family(theme::CODE_FONT)
                .text_size(px(CODE_TEXT_SIZE))
                .line_height(relative(CODE_LINE_HEIGHT))
                .child(text),
        )
        .children(fold)
        .child(copy)
        .into_any_element()
}

fn height_after(layout: &TextLayout, index: usize) -> Option<Pixels> {
    let last_shown = layout.position_for_index(index)?.y + layout.line_height();
    Some(layout.bounds().bottom() - last_shown)
}
