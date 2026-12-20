use std::{ops::Range, sync::Arc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, FontWeight, HighlightStyle, InteractiveText, MouseButton, StyledText,
    TextLayout, WeakEntity, Window, div, prelude::*, rgb,
};
use kith_core::{BlockKind, Emoji, MessageId};
use rustc_hash::FxHashSet;

use crate::{
    chat::{ChatView, selection::Cursor},
    emoji::{CopySource, render_image},
    icons,
    settings::Settings,
    theme,
    ui::{pressed_left, tooltip},
};

use super::{
    Part, RenderedBlock, RenderedText, Table,
    code::render_code,
    passage::{Passage, Piece},
};

const QUOTE_BAR: f32 = 2.0;
pub(super) const BLOCK_PADDING: f32 = 8.0;
pub(super) const CODE_WIDTH: f32 = 800.0;
pub(super) const CODE_TOP: f32 = 5.0;
const INLINE_SCALE: f32 = 1.6;
const JUMBO_SIZE: f32 = 48.0;
const JUMBO_TEXT_SIZE: f32 = 40.0;
const HEADING_SIZES: [f32; 3] = [20.0, 18.0, 16.0];
const HEADING_GAP: f32 = 4.0;
const LIST_INDENT: f32 = 20.0;
const MARKER_WIDTH: f32 = 16.0;
const TASK_TOP: f32 = 2.0;
const RULE_GAP: f32 = 8.0;
const CELL_PADDING_X: f32 = 10.0;
const CELL_PADDING_Y: f32 = 5.0;

pub struct Reader<'a> {
    pub view: WeakEntity<ChatView>,
    pub id: &'a MessageId,
    pub row: usize,
    pub revealed: Option<&'a FxHashSet<usize>>,
    pub unfolded: Option<&'a FxHashSet<usize>>,
    pub cursor: Cursor<'a>,
}

impl Reader<'_> {
    fn hides(&self, secret: Option<usize>) -> Option<usize> {
        secret.filter(|secret| {
            !self
                .revealed
                .is_some_and(|revealed| revealed.contains(secret))
        })
    }

    fn click(&self) -> impl Fn(&Click, &mut Window, &mut App) + 'static + use<> {
        let (view, id) = (self.view.clone(), self.id.clone());
        move |click, window, cx| {
            let _ = view.update(cx, |view, cx| match click {
                _ if view.selection.is_set() => {}
                Click::Reveal(secret) => view.reveal(id.clone(), *secret, cx),
                Click::Link(url) => view.open_link(url, window, cx),
            });
        }
    }
}

enum Click {
    Reveal(usize),
    Link(Arc<str>),
}

pub fn render(text: &RenderedText, color: u32, reader: &Reader, cx: &App) -> AnyElement {
    let emoticon_size = if text.jumbo {
        JUMBO_SIZE
    } else {
        cx.global::<Settings>().text_size * INLINE_SCALE
    };
    div()
        .flex()
        .flex_col()
        .text_color(rgb(color))
        .when(text.jumbo, |this| {
            this.text_size(px(JUMBO_TEXT_SIZE))
                .line_height(px(JUMBO_SIZE))
        })
        .children(
            text.parts
                .iter()
                .enumerate()
                .map(|(index, part)| match part {
                    Part::Block(block) => render_block(block, index, emoticon_size, reader, cx),
                    Part::Table(table) => render_table(table, index, emoticon_size, reader, cx),
                }),
        )
        .into_any_element()
}

fn render_block(
    block: &RenderedBlock,
    index: usize,
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> AnyElement {
    if block.kind == BlockKind::Code {
        return place(block, render_code(block, index, emoticon_size, reader, cx));
    }
    let text = render_passage(&block.passage, ("block", index), emoticon_size, reader, cx);
    let content = match block.kind {
        BlockKind::Rule => div()
            .w_full()
            .py(px(RULE_GAP))
            .child(div().h(px(1.0)).bg(rgb(theme::POPOVER_LINE)))
            .into_any_element(),
        BlockKind::Heading => {
            let size = HEADING_SIZES
                .get(usize::from(block.level.max(1)) - 1)
                .copied();
            div()
                .py(px(HEADING_GAP))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_BRIGHT))
                .when_some(size, |this, size| this.text_size(px(size)))
                .child(text)
                .into_any_element()
        }
        BlockKind::Small => div()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(rgb(theme::MUTED))
            .child(text)
            .into_any_element(),
        BlockKind::ListItem => div()
            .flex()
            .gap(px(HEADING_GAP))
            .child(
                div()
                    .flex_none()
                    .min_w(px(MARKER_WIDTH))
                    .text_color(rgb(theme::TEXT_SECONDARY))
                    .child(match block.done {
                        Some(done) => div()
                            .pt(px(TASK_TOP))
                            .child(if done {
                                icons::CHECKBOX_CHECKED
                            } else {
                                icons::CHECKBOX
                            })
                            .into_any_element(),
                        None => div().children(block.marker.clone()).into_any_element(),
                    }),
            )
            .child(div().flex_1().min_w_0().child(text))
            .into_any_element(),
        BlockKind::Paragraph
        | BlockKind::Quote
        | BlockKind::Code
        | BlockKind::TableHeader
        | BlockKind::TableRow => text,
    };
    place(block, content)
}

fn place(block: &RenderedBlock, content: AnyElement) -> AnyElement {
    let content = div()
        .w_full()
        .pl(px(LIST_INDENT * f32::from(block.indent)))
        .child(content);
    (0..block.quotes)
        .fold(content, |content, _| {
            div()
                .w_full()
                .pl(px(BLOCK_PADDING))
                .border_l(px(QUOTE_BAR))
                .border_color(rgb(theme::DIM))
                .text_color(rgb(theme::TEXT_SECONDARY))
                .child(content)
        })
        .into_any_element()
}

fn render_table(
    table: &Table,
    index: usize,
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> AnyElement {
    let columns = table.columns;
    let cells = table.rows.iter().enumerate().flat_map(|(line, row)| {
        (0..columns).map(move |column| {
            div()
                .min_w_0()
                .px(px(CELL_PADDING_X))
                .py(px(CELL_PADDING_Y))
                .border_b_1()
                .border_color(rgb(theme::LINE))
                .when(row.header, |this| {
                    this.bg(rgb(theme::FIELD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT_BRIGHT))
                })
                .children(row.cells.get(column).map(|cell| {
                    render_passage(
                        cell,
                        ("cell", line * columns + column),
                        emoticon_size,
                        reader,
                        cx,
                    )
                }))
        })
    });
    div()
        .id(("table", index))
        .grid()
        .grid_cols(u16::try_from(columns).unwrap_or(u16::MAX))
        .w_full()
        .max_w(px(CODE_WIDTH))
        .my(px(CODE_TOP))
        .children(cells)
        .into_any_element()
}

fn render_passage(
    passage: &Passage,
    id: (&'static str, usize),
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> AnyElement {
    draw_passage(passage, id, emoticon_size, reader, cx).0
}

pub(super) fn draw_passage(
    passage: &Passage,
    id: (&'static str, usize),
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> (AnyElement, Option<TextLayout>) {
    if let Some(pieces) = &passage.pieces {
        return (render_pieces(pieces, id, emoticon_size, reader, cx), None);
    }
    let mut clicks: Vec<(Range<usize>, Click)> = Vec::new();
    let highlights: Vec<(Range<usize>, HighlightStyle)> = passage
        .highlights
        .iter()
        .filter_map(|highlight| {
            let style = match reader.hides(highlight.secret) {
                Some(secret) => {
                    clicks.push((highlight.range.clone(), Click::Reveal(secret)));
                    conceal(highlight.style)
                }
                None => highlight.style?,
            };
            Some((highlight.range.clone(), style))
        })
        .collect();
    let hidden = clicks.len();
    for (range, url) in &passage.links {
        if !clicks[..hidden]
            .iter()
            .any(|(secret, _)| secret.start >= range.start && secret.end <= range.end)
        {
            clicks.push((range.clone(), Click::Link(url.clone())));
        }
    }
    let styled = StyledText::new(passage.text.clone())
        .with_highlights(highlights)
        .with_font_family_overrides(passage.fonts.clone());
    let layout = Some(styled.layout().clone());
    if clicks.is_empty() {
        let text = reader.cursor.track(&passage.text, layout.clone(), styled);
        return (text, layout);
    }
    let (ranges, targets): (Vec<_>, Vec<_>) = clicks.into_iter().unzip();
    let click = reader.click();
    let interactive =
        InteractiveText::new(id, styled).on_click(ranges, move |index, window, cx| {
            if pressed_left(cx) {
                click(&targets[index], window, cx)
            }
        });
    let text = reader
        .cursor
        .track(&passage.text, layout.clone(), interactive);
    (text, layout)
}

fn render_pieces(
    pieces: &[Piece],
    id: (&'static str, usize),
    emoticon_size: f32,
    reader: &Reader,
    cx: &App,
) -> AnyElement {
    let piece = |index: usize, target: Option<Click>, content: AnyElement| match target {
        Some(target) => {
            let click = reader.click();
            div()
                .id(("piece", index))
                .flex_none()
                .cursor_pointer()
                .on_click(move |_, window, cx| click(&target, window, cx))
                .child(content)
                .into_any_element()
        }
        None => content,
    };
    div()
        .id(id)
        .flex()
        .flex_wrap()
        .items_center()
        .children(pieces.iter().enumerate().map(|(index, part)| {
            match part {
                Piece::Text {
                    text,
                    style,
                    link,
                    font,
                    secret,
                } => {
                    let hidden = reader.hides(*secret);
                    let style = hidden.map_or(*style, |_| Some(conceal(*style)));
                    let styled = StyledText::new(text.clone())
                        .with_highlights(style.map(|style| (0..text.len(), style)))
                        .with_font_family_overrides(font.clone().map(|font| (0..text.len(), font)));
                    let target = hidden
                        .map(Click::Reveal)
                        .or_else(|| link.clone().map(Click::Link));
                    let layout = Some(styled.layout().clone());
                    piece(index, target, reader.cursor.track(text, layout, styled))
                }
                Piece::Emoticon { media, alt, secret } => match reader.hides(*secret) {
                    Some(secret) => piece(
                        index,
                        Some(Click::Reveal(secret)),
                        reader.cursor.track(
                            alt,
                            None,
                            div().size(px(emoticon_size)).bg(rgb(theme::SELECTED)),
                        ),
                    ),
                    None => div()
                        .id(("emoticon", index))
                        .flex_none()
                        .tooltip(tooltip(alt.clone()))
                        .on_mouse_down(MouseButton::Right, {
                            let view = reader.view.clone();
                            let emoji = Emoji::from_key(&media.key, Some(alt));
                            move |_, _, cx| {
                                let pointed = CopySource::emoji(emoji.clone());
                                let _ = view.update(cx, |view, _| view.point_at(pointed));
                            }
                        })
                        .child(reader.cursor.track(
                            alt,
                            None,
                            render_image(media, emoticon_size, cx),
                        ))
                        .into_any_element(),
                },
                Piece::Break => {
                    reader.cursor.skip();
                    div().w_full().into_any_element()
                }
            }
        }))
        .into_any_element()
}

fn conceal(shown: Option<HighlightStyle>) -> HighlightStyle {
    HighlightStyle {
        color: Some(rgb(theme::SELECTED).into()),
        background_color: Some(rgb(theme::SELECTED).into()),
        underline: None,
        strikethrough: None,
        ..shown.unwrap_or_default()
    }
}
