use std::ops::Range;

use crate::zoom::px;
use gpui::{App, Bounds, Pixels, Point, TextAlign, Window, WrappedLine, point};

use super::text::previous_grapheme;

const NEWLINE_SELECTION_WIDTH: f32 = 4.0;

#[derive(Clone, Debug, PartialEq)]
struct Row {
    start: usize,
    end: usize,
    line: usize,
    line_start: usize,
    soft: bool,
}

pub(super) struct TextLayout {
    lines: Vec<WrappedLine>,
    rows: Vec<Row>,
    line_height: Pixels,
}

impl TextLayout {
    pub fn new(lines: Vec<WrappedLine>, line_height: Pixels) -> Option<Self> {
        if lines.is_empty() {
            return None;
        }
        let mut rows = Vec::with_capacity(lines.len());
        let mut line_start = 0;
        for (line, wrapped) in lines.iter().enumerate() {
            let boundaries = wrapped.wrap_boundaries().iter().map(|boundary| {
                wrapped.unwrapped_layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix].index
            });
            push_rows(&mut rows, line, line_start, wrapped.len(), boundaries);
            line_start += wrapped.len() + '\n'.len_utf8();
        }
        Some(Self {
            lines,
            rows,
            line_height,
        })
    }

    pub fn line_height(&self) -> Pixels {
        self.line_height
    }

    pub fn height(&self) -> Pixels {
        self.line_height * self.rows.len()
    }

    pub fn width(&self) -> Pixels {
        self.lines
            .iter()
            .map(|line| line.width())
            .max()
            .unwrap_or_default()
    }

    pub fn position(&self, offset: usize) -> Point<Pixels> {
        let index = row_index(&self.rows, offset);
        point(
            self.x_in_row(&self.rows[index], offset),
            self.line_height * index,
        )
    }

    pub fn offset_at(&self, position: Point<Pixels>) -> usize {
        let index = (position.y / self.line_height).max(0.0) as usize;
        self.offset_in_row(index.min(self.rows.len() - 1), position.x)
    }

    pub fn row_start(&self, offset: usize) -> usize {
        self.rows[row_index(&self.rows, offset)].start
    }

    pub fn row_end(&self, offset: usize) -> usize {
        let row = &self.rows[row_index(&self.rows, offset)];
        last_offset(row, &self.lines[row.line].text)
    }

    pub fn vertical(&self, offset: usize, x: Pixels, down: bool) -> usize {
        vertical_move(&self.rows, offset, down, |index| {
            self.offset_in_row(index, x)
        })
    }

    pub fn selection_bounds(
        &self,
        range: &Range<usize>,
        origin: Point<Pixels>,
    ) -> impl Iterator<Item = Bounds<Pixels>> + '_ {
        let first = row_index(&self.rows, range.start);
        let last = row_index(&self.rows, range.end);
        let range = range.clone();
        (first..=last).map(move |index| {
            let row = &self.rows[index];
            let start = self.x_in_row(row, range.start.max(row.start));
            let mut end = self.x_in_row(row, range.end.min(row.end));
            if !row.soft && range.end > row.end {
                end += px(NEWLINE_SELECTION_WIDTH);
            }
            Bounds::from_corners(
                origin + point(start, self.line_height * index),
                origin + point(end, self.line_height * (index + 1)),
            )
        })
    }

    pub fn paint(
        &self,
        origin: Point<Pixels>,
        visible: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut top = origin.y;
        for line in &self.lines {
            let height = line.size(self.line_height).height;
            if top + height >= visible.top() && top <= visible.bottom() {
                let _ = line.paint(
                    point(origin.x, top),
                    self.line_height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            top += height;
        }
    }

    fn x_in_row(&self, row: &Row, offset: usize) -> Pixels {
        let layout = &self.lines[row.line].unwrapped_layout;
        layout.x_for_index(offset - row.line_start) - layout.x_for_index(row.start - row.line_start)
    }

    fn offset_in_row(&self, index: usize, x: Pixels) -> usize {
        let row = &self.rows[index];
        let line = &self.lines[row.line];
        let layout = &line.unwrapped_layout;
        let row_x = layout.x_for_index(row.start - row.line_start);
        let offset = row.line_start + layout.closest_index_for_x(x + row_x);
        offset.clamp(row.start, last_offset(row, &line.text))
    }
}

fn push_rows(
    rows: &mut Vec<Row>,
    line: usize,
    line_start: usize,
    line_len: usize,
    boundaries: impl IntoIterator<Item = usize>,
) {
    let mut start = line_start;
    for boundary in boundaries {
        let end = line_start + boundary;
        rows.push(Row {
            start,
            end,
            line,
            line_start,
            soft: true,
        });
        start = end;
    }
    rows.push(Row {
        start,
        end: line_start + line_len,
        line,
        line_start,
        soft: false,
    });
}

fn row_index(rows: &[Row], offset: usize) -> usize {
    rows.partition_point(|row| row.start <= offset)
        .saturating_sub(1)
}

fn last_offset(row: &Row, line_text: &str) -> usize {
    if row.soft {
        let local = previous_grapheme(line_text, row.end - row.line_start);
        (row.line_start + local).max(row.start)
    } else {
        row.end
    }
}

fn vertical_move(
    rows: &[Row],
    offset: usize,
    down: bool,
    offset_in_row: impl FnOnce(usize) -> usize,
) -> usize {
    let index = row_index(rows, offset);
    let target = if down {
        Some(index + 1).filter(|target| *target < rows.len())
    } else {
        index.checked_sub(1)
    };
    match target {
        Some(target) => offset_in_row(target),
        None if down => rows.last().map_or(offset, |row| row.end),
        None => 0,
    }
}

pub(super) fn scroll_into_view(
    scroll: Pixels,
    viewport: Pixels,
    content: Pixels,
    cursor: Option<Range<Pixels>>,
) -> Pixels {
    let scroll = match cursor {
        Some(cursor) if cursor.start < scroll => cursor.start,
        Some(cursor) if cursor.end > scroll + viewport => cursor.end - viewport,
        _ => scroll,
    };
    scroll.clamp(Pixels::ZERO, (content - viewport).max(Pixels::ZERO))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_for(text: &str, wraps: &[&[usize]]) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut line_start = 0;
        for (line, (line_text, boundaries)) in text.split('\n').zip(wraps).enumerate() {
            push_rows(
                &mut rows,
                line,
                line_start,
                line_text.len(),
                boundaries.iter().copied(),
            );
            line_start += line_text.len() + '\n'.len_utf8();
        }
        rows
    }

    #[test]
    fn rows_follow_hard_lines_and_wrap_boundaries() {
        let rows = rows_for("hello world\n\nend", &[&[6], &[], &[]]);
        let ranges: Vec<_> = rows.iter().map(|row| row.start..row.end).collect();
        assert_eq!(ranges, [0..6, 6..11, 12..12, 13..16]);
        assert!(rows[0].soft && !rows[1].soft);
    }

    #[test]
    fn offsets_on_a_wrap_boundary_belong_to_the_next_row() {
        let rows = rows_for("hello world\n\nend", &[&[6], &[], &[]]);
        assert_eq!(row_index(&rows, 0), 0);
        assert_eq!(row_index(&rows, 6), 1);
        assert_eq!(row_index(&rows, 11), 1);
        assert_eq!(row_index(&rows, 12), 2);
        assert_eq!(row_index(&rows, 16), 3);
    }

    #[test]
    fn soft_rows_end_before_their_last_grapheme() {
        let rows = rows_for("hello world", &[&[6]]);
        assert_eq!(last_offset(&rows[0], "hello world"), 5);
        assert_eq!(last_offset(&rows[1], "hello world"), 11);
    }

    #[test]
    fn vertical_moves_keep_the_column_and_stop_at_the_ends() {
        let text = "abcdef\nab\nabcdef";
        let rows = rows_for(text, &[&[], &[], &[]]);
        let column = |rows: &[Row], index: usize, column: usize| {
            let row = &rows[index];
            (row.start + column).min(row.end)
        };
        assert_eq!(
            vertical_move(&rows, 4, true, |index| column(&rows, index, 4)),
            9
        );
        assert_eq!(
            vertical_move(&rows, 9, true, |index| column(&rows, index, 4)),
            14
        );
        assert_eq!(
            vertical_move(&rows, 14, true, |_| unreachable!()),
            text.len()
        );
        assert_eq!(vertical_move(&rows, 2, false, |_| unreachable!()), 0);
    }

    #[test]
    fn scrolling_keeps_the_cursor_visible_within_the_content() {
        let scroll = |scroll: f32, cursor: Option<Range<f32>>| {
            scroll_into_view(
                px(scroll),
                px(100.0),
                px(300.0),
                cursor.map(|cursor| px(cursor.start)..px(cursor.end)),
            )
        };
        assert_eq!(scroll(0.0, Some(150.0..170.0)), px(70.0));
        assert_eq!(scroll(120.0, Some(40.0..60.0)), px(40.0));
        assert_eq!(scroll(50.0, Some(60.0..80.0)), px(50.0));
        assert_eq!(scroll(500.0, None), px(200.0));
        assert_eq!(scroll(-10.0, None), px(0.0));
    }
}
