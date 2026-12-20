use crate::zoom::px;
use gpui::{
    App, AvailableSpace, Bounds, ContentMask, ElementId, ElementInputHandler, Entity,
    GlobalElementId, InspectorElementId, LayoutId, PaintQuad, Pixels, Point, SharedString, Style,
    TextRun, UnderlineStyle, Window, fill, point, prelude::*, relative, rgb, rgba, size,
};

use crate::theme;

use super::{
    TextInput,
    layout::{TextLayout, scroll_into_view},
};

const CURSOR_WIDTH: f32 = 1.0;
const MAX_VISIBLE_LINES: usize = 10;

pub(super) struct TextElement {
    input: Entity<TextInput>,
}

impl TextElement {
    pub fn new(input: Entity<TextInput>) -> Self {
        Self { input }
    }
}

#[derive(Default)]
pub(super) struct PrepaintState {
    layout: Option<TextLayout>,
    origin: Point<Pixels>,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
}

impl TextInput {
    fn shown_text(&self) -> SharedString {
        if self.content.is_empty() {
            self.placeholder.clone()
        } else {
            self.display_text()
        }
    }
}

fn wrap_width(width: Pixels) -> Pixels {
    (width - px(CURSOR_WIDTH)).max(Pixels::ZERO)
}

fn measured_width(known: Option<Pixels>, available: AvailableSpace) -> Pixels {
    known.unwrap_or(match available {
        AvailableSpace::Definite(width) => width,
        AvailableSpace::MinContent | AvailableSpace::MaxContent => Pixels::ZERO,
    })
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let input = self.input.read(cx);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        if !input.multi_line {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        }
        let text = input.shown_text();
        let text_style = window.text_style();
        let font = text_style.font();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let key = (text.clone(), font.clone(), font_size, line_height);
        let layout_id =
            window.request_keyed_measured_layout(style, key, move |known, available, window, _| {
                let width = measured_width(known.width, available.width);
                let run = TextRun {
                    len: text.len(),
                    font: font.clone(),
                    color: Default::default(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let rows = window
                    .text_system()
                    .shape_text(
                        text.clone(),
                        font_size,
                        &[run],
                        Some(wrap_width(width)),
                        None,
                    )
                    .map_or(1, |lines| {
                        lines
                            .iter()
                            .map(|line| line.wrap_boundaries().len() + 1)
                            .sum()
                    });
                size(width, line_height * rows.clamp(1, MAX_VISIBLE_LINES))
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let style = window.text_style();
        let text = input.shown_text();
        let color = if input.content.is_empty() {
            rgb(theme::DIM).into()
        } else {
            style.color
        };
        let run = TextRun {
            len: text.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = match input.marked_range.as_ref() {
            Some(marked) if !input.masked => [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect(),
            _ => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let wrap = input.multi_line.then(|| wrap_width(bounds.size.width));
        let Some(layout) = window
            .text_system()
            .shape_text(text, font_size, &runs, wrap, None)
            .ok()
            .and_then(|lines| TextLayout::new(lines.into_vec(), window.line_height()))
        else {
            return PrepaintState::default();
        };
        let cursor = layout.position(input.display_offset(input.cursor_offset()));
        let follow = input.scroll_to_cursor;
        let scroll = if input.multi_line {
            let span = cursor.y..cursor.y + layout.line_height();
            point(
                Pixels::ZERO,
                scroll_into_view(
                    input.scroll_offset.y,
                    bounds.size.height,
                    layout.height(),
                    follow.then_some(span),
                ),
            )
        } else {
            let span = cursor.x..cursor.x + px(CURSOR_WIDTH);
            point(
                scroll_into_view(
                    input.scroll_offset.x,
                    bounds.size.width,
                    layout.width() + px(CURSOR_WIDTH),
                    follow.then_some(span),
                ),
                Pixels::ZERO,
            )
        };
        let origin = bounds.origin - scroll;
        let selected = input.selected_range.clone();
        let selections = if selected.is_empty() {
            Vec::new()
        } else {
            let display = input.display_offset(selected.start)..input.display_offset(selected.end);
            layout
                .selection_bounds(&display, origin)
                .map(|selection| fill(selection, rgba(theme::ACCENT_SELECTION)))
                .collect()
        };
        let cursor = selected.is_empty().then(|| {
            fill(
                Bounds::new(
                    origin + cursor,
                    size(px(CURSOR_WIDTH), layout.line_height()),
                ),
                rgb(theme::TEXT),
            )
        });
        self.input.update(cx, |input, _| {
            input.scroll_offset = scroll;
            input.scroll_to_cursor = false;
        });
        PrepaintState {
            layout: Some(layout),
            origin,
            cursor,
            selections,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let Some(layout) = prepaint.layout.take() else {
            return;
        };
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for selection in prepaint.selections.drain(..) {
                window.paint_quad(selection);
            }
            layout.paint(prepaint.origin, bounds, window, cx);
            if focus_handle.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });
        self.input.update(cx, |input, _| {
            input.last_layout = Some(layout);
            input.last_bounds = Some(bounds);
        });
    }
}
