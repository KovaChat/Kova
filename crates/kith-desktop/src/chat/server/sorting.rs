use std::{ops::Range, sync::Arc};

use crate::zoom::{px, unzoom};
use gpui::{
    AnyElement, App, Bounds, Context, DragMoveEvent, Pixels, Point, Window, div, prelude::*,
};
use rustc_hash::FxHashMap;

use crate::{
    chat::{ChatView, navigation::SidebarRow, sidebar},
    motion::{Glide, ROWS_SORT},
};

use super::{
    arrange::{Landing, inside, moved},
    drag::{DraggedCategory, DraggedChannel},
};

const BEFORE_ZONE: f32 = 0.35;

#[derive(PartialEq)]
enum Phase {
    Dragging,
    Dropped,
    Returning,
}

pub struct Sorting {
    id: Arc<str>,
    phase: Phase,
    landing: Option<Landing>,
    block: Range<usize>,
    offsets: Vec<f32>,
    glides: FxHashMap<usize, Glide>,
}

impl Sorting {
    fn offset(&self, index: usize) -> f32 {
        self.offsets.get(index).copied().unwrap_or_default()
    }

    fn glide_block_from(&mut self, offset: f32, cx: &App) {
        for index in self.block.clone() {
            let glide = Glide::new(offset, self.offset(index), ROWS_SORT, cx);
            self.glides.insert(index, glide);
        }
    }
}

fn offsets(old: &[SidebarRow], new: &[SidebarRow], heights: &[f32]) -> Vec<f32> {
    let known: FxHashMap<_, _> = old.iter().map(SidebarRow::key).zip(heights).collect();
    let mut top = 0.0;
    let mut tops = FxHashMap::default();
    for row in new {
        tops.insert(row.key(), top);
        top += known
            .get(&row.key())
            .map_or_else(|| sidebar::usual_height(row), |height| **height);
    }
    let mut top = 0.0;
    old.iter()
        .zip(heights)
        .map(|(row, height)| {
            let offset = tops.get(&row.key()).map_or(0.0, |new| new - top);
            top += height;
            offset
        })
        .collect()
}

impl ChatView {
    pub fn start_sorting(&mut self, id: &Arc<str>, cx: &mut Context<Self>) {
        self.sorting = Some(Sorting {
            id: id.clone(),
            phase: Phase::Dragging,
            landing: None,
            block: 0..0,
            offsets: Vec::new(),
            glides: FxHashMap::default(),
        });
        self.arrange_sorted();
        cx.notify();
    }

    pub fn arrange_sorted(&mut self) {
        let Some(mut sorting) = self.sorting.take() else {
            return;
        };
        let rows = &self.navigation.sidebar;
        let inside = inside(&self.channels, &sorting.id);
        let is_inside = |row: &SidebarRow| {
            row.room_or_category()
                .is_some_and(|id| inside.contains(&**id))
        };
        let Some(start) = rows
            .iter()
            .position(|row| row.room_or_category() == Some(&sorting.id))
        else {
            return;
        };
        let length = rows[start..]
            .iter()
            .take_while(|row| is_inside(row))
            .count();
        let block = start..start + length;
        if rows.len() != sorting.offsets.len() || block != sorting.block {
            sorting.glides.clear();
        }
        let arranged = sorting
            .landing
            .as_ref()
            .and_then(|landing| moved(&self.channels, &sorting.id, landing));
        sorting.offsets = match arranged {
            Some(channels) => {
                let heights: Vec<f32> = rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| {
                        self.sidebar_list.bounds_for_item(index).map_or_else(
                            || sidebar::usual_height(row),
                            |row| row.size.height.into(),
                        )
                    })
                    .collect();
                offsets(rows, &self.navigation_of(&channels).sidebar, &heights)
            }
            None => vec![0.0; rows.len()],
        };
        sorting.block = block;
        self.sorting = Some(sorting);
    }

    pub fn advance_sorting(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(sorting) = &mut self.sorting else {
            return;
        };
        if sorting.phase == Phase::Dragging && !cx.has_active_drag() {
            self.return_sorted(window, cx);
        } else if sorting.phase == Phase::Returning
            && !sorting.glides.values().any(Glide::is_moving)
        {
            self.sorting = None;
        }
    }

    pub fn return_sorted(&mut self, window: &Window, cx: &mut Context<Self>) {
        let offset = self.held_offset(window);
        let Some(sorting) = &mut self.sorting else {
            return;
        };
        let held = sorting.phase == Phase::Dragging;
        sorting.phase = Phase::Returning;
        sorting.landing = None;
        self.arrange_sorted();
        if let Some(sorting) = self.sorting.as_mut().filter(|_| held) {
            sorting.glide_block_from(offset, cx);
        }
        cx.notify();
    }

    fn held_offset(&self, window: &Window) -> f32 {
        self.sorting
            .as_ref()
            .and_then(|sorting| self.sidebar_list.bounds_for_item(sorting.block.start))
            .map_or(0.0, |home| {
                unzoom(window.mouse_position().y - home.center().y)
            })
    }

    pub fn drag_channel(
        &mut self,
        event: &DragMoveEvent<DraggedChannel>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sort_over(event.event.position, event.bounds, false, cx);
    }

    pub fn drag_category(
        &mut self,
        event: &DragMoveEvent<DraggedCategory>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sort_over(event.event.position, event.bounds, true, cx);
    }

    fn sort_over(
        &mut self,
        position: Point<Pixels>,
        area: Bounds<Pixels>,
        category: bool,
        cx: &mut Context<Self>,
    ) {
        let over = if area.contains(&position) {
            self.landing_at(position.y, category)
        } else {
            Some(None)
        };
        let Some(sorting) = &mut self.sorting else {
            return;
        };
        if let Some(landing) = over.filter(|landing| *landing != sorting.landing) {
            sorting.landing = landing;
            self.arrange_sorted();
            cx.notify();
        }
    }

    fn landing_at(&self, y: Pixels, category: bool) -> Option<Option<Landing>> {
        let first = self.sidebar_list.logical_scroll_top().item_ix;
        let (row, bounds) = self
            .navigation
            .sidebar
            .iter()
            .enumerate()
            .skip(first)
            .map_while(|(index, row)| Some((row, self.sidebar_list.bounds_for_item(index)?)))
            .find(|(_, bounds)| y < bounds.bottom())?;
        let id = row.room_or_category()?.clone();
        if self
            .sorting
            .as_ref()
            .is_some_and(|sorting| sorting.id == id)
        {
            return Some(None);
        }
        let landing = match (row, category) {
            (SidebarRow::Category { .. }, true)
                if y < bounds.top() + bounds.size.height * BEFORE_ZONE =>
            {
                Landing::At(id)
            }
            (SidebarRow::Category { .. }, _) => Landing::Into(id),
            (_, false) => Landing::At(id),
            (_, true) => return None,
        };
        let allowed = match &landing {
            Landing::At(id) => self.may_arrange(id),
            Landing::Into(id) => self.may_manage(id),
        };
        Some(allowed.then_some(landing))
    }

    pub fn drop_sorted(
        &mut self,
        dragged: &DraggedChannel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let offset = self.held_offset(window);
        let landing = self
            .sorting
            .as_ref()
            .and_then(|sorting| sorting.landing.clone())
            .filter(|landing| moved(&self.channels, &dragged.room_id, landing).is_some());
        let Some(landing) = landing else {
            self.return_sorted(window, cx);
            return;
        };
        self.drop_into(dragged, landing.target(), &landing.place());
        if let Some(sorting) = &mut self.sorting {
            sorting.phase = Phase::Dropped;
            sorting.glide_block_from(offset, cx);
        }
        cx.notify();
    }

    pub fn drops_into(&self, category: &str) -> bool {
        self.sorting.as_ref().is_some_and(|sorting| {
            sorting.phase == Phase::Dragging
                && matches!(&sorting.landing, Some(Landing::Into(target)) if **target == *category)
        })
    }

    pub fn sorted_row(
        &mut self,
        index: usize,
        row: AnyElement,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let Some(sorting) = &mut self.sorting else {
            return row;
        };
        let offset = sorting.offset(index);
        let held = sorting.phase == Phase::Dragging && sorting.block.contains(&index);
        let glide = sorting
            .glides
            .entry(index)
            .or_insert_with(|| Glide::resting(offset));
        glide.aim(offset, ROWS_SORT, cx);
        if glide.is_moving() {
            window.request_animation_frame();
        }
        div()
            .relative()
            .w_full()
            .top(px(glide.value()))
            .when(held, |this| this.invisible())
            .child(row)
            .into_any_element()
    }
}
