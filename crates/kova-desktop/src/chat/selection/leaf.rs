use std::{cell::RefCell, ops::Range, rc::Rc};

use crate::zoom::px;
use gpui::{
    AnyElement, App, Bounds, CursorStyle, Element, ElementId, GlobalElementId, Hitbox,
    HitboxBehavior, InspectorElementId, LayoutId, Pixels, Point, SharedString, TextLayout, Window,
    WrappedLineLayout, fill, point, rgba,
};

use crate::theme;

use super::Place;

const NEWLINE_WIDTH: f32 = 4.0;

pub type Leaves = Rc<RefCell<Vec<Leaf>>>;

pub struct Leaf {
    pub row: usize,
    pub index: usize,
    pub text: SharedString,
    bounds: Bounds<Pixels>,
    layout: Option<TextLayout>,
}

impl Leaf {
    pub fn place(&self, offset: usize) -> Place {
        Place {
            row: self.row,
            leaf: self.index,
            offset,
        }
    }

    fn place_at(&self, position: Point<Pixels>) -> Place {
        let offset = match &self.layout {
            Some(layout) => offset_at(layout, self.bounds, position),
            None if position.x < self.bounds.center().x => 0,
            None => self.text.len(),
        };
        self.place(offset)
    }

    fn distance(&self, x: Pixels) -> Pixels {
        (self.bounds.left() - x)
            .max(x - self.bounds.right())
            .max(Pixels::ZERO)
    }
}

pub fn beside(leaves: &[Leaf], position: Point<Pixels>, thread: bool) -> Option<(&Leaf, Place)> {
    leaves
        .iter()
        .filter(|leaf| super::in_thread(leaf.row) == thread)
        .filter(|leaf| (leaf.bounds.top()..leaf.bounds.bottom()).contains(&position.y))
        .min_by_key(|leaf| leaf.distance(position.x))
        .map(|leaf| (leaf, leaf.place_at(position)))
}

pub fn nearest(leaves: &[Leaf], position: Point<Pixels>, thread: bool) -> Option<Place> {
    if let Some((_, place)) = beside(leaves, position, thread) {
        return Some(place);
    }
    let pane = || {
        leaves
            .iter()
            .filter(|leaf| super::in_thread(leaf.row) == thread)
    };
    pane()
        .filter(|leaf| leaf.bounds.bottom() <= position.y)
        .map(|leaf| leaf.place(leaf.text.len()))
        .max()
        .or_else(|| pane().map(|leaf| leaf.place(0)).min())
}

struct VisualRow {
    line: usize,
    line_start: usize,
    range: Range<usize>,
    soft: bool,
}

fn visual_rows(lines: &[impl AsRef<WrappedLineLayout>]) -> Vec<VisualRow> {
    let mut rows = Vec::with_capacity(lines.len());
    let mut line_start = 0;
    for (line, layout) in lines.iter().enumerate() {
        let layout = layout.as_ref();
        let mut start = line_start;
        for boundary in layout.wrap_boundaries() {
            let glyph = &layout.unwrapped_layout.runs[boundary.run_ix].glyphs[boundary.glyph_ix];
            let end = line_start + glyph.index;
            rows.push(VisualRow {
                line,
                line_start,
                range: start..end,
                soft: true,
            });
            start = end;
        }
        let end = line_start + layout.len();
        rows.push(VisualRow {
            line,
            line_start,
            range: start..end,
            soft: false,
        });
        line_start = end + '\n'.len_utf8();
    }
    rows
}

fn offset_at(layout: &TextLayout, bounds: Bounds<Pixels>, position: Point<Pixels>) -> usize {
    let lines = layout.line_layouts();
    let rows = visual_rows(&lines);
    let index = ((position.y - bounds.top()) / layout.line_height()).max(0.0) as usize;
    let Some(row) = rows.get(index).or(rows.last()) else {
        return 0;
    };
    let line = &lines[row.line].unwrapped_layout;
    let row_x = line.x_for_index(row.range.start - row.line_start);
    let offset = row.line_start + line.closest_index_for_x(position.x - bounds.left() + row_x);
    offset.clamp(row.range.start, row.range.end)
}

fn selection_bounds(
    layout: &TextLayout,
    bounds: Bounds<Pixels>,
    selected: &Range<usize>,
) -> Vec<Bounds<Pixels>> {
    let lines = layout.line_layouts();
    let height = layout.line_height();
    visual_rows(&lines)
        .into_iter()
        .enumerate()
        .filter(|(_, row)| selected.start <= row.range.end && selected.end > row.range.start)
        .map(|(index, row)| {
            let line = &lines[row.line].unwrapped_layout;
            let left = line.x_for_index(row.range.start - row.line_start);
            let x = |offset: usize| line.x_for_index(offset - row.line_start) - left;
            let mut end = x(selected.end.min(row.range.end));
            if !row.soft && selected.end > row.range.end {
                end += px(NEWLINE_WIDTH);
            }
            Bounds::from_corners(
                bounds.origin + point(x(selected.start.max(row.range.start)), height * index),
                bounds.origin + point(end, height * (index + 1)),
            )
        })
        .collect()
}

pub struct Tracked {
    pub child: AnyElement,
    pub row: usize,
    pub index: usize,
    pub text: SharedString,
    pub layout: Option<TextLayout>,
    pub selected: Option<Range<usize>>,
    pub leaves: Leaves,
}

impl Element for Tracked {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.child.prepaint(window, cx);
        self.leaves.borrow_mut().push(Leaf {
            row: self.row,
            index: self.index,
            text: self.text.clone(),
            bounds,
            layout: self.layout.clone(),
        });
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        self.child.paint(window, cx);
        let Some(selected) = &self.selected else {
            return;
        };
        let areas = match &self.layout {
            Some(layout) => selection_bounds(layout, bounds, selected),
            None => vec![bounds],
        };
        for area in areas {
            window.paint_quad(fill(area, rgba(theme::ACCENT_SELECTION)));
        }
    }
}
